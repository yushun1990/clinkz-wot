//! First bounded Property Read plan-build algorithm.

use alloc::{boxed::Box, vec};
use core::convert::TryFrom;

use crate::{
    BindingCompilerBounds, BindingCompilerExtension, BindingCompilerInput, BindingCompilerStep,
    StaticBindingCompilerRegistration,
};
use clinkz_wot_core::{
    BindingArtifact, BindingArtifactCompatibility, BindingArtifactEnvelope,
    BindingArtifactFootprint, BindingArtifactIdentity, BindingArtifactRef, BindingArtifactRole,
    BindingCandidate, BindingConfigurationDigest, BindingGeneration, BindingId,
    BindingRegistrationIdentity, CoreError, CoreResult, ErrorContext, ErrorPhase,
    LogicalInteractionPlan, PlanId, RetryClass, ThingId,
};
use clinkz_wot_foundation::{SlotIndex, WorkBudget, WorkClass};
use clinkz_wot_td::{
    data_type::{Operation, resolve_form_href},
    thing::Thing,
};

use crate::{PlanBuildFailure, PlanBuildInput, PlanBuildOutput, PlanBuildStep, PlanCompiler};

trait PropertyReadCompilerRegistration {
    type Cursor;
    type Artifact;

    fn compatibility(&self) -> BindingArtifactCompatibility;
    fn bounds(&self, input: &BindingCompilerInput<'_>) -> CoreResult<BindingCompilerBounds>;
    fn start(&self, input: &BindingCompilerInput<'_>) -> CoreResult<Self::Cursor>;
    fn step(
        &self,
        input: &BindingCompilerInput<'_>,
        cursor: Self::Cursor,
        budget: &mut WorkBudget,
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

    fn bounds(&self, input: &BindingCompilerInput<'_>) -> CoreResult<BindingCompilerBounds> {
        self.compiler().bounds(input)
    }

    fn start(&self, input: &BindingCompilerInput<'_>) -> CoreResult<Self::Cursor> {
        self.compiler().start(input)
    }

    fn step(
        &self,
        input: &BindingCompilerInput<'_>,
        cursor: Self::Cursor,
        budget: &mut WorkBudget,
    ) -> BindingCompilerStep<Self::Cursor, Self::Artifact> {
        self.compiler().step(input, cursor, budget)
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

    fn bounds(&self, input: &BindingCompilerInput<'_>) -> CoreResult<BindingCompilerBounds> {
        <T as PropertyReadCompilerRegistration>::bounds(*self, input)
    }

    fn start(&self, input: &BindingCompilerInput<'_>) -> CoreResult<Self::Cursor> {
        <T as PropertyReadCompilerRegistration>::start(*self, input)
    }

    fn step(
        &self,
        input: &BindingCompilerInput<'_>,
        cursor: Self::Cursor,
        budget: &mut WorkBudget,
    ) -> BindingCompilerStep<Self::Cursor, Self::Artifact> {
        <T as PropertyReadCompilerRegistration>::step(*self, input, cursor, budget)
    }
}

#[derive(Debug, Eq, PartialEq)]
enum PropertyReadBuildState<C, A> {
    Start,
    StartFailed(CoreError),
    Compiling {
        plan: LogicalInteractionPlan,
        candidate: BindingCandidate,
        admitted: BindingArtifactFootprint,
        compiler_cursor: C,
        remaining: u64,
    },
    ArtifactReady {
        plan: LogicalInteractionPlan,
        candidate: BindingCandidate,
        admitted: BindingArtifactFootprint,
        artifact: BindingArtifact<A>,
    },
}

/// Opaque resumable state for one bounded Property Read plan build.
///
/// Callers may retain and return the cursor, but cannot inspect or forge its
/// state. A failed start ends this build. Stepping the returned cursor reports
/// the original failure without invoking the compiler again.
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
    state: PropertyReadBuildState<C, A>,
}

/// Exact bounded compiler for the reviewed Property Read projection.
pub struct PropertyReadPlanCompiler {
    plan_id: PlanId,
    binding_id: BindingId,
    binding_generation: BindingGeneration,
    configuration: BindingConfigurationDigest,
    compatibility: BindingArtifactCompatibility,
    registration_index: u32,
    candidate_order: u32,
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
            plan_id,
            binding_id: registration.binding_id(),
            binding_generation: registration.binding_generation(),
            configuration: registration.configuration(),
            compatibility: registration.artifact_compatibility(),
            registration_index,
            candidate_order,
        }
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
        self.registration(input.registrations())?;
        Ok(PropertyReadBuildCursor {
            state: PropertyReadBuildState::Start,
        })
    }

    fn step_impl<R>(
        &self,
        input: &PlanBuildInput<'_, [R]>,
        cursor: PropertyReadBuildCursor<R::Cursor, R::Artifact>,
        budget: &mut WorkBudget,
    ) -> PlanBuildStep<PropertyReadBuildCursor<R::Cursor, R::Artifact>, R::Artifact>
    where
        R: PropertyReadCompilerRegistration,
    {
        let turn = budget.remaining(WorkClass::BindingPolls);
        let (plan, candidate, admitted, compiler_cursor, remaining, started) = match cursor.state {
            PropertyReadBuildState::StartFailed(ref error) => {
                return PlanBuildStep::Failed(PlanBuildFailure::new(error.clone(), cursor));
            }
            PropertyReadBuildState::Compiling {
                ref plan,
                candidate,
                remaining: 0,
                ..
            } => {
                let error = compiler_contract_error(plan, candidate);
                return PlanBuildStep::Failed(PlanBuildFailure::new(error, cursor));
            }
            state if turn == 0 => return PlanBuildStep::Pending(PropertyReadBuildCursor { state }),
            PropertyReadBuildState::Start => {
                // Pay for the initial turn before projection or linked code.
                // A successful start and its first progress call share this
                // unit. A refusal spends it and closes the cursor.
                budget.set_remaining(WorkClass::BindingPolls, turn - 1);
                let initialize = || {
                    let plan = property_read_plan(input.validated_td(), self.plan_id)?;
                    let registration = self.registration(input.registrations())?;
                    let candidate = BindingCandidate::new(
                        self.binding_id,
                        self.binding_generation,
                        self.configuration,
                        self.compatibility,
                        self.registration_index,
                        self.candidate_order,
                    );
                    let compiler_input = BindingCompilerInput::new(
                        &plan,
                        candidate,
                        BindingArtifactRole::ProducerRoute,
                    );
                    let bounds = registration.bounds(&compiler_input)?;
                    let remaining = bounds.binding_polls();
                    if remaining == 0 {
                        return Err(compiler_contract_error(&plan, candidate));
                    }
                    let compiler_cursor = registration.start(&compiler_input)?;
                    Ok((
                        plan,
                        candidate,
                        bounds.artifact(),
                        compiler_cursor,
                        remaining,
                        Some(registration),
                    ))
                };
                match initialize() {
                    Ok(compilation) => compilation,
                    Err(error) => {
                        return PlanBuildStep::Failed(PlanBuildFailure::new(
                            error.clone(),
                            PropertyReadBuildCursor {
                                state: PropertyReadBuildState::StartFailed(error),
                            },
                        ));
                    }
                }
            }
            PropertyReadBuildState::Compiling {
                plan,
                candidate,
                admitted,
                compiler_cursor,
                remaining,
            } => (plan, candidate, admitted, compiler_cursor, remaining, None),
            PropertyReadBuildState::ArtifactReady {
                plan,
                candidate,
                admitted,
                artifact,
            } => {
                return finish_property_read_build(
                    input.plan_set_generation(),
                    plan,
                    candidate,
                    admitted,
                    artifact,
                );
            }
        };

        let retain = |plan, compiler_cursor, remaining| PropertyReadBuildCursor {
            state: PropertyReadBuildState::Compiling {
                plan,
                candidate,
                admitted,
                compiler_cursor,
                remaining,
            },
        };
        // Lend only the intersection of the turn and the remaining job.
        // A linked call costs at least one poll, even if it refuses or yields
        // without charging its delegated budget.
        let allowance = turn.min(remaining);
        budget.set_remaining(WorkClass::BindingPolls, turn - allowance);
        let registration =
            match started.map_or_else(|| self.registration(input.registrations()), Ok) {
                Ok(registration) => registration,
                Err(error) => {
                    budget.set_remaining(WorkClass::BindingPolls, turn - 1);
                    return PlanBuildStep::Failed(PlanBuildFailure::new(
                        error,
                        retain(plan, compiler_cursor, remaining - 1),
                    ));
                }
            };
        let compiler_input =
            BindingCompilerInput::new(&plan, candidate, BindingArtifactRole::ProducerRoute);
        let mut delegated = WorkBudget::new().with_remaining(WorkClass::BindingPolls, allowance);
        let result = registration.step(&compiler_input, compiler_cursor, &mut delegated);
        let unused = delegated
            .remaining(WorkClass::BindingPolls)
            .min(allowance - 1);
        let used = allowance - unused;
        budget.set_remaining(WorkClass::BindingPolls, turn - used);
        let remaining = remaining - used;
        match result {
            BindingCompilerStep::Pending(compiler_cursor) if remaining == 0 => {
                PlanBuildStep::Failed(PlanBuildFailure::new(
                    compiler_contract_error(&plan, candidate),
                    retain(plan, compiler_cursor, 0),
                ))
            }
            BindingCompilerStep::Pending(compiler_cursor) => {
                PlanBuildStep::Pending(retain(plan, compiler_cursor, remaining))
            }
            BindingCompilerStep::Complete(output) => finish_property_read_build(
                input.plan_set_generation(),
                plan,
                candidate,
                admitted,
                output,
            ),
            BindingCompilerStep::Failed(failure) => {
                let (error, compiler_cursor) = failure.into_parts();
                PlanBuildStep::Failed(PlanBuildFailure::new(
                    error,
                    retain(plan, compiler_cursor, remaining),
                ))
            }
        }
    }

    fn abort_impl<C, A>(&self, _cursor: PropertyReadBuildCursor<C, A>) {}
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
        budget: &mut WorkBudget,
    ) -> PlanBuildStep<Self::Cursor, Self::Artifact> {
        self.step_impl(input, cursor, budget)
    }

