//! Ordinary public Host Consumer façade under ADR-0026.
//!
//! Composes shared TD semantics, complete-interface Preparation, actual-worker
//! qualification, call-ceiling feasibility checking, and atomic scoped
//! registration under one coherent owner. Source-free execution remains
//! independent in `clinkz-wot-servient-finite`.
use alloc::{sync::Arc, vec::Vec};
use clinkz_wot_core::{
    BindingId, CoreError, CoreResult, ErrorContext, ErrorPhase, Operation, RetryClass,
    consumer::{
        ConsumerDefinition, ConsumerExecutionInput, ConsumerExecutionRegistry,
        MAX_CONSUMER_WORKERS, invalid,
    },
    host_accounts::HostResourceAccounts,
    thing::AffordanceTarget,
};
use clinkz_wot_foundation::{
    GatewayDefaultV1, ResourceKind, ResourceLimits, StaticResourceProfile,
};
use clinkz_wot_planning::open_consumer::ConsumerRegistry;
pub use clinkz_wot_planning::open_consumer::{
    ConsumerPreparationCapacity, ConsumerPreparationError, ConsumerPreparationLimits,
    ConsumerPreparationTarget, ConsumerQualification, ConsumerSelectionPolicy, ConsumerSelector,
    ConsumerSupport, ConsumerSupportReport, ConsumerUnsupported, FormSite, PreparedConsumer,
    PreparedConsumerInterface, SemanticLimit, WireConvention,
};
pub use clinkz_wot_servient_finite::consumer::*;
use clinkz_wot_td::{ValidatedThingInvalidKind, data_type::BaseUri, thing::Thing};

/// Paired static preparation target and actual execution registration for one
/// concrete protocol Binding in a [`ConsumerDeployment`].
pub struct ConsumerBindingEntry {
    pub preparation: ConsumerPreparationTarget,
    pub execution: ConsumerExecutionInput,
}

/// Deployment capabilities and optional soft provider preference supplied once
/// to construct a [`HostConsumer`].
#[derive(Default)]
pub struct ConsumerDeployment {
    entries: Vec<ConsumerBindingEntry>,
    prefer: Vec<BindingId>,
}

impl ConsumerDeployment {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add one concrete protocol Binding's preparation target and execution
    /// registration. Both must share the same [`BindingId`].
    pub fn with_binding(
        mut self,
        preparation: ConsumerPreparationTarget,
        execution: ConsumerExecutionInput,
    ) -> Self {
        self.entries.push(ConsumerBindingEntry {
            preparation,
            execution,
        });
        self
    }

    /// Convenience adapter for binding helpers that return a
    /// `(ConsumerPreparationTarget, ConsumerExecutionInput)` tuple.
    pub fn with_pair(self, pair: (ConsumerPreparationTarget, ConsumerExecutionInput)) -> Self {
        self.with_binding(pair.0, pair.1)
    }

    /// Set ordered soft provider preference (earliest wins). Soft preference
    /// applies only between competing providers declaring the same
    /// [`WireConvention`].
    pub fn with_preference(mut self, prefer: impl Into<Vec<BindingId>>) -> Self {
        self.prefer = prefer.into();
        self
    }
}

/// Per-consumer scope limits enforced directly by one [`HostConsumer`].
///
/// Each field has a single enforcing owner: `max_things` bounds this consumer's
/// scoped Thing registry, and `max_calls` bounds this consumer's finite call
/// slots. Aggregate memory, scratch, contiguous allocation, cleanup, and
/// shared call ceilings belong to a [`ConsumerResourcePool`] supplied via
/// [`HostConsumer::try_new_in_pool`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HostConsumerLimits {
    /// Maximum simultaneously admitted Things in this consumer's scope.
    pub max_things: usize,
    /// Maximum concurrent in-flight finite calls owned by this consumer.
    pub max_calls: usize,
}

impl Default for HostConsumerLimits {
    fn default() -> Self {
        Self {
            max_things: 32,
            max_calls: 32,
        }
    }
}

