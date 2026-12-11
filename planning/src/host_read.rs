//! Direct, whole-individual preparation for the Host Read deployment.
//! A closed definition is only constructed after every described obligation
//! has a selected entry. Optional diagnostics have a separate allowance.
use alloc::{boxed::Box, sync::Arc, vec::Vec};
use clinkz_wot_core::{
    CoreError, CoreResult, Operation, host_read::*, security::SecurityRequirement,
};
use clinkz_wot_td::{
    individual::{Individual, IndividualError, IndividualSource, Location, PropertyForms},
    semantic::{FormOwner, ResolvedSemanticDocument, SemanticError},
};
use core::fmt;

const DEFAULT_COMPILATIONS: usize = 256;
const MAX_INSPECTION_ROWS: usize = 256;

/// One indicated Read within its effective Property scope. Related Forms can
/// be inspected together; the indicated Form's expanded dependencies are
/// already available. No live worker or caller credentials enter lowering.
pub struct ReadForm<'a> {
    pub forms: PropertyForms<'a>,
    pub form_index: u32,
    pub target: &'a str,
    /// Complete eligible security alternatives. The compiler must realize a whole branch.
    pub security: &'a [SecurityRequirement],
    pub document: &'a ResolvedSemanticDocument<'a>,
    contract: Arc<ReadContract>,
}

impl ReadForm<'_> {
    pub fn contract(&self) -> &ReadContract {
        &self.contract
    }
}

