//! Ordinary public Host Consumer façade under ADR-0026.
//!
//! Composes shared TD semantics, complete-interface Preparation, actual-worker
//! qualification, and atomic scoped registration under one coherent owner.
//! Source-free execution remains independent in `clinkz-wot-servient-finite`.
use alloc::{sync::Arc, vec::Vec};
use clinkz_wot_core::{
    BindingId, CoreError, CoreResult, ErrorContext, ErrorPhase, Operation, RetryClass,
    consumer::{
        ConsumerDefinition, ConsumerExecutionInput, ConsumerExecutionRegistry, invalid,
    },
    host_accounts::HostResourceAccounts,
    thing::AffordanceTarget,
};
use clinkz_wot_foundation::{
    GatewayDefaultV1, ResourceLimits, StaticResourceProfile, WorkBudget, WorkClass,
};
pub use clinkz_wot_planning::open_consumer::{
    ConsumerPreparationError, ConsumerPreparationTarget, ConsumerQualification,
    ConsumerSelectionPolicy, ConsumerSelector, ConsumerSupport, ConsumerSupportReport,
    ConsumerUnsupported, FormSite, PreparedConsumer, WireConvention,
};
use clinkz_wot_planning::open_consumer::{ConsumerCompilation, ConsumerRegistry};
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
    pub fn with_pair(
        self,
        pair: (ConsumerPreparationTarget, ConsumerExecutionInput),
    ) -> Self {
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

/// Explicit deployment limits for [`HostConsumer`].
#[derive(Clone, Debug)]
pub struct HostConsumerLimits {
    /// Maximum simultaneously admitted Things in this consumer's scope.
    pub max_things: usize,
    /// Maximum concurrent in-flight finite calls.
    pub max_calls: usize,
    /// Bounded work allowance per work class for each admission, inspection, or
    /// lifecycle mutation.
    pub work_units_per_operation: u64,
    /// Underlying engine resource ceilings.
    pub resources: ResourceLimits,
}

impl Default for HostConsumerLimits {
    fn default() -> Self {
        Self {
            max_things: 32,
            max_calls: 32,
            work_units_per_operation: 1_000_000,
            resources: GatewayDefaultV1::LIMITS.clone(),
        }
    }
}

/// Optional per-admission / per-inspection controls.
#[derive(Clone, Copy, Debug, Default)]
pub struct ConsumeOptions<'a> {
    /// Optional explicit scoped key override. When `None`, an identified TD
    /// uses `ConsumerKeySpec::PublicId(id)` and an anonymous TD receives an
    /// owner-allocated `ConsumerThingKey::Local(_)` without mutating the TD.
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
    /// Atomic scoped registration failed (invalid/duplicate key, owner closed,
    /// or capacity reached).
    Registration(CoreError),
    /// Resource ceiling, work budget, allocation, or cancellation halted the operation.
    Runtime(CoreError),
}

