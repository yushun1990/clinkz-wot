#![cfg(feature = "prepare")]
//! End-to-end ADR-0026 ordinary Consumer Thing admission and architectural
//! invariant tests exercising the public `clinkz_wot` surface across
//! independent HTTP and UDP Bindings with real loopback wire I/O.

use clinkz_wot::td::semantic::SemanticLimit;
use clinkz_wot::{
    core::{
        BindingGeneration, BindingId, CoreError, Deadline, Operation, SelectionFailureReason,
        consumer::ConsumerExecutionRegistry, host_accounts::HostResourceAccounts,
        thing::AffordanceTarget,
    },
    planning::open_consumer::{
        ConsumerPreparationError, ConsumerQualification, ConsumerRegistry, ConsumerSelectionPolicy,
        ConsumerSelector, ConsumerUnsupported, FormSite, WireConvention,
    },
    prelude::*,
    servient::consumer::{ConsumerCalls, ConsumerOwner, ConsumerSettlement},
    td::{ValidatedThingInvalidKind, data_type::BaseUri, thing::Thing},
};
use clinkz_wot_binding_http::{HttpConsumerConfig, try_consumer_registration};
use clinkz_wot_foundation::{
    ClockId, GatewayDefaultV1, MonotonicInstant, ResourceKind, StaticResourceProfile,
};
use independent_open_consumer::{
    Probe, configuration, execution_input,
    prepare::{Compiler, WIRE_CONVENTION, registration},
};
use serde_json::json;
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpListener, UdpSocket},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    task::{Context, Poll, Waker},
    time::{Duration, Instant},
};

fn now() -> MonotonicInstant {
    MonotonicInstant::new(ClockId::new(1), 1)
}

fn http_pair(
    id: u32,
) -> (
    clinkz_wot::planning::open_consumer::ConsumerPreparationTarget,
    clinkz_wot::core::consumer::ConsumerExecutionInput,
) {
    try_consumer_registration(
        HttpConsumerConfig::for_cleartext_ip().unwrap(),
        BindingId::new(id),
        BindingGeneration::INITIAL,
        id,
    )
    .unwrap()
}

fn bind_udp_peer() -> (UdpSocket, String) {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let target = format!("linkedudp://{}/pressure", socket.local_addr().unwrap());
    (socket, target)
}

fn bind_http_peer(path: &str) -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let target = format!("http://{}{}", listener.local_addr().unwrap(), path);
    (listener, target)
}

fn spawn_http_once(
    listener: TcpListener,
    expected_prefix: &'static str,
    body: &'static [u8],
    hits: Arc<AtomicUsize>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        hits.fetch_add(1, Ordering::Relaxed);
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut buf = [0u8; 2048];
        let n = stream.read(&mut buf).unwrap();
        let request = std::str::from_utf8(&buf[..n]).unwrap();
        assert!(
            request.starts_with(expected_prefix),
            "unexpected HTTP request: {request:?}"
        );
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(head.as_bytes()).unwrap();
        stream.write_all(body).unwrap();
    })
}

fn spawn_udp_n(
    socket: UdpSocket,
    exchanges: Vec<(&'static [u8], &'static [u8])>,
    hits: Arc<AtomicUsize>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        for (expected_request, reply) in exchanges {
            let mut buf = [0u8; 256];
            let (n, from) = socket.recv_from(&mut buf).unwrap();
            hits.fetch_add(1, Ordering::Relaxed);
            assert_eq!(&buf[..n], expected_request);
            socket.send_to(reply, from).unwrap();
        }
    })
}

fn spawn_udp_once(
    socket: UdpSocket,
    expected_request: &'static [u8],
    reply: &'static [u8],
    hits: Arc<AtomicUsize>,
) -> std::thread::JoinHandle<()> {
    spawn_udp_n(socket, vec![(expected_request, reply)], hits)
}

