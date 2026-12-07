//! Whole-description Producer lending. No supported-leaf selection occurs here.
use super::*;
use crate::{
    affordance::{ActionAffordance, EventAffordance},
    td_defaults::{FormContext, default_operations_for_context},
};

#[cfg(feature = "std")]
const FORM_SCRATCH_LIMITS: [R; 5] = [
    R::AdmissionTemporaryBytesPerOperationMax,
    R::AdmissionTemporaryBytesGlobalMax,
    R::PeakLiveBytesPerAdmissionMax,
    R::AdmissionPeakLiveBytesGlobalMax,
    R::EngineLiveBytesGlobalMax,
];

/// Space available for caller-backed scratch beside a live semantic loan.
#[cfg(feature = "std")]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ValidatedFormScratch {
    /// Configured resource with the least remaining capacity.
    pub limiting_resource: R,
    /// Bytes the callback can use under that ceiling while the loan is live.
    pub available_bytes: u64,
}

#[cfg(feature = "std")]
impl ValidatedThingAdmissionConfig {
    /// Upper bound for funding a fresh admission's shared scratch reservation.
    pub fn temporary_allowance(&self) -> u64 {
        FORM_SCRATCH_LIMITS
            .into_iter()
            .map(|kind| self.policy.get(kind))
            .min()
            .unwrap()
    }
}

