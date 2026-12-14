//! Deterministic external Property Read binding used by the aggregate architecture proof.

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

use alloc::{
    boxed::Box,
    rc::{Rc, Weak as RcWeak},
    sync::Arc,
};
use core::{
    cell::RefCell,
    sync::atomic::{AtomicU32, Ordering},
    task::{Context, Poll},
};

use clinkz_wot_core::{
    AffordanceTarget, BindingArtifact, BindingArtifactCompatibility, BindingArtifactEnvelope,
    BindingArtifactFootprint, BindingArtifactRole, BindingCallSettlement,
    BindingCancellationDisposition, BindingConfigurationDigest, BindingDeliveryOutcome,
    BindingGeneration, BindingId, BindingIngressLimits, BindingIngressPolicy,
    BindingInputRejection, BindingLifetimeFootprint, BindingOperationalError,
    BindingRegistrationIdentity, BindingResourceDeclarations, BindingStateLayout,
    BindingStatusPolicy, CleanupOperation, CleanupPhaseContext, CollisionDomainId, CoreError,
    CorrelationId, EndpointReservationKey, ErrorContext, ErrorPhase, InteractionInput,
    NoCleanupSuccessor, PollServerBinding, PrepareInput, RetryClass, RouteActivationOutcome,
    RouteActivationPermit, RouteCleanupOutcome, RouteCommitOutcome, RouteInboundRequest,
    RouteInboundResponse, RoutePreparationVisibility, RoutePrepareOutcome, RouteReadinessOutcome,
    RouteReadinessSlot, RouteReservationIdentity, RouteTerminal, ServerResponseSlot,
    ServerRouteSlot, StartStatus,
};
use clinkz_wot_foundation::{WorkBudget, WorkClass};
use clinkz_wot_planning::{binding_compiler::*, binding_registration::*};

const FIXTURE_INGRESS_ITEMS: u32 = 1;
const FIXTURE_INGRESS_BYTES: u64 = 1_024;

/// Returns the exact one-route ingress declaration enforced by both aggregate cells.
pub const fn fixture_ingress_policy() -> BindingIngressPolicy {
    let limits = BindingIngressLimits::new(FIXTURE_INGRESS_ITEMS, FIXTURE_INGRESS_BYTES);
    BindingIngressPolicy::new(RoutePreparationVisibility::Hidden, limits, limits, limits)
}

fn ingress_retained_bytes(name: &str, input: &InteractionInput) -> Option<u64> {
    let mut bytes = core::mem::size_of::<(Box<str>, InteractionInput)>() as u64;
    let mut add = |len: usize| {
        bytes = bytes.checked_add(u64::try_from(len).ok()?)?;
        Some(())
    };
    add(name.len())?;
    if let Some(payload) = input.data.as_ref() {
        add(payload.body.len())?;
        add(payload.content_type.len())?;
        if let Some(coding) = payload.content_coding.as_ref() {
            add(coding.len())?;
        }
    }
    for (key, value) in &input.uri_variables {
        add(key.len())?;
        add(value.len())?;
    }
    if let Some(principal) = input.principal.as_ref() {
        add(principal.id.as_str().len())?;
        for scope in &principal.scopes {
            add(scope.len())?;
        }
    }
    if let Some(accept) = input.accept.as_ref() {
        add(accept.preferred.as_str().len())?;
        if let Some(alternatives) = accept.alternatives.as_ref() {
            for media_type in alternatives {
                add(media_type.as_str().len())?;
            }
        }
    }
    Some(bytes)
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct IngressUsage {
    items: u32,
    bytes: u64,
}

#[derive(Debug)]
struct IngressAccounting {
    limits: [BindingIngressLimits; 3],
    used: [IngressUsage; 3],
}

impl IngressAccounting {
    fn new(policy: BindingIngressPolicy) -> Self {
        Self {
            limits: [policy.per_route(), policy.per_binding(), policy.global()],
            used: [IngressUsage::default(); 3],
        }
    }

    fn try_admit(&mut self, bytes: u64) -> bool {
        let mut next = self.used;
        for (usage, limit) in next.iter_mut().zip(self.limits) {
            let Some(items) = usage.items.checked_add(1) else {
                return false;
            };
            let Some(retained_bytes) = usage.bytes.checked_add(bytes) else {
                return false;
            };
            if items > limit.items() || retained_bytes > limit.bytes() {
                return false;
            }
            usage.items = items;
            usage.bytes = retained_bytes;
        }
        self.used = next;
        true
    }

    fn release(&mut self, bytes: u64) {
        for usage in &mut self.used {
            usage.items = usage
                .items
                .checked_sub(1)
                .expect("ingress item released without admission");
            usage.bytes = usage
                .bytes
                .checked_sub(bytes)
                .expect("ingress bytes released without admission");
        }
    }

    fn usage(&self) -> [(u32, u64); 3] {
        self.used.map(|usage| (usage.items, usage.bytes))
    }
}

fn validate_live_response_identity(
    response: RouteInboundResponse,
    expected: Option<(clinkz_wot_core::binding::BindingRouteKey, CorrelationId)>,
) -> Result<RouteInboundResponse, BindingInputRejection<RouteInboundResponse>> {
    let route = *response.opportunity().route();
    let correlation = response.opportunity().correlation();
    if expected != Some((route, correlation)) {
        return Err(BindingInputRejection::new(
            response,
            BindingOperationalError::for_route(
                route,
                CoreError::Binding(ErrorContext::new(ErrorPhase::Delivery, RetryClass::Never)),
            ),
        ));
    }
    Ok(response)
}

/// Protocol-edge observation of one terminal response delivery.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeliveredResponseEvidence {
    correlation: CorrelationId,
    payload: Option<Box<[u8]>>,
    media_type: Option<Box<str>>,
    error: Option<CoreError>,
}

