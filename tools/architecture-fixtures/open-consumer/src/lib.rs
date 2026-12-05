//! Independently authored datagram finite Binding, with an owned byte-by-byte
//! compiler. Its native protocol is `READ /path\n` -> one JSON integer datagram.
//! Synchronous Actions add `INVOKE /path [integer]\n` and an optional result.
//! The Event transports also build in runtime-only compositions.
//! Only optional preparation imports TD/Planning.
pub mod event;

use clinkz_wot_core::{consumer::*, *};
#[cfg(feature = "prepare")]
use clinkz_wot_foundation::{WorkBudget, WorkClass};
use std::{
    net::{SocketAddr, UdpSocket},
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    task::{Context, Poll},
};

const FORMAT: BindingArtifactCompatibility =
    BindingArtifactCompatibility::new(*b"external-udp-v03");
#[derive(Default)]
pub struct Probe {
    pub require_companion_post: AtomicBool,
    pub review_bank:
        std::sync::Mutex<Option<Arc<clinkz_wot_core::host_accounts::HostResourceAccounts>>>,
    pub review_data_backing: Vec<u8>,
    pub review_drop_charge: AtomicUsize,
    pub ports: std::sync::Mutex<Vec<SocketAddr>>,
    pub bounds: AtomicUsize,
    pub starts: AtomicUsize,
    pub steps: AtomicUsize,
    pub aborts: AtomicUsize,
    pub programs: AtomicUsize,
    pub compiler_drops: AtomicUsize,
    pub step_failure: AtomicBool,
    pub invalid_artifact: AtomicBool,
    pub stall_compiler: AtomicBool,
    pub short_compile_budget: AtomicBool,
    pub native: AtomicUsize,
    pub calls: AtomicUsize,
    pub validates: AtomicUsize,
    pub changed: AtomicBool,
    pub denied: AtomicBool,
    pub data_lost: ConsumerAvailabilityState,
    pub transfer_once: AtomicBool,
    pub late_on_cancel: AtomicBool,
    pub fail_close: AtomicBool,
    pub pending_close: AtomicUsize,
    #[cfg(feature = "prepare")]
    pub observed_inputs: std::sync::Mutex<Vec<ObservedCompilerInput>>,
}

#[cfg(feature = "prepare")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservedCompilerInput {
    pub operation: Operation,
    pub form_index: u32,
    pub target: String,
    pub related_targets: Vec<(u32, String)>,
    pub related_http_methods: Vec<(u32, Option<String>)>,
    pub has_input: bool,
    pub has_output: bool,
    pub has_uri_variables: bool,
    pub additional_response_count: usize,
}
pub fn configuration() -> ConsumerBindingConfiguration {
    ConsumerBindingConfiguration::for_semantic_host(
        256,
        BindingConfigurationDigest::new([179; 32]),
        FORMAT,
        1024,
        1024,
        16,
    )
    .unwrap()
}
pub struct Program {
    operation: Operation,
    address: SocketAddr,
    request: Vec<u8>,
    probe: Arc<Probe>,
    write_schema: Option<Arc<collection::PropertyCollectionSchema>>,
}
impl Program {
    fn matches_target(&self, target: &str) -> bool {
        parse_target(target).is_ok_and(|(address, path)| {
            self.address == address
                && self
                    .request
                    .strip_prefix(request_prefix(self.operation))
                    .and_then(|request| request.strip_prefix(b"/"))
                    .and_then(|request| request.strip_suffix(b"\n"))
                    == Some(path.as_bytes())
        })
    }
}
impl Drop for Program {
    fn drop(&mut self) {
        if let Some(bank) = self.probe.review_bank.lock().unwrap().as_ref() {
            self.probe.review_drop_charge.store(
                bank.account(clinkz_wot_foundation::ResourceKind::BindingArtifactBytesGlobalMax)
                    .used() as usize,
                Ordering::Relaxed,
            );
        }
        self.probe.programs.fetch_add(1, Ordering::Relaxed);
    }
}
struct Client {
    probe: Arc<Probe>,
}
impl binding::ClientBinding for Client {
    fn qualification_revision(&self) -> u64 {
        0
    }