/// Original declaration scope, including affordances with no Forms.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValidatedProducerScope<'a> {
    Thing,
    Property(&'a str),
    Action(&'a str),
    Event(&'a str),
}
#[derive(Clone, Copy)]
enum Owner<'a> {
    Thing,
    Property(&'a str, &'a PropertyAffordance),
    Action(&'a str, &'a ActionAffordance),
    Event(&'a str, &'a EventAffordance),
}
impl<'a> Owner<'a> {
    fn scope(self) -> ValidatedProducerScope<'a> {
        match self {
            Self::Thing => ValidatedProducerScope::Thing,
            Self::Property(n, _) => ValidatedProducerScope::Property(n),
            Self::Action(n, _) => ValidatedProducerScope::Action(n),
            Self::Event(n, _) => ValidatedProducerScope::Event(n),
        }
    }
    fn context(self) -> FormContext<'a> {
        match self {
            Self::Thing => FormContext::Thing,
            Self::Property(_, p) => FormContext::Property(p),
            Self::Action(_, a) => FormContext::Action(a),
            Self::Event(_, e) => FormContext::Event(e),
        }
    }
    fn forms(self, thing: &'a Thing) -> Option<&'a [Form]> {
        match self {
            Self::Thing => thing.forms.as_deref(),
            Self::Property(_, p) => Some(&p._interaction.forms),
            Self::Action(_, a) => Some(&a._interaction.forms),
            Self::Event(_, e) => Some(&e._interaction.forms),
        }
    }
}
enum Entries<'a> {
    Properties(btree_map::Iter<'a, String, PropertyAffordance>),
    Actions(btree_map::Iter<'a, String, ActionAffordance>),
    Events(btree_map::Iter<'a, String, EventAffordance>),
}
impl<'a> Entries<'a> {
    fn next(&mut self) -> Option<Owner<'a>> {
        match self {
            Self::Properties(i) => i.next().map(|(n, p)| Owner::Property(n, p)),
            Self::Actions(i) => i.next().map(|(n, a)| Owner::Action(n, a)),
            Self::Events(i) => i.next().map(|(n, e)| Owner::Event(n, e)),
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Start,
    ScopePay,
    Scope,
    Forms,
    Resolve,
    Allocate,
    Uri,
    Finish,
    Form,
    Next,
    Done,
}

/// Move-only continuation of complete Basic admission, with the same ledger
/// and nonrenewable source-work allowance. Ready loans require acknowledgement.
pub struct ValidatedProducerCursor<'td> {
    owner: ValidatedThingCursor<'td>,
    stage: Stage,
    cause: Option<Cause>,
    category: u8,
    entries: Option<Entries<'td>>,
    scope: Owner<'td>,
    ordinal: usize,
    form: usize,
    last: Option<(Owner<'td>, u32)>,
    alias: Option<&'td str>,
    resolver: Option<uri::Resolution<'td>>,
    scratch: UriBlock,
    effective: u64,
}
pub enum ValidatedProducerStep<'a> {
    Pending,
    Ready(ValidatedProducerEvent<'a>),
    Done,
}
pub enum ValidatedProducerEvent<'a> {
    Scope {
        scope: ValidatedProducerScope<'a>,
        forms: Option<usize>,
    },
    Form(ValidatedProducerForm<'a>),
}
/// Effective operations retain the complete set, including explicitly empty
/// sets. Security overrides also preserve explicit emptiness.
pub struct ValidatedProducerForm<'a> {
    pub scope: ValidatedProducerScope<'a>,
    pub index: u32,
    pub declared_operations: Option<&'a [Operation]>,
    pub effective_operations: &'a [Operation],
    pub effective_security: &'a [String],
    pub resolved_href: &'a str,
    /// True when the resolved href is a non-template URI with a scheme.
    pub resolved_href_is_absolute: bool,
}
impl<'td> ValidatedThing<'td> {
    pub fn into_producer(mut self) -> ValidatedProducerCursor<'td> {
        self.owner.phase = Phase::Semantics;
        let effective = self.owner.counts.content;
        ValidatedProducerCursor {
            owner: self.owner,
            stage: Stage::Start,
            cause: None,
            category: 0,
            entries: None,
            scope: Owner::Thing,
            ordinal: 0,
            form: 0,
            last: None,
            alias: None,
            resolver: None,
            scratch: UriBlock::default(),
            effective,
        }
    }
}
impl<'td> ValidatedProducerCursor<'td> {
    /// Parent scratch required across the next walk step. A replacement URI
    /// block reuses the released block's funding. After Done this is the walk
    /// backing that stays live beside each indexed semantic loan.
    #[cfg(feature = "std")]
    pub fn next_step_temporary_bytes(&self) -> Result<u64, Cause> {
        let mut capacity = self.scratch.capacity;
        if self.stage == Stage::Allocate {
            capacity = capacity.max(
                self.owner
                    .uri_block_capacity(self.current_form().href.as_str())?,
            );
        }
        walk_temporary_bytes(&self.owner, capacity)
    }

    pub fn acknowledge(&mut self) {
        match self.stage {
            Stage::Scope => self.stage = Stage::Forms,
            Stage::Form => {
                self.form += 1;
                self.stage = Stage::Forms;
            }
            _ => {}
        }
    }

    /// Revisit a completed Form walk on the original admission. Re-resolving
    /// hrefs and lending semantics spend the remaining source work and ledger.
    pub fn rewind(&mut self) {
        if self.stage == Stage::Done && self.cause.is_none() {
            self.scratch.release(&mut self.owner.stack.ledger);
            self.stage = Stage::Start;
            self.category = 0;
            self.entries = None;
            self.scope = Owner::Thing;
            self.ordinal = 0;
            self.form = 0;
            self.last = None;
            self.alias = None;
            self.resolver = None;
            self.effective = self.owner.counts.content;
        }
    }

    pub fn step(
        &mut self,
        budget: &mut WorkBudget,
        cancel: bool,
    ) -> Result<ValidatedProducerStep<'_>, Cause> {
        self.advance(&mut Some(budget), cancel)
    }

    fn advance(
        &mut self,
        budget: &mut Option<&mut WorkBudget>,
        cancel: bool,
    ) -> Result<ValidatedProducerStep<'_>, Cause> {
        if let Some(cause) = self.cause {
            return Err(cause);
        }
        if cancel {
            let cause = Cause::Cancelled {
                phase: Phase::Semantics,
            };
            self.cause = Some(cause);
            return Err(cause);
        }
        if !matches!(self.stage, Stage::Scope | Stage::Form | Stage::Done) {
            if budget.as_ref().is_some_and(|b| b.is_exhausted()) {
                return Ok(ValidatedProducerStep::Pending);
            }
            if let Err(cause) = self.tick(budget) {
                self.cause = Some(cause);
                return Err(cause);
            }
        }
        Ok(match self.stage {
            Stage::Done => ValidatedProducerStep::Done,
            Stage::Scope => ValidatedProducerStep::Ready(ValidatedProducerEvent::Scope {
                scope: self.scope.scope(),
                forms: self.scope.forms(self.owner.thing).map(<[Form]>::len),
            }),
            Stage::Form => {
                let form = self.current_form();
                ValidatedProducerStep::Ready(ValidatedProducerEvent::Form(ValidatedProducerForm {
                    scope: self.scope.scope(),
                    index: self.form as u32,
                    declared_operations: form.op.as_deref(),
                    effective_operations: form
                        .op
                        .as_deref()
                        .unwrap_or_else(|| default_operations_for_context(self.scope.context())),
                    effective_security: crate::td_defaults::effective_form_security(
                        self.owner.thing,
                        form,
                    ),
                    resolved_href: self.alias.unwrap_or_else(|| self.scratch.text()),
                    // The resolver writes to scratch only when it applies an absolute base.
                    resolved_href_is_absolute: self.alias.is_none() || form.href.is_absolute_uri(),
                }))
            }
            _ => ValidatedProducerStep::Pending,
        })
    }
    fn current_form(&self) -> &'td Form {
        &self.scope.forms(self.owner.thing).unwrap()[self.form]
    }
    fn tick(&mut self, budget: &mut Option<&mut WorkBudget>) -> Result<(), Cause> {
        let nodes = if self.stage == Stage::Next {
            // Pay iterator creation as well as advance across category changes.
            iter_cost(
                self.owner
                    .thing
                    .properties
                    .as_ref()
                    .map_or(0, BTreeMap::len)
                    .max(self.owner.thing.actions.as_ref().map_or(0, BTreeMap::len))
                    .max(self.owner.thing.events.as_ref().map_or(0, BTreeMap::len)),
            )
        } else {
            1
        };
        let key_bytes = if matches!(self.stage, Stage::ScopePay | Stage::Finish) {
            match self.scope {
                Owner::Thing => 0,
                Owner::Property(n, _) | Owner::Action(n, _) | Owner::Event(n, _) => n.len() as u64,
            }
        } else {
            0
        };
        let costs = match self.stage {
            Stage::Uri => [
                (W::UriBytes, self.resolver.as_ref().unwrap().work()),
                (
                    W::CodecOutputBytes,
                    self.resolver.as_ref().unwrap().output_work(),
                ),
            ],
            Stage::Allocate => [(W::DocumentNodes, nodes), (W::CleanupItems, 1)],
            _ => [(W::DocumentNodes, nodes), (W::CodecInputBytes, key_bytes)],
        };
        if !self.owner.pay(budget, &costs)? {
            return Ok(());
        }
        match self.stage {
            Stage::Start => self.stage = Stage::ScopePay,
            Stage::ScopePay => self.stage = Stage::Scope,
            Stage::Forms => {
                if self.form == self.scope.forms(self.owner.thing).map_or(0, <[Form]>::len) {
                    if self.category != 0 {
                        self.ordinal += 1;
                    }
                    self.stage = Stage::Next;
                } else {
                    self.stage = Stage::Resolve;
                }
            }
            Stage::Next => {
                if let Some(owner) = self.entries.as_mut().and_then(Entries::next) {
                    self.scope = owner;
                    self.form = 0;
                    self.stage = Stage::ScopePay;
                } else {
                    self.category += 1;
                    self.ordinal = 0;
                    self.entries = match self.category {
                        1 => self
                            .owner
                            .thing
                            .properties
                            .as_ref()
                            .map(|m| Entries::Properties(m.iter())),
                        2 => self
                            .owner
                            .thing
                            .actions
                            .as_ref()
                            .map(|m| Entries::Actions(m.iter())),
                        3 => self
                            .owner
                            .thing
                            .events
                            .as_ref()
                            .map(|m| Entries::Events(m.iter())),
                        _ => {
                            self.stage = Stage::Done;
                            None
                        }
                    };
                }
            }
            Stage::Resolve => {
                match uri::Target::new(self.owner.thing.base.as_ref(), &self.current_form().href)
                    .map_err(|_| self.uri_error())?
                {
                    uri::Target::Alias(raw) => {
                        self.alias = Some(raw);
                        self.stage = Stage::Finish;
                    }
                    uri::Target::Resolve(r) => {
                        self.alias = None;
                        self.resolver = Some(r);
                        self.stage = Stage::Allocate;
                    }
                }
            }
            Stage::Allocate => {
                let href = self.current_form().href.as_str();
                self.owner
                    .allocate_uri_block(&mut self.scratch, href, producer_inline_bytes())?;
                self.stage = Stage::Uri;
            }
            Stage::Uri => {
                if self.resolver.as_mut().unwrap().tick(&mut self.scratch) {
                    self.stage = Stage::Finish;
                }
            }
            Stage::Finish => {
                let length = self.alias.map_or(self.scratch.len, str::len) as u64;
                self.owner
                    .policy
                    .check(R::UriTemplateSourceBytesMax, length, Phase::Semantics)?;
                if self.alias.is_none() {
                    self.effective = add(self.effective, length, Phase::Semantics)?;
                }
                self.owner.policy.check(
                    R::GeneratedEffectiveDocumentBytesMax,
                    self.effective,
                    Phase::Semantics,
                )?;
                self.last = Some((self.scope, self.form as u32));
                self.stage = Stage::Form;
            }
            Stage::Scope | Stage::Form | Stage::Done => unreachable!(),
        }
        Ok(())
    }
    fn uri_error(&self) -> Cause {
        let kind = match self.scope {
            Owner::Thing => b::OwnerKind::Thing,
            Owner::Property(..) => b::OwnerKind::Property,
            Owner::Action(..) => b::OwnerKind::Action,
            Owner::Event(..) => b::OwnerKind::Event,
        };
        let mut site = b::Site::new(
            b::Owner {
                kind,
                ordinal: self.ordinal,
            },
            b::Field::FormHref,
        );
        site.index = self.form;
        Cause::Invalid(ValidatedThingInvalid {
            kind: ValidatedThingInvalidKind::InvalidUri,
            phase: Phase::Semantics,
            node_ordinal: self.ordinal as u64,
            site,
            rule: Rule::Uri,
        })
    }

    /// Resolves the current paid Form (or the final one after Done).
    /// The callback cannot retain a source/arena loan. This is semantic input,
    /// not an installation permit or certification of a Binding's support.
    /// Arena backing is charged to this original ledger until physical Drop,
    /// including callback failure or unwinding.
    #[cfg(feature = "std")]
    pub fn with_property_semantics<T: 'static>(
        &mut self,
        property: &str,
        index: u32,
        budget: &mut WorkBudget,
        lower: impl FnOnce(&crate::semantic::ResolvedSemanticDocument<'_>, &str, &mut WorkBudget) -> T,
    ) -> Result<Option<T>, ValidatedSemanticError> {
        self.with_form_semantics(
            ValidatedProducerScope::Property(property),
            index,
            budget,
            lower,
        )
    }

    /// A selected Form's shared, lossless semantic loan. Repeated Forms may
    /// use different registered Bindings; neither their data nor their native
    /// resources are attached to this temporary source/arena. The callback must
    /// construct owned output before the loan and its original ledger release.
    #[cfg(feature = "std")]
    pub fn with_form_semantics<T: 'static>(
        &mut self,
        scope: ValidatedProducerScope<'_>,
        index: u32,
        budget: &mut WorkBudget,
        lower: impl FnOnce(&crate::semantic::ResolvedSemanticDocument<'_>, &str, &mut WorkBudget) -> T,
    ) -> Result<Option<T>, ValidatedSemanticError> {
        if let Some(cause) = self.cause {
            return Err(ValidatedSemanticError::Admission(cause));
        }
        if !matches!(self.stage, Stage::Form | Stage::Done) || self.last.is_none() {
            return Err(ValidatedSemanticError::Resolution(
                crate::semantic::SemanticError::UnsupportedDependency,
            ));
        }
        let href = self.alias.unwrap_or_else(|| self.scratch.text());
        Self::lend_form(
            &mut self.owner,
            self.scratch.capacity,
            self.last,
            scope,
            index,
            budget,
            |document, _, budget| lower(document, href, budget),
        )
    }

    /// Deduct caller-funded scratch from the configured temporary ceilings before
    /// acquisition. It can coexist with the remaining walk and loans. The caller
    /// retains its own backing and the cursor keeps its original TD ledger.
    #[cfg(feature = "std")]
    pub fn split_temporary_allowance(&mut self, bytes: u64) -> Result<(), Cause> {
        if let Some(cause) = self.cause {
            return Err(cause);
        }
        form_scratch(&self.owner, self.scratch.capacity, bytes)?;
        for kind in FORM_SCRATCH_LIMITS {
            let i = CATALOG.iter().position(|&k| k == kind).expect("TD catalog");
            self.owner.policy.values[i] -= bytes;
        }
        Ok(())
    }

    /// After the coordinate/URI walk, lend the selected Form from this same
    /// immutable admitted input. The caller retains the resolved href from
    /// that walk. The callback receives the limiting resource and remaining
    /// scratch bytes and supplies its own backing. TD spends its original ledger
    /// and work budget for each loan.
    #[cfg(feature = "std")]
    pub fn with_indexed_form_semantics<T: 'static>(
        &mut self,
        scope: ValidatedProducerScope<'_>,
        index: u32,
        budget: &mut WorkBudget,
        lower: impl FnOnce(
            &crate::semantic::ResolvedSemanticDocument<'_>,
            ValidatedFormScratch,
            &mut WorkBudget,
        ) -> T,
    ) -> Result<Option<T>, ValidatedSemanticError> {
        if let Some(cause) = self.cause {
            return Err(ValidatedSemanticError::Admission(cause));
        }
        if self.stage != Stage::Done {
            return Err(ValidatedSemanticError::Resolution(
                crate::semantic::SemanticError::UnsupportedDependency,
            ));
        }
        Self::lend_form(
            &mut self.owner,
            self.scratch.capacity,
            None,
            scope,
            index,
            budget,
            lower,
        )
    }

    #[cfg(feature = "std")]
    #[allow(clippy::too_many_arguments)]
    fn lend_form<T: 'static>(
        owner: &mut ValidatedThingCursor<'td>,
        uri_capacity: usize,
        current: Option<(Owner<'td>, u32)>,
        scope: ValidatedProducerScope<'_>,
        index: u32,
        budget: &mut WorkBudget,
        lower: impl FnOnce(
            &crate::semantic::ResolvedSemanticDocument<'_>,
            ValidatedFormScratch,
            &mut WorkBudget,
        ) -> T,
    ) -> Result<Option<T>, ValidatedSemanticError> {
        use crate::semantic::{ResolvedSemanticDocument as Document, SemanticError};
        let key_bytes = match current.map_or(scope, |(owner, _)| owner.scope()) {
            ValidatedProducerScope::Thing => 0,
            ValidatedProducerScope::Property(name)
            | ValidatedProducerScope::Action(name)
            | ValidatedProducerScope::Event(name) => name.len() as u64,
        };
        if !owner
            .pay(
                &mut Some(budget),
                &[
                    (W::DocumentNodes, crate::semantic::RESOLUTION_WORK),
                    (W::CleanupItems, 2),
                    (W::CodecInputBytes, key_bytes),
                ],
            )
            .map_err(ValidatedSemanticError::Admission)?
        {
            return Ok(None);
        }
        if current.is_some_and(|(owner, i)| i != index || owner.scope() != scope) {
            return Err(ValidatedSemanticError::Resolution(
                SemanticError::UnsupportedDependency,
            ));
        }
        let bytes = Document::capacity_bytes();
        let headroom =
            form_scratch(owner, uri_capacity, bytes).map_err(ValidatedSemanticError::Admission)?;
        for layout in Document::allocation_layouts() {
            owner
                .policy
                .check(
                    R::LargestContiguousAllocationBytesMax,
                    layout.size() as u64,
                    Phase::Semantics,
                )
                .map_err(ValidatedSemanticError::Admission)?;
        }
        let reservation = owner
            .stack
            .ledger
            .as_mut()
            .expect("ledger-backed indexed walk")
            .try_reserve_temporary(R::AdmissionTemporaryBytesPerOperationMax, bytes)
            .ok_or(ValidatedSemanticError::Resolution(
                SemanticError::Allocation,
            ))?;
        let form_owner = form_owner(scope);
        let (document, used) = Document::resolve_form_metered(owner.thing, form_owner, index);
        let unused = crate::semantic::RESOLUTION_WORK - used;
        budget.set_remaining(
            W::DocumentNodes,
            budget.remaining(W::DocumentNodes) + unused,
        );
        owner.remaining += unused;
        let document = document.map_err(ValidatedSemanticError::Resolution)?;
        let result = lower(&document, headroom, budget);
        drop(document);
        drop(reservation);
        Ok(Some(result))
    }
}
#[cfg(feature = "std")]
fn form_owner(scope: ValidatedProducerScope<'_>) -> crate::semantic::FormOwner<'_> {
    use crate::semantic::FormOwner;
    match scope {
        ValidatedProducerScope::Thing => FormOwner::Thing,
        ValidatedProducerScope::Property(n) => FormOwner::Property(n),
        ValidatedProducerScope::Action(n) => FormOwner::Action(n),
        ValidatedProducerScope::Event(n) => FormOwner::Event(n),
    }
}

/// Reusable source policy for the Host forward Form walk. Each walk owns its
/// progress. The default uses Gateway's TD source limits.
#[cfg(feature = "std")]
pub struct FormTraversalProfile {
    config: ValidatedThingAdmissionConfig,
}

#[cfg(feature = "std")]
impl Default for FormTraversalProfile {
    fn default() -> Self {
        use clinkz_wot_foundation::{GatewayDefaultV1, StaticResourceProfile};
        Self {
            config: ValidatedThingAdmissionConfig::from_catalog(
                GatewayDefaultV1::LIMITS,
                &CATALOG[..SOURCE_LIMITS],
            )
            .expect("supported Host TD source limits"),
        }
    }
}

#[cfg(feature = "std")]
impl FormTraversalProfile {
    /// Use the source bounds from an existing deployment's checked TD policy.
    pub fn from_td_config(config: &ValidatedThingAdmissionConfig) -> Self {
        Self {
            config: ValidatedThingAdmissionConfig {
                policy: config.policy,
            },
        }
    }

    /// Maximum cumulative TD traversal work for Basic validation, Form walking
    /// and semantic resolution. Zero refuses the first step. Each new walk
    /// starts at this limit and each semantic loan also obeys the resolver's
    /// own atomic limit.
    pub fn with_document_work_limit(mut self, limit: u64) -> Self {
        self.config.policy.values[Policy::index(R::DocumentValidationWorkUnitsMax)] = limit;
        self
    }

    pub fn walk<'td>(&self, thing: &'td Thing) -> Result<ValidatedForms<'td>, Cause> {
        let mut owner = ValidatedThingCursor::new(thing, &self.config, None);
        while !owner.tick(&mut None)? {}
        Ok(ValidatedForms {
            walk: ValidatedThing { owner }.into_producer(),
            refusal: None,
        })
    }
}