impl DeliveredResponseEvidence {
    fn from_response(response: &RouteInboundResponse) -> Self {
        let (payload, media_type) = response
            .result()
            .ok()
            .and_then(|output| output.data())
            .map(|payload| {
                (
                    Some(Box::from(payload.body.as_ref())),
                    Some(Box::from(payload.content_type.as_str())),
                )
            })
            .unwrap_or((None, None));
        Self {
            correlation: response.opportunity().correlation(),
            payload,
            media_type,
            error: response.result().err().cloned(),
        }
    }

    /// Returns the binding-owned request/response correlation token.
    pub const fn correlation(&self) -> CorrelationId {
        self.correlation
    }

    /// Returns the delivered application bytes for a successful response.
    pub fn payload(&self) -> Option<&[u8]> {
        self.payload.as_deref()
    }

    /// Returns the delivered payload media type for a successful response.
    pub fn media_type(&self) -> Option<&str> {
        self.media_type.as_deref()
    }

    /// Returns whether Core sealed an invalid nominal success into validation failure.
    pub const fn is_validation_failure(&self) -> bool {
        matches!(self.error, Some(CoreError::Validation(_)))
    }

    pub const fn error(&self) -> Option<&CoreError> {
        self.error.as_ref()
    }
}

/// Pure compiler cursor authored outside the engine workspace.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MockCompilerCursor(bool);

/// Immutable mock protocol route data.
#[derive(Debug)]
pub struct MockArtifact {
    variant: MockArtifactVariant,
    drop_probe: Option<Arc<AtomicU32>>,
}

#[derive(Debug)]
enum MockArtifactVariant {
    Target(Box<str>),
    UnsupportedVariant,
}

impl MockArtifact {
    /// Borrows the compiler-produced protocol target when this server owns the variant.
    pub fn target(&self) -> Option<&str> {
        match &self.variant {
            MockArtifactVariant::Target(target) => Some(target),
            MockArtifactVariant::UnsupportedVariant => None,
        }
    }

    /// Creates the deliberately unsupported application-static test variant.
    pub fn unsupported_variant() -> Self {
        Self {
            variant: MockArtifactVariant::UnsupportedVariant,
            drop_probe: None,
        }
    }
}