fn run_read_blocking(
    thing: &ConsumedThing,
    calls: &ConsumerCalls,
    property: &str,
) -> ConsumerSettlement {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .unwrap();
    rt.block_on(async {
        let mut call = thing
            .read_property(calls, property, Deadline::NONE, now())
            .unwrap();
        let start = Instant::now();
        loop {
            if let Poll::Ready(Ok(settlement)) =
                call.poll(&mut Context::from_waker(Waker::noop()), now())
            {
                return settlement;
            }
            assert!(start.elapsed() < Duration::from_secs(5), "read stalled");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
}

fn snapshot_accounts(bank: &HostResourceAccounts) -> Vec<(ResourceKind, u64)> {
    ResourceKind::ALL
        .iter()
        .map(|&kind| (kind, bank.account(kind).used()))
        .collect()
}

fn snapshot_usage(usage: &ConsumerResourceUsage) -> Vec<(ConsumerResource, u64)> {
    ConsumerResource::ALL
        .into_iter()
        .map(|kind| (kind, usage.used(kind)))
        .collect()
}

fn two_property_td(id: Option<&str>, http_href: &str, udp_href: &str) -> Thing {
    let mut doc = json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "Dual-Binding Sensor",
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "security": ["none"],
        "properties": {
            "temp": {
                "type": "integer",
                "readOnly": true,
                "forms": [{ "href": http_href }]
            },
            "pressure": {
                "type": "integer",
                "readOnly": true,
                "forms": [{ "href": udp_href }]
            }
        }
    });
    if let Some(id) = id {
        doc["id"] = json!(id);
    }
    serde_json::from_value(doc).unwrap()
}

#[test]
fn public_consumer_admits_two_properties_across_http_and_udp_recovers_after_drop_and_executes() {
    let (http_listener, http_href) = bind_http_peer("/temp");
    let (udp_socket, udp_href) = bind_udp_peer();
    let http_hits = Arc::new(AtomicUsize::new(0));
    let udp_hits = Arc::new(AtomicUsize::new(0));
    let http_peer = spawn_http_once(
        http_listener,
        "GET /temp HTTP/1.1\r\n",
        b"42",
        http_hits.clone(),
    );
    let udp_peer = spawn_udp_n(
        udp_socket,
        vec![
            (b"READ /pressure\n", b"7"),
            (b"READ /pressure\n", b"9223372036854775808"),
            (b"READ /pressure\n", b"-9223372036854775809"),
        ],
        udp_hits.clone(),
    );

    let udp_probe = Arc::new(Probe::default());
    let deployment = ConsumerDeployment::new()
        .with_pair(http_pair(10))
        .with_pair(registration(20, udp_probe.clone()));
    let consumer = HostConsumer::try_new(deployment, HostConsumerLimits::default()).unwrap();

    let td = two_property_td(Some("urn:dev:ops:sensor-1"), &http_href, &udp_href);
    let initial = consumer.consume(&td).unwrap();
    let key = initial.key().clone();
    assert_eq!(
        key,
        ConsumerThingKey::public_id("urn:dev:ops:sensor-1").unwrap()
    );
    assert!(initial.is_current());

    // Dropping the initial view and the TD must not revoke the admitted Thing.
    drop(initial);
    drop(td);
    assert_eq!(
        http_hits.load(Ordering::Relaxed),
        0,
        "no wire I/O on admission"
    );
    assert_eq!(
        udp_hits.load(Ordering::Relaxed),
        0,
        "no wire I/O on admission"
    );
    assert_eq!(consumer.len(), 1);
    assert_eq!(consumer.list().unwrap(), vec![key.clone()]);

    // Recover by scoped name and execute both Properties over independent Bindings,
    // including JSON integer boundary values beyond i64 range on the UDP Property.
    let recovered = consumer.thing(&key).unwrap();
    assert!(recovered.is_current());
    assert_eq!(recovered.key(), &key);

    let temp = run_read_blocking(&recovered, consumer.calls(), "temp");
    assert_eq!(temp.binding().binding_id(), BindingId::new(10));
    assert_eq!(&*temp.result().unwrap().data().unwrap().body, b"42");
    drop(temp);

    for expected in [
        b"7".as_slice(),
        b"9223372036854775808".as_slice(),
        b"-9223372036854775809".as_slice(),
    ] {
        let pressure = run_read_blocking(&recovered, consumer.calls(), "pressure");
        assert_eq!(pressure.binding().binding_id(), BindingId::new(20));
        assert_eq!(&*pressure.result().unwrap().data().unwrap().body, expected);
        drop(pressure);
    }

    assert_eq!(http_hits.load(Ordering::Relaxed), 1);
    assert_eq!(udp_hits.load(Ordering::Relaxed), 3);
    assert_eq!(
        udp_probe.starts.load(Ordering::Relaxed),
        1,
        "no warm recompilation on execution"
    );

    // Explicit removal fences recovered views and reclaims all Thing backing.
    consumer.remove(&key).unwrap();
    assert!(!recovered.is_current());
    assert!(matches!(
        recovered.read_property(consumer.calls(), "temp", Deadline::NONE, now()),
        Err(CoreError::StaleHandle(_))
    ));
    assert!(matches!(consumer.thing(&key), Err(CoreError::NotFound(_))));
    assert!(consumer.list().unwrap().is_empty());
    let usage = consumer.resource_usage();
    drop(recovered);
    drop(consumer);
    assert!(
        usage.all_zero(),
        "dropping HostConsumer must reclaim all remaining backing"
    );

    http_peer.join().unwrap();
    udp_peer.join().unwrap();
}

#[test]
fn late_worker_incompatibility_on_second_property_refuses_atomically_without_traffic_and_allows_retry()
 {
    let (http_listener, http_href) = bind_http_peer("/temp");
    http_listener.set_nonblocking(true).unwrap();
    let (udp_socket, udp_href) = bind_udp_peer();
    udp_socket.set_nonblocking(true).unwrap();

    let udp_probe = Arc::new(Probe::default());
    let deployment = ConsumerDeployment::new()
        .with_pair(http_pair(10))
        .with_pair(registration(20, udp_probe.clone()));
    let consumer = HostConsumer::try_new(deployment, HostConsumerLimits::default()).unwrap();
    let usage = consumer.resource_usage();
    let baseline = snapshot_usage(&usage);

    // Static Preparation succeeds for both HTTP ("temp") and UDP ("pressure"),
    // while actual worker qualification rejects the second Property ("pressure").
    udp_probe.changed.store(true, Ordering::Relaxed);

    // Name properties so HTTP ("alpha_http") sorts at index 0 and qualifies
    // first, while UDP ("zeta_udp") sorts last at index 1 and fails late.
    let td: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "id": "urn:dev:ops:atomic-1",
        "title": "Atomic Dual-Binding Sensor",
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "security": ["none"],
        "properties": {
            "alpha_http": { "type": "integer", "readOnly": true, "forms": [{ "href": http_href }] },
            "zeta_udp": { "type": "integer", "readOnly": true, "forms": [{ "href": udp_href }] }
        }
    }))
    .unwrap();
    let key = ConsumerThingKey::public_id("urn:dev:ops:atomic-1").unwrap();

    let err = consumer
        .consume(&td)
        .err()
        .expect("late worker failure must refuse admission");
    match err {
        ConsumerAdmissionError::WorkerQualification {
            definition_index,
            site,
            operation,
            ..
        } => {
            assert_eq!(definition_index, Some(1));
            assert_eq!(site, Some(FormSite::Property("zeta_udp".into())));
            assert_eq!(operation, Some(Operation::ReadProperty));
        }
        other => panic!("expected located WorkerQualification, got {other:?}"),
    }

    // No partially usable Thing is exposed, no traffic occurred, and no backing leaked.
    assert!(consumer.is_empty());
    assert!(consumer.list().unwrap().is_empty());
    assert!(matches!(consumer.thing(&key), Err(CoreError::NotFound(_))));
    assert_eq!(udp_probe.native.load(Ordering::Relaxed), 0);
    assert_eq!(
        http_listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert_eq!(
        udp_socket.recv_from(&mut [0u8; 64]).unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert_eq!(
        snapshot_usage(&usage),
        baseline,
        "failed late qualification must release all provisional Thing backing"
    );

    // Restoring worker compatibility allows a clean retry at the exact same key.
    udp_probe.changed.store(false, Ordering::Relaxed);
    http_listener.set_nonblocking(false).unwrap();
    udp_socket.set_nonblocking(false).unwrap();
    let http_hits = Arc::new(AtomicUsize::new(0));
    let udp_hits = Arc::new(AtomicUsize::new(0));
    let http_peer = spawn_http_once(
        http_listener,
        "GET /temp HTTP/1.1\r\n",
        b"19",
        http_hits.clone(),
    );
    let udp_peer = spawn_udp_once(udp_socket, b"READ /pressure\n", b"88", udp_hits.clone());

    let admitted = consumer.consume(&td).unwrap();
    assert_eq!(admitted.key(), &key);
    drop(admitted);

    let recovered = consumer.thing(&key).unwrap();
    let temp = run_read_blocking(&recovered, consumer.calls(), "alpha_http");
    assert_eq!(&*temp.result().unwrap().data().unwrap().body, b"19");
    drop(temp);
    let pressure = run_read_blocking(&recovered, consumer.calls(), "zeta_udp");
    assert_eq!(&*pressure.result().unwrap().data().unwrap().body, b"88");
    drop(pressure);

    assert_eq!(http_hits.load(Ordering::Relaxed), 1);
    assert_eq!(udp_hits.load(Ordering::Relaxed), 1);
    consumer.remove(&key).unwrap();
    drop(recovered);
    drop(consumer);
    assert!(usage.all_zero());

    http_peer.join().unwrap();
    udp_peer.join().unwrap();
}

#[test]
fn shared_td_semantics_empty_forms_context_compat_document_uri_related_forms_and_defaults() {
    let udp_probe = Arc::new(Probe::default());
    let deployment = ConsumerDeployment::new()
        .with_pair(http_pair(10))
        .with_pair(registration(20, udp_probe.clone()));
    let consumer = HostConsumer::try_new(deployment, HostConsumerLimits::default()).unwrap();
    let usage = consumer.resource_usage();
    let baseline = snapshot_usage(&usage);

    // 1. Empty affordance forms: [] must be rejected by BOTH consume and inspect.
    let (_udp_unused, udp_href) = bind_udp_peer();
    let empty_forms_td: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "Invalid empty forms",
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "security": ["none"],
        "properties": {
            "a": { "type": "integer", "readOnly": true, "forms": [{ "href": udp_href }] },
            "b": { "type": "integer", "readOnly": true, "forms": [] }
        }
    }))
    .unwrap();
    for res in [
        consumer.consume(&empty_forms_td).map(|_| ()),
        consumer.inspect(&empty_forms_td).map(|_| ()),
    ] {
        assert!(
            matches!(
                res,
                Err(ConsumerAdmissionError::InvalidInput {
                    site: Some(FormSite::Property(ref name)),
                    field: "forms",
                    kind: ValidatedThingInvalidKind::MissingRequiredField,
                    ..
                }) if name.as_str() == "b"
            ),
            "expected located empty-forms rejection, got {res:?}"
        );
    }
    assert!(consumer.is_empty());
    assert_eq!(snapshot_usage(&usage), baseline);

    // 2. Ordered compatibility @context [1.0, 1.1] passes and executes real HTTP + UDP reads;
    //    reversed [1.1, 1.0] is rejected as InvalidInput.
    let (http_listener, http_href) = bind_http_peer("/temp");
    let (udp_socket, udp_href) = bind_udp_peer();
    let http_hits = Arc::new(AtomicUsize::new(0));
    let udp_hits = Arc::new(AtomicUsize::new(0));
    let http_peer = spawn_http_once(
        http_listener,
        "GET /temp HTTP/1.1\r\n",
        b"31",
        http_hits.clone(),
    );
    let udp_peer = spawn_udp_once(udp_socket, b"READ /pressure\n", b"12", udp_hits.clone());

    let compat_td: Thing = serde_json::from_value(json!({
        "@context": [
            "https://www.w3.org/2019/wot/td/v1",
            "https://www.w3.org/2022/wot/td/v1.1"
        ],
        "id": "urn:dev:ops:compat-1",
        "title": "Compat Context Sensor",
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "security": ["none"],
        "properties": {
            "temp": { "type": "integer", "readOnly": true, "forms": [{ "href": http_href }] },
            "pressure": { "type": "integer", "readOnly": true, "forms": [{ "href": udp_href }] }
        }
    }))
    .unwrap();
    let view = consumer.consume(&compat_td).unwrap();
    let t = run_read_blocking(&view, consumer.calls(), "temp");
    assert_eq!(&*t.result().unwrap().data().unwrap().body, b"31");
    drop(t);
    let p = run_read_blocking(&view, consumer.calls(), "pressure");
    assert_eq!(&*p.result().unwrap().data().unwrap().body, b"12");
    drop(p);
    consumer.remove(view.key()).unwrap();
    drop(view);
    http_peer.join().unwrap();
    udp_peer.join().unwrap();

    let reversed_context_td: Thing = serde_json::from_value(json!({
        "@context": [
            "https://www.w3.org/2022/wot/td/v1.1",
            "https://www.w3.org/2019/wot/td/v1"
        ],
        "title": "Reversed Context",
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "security": ["none"],
        "properties": {
            "a": { "type": "integer", "readOnly": true, "forms": [{ "href": udp_href }] }
        }
    }))
    .unwrap();
    assert!(matches!(
        consumer.consume(&reversed_context_td),
        Err(ConsumerAdmissionError::UnsupportedObligation {
            reason: ConsumerUnsupported::SemanticMeaning,
            ..
        })
    ));

    // 3. External applicable document_uri resolves relative hrefs when TD omits `base`.
    let (rel_listener, _) = bind_http_peer("/things/properties/temp");
    let rel_addr: SocketAddr = rel_listener.local_addr().unwrap();
    let rel_hits = Arc::new(AtomicUsize::new(0));
    let rel_peer = spawn_http_once(
        rel_listener,
        "GET /things/properties/temp HTTP/1.1\r\n",
        b"55",
        rel_hits.clone(),
    );
    let rel_td: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "Relative Href Sensor",
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "security": ["none"],
        "properties": {
            "temp": { "type": "integer", "readOnly": true, "forms": [{ "href": "properties/temp" }] }
        }
    }))
    .unwrap();
    // Without document_uri, relative href has no applicable base so no Binding qualifies it.
    assert!(matches!(
        consumer.consume(&rel_td),
        Err(ConsumerAdmissionError::UnsupportedObligation {
            site: FormSite::Property(ref name),
            operation: Operation::ReadProperty,
            reason: ConsumerUnsupported::NoCompleteProvider,
            ..
        }) if name.as_str() == "temp"
    ));
    let doc_uri = BaseUri::parse(&format!("http://{rel_addr}/things/sensor-td.json")).unwrap();
    let view = consumer
        .consume_with(&rel_td, ConsumeOptions::new().with_document_uri(&doc_uri))
        .unwrap();
    let r = run_read_blocking(&view, consumer.calls(), "temp");
    assert_eq!(&*r.result().unwrap().data().unwrap().body, b"55");
    drop(r);
    consumer.remove(view.key()).unwrap();
    drop(view);
    rel_peer.join().unwrap();

    // 4. Related sibling Forms and effective roles are delivered to the Binding Compiler,
    //    and TD default effective operations expand as expected (1 -> 2 -> 3 definitions).
    udp_probe.observed_inputs.lock().unwrap().clear();
    let sibling_http = "http://127.0.0.1:38081/temp";
    let read_only_td: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "Defaults 1",
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "security": ["none"],
        "properties": {
            "a": {
                "type": "integer",
                "readOnly": true,
                "forms": [
                    { "href": udp_href },
                    { "href": sibling_http }
                ]
            }
        }
    }))
    .unwrap();
    let prepared_ro = consumer.prepare(&read_only_td).unwrap();
    assert_eq!(prepared_ro.definitions().len(), 1);
    assert_eq!(
        prepared_ro.definitions()[0].operation(),
        Operation::ReadProperty
    );
    drop(prepared_ro);

    let read_write_td: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "Defaults 2",
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "security": ["none"],
        "properties": {
            "a": {
                "type": "integer",
                "forms": [
                    { "href": udp_href },
                    { "href": sibling_http }
                ]
            }
        }
    }))
    .unwrap();
    udp_probe.observed_inputs.lock().unwrap().clear();
    let prepared_rw = consumer.prepare(&read_write_td).unwrap();
    assert_eq!(prepared_rw.definitions().len(), 2);
    {
        let observed = udp_probe.observed_inputs.lock().unwrap();
        let read_obs = observed
            .iter()
            .find(|o| o.operation == Operation::ReadProperty)
            .expect("UDP compiler must observe ReadProperty");
        let write_obs = observed
            .iter()
            .find(|o| o.operation == Operation::WriteProperty)
            .expect("UDP compiler must observe WriteProperty");
        assert_eq!(
            read_obs.related_targets,
            vec![(0, udp_href.clone()), (1, sibling_http.to_owned())],
            "compiler must receive sibling related_forms in TD order"
        );
        assert!(!read_obs.has_input && read_obs.has_output);
        assert!(write_obs.has_input && !write_obs.has_output);
    }
    drop(prepared_rw);

    let with_root_collection: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "Defaults 3",
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "security": ["none"],
        "properties": {
            "a": { "type": "integer", "forms": [{ "href": udp_href }] }
        },
        "forms": [{ "href": "http://127.0.0.1:38081/props", "op": "readallproperties" }]
    }))
    .unwrap();
    let prepared_col = consumer.prepare(&with_root_collection).unwrap();
    assert_eq!(prepared_col.definitions().len(), 3);
    drop(prepared_col);
    drop(consumer);
    assert!(usage.all_zero());
}

