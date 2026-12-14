//! Retained application-static Property Read lifecycle. Host serving uses the
//! source-free installation owner in producer_installation.

use alloc::{boxed::Box, sync::Arc, vec::Vec};
use core::task::{Context, Poll};

use clinkz_wot_core::binding::BindingRouteKey;
use clinkz_wot_core::{
    AffordanceTarget, BindingArtifactEnvelope, BindingArtifactRef, BindingArtifactRole,
    BindingCallSettlement, BindingCancellationDisposition, BindingDeliveryOutcome,
    BindingIngressPolicy, BindingLifetimeFootprint, BindingOperationalError,
    BindingRegistrationIdentity, BindingResourceDeclarations, BindingStateLayout,
    BindingStatusPolicy, CleanupOperation, CleanupPhaseContext, CleanupRecord, CleanupReservation,
    CleanupSlotId, CoreError, CoreResult, Deadline, ErrorContext, ErrorPhase, HandlerContext,
    HandlerFootprint, LogicalInteractionPlan, PendingWork, PendingWorkClass, PlanId,
    PlanSetGeneration, PollServerBinding, PrepareInput, ReadPropertyHandler, RetryClass,
    RouteAcceptEvent, RouteAcceptLease, RouteActivationOutcome, RouteCleanupOutcome,
    RouteCommitOutcome, RouteInboundRequest, RouteInboundResponse, RoutePrepareOutcome,
    RouteReadinessOutcome, RouteReadinessSlot, RouteResponseOpportunity, RouteTerminal,
    ServerResponseSlot, ServerRouteSlot, ServingActivationAuthority, StartStatus,
    StaticHandlerRegistration, StepStatus, ThingId, ThingSlotId, interaction_output_backing,
};
use clinkz_wot_foundation::{
    ResourceAccount, ResourceKind, ResourceLimits, SlotIndex, WorkBudget, WorkClass,
};
use clinkz_wot_planning::{BindingCompilerExtension, StaticBindingPreparation};
use clinkz_wot_planning::{
    PlanBuildOutput, PlanBuildStep, PlanCompiler, PropertyReadBuildCursor, PropertyReadPlanCompiler,
};
use clinkz_wot_td::{data_type::Operation, thing::Thing};

/// Read-only exposure lifecycle view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExposeState {
    Draft,
    Preparing,
    ReadyPendingActivation,
    Activating,
    Committing,
    Serving,
    Cancelling,
    Draining,
    CleanupPending,
    Cancelled,
    Destroyed,
    Failed,
}

/// Read-only lifecycle view for one immutable compiled plan set.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompiledPlanSetState {
    Building,
    Frozen,
    Published,
    Draining,
    Failed,
    Reclaimed,
}

/// Application-static manually progressed Servient boundary.
pub trait StaticServient {
    /// Fences acceptance, handler entry and response disclosure before later
    /// caller-budgeted cleanup of the original route and reply.
    fn begin_destroy(&mut self) -> CoreResult<()>;

    /// Drives one bounded transition of the static lifecycle cell.
    fn step(&mut self, cx: &mut Context<'_>, budget: &mut WorkBudget) -> StepStatus<()>;
}

/// Typestate builder for one application-static Property Read Servient.
pub struct StaticServientBuilder<B = (), H = ()> {
    td: Thing,
    thing_slot: ThingSlotId,
    limits: ResourceLimits,
    deadline: Deadline,
    binding: B,
    handler: H,
    handler_name: Option<Box<str>>,
}

impl<'h, H> StaticServientBuilder<(), Option<StaticHandlerRegistration<'h, H>>>
where
    H: ReadPropertyHandler + 'h,
{
    pub fn new(
        td: Thing,
        thing_slot: ThingSlotId,
        limits: ResourceLimits,
        deadline: Deadline,
    ) -> Self {
        Self {
            td,
            thing_slot,
            limits,
            deadline,
            binding: (),
            handler: None,
            handler_name: None,
        }
    }
}

impl<H> StaticServientBuilder<(), H> {
    pub fn binding_registration<B>(
        self,
        binding: StaticBindingPreparation<B>,
    ) -> StaticServientBuilder<StaticBindingPreparation<B>, H>
    where
        B: PrepareServerBinding,
    {
        StaticServientBuilder {
            td: self.td,
            thing_slot: self.thing_slot,
            limits: self.limits,
            deadline: self.deadline,
            binding,
            handler: self.handler,
            handler_name: self.handler_name,
        }
    }
}

impl<'h, B, H> StaticServientBuilder<B, Option<StaticHandlerRegistration<'h, H>>>
where
    H: ReadPropertyHandler + 'h,
{
    pub fn read_property_handler(
        self,
        name: impl Into<Box<str>>,
        handler: StaticHandlerRegistration<'h, H>,
    ) -> StaticServientBuilder<B, StaticHandlerRegistration<'h, H>> {
        StaticServientBuilder {
            td: self.td,
            thing_slot: self.thing_slot,
            limits: self.limits,
            deadline: self.deadline,
            binding: self.binding,
            handler,
            handler_name: Some(name.into()),
        }
    }
}

impl<'h, B, H> StaticServientBuilder<StaticBindingPreparation<B>, StaticHandlerRegistration<'h, H>>
where
    B: PrepareServerBinding + 'h,
    H: ReadPropertyHandler + 'h,
{
    /// The single retained reply uses the larger of the admitted Binding
    /// response footprint and the handler's pending-call footprint. Outputs
    /// exceeding that allowance settle as a limit error on the original reply.
    pub fn build(self) -> CoreResult<impl StaticServient + 'h> {
        self.build_cell()
    }

    fn build_cell(self) -> CoreResult<StaticPropertyReadServient<'h, B, H>> {
        let storage = FirstEntryStorage::Static {
            route: self.binding.server().route_state_layout(),
            readiness: self.binding.server().readiness_state_layout(),
            response: self.binding.server().response_state_layout(),
        };
        let mut admission = AdmissionReservations::new(
            &self.limits,
            self.thing_slot,
            self.binding.resources(),
            self.binding.ingress(),
            self.binding.status(),
            storage,
            self.deadline,
        )?;
        if self.handler.slot_id().generation() != self.thing_slot.generation() {
            return Err(validation_error(self.thing_slot));
        }
        admission.reserve_handler(&self.limits, self.thing_slot, self.handler.footprint())?;
        Ok(StaticPropertyReadServient::new(
            self.td,
            self.thing_slot,
            self.limits,
            self.binding,
            self.handler,
            self.handler_name
                .expect("typestate guarantees a Property Read target"),
            admission,
        ))
    }
}

struct PlanSetLease {
    generation: PlanSetGeneration,
}

struct CompiledPlanSetRecord<A> {
    state: CompiledPlanSetState,
    output: Option<PlanBuildOutput<A>>,
    lease: Option<PlanSetLease>,
}

impl<A> CompiledPlanSetRecord<A> {
    fn building() -> Self {
        Self {
            state: CompiledPlanSetState::Building,
            output: None,
            lease: None,
        }
    }

    fn freeze(&mut self, output: PlanBuildOutput<A>, generation: PlanSetGeneration) {
        self.output = Some(output);
        self.lease = Some(PlanSetLease { generation });
        self.state = CompiledPlanSetState::Frozen;
    }

    fn resolve_prepare_artifact<'a>(
        &'a self,
        input: &PrepareInput,
        registration: BindingRegistrationIdentity,
        thing_slot: ThingSlotId,
        admitted_footprint: BindingLifetimeFootprint,
    ) -> CoreResult<&'a BindingArtifactEnvelope<A>> {
        if self.state != CompiledPlanSetState::Frozen
            || input.admitted_footprint() != admitted_footprint
        {
            return Err(validation_error(thing_slot));
        }
        let output = self
            .output
            .as_ref()
            .ok_or_else(|| validation_error(thing_slot))?;
        let lease = self
            .lease
            .as_ref()
            .ok_or_else(|| validation_error(thing_slot))?;
        let [plan] = output.logical_plans() else {
            return Err(validation_error(thing_slot));
        };
        let reference = input.artifact();
        let slot = usize::try_from(reference.artifact_slot().get())
            .map_err(|_| validation_error(thing_slot))?;
        let envelope = output
            .artifacts()
            .get(slot)
            .ok_or_else(|| validation_error(thing_slot))?;
        let stored_reference = output
            .artifact_refs()
            .get(slot)
            .ok_or_else(|| validation_error(thing_slot))?;
        let identity = envelope.identity();
        let route = *input.route();
        if output.artifacts().len() != output.artifact_refs().len()
            || stored_reference != &reference
            || reference.identity() != identity
            || identity.plan_set_generation() != lease.generation
            || identity.plan_id() != plan.plan_id()
            || identity.binding_id() != registration.binding_id()
            || identity.binding_generation() != registration.binding_generation()
            || identity.configuration() != registration.configuration()
            || identity.compatibility() != registration.artifact_compatibility()
            || identity.compatibility() != envelope.artifact().compatibility()
            || identity.role() != BindingArtifactRole::ProducerRoute
            || route.binding_id() != identity.binding_id()
            || route.binding_generation() != identity.binding_generation()
            || route.route_generation() != thing_slot.generation()
            || route.plan_set_generation() != identity.plan_set_generation()
            || route.plan_id() != identity.plan_id()
            || envelope.route_reservation() != Some(route.reservation())
        {
            return Err(validation_error(thing_slot));
        }
        Ok(envelope)
    }

    fn publish(&mut self) {
        debug_assert!(self.lease.as_ref().is_some_and(|lease| {
            self.output
                .as_ref()
                .and_then(|output| output.artifact_refs().first())
                .is_some_and(|reference| {
                    reference.identity().plan_set_generation() == lease.generation
                })
        }));
        self.state = CompiledPlanSetState::Published;
    }

    fn reclaim(&mut self) {
        self.state = CompiledPlanSetState::Draining;
        self.output = None;
        self.lease = None;
        self.state = CompiledPlanSetState::Reclaimed;
    }
}

struct BindingRouteRecord<S> {
    key: Option<BindingRouteKey>,
    state: S,
}

// The single reply retains its native disposition and acknowledgement error inline.
#[allow(clippy::large_enum_variant)]
enum InFlightState {
    Accepted(RouteInboundRequest),
    Response(RouteInboundResponse),
    Delivering {
        route: BindingRouteKey,
        correlation: clinkz_wot_core::CorrelationId,
        settlement: Option<BindingCallSettlement<BindingDeliveryOutcome>>,
        acknowledgement_failure: Option<CoreError>,
    },
    Retiring {
        _reply: RouteResponseOpportunity,
    },
}