/// Aggregate capacity ceilings enforced by one [`ConsumerResourcePool`] across
/// all [`HostConsumer`] instances sharing that pool.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConsumerPoolLimits {
    /// Maximum aggregate live Engine backing bytes across pool participants.
    pub live_bytes: u64,
    /// Maximum aggregate temporary admission scratch bytes across the pool.
    pub temporary_bytes: u64,
    /// Maximum temporary admission scratch bytes held by one preparation or
    /// inspection operation.
    pub temporary_bytes_per_operation: u64,
    /// Largest permitted single contiguous allocation in bytes.
    pub largest_contiguous_allocation_bytes: u64,
    /// Maximum aggregate simultaneous cleanup items across pool participants.
    pub cleanup_items: u64,
    /// Maximum aggregate simultaneous cleanup backing bytes across pool
    /// participants.
    pub cleanup_bytes: u64,
    /// Aggregate concurrent in-flight calls across all pool participants.
    pub shared_calls: u64,
    /// Maximum aggregate response buffer bytes across in-flight calls.
    pub response_buffer_bytes: u64,
    /// Maximum binding poll temporary bytes per in-flight call.
    pub poll_temporary_bytes_per_call: u64,
    /// Maximum aggregate binding poll temporary bytes across all in-flight
    /// calls.
    pub poll_temporary_bytes: u64,
}

impl Default for ConsumerPoolLimits {
    fn default() -> Self {
        let g = GatewayDefaultV1::LIMITS;
        Self {
            live_bytes: g.get(ResourceKind::EngineLiveBytesGlobalMax).unwrap_or(0),
            temporary_bytes: g
                .get(ResourceKind::AdmissionTemporaryBytesGlobalMax)
                .unwrap_or(0),
            temporary_bytes_per_operation: g
                .get(ResourceKind::AdmissionTemporaryBytesPerOperationMax)
                .unwrap_or(0),
            largest_contiguous_allocation_bytes: g
                .get(ResourceKind::LargestContiguousAllocationBytesMax)
                .unwrap_or(0),
            cleanup_items: g.get(ResourceKind::CleanupItemsMax).unwrap_or(0),
            cleanup_bytes: g.get(ResourceKind::CleanupBytesMax).unwrap_or(0),
            shared_calls: g
                .get(ResourceKind::PendingHandlerCallsGlobalMax)
                .unwrap_or(0),
            response_buffer_bytes: g
                .get(ResourceKind::BindingResponseBufferBytesGlobalMax)
                .unwrap_or(0),
            poll_temporary_bytes_per_call: g
                .get(ResourceKind::BindingPollTemporaryBytesPerCallMax)
                .unwrap_or(0),
            poll_temporary_bytes: g
                .get(ResourceKind::BindingPollTemporaryBytesGlobalMax)
                .unwrap_or(0),
        }
    }
}

impl ConsumerPoolLimits {
    fn to_adapter_limits(self) -> ResourceLimits {
        GatewayDefaultV1::LIMITS
            .clone()
            .with_limit(
                ResourceKind::EngineLiveBytesGlobalMax,
                Some(self.live_bytes),
            )
            .with_limit(
                ResourceKind::AdmissionPeakLiveBytesGlobalMax,
                Some(self.live_bytes),
            )
            .with_limit(
                ResourceKind::PeakLiveBytesPerAdmissionMax,
                Some(self.live_bytes),
            )
            .with_limit(
                ResourceKind::AdmissionTemporaryBytesGlobalMax,
                Some(self.temporary_bytes),
            )
            .with_limit(
                ResourceKind::AdmissionTemporaryBytesPerOperationMax,
                Some(self.temporary_bytes_per_operation),
            )
            .with_limit(
                ResourceKind::LargestContiguousAllocationBytesMax,
                Some(self.largest_contiguous_allocation_bytes),
            )
            .with_limit(ResourceKind::CleanupItemsMax, Some(self.cleanup_items))
            .with_limit(ResourceKind::CleanupBytesMax, Some(self.cleanup_bytes))
            .with_limit(
                ResourceKind::PendingHandlerCallsGlobalMax,
                Some(self.shared_calls),
            )
            .with_limit(
                ResourceKind::BindingResponseBufferBytesGlobalMax,
                Some(self.response_buffer_bytes),
            )
            .with_limit(
                ResourceKind::BindingPollTemporaryBytesPerCallMax,
                Some(self.poll_temporary_bytes_per_call),
            )
            .with_limit(
                ResourceKind::BindingPollTemporaryBytesGlobalMax,
                Some(self.poll_temporary_bytes),
            )
    }
}

