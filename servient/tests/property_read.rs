mod support;

use core::task::Context;

use clinkz_wot_core::{
    CoreResult, Deadline, ReadPropertyHandler, StaticHandlerRegistration, StepStatus, ThingSlotId,
};
use clinkz_wot_foundation::{ResourceLimits, WorkBudget};
use clinkz_wot_planning::StaticBindingPreparation;
use clinkz_wot_servient::{StaticServient, StaticServientBuilder};
use clinkz_wot_td::thing::Thing;

/// Type-checks the complete application-static authoring boundary. The
/// builder, not this fixture, derives plan-set, route, activation, and cleanup
/// records from the production roots supplied here.
pub fn build_static_property_read<'h, B, H>(
    td: Thing,
    thing_slot: ThingSlotId,
    limits: ResourceLimits,
    deadline: Deadline,
    binding: StaticBindingPreparation<B>,
    handler: StaticHandlerRegistration<'h, H>,
) -> CoreResult<impl StaticServient + 'h>
where
    B: PrepareServerBinding + 'h,
    H: ReadPropertyHandler + 'h,
{
    StaticServientBuilder::new(td, thing_slot, limits, deadline)
        .binding_registration(binding)
        .read_property_handler("level", handler)
        .build()
}

/// Drives the real manually progressed product boundary with caller-owned
/// wake and budget policy only.
pub fn step_static_property_read(
    servient: &mut impl StaticServient,
    cx: &mut Context<'_>,
    budget: &mut WorkBudget,
) -> StepStatus<()> {
    servient.step(cx, budget)
}

/// Closes static route selection before the caller continues bounded cleanup.
pub fn begin_static_property_read_destroy(servient: &mut impl StaticServient) -> CoreResult<()> {
    servient.begin_destroy()
}

#[cfg(test)]
mod tests {
    use core::sync::atomic::{AtomicU32, Ordering};
    use core::task::{Context, Poll, Waker};
    use std::sync::Arc;

    use super::support::property_read_binding::{
        MockLifecyclePhase, StaticPropertyReadProbe, static_property_read_fixture,
        static_property_read_readiness_failure_fixture,
    };
    use clinkz_wot_core::{
        CoreResult, HandlerContext, HandlerFootprint, HandlerSlotId, InteractionInput,
        InteractionOutput, Payload, ReadPropertyHandler, StaticHandlerRegistration, StepStatus,
        ThingSlotId,
    };
    use clinkz_wot_foundation::{
        BenchmarkStaticReferenceV1, Generation, SlotIndex, StaticResourceProfile, WorkBudget,
        WorkClass,
    };
    use clinkz_wot_td::{
        affordance::{InteractionHelper, PropertyAffordance},
        data_schema::DataSchema,
        form::Form,
        thing::Thing,
    };

    use super::{
        StaticServient, begin_static_property_read_destroy, build_static_property_read,
        step_static_property_read,
    };

    fn thing() -> Thing {
        Thing::builder("Tank")
            .id("urn:fixture:wp400-static-property-read")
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
            .expect("valid Thing")
    }

    struct Handler {
        calls: Arc<AtomicU32>,
    }

