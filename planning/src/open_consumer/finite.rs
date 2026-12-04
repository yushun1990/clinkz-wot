//! Complete-interface finite selection and bounded support inspection sharing
//! one TD walk, semantic lending boundary, and Form qualification engine.
use super::*;
use ::core::mem::size_of;
use alloc::boxed::Box;
use clinkz_wot_core::thing::AffordanceSite;
use clinkz_wot_td::semantic::{ResolvedSemanticDocument, SemanticError};

const MAX_OPERATIONS: usize = 128;
const MAX_FORMS: usize = 256;
const THING_OPERATIONS: [Operation; 5] = [
    Operation::ReadAllProperties,
    Operation::ReadMultipleProperties,
    Operation::WriteAllProperties,
    Operation::WriteMultipleProperties,
    Operation::QueryAllActions,
];
const MAX_SITE_OPERATIONS: usize = 18;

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
    /// The Form's complete meaning is unavailable under the TD semantic profile.
    SemanticMeaning,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConsumerQualification {
    /// Native qualification was skipped after the operation's selection decision.
    Unexamined,
    /// The Form is outside the explicit selector.
    Excluded,
    Unsupported(ConsumerUnsupported),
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
            | Self::AmbiguousObligation { core, .. }
            | Self::Runtime(core) => core,
        }
    }

    pub fn into_core(self) -> CoreError {
        match self {
            Self::InvalidInput { core, .. }
            | Self::EmptyInterface { core }
            | Self::UnsupportedObligation { core, .. }
            | Self::AmbiguousObligation { core, .. }
            | Self::Runtime(core) => core,
        }
    }
}

/// Independently funded support records for the assessed TD.
pub struct ConsumerSupportReport {
    entries: Vec<ConsumerSupport>,
    limit: usize,
    _funding: Vec<HostCapacityReservation>,
}
impl ConsumerSupportReport {
    pub fn entries(&self) -> &[ConsumerSupport] {
        &self.entries
    }

    fn record(
        &mut self,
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
        self.entries.push(ConsumerSupport {
            site: site.clone(),
            form,
            operation,
            qualification,
            selected,
        });
        Ok(index)
    }
}

pub struct PreparedConsumer {
    definitions: Vec<Arc<ConsumerDefinition>>,
    support: ConsumerSupportReport,
    content_constructions: usize,
}
impl PreparedConsumer {
    /// Actual common-content owners constructed during this preparation,
    /// including declined or competing candidates. Reuse qualifies borrowed
    /// meaning without constructing a replacement common owner.
    pub fn content_constructions(&self) -> usize {
        self.content_constructions
    }
    pub fn support(&self) -> &[ConsumerSupport] {
        self.support.entries()
    }
    pub fn definitions(&self) -> &[Arc<ConsumerDefinition>] {
        &self.definitions
    }
}

