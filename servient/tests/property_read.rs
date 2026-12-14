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
    use core::cell::RefCell;
    use core::sync::atomic::{AtomicU32, Ordering};
    use core::task::{Context, Poll, Waker};
    use std::sync::Arc;

    use super::support::property_read_binding::{
        MockLifecyclePhase, StaticPropertyReadProbe, static_property_read_fixture,
        static_property_read_readiness_failure_fixture,
    };
    use clinkz_wot_core::{
        CoreResult, HandlerContext, HandlerFootprint, HandlerSlotId, InteractionInput,
        InteractionOutput, Payload, PendingWorkClass, ReadPropertyHandler,
        StaticHandlerRegistration, StepStatus, ThingSlotId, interaction_output_backing,
    };
    use clinkz_wot_foundation::{
        BenchmarkStaticReferenceV1, Generation, ResourceKind, ResourceLimits, SlotIndex,
        StaticResourceProfile, WorkBudget, WorkClass,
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

    struct OneReply(RefCell<Option<InteractionOutput>>);

    impl ReadPropertyHandler for OneReply {
        fn handle(
            &self,
            _context: HandlerContext<'_>,
            _input: &InteractionInput,
        ) -> CoreResult<InteractionOutput> {
            Ok(self.0.take().expect("one handler entry"))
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

    fn fixture_route<'h>(
        handler: &'h impl ReadPropertyHandler,
        limits: ResourceLimits,
    ) -> (impl StaticServient + 'h, StaticPropertyReadProbe) {
        let (binding, probe) = static_property_read_fixture();
        let registration = StaticHandlerRegistration::new(
            HandlerSlotId::new(SlotIndex::new(0), Generation::INITIAL),
            handler,
            HandlerFootprint::new(1, 0, 0),
        );
        let servient = build_static_property_read(
            thing(),
            ThingSlotId::new(SlotIndex::new(0), Generation::INITIAL),
            limits,
            super::Deadline::NONE,
            binding,
            registration,
        )
        .unwrap();
        (servient, probe)
    }

    fn compiled_route<'h>(
        handler: &'h Handler,
        cx: &mut Context<'_>,
    ) -> (impl StaticServient + 'h, StaticPropertyReadProbe) {
        let (mut servient, probe) =
            fixture_route(handler, BenchmarkStaticReferenceV1::LIMITS.clone());
        let mut compile = WorkBudget::new().with_remaining(WorkClass::BindingPolls, 1);
        let _ = servient.step(cx, &mut compile);
        assert!(compile.is_exhausted());
        let _ = servient.step(cx, &mut compile);
        assert_eq!(probe.preparation_side_effects(), 0);
        (servient, probe)
    }

    #[track_caller]
    fn assert_pending(status: StepStatus<()>, class: PendingWorkClass) {
        assert!(
            matches!(status, StepStatus::Progress { pending: Some(pending), .. } if pending.contains(class)),
            "expected {class:?}, got {status:?}"
        );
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
            let status = first.step(&mut cx, &mut shared);
            assert!(shared.is_exhausted());
            assert_eq!(probe.lifecycle_starts(phase), 1);
            if phase == MockLifecyclePhase::Readiness {
                assert_pending(status, PendingWorkClass::RouteReadiness);
                assert_pending(
                    first.step(&mut cx, &mut shared),
                    PendingWorkClass::RouteReadiness,
                );
            }
            let _ = sibling.step(&mut cx, &mut shared);
            assert_eq!(other.preparation_side_effects(), 0);

            // Each start is pending in this fixture. Pay for its completion,
            // then try to start the next phase with the exhausted turn.
            shared.set_remaining(WorkClass::BindingPolls, 1);
            let status = first.step(&mut cx, &mut shared);
            assert!(shared.is_exhausted());
            let empty = first.step(&mut cx, &mut shared);
            if phase == MockLifecyclePhase::Prepare {
                assert_eq!(probe.lifecycle_starts(MockLifecyclePhase::Readiness), 0);
                assert_pending(status, PendingWorkClass::RouteReadiness);
                assert_pending(empty, PendingWorkClass::RouteReadiness);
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
        probe.defer_next_response();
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
        assert_pending(
            route.step(&mut cx, &mut turn),
            PendingWorkClass::ResponseDelivery,
        );
        assert!(turn.is_exhausted());
        assert_pending(
            route.step(&mut cx, &mut turn),
            PendingWorkClass::ResponseDelivery,
        );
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
    fn destroying_a_route_retires_the_original_reply_at_each_yield() {
        for (handler_steps, binding_polls) in [(0, 1), (1, 1), (1, 2)] {
            let handler = Handler {
                calls: Arc::new(AtomicU32::new(0)),
            };
            let mut cx = Context::from_waker(Waker::noop());
            let (mut route, probe) = compiled_route(&handler, &mut cx);
            drive_until_idle(&mut route, &mut cx);
            probe.defer_next_response();
            probe.enqueue_property_read("level", InteractionInput::empty());
            let mut turn = WorkBudget::new()
                .with_remaining(WorkClass::BindingPolls, binding_polls)
                .with_remaining(WorkClass::HandlerSteps, handler_steps);
            let _ = route.step(&mut cx, &mut turn);
            let correlation = probe.last_accepted_correlation().unwrap();
            let native_delivery_started = u32::from(binding_polls == 2);
            assert_eq!(handler.calls.load(Ordering::SeqCst), handler_steps as u32);
            assert_eq!(
                probe.lifecycle_starts(MockLifecyclePhase::ResponseDelivery),
                native_delivery_started
            );
            assert_eq!(probe.response_settlements(), 0);

            route.begin_destroy().unwrap();
            let mut short = WorkBudget::new()
                .with_remaining(WorkClass::BindingPolls, 1)
                .with_remaining(WorkClass::HandlerSteps, 1);
            let expected = if native_delivery_started == 0 {
                PendingWorkClass::RouteCleanup
            } else {
                PendingWorkClass::Cleanup
            };
            assert_pending(route.step(&mut cx, &mut short), expected);
            assert_pending(route.step(&mut cx, &mut short), expected);
            assert_eq!(short.remaining(WorkClass::HandlerSteps), 1);
            assert_eq!(probe.outstanding_counts().2, 1);
            assert_eq!(probe.response_settlements(), 0);

            drive_until_idle(&mut route, &mut cx);
            assert_eq!(handler.calls.load(Ordering::SeqCst), handler_steps as u32);
            assert_eq!(
                probe.lifecycle_starts(MockLifecyclePhase::ResponseDelivery),
                native_delivery_started
            );
            assert_eq!(
                probe.lifecycle_cancellations(MockLifecyclePhase::ResponseDelivery),
                native_delivery_started
            );
            assert_eq!(probe.delivered_responses(), 0);
            assert_eq!(probe.response_settlements(), 1);
            assert_eq!(probe.retired_correlation(), Some(correlation));
            assert_eq!(probe.outstanding_counts(), (0, 0, 0, 0));
            assert_eq!(probe.ingress_usage(), [(0, 0); 3]);
            assert_eq!(probe.artifact_drops(), 1);
        }
    }

    #[test]
    fn deferred_reply_checks_body_and_metadata_backing_before_retaining_success() {
        const LIMIT: u64 = 256;
        let regular = || Payload::new(&b"42"[..], "application/json");
        let mut oversized_media = String::with_capacity(512);
        oversized_media.push_str("application/json");
        let mut oversized_coding = String::with_capacity(512);
        oversized_coding.push_str("identity");
        for (payload, fits) in [
            (regular(), true),
            (Payload::new(vec![b'1'; 512], "application/json"), false),
            (Payload::new(&b"42"[..], oversized_media), false),
            (regular().with_content_coding(oversized_coding), false),
        ] {
            let owner = Arc::downgrade(&payload.body);
            let output = InteractionOutput::with_data(payload);
            let needed = interaction_output_backing(&output).unwrap() as u64;
            assert_eq!(needed <= LIMIT, fits);
            let handler = OneReply(RefCell::new(Some(output)));
            let mut limits = BenchmarkStaticReferenceV1::LIMITS.clone();
            assert!(limits.set(
                ResourceKind::BindingResponseBufferBytesPerRouteMax,
                Some(LIMIT)
            ));
            assert!(limits.set(
                ResourceKind::BindingResponseBufferBytesGlobalMax,
                Some(LIMIT)
            ));
            let (mut route, probe) = fixture_route(&handler, limits);
            let mut cx = Context::from_waker(Waker::noop());
            drive_until_idle(&mut route, &mut cx);
            probe.enqueue_property_read("level", InteractionInput::empty());
            let mut turn = WorkBudget::new()
                .with_remaining(WorkClass::BindingPolls, 1)
                .with_remaining(WorkClass::HandlerSteps, 1);
            assert_pending(
                route.step(&mut cx, &mut turn),
                PendingWorkClass::ResponseDelivery,
            );
            assert_eq!(probe.delivered_responses(), 0);
            assert_eq!(owner.strong_count(), usize::from(fits));

            drive_until_idle(&mut route, &mut cx);
            let delivered = probe.delivered_response().unwrap();
            assert_eq!(
                Some(delivered.correlation()),
                probe.last_accepted_correlation()
            );
            if fits {
                assert_eq!(delivered.payload(), Some(&b"42"[..]));
                assert!(delivered.error().is_none());
            } else {
                assert!(delivered.payload().is_none());
                assert_eq!(
                    delivered.error().unwrap().limit_details(),
                    Some((
                        ResourceKind::BindingResponseBufferBytesPerRouteMax,
                        LIMIT,
                        Some(needed),
                        None
                    ))
                );
            }
            assert_eq!(owner.strong_count(), 0);
            route.begin_destroy().unwrap();
            drive_until_idle(&mut route, &mut cx);
            assert_eq!(probe.response_settlements(), 1);
            assert_eq!(probe.outstanding_counts(), (0, 0, 0, 0));
        }
    }

    #[test]
    fn empty_turn_preserves_pending_route_shutdown() {
        let handler = Handler {
            calls: Arc::new(AtomicU32::new(0)),
        };
        let mut cx = Context::from_waker(Waker::noop());
        let (mut route, probe) = compiled_route(&handler, &mut cx);
        drive_until_idle(&mut route, &mut cx);
        route.begin_destroy().unwrap();
        let mut turn = WorkBudget::new().with_remaining(WorkClass::BindingPolls, 1);
        assert_pending(
            route.step(&mut cx, &mut turn),
            PendingWorkClass::RouteCleanup,
        );
        assert!(turn.is_exhausted());
        turn.set_remaining(WorkClass::CleanupItems, 1);
        assert_pending(
            route.step(&mut cx, &mut turn),
            PendingWorkClass::RouteCleanup,
        );
        assert_eq!(turn.remaining(WorkClass::CleanupItems), 1);
        assert_eq!(probe.outstanding_counts(), (1, 0, 0, 1));
        turn.set_remaining(WorkClass::BindingPolls, 1);
        assert_pending(
            route.step(&mut cx, &mut turn),
            PendingWorkClass::RouteCleanup,
        );
        assert!(turn.is_exhausted());
        assert_pending(
            route.step(&mut cx, &mut turn),
            PendingWorkClass::RouteCleanup,
        );
        assert_eq!(probe.artifact_drops(), 0);
        drive_until_idle(&mut route, &mut cx);
        assert_eq!(probe.outstanding_counts(), (0, 0, 0, 0));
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
