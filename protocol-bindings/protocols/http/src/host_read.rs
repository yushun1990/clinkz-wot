//! Direct HTTP/IP Read on the native async-io reactor. Preparation
//! and execution share native lowering, framing, response rules and codec
//! with other HTTP callers.
use super::*;
use clinkz_wot_core::{
    artifact::try_box,
    data_schema::{PreparedSchema, ValueType},
    host_read::{
        NativePropertyRead, ReadCall, ReadContract, ReadFuture, ReadValue, WorkerStamp, pressure,
    },
};
use std::future::poll_fn;

#[cfg(feature = "prepare")]
use clinkz_wot_planning::host_read::{ReadBinding, ReadForm, ReadProvider};

/// Default decoded response body limit, per Read.
pub const DEFAULT_READ_BODY_BYTES: usize = 64 * 1024;

/// An independently supplied cleartext IP client. One native exchange owns
/// this lane at a time. The checked reactor stays live with the worker.
pub struct HttpReadWorker {
    receive: transport::ReceiveLimits,
    busy: AtomicBool,
}

impl HttpReadWorker {
    pub fn new() -> CoreResult<Self> {
        Self::with_body_limit(DEFAULT_READ_BODY_BYTES)
    }

    /// Maximum decoded bytes per response. Zero and limits whose framing
    /// allowance overflows refuse. The selected limit and the prepared schema
    /// bound synchronous JSON work at handoff.
    pub fn with_body_limit(max_body_bytes: usize) -> CoreResult<Self> {
        let receive = transport::ReceiveLimits::for_read(max_body_bytes)?;
        // Register an unconnected socket. The process-wide native reactor
        // drives readiness independently of any application task executor.
        let probe = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None)
            .and_then(|socket| async_io::Async::new(std::net::TcpStream::from(socket)))
            .map_err(|_| error(603, "HTTP Read reactor unavailable"))?;
        drop(probe);
        Ok(Self {
            receive,
            busy: AtomicBool::new(false),
        })
    }
}

/// Configure the ordinary HTTP/IP Read capability once for a Servient.
#[cfg(feature = "prepare")]
pub fn client() -> CoreResult<ReadBinding> {
    Ok(HttpReadWorker::new()?.into_binding())
}

#[cfg(feature = "prepare")]
impl HttpReadWorker {
    pub fn into_binding(self) -> ReadBinding {
        ReadBinding::new(
            "http",
            "http",
            "wot-http-property",
            compile_read,
            Arc::new(self),
        )
    }
}

pub struct HttpReadProgram {
    target: Target,
    instructions: HttpArtifact,
}

/// Direct lowering. Use the same native semantics as the finite HTTP client,
/// without creating a compiler registration, cursor, plan or artifact envelope.
#[cfg(feature = "prepare")]
pub fn compile_read(input: &ReadForm<'_>) -> CoreResult<HttpReadProgram> {
    if !input
        .security
        .contains(&clinkz_wot_core::security::SecurityRequirement::NoSec)
    {
        return Err(compiler::unsupported());
    }
    let target = Target::parse(input.target).map_err(|_| compiler::unsupported())?;
    let property = input.forms.name();
    let owner = clinkz_wot_td::semantic::FormOwner::Property(property);
    let form = input
        .document
        .form(owner, input.form_index)
        .ok_or_else(compiler::unsupported)?;
    let instructions =
        HttpCompiler::compile_anonymous_read(clinkz_wot_planning::ResolvedBindingInput {
            selected_security: None,
            operation: clinkz_wot_td::data_type::Operation::ReadProperty,
            owner,
            property,
            form_index: input.form_index,
            target: input.target,
            content_type: Some(form.content_type),
            subprotocol: form.subprotocol,
            document: input.document,
        })?;
    Ok(HttpReadProgram {
        target,
        instructions,
    })
}

#[cfg(feature = "prepare")]
pub fn read_provider(id: clinkz_wot_core::host_read::ReadProviderId) -> ReadProvider {
    ReadProvider::new(id, "http", "wot-http-property", compile_read)
}