    fn abort(&self, cursor: Self::Cursor) {
        self.abort_impl(cursor);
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
        budget: &mut WorkBudget,
    ) -> PlanBuildStep<Self::Cursor, Self::Artifact> {
        self.step_impl(input, cursor, budget)
    }

    fn abort(&self, cursor: Self::Cursor) {
        self.abort_impl(cursor);
    }
}

impl PropertyReadPlanCompiler {
    fn registration<'a, R>(&self, registrations: &'a [R]) -> CoreResult<&'a R>
    where
        R: PropertyReadCompilerRegistration,
    {
        let index = usize::try_from(self.registration_index).map_err(|_| {
            selection_error(clinkz_wot_core::SelectionFailureReason::NoSupportingBinding)
        })?;
        let registration = registrations.get(index).ok_or_else(|| {
            selection_error(clinkz_wot_core::SelectionFailureReason::NoSupportingBinding)
        })?;
        if registration.compatibility() != self.compatibility {
            return Err(selection_error(
                clinkz_wot_core::SelectionFailureReason::NoSupportingBinding,
            ));
        }
        Ok(registration)
    }
}

fn property_read_plan(td: &Thing, plan_id: PlanId) -> CoreResult<LogicalInteractionPlan> {
    let thing_id = td
        .id
        .as_ref()
        .map(|id| ThingId::from(id.as_str()))
        .ok_or_else(document_error)?;
    let properties = td.properties.as_ref().ok_or_else(|| {
        selection_error(clinkz_wot_core::SelectionFailureReason::AffordanceMissing)
    })?;

    for (property_name, property) in properties {
        for (form_index, form) in property._interaction.forms.iter().enumerate() {
            let supports_read = match &form.op {
                Some(operations) => operations.contains(&Operation::ReadProperty),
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
            return make_property_read_plan(td, plan_id, thing_id, property_name, form_index, form);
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
    let resolved = resolve_form_href(td.base.as_ref(), &form.href).map_err(|_| {
        selection_error(clinkz_wot_core::SelectionFailureReason::TargetResolutionFailed)
    })?;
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
    plan_set_generation: clinkz_wot_core::PlanSetGeneration,
    plan: LogicalInteractionPlan,
    candidate: BindingCandidate,
    admitted: BindingArtifactFootprint,
    artifact: BindingArtifact<A>,
) -> PlanBuildStep<PropertyReadBuildCursor<C, A>, A> {
    let route_reservation = artifact.route_reservation();
    let identity = BindingArtifactIdentity::new(
        plan_set_generation,
        plan.plan_id(),
        candidate.binding_id(),
        candidate.binding_generation(),
        candidate.configuration(),
        candidate.compatibility(),
        BindingArtifactRole::ProducerRoute,
    );
    let envelope = match BindingArtifactEnvelope::try_new(identity, admitted, artifact) {
        Ok(envelope) => envelope,
        Err(rejection) => {
            return PlanBuildStep::Failed(PlanBuildFailure::new(
                compiler_contract_error(&plan, candidate),
                PropertyReadBuildCursor {
                    state: PropertyReadBuildState::ArtifactReady {
                        plan,
                        candidate,
                        admitted,
                        artifact: rejection.into_artifact(),
                    },
                },
            ));
        }
    };
    debug_assert_eq!(envelope.route_reservation(), route_reservation);
    PlanBuildStep::Complete(PlanBuildOutput::new(
        vec![plan],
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
        BindingLifetimeFootprint, BindingRegistrationIdentity, CollisionDomainId,
        EndpointReservationKey, PlanSetGeneration, PrepareInput, RouteReservationIdentity,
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

        fn bounds(&self, input: &BindingCompilerInput<'_>) -> CoreResult<BindingCompilerBounds> {
            Ok(BindingCompilerBounds::new(
                BindingArtifactFootprint::new(1, input.resolved_target().len() as u64),
                core::mem::size_of::<MockCursor>() as u64,
                0,
                2,
            ))
        }

        fn start(&self, _input: &BindingCompilerInput<'_>) -> CoreResult<Self::Cursor> {
            Ok(MockCursor { remaining: 2 })
        }

        fn step(
            &self,
            input: &BindingCompilerInput<'_>,
            mut cursor: Self::Cursor,
            budget: &mut WorkBudget,
        ) -> BindingCompilerStep<Self::Cursor, Self::Artifact> {
            if budget.consume(WorkClass::BindingPolls, 1).is_err() {
                return BindingCompilerStep::Pending(cursor);
            }
            cursor.remaining -= 1;
            if cursor.remaining != 0 {
                return BindingCompilerStep::Pending(cursor);
            }
            let target: Box<str> = input.resolved_target().into();
            let footprint = BindingArtifactFootprint::new(1, target.len() as u64);
            let artifact = if input.role() == BindingArtifactRole::ProducerRoute {
                BindingArtifact::producer_route(
                    self.compatibility,
                    footprint,
                    route_reservation(),
                    MockArtifact { target },
                )
            } else {
                BindingArtifact::new(self.compatibility, footprint, MockArtifact { target })
            };
            BindingCompilerStep::Complete(artifact)
        }

        fn abort(&self, _cursor: Self::Cursor) {}
    }

    struct PendingCompiler {
        limit: u64,
        charge: u64,
        seen: core::cell::Cell<u64>,
    }

    impl BindingCompilerExtension for PendingCompiler {
        type Cursor = u8;
        type Artifact = MockArtifact;

        fn compatibility(&self) -> BindingArtifactCompatibility {
            registration_identity().artifact_compatibility()
        }

        fn bounds(&self, _: &BindingCompilerInput<'_>) -> CoreResult<BindingCompilerBounds> {
            Ok(BindingCompilerBounds::new(
                BindingArtifactFootprint::new(1, 1),
                1,
                0,
                self.limit,
            ))
        }

        fn start(&self, _: &BindingCompilerInput<'_>) -> CoreResult<u8> {
            Ok(0)
        }

        fn step(
            &self,
            _: &BindingCompilerInput<'_>,
            cursor: u8,
            budget: &mut WorkBudget,
        ) -> BindingCompilerStep<u8, MockArtifact> {
            let available = budget.remaining(WorkClass::BindingPolls);
            self.seen.set(available);
            assert_eq!(budget.remaining(WorkClass::HandlerSteps), 0);
            budget
                .consume(WorkClass::BindingPolls, self.charge.min(available))
                .unwrap();
            BindingCompilerStep::Pending(cursor + 1)
        }

        fn abort(&self, _: u8) {}
    }

    #[test]
    fn compiler_poll_allowance_cannot_be_renewed_by_fresh_turns() {
        let td = thing();
        for (limit, charge) in [(1, 1), (2, 0), (4, 2)] {
            let registration = StaticBindingCompilerRegistration::new(PendingCompiler {
                limit,
                charge,
                seen: core::cell::Cell::new(0),
            });
            let registrations = [&registration];
            let input = PlanBuildInput::new(&td, &registrations[..], PlanSetGeneration::INITIAL);
            let compiler = compiler();
            let mut cursor = compiler.start(&input).unwrap();
            let mut left = limit;
            let mut calls = 0;
            for turn in [1, 0, 8, 8] {
                let mut budget = WorkBudget::new()
                    .with_remaining(WorkClass::BindingPolls, turn)
                    .with_remaining(WorkClass::HandlerSteps, 7);
                registration.compiler().seen.set(0);
                let step = compiler.step(&input, cursor, &mut budget);
                let allowance = turn.min(left);
                assert_eq!(registration.compiler().seen.get(), allowance);
                let spent = allowance.min(charge.max(1));
                left -= spent;
                calls += u8::from(spent != 0);
                assert_eq!(budget.remaining(WorkClass::BindingPolls), turn - spent);
                assert_eq!(budget.remaining(WorkClass::HandlerSteps), 7);
                cursor = match step {
                    PlanBuildStep::Pending(cursor) if left > 0 => cursor,
                    PlanBuildStep::Failed(failure) if left == 0 => {
                        assert!(matches!(failure.error(), CoreError::InternalInvariant(_)));
                        let (_, cursor) = failure.into_parts();
                        assert!(matches!(cursor.state, PropertyReadBuildState::Compiling {
                            compiler_cursor, remaining: 0, ..
                        } if compiler_cursor == calls));
                        let PlanBuildStep::Failed(exhausted) =
                            compiler.step(&input, cursor, &mut budget)
                        else {
                            panic!("an exhausted job must stay terminal");
                        };
                        let mut fresh =
                            WorkBudget::new().with_remaining(WorkClass::BindingPolls, 1);
                        assert!(matches!(
                            compiler.step(&input, exhausted.into_parts().1, &mut fresh),
                            PlanBuildStep::Failed(_)
                        ));
                        assert_eq!(fresh.remaining(WorkClass::BindingPolls), 1);
                        break;
                    }
                    other => panic!("unexpected compiler result: {other:?}"),
                };
            }
            assert_eq!(left, 0);
        }
    }

    struct RefusingCompiler {
        polls: u64,
        inspections: core::cell::Cell<u32>,
        starts: core::cell::Cell<u32>,
    }

    impl BindingCompilerExtension for RefusingCompiler {
        type Cursor = ();
        type Artifact = MockArtifact;

        fn compatibility(&self) -> BindingArtifactCompatibility {
            registration_identity().artifact_compatibility()
        }

        fn bounds(&self, _: &BindingCompilerInput<'_>) -> CoreResult<BindingCompilerBounds> {
            self.inspections.set(self.inspections.get() + 1);
            Ok(BindingCompilerBounds::new(
                BindingArtifactFootprint::new(1, 1),
                0,
                0,
                self.polls,
            ))
        }

        fn start(&self, _: &BindingCompilerInput<'_>) -> CoreResult<()> {
            self.starts.set(self.starts.get() + 1);
            Err(CoreError::Backpressure(ErrorContext::new(
                ErrorPhase::Prepare,
                RetryClass::Safe,
            )))
        }

        fn step(
            &self,
            _: &BindingCompilerInput<'_>,
            _: (),
            _: &mut WorkBudget,
        ) -> BindingCompilerStep<(), MockArtifact> {
            panic!("a refused compiler started stepping");
        }

        fn abort(&self, _: ()) {}
    }

    #[test]
    fn refused_static_start_cannot_replay_on_the_returned_build_cursor() {
        let td = thing();
        for polls in [1, 0] {
            let registrations = [StaticBindingCompilerRegistration::new(RefusingCompiler {
                polls,
                inspections: core::cell::Cell::new(0),
                starts: core::cell::Cell::new(0),
            })];
            let input = PlanBuildInput::new(&td, &registrations[..], PlanSetGeneration::INITIAL);
            let compiler = compiler();
            let cursor = compiler.start(&input).unwrap();
            let mut turn = WorkBudget::new().with_remaining(WorkClass::BindingPolls, 1);
            let PlanBuildStep::Failed(first) = compiler.step(&input, cursor, &mut turn) else {
                panic!("invalid or refused start must fail the job");
            };
            let (cause, mut cursor) = first.into_parts();
            if polls == 0 {
                assert!(matches!(cause, CoreError::InternalInvariant(_)));
            } else {
                assert!(matches!(cause, CoreError::Backpressure(_)));
            }
            assert!(turn.is_exhausted());
            for available in [0, 0, 1, 5] {
                turn.set_remaining(WorkClass::BindingPolls, available);
                let PlanBuildStep::Failed(failure) = compiler.step(&input, cursor, &mut turn)
                else {
                    panic!("the refused cursor must stay terminal");
                };
                let (error, returned) = failure.into_parts();
                assert_eq!(error, cause);
                assert_eq!(turn.remaining(WorkClass::BindingPolls), available);
                cursor = returned;
            }
            assert_eq!(registrations[0].compiler().inspections.get(), 1);
            assert_eq!(registrations[0].compiler().starts.get(), polls as u32);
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

    fn build_static(step_budget: u64) -> PlanBuildOutput<MockArtifact> {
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
            let mut budget = WorkBudget::new().with_remaining(WorkClass::BindingPolls, step_budget);
            cursor = match compiler.step(&input, cursor, &mut budget) {
                PlanBuildStep::Pending(cursor) => cursor,
                PlanBuildStep::Complete(output) => return output,
                PlanBuildStep::Failed(failure) => {
                    panic!("property-read build failed: {:?}", failure.error())
                }
            };
        }
    }

    #[test]
    fn zero_budget_preserves_start_and_owned_output_survives_inputs() {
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
            let cursor = compiler.start(&input).expect("build cursor");
            let mut zero = WorkBudget::new();
            let cursor = match compiler.step(&input, cursor, &mut zero) {
                PlanBuildStep::Pending(cursor)
                    if matches!(&cursor.state, PropertyReadBuildState::Start) =>
                {
                    cursor
                }
                _ => panic!("zero budget advanced the planner"),
            };
            let mut first = WorkBudget::new().with_remaining(WorkClass::BindingPolls, 1);
            let cursor = match compiler.step(&input, cursor, &mut first) {
                PlanBuildStep::Pending(cursor) => cursor,
                _ => panic!("first compiler step must remain pending"),
            };
            let mut second = WorkBudget::new().with_remaining(WorkClass::BindingPolls, 1);
            match compiler.step(&input, cursor, &mut second) {
                PlanBuildStep::Complete(output) => output,
                _ => panic!("second compiler step must complete"),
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

    #[test]
    fn step_budget_partition_does_not_change_output() {
        assert_eq!(build_static(1), build_static(2));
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
        let cursor = compiler.start(&input).expect("Producer-route cursor");
        let mut budget = WorkBudget::new().with_remaining(WorkClass::BindingPolls, 2);
        let output = match compiler.step(&input, cursor, &mut budget) {
            PlanBuildStep::Complete(output) => output,
            PlanBuildStep::Pending(cursor) => match compiler.step(&input, cursor, &mut budget) {
                PlanBuildStep::Complete(output) => output,
                other => panic!("Producer-route compiler did not complete: {other:?}"),
            },
            PlanBuildStep::Failed(failure) => {
                panic!("Producer-route compiler failed: {:?}", failure.error())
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