enum LifecycleFailure {
    Core(CoreError),
    Binding(BindingOperationalError),
}

impl LifecycleFailure {
    fn core_error(&self) -> &CoreError {
        match self {
            Self::Core(error) => error,
            Self::Binding(error) => error.error(),
        }
    }
}

struct LifecycleDisposition {
    first_failure: Option<LifecycleFailure>,
    cleanup_cause: Option<CoreError>,
    residual_cleanup: Vec<CleanupRecord>,
    cancelled_before_publication: bool,
}

impl LifecycleDisposition {
    const fn new() -> Self {
        Self {
            first_failure: None,
            cleanup_cause: None,
            residual_cleanup: Vec::new(),
            cancelled_before_publication: false,
        }
    }

    fn record_core_failure(&mut self, error: CoreError) {
        if self.first_failure.is_none() {
            self.first_failure = Some(LifecycleFailure::Core(error));
        }
    }

    fn record_binding_failure(&mut self, error: BindingOperationalError) {
        if self.first_failure.is_none() {
            self.first_failure = Some(LifecycleFailure::Binding(error));
        }
    }

    fn cleanup_cause(&mut self, thing_slot: ThingSlotId) -> CoreError {
        self.cleanup_cause
            .get_or_insert_with(|| {
                self.first_failure.as_ref().map_or_else(
                    || {
                        CoreError::Cancelled(
                            ErrorContext::new(ErrorPhase::Cleanup, RetryClass::Never)
                                .with_thing(thing_slot),
                        )
                    },
                    |failure| failure.core_error().clone(),
                )
            })
            .clone()
    }

    fn retain_residual(&mut self, record: CleanupRecord) {
        self.residual_cleanup.push(record);
    }

    fn mark_cancelled_before_publication(&mut self) {
        self.cancelled_before_publication = true;
    }

    const fn failed(&self) -> bool {
        self.first_failure.is_some()
    }

    const fn terminal_expose_state(&self) -> ExposeState {
        if self.failed() {
            ExposeState::Failed
        } else if self.cancelled_before_publication {
            ExposeState::Cancelled
        } else {
            ExposeState::Destroyed
        }
    }
}

struct ServingActivationRecord {
    authority: ServingActivationAuthority,
    lease: RouteAcceptLease,
    published: bool,
}

impl ServingActivationRecord {
    fn new(authority: ServingActivationAuthority, route: BindingRouteKey) -> Self {
        let lease = RouteAcceptLease::new(&authority, route);
        Self {
            authority,
            lease,
            published: false,
        }
    }

    fn publish(&mut self) {
        self.published = true;
    }

    fn close(&mut self) {
        self.published = false;
    }
}

struct AdmissionReservations {
    charges: Vec<ResourceAccount>,
    call_cleanup: Option<CleanupReservation>,
    route_cleanup: Option<CleanupReservation>,
    compiled: bool,
    handler: Option<HandlerFootprint>,
    response_bytes: u64,
    deadline: Deadline,
}

#[derive(Clone, Copy)]
enum FirstEntryStorage {
    Static {
        route: BindingStateLayout,
        readiness: BindingStateLayout,
        response: BindingStateLayout,
    },
}

impl AdmissionReservations {
    #[allow(clippy::too_many_arguments)]
    fn new(
        limits: &ResourceLimits,
        thing_slot: ThingSlotId,
        resources: BindingResourceDeclarations,
        ingress: BindingIngressPolicy,
        status: BindingStatusPolicy,
        storage: FirstEntryStorage,
        deadline: Deadline,
    ) -> CoreResult<Self> {
        let cleanup_slots: u32 = 2;
        let cleanups = u64::from(cleanup_slots);
        if status.retained_records() < 2 || status.retained_bytes() == 0 {
            return Err(validation_error(thing_slot));
        }
        let route_bytes = resources.route_state().retained_bytes().max(1);
        let readiness_bytes = resources.readiness_state().retained_bytes().max(1);
        let response_bytes = resources.response_state().retained_bytes().max(1);
        let call_bytes = resources.admitted().retained_bytes().max(1);
        let ordinary_cleanup_bytes = route_bytes
            .max(readiness_bytes)
            .max(response_bytes)
            .max(call_bytes);
        let ordinary_cleanup_items = resources
            .route_state()
            .retained_items()
            .max(resources.readiness_state().retained_items())
            .max(resources.response_state().retained_items())
            .max(resources.admitted().retained_items())
            .max(1);
        let cleanup_bytes = ordinary_cleanup_bytes;
        let cleanup_items = ordinary_cleanup_items;
        let cleanup_item_total = u64::from(cleanup_items)
            .checked_mul(cleanups)
            .ok_or_else(|| validation_error(thing_slot))?;
        let cleanup_total = cleanup_bytes
            .checked_mul(cleanups)
            .ok_or_else(|| validation_error(thing_slot))?;
        let mut charges = Vec::new();
        for (kind, amount) in [
            (ResourceKind::PlanSetsPerThingMax, 1),
            (ResourceKind::PlanSetsGlobalMax, 1),
            (ResourceKind::PlanPinsPerPlanSetMax, 1),
            (ResourceKind::PlanPinsGlobalMax, 1),
            (ResourceKind::BindingArtifactsPerThingMax, 1),
            (ResourceKind::BindingArtifactsGlobalMax, 1),
            (ResourceKind::HandlerSlotsPerThingMax, 1),
            (ResourceKind::HandlerSlotsGlobalMax, 1),
            (ResourceKind::PendingHandlerCallsPerThingMax, 1),
            (ResourceKind::PendingHandlerCallsGlobalMax, 1),
            (ResourceKind::InFlightResponsesPerThingMax, 1),
            (ResourceKind::InFlightResponsesGlobalMax, 1),
            (ResourceKind::BindingRoutesPerThingMax, 1),
            (ResourceKind::BindingRoutesGlobalMax, 1),
            (ResourceKind::EndpointReservationsPerThingMax, 1),
            (ResourceKind::EndpointReservationsGlobalMax, 1),
            (ResourceKind::RouteReadinessTokensPerThingMax, 1),
            (ResourceKind::RouteReadinessTokensGlobalMax, 1),
            (ResourceKind::CleanupItemsMax, cleanup_item_total),
            (ResourceKind::CleanupRetryRecordsMax, cleanups),
            (ResourceKind::CleanupTransferSlotsGlobalMax, cleanups),
            (ResourceKind::DurableStatusEntriesPerBindingMax, 2),
            (ResourceKind::RouteGuardBytesPerItemMax, route_bytes),
            (ResourceKind::RouteGuardBytesPerThingMax, route_bytes),
            (ResourceKind::RouteGuardBytesGlobalMax, route_bytes),
            (
                ResourceKind::RouteReadinessTokenBytesPerItemMax,
                readiness_bytes,
            ),
            (
                ResourceKind::RouteReadinessTokenBytesGlobalMax,
                readiness_bytes,
            ),
            (
                ResourceKind::BindingPollTemporaryBytesPerCallMax,
                resources.transient().peak_bytes(),
            ),
            (
                ResourceKind::BindingPollTemporaryBytesGlobalMax,
                resources.transient().peak_bytes(),
            ),
            (
                ResourceKind::BindingCancelBufferBytesPerCallMax,
                cleanup_bytes,
            ),
            (
                ResourceKind::BindingCancelBufferBytesGlobalMax,
                cleanup_bytes,
            ),
            (ResourceKind::CleanupItemBytesMax, cleanup_bytes),
            (ResourceKind::CleanupBytesMax, cleanup_total),
            (ResourceKind::CleanupTransferBytesGlobalMax, cleanup_total),
            (
                ResourceKind::DurableStatusBytesPerBindingMax,
                status.retained_bytes(),
            ),
            (
                ResourceKind::DurableStatusBytesGlobalMax,
                status.retained_bytes(),
            ),
            (ResourceKind::RouteReadinessStepsMax, 1),
            (
                ResourceKind::BindingIngressItemsPerRouteMax,
                u64::from(ingress.per_route().items()),
            ),
            (
                ResourceKind::BindingIngressItemsPerBindingMax,
                u64::from(ingress.per_binding().items()),
            ),
            (
                ResourceKind::BindingIngressItemsGlobalMax,
                u64::from(ingress.global().items()),
            ),
            (
                ResourceKind::BindingIngressBytesPerRouteMax,
                ingress.per_route().bytes(),
            ),
            (
                ResourceKind::BindingIngressBytesPerBindingMax,
                ingress.per_binding().bytes(),
            ),
            (
                ResourceKind::BindingIngressBytesGlobalMax,
                ingress.global().bytes(),
            ),
        ] {
            reserve_charge(&mut charges, limits, thing_slot, kind, amount)?;
        }
        match storage {
            FirstEntryStorage::Static {
                route,
                readiness,
                response,
            } => {
                let r = route
                    .size()
                    .max(route.lifetime_footprint().retained_bytes());
                let q = readiness
                    .size()
                    .max(readiness.lifetime_footprint().retained_bytes());
                let s = response
                    .size()
                    .max(response.lifetime_footprint().retained_bytes());
                let total = r
                    .checked_add(q)
                    .and_then(|v| v.checked_add(s))
                    .ok_or_else(|| validation_error(thing_slot))?;
                for (kind, amount) in [
                    (
                        ResourceKind::BindingSlotStateBytesPerItemMax,
                        r.max(q).max(s),
                    ),
                    (ResourceKind::BindingSlotStateBytesPerThingMax, total),
                    (ResourceKind::BindingSlotStateBytesGlobalMax, total),
                ] {
                    reserve_charge(&mut charges, limits, thing_slot, kind, amount)?;
                }
            }
        }
        let base = thing_slot
            .slot()
            .get()
            .checked_mul(cleanup_slots)
            .ok_or_else(|| validation_error(thing_slot))?;
        let cleanup = |slot| {
            CleanupReservation::new(
                CleanupSlotId::new(SlotIndex::new(slot), thing_slot.generation()),
                BindingLifetimeFootprint::new(cleanup_items, cleanup_bytes),
                1,
            )
        };
        Ok(Self {
            charges,
            call_cleanup: Some(cleanup(base)),
            route_cleanup: Some(cleanup(
                base.checked_add(1)
                    .ok_or_else(|| validation_error(thing_slot))?,
            )),
            compiled: false,
            handler: None,
            response_bytes,
            deadline,
        })
    }

