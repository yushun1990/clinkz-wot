//! Direct HTTP/IP Read on the native async-io reactor. Preparation
//! and execution share native lowering, framing, response rules and codec
//! with other HTTP callers.
use super::*;
use clinkz_wot_core::{
    artifact::try_box,
    data_schema::{PreparedSchema, ValueType},
    host_read::{NativePropertyRead, ReadCall, ReadFuture, ReadValue, WorkerStamp, pressure},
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
            .map_err(|_| {
                receive.resource_error(
                    603,
                    "HTTP Read reactor unavailable",
                    ResourceFailureDomain::DeploymentFailure,
                )
            })?;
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
    schemas: Vec<PreparedSchema>,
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
    let mut schemas = Vec::new();
    schemas
        .try_reserve_exact(input.responses().len())
        .map_err(|_| pressure(ErrorPhase::Prepare, "HTTP Read schema backing unavailable"))?;
    for response in input.responses() {
        schemas.push(clinkz_wot_planning::type_schema::prepare_schema(
            response.schema,
        )?);
    }
    Ok(HttpReadProgram {
        target,
        instructions,
        schemas,
    })
}

#[cfg(feature = "prepare")]
pub fn read_provider(id: clinkz_wot_core::host_read::ReadProviderId) -> ReadProvider {
    ReadProvider::new(id, "http", "wot-http-property", compile_read)
}

impl NativePropertyRead for HttpReadProgram {
    type Worker = HttpReadWorker;

    fn qualify(&self, worker: &HttpReadWorker) -> CoreResult<Option<WorkerStamp>> {
        for schema in &self.schemas {
            let minimum = required_json_bytes(schema).ok_or_else(|| {
                CoreError::UnsupportedOperation(clinkz_wot_core::host_read::context(
                    ErrorPhase::Readiness,
                    "HTTP response schema admits no required JSON value",
                ))
            })?;
            if minimum > worker.receive.body as u64 {
                return Err(CoreError::UnsupportedOperation(
                    worker.receive.size_context(
                        ErrorPhase::Readiness,
                        608,
                        "body",
                        worker.receive.body,
                        minimum,
                    ),
                ));
            }
        }
        Ok(None)
    }

    fn read<'a>(
        &'a self,
        worker: &'a HttpReadWorker,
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
            let schema = match response.selection {
                ResponseSelection::Primary => self.schemas.first(),
                ResponseSelection::Additional(i) => self.schemas.get(usize::from(i) + 1),
                _ => None,
            }
            .ok_or_else(|| {
                CoreError::Validation(clinkz_wot_core::host_read::context(
                    ErrorPhase::Delivery,
                    "HTTP response has no admitted value role",
                ))
            })?;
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

/// A lower bound from mandatory JSON syntax and constrained scalar values.
/// None denotes a required integer range with no members.
fn required_json_bytes(schema: &PreparedSchema) -> Option<u64> {
    Some(match schema {
        PreparedSchema::Object(object) => {
            let mut size = 2; // braces
            for (index, field) in object
                .properties()
                .iter()
                .filter(|field| field.required)
                .enumerate()
            {
                let name_bytes = field
                    .name
                    .bytes()
                    .map(|byte| match byte {
                        b'"' | b'\\' | 8 | 9 | 10 | 12 | 13 => 2u64,
                        0..=31 => 6,
                        _ => 1,
                    })
                    .sum::<u64>();
                size += u64::from(index > 0) + 3 + name_bytes + required_json_bytes(&field.schema)?;
            }
            size
        }
        PreparedSchema::Type(ValueType::Null | ValueType::Boolean) => 4,
        PreparedSchema::Type(ValueType::String | ValueType::Array | ValueType::Object) => 2,
        PreparedSchema::String { min_length, .. } => 2 + u64::from(min_length.unwrap_or(0)),
        PreparedSchema::Integer { .. } | PreparedSchema::Type(ValueType::Integer) => {
            match schema.integer_bounds()? {
                (Some(lo), hi) if lo > 0 => integer_bytes(lo as u64, hi.map(|n| n as u64)),
                (lo, Some(hi)) if hi < 0 => {
                    1 + integer_bytes((-hi) as u64, lo.map(|n| (-n) as u64))
                }
                _ => 1, // zero is admissible
            }
        }
        _ => 1,
    })
}

fn integer_bytes(mut nearest: u64, mut farthest: Option<u64>) -> u64 {
    let digits = |n: u64| n.ilog10() + 1;
    let mut bytes = digits(nearest);
    // For each power of ten, round the bounds inward to get the range
    // of legal integer mantissas. A decimal point cannot save bytes for
    // an integer. Stop after at most 19 shifts, or at the size of "1e3".
    let mut exponent = 0;
    while nearest > 1 && bytes > 3 {
        exponent += 1;
        nearest = nearest.div_ceil(10);
        farthest = farthest.map(|n| n / 10);
        if farthest.is_some_and(|end| nearest > end) {
            break;
        }
        bytes = bytes.min(digits(nearest) + 1 + digits(exponent));
    }
    u64::from(bytes)
}