impl Drop for MockArtifact {
    fn drop(&mut self) {
        if let Some(counter) = &self.drop_probe {
            counter.fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// Compiler paired with the mock server implementation.
#[derive(Clone)]
pub struct MockCompiler {
    compatibility: BindingArtifactCompatibility,
    artifact_drops: Option<Arc<AtomicU32>>,
}

impl MockCompiler {
    /// Creates the compiler for one stable execution compatibility identity.
    pub const fn new(compatibility: BindingArtifactCompatibility) -> Self {
        Self {
            compatibility,
            artifact_drops: None,
        }
    }

    fn with_artifact_drop_probe(
        compatibility: BindingArtifactCompatibility,
        artifact_drops: Arc<AtomicU32>,
    ) -> Self {
        Self {
            compatibility,
            artifact_drops: Some(artifact_drops),
        }
    }

    fn route_reservation(&self, input: &BindingCompilerInput<'_>) -> RouteReservationIdentity {
        let mut endpoint = *input.candidate().configuration().as_bytes();
        for (index, byte) in input.resolved_target().as_bytes().iter().enumerate() {
            let slot = index % endpoint.len();
            endpoint[slot] = endpoint[slot]
                .wrapping_add(*byte)
                .rotate_left((index % 8) as u32);
        }
        RouteReservationIdentity::new(
            CollisionDomainId::new(*self.compatibility.as_bytes()),
            EndpointReservationKey::new(endpoint),
        )
    }
}

impl BindingCompilerExtension for MockCompiler {
    type Cursor = MockCompilerCursor;
    type Artifact = MockArtifact;

    fn compatibility(&self) -> BindingArtifactCompatibility {
        self.compatibility
    }

    fn bounds(
        &self,
        input: &BindingCompilerInput<'_>,
    ) -> clinkz_wot_core::CoreResult<BindingCompilerBounds> {
        Ok(BindingCompilerBounds::new(
            BindingArtifactFootprint::new(
                1,
                (core::mem::size_of::<MockArtifact>() + input.resolved_target().len()) as u64,
            ),
            core::mem::size_of::<MockCompilerCursor>() as u64,
            0,
            1,
        ))
    }

    fn start(
        &self,
        _input: &BindingCompilerInput<'_>,
    ) -> clinkz_wot_core::CoreResult<Self::Cursor> {
        Ok(MockCompilerCursor(false))
    }

    fn step(
        &self,
        input: &BindingCompilerInput<'_>,
        cursor: Self::Cursor,
        budget: &mut WorkBudget,
    ) -> BindingCompilerStep<Self::Cursor, Self::Artifact> {
        if budget.consume(WorkClass::BindingPolls, 1).is_err() {
            return BindingCompilerStep::Pending(cursor);
        }
        let target: Box<str> = input.resolved_target().into();
        let footprint = BindingArtifactFootprint::new(
            1,
            (core::mem::size_of::<MockArtifact>() + target.len()) as u64,
        );
        let payload = MockArtifact {
            variant: MockArtifactVariant::Target(target),
            drop_probe: self.artifact_drops.as_ref().map(Arc::clone),
        };
        let artifact = if input.role() == BindingArtifactRole::ProducerRoute {
            BindingArtifact::producer_route(
                self.compatibility,
                footprint,
                self.route_reservation(input),
                payload,
            )
        } else {
            BindingArtifact::new(self.compatibility, footprint, payload)
        };
        BindingCompilerStep::Complete(artifact)
    }

    fn abort(&self, _cursor: Self::Cursor) {}
}

#[derive(Debug)]
struct StaticRouteIo {
    route: clinkz_wot_core::binding::BindingRouteKey,
    accounting: IngressAccounting,
    queued: Option<(Box<str>, InteractionInput)>,
    retained_ingress_bytes: Option<u64>,
    next_correlation: u64,
    in_flight: Option<CorrelationId>,
    closed: bool,
}

impl StaticRouteIo {
    fn new(route: clinkz_wot_core::binding::BindingRouteKey) -> Self {
        Self {
            route,
            accounting: IngressAccounting::new(fixture_ingress_policy()),
            queued: None,
            retained_ingress_bytes: None,
            next_correlation: 1,
            in_flight: None,
            closed: false,
        }
    }

    fn enqueue(&mut self, name: &str, input: InteractionInput) -> Result<(), InteractionInput> {
        let Some(bytes) = ingress_retained_bytes(name, &input) else {
            return Err(input);
        };
        if self.closed
            || self.queued.is_some()
            || self.in_flight.is_some()
            || self.retained_ingress_bytes.is_some()
            || bytes > FIXTURE_INGRESS_BYTES
            || !self.accounting.try_admit(bytes)
        {
            return Err(input);
        }
        self.queued = Some((Box::from(name), input));
        self.retained_ingress_bytes = Some(bytes);
        Ok(())
    }

    fn accept(&mut self) -> Option<((Box<str>, InteractionInput), CorrelationId)> {
        let request = self.queued.take()?;
        let correlation = CorrelationId::new(self.next_correlation);
        self.next_correlation = self.next_correlation.checked_add(1).unwrap_or(0);
        if self.next_correlation == 0 {
            self.queued = Some(request);
            return None;
        }
        self.in_flight = Some(correlation);
        Some((request, correlation))
    }

    fn settle(&mut self, expected: CorrelationId) -> bool {
        if self.in_flight != Some(expected) {
            return false;
        }
        self.in_flight = None;
        let bytes = self
            .retained_ingress_bytes
            .take()
            .expect("live correlation retains its ingress byte charge");
        self.accounting.release(bytes);
        true
    }

    fn close(&mut self) {
        self.queued = None;
        if let Some(bytes) = self.retained_ingress_bytes.take() {
            self.accounting.release(bytes);
        }
        self.in_flight = None;
        self.closed = true;
    }
}

/// Protocol state retained in one caller-owned route slot.
#[derive(Debug)]
pub struct MockRouteState {
    phase: u8,
    target: Box<str>,
    io: Rc<RefCell<StaticRouteIo>>,
}

/// Externally visible readiness state; zero means ready.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MockReadinessState {
    remaining_polls: u8,
}

/// One response delivery cursor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MockResponseState {
    accepted: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(usize)]
pub enum MockLifecyclePhase {
    Prepare,
    Readiness,
    Activate,
    Commit,
    ResponseDelivery,
    Abort,
    Shutdown,
    CleanupCallCancellation,
}

const MOCK_PHASE_COUNT: usize = 8;

struct StaticProbeState {
    ingress: Option<RcWeak<RefCell<StaticRouteIo>>>,
    delivered: u32,
    delivered_validation_errors: u32,
    response_settlements: u32,
    routes: u32,
    in_flight: u32,
    in_flight_identity: Option<(clinkz_wot_core::binding::BindingRouteKey, CorrelationId)>,
    last_accepted_correlation: Option<CorrelationId>,
    delivered_response: Option<DeliveredResponseEvidence>,
    retired_correlation: Option<CorrelationId>,
    next_response: StartStatus<BindingDeliveryOutcome>,
    cancel_response_error: Option<CoreError>,
    cancel_response_settlement: Option<BindingCallSettlement<BindingDeliveryOutcome>>,
    acknowledge_response_error: Option<CoreError>,
    cleanup: u32,
    aborts: u32,
    carrier_checks: u32,
    preparation_side_effects: u32,
    lifecycle_starts: [u32; MOCK_PHASE_COUNT],
    lifecycle_cancellations: [u32; MOCK_PHASE_COUNT],
    closed: bool,
    prepared_target: Option<Box<str>>,
}

impl Default for StaticProbeState {
    fn default() -> Self {
        Self {
            ingress: None,
            delivered: 0,
            delivered_validation_errors: 0,
            response_settlements: 0,
            routes: 0,
            in_flight: 0,
            in_flight_identity: None,
            last_accepted_correlation: None,
            delivered_response: None,
            retired_correlation: None,
            next_response: StartStatus::Ready(BindingDeliveryOutcome::Delivered),
            cancel_response_error: None,
            cancel_response_settlement: None,
            acknowledge_response_error: None,
            cleanup: 0,
            aborts: 0,
            carrier_checks: 0,
            preparation_side_effects: 0,
            lifecycle_starts: [0; MOCK_PHASE_COUNT],
            lifecycle_cancellations: [0; MOCK_PHASE_COUNT],
            closed: false,
            prepared_target: None,
        }
    }
}

impl StaticProbeState {
    fn settle_correlation(&mut self, correlation: CorrelationId) {
        assert_eq!(self.in_flight, 1);
        assert_eq!(self.in_flight_identity.take().unwrap().1, correlation);
        self.in_flight = 0;
        self.response_settlements += 1;
    }

    fn retire_correlation(&mut self, correlation: CorrelationId) {
        self.settle_correlation(correlation);
        self.retired_correlation = Some(correlation);
    }
}

/// Deterministic no-default protocol I/O visible to the Servient runner.
#[derive(Clone)]
pub struct StaticPropertyReadProbe {
    state: Rc<RefCell<StaticProbeState>>,
    artifact_drops: Arc<AtomicU32>,
}

impl StaticPropertyReadProbe {
    pub fn enqueue_property_read(&self, name: &str, input: InteractionInput) {
        let ingress = self
            .state
            .borrow()
            .ingress
            .as_ref()
            .and_then(RcWeak::upgrade)
            .expect("caller-owned route ingress is not prepared");
        ingress
            .borrow_mut()
            .enqueue(name, input)
            .expect("mock ingress item/byte capacity is exhausted");
    }

    pub fn delivered_responses(&self) -> u32 {
        self.state.borrow().delivered
    }

    /// Returns Core-sealed validation failures accepted for delivery.
    pub fn delivered_validation_errors(&self) -> u32 {
        self.state.borrow().delivered_validation_errors
    }

    /// Returns terminal response-delivery settlements.
    pub fn response_settlements(&self) -> u32 {
        self.state.borrow().response_settlements
    }

