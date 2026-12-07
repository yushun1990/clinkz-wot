//! First bounded Property Read plan-build algorithm.

use alloc::{boxed::Box, vec};
use core::convert::TryFrom;

use crate::{
    BindingCompilerExtension, BindingCompilerInput, BindingCompilerStep,
    StaticBindingCompilerRegistration,
};
#[cfg(feature = "std")]
use crate::{HostBindingCompilerCursor, HostBindingCompilerRegistration};
#[cfg(feature = "std")]
use clinkz_wot_core::HostBindingArtifact;
use clinkz_wot_core::{
    BindingArtifact, BindingArtifactCompatibility, BindingArtifactEnvelope,
    BindingArtifactIdentity, BindingArtifactRef, BindingArtifactRole, BindingCandidate,
    BindingRegistrationIdentity, CoreError, CoreResult, ErrorContext, ErrorPhase,
    LogicalInteractionPlan, PlanId, RetryClass, ThingId,
};
use clinkz_wot_foundation::SlotIndex;
use clinkz_wot_td::{
    data_type::{Operation, resolve_form_href},
    thing::Thing,
};

use crate::{PlanBuildFailure, PlanBuildInput, PlanBuildOutput, PlanBuildStep, PlanCompiler};

trait PropertyReadCompilerRegistration {
    type Cursor;
    type Artifact;

    fn compatibility(&self) -> BindingArtifactCompatibility;
    fn start(&self, input: &BindingCompilerInput<'_>) -> CoreResult<Self::Cursor>;
    fn step(
        &self,
        input: &BindingCompilerInput<'_>,
        cursor: Self::Cursor,
    ) -> BindingCompilerStep<Self::Cursor, Self::Artifact>;
}

impl<C> PropertyReadCompilerRegistration for StaticBindingCompilerRegistration<C>
where
    C: BindingCompilerExtension,
{
    type Cursor = C::Cursor;
    type Artifact = C::Artifact;

    fn compatibility(&self) -> BindingArtifactCompatibility {
        self.compiler().compatibility()
    }

    fn start(&self, input: &BindingCompilerInput<'_>) -> CoreResult<Self::Cursor> {
        self.compiler().start(input)
    }

    fn step(
        &self,
        input: &BindingCompilerInput<'_>,
        cursor: Self::Cursor,
    ) -> BindingCompilerStep<Self::Cursor, Self::Artifact> {
        self.compiler().step(input, cursor)
    }
}

impl<T> PropertyReadCompilerRegistration for &T
where
    T: PropertyReadCompilerRegistration + ?Sized,
{
    type Cursor = T::Cursor;
    type Artifact = T::Artifact;

    fn compatibility(&self) -> BindingArtifactCompatibility {
        <T as PropertyReadCompilerRegistration>::compatibility(*self)
    }

    fn start(&self, input: &BindingCompilerInput<'_>) -> CoreResult<Self::Cursor> {
        <T as PropertyReadCompilerRegistration>::start(*self, input)
    }

    fn step(
        &self,
        input: &BindingCompilerInput<'_>,
        cursor: Self::Cursor,
    ) -> BindingCompilerStep<Self::Cursor, Self::Artifact> {
        <T as PropertyReadCompilerRegistration>::step(*self, input, cursor)
    }
}

#[cfg(feature = "std")]
impl PropertyReadCompilerRegistration for HostBindingCompilerRegistration {
    type Cursor = HostBindingCompilerCursor;
    type Artifact = HostBindingArtifact;

    fn compatibility(&self) -> BindingArtifactCompatibility {
        self.compatibility()
    }

    fn start(&self, input: &BindingCompilerInput<'_>) -> CoreResult<Self::Cursor> {
        self.start(input)
    }

