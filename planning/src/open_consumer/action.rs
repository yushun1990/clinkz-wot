//! Operation-scoped continuing Action selection over static target capabilities.
use super::admission::{
    AdmissionBytes, ConsumerAdmission, at_configuration, check_limit, credits, debit,
};
use super::*;
use ::core::mem::size_of;
use alloc::boxed::Box;
use clinkz_wot_core::host_accounts::{HostCapacityReservation, HostResourceAccounts};
use clinkz_wot_core::{consumer_action::*, security::SecurityRequirement};
use clinkz_wot_foundation::{ResourceKind as K, ResourceLimits, WorkBudget, WorkClass as W};
use clinkz_wot_td::semantic::{FormOwner, ResolvedSemanticDocument, SemanticError};

pub struct ConsumerActionPreparationInput<'a> {
    pub document: &'a ResolvedSemanticDocument<'a>,
    pub name: &'a str,
    pub form: u32,
    pub operation: Operation,
    pub endpoint: &'a str,
    pub schemas: &'a ValueSchemas,
    pub requirements: ConsumerActionRequirements<'a>,
}
/// Bounded pure lowering. The program owns all native dependencies and
/// operands it needs after the compiler and semantic loan are dropped.
/// Temporary bytes also bound one provisional program's rollback. Retained
/// bytes cover the published program through final disposal.
pub trait ConsumerActionPreparation {
    fn binding(&self) -> BindingId;
    fn bounds(&self) -> ConsumerPreparationBounds;
    fn compile_action(
        &self,
        input: ConsumerActionPreparationInput<'_>,
    ) -> CoreResult<Option<Box<dyn ConsumerActionProgram>>>;
}

/// A preparation target and its supplied static data and security capabilities.
/// The allocation-free predicate shares the preparation's work allowance and observes
/// no actual service, credentials, execution availability or permission.
pub struct ConsumerActionRegistration {
    preparation: Box<dyn ConsumerActionPreparation>,
    supports: Box<dyn Fn(ConsumerActionRequirements<'_>) -> bool>,
}
impl ConsumerActionRegistration {
    pub fn new(
        preparation: impl ConsumerActionPreparation + 'static,
        supports: impl Fn(ConsumerActionRequirements<'_>) -> bool + 'static,
    ) -> Self {
        Self {
            preparation: Box::new(preparation),
            supports: Box::new(supports),
        }
    }
}
#[derive(Clone, Copy, Default)]
pub struct ConsumerActionSelectors {
    pub invoke: ConsumerSelector,
    pub query: ConsumerSelector,
    pub cancel: ConsumerSelector,
}
pub struct ConsumerActionRegistry {
    registrations: Vec<ConsumerActionRegistration>,
    configuration_revision: Box<dyn Fn() -> Option<u64>>,
}
impl ConsumerActionRegistry {
    /// All eligibility inputs stay fixed for the duration of each search.
    /// Intended for immutable preparation targets or externally serialized use.
    pub fn try_new_fixed(registrations: Vec<ConsumerActionRegistration>) -> CoreResult<Self> {
        Self::try_new_revisioned(registrations, || Some(0))
    }

    /// The composition owner supplies a passive observation costing one provider probe. It covers
    /// *all* inputs to eligibility, including negative compiler, static
    /// capability and continuation-compatibility answers. Return a stable non-reused revision,
    /// or None during a change. Every contributing writer must participate.
    /// A constant is valid for immutable inputs or externally serialized search.
    pub fn try_new_revisioned(
        registrations: Vec<ConsumerActionRegistration>,
        configuration_revision: impl Fn() -> Option<u64> + 'static,
    ) -> CoreResult<Self> {
        if registrations.is_empty()
            || registrations.len() > MAX_REGISTRATIONS
            || registrations.iter().enumerate().any(|(i, r)| {
                r.preparation.bounds().work == 0
                    || registrations[..i]
                        .iter()
                        .any(|old| old.preparation.binding() == r.preparation.binding())
            })
        {
            return Err(invalid());
        }
        Ok(Self {
            registrations,
            configuration_revision: Box::new(configuration_revision),
        })
    }

    /// Admit one continuing Action, including every described query/cancel
    /// operation. Absence of synchronous is eligible here, never a finite-result
    /// guarantee. Unsupported described controls refuse the association.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_action(
        &self,
        thing: &Thing,
        name: &str,
        selectors: ConsumerActionSelectors,
        limits: &ResourceLimits,
        bank: Arc<HostResourceAccounts>,
        budget: &mut WorkBudget,
    ) -> CoreResult<ConsumerActionDefinition> {
        let admission = ConsumerAdmission::new(&bank, limits);
        // Native lowering and provisional disposal run sequentially. Keep
        // their shared allowance through the final configuration observation.
        let mut rollback = admission.temporary(0)?;
        at_configuration(&*self.configuration_revision, budget, |budget| {
            self.search(thing, name, selectors, &admission, &mut rollback, budget)
        })
        .map(|selected| selected.definition)
    }