    /// Returns the correlation allocated for the accepted request.
    pub fn last_accepted_correlation(&self) -> Option<CorrelationId> {
        self.state.borrow().last_accepted_correlation
    }

    /// Returns the protocol-edge observation of the delivered response.
    pub fn delivered_response(&self) -> Option<DeliveredResponseEvidence> {
        self.state.borrow().delivered_response.clone()
    }

    pub fn retired_correlation(&self) -> Option<CorrelationId> {
        self.state.borrow().retired_correlation
    }

    pub fn defer_next_response(&self) {
        self.state.borrow_mut().next_response = StartStatus::Pending;
    }

    /// Completes the next response without occupying the delivery slot.
    pub fn set_synchronous_response(
        &self,
        outcome: BindingDeliveryOutcome,
        acknowledgement_error: Option<CoreError>,
    ) {
        let mut state = self.state.borrow_mut();
        state.next_response = StartStatus::Ready(outcome);
        state.acknowledge_response_error = acknowledgement_error;
    }

    /// Supplies the next cancellation settlement and optional one-shot callback failures.
    pub fn set_response_retirement(
        &self,
        poll_error: Option<CoreError>,
        settlement: BindingCallSettlement<BindingDeliveryOutcome>,
        acknowledgement_error: Option<CoreError>,
    ) {
        let mut state = self.state.borrow_mut();
        state.cancel_response_error = poll_error;
        state.cancel_response_settlement = Some(settlement);
        state.acknowledge_response_error = acknowledgement_error;
    }

    pub fn outstanding_counts(&self) -> (u32, u32, u32, u32) {
        let state = self.state.borrow();
        let queued = state
            .ingress
            .as_ref()
            .and_then(RcWeak::upgrade)
            .is_some_and(|io| io.borrow().queued.is_some());
        (
            state.routes,
            u32::from(queued),
            state.in_flight,
            state.cleanup,
        )
    }

    pub fn ingress_usage(&self) -> [(u32, u64); 3] {
        self.state
            .borrow()
            .ingress
            .as_ref()
            .and_then(RcWeak::upgrade)
            .map_or([(0, 0); 3], |io| io.borrow().accounting.usage())
    }

    pub fn aborted_routes(&self) -> u32 {
        self.state.borrow().aborts
    }

    pub fn prepared_target(&self) -> Option<Box<str>> {
        self.state.borrow().prepared_target.clone()
    }

    pub fn artifact_drops(&self) -> u32 {
        self.artifact_drops.load(Ordering::SeqCst)
    }

    /// Returns successful production-carrier checks performed before route mutation.
    pub fn carrier_checks(&self) -> u32 {
        self.state.borrow().carrier_checks
    }

    /// Returns binding preparation side effects observed by the protocol fixture.
    pub fn preparation_side_effects(&self) -> u32 {
        self.state.borrow().preparation_side_effects
    }

    pub fn lifecycle_starts(&self, phase: MockLifecyclePhase) -> u32 {
        self.state.borrow().lifecycle_starts[phase as usize]
    }

    pub fn lifecycle_cancellations(&self, phase: MockLifecyclePhase) -> u32 {
        self.state.borrow().lifecycle_cancellations[phase as usize]
    }

    pub fn poll_after_close(&self, _cx: &mut Context<'_>) -> Poll<bool> {
        if self.state.borrow().closed {
            Poll::Ready(false)
        } else {
            Poll::Pending
        }
    }
}

/// Third-party manual-progress server with no TD, handler, or Servient access.
pub struct ManualMockBinding {
    compatibility: BindingArtifactCompatibility,
    external_readiness_polls: u8,
    fail_readiness: bool,
    probe: Option<Rc<RefCell<StaticProbeState>>>,
    route_io: Option<RcWeak<RefCell<StaticRouteIo>>>,
}

impl ManualMockBinding {
    /// Creates either an immediate or externally-ready mock binding.
    pub const fn new(
        compatibility: BindingArtifactCompatibility,
        external_readiness_polls: u8,
    ) -> Self {
        Self {
            compatibility,
            external_readiness_polls,
            fail_readiness: false,
            probe: None,
            route_io: None,
        }
    }

    fn with_probe(
        compatibility: BindingArtifactCompatibility,
        probe: Rc<RefCell<StaticProbeState>>,
        fail_readiness: bool,
    ) -> Self {
        Self {
            compatibility,
            external_readiness_polls: 0,
            fail_readiness,
            probe: Some(probe),
            route_io: None,
        }
    }

    fn complete_shutdown(&self, route: &mut ServerRouteSlot<MockRouteState>) {
        let mut io = route.state_mut().io.borrow_mut();
        let unreplied = io.in_flight;
        io.close();
        if let Some(probe) = &self.probe {
            let mut state = probe.borrow_mut();
            if let Some(correlation) = unreplied {
                state.retire_correlation(correlation);
            }
            state.routes = 0;
            state.cleanup = 0;
            state.closed = true;
        }
    }

    fn route_io(&self) -> Rc<RefCell<StaticRouteIo>> {
        self.route_io
            .as_ref()
            .and_then(RcWeak::upgrade)
            .expect("response retains its caller-owned route state")
    }

    fn complete_response(&self, response: &RouteInboundResponse, delivered: bool) {
        if let Some(probe) = &self.probe {
            let correlation = response.opportunity().correlation();
            assert!(self.route_io().borrow_mut().settle(correlation));
            let mut state = probe.borrow_mut();
            if delivered {
                state.settle_correlation(correlation);
                let evidence = DeliveredResponseEvidence::from_response(response);
                state.delivered += 1;
                state.delivered_validation_errors += u32::from(evidence.is_validation_failure());
                assert!(state.delivered_response.replace(evidence).is_none());
            } else {
                state.retire_correlation(correlation);
            }
        }
    }
}

impl clinkz_wot_planning::PrepareServerBinding for ManualMockBinding {
    type Compiler = MockCompiler;
}
impl PollServerBinding for ManualMockBinding {
    type Artifact = <MockCompiler as clinkz_wot_planning::BindingCompilerExtension>::Artifact;
    type RouteState = MockRouteState;
    type ReadinessState = MockReadinessState;
    type ResponseState = MockResponseState;

