//! Operation-scoped continuing Action selection over static target capabilities.
use super::*;
use ::core::mem::size_of;
use alloc::boxed::Box;
use clinkz_wot_core::{consumer_action::*, security::SecurityRequirement};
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
        at_configuration(&*self.configuration_revision, budget, |budget| {
            self.search(thing, name, selectors, &admission, budget)
        })
        .map(|selected| selected.definition)
    }

    fn search<'a>(
        &'a self,
        thing: &Thing,
        name: &'a str,
        selectors: ConsumerActionSelectors,
        admission: &'a ConsumerAdmission<'a>,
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
            schemas: None,
            funding: Vec::new(),
        };
        let selected = search.choose(budget)?;
        // Construction checks each mapping and each control's compatibility with Invoke.
        let controls = selected[1..].iter().flatten().count() as u64;
        debit(budget, W::ProviderProbes, controls)?;
        let mut selected_peaks = [None, None, None];
        let mut take = |role: usize| {
            let (form, provider) = selected[role]?;
            let candidates = search.forms[form].candidates[role]
                .as_mut()
                .expect("selected operation was probed");
            let candidate = candidates.entries.swap_remove(provider);
            selected_peaks[role] = Some(candidate.peak);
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
        invoke_only: bool,
        budget: &mut WorkBudget,
        admission: &'a ConsumerAdmission<'a>,
        mut accept: impl FnMut(Candidate<'a>, &mut WorkBudget) -> CoreResult<()>,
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
            let security = crate::security::prepare_security(doc, owner, form)?.alternatives()?;
            (Some(storage), Some(security))
        };
        let alternatives = security
            .as_deref()
            .unwrap_or(::core::slice::from_ref(&SecurityRequirement::NOSEC));
        let response_media = facts
            .response_content_type
            .filter(|&media| media != facts.content_type);

        for registration in &self.registrations {
            debit(budget, W::ProviderProbes, 1)?;
            let binding = registration.preparation.binding();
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
            for security in alternatives {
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
                let scratch = admission.temporary(bounds.temporary_bytes)?;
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
                    Ok(None) | Err(CoreError::UnsupportedOperation(_)) => continue,
                    Err(error) => return Err(error),
                };
                if program.operation() != operation {
                    return Err(invalid());
                }
                drop(scratch);
                accept(
                    Candidate {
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
                    },
                    budget,
                )?;
                if invoke_only {
                    break;
                }
            }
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
}

struct ActionForm<'a> {
    index: u32,
    endpoint: Box<str>,
    roles: [bool; 3],
    // Some(empty) records that all eligible registrations declined this operation.
    candidates: [Option<Candidates<'a>>; 3],
    schemas_checked: bool,
}

fn ambiguous() -> CoreError {
    CoreError::Selection {
        reason: SelectionFailureReason::AmbiguousBindingOwner,
        context: context(),
    }
}

type Pick = (usize, usize); // Form position, provider position within that Form and role.
type Family = [Option<Pick>; 3];

// One representative assignment per Invoke provider. All assignments in the
// current prefix share its Form coordinates.
struct ProviderAssignment {
    providers: [usize; 3],
    bindings: [Option<BindingId>; 3],
    ambiguous: bool,
}