    fn reserve_handler(
        &mut self,
        limits: &ResourceLimits,
        slot: ThingSlotId,
        footprint: HandlerFootprint,
    ) -> CoreResult<()> {
        if let Some(saved) = self.handler {
            return if saved == footprint {
                Ok(())
            } else {
                Err(validation_error(slot))
            };
        }
        let response = self
            .response_bytes
            .max(footprint.pending_call_bytes().max(1));
        for (kind, amount) in [
            (
                ResourceKind::HandlerStateBytesPerThingMax,
                footprint.retained_bytes(),
            ),
            (
                ResourceKind::HandlerStateBytesGlobalMax,
                footprint.retained_bytes(),
            ),
            (
                ResourceKind::BindingResponseBufferBytesPerRouteMax,
                response,
            ),
            (ResourceKind::BindingResponseBufferBytesGlobalMax, response),
        ] {
            reserve_charge(&mut self.charges, limits, slot, kind, amount)?;
        }
        self.response_bytes = response;
        self.handler = Some(footprint);
        Ok(())
    }

    fn reserve_compiled<A>(
        &mut self,
        limits: &ResourceLimits,
        slot: ThingSlotId,
        artifact: &BindingArtifactEnvelope<A>,
        logical: u64,
    ) -> CoreResult<()> {
        if self.compiled {
            return Err(validation_error(slot));
        }
        let footprint = artifact.artifact().footprint();
        // The native footprint already includes the inline payload.
        let structural = (core::mem::size_of::<PlanBuildOutput<A>>()
            + core::mem::size_of::<BindingArtifactEnvelope<A>>()
            + core::mem::size_of::<BindingArtifactRef>()
            - core::mem::size_of::<A>()) as u64;
        let compiled = logical
            .checked_add(footprint.retained_bytes())
            .and_then(|v| v.checked_add(structural))
            .ok_or_else(|| validation_error(slot))?;
        for (kind, amount) in [
            (
                ResourceKind::BindingArtifactBytesPerItemMax,
                footprint.retained_bytes(),
            ),
            (
                ResourceKind::BindingArtifactBytesPerThingMax,
                footprint.retained_bytes(),
            ),
            (
                ResourceKind::BindingArtifactBytesGlobalMax,
                footprint.retained_bytes(),
            ),
            (ResourceKind::LogicalPlanBytesPerThingMax, logical),
            (ResourceKind::CompiledPlanBytesMax, compiled),
            (ResourceKind::CompiledRuntimeBytesPerThingMax, compiled),
            (ResourceKind::CompiledRuntimeBytesGlobalMax, compiled),
        ] {
            reserve_charge(&mut self.charges, limits, slot, kind, amount)?;
        }
        self.compiled = true;
        Ok(())
    }

    fn call_context(
        &mut self,
        slot: ThingSlotId,
        operation: CleanupOperation,
        cause: CoreError,
    ) -> CoreResult<CleanupPhaseContext> {
        let reservation = self
            .call_cleanup
            .take()
            .ok_or_else(|| validation_error(slot))?;
        Ok(self.bind_cleanup_context(reservation, operation, cause))
    }

    fn route_context(
        &mut self,
        slot: ThingSlotId,
        operation: CleanupOperation,
        cause: CoreError,
    ) -> CoreResult<CleanupPhaseContext> {
        let reservation = self
            .route_cleanup
            .take()
            .ok_or_else(|| validation_error(slot))?;
        Ok(self.bind_cleanup_context(reservation, operation, cause))
    }

    fn bind_cleanup_context(
        &self,
        reservation: CleanupReservation,
        operation: CleanupOperation,
        cause: CoreError,
    ) -> CleanupPhaseContext {
        CleanupPhaseContext::bind(reservation, operation, cause, self.deadline)
    }

    fn complete(&self) -> bool {
        self.call_cleanup.is_some() && self.route_cleanup.is_some()
    }
}

impl Drop for AdmissionReservations {
    fn drop(&mut self) {
        for account in &mut self.charges {
            let used = account.used();
            if used != 0 {
                let _ = account.release_committed(used);
            }
        }
    }
}

fn reserve_charge(
    charges: &mut Vec<ResourceAccount>,
    limits: &ResourceLimits,
    slot: ThingSlotId,
    kind: ResourceKind,
    amount: u64,
) -> CoreResult<()> {
    if amount == 0 {
        return Ok(());
    }
    let limit = limits.get(kind).unwrap_or(0);
    let mut account = ResourceAccount::new(slot.slot(), slot.generation(), kind, limit);
    let reservation = account
        .try_reserve(amount)
        .ok_or_else(|| CoreError::LimitExceeded {
            resource: kind,
            limit,
            requested: Some(amount),
            observed: None,
            context: ErrorContext::new(ErrorPhase::Admission, RetryClass::Never).with_thing(slot),
        })?;
    reservation.commit();
    charges.push(account);
    Ok(())
}

fn validation_error(thing_slot: ThingSlotId) -> CoreError {
    CoreError::Validation(
        ErrorContext::new(ErrorPhase::Admission, RetryClass::Never).with_thing(thing_slot),
    )
}

struct DerivedRoute {
    key: BindingRouteKey,
    artifact_ref: BindingArtifactRef,
    thing_id: ThingId,
    target: AffordanceTarget,
    plan_id: PlanId,
    logical_bytes: u64,
}

#[allow(clippy::too_many_arguments)]
fn verify_first_entry_closure<A>(
    plan_set: &CompiledPlanSetRecord<A>,
    prepare: &PrepareInput,
    registration: BindingRegistrationIdentity,
    admitted_route_footprint: BindingLifetimeFootprint,
    thing_slot: ThingSlotId,
    limits: &ResourceLimits,
    derived: &DerivedRoute,
    handler_target: &str,
    handler_generation: clinkz_wot_foundation::Generation,
    handler_footprint: HandlerFootprint,
    route_key: Option<BindingRouteKey>,
    activation: Option<&ServingActivationRecord>,
    admission: &mut AdmissionReservations,
    route_and_response_owners_vacant: bool,
    retained_status_records: u32,
) -> CoreResult<()> {
    let artifact = plan_set.resolve_prepare_artifact(
        prepare,
        registration,
        thing_slot,
        admitted_route_footprint,
    )?;
    let activation = activation.ok_or_else(|| validation_error(thing_slot))?;
    admission.reserve_compiled(limits, thing_slot, artifact, derived.logical_bytes)?;
    admission.reserve_handler(limits, thing_slot, handler_footprint)?;
    let route = *prepare.route();
    if route_key != Some(route)
        || derived.key != route
        || derived.artifact_ref != prepare.artifact()
        || derived.plan_id != route.plan_id()
        || derived.target.name() != Some(handler_target)
        || handler_generation != thing_slot.generation()
        || !admission.complete()
        || !route_and_response_owners_vacant
        || retained_status_records == 0
        || activation.published
        || activation.authority.thing_id() != &derived.thing_id
        || activation.authority.produced_generation() != &thing_slot.generation()
        || activation.authority.plan_set_generation() != &route.plan_set_generation()
        || activation.lease.route() != &route
    {
        return Err(validation_error(thing_slot));
    }
    Ok(())
}

fn derive_route<A>(
    output: &PlanBuildOutput<A>,
    registration: BindingRegistrationIdentity,
    thing_slot: ThingSlotId,
) -> CoreResult<DerivedRoute> {
    let [plan] = output.logical_plans() else {
        return Err(validation_error(thing_slot));
    };
    let [artifact] = output.artifacts() else {
        return Err(validation_error(thing_slot));
    };
    let [artifact_ref] = output.artifact_refs() else {
        return Err(validation_error(thing_slot));
    };
    let identity = artifact.identity();
    if artifact_ref.identity() != identity
        || artifact_ref.artifact_slot() != SlotIndex::new(0)
        || identity.plan_id() != plan.plan_id()
        || identity.binding_id() != registration.binding_id()
        || identity.binding_generation() != registration.binding_generation()
        || identity.configuration() != registration.configuration()
        || identity.compatibility() != registration.artifact_compatibility()
        || identity.role() != BindingArtifactRole::ProducerRoute
    {
        return Err(validation_error(thing_slot));
    }
    let reservation = artifact
        .route_reservation()
        .ok_or_else(|| validation_error(thing_slot))?;
    let key = BindingRouteKey::new(
        registration.binding_id(),
        registration.binding_generation(),
        thing_slot.generation(),
        identity.plan_set_generation(),
        plan.plan_id(),
        reservation,
    );
    Ok(DerivedRoute {
        key,
        artifact_ref: *artifact_ref,
        thing_id: plan.thing_id().clone(),
        target: AffordanceTarget::Property(Arc::from(plan.property_name())),
        plan_id: plan.plan_id(),
        logical_bytes: logical_plan_bytes(plan).ok_or_else(|| validation_error(thing_slot))?,
    })
}

fn logical_plan_bytes(plan: &LogicalInteractionPlan) -> Option<u64> {
    let mut bytes = core::mem::size_of_val(plan) as u64;
    for value in [
        plan.thing_id().as_str(),
        plan.property_name(),
        plan.resolved_target(),
        plan.content_type().unwrap_or_default(),
        plan.subprotocol().unwrap_or_default(),
    ] {
        bytes = bytes.checked_add(value.len() as u64)?;
    }
    Some(bytes)
}

fn progress(class: PendingWorkClass) -> StepStatus<()> {
    StepStatus::progress(None, Some(PendingWork::new(class)))
}

type StaticCursor<B> = PropertyReadBuildCursor<
    <<B as PrepareServerBinding>::Compiler as BindingCompilerExtension>::Cursor,
    <<B as PrepareServerBinding>::Compiler as BindingCompilerExtension>::Artifact,
>;

type StaticArtifact<B> =
    <<B as PrepareServerBinding>::Compiler as BindingCompilerExtension>::Artifact;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StaticRoutePhase {
    Absent,
    Preparing,
    Prepared,
    AwaitingReadiness,
    Ready,
    Activating,
    Active,
    Committing,
    CommittedClosed,
    Serving,
    Dispatching,
    Delivering,
    SettledResponse,
    StartingCleanup(CleanupOperation),
    Aborting,
    Cleaning,
    FinalizingCleanup,
    Closed,
}

struct StaticRouteStorage<B: PrepareServerBinding> {
    phase: StaticRoutePhase,
    route: ServerRouteSlot<B::RouteState>,
    readiness: RouteReadinessSlot<B::ReadinessState>,
    response: ServerResponseSlot<B::ResponseState>,
}

struct StaticPropertyReadServient<'h, B, H>
where
    B: PrepareServerBinding,
    H: ReadPropertyHandler,
{
    td: Option<Thing>,
    thing_slot: ThingSlotId,
    limits: ResourceLimits,
    registration: StaticBindingPreparation<B>,
    handler: StaticHandlerRegistration<'h, H>,
    handler_name: Box<str>,
    expose: ExposeState,
    plan_set: CompiledPlanSetRecord<StaticArtifact<B>>,
    cursor: Option<StaticCursor<B>>,
    derived: Option<DerivedRoute>,
    route: BindingRouteRecord<StaticRouteStorage<B>>,
    activation: Option<ServingActivationRecord>,
    in_flight: Option<InFlightState>,
    admission: AdmissionReservations,
    disposition: LifecycleDisposition,
    cleanup_outcome: Option<RouteCleanupOutcome>,
    call_phase: Option<CleanupPhaseContext>,
}