    fn step(
        &self,
        input: &BindingCompilerInput<'_>,
        cursor: Self::Cursor,
    ) -> BindingCompilerStep<Self::Cursor, Self::Artifact> {
        self.step(input, cursor)
    }
}

#[derive(Debug, Eq, PartialEq)]
enum PropertyReadBuildState<C, A> {
    Start,
    Compiling(C),
    RejectedArtifact {
        error: CoreError,
        artifact: BindingArtifact<A>,
    },
}

/// Opaque resumable state for one bounded Property Read plan build.
///
/// Callers may retain and return the cursor, but cannot inspect or forge its
/// state.
///
/// ```compile_fail,E0616
/// use clinkz_wot_planning::PropertyReadBuildCursor;
/// fn inspect<C, A>(cursor: PropertyReadBuildCursor<C, A>) {
///     let _ = cursor.state;
/// }
/// ```
/// An external caller can still retain or return the opaque cursor:
/// ```
/// use clinkz_wot_planning::PropertyReadBuildCursor;
/// fn retain<C, A>(cursor: PropertyReadBuildCursor<C, A>) -> PropertyReadBuildCursor<C, A> {
///     cursor
/// }
/// ```
#[derive(Debug, Eq, PartialEq)]
pub struct PropertyReadBuildCursor<C, A> {
    plan: LogicalInteractionPlan,
    candidate: BindingCandidate,
    generation: clinkz_wot_core::PlanSetGeneration,
    calls: crate::CompilerCalls,
    state: PropertyReadBuildState<C, A>,
}

/// Exact bounded compiler for the reviewed Property Read projection.
pub struct PropertyReadPlanCompiler {
    max_compiler_calls: usize,
    plan_id: PlanId,
    candidate: BindingCandidate,
}

impl PropertyReadPlanCompiler {
    /// Creates the exact Producer-route projection for one complete registration.
    pub const fn producer_route(
        plan_id: PlanId,
        registration: BindingRegistrationIdentity,
        registration_index: u32,
        candidate_order: u32,
    ) -> Self {
        Self {
            max_compiler_calls: crate::DEFAULT_COMPILER_CALLS,
            plan_id,
            candidate: BindingCandidate::new(
                registration.binding_id(),
                registration.binding_generation(),
                registration.configuration(),
                registration.artifact_compatibility(),
                registration_index,
                candidate_order,
            ),
        }
    }

    /// Set the total native starts and polls for each new build (default 1,024).
    /// Zero refuses the first native call. A resumed cursor keeps its original limit.
    pub const fn with_max_compiler_calls(mut self, max: usize) -> Self {
        self.max_compiler_calls = max;
        self
    }
}

impl PropertyReadPlanCompiler {
    fn start_impl<R>(
        &self,
        input: &PlanBuildInput<'_, [R]>,
    ) -> CoreResult<PropertyReadBuildCursor<R::Cursor, R::Artifact>>
    where
        R: PropertyReadCompilerRegistration,
    {
        registration_for(self.candidate, input.registrations())?;
        Ok(PropertyReadBuildCursor {
            plan: property_read_plan(input.validated_td(), self.plan_id)?,
            candidate: self.candidate,
            generation: input.plan_set_generation(),
            calls: crate::CompilerCalls::new(self.max_compiler_calls),
            state: PropertyReadBuildState::Start,
        })
    }

