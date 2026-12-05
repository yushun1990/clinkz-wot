//! Complete-interface finite selection and bounded support inspection sharing
//! one TD walk, stage-scoped temporary scratch, semantic lending boundary, and
//! Form qualification engine.
use super::admission::AdmissionError;
use super::*;
use ::core::mem::size_of;
use alloc::boxed::Box;
use clinkz_wot_core::thing::AffordanceSite;
pub use clinkz_wot_td::semantic::SemanticLimit;
use clinkz_wot_td::semantic::{ResolvedSemanticDocument, SemanticError};

const MAX_OPERATIONS: usize = MAX_CONSUMER_OPERATIONS;
const MAX_FORMS: usize = 256;
const WALK_CHUNK_SIZE: usize = 8;
const THING_OPERATIONS: [Operation; 5] = [
    Operation::ReadAllProperties,
    Operation::ReadMultipleProperties,
    Operation::WriteAllProperties,
    Operation::WriteMultipleProperties,
    Operation::QueryAllActions,
];
const MAX_SITE_OPERATIONS: usize = 18;

/// Capacity shared by standalone finite Preparation and Inspection operations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConsumerPreparationLimits {
    pub live_bytes: u64,
    pub temporary_bytes: u64,
    pub temporary_bytes_per_operation: u64,
    pub largest_contiguous_allocation_bytes: u64,
    pub cleanup_items: u64,
    pub cleanup_bytes: u64,
}

impl Default for ConsumerPreparationLimits {
    fn default() -> Self {
        use clinkz_wot_foundation::{GatewayDefaultV1, StaticResourceProfile};
        let limit = |kind| GatewayDefaultV1::LIMITS.get(kind).unwrap_or(0);
        Self {
            live_bytes: limit(K::EngineLiveBytesGlobalMax),
            temporary_bytes: limit(K::AdmissionTemporaryBytesGlobalMax),
            temporary_bytes_per_operation: limit(K::AdmissionTemporaryBytesPerOperationMax),
            largest_contiguous_allocation_bytes: limit(K::LargestContiguousAllocationBytesMax),
            cleanup_items: limit(K::CleanupItemsMax),
            cleanup_bytes: limit(K::CleanupBytesMax),
        }
    }
}

/// Capacity supplied to one or more finite Preparation/Inspection callers.
/// Prepared entries keep their own reservations after this handle is dropped.
#[derive(Clone)]
pub struct ConsumerPreparationCapacity {
    bank: Arc<HostResourceAccounts>,
}

impl Default for ConsumerPreparationCapacity {
    fn default() -> Self {
        Self::new(ConsumerPreparationLimits::default())
    }
}

impl ConsumerPreparationCapacity {
    pub fn new(limits: ConsumerPreparationLimits) -> Self {
        use clinkz_wot_foundation::{GatewayDefaultV1, StaticResourceProfile};
        let mut profile = GatewayDefaultV1::LIMITS.clone();
        for (kind, limit) in [
            (K::EngineLiveBytesGlobalMax, limits.live_bytes),
            (K::AdmissionPeakLiveBytesGlobalMax, limits.live_bytes),
            (K::PeakLiveBytesPerAdmissionMax, limits.live_bytes),
            (K::AdmissionTemporaryBytesGlobalMax, limits.temporary_bytes),
            (
                K::AdmissionTemporaryBytesPerOperationMax,
                limits.temporary_bytes_per_operation,
            ),
            (
                K::LargestContiguousAllocationBytesMax,
                limits.largest_contiguous_allocation_bytes,
            ),
            (K::CleanupItemsMax, limits.cleanup_items),
            (K::CleanupBytesMax, limits.cleanup_bytes),
        ] {
            profile = profile.with_limit(kind, Some(limit));
        }
        Self {
            bank: Arc::new(HostResourceAccounts::new(&profile)),
        }
    }

    /// Join an existing Host owner's pool without exposing its reservation API.
    pub fn in_host_pool(bank: &Arc<HostResourceAccounts>) -> Self {
        Self { bank: bank.clone() }
    }
}

/// One required finite operation, with its own optional Form and Binding pins.
#[derive(Clone, Copy, Debug)]
pub struct ConsumerOperation<'a> {
    pub site: AffordanceSite<'a>,
    pub operation: Operation,
    pub selector: ConsumerSelector,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConsumerUnsupported {
    Operation,
    Target,
    CommonMeaning,
    NoCompleteProvider,
    /// The Form's complete meaning is unavailable under the TD semantic profile
    /// (e.g., unsupported context entry or unknown semantic dependency).
    SemanticMeaning,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConsumerQualification {
    /// Native qualification was skipped after the operation's selection decision.
    Unexamined,
    /// The Form is outside the explicit selector.
    Excluded,
    Unsupported(ConsumerUnsupported),
    /// The semantic loan ended before this Form could be qualified.
    Limited(SemanticLimit),
    /// One preparation target qualified the complete Form, operation and security choice.
    Qualified(BindingId),
    /// Multiple targets qualified at the Form's preferred viable security choice.
    Ambiguous,
}

#[derive(Debug)]
pub struct ConsumerSupport {
    pub site: FormSite,
    pub form: u32,
    pub operation: Operation,
    pub qualification: ConsumerQualification,
    /// This entry supplied an immutable definition in the accompanying preparation.
    pub selected: bool,
}

/// Structured, located failure from TD validation or complete-interface
/// Preparation/Inspection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConsumerPreparationError {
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
    /// Resource limit, work budget, allocation, or cancellation halted preparation.
    Runtime(CoreError),
}

impl ConsumerPreparationError {
    pub fn core_error(&self) -> &CoreError {
        match self {
            Self::InvalidInput { core, .. }
            | Self::EmptyInterface { core }
            | Self::UnsupportedObligation { core, .. }
            | Self::SemanticLimit { core, .. }
            | Self::AmbiguousObligation { core, .. }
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
            | Self::Runtime(core) => core,
        }
    }
}

/// Independently funded support records for the assessed TD, grown on demand
/// up to its bounded capacity with exact per-entry byte and cleanup funding.
pub struct ConsumerSupportReport {
    entries: Vec<ConsumerSupport>,
    limit: usize,
    bytes_funding: HostCapacityReservation,
    cleanup_funding: HostCapacityReservation,
}

impl ConsumerSupportReport {
    fn new(bank: &Arc<HostResourceAccounts>, limit: usize) -> Self {
        Self {
            entries: Vec::new(),
            limit,
            bytes_funding: bank
                .reserve(K::EngineLiveBytesGlobalMax, 0)
                .expect("empty lease"),
            cleanup_funding: bank.reserve(K::CleanupItemsMax, 0).expect("empty lease"),
        }
    }

    pub fn entries(&self) -> &[ConsumerSupport] {
        &self.entries
    }