impl<'h, B, H> StaticPropertyReadServient<'h, B, H>
where
    B: PrepareServerBinding,
    H: ReadPropertyHandler,
{
    fn new(
        td: Thing,
        thing_slot: ThingSlotId,
        limits: ResourceLimits,
        registration: StaticBindingPreparation<B>,
        handler: StaticHandlerRegistration<'h, H>,
        handler_name: Box<str>,
        admission: AdmissionReservations,
    ) -> Self {
        Self {
            td: Some(td),
            thing_slot,
            limits,
            registration,
            handler,
            handler_name,
            expose: ExposeState::Preparing,
            plan_set: CompiledPlanSetRecord::building(),
            cursor: None,
            derived: None,
            route: BindingRouteRecord {
                key: None,
                state: StaticRouteStorage {
                    phase: StaticRoutePhase::Absent,
                    route: ServerRouteSlot::new(),
                    readiness: RouteReadinessSlot::new(),
                    response: ServerResponseSlot::new(),
                },
            },
            activation: None,
            in_flight: None,
            admission,
            disposition: LifecycleDisposition::new(),
            cleanup_outcome: None,
            call_phase: None,
        }
    }

    fn fail_without_route(&mut self, error: CoreError) -> StepStatus<()> {
        self.disposition.record_core_failure(error);
        self.plan_set.reclaim();
        self.route.state.phase = StaticRoutePhase::Closed;
        self.expose = ExposeState::Failed;
        StepStatus::Terminal(())
    }

    fn fail_binding_without_route(&mut self, error: BindingOperationalError) -> StepStatus<()> {
        self.disposition.record_binding_failure(error);
        self.plan_set.reclaim();
        self.route.state.phase = StaticRoutePhase::Closed;
        self.expose = ExposeState::Failed;
        StepStatus::Terminal(())
    }

    fn finish_rejected_route(
        &mut self,
        error: BindingOperationalError,
        budget: &mut WorkBudget,
    ) -> StepStatus<()> {
        self.disposition.record_binding_failure(error);
        if self.route.state.route.is_vacant() {
            self.plan_set.reclaim();
            self.route.state.phase = StaticRoutePhase::Closed;
            self.expose = ExposeState::Failed;
            return StepStatus::Terminal(());
        }
        self.cleanup_outcome = Some(RouteCleanupOutcome::Complete);
        self.route.state.phase = StaticRoutePhase::FinalizingCleanup;
        self.finalize_cleanup(budget)
    }

    fn start_failed_abort(
        &mut self,
        error: BindingOperationalError,
        budget: &mut WorkBudget,
    ) -> StepStatus<()> {
        self.disposition.record_binding_failure(error);
        self.start_route_cleanup(CleanupOperation::AbortPreparedRoute, budget)
    }

    fn start_failed_shutdown(
        &mut self,
        error: BindingOperationalError,
        budget: &mut WorkBudget,
    ) -> StepStatus<()> {
        self.disposition.record_binding_failure(error);
        self.start_route_cleanup(CleanupOperation::ShutdownRoute, budget)
    }

    fn finish_response(
        &mut self,
        outcome: BindingCallSettlement<BindingDeliveryOutcome>,
        budget: &mut WorkBudget,
    ) -> StepStatus<()> {
        let Some(InFlightState::Delivering {
            route,
            correlation,
            settlement,
            ..
        }) = &mut self.in_flight
        else {
            unreachable!("accepted response retains its delivery identity");
        };
        // A synchronous Ready can leave the slot vacant. Pending delivery
        // retains its native response through acknowledgement.
        let slot = &self.route.state.response;
        if self.route.state.phase == StaticRoutePhase::Delivering || !slot.is_vacant() {
            let reply = slot.response().opportunity();
            debug_assert_eq!(route, reply.route());
            debug_assert_eq!(*correlation, reply.correlation());
        }
        assert!(settlement.is_none(), "response already settled");
        match settlement.insert(outcome) {
            BindingCallSettlement::Returned(BindingDeliveryOutcome::Failed(error)) => {
                self.disposition.record_binding_failure(error.clone());
            }
            BindingCallSettlement::Cancelled {
                disposition: BindingCancellationDisposition::ResidualExternalState { record, .. },
                ..
            } => self.disposition.retain_residual(*record),
            _ => {}
        }
        self.route.state.phase = StaticRoutePhase::SettledResponse;
        self.acknowledge_response(budget)
    }

    fn acknowledge_response(&mut self, budget: &mut WorkBudget) -> StepStatus<()> {
        if budget.consume(WorkClass::BindingPolls, 1).is_err() {
            return progress(PendingWorkClass::ResponseDelivery);
        }
        if let Err(error) = self
            .registration
            .server_mut()
            .acknowledge_response(&mut self.route.state.response)
        {
            let Some(InFlightState::Delivering {
                acknowledgement_failure,
                ..
            }) = &mut self.in_flight
            else {
                unreachable!("acknowledgement retains the settled response");
            };
            let first_acknowledgement_failure = acknowledgement_failure.get_or_insert(error);
            self.disposition
                .record_core_failure(first_acknowledgement_failure.clone());
            return progress(PendingWorkClass::ResponseDelivery);
        }
        if self.disposition.failed() || self.expose == ExposeState::Draining {
            // Route retirement keeps this reply's evidence until its backing is reclaimed.
            return self.start_cleanup(budget);
        }
        self.in_flight = None;
        self.route.state.phase = StaticRoutePhase::Serving;
        progress(PendingWorkClass::BindingInput)
    }

    fn start_failed_shutdown_core(
        &mut self,
        error: CoreError,
        budget: &mut WorkBudget,
    ) -> StepStatus<()> {
        self.disposition.record_core_failure(error);
        self.start_route_cleanup(CleanupOperation::ShutdownRoute, budget)
    }

    fn step_planning(&mut self, budget: &mut WorkBudget) -> StepStatus<()> {
        let td = self.td.as_ref().expect("building retains the TD");
        let plan_id = PlanId::new(self.thing_slot.slot(), self.thing_slot.generation());
        let generation = PlanSetGeneration::new(self.thing_slot.generation());
        let compiler =
            PropertyReadPlanCompiler::producer_route(plan_id, self.registration.identity(), 0, 0);
        let registrations = core::slice::from_ref(self.registration.compiler());
        let input = clinkz_wot_planning::PlanBuildInput::new(td, registrations, generation);
        let cursor = match self.cursor.take() {
            Some(cursor) => cursor,
            None => match compiler.start(&input) {
                Ok(cursor) => cursor,
                Err(error) => return self.fail_without_route(error),
            },
        };
        match compiler.step(&input, cursor, budget) {
            PlanBuildStep::Pending(cursor) => {
                self.cursor = Some(cursor);
                progress(PendingWorkClass::BindingInput)
            }
            PlanBuildStep::Failed(failure) => {
                let (error, _) = failure.into_parts();
                self.fail_without_route(error)
            }
            PlanBuildStep::Complete(output) => {
                let derived =
                    match derive_route(&output, self.registration.identity(), self.thing_slot) {
                        Ok(derived) => derived,
                        Err(error) => return self.fail_without_route(error),
                    };
                if derived.target.name() != Some(&self.handler_name) {
                    return self.fail_without_route(validation_error(self.thing_slot));
                }
                let authority = ServingActivationAuthority::new(
                    derived.thing_id.clone(),
                    self.thing_slot.generation(),
                    generation,
                );
                let prepare = PrepareInput::new(
                    derived.key,
                    derived.artifact_ref,
                    self.registration.resources().route_state(),
                );
                self.plan_set.freeze(output, generation);
                self.activation = Some(ServingActivationRecord::new(authority, derived.key));
                self.route.key = Some(derived.key);
                self.td = None;
                self.derived = Some(derived);
                if let Err(error) = verify_first_entry_closure(
                    &self.plan_set,
                    &prepare,
                    self.registration.identity(),
                    self.registration.resources().route_state(),
                    self.thing_slot,
                    &self.limits,
                    self.derived
                        .as_ref()
                        .expect("first entry retains the route projection"),
                    &self.handler_name,
                    self.handler.slot_id().generation(),
                    self.handler.footprint(),
                    self.route.key,
                    self.activation.as_ref(),
                    &mut self.admission,
                    self.route.state.route.is_vacant()
                        && self.route.state.readiness.is_vacant()
                        && self.route.state.response.is_vacant()
                        && self.in_flight.is_none(),
                    self.registration.status().retained_records(),
                ) {
                    self.activation = None;
                    self.derived = None;
                    self.route.key = None;
                    return self.fail_without_route(error);
                }
                self.start_planned_route(budget)
            }
        }
    }

    fn start_planned_route(&mut self, budget: &mut WorkBudget) -> StepStatus<()> {
        let derived = self.derived.as_ref().expect("frozen plan retains route");
        let prepare = PrepareInput::new(
            derived.key,
            derived.artifact_ref,
            self.registration.resources().route_state(),
        );
        let artifact = match self.plan_set.resolve_prepare_artifact(
            &prepare,
            self.registration.identity(),
            self.thing_slot,
            self.registration.resources().route_state(),
        ) {
            Ok(artifact) => artifact,
            Err(error) => return self.fail_without_route(error),
        };
        if budget.consume(WorkClass::BindingPolls, 1).is_err() {
            return progress(PendingWorkClass::BindingInput);
        }
        match self.registration.server_mut().start_prepare(
            prepare,
            artifact,
            &mut self.route.state.route,
            budget,
        ) {
            Ok(StartStatus::Pending) => {
                self.route.state.phase = StaticRoutePhase::Preparing;
            }
            Ok(StartStatus::Ready(RoutePrepareOutcome::Prepared(()))) => {
                self.route.state.phase = StaticRoutePhase::Prepared;
                self.expose = ExposeState::ReadyPendingActivation;
                return progress(PendingWorkClass::RouteReadiness);
            }
            Ok(StartStatus::Ready(RoutePrepareOutcome::RejectedNoResource(error))) => {
                return self.finish_rejected_route(error, budget);
            }
            Err(rejection) => {
                let (_, error) = rejection.into_parts();
                return self.fail_binding_without_route(error);
            }
        }
        progress(PendingWorkClass::BindingInput)
    }

    fn accept_request(
        &mut self,
        request: RouteInboundRequest,
        budget: &mut WorkBudget,
    ) -> StepStatus<()> {
        let derived = self
            .derived
            .as_ref()
            .expect("serving retains route projection");
        if request.route() != &derived.key
            || request.target() != &derived.target
            || self.in_flight.is_some()
        {
            self.in_flight = Some(InFlightState::Response(RouteInboundResponse::failure(
                request.into_response_opportunity(),
                validation_error(self.thing_slot),
            )));
            self.route.state.phase = StaticRoutePhase::Dispatching;
            return self.start_pending_response(budget);
        }
        self.in_flight = Some(InFlightState::Accepted(request));
        self.route.state.phase = StaticRoutePhase::Dispatching;
        self.dispatch_pending(budget)
    }

    fn dispatch_pending(&mut self, budget: &mut WorkBudget) -> StepStatus<()> {
        if budget.consume(WorkClass::HandlerSteps, 1).is_err() {
            return progress(PendingWorkClass::HandlerCall);
        }
        let request = match self.in_flight.take() {
            Some(InFlightState::Accepted(request)) => request,
            state => {
                self.in_flight = state;
                return self.start_failed_shutdown_core(validation_error(self.thing_slot), budget);
            }
        };
        let derived = self
            .derived
            .as_ref()
            .expect("serving retains route projection");
        let (route, _correlation, target, input, opportunity) = request.into_parts();
        let context = match HandlerContext::try_new(
            &derived.thing_id,
            self.thing_slot,
            &target,
            Operation::ReadProperty,
            derived.plan_id,
            Some((route.binding_id(), route.binding_generation())),
        ) {
            Ok(context) => context,
            Err(error) => {
                self.in_flight = Some(InFlightState::Response(RouteInboundResponse::failure(
                    opportunity,
                    error,
                )));
                return self.start_pending_response(budget);
            }
        };
        let result = self.handler.handler().handle(context, &input);
        let response = RouteInboundResponse::seal_property_read_handler_result(opportunity, result);
        debug_assert_eq!(response.opportunity().route(), &route);
        self.in_flight = Some(InFlightState::Response(
            self.check_response_backing(response),
        ));
        self.start_pending_response(budget)
    }

    fn check_response_backing(&self, response: RouteInboundResponse) -> RouteInboundResponse {
        let Ok(output) = response.result() else {
            return response;
        };
        // The single response can move from the driver to the Binding slot.
        // Check the same admitted allowance before either owner retains it.
        let limit = self.admission.response_bytes;
        let requested = interaction_output_backing(output).map(|bytes| bytes as u64);
        if requested.is_some_and(|bytes| bytes <= limit) {
            return response;
        }
        let (opportunity, _) = response.into_parts();
        let context = ErrorContext::new(ErrorPhase::Delivery, RetryClass::Never)
            .with_thing(self.thing_slot)
            .with_operation(Operation::ReadProperty)
            .with_correlation(opportunity.correlation());
        RouteInboundResponse::failure(
            opportunity,
            CoreError::LimitExceeded {
                resource: ResourceKind::BindingResponseBufferBytesPerRouteMax,
                limit,
                requested,
                observed: None,
                context,
            },
        )
    }

    fn start_pending_response(&mut self, budget: &mut WorkBudget) -> StepStatus<()> {
        if budget.consume(WorkClass::BindingPolls, 1).is_err() {
            return progress(PendingWorkClass::ResponseDelivery);
        }
        let response = match self.in_flight.take() {
            Some(InFlightState::Response(response)) => response,
            state => {
                self.in_flight = state;
                return self.start_failed_shutdown_core(validation_error(self.thing_slot), budget);
            }
        };
        self.in_flight = Some(InFlightState::Delivering {
            route: *response.opportunity().route(),
            correlation: response.opportunity().correlation(),
            settlement: None,
            acknowledgement_failure: None,
        });
        match self.registration.server_mut().start_response(
            response,
            &mut self.route.state.response,
            budget,
        ) {
            Ok(StartStatus::Pending) => {
                self.route.state.phase = StaticRoutePhase::Delivering;
            }
            Ok(StartStatus::Ready(outcome)) => {
                return self.finish_response(BindingCallSettlement::Returned(outcome), budget);
            }
            Err(rejection) => {
                self.in_flight = Some(InFlightState::Response(rejection.into_input()));
                self.route.state.phase = StaticRoutePhase::Dispatching;
            }
        }
        progress(PendingWorkClass::ResponseDelivery)
    }

    fn retain_cleanup_outcome(
        &mut self,
        outcome: RouteCleanupOutcome,
        budget: &mut WorkBudget,
    ) -> StepStatus<()> {
        self.cleanup_outcome = Some(outcome);
        self.route.state.phase = StaticRoutePhase::FinalizingCleanup;
        self.finalize_cleanup(budget)
    }

    fn finalize_cleanup(&mut self, budget: &mut WorkBudget) -> StepStatus<()> {
        if budget.consume(WorkClass::BindingPolls, 1).is_err() {
            return progress(PendingWorkClass::RouteCleanup);
        }
        if let Err(error) = self
            .registration
            .server_mut()
            .acknowledge_route(&mut self.route.state.route)
        {
            self.disposition.record_core_failure(error);
            return progress(PendingWorkClass::RouteCleanup);
        }
        let outcome = self
            .cleanup_outcome
            .take()
            .expect("finalization retains a cleanup outcome");
        if let RouteCleanupOutcome::ResidualExternalState(record) = outcome {
            self.disposition.record_core_failure(CoreError::Cleanup(
                ErrorContext::new(ErrorPhase::Cleanup, RetryClass::Never)
                    .with_thing(self.thing_slot),
            ));
            self.disposition.retain_residual(record);
        }
        self.in_flight = None;
        self.activation = None;
        self.plan_set.reclaim();
        self.route.state.phase = StaticRoutePhase::Closed;
        self.expose = self.disposition.terminal_expose_state();
        StepStatus::Terminal(())
    }

    fn start_route_cleanup(
        &mut self,
        operation: CleanupOperation,
        budget: &mut WorkBudget,
    ) -> StepStatus<()> {
        if let Some(activation) = self.activation.as_mut() {
            activation.close();
        }
        self.expose = ExposeState::CleanupPending;
        self.plan_set.state = CompiledPlanSetState::Draining;
        // A cancellation or failed transition can spend the final poll.
        // Resume at cleanup, never replay the operation that led here.
        if budget.consume(WorkClass::BindingPolls, 1).is_err() {
            self.route.state.phase = StaticRoutePhase::StartingCleanup(operation);
            return progress(PendingWorkClass::RouteCleanup);
        }
        let cause = self.disposition.cleanup_cause(self.thing_slot);
        let phase = match self
            .admission
            .route_context(self.thing_slot, operation, cause)
        {
            Ok(phase) => phase,
            Err(error) => {
                self.disposition.record_core_failure(error);
                self.expose = ExposeState::Failed;
                self.plan_set.state = CompiledPlanSetState::Failed;
                return StepStatus::Terminal(());
            }
        };
        let status = if operation == CleanupOperation::AbortPreparedRoute {
            self.registration
                .server_mut()
                .start_abort(phase, &mut self.route.state.route, budget)
        } else {
            self.registration.server_mut().start_shutdown(
                phase,
                &mut self.route.state.route,
                budget,
            )
        };
        match status {
            StartStatus::Pending => {
                self.route.state.phase = if operation == CleanupOperation::AbortPreparedRoute {
                    StaticRoutePhase::Aborting
                } else {
                    StaticRoutePhase::Cleaning
                };
                progress(PendingWorkClass::RouteCleanup)
            }
            StartStatus::Ready(outcome) => self.retain_cleanup_outcome(outcome, budget),
        }
    }

    fn start_cleanup(&mut self, budget: &mut WorkBudget) -> StepStatus<()> {
        self.start_route_cleanup(CleanupOperation::ShutdownRoute, budget)
    }

    fn retire_deferred_reply(&mut self, budget: &mut WorkBudget) -> StepStatus<()> {
        // Release input or undisclosed output now. Keep the reply opportunity
        // until native shutdown retires its original route and correlation.
        let reply = match self.in_flight.take() {
            Some(InFlightState::Accepted(request)) => request.into_response_opportunity(),
            Some(InFlightState::Response(response)) => response.into_parts().0,
            state => {
                self.in_flight = state;
                return self.start_failed_shutdown_core(validation_error(self.thing_slot), budget);
            }
        };
        self.in_flight = Some(InFlightState::Retiring { _reply: reply });
        self.start_cleanup(budget)
    }

    fn ensure_call_phase(&mut self, operation: CleanupOperation) -> CoreResult<()> {
        if self.call_phase.is_none() {
            let cause = self.disposition.cleanup_cause(self.thing_slot);
            self.call_phase = Some(self.admission.call_context(
                self.thing_slot,
                operation,
                cause,
            )?);
        }
        Ok(())
    }

    fn settle_cancel(
        &mut self,
        disposition: BindingCancellationDisposition<()>,
        operation: CleanupOperation,
        budget: &mut WorkBudget,
    ) -> StepStatus<()> {
        match disposition {
            BindingCancellationDisposition::Complete { .. } => {
                self.call_phase = None;
                self.start_route_cleanup(operation, budget)
            }
            BindingCancellationDisposition::TransferRequired(_) => {
                progress(PendingWorkClass::Cleanup)
            }
            BindingCancellationDisposition::ResidualExternalState { record, .. } => {
                self.disposition.retain_residual(record);
                self.call_phase = None;
                self.start_route_cleanup(operation, budget)
            }
        }
    }

    fn cancel_prepare(&mut self, cx: &mut Context<'_>, budget: &mut WorkBudget) -> StepStatus<()> {
        if let Err(error) = self.ensure_call_phase(CleanupOperation::CancelRouteReadiness) {
            self.disposition.record_core_failure(error);
            return progress(PendingWorkClass::Cleanup);
        }
        match self.registration.server_mut().poll_cancel_prepare(
            cx,
            self.call_phase.as_ref().unwrap(),
            &mut self.route.state.route,
            budget,
        ) {
            Poll::Pending => progress(PendingWorkClass::Cleanup),
            Poll::Ready(Err(error)) => {
                self.disposition.record_core_failure(error);
                progress(PendingWorkClass::Cleanup)
            }
            Poll::Ready(Ok(BindingCallSettlement::Returned(RoutePrepareOutcome::Prepared(())))) => {
                self.call_phase = None;
                self.start_route_cleanup(CleanupOperation::AbortPreparedRoute, budget)
            }
            Poll::Ready(Ok(BindingCallSettlement::Returned(
                RoutePrepareOutcome::RejectedNoResource(error),
            ))) => {
                self.call_phase = None;
                self.finish_rejected_route(error, budget)
            }
            Poll::Ready(Ok(BindingCallSettlement::Cancelled { disposition, .. })) => {
                self.settle_cancel(disposition, CleanupOperation::AbortPreparedRoute, budget)
            }
        }
    }

    fn cancel_readiness(
        &mut self,
        cx: &mut Context<'_>,
        budget: &mut WorkBudget,
    ) -> StepStatus<()> {
        if let Err(error) = self.ensure_call_phase(CleanupOperation::CancelRouteReadiness) {
            self.disposition.record_core_failure(error);
            return progress(PendingWorkClass::Cleanup);
        }
        match self.registration.server_mut().poll_cancel_readiness(
            cx,
            self.call_phase.as_ref().unwrap(),
            &mut self.route.state.route,
            &mut self.route.state.readiness,
            budget,
        ) {
            Poll::Pending => progress(PendingWorkClass::Cleanup),
            Poll::Ready(Err(error)) => {
                self.disposition.record_core_failure(error);
                progress(PendingWorkClass::Cleanup)
            }
            Poll::Ready(Ok(BindingCallSettlement::Returned(RouteReadinessOutcome::Ready(())))) => {
                self.route.state.readiness.clear();
                self.call_phase = None;
                self.start_route_cleanup(CleanupOperation::AbortPreparedRoute, budget)
            }
            Poll::Ready(Ok(BindingCallSettlement::Returned(RouteReadinessOutcome::Failed {
                error,
                ..
            }))) => {
                self.route.state.readiness.clear();
                self.disposition.record_binding_failure(error);
                self.call_phase = None;
                self.start_route_cleanup(CleanupOperation::AbortPreparedRoute, budget)
            }
            Poll::Ready(Ok(BindingCallSettlement::Cancelled { disposition, .. })) => {
                self.settle_cancel(disposition, CleanupOperation::AbortPreparedRoute, budget)
            }
        }
    }

    fn cancel_activate(&mut self, cx: &mut Context<'_>, budget: &mut WorkBudget) -> StepStatus<()> {
        if let Err(error) = self.ensure_call_phase(CleanupOperation::CancelRouteReadiness) {
            self.disposition.record_core_failure(error);
            return progress(PendingWorkClass::Cleanup);
        }
        match self.registration.server_mut().poll_cancel_activate(
            cx,
            self.call_phase.as_ref().unwrap(),
            &mut self.route.state.route,
            budget,
        ) {
            Poll::Pending => progress(PendingWorkClass::Cleanup),
            Poll::Ready(Err(error)) => {
                self.disposition.record_core_failure(error);
                progress(PendingWorkClass::Cleanup)
            }
            Poll::Ready(Ok(BindingCallSettlement::Returned(RouteActivationOutcome::Active(
                (),
            )))) => {
                self.call_phase = None;
                self.start_route_cleanup(CleanupOperation::ShutdownRoute, budget)
            }
            Poll::Ready(Ok(BindingCallSettlement::Returned(
                RouteActivationOutcome::NotActivated { error, .. },
            ))) => {
                self.disposition.record_binding_failure(error);
                self.call_phase = None;
                self.start_route_cleanup(CleanupOperation::AbortPreparedRoute, budget)
            }
            Poll::Ready(Ok(BindingCallSettlement::Cancelled { disposition, .. })) => {
                self.settle_cancel(disposition, CleanupOperation::ShutdownRoute, budget)
            }
        }
    }

    fn cancel_commit(&mut self, cx: &mut Context<'_>, budget: &mut WorkBudget) -> StepStatus<()> {
        if let Err(error) = self.ensure_call_phase(CleanupOperation::CancelRouteReadiness) {
            self.disposition.record_core_failure(error);
            return progress(PendingWorkClass::Cleanup);
        }
        match self.registration.server_mut().poll_cancel_commit(
            cx,
            self.call_phase.as_ref().unwrap(),
            &mut self.route.state.route,
            budget,
        ) {
            Poll::Pending => progress(PendingWorkClass::Cleanup),
            Poll::Ready(Err(error)) => {
                self.disposition.record_core_failure(error);
                progress(PendingWorkClass::Cleanup)
            }
            Poll::Ready(Ok(BindingCallSettlement::Returned(RouteCommitOutcome::Committed(())))) => {
                self.call_phase = None;
                self.start_route_cleanup(CleanupOperation::ShutdownRoute, budget)
            }
            Poll::Ready(Ok(BindingCallSettlement::Returned(
                RouteCommitOutcome::NotCommitted { error, .. },
            ))) => {
                self.disposition.record_binding_failure(error);
                self.call_phase = None;
                self.start_route_cleanup(CleanupOperation::ShutdownRoute, budget)
            }
            Poll::Ready(Ok(BindingCallSettlement::Cancelled { disposition, .. })) => {
                self.settle_cancel(disposition, CleanupOperation::ShutdownRoute, budget)
            }
        }
    }

    fn cancel_response(&mut self, cx: &mut Context<'_>, budget: &mut WorkBudget) -> StepStatus<()> {
        if let Err(error) = self.ensure_call_phase(CleanupOperation::CancelResponseDelivery) {
            self.disposition.record_core_failure(error);
            return progress(PendingWorkClass::Cleanup);
        }
        match self.registration.server_mut().poll_cancel_response(
            cx,
            self.call_phase.as_ref().unwrap(),
            &mut self.route.state.response,
            budget,
        ) {
            Poll::Pending => progress(PendingWorkClass::Cleanup),
            Poll::Ready(Err(error)) => {
                self.disposition.record_core_failure(error);
                progress(PendingWorkClass::Cleanup)
            }
            Poll::Ready(Ok(BindingCallSettlement::Cancelled {
                disposition: BindingCancellationDisposition::TransferRequired(_),
                ..
            })) => progress(PendingWorkClass::Cleanup),
            Poll::Ready(Ok(settlement)) => {
                self.call_phase = None;
                self.finish_response(settlement, budget)
            }
        }
    }
}