#[test]
fn complete_interface_coverage_form_fallback_ambiguity_and_wire_convention_preference() {
    let (_udp_sock, udp_href) = bind_udp_peer();
    let (_http_sock, http_href) = bind_http_peer("/b");
    let udp_probe = Arc::new(Probe::default());

    // 1. Unsupported sibling affordance (Event) refuses whole Thing.
    let deployment = ConsumerDeployment::new()
        .with_pair(http_pair(10))
        .with_pair(registration(20, udp_probe.clone()));
    let consumer = HostConsumer::try_new(deployment, HostConsumerLimits::default()).unwrap();
    let with_event: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "Has Unsupported Event",
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "security": ["none"],
        "properties": {
            "a": { "type": "integer", "readOnly": true, "forms": [{ "href": udp_href }] }
        },
        "events": {
            "alarm": { "forms": [{ "href": http_href }] }
        }
    }))
    .unwrap();
    assert!(matches!(
        consumer.consume(&with_event),
        Err(ConsumerAdmissionError::UnsupportedObligation {
            site: FormSite::Event(ref name),
            operation: Operation::SubscribeEvent,
            reason: ConsumerUnsupported::Operation,
            ..
        }) if name.as_str() == "alarm"
    ));
    assert!(consumer.is_empty());

    // 2. Redundant unsupported Form fallback + ambiguity confinement vs first-viable ambiguity.
    let udp_probe2 = Arc::new(Probe::default());
    let dual_http = HostConsumer::try_new(
        ConsumerDeployment::new()
            .with_pair(registration(1, udp_probe2.clone()))
            .with_pair(http_pair(2))
            .with_pair(http_pair(3)),
        HostConsumerLimits::default(),
    )
    .unwrap();

    // Form 0 of `a` is unsupported coap:// -> falls back to UDP Form 1.
    // Form 0 of `b` is unambiguously UDP -> later ambiguous HTTP Form 1 is never needed!
    let confined_td: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "Fallback and Confined Ambiguity",
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "security": ["none"],
        "properties": {
            "a": {
                "type": "integer",
                "readOnly": true,
                "forms": [
                    { "href": "coap://127.0.0.1:5683/a" },
                    { "href": udp_href }
                ]
            },
            "b": {
                "type": "integer",
                "readOnly": true,
                "forms": [
                    { "href": udp_href },
                    { "href": http_href }
                ]
            }
        }
    }))
    .unwrap();
    let view = dual_http.consume(&confined_td).unwrap();
    dual_http.remove(view.key()).unwrap();
    drop(view);
    let report = dual_http.inspect(&confined_td).unwrap();
    assert!(report.entries().iter().any(|e| {
        e.site == FormSite::Property("b".into())
            && e.form == 1
            && e.qualification == ConsumerQualification::Ambiguous
    }));
    drop(report);

    // Putting ambiguous HTTP Form FIRST on `b` refuses admission rather than silently skipping.
    let first_ambiguous_td: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "First Viable Ambiguous",
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "security": ["none"],
        "properties": {
            "a": { "type": "integer", "readOnly": true, "forms": [{ "href": udp_href }] },
            "b": {
                "type": "integer",
                "readOnly": true,
                "forms": [
                    { "href": http_href },
                    { "href": udp_href }
                ]
            }
        }
    }))
    .unwrap();
    assert!(matches!(
        dual_http.consume(&first_ambiguous_td),
        Err(ConsumerAdmissionError::AmbiguousObligation {
            site: FormSite::Property(ref name),
            operation: Operation::ReadProperty,
            form: 0,
            ..
        }) if name.as_str() == "b"
    ));

    // 3. Soft preference over matching WireConvention ("w3c-http-v1") is registration-order
    //    independent; clearing preference refuses; strict pin refuses non-matching Property.
    let http_and_udp_td = two_property_td(None, &http_href, &udp_href);
    for reverse_registration_order in [false, true] {
        let p = Arc::new(Probe::default());
        let deployment = if reverse_registration_order {
            ConsumerDeployment::new()
                .with_pair(http_pair(3))
                .with_pair(http_pair(2))
                .with_pair(registration(1, p))
                .with_preference([BindingId::new(2)])
        } else {
            ConsumerDeployment::new()
                .with_pair(registration(1, p))
                .with_pair(http_pair(2))
                .with_pair(http_pair(3))
                .with_preference([BindingId::new(2)])
        };
        let hc = HostConsumer::try_new(deployment, HostConsumerLimits::default()).unwrap();
        let prepared = hc.prepare(&http_and_udp_td).unwrap();
        assert_eq!(prepared.definitions().len(), 2);
        let temp_def = prepared
            .definitions()
            .iter()
            .find(
                |d| matches!(d.affordance(), AffordanceTarget::Property(n) if n.as_ref() == "temp"),
            )
            .unwrap();
        let pressure_def = prepared
            .definitions()
            .iter()
            .find(|d| {
                matches!(d.affordance(), AffordanceTarget::Property(n) if n.as_ref() == "pressure")
            })
            .unwrap();
        assert_eq!(
            temp_def.binding(),
            BindingId::new(2),
            "soft preference must choose Binding 2 regardless of registration order"
        );
        assert_eq!(pressure_def.binding(), BindingId::new(1));
        drop(prepared);

        // Clearing soft preference re-exposes the HTTP tie as AmbiguousObligation.
        assert!(matches!(
            hc.consume_with(&http_and_udp_td, ConsumeOptions::new().with_preference(&[])),
            Err(ConsumerAdmissionError::AmbiguousObligation {
                site: FormSite::Property(ref name),
                ..
            }) if name.as_str() == "temp"
        ));

        // Strict binding pin to HTTP 2 refuses UDP-only Property "pressure".
        assert!(matches!(
            hc.consume_with(
                &http_and_udp_td,
                ConsumeOptions::new().with_selector(ConsumerSelector {
                    binding: Some(BindingId::new(2)),
                    form: None,
                }),
            ),
            Err(ConsumerAdmissionError::UnsupportedObligation {
                site: FormSite::Property(ref name),
                ..
            }) if name.as_str() == "pressure"
        ));
    }

    // 4. Soft preference MUST NOT override different or omitted WireConvention.
    let udp_only_td: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "UDP Convention Conflict",
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "security": ["none"],
        "properties": {
            "pressure": { "type": "integer", "readOnly": true, "forms": [{ "href": udp_href }] }
        }
    }))
    .unwrap();
    for second_convention in [None, Some(WireConvention::new("different-udp-v2"))] {
        let p1 = Arc::new(Probe::default());
        let p2 = Arc::new(Probe::default());
        let (target1, exec1) = registration(10, p1);
        assert_eq!(target1.convention(), Some(WIRE_CONVENTION));
        let compiler2 =
            clinkz_wot::planning::HostBindingCompilerRegistration::try_new_consumer_extension(
                Compiler {
                    probe: p2.clone(),
                    config: configuration(),
                    oversized_work: false,
                },
            )
            .unwrap_or_else(|e| panic!("{:?}", e.error()));
        let mut target2 = clinkz_wot::planning::open_consumer::ConsumerPreparationTarget::new(
            BindingId::new(11),
            compiler2,
            |_, _| true,
        );
        if let Some(conv) = second_convention {
            target2 = target2.with_convention(conv);
        }
        let hc = HostConsumer::try_new(
            ConsumerDeployment::new()
                .with_binding(target1, exec1)
                .with_binding(target2, execution_input(11, p2))
                .with_preference([BindingId::new(10)]),
            HostConsumerLimits::default(),
        )
        .unwrap();
        assert!(matches!(
            hc.consume(&udp_only_td),
            Err(ConsumerAdmissionError::AmbiguousObligation {
                site: FormSite::Property(ref name),
                core: CoreError::Selection {
                    reason: SelectionFailureReason::AmbiguousBindingOwner,
                    ..
                },
                ..
            }) if name.as_str() == "pressure"
        ));
    }
}

