//! Independent test transport for the Host Read SPI. A request carries an
//! eight-byte native nonce followed by `READ /path\n`; the peer echoes the
//! nonce before a JSON integer. Late datagrams retain native attribution even
//! after the socket address is released and reused.
use async_io::Async;
use clinkz_wot_core::security::PrincipalId;
use clinkz_wot_core::{
    CoreError, CoreResult, ErrorPhase, ResponseSelection,
    artifact::try_box,
    data_schema::{NumberValue, PreparedSchema, ValueType},
    host_consumer::{
        NativePropertyRead, ReadCall, ReadFuture, ReadValue, WorkerReadiness, WorkerStamp, context,
        pressure,
    },
};
use std::{
    net::{SocketAddr, UdpSocket as RawSocket},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

#[cfg(feature = "prepare")]
pub const CONVENTION: &str = "fixture-linkedudp-echo";

const TOKEN: usize = 8;
const BODY: usize = 64;
type Cell = Box<[u8; TOKEN + BODY + 1]>;
// Odd echoes for Reads, even echoes for Actions. Neither counter wraps.
static NONCE: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy)]
pub enum Decoder {
    FromLoan,
    DisjointScratch,
    SameExclusiveCell,
}

#[derive(Clone, Copy)]
pub struct DecoderConfig {
    pub layout: Decoder,
    pub media_bytes: usize,
}

impl Default for DecoderConfig {
    fn default() -> Self {
        Self {
            layout: Decoder::FromLoan,
            media_bytes: 32,
        }
    }
}

pub(crate) type ReceiveCell = Arc<Mutex<Option<Cell>>>;

pub(crate) fn receive_cell() -> CoreResult<ReceiveCell> {
    let cell = try_box([0; TOKEN + BODY + 1]).map_err(|_| {
        pressure(
            ErrorPhase::Readiness,
            "UDP receive cell backing unavailable",
        )
    })?;
    Ok(Arc::new(Mutex::new(Some(cell))))
}

// This loopback fixture can also select a confined device key and receive
// cell for each authenticated operator. The wire key is a test byte.
enum Clients {
    Anonymous(ReceiveCell),
    Operators {
        peer: SocketAddr,
        clients: [(PrincipalId, u8, ReceiveCell); 2],
    },
}

pub struct UdpReadWorker {
    local: SocketAddr,
    clients: Clients,
    decoder: Mutex<DecoderConfig>,
    ready: WorkerReadiness,
    before_receive: Option<Box<dyn Fn() + Send + Sync>>,
}

impl UdpReadWorker {
    /// Use one caller-selected local address per native exchange. Port zero
    /// asks the OS for an ephemeral port. The private receive cell is usable
    /// across sequential calls even if an earlier waiter was abandoned.
    pub fn new(local: SocketAddr, decoder: DecoderConfig) -> CoreResult<Self> {
        Self::open(local, decoder, Clients::Anonymous(receive_cell()?))
    }

    pub fn for_operators(
        local: SocketAddr,
        peer: SocketAddr,
        keys: [(PrincipalId, u8); 2],
    ) -> CoreResult<Self> {
        let [(a, first), (b, second)] = keys;
        if a == b || first == second || !peer.ip().is_loopback() {
            return Err(incompatible());
        }
        Self::open(
            local,
            DecoderConfig::default(),
            Clients::Operators {
                peer,
                clients: [(a, first, receive_cell()?), (b, second, receive_cell()?)],
            },
        )
    }

    fn open(local: SocketAddr, decoder: DecoderConfig, clients: Clients) -> CoreResult<Self> {
        // Register local I/O with the native reactor before offering async Reads.
        drop(
            Async::<RawSocket>::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
                .map_err(|_| io_error())?,
        );
        Ok(Self {
            local,
            clients,
            decoder: Mutex::new(decoder),
            ready: WorkerReadiness::default(),
            before_receive: None,
        })
    }