    fn step_impl<R>(
        &self,
        input: &PlanBuildInput<'_, [R]>,
        mut cursor: PropertyReadBuildCursor<R::Cursor, R::Artifact>,
    ) -> PlanBuildStep<PropertyReadBuildCursor<R::Cursor, R::Artifact>, R::Artifact>
    where
        R: PropertyReadCompilerRegistration,
    {
        if let PropertyReadBuildState::RejectedArtifact { error, .. } = &cursor.state {
            return PlanBuildStep::Failed(PlanBuildFailure::new(error.clone(), cursor));
        }
        let native_input = BindingCompilerInput::new(
            &cursor.plan,
            cursor.candidate,
            BindingArtifactRole::ProducerRoute,
        );
        if let Err(error) = cursor.calls.enter(&native_input) {
            return PlanBuildStep::Failed(PlanBuildFailure::new(error, cursor));
        }
        let registration = match registration_for(cursor.candidate, input.registrations()) {
            Ok(registration) => registration,
            Err(error) => return PlanBuildStep::Failed(PlanBuildFailure::new(error, cursor)),
        };
        let native = match core::mem::replace(&mut cursor.state, PropertyReadBuildState::Start) {
            PropertyReadBuildState::Start => {
                return match registration.start(&native_input) {
                    Ok(native) => {
                        cursor.state = PropertyReadBuildState::Compiling(native);
                        PlanBuildStep::Pending(cursor)
                    }
                    Err(error) => PlanBuildStep::Failed(PlanBuildFailure::new(error, cursor)),
                };
            }
            PropertyReadBuildState::Compiling(native) => native,
            PropertyReadBuildState::RejectedArtifact { .. } => unreachable!(),
        };
        match registration.step(&native_input, native) {
            BindingCompilerStep::Pending(native) => {
                cursor.state = PropertyReadBuildState::Compiling(native);
                PlanBuildStep::Pending(cursor)
            }
            BindingCompilerStep::Complete(artifact) => finish_property_read_build(cursor, artifact),
            BindingCompilerStep::Failed(failure) => {
                let (error, native) = failure.into_parts();
                cursor.state = PropertyReadBuildState::Compiling(native);
                PlanBuildStep::Failed(PlanBuildFailure::new(error, cursor))
            }
        }
    }
}

impl<C> PlanCompiler<[StaticBindingCompilerRegistration<C>]> for PropertyReadPlanCompiler
where
    C: BindingCompilerExtension,
{
    type Cursor = PropertyReadBuildCursor<C::Cursor, C::Artifact>;
    type Artifact = C::Artifact;

    fn start(
        &self,
        input: &PlanBuildInput<'_, [StaticBindingCompilerRegistration<C>]>,
    ) -> CoreResult<Self::Cursor> {
        self.start_impl(input)
    }

    fn step(
        &self,
        input: &PlanBuildInput<'_, [StaticBindingCompilerRegistration<C>]>,
        cursor: Self::Cursor,
    ) -> PlanBuildStep<Self::Cursor, Self::Artifact> {
        self.step_impl(input, cursor)
    }
}

impl<'a, C> PlanCompiler<[&'a StaticBindingCompilerRegistration<C>]> for PropertyReadPlanCompiler
where
    C: BindingCompilerExtension,
{
    type Cursor = PropertyReadBuildCursor<C::Cursor, C::Artifact>;
    type Artifact = C::Artifact;

    fn start(
        &self,
        input: &PlanBuildInput<'_, [&'a StaticBindingCompilerRegistration<C>]>,
    ) -> CoreResult<Self::Cursor> {
        self.start_impl(input)
    }

    fn step(
        &self,
        input: &PlanBuildInput<'_, [&'a StaticBindingCompilerRegistration<C>]>,
        cursor: Self::Cursor,
    ) -> PlanBuildStep<Self::Cursor, Self::Artifact> {
        self.step_impl(input, cursor)
    }
}

#[cfg(feature = "std")]
impl PlanCompiler<[HostBindingCompilerRegistration]> for PropertyReadPlanCompiler {
    type Cursor = PropertyReadBuildCursor<HostBindingCompilerCursor, HostBindingArtifact>;
    type Artifact = HostBindingArtifact;

    fn start(
        &self,
        input: &PlanBuildInput<'_, [HostBindingCompilerRegistration]>,
    ) -> CoreResult<Self::Cursor> {
        self.start_impl(input)
    }

    fn step(
        &self,
        input: &PlanBuildInput<'_, [HostBindingCompilerRegistration]>,
        cursor: Self::Cursor,
    ) -> PlanBuildStep<Self::Cursor, Self::Artifact> {
        self.step_impl(input, cursor)
    }
}

#[cfg(feature = "std")]
impl<'a> PlanCompiler<[&'a HostBindingCompilerRegistration]> for PropertyReadPlanCompiler {
    type Cursor = PropertyReadBuildCursor<HostBindingCompilerCursor, HostBindingArtifact>;
    type Artifact = HostBindingArtifact;

    fn start(
        &self,
        input: &PlanBuildInput<'_, [&'a HostBindingCompilerRegistration]>,
    ) -> CoreResult<Self::Cursor> {
        self.start_impl(input)
    }

    fn step(
        &self,
        input: &PlanBuildInput<'_, [&'a HostBindingCompilerRegistration]>,
        cursor: Self::Cursor,
    ) -> PlanBuildStep<Self::Cursor, Self::Artifact> {
        self.step_impl(input, cursor)
    }
}