impl<B, H> StaticServient for StaticPropertyReadServient<'_, B, H>
where
    B: PrepareServerBinding,
    H: ReadPropertyHandler,
{
    fn begin_destroy(&mut self) -> CoreResult<()> {
        match self.expose {
            ExposeState::Preparing if self.route.state.phase == StaticRoutePhase::Absent => {
                self.disposition.mark_cancelled_before_publication();
                self.cursor = None;
                self.td = None;
                self.plan_set.reclaim();
                self.route.state.phase = StaticRoutePhase::Closed;
                self.expose = ExposeState::Cancelled;
                Ok(())
            }
            ExposeState::Preparing
            | ExposeState::ReadyPendingActivation
            | ExposeState::Activating
            | ExposeState::Committing => {
                self.disposition.mark_cancelled_before_publication();
                self.disposition.cleanup_cause(self.thing_slot);
                if let Some(activation) = self.activation.as_mut() {
                    activation.close();
                }
                self.plan_set.state = CompiledPlanSetState::Draining;
                self.expose = ExposeState::Cancelling;
                Ok(())
            }
            ExposeState::Serving => {
                self.disposition.cleanup_cause(self.thing_slot);
                self.activation
                    .as_mut()
                    .expect("serving has activation authority")
                    .close();
                self.plan_set.state = CompiledPlanSetState::Draining;
                self.expose = ExposeState::Draining;
                Ok(())
            }
            ExposeState::Cancelling
            | ExposeState::Draining
            | ExposeState::CleanupPending
            | ExposeState::Cancelled
            | ExposeState::Destroyed => Ok(()),
            _ => Err(validation_error(self.thing_slot)),
        }
    }

    fn step(&mut self, cx: &mut Context<'_>, budget: &mut WorkBudget) -> StepStatus<()> {
        if self.plan_set.state == CompiledPlanSetState::Building {
            if budget.remaining(WorkClass::BindingPolls) == 0 {
                return progress(PendingWorkClass::BindingInput);
            }
            return self.step_planning(budget);
        }
        match self.route.state.phase {
            StaticRoutePhase::Absent if self.plan_set.state == CompiledPlanSetState::Frozen => {
                self.start_planned_route(budget)
            }
            StaticRoutePhase::Absent => StepStatus::Idle,
            // Local transitions and chained callbacks charge at the point
            // of use, since each can follow another callback in this turn.
            StaticRoutePhase::Prepared | StaticRoutePhase::Ready
                if self.expose == ExposeState::Cancelling =>
            {
                self.start_route_cleanup(CleanupOperation::AbortPreparedRoute, budget)
            }
            StaticRoutePhase::Active if self.expose == ExposeState::Cancelling => {
                self.start_route_cleanup(CleanupOperation::ShutdownRoute, budget)
            }
            StaticRoutePhase::StartingCleanup(operation) => {
                self.start_route_cleanup(operation, budget)
            }
            StaticRoutePhase::Serving if self.expose == ExposeState::Draining => {
                self.start_cleanup(budget)
            }
            StaticRoutePhase::CommittedClosed => {
                if self.expose == ExposeState::Cancelling {
                    return self.start_route_cleanup(CleanupOperation::ShutdownRoute, budget);
                }
                self.activation
                    .as_mut()
                    .expect("route has authority")
                    .publish();
                self.plan_set.publish();
                self.route.state.phase = StaticRoutePhase::Serving;
                self.expose = ExposeState::Serving;
                progress(PendingWorkClass::BindingInput)
            }
            StaticRoutePhase::Dispatching
                if !self
                    .activation
                    .as_ref()
                    .is_some_and(|activation| activation.published) =>
            {
                self.retire_deferred_reply(budget)
            }
            StaticRoutePhase::Dispatching => match self.in_flight.as_ref() {
                Some(InFlightState::Accepted(_)) => self.dispatch_pending(budget),
                Some(InFlightState::Response(_)) => self.start_pending_response(budget),
                _ => self.start_failed_shutdown_core(validation_error(self.thing_slot), budget),
            },
            StaticRoutePhase::SettledResponse => self.acknowledge_response(budget),
            StaticRoutePhase::FinalizingCleanup => self.finalize_cleanup(budget),
            StaticRoutePhase::Closed => StepStatus::Idle,

            // Every remaining phase enters one native start or poll, including
            // cancellation. No linked code runs on an exhausted turn.
            phase if budget.consume(WorkClass::BindingPolls, 1).is_err() => progress(match phase {
                StaticRoutePhase::Preparing
                | StaticRoutePhase::AwaitingReadiness
                | StaticRoutePhase::Activating
                | StaticRoutePhase::Committing
                    if self.expose == ExposeState::Cancelling =>
                {
                    PendingWorkClass::Cleanup
                }
                StaticRoutePhase::Delivering if self.expose == ExposeState::Draining => {
                    PendingWorkClass::Cleanup
                }
                StaticRoutePhase::Prepared | StaticRoutePhase::AwaitingReadiness => {
                    PendingWorkClass::RouteReadiness
                }
                StaticRoutePhase::Delivering => PendingWorkClass::ResponseDelivery,
                StaticRoutePhase::Aborting | StaticRoutePhase::Cleaning => {
                    PendingWorkClass::RouteCleanup
                }
                _ => PendingWorkClass::BindingInput,
            }),
            StaticRoutePhase::Preparing if self.expose == ExposeState::Cancelling => {
                self.cancel_prepare(cx, budget)
            }
            StaticRoutePhase::Preparing => match self.registration.server_mut().poll_prepare(
                cx,
                &mut self.route.state.route,
                budget,
            ) {
                Poll::Pending => progress(PendingWorkClass::BindingInput),
                Poll::Ready(RoutePrepareOutcome::Prepared(())) => {
                    if self.expose == ExposeState::Cancelling {
                        return self
                            .start_route_cleanup(CleanupOperation::AbortPreparedRoute, budget);
                    }
                    self.route.state.phase = StaticRoutePhase::Prepared;
                    self.expose = ExposeState::ReadyPendingActivation;
                    progress(PendingWorkClass::RouteReadiness)
                }
                Poll::Ready(RoutePrepareOutcome::RejectedNoResource(error)) => {
                    self.finish_rejected_route(error, budget)
                }
            },
            StaticRoutePhase::Prepared => match self.registration.server_mut().start_readiness(
                &mut self.route.state.route,
                &mut self.route.state.readiness,
                budget,
            ) {
                StartStatus::Pending => {
                    self.route.state.phase = StaticRoutePhase::AwaitingReadiness;
                    progress(PendingWorkClass::RouteReadiness)
                }
                StartStatus::Ready(RouteReadinessOutcome::Ready(())) => {
                    if !self.route.state.readiness.is_vacant() {
                        self.route.state.readiness.clear();
                    }
                    self.route.state.phase = StaticRoutePhase::Ready;
                    self.expose = ExposeState::Activating;
                    progress(PendingWorkClass::BindingInput)
                }
                StartStatus::Ready(RouteReadinessOutcome::Failed { error, .. }) => {
                    if !self.route.state.readiness.is_vacant() {
                        self.route.state.readiness.clear();
                    }
                    self.start_failed_abort(error, budget)
                }
            },
            StaticRoutePhase::AwaitingReadiness if self.expose == ExposeState::Cancelling => {
                self.cancel_readiness(cx, budget)
            }
            StaticRoutePhase::AwaitingReadiness => {
                match self.registration.server_mut().poll_readiness(
                    cx,
                    &mut self.route.state.route,
                    &mut self.route.state.readiness,
                    budget,
                ) {
                    Poll::Pending => progress(PendingWorkClass::RouteReadiness),
                    Poll::Ready(RouteReadinessOutcome::Ready(())) => {
                        self.route.state.readiness.clear();
                        if self.expose == ExposeState::Cancelling {
                            return self
                                .start_route_cleanup(CleanupOperation::AbortPreparedRoute, budget);
                        }
                        self.route.state.phase = StaticRoutePhase::Ready;
                        self.expose = ExposeState::Activating;
                        progress(PendingWorkClass::BindingInput)
                    }
                    Poll::Ready(RouteReadinessOutcome::Failed { error, .. }) => {
                        self.route.state.readiness.clear();
                        self.start_failed_abort(error, budget)
                    }
                }
            }
            StaticRoutePhase::Ready => match self
                .registration
                .server_mut()
                .start_activate(&mut self.route.state.route, budget)
            {
                StartStatus::Pending => {
                    self.route.state.phase = StaticRoutePhase::Activating;
                    progress(PendingWorkClass::BindingInput)
                }
                StartStatus::Ready(RouteActivationOutcome::Active(())) => {
                    self.route.state.phase = StaticRoutePhase::Active;
                    self.expose = ExposeState::Committing;
                    progress(PendingWorkClass::BindingInput)
                }
                StartStatus::Ready(RouteActivationOutcome::NotActivated { error, .. }) => {
                    self.start_failed_abort(error, budget)
                }
            },
            StaticRoutePhase::Activating if self.expose == ExposeState::Cancelling => {
                self.cancel_activate(cx, budget)
            }
            StaticRoutePhase::Activating => match self.registration.server_mut().poll_activate(
                cx,
                &mut self.route.state.route,
                budget,
            ) {
                Poll::Pending => progress(PendingWorkClass::BindingInput),
                Poll::Ready(RouteActivationOutcome::Active(())) => {
                    if self.expose == ExposeState::Cancelling {
                        return self.start_route_cleanup(CleanupOperation::ShutdownRoute, budget);
                    }
                    self.route.state.phase = StaticRoutePhase::Active;
                    self.expose = ExposeState::Committing;
                    progress(PendingWorkClass::BindingInput)
                }
                Poll::Ready(RouteActivationOutcome::NotActivated { error, .. }) => {
                    self.start_failed_abort(error, budget)
                }
            },
            StaticRoutePhase::Active => match self
                .registration
                .server_mut()
                .start_commit(&mut self.route.state.route, budget)
            {
                StartStatus::Pending => {
                    self.route.state.phase = StaticRoutePhase::Committing;
                    progress(PendingWorkClass::BindingInput)
                }
                StartStatus::Ready(RouteCommitOutcome::Committed(())) => {
                    self.route.state.phase = StaticRoutePhase::CommittedClosed;
                    progress(PendingWorkClass::BindingInput)
                }
                StartStatus::Ready(RouteCommitOutcome::NotCommitted { error, .. }) => {
                    self.start_failed_shutdown(error, budget)
                }
            },
            StaticRoutePhase::Committing if self.expose == ExposeState::Cancelling => {
                self.cancel_commit(cx, budget)
            }
            StaticRoutePhase::Committing => match self.registration.server_mut().poll_commit(
                cx,
                &mut self.route.state.route,
                budget,
            ) {
                Poll::Pending => progress(PendingWorkClass::BindingInput),
                Poll::Ready(RouteCommitOutcome::Committed(())) => {
                    if self.expose == ExposeState::Cancelling {
                        return self.start_route_cleanup(CleanupOperation::ShutdownRoute, budget);
                    }
                    self.route.state.phase = StaticRoutePhase::CommittedClosed;
                    progress(PendingWorkClass::BindingInput)
                }
                Poll::Ready(RouteCommitOutcome::NotCommitted { error, .. }) => {
                    self.start_failed_shutdown(error, budget)
                }
            },
            StaticRoutePhase::Serving => {
                let activation = self.activation.as_mut().expect("serving has authority");
                if !activation.published {
                    return self
                        .start_failed_shutdown_core(validation_error(self.thing_slot), budget);
                }
                let permit = match activation.authority.claim_route(&mut activation.lease) {
                    Ok(claim) => claim.into_permit(),
                    Err(_) => {
                        return self
                            .start_failed_shutdown_core(validation_error(self.thing_slot), budget);
                    }
                };
                match self.registration.server_mut().poll_accept(
                    cx,
                    &mut self.route.state.route,
                    permit,
                    budget,
                ) {
                    Poll::Pending => StepStatus::Idle,
                    Poll::Ready(Ok(RouteAcceptEvent::Request(request))) => {
                        self.accept_request(request, budget)
                    }
                    Poll::Ready(Ok(RouteAcceptEvent::OperationalError(_))) => {
                        progress(PendingWorkClass::BindingInput)
                    }
                    Poll::Ready(Ok(RouteAcceptEvent::Terminal(RouteTerminal::Failed {
                        error,
                        ..
                    }))) => self.start_failed_shutdown(error, budget),
                    Poll::Ready(Ok(RouteAcceptEvent::Terminal(RouteTerminal::Closed {
                        ..
                    }))) => self.start_failed_shutdown_core(
                        CoreError::Lifecycle(
                            ErrorContext::new(ErrorPhase::Binding, RetryClass::Never)
                                .with_thing(self.thing_slot),
                        ),
                        budget,
                    ),
                    Poll::Ready(Err(error)) => self.start_failed_shutdown_core(error, budget),
                }
            }
            StaticRoutePhase::Delivering if self.expose == ExposeState::Draining => {
                self.cancel_response(cx, budget)
            }
            StaticRoutePhase::Delivering => match self.registration.server_mut().poll_response(
                cx,
                &mut self.route.state.response,
                budget,
            ) {
                Poll::Pending => progress(PendingWorkClass::ResponseDelivery),
                Poll::Ready(outcome) => {
                    self.finish_response(BindingCallSettlement::Returned(outcome), budget)
                }
            },
            StaticRoutePhase::Aborting => match self.registration.server_mut().poll_abort(
                cx,
                &mut self.route.state.route,
                budget,
            ) {
                Poll::Pending => progress(PendingWorkClass::RouteCleanup),
                Poll::Ready(outcome) => self.retain_cleanup_outcome(outcome, budget),
            },
            StaticRoutePhase::Cleaning => match self.registration.server_mut().poll_shutdown(
                cx,
                &mut self.route.state.route,
                budget,
            ) {
                Poll::Pending => progress(PendingWorkClass::RouteCleanup),
                Poll::Ready(outcome) => self.retain_cleanup_outcome(outcome, budget),
            },
        }
    }
}