#[test]
fn scoped_management_anonymous_aliases_atomic_replacement_and_independent_source_free_execution() {
    let (http_l1, http_href1) = bind_http_peer("/v1");
    let (udp_s1, udp_href1) = bind_udp_peer();
    let (http_l2, http_href2) = bind_http_peer("/v2");
    let (udp_s2, udp_href2) = bind_udp_peer();

    let udp_probe = Arc::new(Probe::default());
    let consumer = HostConsumer::try_new(
        ConsumerDeployment::new()
            .with_pair(http_pair(10))
            .with_pair(registration(20, udp_probe.clone())),
        HostConsumerLimits::default(),
    )
    .unwrap();

    // 1. Identified PublicId, duplicate rejection, anonymous Local keys, and non-colliding Alias.
    let id_td = two_property_td(Some("urn:dev:ops:shared-name"), &http_href1, &udp_href1);
    let id_view = consumer.consume(&id_td).unwrap();
    assert_eq!(
        id_view.key(),
        &ConsumerThingKey::public_id("urn:dev:ops:shared-name").unwrap()
    );
    assert!(matches!(
        consumer.consume(&id_td),
        Err(ConsumerAdmissionError::Registration(CoreError::Validation(
            _
        )))
    ));

    let anon_td = two_property_td(None, &http_href1, &udp_href1);
    let anon_a = consumer.consume(&anon_td).unwrap();
    let anon_b = consumer.consume(&anon_td).unwrap();
    assert!(anon_td.id.is_none(), "anonymous TD must not be mutated");
    assert!(matches!(anon_a.key(), ConsumerThingKey::Local(_)));
    assert!(matches!(anon_b.key(), ConsumerThingKey::Local(_)));
    assert_ne!(anon_a.key(), anon_b.key());

    // Alias with identical string coexists with PublicId in a distinct namespace.
    let alias_view = consumer
        .consume_with(
            &anon_td,
            ConsumeOptions::new().with_alias("urn:dev:ops:shared-name"),
        )
        .unwrap();
    assert_eq!(
        alias_view.key(),
        &ConsumerThingKey::alias("urn:dev:ops:shared-name").unwrap()
    );
    assert_eq!(consumer.len(), 4);
    assert_eq!(consumer.list().unwrap().len(), 4);

    // Conditional removal requires current view.
    let alias_key = alias_view.key().clone();
    consumer.remove_if_current(&alias_view).unwrap();
    assert!(matches!(
        consumer.remove_if_current(&alias_view),
        Err(CoreError::StaleHandle(_) | CoreError::NotFound(_))
    ));
    assert!(matches!(
        consumer.thing(&alias_key),
        Err(CoreError::NotFound(_))
    ));
    consumer.remove(anon_a.key()).unwrap();
    consumer.remove(anon_b.key()).unwrap();
    drop((anon_a, anon_b, alias_view));

    // 2. Atomic replacement preserves live incumbent on late worker failure,
    //    then swaps cleanly when worker compatibility is restored.
    let http_hits1 = Arc::new(AtomicUsize::new(0));
    let udp_hits1 = Arc::new(AtomicUsize::new(0));
    let http_p1 = spawn_http_once(http_l1, "GET /v1 HTTP/1.1\r\n", b"101", http_hits1.clone());
    let udp_p1 = spawn_udp_once(udp_s1, b"READ /pressure\n", b"201", udp_hits1.clone());

    let td_v2 = two_property_td(Some("urn:dev:ops:shared-name"), &http_href2, &udp_href2);
    udp_probe.changed.store(true, Ordering::Relaxed);
    assert!(matches!(
        consumer.replace(id_view.key(), &td_v2),
        Err(ConsumerAdmissionError::WorkerQualification { .. })
    ));
    // Incumbent v1 remains current and executable after restoring worker compatibility!
    assert!(id_view.is_current());
    udp_probe.changed.store(false, Ordering::Relaxed);
    let t1 = run_read_blocking(&id_view, consumer.calls(), "temp");
    assert_eq!(&*t1.result().unwrap().data().unwrap().body, b"101");
    drop(t1);
    let p1 = run_read_blocking(&id_view, consumer.calls(), "pressure");
    assert_eq!(&*p1.result().unwrap().data().unwrap().body, b"201");
    drop(p1);
    http_p1.join().unwrap();
    udp_p1.join().unwrap();

    // Now succeed replacement v1 -> v2.
    let http_hits2 = Arc::new(AtomicUsize::new(0));
    let udp_hits2 = Arc::new(AtomicUsize::new(0));
    let http_p2 = spawn_http_once(http_l2, "GET /v2 HTTP/1.1\r\n", b"102", http_hits2.clone());
    let udp_p2 = spawn_udp_once(udp_s2, b"READ /pressure\n", b"202", udp_hits2.clone());

    let v2_view = consumer.replace(id_view.key(), &td_v2).unwrap();
    assert!(!id_view.is_current(), "replaced incumbent must be fenced");
    assert!(v2_view.is_current());
    let t2 = run_read_blocking(&v2_view, consumer.calls(), "temp");
    assert_eq!(&*t2.result().unwrap().data().unwrap().body, b"102");
    drop(t2);
    let p2 = run_read_blocking(&v2_view, consumer.calls(), "pressure");
    assert_eq!(&*p2.result().unwrap().data().unwrap().body, b"202");
    drop(p2);
    http_p2.join().unwrap();
    udp_p2.join().unwrap();

    consumer.remove(v2_view.key()).unwrap();
    let usage = consumer.resource_usage();
    drop((id_view, v2_view, consumer));
    assert!(usage.all_zero());

    // 3. Independent Preparation -> drop TD & Preparation -> source-free ConsumerOwner execution.
    let (sf_http_l, sf_http_href) = bind_http_peer("/sf");
    let (sf_udp_s, sf_udp_href) = bind_udp_peer();
    let sf_http_hits = Arc::new(AtomicUsize::new(0));
    let sf_udp_hits = Arc::new(AtomicUsize::new(0));
    let sf_http_peer = spawn_http_once(
        sf_http_l,
        "GET /sf HTTP/1.1\r\n",
        b"77",
        sf_http_hits.clone(),
    );
    let sf_udp_peer = spawn_udp_once(sf_udp_s, b"READ /pressure\n", b"88", sf_udp_hits.clone());

    let prep_bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let sf_probe_prep = Arc::new(Probe::default());
    let (http_target, http_exec) = http_pair(30);
    let (udp_target, _) = registration(40, sf_probe_prep.clone());
    let prepared_interface: PreparedConsumerInterface = {
        let prep_td = two_property_td(Some("urn:dev:ops:source-free"), &sf_http_href, &sf_udp_href);
        let prep_reg = ConsumerRegistry::try_new(vec![http_target, udp_target])
            .unwrap_or_else(|e| panic!("{:?}", e.error()));
        prep_reg
            .prepare(
                &prep_td,
                &ConsumerPreparationCapacity::in_host_pool(&prep_bank),
                ConsumerSelectionPolicy::default(),
            )
            .unwrap()
    };
    assert_eq!(
        sf_probe_prep.compiler_drops.load(Ordering::Relaxed),
        1,
        "preparation compiler must drop before execution begins"
    );

    // Source-free runtime execution with completely independent bank and ConsumerOwner.
    let exec_bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let sf_probe_exec = Arc::new(Probe::default());
    let exec_reg = ConsumerExecutionRegistry::try_new(
        vec![http_exec, execution_input(40, sf_probe_exec)],
        &exec_bank,
    )
    .unwrap_or_else(|e| panic!("{:?}", e.error()));
    let calls = ConsumerCalls::try_new(exec_bank.clone(), 4).unwrap();
    let owner = ConsumerOwner::try_new(exec_bank.clone(), 4, &calls).unwrap();

    let admitted = owner
        .admit(
            ConsumerKeySpec::PublicId("urn:dev:ops:source-free"),
            &prepared_interface,
            &exec_reg,
        )
        .unwrap();
    let sf_key = admitted.key().clone();
    drop(admitted);
    drop(prepared_interface);
    drop(exec_reg);

    let recovered = owner.get(&sf_key).unwrap();
    let sf_temp = run_read_blocking(&recovered, &calls, "temp");
    assert_eq!(&*sf_temp.result().unwrap().data().unwrap().body, b"77");
    drop(sf_temp);
    let sf_pressure = run_read_blocking(&recovered, &calls, "pressure");
    assert_eq!(&*sf_pressure.result().unwrap().data().unwrap().body, b"88");
    drop(sf_pressure);

    owner.remove(&sf_key).unwrap();
    drop((recovered, calls, owner));
    sf_http_peer.join().unwrap();
    sf_udp_peer.join().unwrap();
    assert_eq!(
        snapshot_accounts(&prep_bank)
            .into_iter()
            .filter(|&(_, used)| used != 0)
            .collect::<Vec<_>>(),
        Vec::new()
    );
    assert_eq!(
        snapshot_accounts(&exec_bank)
            .into_iter()
            .filter(|&(_, used)| used != 0)
            .collect::<Vec<_>>(),
        Vec::new()
    );
}