fn registration_for<R>(candidate: BindingCandidate, registrations: &[R]) -> CoreResult<&R>
where
    R: PropertyReadCompilerRegistration,
{
    let index = usize::try_from(candidate.registration_ordinal()).map_err(|_| {
        selection_error(clinkz_wot_core::SelectionFailureReason::NoSupportingBinding)
    })?;
    let registration = registrations.get(index).ok_or_else(|| {
        selection_error(clinkz_wot_core::SelectionFailureReason::NoSupportingBinding)
    })?;
    if registration.compatibility() != candidate.compatibility() {
        return Err(selection_error(
            clinkz_wot_core::SelectionFailureReason::NoSupportingBinding,
        ));
    }
    Ok(registration)
}

// Portable first-match search. Check only the prefix needed to select a Form.
const MAX_PROPERTIES: usize = 1024;
const MAX_FORMS: usize = 4096;
const MAX_OPERATIONS_PER_FORM: usize = 32;
const MAX_OPERAND_BYTES: usize = 16 * 1024;

fn projection_limit() -> CoreError {
    selection_error(clinkz_wot_core::SelectionFailureReason::PropertyReadProjectionLimit)
}

fn property_read_plan(td: &Thing, plan_id: PlanId) -> CoreResult<LogicalInteractionPlan> {
    let id = td.id.as_ref().ok_or_else(document_error)?.as_str();
    if id.len() > MAX_OPERAND_BYTES {
        return Err(projection_limit());
    }
    let properties = td.properties.as_ref().ok_or_else(|| {
        selection_error(clinkz_wot_core::SelectionFailureReason::AffordanceMissing)
    })?;

    let mut forms_seen = 0;
    for (property_index, (property_name, property)) in properties.iter().enumerate() {
        if property_index == MAX_PROPERTIES {
            return Err(projection_limit());
        }
        for (form_index, form) in property._interaction.forms.iter().enumerate() {
            if forms_seen == MAX_FORMS {
                return Err(projection_limit());
            }
            forms_seen += 1;
            let supports_read = match &form.op {
                Some(operations) => {
                    let found = operations
                        .iter()
                        .take(MAX_OPERATIONS_PER_FORM)
                        .any(|op| *op == Operation::ReadProperty);
                    if !found && operations.len() > MAX_OPERATIONS_PER_FORM {
                        return Err(projection_limit());
                    }
                    found
                }
                None => true,
            };
            if !supports_read {
                continue;
            }
            let form_index = u32::try_from(form_index).map_err(|_| {
                CoreError::InternalInvariant(
                    ErrorContext::new(ErrorPhase::Admission, RetryClass::Never)
                        .with_operation(Operation::ReadProperty)
                        .with_plan(plan_id),
                )
            })?;
            return make_property_read_plan(
                td,
                plan_id,
                ThingId::from(id),
                property_name,
                form_index,
                form,
            );
        }
    }

    Err(selection_error(
        clinkz_wot_core::SelectionFailureReason::NoFormSupportsOperation,
    ))
}

fn make_property_read_plan(
    td: &Thing,
    plan_id: PlanId,
    thing_id: ThingId,
    property_name: &str,
    form_index: u32,
    form: &clinkz_wot_td::form::Form,
) -> CoreResult<LogicalInteractionPlan> {
    if property_name.len() > MAX_OPERAND_BYTES
        || form.href.as_str().len() > MAX_OPERAND_BYTES
        || (form.href.uses_base()
            && td
                .base
                .as_ref()
                .is_some_and(|base| base.as_str().len() > MAX_OPERAND_BYTES))
        || form.content_type.as_str().len() > MAX_OPERAND_BYTES
        || form
            .subprotocol
            .as_ref()
            .is_some_and(|s| s.len() > MAX_OPERAND_BYTES)
    {
        return Err(projection_limit());
    }
    let resolved = resolve_form_href(td.base.as_ref(), &form.href).map_err(|_| {
        selection_error(clinkz_wot_core::SelectionFailureReason::TargetResolutionFailed)
    })?;
    if resolved.as_str().len() > MAX_OPERAND_BYTES {
        return Err(projection_limit());
    }
    LogicalInteractionPlan::try_property_read(
        plan_id,
        thing_id,
        Box::from(property_name),
        form_index,
        Box::from(resolved.as_str()),
        Some(Box::from(form.content_type.as_str())),
        form.subprotocol.as_deref().map(Box::from),
    )
}

