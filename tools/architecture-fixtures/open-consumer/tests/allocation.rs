#![cfg(feature = "prepare")]
use clinkz_wot_core::{CoreError, Operation, thing::AffordanceSite};
use clinkz_wot_foundation::*;
use clinkz_wot_planning::open_consumer::*;
use clinkz_wot_td::{semantic::ResolvedSemanticDocument, thing::Thing};
use independent_open_consumer::{prepare::*, *};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    sync::{Arc, atomic::Ordering},
};
struct Allocator;
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
thread_local! {
    static FAIL_AFTER: Cell<Option<usize>> = const { Cell::new(None) };
    static FAIL_SIZE: Cell<Option<usize>> = const { Cell::new(None) };
    static LARGEST_REQUEST: Cell<Option<usize>> = const { Cell::new(None) };
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = LARGEST_REQUEST.try_with(|peak| {
            if let Some(bytes) = peak.get() {
                peak.set(Some(bytes.max(layout.size())));
            }
        });
        let fail = FAIL_AFTER
            .try_with(|n| match n.get() {
                Some(0) => {
                    n.set(None);
                    true
                }
                Some(left) => {
                    n.set(Some(left - 1));
                    false
                }
                None => false,
            })
            .unwrap_or(false);
        let fail = fail
            || FAIL_SIZE
                .try_with(|size| {
                    if size.get() == Some(layout.size()) {
                        size.set(None);
                        true
                    } else {
                        false
                    }
                })
                .unwrap_or(false);
        if fail {
            std::ptr::null_mut()
        } else {
            unsafe { System.alloc(layout) }
        }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}

fn with_allocation_peak<T>(operation: impl FnOnce() -> T) -> (T, usize) {
    LARGEST_REQUEST.with(|peak| peak.set(Some(0)));
    let result = operation();
    let peak = LARGEST_REQUEST.with(|peak| peak.take().unwrap());
    (result, peak)
}

fn read_source() -> Thing {
    serde_json::from_str(
        r#"{
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "allocation",
        "security": ["none"],
        "securityDefinitions": {"none":{"scheme":"nosec"}},
        "properties": {"a":{"type":"integer","readOnly":true,"forms":[
            {"href":"linkedudp://127.0.0.1:39991/temperature"},
            {"href":"linkedudp://127.0.0.1:39992/temperature"}
        ]}}
    }"#,
    )
    .unwrap()
}

#[test]
fn a_refused_semantic_loan_is_allocation_free_until_the_form_is_acknowledged() {
    use clinkz_wot_td::{
        ValidatedForms, ValidatedProducerEvent, ValidatedProducerStep, ValidatedSemanticError,
        semantic::{RESOLUTION_WORK, SemanticError},
    };
    let mut td = read_source();
    td._metadata.title = Some("x".repeat(RESOLUTION_WORK as usize));
    let mut walk = ValidatedForms::new(&td).unwrap();
    let mut count = 0;
    loop {
        match walk.step().unwrap() {
            ValidatedProducerStep::Ready(ValidatedProducerEvent::Form(_)) => {
                for first in [true, false] {
                    let (error, peak) = with_allocation_peak(|| {
                        walk.with_current_form(|_, _| panic!("refused loan"))
                    });
                    assert!(matches!(
                        error,
                        Err(ValidatedSemanticError::Resolution(SemanticError::Limit))
                    ));
                    assert_eq!(peak > 0, first);
                }
                count += 1;
            }
            ValidatedProducerStep::Ready(_) => (),
            ValidatedProducerStep::Pending => continue,
            ValidatedProducerStep::Done => break,
        }
        walk.acknowledge();
    }
    assert_eq!(count, 2);
}

