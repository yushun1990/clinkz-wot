#![cfg(feature = "prepare")]
//! Allocation observations for the real public path. No allocator replacement
//! or null injection is attempted inside unqualified infallible SDK operations.
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::{Cell, RefCell},
};
#[derive(Clone, Copy)]
struct Trace {
    armed: bool,
    count: usize,
    deallocations: usize,
    live: usize,
    peak: usize,
    largest: usize,
    last_layout: (usize, usize),
    blocks: [(usize, usize); 512],
    sizes: [(usize, usize); 256],
}
const EMPTY: Trace = Trace {
    armed: false,
    count: 0,
    deallocations: 0,
    live: 0,
    peak: 0,
    largest: 0,
    last_layout: (0, 0),
    blocks: [(0, 0); 512],
    sizes: [(0, 0); 256],
};
thread_local! { static TRACE: RefCell<Trace> = const { RefCell::new(EMPTY) }; }
thread_local! {
    // On this pinned public path, the first 4096-byte, align-1 allocation
    // after acceptance is the fallible body reservation, not SDK internals.
    static DENY_NEXT_BODY: Cell<bool> = const { Cell::new(false) };
    static BODY_REFUSALS: Cell<usize> = const { Cell::new(0) };
    static DENY_NEXT_CALL: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
    static CALL_REFUSALS: Cell<usize> = const { Cell::new(0) };
}
struct Allocator;
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // Refuse only the measured fallible raw-call or body allocation.
        // Feature unification can change the raw call representation.
        if DENY_NEXT_CALL
            .try_with(|deny| {
                if deny.get() == Some((layout.size(), layout.align())) {
                    deny.set(None);
                    true
                } else {
                    false
                }
            })
            .unwrap_or(false)
        {
            CALL_REFUSALS.with(|count| count.set(count.get() + 1));
            return std::ptr::null_mut();
        }
        if layout.size() == 4096
            && layout.align() == 1
            && DENY_NEXT_BODY
                .try_with(|deny| deny.replace(false))
                .unwrap_or(false)
        {
            BODY_REFUSALS.with(|count| count.set(count.get() + 1));
            return std::ptr::null_mut();
        }
        let p = unsafe { System.alloc(layout) };
        let _ = TRACE.try_with(|t| {
            let mut t = t.borrow_mut();
            if t.armed && !p.is_null() {
                t.count += 1;
                t.last_layout = (layout.size(), layout.align());
                let slot = t.sizes.iter_mut().find(|(n, _)| *n == layout.size());
                if let Some((_, count)) = slot {
                    *count += 1;
                } else {
                    let slot = t
                        .sizes
                        .iter_mut()
                        .find(|(n, _)| *n == 0)
                        .expect("size trace capacity");
                    *slot = (layout.size(), 1);
                }
                t.live += layout.size();
                t.peak = t.peak.max(t.live);
                t.largest = t.largest.max(layout.size());
                let slot = t
                    .blocks
                    .iter_mut()
                    .find(|b| b.0 == 0)
                    .expect("trace capacity");
                *slot = (p as usize, layout.size());
            }
        });
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        let _ = TRACE.try_with(|t| {
            let mut t = t.borrow_mut();
            if t.armed {
                t.deallocations += 1;
            }
            if let Some(i) = t.blocks.iter().position(|b| b.0 == p as usize) {
                assert_eq!(t.blocks[i].1, layout.size());
                t.live -= layout.size();
                t.blocks[i] = (0, 0);
            }
        });
        unsafe { System.dealloc(p, layout) }
    }
}
// Keep the application/peer implementation in one place. The normal tests are
// imported only in the real_peer integration target, not repeated here.
include!("support/application.rs");
// Reuse the same allocation observer, without repeating the accepted pressure
// matrix. These cases qualify previously uncovered runtime/independent owners.
include!("support/runtime_cases.rs");