    fn record(
        &mut self,
        limits: &ResourceLimits,
        site: &FormSite,
        form: u32,
        operation: Operation,
        qualification: ConsumerQualification,
        selected: bool,
    ) -> CoreResult<usize> {
        let index = self.entries.len();
        if index == self.limit {
            return Err(busy());
        }
        let old_capacity = self.entries.capacity();
        let next = (index == old_capacity).then(|| (old_capacity + 8).min(self.limit));
        let new_table = next.map_or(0, |cap| (cap * size_of::<ConsumerSupport>()) as u64);
        let name_bytes = site_name(site).len() as u64;
        check_limit(
            limits,
            K::LargestContiguousAllocationBytesMax,
            new_table.max(name_bytes),
        )?;
        let acquired = new_table + name_bytes;
        grow_reservation(
            &mut self.bytes_funding,
            K::EngineLiveBytesGlobalMax,
            limits,
            acquired,
        )?;
        if let Err(error) =
            grow_reservation(&mut self.cleanup_funding, K::CleanupItemsMax, limits, 1)
        {
            self.bytes_funding.release_part(acquired);
            return Err(error);
        }
        if let Some(capacity) = next {
            if self.entries.try_reserve_exact(capacity - index).is_err() {
                self.cleanup_funding.release_part(1);
                self.bytes_funding.release_part(acquired);
                return Err(busy());
            }
            self.bytes_funding
                .release_part((old_capacity * size_of::<ConsumerSupport>()) as u64);
        }
        let owned_site = clone_site_fallible(site).inspect_err(|_| {
            self.cleanup_funding.release_part(1);
            self.bytes_funding.release_part(name_bytes);
        })?;
        self.entries.push(ConsumerSupport {
            site: owned_site,
            form,
            operation,
            qualification,
            selected,
        });
        Ok(index)
    }
}

/// Executable entries for an explicit operation-scoped preparation.
pub struct PreparedConsumer {
    definitions: ConsumerInterfaceBuilder,
    support: ConsumerSupportReport,
    content_constructions: usize,
}
impl PreparedConsumer {
    pub fn content_constructions(&self) -> usize {
        self.content_constructions
    }

    pub fn support(&self) -> &[ConsumerSupport] {
        self.support.entries()
    }

    pub fn definitions(&self) -> &[Arc<ConsumerDefinition>] {
        self.definitions.definitions()
    }
}

/// Operation-specific Host preparation work bounds derived from the deployment
/// limits rather than broadcasting one scalar across unrelated work classes.
fn preparation_budget(limits: &ResourceLimits) -> WorkBudget {
    let doc_work = limits
        .get(K::DocumentValidationWorkUnitsMax)
        .unwrap_or(1_000_000)
        .max(65_536);
    let schema_nodes = limits
        .get(K::SchemaNodesPerDocumentMax)
        .unwrap_or(16_384)
        .saturating_mul(64)
        .max(65_536);
    let uri_bytes = limits
        .get(K::GeneratedEffectiveDocumentBytesMax)
        .unwrap_or(262_144)
        .saturating_mul(8)
        .max(65_536);
    let security_branches = limits
        .get(K::SecurityBranchesPerPlanMax)
        .unwrap_or(1_024)
        .saturating_mul(MAX_FORMS as u64)
        .max(4_096);
    let max_forms = limits
        .get(K::FormsPerThingMax)
        .unwrap_or(MAX_FORMS as u64)
        .clamp(1, MAX_FORMS as u64);
    let max_probes = limits
        .get(K::BindingAndContributorProbesPerAdmissionMax)
        .unwrap_or(0);
    let max_compile_step = limits
        .get(K::PlanCompileWorkUnitsPerStepMax)
        .unwrap_or(1_024)
        .max(256);
    let max_cleanup = limits
        .get(K::CleanupWorkItemsPerStepMax)
        .unwrap_or(16_384)
        .max(4_096);
    let codec_input = limits
        .get(K::DocumentBytesMax)
        .unwrap_or(1_048_576)
        .max(doc_work)
        .saturating_mul(4);
    WorkBudget::new()
        .with_remaining(W::DocumentNodes, doc_work.saturating_mul(4))
        .with_remaining(W::JsonSchemaNodes, schema_nodes)
        .with_remaining(W::CodecInputBytes, codec_input)
        .with_remaining(W::CodecOutputBytes, uri_bytes)
        .with_remaining(W::UriBytes, uri_bytes)
        .with_remaining(W::SecurityBranches, security_branches)
        .with_remaining(W::PlanningItems, max_forms.saturating_mul(4_096))
        .with_remaining(W::ProviderProbes, max_probes)
        .with_remaining(
            W::BindingPolls,
            max_compile_step.saturating_mul(max_forms).saturating_mul(64),
        )
        .with_remaining(W::CleanupItems, max_cleanup.saturating_mul(max_forms))
}

// Compiler and support callbacks cannot start another finite assessment on
// this thread, including through a different registry or the integrated facade.
std::thread_local! {
    static ASSESSING: ::core::cell::Cell<bool> = const { ::core::cell::Cell::new(false) };
}

struct AssessmentTurn;
impl AssessmentTurn {
    fn enter() -> CoreResult<Self> {
        if ASSESSING.replace(true) {
            return Err(CoreError::Lifecycle(context()));
        }
        Ok(Self)
    }
}
impl Drop for AssessmentTurn {
    fn drop(&mut self) {
        ASSESSING.set(false);
    }
}

impl ConsumerRegistry {
    /// Prepare the complete described interface on the specified target.
    /// Capacity belongs to the caller's Preparation pool.
    pub fn prepare(
        &self,
        thing: &Thing,
        capacity: &ConsumerPreparationCapacity,
        policy: ConsumerSelectionPolicy<'_>,
    ) -> Result<PreparedConsumerInterface, ConsumerPreparationError> {
        match self.assess(thing, &capacity.bank, Assessment::Complete(policy), None)? {
            Assessed::Complete(interface) => Ok(interface),
            _ => unreachable!(),
        }
    }

    /// Inspect bounded support, including unused alternatives, without
    /// retaining executable entries or performing I/O.
    pub fn inspect(
        &self,
        thing: &Thing,
        capacity: &ConsumerPreparationCapacity,
        policy: ConsumerSelectionPolicy<'_>,
    ) -> Result<ConsumerSupportReport, ConsumerPreparationError> {
        match self.assess(thing, &capacity.bank, Assessment::Inventory(policy), None)? {
            Assessed::Inventory(report) => Ok(report),
            _ => unreachable!(),
        }
    }

