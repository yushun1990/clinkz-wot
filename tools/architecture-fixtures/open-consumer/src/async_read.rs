//! Independent test transport for the Host Read SPI. A request carries an
//! eight-byte native nonce followed by `READ /path\n`; the peer echoes the
//! nonce before a JSON integer. Late datagrams retain native attribution even
//! after the socket address is released and reused.
use clinkz_wot_core::{
    CoreError, CoreResult, ErrorPhase, ResponseSelection,
    artifact::try_box,
    data_schema::{PreparedSchema, ValueType},
    host_read::{
        NativePropertyRead, ReadCall, ReadContract, ReadFuture, ReadValue, WorkerReadiness,
        WorkerStamp, context, pressure,
    },
};
use clinkz_wot_host_tokio::TokioDriver;
use std::{
    net::{SocketAddr, UdpSocket as RawSocket},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
use tokio::net::UdpSocket;

#[cfg(feature = "prepare")]
pub const CONVENTION: &str = "fixture-linkedudp-echo";

const TOKEN: usize = 8;
const BODY: usize = 64;
type Cell = Box<[u8; TOKEN + BODY + 1]>;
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

pub struct UdpReadWorker {
    reactor: Option<TokioDriver>,
    local: SocketAddr,
    cell: Arc<Mutex<Option<Cell>>>,
    decoder: Mutex<DecoderConfig>,
    ready: WorkerReadiness,
    before_receive: Option<Box<dyn Fn() + Send + Sync>>,
}

impl UdpReadWorker {
    /// Use one caller-selected local address per native exchange. Port zero
    /// asks the OS for an ephemeral port. The private receive cell is usable
    /// across sequential calls even if an earlier waiter was abandoned.
    pub fn new(
        reactor: TokioDriver,
        local: SocketAddr,
        decoder: DecoderConfig,
    ) -> CoreResult<Self> {
        let mut worker = Self::without_reactor(local, decoder)?;
        {
            let _entered = reactor.handle().enter();
            let socket = RawSocket::bind("127.0.0.1:0").map_err(|_| io_error())?;
            socket.set_nonblocking(true).map_err(|_| io_error())?;
            drop(
                std::panic::catch_unwind(|| UdpSocket::from_std(socket))
                    .map_err(|_| incompatible())?
                    .map_err(|_| io_error())?,
            );
        }
        worker.reactor = Some(reactor);
        Ok(worker)
    }

    pub fn without_reactor(local: SocketAddr, decoder: DecoderConfig) -> CoreResult<Self> {
        let cell = try_box([0; TOKEN + BODY + 1]).map_err(|_| {
            pressure(
                ErrorPhase::Readiness,
                "UDP receive cell backing unavailable",
            )
        })?;
        Ok(Self {
            reactor: None,
            local,
            cell: Arc::new(Mutex::new(Some(cell))),
            decoder: Mutex::new(decoder),
            ready: WorkerReadiness::default(),
            before_receive: None,
        })
    }

    /// Fixture hook for a peer that makes the socket readable before the
    /// receive future can install its waker.
    pub fn before_receive(mut self, send: impl Fn() + Send + Sync + 'static) -> Self {
        self.before_receive = Some(Box::new(send));
        self
    }

    pub fn set_decoder(&self, decoder: DecoderConfig) -> CoreResult<()> {
        self.ready
            .change(|| *self.decoder.lock().unwrap() = decoder)
    }
}

struct Loan {
    owner: Arc<Mutex<Option<Cell>>>,
    cell: Option<Cell>,
    end: usize,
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
    peer: SocketAddr,
    request: Box<[u8]>,
    media: &'static str,
}

#[cfg(feature = "prepare")]
pub fn compile_read(
    input: &clinkz_wot_planning::host_read::ReadForm<'_>,
) -> CoreResult<UdpReadProgram> {
    let (peer, path) = super::parse_target(input.target).map_err(|_| unsupported())?;
    let facts = input
        .document
        .form_facts(input.forms.name(), input.form_index)
        .ok_or_else(unsupported)?;
    let primary = input
        .contract()
        .responses()
        .get(ResponseSelection::Primary)
        .unwrap();
    let media = match primary.content_type.as_ref() {
        "application/json" => "application/json",
        "application/json; charset=utf-8" => "application/json; charset=utf-8",
        _ => return Err(unsupported()),
    };
    if !peer.is_ipv4()
        || !peer.ip().is_loopback()
        || peer.port() == 0
        || facts.content_coding.is_some()
        || facts.subprotocol.is_some_and(|p| p != CONVENTION)
        || !input.contract().responses().additional().is_empty()
        || !matches!(
            input.contract().schema(ResponseSelection::Primary),
            Some(PreparedSchema::Type(ValueType::Integer) | PreparedSchema::Integer { .. })
        )
    {
        return Err(unsupported());
    }
    let mut request = Vec::new();
    request
        .try_reserve_exact(path.len() + 7)
        .map_err(|_| pressure(ErrorPhase::Prepare, "UDP program backing unavailable"))?;
    request.extend_from_slice(b"READ /");
    request.extend_from_slice(path.as_bytes());
    request.push(b'\n');
    Ok(UdpReadProgram {
        peer,
        request: request.into_boxed_slice(),
        media,
    })
}

#[cfg(feature = "prepare")]
pub fn provider(id: &'static str) -> clinkz_wot_planning::host_read::ReadProvider {
    clinkz_wot_planning::host_read::ReadProvider::new(id, "linkedudp", CONVENTION, compile_read)
}

impl NativePropertyRead for UdpReadProgram {
    type Worker = UdpReadWorker;

    fn qualify(
        &self,
        worker: &UdpReadWorker,
        contract: &ReadContract,
    ) -> CoreResult<Option<WorkerStamp>> {
        let (_, stamp) = worker.ready.check(|| {
            let decoder = *worker.decoder.lock().unwrap();
            if worker.reactor.is_none()
                || !worker.local.is_ipv4()
                || matches!(decoder.layout, Decoder::SameExclusiveCell)
                || self.media.len() > decoder.media_bytes
                || !contract.responses().additional().is_empty()
                || contract
                    .responses()
                    .get(ResponseSelection::Primary)
                    .is_none_or(|r| r.content_type.as_ref() != self.media)
                || !matches!(
                    contract.schema(ResponseSelection::Primary),
                    Some(PreparedSchema::Type(ValueType::Integer) | PreparedSchema::Integer { .. })
                )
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
        contract: &'a ReadContract,
        call: &'a ReadCall<'_>,
    ) -> CoreResult<ReadFuture<'a>> {
        let exchange =
            async move {
                let cell =
                    worker.cell.lock().unwrap().take().ok_or_else(|| {
                        pressure(ErrorPhase::Binding, "UDP receive cell is occupied")
                    })?;
                let mut loan = try_box(Loan {
                    owner: worker.cell.clone(),
                    cell: Some(cell),
                    end: 0,
                })
                .map_err(|_| pressure(ErrorPhase::Binding, "UDP loan backing unavailable"))?;
                let nonce = NONCE
                    .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
                    .map_err(|_| {
                        CoreError::Lifecycle(context(
                            ErrorPhase::Binding,
                            "UDP request nonces exhausted",
                        ))
                    })?
                    .to_be_bytes();
                let socket = {
                    let _permit = call.authorize_send()?;
                    let socket = RawSocket::bind(worker.local).map_err(|_| io_error())?;
                    socket.set_nonblocking(true).map_err(|_| io_error())?;
                    socket.connect(self.peer).map_err(|_| io_error())?;
                    let _reactor = worker
                        .reactor
                        .as_ref()
                        .ok_or_else(incompatible)?
                        .handle()
                        .enter();
                    UdpSocket::from_std(socket).map_err(|_| io_error())?
                };
                let mut request = [0; TOKEN + 247];
                request[..TOKEN].copy_from_slice(&nonce);
                request[TOKEN..TOKEN + self.request.len()].copy_from_slice(&self.request);
                let request = &request[..TOKEN + self.request.len()];
                let layout = loop {
                    socket.writable().await.map_err(|_| io_error())?;
                    let permit = call.authorize_send()?;
                    let layout = worker.decoder.lock().unwrap().layout;
                    match socket.try_send(request) {
                        Ok(n) if n == request.len() => {
                            permit.mark_effect();
                            break layout;
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                        _ => return Err(io_error()),
                    }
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
                let schema = contract
                    .schema(ResponseSelection::Primary)
                    .ok_or_else(incompatible)?;
                match layout {
                    Decoder::FromLoan => {
                        clinkz_wot_codec_json::validate_json(schema, loan.as_ref().as_ref())?
                    }
                    Decoder::DisjointScratch => {
                        let mut scratch = [0; BODY];
                        let value = &mut scratch[..loan.as_ref().as_ref().len()];
                        value.copy_from_slice(loan.as_ref().as_ref());
                        clinkz_wot_codec_json::validate_json(schema, value)?;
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
