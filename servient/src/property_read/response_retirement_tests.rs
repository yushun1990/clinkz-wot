use super::*;
use clinkz_wot_core::{
    CorrelationId, HandlerSlotId, InteractionInput, InteractionOutput, NoCleanupSuccessor, Payload,
};
use clinkz_wot_foundation::{BenchmarkStaticReferenceV1, Generation, StaticResourceProfile};
use clinkz_wot_property_read_binding_fixture::{MockLifecyclePhase, static_property_read_fixture};
use clinkz_wot_td::{
    affordance::{InteractionHelper, PropertyAffordance},
    data_schema::DataSchema,
    form::Form,
};
use core::{cell::Cell, task::Waker};

struct ReadOnce(Cell<bool>);

impl ReadPropertyHandler for ReadOnce {
    fn handle(&self, _: HandlerContext<'_>, _: &InteractionInput) -> CoreResult<InteractionOutput> {
        assert!(!self.0.replace(true), "dispatched the same read twice");
        Ok(InteractionOutput::with_data(Payload::new(
            &b"42"[..],
            "application/json",
        )))
    }
}

fn step(cell: &mut impl StaticServient, cleanup_items: u64) -> StepStatus<()> {
    let mut budget = WorkBudget::new()
        .with_remaining(WorkClass::BindingPolls, 1)
        .with_remaining(WorkClass::HandlerSteps, 1)
        .with_remaining(WorkClass::CleanupItems, cleanup_items);
    cell.step(&mut Context::from_waker(Waker::noop()), &mut budget)
}

fn retire_response(
    synchronous: bool,
    outcome: fn(BindingRouteKey, CorrelationId) -> BindingCallSettlement<BindingDeliveryOutcome>,
) {
    let td = Thing::builder("Tank")
        .id("urn:test:response-retirement")
        .nosec()
        .property(
            "level",
            PropertyAffordance::builder(DataSchema::number())
                .form(Form::read_property("mock://tank/level").build().unwrap())
                .build()
                .unwrap(),
        )
        .build()
        .unwrap();
    let thing = ThingSlotId::new(SlotIndex::new(0), Generation::INITIAL);
    let handler_slot = HandlerSlotId::new(thing.slot(), thing.generation());
    for (fail_poll, fail_ack) in [(true, true), (false, true), (false, false)] {
        if synchronous && fail_poll {
            continue;
        }
        let (binding, probe) = static_property_read_fixture();
        let handler = ReadOnce(Cell::new(false));
        let mut cell = StaticServientBuilder::new(
            td.clone(),
            thing,
            BenchmarkStaticReferenceV1::LIMITS.clone(),
            Deadline::NONE,
        )
        .binding_registration(binding)
        .read_property_handler(
            "level",
            StaticHandlerRegistration::new(handler_slot, &handler, HandlerFootprint::new(1, 0, 0)),
        )
        .build_cell()
        .unwrap();
        for _ in 0..32 {
            if cell.expose == ExposeState::Serving {
                break;
            }
            step(&mut cell, 1);
        }
        assert_eq!(cell.expose, ExposeState::Serving);
        probe.enqueue_property_read("level", InteractionInput::empty());
        step(&mut cell, 1); // Accept and dispatch.
        let route = cell.route.key.unwrap();
        let correlation = probe.last_accepted_correlation().unwrap();
        let expected = outcome(route, correlation);
        let cleanup =
            ErrorContext::new(ErrorPhase::Cleanup, RetryClass::Safe).with_correlation(correlation);
        let poll_error = CoreError::Backpressure(cleanup.clone());
        let ack_error = CoreError::Cleanup(cleanup);
        let mut cause = CoreError::Cancelled(
            ErrorContext::new(ErrorPhase::Cleanup, RetryClass::Never).with_thing(thing),
        );
        if synchronous {
            let BindingCallSettlement::Returned(result) = outcome(route, correlation) else {
                unreachable!("synchronous delivery cannot be cancelled");
            };
            if let BindingDeliveryOutcome::Failed(error) = &result {
                cause = error.error().clone();
            }
            probe.set_synchronous_response(result, fail_ack.then(|| ack_error.clone()));
        } else {
            probe.defer_next_response();
            probe.set_response_retirement(
                fail_poll.then(|| poll_error.clone()),
                outcome(route, correlation),
                fail_ack.then(|| ack_error.clone()),
            );
        }

        step(&mut cell, 1); // Start spends the last poll before any acknowledgement.
        cell.begin_destroy().unwrap();
        if !synchronous {
            assert_eq!(cell.route.state.phase, StaticRoutePhase::Delivering);
            step(&mut cell, 0); // Pending cancellation.
            if fail_poll {
                step(&mut cell, 1);
                assert_eq!(
                    cell.disposition
                        .first_failure
                        .as_ref()
                        .unwrap()
                        .core_error(),
                    &poll_error
                );
            }
            assert_eq!(cell.disposition.cleanup_cause.as_ref(), Some(&cause));
            assert_eq!(cell.route.state.phase, StaticRoutePhase::Delivering);
            assert!(!cell.route.state.response.is_vacant());
            assert_eq!(probe.response_settlements(), 0);

            step(&mut cell, 1); // Settle the pending delivery.
        }
        let assert_evidence = |cell: &StaticPropertyReadServient<'_, _, _>,
                               acknowledgement: Option<&CoreError>| {
            let Some(InFlightState::Delivering {
                route: owner,
                correlation: id,
                settlement,
                acknowledgement_failure,
            }) = &cell.in_flight
            else {
                panic!("lost the original delivery");
            };
            assert_eq!((*owner, *id), (route, correlation));
            assert_eq!(settlement.as_ref(), Some(&expected));
            assert_eq!(acknowledgement_failure.as_ref(), acknowledgement);
            assert_eq!(cell.disposition.cleanup_cause.as_ref(), Some(&cause));
            let first_failure = match &expected {
                _ if fail_poll => Some(&poll_error),
                BindingCallSettlement::Returned(BindingDeliveryOutcome::Failed(error)) => {
                    Some(error.error())
                }
                _ => acknowledgement,
            };
            assert_eq!(
                cell.disposition
                    .first_failure
                    .as_ref()
                    .map(LifecycleFailure::core_error),
                first_failure
            );
            assert_eq!(probe.response_settlements(), 1);
        };
        assert_eq!(cell.route.state.phase, StaticRoutePhase::SettledResponse);
        assert_eq!(cell.route.state.response.is_vacant(), synchronous);
        assert_evidence(&cell, None);
        if fail_ack {
            step(&mut cell, 1);
            assert_eq!(cell.route.state.phase, StaticRoutePhase::SettledResponse);
            assert_eq!(cell.route.state.response.is_vacant(), synchronous);
            if !synchronous {
                let reply = cell.route.state.response.response().opportunity();
                assert_eq!((*reply.route(), reply.correlation()), (route, correlation));
            }
            assert_evidence(&cell, Some(&ack_error));
        }
        step(&mut cell, 1); // Successful acknowledgement releases any native slot.
        assert!(cell.route.state.response.is_vacant());
        assert_evidence(&cell, fail_ack.then_some(&ack_error));
        step(&mut cell, 1); // Shutdown has returned but the route still owns its backing.
        assert_eq!(cell.route.state.phase, StaticRoutePhase::FinalizingCleanup);
        assert_evidence(&cell, fail_ack.then_some(&ack_error));
        assert!(matches!(step(&mut cell, 1), StepStatus::Terminal(())));
        assert!(matches!(step(&mut cell, 1), StepStatus::Idle));
        let failed = fail_poll
            || fail_ack
            || matches!(
                expected,
                BindingCallSettlement::Returned(BindingDeliveryOutcome::Failed(_))
            );
        assert_eq!(
            cell.expose,
            if failed {
                ExposeState::Failed
            } else {
                ExposeState::Destroyed
            }
        );
        assert_eq!(cell.disposition.cleanup_cause.as_ref(), Some(&cause));
        assert!(cell.in_flight.is_none() && cell.route.state.route.is_vacant());
        assert_eq!(
            probe.lifecycle_starts(MockLifecyclePhase::ResponseDelivery),
            1
        );
        assert_eq!(probe.response_settlements(), 1);
        assert_eq!(probe.outstanding_counts(), (0, 0, 0, 0));
        assert_eq!(probe.artifact_drops(), 1);
    }
}