    /// Prepare named operations for independent execution work. Coverage of
    /// these requests does not establish ordinary Thing admission.
    pub fn prepare_required(
        &self,
        thing: &Thing,
        capacity: &ConsumerPreparationCapacity,
        required: &[ConsumerOperation<'_>],
    ) -> CoreResult<PreparedConsumer> {
        self.prepare_operations(thing, &capacity.bank, required, None)
    }

    /// Specialize an existing semantic operation by checking the selected
    /// source meaning against its retained content.
    pub fn prepare_with_content(
        &self,
        thing: &Thing,
        capacity: &ConsumerPreparationCapacity,
        selector: ConsumerSelector,
        content: &Arc<PreparedConsumerContent>,
    ) -> CoreResult<PreparedConsumer> {
        let site = match content.affordance() {
            AffordanceTarget::Thing => AffordanceSite::Thing,
            AffordanceTarget::Property(name) => AffordanceSite::Property(name),
            AffordanceTarget::Action(name) => AffordanceSite::Action(name),
            AffordanceTarget::Event(name) => AffordanceSite::Event(name),
        };
        let required = [ConsumerOperation {
            site,
            operation: content.operation(),
            selector,
        }];
        self.prepare_operations(thing, &capacity.bank, &required, Some(content))
    }

    fn prepare_operations(
        &self,
        thing: &Thing,
        bank: &Arc<HostResourceAccounts>,
        required: &[ConsumerOperation<'_>],
        reuse: Option<&Arc<PreparedConsumerContent>>,
    ) -> CoreResult<PreparedConsumer> {
        match self
            .assess(thing, bank, Assessment::Required(required), reuse)
            .map_err(ConsumerPreparationError::into_core)?
        {
            Assessed::Operations(prepared) => Ok(prepared),
            _ => unreachable!(),
        }
    }

    fn assess(
        &self,
        thing: &Thing,
        bank: &Arc<HostResourceAccounts>,
        mode: Assessment<'_>,
        reuse: Option<&Arc<PreparedConsumerContent>>,
    ) -> Result<Assessed, ConsumerPreparationError> {
        let _turn = AssessmentTurn::enter().map_err(ConsumerPreparationError::Runtime)?;
        let support_limit = match mode {
            Assessment::Complete(_) => 0,
            Assessment::Required(requests) if (1..=MAX_OPERATIONS).contains(&requests.len()) => {
                requests.len()
            }
            Assessment::Required(_) => return Err(ConsumerPreparationError::Runtime(invalid())),
            Assessment::Inventory(_) => MAX_FORMS,
        };
        let limits = &bank.resource_limits();
        let budget = &mut preparation_budget(limits);

        // Precompute provider preference ranks and deterministic evaluation
        // order ONCE per assessment, charging the caller-supplied preference
        // slice scan once up front.
        let policy = mode.policy();
        let target_count = self.targets.len();
        let mut provider_ranks = [usize::MAX; MAX_REGISTRATIONS];
        if !policy.prefer.is_empty() {
            let probes = (policy.prefer.len() as u64)
                .checked_mul(target_count as u64)
                .ok_or_else(|| ConsumerPreparationError::Runtime(invalid()))?;
            let limit = budget.remaining(W::ProviderProbes);
            if !pay(budget, W::ProviderProbes, probes) {
                return Err(ConsumerPreparationError::Runtime(
                    CoreError::LimitExceeded {
                        resource: K::BindingAndContributorProbesPerAdmissionMax,
                        limit,
                        requested: Some(probes),
                        observed: None,
                        context: context(),
                    },
                ));
            }
            for (rank, &preferred) in policy.prefer.iter().enumerate() {
                for (i, target) in self.targets.iter().enumerate() {
                    if target.binding == preferred && provider_ranks[i] == usize::MAX {
                        provider_ranks[i] = rank;
                    }
                }
            }
        }
        let mut provider_order = [0usize; MAX_REGISTRATIONS];
        for (i, slot) in provider_order.iter_mut().take(target_count).enumerate() {
            *slot = i;
        }
        provider_order[..target_count].sort_unstable_by_key(|&i| (provider_ranks[i], i));

        let mut prepared_defs = ConsumerInterfaceBuilder::new(bank);
        let mut support = ConsumerSupportReport::new(bank, support_limit);
        let mut content_constructions = 0usize;

        // Stage-scoped temporary scratch backed by ConsumerAdmission:
        // resizes to each stage's actual live requirement instead of pinning
        // the entire per-operation ceiling across qualification.
        let admission = ConsumerAdmission::new(bank, limits);
        let mut walk_scratch = admission
            .temporary(0)
            .map_err(ConsumerPreparationError::Runtime)?;
        let mut cursor = admission
            .admit_located(thing, policy.document_uri, &mut walk_scratch, budget)
            .map_err(|error| match error {
                AdmissionError::Input(cause) => map_td_error(thing, cause),
                AdmissionError::Runtime(error) => ConsumerPreparationError::Runtime(error),
            })?;

        // Complete the whole-TD scope & URI walk into bounded fixed-size chunks
        // (never triggering an unchecked Vec reallocation over LargestContiguousAllocationBytesMax).
        let mut walk_storage = admission
            .temporary(0)
            .map_err(ConsumerPreparationError::Runtime)?;
        let mut walked_scopes: ChunkedVec<WalkedScope, WALK_CHUNK_SIZE> = ChunkedVec::new();
        let mut walked_forms: ChunkedVec<WalkedForm, WALK_CHUNK_SIZE> = ChunkedVec::new();
        let mut current_scope: Option<WalkedScope> = None;
        loop {
            debit(budget, W::PlanningItems, 1).map_err(ConsumerPreparationError::Runtime)?;
            walk_scratch
                .resize(
                    cursor
                        .next_step_temporary_bytes()
                        .map_err(|e| map_td_error(thing, e))?,
                )
                .map_err(ConsumerPreparationError::Runtime)?;
            let before = credits(budget);
            match cursor.step(budget, false) {
                Err(cause) => return Err(map_td_error(thing, cause)),
                Ok(ValidatedProducerStep::Done) => {
                    if let Some(scope) = current_scope.take() {
                        walked_scopes
                            .push(scope, limits, &mut walk_storage)
                            .map_err(ConsumerPreparationError::Runtime)?;
                    }
                    break;
                }
                Ok(ValidatedProducerStep::Pending) if before == credits(budget) => {
                    return Err(ConsumerPreparationError::Runtime(busy()));
                }
                Ok(ValidatedProducerStep::Pending) => continue,
                Ok(ValidatedProducerStep::Ready(ValidatedProducerEvent::Scope {
                    scope,
                    forms,
                })) => {
                    if let Some(prev) = current_scope.take() {
                        walked_scopes
                            .push(prev, limits, &mut walk_storage)
                            .map_err(ConsumerPreparationError::Runtime)?;
                    }
                    if forms.is_some_and(|count| count > 0) {
                        let name_len = match scope {
                            ValidatedProducerScope::Thing => 0,
                            ValidatedProducerScope::Property(n)
                            | ValidatedProducerScope::Action(n)
                            | ValidatedProducerScope::Event(n) => n.len(),
                        };
                        check_limit(
                            limits,
                            K::LargestContiguousAllocationBytesMax,
                            name_len as u64,
                        )
                        .map_err(ConsumerPreparationError::Runtime)?;
                        walk_storage
                            .grow(name_len as u64)
                            .map_err(ConsumerPreparationError::Runtime)?;
                        let site = checked_form_site(scope)
                            .map_err(ConsumerPreparationError::Runtime)?;
                        let start = walked_forms.len();
                        current_scope = Some(WalkedScope {
                            site,
                            forms_start: start,
                            forms_end: start,
                        });
                    }
                }
                Ok(ValidatedProducerStep::Ready(ValidatedProducerEvent::Form(form))) => {
                    if walked_forms.len() == MAX_FORMS {
                        return Err(ConsumerPreparationError::Runtime(busy()));
                    }
                    let walked = WalkedForm::try_new(&form, limits, &mut walk_storage)
                        .map_err(ConsumerPreparationError::Runtime)?;
                    walked_forms
                        .push(walked, limits, &mut walk_storage)
                        .map_err(ConsumerPreparationError::Runtime)?;
                    if let Some(scope) = current_scope.as_mut() {
                        scope.forms_end = walked_forms.len();
                    }
                }
            }
            cursor.acknowledge();
        }
        // Shrink walk_scratch to ONLY the minimal post-Done cursor backing kept
        // beside indexed semantic loans.
        walk_scratch
            .resize(
                cursor
                    .next_step_temporary_bytes()
                    .map_err(|e| map_td_error(thing, e))?,
            )
            .map_err(ConsumerPreparationError::Runtime)?;

        let mut qualification = FormQualification {
            targets: &self.targets,
            provider_order: &provider_order[..target_count],
            provider_ranks: &provider_ranks,
            limits,
            admission: &admission,
            reuse,
            retained: RetainedPreparation {
                cleanup: 4,
                items: 0,
                bytes: 0,
            },
            content_constructions: &mut content_constructions,
        };
        let mut ordinal = 0u32;

        let mut obligations = [(AffordanceSite::Thing, Operation::ReadProperty); MAX_OPERATIONS];
        let mut obligation_count = 0;
        'scopes: for scope in walked_scopes.iter() {
            let site = &scope.site;
            let scope_form_count = scope.forms_end - scope.forms_start;
            if scope_form_count == 0 {
                continue;
            }
            // Check and fund the sibling RelatedForm slice before allocating it.
            let related_bytes = (scope_form_count * size_of::<RelatedForm<'_>>()) as u64;
            check_limit(
                limits,
                K::LargestContiguousAllocationBytesMax,
                related_bytes,
            )
            .map_err(ConsumerPreparationError::Runtime)?;
            let _related_scratch = admission
                .temporary(related_bytes)
                .map_err(ConsumerPreparationError::Runtime)?;
            let mut related_forms = Vec::new();
            related_forms
                .try_reserve_exact(scope_form_count)
                .map_err(|_| ConsumerPreparationError::Runtime(busy()))?;
            for form_pos in scope.forms_start..scope.forms_end {
                let form = walked_forms.get(form_pos);
                related_forms.push(RelatedForm {
                    form_index: form.index,
                    target: &form.resolved_href,
                    target_is_absolute: form.resolved_href_is_absolute,
                    content_type: &form.content_type,
                    subprotocol: form.subprotocol.as_deref(),
                    declared_operations: form.declared_operations.as_deref(),
                    effective_operations: &form.effective_operations,
                });
            }

            // Collect all distinct described operations for this scope in TD
            // order on the stack (zero heap allocation).
            let mut described_ops = [Operation::ReadProperty; MAX_SITE_OPERATIONS];
            let mut described_count = 0usize;
            for form_pos in scope.forms_start..scope.forms_end {
                let form = walked_forms.get(form_pos);
                for &op in &form.effective_operations {
                    if !described_ops[..described_count].contains(&op) {
                        if described_count == MAX_SITE_OPERATIONS {
                            return Err(ConsumerPreparationError::Runtime(busy()));
                        }
                        described_ops[described_count] = op;
                        described_count += 1;
                    }
                }
            }
            if described_count == 0 {
                continue;
            }
            let described_ops = &described_ops[..described_count];
            if mode.requires_complete_interface() {
                for &operation in described_ops {
                    let obligation = obligations
                        .get_mut(obligation_count)
                        .ok_or_else(|| ConsumerPreparationError::Runtime(busy()))?;
                    *obligation = (site.site(), operation);
                    obligation_count += 1;
                }
            }

            let selectors = mode
                .selectors(site, described_ops, budget)
                .map_err(ConsumerPreparationError::Runtime)?;
            let mut states = [ObligationState::Pending(None); MAX_SITE_OPERATIONS];

            for form_pos in scope.forms_start..scope.forms_end {
                let form = walked_forms.get(form_pos);
                let index = form.index;
                let mut checks = [None; MAX_SITE_OPERATIONS];
                let mut seen_in_form = [false; MAX_SITE_OPERATIONS];
                let mut count = 0;

                for &operation in &form.effective_operations {
                    debit(budget, W::PlanningItems, 1)
                        .map_err(ConsumerPreparationError::Runtime)?;
                    let plan = PlanId::new(SlotIndex::new(ordinal), Generation::INITIAL);
                    ordinal = ordinal
                        .checked_add(1)
                        .ok_or_else(|| ConsumerPreparationError::Runtime(busy()))?;
                    let slot = described_ops
                        .iter()
                        .position(|&op| op == operation)
                        .expect("collected from same scope");
                    if ::core::mem::replace(&mut seen_in_form[slot], true) {
                        continue;
                    }
                    let Some(pin) = selectors[slot] else {
                        continue;
                    };
                    let mut check = None;
                    let initial = if !is_finite_operation(site, operation) {
                        states[slot].note_unsupported(ConsumerUnsupported::Operation);
                        ConsumerQualification::Unsupported(ConsumerUnsupported::Operation)
                    } else if pin.form.is_some_and(|f| f != index) {
                        ConsumerQualification::Excluded
                    } else if mode.selects() && states[slot].is_decided() {
                        ConsumerQualification::Unexamined
                    } else if form.resolved_href.len() > 256 {
                        states[slot].note_unsupported(ConsumerUnsupported::Target);
                        ConsumerQualification::Unsupported(ConsumerUnsupported::Target)
                    } else {
                        check = Some((slot, pin.binding));
                        ConsumerQualification::Unexamined
                    };

                    if site_name(site).len() > 256 {
                        return Err(ConsumerPreparationError::UnsupportedObligation {
                            site: site.clone(),
                            operation,
                            reason: ConsumerUnsupported::Target,
                            core: unsupported(),
                        });
                    }
                    let entry = if mode.reports_all() {
                        Some(
                            support
                                .record(limits, site, index, operation, initial, false)
                                .map_err(ConsumerPreparationError::Runtime)?,
                        )
                    } else {
                        None
                    };
                    if let Some((slot, binding)) = check {
                        checks[count] = Some(FormCheck {
                            slot,
                            operation,
                            plan,
                            binding,
                            entry,
                        });
                        count += 1;
                    }
                }

                if count != 0 {
                    // Fund the semantic arena ONLY for the duration of this Form loan.
                    let _semantic_scratch = admission
                        .temporary(ResolvedSemanticDocument::capacity_bytes())
                        .map_err(ConsumerPreparationError::Runtime)?;
                    let checks_iter = || checks[..count].iter().flatten().copied();
                    let resolved = cursor.with_indexed_form_semantics(
                        site.loan(),
                        index,
                        budget,
                        |document, _scratch, budget| -> Result<(), ConsumerPreparationError> {
                            let facts = document.form(site.owner(), index).ok_or_else(|| {
                                ConsumerPreparationError::Runtime(unsupported())
                            })?;
                            let loan = FormLoan {
                                document,
                                target: &form.resolved_href,
                                site,
                                index,
                                content_type: facts.content_type,
                                subprotocol: facts.subprotocol,
                                related_forms: &related_forms,
                            };
                            for check in checks_iter() {
                                let mut selected = false;
                                let status = match qualification
                                    .qualify(loan, check, budget)
                                    .map_err(ConsumerPreparationError::Runtime)?
                                {
                                    FormOutcome::Unsupported(reason) => {
                                        states[check.slot].note_unsupported(reason);
                                        ConsumerQualification::Unsupported(reason)
                                    }
                                    FormOutcome::Limited { form, limit } => {
                                        states[check.slot].note_limit(form, limit);
                                        ConsumerQualification::Limited(limit)
                                    }
                                    FormOutcome::Ambiguous => {
                                        match mode {
                                            Assessment::Required(_) | Assessment::Complete(_) => {
                                                return Err(
                                                    ConsumerPreparationError::AmbiguousObligation {
                                                        site: site.clone(),
                                                        operation: check.operation,
                                                        form: index,
                                                        core: ambiguous(check.operation, index),
                                                    },
                                                );
                                            }
                                            Assessment::Inventory(_) => {}
                                        }
                                        ConsumerQualification::Ambiguous
                                    }
                                    FormOutcome::Unique(candidate) => {
                                        let binding = candidate.binding;
                                        if mode.selects() {
                                            qualification.retained = candidate.retained;
                                            let def = candidate
                                                .into_definition_input(loan, check.plan, bank)
                                                .map_err(ConsumerPreparationError::Runtime)?;
                                            prepared_defs
                                                .push(def)
                                                .map_err(ConsumerPreparationError::Runtime)?;
                                            states[check.slot] = ObligationState::Selected;
                                            selected = true;
                                        }
                                        ConsumerQualification::Qualified(binding)
                                    }
                                };
                                if let Some(entry) = check.entry {
                                    let row = &mut support.entries[entry];
                                    row.qualification = status;
                                    row.selected = selected;
                                } else if selected && mode.records_selected_support() {
                                    support
                                        .record(limits, site, index, check.operation, status, true)
                                        .map_err(ConsumerPreparationError::Runtime)?;
                                }
                            }
                            Ok(())
                        },
                    );
                    match resolved {
                        Ok(Some(outcome)) => outcome?,
                        Err(ValidatedSemanticError::Admission(cause)) => {
                            return Err(map_td_error(thing, cause));
                        }
                        Ok(None)
                        | Err(ValidatedSemanticError::Resolution(SemanticError::Allocation)) => {
                            return Err(ConsumerPreparationError::Runtime(busy()));
                        }
                        Err(ValidatedSemanticError::Resolution(SemanticError::Limit(limit))) => {
                            for check in checks_iter() {
                                states[check.slot].note_limit(index, limit);
                                if let Some(entry) = check.entry {
                                    support.entries[entry].qualification =
                                        ConsumerQualification::Limited(limit);
                                }
                            }
                        }
                        Err(ValidatedSemanticError::Resolution(
                            SemanticError::UnsupportedContext
                            | SemanticError::UnsupportedDependency,
                        )) => {
                            for check in checks_iter() {
                                states[check.slot]
                                    .note_unsupported(ConsumerUnsupported::SemanticMeaning);
                                if let Some(entry) = check.entry {
                                    support.entries[entry].qualification =
                                        ConsumerQualification::Unsupported(
                                            ConsumerUnsupported::SemanticMeaning,
                                        );
                                }
                            }
                        }
                    }
                }

                if matches!(mode, Assessment::Required(requests) if prepared_defs.definitions().len() == requests.len())
                {
                    break 'scopes;
                }
            }

            // Coverage is established only when each selected obligation has
            // one usable Form. Keep the first limiting alternative on failure.
            if mode.selects() {
                for (slot, &operation) in described_ops.iter().enumerate() {
                    if selectors[slot].is_none() {
                        continue;
                    }
                    let error = match states[slot] {
                        ObligationState::Selected => continue,
                        ObligationState::Limited { form, limit } => {
                            ConsumerPreparationError::SemanticLimit {
                                site: site.clone(),
                                operation,
                                form,
                                limit,
                                core: CoreError::Selection {
                                    reason: SelectionFailureReason::SemanticResolutionLimit(limit),
                                    context: ErrorContext::new(
                                        ErrorPhase::Prepare,
                                        RetryClass::Never,
                                    )
                                    .with_operation(operation)
                                    .with_form_index(form),
                                },
                            }
                        }
                        ObligationState::Pending(reason) => {
                            ConsumerPreparationError::UnsupportedObligation {
                                site: site.clone(),
                                operation,
                                reason: reason.unwrap_or(ConsumerUnsupported::NoCompleteProvider),
                                core: unsupported(),
                            }
                        }
                    };
                    return Err(error);
                }
            }
        }

        drop((cursor, walk_scratch, walked_forms));
        match mode {
            Assessment::Required(requests) => {
                if let Some(req) = requests.iter().find(|req| {
                    !prepared_defs.definitions().iter().any(|d| {
                        d.operation() == req.operation && matches_site(d.affordance(), req.site)
                    })
                }) {
                    return Err(ConsumerPreparationError::UnsupportedObligation {
                        site: form_site_from_affordance(req.site),
                        operation: req.operation,
                        reason: ConsumerUnsupported::NoCompleteProvider,
                        core: unsupported(),
                    });
                }
                Ok(Assessed::Operations(PreparedConsumer {
                    definitions: prepared_defs,
                    support,
                    content_constructions,
                }))
            }
            Assessment::Complete(_) if obligation_count == 0 => {
                Err(ConsumerPreparationError::EmptyInterface {
                    core: unsupported(),
                })
            }
            Assessment::Complete(_) => prepared_defs
                .finish(
                    thing.id.as_ref().map(|id| id.as_str()),
                    &obligations[..obligation_count],
                )
                .map(Assessed::Complete)
                .map_err(ConsumerPreparationError::Runtime),
            Assessment::Inventory(_) => Ok(Assessed::Inventory(support)),
        }
    }
}

/// Fixed-block paged vector that checks and reserves every physical chunk and
/// spine allocation against `LargestContiguousAllocationBytesMax` BEFORE
/// requesting storage from the allocator, preventing large Vec reallocations.
struct ChunkedVec<T, const CHUNK: usize> {
    chunks: Vec<Vec<T>>,
    len: usize,
}

impl<T, const CHUNK: usize> ChunkedVec<T, CHUNK> {
    fn new() -> Self {
        Self {
            chunks: Vec::new(),
            len: 0,
        }
    }

    fn len(&self) -> usize {
        self.len
    }

    fn push(
        &mut self,
        value: T,
        limits: &ResourceLimits,
        storage: &mut AdmissionBytes<'_>,
    ) -> CoreResult<()> {
        let need_chunk = self
            .chunks
            .last()
            .is_none_or(|chunk| chunk.len() == CHUNK);
        if need_chunk {
            if self.chunks.len() == self.chunks.capacity() {
                let next_cap = self.chunks.capacity() + 8;
                let total_spine = (next_cap * size_of::<Vec<T>>()) as u64;
                check_limit(limits, K::LargestContiguousAllocationBytesMax, total_spine)?;
                let old_bytes = (self.chunks.capacity() * size_of::<Vec<T>>()) as u64;
                storage.grow(total_spine)?;
                if self.chunks.try_reserve_exact(8).is_err() {
                    storage.release(total_spine);
                    return Err(busy());
                }
                storage.release(old_bytes);
            }
            let chunk_bytes = (CHUNK * size_of::<T>()) as u64;
            check_limit(limits, K::LargestContiguousAllocationBytesMax, chunk_bytes)?;
            storage.grow(chunk_bytes)?;
            let mut chunk = Vec::new();
            if chunk.try_reserve_exact(CHUNK).is_err() {
                storage.release(chunk_bytes);
                return Err(busy());
            }
            self.chunks.push(chunk);
        }
        self.chunks.last_mut().unwrap().push(value);
        self.len += 1;
        Ok(())
    }

    fn get(&self, index: usize) -> &T {
        &self.chunks[index / CHUNK][index % CHUNK]
    }

    fn iter(&self) -> impl Iterator<Item = &T> {
        self.chunks.iter().flat_map(|chunk| chunk.iter())
    }
}

struct WalkedScope {
    site: FormSite,
    forms_start: usize,
    forms_end: usize,
}

struct WalkedForm {
    index: u32,
    resolved_href: Box<str>,
    resolved_href_is_absolute: bool,
    content_type: Box<str>,
    subprotocol: Option<Box<str>>,
    declared_operations: Option<Vec<Operation>>,
    effective_operations: Vec<Operation>,
}

impl WalkedForm {
    fn try_new(
        form: &ValidatedProducerForm<'_>,
        limits: &ResourceLimits,
        storage: &mut AdmissionBytes<'_>,
    ) -> CoreResult<Self> {
        let resolved_href = alloc_str(form.resolved_href, limits, storage)?;
        let content_type = alloc_str(form.content_type, limits, storage)?;
        let subprotocol = match form.subprotocol {
            Some(sp) => Some(alloc_str(sp, limits, storage)?),
            None => None,
        };
        let declared_operations = match form.declared_operations {
            Some(ops) => Some(alloc_ops(ops, limits, storage)?),
            None => None,
        };
        let effective_operations = alloc_ops(form.effective_operations, limits, storage)?;
        Ok(Self {
            index: form.index,
            resolved_href,
            resolved_href_is_absolute: form.resolved_href_is_absolute,
            content_type,
            subprotocol,
            declared_operations,
            effective_operations,
        })
    }
}

fn alloc_str(
    s: &str,
    limits: &ResourceLimits,
    storage: &mut AdmissionBytes<'_>,
) -> CoreResult<Box<str>> {
    let bytes = s.len() as u64;
    check_limit(limits, K::LargestContiguousAllocationBytesMax, bytes)?;
    storage.grow(bytes)?;
    let mut owned = alloc::string::String::new();
    if owned.try_reserve_exact(s.len()).is_err() {
        storage.release(bytes);
        return Err(busy());
    }
    owned.push_str(s);
    Ok(owned.into_boxed_str())
}

fn alloc_ops(
    ops: &[Operation],
    limits: &ResourceLimits,
    storage: &mut AdmissionBytes<'_>,
) -> CoreResult<Vec<Operation>> {
    let bytes = (ops.len() * size_of::<Operation>()) as u64;
    check_limit(limits, K::LargestContiguousAllocationBytesMax, bytes)?;
    storage.grow(bytes)?;
    let mut owned = Vec::new();
    if owned.try_reserve_exact(ops.len()).is_err() {
        storage.release(bytes);
        return Err(busy());
    }
    owned.extend_from_slice(ops);
    Ok(owned)
}

fn checked_form_site(scope: ValidatedProducerScope<'_>) -> CoreResult<FormSite> {
    let alloc_name = |name: &str| -> CoreResult<alloc::string::String> {
        let mut owned = alloc::string::String::new();
        owned.try_reserve_exact(name.len()).map_err(|_| busy())?;
        owned.push_str(name);
        Ok(owned)
    };
    Ok(match scope {
        ValidatedProducerScope::Thing => FormSite::Thing,
        ValidatedProducerScope::Property(n) => FormSite::Property(alloc_name(n)?),
        ValidatedProducerScope::Action(n) => FormSite::Action(alloc_name(n)?),
        ValidatedProducerScope::Event(n) => FormSite::Event(alloc_name(n)?),
    })
}

fn clone_site_fallible(site: &FormSite) -> CoreResult<FormSite> {
    let alloc_name = |name: &str| -> CoreResult<alloc::string::String> {
        let mut owned = alloc::string::String::new();
        owned.try_reserve_exact(name.len()).map_err(|_| busy())?;
        owned.push_str(name);
        Ok(owned)
    };
    Ok(match site {
        FormSite::Thing => FormSite::Thing,
        FormSite::Property(n) => FormSite::Property(alloc_name(n)?),
        FormSite::Action(n) => FormSite::Action(alloc_name(n)?),
        FormSite::Event(n) => FormSite::Event(alloc_name(n)?),
    })
}

fn grow_reservation(
    lease: &mut HostCapacityReservation,
    kind: K,
    limits: &ResourceLimits,
    delta: u64,
) -> CoreResult<()> {
    if delta == 0 {
        return Ok(());
    }
    let ceiling = limits.get(kind).unwrap_or(0);
    if lease.try_grow_up_to(delta, ceiling) {
        Ok(())
    } else {
        Err(CoreError::LimitExceeded {
            resource: kind,
            limit: ceiling,
            requested: Some(delta),
            observed: None,
            context: context(),
        })
    }
}

#[derive(Clone, Copy)]
enum ObligationState {
    Pending(Option<ConsumerUnsupported>),
    Selected,
    Limited { form: u32, limit: SemanticLimit },
}

impl ObligationState {
    fn is_decided(self) -> bool {
        matches!(self, Self::Selected)
    }

    fn note_unsupported(&mut self, reason: ConsumerUnsupported) {
        if matches!(self, Self::Pending(None)) {
            *self = Self::Pending(Some(reason));
        }
    }

    fn note_limit(&mut self, form: u32, limit: SemanticLimit) {
        if matches!(self, Self::Pending(_)) {
            *self = Self::Limited { form, limit };
        }
    }
}

enum Assessed {
    Complete(PreparedConsumerInterface),
    Operations(PreparedConsumer),
    Inventory(ConsumerSupportReport),
}

#[derive(Clone, Copy)]
enum Assessment<'a> {
    Complete(ConsumerSelectionPolicy<'a>),
    Required(&'a [ConsumerOperation<'a>]),
    Inventory(ConsumerSelectionPolicy<'a>),
}
impl<'a> Assessment<'a> {
    fn policy(self) -> ConsumerSelectionPolicy<'a> {
        match self {
            Self::Complete(policy) | Self::Inventory(policy) => policy,
            Self::Required(_) => ConsumerSelectionPolicy::default(),
        }
    }

    fn requires_complete_interface(self) -> bool {
        matches!(self, Self::Complete(_))
    }

    fn reports_all(self) -> bool {
        matches!(self, Self::Inventory(_))
    }

    fn records_selected_support(self) -> bool {
        matches!(self, Self::Required(_))
    }

    fn selects(self) -> bool {
        !matches!(self, Self::Inventory(_))
    }

    fn selectors(
        self,
        site: &FormSite,
        operations: &[Operation],
        budget: &mut WorkBudget,
    ) -> CoreResult<[Option<ConsumerSelector>; MAX_SITE_OPERATIONS]> {
        let requests = match self {
            Self::Complete(policy) | Self::Inventory(policy) => {
                return Ok([Some(policy.selector); MAX_SITE_OPERATIONS]);
            }
            Self::Required(requests) => requests,
        };
        let mut selectors = [None; MAX_SITE_OPERATIONS];
        if site_name(site).len() <= 256 && !operations.is_empty() {
            debit(
                budget,
                W::PlanningItems,
                (requests.len() * (site_name(site).len() + 1)) as u64,
            )?;
            for request in requests
                .iter()
                .filter(|request| request.site == site.site())
            {
                if let Some(slot) = operations.iter().position(|&op| op == request.operation) {
                    if selectors[slot].replace(request.selector).is_some() {
                        return Err(invalid());
                    }
                }
            }
        }
        Ok(selectors)
    }
}

fn is_finite_operation(site: &FormSite, operation: Operation) -> bool {
    match site {
        FormSite::Thing => THING_OPERATIONS.contains(&operation),
        FormSite::Property(_) => {
            matches!(operation, Operation::ReadProperty | Operation::WriteProperty)
        }
        FormSite::Action(_) => operation == Operation::InvokeAction,
        FormSite::Event(_) => false,
    }
}

fn matches_site(target: &AffordanceTarget, site: AffordanceSite<'_>) -> bool {
    match (target, site) {
        (AffordanceTarget::Thing, AffordanceSite::Thing) => true,
        (AffordanceTarget::Property(a), AffordanceSite::Property(b))
        | (AffordanceTarget::Action(a), AffordanceSite::Action(b))
        | (AffordanceTarget::Event(a), AffordanceSite::Event(b)) => a.as_ref() == b,
        _ => false,
    }
}

fn form_site_from_affordance(site: AffordanceSite<'_>) -> FormSite {
    match site {
        AffordanceSite::Thing => FormSite::Thing,
        AffordanceSite::Property(n) => FormSite::Property(n.into()),
        AffordanceSite::Action(n) => FormSite::Action(n.into()),
        AffordanceSite::Event(n) => FormSite::Event(n.into()),
    }
}

fn map_td_error(thing: &Thing, cause: ValidatedThingCause) -> ConsumerPreparationError {
    let core = crate::producer_property_read::td_error(cause);
    match cause {
        ValidatedThingCause::Invalid(inv) => {
            let site = match inv.owner_kind() {
                ValidatedThingOwnerKind::Thing => Some(FormSite::Thing),
                ValidatedThingOwnerKind::Property => inv
                    .owner_name(thing)
                    .map(|name| FormSite::Property(name.into())),
                ValidatedThingOwnerKind::Action => inv
                    .owner_name(thing)
                    .map(|name| FormSite::Action(name.into())),
                ValidatedThingOwnerKind::Event => inv
                    .owner_name(thing)
                    .map(|name| FormSite::Event(name.into())),
                ValidatedThingOwnerKind::SecurityDefinition => None,
            };
            ConsumerPreparationError::InvalidInput {
                site,
                field: inv.field_name(),
                form: inv.form_index().map(|i| i as u32),
                kind: inv.kind(),
                core,
            }
        }
        _ => ConsumerPreparationError::Runtime(core),
    }
}

#[derive(Clone, Copy)]
struct FormCheck {
    slot: usize,
    operation: Operation,
    plan: PlanId,
    binding: Option<BindingId>,
    entry: Option<usize>,
}

#[derive(Clone, Copy)]
struct FormLoan<'a> {
    document: &'a ResolvedSemanticDocument<'a>,
    target: &'a str,
    site: &'a FormSite,
    index: u32,
    content_type: &'a str,
    subprotocol: Option<&'a str>,
    related_forms: &'a [RelatedForm<'a>],
}