    fn search<'a>(
        &'a self,
        thing: &Thing,
        name: &'a str,
        selectors: ConsumerActionSelectors,
        admission: &'a ConsumerAdmission<'a>,
        rollback: &mut AdmissionBytes<'a>,
        budget: &mut WorkBudget,
    ) -> CoreResult<ProvisionalDefinition<'a>> {
        if name.len() > 256 {
            return Err(unsupported());
        }
        let limits = admission.limits;
        let mut walk = admission.temporary(0)?;
        let mut slots = admission.temporary(0)?;
        let mut cursor = admission.admit(thing, &mut walk, budget)?;
        let selectors = [selectors.invoke, selectors.query, selectors.cancel];
        let mut forms = Vec::new();
        let mut described = [false; 3];
        let mut possible_forms = [0_usize; 3];
        loop {
            debit(budget, W::PlanningItems, 1)?;
            let before = credits(budget);
            walk.resize(
                cursor
                    .next_step_temporary_bytes()
                    .map_err(crate::producer_property_read::td_error)?,
            )?;
            match cursor
                .step(budget, false)
                .map_err(crate::producer_property_read::td_error)?
            {
                ValidatedProducerStep::Done => break,
                ValidatedProducerStep::Pending if before == credits(budget) => return Err(busy()),
                ValidatedProducerStep::Pending => continue,
                ValidatedProducerStep::Ready(ValidatedProducerEvent::Form(form))
                    if form.scope == ValidatedProducerScope::Action(name) =>
                {
                    debit(
                        budget,
                        W::PlanningItems,
                        (form.effective_operations.len() as u64)
                            .checked_mul(OPERATIONS.len() as u64)
                            .ok_or_else(busy)?,
                    )?;
                    let bounded_href = form.resolved_href.len() <= 256;
                    let roles = ::core::array::from_fn(|i| {
                        let applicable = form.effective_operations.contains(&OPERATIONS[i]);
                        described[i] |= applicable;
                        let admitted = applicable
                            && bounded_href
                            && selectors[i].form.is_none_or(|f| f == form.index);
                        possible_forms[i] += usize::from(admitted);
                        admitted
                    });
                    if roles.contains(&true) {
                        check_limit(
                            limits,
                            K::LargestContiguousAllocationBytesMax,
                            form.resolved_href.len() as u64,
                        )?;
                        debit(budget, W::UriBytes, form.resolved_href.len() as u64)?;
                        debit(budget, W::CleanupItems, 1)?;
                        slots.grow(form.resolved_href.len() as u64)?;
                        let needed = forms.len() + 1;
                        grow_slots(&mut forms, needed, &mut slots, limits)?;
                        forms.push(ActionForm {
                            index: form.index,
                            endpoint: form.resolved_href.into(),
                            roles,
                            candidates: Default::default(),
                            schemas_checked: false,
                        });
                    }
                }
                ValidatedProducerStep::Ready(_) => {}
            }
            cursor.acknowledge();
        }
        if possible_forms[0] == 0
            || (1..3).any(|i| {
                possible_forms[i] == 0
                    && (described[i]
                        || selectors[i].binding.is_some()
                        || selectors[i].form.is_some())
            })
        {
            return Err(unsupported());
        }
        // A pinned identity is a necessary condition for every complete assignment.
        // Observe registry membership under the same revision as native support.
        let mut pins = selectors.map(|selector| selector.binding);
        for registration in &self.registrations {
            if pins.iter().all(Option::is_none) {
                break;
            }
            debit(budget, W::ProviderProbes, 1)?;
            let id = registration.preparation.binding();
            for pin in &mut pins {
                if *pin == Some(id) {
                    *pin = None;
                }
            }
        }
        if pins.iter().any(Option::is_some) {
            return Err(unsupported());
        }
        let mut search = ActionSearch {
            registry: self,
            name,
            selectors,
            cursor,
            forms,
            described,
            possible_forms,
            admission,
            _form_storage: slots,
            rollback,
            control_rollback_bytes: 0,
            schemas: None,
            funding: Vec::new(),
        };
        let selected = search.choose(budget)?;
        // Construction checks each mapping and each control's compatibility with Invoke.
        let controls = selected[1..].iter().flatten().count() as u64;
        debit(budget, W::ProviderProbes, controls)?;
        let mut selected_peaks = [None, None, None];
        let mut selected_rollback_bytes = 0;
        let mut take = |role: usize| {
            let (form, program) = selected[role]?;
            let candidates = search.forms[form].candidates[role]
                .as_mut()
                .expect("selected operation was probed");
            let candidate = candidates
                .entries
                .swap_remove(program)
                .expect("selected program is live");
            selected_peaks[role] = Some(candidate.peak);
            selected_rollback_bytes = selected_rollback_bytes.max(candidate.rollback_bytes);
            search.funding.extend(candidate.funding);
            Some(candidate.operation)
        };
        let (schemas, schema_peak) = search.schemas.take().ok_or_else(unsupported)?;
        let input = ConsumerActionDefinitionInput {
            target: AffordanceTarget::Action(Arc::from(name)),
            invoke: take(0).unwrap(),
            query: take(1),
            cancel: take(2),
            schemas,
            funding: ::core::mem::take(&mut search.funding),
        };
        drop(search);
        drop(walk);
        rollback.resize(selected_rollback_bytes)?;
        let definition =
            ConsumerActionDefinition::try_new(input).map_err(|e| e.error().error().clone())?;
        Ok(ProvisionalDefinition {
            definition,
            _mapping_peaks: selected_peaks,
            _schema_peak: schema_peak,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn qualify<'a>(
        &self,
        doc: &ResolvedSemanticDocument<'_>,
        name: &str,
        form: u32,
        operation: Operation,
        endpoint: &str,
        schemas: &ValueSchemas,
        selector: ConsumerSelector,
        budget: &mut WorkBudget,
        admission: &'a ConsumerAdmission<'a>,
        rollback: &mut AdmissionBytes<'a>,
        candidates: &mut Candidates<'a>,
        initial: bool,
        mut visit: impl FnMut(Probe<'a, '_>, &mut WorkBudget) -> CoreResult<bool>,
    ) -> CoreResult<()> {
        if endpoint.len() > 256 || doc.action().is_none_or(|a| a.synchronous == Some(true)) {
            return Ok(());
        }
        let owner = FormOwner::Action(name);
        let facts = doc.form(owner, form).ok_or_else(unsupported)?;
        let (_security_storage, security) = if crate::security::is_plain_nosec(doc, &facts) {
            (None, None)
        } else {
            debit(budget, W::PlanningItems, crate::security::PREPARATION_WORK)?;
            debit(budget, W::CleanupItems, crate::security::CLEANUP_WORK)?;
            let storage = admission.temporary(crate::security::TEMPORARY_BYTES)?;
            // Validate and expand the entire expression before excluding any
            // alternative. In particular, unavailable members still count
            // against the projection and expansion bounds.
            let mut security =
                crate::security::prepare_security(doc, owner, form)?.alternatives()?;
            security.retain(SecurityRequirement::is_conjunction);
            (Some(storage), Some(security))
        };
        let alternatives = security
            .as_deref()
            .unwrap_or(::core::slice::from_ref(&SecurityRequirement::NOSEC));
        if alternatives.is_empty() {
            return if initial { Ok(()) } else { Err(invalid()) };
        }
        let response_media = facts
            .response_content_type
            .filter(|&media| media != facts.content_type);

        let count = if initial {
            self.registrations.len()
        } else {
            candidates.pending.len()
        };
        for index in 0..count {
            let (target, start) = if initial {
                (index, 0)
            } else {
                debit(budget, W::PlanningItems, 1)?;
                let branch = &candidates.pending[index];
                if !visit(Probe::Branch(branch.target), budget)? {
                    continue;
                }
                (branch.target, branch.next.expect("retained branch"))
            };
            debit(budget, W::ProviderProbes, 1)?;
            let registration = &self.registrations[target];
            let binding = registration.preparation.binding();
            if !initial && candidates.pending[index].binding != binding {
                return Err(invalid());
            }
            if selector.binding.is_some_and(|pin| pin != binding) {
                continue;
            }
            let bounds = registration.preparation.bounds();
            if bounds.work == 0 {
                return Err(invalid());
            }
            check_limit(
                admission.limits,
                K::PlanCompileWorkUnitsPerStepMax,
                bounds.work,
            )?;
            if start >= alternatives.len() {
                return Err(invalid());
            }
            let mut next = None;
            for (branch, security) in alternatives.iter().enumerate().skip(start) {
                let requirements = ConsumerActionRequirements::new(
                    operation,
                    schemas,
                    facts.content_type,
                    response_media.unwrap_or(facts.content_type),
                    security,
                );
                // Prepay static support inspection and the possible lowering.
                debit(budget, W::BindingPolls, bounds.work)?;
                if !(registration.supports)(requirements) {
                    continue;
                }
                if registration.preparation.binding() != binding
                    || registration.preparation.bounds() != bounds
                {
                    return Err(invalid());
                }
                check_limit(
                    admission.limits,
                    K::BindingArtifactBytesPerThingMax,
                    bounds.retained_bytes,
                )?;
                for text in [
                    Some(facts.content_type),
                    response_media,
                    facts.content_coding,
                ]
                .into_iter()
                .flatten()
                {
                    check_limit(
                        admission.limits,
                        K::LargestContiguousAllocationBytesMax,
                        text.len() as u64,
                    )?;
                }
                debit(budget, W::CleanupItems, 1 + security.drop_work())?;
                let bytes = bounds
                    .retained_bytes
                    .checked_add(1024 + endpoint.len() as u64 + name.len() as u64)
                    .and_then(|bytes| bytes.checked_add(facts.content_type.len() as u64))
                    .and_then(|bytes| bytes.checked_add(response_media.map_or(0, str::len) as u64))
                    .and_then(|bytes| {
                        bytes.checked_add(facts.content_coding.map_or(0, str::len) as u64)
                    })
                    .and_then(|bytes| bytes.checked_add(security.retained_bytes() as u64))
                    .ok_or_else(invalid)?;
                let (peak, engine) = admission.retained(bytes)?;
                let cleanup = admission.reserve_global(K::CleanupItemsMax, 1)?;
                let previous = rollback.amount();
                rollback.grow(bounds.temporary_bytes.saturating_sub(previous))?;
                let compiled =
                    registration
                        .preparation
                        .compile_action(ConsumerActionPreparationInput {
                            document: doc,
                            name,
                            form,
                            operation,
                            endpoint,
                            schemas,
                            requirements,
                        });
                if registration.preparation.binding() != binding
                    || registration.preparation.bounds() != bounds
                {
                    return Err(invalid());
                }
                let program = match compiled {
                    Ok(Some(program)) => program,
                    Ok(None) | Err(CoreError::UnsupportedOperation(_)) => {
                        rollback.resize(previous)?;
                        continue;
                    }
                    Err(error) => return Err(error),
                };
                if program.operation() != operation {
                    return Err(invalid());
                }
                let candidate = Candidate {
                    operation: ConsumerActionOperation {
                        program,
                        binding,
                        endpoint: endpoint.into(),
                        form,
                        operation,
                        request_media: facts.content_type.into(),
                        response_media: response_media.map(Into::into),
                        content_coding: facts.content_coding.map(Into::into),
                        security: security.clone(),
                    },
                    funding: [engine, cleanup],
                    peak,
                    rollback_bytes: bounds.temporary_bytes,
                    target,
                    continuation_checks: None,
                };
                let index = candidates.entries.len();
                visit(Probe::Program(index, &candidate), budget)?;
                candidates.push(candidate, admission.limits)?;
                if branch + 1 < alternatives.len() && !visit(Probe::Branch(target), budget)? {
                    // The remaining branches belong to the target, even
                    // when this program can no longer complete a tuple.
                    next = Some(branch + 1);
                    break;
                }
            }
            if initial {
                if next.is_some() {
                    let count = candidates.pending.len() + 1;
                    grow_slots(
                        &mut candidates.pending,
                        count,
                        &mut candidates.pending_storage,
                        admission.limits,
                    )?;
                    candidates.pending.push(PendingBranch {
                        target,
                        binding,
                        next,
                    });
                }
            } else {
                candidates.pending[index].next = next;
            }
        }
        if !initial {
            debit(budget, W::PlanningItems, candidates.pending.len() as u64)?;
            candidates.pending.retain(|branch| branch.next.is_some());
        }
        Ok(())
    }
}

const OPERATIONS: [Operation; 3] = [
    Operation::InvokeAction,
    Operation::QueryAction,
    Operation::CancelAction,
];

// The closing revision observation can still refuse this definition. Field
// order drops the rejected native mappings and schemas under their peak charges.
struct ProvisionalDefinition<'a> {
    definition: ConsumerActionDefinition,
    _mapping_peaks: [Option<AdmissionBytes<'a>>; 3],
    _schema_peak: AdmissionBytes<'a>,
}

struct Candidate<'a> {
    operation: ConsumerActionOperation,
    funding: [HostCapacityReservation; 2],
    peak: AdmissionBytes<'a>,
    rollback_bytes: u64,
    target: usize,
    continuation_checks: Option<ContinuationChecks<'a>>,
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
struct ControlProgram {
    role: usize,
    form: usize,
    index: usize,
}
struct ContinuationCheck {
    control: ControlProgram,
    compatible: bool,
}
struct ContinuationChecks<'a> {
    entries: Vec<ContinuationCheck>,
    storage: AdmissionBytes<'a>,
}
impl<'a> Candidate<'a> {
    fn accepts(
        &mut self,
        coordinate: ControlProgram,
        control: &Candidate<'a>,
        remember_checks: bool,
        admission: &'a ConsumerAdmission<'a>,
        budget: &mut WorkBudget,
    ) -> CoreResult<bool> {
        let compare = |budget: &mut WorkBudget| {
            debit(budget, W::ProviderProbes, 1)?;
            match control
                .operation
                .program
                .supports_continuation(self.operation.program.as_ref())
            {
                Ok(()) => Ok(true),
                Err(CoreError::UnsupportedOperation(_)) => Ok(false),
                Err(error) => Err(error),
            }
        };
        if remember_checks && self.continuation_checks.is_none() {
            self.continuation_checks = Some(ContinuationChecks {
                entries: Vec::new(),
                storage: admission.temporary(0)?,
            });
        }
        let Some(checks) = &mut self.continuation_checks else {
            return compare(budget);
        };
        let count = checks.entries.len();
        debit(
            budget,
            W::PlanningItems,
            count.checked_ilog2().map_or(0, |n| u64::from(n) + 2),
        )?;
        let position = match checks
            .entries
            .binary_search_by_key(&coordinate, |check| check.control)
        {
            Ok(position) => return Ok(checks.entries[position].compatible),
            Err(position) if remember_checks => position,
            Err(_) => return compare(budget),
        };
        debit(budget, W::PlanningItems, (count - position + 1) as u64)?;
        grow_slots(
            &mut checks.entries,
            count + 1,
            &mut checks.storage,
            admission.limits,
        )?;
        let compatible = compare(budget)?;
        checks.entries.insert(
            position,
            ContinuationCheck {
                control: coordinate,
                compatible,
            },
        );
        Ok(compatible)
    }
}