#[test]
fn continuing_action_backs_the_reply_before_io_and_shares_the_last_outstanding_call() {
    use clinkz_wot_binding_http::{HttpActionConsumer, HttpActionPreparation, HttpConsumerConfig};
    use clinkz_wot_core::consumer::{ConsumerServiceOwner, RetainedConsumerServices};
    use clinkz_wot_planning::open_consumer::{ConsumerActionRegistry, ConsumerActionSelectors};
    use clinkz_wot_servient_finite::consumer_action::*;
    use std::rc::Rc;

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let output = "x".repeat(512);
    let complete = format!(r#"{{"status":"completed","output":"{output}"}}"#);
    let peer = std::thread::spawn(move || {
        for (line, code, response) in [
            (
                "POST /run HTTP/1.1",
                202,
                r#"{"status":"accepted","id":"0123456789abcdef-1"}"#,
            ),
            (
                "GET /status?id=0123456789abcdef-1 HTTP/1.1",
                200,
                complete.as_str(),
            ),
            ("GET /reading HTTP/1.1", 200, "7"),
        ] {
            let (mut socket, _) = listener.accept().unwrap();
            assert_eq!(request(&mut socket).lines().next(), Some(line));
            write!(socket, "HTTP/1.1 {code} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).unwrap();
        }
    });
    let td = serde_json::from_value(serde_json::json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1", "title": "reply backing",
        "security": ["n"], "securityDefinitions": {"n":{"scheme":"nosec"}},
        "properties": {"reading": {"type":"integer", "readOnly":true, "forms":[
            {"href":format!("http://{address}/reading")}
        ]}},
        "actions": {"run":{"output":{"type":"string","minLength":512},
            "uriVariables":{"id":{"type":"string"}},"forms":[
            {"href":format!("http://{address}/run"),"op":"invokeaction","htv:methodName":"POST"},
            {"href":format!("http://{address}/status{{?id}}"),"op":"queryaction","htv:methodName":"GET"}
        ]}}
    })).unwrap();
    let mut limits = GatewayDefaultV1::LIMITS.clone();
    assert!(limits.set(ResourceKind::PendingHandlerCallsGlobalMax, Some(1)));
    assert!(limits.set(ResourceKind::PlanCompileWorkUnitsPerStepMax, Some(4096)));
    let bank = Arc::new(HostResourceAccounts::new(&limits));
    let (read_owner, read) =
        prepare_consumer(&td, &bank, http_registration(), ConsumerSelector::default()).unwrap();
    let calls = ConsumerCalls::try_new(bank.clone(), 1).unwrap();
    let config = HttpConsumerConfig::for_cleartext_ip()
        .unwrap()
        .with_target_capacity(256)
        .unwrap();
    let registry = ConsumerActionRegistry::try_new_fixed(vec![HttpActionPreparation::target(
        config,
        BindingId::new(601),
    )])
    .unwrap();
    let definition = registry
        .prepare_action(
            &td,
            "run",
            ConsumerActionSelectors::default(),
            &limits,
            bank.clone(),
            &mut consumer_read::work(),
        )
        .unwrap();
    drop((registry, td));
    let services = config.consumer_services();
    let services = RetainedConsumerServices {
        data: ConsumerServiceOwner::retain_data(services.data, &bank)
            .ok()
            .unwrap(),
        access: ConsumerServiceOwner::retain_access(services.access, &bank)
            .ok()
            .unwrap(),
    };
    let executor = Rc::new(HttpActionConsumer::new(
        config,
        BindingId::new(601),
        BindingGeneration::INITIAL,
        601,
    ));
    let selected = ConsumerActionExecutions::for_definition(&definition, |_| {
        ConsumerActionExecution::new(executor.clone(), &services)
    });
    let installation = ConsumerActionInstallation::try_new(Rc::new(definition), selected, &bank)
        .unwrap_or_else(|e| panic!("{:?}", e.error()));
    let association =
        ConsumerActionAssociation::try_new(read_owner.reference(), installation, bank.clone())
            .unwrap_or_else(|e| panic!("{:?}", e.error()));
    drop(executor);
    drop(services);
    let actions = ConsumerActions::try_new(1, bank.clone()).unwrap();

    recipe().block_on(async {
        let action = actions
            .invoke_action(&association, None, Deadline::NONE, now())
            .ok()
            .unwrap();
        let mut cx = Context::from_waker(Waker::noop());
        let end = Instant::now() + Duration::from_secs(5);
        while action.state().unwrap() != ConsumerActionState::Pending {
            action.progress(&mut cx, now()).unwrap();
            assert!(Instant::now() < end);
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        let before = usage(&bank);
        BODY_REFUSALS.with(|count| count.set(0));
        DENY_NEXT_BODY.with(|deny| deny.set(true));
        assert!(matches!(
            action.query(now()),
            Err(CoreError::Backpressure(_))
        ));
        assert_eq!(BODY_REFUSALS.with(Cell::get), 1);
        assert_eq!(action.state().unwrap(), ConsumerActionState::Pending);
        assert_eq!(usage(&bank), before);
        action.query(now()).unwrap();
        let pressure = [
            ResourceKind::EngineLiveBytesGlobalMax,
            ResourceKind::CleanupBytesMax,
            ResourceKind::BindingResponseBufferBytesGlobalMax,
            ResourceKind::BindingPollTemporaryBytesGlobalMax,
        ]
        .map(|kind| {
            let account = bank.account(kind);
            bank.reserve(kind, account.limit() - account.used())
                .unwrap()
        });
        loop {
            let progress = action.progress(&mut cx, now()).unwrap();
            if progress == ActionTurn::Advanced {
                break;
            }
            assert_eq!(progress, ActionTurn::Waiting);
            assert!(Instant::now() < end);
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        assert_eq!(
            action.progress(&mut cx, now()).unwrap(),
            ActionTurn::Advanced
        ); // Close.
        TRACE.with(|trace| {
            *trace.borrow_mut() = Trace {
                armed: true,
                ..EMPTY
            }
        });
        let observed = action.progress(&mut cx, now()); // Validate the borrowed JSON string.
        let settlement = action.take_settlement(now());
        let large_allocations = TRACE.with(|trace| {
            let mut trace = trace.borrow_mut();
            trace.armed = false;
            trace
                .sizes
                .iter()
                .filter(|(size, _)| *size >= 512)
                .map(|(_, count)| count)
                .sum::<usize>()
        });
        assert_eq!(observed.unwrap(), ActionTurn::Settled);
        assert_eq!(large_allocations, 0);
        let settlement = settlement.unwrap();
        let body = settlement.result().unwrap().data().unwrap().body;
        assert_eq!(body.len(), 514);
        assert!(body[1..513].iter().all(|byte| *byte == b'x'));
        drop(pressure);
        assert!(actions.is_idle());
        assert!(matches!(
            read.read_property(&calls, "reading", Deadline::NONE, now())
                .err()
                .unwrap(),
            CoreError::LimitExceeded {
                resource: ResourceKind::PendingHandlerCallsGlobalMax,
                ..
            }
        ));
        drop(settlement);
        let mut read = read
            .read_property(&calls, "reading", Deadline::NONE, now())
            .unwrap();
        assert_eq!(
            take(&mut read)
                .await
                .unwrap()
                .result()
                .unwrap()
                .data()
                .unwrap()
                .body,
            b"7"
        );
    });
    peer.join().unwrap();
    drop((association, actions, read, read_owner, calls));
    for kind in ResourceKind::ALL {
        assert_eq!(bank.account(kind).used(), 0, "{kind:?}");
    }
}

#[test]
fn raw_call_allocation_refusal_recovers_input_and_releases_binding_occupancy() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    recipe().block_on(async {
        let (owner, handle, calls, parent) = engine(port);
        let baseline = usage(&parent);
        // The final allocation in Client::invoke is HostBindingCallBox::try_new.
        // Measure this graph's actual Layout using an accepted, unpolled call;
        // the rejection's cause below independently checks the raw owner.
        TRACE.with(|t| *t.borrow_mut() = Trace { armed: true, ..EMPTY });
        let mut probe = handle.read_property(&calls, "a", Deadline::NONE, now()).unwrap();
        let layout = TRACE.with(|t| { let mut t = t.borrow_mut(); t.armed = false; t.last_layout });
        assert_ne!(layout.0, 0);
        probe.cancel();
        assert!(matches!(take(&mut probe).await, Err(CoreError::Cancelled(_))));
        drop(probe);
        assert_eq!(usage(&parent), baseline);
        println!("fallible raw-call allocation Layout={layout:?}");
        CALL_REFUSALS.with(|n| n.set(0));
        DENY_NEXT_CALL.with(|deny| deny.set(Some(layout)));
        let rejected = handle.read_property(&calls, "a", after(321), now()).err().expect("raw box refusal");
        assert!(DENY_NEXT_CALL.with(|deny| deny.replace(None)).is_none(), "raw box allocation was not reached");
        assert_eq!(CALL_REFUSALS.with(Cell::get), 1);
        let error = rejected;
        assert_eq!(error.context().cause_code(), Some(600), "the raw HTTP constructor, not Core's envelope, must reject");
        assert!(error.context().plan().is_some());
        assert_eq!(error.context().resource_failure().unwrap().1, ResourceFailureDomain::DeploymentFailure);
        assert_eq!(usage(&parent), baseline);
        assert_eq!(listener.accept().unwrap_err().kind(), std::io::ErrorKind::WouldBlock);
        listener.set_nonblocking(false).unwrap();
        let peer = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            assert!(request(&mut socket).starts_with("GET /b HTTP/1.1\r\n"));
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n29").unwrap();
            assert_retired(&mut socket);
        });
        let mut retry = handle.read_property(&calls, "b", Deadline::NONE, now()).unwrap();
        assert_eq!(take(&mut retry).await.unwrap().result().unwrap().data().unwrap().body, b"29");
        drop(retry);
        peer.join().unwrap();
        release((owner, handle, calls, parent));
    });
}