#[test]
fn separate_preparation_carries_whole_interface_coverage_and_distinguishes_required_subsets() {
    let (http_listener, http_href) = bind_http_peer("/temp");
    let (udp_socket, udp_href) = bind_udp_peer();
    let http_hits = Arc::new(AtomicUsize::new(0));
    let udp_hits = Arc::new(AtomicUsize::new(0));
    let http_peer = spawn_http_once(
        http_listener,
        "GET /temp HTTP/1.1\r\n",
        b"15",
        http_hits.clone(),
    );
    let udp_peer = spawn_udp_once(udp_socket, b"READ /pressure\n", b"25", udp_hits.clone());

    let udp_probe = Arc::new(Probe::default());
    let consumer = HostConsumer::try_new(
        ConsumerDeployment::new()
            .with_pair(http_pair(10))
            .with_pair(registration(20, udp_probe)),
        HostConsumerLimits::default(),
    )
    .unwrap();
    let usage = consumer.resource_usage();

    let td = two_property_td(Some("urn:dev:intact"), &http_href, &udp_href);
    let prepared: PreparedConsumerInterface = consumer.prepare(&td).unwrap();
    assert_eq!(prepared.described_id(), Some("urn:dev:intact"));
    assert_eq!(prepared.definitions().len(), 2);

    // Admit the intact whole-interface bundle after dropping the TD.
    drop(td);
    let admitted = consumer
        .admit_prepared(ConsumerKeySpec::PublicId("urn:dev:intact"), &prepared)
        .unwrap();
    let key = admitted.key().clone();
    drop((admitted, prepared));

    let recovered = consumer.thing(&key).unwrap();
    let t = run_read_blocking(&recovered, consumer.calls(), "temp");
    assert_eq!(&*t.result().unwrap().data().unwrap().body, b"15");
    drop(t);
    let p = run_read_blocking(&recovered, consumer.calls(), "pressure");
    assert_eq!(&*p.result().unwrap().data().unwrap().body, b"25");
    drop(p);
    consumer.remove(&key).unwrap();
    drop((recovered, consumer));
    assert!(usage.all_zero());
    http_peer.join().unwrap();
    udp_peer.join().unwrap();

    // Subset prepared via `prepare_required` never yields a whole-interface bundle.
    let subset_td = two_property_td(
        Some("urn:dev:subset"),
        "http://127.0.0.1:38080/temp",
        "linkedudp://127.0.0.1:39991/pressure",
    );
    let subset_probe = Arc::new(Probe::default());
    let (http_target, _) = http_pair(10);
    let (udp_target, _) = registration(20, subset_probe);
    let reg = ConsumerRegistry::try_new(vec![http_target, udp_target])
        .unwrap_or_else(|e| panic!("{:?}", e.error()));
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let subset = reg
        .prepare_required(
            &subset_td,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            &[clinkz_wot::planning::open_consumer::ConsumerOperation {
                site: clinkz_wot::core::thing::AffordanceSite::Property("temp"),
                operation: Operation::ReadProperty,
                selector: ConsumerSelector::default(),
            }],
        )
        .unwrap();
    assert_eq!(subset.definitions().len(), 1);
    assert_eq!(subset.definitions()[0].name(), Some("temp"));
    drop((subset, reg));
    assert!(
        snapshot_accounts(&bank)
            .into_iter()
            .all(|(_, used)| used == 0)
    );
}

#[test]
fn single_owner_call_pool_enforces_shared_cap_and_zero_ceiling_refuses_before_publish() {
    // 1. Shared pool with `shared_calls = 1` enforces the ceiling across a HostConsumer
    //    even when the consumer's local `max_calls = 32`, while still allowing a new
    //    Thing to be admitted under transient occupancy.
    let (udp_socket, udp_href) = bind_udp_peer();
    let pool = ConsumerResourcePool::new(ConsumerPoolLimits {
        shared_calls: 1,
        ..ConsumerPoolLimits::default()
    });
    let usage = pool.usage();
    let probe = Arc::new(Probe::default());
    let consumer = HostConsumer::try_new_in_pool(
        ConsumerDeployment::new().with_pair(registration(20, probe)),
        HostConsumerLimits {
            max_things: 4,
            max_calls: 32,
        },
        &pool,
    )
    .unwrap();
    let td1: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "id": "urn:dev:pool:1",
        "title": "Pool Sensor 1",
        "security": ["none"],
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "properties": {
            "pressure": { "type": "integer", "readOnly": true, "forms": [{ "href": udp_href }] }
        }
    }))
    .unwrap();
    let view1 = consumer.consume(&td1).unwrap();
    let mut call1 = view1
        .read_property(consumer.calls(), "pressure", Deadline::NONE, now())
        .unwrap();
    assert_eq!(usage.shared_calls_used(), 1);

    // Second concurrent Read hits the single enforcing pool ceiling at 1.
    assert!(matches!(
        view1.read_property(consumer.calls(), "pressure", Deadline::NONE, now()),
        Err(CoreError::LimitExceeded {
            resource: ResourceKind::PendingHandlerCallsGlobalMax,
            ..
        })
    ));

    // Transient occupancy does NOT block admitting a second compatible Thing.
    let td2: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "id": "urn:dev:pool:2",
        "title": "Pool Sensor 2",
        "security": ["none"],
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "properties": {
            "pressure": { "type": "integer", "readOnly": true, "forms": [{ "href": udp_href }] }
        }
    }))
    .unwrap();
    let view2 = consumer.consume(&td2).unwrap();
    assert!(view2.is_current());

    call1.cancel();
    let _ = call1.poll(&mut Context::from_waker(Waker::noop()), now());
    drop((call1, view1, view2, consumer, udp_socket));
    assert!(usage.all_zero());

    // 2. Pool with `shared_calls = 0` refuses admission before publishing the Thing.
    let zero_pool = ConsumerResourcePool::new(ConsumerPoolLimits {
        shared_calls: 0,
        ..ConsumerPoolLimits::default()
    });
    let zero_usage = zero_pool.usage();
    let zero_probe = Arc::new(Probe::default());
    let zero_consumer = HostConsumer::try_new_in_pool(
        ConsumerDeployment::new().with_pair(registration(20, zero_probe)),
        HostConsumerLimits::default(),
        &zero_pool,
    )
    .unwrap();
    assert!(matches!(
        zero_consumer.consume(&td1),
        Err(ConsumerAdmissionError::WorkerQualification {
            core: CoreError::LimitExceeded {
                resource: ResourceKind::PendingHandlerCallsGlobalMax,
                limit: 0,
                requested: Some(1),
                ..
            },
            ..
        })
    ));
    assert!(zero_consumer.is_empty());
    drop(zero_consumer);
    assert!(zero_usage.all_zero());
}

