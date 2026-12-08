//! Direct HTTP/IP Read on the application's Tokio I/O reactor. Preparation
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
use clinkz_wot_host_tokio::TokioDriver;
use std::future::poll_fn;

#[cfg(feature = "prepare")]
use clinkz_wot_planning::host_read::{ReadForm, ReadProvider};

/// Default decoded response body limit, per Read.
pub const DEFAULT_READ_BODY_BYTES: usize = 64 * 1024;
/// Largest configured body for this synchronous JSON validation profile.
pub const MAX_READ_BODY_BYTES: usize = 256 * 1024;

/// An independently supplied cleartext IP client. One native exchange owns
/// this lane at a time. The checked reactor stays live with the worker.
pub struct HttpReadWorker {
    reactor: TokioDriver,
    receive: transport::ReceiveLimits,
    busy: AtomicBool,
}

impl HttpReadWorker {
    pub fn new(reactor: TokioDriver) -> CoreResult<Self> {
        Self::with_body_limit(reactor, DEFAULT_READ_BODY_BYTES)
    }

    /// Configure a per-response decoded limit in bytes. Values from one
    /// through MAX_READ_BODY_BYTES are supported. Ingress also bounds the
    /// response's wire bytes including framing.
    pub fn with_body_limit(reactor: TokioDriver, max_body_bytes: usize) -> CoreResult<Self> {
        if !(1..=MAX_READ_BODY_BYTES).contains(&max_body_bytes) {
            return Err(CoreError::Validation(clinkz_wot_core::host_read::context(
                ErrorPhase::Readiness,
                "HTTP Read body limit is outside the supported range",
            )));
        }
        {
            let _entered = reactor.handle().enter();
            transport::runtime()?;
        }
        Ok(Self {
            reactor,
            receive: transport::ReceiveLimits::for_read(max_body_bytes),
            busy: AtomicBool::new(false),
        })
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
                    .is_none_or(|schema| excluded_by_body_limit(schema, worker.receive.body))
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
                let _reactor = worker.reactor.handle().enter();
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

/// Reject a few directly provable contradictions for this receiver. Flat
/// object members with declared string widths or fixed numeric values have
/// some unavoidable lexical bytes. Unknowns are left to the Read.
fn excluded_by_body_limit(schema: &PreparedSchema, cap: usize) -> bool {
    let required = match schema {
        PreparedSchema::Object(object) => {
            let fields = object.properties().iter().filter(|field| field.required);
            let separators = fields.clone().count().saturating_sub(1) as u64;
            2 + separators
                + fields
                    .map(|field| {
                        // Quotes and a colon are required, and escaping never uses
                        // fewer bytes than the name's UTF-8 representation.
                        field.name.len() as u64 + 3 + unavoidable_scalar_bytes(&field.schema)
                    })
                    .sum::<u64>()
        }
        _ => unavoidable_scalar_bytes(schema),
    };
    required > cap as u64
}

fn unavoidable_scalar_bytes(schema: &PreparedSchema) -> u64 {
    match schema {
        PreparedSchema::Type(ValueType::Null | ValueType::Boolean) => 4,
        PreparedSchema::Type(ValueType::String | ValueType::Array | ValueType::Object)
        | PreparedSchema::Object(_) => 2,
        PreparedSchema::String { min_length, .. } => 2 + u64::from(min_length.unwrap_or(0)),
        PreparedSchema::Integer {
            minimum: Some(value),
            maximum: Some(maximum),
            ..
        } if value == maximum && *value != 0 => {
            // Decimal or exponent notation still has to spell the significant
            // digits of a fixed integer. Trailing zeroes need not be literal.
            let mut digits = value.unsigned_abs();
            while digits % 10 == 0 {
                digits /= 10;
            }
            1 + u64::from(digits.ilog10()) + u64::from(*value < 0)
        }
        _ => 1,
    }
}