#[derive(Clone, Copy)]
struct RetainedPreparation {
    cleanup: u64,
    items: u64,
    bytes: u64,
}

enum FormOutcome {
    Unsupported(ConsumerUnsupported),
    Limited { form: u32, limit: SemanticLimit },
    Unique(QualifiedForm),
    Ambiguous,
}

struct QualifiedForm {
    target_index: usize,
    binding: BindingId,
    convention: Option<WireConvention>,
    configuration: ConsumerBindingConfiguration,
    content: Arc<PreparedConsumerContent>,
    compiled: CompletedCompilation,
    retained: RetainedPreparation,
}
impl QualifiedForm {
    fn into_definition_input(
        mut self,
        form: FormLoan<'_>,
        plan: PlanId,
        bank: &Arc<HostResourceAccounts>,
    ) -> CoreResult<ConsumerDefinitionInput> {
        let bytes = (form.target.len() + 256 + form.content_type.len()) as u64;
        let mut funding = reserve(bank, &[(K::EngineLiveBytesGlobalMax, bytes)])?;
        self.compiled.funding.append(&mut funding);
        Ok(ConsumerDefinitionInput {
            content: self.content,
            binding: self.binding,
            form: form.index,
            plan,
            target: form.target.into(),
            artifact: self.compiled.artifact,
            configuration: self.configuration,
            content_type: form.content_type.into(),
            funding: self.compiled.funding,
        })
    }
}