/// Shared Host resource pool enforcing one consistent set of aggregate
/// [`ConsumerPoolLimits`] across all [`HostConsumer`] instances constructed
/// inside it.
#[derive(Clone)]
pub struct ConsumerResourcePool {
    limits: ConsumerPoolLimits,
    bank: Arc<HostResourceAccounts>,
}

impl Default for ConsumerResourcePool {
    fn default() -> Self {
        Self::new(ConsumerPoolLimits::default())
    }
}

impl ConsumerResourcePool {
    /// Create a shared pool enforcing `limits` across all participating
    /// [`HostConsumer`] instances.
    pub fn new(limits: ConsumerPoolLimits) -> Self {
        let bank = Arc::new(HostResourceAccounts::new(&limits.to_adapter_limits()));
        Self { limits, bank }
    }

    /// Configured aggregate limits enforced by this pool.
    pub fn limits(&self) -> ConsumerPoolLimits {
        self.limits
    }

    /// Return a detached read-only usage observer for this pool.
    pub fn usage(&self) -> ConsumerResourceUsage {
        ConsumerResourceUsage {
            bank: self.bank.clone(),
        }
    }

    /// Share this pool with independent Preparation and Inspection callers.
    pub fn preparation_capacity(&self) -> ConsumerPreparationCapacity {
        ConsumerPreparationCapacity::in_host_pool(&self.bank)
    }
}

/// Measured quotas with an enforcing Consumer pool owner.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConsumerResource {
    LiveBytes,
    PreparationPeakLiveBytes,
    PreparationTemporaryBytes,
    CleanupItems,
    CleanupBytes,
    SharedCalls,
    ResponseBufferBytes,
    PollTemporaryBytes,
}

impl ConsumerResource {
    pub const ALL: [Self; 8] = [
        Self::LiveBytes,
        Self::PreparationPeakLiveBytes,
        Self::PreparationTemporaryBytes,
        Self::CleanupItems,
        Self::CleanupBytes,
        Self::SharedCalls,
        Self::ResponseBufferBytes,
        Self::PollTemporaryBytes,
    ];

    fn account(self) -> ResourceKind {
        match self {
            Self::LiveBytes => ResourceKind::EngineLiveBytesGlobalMax,
            Self::PreparationPeakLiveBytes => ResourceKind::AdmissionPeakLiveBytesGlobalMax,
            Self::PreparationTemporaryBytes => ResourceKind::AdmissionTemporaryBytesGlobalMax,
            Self::CleanupItems => ResourceKind::CleanupItemsMax,
            Self::CleanupBytes => ResourceKind::CleanupBytesMax,
            Self::SharedCalls => ResourceKind::PendingHandlerCallsGlobalMax,
            Self::ResponseBufferBytes => ResourceKind::BindingResponseBufferBytesGlobalMax,
            Self::PollTemporaryBytes => ResourceKind::BindingPollTemporaryBytesGlobalMax,
        }
    }
}

/// Read-only observation of live usage, peak usage, and configured ceilings
/// for a [`HostConsumer`] or [`ConsumerResourcePool`].
///
/// This observer intentionally exposes no reservation or mutation methods and
/// may outlive the observed [`HostConsumer`] to verify zero-leak teardown.
#[derive(Clone)]
pub struct ConsumerResourceUsage {
    bank: Arc<HostResourceAccounts>,
}

impl ConsumerResourceUsage {
    /// Currently live usage for `kind`.
    pub fn used(&self, kind: ConsumerResource) -> u64 {
        self.bank.account(kind.account()).used()
    }

    /// High-water peak usage observed for `kind`.
    pub fn peak(&self, kind: ConsumerResource) -> u64 {
        self.bank.account(kind.account()).peak()
    }