enum Probe<'a, 'candidate> {
    // Does another branch of this target matter for the current origins?
    Branch(usize),
    // Offer the program at its stable cache position before retaining it.
    Program(usize, &'candidate Candidate<'a>),
}

struct ActionForm<'a> {
    index: u32,
    endpoint: Box<str>,
    roles: [bool; 3],
    // An empty cache records that all eligible targets declined this operation.
    candidates: [Option<Candidates<'a>>; 3],
    schemas_checked: bool,
}

fn ambiguous() -> CoreError {
    CoreError::Selection {
        reason: SelectionFailureReason::AmbiguousBindingOwner,
        context: context(),
    }
}

type Pick = (usize, usize); // Form position and native program position.
type Family = [Option<Pick>; 3];

enum Choice {
    Selected(Family),
    MoreInvokes { settled_target: Option<usize> },
    Declined,
}

// One representative assignment per Invoke program. A second binding in
// the same Form prefix matters only if this origin can complete the tuple.
struct ProviderAssignment {
    programs: [usize; 3],
    targets: [Option<usize>; 3],
    matched_targets: u32,
    ambiguous: bool,
}
impl ProviderAssignment {
    fn with_control(&self, role: usize, target: usize) -> [Option<usize>; 3] {
        let mut targets = self.targets;
        targets[role] = Some(target);
        targets
    }
}