struct ActionSearch<'a, 'td> {
    registry: &'a ConsumerActionRegistry,
    name: &'a str,
    selectors: [ConsumerSelector; 3],
    cursor: ValidatedProducerCursor<'td>,
    forms: Vec<ActionForm<'a>>,
    described: [bool; 3],
    possible_forms: [usize; 3],
    admission: &'a ConsumerAdmission<'a>,
    _form_storage: AdmissionBytes<'a>,
    schemas: Option<(ValueSchemas, AdmissionBytes<'a>)>,
    funding: Vec<HostCapacityReservation>,
}

impl<'a> ActionSearch<'a, '_> {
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
            self.compile_operation(form, 0, budget, |candidate, _| {
                if invoke_only && !invokes.entries.is_empty() {
                    return Err(ambiguous());
                }
                invokes.push(candidate, limits)
            })?;
            let count = invokes.entries.len();
            if count == 0 {
                continue;
            }
            debit(budget, W::PlanningItems, count as u64)?;
            assignments.clear();
            grow_slots(&mut assignments, count, &mut assignment_storage, limits)?;
            assignments.extend((0..count).map(|invoke| ProviderAssignment {
                providers: [invoke, 0, 0],
                bindings: [Some(invokes.entries[invoke].operation.binding), None, None],
                ambiguous: false,
            }));
            if let Some(family) = self.choose_controls(
                1,
                [Some(form), None, None],
                &invokes.entries,
                &mut assignments,
                budget,
            )? {
                self.forms[form].candidates[0] = Some(invokes);
                return Ok(family);
            }
            // This Invoke Form can never win. Drop its mappings with their
            // original funding and reuse the same paid slots for the next Form.
            invokes.entries.clear();
        }
        Err(unsupported())
    }

    // Visit Form prefixes in preference order, carrying all surviving Invoke
    // providers together. Described controls are the only two levels of descent.
    fn choose_controls(
        &mut self,
        next_role: usize,
        mut forms: [Option<usize>; 3],
        invokes: &[Candidate],
        mut remaining: &mut [ProviderAssignment],
        budget: &mut WorkBudget,
    ) -> CoreResult<Option<Family>> {
        let Some(role) = (next_role..OPERATIONS.len()).find(|&role| self.described[role]) else {
            // Equivalent assignments of preparation targets can use different
            // declared security branches. Choose their first branch sequence.
            debit(budget, W::PlanningItems, remaining.len() as u64)?;
            let preferred = remaining.iter().min_by_key(|path| path.providers).unwrap();
            return Ok(Some(::core::array::from_fn(|i| {
                forms[i].map(|form| (form, preferred.providers[i]))
            })));
        };
        let final_control = !self.described[role + 1..].contains(&true);
        for form in 0..self.forms.len() {
            debit(budget, W::PlanningItems, 1)?;
            if !self.forms[form].roles[role] {
                continue;
            }
            let mut matched = 0;
            let mut complete = None;
            self.visit_control(form, role, budget, |provider, control, budget| {
                for i in 0..remaining.len() {
                    let path = &mut remaining[i];
                    let origin = &invokes[path.providers[0]].operation.program;
                    debit(budget, W::ProviderProbes, 1)?;
                    match control
                        .operation
                        .program
                        .supports_continuation(origin.as_ref())
                    {
                        Ok(()) => {}
                        Err(CoreError::UnsupportedOperation(_)) => continue,
                        Err(e) => return Err(e),
                    }
                    let mut bindings = path.bindings;
                    bindings[role] = Some(control.operation.binding);
                    if final_control {
                        if path.ambiguous || complete.is_some_and(|first| first != bindings) {
                            return Err(ambiguous());
                        }
                        complete = Some(bindings);
                    }
                    if i < matched {
                        path.ambiguous |= path.bindings != bindings;
                    } else {
                        // Keep one representative per matching Invoke in the
                        // prefix. The entry swapped out has already been tested
                        // against this control provider.
                        debit(budget, W::PlanningItems, 1)?;
                        path.providers[role] = provider;
                        path.bindings = bindings;
                        remaining.swap(matched, i);
                        matched += 1;
                    }
                }
                Ok(())
            })?;
            if matched == 0 {
                continue;
            }
            forms[role] = Some(form);
            let (eligible, others) = remaining.split_at_mut(matched);
            if let Some(family) =
                self.choose_controls(role + 1, forms, invokes, eligible, budget)?
            {
                return Ok(Some(family));
            }
            // Every later control depends only on the original Invoke. An
            // origin that exhausted those controls cannot gain a completion
            // from another provider or a later Form for this role.
            if others.is_empty() {
                break;
            }
            remaining = others;
        }
        Ok(None)
    }

    fn visit_control(
        &mut self,
        index: usize,
        role: usize,
        budget: &mut WorkBudget,
        mut visit: impl FnMut(usize, &Candidate, &mut WorkBudget) -> CoreResult<()>,
    ) -> CoreResult<()> {
        if let Some(candidates) = &self.forms[index].candidates[role] {
            for (provider, candidate) in candidates.entries.iter().enumerate() {
                visit(provider, candidate, budget)?;
            }
            return Ok(());
        }
        let mut candidates = Candidates::new(self.admission)?;
        let limits = self.admission.limits;
        self.compile_operation(index, role, budget, |candidate, budget| {
            visit(candidates.entries.len(), &candidate, budget)?;
            candidates.push(candidate, limits)
        })?;
        if candidates.entries.is_empty() {
            self.possible_forms[role] -= 1;
            if self.possible_forms[role] == 0 {
                return Err(unsupported());
            }
        }
        self.forms[index].candidates[role] = Some(candidates);
        Ok(())
    }

    fn compile_operation(
        &mut self,
        index: usize,
        role: usize,
        budget: &mut WorkBudget,
        accept: impl FnMut(Candidate<'a>, &mut WorkBudget) -> CoreResult<()>,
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
                    !self.described[1..].contains(&true),
                    budget,
                    self.admission,
                    accept,
                )
            },
        );
        match result {
            Ok(Some(Ok(()) | Err(CoreError::UnsupportedOperation(_)))) => {}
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
            )) => {}
        }
        Ok(())
    }
}

struct Candidates<'a> {
    entries: Vec<Candidate<'a>>,
    storage: AdmissionBytes<'a>,
}
impl<'a> Candidates<'a> {
    fn new(admission: &'a ConsumerAdmission<'a>) -> CoreResult<Self> {
        Ok(Self {
            entries: Vec::new(),
            storage: admission.temporary(0)?,
        })
    }

    fn push(&mut self, entry: Candidate<'a>, limits: &ResourceLimits) -> CoreResult<()> {
        let needed = self.entries.len() + 1;
        grow_slots(&mut self.entries, needed, &mut self.storage, limits)?;
        self.entries.push(entry);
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