fn finish_property_read_build<C, A>(
    mut cursor: PropertyReadBuildCursor<C, A>,
    artifact: BindingArtifact<A>,
) -> PlanBuildStep<PropertyReadBuildCursor<C, A>, A> {
    let candidate = cursor.candidate;
    let identity = BindingArtifactIdentity::new(
        cursor.generation,
        cursor.plan.plan_id(),
        candidate.binding_id(),
        candidate.binding_generation(),
        candidate.configuration(),
        candidate.compatibility(),
        BindingArtifactRole::ProducerRoute,
    );
    let envelope = match BindingArtifactEnvelope::try_new(identity, artifact) {
        Ok(envelope) => envelope,
        Err(rejection) => {
            let error = compiler_contract_error(&cursor.plan, candidate);
            cursor.state = PropertyReadBuildState::RejectedArtifact {
                error: error.clone(),
                artifact: rejection.into_artifact(),
            };
            return PlanBuildStep::Failed(PlanBuildFailure::new(error, cursor));
        }
    };
    PlanBuildStep::Complete(PlanBuildOutput::new(
        vec![cursor.plan],
        vec![envelope],
        vec![BindingArtifactRef::new(identity, SlotIndex::new(0))],
    ))
}

fn document_error() -> CoreError {
    CoreError::Validation(
        ErrorContext::new(ErrorPhase::Validate, RetryClass::Never)
            .with_operation(Operation::ReadProperty),
    )
}

fn selection_error(reason: clinkz_wot_core::SelectionFailureReason) -> CoreError {
    CoreError::Selection {
        reason,
        context: ErrorContext::new(ErrorPhase::Selection, RetryClass::Never)
            .with_operation(Operation::ReadProperty),
    }
}