    /// Configured enforcing ceiling for `kind`.
    pub fn limit(&self, kind: ConsumerResource) -> u64 {
        self.bank.account(kind.account()).limit()
    }

    /// Returns `true` when every tracked resource account has zero live usage.
    pub fn all_zero(&self) -> bool {
        ConsumerResource::ALL
            .into_iter()
            .all(|kind| self.used(kind) == 0)
    }

    pub fn live_bytes_used(&self) -> u64 {
        self.used(ConsumerResource::LiveBytes)
    }

    pub fn live_bytes_peak(&self) -> u64 {
        self.peak(ConsumerResource::LiveBytes)
    }

    pub fn temporary_bytes_used(&self) -> u64 {
        self.used(ConsumerResource::PreparationTemporaryBytes)
    }

    pub fn temporary_bytes_peak(&self) -> u64 {
        self.peak(ConsumerResource::PreparationTemporaryBytes)
    }

    pub fn cleanup_items_used(&self) -> u64 {
        self.used(ConsumerResource::CleanupItems)
    }

    pub fn cleanup_items_peak(&self) -> u64 {
        self.peak(ConsumerResource::CleanupItems)
    }

    pub fn shared_calls_used(&self) -> u64 {
        self.used(ConsumerResource::SharedCalls)
    }

    pub fn shared_calls_peak(&self) -> u64 {
        self.peak(ConsumerResource::SharedCalls)
    }
}

/// Optional per-admission / per-inspection controls.
#[derive(Clone, Copy, Debug, Default)]
pub struct ConsumeOptions<'a> {
    /// Optional explicit scoped key override used by [`HostConsumer::consume_with`].
    /// When `None`, an identified TD uses `ConsumerKeySpec::PublicId(id)` and
    /// an anonymous TD receives an owner-allocated `ConsumerThingKey::Local(_)`
    /// without mutating the TD. `PublicId` must match the TD's described `id`;
    /// use `Alias` or `AllocateLocal` for provisioning names. Ignored by
    /// `prepare_with`, `inspect_with`, and `replace*`.
    pub key: Option<ConsumerKeySpec<'a>>,
    /// Optional strict Binding or Form pins.
    pub selector: ConsumerSelector,
    /// Optional soft preference override. When `None`, uses the deployment's
    /// configured preference; `Some(&[])` clears soft preference for this call.
    pub prefer: Option<&'a [BindingId]>,
    /// Optional external applicable document URI used to resolve relative Form
    /// `href` values when the TD omits `base`.
    pub document_uri: Option<&'a BaseUri>,
}

impl<'a> ConsumeOptions<'a> {
    pub const fn new() -> Self {
        Self {
            key: None,
            selector: ConsumerSelector {
                binding: None,
                form: None,
            },
            prefer: None,
            document_uri: None,
        }
    }

    pub const fn with_key(mut self, key: ConsumerKeySpec<'a>) -> Self {
        self.key = Some(key);
        self
    }

    pub const fn with_alias(mut self, alias: &'a str) -> Self {
        self.key = Some(ConsumerKeySpec::Alias(alias));
        self
    }

    pub const fn with_local_key(mut self) -> Self {
        self.key = Some(ConsumerKeySpec::AllocateLocal);
        self
    }

    pub const fn with_selector(mut self, selector: ConsumerSelector) -> Self {
        self.selector = selector;
        self
    }

    pub const fn with_preference(mut self, prefer: &'a [BindingId]) -> Self {
        self.prefer = Some(prefer);
        self
    }

    pub const fn with_document_uri(mut self, document_uri: &'a BaseUri) -> Self {
        self.document_uri = Some(document_uri);
        self
    }
}