    fn artifact_compatibility(&self) -> BindingArtifactCompatibility {
        self.compatibility
    }

    fn route_state_layout(&self) -> BindingStateLayout {
        BindingStateLayout::of::<MockRouteState>(BindingLifetimeFootprint::new(2, 128))
    }

    fn readiness_state_layout(&self) -> BindingStateLayout {
        BindingStateLayout::of::<MockReadinessState>(BindingLifetimeFootprint::new(1, 1))
    }

    fn response_state_layout(&self) -> BindingStateLayout {
        BindingStateLayout::of::<MockResponseState>(BindingLifetimeFootprint::new(1, 1))
    }

    fn start_prepare(
        &mut self,
        input: PrepareInput,
        artifact: &BindingArtifactEnvelope<MockArtifact>,
        route: &mut ServerRouteSlot<Self::RouteState>,
        _budget: &mut WorkBudget,
    ) -> Result<
        clinkz_wot_core::StartStatus<RoutePrepareOutcome<()>>,
        BindingInputRejection<PrepareInput>,
    > {
        let Some(target) = artifact.artifact().payload().target() else {
            let error = artifact_input_error(*input.route());
            return Err(BindingInputRejection::new(input, error));
        };
        if input.artifact().identity() != artifact.identity()
            || artifact.route_reservation() != Some(input.route().reservation())
        {
            let error = artifact_input_error(*input.route());
            return Err(BindingInputRejection::new(input, error));
        }
        if let Some(probe) = &self.probe {
            let mut probe = probe.borrow_mut();
            probe.carrier_checks += 1;
            probe.lifecycle_starts[MockLifecyclePhase::Prepare as usize] += 1;
        }
        let io = Rc::new(RefCell::new(StaticRouteIo::new(*input.route())));
        self.route_io = Some(Rc::downgrade(&io));
        route.initialize(
            input,
            MockRouteState {
                phase: 0,
                target: Box::from(target),
                io,
            },
        );
        if let Some(probe) = &self.probe {
            probe.borrow_mut().ingress = self.route_io.clone();
        }
        if let Some(probe) = &self.probe {
            probe.borrow_mut().preparation_side_effects += 1;
        }
        if self.probe.is_some() {
            Ok(clinkz_wot_core::StartStatus::Pending)
        } else {
            route.state_mut().phase = 1;
            Ok(clinkz_wot_core::StartStatus::Ready(
                RoutePrepareOutcome::Prepared(()),
            ))
        }
    }

    fn poll_prepare(
        &mut self,
        _cx: &mut Context<'_>,
        route: &mut ServerRouteSlot<Self::RouteState>,
        _budget: &mut WorkBudget,
    ) -> Poll<RoutePrepareOutcome<()>> {
        let state = route.state_mut();
        state.phase = 1;
        if let Some(probe) = &self.probe {
            let mut probe = probe.borrow_mut();
            assert_eq!(probe.routes, 0);
            probe.prepared_target = Some(state.target.clone());
            probe.routes = 1;
        }
        Poll::Ready(RoutePrepareOutcome::Prepared(()))
    }

    fn poll_cancel_prepare(
        &mut self,
        _cx: &mut Context<'_>,
        _cleanup: &CleanupPhaseContext,
        _route: &mut ServerRouteSlot<Self::RouteState>,
        _budget: &mut WorkBudget,
    ) -> Poll<clinkz_wot_core::CoreResult<BindingCallSettlement<RoutePrepareOutcome<()>, ()>>> {
        if let Some(probe) = &self.probe {
            probe.borrow_mut().lifecycle_cancellations[MockLifecyclePhase::Prepare as usize] += 1;
        }
        Poll::Ready(Ok(cancelled()))
    }

    fn start_readiness(
        &mut self,
        route: &mut ServerRouteSlot<Self::RouteState>,
        readiness: &mut RouteReadinessSlot<Self::ReadinessState>,
        _budget: &mut WorkBudget,
    ) -> clinkz_wot_core::StartStatus<RouteReadinessOutcome<()>> {
        readiness.initialize_state(MockReadinessState {
            remaining_polls: self
                .external_readiness_polls
                .max(u8::from(self.probe.is_some())),
        });
        if let Some(probe) = &self.probe {
            probe.borrow_mut().lifecycle_starts[MockLifecyclePhase::Readiness as usize] += 1;
        }
        if self.fail_readiness {
            self.fail_readiness = false;
            return clinkz_wot_core::StartStatus::Ready(RouteReadinessOutcome::Failed {
                guard: (),
                error: BindingOperationalError::for_route(
                    *route.input().route(),
                    CoreError::Binding(ErrorContext::new(ErrorPhase::Readiness, RetryClass::Never)),
                ),
            });
        }
        if self.external_readiness_polls == 0 && self.probe.is_none() {
            clinkz_wot_core::StartStatus::Ready(RouteReadinessOutcome::Ready(()))
        } else {
            clinkz_wot_core::StartStatus::Pending
        }
    }

    fn poll_readiness(
        &mut self,
        _cx: &mut Context<'_>,
        _route: &mut ServerRouteSlot<Self::RouteState>,
        readiness: &mut RouteReadinessSlot<Self::ReadinessState>,
        _budget: &mut WorkBudget,
    ) -> Poll<RouteReadinessOutcome<()>> {
        let state = readiness.state_mut();
        state.remaining_polls -= 1;
        if state.remaining_polls == 0 {
            Poll::Ready(RouteReadinessOutcome::Ready(()))
        } else {
            Poll::Pending
        }
    }