/// Forward-only walk for standalone preparation. TD owns the frame stack and
/// URI block. Basic validation, the Form walk and semantic resolution share
/// the original document work limit. A loan cannot outlive its callback.
#[cfg(feature = "std")]
pub struct ValidatedForms<'td> {
    walk: ValidatedProducerCursor<'td>,
    refusal: Option<crate::semantic::SemanticError>,
}

#[cfg(feature = "std")]
impl<'td> ValidatedForms<'td> {
    pub fn new(thing: &'td Thing) -> Result<Self, Cause> {
        FormTraversalProfile::default().walk(thing)
    }

    pub fn step(&mut self) -> Result<ValidatedProducerStep<'_>, Cause> {
        self.walk.advance(&mut None, false)
    }

    pub fn acknowledge(&mut self) {
        self.refusal = None;
        self.walk.acknowledge();
    }

    /// A refused resolution is final for this ready Form on this walk. Acknowledging
    /// advances to the next Form. A fresh walk can retry an allocation failure.
    pub fn with_current_form<T>(
        &mut self,
        lower: impl FnOnce(&crate::semantic::ResolvedSemanticDocument<'_>, &str) -> T,
    ) -> Result<T, ValidatedSemanticError> {
        use crate::semantic::{RESOLUTION_WORK, ResolvedSemanticDocument, SemanticError};
        let walk = &mut self.walk;
        if let Some(cause) = walk.cause {
            return Err(ValidatedSemanticError::Admission(cause));
        }
        if walk.stage != Stage::Form {
            return Err(ValidatedSemanticError::Resolution(
                SemanticError::UnsupportedDependency,
            ));
        }
        if let Some(error) = self.refusal {
            return Err(ValidatedSemanticError::Resolution(error));
        }
        let limit = walk.owner.remaining.min(RESOLUTION_WORK);
        let (document, used, refused) = ResolvedSemanticDocument::resolve_with_limit(
            walk.owner.thing,
            form_owner(walk.scope.scope()),
            walk.form as u32,
            limit,
        );
        walk.owner.remaining -= used;
        if let Some(requested) = refused.filter(|_| limit < RESOLUTION_WORK) {
            let configured = walk.owner.policy.get(R::DocumentValidationWorkUnitsMax);
            let cause = Cause::Limit(ValidatedThingLimit {
                kind: R::DocumentValidationWorkUnitsMax,
                configured,
                observed: (configured - walk.owner.remaining).saturating_add(requested),
                phase: Phase::Semantics,
            });
            walk.cause = Some(cause);
            return Err(ValidatedSemanticError::Admission(cause));
        }
        let document = document.map_err(|error| {
            self.refusal = Some(error);
            ValidatedSemanticError::Resolution(error)
        })?;
        Ok(lower(
            &document,
            walk.alias.unwrap_or_else(|| walk.scratch.text()),
        ))
    }
}

