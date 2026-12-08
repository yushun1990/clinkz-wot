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
use std::future::poll_fn;

#[cfg(feature = "prepare")]
use clinkz_wot_planning::host_read::{ReadForm, ReadProvider};

/// An independently supplied cleartext IP client. The reactor is checked
/// during provisioning without connecting to a peer. One native exchange
/// at a time owns this lane; transferred results do not occupy it.
pub struct HttpReadWorker {
    reactor: tokio::runtime::Handle,
    busy: AtomicBool,
}

impl HttpReadWorker {
    pub fn current() -> CoreResult<Self> {
        Ok(Self {
            reactor: transport::runtime()?,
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
        _: &HttpReadWorker,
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
                    .is_none_or(|schema| minimum_json_bytes(schema) > BODY)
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
            ));
            let response = poll_fn(|cx| {
                allowance.store(4096, Ordering::Relaxed);
                let _reactor = worker.reactor.enter();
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

/// An inexpensive lower bound, not a reservation or a size promise.
fn minimum_json_bytes(schema: &PreparedSchema) -> u64 {
    match schema {
        PreparedSchema::Type(ValueType::Null | ValueType::Boolean) => 4,
        PreparedSchema::Type(ValueType::String | ValueType::Array | ValueType::Object) => 2,
        PreparedSchema::String { min_length, .. } => 2 + u64::from(min_length.unwrap_or(0)),
        PreparedSchema::Object(object) => {
            let members = object.properties().iter().filter(|member| member.required);
            let count = members.clone().count() as u64;
            2 + count.saturating_sub(1)
                + members
                    .map(|member| {
                        // UTF-8 key bytes, quotes and colon. Escaping can only add bytes.
                        member.name.len() as u64 + 3 + minimum_json_bytes(&member.schema)
                    })
                    .sum::<u64>()
        }
        _ => 1,
    }
}