#[test]
fn body_allocator_refusal_preserves_deployment_domain_and_allows_retry() {
    for chunked in [false, true] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let peer = std::thread::spawn(move || {
            for attempt in 0..3 {
                let (mut socket, _) = listener.accept().unwrap();
                assert!(request(&mut socket).starts_with("GET /a?x=1 HTTP/1.1\r\n"));
                if chunked {
                    let body = if attempt == 1 {
                        vec![b'1'; 4097]
                    } else {
                        vec![b'1']
                    };
                    write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n", body.len()).unwrap();
                    socket.write_all(&body).unwrap();
                    let _ = socket.write_all(b"\r\n0\r\nX: y\r\n\r\n");
                } else if attempt == 1 {
                    // No Content-Length: reach the actual decoded-body policy limit.
                    socket
                        .write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\r\n")
                        .unwrap();
                    socket.write_all(&[b'1'; 4097]).unwrap();
                    socket.shutdown(std::net::Shutdown::Write).unwrap();
                } else {
                    socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 1\r\n\r\n1").unwrap();
                }
                let mut byte = [0];
                assert_eq!(
                    socket.read(&mut byte).unwrap(),
                    0,
                    "socket survived settlement"
                );
            }
        });
        recipe().block_on(async {
            let (owner, handle, calls, parent) = engine(port);
            let mut failures = Vec::new();
            BODY_REFUSALS.with(|count| count.set(0));
            for domain in [
                ResourceFailureDomain::DeploymentFailure,
                ResourceFailureDomain::BindingPolicy,
            ] {
                let mut call = handle
                    .read_property(&calls, "a", Deadline::NONE, now())
                    .unwrap();
                DENY_NEXT_BODY
                    .with(|deny| deny.set(domain == ResourceFailureDomain::DeploymentFailure));
                let result = take(&mut call).await;
                let still_armed = DENY_NEXT_BODY.with(|deny| deny.replace(false));
                assert!(!still_armed, "body reservation was not reached");
                let error = result.err().unwrap();
                assert!(matches!(error, CoreError::Binding(_)), "{error:?}");
                let (key, actual_domain, local, parent_owner) =
                    error.context().resource_failure().unwrap();
                assert_eq!(actual_domain, domain, "{error:?}");
                assert_eq!((local, parent_owner), (None, None));
                assert_eq!(
                    error.context().binding(),
                    Some((BindingId::new(600), BindingGeneration::INITIAL))
                );
                assert!(error.context().plan().is_some());
                assert_eq!(error.context().phase(), ErrorPhase::Binding);
                assert_eq!(error.retry_class(), RetryClass::Never);
                assert_eq!(
                    error.context().cause_code(),
                    Some(if domain == ResourceFailureDomain::DeploymentFailure {
                        607
                    } else {
                        608
                    })
                );
                assert_eq!(
                    error.context().redacted_cause(),
                    Some(if domain == ResourceFailureDomain::DeploymentFailure {
                        "HTTP body backing unavailable"
                    } else {
                        "HTTP body limit exceeded"
                    })
                );
                failures.push((key, error.context().plan()));
                drop(call);
            }
            assert_eq!(BODY_REFUSALS.with(Cell::get), 1);
            assert_eq!(
                failures[0], failures[1],
                "policy identity or selected plan changed"
            );
            let mut retry = handle
                .read_property(&calls, "a", Deadline::NONE, now())
                .unwrap();
            let output = take(&mut retry).await.unwrap();
            assert_eq!(output.result().unwrap().data().unwrap().body, b"1");
            assert_eq!(
                Some(
                    output
                        .result()
                        .unwrap()
                        .metadata()
                        .binding_response()
                        .unwrap()
                        .plan_id()
                ),
                failures[0].1
            );
            drop(output);
            drop(retry);
            release((owner, handle, calls, parent));
        });
        peer.join().unwrap();
    }
}