#[cfg(feature = "std")]
fn form_scratch(
    owner: &ValidatedThingCursor<'_>,
    uri_capacity: usize,
    additional: u64,
) -> Result<ValidatedFormScratch, Cause> {
    let temporary = add(
        walk_temporary_bytes(owner, uri_capacity)?,
        additional,
        Phase::Semantics,
    )?;
    // The global live ceilings also cover upstream backing on the original ledger.
    let live = add(
        owner
            .stack
            .ledger
            .as_ref()
            .expect("ledger-backed walk")
            .live_bytes(),
        producer_inline_bytes(),
        Phase::Semantics,
    )
    .and_then(|bytes| add(bytes, additional, Phase::Semantics))?;
    let mut tightest = ValidatedFormScratch {
        limiting_resource: FORM_SCRATCH_LIMITS[0],
        available_bytes: u64::MAX,
    };
    for kind in FORM_SCRATCH_LIMITS {
        let used = match kind {
            R::AdmissionPeakLiveBytesGlobalMax | R::EngineLiveBytesGlobalMax => live,
            _ => temporary,
        };
        owner.policy.check(kind, used, Phase::Semantics)?;
        let available = owner.policy.get(kind) - used;
        if available < tightest.available_bytes {
            tightest = ValidatedFormScratch {
                limiting_resource: kind,
                available_bytes: available,
            };
        }
    }
    Ok(tightest)
}

