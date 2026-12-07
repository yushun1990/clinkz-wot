//! Finite selection and detailed support inspection share Form qualification.
use super::*;
use clinkz_wot_core::thing::AffordanceSite;
use clinkz_wot_td::semantic::{ResolvedSemanticDocument, SemanticError};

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

/// Bounded support records for the assessed TD.
pub struct ConsumerSupportReport {
    entries: Vec<ConsumerSupport>,
    limit: usize,
}
fn report_limit(limit: usize) -> CoreError {
    CoreError::Selection {
        reason: SelectionFailureReason::PreparationReportLimit { limit },
        context: context(),
    }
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
            return Err(report_limit(self.limit));
        }
        self.entries.try_reserve(1).map_err(|_| busy())?;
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
        selector: ConsumerSelector,
        drive: impl FnMut(&mut ConsumerCompilation<'_>),
    ) -> CoreResult<PreparedConsumer> {
        self.assess(thing, Assessment::Default(selector), None, drive)
    }

    /// Prepare a named operation or a required set from one admitted TD.
    /// Every requested coordinate must select uniquely before returning any
    /// definitions. The report contains only the selected required operations.
    pub fn prepare_required(
        &self,
        thing: &Thing,
        required: &[ConsumerOperation<'_>],
        drive: impl FnMut(&mut ConsumerCompilation<'_>),
    ) -> CoreResult<PreparedConsumer> {
        self.assess(thing, Assessment::Required(required), None, drive)
    }

    /// Qualify one existing semantic operation on the supplied TD and targets.
    /// Reuse compares the selected source meaning with the retained content.
    pub fn prepare_with_content(
        &self,
        thing: &Thing,
        selector: ConsumerSelector,
        content: &Arc<ConsumerExecutionContent>,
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
        self.assess(thing, Assessment::Required(&required), Some(content), drive)
    }

    /// Independently qualify every Form and effective operation of the finite
    /// Consumer. Each candidate program is dropped after inspection. The report can
    /// contain ambiguity or unsupported entries even when nothing is selectable.
    pub fn inspect(
        &self,
        thing: &Thing,
        drive: impl FnMut(&mut ConsumerCompilation<'_>),
    ) -> CoreResult<ConsumerSupportReport> {
        self.assess(thing, Assessment::Inventory, None, drive)
            .map(|result| result.support)
    }

    fn assess(
        &self,
        thing: &Thing,
        mode: Assessment<'_>,
        reuse: Option<&Arc<ConsumerExecutionContent>>,
        mut drive: impl FnMut(&mut ConsumerCompilation<'_>),
    ) -> CoreResult<PreparedConsumer> {
        let rows = match mode {
            Assessment::Required([]) => return Err(invalid()),
            Assessment::Required(requests) if requests.len() > self.max_report_entries => {
                return Err(report_limit(self.max_report_entries));
            }
            Assessment::Required(requests) => requests.len(),
            Assessment::Default(_) | Assessment::Inventory => self.max_report_entries,
        };
        let mut result = PreparedConsumer {
            definitions: Vec::new(),
            support: ConsumerSupportReport {
                entries: Vec::new(),
                limit: rows,
            },
            content_constructions: 0,
        };
        let td_error = crate::producer_property_read::td_error;
        let mut cursor = self.traversal.walk(thing).map_err(td_error)?;
        let mut qualification = FormQualification {
            targets: &self.targets,
            compiler_calls: crate::CompilerCalls::new(self.max_compiler_calls),
            reuse,
            drive: &mut drive,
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
            match cursor.step().map_err(td_error)? {
                ValidatedProducerStep::Done => break,
                ValidatedProducerStep::Pending => continue,
                ValidatedProducerStep::Ready(ValidatedProducerEvent::Scope { scope, forms }) => {
                    if forms.is_some_and(|count| count > 0) {
                        site = FormSite::from_scope(scope);
                        operations = finite_operations(&site);
                        selectors = mode.selectors(&site, operations)?;
                        decided.fill(false);
                    }
                }
                ValidatedProducerStep::Ready(ValidatedProducerEvent::Form(form)) => {
                    let index = form.index;
                    let mut checks = [None; MAX_SITE_OPERATIONS];
                    let mut seen = [false; MAX_SITE_OPERATIONS];
                    let mut count = 0;
                    for &operation in form.effective_operations {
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
                        let resolved =
                            cursor.with_current_form(|document, target| -> CoreResult<()> {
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
                                    let status = match qualification.qualify(form, check)? {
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
                                                result
                                                    .definitions
                                                    .try_reserve(1)
                                                    .map_err(|_| busy())?;
                                                result.definitions.push(
                                                    candidate.into_definition(form, check.plan)?,
                                                );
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
                            });
                        match resolved {
                            Ok(outcome) => outcome?,
                            Err(ValidatedSemanticError::Admission(cause)) => {
                                return Err(td_error(cause));
                            }
                            Err(ValidatedSemanticError::Resolution(SemanticError::Allocation)) => {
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
    ) -> CoreResult<[Option<ConsumerSelector>; MAX_SITE_OPERATIONS]> {
        let requests = match self {
            Self::Default(selector) => return Ok([Some(selector); MAX_SITE_OPERATIONS]),
            Self::Inventory => return Ok([Some(ConsumerSelector::default()); MAX_SITE_OPERATIONS]),
            Self::Required(requests) => requests,
        };
        let mut selectors = [None; MAX_SITE_OPERATIONS];
        if site_name(site).len() <= 256 && !operations.is_empty() {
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

enum FormOutcome {
    Unsupported(ConsumerUnsupported),
    Unique(QualifiedForm),
    Ambiguous,
}

struct QualifiedForm {
    binding: BindingId,
    configuration: ConsumerBindingConfiguration,
    content: Arc<ConsumerExecutionContent>,
    artifact: BindingArtifact<HostBindingArtifact>,
}
impl QualifiedForm {
    fn into_definition(
        self,
        form: FormLoan<'_>,
        plan: PlanId,
    ) -> CoreResult<Arc<ConsumerDefinition>> {
        let definition = ConsumerDefinition::try_new(ConsumerDefinitionInput {
            content: self.content,
            binding: self.binding,
            form: form.index,
            plan,
            target: form.target.into(),
            artifact: self.artifact,
            configuration: self.configuration,
            content_type: form.content_type.into(),
        })
        .map_err(|e| e.error().error().clone())?;
        Ok(Arc::new(definition))
    }
}

struct FormQualification<'a> {
    targets: &'a [ConsumerPreparationTarget],
    compiler_calls: crate::CompilerCalls,
    reuse: Option<&'a Arc<ConsumerExecutionContent>>,
    drive: &'a mut dyn FnMut(&mut ConsumerCompilation<'_>),
    content_constructions: &'a mut usize,
}
impl FormQualification<'_> {
    fn qualify(&mut self, form: FormLoan<'_>, check: FormCheck) -> CoreResult<FormOutcome> {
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
                self.reuse,
                self.content_constructions,
            ) {
                Ok(content) => content,
                Err(CoreError::UnsupportedOperation(_)) => continue,
                Err(error) => return Err(error),
            };
            refusal = ConsumerUnsupported::NoCompleteProvider;
            let mut chosen = None;
            for profile in self.targets {
                if check
                    .binding
                    .is_some_and(|binding| binding != profile.binding)
                {
                    continue;
                }
                let configuration = profile
                    .compiler
                    .consumer_configuration()
                    .expect("registered target");
                if form.target.len() > configuration.target_capacity() {
                    continue;
                }
                if !(profile.supports)(&content, form.content_type) {
                    continue;
                }
                let candidate = BindingCandidate::new(
                    profile.binding,
                    BindingGeneration::INITIAL,
                    configuration.configuration(),
                    configuration.native_compatibility(),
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
                let mut job =
                    ConsumerCompilation::new(&profile.compiler, input, &mut self.compiler_calls);
                (self.drive)(&mut job);
                let artifact = match job.finish() {
                    Ok(artifact) => artifact,
                    Err(CoreError::UnsupportedOperation(_)) => continue,
                    Err(error) => return Err(error),
                };
                if chosen.is_some() {
                    return Ok(FormOutcome::Ambiguous);
                }
                chosen = Some(QualifiedForm {
                    binding: profile.binding,
                    configuration,
                    content: content.clone(),
                    artifact,
                });
            }
            if let Some(candidate) = chosen {
                return Ok(FormOutcome::Unique(candidate));
            }
        }
        Ok(FormOutcome::Unsupported(refusal))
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