/// Structured, located failure from [`HostConsumer`] admission, replacement, or
/// bounded inspection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConsumerAdmissionError {
    /// Shared individual-TD validation or URI resolution rejected the input.
    InvalidInput {
        site: Option<FormSite>,
        field: &'static str,
        form: Option<u32>,
        kind: ValidatedThingInvalidKind,
        core: CoreError,
    },
    /// The TD describes no executable operations.
    EmptyInterface { core: CoreError },
    /// A described semantic obligation has no completely supported realization.
    UnsupportedObligation {
        site: FormSite,
        operation: Operation,
        reason: ConsumerUnsupported,
        core: CoreError,
    },
    /// A Form could not be decided within the semantic loan's fixed bounds.
    SemanticLimit {
        site: FormSite,
        operation: Operation,
        form: u32,
        limit: SemanticLimit,
        core: CoreError,
    },
    /// A described semantic obligation is ambiguous on its first viable Form.
    AmbiguousObligation {
        site: FormSite,
        operation: Operation,
        form: u32,
        core: CoreError,
    },
    /// Static Preparation succeeded, but qualifying one or more prepared
    /// definitions against actual execution workers failed before commit.
    WorkerQualification {
        definition_index: Option<usize>,
        site: Option<FormSite>,
        operation: Option<Operation>,
        core: CoreError,
    },
    /// Atomic scoped registration failed (invalid/duplicate/mismatched key,
    /// owner closed, or Thing-slot capacity reached).
    Registration(CoreError),
    /// Resource ceiling, execution call-ceiling infeasibility, work budget,
    /// allocation, or cancellation halted the operation.
    Runtime(CoreError),
}

impl ConsumerAdmissionError {
    pub fn core_error(&self) -> &CoreError {
        match self {
            Self::InvalidInput { core, .. }
            | Self::EmptyInterface { core }
            | Self::UnsupportedObligation { core, .. }
            | Self::SemanticLimit { core, .. }
            | Self::AmbiguousObligation { core, .. }
            | Self::WorkerQualification { core, .. }
            | Self::Registration(core)
            | Self::Runtime(core) => core,
        }
    }

    pub fn into_core(self) -> CoreError {
        match self {
            Self::InvalidInput { core, .. }
            | Self::EmptyInterface { core }
            | Self::UnsupportedObligation { core, .. }
            | Self::SemanticLimit { core, .. }
            | Self::AmbiguousObligation { core, .. }
            | Self::WorkerQualification { core, .. }
            | Self::Registration(core)
            | Self::Runtime(core) => core,
        }
    }
}

impl From<ConsumerPreparationError> for ConsumerAdmissionError {
    fn from(error: ConsumerPreparationError) -> Self {
        match error {
            ConsumerPreparationError::InvalidInput {
                site,
                field,
                form,
                kind,
                core,
            } => Self::InvalidInput {
                site,
                field,
                form,
                kind,
                core,
            },
            ConsumerPreparationError::EmptyInterface { core } => Self::EmptyInterface { core },
            ConsumerPreparationError::UnsupportedObligation {
                site,
                operation,
                reason,
                core,
            } => Self::UnsupportedObligation {
                site,
                operation,
                reason,
                core,
            },
            ConsumerPreparationError::SemanticLimit {
                site,
                operation,
                form,
                limit,
                core,
            } => Self::SemanticLimit {
                site,
                operation,
                form,
                limit,
                core,
            },
            ConsumerPreparationError::AmbiguousObligation {
                site,
                operation,
                form,
                core,
            } => Self::AmbiguousObligation {
                site,
                operation,
                form,
                core,
            },
            ConsumerPreparationError::Runtime(core) => Self::Runtime(core),
        }
    }
}

/// Coherent public Consumer owner for Host applications.
///
/// Supplies a single deployment once and admits individual TDs atomically:
/// shared TD semantics -> complete-interface Preparation -> actual-worker
/// qualification -> call-ceiling feasibility check -> atomic scoped
/// registration. Returned [`ConsumedThing`] views are passive on `Drop` and
/// recoverable by their scoped [`ConsumerThingKey`].
pub struct HostConsumer {
    // Field drop order releases calls -> owner -> execution -> preparation before pool.
    calls: ConsumerCalls,
    owner: ConsumerOwner,
    execution: ConsumerExecutionRegistry,
    preparation: ConsumerRegistry,
    prefer: Vec<BindingId>,
    pool: ConsumerResourcePool,
}