struct ActionSearch<'a, 'td, 'scratch> {
    registry: &'a ConsumerActionRegistry,
    name: &'a str,
    selectors: [ConsumerSelector; 3],
    cursor: ValidatedProducerCursor<'td>,
    forms: Vec<ActionForm<'a>>,
    described: [bool; 3],
    possible_forms: [usize; 3],
    admission: &'a ConsumerAdmission<'a>,
    _form_storage: AdmissionBytes<'a>,
    rollback: &'scratch mut AdmissionBytes<'a>,
    control_rollback_bytes: u64,
    schemas: Option<(ValueSchemas, AdmissionBytes<'a>)>,
    funding: Vec<HostCapacityReservation>,
}

impl<'a> ActionSearch<'a, '_, '_> {
    fn choose(&mut self, budget: &mut WorkBudget) -> CoreResult<Family> {
        let mut assignments = Vec::new();
        let mut assignment_storage = self.admission.temporary(0)?;
        let mut invokes = Candidates::new(self.admission)?;
        let limits = self.admission.limits;
        let invoke_only = !self.described[1..].contains(&true);
        for form in 0..self.forms.len() {
            debit(budget, W::PlanningItems, 1)?;
            if !self.forms[form].roles[0] {
                continue;
            }
            let mut prepared = 0_u32;
            self.compile_operation(
                form,
                0,
                budget,
                &mut invokes,
                true,
                |probe, _| match probe {
                    Probe::Branch(target) => Ok(prepared & (1 << target) == 0),
                    Probe::Program(_, program) => {
                        if invoke_only && prepared != 0 {
                            return Err(ambiguous());
                        }
                        prepared |= 1 << program.target;
                        Ok(true)
                    }
                },
            )?;
            while !invokes.entries.is_empty() {
                let count = invokes.entries.len();
                debit(budget, W::PlanningItems, count as u64)?;
                assignments.clear();
                grow_slots(&mut assignments, count, &mut assignment_storage, limits)?;
                assignments.extend(invokes.entries.iter().enumerate().map(|(index, slot)| {
                    let program = slot.as_ref().expect("compacted before each walk");
                    ProviderAssignment {
                        programs: [index, 0, 0],
                        targets: [Some(program.target), None, None],
                        matched_targets: 0,
                        ambiguous: false,
                    }
                }));
                match self.choose_controls(
                    1,
                    [Some(form), None, None],
                    &mut invokes,
                    &mut assignments,
                    budget,
                )? {
                    Choice::Selected(family) => {
                        self.forms[form].candidates[0] = Some(invokes);
                        return Ok(family);
                    }
                    Choice::Declined => break,
                    Choice::MoreInvokes { settled_target } => {
                        // No assignment refers to the old slot positions
                        // once this walk restarts with the extra origin.
                        debit(budget, W::PlanningItems, invokes.entries.len() as u64)?;
                        invokes.entries.retain(Option::is_some);
                        let mut found = false;
                        self.compile_operation(
                            form,
                            0,
                            budget,
                            &mut invokes,
                            false,
                            |probe, _| match probe {
                                Probe::Branch(target) => {
                                    Ok(!found && settled_target != Some(target))
                                }
                                Probe::Program(..) => {
                                    found = true;
                                    Ok(true)
                                }
                            },
                        )?;
                    }
                }
            }
            // Neither the compiled origins nor their pending branches can win.
            invokes.entries.clear();
            invokes.pending.clear();
            invokes.rollback_bytes = 0;
            self.rollback.resize(self.control_rollback_bytes)?;
        }
        Err(unsupported())
    }