#[test]
fn host_read_settles_classified_responses_when_body_backing_refuses() {
    use clinkz_wot::host::{
        HostConsumer, IndividualSource, ReadDeployment, ReadSelection, ReadTarget, ReadWorkers,
        TokioDriver,
    };
    use clinkz_wot_binding_http::{HttpReadWorker, read_provider};

    const FRAME: usize = 317;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let peer = std::thread::spawn(move || {
        for status in [201, 422, 200] {
            let (mut socket, _) = listener.accept().unwrap();
            assert!(request(&mut socket).starts_with("GET /read HTTP/1.1\r\n"));
            let mut response = format!(
                "HTTP/1.1 {status} Peer\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                if status == 200 { 1 } else { FRAME },
            ).into_bytes();
            if status == 200 {
                response.push(b'7');
            } else {
                response.extend_from_slice(&[b'7'; FRAME]);
            }
            socket.write_all(&response).unwrap();
            assert_retired(&mut socket);
        }
    });

    let driver = TokioDriver::try_from(
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap(),
    )
    .unwrap();
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
        let mut workers = ReadWorkers::default();
        workers.add("http", Arc::new(HttpReadWorker::new(driver.clone()).unwrap())).unwrap();
        let deployment = ReadDeployment {
            target: ReadTarget::new(vec![read_provider("http")], ReadSelection::Unpinned).unwrap(),
            workers,
        };
        let bytes = serde_json::to_vec(&serde_json::json!({
            "@context": ["https://www.w3.org/2022/wot/td/v1.1", {"h":"http://www.w3.org/2011/http#"}],
            "title": "Classified replies", "id": "urn:example:classified",
            "security": "public", "securityDefinitions": {"public": {"scheme": "nosec"}},
            "properties": {"value": {"type": "integer", "readOnly": true, "forms": [{
                "href": format!("http://{addr}/read"),
                "additionalResponses": [
                    {"h:statusCodeValue": 201, "success": true},
                    {"h:statusCodeValue": 422}
                ]
            }]}}
        })).unwrap();
        let host = HostConsumer::new(driver.clone()).unwrap();
        let thing = host.consume(IndividualSource::json(&bytes), &deployment, None).unwrap();
        CALL_REFUSALS.with(|count| count.set(0));

        for (branch, status) in [InteractionStatus::Ok, InteractionStatus::ApplicationError].into_iter().enumerate() {
            DENY_NEXT_CALL.with(|deny| deny.set(Some((FRAME, 1))));
            let outcome = thing.read_until("value", Instant::now() + Duration::from_secs(3)).await.unwrap();
            assert!(DENY_NEXT_CALL.with(|deny| deny.replace(None)).is_none());
            assert_eq!(outcome.id(), thing.id());
            let failure = outcome.result().unwrap_err();
            assert_eq!(failure.context().cause_code(), Some(607));
            assert_eq!(failure.context().resource_failure().unwrap().1, ResourceFailureDomain::DeploymentFailure);
            let evidence = outcome.evidence().unwrap();
            assert!(evidence.may_have_effect);
            assert_eq!(evidence.response, Some(ResponseSelection::Additional(branch as u16)));
            assert_eq!(outcome.status(), Some(status));
        }
        assert_eq!(CALL_REFUSALS.with(Cell::get), 2);
        TRACE.with(|trace| *trace.borrow_mut() = Trace { armed: true, ..EMPTY });
        let result = thing.read("value").await.unwrap();
        let bytes = result.result().unwrap().body();
        assert_eq!(bytes, b"7");
        let address = bytes.as_ptr() as usize;
        TRACE.with(|trace| assert!(trace.borrow().blocks.contains(&(address, 1))));
        drop(result);
        TRACE.with(|trace| {
            assert!(trace.borrow().blocks.iter().all(|(ptr, _)| *ptr != address));
            *trace.borrow_mut() = EMPTY;
        });
    });
    peer.join().unwrap();
}