    #[cfg(feature = "prepare")]
    pub fn into_binding(self) -> clinkz_wot_planning::host_consumer::ConsumerBinding {
        clinkz_wot_planning::host_consumer::ConsumerBinding::read(
            "udp",
            "linkedudp",
            CONVENTION,
            compile_read,
            Arc::new(self),
        )
    }

    /// Fixture hook for a peer that makes the socket readable before the
    /// receive future can install its waker.
    pub fn before_receive(mut self, send: impl Fn() + Send + Sync + 'static) -> Self {
        self.before_receive = Some(Box::new(send));
        self
    }

    pub(crate) fn cells(&self) -> impl Iterator<Item = &ReceiveCell> {
        let (first, second) = match &self.clients {
            Clients::Anonymous(cell) => (cell, None),
            Clients::Operators { clients, .. } => (&clients[0].2, Some(&clients[1].2)),
        };
        std::iter::once(first).chain(second)
    }

    pub fn set_decoder(&self, decoder: DecoderConfig) -> CoreResult<()> {
        self.ready
            .change(|| *self.decoder.lock().unwrap() = decoder)
    }
}

pub(crate) struct Loan {
    owner: Arc<Mutex<Option<Cell>>>,
    cell: Option<Cell>,
    end: usize,
}

impl Loan {
    pub(crate) fn take(owner: &ReceiveCell) -> CoreResult<Self> {
        let cell = owner
            .lock()
            .unwrap()
            .take()
            .ok_or_else(|| pressure(ErrorPhase::Binding, "UDP receive cell is occupied"))?;
        Ok(Self {
            owner: owner.clone(),
            cell: Some(cell),
            end: 0,
        })
    }

    pub(crate) fn frame(&mut self) -> &mut [u8] {
        self.cell.as_mut().unwrap().as_mut_slice()
    }
}

impl AsRef<[u8]> for Loan {
    fn as_ref(&self) -> &[u8] {
        &self.cell.as_ref().unwrap()[TOKEN..self.end]
    }
}

impl Drop for Loan {
    fn drop(&mut self) {
        *self.owner.lock().unwrap() = self.cell.take();
    }
}

pub struct UdpReadProgram {
    keyed: bool,
    peer: SocketAddr,
    request: Box<[u8]>,
    media: &'static str,
    output: IntegerOutput,
}

#[cfg_attr(
    not(feature = "prepare"),
    allow(dead_code, reason = "constructed by preparation")
)]
enum IntegerOutput {
    Shared(PreparedSchema),
    Enumeration(Vec<i64>),
}

impl IntegerOutput {
    #[cfg(feature = "prepare")]
    fn compile(schema: clinkz_wot_td::semantic::SchemaView<'_>) -> CoreResult<Self> {
        use clinkz_wot_td::semantic::SchemaConstraints;
        let facts = schema.facts();
        if facts.declared_type != Some("integer") {
            return Err(unsupported());
        }
        let Some(literals) = facts.enumeration else {
            let output = clinkz_wot_planning::type_schema::prepare_schema(schema)?;
            output.integer_bounds().ok_or_else(unsupported)?;
            return Ok(Self::Shared(output));
        };
        if literals.is_empty()
            || literals.len() > 16
            || !matches!(
                facts.constraints,
                SchemaConstraints::Integer {
                    minimum: None,
                    exclusive_minimum: None,
                    maximum: None,
                    exclusive_maximum: None,
                    multiple_of: None,
                }
            )
            || facts.constant.is_some()
            || facts.format.is_some()
            || schema.one_of().is_some()
            || schema.extension_semantics().next().is_some()
        {
            return Err(unsupported());
        }
        let mut members = Vec::new();
        members
            .try_reserve_exact(literals.len())
            .map_err(|_| pressure(ErrorPhase::Prepare, "UDP enum backing unavailable"))?;
        for literal in literals {
            members.push(literal.as_i64().ok_or_else(unsupported)?);
        }
        Ok(Self::Enumeration(members))
    }

