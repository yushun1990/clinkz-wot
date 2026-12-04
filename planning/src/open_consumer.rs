//! Independent Consumer preparation. Common TD admission is shared; native
//! compilation is portable, owned and incremental. Only completed source-free
//! definitions cross into execution. Finite and notification lifecycles remain
//! separate. Continuing Action and notification preparation have separate entry points.
mod action;
mod admission;
use admission::{AdmissionBytes, ConsumerAdmission};
mod finite;
mod notification;
pub use crate::producer_composition::FormSite;
use crate::*;
pub use action::*;
use alloc::{sync::Arc, vec::Vec};
use clinkz_wot_core::{consumer::*, host_accounts::*, *};
use clinkz_wot_foundation::{
    AdmissionLedger, Generation, ResourceKind as K, ResourceLimits, SlotIndex, WorkClass as W,
};
use clinkz_wot_td::{
    semantic::{SecurityDetails, UriVariableScope},
    thing::Thing,
    *,
};
pub use clinkz_wot_core::consumer::PreparedConsumerInterface;
pub use finite::*;
pub use notification::*;

const MAX_REGISTRATIONS: usize = 32;

/// Complete bounds of a pure typed native compilation, including rollback.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConsumerPreparationBounds {
    pub work: u64,
    pub temporary_bytes: u64,
    pub retained_bytes: u64,
}

type CapabilityCheck = dyn Fn(&ConsumerExecutionContent, &str) -> bool + Send + Sync;

/// Identifies the wire protocol convention implemented by a preparation target.
///
/// Deployment soft preference may order two competing targets **only** when
/// both explicitly declare the exact same `WireConvention`. When either target
/// omits a convention (fail-closed default) or declares a different convention,
/// the providers disagree on peer wire meaning and remain ambiguous unless a
/// Form fact or strict binding pin resolves the choice.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct WireConvention(&'static str);
impl WireConvention {
    pub const fn new(id: &'static str) -> Self {
        Self(id)
    }
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// An immutable target profile for finite preparation. The native compiler
/// qualifies the exact Form and operation for its target configuration. The
/// capability check covers the complete schema, media and security roles of
/// the candidate. It is bounded by the compiler's inspection contract and
/// remains stable throughout preparation. It queries no live services,
/// authorization, credentials or execution availability.
pub struct ConsumerPreparationTarget {
    binding: BindingId,
    convention: Option<WireConvention>,
    compiler: HostBindingCompilerRegistration,
    supports: alloc::boxed::Box<CapabilityCheck>,
}
impl ConsumerPreparationTarget {
    pub fn new(
        binding: BindingId,
        compiler: HostBindingCompilerRegistration,
        supports: impl Fn(&ConsumerExecutionContent, &str) -> bool + Send + Sync + 'static,
    ) -> Self {
        Self {
            binding,
            convention: None,
            compiler,
            supports: alloc::boxed::Box::new(supports),
        }
    }
    /// Returns the Binding identifier of this preparation target.
    pub fn binding(&self) -> BindingId {
        self.binding
    }
    /// Returns the declared wire convention, if any.
    pub fn convention(&self) -> Option<WireConvention> {
        self.convention
    }
    /// Declare the wire protocol convention implemented by this target so
    /// deployment soft preference can order competing implementations that
    /// agree on peer wire meaning.
    pub fn with_convention(mut self, convention: WireConvention) -> Self {
        self.convention = Some(convention);
        self
    }
    /// Replace the statically supplied data/security support for this target.
    pub fn with_capabilities(
        mut self,
        supports: impl Fn(&ConsumerExecutionContent, &str) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.supports = alloc::boxed::Box::new(supports);
        self
    }
}

/// Caller-owned set of preparation targets. Each preparation or inspection
/// supplies its own backing and work allowance.
pub struct ConsumerRegistry {
    targets: Vec<ConsumerPreparationTarget>,
}
impl ConsumerRegistry {
    pub fn try_new(
        targets: Vec<ConsumerPreparationTarget>,
    ) -> Result<Self, BindingInputRejection<Vec<ConsumerPreparationTarget>>> {
        if targets.is_empty()
            || targets.len() > MAX_REGISTRATIONS
            || targets.iter().enumerate().any(|(i, target)| {
                target.compiler.consumer_metadata().is_none()
                    || targets[..i].iter().any(|old| old.binding == target.binding)
            })
        {
            return Err(BindingInputRejection::new(
                targets,
                BindingOperationalError::new(invalid()),
            ));
        }
        Ok(Self { targets })
    }
}

/// Optional strict pins within the admitted Form and provider search.
#[derive(Clone, Copy, Debug, Default)]
pub struct ConsumerSelector {
    pub binding: Option<BindingId>,
    pub form: Option<u32>,
}

/// Deployment selection policy for complete-interface preparation and
/// inspection.
///
/// - `selector`: optional strict Binding or Form pins.
/// - `prefer`: ordered soft Binding preference (earliest wins), applicable only
///   between competing providers declaring the same [`WireConvention`].
/// - `document_uri`: optional external applicable document URI used to resolve
///   relative Form `href` values when the TD omits `base`.
#[derive(Clone, Copy, Debug, Default)]
pub struct ConsumerSelectionPolicy<'a> {
    pub selector: ConsumerSelector,
    pub prefer: &'a [BindingId],
    pub document_uri: Option<&'a clinkz_wot_td::data_type::BaseUri>,
}