    fn supports_operation(&self, operation: Operation) -> bool {
        matches!(
            operation,
            Operation::ReadProperty
                | Operation::WriteProperty
                | Operation::InvokeAction
                | Operation::WriteMultipleProperties
        )
    }
    fn artifact_compatibility(&self) -> BindingArtifactCompatibility {
        FORMAT
    }
    fn consumer_configuration(&self) -> Option<ConsumerBindingConfiguration> {
        (!self.probe.changed.load(Ordering::Relaxed)).then(configuration)
    }
    fn qualify_finite(
        &self,
        definition: &ConsumerDefinition,
        _: &dyn ConsumerDataService,
        _: &dyn ConsumerAccessService,
    ) -> CoreResult<()> {
        let program = definition
            .artifact()
            .try_payload::<Program>(FORMAT)
            .ok_or_else(invalid)?;
        let schemas = definition.content().schemas();
        let write_schema = match schemas {
            ConsumerFiniteSchemas::WriteMultipleProperties(schema) => Some(schema),
            _ => None,
        };
        if program.operation != definition.operation()
            || !program.matches_target(definition.target())
            || program.write_schema.as_deref() != write_schema
            || definition.content().security() != &security::SecurityRequirement::NOSEC
            || !definition
                .content()
                .responses()
                .is_none_or(|responses| responses.additional().is_empty())
        {
            return Err(invalid());
        }
        Ok(())
    }
    fn invoke(
        &self,
        request: OutboundRequest,
        artifact: &BindingArtifact<HostBindingArtifact>,
    ) -> Result<
        HostBindingCallBox<CoreResult<InteractionOutput>>,
        BindingInputRejection<OutboundRequest>,
    > {
        let Some(program) = artifact.try_payload::<Program>(FORMAT) else {
            return Err(reject(request));
        };
        if request.operation() != program.operation
            || request
                .destination()
                .is_none_or(|target| !program.matches_target(target))
            || request.security().is_some()
        {
            return Err(reject(request));
        }
        let mut bytes = Vec::new();
        let input_len = request.input().map_or(0, |p| p.body.len() + 1);
        if bytes
            .try_reserve_exact(program.request.len() + input_len)
            .is_err()
        {
            return Err(reject(request));
        }
        bytes.extend_from_slice(&program.request);
        if let Some(input) = request.input() {
            bytes.pop(); // replace the prepared newline with this call's input
            bytes.push(b' ');
            bytes.extend_from_slice(&input.body);
            bytes.push(b'\n');
        }
        let selected = (
            request.binding_id(),
            request.binding_generation(),
            request.plan_id(),
        );
        let call = Call {
            selected,
            request: Some(request),
            address: program.address,
            bytes,
            socket: None,
            sent: false,
            probe: self.probe.clone(),
            write_schema: program.write_schema.clone(),
        };
        HostBindingCallBox::try_new(call).map_err(|mut call| reject(call.request.take().unwrap()))
    }
}
pub struct Call {
    selected: (BindingId, BindingGeneration, PlanId),
    request: Option<OutboundRequest>,
    address: SocketAddr,
    bytes: Vec<u8>,
    socket: Option<UdpSocket>,
    sent: bool,
    probe: Arc<Probe>,
    write_schema: Option<Arc<collection::PropertyCollectionSchema>>,
}
impl Drop for Call {
    fn drop(&mut self) {
        drop(self.socket.take());
        self.probe.calls.fetch_add(1, Ordering::Relaxed);
    }
}
impl Call {
    fn result(&mut self) -> Poll<CoreResult<InteractionOutput>> {
        if self.socket.is_none() {
            self.probe.native.fetch_add(1, Ordering::Relaxed);
            let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
            socket.set_nonblocking(true).unwrap();
            self.probe
                .ports
                .lock()
                .unwrap()
                .push(socket.local_addr().unwrap());
            self.socket = Some(socket);
        }
        let socket = self.socket.as_ref().unwrap();
        if !self.sent {
            match socket.send_to(&self.bytes, self.address) {
                Ok(n) if n == self.bytes.len() => self.sent = true,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Poll::Pending,
                _ => return Poll::Ready(Err(invalid())),
            }
        }
        let mut bytes = [0u8; 1025];
        match socket.recv_from(&mut bytes) {
            Ok((n, source)) if source == self.address && n <= 1024 => {
                let (binding, generation, plan) = self.selected;
                let write = self.request.as_ref().unwrap().operation() == Operation::WriteProperty;
                if let Some(schema) = &self.write_schema {
                    let result = decode_write_report(schema, &bytes[..n]).and_then(|report| {
                        InteractionOutput::empty()
                            .try_with_metadata(
                                InteractionOutputMetadata::default()
                                    .with_property_write_report(report)
                                    .with_untrusted_binding_response(
                                        BindingResponseMetadata::primary(
                                            binding, generation, plan, 0,
                                        ),
                                    ),
                            )
                            .ok_or_else(invalid)
                    });
                    return Poll::Ready(result);
                }
                if write && &bytes[..n] != b"WRITTEN" {
                    return Poll::Ready(Err(invalid()));
                }
                let output = (if n == 0 || write {
                    InteractionOutput::empty()
                } else {
                    InteractionOutput::with_data(Payload::new(&bytes[..n], "application/json"))
                })
                .try_with_metadata(
                    InteractionOutputMetadata::default().with_untrusted_binding_response(
                        BindingResponseMetadata::primary(binding, generation, plan, 0),
                    ),
                )
                .unwrap();
                Poll::Ready(Ok(output))
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Poll::Pending,
            _ => Poll::Ready(Err(invalid())),
        }
    }
    fn cancel(&mut self) -> Poll<CoreResult<BindingCallSettlement<CoreResult<InteractionOutput>>>> {
        if self.probe.late_on_cancel.load(Ordering::Relaxed) {
            return self
                .result()
                .map(|r| Ok(BindingCallSettlement::Returned(r)));
        }
        if self.probe.fail_close.load(Ordering::Relaxed) {
            return Poll::Ready(Err(invalid()));
        }
        if self
            .probe
            .pending_close
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1))
            .is_ok()
        {
            return Poll::Pending;
        }
        drop(self.socket.take());
        Poll::Ready(Ok(BindingCallSettlement::Cancelled {
            retry_class: RetryClass::Never,
            disposition: BindingCancellationDisposition::Complete {
                successor: NoCleanupSuccessor,
            },
        }))
    }
}
impl HostBindingCall<CoreResult<InteractionOutput>> for Call {
    fn lifetime_footprint(&self) -> BindingLifetimeFootprint {
        let input = clinkz_wot_core::notification::notification_payload_backing(
            self.request.as_ref().and_then(OutboundRequest::input),
        )
        .unwrap_or(usize::MAX);
        BindingLifetimeFootprint::new(
            4 + u32::from(self.request.as_ref().is_some_and(|r| r.input().is_some())),
            (std::mem::size_of::<Self>() + self.bytes.capacity()).saturating_add(input) as u64,
        )
    }
    fn next_deadline(&self) -> Option<Deadline> {
        None
    }
    fn poll_result(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<CoreResult<InteractionOutput>> {
        self.result()
    }
    fn start_cancel(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
        _: CleanupPhaseContext,
    ) -> CoreResult<StartStatus<BindingCallSettlement<CoreResult<InteractionOutput>>>> {
        if self.probe.transfer_once.swap(false, Ordering::Relaxed) {
            let request = CleanupPhaseContext::bind_with_transfer_owner(
                CleanupReservation::new(
                    CleanupSlotId::new(
                        clinkz_wot_foundation::SlotIndex::new(1),
                        clinkz_wot_foundation::Generation::INITIAL,
                    ),
                    self.lifetime_footprint(),
                    0,
                ),
                CleanupSlotId::new(
                    clinkz_wot_foundation::SlotIndex::new(2),
                    clinkz_wot_foundation::Generation::INITIAL,
                ),
                CleanupOperation::CancelRequest,
                invalid(),
                Deadline::NONE,
            )
            .try_into_transfer_request()
            .unwrap();
            return Ok(StartStatus::Ready(BindingCallSettlement::Cancelled {
                retry_class: RetryClass::Never,
                disposition: BindingCancellationDisposition::TransferRequired(request),
            }));
        }
        match self.cancel() {
            Poll::Pending => Ok(StartStatus::Pending),
            Poll::Ready(result) => result.map(StartStatus::Ready),
        }
    }
    fn poll_cancel(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<CoreResult<BindingCallSettlement<CoreResult<InteractionOutput>>>> {
        self.cancel()
    }
}
fn parse_target(target: &str) -> CoreResult<(SocketAddr, &str)> {
    let (address, path) = target
        .strip_prefix("linkedudp://")
        .and_then(|s| s.split_once('/'))
        .ok_or_else(invalid)?;
    if path.len() > 240
        || path.contains(['{', '}'])
        || path.bytes().any(|b| !(33..=126).contains(&b))
    {
        return Err(invalid());
    }
    Ok((address.parse().map_err(|_| invalid())?, path))
}

fn request_prefix(operation: Operation) -> &'static [u8] {
    match operation {
        Operation::ReadProperty => b"READ ",
        Operation::WriteProperty => b"WRITE ",
        Operation::WriteMultipleProperties => b"GROUP ",
        _ => b"INVOKE ",
    }
}

pub fn execution_input(id: u16, probe: Arc<Probe>) -> ConsumerExecutionInput {
    ConsumerExecutionInput {
        execution: execution(id, probe.clone()),
        services: services(probe),
    }
}
pub fn execution(id: u16, probe: Arc<Probe>) -> HostConsumerBindingRegistration {
    let config = configuration();
    HostConsumerBindingRegistration::new(HostConsumerBindingRegistrationInput::new(
        BindingRegistrationIdentity::new(
            BindingId::new(u32::from(id)),
            BindingGeneration::INITIAL,
            config.configuration(),
            FORMAT,
            u32::from(id),
        ),
        Box::new(Client { probe }),
        BindingResourceDeclarations::new(
            BindingLifetimeFootprint::new(4, 1024),
            BindingLifetimeFootprint::new(16, 16384),
        )
        .with_transient(BindingTransientFootprint::new(2048)),
    ))
    .unwrap_or_else(|e| panic!("{:?}", e.error()))
}
struct Data(Option<Arc<Probe>>);
impl ConsumerDataService for Data {
    fn qualification_revision(&self) -> u64 {
        0
    }

