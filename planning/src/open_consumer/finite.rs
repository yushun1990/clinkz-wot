//! Finite selection and detailed support inspection share Form qualification.
use super::*;
use ::core::mem::size_of;
use clinkz_wot_core::thing::AffordanceSite;
use clinkz_wot_td::semantic::{ResolvedSemanticDocument, SemanticError};

const MAX_OPERATIONS: usize = 128;
const THING_OPERATIONS: [Operation; 5] = [
    Operation::ReadAllProperties,
    Operation::ReadMultipleProperties,
    Operation::WriteAllProperties,
    Operation::WriteMultipleProperties,
    Operation::QueryAllActions,
];
const MAX_SITE_OPERATIONS: usize = THING_OPERATIONS.len();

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
    /// Prepare the first viable mapping for each finite operation in TD Form
    /// order. A preferred ambiguous Form leaves its operation unavailable.
    /// At least one operation must select successfully. Later Forms are
    /// reported as unexamined once an operation has a decision.
    pub fn prepare(
        &self,
        thing: &Thing,
        limits: &ResourceLimits,
        bank: Arc<HostResourceAccounts>,
        selector: ConsumerSelector,
        budget: &mut WorkBudget,
        drive: impl FnMut(&mut ConsumerCompilation<'_>),
    ) -> CoreResult<PreparedConsumer> {
        self.assess(
            thing,
            limits,
            bank,
            Assessment::Default(selector),
            None,
            budget,
            drive,
        )
    }

    /// Prepare a named operation or a required set from one admitted TD.
    /// Every requested coordinate must select uniquely before returning any
    /// definitions. The report contains only the selected required operations.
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
    }

    /// Independently qualify every Form and effective operation of the finite
    /// Consumer. The caller supplies the inspection bank and work allowance.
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
        self.assess(
            thing,
            limits,
            bank,
            Assessment::Inventory,
            None,
            budget,
            drive,
        )
        .map(|result| result.support)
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
    ) -> CoreResult<PreparedConsumer> {
        let (rows, definitions) = match mode {
            Assessment::Default(_) => (MAX_OPERATIONS, MAX_OPERATIONS),
            Assessment::Required(requests) if (1..=MAX_OPERATIONS).contains(&requests.len()) => {
                (requests.len(), requests.len())
            }
            Assessment::Required(_) => return Err(invalid()),
            Assessment::Inventory => (MAX_OPERATIONS, 0),
        };
        let support_bytes = (rows * size_of::<ConsumerSupport>()) as u64;
        let definition_bytes = (definitions * size_of::<Arc<ConsumerDefinition>>()) as u64;
        for bytes in [support_bytes, definition_bytes] {
            check_limit(limits, K::LargestContiguousAllocationBytesMax, bytes)?;
        }
        let vector_bytes = support_bytes + definition_bytes + rows as u64 * 512;
        let report_funding = reserve(
            &bank,
            &[
                (K::EngineLiveBytesGlobalMax, vector_bytes),
                (K::CleanupItemsMax, rows as u64),
            ],
        )?;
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
            .map_err(|_| busy())?;
        result
            .support
            .entries
            .try_reserve_exact(rows)
            .map_err(|_| busy())?;

        // Fund the common TD walk and each semantic arena before lending the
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
        )?;
        let td_error = crate::producer_property_read::td_error;
        let config =
            ValidatedThingAdmissionConfig::try_from_limits(limits).map_err(|_| invalid())?;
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
        let mut cursor = loop {
            let before = credits(budget);
            basic = match basic.step(budget, false) {
                ValidatedThingProgress::Complete(validated) => break validated.into_producer(),
                ValidatedThingProgress::Pending(next) => next,
                ValidatedThingProgress::Failed(cause) => return Err(td_error(cause)),
            };
            if before == credits(budget) {
                return Err(busy());
            }
        };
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
        let mut site = FormSite::Thing;
        let mut operations = &[][..];
        let mut selectors = [None; MAX_SITE_OPERATIONS];
        // A choice is final for its operation once its first viable Form has
        // been classified. Inspection keeps qualifying every Form.
        let mut decided = [false; MAX_SITE_OPERATIONS];
        let mut ordinal = 0u32;
        let mut first_ambiguity = None;
        loop {
            debit(budget, W::PlanningItems, 1)?;
            let before = credits(budget);
            match cursor.step(budget, false).map_err(td_error)? {
                ValidatedProducerStep::Done => break,
                ValidatedProducerStep::Pending if before == credits(budget) => return Err(busy()),
                ValidatedProducerStep::Pending => continue,
                ValidatedProducerStep::Ready(ValidatedProducerEvent::Scope { scope, forms }) => {
                    if forms.is_some_and(|count| count > 0) {
                        site = FormSite::from_scope(scope);
                        operations = finite_operations(&site);
                        selectors = mode.selectors(&site, operations, budget)?;
                        decided.fill(false);
                    }
                }
                ValidatedProducerStep::Ready(ValidatedProducerEvent::Form(form)) => {
                    let index = form.index;
                    let mut checks = [None; MAX_SITE_OPERATIONS];
                    let mut seen = [false; MAX_SITE_OPERATIONS];
                    let mut count = 0;
                    for &operation in form.effective_operations {
                        debit(budget, W::PlanningItems, 1)?;
                        let plan = PlanId::new(SlotIndex::new(ordinal), Generation::INITIAL);
                        ordinal = ordinal.checked_add(1).ok_or_else(busy)?;
                        let slot = operations.iter().position(|&op| op == operation);
                        if slot.is_some_and(|i| ::core::mem::replace(&mut seen[i], true)) {
                            continue;
                        }
                        let mut check = None;
                        let initial = match slot {
                            None => {
                                ConsumerQualification::Unsupported(ConsumerUnsupported::Operation)
                            }
                            Some(i) => match selectors[i] {
                                None => continue,
                                Some(pin) if pin.form.is_some_and(|f| f != index) => {
                                    ConsumerQualification::Excluded
                                }
                                Some(_) if decided[i] => ConsumerQualification::Unexamined,
                                Some(_) if form.resolved_href.len() > 256 => {
                                    ConsumerQualification::Unsupported(ConsumerUnsupported::Target)
                                }
                                Some(pin) => {
                                    check = Some((i, pin.binding));
                                    ConsumerQualification::Unexamined
                                }
                            },
                        };
                        let entry = if mode.reports_all() {
                            if site_name(&site).len() > 256 {
                                return Err(unsupported());
                            }
                            Some(
                                result
                                    .support
                                    .record(&site, index, operation, initial, false)?,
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
                        let checks = || checks[..count].iter().flatten().copied();
                        let resolved = cursor.with_form_semantics(
                            site.loan(),
                            index,
                            budget,
                            |document, target, budget| -> CoreResult<()> {
                                let facts =
                                    document.form(site.owner(), index).ok_or_else(unsupported)?;
                                let form = FormLoan {
                                    document,
                                    target,
                                    site: &site,
                                    index,
                                    content_type: facts.content_type,
                                    subprotocol: facts.subprotocol,
                                };
                                for check in checks() {
                                    let mut selected = false;
                                    let status = match qualification.qualify(form, check, budget)? {
                                        FormOutcome::Unsupported(reason) => {
                                            ConsumerQualification::Unsupported(reason)
                                        }
                                        FormOutcome::Ambiguous => {
                                            match mode {
                                                Assessment::Required(_) => {
                                                    return Err(ambiguous(check.operation, index));
                                                }
                                                Assessment::Default(_) => {
                                                    first_ambiguity
                                                        .get_or_insert((check.operation, index));
                                                    decided[check.slot] = true;
                                                }
                                                Assessment::Inventory => {}
                                            }
                                            ConsumerQualification::Ambiguous
                                        }
                                        FormOutcome::Unique(candidate) => {
                                            let binding = candidate.binding;
                                            if mode.selects() {
                                                qualification.retained = candidate.retained;
                                                result
                                                    .definitions
                                                    .push(candidate.into_definition(
                                                        form, check.plan, &bank,
                                                    )?);
                                                decided[check.slot] = true;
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
                                        result.support.record(
                                            &site,
                                            index,
                                            check.operation,
                                            status,
                                            true,
                                        )?;
                                    }
                                }
                                Ok(())
                            },
                        );
                        match resolved {
                            Ok(Some(outcome)) => outcome?,
                            Err(ValidatedSemanticError::Admission(cause)) => {
                                return Err(td_error(cause));
                            }
                            Ok(None)
                            | Err(ValidatedSemanticError::Resolution(SemanticError::Allocation)) => {
                                return Err(busy());
                            }
                            Err(ValidatedSemanticError::Resolution(
                                SemanticError::UnsupportedContext
                                | SemanticError::UnsupportedDependency
                                | SemanticError::Limit,
                            )) => {
                                for entry in checks().filter_map(|check| check.entry) {
                                    result.support.entries[entry].qualification =
                                        ConsumerQualification::Unsupported(
                                            ConsumerUnsupported::SemanticMeaning,
                                        );
                                }
                            }
                        }
                    }
                    if matches!(mode, Assessment::Required(requests) if result.definitions.len() == requests.len())
                    {
                        return Ok(result);
                    }
                }
            }
            cursor.acknowledge();
        }
        match mode {
            Assessment::Required(_) => Err(unsupported()),
            Assessment::Default(_) if result.definitions.is_empty() => Err(first_ambiguity
                .map(|(operation, form)| ambiguous(operation, form))
                .unwrap_or_else(unsupported)),
            _ => Ok(result),
        }
    }
}

#[derive(Clone, Copy)]
enum Assessment<'a> {
    Default(ConsumerSelector),
    Required(&'a [ConsumerOperation<'a>]),
    Inventory,
}
impl Assessment<'_> {
    fn reports_all(self) -> bool {
        !matches!(self, Self::Required(_))
    }

    fn selects(self) -> bool {
        !matches!(self, Self::Inventory)
    }

    fn selectors(
        self,
        site: &FormSite,
        operations: &[Operation],
        budget: &mut WorkBudget,
    ) -> CoreResult<[Option<ConsumerSelector>; MAX_SITE_OPERATIONS]> {
        let requests = match self {
            Self::Default(selector) => return Ok([Some(selector); MAX_SITE_OPERATIONS]),
            Self::Inventory => return Ok([Some(ConsumerSelector::default()); MAX_SITE_OPERATIONS]),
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

fn finite_operations(site: &FormSite) -> &'static [Operation] {
    match site {
        FormSite::Thing => &THING_OPERATIONS,
        FormSite::Property(_) => &[Operation::ReadProperty, Operation::WriteProperty],
        FormSite::Action(_) => &[Operation::InvokeAction],
        FormSite::Event(_) => &[],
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
            refusal = ConsumerUnsupported::NoCompleteProvider;
            let mut chosen = None;
            let mut retained = self.retained;
            for profile in self.targets {
                if check
                    .binding
                    .is_some_and(|binding| binding != profile.binding)
                {
                    continue;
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