    fn validate(&self, body: &[u8]) -> CoreResult<()> {
        use clinkz_wot_codec_json::validate_json;
        match self {
            Self::Shared(schema) => validate_json(schema, body),
            Self::Enumeration(members) => {
                validate_json(&PreparedSchema::Type(ValueType::Integer), body)?;
                let token = std::str::from_utf8(body).expect("validated JSON").trim();
                let value = NumberValue::Decimal(token);
                if members
                    .iter()
                    .any(|n| value.compare_integer(*n).is_ok_and(|order| order.is_eq()))
                {
                    Ok(())
                } else {
                    Err(CoreError::Validation(context(
                        ErrorPhase::Codec,
                        "UDP value is outside the declared enum",
                    )))
                }
            }
        }
    }
}

#[cfg(feature = "prepare")]
pub fn compile_read(
    input: &clinkz_wot_planning::host_consumer::ReadForm<'_>,
) -> CoreResult<UdpReadProgram> {
    use clinkz_wot_core::security::SecurityRequirement;
    let keyed = if input.security.contains(&SecurityRequirement::NoSec) {
        false
    } else if input.security.contains(&SecurityRequirement::scheme(
        "apikey",
        &[("in", "header"), ("name", "Fixture-Key")],
    )) {
        true
    } else {
        return Err(unsupported());
    };
    let (peer, path) = super::parse_target(input.target).map_err(|_| unsupported())?;
    let facts = input
        .document
        .form_facts(input.forms.name(), input.form_index)
        .ok_or_else(unsupported)?;
    let [primary] = input.responses() else {
        return Err(unsupported());
    };
    let media = match primary.content_type {
        "application/json" => "application/json",
        "application/json; charset=utf-8" => "application/json; charset=utf-8",
        _ => return Err(unsupported()),
    };
    if !peer.is_ipv4()
        || !peer.ip().is_loopback()
        || peer.port() == 0
        || facts.content_coding.is_some()
        || facts.subprotocol.is_some_and(|p| p != CONVENTION)
    {
        return Err(unsupported());
    }
    let output = IntegerOutput::compile(primary.schema)?;
    let mut request = Vec::new();
    request
        .try_reserve_exact(path.len() + 7)
        .map_err(|_| pressure(ErrorPhase::Prepare, "UDP program backing unavailable"))?;
    request.extend_from_slice(b"READ /");
    request.extend_from_slice(path.as_bytes());
    request.push(b'\n');
    Ok(UdpReadProgram {
        keyed,
        peer,
        request: request.into_boxed_slice(),
        media,
        output,
    })
}

#[cfg(feature = "prepare")]
pub fn provider(id: &'static str) -> clinkz_wot_planning::host_consumer::ReadProvider {
    clinkz_wot_planning::host_consumer::ReadProvider::new(id, "linkedudp", CONVENTION, compile_read)
}

impl NativePropertyRead for UdpReadProgram {
    type Worker = UdpReadWorker;

    fn qualify(&self, worker: &UdpReadWorker) -> CoreResult<Option<WorkerStamp>> {
        let (_, stamp) = worker.ready.check(|| {
            let decoder = *worker.decoder.lock().unwrap();
            let compatible = match &worker.clients {
                Clients::Anonymous(_) => !self.keyed,
                Clients::Operators { peer, .. } => self.keyed && *peer == self.peer,
            };
            if !compatible
                || !worker.local.is_ipv4()
                || matches!(decoder.layout, Decoder::SameExclusiveCell)
                || self.media.len() > decoder.media_bytes
            {
                return Err(incompatible());
            }
            Ok(())
        })?;
        Ok(Some(stamp))
    }