#[cfg(feature = "std")]
fn walk_temporary_bytes(
    owner: &ValidatedThingCursor<'_>,
    uri_capacity: usize,
) -> Result<u64, Cause> {
    let frames = Layout::array::<Frame<'_>>(owner.stack.frames.capacity)
        .expect("checked on acquisition")
        .size() as u64;
    add(frames, uri_capacity as u64, Phase::Semantics)
        .and_then(|bytes| add(bytes, producer_inline_bytes(), Phase::Semantics))
}

pub(super) fn producer_inline_bytes() -> u64 {
    2 * mem::size_of::<ValidatedProducerCursor<'static>>() as u64
}
impl Drop for ValidatedProducerCursor<'_> {
    fn drop(&mut self) {
        self.scratch.release(&mut self.owner.stack.ledger);
    }
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use clinkz_wot_foundation::{GatewayDefaultV1, Generation, SlotIndex, StaticResourceProfile};
    fn work() -> WorkBudget {
        W::ALL
            .into_iter()
            .fold(WorkBudget::new(), |b, w| b.with_remaining(w, 1_000_000))
    }
    fn producer(thing: &Thing, temporary: u64) -> ValidatedProducerCursor<'_> {
        let ledger = AdmissionLedger::new(
            SlotIndex::new(1),
            Generation::INITIAL,
            0,
            temporary,
            0,
            0,
            0,
            0,
        );
        producer_with_ledger(thing, GatewayDefaultV1::LIMITS, ledger)
    }

    fn producer_with_ledger<'a>(
        thing: &'a Thing,
        limits: &ResourceLimits,
        ledger: AdmissionLedger,
    ) -> ValidatedProducerCursor<'a> {
        let config = ValidatedThingAdmissionConfig::try_from_limits(limits).unwrap();
        let mut c = ValidatedThingCursor::from_thing(thing, &config, ledger);
        let mut cursor = loop {
            match c.step(&mut work(), false) {
                ValidatedThingProgress::Pending(next) => c = next,
                ValidatedThingProgress::Complete(proof) => break proof.into_producer(),
                ValidatedThingProgress::Failed(e) => panic!("{e:?}"),
            }
        };
        loop {
            match cursor.step(&mut work(), false).unwrap() {
                ValidatedProducerStep::Done => break,
                ValidatedProducerStep::Ready(_) => cursor.acknowledge(),
                _ => {}
            }
        }
        cursor
    }
    #[test]
    fn standalone_form_lends_with_the_work_left_after_validation() {
        let thing = serde_json::from_value(serde_json::json!({
            "@context":"https://www.w3.org/2022/wot/td/v1.1", "title":"late form",
            "security":"n", "securityDefinitions":{"n":{"scheme":"nosec"}},
            "properties":{"a":{"type":"integer","forms":[{"href":"urn:example:a"}]}}
        }))
        .unwrap();
        let mut forms = ValidatedForms::new(&thing).unwrap();
        loop {
            match forms.step().unwrap() {
                ValidatedProducerStep::Ready(ValidatedProducerEvent::Form(_)) => break,
                ValidatedProducerStep::Ready(_) => forms.acknowledge(),
                ValidatedProducerStep::Pending => (),
                ValidatedProducerStep::Done => panic!("expected the Property Form"),
            }
        }
        // Measure this loan once. The same loan fits exactly at the end of the
        // document allowance, even though the per-loan ceiling is much larger.
        let before = forms.walk.owner.remaining;
        forms
            .with_current_form(|_, href| assert_eq!(href, "urn:example:a"))
            .unwrap();
        let used = before - forms.walk.owner.remaining;
        assert!((1..crate::semantic::RESOLUTION_WORK).contains(&used));
        forms.walk.owner.remaining = used;
        forms.with_current_form(|_, _| ()).unwrap();
        assert_eq!(forms.walk.owner.remaining, 0);
        let failed = forms
            .with_current_form(|_, _| panic!("exhausted loan"))
            .unwrap_err();
        assert!(
            matches!(failed, ValidatedSemanticError::Admission(Cause::Limit(l))
            if l.kind() == R::DocumentValidationWorkUnitsMax)
        );
        assert!(matches!(forms.step(), Err(Cause::Limit(_))));
    }

    #[test]
    fn rewinding_a_completed_walk_releases_the_href_and_preserves_source_work() {
        let thing = serde_json::from_value(serde_json::json!({
            "@context":"https://www.w3.org/2022/wot/td/v1.1", "title":"revisit",
            "base":"http://example.org/base/", "security":"n",
            "securityDefinitions":{"n":{"scheme":"nosec"}},
            "events":{"alarm":{"forms":[{"href":"one"},{"href":"urn:example:alarm"},
                {"href":"http://example.org/{channel}"},{"href":"two"}]}}
        }))
        .unwrap();
        let mut cursor = producer(&thing, 1 << 20);
        let remaining = cursor.owner.remaining;
        let live = cursor
            .owner
            .stack
            .ledger
            .as_ref()
            .expect("ledger-backed walk")
            .live_bytes();
        let href_bytes = cursor.scratch.capacity as u64;
        assert!(href_bytes > 0);
        cursor.rewind();
        assert_eq!(
            cursor
                .owner
                .stack
                .ledger
                .as_ref()
                .expect("ledger-backed walk")
                .live_bytes(),
            live - href_bytes
        );
        assert!(matches!(
            cursor.step(&mut WorkBudget::new(), false).unwrap(),
            ValidatedProducerStep::Pending
        ));
        assert_eq!(cursor.owner.remaining, remaining);
        let endpoints = [
            ("http://example.org/base/one", true),
            ("urn:example:alarm", true),
            ("http://example.org/{channel}", false),
            ("http://example.org/base/two", true),
        ];
        let mut seen = 0;
        loop {
            match cursor.step(&mut work(), false).unwrap() {
                ValidatedProducerStep::Done => break,
                ValidatedProducerStep::Ready(ValidatedProducerEvent::Form(form)) => {
                    assert_eq!(form.scope, ValidatedProducerScope::Event("alarm"));
                    assert_eq!(form.index as usize, seen);
                    assert_eq!(
                        (form.resolved_href, form.resolved_href_is_absolute),
                        endpoints[seen]
                    );
                    seen += 1;
                }
                _ => {}
            }
            cursor.acknowledge();
        }
        assert_eq!(seen, endpoints.len());
        assert!(cursor.owner.remaining < remaining);
        assert_eq!(
            cursor
                .owner
                .stack
                .ledger
                .as_ref()
                .expect("ledger-backed walk")
                .live_bytes(),
            live
        );
    }

    #[test]
    fn parent_scratch_tracks_frame_growth_and_uri_replacement_step_by_step() {
        let thing = serde_json::from_value(serde_json::json!({
            "@context":"https://www.w3.org/2022/wot/td/v1.1", "title":"walk",
            "base":"http://example.org/root/", "security":["n"],
            "securityDefinitions":{"n":{"scheme":"nosec"}},
            "actions":{"run":{"forms":[{"href":"one"},{"href":"two/longer/path"}]}}
        }))
        .unwrap();
        let config =
            ValidatedThingAdmissionConfig::try_from_limits(GatewayDefaultV1::LIMITS).unwrap();
        let ledger = AdmissionLedger::new(
            SlotIndex::new(1),
            Generation::INITIAL,
            0,
            1 << 20,
            0,
            0,
            0,
            0,
        );
        let mut basic = ValidatedThingCursor::from_thing(&thing, &config, ledger);
        let mut overlapping_frames = false;
        let mut producer = loop {
            let required = basic.next_step_temporary_bytes().unwrap();
            let before = basic
                .stack
                .ledger
                .as_ref()
                .expect("ledger-backed walk")
                .live_bytes();
            let progress = basic.step(&mut work(), false);
            let owner = match &progress {
                ValidatedThingProgress::Pending(next) => next,
                ValidatedThingProgress::Complete(validated) => &validated.owner,
                ValidatedThingProgress::Failed(e) => panic!("{e:?}"),
            };
            let after = owner
                .stack
                .ledger
                .as_ref()
                .expect("ledger-backed walk")
                .live_bytes();
            assert_eq!(
                required,
                inline_bytes().max(producer_inline_bytes()) + before.max(after)
            );
            overlapping_frames |= owner.stack.frames.capacity > 0 && owner.stack.transfer.is_some();
            match progress {
                ValidatedThingProgress::Pending(next) => basic = next,
                ValidatedThingProgress::Complete(validated) => break validated.into_producer(),
                _ => unreachable!(),
            }
        };
        assert!(overlapping_frames);
        let mut replaced_uri = false;
        loop {
            let required = producer.next_step_temporary_bytes().unwrap();
            let before = producer
                .owner
                .stack
                .ledger
                .as_ref()
                .expect("ledger-backed walk")
                .live_bytes();
            let old_uri = producer.scratch.capacity;
            let done = matches!(
                producer.step(&mut work(), false).unwrap(),
                ValidatedProducerStep::Done
            );
            let after = producer
                .owner
                .stack
                .ledger
                .as_ref()
                .expect("ledger-backed walk")
                .live_bytes();
            assert_eq!(required, producer_inline_bytes() + before.max(after));
            replaced_uri |= old_uri > 0 && producer.scratch.capacity > old_uri;
            if done {
                break;
            }
            producer.acknowledge();
        }
        assert!(replaced_uri);
    }

    #[test]
    fn indexed_scratch_accounts_for_splits_and_upstream_live_bytes_at_each_ceiling() {
        let thing = serde_json::from_value(serde_json::json!({
            "@context":"https://www.w3.org/2022/wot/td/v1.1", "title":"scratch",
            "security":["n"], "securityDefinitions":{"n":{"scheme":"nosec"}},
            "actions":{"run":{"forms":[{"href":"test://peer/run","op":"invokeaction"}]}}
        }))
        .unwrap();
        let ceiling = 64 * 1024;
        for kind in FORM_SCRATCH_LIMITS {
            let limits = GatewayDefaultV1::LIMITS
                .clone()
                .with_limit(kind, Some(ceiling));
            let available = |upstream| {
                let mut ledger = AdmissionLedger::new(
                    SlotIndex::new(1),
                    Generation::INITIAL,
                    upstream,
                    1 << 20,
                    0,
                    0,
                    0,
                    0,
                );
                ledger
                    .try_reserve_source(R::RetainedSourceBytesPerOwnerMax, upstream)
                    .unwrap()
                    .commit();
                let mut cursor = producer_with_ledger(&thing, &limits, ledger);
                let loan = |cursor: &mut ValidatedProducerCursor<'_>| {
                    cursor
                        .with_indexed_form_semantics(
                            ValidatedProducerScope::Action("run"),
                            0,
                            &mut work(),
                            |_, scratch, _| scratch,
                        )
                        .unwrap()
                        .unwrap()
                };
                let before = loan(&mut cursor);
                assert_eq!(before.limiting_resource, kind);
                assert!(before.available_bytes < ceiling);
                cursor.split_temporary_allowance(4096).unwrap();
                let after = loan(&mut cursor);
                assert_eq!(after.limiting_resource, kind);
                assert_eq!(before.available_bytes - after.available_bytes, 4096);
                before.available_bytes
            };
            let global_live = matches!(
                kind,
                R::AdmissionPeakLiveBytesGlobalMax | R::EngineLiveBytesGlobalMax
            );
            assert_eq!(
                available(0) - available(2048),
                if global_live { 2048 } else { 0 }
            );
        }
    }

    #[test]
    fn arena_and_uri_release_keep_original_ledger_on_return_refusal_and_unwind() {
        let thing: Thing = serde_json::from_str(r#"{"@context":"https://www.w3.org/2022/wot/td/v1.1","title":"paid",
          "base":"http://127.0.0.1:38080/base/","security":["none"],"securityDefinitions":{"none":{"scheme":"nosec"}},
          "properties":{"":{"type":"number","readOnly":true,"forms":[{"href":"../value"}]}}}"#).unwrap();
        let mut c = producer(&thing, 8 << 20);
        let baseline = c
            .owner
            .stack
            .ledger
            .as_ref()
            .expect("ledger-backed walk")
            .live_bytes();
        assert!(baseline > 0);
        let remaining = c.owner.remaining;
        assert!(
            c.with_property_semantics::<()>("", 0, &mut WorkBudget::new(), |_, _, _| panic!())
                .unwrap()
                .is_none()
        );
        assert_eq!(c.owner.remaining, remaining);
        let result = c
            .with_property_semantics("", 0, &mut work(), |doc, target, _| {
                assert_eq!(doc.property().name, "");
                assert_eq!(target, "http://127.0.0.1:38080/value");
                false
            })
            .unwrap();
        assert_eq!(result, Some(false));
        assert_eq!(
            c.owner
                .stack
                .ledger
                .as_ref()
                .expect("ledger-backed walk")
                .live_bytes(),
            baseline
        );
        assert!(c.owner.remaining < remaining);
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            c.with_property_semantics::<()>("", 0, &mut work(), |_, _, _| panic!("lowering failed"))
        }));
        assert!(panic.is_err());
        assert_eq!(
            c.owner
                .stack
                .ledger
                .as_ref()
                .expect("ledger-backed walk")
                .live_bytes(),
            baseline
        );
        let uri_bytes = c.scratch.capacity as u64;
        c.scratch.release(&mut c.owner.stack.ledger);
        assert_eq!(
            c.owner
                .stack
                .ledger
                .as_ref()
                .expect("ledger-backed walk")
                .live_bytes(),
            baseline - uri_bytes
        );
        assert!(c.step(&mut work(), true).is_err());
        assert!(matches!(
            c.with_property_semantics::<()>("", 0, &mut work(), |_, _, _| panic!()),
            Err(ValidatedSemanticError::Admission(Cause::Cancelled {
                phase: Phase::Semantics
            }))
        ));

        // The source was admitted under this exact small original account;
        // the larger semantic arena must not borrow an unrelated fresh ledger.
        let mut c = producer(
            &thing,
            baseline + crate::semantic::ResolvedSemanticDocument::capacity_bytes() - 1,
        );
        assert!(
            c.with_property_semantics::<()>("", 0, &mut work(), |_, _, _| panic!("quota bypass"))
                .is_err()
        );
        assert_eq!(
            c.owner
                .stack
                .ledger
                .as_ref()
                .expect("ledger-backed walk")
                .live_bytes(),
            baseline
        );
    }

    #[test]
    fn every_suspended_uri_and_scope_action_is_inert_at_zero_credit() {
        let thing: Thing = serde_json::from_str(r#"{"@context":"https://www.w3.org/2022/wot/td/v1.1","title":"paid",
          "base":"http://127.0.0.1:38080/a/b/","security":["none"],"securityDefinitions":{"none":{"scheme":"nosec"}},
          "properties":{"x":{"type":"number","forms":[{"href":"../../value?q=1"}]}}}"#).unwrap();
        let config =
            ValidatedThingAdmissionConfig::try_from_limits(&GatewayDefaultV1::LIMITS).unwrap();
        let ledger = AdmissionLedger::new(
            SlotIndex::new(1),
            Generation::INITIAL,
            0,
            8 << 20,
            0,
            0,
            0,
            0,
        );
        let mut c = ValidatedThingCursor::from_thing(&thing, &config, ledger);
        let mut c = loop {
            match c.step(&mut work(), false) {
                ValidatedThingProgress::Pending(next) => c = next,
                ValidatedThingProgress::Complete(proof) => break proof.into_producer(),
                ValidatedThingProgress::Failed(e) => panic!("{e:?}"),
            }
        };
        for _ in 0..10_000 {
            let before = (
                c.stage,
                c.owner.remaining,
                c.owner
                    .stack
                    .ledger
                    .as_ref()
                    .expect("ledger-backed walk")
                    .live_bytes(),
            );
            assert!(matches!(
                c.step(&mut WorkBudget::new(), false).unwrap(),
                ValidatedProducerStep::Pending
            ));
            assert!(
                before
                    == (
                        c.stage,
                        c.owner.remaining,
                        c.owner
                            .stack
                            .ledger
                            .as_ref()
                            .expect("ledger-backed walk")
                            .live_bytes()
                    )
            );
            match c.step(&mut work(), false).unwrap() {
                ValidatedProducerStep::Done => return,
                ValidatedProducerStep::Ready(_) => c.acknowledge(),
                _ => {}
            }
        }
        panic!("Producer did not progress");
    }
}