impl ConsumerRegistry {
    /// Prepare the complete described interface of an individual TD under the
    /// supplied deployment policy (ADR-0026 `PREP-ADMIT-001` & `PREP-SELECT-001`).
    ///
    /// Every distinct described `(site, effective_operation)` across Thing root,
    /// Properties, Actions, and Events must select a unique, completely
    /// supported realization. Redundant unsupported Forms alongside a usable
    /// alternative are permitted; ambiguity confined to a later unused fallback
    /// Form is permitted. Any uncovered or ambiguous required obligation refuses
    /// the entire Thing with a located [`ConsumerPreparationError`].
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_with_policy(
        &self,
        thing: &Thing,
        limits: &ResourceLimits,
        bank: Arc<HostResourceAccounts>,
        policy: ConsumerSelectionPolicy<'_>,
        budget: &mut WorkBudget,
        drive: impl FnMut(&mut ConsumerCompilation<'_>),
    ) -> Result<PreparedConsumer, ConsumerPreparationError> {
        self.assess(
            thing,
            limits,
            bank,
            Assessment::Complete(policy),
            None,
            budget,
            drive,
        )
    }

    /// Complete-interface preparation using optional strict pins and no soft
    /// preference or external document URI.
    pub fn prepare(
        &self,
        thing: &Thing,
        limits: &ResourceLimits,
        bank: Arc<HostResourceAccounts>,
        selector: ConsumerSelector,
        budget: &mut WorkBudget,
        drive: impl FnMut(&mut ConsumerCompilation<'_>),
    ) -> CoreResult<PreparedConsumer> {
        self.prepare_with_policy(
            thing,
            limits,
            bank,
            ConsumerSelectionPolicy {
                selector,
                prefer: &[],
                document_uri: None,
            },
            budget,
            drive,
        )
        .map_err(ConsumerPreparationError::into_core)
    }

    /// Low-level operation-scoped preparation for a required finite subset
    /// (retained for checked content reuse and mixed-family TDs until
    /// continuing Actions and Notifications join complete-interface admission).
    pub fn prepare_required(
        &self,
        thing: &Thing,
        limits: &ResourceLimits,
        bank: Arc<HostResourceAccounts>,
        required: &[ConsumerOperation<'_>],
        budget: &mut WorkBudget,
        drive: impl FnMut(&mut ConsumerCompilation<'_>),
    ) -> CoreResult<PreparedConsumer> {
        self.assess(
            thing,
            limits,
            bank,
            Assessment::Required(required),
            None,
            budget,
            drive,
        )
        .map_err(ConsumerPreparationError::into_core)
    }

    /// Qualify one existing semantic operation on the supplied TD and targets.
    /// Reuse compares the selected source meaning with the retained content.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_with_content(
        &self,
        thing: &Thing,
        limits: &ResourceLimits,
        bank: Arc<HostResourceAccounts>,
        selector: ConsumerSelector,
        content: &Arc<PreparedConsumerContent>,
        budget: &mut WorkBudget,
        drive: impl FnMut(&mut ConsumerCompilation<'_>),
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
        self.assess(
            thing,
            limits,
            bank,
            Assessment::Required(&required),
            Some(content),
            budget,
            drive,
        )
        .map_err(ConsumerPreparationError::into_core)
    }

    /// Bounded inspection using the same shared TD semantics and deployment
    /// policy as [`Self::prepare_with_policy`], without retaining definitions
    /// or creating a Thing. Invalid TDs return located
    /// [`ConsumerPreparationError::InvalidInput`].
    #[allow(clippy::too_many_arguments)]
    pub fn inspect_with_policy(
        &self,
        thing: &Thing,
        limits: &ResourceLimits,
        bank: Arc<HostResourceAccounts>,
        policy: ConsumerSelectionPolicy<'_>,
        budget: &mut WorkBudget,
        drive: impl FnMut(&mut ConsumerCompilation<'_>),
    ) -> Result<ConsumerSupportReport, ConsumerPreparationError> {
        self.assess(
            thing,
            limits,
            bank,
            Assessment::Inventory(policy),
            None,
            budget,
            drive,
        )
        .map(|result| result.support)
    }

    /// Independently qualify every Form and effective operation of the TD.
    /// Programs are disposed under their preparation backing. The report can
    /// contain ambiguity or unsupported entries even when nothing is selectable.
    pub fn inspect(
        &self,
        thing: &Thing,
        limits: &ResourceLimits,
        bank: Arc<HostResourceAccounts>,
        budget: &mut WorkBudget,
        drive: impl FnMut(&mut ConsumerCompilation<'_>),
    ) -> CoreResult<ConsumerSupportReport> {
        self.inspect_with_policy(
            thing,
            limits,
            bank,
            ConsumerSelectionPolicy::default(),
            budget,
            drive,
        )
        .map_err(ConsumerPreparationError::into_core)
    }

    #[allow(clippy::too_many_arguments)]
    fn assess(
        &self,
        thing: &Thing,
        limits: &ResourceLimits,
        bank: Arc<HostResourceAccounts>,
        mode: Assessment<'_>,
        reuse: Option<&Arc<PreparedConsumerContent>>,
        budget: &mut WorkBudget,
        mut drive: impl FnMut(&mut ConsumerCompilation<'_>),
    ) -> Result<PreparedConsumer, ConsumerPreparationError> {
        let (rows, definitions) = match mode {
            Assessment::Complete(_) => (MAX_OPERATIONS, MAX_OPERATIONS),
            Assessment::Required(requests) if (1..=MAX_OPERATIONS).contains(&requests.len()) => {
                (requests.len(), requests.len())
            }
            Assessment::Required(_) => return Err(ConsumerPreparationError::Runtime(invalid())),
            Assessment::Inventory(_) => (MAX_OPERATIONS, 0),
        };
        let support_bytes = (rows * size_of::<ConsumerSupport>()) as u64;
        let definition_bytes = (definitions * size_of::<Arc<ConsumerDefinition>>()) as u64;
        for bytes in [support_bytes, definition_bytes] {
            check_limit(limits, K::LargestContiguousAllocationBytesMax, bytes)
                .map_err(ConsumerPreparationError::Runtime)?;
        }
        let vector_bytes = support_bytes + definition_bytes + rows as u64 * 512;
        let report_funding = reserve(
            &bank,
            &[
                (K::EngineLiveBytesGlobalMax, vector_bytes),
                (K::CleanupItemsMax, rows as u64),
            ],
        )
        .map_err(ConsumerPreparationError::Runtime)?;
        let mut result = PreparedConsumer {
            definitions: Vec::new(),
            support: ConsumerSupportReport {
                entries: Vec::new(),
                limit: rows,
                _funding: report_funding,
            },
            content_constructions: 0,
        };
        result
            .definitions
            .try_reserve_exact(definitions)
            .map_err(|_| ConsumerPreparationError::Runtime(busy()))?;
        result
            .support
            .entries
            .try_reserve_exact(rows)
            .map_err(|_| ConsumerPreparationError::Runtime(busy()))?;

        // Fund the common TD walk and each semantic arena before lending any
        // resolved Form. The cursor spends the same Basic admission allowance.
        let common = limits
            .get(K::AdmissionTemporaryBytesPerOperationMax)
            .unwrap_or(0);
        let _scratch = reserve(
            &bank,
            &[
                (K::EngineLiveBytesGlobalMax, common),
                (K::AdmissionTemporaryBytesGlobalMax, common),
            ],
        )
        .map_err(ConsumerPreparationError::Runtime)?;
        let config = ValidatedThingAdmissionConfig::try_from_limits(limits)
            .map_err(|_| ConsumerPreparationError::Runtime(invalid()))?;
        let mut basic = ValidatedThingCursor::from_thing(
            thing,
            &config,
            AdmissionLedger::new(
                SlotIndex::new(0),
                Generation::INITIAL,
                0,
                common,
                0,
                0,
                0,
                0,
            ),
        );
        let document_uri = mode.policy().document_uri;
        let mut cursor = loop {
            let before = credits(budget);
            basic = match basic.step(budget, false) {
                ValidatedThingProgress::Complete(validated) => {
                    break validated.into_producer_with_document_uri(document_uri);
                }
                ValidatedThingProgress::Pending(next) => next,
                ValidatedThingProgress::Failed(cause) => {
                    return Err(map_td_error(thing, cause));
                }
            };
            if before == credits(budget) {
                return Err(ConsumerPreparationError::Runtime(busy()));
            }
        };

        // Complete the whole-TD scope & URI walk before opening any semantic
        // loan or running any Binding Compiler. This validates every Form URI
        // upfront and supplies complete sibling RelatedForm facts per scope.
        let mut walked_scopes: Vec<WalkedScope> = Vec::new();
        let mut walked_forms: Vec<WalkedForm> = Vec::new();
        let mut walk_funding: Vec<HostCapacityReservation> = Vec::new();
        let mut current_scope: Option<WalkedScope> = None;
        loop {
            debit(budget, W::PlanningItems, 1).map_err(ConsumerPreparationError::Runtime)?;
            let before = credits(budget);
            match cursor.step(budget, false) {
                Err(cause) => return Err(map_td_error(thing, cause)),
                Ok(ValidatedProducerStep::Done) => {
                    if let Some(scope) = current_scope.take() {
                        walked_scopes.push(scope);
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
                        walked_scopes.push(prev);
                    }
                    if forms.is_some_and(|count| count > 0) {
                        let site = FormSite::from_scope(scope);
                        let bytes = (size_of::<WalkedScope>() + site_name(&site).len()) as u64;
                        check_limit(limits, K::LargestContiguousAllocationBytesMax, bytes)
                            .map_err(ConsumerPreparationError::Runtime)?;
                        walk_funding.extend(
                            reserve(&bank, &[(K::EngineLiveBytesGlobalMax, bytes)])
                                .map_err(ConsumerPreparationError::Runtime)?,
                        );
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
                    let op_count = form.effective_operations.len()
                        + form.declared_operations.map_or(0, <[Operation]>::len);
                    let bytes = (size_of::<WalkedForm>()
                        + form.resolved_href.len()
                        + form.content_type.len()
                        + form.subprotocol.map_or(0, str::len)
                        + op_count * size_of::<Operation>()) as u64;
                    check_limit(limits, K::LargestContiguousAllocationBytesMax, bytes)
                        .map_err(ConsumerPreparationError::Runtime)?;
                    walk_funding.extend(
                        reserve(&bank, &[(K::EngineLiveBytesGlobalMax, bytes)])
                            .map_err(ConsumerPreparationError::Runtime)?,
                    );
                    walked_forms.push(WalkedForm {
                        index: form.index,
                        resolved_href: Box::from(form.resolved_href),
                        resolved_href_is_absolute: form.resolved_href_is_absolute,
                        content_type: Box::from(form.content_type),
                        subprotocol: form.subprotocol.map(Box::from),
                        declared_operations: form.declared_operations.map(|ops| ops.to_vec()),
                        effective_operations: form.effective_operations.to_vec(),
                    });
                    if let Some(scope) = current_scope.as_mut() {
                        scope.forms_end = walked_forms.len();
                    }
                }
            }
            cursor.acknowledge();
        }

        let mut qualification = FormQualification {
            targets: &self.targets,
            limits,
            bank: &bank,
            reuse,
            drive: &mut drive,
            retained: RetainedPreparation {
                cleanup: 4,
                items: 0,
                bytes: 0,
            },
            content_constructions: &mut result.content_constructions,
        };
        let policy = mode.policy();
        let mut ordinal = 0u32;

        for scope in &walked_scopes {
            let site = &scope.site;
            let scope_forms = &walked_forms[scope.forms_start..scope.forms_end];
            if scope_forms.is_empty() {
                continue;
            }
            // Build the sibling RelatedForm slice once for this scope.
            let mut related_forms = Vec::new();
            related_forms
                .try_reserve_exact(scope_forms.len())
                .map_err(|_| ConsumerPreparationError::Runtime(busy()))?;
            for form in scope_forms {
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

            // Collect all distinct described operations for this scope in TD order.
            let mut described_ops: Vec<Operation> = Vec::new();
            for form in scope_forms {
                for &op in &form.effective_operations {
                    if !described_ops.contains(&op) {
                        if described_ops.len() == MAX_SITE_OPERATIONS {
                            return Err(ConsumerPreparationError::Runtime(busy()));
                        }
                        described_ops.push(op);
                    }
                }
            }
            if described_ops.is_empty() {
                continue;
            }

            let selectors = mode
                .selectors(site, &described_ops, budget)
                .map_err(ConsumerPreparationError::Runtime)?;
            let mut states = [ObligationState::Pending(None); MAX_SITE_OPERATIONS];

            for form in scope_forms {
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
                    } else if mode.decides_once() && states[slot].is_decided() {
                        ConsumerQualification::Unexamined
                    } else if form.resolved_href.len() > 256 {
                        states[slot].note_unsupported(ConsumerUnsupported::Target);
                        ConsumerQualification::Unsupported(ConsumerUnsupported::Target)
                    } else {
                        check = Some((slot, pin.binding));
                        ConsumerQualification::Unexamined
                    };

                    let entry = if mode.reports_all() {
                        if site_name(site).len() > 256 {
                            return Err(ConsumerPreparationError::UnsupportedObligation {
                                site: site.clone(),
                                operation,
                                reason: ConsumerUnsupported::Target,
                                core: unsupported(),
                            });
                        }
                        Some(
                            result
                                .support
                                .record(site, index, operation, initial, false)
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
                                    .qualify(loan, check, policy.prefer, budget)
                                    .map_err(ConsumerPreparationError::Runtime)?
                                {
                                    FormOutcome::Unsupported(reason) => {
                                        states[check.slot].note_unsupported(reason);
                                        ConsumerQualification::Unsupported(reason)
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
                                        states[check.slot] = ObligationState::Ambiguous(index);
                                        ConsumerQualification::Ambiguous
                                    }
                                    FormOutcome::Unique(candidate) => {
                                        let binding = candidate.binding;
                                        if mode.selects() {
                                            qualification.retained = candidate.retained;
                                            result.definitions.push(
                                                candidate
                                                    .into_definition(loan, check.plan, &bank)
                                                    .map_err(ConsumerPreparationError::Runtime)?,
                                            );
                                            states[check.slot] = ObligationState::Selected;
                                            selected = true;
                                        }
                                        ConsumerQualification::Qualified(binding)
                                    }
                                };
                                if let Some(entry) = check.entry {
                                    let support = &mut result.support.entries[entry];
                                    support.qualification = status;
                                    support.selected = selected;
                                } else if selected {
                                    result
                                        .support
                                        .record(site, index, check.operation, status, true)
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
                        Err(ValidatedSemanticError::Resolution(
                            SemanticError::UnsupportedContext
                            | SemanticError::UnsupportedDependency
                            | SemanticError::Limit,
                        )) => {
                            for check in checks_iter() {
                                states[check.slot]
                                    .note_unsupported(ConsumerUnsupported::SemanticMeaning);
                                if let Some(entry) = check.entry {
                                    result.support.entries[entry].qualification =
                                        ConsumerQualification::Unsupported(
                                            ConsumerUnsupported::SemanticMeaning,
                                        );
                                }
                            }
                        }
                    }
                }

                if matches!(mode, Assessment::Required(requests) if result.definitions.len() == requests.len())
                {
                    drop((walked_forms, walked_scopes, walk_funding));
                    return Ok(result);
                }
            }

            // In Complete mode, every described obligation on this scope MUST be
            // uniquely covered before moving on or returning any definitions.
            if matches!(mode, Assessment::Complete(_)) {
                for (slot, &operation) in described_ops.iter().enumerate() {
                    match states[slot] {
                        ObligationState::Selected => {}
                        ObligationState::Ambiguous(form_idx) => {
                            return Err(ConsumerPreparationError::AmbiguousObligation {
                                site: site.clone(),
                                operation,
                                form: form_idx,
                                core: ambiguous(operation, form_idx),
                            });
                        }
                        ObligationState::Pending(reason) => {
                            let reason = reason.unwrap_or(ConsumerUnsupported::NoCompleteProvider);
                            return Err(ConsumerPreparationError::UnsupportedObligation {
                                site: site.clone(),
                                operation,
                                reason,
                                core: unsupported(),
                            });
                        }
                    }
                }
            }
        }

        drop((walked_forms, walked_scopes, walk_funding));
        match mode {
            Assessment::Required(requests) => {
                // Locate the first missing requested coordinate.
                let missing = requests.iter().find(|req| {
                    !result.definitions.iter().any(|d| {
                        d.operation() == req.operation && matches_site(d.affordance(), req.site)
                    })
                });
                match missing {
                    Some(req) => Err(ConsumerPreparationError::UnsupportedObligation {
                        site: form_site_from_affordance(req.site),
                        operation: req.operation,
                        reason: ConsumerUnsupported::NoCompleteProvider,
                        core: unsupported(),
                    }),
                    None => Ok(result),
                }
            }
            Assessment::Complete(_) if result.definitions.is_empty() => {
                Err(ConsumerPreparationError::EmptyInterface {
                    core: unsupported(),
                })
            }
            Assessment::Complete(_) | Assessment::Inventory(_) => Ok(result),
        }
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

#[derive(Clone, Copy)]
enum ObligationState {
    Pending(Option<ConsumerUnsupported>),
    Selected,
    Ambiguous(u32),
}

impl ObligationState {
    fn is_decided(self) -> bool {
        !matches!(self, Self::Pending(_))
    }

    fn note_unsupported(&mut self, reason: ConsumerUnsupported) {
        if let Self::Pending(slot) = self {
            slot.get_or_insert(reason);
        }
    }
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

    fn reports_all(self) -> bool {
        !matches!(self, Self::Required(_))
    }

    fn selects(self) -> bool {
        !matches!(self, Self::Inventory(_))
    }

    fn decides_once(self) -> bool {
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
    Unique(QualifiedForm),
    Ambiguous,
}

struct QualifiedForm {
    binding: BindingId,
    convention: Option<WireConvention>,
    configuration: ConsumerBindingConfiguration,
    content: Arc<PreparedConsumerContent>,
    compiled: CompletedCompilation,
    retained: RetainedPreparation,
}
impl QualifiedForm {
    fn into_definition(
        mut self,
        form: FormLoan<'_>,
        plan: PlanId,
        bank: &Arc<HostResourceAccounts>,
    ) -> CoreResult<Arc<ConsumerDefinition>> {
        let bytes =
            (size_of::<ConsumerDefinition>() + form.target.len() + 256 + form.content_type.len())
                as u64;
        let mut funding = reserve(bank, &[(K::EngineLiveBytesGlobalMax, bytes)])?;
        self.compiled.funding.append(&mut funding);
        let definition = ConsumerDefinition::try_new(ConsumerDefinitionInput {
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
        .map_err(|e| e.error().error().clone())?;
        Ok(Arc::new(definition))
    }
}

fn is_strictly_preferred_same_convention(
    prefer: &[BindingId],
    winner_binding: BindingId,
    winner_convention: Option<WireConvention>,
    challenger_binding: BindingId,
    challenger_convention: Option<WireConvention>,
) -> bool {
    let Some(winner_conv) = winner_convention else {
        return false;
    };
    if challenger_convention != Some(winner_conv) {
        return false;
    }
    let winner_rank = prefer.iter().position(|&b| b == winner_binding);
    let challenger_rank = prefer.iter().position(|&b| b == challenger_binding);
    match (winner_rank, challenger_rank) {
        (Some(w), Some(c)) => w < c,
        (Some(_), None) => true,
        _ => false,
    }
}

struct FormQualification<'a> {
    targets: &'a [ConsumerPreparationTarget],
    limits: &'a ResourceLimits,
    bank: &'a Arc<HostResourceAccounts>,
    reuse: Option<&'a Arc<PreparedConsumerContent>>,
    drive: &'a mut dyn FnMut(&mut ConsumerCompilation<'_>),
    retained: RetainedPreparation,
    content_constructions: &'a mut usize,
}
impl FormQualification<'_> {
    fn qualify(
        &mut self,
        form: FormLoan<'_>,
        check: FormCheck,
        prefer: &[BindingId],
        budget: &mut WorkBudget,
    ) -> CoreResult<FormOutcome> {
        debit(
            budget,
            W::PlanningItems,
            256 + crate::security::PREPARATION_WORK,
        )?;
        debit(budget, W::CleanupItems, crate::security::CLEANUP_WORK)?;
        let _security_temporary = reserve(
            self.bank,
            &[
                (
                    K::EngineLiveBytesGlobalMax,
                    crate::security::TEMPORARY_BYTES,
                ),
                (
                    K::AdmissionTemporaryBytesGlobalMax,
                    crate::security::TEMPORARY_BYTES,
                ),
            ],
        )?;
        let mut refusal = ConsumerUnsupported::CommonMeaning;
        let expression =
            match crate::security::prepare_security(form.document, form.site.owner(), form.index) {
                Ok(expression) => expression,
                Err(CoreError::UnsupportedOperation(_)) => {
                    return Ok(FormOutcome::Unsupported(refusal));
                }
                Err(error) => return Err(error),
            };

        // Evaluate targets in preference order (ties broken by registration
        // order) so a qualifying preferred same-convention target avoids
        // unnecessary lower-ranked compilations while still checking any
        // different-convention or unranked competitor for disagreement.
        let target_count = self.targets.len();
        let mut order = [0usize; MAX_REGISTRATIONS];
        for (i, slot) in order.iter_mut().take(target_count).enumerate() {
            *slot = i;
        }
        order[..target_count].sort_by_key(|&i| {
            let binding = self.targets[i].binding;
            (
                prefer
                    .iter()
                    .position(|&preferred| preferred == binding)
                    .unwrap_or(usize::MAX),
                i,
            )
        });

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
                self.bank,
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
            for &target_index in &order[..target_count] {
                let profile = &self.targets[target_index];
                if check
                    .binding
                    .is_some_and(|binding| binding != profile.binding)
                {
                    continue;
                }
                if let Some(winner) = &chosen {
                    if is_strictly_preferred_same_convention(
                        prefer,
                        winner.binding,
                        winner.convention,
                        profile.binding,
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
                let _inspect = reserve(
                    self.bank,
                    &[
                        (
                            K::EngineLiveBytesGlobalMax,
                            m.contract.inspection_temporary_bytes,
                        ),
                        (
                            K::AdmissionTemporaryBytesGlobalMax,
                            m.contract.inspection_temporary_bytes,
                        ),
                    ],
                )?;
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
                let bounds = match profile.compiler.bounds(&input) {
                    Ok(bounds) => bounds,
                    Err(CoreError::UnsupportedOperation(_)) => continue,
                    Err(error) => return Err(error),
                };
                let total = retained.with_candidate(self.limits, m, &bounds, &content)?;
                let mut job = ConsumerCompilation::new(
                    &profile.compiler,
                    input,
                    bounds,
                    m,
                    self.bank.clone(),
                    self.limits,
                    budget,
                )?;
                (self.drive)(&mut job);
                let compiled = match job.finish() {
                    Ok(compiled) => compiled,
                    Err(CoreError::UnsupportedOperation(_)) => continue,
                    Err(error) => return Err(error),
                };
                if chosen.is_some() {
                    return Ok(FormOutcome::Ambiguous);
                }
                retained = total;
                chosen = Some(QualifiedForm {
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
        Ok(FormOutcome::Unsupported(refusal))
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