    impl ReadPropertyHandler for Handler {
        fn handle(
            &self,
            _context: HandlerContext<'_>,
            _input: &InteractionInput,
        ) -> CoreResult<InteractionOutput> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(InteractionOutput::with_data(Payload::new(
                b"42".to_vec(),
                "application/json",
            )))
        }
    }

    struct MissingPayloadHandler {
        calls: Arc<AtomicU32>,
    }

    impl ReadPropertyHandler for MissingPayloadHandler {
        fn handle(
            &self,
            _context: HandlerContext<'_>,
            _input: &InteractionInput,
        ) -> CoreResult<InteractionOutput> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(InteractionOutput::empty())
        }
    }

    fn drive_until_idle(servient: &mut impl StaticServient, cx: &mut Context<'_>) {
        for _ in 0..32 {
            let mut budget = WorkBudget::new()
                .with_remaining(WorkClass::BindingPolls, 8)
                .with_remaining(WorkClass::HandlerSteps, 1)
                .with_remaining(WorkClass::CleanupItems, 8);
            if matches!(
                step_static_property_read(servient, cx, &mut budget),
                StepStatus::Idle
            ) {
                return;
            }
        }
        panic!("bounded static fixture did not become idle");
    }

    fn compiled_route<'h>(
        handler: &'h Handler,
        cx: &mut Context<'_>,
    ) -> (impl StaticServient + 'h, StaticPropertyReadProbe) {
        let (binding, probe) = static_property_read_fixture();
        let registration = StaticHandlerRegistration::new(
            HandlerSlotId::new(SlotIndex::new(0), Generation::INITIAL),
            handler,
            HandlerFootprint::new(1, 0, 0),
        );
        let mut servient = build_static_property_read(
            thing(),
            ThingSlotId::new(SlotIndex::new(0), Generation::INITIAL),
            BenchmarkStaticReferenceV1::LIMITS.clone(),
            super::Deadline::NONE,
            binding,
            registration,
        )
        .unwrap();
        let mut compile = WorkBudget::new().with_remaining(WorkClass::BindingPolls, 1);
        let _ = servient.step(cx, &mut compile);
        assert!(compile.is_exhausted());
        let _ = servient.step(cx, &mut compile);
        assert_eq!(probe.preparation_side_effects(), 0);
        (servient, probe)
    }

    #[test]
    fn native_route_setup_waits_for_credit_after_compilation() {
        let handler = Handler {
            calls: Arc::new(AtomicU32::new(0)),
        };
        let mut cx = Context::from_waker(Waker::noop());
        let (mut first, probe) = compiled_route(&handler, &mut cx);
        let (mut sibling, other) = compiled_route(&handler, &mut cx);
        for phase in [
            MockLifecyclePhase::Prepare,
            MockLifecyclePhase::Readiness,
            MockLifecyclePhase::Activate,
            MockLifecyclePhase::Commit,
        ] {
            let mut shared = WorkBudget::new().with_remaining(WorkClass::BindingPolls, 1);
            let _ = first.step(&mut cx, &mut shared);
            assert!(shared.is_exhausted());
            assert_eq!(probe.lifecycle_starts(phase), 1);
            let _ = sibling.step(&mut cx, &mut shared);
            assert_eq!(other.preparation_side_effects(), 0);

            // Each start is pending in this fixture. Pay for its completion,
            // then try to start the next phase with the exhausted turn.
            shared.set_remaining(WorkClass::BindingPolls, 1);
            let _ = first.step(&mut cx, &mut shared);
            assert!(shared.is_exhausted());
            let _ = first.step(&mut cx, &mut shared);
            if phase == MockLifecyclePhase::Prepare {
                assert_eq!(probe.lifecycle_starts(MockLifecyclePhase::Readiness), 0);
            }
        }
        drive_until_idle(&mut first, &mut cx);
        assert_eq!(probe.preparation_side_effects(), 1);
        first.begin_destroy().unwrap();
        sibling.begin_destroy().unwrap();
        drive_until_idle(&mut first, &mut cx);
        drive_until_idle(&mut sibling, &mut cx);
        assert_eq!(other.preparation_side_effects(), 0);
        assert_eq!((probe.artifact_drops(), other.artifact_drops()), (1, 1));
    }

    #[test]
    fn cancellation_abort_and_acknowledgement_each_need_their_own_poll() {
        let handler = Handler {
            calls: Arc::new(AtomicU32::new(0)),
        };
        let mut cx = Context::from_waker(Waker::noop());
        let (mut route, probe) = compiled_route(&handler, &mut cx);
        let mut turn = WorkBudget::new().with_remaining(WorkClass::BindingPolls, 1);
        let _ = route.step(&mut cx, &mut turn);
        route.begin_destroy().unwrap();
        for (cancel, abort, release) in [(0, 0, 0), (1, 0, 0), (1, 1, 0), (1, 1, 1)] {
            let _ = route.step(&mut cx, &mut turn);
            assert!(turn.is_exhausted());
            let _ = route.step(&mut cx, &mut turn);
            assert_eq!(
                probe.lifecycle_cancellations(MockLifecyclePhase::Prepare),
                cancel
            );
            assert_eq!(probe.aborted_routes(), abort);
            assert_eq!(probe.artifact_drops(), release);
            turn.set_remaining(WorkClass::BindingPolls, 1);
        }
    }

    #[test]
    fn accepted_request_keeps_its_reply_until_delivery_is_funded() {
        let handler = Handler {
            calls: Arc::new(AtomicU32::new(0)),
        };
        let mut cx = Context::from_waker(Waker::noop());
        let (mut route, probe) = compiled_route(&handler, &mut cx);
        drive_until_idle(&mut route, &mut cx);
        probe.enqueue_property_read("level", InteractionInput::empty());
        let mut turn = WorkBudget::new()
            .with_remaining(WorkClass::BindingPolls, 1)
            .with_remaining(WorkClass::HandlerSteps, 1);
        let _ = route.step(&mut cx, &mut turn);
        assert!(turn.is_exhausted());
        let _ = route.step(&mut cx, &mut turn);
        assert_eq!(handler.calls.load(Ordering::SeqCst), 1);
        assert_eq!(probe.delivered_responses(), 0);
        turn.set_remaining(WorkClass::BindingPolls, 1);
        let _ = route.step(&mut cx, &mut turn);
        assert!(turn.is_exhausted());
        assert_eq!(probe.delivered_responses(), 1);
        route.begin_destroy().unwrap();
        drive_until_idle(&mut route, &mut cx);
        assert_eq!(handler.calls.load(Ordering::SeqCst), 1);
        assert_eq!(probe.artifact_drops(), 1);
    }

    #[test]
    fn static_runner_retains_request_and_completes_deactivation() {
        let (binding, probe) = static_property_read_fixture();
        let thing_slot = ThingSlotId::new(SlotIndex::new(0), Generation::INITIAL);
        let calls = Arc::new(AtomicU32::new(0));
        let handler = Handler {
            calls: Arc::clone(&calls),
        };
        let registration = StaticHandlerRegistration::new(
            HandlerSlotId::new(SlotIndex::new(0), Generation::INITIAL),
            &handler,
            HandlerFootprint::new(1, 0, 0),
        );
        let mut servient = build_static_property_read(
            thing(),
            thing_slot,
            BenchmarkStaticReferenceV1::LIMITS.clone(),
            clinkz_wot_core::Deadline::NONE,
            binding,
            registration,
        )
        .expect("complete static Servient");

        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        drive_until_idle(&mut servient, &mut cx);
        assert_eq!(
            probe.prepared_target().as_deref(),
            Some("mock://tank/level")
        );
        assert_eq!(probe.artifact_drops(), 0);

        probe.enqueue_property_read("level", InteractionInput::empty());
        let mut exhausted = WorkBudget::new().with_remaining(WorkClass::BindingPolls, 8);
        let _ = step_static_property_read(&mut servient, &mut cx, &mut exhausted);
        assert_eq!(calls.load(Ordering::SeqCst), 0);
        assert_eq!(probe.outstanding_counts(), (1, 0, 1, 0));

        drive_until_idle(&mut servient, &mut cx);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(probe.delivered_responses(), 1);

        begin_static_property_read_destroy(&mut servient)
            .expect("accepted static destroy transaction");
        drive_until_idle(&mut servient, &mut cx);
        assert_eq!(probe.outstanding_counts(), (0, 0, 0, 0));
        assert_eq!(probe.poll_after_close(&mut cx), Poll::Ready(false));
        assert_eq!(probe.artifact_drops(), 1);
    }

    #[test]
    fn static_readiness_failure_returns_route_to_abort_cleanup() {
        let (binding, probe) = static_property_read_readiness_failure_fixture();
        let thing_slot = ThingSlotId::new(SlotIndex::new(0), Generation::INITIAL);
        let handler = Handler {
            calls: Arc::new(AtomicU32::new(0)),
        };
        let registration = StaticHandlerRegistration::new(
            HandlerSlotId::new(SlotIndex::new(0), Generation::INITIAL),
            &handler,
            HandlerFootprint::new(1, 0, 0),
        );
        let mut servient = build_static_property_read(
            thing(),
            thing_slot,
            BenchmarkStaticReferenceV1::LIMITS.clone(),
            clinkz_wot_core::Deadline::NONE,
            binding,
            registration,
        )
        .expect("complete static Servient");

        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        drive_until_idle(&mut servient, &mut cx);

        assert_eq!(probe.aborted_routes(), 1);
        assert_eq!(probe.outstanding_counts(), (0, 0, 0, 0));
        assert_eq!(probe.artifact_drops(), 1);
    }

    #[test]
    fn static_validation_failure_is_delivered_once_and_fully_cleaned_up() {
        let (binding, probe) = static_property_read_fixture();
        let thing_slot = ThingSlotId::new(SlotIndex::new(0), Generation::INITIAL);
        let calls = Arc::new(AtomicU32::new(0));
        let handler = MissingPayloadHandler {
            calls: Arc::clone(&calls),
        };
        let registration = StaticHandlerRegistration::new(
            HandlerSlotId::new(SlotIndex::new(0), Generation::INITIAL),
            &handler,
            HandlerFootprint::new(1, 0, 0),
        );
        let mut servient = build_static_property_read(
            thing(),
            thing_slot,
            BenchmarkStaticReferenceV1::LIMITS.clone(),
            clinkz_wot_core::Deadline::NONE,
            binding,
            registration,
        )
        .expect("complete static Servient");

        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        drive_until_idle(&mut servient, &mut cx);
        probe.enqueue_property_read("level", InteractionInput::empty());
        drive_until_idle(&mut servient, &mut cx);

        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(probe.delivered_responses(), 1);
        assert_eq!(probe.delivered_validation_errors(), 1);
        assert_eq!(probe.outstanding_counts(), (1, 0, 0, 0));

        begin_static_property_read_destroy(&mut servient)
            .expect("accepted static destroy transaction");
        drive_until_idle(&mut servient, &mut cx);
        assert_eq!(probe.delivered_responses(), 1);
        assert_eq!(probe.delivered_validation_errors(), 1);
        assert_eq!(probe.outstanding_counts(), (0, 0, 0, 0));
        assert_eq!(probe.poll_after_close(&mut cx), Poll::Ready(false));
        assert_eq!(probe.artifact_drops(), 1);
    }
}

use clinkz_wot_planning::PrepareServerBinding;