    fn poll_cancel_readiness(
        &mut self,
        _cx: &mut Context<'_>,
        _cleanup: &CleanupPhaseContext,
        _route: &mut ServerRouteSlot<Self::RouteState>,
        _readiness: &mut RouteReadinessSlot<Self::ReadinessState>,
        _budget: &mut WorkBudget,
    ) -> Poll<clinkz_wot_core::CoreResult<BindingCallSettlement<RouteReadinessOutcome<()>, ()>>>
    {
        if let Some(probe) = &self.probe {
            probe.borrow_mut().lifecycle_cancellations[MockLifecyclePhase::Readiness as usize] += 1;
        }
        Poll::Ready(Ok(cancelled()))
    }

    fn start_activate(
        &mut self,
        route: &mut ServerRouteSlot<Self::RouteState>,
        _budget: &mut WorkBudget,
    ) -> clinkz_wot_core::StartStatus<RouteActivationOutcome<(), ()>> {
        route.state_mut().phase = 2;
        if let Some(probe) = &self.probe {
            probe.borrow_mut().lifecycle_starts[MockLifecyclePhase::Activate as usize] += 1;
            clinkz_wot_core::StartStatus::Pending
        } else {
            clinkz_wot_core::StartStatus::Ready(RouteActivationOutcome::Active(()))
        }
    }

    fn poll_activate(
        &mut self,
        _cx: &mut Context<'_>,
        _route: &mut ServerRouteSlot<Self::RouteState>,
        _budget: &mut WorkBudget,
    ) -> Poll<RouteActivationOutcome<(), ()>> {
        Poll::Ready(RouteActivationOutcome::Active(()))
    }

    fn poll_cancel_activate(
        &mut self,
        _cx: &mut Context<'_>,
        _cleanup: &CleanupPhaseContext,
        _route: &mut ServerRouteSlot<Self::RouteState>,
        _budget: &mut WorkBudget,
    ) -> Poll<clinkz_wot_core::CoreResult<BindingCallSettlement<RouteActivationOutcome<(), ()>, ()>>>
    {
        if let Some(probe) = &self.probe {
            probe.borrow_mut().lifecycle_cancellations[MockLifecyclePhase::Activate as usize] += 1;
        }
        Poll::Ready(Ok(cancelled()))
    }

    fn start_commit(
        &mut self,
        route: &mut ServerRouteSlot<Self::RouteState>,
        _budget: &mut WorkBudget,
    ) -> clinkz_wot_core::StartStatus<RouteCommitOutcome<(), ()>> {
        route.state_mut().phase = 3;
        if let Some(probe) = &self.probe {
            probe.borrow_mut().lifecycle_starts[MockLifecyclePhase::Commit as usize] += 1;
            clinkz_wot_core::StartStatus::Pending
        } else {
            clinkz_wot_core::StartStatus::Ready(RouteCommitOutcome::Committed(()))
        }
    }

    fn poll_commit(
        &mut self,
        _cx: &mut Context<'_>,
        _route: &mut ServerRouteSlot<Self::RouteState>,
        _budget: &mut WorkBudget,
    ) -> Poll<RouteCommitOutcome<(), ()>> {
        Poll::Ready(RouteCommitOutcome::Committed(()))
    }

    fn poll_cancel_commit(
        &mut self,
        _cx: &mut Context<'_>,
        _cleanup: &CleanupPhaseContext,
        _route: &mut ServerRouteSlot<Self::RouteState>,
        _budget: &mut WorkBudget,
    ) -> Poll<clinkz_wot_core::CoreResult<BindingCallSettlement<RouteCommitOutcome<(), ()>, ()>>>
    {
        if let Some(probe) = &self.probe {
            probe.borrow_mut().lifecycle_cancellations[MockLifecyclePhase::Commit as usize] += 1;
        }
        Poll::Ready(Ok(cancelled()))
    }

    fn poll_accept(
        &mut self,
        _cx: &mut Context<'_>,
        route: &mut ServerRouteSlot<Self::RouteState>,
        permit: RouteActivationPermit<'_>,
        _budget: &mut WorkBudget,
    ) -> Poll<clinkz_wot_core::CoreResult<clinkz_wot_core::RouteAcceptEvent>> {
        let Some(probe) = &self.probe else {
            return Poll::Pending;
        };
        if probe.borrow().closed {
            return Poll::Ready(Ok(clinkz_wot_core::RouteAcceptEvent::Terminal(
                RouteTerminal::Closed {
                    route: *permit.route(),
                },
            )));
        }
        let Some(((name, input), correlation)) = route.state_mut().io.borrow_mut().accept() else {
            return Poll::Pending;
        };
        let mut state = probe.borrow_mut();
        state.in_flight = 1;
        state.in_flight_identity = Some((*permit.route(), correlation));
        state.last_accepted_correlation = Some(correlation);
        Poll::Ready(Ok(clinkz_wot_core::RouteAcceptEvent::Request(
            RouteInboundRequest::new(
                *permit.route(),
                correlation,
                AffordanceTarget::Property(Arc::from(name)),
                input,
            ),
        )))
    }

    fn start_abort(
        &mut self,
        _cleanup: CleanupPhaseContext,
        route: &mut ServerRouteSlot<Self::RouteState>,
        _budget: &mut WorkBudget,
    ) -> clinkz_wot_core::StartStatus<RouteCleanupOutcome> {
        if let Some(probe) = &self.probe {
            route.state_mut().io.borrow_mut().close();
            let mut state = probe.borrow_mut();
            state.cleanup = 1;
            state.aborts += 1;
            state.routes = 0;
            state.cleanup = 0;
            state.closed = true;
        }
        clinkz_wot_core::StartStatus::Ready(RouteCleanupOutcome::Complete)
    }

    fn poll_abort(
        &mut self,
        _cx: &mut Context<'_>,
        route: &mut ServerRouteSlot<Self::RouteState>,
        _budget: &mut WorkBudget,
    ) -> Poll<RouteCleanupOutcome> {
        if let Some(probe) = &self.probe {
            route.state_mut().io.borrow_mut().close();
            let mut state = probe.borrow_mut();
            state.routes = 0;
            state.cleanup = 0;
            state.closed = true;
        }
        Poll::Ready(RouteCleanupOutcome::Complete)
    }