#[test]
fn semantic_arena_limit_surfaces_distinct_diagnostic_while_usable_fallback_wins() {
    let (_sock, udp_href) = bind_udp_peer();
    let probe = Arc::new(Probe::default());
    let consumer = HostConsumer::try_new(
        ConsumerDeployment::new().with_pair(registration(20, probe)),
        HostConsumerLimits::default(),
    )
    .unwrap();
    let usage = consumer.resource_usage();

    // Small 2-item annotation succeeds.
    let small_td: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "Small Annotation",
        "security": ["none"],
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "properties": {
            "p": {
                "type": "integer",
                "readOnly": true,
                "forms": [{ "href": udp_href, "ex:metadata": [0, 1] }]
            }
        }
    }))
    .unwrap();
    let view = consumer.consume(&small_td).unwrap();
    consumer.remove(view.key()).unwrap();
    drop(view);

    // Growing annotation past 128 nodes surfaces SemanticLimit (not SemanticMeaning).
    let oversized_td: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "Oversized Annotation",
        "security": ["none"],
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "properties": {
            "p": {
                "type": "integer",
                "readOnly": true,
                "forms": [{ "href": udp_href, "ex:metadata": vec![0; 128] }]
            }
        }
    }))
    .unwrap();
    let report = consumer.inspect(&oversized_td).unwrap();
    assert_eq!(
        report.entries()[0].qualification,
        ConsumerQualification::Limited(SemanticLimit::Nodes)
    );
    drop(report);
    assert!(matches!(
        consumer.consume(&oversized_td),
        Err(ConsumerAdmissionError::SemanticLimit {
            site: FormSite::Property(ref p),
            operation: Operation::ReadProperty,
            form: 0, limit: SemanticLimit::Nodes, ..
        }) if p == "p"
    ));

    let mut inconclusive = serde_json::to_value(&oversized_td).unwrap();
    inconclusive["properties"]["p"]["forms"]
        .as_array_mut()
        .unwrap()
        .insert(
            0,
            json!({"href": format!("{}/{}", udp_href, "x".repeat(256))}),
        );
    let inconclusive = serde_json::from_value(inconclusive).unwrap();
    assert!(matches!(
        consumer.prepare(&inconclusive),
        Err(ConsumerAdmissionError::SemanticLimit {
            form: 1,
            limit: SemanticLimit::Nodes,
            ..
        })
    ));

    let mut deep = serde_json::to_value(&oversized_td).unwrap();
    deep["properties"]["p"]["forms"][0]["ex:metadata"] = (0..23).fold(json!(0), |v, _| json!([v]));
    let deep = serde_json::from_value(deep).unwrap();
    assert!(matches!(
        consumer.prepare(&deep),
        Err(ConsumerAdmissionError::SemanticLimit {
            form: 0,
            limit: SemanticLimit::Depth,
            ..
        })
    ));

    // Adding a healthy fallback Form still lets admission succeed.
    let fallback_td: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "Fallback Annotation",
        "security": ["none"],
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "properties": {
            "p": {
                "type": "integer",
                "readOnly": true,
                "forms": [
                    { "href": udp_href, "ex:metadata": vec![0; 128] },
                    { "href": udp_href }
                ]
            }
        }
    }))
    .unwrap();
    let prepared = consumer.prepare(&fallback_td).unwrap();
    assert_eq!(prepared.definitions()[0].form(), 1);
    drop((prepared, consumer));
    assert!(usage.all_zero());
}

#[test]
fn a_requested_sibling_scope_reports_the_bound_that_ended_its_loan() {
    let (socket, href) = bind_udp_peer();
    let address = socket.local_addr().unwrap();
    let source = |companion_first| {
        let companion = json!({"href":format!("linkedudp://{address}/companion"), "htv:methodName":"POST", "urn:extra":vec![0;65]});
        let unrelated =
            json!({"href":format!("linkedudp://{address}/unrelated"), "urn:extra":vec![0;65]});
        let selected = json!({"href":href});
        let forms = if companion_first {
            vec![selected, companion, unrelated]
        } else {
            vec![selected, unrelated, companion]
        };
        serde_json::from_value(json!({
            "@context":"https://www.w3.org/2022/wot/td/v1.1", "title":"Related Forms",
            "security":["n"], "securityDefinitions":{"n":{"scheme":"nosec"}},
            "properties":{"p":{"type":"integer", "readOnly":true, "forms":forms}},
        }))
        .unwrap()
    };
    let probe = Arc::new(Probe::default());
    let consumer = HostConsumer::try_new(
        ConsumerDeployment::new().with_pair(registration(20, probe.clone())),
        HostConsumerLimits::default(),
    )
    .unwrap();
    let pinned = ConsumeOptions {
        selector: ConsumerSelector {
            binding: None,
            form: Some(0),
        },
        ..Default::default()
    };
    assert!(consumer.prepare_with(&source(false), pinned).is_ok());
    probe.require_companion_post.store(true, Ordering::Relaxed);
    assert!(consumer.prepare_with(&source(true), pinned).is_ok());
    assert!(matches!(
        consumer.prepare_with(&source(false), pinned),
        Err(ConsumerAdmissionError::SemanticLimit {
            operation: Operation::ReadProperty,
            form: 2,
            limit: SemanticLimit::Nodes,
            ..
        })
    ));
    let report = consumer.inspect_with(&source(false), pinned).unwrap();
    assert!(report.entries().iter().any(|item| item.form == 0
        && item.qualification == ConsumerQualification::Limited(SemanticLimit::Nodes)));
}

#[test]
fn sibling_form_scoped_protocol_terms_are_visible_to_compiler_and_preference_scan_is_charged_once()
{
    // 1. Sibling Form scoped `htv:methodName` terms are visible from Form 0's compiler loan.
    let (_sock, udp_href) = bind_udp_peer();
    let probe = Arc::new(Probe::default());
    let consumer = HostConsumer::try_new(
        ConsumerDeployment::new().with_pair(registration(20, probe.clone())),
        HostConsumerLimits::default(),
    )
    .unwrap();
    let td: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "Sibling Scoped Methods",
        "security": ["none"],
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "properties": {
            "p": {
                "type": "integer",
                "readOnly": true,
                "forms": [
                    { "href": udp_href, "htv:methodName": "GET" },
                    { "href": udp_href, "htv:methodName": "POST" }
                ]
            }
        }
    }))
    .unwrap();
    probe.observed_inputs.lock().unwrap().clear();
    let prepared = consumer.prepare(&td).unwrap();
    drop(prepared);
    let observed = probe.observed_inputs.lock().unwrap();
    let form0 = observed
        .iter()
        .find(|o| o.form_index == 0)
        .expect("Form 0 must be compiled");
    assert_eq!(
        form0.related_http_methods,
        vec![(0, Some("GET".to_owned())), (1, Some("POST".to_owned()))],
        "compiler must observe sibling Form scoped protocol terms in the same loan"
    );
    drop(observed);
    drop(consumer);

    // 2. Preference-list scan is charged once per assessment (128 prepended IDs debit 128 probes).
    let (http_target2, _) = http_pair(2);
    let (http_target3, _) = http_pair(3);
    let reg = ConsumerRegistry::try_new(vec![http_target2, http_target3])
        .unwrap_or_else(|e| panic!("{:?}", e.error()));
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let http_td: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "Pref Charge",
        "security": ["none"],
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "properties": {
            "a": { "type": "integer", "readOnly": true, "forms": [{ "href": "http://127.0.0.1:38080/a" }] },
            "b": { "type": "integer", "readOnly": true, "forms": [{ "href": "http://127.0.0.1:38080/b" }] }
        }
    }))
    .unwrap();
    let policy = |prefer| ConsumerSelectionPolicy {
        prefer,
        ..Default::default()
    };
    let short = [BindingId::new(2)];
    let limits = GatewayDefaultV1::LIMITS.clone().with_limit(
        ResourceKind::BindingAndContributorProbesPerAdmissionMax,
        Some(4),
    );
    let tight = Arc::new(HostResourceAccounts::new(&limits));
    let prepared = reg
        .prepare(
            &http_td,
            &ConsumerPreparationCapacity::in_host_pool(&tight),
            policy(&short),
        )
        .unwrap();
    assert!(
        prepared
            .definitions()
            .iter()
            .all(|d| d.binding() == short[0])
    );
    drop(prepared);
    let long_pref = vec![BindingId::new(42); 16_385];
    for bank in [&tight, &bank] {
        assert!(matches!(
            reg.prepare(
                &http_td,
                &ConsumerPreparationCapacity::in_host_pool(bank),
                policy(&long_pref)
            ),
            Err(ConsumerPreparationError::Runtime(
                CoreError::LimitExceeded {
                    resource: ResourceKind::BindingAndContributorProbesPerAdmissionMax,
                    ..
                }
            ))
        ));
    }
    let config = ConsumerDeployment::new()
        .with_pair(http_pair(2))
        .with_preference(long_pref.clone());
    let consumer = HostConsumer::try_new(config, HostConsumerLimits::default()).unwrap();
    assert!(consumer.prepare(&http_td).is_err());
    assert!(
        consumer
            .prepare_with(
                &http_td,
                ConsumeOptions {
                    prefer: Some(&short),
                    ..Default::default()
                }
            )
            .is_ok()
    );

    drop(reg);
    assert!(
        snapshot_accounts(&bank)
            .into_iter()
            .all(|(_, used)| used == 0)
    );
}