#[cfg(test)]
mod response_retirement_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{boxed::Box, vec};
    use clinkz_wot_core::binding::BindingRouteKey;
    use clinkz_wot_core::{
        BindingArtifact, BindingArtifactCompatibility, BindingArtifactFootprint,
        BindingArtifactIdentity, BindingConfigurationDigest, BindingGeneration, BindingId,
        CollisionDomainId, EndpointReservationKey, LogicalInteractionPlan,
        RouteReservationIdentity,
    };
    use clinkz_wot_foundation::Generation;

    fn next_generation() -> Generation {
        Generation::INITIAL.checked_next().expect("next generation")
    }

    fn thing_slot() -> ThingSlotId {
        ThingSlotId::new(SlotIndex::new(0), Generation::INITIAL)
    }

    fn plan_id() -> PlanId {
        PlanId::new(SlotIndex::new(0), Generation::INITIAL)
    }

    fn other_plan_id() -> PlanId {
        PlanId::new(SlotIndex::new(1), Generation::INITIAL)
    }

    fn plan_set_generation() -> PlanSetGeneration {
        PlanSetGeneration::new(Generation::INITIAL)
    }

    fn other_plan_set_generation() -> PlanSetGeneration {
        PlanSetGeneration::new(next_generation())
    }

    fn compatibility() -> BindingArtifactCompatibility {
        BindingArtifactCompatibility::new([0x81; 16])
    }

    fn configuration() -> BindingConfigurationDigest {
        BindingConfigurationDigest::new([0x82; 32])
    }

    fn reservation() -> RouteReservationIdentity {
        RouteReservationIdentity::new(
            CollisionDomainId::new([0x83; 16]),
            EndpointReservationKey::new([0x84; 32]),
        )
    }

    fn registration() -> BindingRegistrationIdentity {
        BindingRegistrationIdentity::new(
            BindingId::new(7),
            BindingGeneration::INITIAL,
            configuration(),
            compatibility(),
            0,
        )
    }

    fn identity(role: BindingArtifactRole) -> BindingArtifactIdentity {
        BindingArtifactIdentity::new(
            plan_set_generation(),
            plan_id(),
            registration().binding_id(),
            registration().binding_generation(),
            configuration(),
            compatibility(),
            role,
        )
    }

    fn route() -> BindingRouteKey {
        BindingRouteKey::new(
            registration().binding_id(),
            registration().binding_generation(),
            Generation::INITIAL,
            plan_set_generation(),
            plan_id(),
            reservation(),
        )
    }

    fn footprint() -> BindingLifetimeFootprint {
        BindingLifetimeFootprint::new(2, 128)
    }

    fn plan(id: PlanId) -> LogicalInteractionPlan {
        LogicalInteractionPlan::try_property_read(
            id,
            ThingId::from("urn:test:prepare-artifact"),
            Box::from("level"),
            0,
            Box::from("mock://tank/level"),
            None,
            None,
        )
        .expect("valid logical plan")
    }

    fn record(
        artifact_identity: BindingArtifactIdentity,
        logical_plan_id: PlanId,
        stored_reference: BindingArtifactRef,
        frozen_generation: PlanSetGeneration,
    ) -> CompiledPlanSetRecord<u8> {
        let artifact_footprint = BindingArtifactFootprint::new(1, 1);
        let artifact = if artifact_identity.role() == BindingArtifactRole::ProducerRoute {
            BindingArtifact::producer_route(
                artifact_identity.compatibility(),
                artifact_footprint,
                reservation(),
                17,
            )
        } else {
            BindingArtifact::new(artifact_identity.compatibility(), artifact_footprint, 17)
        };
        let envelope =
            BindingArtifactEnvelope::try_new(artifact_identity, artifact_footprint, artifact)
                .expect("admitted fixture artifact");
        let output = PlanBuildOutput::new(
            vec![plan(logical_plan_id)],
            vec![envelope],
            vec![stored_reference],
        );
        let mut record = CompiledPlanSetRecord::building();
        record.freeze(output, frozen_generation);
        record
    }

    fn base_record() -> CompiledPlanSetRecord<u8> {
        let artifact_identity = identity(BindingArtifactRole::ProducerRoute);
        record(
            artifact_identity,
            plan_id(),
            BindingArtifactRef::new(artifact_identity, SlotIndex::new(0)),
            plan_set_generation(),
        )
    }

    #[test]
    fn compiled_admission_counts_the_inline_native_payload_once() {
        use clinkz_wot_foundation::{GatewayDefaultV1, StaticResourceProfile};
        let record = base_record();
        let artifact = &record.output.as_ref().unwrap().artifacts()[0];
        let empty = || AdmissionReservations {
            charges: Vec::new(),
            call_cleanup: None,
            route_cleanup: None,
            compiled: false,
            handler: None,
            response_bytes: 0,
            deadline: Deadline::NONE,
        };
        let logical = 128;
        let outer = (core::mem::size_of::<PlanBuildOutput<u8>>()
            + core::mem::size_of::<BindingArtifactEnvelope<u8>>()
            + core::mem::size_of::<BindingArtifactRef>()) as u64;
        let expected = logical + outer;
        for kind in [
            ResourceKind::CompiledPlanBytesMax,
            ResourceKind::CompiledRuntimeBytesPerThingMax,
            ResourceKind::CompiledRuntimeBytesGlobalMax,
        ] {
            for accepted in [false, true] {
                let mut limits = GatewayDefaultV1::LIMITS.clone();
                assert!(limits.set(kind, Some(expected - u64::from(!accepted))));
                let mut admission = empty();
                let result = admission.reserve_compiled(&limits, thing_slot(), artifact, logical);
                assert_eq!(result.is_ok(), accepted, "{kind:?}");
                if let Err(CoreError::LimitExceeded {
                    resource,
                    requested,
                    ..
                }) = result
                {
                    assert_eq!(resource, kind);
                    assert_eq!(requested, Some(expected));
                }
            }
        }
    }

    fn prepare(reference: BindingArtifactRef, route: BindingRouteKey) -> PrepareInput {
        PrepareInput::new(route, reference, footprint())
    }

    fn base_prepare() -> PrepareInput {
        let artifact_identity = identity(BindingArtifactRole::ProducerRoute);
        prepare(
            BindingArtifactRef::new(artifact_identity, SlotIndex::new(0)),
            route(),
        )
    }

    fn assert_rejected(
        record: &CompiledPlanSetRecord<u8>,
        input: &PrepareInput,
        registration: BindingRegistrationIdentity,
    ) {
        assert!(
            record
                .resolve_prepare_artifact(input, registration, thing_slot(), footprint())
                .is_err()
        );
    }

    #[test]
    fn prepare_artifact_resolution_accepts_only_the_exact_frozen_envelope() {
        let record = base_record();
        let input = base_prepare();
        let envelope = record
            .resolve_prepare_artifact(&input, registration(), thing_slot(), footprint())
            .expect("exact frozen Producer-route envelope");
        assert_eq!(envelope.identity(), input.artifact().identity());
        assert_eq!(
            envelope.route_reservation(),
            Some(input.route().reservation())
        );
    }

    #[test]
    fn prepare_artifact_resolution_rejects_ref_route_and_registration_mutations() {
        let base_identity = identity(BindingArtifactRole::ProducerRoute);

        let bad_slot = prepare(
            BindingArtifactRef::new(base_identity, SlotIndex::new(1)),
            route(),
        );
        assert_rejected(&base_record(), &bad_slot, registration());

        let wrong_ref_identity = BindingArtifactIdentity::new(
            plan_set_generation(),
            plan_id(),
            registration().binding_id(),
            registration().binding_generation(),
            BindingConfigurationDigest::new([0x91; 32]),
            compatibility(),
            BindingArtifactRole::ProducerRoute,
        );
        let bad_ref = prepare(
            BindingArtifactRef::new(wrong_ref_identity, SlotIndex::new(0)),
            route(),
        );
        assert_rejected(&base_record(), &bad_ref, registration());

        let wrong_routes = [
            BindingRouteKey::new(
                BindingId::new(8),
                registration().binding_generation(),
                Generation::INITIAL,
                plan_set_generation(),
                plan_id(),
                reservation(),
            ),
            BindingRouteKey::new(
                registration().binding_id(),
                BindingGeneration::new(next_generation()),
                Generation::INITIAL,
                plan_set_generation(),
                plan_id(),
                reservation(),
            ),
            BindingRouteKey::new(
                registration().binding_id(),
                registration().binding_generation(),
                next_generation(),
                plan_set_generation(),
                plan_id(),
                reservation(),
            ),
            BindingRouteKey::new(
                registration().binding_id(),
                registration().binding_generation(),
                Generation::INITIAL,
                other_plan_set_generation(),
                plan_id(),
                reservation(),
            ),
            BindingRouteKey::new(
                registration().binding_id(),
                registration().binding_generation(),
                Generation::INITIAL,
                plan_set_generation(),
                other_plan_id(),
                reservation(),
            ),
            BindingRouteKey::new(
                registration().binding_id(),
                registration().binding_generation(),
                Generation::INITIAL,
                plan_set_generation(),
                plan_id(),
                RouteReservationIdentity::new(
                    CollisionDomainId::new([0x92; 16]),
                    EndpointReservationKey::new([0x93; 32]),
                ),
            ),
        ];
        for wrong_route in wrong_routes {
            let bad_route = prepare(
                BindingArtifactRef::new(base_identity, SlotIndex::new(0)),
                wrong_route,
            );
            assert_rejected(&base_record(), &bad_route, registration());
        }

        let wrong_registrations = [
            BindingRegistrationIdentity::new(
                BindingId::new(8),
                registration().binding_generation(),
                configuration(),
                compatibility(),
                0,
            ),
            BindingRegistrationIdentity::new(
                registration().binding_id(),
                BindingGeneration::new(next_generation()),
                configuration(),
                compatibility(),
                0,
            ),
            BindingRegistrationIdentity::new(
                registration().binding_id(),
                registration().binding_generation(),
                BindingConfigurationDigest::new([0x94; 32]),
                compatibility(),
                0,
            ),
            BindingRegistrationIdentity::new(
                registration().binding_id(),
                registration().binding_generation(),
                configuration(),
                BindingArtifactCompatibility::new([0x95; 16]),
                0,
            ),
        ];
        for wrong_registration in wrong_registrations {
            assert_rejected(&base_record(), &base_prepare(), wrong_registration);
        }
    }

    #[test]
    fn prepare_artifact_resolution_rejects_plan_lease_role_and_footprint_mutations() {
        let base_identity = identity(BindingArtifactRole::ProducerRoute);
        let stored_reference = BindingArtifactRef::new(base_identity, SlotIndex::new(0));
        let wrong_plan = record(
            base_identity,
            other_plan_id(),
            stored_reference,
            plan_set_generation(),
        );
        assert_rejected(&wrong_plan, &base_prepare(), registration());

        let wrong_lease = record(
            base_identity,
            plan_id(),
            stored_reference,
            other_plan_set_generation(),
        );
        assert_rejected(&wrong_lease, &base_prepare(), registration());

        let wrong_role_identity = identity(BindingArtifactRole::ConsumerCall);
        let wrong_role = record(
            wrong_role_identity,
            plan_id(),
            BindingArtifactRef::new(wrong_role_identity, SlotIndex::new(0)),
            plan_set_generation(),
        );
        let wrong_role_prepare = prepare(
            BindingArtifactRef::new(wrong_role_identity, SlotIndex::new(0)),
            route(),
        );
        assert_rejected(&wrong_role, &wrong_role_prepare, registration());

        let wrong_footprint = PrepareInput::new(
            route(),
            stored_reference,
            BindingLifetimeFootprint::new(3, 129),
        );
        assert_rejected(&base_record(), &wrong_footprint, registration());
    }
}

use clinkz_wot_planning::PrepareServerBinding;