fn is_strictly_preferred_same_convention(
    ranks: &[usize; MAX_REGISTRATIONS],
    winner_index: usize,
    winner_convention: Option<WireConvention>,
    challenger_index: usize,
    challenger_convention: Option<WireConvention>,
) -> bool {
    let Some(winner_conv) = winner_convention else {
        return false;
    };
    if challenger_convention != Some(winner_conv) {
        return false;
    }
    let w = ranks[winner_index];
    let c = ranks[challenger_index];
    w != usize::MAX && w < c
}

struct FormQualification<'a> {
    targets: &'a [ConsumerPreparationTarget],
    provider_order: &'a [usize],
    provider_ranks: &'a [usize; MAX_REGISTRATIONS],
    limits: &'a ResourceLimits,
    admission: &'a ConsumerAdmission<'a>,
    reuse: Option<&'a Arc<PreparedConsumerContent>>,
    retained: RetainedPreparation,
    content_constructions: &'a mut usize,
}
impl FormQualification<'_> {
    fn qualify(
        &mut self,
        form: FormLoan<'_>,
        check: FormCheck,
        budget: &mut WorkBudget,
    ) -> CoreResult<FormOutcome> {
        debit(
            budget,
            W::PlanningItems,
            256 + crate::security::PREPARATION_WORK,
        )?;
        debit(budget, W::CleanupItems, crate::security::CLEANUP_WORK)?;
        let _security_temporary = self
            .admission
            .temporary(crate::security::TEMPORARY_BYTES)?;
        let mut refusal = ConsumerUnsupported::CommonMeaning;
        let mut limited = None;
        let expression =
            match crate::security::prepare_security(form.document, form.site.owner(), form.index) {
                Ok(expression) => expression,
                Err(CoreError::UnsupportedOperation(_)) => {
                    return Ok(FormOutcome::Unsupported(refusal));
                }
                Err(error) => return Err(error),
            };

        for security in expression.alternatives()? {
            let content = match common_content(
                security,
                form.document,
                form.target,
                form.site,
                form.index,
                check.operation,
                self.limits,
                self.retained.cleanup,
                self.admission,
                self.reuse,
                self.content_constructions,
                budget,
            ) {
                Ok(content) => content,
                Err(CoreError::UnsupportedOperation(_)) => continue,
                Err(error) => return Err(error),
            };
            let effective_roles = EffectiveDataRoles {
                has_input: content.schemas().input().is_some(),
                has_output: content.schemas().has_output(),
                has_uri_variables: content.uri_variables().is_dynamic(),
                additional_response_count: content.responses().map_or(0, |r| r.additional().len()),
            };
            refusal = ConsumerUnsupported::NoCompleteProvider;
            let mut chosen: Option<QualifiedForm> = None;
            let mut retained = self.retained;
            for &target_index in self.provider_order {
                let profile = &self.targets[target_index];
                if check
                    .binding
                    .is_some_and(|binding| binding != profile.binding)
                {
                    continue;
                }
                if let Some(winner) = &chosen {
                    if is_strictly_preferred_same_convention(
                        self.provider_ranks,
                        winner.target_index,
                        winner.convention,
                        target_index,
                        profile.convention,
                    ) {
                        continue;
                    }
                }
                debit(budget, W::ProviderProbes, 1)?;
                let m = profile.compiler.consumer_metadata().unwrap();
                if form.target.len() > m.configuration.target_capacity() {
                    continue;
                }
                qualify_contract(m, self.limits)?;
                debit(budget, W::BindingPolls, m.contract.inspection_work + 2)?;
                let inspect = self
                    .admission
                    .temporary(m.contract.inspection_temporary_bytes)?;
                if !(profile.supports)(&content, form.content_type) {
                    continue;
                }
                let candidate = BindingCandidate::new(
                    profile.binding,
                    BindingGeneration::INITIAL,
                    m.configuration.configuration(),
                    m.configuration.native_compatibility(),
                    0,
                    0,
                );
                let input = BindingCompilerInput::operation_input(
                    check.plan,
                    candidate,
                    BindingArtifactRole::ConsumerCall,
                    ResolvedBindingInput {
                        operation: check.operation,
                        owner: form.site.owner(),
                        property: site_name(form.site),
                        form_index: form.index,
                        target: form.target,
                        content_type: Some(form.content_type),
                        subprotocol: form.subprotocol,
                        document: form.document,
                        selected_security: Some(content.security()),
                        related_forms: form.related_forms,
                        effective_roles,
                    },
                );
                let compiled = (|| {
                    let bounds = profile.compiler.bounds(&input)?;
                    // Release inspection scratch before acquiring the cursor.
                    drop(inspect);
                    let total = retained.with_candidate(self.limits, m, &bounds, &content)?;
                    let compiled = ConsumerCompilation::new(
                        &profile.compiler,
                        input,
                        bounds,
                        m,
                        self.admission,
                        budget,
                    )?
                    .run()?;
                    Ok((total, compiled))
                })();
                let (total, compiled) = match compiled {
                    Ok(compiled) => compiled,
                    Err(CoreError::UnsupportedOperation(_)) => continue,
                    Err(CoreError::Selection {
                        reason: SelectionFailureReason::SemanticResolutionLimit(limit),
                        context,
                    }) => {
                        limited.get_or_insert(FormOutcome::Limited {
                            form: context.form_index().unwrap_or(form.index),
                            limit,
                        });
                        continue;
                    }
                    Err(error) => return Err(error),
                };
                if chosen.is_some() {
                    return Ok(FormOutcome::Ambiguous);
                }
                retained = total;
                chosen = Some(QualifiedForm {
                    target_index,
                    binding: profile.binding,
                    convention: profile.convention,
                    configuration: m.configuration,
                    content: content.clone(),
                    compiled,
                    retained: total,
                });
            }
            if let Some(candidate) = chosen {
                return Ok(FormOutcome::Unique(candidate));
            }
        }
        Ok(limited.unwrap_or(FormOutcome::Unsupported(refusal)))
    }
}