#[test]
fn required_uri_operands_are_funded_before_host_publication() {
    let target = "http://127.0.0.1:39991/items/{item}";
    let mut value = serde_json::to_value(td_with_one_read("urn:uri-budget", target)).unwrap();
    value["uriVariables"] = json!({"item": {"type":"string"}});
    let td = serde_json::from_value(value).unwrap();
    let pool = ConsumerResourcePool::new(ConsumerPoolLimits {
        cleanup_bytes: 18_000,
        ..Default::default()
    });
    let consumer = HostConsumer::try_new_in_pool(
        ConsumerDeployment::new().with_pair(http_pair(11)),
        HostConsumerLimits {
            max_calls: 1,
            ..Default::default()
        },
        &pool,
    )
    .unwrap();
    let prepared = consumer.prepare(&td).unwrap();
    let key = ConsumerKeySpec::PublicId("urn:uri-budget");
    for refusal in [
        consumer.consume(&td),
        consumer.admit_prepared(key, &prepared),
    ] {
        assert!(
            matches!(refusal, Err(ConsumerAdmissionError::WorkerQualification {
            operation: Some(Operation::ReadProperty),
            core: CoreError::LimitExceeded {
                resource: ResourceKind::CleanupBytesMax, limit: 18_000, requested: Some(n), ..
            }, ..
        }) if n > 18_000)
        );
    }
    assert!(consumer.is_empty());
    drop((prepared, consumer));
    assert!(pool.usage().all_zero());
}

#[test]
fn linked_compiler_support_cannot_recursively_assess_a_second_registry() {
    let target = "linkedudp://127.0.0.1:39991/a";
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let nested_probe = Arc::new(Probe::default());
    let nested = ConsumerRegistry::try_new(vec![registration(2, nested_probe.clone()).0])
        .unwrap_or_else(|_| panic!());
    let source = td_with_one_read("urn:nested", target);
    let supplied_bank = bank.clone();
    let first = registration(1, Arc::new(Probe::default()))
        .0
        .with_capabilities(move |_, _| {
            assert!(matches!(
                nested.prepare(
                    &source,
                    &ConsumerPreparationCapacity::in_host_pool(&supplied_bank),
                    Default::default()
                ),
                Err(ConsumerPreparationError::Runtime(CoreError::Lifecycle(_)))
            ));
            true
        });
    let registry = ConsumerRegistry::try_new(vec![first]).unwrap_or_else(|_| panic!());
    let prepared = registry
        .prepare(
            &td_with_one_read("urn:outer", target),
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            Default::default(),
        )
        .unwrap();
    assert_eq!(prepared.described_id(), Some("urn:outer"));
    assert_eq!(nested_probe.bounds.load(Ordering::Relaxed), 0);
    drop(prepared);
    assert!(
        snapshot_accounts(&bank)
            .into_iter()
            .all(|(_, used)| used == 0)
    );
}

#[test]
fn compiler_cursor_holds_the_same_temporary_allowance_as_the_td_walk() {
    let thing = td_with_one_read("urn:scratch", "linkedudp://127.0.0.1:39991/temperature");
    let probe = Arc::new(Probe::default());
    let registry = ConsumerRegistry::try_new(vec![registration(1, probe.clone()).0])
        .unwrap_or_else(|_| panic!());
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let prepared = registry
        .prepare(
            &thing,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            Default::default(),
        )
        .unwrap();
    let temporary = ResourceKind::AdmissionTemporaryBytesGlobalMax;
    let per_operation = ResourceKind::AdmissionTemporaryBytesPerOperationMax;
    let peak = bank.account(temporary).peak();
    assert!(peak > 131_072);
    assert_eq!(bank.account(temporary).used(), 0);
    drop(prepared);

    for kind in [per_operation, temporary] {
        let limits = GatewayDefaultV1::LIMITS
            .clone()
            .with_limit(kind, Some(peak - 1));
        let bank = Arc::new(HostResourceAccounts::new(&limits));
        let starts = probe.starts.load(Ordering::Relaxed);
        assert!(
            registry
                .prepare(
                    &thing,
                    &ConsumerPreparationCapacity::in_host_pool(&bank),
                    Default::default()
                )
                .is_err()
        );
        assert_eq!(
            probe.starts.load(Ordering::Relaxed),
            starts,
            "the last compiler scratch lease must refuse before native compilation"
        );
        assert!(bank.account(temporary).peak() < peak);
        assert!(
            snapshot_accounts(&bank)
                .into_iter()
                .all(|(_, used)| used == 0)
        );
    }

    let zero = Arc::new(HostResourceAccounts::new(
        &GatewayDefaultV1::LIMITS
            .clone()
            .with_limit(ResourceKind::CleanupBytesMax, Some(0)),
    ));
    assert!(
        registry
            .prepare(
                &thing,
                &ConsumerPreparationCapacity::in_host_pool(&zero),
                Default::default()
            )
            .is_err()
    );
    assert!(
        snapshot_accounts(&zero)
            .into_iter()
            .all(|(_, used)| used == 0)
    );
}

fn td_with_one_read(id: &str, target: &str) -> Thing {
    serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "id": id, "title": "Sensor",
        "security": ["none"], "securityDefinitions": {"none":{"scheme":"nosec"}},
        "properties": {"value": {"type":"integer","readOnly":true,"forms":[{"href":target}]}},
    }))
    .unwrap()
}

#[test]
fn admitted_interface_and_its_first_call_must_fit_the_same_cleanup_pool() {
    let (listener, href) = bind_http_peer("/value");
    let id = "urn:dev:cleanup-proof";
    let td = td_with_one_read(id, &href);
    let (target, _) = http_pair(4);
    let registry = ConsumerRegistry::try_new(vec![target]).ok().unwrap();
    let separate = ConsumerPreparationCapacity::default();
    assert!(
        !registry
            .inspect(&td, &separate, Default::default())
            .unwrap()
            .entries()
            .is_empty()
    );
    let incumbent_def = registry
        .prepare(&td, &separate, Default::default())
        .unwrap();

    let create = |items| {
        let pool = ConsumerResourcePool::new(ConsumerPoolLimits {
            cleanup_items: items,
            ..ConsumerPoolLimits::default()
        });
        let host = HostConsumer::try_new_in_pool(
            ConsumerDeployment::new().with_pair(http_pair(4)),
            HostConsumerLimits {
                max_calls: 1,
                max_things: 2,
            },
            &pool,
        )
        .unwrap();
        (pool, host)
    };
    let (tight, host) = create(2);
    let check_refusal = |result| {
        assert!(matches!(
            result,
            Err(ConsumerAdmissionError::WorkerQualification {
                core: CoreError::LimitExceeded {
                    resource: ResourceKind::CleanupItemsMax,
                    limit: 2,
                    requested: Some(3),
                    ..
                },
                ..
            })
        ))
    };
    check_refusal(host.consume(&td));
    assert!(host.is_empty());
    let incumbent = host
        .admit_prepared(ConsumerKeySpec::PublicId(id), &incumbent_def)
        .unwrap();
    let candidate = registry
        .prepare(&td, &tight.preparation_capacity(), Default::default())
        .unwrap();
    assert_eq!(tight.usage().used(ConsumerResource::CleanupItems), 2);
    check_refusal(host.replace_prepared_if_current(&incumbent, &candidate));
    assert!(incumbent.is_current());
    drop(candidate);
    assert_eq!(tight.usage().used(ConsumerResource::CleanupItems), 0);
    drop((incumbent, host));
    assert!(tight.usage().all_zero());

    let (pool, host) = create(3);
    let view = host.consume(&td).unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let peer = spawn_http_once(listener, "GET /value ", b"7", hits.clone());
    assert!(
        run_read_blocking(&view, host.calls(), "value")
            .result()
            .is_ok()
    );
    peer.join().unwrap();
    assert_eq!(pool.usage().peak(ConsumerResource::CleanupItems), 3);
    drop((view, host));
    assert!(pool.usage().all_zero());
}