    fn start_shutdown(
        &mut self,
        _cleanup: CleanupPhaseContext,
        route: &mut ServerRouteSlot<Self::RouteState>,
        budget: &mut WorkBudget,
    ) -> clinkz_wot_core::StartStatus<RouteCleanupOutcome> {
        let Some(probe) = &self.probe else {
            return clinkz_wot_core::StartStatus::Ready(RouteCleanupOutcome::Complete);
        };
        probe.borrow_mut().cleanup = 1;
        if budget.consume(WorkClass::CleanupItems, 1).is_err() {
            route.state_mut().phase = 4;
            return clinkz_wot_core::StartStatus::Pending;
        }
        self.complete_shutdown(route);
        clinkz_wot_core::StartStatus::Ready(RouteCleanupOutcome::Complete)
    }

    fn poll_shutdown(
        &mut self,
        _cx: &mut Context<'_>,
        route: &mut ServerRouteSlot<Self::RouteState>,
        budget: &mut WorkBudget,
    ) -> Poll<RouteCleanupOutcome> {
        if self.probe.is_none() {
            return Poll::Ready(RouteCleanupOutcome::Complete);
        }
        if budget.consume(WorkClass::CleanupItems, 1).is_err() {
            return Poll::Pending;
        }
        self.complete_shutdown(route);
        Poll::Ready(RouteCleanupOutcome::Complete)
    }

    fn acknowledge_route(
        &mut self,
        route: &mut ServerRouteSlot<Self::RouteState>,
    ) -> clinkz_wot_core::CoreResult<()> {
        route.clear();
        Ok(())
    }

    fn start_response(
        &mut self,
        response: RouteInboundResponse,
        slot: &mut ServerResponseSlot<Self::ResponseState>,
        _budget: &mut WorkBudget,
    ) -> Result<
        clinkz_wot_core::StartStatus<BindingDeliveryOutcome>,
        BindingInputRejection<RouteInboundResponse>,
    > {
        let delivered = StartStatus::Ready(BindingDeliveryOutcome::Delivered);
        let (response, status) = if let Some(probe) = &self.probe {
            let io = self.route_io();
            let expected = {
                let io = io.borrow();
                io.in_flight.map(|correlation| (io.route, correlation))
            };
            let response = validate_live_response_identity(response, expected)?;
            let mut state = probe.borrow_mut();
            state.lifecycle_starts[MockLifecyclePhase::ResponseDelivery as usize] += 1;
            let status = core::mem::replace(&mut state.next_response, delivered);
            (response, status)
        } else {
            (response, delivered)
        };
        match &status {
            StartStatus::Pending => slot.initialize(response, MockResponseState { accepted: true }),
            StartStatus::Ready(outcome) => {
                self.complete_response(
                    &response,
                    matches!(outcome, BindingDeliveryOutcome::Delivered),
                );
            }
        }
        Ok(status)
    }

    fn poll_response(
        &mut self,
        _cx: &mut Context<'_>,
        slot: &mut ServerResponseSlot<Self::ResponseState>,
        _budget: &mut WorkBudget,
    ) -> Poll<BindingDeliveryOutcome> {
        self.complete_response(slot.response(), true);
        Poll::Ready(BindingDeliveryOutcome::Delivered)
    }

    fn poll_cancel_response(
        &mut self,
        _cx: &mut Context<'_>,
        cleanup: &CleanupPhaseContext,
        slot: &mut ServerResponseSlot<Self::ResponseState>,
        budget: &mut WorkBudget,
    ) -> Poll<clinkz_wot_core::CoreResult<BindingCallSettlement<BindingDeliveryOutcome>>> {
        if budget.consume(WorkClass::CleanupItems, 1).is_err() {
            return Poll::Pending;
        }
        assert_eq!(
            cleanup.operation(),
            CleanupOperation::CancelResponseDelivery
        );
        assert!(matches!(cleanup.first_cause(), CoreError::Cancelled(_)));
        let settlement = if let Some(probe) = &self.probe {
            let mut state = probe.borrow_mut();
            if let Some(error) = state.cancel_response_error.take() {
                return Poll::Ready(Err(error));
            }
            state.lifecycle_cancellations[MockLifecyclePhase::ResponseDelivery as usize] += 1;
            state.cancel_response_settlement.take()
        } else {
            None
        }
        .unwrap_or(BindingCallSettlement::Cancelled {
            retry_class: RetryClass::Never,
            disposition: BindingCancellationDisposition::Complete {
                successor: NoCleanupSuccessor,
            },
        });
        self.complete_response(
            slot.response(),
            matches!(
                settlement,
                BindingCallSettlement::Returned(BindingDeliveryOutcome::Delivered)
            ),
        );
        Poll::Ready(Ok(settlement))
    }