type Compiler = dyn Fn(&ReadForm<'_>) -> CoreResult<PreparedRead> + Send + Sync;

/// A linked implementation of a convention. The convention identifies peer
/// meaning. An implementation preference can break ties only within it.
pub struct ReadProvider {
    id: ReadProviderId,
    scheme: &'static str,
    convention: &'static str,
    compile: Box<Compiler>,
}

impl ReadProvider {
    pub fn new<P: NativePropertyRead>(
        id: ReadProviderId,
        scheme: &'static str,
        convention: &'static str,
        compile: impl Fn(&ReadForm<'_>) -> CoreResult<P> + Send + Sync + 'static,
    ) -> Self {
        Self {
            id,
            scheme,
            convention,
            compile: Box::new(move |input| {
                compile(input).map(|entry| PreparedRead::new(id, entry, input.contract.clone()))
            }),
        }
    }
}

/// A Binding supplied once to an integrated deployment. The compiler and its
/// actual worker are type-paired here. Independent provisioning uses the
/// same compiler without constructing a worker.
pub struct ReadBinding {
    provider: ReadProvider,
    worker: Arc<dyn core::any::Any + Send + Sync>,
}

impl ReadBinding {
    pub fn new<P: NativePropertyRead>(
        id: ReadProviderId,
        scheme: &'static str,
        convention: &'static str,
        compile: impl Fn(&ReadForm<'_>) -> CoreResult<P> + Send + Sync + 'static,
        worker: Arc<P::Worker>,
    ) -> Self {
        Self {
            provider: ReadProvider::new(id, scheme, convention, compile),
            worker,
        }
    }

    pub fn register(self, target: &mut ReadTarget, workers: &mut ReadWorkers) -> CoreResult<()> {
        target.reserve_provider(&self.provider)?;
        workers.add(self.provider.id, self.worker)?;
        target.providers.push(self.provider);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub enum ReadSelection {
    #[default]
    Unpinned,
    Prefer(ReadProviderId),
    /// Deployment authority for an exact provider and its peer convention.
    Pin(ReadProviderId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Refusal {
    Unsupported,
    Ambiguous,
    DecisionLimit,
    Storage,
    Compiler(CoreError),
}

#[derive(Debug)]
pub enum PrepareError {
    Invalid(IndividualError),
    Uncovered {
        location: Location,
        operation: Option<Operation>,
        form: Option<u32>,
        reason: Refusal,
    },
}

impl fmt::Display for PrepareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(error) => error.fmt(f),
            Self::Uncovered {
                location,
                operation,
                form,
                reason,
            } => {
                write!(
                    f,
                    "{reason:?} at {location:?}, {operation:?}, Form {form:?}"
                )
            }
        }
    }
}

impl std::error::Error for PrepareError {}

pub struct Inspection {
    pub admission: Result<(), PrepareError>,
    pub rows: Vec<InspectionRow>,
    pub incomplete: bool,
}

#[derive(Debug)]
pub struct InspectionRow {
    pub location: Location,
    pub form: u32,
    pub outcome: Result<ReadProviderId, Refusal>,
}

struct Report {
    rows: Vec<InspectionRow>,
    remaining: usize,
    incomplete: bool,
}

impl Report {
    fn record(
        &mut self,
        owner: FormOwner<'_>,
        form: u32,
        outcome: Result<ReadProviderId, Refusal>,
    ) {
        if self.remaining == 0 || self.rows.try_reserve(1).is_err() {
            self.incomplete = true;
            return;
        }
        self.remaining -= 1;
        self.rows.push(InspectionRow {
            location: Location::at(owner),
            form,
            outcome,
        });
    }
}

/// Effect-free target and deterministic search policy, with finite native
/// lowering attempts. Diagnostic row storage is supplied only to inspection.
pub struct ReadTarget {
    providers: Vec<ReadProvider>,
    selection: ReadSelection,
    compilations: usize,
}

impl Default for ReadTarget {
    fn default() -> Self {
        Self {
            providers: Vec::new(),
            selection: ReadSelection::Unpinned,
            compilations: DEFAULT_COMPILATIONS,
        }
    }
}

impl ReadTarget {
    pub fn new(providers: Vec<ReadProvider>, selection: ReadSelection) -> CoreResult<Self> {
        let mut target = Self {
            selection,
            ..Self::default()
        };
        for provider in providers {
            target.reserve_provider(&provider)?;
            target.providers.push(provider);
        }
        Ok(target)
    }

    fn reserve_provider(&mut self, provider: &ReadProvider) -> CoreResult<()> {
        use clinkz_wot_core::ErrorPhase;
        if self.providers.len() >= MAX_PROVIDERS
            || provider.id.is_empty()
            || provider.id.len() > MAX_NAME_BYTES
            || provider.scheme.is_empty()
            || provider.convention.is_empty()
            || self.providers.iter().any(|p| p.id == provider.id)
        {
            return Err(CoreError::Validation(context(
                ErrorPhase::Prepare,
                "Invalid or duplicate Host Read provider",
            )));
        }
        self.providers
            .try_reserve(1)
            .map_err(|_| pressure(ErrorPhase::Prepare, "Read provider backing unavailable"))
    }

    pub fn with_selection(mut self, selection: ReadSelection) -> Self {
        self.selection = selection;
        self
    }

    /// Maximum linked compiler calls in one decision. Zero permits only
    /// interfaces requiring no lowering. Does not size the diagnostic report.
    pub fn with_compile_limit(mut self, compilations: usize) -> Self {
        self.compilations = compilations;
        self
    }

    pub fn prepare(&self, source: IndividualSource<'_>) -> Result<ReadDefinition, PrepareError> {
        self.prepare_inner(source, None)
    }

    /// Optional additional analysis. Only the ordinary decision is reflected
    /// in admission. Any additionally visited fallback is diagnostic.
    pub fn inspect(&self, source: IndividualSource<'_>, max_rows: usize) -> Inspection {
        let mut report = Report {
            rows: Vec::new(),
            remaining: max_rows.min(MAX_INSPECTION_ROWS),
            incomplete: false,
        };
        let admission = self.prepare_inner(source, Some(&mut report)).map(drop);
        let incomplete = report.incomplete || admission.is_err();
        Inspection {
            admission,
            rows: report.rows,
            incomplete,
        }
    }

    fn prepare_inner(
        &self,
        source: IndividualSource<'_>,
        mut report: Option<&mut Report>,
    ) -> Result<ReadDefinition, PrepareError> {
        let individual = source.read().map_err(PrepareError::Invalid)?;
        let thing = individual.thing();
        let count = thing.properties.as_ref().map_or(0, |p| p.len());
        if count > MAX_PROPERTIES
            || thing
                .id
                .as_ref()
                .is_some_and(|id| id.as_str().len() > MAX_NAME_BYTES)
        {
            return Err(uncovered(
                FormOwner::Thing,
                None,
                None,
                Refusal::DecisionLimit,
            ));
        }
        check_coverage(&individual)?;
        let mut properties = Vec::new();
        properties
            .try_reserve_exact(count)
            .map_err(|_| uncovered(FormOwner::Thing, None, None, Refusal::Storage))?;
        let mut allowance = self.compilations;
        let mut inspection_allowance = DEFAULT_COMPILATIONS;
        for (name, _) in thing.properties.iter().flatten() {
            let owner = FormOwner::Property(name);
            if name.len() > MAX_NAME_BYTES {
                return Err(uncovered(
                    owner,
                    Some(Operation::ReadProperty),
                    None,
                    Refusal::DecisionLimit,
                ));
            }
            let forms = individual.property(name).expect("valid Property scope");
            let mut selected = None;
            let mut last_refusal = None;
            for (index, _) in forms.forms().enumerate() {
                let deciding = selected.is_none();
                if !deciding {
                    match report.as_deref_mut() {
                        None => break,
                        Some(report) if report.remaining == 0 || inspection_allowance == 0 => {
                            report.incomplete = true;
                            break;
                        }
                        Some(_) => {}
                    }
                }
                let result = self.select_form(
                    forms,
                    index,
                    if deciding {
                        &mut allowance
                    } else {
                        &mut inspection_allowance
                    },
                );
                if let Some(report) = report.as_deref_mut() {
                    report.record(
                        owner,
                        index as u32,
                        result.as_ref().map(|(id, _)| *id).map_err(Clone::clone),
                    );
                }
                if deciding {
                    match result {
                        Ok((_, entry)) => selected = Some(entry),
                        Err(reason @ Refusal::Unsupported) => last_refusal = Some((index, reason)),
                        Err(reason) => {
                            return Err(uncovered(
                                owner,
                                Some(Operation::ReadProperty),
                                Some(index),
                                reason,
                            ));
                        }
                    }
                }
            }
            let entry = selected.ok_or_else(|| {
                let (index, reason) = last_refusal.expect("valid Property has Forms");
                uncovered(owner, Some(Operation::ReadProperty), Some(index), reason)
            })?;
            properties.push((Arc::from(name.as_str()), entry));
        }
        ReadDefinition::from_author(
            thing.id.as_ref().map(|id| Arc::from(id.as_str())),
            properties,
        )
        .map_err(|error| uncovered(FormOwner::Thing, None, None, Refusal::Compiler(error)))
    }

    fn select_form(
        &self,
        forms: PropertyForms<'_>,
        index: usize,
        allowance: &mut usize,
    ) -> Result<(ReadProviderId, PreparedRead), Refusal> {
        let applicable = |provider: &ReadProvider, scheme: &str| {
            provider.scheme.eq_ignore_ascii_case(scheme)
                && !matches!(self.selection, ReadSelection::Pin(id) if id != provider.id)
        };
        if let Some(scheme) = forms.target_scheme(index)
            && !self
                .providers
                .iter()
                .any(|provider| applicable(provider, scheme))
        {
            return Err(Refusal::Unsupported);
        }
        let target = forms.resolve_target(index).map_err(semantic_error)?;
        let scheme = target
            .split_once(':')
            .map(|(scheme, _)| scheme)
            .ok_or(Refusal::Unsupported)?;
        let preferred = |provider: &&ReadProvider| matches!(self.selection, ReadSelection::Prefer(id) if id == provider.id);
        let candidates = || {
            self.providers
                .iter()
                .filter(|provider| applicable(provider, scheme))
        };
        let mut ordered = candidates()
            .filter(preferred)
            .chain(candidates().filter(|provider| !preferred(provider)))
            .peekable();
        if ordered.peek().is_none() {
            return Err(Refusal::Unsupported);
        }

        let owner = FormOwner::Property(forms.name());
        let form = index as u32;
        let document = forms.resolve(form).map_err(semantic_error)?;
        let security = crate::security::prepare_security(&document, owner, form)
            .and_then(|requirement| requirement.alternatives())
            .map_err(compile_error)?;
        if security.is_empty() {
            return Err(Refusal::Unsupported);
        }
        if document.property().schema.facts().write_only {
            return Err(Refusal::Unsupported);
        }
        let output = crate::type_schema::prepare_schema(document.property().schema)
            .map_err(compile_error)?;
        let responses = crate::responses::prepare(&document, owner, form).map_err(compile_error)?;
        let input = ReadForm {
            forms,
            form_index: form,
            target: &target,
            document: &document,
            security: &security,
            contract: Arc::new(ReadContract::new(output, responses)),
        };

        let mut winner: Option<(&ReadProvider, PreparedRead)> = None;
        for provider in ordered {
            if let Some((first, _)) = &winner
                && preferred(first)
                && first.convention == provider.convention
            {
                continue;
            }
            *allowance = allowance.checked_sub(1).ok_or(Refusal::DecisionLimit)?;
            match (provider.compile)(&input) {
                Ok(entry) => {
                    if winner.is_some() {
                        return Err(Refusal::Ambiguous);
                    }
                    winner = Some((provider, entry));
                }
                Err(CoreError::UnsupportedOperation(_)) => continue,
                Err(error) => return Err(compile_error(error)),
            }
        }
        winner
            .map(|(provider, entry)| (provider.id, entry))
            .ok_or(Refusal::Unsupported)
    }
}

fn uncovered(
    owner: FormOwner<'_>,
    operation: Option<Operation>,
    form: Option<usize>,
    reason: Refusal,
) -> PrepareError {
    PrepareError::Uncovered {
        location: Location::at(owner),
        operation,
        form: form.map(|i| i as u32),
        reason,
    }
}

/// Compare the effective declaration, including each root Form. A decline at
/// this boundary does not depend on provider support or registration order.
fn check_coverage(individual: &Individual<'_>) -> Result<(), PrepareError> {
    let thing = individual.thing();
    let unsupported = |owner, operation, form| {
        uncovered(owner, Some(operation), Some(form), Refusal::Unsupported)
    };
    if let Some(form) = thing.forms.iter().flatten().next() {
        return Err(unsupported(
            FormOwner::Thing,
            form.op.as_ref().unwrap()[0],
            0,
        ));
    }
    if let Some((name, action)) = thing.actions.iter().flatten().next() {
        let ops = clinkz_wot_td::td_defaults::effective_form_operations(
            clinkz_wot_td::td_defaults::FormContext::Action(action),
            &action._interaction.forms[0],
        );
        return Err(unsupported(FormOwner::Action(name), ops[0], 0));
    }
    if let Some((name, event)) = thing.events.iter().flatten().next() {
        let ops = clinkz_wot_td::td_defaults::effective_form_operations(
            clinkz_wot_td::td_defaults::FormContext::Event(event),
            &event._interaction.forms[0],
        );
        return Err(unsupported(FormOwner::Event(name), ops[0], 0));
    }
    for (name, _) in thing.properties.iter().flatten() {
        let forms = individual.property(name).expect("valid Property scope");
        if let Some((index, operation)) = forms
            .operations()
            .find(|(_, op)| *op != Operation::ReadProperty)
        {
            return Err(unsupported(FormOwner::Property(name), operation, index));
        }
    }
    Ok(())
}

fn semantic_error(error: SemanticError) -> Refusal {
    match error {
        SemanticError::Limit => Refusal::DecisionLimit,
        SemanticError::Allocation => Refusal::Storage,
        SemanticError::UnsupportedContext | SemanticError::UnsupportedDependency => {
            Refusal::Unsupported
        }
    }
}

fn compile_error(error: CoreError) -> Refusal {
    match error {
        CoreError::UnsupportedOperation(_) => Refusal::Unsupported,
        CoreError::LimitExceeded { .. } => Refusal::DecisionLimit,
        CoreError::Backpressure(_) => Refusal::Storage,
        error => Refusal::Compiler(error),
    }
}