    // Visit Form prefixes in preference order. A missing Invoke branch that
    // could change a prefix is explored before visiting a later prefix.
    fn choose_controls(
        &mut self,
        next_role: usize,
        mut forms: [Option<usize>; 3],
        invokes: &mut Candidates<'a>,
        mut remaining: &mut [ProviderAssignment],
        budget: &mut WorkBudget,
    ) -> CoreResult<Choice> {
        let Some(role) = (next_role..OPERATIONS.len()).find(|&role| self.described[role]) else {
            debit(budget, W::PlanningItems, remaining.len() as u64)?;
            let preferred = remaining.iter().min_by_key(|path| path.programs).unwrap();
            return Ok(Choice::Selected(::core::array::from_fn(|i| {
                forms[i].map(|form| (form, preferred.programs[i]))
            })));
        };
        let final_control = !self.described[role + 1..].contains(&true);
        // Resumption reuses exact checks. With both controls, competing origins
        // also need them to prove exhaustion before moving between roles.
        let can_resume = !invokes.pending.is_empty();
        let remember_checks =
            can_resume || (invokes.entries.len() > 1 && self.described[1] && self.described[2]);
        for form in 0..self.forms.len() {
            debit(budget, W::PlanningItems, 1)?;
            if !self.forms[form].roles[role] {
                continue;
            }

            // A nested Cancel search can retire origins from a Query prefix.
            debit(budget, W::PlanningItems, remaining.len() as u64)?;
            let mut live = 0;
            for index in 0..remaining.len() {
                let path = &mut remaining[index];
                if invokes.entries[path.programs[0]].is_some() {
                    path.matched_targets = 0;
                    remaining.swap(live, index);
                    live += 1;
                }
            }
            remaining = &mut remaining[..live];
            if remaining.is_empty() {
                break;
            }

            let mut matched = 0;
            let mut complete: Option<([Option<usize>; 3], usize)> = None;
            let admission = self.admission;
            let fully_probed = self.visit_control(form, role, budget, |probe, budget| {
                let target = match &probe {
                    Probe::Branch(target) => *target,
                    Probe::Program(_, program) => program.target,
                };
                let bit = 1 << target;
                // A target's first compatible program settles this origin.
                // At the final role an already complete assignment also
                // settles less-preferred origins offering that same tuple.
                let needed = |path: &ProviderAssignment, complete: Option<_>| {
                    path.matched_targets & bit == 0
                        && complete.is_none_or(|(targets, origin)| {
                            path.ambiguous
                                || targets != path.with_control(role, target)
                                || path.programs[0] < origin
                        })
                };
                debit(budget, W::PlanningItems, remaining.len() as u64)?;
                let Probe::Program(program_index, control) = probe else {
                    return Ok(remaining.iter().any(|path| needed(path, complete)));
                };
                for i in 0..remaining.len() {
                    let path = &mut remaining[i];
                    if !needed(path, complete) {
                        continue;
                    }
                    let origin = invokes.entries[path.programs[0]].as_mut().unwrap();
                    let coordinate = ControlProgram {
                        role,
                        form,
                        index: program_index,
                    };
                    if !origin.accepts(coordinate, control, remember_checks, admission, budget)? {
                        continue;
                    }
                    let targets = path.with_control(role, target);
                    if final_control
                        && (path.ambiguous || complete.is_some_and(|(first, _)| first != targets))
                    {
                        return Err(ambiguous());
                    }
                    if final_control {
                        let origin = complete
                            .map_or(path.programs[0], |(_, origin)| origin.min(path.programs[0]));
                        complete = Some((targets, origin));
                    }
                    path.matched_targets |= bit;
                    if i < matched {
                        path.ambiguous = true;
                    } else {
                        debit(budget, W::PlanningItems, 1)?;
                        path.programs[role] = program_index;
                        path.targets = targets;
                        remaining.swap(matched, i);
                        matched += 1;
                    }
                }
                Ok(true)
            })?;
            if fully_probed && remember_checks && (complete.is_none() || can_resume) {
                self.retire_exhausted_invokes(invokes, role, budget)?;
            }
            if matched == 0 {
                if self.forms[form].candidates[role]
                    .as_ref()
                    .is_some_and(|cache| !cache.entries.is_empty())
                    && invokes.has_pending(None, budget)?
                {
                    return Ok(Choice::MoreInvokes {
                        settled_target: None,
                    });
                }
                continue;
            }

            forms[role] = Some(form);
            if let Some((targets, _)) = complete {
                // Only this Invoke target can already have its preferred
                // branch. A different control target could still expose an
                // ambiguous assignment for another origin of that Invoke.
                let mut settled_target = targets[0];
                for control_role in 1..OPERATIONS.len() {
                    let Some(control_form) = forms[control_role] else {
                        continue;
                    };
                    let target = targets[control_role].unwrap();
                    let candidates = self.forms[control_form].candidates[control_role]
                        .as_ref()
                        .unwrap();
                    debit(budget, W::PlanningItems, candidates.entries.len() as u64)?;
                    if candidates
                        .entries
                        .iter()
                        .flatten()
                        .any(|program| program.target != target)
                    {
                        settled_target = None;
                        break;
                    }
                }
                if invokes.has_pending(settled_target, budget)? {
                    return Ok(Choice::MoreInvokes { settled_target });
                }
            }
            let (eligible, others) = remaining.split_at_mut(matched);
            match self.choose_controls(role + 1, forms, invokes, eligible, budget)? {
                Choice::Declined => {}
                outcome => return Ok(outcome),
            }
            // Each control depends only on the original Invoke. An origin
            // that exhausted later controls cannot gain a completion from a
            // later Form for this role.
            if others.is_empty() {
                break;
            }
            remaining = others;
        }
        Ok(Choice::Declined)
    }