impl ConsumerAdmissionError {
    pub fn core_error(&self) -> &CoreError {
        match self {
            Self::InvalidInput { core, .. }
            | Self::EmptyInterface { core }
            | Self::UnsupportedObligation { core, .. }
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
/// qualification -> atomic scoped registration. Returned [`ConsumedThing`]
/// views are passive on `Drop` and recoverable by their scoped
/// [`ConsumerThingKey`].
pub struct HostConsumer {
    // Field drop order releases calls -> owner -> execution -> preparation before bank.
    calls: ConsumerCalls,
    owner: ConsumerOwner,
    execution: ConsumerExecutionRegistry,
    preparation: ConsumerRegistry,
    prefer: Vec<BindingId>,
    limits: HostConsumerLimits,
    bank: Arc<HostResourceAccounts>,
}

impl HostConsumer {
    /// Construct a new Host Consumer owning its internal resource accounts
    /// bounded by `limits`.
    pub fn try_new(deployment: ConsumerDeployment, limits: HostConsumerLimits) -> CoreResult<Self> {
        let bank = Arc::new(HostResourceAccounts::new(&limits.resources));
        Self::try_new_with_accounts(deployment, limits, bank)
    }

    /// Construct a new Host Consumer funded from an explicit shared
    /// [`HostResourceAccounts`] bank.
    pub fn try_new_with_accounts(
        deployment: ConsumerDeployment,
        limits: HostConsumerLimits,
        bank: Arc<HostResourceAccounts>,
    ) -> CoreResult<Self> {
        if limits.work_units_per_operation == 0 || deployment.entries.is_empty() {
            return Err(invalid());
        }
        let mut preparations = Vec::new();
        let mut executions = Vec::new();
        for entry in deployment.entries {
            if entry.preparation.binding() != entry.execution.execution.identity().binding_id() {
                return Err(invalid());
            }
            preparations.push(entry.preparation);
            executions.push(entry.execution);
        }
        let preparation =
            ConsumerRegistry::try_new(preparations).map_err(|e| e.error().error().clone())?;
        let execution = ConsumerExecutionRegistry::try_new(executions, &bank)
            .map_err(|e| e.error().error().clone())?;
        let owner = ConsumerOwner::try_new(bank.clone(), limits.max_things)?;
        let calls = ConsumerCalls::try_new(bank.clone(), limits.max_calls)?;
        Ok(Self {
            calls,
            owner,
            execution,
            preparation,
            prefer: deployment.prefer,
            limits,
            bank,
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
    /// incompatible actual worker, or registration conflict) leaves the owner
    /// unchanged, triggers zero interaction traffic, releases all provisional
    /// backing, and allows a compatible retry at the same key.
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
        let view = self.admit_prepared(key, prepared.definitions())?;
        drop(prepared);
        Ok(view)
    }

    /// Prepare reusable source-free executable definitions from `thing` using
    /// this deployment's static preparation targets without registering a Thing.
    pub fn prepare(&self, thing: &Thing) -> Result<PreparedConsumer, ConsumerAdmissionError> {
        self.prepare_with(thing, ConsumeOptions::default())
    }

    /// Prepare reusable definitions with explicit selection, preference, or
    /// external document URI options.
    pub fn prepare_with(
        &self,
        thing: &Thing,
        options: ConsumeOptions<'_>,
    ) -> Result<PreparedConsumer, ConsumerAdmissionError> {
        let mut budget = self.work_budget();
        let policy = self.selection_policy(options);
        self.preparation
            .prepare_with_policy(
                thing,
                &self.limits.resources,
                self.bank.clone(),
                policy,
                &mut budget,
                |job| self.drive_compilation(job),
            )
            .map_err(ConsumerAdmissionError::from)
    }

    /// Atomically qualify already-prepared definitions against this consumer's
    /// actual execution workers and admit them under `key`.
    pub fn admit_prepared(
        &self,
        key: ConsumerKeySpec<'_>,
        definitions: &[Arc<ConsumerDefinition>],
    ) -> Result<ConsumedThing, ConsumerAdmissionError> {
        let mut budget = self.work_budget();
        self.owner
            .admit_located(key, definitions, &self.execution, &mut budget)
            .map_err(|err| map_admit_error(err, definitions))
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
        let mut budget = self.work_budget();
        let policy = self.selection_policy(options);
        self.preparation
            .inspect_with_policy(
                thing,
                &self.limits.resources,
                self.bank.clone(),
                policy,
                &mut budget,
                |job| self.drive_compilation(job),
            )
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

    /// Visit all currently admitted scoped keys without allocating.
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
        let mut budget = self.work_budget();
        self.owner.remove(key, &mut budget)
    }

    /// Conditionally remove the Thing matching an original [`ConsumedThing`] view.
    pub fn remove_if_current(&self, expected: &ConsumedThing) -> CoreResult<()> {
        let mut budget = self.work_budget();
        self.owner.remove_if_current(expected, &mut budget)
    }

    /// Atomically replace the currently admitted Thing at `key` with `thing`.
    /// If validation, preparation, or actual-worker qualification fails, the
    /// incumbent remains live and unchanged.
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
        let mut budget = self.work_budget();
        let view = self
            .owner
            .replace_located(key, prepared.definitions(), &self.execution, &mut budget)
            .map_err(|err| map_admit_error(err, prepared.definitions()))?;
        drop(prepared);
        Ok(view)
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
        let mut budget = self.work_budget();
        let view = self
            .owner
            .replace_if_current_located(
                expected,
                prepared.definitions(),
                &self.execution,
                &mut budget,
            )
            .map_err(|err| map_admit_error(err, prepared.definitions()))?;
        drop(prepared);
        Ok(view)
    }

    /// Borrows this consumer's bounded finite call capacity owner for starting
    /// and polling interactions on recovered [`ConsumedThing`] views.
    pub fn calls(&self) -> &ConsumerCalls {
        &self.calls
    }

    /// Borrows the underlying resource account bank (useful for diagnostics
    /// and testing zero-leak invariants).
    pub fn accounts(&self) -> &Arc<HostResourceAccounts> {
        &self.bank
    }

    /// Explicitly fence all admitted Things and active calls.
    pub fn begin_close(&self) {
        self.owner.begin_close();
        self.calls.begin_close();
    }

    pub fn is_closed(&self) -> bool {
        self.owner.is_closed()
    }

    fn work_budget(&self) -> WorkBudget {
        WorkClass::ALL
            .into_iter()
            .fold(WorkBudget::new(), |budget, class| {
                budget.with_remaining(class, self.limits.work_units_per_operation)
            })
    }

    fn selection_policy<'a>(&'a self, options: ConsumeOptions<'a>) -> ConsumerSelectionPolicy<'a> {
        ConsumerSelectionPolicy {
            selector: options.selector,
            prefer: options.prefer.unwrap_or(&self.prefer),
            document_uri: options.document_uri,
        }
    }

    fn drive_compilation(&self, job: &mut ConsumerCompilation<'_>) {
        let mut step_budget = self.work_budget();
        while !job.is_finished() {
            let before = step_budget.remaining(WorkClass::BindingPolls);
            job.step(&mut step_budget, false);
            if !job.is_finished() && step_budget.remaining(WorkClass::BindingPolls) == before {
                // Cancel cleanly if a step cannot make progress under the bounded allowance.
                job.step(&mut step_budget, true);
                break;
            }
        }
    }
}

impl Drop for HostConsumer {
    fn drop(&mut self) {
        self.begin_close();
    }
}

fn map_admit_error(
    error: ConsumerAdmitError,
    definitions: &[Arc<ConsumerDefinition>],
) -> ConsumerAdmissionError {
    match error {
        ConsumerAdmitError::WorkerQualification {
            definition_index,
            error,
        } => {
            let (site, operation) = definition_index
                .and_then(|i| definitions.get(i))
                .map(|def| (Some(site_from_target(def.affordance())), Some(def.operation())))
                .unwrap_or((None, None));
            ConsumerAdmissionError::WorkerQualification {
                definition_index,
                site,
                operation,
                core: error,
            }
        }
        ConsumerAdmitError::Registration(core) => ConsumerAdmissionError::Registration(core),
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