impl HostConsumer {
    /// Construct a new Host Consumer owning its own private resource pool
    /// sized with `limits.max_calls` as its call ceiling and default aggregate
    /// byte/cleanup limits.
    pub fn try_new(deployment: ConsumerDeployment, limits: HostConsumerLimits) -> CoreResult<Self> {
        let pool = ConsumerResourcePool::new(ConsumerPoolLimits {
            shared_calls: limits.max_calls as u64,
            ..ConsumerPoolLimits::default()
        });
        Self::try_new_in_pool(deployment, limits, &pool)
    }

    /// Construct a new Host Consumer whose aggregate backing, scratch,
    /// contiguous allocation, cleanup, and shared call ceilings are enforced
    /// by `pool`, while `limits` enforces this consumer's own Thing and call
    /// slot caps.
    pub fn try_new_in_pool(
        deployment: ConsumerDeployment,
        limits: HostConsumerLimits,
        pool: &ConsumerResourcePool,
    ) -> CoreResult<Self> {
        let count = deployment.entries.len();
        if !(1..=MAX_CONSUMER_WORKERS).contains(&count) {
            return Err(invalid());
        }
        pool.bank
            .check_allocation(count * core::mem::size_of::<ConsumerPreparationTarget>())?;
        pool.bank
            .check_allocation(count * core::mem::size_of::<ConsumerExecutionInput>())?;
        let mut preparations = Vec::new();
        let mut executions = Vec::new();
        preparations
            .try_reserve_exact(count)
            .map_err(|_| clinkz_wot_core::consumer::busy())?;
        executions
            .try_reserve_exact(count)
            .map_err(|_| clinkz_wot_core::consumer::busy())?;
        for entry in deployment.entries {
            if entry.preparation.binding() != entry.execution.execution.identity().binding_id() {
                return Err(invalid());
            }
            preparations.push(entry.preparation);
            executions.push(entry.execution);
        }
        let preparation =
            ConsumerRegistry::try_new(preparations).map_err(|e| e.error().error().clone())?;
        let execution = ConsumerExecutionRegistry::try_new(executions, &pool.bank)
            .map_err(|e| e.error().error().clone())?;
        let calls = ConsumerCalls::try_new(pool.bank.clone(), limits.max_calls)?;
        let owner = ConsumerOwner::try_new(pool.bank.clone(), limits.max_things, &calls)?;
        Ok(Self {
            calls,
            owner,
            execution,
            preparation,
            prefer: deployment.prefer,
            pool: pool.clone(),
        })
    }

    /// Admit an individual TD's complete described interface under its public
    /// `id` (or an owner-allocated local key if the TD is anonymous).
    pub fn consume(&self, thing: &Thing) -> Result<ConsumedThing, ConsumerAdmissionError> {
        self.consume_with(thing, ConsumeOptions::default())
    }

    /// Admit an individual TD with explicit naming, selection, preference, or
    /// document URI options.
    ///
    /// A failure at any stage (invalid TD, uncovered/ambiguous obligation,
    /// mismatched `PublicId`, incompatible actual worker, infeasible call
    /// ceiling, or registration conflict) leaves the owner unchanged, triggers
    /// zero interaction traffic, releases all provisional backing, and allows a
    /// compatible retry at the same key.
    pub fn consume_with(
        &self,
        thing: &Thing,
        options: ConsumeOptions<'_>,
    ) -> Result<ConsumedThing, ConsumerAdmissionError> {
        if self.owner.is_closed() {
            return Err(ConsumerAdmissionError::Registration(stale()));
        }
        let key = options.key.unwrap_or_else(|| match &thing.id {
            Some(id) => ConsumerKeySpec::PublicId(id.as_str()),
            None => ConsumerKeySpec::AllocateLocal,
        });
        let prepared = self.prepare_with(thing, options)?;
        let view = self.admit_prepared(key, &prepared)?;
        drop(prepared);
        Ok(view)
    }

    /// Prepare an intact, reusable source-free whole-interface bundle from
    /// `thing` using this deployment's static preparation targets without
    /// registering a Thing.
    pub fn prepare(
        &self,
        thing: &Thing,
    ) -> Result<PreparedConsumerInterface, ConsumerAdmissionError> {
        self.prepare_with(thing, ConsumeOptions::default())
    }