#[test]
fn public_path_allocation_observation_and_complete_release() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let peer = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        request(&mut socket);
        socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 4096\r\n\r\n").unwrap();
        socket.write_all(&json_body(4096)).unwrap();
        let mut byte = [0];
        assert_eq!(socket.read(&mut byte).unwrap(), 0);
    });
    let io_runtime = recipe();
    let _ = std::thread::current();
    io_runtime.block_on(async {});
    // Runtime creation is outside the measurement. First-use reactor growth on
    // this thread is still included and reported, not assigned to engine rows.
    let (startup, accepted, terminal, parent_peak, accepted_layouts) = io_runtime.block_on(async {
        TRACE.with(|t| t.borrow_mut().armed = true);
        let (owner, handle, calls, parent) = engine(port);
        let startup_snapshot = TRACE.with(|t| *t.borrow());
        let startup = startup_snapshot.live;
        let mut call = handle
            .read_property(&calls, "a", Deadline::NONE, now())
            .unwrap();
        let accepted_snapshot = TRACE.with(|t| *t.borrow());
        let accepted = accepted_snapshot.live;
        let accepted_layouts: [usize; 512] = std::array::from_fn(|i| {
            let block = accepted_snapshot.blocks[i];
            if block.0 != 0 && !startup_snapshot.blocks.iter().any(|old| old.0 == block.0) {
                block.1
            } else {
                0
            }
        });
        let output = take(&mut call).await.unwrap();
        assert_eq!(
            output.result().unwrap().data().unwrap().content_type,
            "application/json"
        );
        let terminal = TRACE.with(|t| t.borrow().live);
        let parent_peak: u64 = parent
            .account(ResourceKind::EngineLiveBytesGlobalMax)
            .peak();
        drop(output);
        drop(call);
        release((owner, handle, calls, parent));
        (startup, accepted, terminal, parent_peak, accepted_layouts)
    });
    // Shared-runtime shutdown may initialize its thread-local parker; that
    // deployment allocation is outside this binding-path observation.
    TRACE.with(|t| t.borrow_mut().armed = false);
    drop(io_runtime);
    let measured = TRACE.with(|t| {
        let mut t = t.borrow_mut();
        t.armed = false;
        *t
    });
    assert_eq!(
        measured.live, 0,
        "tracked backing survived root and I/O runtime destruction"
    );
    println!(
        "startup={startup} accepted={accepted} terminal={terminal} requests={} peak={} largest={} engine_live_account_peak={parent_peak} remaining={}",
        measured.count, measured.peak, measured.largest, measured.live
    );
    println!(
        "accepted live allocation sizes: {:?}",
        accepted_layouts
            .into_iter()
            .filter(|n| *n != 0)
            .collect::<Vec<_>>()
    );
    peer.join().unwrap();
}