#[test]
fn semantic_arena_allocation_failure_refuses_the_assessment() {
    use std::sync::atomic::AtomicUsize;

    let td = read_source();
    let checks = Arc::new(AtomicUsize::new(0));
    let count = checks.clone();
    let target =
        preparation_target(1, Arc::new(Probe::default())).with_capabilities(move |_, _| {
            count.fetch_add(1, Ordering::Relaxed);
            false
        });
    let registry = ConsumerRegistry::try_new(vec![target]).unwrap_or_else(|_| panic!());
    let prepare = |form| {
        registry.prepare_required(
            &td,
            &[ConsumerOperation {
                site: AffordanceSite::Property("a"),
                operation: Operation::ReadProperty,
                selector: ConsumerSelector {
                    form,
                    ..Default::default()
                },
            }],
            |_| panic!("unexpected native job"),
        )
    };
    // Both controls admit the same TD. Only the unpinned one opens semantic loans.
    let (pinned, no_loan_peak) = with_allocation_peak(|| prepare(Some(2)));
    assert!(matches!(pinned, Err(CoreError::UnsupportedOperation(_))));
    assert_eq!(checks.load(Ordering::Relaxed), 0);
    let (unpinned, arena_block) = with_allocation_peak(|| prepare(None));
    assert!(matches!(unpinned, Err(CoreError::UnsupportedOperation(_))));
    assert_eq!(checks.load(Ordering::Relaxed), 2);
    let arena_bytes = ResolvedSemanticDocument::capacity_bytes() as usize;
    assert!(arena_block > no_loan_peak && (arena_bytes / 2..arena_bytes).contains(&arena_block));

    FAIL_SIZE.with(|size| size.set(Some(arena_block)));
    let result = prepare(None);
    FAIL_SIZE.with(|size| assert!(size.get().is_none()));
    assert!(matches!(result, Err(CoreError::Backpressure(_))));
    assert_eq!(checks.load(Ordering::Relaxed), 2);
}

#[test]
fn allocation_refusal_before_and_inside_native_start_preserves_the_cause_and_allows_retry() {
    let thing = read_source();
    for after in [0, 1, 2] {
        let probe = Arc::new(Probe::default());

        let registry = ConsumerRegistry::try_new(vec![preparation_target(1, probe.clone())])
            .unwrap_or_else(|_| panic!());
        let result = registry.prepare(&thing, ConsumerSelector::default(), |job| {
            FAIL_AFTER.with(|n| n.set(Some(after)));
            job.step();
            FAIL_AFTER.with(|n| assert!(n.get().is_none(), "targeted allocation was reached"));
            assert!(job.is_finished());
        });
        assert!(matches!(result, Err(CoreError::Backpressure(_))));
        assert_eq!(
            probe.starts.load(Ordering::Relaxed),
            usize::from(after == 2)
        );
        assert_eq!(probe.native.load(Ordering::Relaxed), 0);
        let prepared = registry
            .prepare(&thing, ConsumerSelector::default(), compile_to_completion)
            .unwrap();
        assert_eq!(prepared.definitions().len(), 1);
        drop(prepared);
        assert_eq!(probe.programs.load(Ordering::Relaxed), 1);
    }
}

#[test]
fn action_input_box_refusal_recovers_original_payload_and_empty_read_needs_no_allocation() {
    use clinkz_wot_core::*;
    let id = BindingArtifactIdentity::new(
        PlanSetGeneration::INITIAL,
        PlanId::new(SlotIndex::new(0), Generation::INITIAL),
        BindingId::new(1),
        BindingGeneration::INITIAL,
        configuration().configuration(),
        BindingArtifactCompatibility::new(*b"external-udp-v03"),
        BindingArtifactRole::ConsumerCall,
    );
    let artifact = BindingArtifactRef::new(id, SlotIndex::new(0));
    let payload = Payload::new(b"7".as_slice(), "application/json");
    let original = payload.clone();
    FAIL_AFTER.with(|n| n.set(Some(0)));
    let rejected = OutboundRequest::finite(
        artifact,
        Operation::InvokeAction,
        Some(payload),
        Default::default(),
        None,
    )
    .err()
    .unwrap();
    FAIL_AFTER.with(|n| assert!(n.get().is_none()));
    let returned = rejected.into_input().unwrap();
    assert!(Arc::ptr_eq(&returned.body, &original.body));
    assert_eq!(returned, original);
    FAIL_AFTER.with(|n| n.set(Some(0)));
    let read = OutboundRequest::finite(
        artifact,
        Operation::ReadProperty,
        None,
        Default::default(),
        None,
    );
    FAIL_AFTER.with(|n| {
        assert_eq!(n.get(), Some(0));
        n.set(None);
    });
    assert!(read.is_ok());
}