impl RetainedPreparation {
    fn with_candidate(
        self,
        limits: &ResourceLimits,
        metadata: ConsumerCompilerMetadata,
        bounds: &BindingCompilerBounds,
        content: &PreparedConsumerContent,
    ) -> CoreResult<Self> {
        // The current winner, retained definitions and the new cursor/output
        // can all overlap until uniqueness is established.
        let cleanup = self
            .cleanup
            .checked_add(metadata.contract.artifact_drop_work)
            .and_then(|n| n.checked_add(content.drop_work() + 2))
            .ok_or_else(invalid)?;
        let rollback = cleanup
            .checked_add(content.drop_work())
            .and_then(|n| n.checked_add(metadata.contract.abort_work + 3))
            .ok_or_else(invalid)?;
        check_limit(limits, K::CleanupWorkItemsPerStepMax, rollback)?;
        let items = self
            .items
            .checked_add(u64::from(bounds.artifact().retained_items()))
            .ok_or_else(invalid)?;
        let bytes = self
            .bytes
            .checked_add(bounds.artifact().retained_bytes())
            .ok_or_else(invalid)?;
        check_limit(limits, K::BindingArtifactsPerThingMax, items)?;
        check_limit(limits, K::BindingArtifactBytesPerThingMax, bytes)?;
        Ok(Self {
            cleanup,
            items,
            bytes,
        })
    }
}

fn ambiguous(operation: Operation, form: u32) -> CoreError {
    CoreError::Selection {
        reason: SelectionFailureReason::AmbiguousBindingOwner,
        context: ErrorContext::new(ErrorPhase::Selection, RetryClass::Never)
            .with_operation(operation)
            .with_form_index(form),
    }
}