    fn retire_exhausted_invokes(
        &mut self,
        invokes: &mut Candidates<'a>,
        role: usize,
        budget: &mut WorkBudget,
    ) -> CoreResult<()> {
        debit(budget, W::PlanningItems, invokes.entries.len() as u64)?;
        let mut scratch = 0;
        for slot in &mut invokes.entries {
            let Some(invoke) = slot else { continue };
            if self.exhausted(invoke, role, budget)? {
                // Dispose while rollback and funding are held. Leave the
                // slot vacant so other Form prefixes keep their positions.
                *slot = None;
            } else {
                scratch = scratch.max(invoke.rollback_bytes);
            }
        }
        invokes.rollback_bytes = scratch;
        self.rollback
            .resize(self.control_rollback_bytes.max(scratch))?;
        Ok(())
    }

    fn exhausted(
        &self,
        invoke: &Candidate<'_>,
        role: usize,
        budget: &mut WorkBudget,
    ) -> CoreResult<bool> {
        let Some(checks) = &invoke.continuation_checks else {
            return Ok(false);
        };
        let mut remaining_forms = self.possible_forms[role];
        if checks.entries.len() < remaining_forms {
            return Ok(false);
        }
        debit(budget, W::PlanningItems, 2 * checks.entries.len() as u64)?;
        for checks in checks.entries.chunk_by(|left, right| {
            left.control.role == right.control.role && left.control.form == right.control.form
        }) {
            let coordinate = checks[0].control;
            if coordinate.role != role {
                continue;
            }
            let form = coordinate.form;
            let controls = self.forms[form].candidates[role].as_ref().unwrap();
            // Empty Forms are already excluded from possible_forms. Each
            // counted rejection covers every program of a nonempty Form.
            if controls.pending.is_empty()
                && checks.len() == controls.entries.len()
                && checks.iter().all(|check| !check.compatible)
            {
                remaining_forms -= 1;
                if remaining_forms == 0 {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn visit_control(
        &mut self,
        index: usize,
        role: usize,
        budget: &mut WorkBudget,
        mut visit: impl FnMut(Probe<'a, '_>, &mut WorkBudget) -> CoreResult<bool>,
    ) -> CoreResult<bool> {
        let cached = self.forms[index].candidates[role].take();
        let initial = cached.is_none();
        let mut candidates = match cached {
            Some(candidates) => candidates,
            None => Candidates::new(self.admission)?,
        };
        let mut resume = initial;
        for (index, candidate) in candidates.entries.iter().enumerate() {
            visit(Probe::Program(index, candidate.as_ref().unwrap()), budget)?;
        }
        for branch in &candidates.pending {
            debit(budget, W::PlanningItems, 1)?;
            if visit(Probe::Branch(branch.target), budget)? {
                resume = true;
                break;
            }
        }
        if resume {
            self.compile_operation(index, role, budget, &mut candidates, initial, visit)?;
        }
        if initial && candidates.entries.is_empty() {
            self.possible_forms[role] -= 1;
            if self.possible_forms[role] == 0 {
                return Err(unsupported());
            }
        }
        self.control_rollback_bytes = self.control_rollback_bytes.max(candidates.rollback_bytes);
        let fully_probed = candidates.pending.is_empty();
        self.forms[index].candidates[role] = Some(candidates);
        Ok(fully_probed)
    }

    fn compile_operation(
        &mut self,
        index: usize,
        role: usize,
        budget: &mut WorkBudget,
        candidates: &mut Candidates<'a>,
        initial: bool,
        visit: impl FnMut(Probe<'a, '_>, &mut WorkBudget) -> CoreResult<bool>,
    ) -> CoreResult<()> {
        let form = &mut self.forms[index];
        let _arena = self
            .admission
            .temporary(ResolvedSemanticDocument::capacity_bytes())?;
        let result = self.cursor.with_indexed_form_semantics(
            ValidatedProducerScope::Action(self.name),
            form.index,
            budget,
            |doc, _, budget| -> CoreResult<()> {
                if !form.schemas_checked {
                    qualify_schemas(
                        doc,
                        self.name,
                        &mut self.schemas,
                        self.admission,
                        &mut self.funding,
                        budget,
                    )?;
                    form.schemas_checked = true;
                }
                self.registry.qualify(
                    doc,
                    self.name,
                    form.index,
                    OPERATIONS[role],
                    &form.endpoint,
                    &self.schemas.as_ref().unwrap().0,
                    self.selectors[role],
                    budget,
                    self.admission,
                    self.rollback,
                    candidates,
                    initial,
                    visit,
                )
            },
        );
        match result {
            Ok(Some(Ok(()))) => {}
            Ok(Some(Err(CoreError::UnsupportedOperation(_)))) if initial => {}
            Ok(Some(Err(e))) => return Err(e),
            Err(ValidatedSemanticError::Admission(e)) => {
                return Err(crate::producer_property_read::td_error(e));
            }
            Ok(None) | Err(ValidatedSemanticError::Resolution(SemanticError::Allocation)) => {
                return Err(busy());
            }
            Err(ValidatedSemanticError::Resolution(
                SemanticError::UnsupportedContext
                | SemanticError::UnsupportedDependency
                | SemanticError::Limit,
            )) if initial => {}
            Err(ValidatedSemanticError::Resolution(SemanticError::Limit)) => return Err(busy()),
            Err(ValidatedSemanticError::Resolution(_)) => return Err(invalid()),
        }
        Ok(())
    }
}

struct PendingBranch {
    target: usize,
    binding: BindingId,
    next: Option<usize>,
}

struct Candidates<'a> {
    // Invoke can vacate slots while Form prefixes refer to their positions.
    // Control programs stay cached and only append during search.
    entries: Vec<Option<Candidate<'a>>>,
    storage: AdmissionBytes<'a>,
    pending: Vec<PendingBranch>,
    pending_storage: AdmissionBytes<'a>,
    rollback_bytes: u64,
}
impl<'a> Candidates<'a> {
    fn new(admission: &'a ConsumerAdmission<'a>) -> CoreResult<Self> {
        Ok(Self {
            entries: Vec::new(),
            storage: admission.temporary(0)?,
            pending: Vec::new(),
            pending_storage: admission.temporary(0)?,
            rollback_bytes: 0,
        })
    }

    fn has_pending(
        &self,
        settled_target: Option<usize>,
        budget: &mut WorkBudget,
    ) -> CoreResult<bool> {
        debit(budget, W::PlanningItems, self.pending.len() as u64)?;
        Ok(self
            .pending
            .iter()
            .any(|branch| Some(branch.target) != settled_target))
    }

    fn push(&mut self, entry: Candidate<'a>, limits: &ResourceLimits) -> CoreResult<()> {
        let needed = self.entries.len() + 1;
        grow_slots(&mut self.entries, needed, &mut self.storage, limits)?;
        self.rollback_bytes = self.rollback_bytes.max(entry.rollback_bytes);
        self.entries.push(Some(entry));
        Ok(())
    }
}

// Allocate on demand and account for the overlap if growth moves the backing.
fn grow_slots<T>(
    entries: &mut Vec<T>,
    needed: usize,
    storage: &mut AdmissionBytes<'_>,
    limits: &ResourceLimits,
) -> CoreResult<()> {
    let old = entries.capacity();
    if needed <= old {
        return Ok(());
    }
    let element = size_of::<T>() as u64;
    let kind = K::LargestContiguousAllocationBytesMax;
    let needed_bytes = needed as u64 * element;
    check_limit(limits, kind, needed_bytes)?;
    let max_slots = limits.get(kind).unwrap_or(0) / element;
    let desired = (old as u64 * 2).min(max_slots).max(needed as u64) as usize;
    let capacity = match storage.grow(desired as u64 * element) {
        Ok(()) => desired,
        Err(_) if desired != needed => {
            storage.grow(needed_bytes)?;
            needed
        }
        Err(error) => return Err(error),
    };
    entries
        .try_reserve_exact(capacity - entries.len())
        .map_err(|_| busy())?;
    storage.release(old as u64 * element);
    Ok(())
}

fn qualify_schemas<'a>(
    doc: &ResolvedSemanticDocument<'_>,
    name: &str,
    schemas: &mut Option<(ValueSchemas, AdmissionBytes<'a>)>,
    admission: &'a ConsumerAdmission<'a>,
    funding: &mut Vec<HostCapacityReservation>,
    budget: &mut WorkBudget,
) -> CoreResult<()> {
    let owner = FormOwner::Action(name);
    let input = doc.affordance_schema(owner, "input");
    let output = doc.affordance_schema(owner, "output");
    let mut preparation = crate::type_schema::SchemaPreparation::default();
    for schema in input.into_iter().chain(output) {
        preparation.include(schema)?;
    }
    check_limit(
        admission.limits,
        K::CleanupWorkItemsPerStepMax,
        preparation.cleanup * 2 + 4,
    )?;
    debit(budget, W::PlanningItems, preparation.work)?;
    if let Some((original, _)) = schemas {
        let agrees = |actual, expected: &Option<_>| match (actual, expected) {
            (None, None) => Ok(true),
            (Some(a), Some(e)) => crate::type_schema::matches_schema(a, e),
            _ => Ok(false),
        };
        if !agrees(input, &original.input)? || !agrees(output, &original.output)? {
            return Err(unsupported());
        }
    } else {
        debit(budget, W::CleanupItems, preparation.cleanup)?;
        let (peak, engine) = admission.retained(preparation.backing_bytes as u64)?;
        *schemas = Some((
            ValueSchemas {
                input: input.map(crate::type_schema::prepare_schema).transpose()?,
                output: output.map(crate::type_schema::prepare_schema).transpose()?,
            },
            peak,
        ));
        funding.push(engine);
    }
    Ok(())
}