    fn supports_property_write_selection(&self, _: &collection::PropertyCollectionSchema) -> bool {
        true
    }
    fn minimum_body_bytes(&self, body: ConsumerDataBody<'_>, media: &str) -> Option<u64> {
        if media != "application/json" {
            return None;
        }
        match body {
            ConsumerDataBody::Value(schema) if self.supports_schema(schema) => Some(1), // 0
            ConsumerDataBody::WriteSelection(_) => Some(2),                             // {}
            _ => None,
        }
    }
    fn validate_property_write_map(
        &self,
        schema: &collection::PropertyCollectionSchema,
        payload: &Payload,
    ) -> CoreResult<collection::PropertySelection> {
        if let Some(probe) = &self.0 {
            probe.validates.fetch_add(1, Ordering::Relaxed);
        }
        clinkz_wot_codec_json::validate_property_write_map(schema, payload)
    }
    fn content_type(&self) -> &str {
        "application/json"
    }
    fn policy(&self) -> ConsumerDataPolicy {
        ConsumerDataPolicy {
            retained_bytes: 64
                + self
                    .0
                    .as_ref()
                    .map_or(0, |probe| probe.review_data_backing.capacity())
                    as u64,
            temporary_bytes: 65_536,
            body_bytes: 1024,
            encoded_selection_bytes: 0,
            validation_work: 4096 * 40,
        }
    }
    fn supports_schema(&self, schema: &data_schema::PreparedSchema) -> bool {
        schema.is_type_only() && schema.accepts_kind(data_schema::ValueType::Integer)
    }
    fn availability(&self) -> ConsumerAvailability {
        self.0
            .as_ref()
            .map_or(ConsumerAvailability::AVAILABLE, |probe| {
                probe.data_lost.snapshot()
            })
    }
    fn validate(&self, schema: &data_schema::PreparedSchema, data: &Payload) -> CoreResult<()> {
        clinkz_wot_core::execution::ValueValidator::validate(self, schema, data.view())
    }
    fn action_validator(&self) -> Option<&dyn clinkz_wot_core::execution::ValueValidator> {
        Some(self)
    }
}
impl clinkz_wot_core::execution::ValueValidator for Data {
    fn content_type(&self) -> &str {
        ConsumerDataService::content_type(self)
    }
    fn supports(&self, schema: &data_schema::PreparedSchema) -> bool {
        self.supports_schema(schema)
    }
    fn body_bytes(&self) -> usize {
        self.policy().body_bytes as usize
    }
    fn available(&self) -> bool {
        ConsumerDataService::availability(self).is_available()
    }
    fn validate(
        &self,
        schema: &data_schema::PreparedSchema,
        data: PayloadView<'_>,
    ) -> CoreResult<()> {
        if let Some(probe) = &self.0 {
            probe.validates.fetch_add(1, Ordering::Relaxed);
        }
        if data.content_type != "application/json"
            || data.content_coding.is_some()
            || data.body.len() > 1024
            || !schema.is_type_only()
            || !schema.accepts_kind(data_schema::ValueType::Integer)
        {
            return Err(invalid());
        }
        clinkz_wot_codec_json::validate_json(schema, data.body)
    }
}
struct Access(Arc<Probe>);
impl ConsumerAccessService for Access {
    fn qualification_revision(&self) -> u64 {
        0
    }