fn compiler_contract_error(
    plan: &LogicalInteractionPlan,
    candidate: BindingCandidate,
) -> CoreError {
    CoreError::InternalInvariant(
        ErrorContext::new(ErrorPhase::Admission, RetryClass::Never)
            .with_operation(Operation::ReadProperty)
            .with_form_index(plan.form_index())
            .with_plan(plan.plan_id())
            .with_binding(candidate.binding_id(), candidate.binding_generation()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use clinkz_wot_core::binding::BindingRouteKey;
    use clinkz_wot_core::{
        BindingConfigurationDigest, BindingGeneration, BindingId, BindingLifetimeFootprint,
        BindingRegistrationIdentity, CollisionDomainId, EndpointReservationKey, PlanSetGeneration,
        PrepareInput, RouteReservationIdentity,
    };
    use clinkz_wot_foundation::Generation;
    use clinkz_wot_td::{
        affordance::{InteractionHelper, PropertyAffordance},
        data_schema::DataSchema,
        form::Form,
    };

    #[derive(Debug, Eq, PartialEq)]
    struct MockArtifact {
        target: Box<str>,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    struct MockCursor {
        remaining: u8,
    }

    #[derive(Clone, Copy)]
    struct MockCompiler {
        compatibility: BindingArtifactCompatibility,
    }

    fn route_reservation() -> RouteReservationIdentity {
        RouteReservationIdentity::new(
            CollisionDomainId::new([0x21; 16]),
            EndpointReservationKey::new([0x22; 32]),
        )
    }

    impl BindingCompilerExtension for MockCompiler {
        type Cursor = MockCursor;
        type Artifact = MockArtifact;

        fn compatibility(&self) -> BindingArtifactCompatibility {
            self.compatibility
        }

        fn start(&self, _input: &BindingCompilerInput<'_>) -> CoreResult<Self::Cursor> {
            Ok(MockCursor { remaining: 2 })
        }

        fn step(
            &self,
            input: &BindingCompilerInput<'_>,
            mut cursor: Self::Cursor,
        ) -> BindingCompilerStep<Self::Cursor, Self::Artifact> {
            cursor.remaining -= 1;
            if cursor.remaining != 0 {
                return BindingCompilerStep::Pending(cursor);
            }
            let target: Box<str> = input.resolved_target().into();
            let artifact = if input.role() == BindingArtifactRole::ProducerRoute {
                BindingArtifact::producer_route(
                    self.compatibility,
                    route_reservation(),
                    MockArtifact { target },
                )
            } else {
                BindingArtifact::new(self.compatibility, MockArtifact { target })
            };
            BindingCompilerStep::Complete(artifact)
        }
    }

    fn thing() -> Thing {
        Thing::builder("Tank")
            .id("urn:test:tank")
            .nosec()
            .property(
                "level",
                PropertyAffordance::builder(DataSchema::number())
                    .form(
                        Form::read_property("mock://tank/level")
                            .build()
                            .expect("valid form"),
                    )
                    .build()
                    .expect("valid property"),
            )
            .build()
            .expect("valid thing")
    }

    fn plan_id() -> PlanId {
        PlanId::new(SlotIndex::new(3), Generation::INITIAL)
    }

    fn registration_identity() -> BindingRegistrationIdentity {
        BindingRegistrationIdentity::new(
            BindingId::new(11),
            BindingGeneration::new(Generation::INITIAL),
            BindingConfigurationDigest::new([12; 32]),
            BindingArtifactCompatibility::new([13; 16]),
            7,
        )
    }

    fn compiler() -> PropertyReadPlanCompiler {
        PropertyReadPlanCompiler::producer_route(plan_id(), registration_identity(), 0, 0)
    }

    #[cfg(feature = "std")]
    fn build_static() -> PlanBuildOutput<MockArtifact> {
        let td = thing();
        let compatibility = BindingArtifactCompatibility::new([13; 16]);
        let registrations = [StaticBindingCompilerRegistration::new(MockCompiler {
            compatibility,
        })];
        let input = PlanBuildInput::new(
            &td,
            &registrations[..],
            PlanSetGeneration::new(Generation::INITIAL),
        );
        let compiler = compiler();
        let mut cursor = compiler.start(&input).expect("build cursor");
        loop {
            cursor = match compiler.step(&input, cursor) {
                PlanBuildStep::Pending(cursor) => cursor,
                PlanBuildStep::Complete(output) => return output,
                PlanBuildStep::Failed(failure) => {
                    panic!("property-read build failed: {:?}", failure.error())
                }
            };
        }
    }

    #[test]
    fn owned_output_survives_input_and_compiler_after_yield() {
        let output = {
            let td = thing();
            let compatibility = BindingArtifactCompatibility::new([13; 16]);
            let registrations = [StaticBindingCompilerRegistration::new(MockCompiler {
                compatibility,
            })];
            let input = PlanBuildInput::new(
                &td,
                &registrations[..],
                PlanSetGeneration::new(Generation::INITIAL),
            );
            let compiler = compiler();
            let mut cursor = compiler.start(&input).expect("build cursor");
            for _ in 0..2 {
                cursor = match compiler.step(&input, cursor) {
                    PlanBuildStep::Pending(cursor) => cursor,
                    other => panic!("native start and first poll must yield: {other:?}"),
                };
            }
            match compiler.step(&input, cursor) {
                PlanBuildStep::Complete(output) => output,
                other => panic!("second native poll must complete: {other:?}"),
            }
        };

        assert_eq!(
            output.logical_plans()[0].thing_id().as_str(),
            "urn:test:tank"
        );
        assert_eq!(output.logical_plans()[0].property_name(), "level");
        assert_eq!(
            output.artifacts()[0].artifact().payload().target.as_ref(),
            "mock://tank/level"
        );
        assert_eq!(output.artifact_refs()[0].artifact_slot(), SlotIndex::new(0));
    }

    #[cfg(feature = "std")]
    #[test]
    fn static_and_host_outputs_share_identity_and_payload() {
        let static_output = build_static();
        let host_output = {
            let td = thing();
            let compatibility = BindingArtifactCompatibility::new([13; 16]);
            let registrations = [HostBindingCompilerRegistration::new(MockCompiler {
                compatibility,
            })];
            let input = PlanBuildInput::new(
                &td,
                &registrations[..],
                PlanSetGeneration::new(Generation::INITIAL),
            );
            let compiler = compiler();
            let mut cursor = compiler.start(&input).expect("host build cursor");
            loop {
                cursor = match compiler.step(&input, cursor) {
                    PlanBuildStep::Pending(cursor) => cursor,
                    PlanBuildStep::Complete(output) => break output,
                    PlanBuildStep::Failed(failure) => {
                        panic!("host property-read build failed: {:?}", failure.error())
                    }
                };
            }
        };

        assert_eq!(
            static_output.artifacts()[0].identity(),
            host_output.artifacts()[0].identity()
        );
        assert_eq!(
            host_output.artifacts()[0]
                .artifact()
                .try_payload::<MockArtifact>(BindingArtifactCompatibility::new([13; 16]))
                .map(|artifact| artifact.target.as_ref()),
            Some("mock://tank/level")
        );
    }

    #[test]
    fn producer_route_artifact_reaches_prepare_input_with_compiler_reservation() {
        let td = thing();
        let compatibility = BindingArtifactCompatibility::new([13; 16]);
        let registration = BindingRegistrationIdentity::new(
            BindingId::new(11),
            BindingGeneration::new(Generation::INITIAL),
            BindingConfigurationDigest::new([12; 32]),
            compatibility,
            0,
        );
        let plan_set_generation = PlanSetGeneration::new(Generation::INITIAL);
        let registrations = [StaticBindingCompilerRegistration::new(MockCompiler {
            compatibility,
        })];
        let input = PlanBuildInput::new(&td, &registrations[..], plan_set_generation);
        let compiler = PropertyReadPlanCompiler::producer_route(plan_id(), registration, 0, 0);
        let mut cursor = compiler.start(&input).expect("Producer-route cursor");
        let output = loop {
            match compiler.step(&input, cursor) {
                PlanBuildStep::Pending(next) => cursor = next,
                PlanBuildStep::Complete(output) => break output,
                PlanBuildStep::Failed(failure) => panic!("{:?}", failure.error()),
            }
        };

        let artifact_ref = output.artifact_refs()[0];
        let envelope = &output.artifacts()[artifact_ref.artifact_slot().get() as usize];
        assert_eq!(
            artifact_ref.identity().role(),
            BindingArtifactRole::ProducerRoute
        );
        assert_eq!(
            artifact_ref.identity().binding_id(),
            registration.binding_id()
        );
        assert_eq!(
            artifact_ref.identity().binding_generation(),
            registration.binding_generation(),
        );
        assert_eq!(
            artifact_ref.identity().plan_set_generation(),
            plan_set_generation
        );
        assert_eq!(envelope.identity(), artifact_ref.identity());

        let reservation = envelope
            .route_reservation()
            .expect("Producer-route compiler owns canonical reservation identity");
        assert_eq!(reservation, route_reservation());
        let route = BindingRouteKey::new(
            artifact_ref.identity().binding_id(),
            artifact_ref.identity().binding_generation(),
            Generation::INITIAL,
            artifact_ref.identity().plan_set_generation(),
            artifact_ref.identity().plan_id(),
            reservation,
        );
        let prepare = PrepareInput::new(route, artifact_ref, BindingLifetimeFootprint::new(2, 128));
        assert_eq!(prepare.artifact(), artifact_ref);
        assert_eq!(prepare.route().reservation(), reservation);
        assert_eq!(prepare.route().plan_id(), artifact_ref.identity().plan_id());
    }

    #[test]
    fn first_read_bounds_only_the_examined_prefix_and_selected_operands() {
        let mut td = thing();
        let forms = &mut td
            .properties
            .as_mut()
            .unwrap()
            .get_mut("level")
            .unwrap()
            ._interaction
            .forms;
        let mut long = vec![Operation::WriteProperty; MAX_OPERATIONS_PER_FORM + 1];
        long.push(Operation::ReadProperty);
        forms[0].op = Some(long.clone());
        assert_eq!(
            property_read_plan(&td, plan_id()).unwrap_err(),
            projection_limit()
        );
        long[0] = Operation::ReadProperty;
        td.properties
            .as_mut()
            .unwrap()
            .get_mut("level")
            .unwrap()
            ._interaction
            .forms[0]
            .op = Some(long);
        assert!(property_read_plan(&td, plan_id()).is_ok());
        td.properties
            .as_mut()
            .unwrap()
            .get_mut("level")
            .unwrap()
            ._interaction
            .forms[0]
            .subprotocol = Some("x".repeat(MAX_OPERAND_BYTES + 1));
        assert_eq!(
            property_read_plan(&td, plan_id()).unwrap_err(),
            projection_limit()
        );
    }

    #[test]
    fn refusing_starts_and_pending_polls_share_the_original_cursor_limit() {
        use core::sync::atomic::{AtomicUsize, Ordering};
        struct RefusesOnce<'a>(&'a AtomicUsize);
        impl BindingCompilerExtension for RefusesOnce<'_> {
            type Cursor = ();
            type Artifact = ();
            fn compatibility(&self) -> BindingArtifactCompatibility {
                registration_identity().artifact_compatibility()
            }
            fn start(&self, _: &BindingCompilerInput<'_>) -> CoreResult<()> {
                if self.0.fetch_add(1, Ordering::Relaxed) == 0 {
                    return Err(CoreError::Backpressure(ErrorContext::new(
                        ErrorPhase::Admission,
                        RetryClass::Safe,
                    )));
                }
                Ok(())
            }
            fn step(&self, _: &BindingCompilerInput<'_>, _: ()) -> BindingCompilerStep<(), ()> {
                self.0.fetch_add(1, Ordering::Relaxed);
                BindingCompilerStep::Pending(())
            }
        }
        let calls = AtomicUsize::new(0);
        let registrations = [StaticBindingCompilerRegistration::new(RefusesOnce(&calls))];
        let td = thing();
        let input = PlanBuildInput::new(&td, &registrations[..], PlanSetGeneration::INITIAL);
        let original = compiler().with_max_compiler_calls(3);
        let cursor = original.start(&input).unwrap();
        let PlanBuildStep::Failed(refused) = original.step(&input, cursor) else {
            panic!("expected refused start")
        };
        let (error, mut cursor) = refused.into_parts();
        assert!(matches!(error, CoreError::Backpressure(_)));
        let other = compiler().with_max_compiler_calls(100);
        for _ in 0..2 {
            let PlanBuildStep::Pending(next) = other.step(&input, cursor) else {
                panic!("retry and poll should run")
            };
            cursor = next;
        }
        for _ in 0..2 {
            let PlanBuildStep::Failed(failure) = other.step(&input, cursor) else {
                panic!("cursor limit must hold")
            };
            let (error, next) = failure.into_parts();
            assert!(matches!(
                error,
                CoreError::Selection {
                    reason: clinkz_wot_core::SelectionFailureReason::CompilerStepLimit { limit: 3 },
                    ..
                }
            ));
            cursor = next;
        }
        assert_eq!(calls.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn a_base_is_an_operand_only_for_a_relative_reference() {
        use clinkz_wot_td::data_type::{BaseUri, FormHref};
        let mut td = thing();
        let original = property_read_plan(&td, plan_id()).unwrap();
        td.base = Some(
            BaseUri::parse(&alloc::format!(
                "mock://tank/{}/",
                "x".repeat(MAX_OPERAND_BYTES)
            ))
            .unwrap(),
        );
        assert_eq!(property_read_plan(&td, plan_id()).unwrap(), original);
        let set_href = |td: &mut Thing, value: &str| {
            td.properties
                .as_mut()
                .unwrap()
                .get_mut("level")
                .unwrap()
                ._interaction
                .forms[0]
                .href = FormHref::parse(value).unwrap();
        };
        set_href(&mut td, "level/{id}");
        assert_eq!(
            property_read_plan(&td, plan_id())
                .unwrap()
                .resolved_target(),
            "level/{id}"
        );
        set_href(&mut td, "level");
        assert_eq!(
            property_read_plan(&td, plan_id()).unwrap_err(),
            projection_limit()
        );
        td.base = Some(BaseUri::parse("mock://tank/").unwrap());
        assert_eq!(property_read_plan(&td, plan_id()).unwrap(), original);
    }

    #[test]
    fn missing_registration_fails_before_td_progress() {
        let td = thing();
        let registrations: [StaticBindingCompilerRegistration<MockCompiler>; 0] = [];
        let input = PlanBuildInput::new(
            &td,
            &registrations[..],
            PlanSetGeneration::new(Generation::INITIAL),
        );
        let error = compiler().start(&input).expect_err("empty table must fail");
        assert!(matches!(
            error,
            CoreError::Selection {
                reason: clinkz_wot_core::SelectionFailureReason::NoSupportingBinding,
                ..
            }
        ));
    }
}