    /// Prepare an intact whole-interface bundle with explicit selection,
    /// preference, or external document URI options.
    pub fn prepare_with(
        &self,
        thing: &Thing,
        options: ConsumeOptions<'_>,
    ) -> Result<PreparedConsumerInterface, ConsumerAdmissionError> {
        let policy = self.selection_policy(options);
        self.preparation
            .prepare(thing, &self.pool.preparation_capacity(), policy)
            .map_err(ConsumerAdmissionError::from)
    }

    /// Atomically qualify an intact [`PreparedConsumerInterface`] against this
    /// consumer's actual execution workers, verify configured call ceilings can
    /// serve at least one legal call for every binding, and admit it under `key`.
    pub fn admit_prepared(
        &self,
        key: ConsumerKeySpec<'_>,
        interface: &PreparedConsumerInterface,
    ) -> Result<ConsumedThing, ConsumerAdmissionError> {
        self.owner
            .admit_located(key, interface, &self.execution)
            .map_err(|error| map_worker_error(error, interface.definitions()))
    }

    /// Perform bounded inspection of `thing` without creating a Thing or
    /// performing I/O, using the exact same shared TD semantics and deployment
    /// policy as [`Self::consume`].
    pub fn inspect(&self, thing: &Thing) -> Result<ConsumerSupportReport, ConsumerAdmissionError> {
        self.inspect_with(thing, ConsumeOptions::default())
    }

    /// Bounded inspection with explicit selection, preference, or document URI
    /// options.
    pub fn inspect_with(
        &self,
        thing: &Thing,
        options: ConsumeOptions<'_>,
    ) -> Result<ConsumerSupportReport, ConsumerAdmissionError> {
        let policy = self.selection_policy(options);
        self.preparation
            .inspect(thing, &self.pool.preparation_capacity(), policy)
            .map_err(ConsumerAdmissionError::from)
    }

    /// Recover a passive [`ConsumedThing`] view by its scoped key.
    pub fn thing(&self, key: &ConsumerThingKey) -> CoreResult<ConsumedThing> {
        self.owner.get(key)
    }

    /// List all currently admitted scoped keys in deterministic sorted order.
    pub fn list(&self) -> CoreResult<Vec<ConsumerThingKey>> {
        self.owner.list()
    }

    /// Visit all currently admitted scoped keys without allocating. The
    /// internal registry borrow is released before each callback invocation.
    pub fn visit_keys(&self, f: impl FnMut(&ConsumerThingKey)) -> CoreResult<()> {
        self.owner.visit_keys(f)
    }

    pub fn len(&self) -> usize {
        self.owner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.owner.is_empty()
    }

    /// Explicitly remove the currently admitted Thing at `key`.
    pub fn remove(&self, key: &ConsumerThingKey) -> CoreResult<()> {
        self.owner.remove(key)
    }

    /// Conditionally remove the Thing matching an original [`ConsumedThing`] view.
    pub fn remove_if_current(&self, expected: &ConsumedThing) -> CoreResult<()> {
        self.owner.remove_if_current(expected)
    }

    /// Atomically replace the currently admitted Thing at `key` with `thing`.
    /// If validation, preparation, `PublicId` matching, worker qualification,
    /// or call-ceiling feasibility fails, the incumbent remains live and
    /// unchanged.
    pub fn replace(
        &self,
        key: &ConsumerThingKey,
        thing: &Thing,
    ) -> Result<ConsumedThing, ConsumerAdmissionError> {
        self.replace_with(key, thing, ConsumeOptions::default())
    }

    /// Atomically replace the currently admitted Thing at `key` with explicit
    /// options.
    pub fn replace_with(
        &self,
        key: &ConsumerThingKey,
        thing: &Thing,
        options: ConsumeOptions<'_>,
    ) -> Result<ConsumedThing, ConsumerAdmissionError> {
        if self.owner.is_closed() {
            return Err(ConsumerAdmissionError::Registration(stale()));
        }
        let prepared = self.prepare_with(thing, options)?;
        let view = self.replace_prepared(key, &prepared)?;
        drop(prepared);
        Ok(view)
    }

