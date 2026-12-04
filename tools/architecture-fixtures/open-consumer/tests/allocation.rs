#![cfg(feature = "prepare")]
use clinkz_wot_core::{CoreError, Operation, host_accounts::*, thing::AffordanceSite};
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
fn work() -> WorkBudget {
    WorkClass::ALL
        .into_iter()
        .fold(WorkBudget::new(), |b, w| b.with_remaining(w, 1_000_000))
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
fn assessment_refuses_before_requesting_over_cap_storage() {
    let td = read_source();
    let probe = Arc::new(Probe::default());
    let registry = ConsumerRegistry::try_new(vec![preparation_target(1, probe.clone())])
        .unwrap_or_else(|_| panic!());
    for cap in [512, 4096] {
        let limits = GatewayDefaultV1::LIMITS
            .clone()
            .with_limit(ResourceKind::LargestContiguousAllocationBytesMax, Some(cap));
        let bank = Arc::new(HostResourceAccounts::new(&limits));
        let (prepared, preparation_peak) = with_allocation_peak(|| {
            registry.prepare(
                &td,
                &limits,
                bank.clone(),
                ConsumerSelector::default(),
                &mut work(),
                |_| panic!("unexpected native job"),
            )
        });
        let (report, inspection_peak) = with_allocation_peak(|| {
            registry.inspect(&td, &limits, bank.clone(), &mut work(), |_| {
                panic!("unexpected native job")
            })
        });
        for (error, peak) in [
            (prepared.err(), preparation_peak),
            (report.err(), inspection_peak),
        ] {
            assert!(matches!(error, Some(CoreError::LimitExceeded {
                resource: ResourceKind::LargestContiguousAllocationBytesMax,
                limit, ..
            }) if limit == cap));
            assert!(
                peak as u64 <= cap,
                "{peak}-byte allocation exceeded {cap} bytes"
            );
        }
        assert!(
            ResourceKind::ALL
                .iter()
                .all(|&k| bank.account(k).used() == 0)
        );
    }
    assert_eq!(probe.bounds.load(Ordering::Relaxed), 0);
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
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let prepare = |form| {
        registry.prepare_required(
            &td,
            &GatewayDefaultV1::LIMITS,
            bank.clone(),
            &[ConsumerOperation {
                site: AffordanceSite::Property("a"),
                operation: Operation::ReadProperty,
                selector: ConsumerSelector {
                    form,
                    ..Default::default()
                },
            }],
            &mut work(),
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
    assert!(
        ResourceKind::ALL
            .iter()
            .all(|&k| bank.account(k).used() == 0)
    );
}

#[test]
fn allocation_refusal_before_start_and_inside_owned_cursor_releases_reserved_backing() {
    let thing=serde_json::from_value(serde_json::json!({"@context":"https://www.w3.org/2022/wot/td/v1.1","title":"allocation","security":["none"],"securityDefinitions":{"none":{"scheme":"nosec"}},"properties":{"a":{"forms":[{"href":"linkedudp://127.0.0.1:39991/temperature"}]}}})).unwrap();
    for after in [0, 1, 2] {
        let probe = Arc::new(Probe::default());
        let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
        let registry = ConsumerRegistry::try_new(vec![preparation_target(1, probe.clone())])
            .unwrap_or_else(|_| panic!());
        let result = registry.prepare(
            &thing,
            &GatewayDefaultV1::LIMITS,
            bank.clone(),
            ConsumerSelector::default(),
            &mut work(),
            |job| {
                FAIL_AFTER.with(|n| n.set(Some(after)));
                job.step(&mut work(), false);
                FAIL_AFTER.with(|n| assert!(n.get().is_none(), "targeted allocation was reached"));
                assert!(job.is_finished());
            },
        );
        assert!(result.is_err());
        drop(registry);
        assert_eq!(
            probe.starts.load(Ordering::Relaxed),
            usize::from(after == 2)
        );
        assert_eq!(probe.native.load(Ordering::Relaxed), 0);
        assert!(
            ResourceKind::ALL
                .iter()
                .all(|&k| bank.account(k).used() == 0)
        );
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

#[test]
fn large_multi_form_tds_obey_largest_contiguous_allocation_cap_without_oversized_vector_growth() {
    use clinkz_wot::{
        core::{BindingGeneration, BindingId},
        prelude::*,
    };
    use clinkz_wot_binding_http::{HttpConsumerConfig, try_consumer_registration};

    const CAP: u64 = 12_288;

    // 1. Ordinary HostConsumer::consume on 5 readable HTTP Properties x 25 Forms (125 Forms total)
    //    must stay strictly below the 12,288-byte contiguous allocation cap.
    let mut props_125 = serde_json::Map::new();
    for p in 0..5 {
        let forms: Vec<_> = (0..25)
            .map(|f| serde_json::json!({ "href": format!("http://127.0.0.1:38080/p{p}/f{f}") }))
            .collect();
        props_125.insert(
            format!("p{p}"),
            serde_json::json!({
                "type": "integer",
                "readOnly": true,
                "forms": forms,
            }),
        );
    }
    let td_125: Thing = serde_json::from_value(serde_json::json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "id": "urn:dev:alloc:125",
        "title": "125-Form Sensor",
        "security": ["none"],
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "properties": props_125,
    }))
    .unwrap();

    let pool = ConsumerResourcePool::new(ConsumerPoolLimits {
        largest_contiguous_allocation_bytes: CAP,
        ..ConsumerPoolLimits::default()
    });
    let usage = pool.usage();
    let deployment = ConsumerDeployment::new().with_pair(
        try_consumer_registration(
            HttpConsumerConfig::for_cleartext_ip().unwrap(),
            BindingId::new(10),
            BindingGeneration::INITIAL,
            10,
        )
        .unwrap(),
    );
    let consumer =
        HostConsumer::try_new_in_pool(deployment, HostConsumerLimits::default(), &pool).unwrap();
    let (admitted, peak_125) = with_allocation_peak(|| consumer.consume(&td_125));
    let view = admitted.expect("125-Form TD must fit 12,288-byte contiguous cap");
    assert!(
        peak_125 as u64 <= CAP,
        "ordinary consume on 125-Form TD requested {peak_125} bytes > cap {CAP}"
    );
    consumer.remove(view.key()).unwrap();
    drop((view, consumer));
    assert!(usage.all_zero());

    // 2. prepare_required on a 156-Form TD (6 Properties x 26 Forms) must also stay
    //    strictly below the 12,288-byte contiguous allocation cap.
    let mut props_156 = serde_json::Map::new();
    for p in 0..6 {
        let forms: Vec<_> = (0..26)
            .map(|f| serde_json::json!({ "href": format!("linkedudp://127.0.0.1:39991/p{p}/f{f}") }))
            .collect();
        props_156.insert(
            format!("p{p}"),
            serde_json::json!({
                "type": "integer",
                "readOnly": true,
                "forms": forms,
            }),
        );
    }
    let td_156: Thing = serde_json::from_value(serde_json::json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "156-Form Sensor",
        "security": ["none"],
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "properties": props_156,
    }))
    .unwrap();
    let probe = Arc::new(Probe::default());
    let registry = ConsumerRegistry::try_new(vec![preparation_target(1, probe)])
        .unwrap_or_else(|_| panic!());
    let limits = GatewayDefaultV1::LIMITS
        .clone()
        .with_limit(ResourceKind::LargestContiguousAllocationBytesMax, Some(CAP));
    let bank = Arc::new(HostResourceAccounts::new(&limits));
    let (prepared, peak_156) = with_allocation_peak(|| {
        registry.prepare_required(
            &td_156,
            &limits,
            bank.clone(),
            &[ConsumerOperation {
                site: AffordanceSite::Property("p0"),
                operation: Operation::ReadProperty,
                selector: ConsumerSelector::default(),
            }],
            &mut work(),
            |job| {
                while !job.is_finished() {
                    job.step(&mut work(), false);
                }
            },
        )
    });
    let prepared = prepared.expect("156-Form prepare_required must fit 12,288-byte cap");
    assert_eq!(prepared.definitions().len(), 1);
    assert!(
        peak_156 as u64 <= CAP,
        "prepare_required on 156-Form TD requested {peak_156} bytes > cap {CAP}"
    );
    drop((prepared, registry));
    assert!(
        ResourceKind::ALL
            .iter()
            .all(|&k| bank.account(k).used() == 0)
    );
}