    fn authorize_instance(
        &self,
        _consumer: &ConsumerInstanceRef,
        id: BindingRegistrationIdentity,
        target: &str,
        op: Operation,
    ) -> CoreResult<()> {
        self.authorize(id, target, op)
    }
    fn authorize(
        &self,
        id: BindingRegistrationIdentity,
        target: &str,
        op: Operation,
    ) -> CoreResult<()> {
        if self.0.denied.load(Ordering::Relaxed)
            || id.configuration() != configuration().configuration()
            || !matches!(
                op,
                Operation::ReadProperty
                    | Operation::WriteProperty
                    | Operation::InvokeAction
                    | Operation::WriteMultipleProperties
            )
            || !target.starts_with("linkedudp://127.0.0.1:")
        {
            return Err(invalid());
        }
        Ok(())
    }
    fn work(&self) -> u64 {
        2
    }
    fn retained_bytes(&self) -> u64 {
        64
    }
}
pub fn services(probe: Arc<Probe>) -> ConsumerServices {
    ConsumerServices {
        data: Arc::new(Data(Some(probe.clone()))),
        access: Arc::new(Access(probe)),
    }
}
fn reject(request: OutboundRequest) -> BindingInputRejection<OutboundRequest> {
    BindingInputRejection::new(request, BindingOperationalError::new(invalid()))
}

/// Test-native protocol: REPORT set completed not-applied [U|A|N] followed
/// by one opaque status (or x) per eligible member. This is not a WoT wire
/// standard. Its deliberately richer reply falsifies empty-write-only SPIs.
fn decode_write_report(
    schema: &collection::PropertyCollectionSchema,
    bytes: &[u8],
) -> CoreResult<collection::PropertyWriteReport> {
    use collection::*;
    let mut fields = std::str::from_utf8(bytes)
        .map_err(|_| invalid())?
        .split_ascii_whitespace();
    if fields.next() != Some("REPORT") {
        return Err(invalid());
    }
    let mut number = || {
        fields
            .next()
            .ok_or_else(invalid)?
            .parse::<u32>()
            .map_err(|_| invalid())
    };
    let selected = schema.selection_from_bits(number()?)?;
    let completed = number()?;
    let not_applied = number()?;
    let atomicity = match fields.next() {
        Some("U") => WriteAtomicity::Unspecified,
        Some("A") => WriteAtomicity::Atomic,
        Some("N") => WriteAtomicity::NonAtomic,
        _ => return Err(invalid()),
    };
    let mut report = PropertyWriteReport::try_new(selected, completed, not_applied, atomicity)?;
    for i in 0..schema.members().len() {
        let status = fields.next().ok_or_else(invalid)?;
        if status != "x" {
            report = report.with_native_status(i, status.parse().map_err(|_| invalid())?)?;
        }
    }
    if fields.next().is_some() {
        return Err(invalid());
    }
    Ok(report)
}

#[cfg(feature = "prepare")]
pub mod prepare {
    use super::*;
    use clinkz_wot_planning::{
        open_consumer::{ConsumerPreparationTarget, WireConvention},
        *,
    };
    pub const WIRE_CONVENTION: WireConvention = WireConvention::new("independent-udp-v1");
    pub struct Compiler {
        pub probe: Arc<Probe>,
        pub config: ConsumerBindingConfiguration,
        pub oversized_work: bool,
    }
    pub struct Cursor {
        operation: Operation,
        bytes: Vec<u8>,
        copied: usize,
        address: SocketAddr,
        write_schema: Option<Arc<collection::PropertyCollectionSchema>>,
    }
    impl Drop for Compiler {
        fn drop(&mut self) {
            self.probe.compiler_drops.fetch_add(1, Ordering::Relaxed);
        }
    }
    impl ConsumerCompiler for Compiler {
        const CONTRACT: ConsumerCompilerContract = ConsumerCompilerContract {
            inspection_work: 2,
            start_work: 2,
            step_work: 2,
            max_steps: 256,
            abort_work: 3,
            artifact_drop_work: 2,
            inspection_temporary_bytes: 64,
        };
        fn configuration(&self) -> ConsumerBindingConfiguration {
            self.config
        }
    }
    fn artifact_bytes(operation: Operation) -> u64 {
        if operation == Operation::WriteMultipleProperties {
            (std::mem::size_of::<Program>()
                + 256
                + clinkz_wot_core::collection::PropertyCollectionSchema::backing_bound()
                + std::mem::size_of::<clinkz_wot_core::collection::PropertyCollectionSchema>()
                + 32) as u64
        } else {
            512
        }
    }
    impl BindingCompilerExtension for Compiler {
        type Cursor = Cursor;
        type Artifact = Program;
        fn compatibility(&self) -> BindingArtifactCompatibility {
            FORMAT
        }
        fn bounds(&self, input: &BindingCompilerInput<'_>) -> CoreResult<BindingCompilerBounds> {
            self.probe.bounds.fetch_add(1, Ordering::Relaxed);
            if let Some(resolved) = input.resolved() {
                if self.probe.require_companion_post.load(Ordering::Relaxed) {
                    use clinkz_wot_td::semantic::SemanticValue;
                    let companion = resolved
                        .related_forms
                        .iter()
                        .find(|form| form.target.ends_with("/companion"))
                        .ok_or_else(|| CoreError::UnsupportedOperation(context()))?;
                    let method = resolved
                        .related_form_scope(companion.form_index)?
                        .and_then(|node| node.field("http://www.w3.org/2011/http#methodName"));
                    if !method
                        .is_some_and(|node| matches!(node.value(), SemanticValue::Text("POST")))
                    {
                        return Err(CoreError::UnsupportedOperation(context()));
                    }
                }
                self.probe
                    .observed_inputs
                    .lock()
                    .unwrap()
                    .push(ObservedCompilerInput {
                        operation: input.operation(),
                        form_index: resolved.form_index,
                        target: input.resolved_target().to_owned(),
                        related_targets: resolved
                            .related_forms
                            .iter()
                            .map(|f| (f.form_index, f.target.to_owned()))
                            .collect(),
                        related_http_methods: resolved
                            .related_forms
                            .iter()
                            .map(|f| {
                                let method = resolved
                                    .related_form_scope(f.form_index)
                                    .ok()
                                    .flatten()
                                    .and_then(|node| {
                                        node.field("http://www.w3.org/2011/http#methodName")
                                    })
                                    .and_then(|node| match node.value() {
                                        clinkz_wot_td::semantic::SemanticValue::Text(value) => {
                                            Some(value.to_owned())
                                        }
                                        _ => None,
                                    });
                                (f.form_index, method)
                            })
                            .collect(),
                        has_input: resolved.effective_roles.has_input,
                        has_output: resolved.effective_roles.has_output,
                        has_uri_variables: resolved.effective_roles.has_uri_variables,
                        additional_response_count: resolved
                            .effective_roles
                            .additional_response_count,
                    });
            }
            let target = input.resolved_target();
            if !matches!(
                input.operation(),
                Operation::ReadProperty
                    | Operation::WriteProperty
                    | Operation::InvokeAction
                    | Operation::WriteMultipleProperties
            ) || !target.starts_with("linkedudp://")
            {
                return Err(CoreError::UnsupportedOperation(context()));
            }
            parse_target(target)?;
            if input.operation() == Operation::WriteMultipleProperties {
                let resolved = input.resolved().ok_or_else(invalid)?;
                if resolved.owner != clinkz_wot_td::semantic::FormOwner::Thing
                    || resolved
                        .document
                        .collection_properties()
                        .ok_or_else(invalid)?
                        .count()
                        > 3
                {
                    return Err(invalid());
                }
            }
            if target.ends_with("/failure") {
                return Err(invalid());
            }
            Ok(BindingCompilerBounds::new(
                BindingArtifactFootprint::new(1, artifact_bytes(input.operation())),
                512,
                128,
                WorkBudget::new().with_remaining(
                    WorkClass::BindingPolls,
                    if self.oversized_work {
                        u64::MAX
                    } else if self.probe.short_compile_budget.load(Ordering::Relaxed) {
                        2
                    } else {
                        512
                    },
                ),
            ))
        }
        fn start(&self, input: &BindingCompilerInput<'_>) -> CoreResult<Cursor> {
            self.probe.starts.fetch_add(1, Ordering::Relaxed);
            let mut bytes = Vec::new();
            bytes.try_reserve_exact(256).map_err(|_| busy())?;
            bytes.extend_from_slice(request_prefix(input.operation()));
            Ok(Cursor {
                operation: input.operation(),
                bytes,
                copied: 0,
                address: parse_target(input.resolved_target())?.0,
                write_schema: if input.operation() == Operation::WriteMultipleProperties {
                    Some(Arc::new(
                        clinkz_wot_planning::type_schema::prepare_writable_property_schema(
                            input.resolved().ok_or_else(invalid)?.document,
                        )?,
                    ))
                } else {
                    None
                },
            })
        }
        fn step(
            &self,
            input: &BindingCompilerInput<'_>,
            mut cursor: Cursor,
            budget: &mut WorkBudget,
        ) -> BindingCompilerStep<Cursor, Program> {
            if budget.consume(WorkClass::BindingPolls, 2).is_err() {
                return BindingCompilerStep::Pending(cursor);
            }
            self.probe.steps.fetch_add(1, Ordering::Relaxed);
            if self.probe.step_failure.load(Ordering::Relaxed) {
                return BindingCompilerStep::Failed(BindingCompilerFailure::new(invalid(), cursor));
            }
            if self.probe.stall_compiler.load(Ordering::Relaxed) {
                return BindingCompilerStep::Pending(cursor);
            }
            let target = input.resolved_target();
            let path = target
                .strip_prefix("linkedudp://")
                .unwrap()
                .split_once('/')
                .unwrap()
                .1
                .as_bytes();
            if cursor.copied == 0 {
                cursor.bytes.push(b'/');
            }
            if cursor.copied < path.len() {
                cursor.bytes.push(path[cursor.copied]);
                cursor.copied += 1;
                return BindingCompilerStep::Pending(cursor);
            }
            cursor.bytes.push(b'\n');
            let footprint = BindingArtifactFootprint::new(
                1,
                if self.probe.invalid_artifact.load(Ordering::Relaxed) {
                    artifact_bytes(cursor.operation) + 1
                } else {
                    (std::mem::size_of::<Program>()
                        + cursor.bytes.capacity()
                        + cursor.write_schema.as_ref().map_or(0, |s| {
                            s.retained_bytes()
                                + std::mem::size_of_val(s.as_ref())
                                + 2 * std::mem::size_of::<usize>()
                        })) as u64
                },
            );
            BindingCompilerStep::Complete(BindingCompilerOutput::new(BindingArtifact::new(
                FORMAT,
                footprint,
                Program {
                    operation: cursor.operation,
                    address: cursor.address,
                    request: cursor.bytes,
                    probe: self.probe.clone(),
                    write_schema: cursor.write_schema,
                },
            )))
        }
        fn abort(&self, _: Cursor) {
            self.probe.aborts.fetch_add(1, Ordering::Relaxed);
        }
    }
    pub fn target_with_compiler(
        id: u16,
        compiler: HostBindingCompilerRegistration,
    ) -> ConsumerPreparationTarget {
        ConsumerPreparationTarget::new(BindingId::new(u32::from(id)), compiler, |content, media| {
            content.security() == &clinkz_wot_core::security::SecurityRequirement::NOSEC
                && !content.uri_variables().is_dynamic()
                && content.responses().is_none_or(|responses| {
                    responses.additional().is_empty()
                        && (!content.schemas().has_output()
                            || responses
                                .get(ResponseSelection::Primary)
                                .is_some_and(|r| r.content_type.as_ref() == "application/json"))
                })
                && content.supports_data(&Data(None), media)
        })
        .with_convention(WIRE_CONVENTION)
    }

    pub fn preparation_target(id: u16, probe: Arc<Probe>) -> ConsumerPreparationTarget {
        let compiler = HostBindingCompilerRegistration::try_new_consumer_extension(Compiler {
            probe,
            config: configuration(),
            oversized_work: false,
        })
        .unwrap_or_else(|e| panic!("{:?}", e.error()));
        target_with_compiler(id, compiler)
    }

    pub fn registration(
        id: u16,
        probe: Arc<Probe>,
    ) -> (ConsumerPreparationTarget, ConsumerExecutionInput) {
        (
            preparation_target(id, probe.clone()),
            execution_input(id, probe),
        )
    }
}