    /// Atomically replace the currently admitted Thing at `key` with an intact
    /// [`PreparedConsumerInterface`].
    pub fn replace_prepared(
        &self,
        key: &ConsumerThingKey,
        interface: &PreparedConsumerInterface,
    ) -> Result<ConsumedThing, ConsumerAdmissionError> {
        self.owner
            .replace_located(key, interface, &self.execution)
            .map_err(|error| map_worker_error(error, interface.definitions()))
    }

    /// Conditional atomic replacement conditioned on an original view.
    pub fn replace_if_current(
        &self,
        expected: &ConsumedThing,
        thing: &Thing,
        options: ConsumeOptions<'_>,
    ) -> Result<ConsumedThing, ConsumerAdmissionError> {
        if self.owner.is_closed() {
            return Err(ConsumerAdmissionError::Registration(stale()));
        }
        let prepared = self.prepare_with(thing, options)?;
        let view = self.replace_prepared_if_current(expected, &prepared)?;
        drop(prepared);
        Ok(view)
    }

    /// Conditional atomic replacement using an intact [`PreparedConsumerInterface`].
    pub fn replace_prepared_if_current(
        &self,
        expected: &ConsumedThing,
        interface: &PreparedConsumerInterface,
    ) -> Result<ConsumedThing, ConsumerAdmissionError> {
        self.owner
            .replace_if_current_located(expected, interface, &self.execution)
            .map_err(|error| map_worker_error(error, interface.definitions()))
    }

    /// Borrows this consumer's bounded finite call capacity owner for starting
    /// and polling interactions on recovered [`ConsumedThing`] views.
    pub fn calls(&self) -> &ConsumerCalls {
        &self.calls
    }

    /// Return a detached read-only resource usage observer for this consumer's
    /// underlying pool.
    pub fn resource_usage(&self) -> ConsumerResourceUsage {
        self.pool.usage()
    }

    /// Explicitly fence all admitted Things and active calls.
    pub fn begin_close(&self) {
        self.owner.begin_close();
        self.calls.begin_close();
    }

    pub fn is_closed(&self) -> bool {
        self.owner.is_closed()
    }

    fn selection_policy<'a>(&'a self, options: ConsumeOptions<'a>) -> ConsumerSelectionPolicy<'a> {
        ConsumerSelectionPolicy {
            selector: options.selector,
            prefer: options.prefer.unwrap_or(&self.prefer),
            document_uri: options.document_uri,
        }
    }
}

impl Drop for HostConsumer {
    fn drop(&mut self) {
        self.begin_close();
    }
}

fn map_worker_error(
    error: ConsumerAdmitError,
    definitions: &[Arc<ConsumerDefinition>],
) -> ConsumerAdmissionError {
    let (definition_index, core) = match error {
        ConsumerAdmitError::WorkerQualification {
            definition_index,
            error,
        } => (definition_index, error),
        ConsumerAdmitError::Feasibility {
            definition_index,
            error,
        } => (Some(definition_index), error),
        ConsumerAdmitError::Registration(error) => {
            return ConsumerAdmissionError::Registration(error);
        }
    };
    let (site, operation) = definition_index
        .and_then(|i| definitions.get(i))
        .map(|def| {
            (
                Some(site_from_target(def.affordance())),
                Some(def.operation()),
            )
        })
        .unwrap_or((None, None));
    ConsumerAdmissionError::WorkerQualification {
        definition_index,
        site,
        operation,
        core,
    }
}

fn stale() -> CoreError {
    CoreError::StaleHandle(ErrorContext::new(ErrorPhase::Admission, RetryClass::Never))
}

fn site_from_target(target: &AffordanceTarget) -> FormSite {
    match target {
        AffordanceTarget::Thing => FormSite::Thing,
        AffordanceTarget::Property(name) => FormSite::Property(name.as_ref().into()),
        AffordanceTarget::Action(name) => FormSite::Action(name.as_ref().into()),
        AffordanceTarget::Event(name) => FormSite::Event(name.as_ref().into()),
    }
}