/// One pure job. No source loan or compiler survives `finish`; zero/short work
/// invokes no callback, the lifetime step allowance never renews, and rollback
/// and variable artifact destruction are prepaid before start.
pub struct ConsumerCompilation<'a> {
    compiler: &'a HostBindingCompilerRegistration,
    input: BindingCompilerInput<'a>,
    metadata: ConsumerCompilerMetadata,
    bounds: BindingCompilerBounds,
    cursor: Option<HostBindingCompilerCursor>,
    output: Option<BindingArtifact<HostBindingArtifact>>,
    error: Option<CoreError>,
    started: bool,
    remaining: u64,
    native_remaining: u64,
    funding: Vec<HostCapacityReservation>,
    _temporary: Vec<HostCapacityReservation>,
}
// Keep the physical artifact and its original leases in one drop-ordered owner
// until every fallible accounting step has completed. Destructuring into locals
// earlier would refund the later-bound leases before dropping the artifact.
struct CompletedCompilation {
    artifact: BindingArtifact<HostBindingArtifact>,
    funding: Vec<HostCapacityReservation>,
}
impl<'a> ConsumerCompilation<'a> {
    fn new(
        compiler: &'a HostBindingCompilerRegistration,
        input: BindingCompilerInput<'a>,
        bounds: BindingCompilerBounds,
        metadata: ConsumerCompilerMetadata,
        bank: Arc<HostResourceAccounts>,
        limits: &ResourceLimits,
        budget: &mut WorkBudget,
    ) -> CoreResult<Self> {
        let c = metadata.contract;
        // One nonrenewable transaction allowance is shared by all candidates.
        // Per-step caller credit schedules this prepaid job; it cannot renew it.
        let total_work = c
            .step_work
            .checked_add(1)
            .and_then(|n| n.checked_mul(c.max_steps))
            .and_then(|n| n.checked_add(c.start_work + 2))
            .ok_or_else(invalid)?;
        if !pay(budget, W::BindingPolls, total_work) {
            return Err(busy());
        }
        if W::ALL
            .into_iter()
            .any(|w| w != W::BindingPolls && bounds.work().remaining(w) != 0)
        {
            return Err(unsupported());
        }
        if bounds.work().remaining(W::BindingPolls)
            > c.step_work.checked_mul(c.max_steps).ok_or_else(invalid)?
        {
            return Err(invalid());
        }
        let retained = bounds
            .artifact()
            .retained_bytes()
            .checked_add(metadata.program_storage_overhead as u64)
            .ok_or_else(invalid)?
            .max(metadata.program_slot.size() as u64);
        let temporary = bounds
            .cursor_bytes()
            .checked_add(bounds.temporary_bytes())
            .and_then(|bytes| bytes.checked_add(metadata.cursor_slot.size() as u64))
            .ok_or_else(invalid)?;
        check_limit(
            limits,
            K::LargestContiguousAllocationBytesMax,
            retained.max(temporary),
        )?;
        check_limit(
            limits,
            K::BindingArtifactBytesPerItemMax,
            bounds.artifact().retained_bytes(),
        )?;
        check_limit(limits, K::AdmissionTemporaryBytesPerOperationMax, temporary)?;
        // Host slot allocation/release and result-envelope transport are included.
        if !pay(
            budget,
            W::CleanupItems,
            c.abort_work + c.artifact_drop_work + 5,
        ) {
            return Err(busy());
        }
        let funding = reserve(
            &bank,
            &[
                (K::EngineLiveBytesGlobalMax, retained),
                (
                    K::BindingArtifactsGlobalMax,
                    bounds.artifact().retained_items() as u64,
                ),
                (K::BindingArtifactBytesGlobalMax, retained),
                (K::CleanupBytesMax, retained),
                (K::CleanupItemsMax, 1),
            ],
        )?;
        let temporary = reserve(
            &bank,
            &[
                (K::EngineLiveBytesGlobalMax, temporary),
                (K::AdmissionTemporaryBytesGlobalMax, temporary),
            ],
        )?;
        let native_remaining = bounds.work().remaining(W::BindingPolls);
        Ok(Self {
            compiler,
            input,
            metadata,
            bounds,
            cursor: None,
            output: None,
            error: None,
            started: false,
            remaining: c.max_steps,
            native_remaining,
            funding,
            _temporary: temporary,
        })
    }
    pub fn is_finished(&self) -> bool {
        self.output.is_some() || self.error.is_some()
    }
    pub fn step(&mut self, budget: &mut WorkBudget, cancel: bool) {
        if self.is_finished() {
            return;
        }
        if cancel {
            self.error = Some(CoreError::Cancelled(context()));
            return;
        }
        let c = self.metadata.contract;
        if !self.started {
            if !pay(budget, W::BindingPolls, c.start_work + 2) {
                return;
            }
            match self.compiler.start(&self.input) {
                Ok(cursor) => {
                    self.cursor = Some(cursor);
                    self.started = true;
                }
                Err(error) => self.error = Some(error),
            }
            return;
        }
        if self.remaining == 0 || self.native_remaining == 0 {
            self.error = Some(invalid());
            return;
        }
        if !pay(budget, W::BindingPolls, c.step_work + 1) {
            return;
        }
        self.remaining -= 1;
        // The callback cannot spend from sibling or future work allowances.
        let allowance = c.step_work.min(self.native_remaining);
        let mut native = WorkBudget::new().with_remaining(W::BindingPolls, allowance);
        match self
            .compiler
            .step(&self.input, self.cursor.take().unwrap(), &mut native)
        {
            BindingCompilerStep::Pending(cursor) => self.cursor = Some(cursor),
            BindingCompilerStep::Failed(failure) => {
                let (error, cursor) = failure.into_parts();
                self.cursor = Some(cursor);
                self.error = Some(error);
            }
            BindingCompilerStep::Complete(output) => {
                let artifact = output.into_artifact();
                if artifact.compatibility() == self.metadata.configuration.native_compatibility()
                    && artifact.route_reservation().is_none()
                    && artifact.footprint().fits_within(self.bounds.artifact())
                {
                    self.output = Some(artifact);
                } else {
                    self.error = Some(invalid());
                }
            }
        }
        let unused = native.remaining(W::BindingPolls);
        if unused > allowance {
            self.error = Some(invalid());
        }
        self.native_remaining = self
            .native_remaining
            .saturating_sub(allowance.saturating_sub(unused));
    }
    fn finish(mut self) -> CoreResult<CompletedCompilation> {
        if let Some(error) = self.error.take() {
            return Err(error);
        }
        let output = self.output.take().ok_or_else(busy)?;
        Ok(CompletedCompilation {
            artifact: output,
            funding: ::core::mem::take(&mut self.funding),
        })
    }
}
impl Drop for ConsumerCompilation<'_> {
    fn drop(&mut self) {
        if let Some(cursor) = self.cursor.take() {
            assert!(
                self.compiler.abort(cursor).is_ok(),
                "original compiler cursor"
            );
        }
        // Owned output/cursor destruction precedes every original reservation.
        drop(self.output.take());
    }
}
#[allow(clippy::too_many_arguments)]
fn common_content(
    security: clinkz_wot_core::security::SecurityRequirement,
    doc: &clinkz_wot_td::semantic::ResolvedSemanticDocument<'_>,
    target: &str,
    site: &FormSite,
    index: u32,
    operation: Operation,
    limits: &ResourceLimits,
    retained_cleanup_work: u64,
    bank: &Arc<HostResourceAccounts>,
    reuse: Option<&Arc<PreparedConsumerContent>>,
    constructions: &mut usize,
    budget: &mut WorkBudget,
) -> CoreResult<Arc<PreparedConsumerContent>> {
    qualify_common_form(doc, site, index)?;
    let variable_preparation = crate::uri_variables::preparation(doc, target)?;
    if !pay(budget, W::PlanningItems, variable_preparation.work)
        || !pay(budget, W::CleanupItems, variable_preparation.cleanup)
    {
        return Err(busy());
    }
    let _variable_temporary = reserve(
        bank,
        &[
            (
                K::EngineLiveBytesGlobalMax,
                variable_preparation.backing_bytes as u64,
            ),
            (
                K::AdmissionTemporaryBytesGlobalMax,
                variable_preparation.backing_bytes as u64,
            ),
        ],
    )?;
    if !security.is_conjunction() {
        return Err(unsupported());
    }
    if reuse.is_some_and(|c| c.security() != &security) {
        return Err(unsupported());
    }
    let (response_work, response_cleanup) =
        crate::responses::preparation(doc, site.owner(), index)?;
    if let Some(content) = reuse {
        if !crate::uri_variables::matches(doc, target, content.uri_variables())? {
            return Err(unsupported());
        }
        // Retained comparisons and final-reference destruction stay bounded.
        check_limit(
            limits,
            K::CleanupWorkItemsPerStepMax,
            retained_cleanup_work
                .checked_add(content.drop_work())
                .ok_or_else(invalid)?,
        )?;
        if !pay(
            budget,
            W::PlanningItems,
            content.schemas().retained_bytes() as u64
                * clinkz_wot_core::data_schema::PreparedSchema::MAX_PROPERTIES as u64
                * 2
                + content.drop_work()
                + response_work * 2
                + 64,
        ) {
            return Err(busy());
        }
        let agrees = match content.schemas() {
            ConsumerFiniteSchemas::ReadAllProperties(schema) => {
                crate::type_schema::matches_property_schema(doc, schema, false)?
            }
            ConsumerFiniteSchemas::Value(expected) => match (site, operation) {
                (FormSite::Property(_), Operation::ReadProperty)
                    if !doc.property().schema.facts().write_only && expected.input.is_none() =>
                {
                    expected.output.as_ref().is_some_and(|s| {
                        crate::type_schema::matches_schema(doc.property().schema, s)
                            .unwrap_or(false)
                    })
                }
                (FormSite::Property(_), Operation::WriteProperty)
                    if !doc.property().schema.facts().read_only && expected.output.is_none() =>
                {
                    expected.input.as_ref().is_some_and(|s| {
                        crate::type_schema::matches_schema(doc.property().schema, s)
                            .unwrap_or(false)
                    })
                }
                _ => return Err(unsupported()),
            },
            _ => return Err(unsupported()),
        };
        if !agrees
            || content.responses().is_none_or(|r| {
                !crate::responses::matches(doc, site.owner(), index, r).unwrap_or(false)
            })
        {
            return Err(unsupported());
        }
        return Ok(content.clone());
    }
    // Prepay all recursive constraint construction/rollback before allocation.
    let mut preparation = crate::type_schema::SchemaPreparation::default();
    match site {
        FormSite::Property(_) => preparation.include(doc.property().schema)?,
        FormSite::Action(_) => {
            for role in ["input", "output"] {
                if let Some(schema) = doc.affordance_schema(site.owner(), role) {
                    preparation.include(schema)?;
                }
            }
        }
        FormSite::Thing => {
            if let Some(properties) = doc.collection_properties() {
                for property in properties {
                    let f = property.schema.facts();
                    let writing = matches!(
                        operation,
                        Operation::WriteAllProperties | Operation::WriteMultipleProperties
                    );
                    if if writing { !f.read_only } else { !f.write_only } {
                        preparation.include(property.schema)?;
                    }
                }
                if preparation.nodes > clinkz_wot_core::data_schema::PreparedSchema::MAX_NODES {
                    return Err(unsupported());
                }
            }
        }
        _ => {}
    }
    preparation.work += response_work;
    preparation.cleanup += response_cleanup;
    check_limit(
        limits,
        K::CleanupWorkItemsPerStepMax,
        retained_cleanup_work
            + preparation.cleanup * 2
            + security.drop_work()
            + variable_preparation.cleanup
            + 4,
    )?;
    if !pay(
        budget,
        W::CleanupItems,
        preparation.cleanup + security.drop_work(),
    ) || !pay(budget, W::PlanningItems, preparation.work)
    {
        return Err(busy());
    }
    let schemas = common_services(
        doc,
        site,
        index,
        operation,
        limits,
        retained_cleanup_work,
        budget,
    )?;
    let content = ConsumerExecutionContent::try_new_with_security(
        site_target(site).ok_or_else(unsupported)?,
        operation,
        schemas,
        security,
    )?;
    let content = content.with_responses(crate::responses::prepare(doc, site.owner(), index)?);
    let content = content.with_uri_variables(crate::uri_variables::prepare(doc, target)?);
    let prepared =
        PreparedConsumerContent::try_new(content, bank).map_err(|e| e.error().error().clone())?;
    *constructions += 1;
    Ok(prepared)
}