    fn read<'a>(
        &'a self,
        worker: &'a UdpReadWorker,
        call: &'a ReadCall<'_>,
    ) -> CoreResult<ReadFuture<'a>> {
        let exchange = async move {
            let (owner, key) = match &worker.clients {
                Clients::Anonymous(cell) => (cell, None),
                Clients::Operators { clients, peer } => {
                    let (_, key, cell) = clients
                        .iter()
                        .find(|(id, _, _)| {
                            *peer == self.peer && call.principal().is_some_and(|p| p.id == *id)
                        })
                        .ok_or_else(clinkz_wot_core::host_consumer::denied)?;
                    (cell, Some(*key))
                }
            };
            let mut loan = try_box(Loan::take(owner)?)
                .map_err(|_| pressure(ErrorPhase::Binding, "UDP loan backing unavailable"))?;
            let nonce = NONCE
                .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(2))
                .map_err(|_| {
                    CoreError::Lifecycle(context(
                        ErrorPhase::Binding,
                        "UDP request nonces exhausted",
                    ))
                })?
                .to_be_bytes();
            let socket = {
                let _permit = call.authorize_send()?;
                let socket = Async::<RawSocket>::bind(worker.local).map_err(|_| io_error())?;
                socket
                    .get_ref()
                    .connect(self.peer)
                    .map_err(|_| io_error())?;
                socket
            };
            let mut request = [0; TOKEN + 1 + 247];
            request[..TOKEN].copy_from_slice(&nonce);
            let offset = if let Some(key) = key {
                request[TOKEN] = key;
                TOKEN + 1
            } else {
                TOKEN
            };
            let end = offset + self.request.len();
            request[offset..end].copy_from_slice(&self.request);
            let request = &request[..end];
            let layout = loop {
                let permit = call.authorize_send()?;
                let layout = worker.decoder.lock().unwrap().layout;
                match socket.get_ref().send(request) {
                    Ok(n) if n == request.len() => {
                        permit.mark_effect();
                        break layout;
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                    _ => return Err(io_error()),
                }
                drop(permit);
                socket.writable().await.map_err(|_| io_error())?;
            };
            if let Some(send) = &worker.before_receive {
                send();
            }
            let cell = loan.cell.as_mut().unwrap();
            loop {
                let size = socket.recv(&mut **cell).await.map_err(|_| io_error())?;
                if size >= TOKEN && cell[..TOKEN] == nonce {
                    call.observe_response(ResponseSelection::Primary);
                    if size == cell.len() {
                        return Err(io_error());
                    }
                    loan.end = size;
                    break;
                }
                // An earlier exchange's datagram is not a reply to this one.
                // Give other tasks a turn before considering more packets.
                tokio::task::yield_now().await;
            }
            match layout {
                Decoder::FromLoan => self.output.validate(loan.as_ref().as_ref())?,
                Decoder::DisjointScratch => {
                    let mut scratch = [0; BODY];
                    let value = &mut scratch[..loan.as_ref().as_ref().len()];
                    value.copy_from_slice(loan.as_ref().as_ref());
                    self.output.validate(value)?;
                }
                Decoder::SameExclusiveCell => return Err(incompatible()),
            }
            Ok(ReadValue::loan(loan, self.media))
        };
        let exchange = try_box(exchange)
            .map_err(|_| pressure(ErrorPhase::Binding, "UDP exchange backing unavailable"))?;
        Ok(Box::into_pin(exchange))
    }
}

#[cfg(feature = "prepare")]
fn unsupported() -> CoreError {
    CoreError::UnsupportedOperation(context(
        ErrorPhase::Prepare,
        "Unsupported fixture UDP mapping",
    ))
}

fn incompatible() -> CoreError {
    CoreError::UnsupportedOperation(context(
        ErrorPhase::Readiness,
        "Incompatible fixture UDP reactor or decoder",
    ))
}

fn io_error() -> CoreError {
    CoreError::Binding(context(ErrorPhase::Binding, "Fixture UDP I/O failed"))
}