#[test]
fn cancellation_observes_sdk_disposal_and_checks_allocation_free_engine_handoff() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (sent, received) = std::sync::mpsc::channel();
    let peer = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        request(&mut socket);
        sent.send(()).unwrap();
        let mut byte = [0];
        assert_eq!(socket.read(&mut byte).unwrap(), 0);
    });
    recipe().block_on(async {
        let (owner, handle, calls, parent) = engine(port);
        let mut call = handle
            .read_property(&calls, "a", Deadline::NONE, now())
            .unwrap();
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            let _ = call.progress(&mut Context::from_waker(Waker::noop()), now());
            if received.try_recv().is_ok() {
                break;
            }
            assert!(Instant::now() < end);
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        TRACE.with(|t| {
            let mut t = t.borrow_mut();
            *t = EMPTY;
            t.armed = true;
        });
        call.cancel();
        assert_eq!(TRACE.with(|t| t.borrow().count), 0);
        let _ = call.progress(&mut Context::from_waker(Waker::noop()), now());
        let disposal = TRACE.with(|t| *t.borrow());
        let result = take_ready(&mut call).unwrap();
        let requests = TRACE.with(|t| {
            let mut t = t.borrow_mut();
            t.armed = false;
            t.count
        });
        assert_eq!(requests, disposal.count, "engine result-taking allocated");
        println!("SDK cancellation: requests={} peak={} largest={} retained_before_reactor_turn={}; engine cancel/status and result-taking=0", disposal.count,disposal.peak,disposal.largest,disposal.live);
        assert!(matches!(result, Err(CoreError::Cancelled(_))));
        drop(call);
        release((owner, handle, calls, parent));
    });
    peer.join().unwrap();
}