impl NativePropertyRead for HttpReadProgram {
    type Worker = HttpReadWorker;

    fn qualify(
        &self,
        worker: &HttpReadWorker,
        contract: &ReadContract,
    ) -> CoreResult<Option<WorkerStamp>> {
        let responses = self.instructions.responses;
        if !responses.matches_alternatives(contract.responses(), true)
            || contract.responses().iter().enumerate().any(|(i, _)| {
                let selection = if i == 0 {
                    ResponseSelection::Primary
                } else {
                    ResponseSelection::Additional((i - 1) as u16)
                };
                contract
                    .schema(selection)
                    .is_none_or(|schema| required_json_bytes(schema) > worker.receive.body as u64)
            })
        {
            return Err(CoreError::UnsupportedOperation(
                clinkz_wot_core::host_read::context(
                    ErrorPhase::Readiness,
                    "HTTP worker cannot present a declared response",
                ),
            ));
        }
        Ok(None)
    }

    fn read<'a>(
        &'a self,
        worker: &'a HttpReadWorker,
        contract: &'a ReadContract,
        call: &'a ReadCall<'_>,
    ) -> CoreResult<ReadFuture<'a>> {
        let read = async move {
            worker
                .busy
                .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
                .map_err(|_| pressure(ErrorPhase::Binding, "HTTP client lane is busy"))?;
            let _lane = Lane(&worker.busy);
            let allowance = Arc::new(AtomicUsize::new(0));
            let mut native = std::pin::pin!(transport::exchange_read(
                self.target.clone(),
                self.instructions,
                allowance.clone(),
                call,
                worker.receive,
            ));
            let response = poll_fn(|cx| {
                allowance.store(transport::IO_BYTES_PER_POLL, Ordering::Relaxed);
                native.as_mut().poll(cx)
            })
            .await?;
            let schema = contract
                .schema(response.selection)
                .ok_or_else(|| error(609, "HTTP response has no admitted value role"))?;
            producer_validation::validate_json(schema, &response.body)?;
            Ok(ReadValue::owned(response.body, response.media))
        };
        let read = try_box(read)
            .map_err(|_| pressure(ErrorPhase::Binding, "HTTP exchange backing unavailable"))?;
        Ok(Box::into_pin(read))
    }
}

struct Lane<'a>(&'a AtomicBool);
impl Drop for Lane<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Lower bound from mandatory JSON syntax and constrained scalar values.
/// Only an excess proves incompatibility with this specific receiver.
fn required_json_bytes(schema: &PreparedSchema) -> u64 {
    match schema {
        PreparedSchema::Object(object) => {
            let mut size = 2; // braces
            for (index, field) in object
                .properties()
                .iter()
                .filter(|field| field.required)
                .enumerate()
            {
                // Escaping can increase the number of bytes required for a name.
                size += u64::from(index > 0)
                    + 3
                    + field.name.len() as u64
                    + required_json_bytes(&field.schema);
            }
            size
        }
        PreparedSchema::Type(ValueType::Null | ValueType::Boolean) => 4,
        PreparedSchema::Type(ValueType::String | ValueType::Array | ValueType::Object) => 2,
        PreparedSchema::String { min_length, .. } => 2 + u64::from(min_length.unwrap_or(0)),
        PreparedSchema::Integer {
            minimum: Some(value),
            maximum: Some(maximum),
            ..
        } if value == maximum && *value != 0 => {
            // A fixed integer can use decimal or exponent notation. Only
            // trailing zeroes can be omitted from its significant digits.
            let magnitude = value.unsigned_abs();
            let decimal = magnitude.ilog10() + 1;
            let mut significant = magnitude;
            while significant.is_multiple_of(10) {
                significant /= 10;
            }
            let digits = significant.ilog10() + 1;
            let trailing = decimal - digits;
            let length = if trailing > 0 {
                decimal.min(digits + 2 + trailing.ilog10()) // digits, 'e', exponent
            } else {
                decimal
            };
            u64::from(length) + u64::from(*value < 0)
        }
        _ => 1,
    }
}