#[test]
fn late_failed_delivery_keeps_the_native_error_on_the_original_response() {
    retire_response(false, |route, correlation| {
        BindingCallSettlement::Returned(BindingDeliveryOutcome::Failed(
            BindingOperationalError::for_route(
                route,
                CoreError::Binding(
                    ErrorContext::new(ErrorPhase::Delivery, RetryClass::CallerDecision)
                        .with_correlation(correlation)
                        .with_redacted_cause(481, "late delivery failure"),
                ),
            ),
        ))
    });
}

#[test]
fn late_delivered_response_survives_acknowledgement_retries() {
    retire_response(false, |_, _| {
        BindingCallSettlement::Returned(BindingDeliveryOutcome::Delivered)
    });
}

#[test]
fn native_response_cancellation_keeps_its_disposition_and_retry_class() {
    retire_response(false, |_, _| BindingCallSettlement::Cancelled {
        retry_class: RetryClass::CallerDecision,
        disposition: BindingCancellationDisposition::Complete {
            successor: NoCleanupSuccessor,
        },
    });
}

#[test]
fn synchronous_success_needs_no_response_slot_through_acknowledgement() {
    retire_response(true, |_, _| {
        BindingCallSettlement::Returned(BindingDeliveryOutcome::Delivered)
    });
}

#[test]
fn synchronous_failure_needs_no_response_slot_through_acknowledgement() {
    retire_response(true, |route, correlation| {
        BindingCallSettlement::Returned(BindingDeliveryOutcome::Failed(
            BindingOperationalError::for_route(
                route,
                CoreError::Binding(
                    ErrorContext::new(ErrorPhase::Delivery, RetryClass::CallerDecision)
                        .with_correlation(correlation)
                        .with_redacted_cause(482, "synchronous delivery failure"),
                ),
            ),
        ))
    });
}