#[test]
fn stock_chunked_growth_overlap_and_incomplete_trailer_disposal_observations() {
    for mode in ["maxima", "reject-byte8192", "cancel-byte8191"] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let peer = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            request(&mut socket);
            let mut bytes = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n".to_vec();
            for _ in 0..29 {
                bytes.extend_from_slice(b"X: y\r\n");
            }
            bytes.extend_from_slice(b"X-Pad: ");
            bytes.resize(8188, b'x');
            bytes.extend_from_slice(b"\r\n\r\n1000\r\n");
            bytes.extend_from_slice(&json_body(4096));
            bytes.extend_from_slice(b"\r\n0\r\n");
            let start = bytes.len();
            bytes.extend_from_slice(b"X: y");
            let trailer_len = if mode == "reject-byte8192" {
                8192
            } else {
                8191
            };
            bytes.resize(
                start + trailer_len - if mode == "maxima" { 4 } else { 0 },
                b' ',
            );
            if mode == "maxima" {
                bytes.extend_from_slice(b"\r\n\r\n");
            }
            // No peer EOF: complete, over-limit, and pending disposal are distinct.
            let _ = socket.write_all(&bytes);
            assert_retired(&mut socket);
        });
        let io_runtime = recipe();
        io_runtime.block_on(async {
            let (owner, handle, calls, parent) = engine(port);
            let mut call = handle.read_property(&calls, "a", Deadline::NONE, now()).unwrap();
            TRACE.with(|t| { *t.borrow_mut() = Trace { armed: true, ..EMPTY }; });
            let end = Instant::now() + Duration::from_secs(5);
            let mut max_poll_allocations = 0;
            let mut pending_snapshot = EMPTY;
            let result = loop {
                let before = TRACE.with(|t| t.borrow().count);
                let _ = call.progress(&mut Context::from_waker(Waker::noop()), now());
                max_poll_allocations = max_poll_allocations.max(TRACE.with(|t| t.borrow().count) - before);
                if call.is_settled() { break take_ready(&mut call).unwrap(); }
                if mode == "cancel-byte8191" && TRACE.with(|t| t.borrow().sizes.iter().any(|(n, count)| *n == 8192 && *count >= 2)) {
                    // Both Hyper read and trailer backing have grown. Leave ample
                    // real reactor turns for the unfinished section to be consumed.
                    for _ in 0..20 {
                        tokio::time::sleep(Duration::from_millis(1)).await;
                        let _ = call.progress(&mut Context::from_waker(Waker::noop()), now());
                        assert!(!call.is_settled());
                    }
                    pending_snapshot = TRACE.with(|t| *t.borrow());
                    let before = pending_snapshot.count;
                    call.cancel();
                    assert_eq!(TRACE.with(|t| t.borrow().count), before, "engine cancel/status allocated");
                    let _ = call.progress(&mut Context::from_waker(Waker::noop()), now());
                    let after_disposal = TRACE.with(|t| t.borrow().count);
                    let result = take_ready(&mut call).unwrap();
                    assert_eq!(TRACE.with(|t| t.borrow().count), after_disposal, "engine result-taking allocated");
                    break result;
                }
                assert!(Instant::now() < end, "allocation observation stalled: {mode}");
                tokio::time::sleep(Duration::from_millis(1)).await;
            };
            match &result {
                Ok(output) => {
                    assert_eq!(mode, "maxima");
                    assert_eq!(output.result().unwrap().data().unwrap().body.len(), 4096);
                }
                Err(CoreError::Binding(_)) => assert_eq!(mode, "reject-byte8192"),
                Err(CoreError::Cancelled(_)) => assert_eq!(mode, "cancel-byte8191"),
                Err(error) => panic!("{error:?}"),
            }
            let snapshot = TRACE.with(|t| { let mut t=t.borrow_mut(); t.armed=false; *t });
            println!("stock {mode}: requests={} peak={} largest={} terminal_live={} max_observed_poll_allocations={} pending_live={} disposal_requests={:?}",
                snapshot.count, snapshot.peak, snapshot.largest, snapshot.live, max_poll_allocations,
                pending_snapshot.live, if mode == "cancel-byte8191" { Some(snapshot.count - pending_snapshot.count) } else { None });
            println!("stock {mode} allocation size/counts: {:?}", snapshot.sizes.into_iter().filter(|(n,_)| *n != 0).collect::<Vec<_>>());
            drop((result, call)); release((owner, handle, calls, parent));
        });
        drop(io_runtime);
        assert_eq!(
            TRACE.with(|t| t.borrow().live),
            0,
            "stock backing survived runtime destruction"
        );
        peer.join().unwrap();
    }
}