fn qualify_common_form(
    doc: &clinkz_wot_td::semantic::ResolvedSemanticDocument<'_>,
    site: &FormSite,
    index: u32,
) -> CoreResult<()> {
    let facts = doc.form(site.owner(), index).ok_or_else(unsupported)?;
    if facts.content_coding.is_some()
        || (!matches!(site, FormSite::Property(_))
            && doc.effective_uri_variables().next().is_some())
    {
        return Err(unsupported());
    }
    Ok(())
}
fn common_services(
    doc: &clinkz_wot_td::semantic::ResolvedSemanticDocument<'_>,
    site: &FormSite,
    _index: u32,
    operation: Operation,
    limits: &ResourceLimits,
    retained_cleanup_work: u64,
    budget: &mut WorkBudget,
) -> CoreResult<ConsumerFiniteSchemas> {
    match (site, operation) {
        (FormSite::Property(_), Operation::ReadProperty)
            if !doc.property().schema.facts().write_only =>
        {
            Ok(ConsumerFiniteSchemas::Value(ValueSchemas {
                input: None,
                output: Some(crate::type_schema::prepare_schema(doc.property().schema)?),
            }))
        }
        (FormSite::Property(_), Operation::WriteProperty)
            if !doc.property().schema.facts().read_only =>
        {
            Ok(ConsumerFiniteSchemas::Value(ValueSchemas {
                input: Some(crate::type_schema::prepare_schema(doc.property().schema)?),
                output: None,
            }))
        }
        (FormSite::Action(_), Operation::InvokeAction) => {
            // Absence makes no synchronous claim. Continuing invocations need
            // their own retained association and controls, not a finite facade.
            if doc.action().is_none_or(|a| a.synchronous != Some(true)) {
                return Err(unsupported());
            }
            Ok(ConsumerFiniteSchemas::Value(ValueSchemas {
                input: doc
                    .affordance_schema(site.owner(), "input")
                    .map(crate::type_schema::prepare_schema)
                    .transpose()?,
                output: doc
                    .affordance_schema(site.owner(), "output")
                    .map(crate::type_schema::prepare_schema)
                    .transpose()?,
            }))
        }
        (FormSite::Thing, Operation::QueryAllActions) => {
            let cleanup = crate::type_schema::action_member_count(doc)? as u64 + 1;
            check_limit(
                limits,
                K::CleanupWorkItemsPerStepMax,
                retained_cleanup_work
                    .checked_add(cleanup)
                    .ok_or_else(invalid)?,
            )?;
            if !pay(budget, W::CleanupItems, cleanup) {
                return Err(busy());
            }
            Ok(ConsumerFiniteSchemas::QueryAllActions(
                crate::type_schema::prepare_action_collection_schema(doc)?,
            ))
        }
        (
            FormSite::Thing,
            Operation::ReadAllProperties
            | Operation::ReadMultipleProperties
            | Operation::WriteAllProperties
            | Operation::WriteMultipleProperties,
        ) => {
            let writing = matches!(
                operation,
                Operation::WriteAllProperties | Operation::WriteMultipleProperties
            );
            let cleanup = if writing {
                crate::type_schema::writable_member_count(doc)?
            } else {
                crate::type_schema::readable_member_count(doc)?
            } as u64
                + 1;
            check_limit(
                limits,
                K::CleanupWorkItemsPerStepMax,
                retained_cleanup_work
                    .checked_add(cleanup)
                    .ok_or_else(invalid)?,
            )?;
            if !pay(budget, W::CleanupItems, cleanup) {
                return Err(busy());
            }
            let schema = if writing {
                crate::type_schema::prepare_writable_property_schema(doc)?
            } else {
                crate::type_schema::prepare_readable_property_schema(doc)?
            };
            Ok(if operation == Operation::WriteMultipleProperties {
                ConsumerFiniteSchemas::WriteMultipleProperties(schema)
            } else if writing {
                ConsumerFiniteSchemas::WriteAllProperties(schema)
            } else if operation == Operation::ReadAllProperties {
                ConsumerFiniteSchemas::ReadAllProperties(schema)
            } else {
                ConsumerFiniteSchemas::ReadMultipleProperties(schema)
            })
        }
        _ => Err(unsupported()),
    }
}
fn qualify_contract(m: ConsumerCompilerMetadata, limits: &ResourceLimits) -> CoreResult<()> {
    let c = m.contract;
    if c.max_steps == 0
        || c.step_work == 0
        || c.inspection_work == 0
        || c.start_work == 0
        || c.abort_work == 0
        || c.artifact_drop_work == 0
    {
        return Err(invalid());
    }
    check_limit(
        limits,
        K::AdmissionTemporaryBytesPerOperationMax,
        c.inspection_temporary_bytes,
    )?;
    for amount in [c.inspection_work, c.start_work, c.step_work] {
        check_limit(
            limits,
            K::PlanCompileWorkUnitsPerStepMax,
            amount.checked_add(2).ok_or_else(invalid)?,
        )?;
    }
    check_limit(
        limits,
        K::CleanupWorkItemsPerStepMax,
        c.abort_work
            .checked_add(c.artifact_drop_work)
            .and_then(|n| n.checked_add(5))
            .ok_or_else(invalid)?,
    )
}
fn check_limit(limits: &ResourceLimits, kind: K, amount: u64) -> CoreResult<()> {
    let limit = limits.get(kind).unwrap_or(0);
    if amount > limit {
        return Err(CoreError::LimitExceeded {
            resource: kind,
            limit,
            requested: Some(amount),
            observed: None,
            context: context(),
        });
    }
    Ok(())
}
fn site_name(site: &FormSite) -> &str {
    match site {
        FormSite::Thing => "",
        FormSite::Property(n) | FormSite::Action(n) | FormSite::Event(n) => n,
    }
}
fn site_target(site: &FormSite) -> Option<AffordanceTarget> {
    match site {
        FormSite::Thing => Some(AffordanceTarget::Thing),
        FormSite::Property(n) => Some(AffordanceTarget::Property(Arc::from(n.as_str()))),
        FormSite::Action(n) => Some(AffordanceTarget::Action(Arc::from(n.as_str()))),
        _ => None,
    }
}
fn debit(budget: &mut WorkBudget, class: W, count: u64) -> CoreResult<()> {
    budget.consume(class, count).map_err(|_| busy())
}

/// The result (including its provisional owners) stays live through the decision.
/// Rejected earlier Forms and competing providers belong to this same revision.
fn at_configuration<T>(
    revision: &dyn Fn() -> Option<u64>,
    budget: &mut WorkBudget,
    search: impl FnOnce(&mut WorkBudget) -> CoreResult<T>,
) -> CoreResult<T> {
    let observe = |budget: &mut WorkBudget| {
        debit(budget, W::ProviderProbes, 1)?;
        revision().ok_or_else(|| CoreError::StaleHandle(context()))
    };
    let before = observe(budget)?;
    let result = search(budget);
    if observe(budget)? != before {
        return Err(CoreError::StaleHandle(context()));
    }
    result
}
fn credits(b: &WorkBudget) -> [u64; W::ALL.len()] {
    W::ALL.map(|w| b.remaining(w))
}
pub(crate) fn unsupported() -> CoreError {
    CoreError::UnsupportedOperation(context())
}