#[test]
fn actual_http_worker_and_call_pool_require_a_legal_mandatory_body() {
    use std::io::{BufRead, BufReader};
    let (listener, href) = bind_http_peer("/value");
    let td = |minimum| {
        serde_json::from_value(json!({
            "@context": "https://www.w3.org/2022/wot/td/v1.1",
            "title": "Mandatory string",
            "security": ["none"], "securityDefinitions": {"none":{"scheme":"nosec"}},
            "properties": {"value": {"type":"string", "minLength":minimum, "writeOnly":true,
                "forms":[{"href":href, "op":"writeproperty", "htv:methodName":"PUT"}]}}
        }))
        .unwrap()
    };
    let (target, worker) = http_pair(4);
    let registry = ConsumerRegistry::try_new(vec![target]).ok().unwrap();
    let preparation = ConsumerPreparationCapacity::default();
    let prepare = |n| {
        registry
            .prepare(&td(n), &preparation, Default::default())
            .unwrap()
    };
    let oversized = prepare(4095);
    let closest = prepare(4094);
    let ordinary = prepare(2048);
    let response: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "title": "Additional response with no legal body in the worker",
        "security": ["none"], "securityDefinitions": {"none":{"scheme":"nosec"}},
        "schemaDefinitions": {"wide":{"type":"string","minLength":4095}},
        "properties": {"value": {"type":"integer", "readOnly":true, "forms":[{
            "href":href, "op":"readproperty", "additionalResponses":[{
                "contentType":"application/json", "success":true, "schema":"wide", "htv:statusCodeValue":201
            }]
        }]}}
    })).unwrap();
    let response = registry
        .prepare(&response, &preparation, Default::default())
        .unwrap();

    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let worker = ConsumerExecutionRegistry::try_new(vec![worker], &bank)
        .ok()
        .unwrap();
    assert!(
        worker
            .install_definition(&oversized.definitions()[0], BindingId::new(4), bank.clone())
            .is_err()
    );
    assert!(worker.qualify_interface(&response, bank.clone()).is_err());
    assert_eq!(
        worker
            .install_definition(&closest.definitions()[0], BindingId::new(4), bank.clone())
            .unwrap()
            .minimum_request_body_bytes(),
        Some(4096)
    );

    let pool = ConsumerResourcePool::new(ConsumerPoolLimits {
        cleanup_bytes: 15_000,
        ..ConsumerPoolLimits::default()
    });
    let tight = HostConsumer::try_new_in_pool(
        ConsumerDeployment::new().with_pair(http_pair(4)),
        HostConsumerLimits {
            max_calls: 1,
            max_things: 1,
        },
        &pool,
    )
    .unwrap();
    assert!(matches!(
        tight.admit_prepared(ConsumerKeySpec::AllocateLocal, &ordinary),
        Err(ConsumerAdmissionError::WorkerQualification {
            core: CoreError::LimitExceeded {
                resource: ResourceKind::CleanupBytesMax,
                limit: 15_000,
                ..
            },
            ..
        })
    ));
    assert!(tight.is_empty());
    let short = tight
        .admit_prepared(ConsumerKeySpec::AllocateLocal, &prepare(1))
        .unwrap();
    assert!(short.is_current());
    drop(short);
    drop(tight);
    assert!(pool.usage().all_zero());

    let host = HostConsumer::try_new(
        ConsumerDeployment::new().with_pair(http_pair(4)),
        HostConsumerLimits {
            max_calls: 1,
            max_things: 1,
        },
    )
    .unwrap();
    assert!(host.consume(&td(4095)).is_err());
    let view = host
        .admit_prepared(ConsumerKeySpec::AllocateLocal, &closest)
        .unwrap();
    let body = format!("\"{}\"", "a".repeat(4094));
    let expected = body.clone();
    let peer = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut reader = BufReader::new(&mut stream);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert!(line.starts_with("PUT /value "));
        loop {
            line.clear();
            assert_ne!(reader.read_line(&mut line).unwrap(), 0);
            if line == "\r\n" {
                break;
            }
        }
        let mut received = vec![0; expected.len()];
        reader.read_exact(&mut received).unwrap();
        assert_eq!(received, expected.as_bytes());
        stream
            .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
            .unwrap();
    });
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let mut call = view
                .write_property(
                    host.calls(),
                    "value",
                    Payload::new(body.into_bytes(), "application/json"),
                    Deadline::NONE,
                    now(),
                )
                .unwrap();
            let start = Instant::now();
            loop {
                if let Poll::Ready(Ok(settlement)) =
                    call.poll(&mut Context::from_waker(Waker::noop()), now())
                {
                    assert!(settlement.result().is_ok());
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(5));
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        });
    peer.join().unwrap();
    drop(worker);
    assert!(
        snapshot_accounts(&bank)
            .into_iter()
            .all(|(_, used)| used == 0)
    );
}

#[test]
fn host_preparation_sizes_on_demand_admits_129_forms_and_uses_stage_scoped_scratch() {
    // 1. 1-Property HTTP TD fits inside `cleanup_items = 16` (no 128-slot phantom debit).
    let one_prop_td: Thing = serde_json::from_value(json!({
        "@context": "https://www.w3.org/2022/wot/td/v1.1",
        "id": "urn:dev:tight-cleanup",
        "title": "One Property",
        "security": ["none"],
        "securityDefinitions": { "none": { "scheme": "nosec" } },
        "properties": {
            "a": { "type": "integer", "readOnly": true, "forms": [{ "href": "http://127.0.0.1:38080/a" }] }
        }
    }))
    .unwrap();
    let tight_cleanup_pool = ConsumerResourcePool::new(ConsumerPoolLimits {
        cleanup_items: 16,
        ..ConsumerPoolLimits::default()
    });
    let tight_usage = tight_cleanup_pool.usage();
    let consumer = HostConsumer::try_new_in_pool(
        ConsumerDeployment::new().with_pair(http_pair(10)),
        HostConsumerLimits::default(),
        &tight_cleanup_pool,
    )
    .unwrap();
    let prepared = consumer.prepare(&one_prop_td).unwrap();
    assert!(
        tight_usage.cleanup_items_used() <= 4,
        "1-Property prepared interface should not debit 128 cleanup items; used={}",
        tight_usage.cleanup_items_used()
    );
    drop(prepared);
    let admitted = consumer.consume(&one_prop_td).unwrap();
    consumer.remove(admitted.key()).unwrap();
    drop((admitted, consumer));
    assert!(tight_usage.all_zero());

    // 2. Multi-property HTTP TDs with 129 Forms (5 Properties) and 156 Forms (6 Properties)
    //    admit cleanly without colliding with any 128-row inspection report ceiling.
    for (prop_count, total_forms) in [(5usize, 129usize), (6usize, 156usize)] {
        let mut props = serde_json::Map::new();
        let base = total_forms / prop_count;
        let extra = total_forms % prop_count;
        for p in 0..prop_count {
            let count = base + usize::from(p < extra);
            let forms: Vec<_> = (0..count)
                .map(|f| json!({ "href": format!("http://127.0.0.1:38080/p{p}/f{f}") }))
                .collect();
            props.insert(
                format!("p{p}"),
                json!({
                    "type": "integer",
                    "readOnly": true,
                    "forms": forms,
                }),
            );
        }
        let many_forms_td: Thing = serde_json::from_value(json!({
            "@context": "https://www.w3.org/2022/wot/td/v1.1",
            "id": format!("urn:dev:many-forms:{total_forms}"),
            "title": "Many Forms Sensor",
            "security": ["none"],
            "securityDefinitions": { "none": { "scheme": "nosec" } },
            "properties": props,
        }))
        .unwrap();
        let consumer = HostConsumer::try_new(
            ConsumerDeployment::new().with_pair(http_pair(10)),
            HostConsumerLimits::default(),
        )
        .unwrap();
        let usage = consumer.resource_usage();
        let prepared = consumer.prepare(&many_forms_td).unwrap();
        assert_eq!(prepared.definitions().len(), prop_count);
        drop(prepared);
        let view = consumer.consume(&many_forms_td).unwrap();
        for p in 0..prop_count {
            assert!(view.bind_property_read(&format!("p{p}")).is_ok());
        }
        consumer.remove(view.key()).unwrap();
        drop((view, consumer));
        assert!(usage.all_zero());
    }

    // 3. Equal 8 MiB per-op and global temporary scratch ceilings admit cleanly because
    //    TD-walk scratch is reserved per stage rather than holding the whole 8 MiB ceiling.
    const EIGHT_MIB: u64 = 8 * 1024 * 1024;
    let equal_temp_pool = ConsumerResourcePool::new(ConsumerPoolLimits {
        temporary_bytes: EIGHT_MIB,
        temporary_bytes_per_operation: EIGHT_MIB,
        ..ConsumerPoolLimits::default()
    });
    let temp_usage = equal_temp_pool.usage();
    let temp_consumer = HostConsumer::try_new_in_pool(
        ConsumerDeployment::new().with_pair(http_pair(10)),
        HostConsumerLimits::default(),
        &equal_temp_pool,
    )
    .unwrap();
    let view = temp_consumer.consume(&one_prop_td).unwrap();
    assert!(
        temp_usage.temporary_bytes_peak() < EIGHT_MIB / 2,
        "peak temporary bytes {} should be far below the 8 MiB ceiling",
        temp_usage.temporary_bytes_peak()
    );
    assert_eq!(temp_usage.temporary_bytes_used(), 0);
    temp_consumer.remove(view.key()).unwrap();
    drop((view, temp_consumer));
    assert!(temp_usage.all_zero());
}