    fn acknowledge_response(
        &mut self,
        slot: &mut ServerResponseSlot<Self::ResponseState>,
    ) -> clinkz_wot_core::CoreResult<()> {
        if let Some(probe) = &self.probe
            && let Some(error) = probe.borrow_mut().acknowledge_response_error.take()
        {
            return Err(error);
        }
        if !slot.is_vacant() {
            slot.clear();
        }
        Ok(())
    }
}

/// Constructs the constrained complete registration from public dependencies.
pub fn static_registration(
    identity: BindingRegistrationIdentity,
    compatibility: BindingArtifactCompatibility,
    resources: BindingResourceDeclarations,
    ingress: BindingIngressPolicy,
    status: BindingStatusPolicy,
    external_readiness_polls: u8,
) -> Result<
    StaticBindingPreparation<ManualMockBinding>,
    BindingInputRejection<StaticBindingPreparationInput<ManualMockBinding>>,
> {
    StaticBindingPreparation::new(StaticBindingPreparationInput::new(
        identity,
        StaticBindingCompilerRegistration::new(MockCompiler::new(compatibility)),
        ManualMockBinding::new(compatibility, external_readiness_polls),
        resources,
        ingress,
        status,
    ))
}

/// Builds the complete no-default registration and deterministic I/O probe
/// used by the Servient runtime contract.
pub fn static_property_read_fixture() -> (
    StaticBindingPreparation<ManualMockBinding>,
    StaticPropertyReadProbe,
) {
    static_property_read_fixture_with_readiness(false)
}

/// Builds a no-default registration whose prepared route fails readiness and
/// therefore must be returned intact to the explicit abort path.
pub fn static_property_read_readiness_failure_fixture() -> (
    StaticBindingPreparation<ManualMockBinding>,
    StaticPropertyReadProbe,
) {
    static_property_read_fixture_with_readiness(true)
}

fn static_property_read_fixture_with_readiness(
    fail_readiness: bool,
) -> (
    StaticBindingPreparation<ManualMockBinding>,
    StaticPropertyReadProbe,
) {
    let compatibility = BindingArtifactCompatibility::new([0x41; 16]);
    let identity = BindingRegistrationIdentity::new(
        BindingId::new(7),
        BindingGeneration::INITIAL,
        BindingConfigurationDigest::new([0x52; 32]),
        compatibility,
        0,
    );
    let state = Rc::new(RefCell::new(StaticProbeState::default()));
    let artifact_drops = Arc::new(AtomicU32::new(0));
    let input = StaticBindingPreparationInput::new(
        identity,
        StaticBindingCompilerRegistration::new(MockCompiler::with_artifact_drop_probe(
            compatibility,
            Arc::clone(&artifact_drops),
        )),
        ManualMockBinding::with_probe(compatibility, state.clone(), fail_readiness),
        BindingResourceDeclarations::new(
            BindingLifetimeFootprint::new(4, 256),
            BindingLifetimeFootprint::new(4, 256),
        ),
        fixture_ingress_policy(),
        BindingStatusPolicy::new(2, 128),
    );
    let registration = match StaticBindingPreparation::new(input) {
        Ok(registration) => registration,
        Err(_) => panic!("complete static mock registration was rejected"),
    };
    (
        registration,
        StaticPropertyReadProbe {
            state,
            artifact_drops,
        },
    )
}

fn artifact_input_error(
    route: clinkz_wot_core::binding::BindingRouteKey,
) -> BindingOperationalError {
    BindingOperationalError::for_route(
        route,
        CoreError::Binding(ErrorContext::new(ErrorPhase::Prepare, RetryClass::Never)),
    )
}

fn cancelled<T>() -> BindingCallSettlement<T, ()> {
    BindingCallSettlement::Cancelled {
        retry_class: clinkz_wot_core::RetryClass::Never,
        disposition: BindingCancellationDisposition::Complete { successor: () },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clinkz_wot_core::binding::BindingRouteKey;
    use clinkz_wot_core::{PlanId, PlanSetGeneration, RouteResponseOpportunity};
    use clinkz_wot_foundation::{Generation, SlotIndex};

    #[test]
    fn static_response_delivery_rejects_stale_identity_and_preserves_the_response() {
        let compatibility = BindingArtifactCompatibility::new([0x41; 16]);
        let plan_id = PlanId::new(SlotIndex::new(0), Generation::INITIAL);
        let plan_set_generation = PlanSetGeneration::new(Generation::INITIAL);
        let reservation = RouteReservationIdentity::new(
            CollisionDomainId::new([0x61; 16]),
            EndpointReservationKey::new([0x62; 32]),
        );
        let expected_route = BindingRouteKey::new(
            BindingId::new(7),
            BindingGeneration::INITIAL,
            Generation::INITIAL,
            plan_set_generation,
            plan_id,
            reservation,
        );
        let expected_correlation = CorrelationId::new(11);
        let next_generation = Generation::INITIAL.checked_next().expect("next generation");
        let stale_inputs = [
            (
                BindingRouteKey::new(
                    BindingId::new(7),
                    BindingGeneration::new(next_generation),
                    Generation::INITIAL,
                    plan_set_generation,
                    plan_id,
                    reservation,
                ),
                expected_correlation,
            ),
            (
                BindingRouteKey::new(
                    BindingId::new(7),
                    BindingGeneration::INITIAL,
                    next_generation,
                    plan_set_generation,
                    plan_id,
                    reservation,
                ),
                expected_correlation,
            ),
            (expected_route, CorrelationId::new(12)),
        ];

        for (stale_route, stale_correlation) in stale_inputs {
            let state = Rc::new(RefCell::new(StaticProbeState {
                in_flight: 1,
                in_flight_identity: Some((expected_route, expected_correlation)),
                ..StaticProbeState::default()
            }));
            let mut route_io = StaticRouteIo::new(expected_route);
            assert!(route_io.accounting.try_admit(1));
            route_io.retained_ingress_bytes = Some(1);
            route_io.in_flight = Some(expected_correlation);
            let route_io = Rc::new(RefCell::new(route_io));
            state.borrow_mut().ingress = Some(Rc::downgrade(&route_io));
            let mut binding =
                ManualMockBinding::with_probe(compatibility, Rc::clone(&state), false);
            binding.route_io = Some(Rc::downgrade(&route_io));
            let application_error =
                CoreError::Application(ErrorContext::new(ErrorPhase::Handler, RetryClass::Never));
            let response = RouteInboundResponse::failure(
                RouteResponseOpportunity::new(stale_route, stale_correlation),
                application_error.clone(),
            );
            let mut slot = ServerResponseSlot::new();
            let rejection = binding
                .start_response(response, &mut slot, &mut WorkBudget::new())
                .expect_err("stale response identity must be rejected");

            assert!(slot.is_vacant());
            assert_eq!(state.borrow().in_flight, 1);
            assert_eq!(
                state.borrow().in_flight_identity,
                Some((expected_route, expected_correlation))
            );
            assert_eq!(route_io.borrow().in_flight, Some(expected_correlation));
            assert_eq!(route_io.borrow().accounting.usage(), [(1, 1); 3]);
            let returned = rejection.into_input();
            assert_eq!(returned.opportunity().route(), &stale_route);
            assert_eq!(returned.opportunity().correlation(), stale_correlation);
            assert_eq!(returned.result(), Err(&application_error));
        }
    }
}
