#![cfg(feature = "prepare")]

use clinkz_wot::{
    host::{
        ConsumeError, ConsumedThing, ConsumerBinding, ConsumerDrain, ConsumerLimits, ConsumerScope,
        ConsumerTarget, ConsumerWorkers, IndividualSource, InstallLocation, PrepareError,
        PropertyValue, ReadFailure, ReadProvider, ReadSelection, Servient,
    },
    planning::host_consumer::Refusal,
    td::{
        AbsoluteUri,
        individual::{BasicViolation, InvalidIndividual, Location},
    },
};
use clinkz_wot_binding_http::{HttpReadProgram, HttpReadWorker};
use clinkz_wot_core::{
    CoreError, CoreResult, InteractionStatus, Operation, ResponseSelection,
    host_consumer::{NativePropertyRead, ReadCall, ReadFuture, WorkerStamp},
};
use independent_open_consumer::async_read::{
    CONVENTION, Decoder, DecoderConfig, UdpReadWorker, compile_read, provider,
};
use serde_json::{Value, json};
use std::{
    future::{Future, poll_fn},
    net::{SocketAddr, UdpSocket as RawUdp},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
    },
    task::Poll,
    time::{Duration, Instant},
};
use tokio::{
    net::{TcpListener, TcpStream, UdpSocket},
    task::JoinHandle,
    time::{sleep, timeout},
};

const STD_CONTEXT: &str = "https://www.w3.org/2022/wot/td/v1.1";
const V1_CONTEXT: &str = "https://www.w3.org/2019/wot/td/v1";
const MEDIA: &str = "application/json";
const LONG_MEDIA: &str = "application/json; charset=utf-8";
const ID: &str = "urn:example:two-reads";
const ALIAS: &str = "pump";
const PAUSE: Duration = Duration::from_millis(25);

// Drive to the first wait, then let the test order external events before
// polling the same future again.
async fn poll_to_wait(mut future: std::pin::Pin<&mut impl Future>) {
    poll_fn(|cx| {
        assert!(future.as_mut().poll(cx).is_pending());
        Poll::Ready(())
    })
    .await;
}

fn run(test: impl Future<Output = ()>) {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            // The watchdog follows system time even when a test pauses Tokio.
            let mut timer = std::pin::pin!(async_io::Timer::after(Duration::from_secs(12)));
            let mut test = std::pin::pin!(test);
            poll_fn(|cx| {
                assert!(
                    timer.as_mut().poll(cx).is_pending(),
                    "Host integration stalled"
                );
                test.as_mut().poll(cx)
            })
            .await
        });
}

struct Peers {
    http: TcpListener,
    udp: UdpSocket,
}

impl Peers {
    async fn new() -> Self {
        Self {
            http: TcpListener::bind("127.0.0.1:0").await.unwrap(),
            udp: UdpSocket::bind("127.0.0.1:0").await.unwrap(),
        }
    }

    fn http_url(&self) -> String {
        format!("http://{}/read", self.http.local_addr().unwrap())
    }

    fn udp_url(&self) -> String {
        format!("linkedudp://{}/read", self.udp.local_addr().unwrap())
    }

    async fn quiet(&self) {
        assert!(
            timeout(PAUSE, self.http.accept()).await.is_err(),
            "candidate TCP connection"
        );
        assert!(
            timeout(PAUSE, udp_request(&self.udp)).await.is_err(),
            "candidate UDP request"
        );
    }
}

fn description(a: &str, b: &str) -> Value {
    json!({
        "@context": STD_CONTEXT, "title": "Pump", "id": ID,
        "securityDefinitions": {"anon": {"scheme": "nosec"}},
        "security": "anon",
        "properties": {
            "a": {"type": "integer", "readOnly": true, "forms": [{"href": a}]},
            "b": {"type": "integer", "readOnly": true, "forms": [{"href": b}]}
        }
    })
}

fn target() -> ConsumerTarget {
    ConsumerTarget::new(
        vec![
            clinkz_wot_binding_http::read_provider("http"),
            provider("udp"),
        ],
        ReadSelection::Unpinned,
    )
    .unwrap()
}

fn udp_worker(decoder: DecoderConfig) -> Arc<UdpReadWorker> {
    Arc::new(UdpReadWorker::new("127.0.0.1:0".parse().unwrap(), decoder).unwrap())
}

fn workers(http: Arc<HttpReadWorker>, udp: Arc<UdpReadWorker>) -> ConsumerWorkers {
    let mut workers = ConsumerWorkers::default();
    workers.add("http", http).unwrap();
    workers.add("udp", udp).unwrap();
    workers
}

fn site(limits: ConsumerLimits) -> Servient {
    Servient::with_limits(limits)
        .with_binding(clinkz_wot_binding_http::client().unwrap())
        .unwrap()
        .with_binding(
            UdpReadWorker::new("127.0.0.1:0".parse().unwrap(), DecoderConfig::default())
                .unwrap()
                .into_binding(),
        )
        .unwrap()
}

fn ordinary_workers() -> ConsumerWorkers {
    workers(
        Arc::new(HttpReadWorker::new().unwrap()),
        udp_worker(DecoderConfig::default()),
    )
}

fn workers_with_http_limit(size: usize) -> ConsumerWorkers {
    workers(
        Arc::new(HttpReadWorker::with_body_limit(size).unwrap()),
        udp_worker(DecoderConfig::default()),
    )
}

type ReadResult = Result<PropertyValue, ReadFailure>;

async fn tcp_read(socket: &TcpStream, bytes: &mut [u8]) -> usize {
    loop {
        socket.readable().await.unwrap();
        match socket.try_read(bytes) {
            Ok(n) => return n,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
            Err(e) => panic!("peer read failed: {e}"),
        }
    }
}

async fn http_request(listener: &TcpListener, expected: &str) -> TcpStream {
    let (socket, _) = listener.accept().await.unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let mut chunk = [0; 1024];
        let n = tcp_read(&socket, &mut chunk).await;
        assert!(n != 0);
        head.extend_from_slice(&chunk[..n]);
        assert!(head.len() <= 2048);
    }
    assert!(
        head.starts_with(expected.as_bytes()),
        "{:?}",
        String::from_utf8_lossy(&head)
    );
    socket
}

async fn http_reply(socket: &TcpStream, status: u16, media: &str, body: &str) {
    let bytes = format!(
        "HTTP/1.1 {status} Test\r\nContent-Type: {media}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    write_http(socket, bytes.as_bytes()).await.unwrap();
}

async fn write_http(socket: &TcpStream, mut remaining: &[u8]) -> std::io::Result<()> {
    while !remaining.is_empty() {
        socket.writable().await?;
        match socket.try_write(remaining) {
            Ok(n) => remaining = &remaining[n..],
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

struct Datagram {
    addr: SocketAddr,
    nonce: [u8; 8],
}

impl Datagram {
    async fn reply(&self, peer: &UdpSocket, value: &[u8]) {
        let mut reply = self.nonce.to_vec();
        reply.extend_from_slice(value);
        peer.send_to(&reply, self.addr).await.unwrap();
    }
}

async fn udp_request(peer: &UdpSocket) -> Datagram {
    let mut bytes = [0; 256];
    let (n, addr) = peer.recv_from(&mut bytes).await.unwrap();
    assert_eq!(&bytes[8..n], b"READ /read\n");
    Datagram {
        addr,
        nonce: bytes[..8].try_into().unwrap(),
    }
}

fn spawn_read(thing: &ConsumedThing, property: &'static str) -> JoinHandle<ReadResult> {
    let thing = thing.clone();
    tokio::spawn(async move { thing.read_property(property).await })
}

fn tracked_read(
    thing: &ConsumedThing,
    property: &'static str,
) -> (JoinHandle<ReadResult>, Arc<AtomicUsize>) {
    let polls = Arc::new(AtomicUsize::new(0));
    let count = polls.clone();
    let thing = thing.clone();
    let task = tokio::spawn(async move {
        let mut read = std::pin::pin!(thing.read_property(property));
        poll_fn(|cx| {
            count.fetch_add(1, Relaxed);
            read.as_mut().poll(cx)
        })
        .await
    });
    (task, polls)
}

async fn parked(task: &JoinHandle<ReadResult>, polls: &AtomicUsize) {
    // Only the test task has this timer. The Read has no deadline and is
    // polled exclusively by Tokio in response to its own registered waker.
    sleep(PAUSE).await;
    let before = polls.load(Relaxed);
    sleep(PAUSE).await;
    assert!(before != 0);
    assert_eq!(polls.load(Relaxed), before);
    assert!(!task.is_finished());
}

async fn both(
    thing: &ConsumedThing,
    peers: &Peers,
    http: &'static str,
    udp: &'static str,
    values: [&str; 2],
) {
    let task = spawn_read(thing, http);
    let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
    http_reply(&socket, 200, MEDIA, values[0]).await;
    let result = task.await.unwrap().unwrap();
    assert_eq!(result.body(), values[0].as_bytes());
    assert_eq!(tcp_read(&socket, &mut [0]).await, 0);
    let task = spawn_read(thing, udp);
    udp_request(&peers.udp)
        .await
        .reply(&peers.udp, values[1].as_bytes())
        .await;
    assert_eq!(task.await.unwrap().unwrap().body(), values[1].as_bytes());
}

#[test]
fn public_lookup_and_both_bindings_wake_parked_callers() {
    run(async {
        let peers = Peers::new().await;
        let host = site(ConsumerLimits::default());
        let mut td = description(&peers.http_url(), &peers.udp_url());
        td.as_object_mut().unwrap().remove("id");
        let source = serde_json::to_vec(&td).unwrap();
        let first = host
            .consume_as(ALIAS, IndividualSource::json(&source))
            .await
            .unwrap();
        let id = first.id().clone();
        drop(first);
        assert_eq!(host.consumed().list().unwrap()[0].as_ref(), ALIAS);
        let alice = host.consumed().client();
        let bob = host.consumed().client();
        let thing = alice.get(ALIAS).unwrap();
        assert_eq!(&id, thing.id());
        assert_eq!(
            thing
                .properties()
                .unwrap()
                .iter()
                .map(AsRef::as_ref)
                .collect::<Vec<&str>>(),
            ["a", "b"]
        );
        let (read, polls) = tracked_read(&thing, "a");
        let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
        parked(&read, &polls).await;
        http_reply(&socket, 200, MEDIA, "41").await;
        let result = read.await.unwrap().unwrap();
        assert_eq!(result.body(), b"41");
        assert_eq!(result.id(), &id);
        let thing = bob.get(ALIAS).unwrap();
        let (read, polls) = tracked_read(&thing, "b");
        let packet = udp_request(&peers.udp).await;
        parked(&read, &polls).await;
        packet.reply(&peers.udp, b"73").await;
        assert_eq!(read.await.unwrap().unwrap().body(), b"73");

        alice.revoke().unwrap();
        assert!(matches!(alice.get(ALIAS), Err(CoreError::Security { .. })));
        assert!(matches!(alice.list(), Err(CoreError::Security { .. })));
        assert!(matches!(
            host.consume_as(ALIAS, IndividualSource::json(&source))
                .await,
            Err(ConsumeError::Install(_))
        ));
        let removed = host.consumed().remove(ALIAS).unwrap();
        assert!(
            !removed.is_drained(),
            "the caller still owns the original HTTP value"
        );
        drop(result);
        assert!(removed.is_drained());
        assert!(matches!(bob.get(ALIAS), Err(CoreError::NotFound(_))));
        assert!(matches!(
            thing.read_property("b").await.unwrap_err().cause(),
            CoreError::StaleHandle(_)
        ));
    });
}

#[test]
fn effective_contexts_origin_response_scope_and_empty_name_agree_on_the_wire() {
    run(async {
        let peers = Peers::new().await;
        let origin = AbsoluteUri::parse(&format!(
            "http://{}/folder/document.json",
            peers.http.local_addr().unwrap()
        ))
        .unwrap();
        let mut td = description("../read", &peers.udp_url());
        let b = td["properties"]
            .as_object_mut()
            .unwrap()
            .remove("b")
            .unwrap();
        td["properties"][""] = b;
        td["schemaDefinitions"] = json!({"ok": {"type": "integer", "minimum": 3}});
        td["uriVariables"] = json!({"unused": {"type": "string"}});
        td["properties"][""]["uriVariables"] = json!({"unused": {"type": "integer"}});
        td["properties"]["a"]["forms"][0] = json!({
            "href": "../read",
            "@context": {"verb": "http://www.w3.org/2011/http#methodName"},
            "verb": "POST",
            "response": {"contentType": LONG_MEDIA},
            "additionalResponses": [{
                "@context": {"code": "http://www.w3.org/2011/http#statusCodeValue"},
                "code": 201, "success": true, "schema": "ok"
            }]
        });
        td["humanAnnotation"] = json!({"keep": [true, "text", null]});
        let worker = udp_worker(DecoderConfig {
            layout: Decoder::DisjointScratch,
            ..DecoderConfig::default()
        });
        let udp = ConsumerBinding::read(
            "udp",
            "linkedudp",
            CONVENTION,
            |form| {
                let (name, var) = form.document.effective_uri_variables().next().unwrap();
                assert_eq!(name, "unused");
                assert_eq!(var.facts().declared_type, Some("integer"));
                compile_read(form)
            },
            worker,
        );
        let host = Servient::new()
            .with_binding(clinkz_wot_binding_http::client().unwrap())
            .unwrap()
            .with_binding(udp)
            .unwrap();
        for context in [json!(STD_CONTEXT), json!([V1_CONTEXT, STD_CONTEXT])] {
            td["@context"] = context;
            let bytes = serde_json::to_vec(&td).unwrap();
            let source = IndividualSource {
                json: &bytes,
                document_uri: Some(&origin),
            };
            let parsed = source.read().unwrap();
            assert_eq!(
                serde_json::to_value(parsed.thing()).unwrap()["humanAnnotation"],
                td["humanAnnotation"]
            );
            let thing = host.consume(source).await.unwrap();
            let task = spawn_read(&thing, "a");
            let peer = http_request(&peers.http, "POST /read HTTP/1.1\r\n").await;
            http_reply(&peer, 201, MEDIA, "3").await;
            let returned = task.await.unwrap().unwrap();
            assert_eq!(
                returned.evidence().response,
                Some(ResponseSelection::Additional(0))
            );
            assert_eq!(returned.body(), b"3");
            assert_eq!(returned.media(), MEDIA);
            let task = spawn_read(&thing, "a");
            let peer = http_request(&peers.http, "POST /read HTTP/1.1\r\n").await;
            http_reply(&peer, 201, MEDIA, "2").await;
            let failure = task.await.unwrap().unwrap_err();
            assert!(matches!(failure.cause(), CoreError::Validation(_)));
            assert_eq!(
                failure.evidence().unwrap().response,
                Some(ResponseSelection::Additional(0))
            );
            assert_eq!(failure.status(), Some(InteractionStatus::Ok));
            assert!(failure.value().is_none());
            let task = spawn_read(&thing, "");
            udp_request(&peers.udp).await.reply(&peers.udp, b"9").await;
            assert_eq!(task.await.unwrap().unwrap().body(), b"9");
            host.consumed().remove_if_current(&thing).unwrap();
        }
    });
}

#[test]
fn independent_binding_checks_its_own_schema_after_source_and_compiler_drop() {
    run(async {
        let peers = Peers::new().await;
        let compilations = Arc::new(AtomicUsize::new(0));
        let definition = {
            let mut td = description(&peers.http_url(), &peers.udp_url());
            td["properties"]["b"]["enum"] = json!([7, 11]);
            td["properties"]["b"]["forms"]
                .as_array_mut()
                .unwrap()
                .insert(0, json!({"href": peers.http_url()}));
            let bytes = serde_json::to_vec(&td).unwrap();
            let source = IndividualSource::json(&bytes);
            let http_only = ConsumerTarget::new(
                vec![clinkz_wot_binding_http::read_provider("http")],
                ReadSelection::Unpinned,
            )
            .unwrap();
            assert!(matches!(
                http_only.prepare(source),
                Err(PrepareError::Uncovered { location: Location::Property(name), reason: Refusal::Unsupported, .. })
                    if name.as_ref() == "b"
            ));
            let count = compilations.clone();
            let downstream = ReadProvider::new("udp", "linkedudp", CONVENTION, move |form| {
                count.fetch_add(1, Relaxed);
                assert_eq!(form.form_index, 1);
                assert_eq!(
                    form.responses()[0].schema.facts().enumeration.unwrap(),
                    &[json!(7), json!(11)]
                );
                compile_read(form)
            });
            ConsumerTarget::new(
                vec![clinkz_wot_binding_http::read_provider("http"), downstream],
                ReadSelection::Unpinned,
            )
            .unwrap()
            .prepare(source)
            .unwrap()
        };
        assert_eq!(compilations.load(Relaxed), 1);
        peers.quiet().await;
        let scope = ConsumerScope::default();
        let thing = scope
            .install(None, definition, &ordinary_workers())
            .unwrap();
        both(&thing, &peers, "a", "b", ["41", "7"]).await;
        let read = spawn_read(&thing, "b");
        udp_request(&peers.udp)
            .await
            .reply(&peers.udp, b"11.0")
            .await;
        assert_eq!(read.await.unwrap().unwrap().body(), b"11.0");
        let read = spawn_read(&thing, "b");
        udp_request(&peers.udp).await.reply(&peers.udp, b"9").await;
        let failure = read.await.unwrap().unwrap_err();
        assert!(matches!(failure.cause(), CoreError::Validation(_)));
        assert_eq!(
            failure.evidence().unwrap().response,
            Some(ResponseSelection::Primary)
        );
        assert!(failure.value().is_none());
        assert_eq!(compilations.load(Relaxed), 1);
    });
}

#[test]
fn udp_refuses_an_empty_integer_interval_before_publication() {
    run(async {
        let peers = Peers::new().await;
        let host = site(ConsumerLimits::default());
        let mut td = description(&peers.http_url(), &peers.udp_url());
        td["properties"]["b"]["exclusiveMinimum"] = json!(7);
        td["properties"]["b"]["exclusiveMaximum"] = json!(8);
        let bytes = serde_json::to_vec(&td).unwrap();
        assert!(matches!(
            host.consume(IndividualSource::json(&bytes)).await,
            Err(ConsumeError::Prepare(PrepareError::Uncovered {
                location: Location::Property(name), reason: Refusal::Unsupported, ..
            })) if name.as_ref() == "b"
        ));
        assert!(matches!(
            host.consumed().get(ID),
            Err(CoreError::NotFound(_))
        ));
        peers.quiet().await;

        td["properties"]["b"]["exclusiveMaximum"] = json!(9);
        let bytes = serde_json::to_vec(&td).unwrap();
        let thing = host.consume(IndividualSource::json(&bytes)).await.unwrap();
        both(&thing, &peers, "a", "b", ["41", "8"]).await;
    });
}

#[test]
fn invalid_or_unrealizable_affordances_refuse_the_complete_thing() {
    run(async {
        let peers = Peers::new().await;
        let host = site(ConsumerLimits::default());
        let clean = description(&peers.udp_url(), &peers.http_url());
        let mut td = clean.clone();
        td["properties"]["b"]["forms"] = json!([]);
        let bytes = serde_json::to_vec(&td).unwrap();
        let source = IndividualSource::json(&bytes);
        let Err(ConsumeError::Prepare(PrepareError::Invalid(error))) = host.consume(source).await
        else {
            panic!("expected shared individual validity refusal");
        };
        assert_eq!(error.location, Location::Property("b".into()));
        assert_eq!(error.reason, InvalidIndividual::MissingForms);
        assert!(
            matches!(host.inspect(source, 0).admission, Err(PrepareError::Invalid(e)) if e == error)
        );

        let unsupported = |td: &Value, location, operation| {
            let bytes = serde_json::to_vec(td).unwrap();
            assert!(matches!(target().prepare(IndividualSource::json(&bytes)),
                Err(PrepareError::Uncovered { location: got, operation: Some(op), reason: Refusal::Unsupported, .. })
                if got == location && op == operation));
        };
        let mut td = clean.clone();
        td["events"] = json!({"alarm":{"forms":[{"href":peers.udp_url()}]}});
        unsupported(
            &td,
            Location::Event("alarm".into()),
            Operation::SubscribeEvent,
        );
        let mut td = clean.clone();
        td["properties"]["a"]["readOnly"] = json!(false);
        td["properties"]["a"]["forms"][0]["op"] = json!("readproperty");
        assert!(
            target()
                .prepare(IndividualSource::json(&serde_json::to_vec(&td).unwrap()))
                .is_ok()
        );
        td["properties"]["a"]["forms"][0]["op"] = json!(["readproperty", "writeproperty"]);
        unsupported(
            &td,
            Location::Property("a".into()),
            Operation::WriteProperty,
        );
        td["forms"] = json!([{"href": peers.http_url(), "op":"readmultipleproperties"}]);
        unsupported(&td, Location::Thing, Operation::ReadMultipleProperties);

        let mut td = clean.clone();
        td["actions"] = json!({"calibrate": {"synchronous": false, "forms": [{
            "href": peers.udp_url(), "op": ["invokeaction", "queryaction", "cancelaction"]
        }]}});
        let mixed = serde_json::to_vec(&td).unwrap();
        assert!(matches!(
            host.consume_as("mixed", IndividualSource::json(&mixed)).await,
            Err(ConsumeError::Prepare(PrepareError::Uncovered {
                location: Location::Action(name),
                operation: None,
                form: None,
                reason: Refusal::Unsupported,
            })) if name.as_ref() == "calibrate"
        ));
        assert!(host.consumed().get("mixed").is_err());

        let mut td = clean.clone();
        td["securityDefinitions"]["password"] = json!({"scheme":"basic", "in": "header"});
        td["properties"]["b"]["forms"][0]["security"] = json!(["anon", "password"]);
        unsupported(&td, Location::Property("b".into()), Operation::ReadProperty);

        let mut td = clean.clone();
        td["@context"] = json!([STD_CONTEXT, {"h": "http://www.w3.org/2011/http#"}]);
        td["properties"]["b"]["forms"][0]["additionalResponses"] = json!([{
            "h:statusCodeValue": 201, "contentType": "image/jpeg", "success": true
        }]);
        unsupported(&td, Location::Property("b".into()), Operation::ReadProperty);
        let mut td = clean;
        td["properties"]["b"]["forms"][0]["href"] = json!(format!("{}{{?key}}", peers.http_url()));
        td["uriVariables"] = json!({"key": {"type": "integer"}});
        unsupported(&td, Location::Property("b".into()), Operation::ReadProperty);
        assert!(host.consumed().list().unwrap().is_empty());
        peers.quiet().await;
    });
}

#[test]
fn an_inspected_refusal_is_complete_when_every_form_is_accounted_for() {
    let mut td = description("coap://127.0.0.1/read", "linkedudp://127.0.0.1:1/read");
    let target = target();
    let bytes = serde_json::to_vec(&td).unwrap();
    let inspection = target.inspect(IndividualSource::json(&bytes), 8);
    assert!(inspection.admission.is_err());
    assert!(inspection.incomplete);
    assert_eq!(inspection.rows.len(), 1);

    td["properties"].as_object_mut().unwrap().remove("b");
    let bytes = serde_json::to_vec(&td).unwrap();
    let source = IndividualSource::json(&bytes);
    let inspection = target.inspect(source, 8);
    assert!(inspection.admission.is_err());
    assert!(!inspection.incomplete);
    assert_eq!(inspection.rows.len(), 1);
    assert_eq!(inspection.rows[0].outcome, Err(Refusal::Unsupported));
    assert!(target.inspect(source, 0).incomplete);

    td["properties"]["a"]["forms"][0]["href"] = json!("http://127.0.0.1:1/read");
    let bytes = serde_json::to_vec(&td).unwrap();
    let inspection = target
        .with_compile_limit(0)
        .inspect(IndividualSource::json(&bytes), 8);
    assert_eq!(inspection.rows[0].outcome, Err(Refusal::DecisionLimit));
    assert!(inspection.incomplete);
}

#[test]
fn reports_are_optional_and_unused_forms_do_not_change_the_decision() {
    run(async {
        let peers = Peers::new().await;
        let attempts = Arc::new(AtomicUsize::new(0));
        let count = attempts.clone();
        let udp = ConsumerBinding::read(
            "udp",
            "linkedudp",
            CONVENTION,
            move |scope| {
                count.fetch_add(1, Relaxed);
                assert_eq!(scope.forms.forms().len(), 21);
                compile_read(scope)
            },
            udp_worker(DecoderConfig::default()),
        );
        let host = Servient::new()
            .with_binding(clinkz_wot_binding_http::client().unwrap())
            .unwrap()
            .with_binding(udp)
            .unwrap();
        let mut td = description(&peers.http_url(), &peers.udp_url());
        for _ in 0..20 {
            td["properties"]["b"]["forms"]
                .as_array_mut()
                .unwrap()
                .push(json!({
                    "href": peers.udp_url(), "contentType": "application/octet-stream"
                }));
        }
        td["base"] = json!(format!("http://127.0.0.1/{}/", "x".repeat(3000)));
        let bytes = serde_json::to_vec(&td).unwrap();
        let source = IndividualSource::json(&bytes);
        let report = host.inspect(source, 0);
        assert!(report.rows.is_empty() && report.incomplete && report.admission.is_ok());
        let report = host.inspect(source, 3);
        assert_eq!(report.rows.len(), 3);
        assert!(report.incomplete && report.admission.is_ok());
        assert_eq!(report.rows[2].outcome, Err(Refusal::Unsupported));
        attempts.store(0, Relaxed);
        let thing = host.consume(source).await.unwrap();
        assert_eq!(attempts.load(Relaxed), 1);
        both(&thing, &peers, "a", "b", ["1", "2"]).await;

        td["properties"]["a"]["forms"][0]["href"] = json!("read");
        let bytes = serde_json::to_vec(&td).unwrap();
        assert!(matches!(target().prepare(IndividualSource::json(&bytes)),
            Err(PrepareError::Uncovered { location: Location::Property(name), reason: Refusal::DecisionLimit, form: Some(0), .. }) if name.as_ref() == "a"));
    });
}

#[test]
fn provider_preference_is_order_independent_and_never_guesses_peer_meaning() {
    run(async {
        let peers = Peers::new().await;
        let http = Arc::new(HttpReadWorker::new().unwrap());
        let a = udp_worker(DecoderConfig::default());
        let b = udp_worker(DecoderConfig::default());
        let mut registry = workers(http, b.clone());
        registry.add("preferred", a.clone()).unwrap();
        // Provider A supports only property a. Provider B is eligible for both.
        // Both properties use the same UDP convention, so policy can prefer A.
        let choose = |selection, reverse, convention| {
            let mut compilers = vec![
                provider("udp"),
                ReadProvider::new("preferred", "linkedudp", convention, |form| {
                    if form.forms.name() == "a" {
                        compile_read(form)
                    } else {
                        Err(CoreError::UnsupportedOperation(
                            clinkz_wot_core::host_consumer::context(
                                clinkz_wot_core::ErrorPhase::Prepare,
                                "test provider only supports a",
                            ),
                        ))
                    }
                }),
            ];
            if reverse {
                compilers.reverse();
            }
            ConsumerTarget::new(compilers, selection).unwrap()
        };
        let td = description(&peers.udp_url(), &peers.udp_url());
        let bytes = serde_json::to_vec(&td).unwrap();
        let source = IndividualSource::json(&bytes);
        let host = site(ConsumerLimits::default());
        for reverse in [false, true] {
            let target = choose(ReadSelection::Prefer("preferred"), reverse, CONVENTION);
            let td = target.prepare(source).unwrap();
            let thing = host.consumed().install(None, td, &registry).unwrap();
            let read_a = spawn_read(&thing, "a");
            udp_request(&peers.udp).await.reply(&peers.udp, b"5").await;
            let held_a = read_a.await.unwrap().unwrap();
            assert_eq!(held_a.body(), b"5");
            // Holding A's receive cell cannot occupy B's independent cell.
            let read_b = spawn_read(&thing, "b");
            udp_request(&peers.udp).await.reply(&peers.udp, b"6").await;
            assert_eq!(read_b.await.unwrap().unwrap().body(), b"6");
            drop(held_a);
            host.consumed().remove_if_current(&thing).unwrap();
        }
        let pinned = Servient::new()
            .with_binding(clinkz_wot_binding_http::client().unwrap())
            .unwrap()
            .with_binding(
                UdpReadWorker::new("127.0.0.1:0".parse().unwrap(), DecoderConfig::default())
                    .unwrap()
                    .into_binding(),
            )
            .unwrap()
            .with_selection(ReadSelection::Pin("http"));
        assert!(
            matches!(pinned.consume(source).await, Err(ConsumeError::Prepare(PrepareError::Uncovered {
            location: Location::Property(name), reason: Refusal::Unsupported, .. })) if name.as_ref() == "a")
        );
        let tied = choose(ReadSelection::Unpinned, false, CONVENTION);
        let report = tied.inspect(source, 1);
        assert_eq!(report.rows[0].outcome, Err(Refusal::Ambiguous));
        assert!(matches!(report.admission, Err(PrepareError::Uncovered {
            location: Location::Property(name), reason: Refusal::Ambiguous, .. }) if name.as_ref() == "a"));
        assert!(
            matches!(choose(ReadSelection::Pin("preferred"), false, CONVENTION).prepare(source),
            Err(PrepareError::Uncovered { location: Location::Property(name), reason: Refusal::Unsupported, .. }) if name.as_ref() == "b")
        );
        assert!(matches!(
            choose(
                ReadSelection::Prefer("preferred"),
                false,
                "different-peer-convention"
            )
            .prepare(source),
            Err(PrepareError::Uncovered {
                reason: Refusal::Ambiguous,
                ..
            })
        ));
        assert!(
            matches!(choose(ReadSelection::Prefer("preferred"), false, CONVENTION).with_compile_limit(1).prepare(source),
            Err(PrepareError::Uncovered { location: Location::Property(name), reason: Refusal::DecisionLimit, .. }) if name.as_ref() == "b")
        );

        // A tie confined to a later Form leaves the first realization decisive.
        let mut fallback = description(&peers.http_url(), &peers.udp_url());
        fallback["properties"]["a"]["forms"]
            .as_array_mut()
            .unwrap()
            .push(json!({"href": peers.udp_url()}));
        let bytes = serde_json::to_vec(&fallback).unwrap();
        let source = IndividualSource::json(&bytes);
        let mut providers = tied_providers();
        providers.push(clinkz_wot_binding_http::read_provider("http"));
        let target = ConsumerTarget::new(providers, ReadSelection::Unpinned).unwrap();
        let report = target.inspect(source, 8);
        assert!(report.admission.is_ok());
        assert_eq!(report.rows[1].outcome, Err(Refusal::Ambiguous));
        let thing = host
            .consumed()
            .install(None, target.prepare(source).unwrap(), &registry)
            .unwrap();
        both(&thing, &peers, "a", "b", ["3", "4"]).await;
        peers.quiet().await;
    });
}

fn tied_providers() -> Vec<ReadProvider> {
    vec![
        provider("udp"),
        ReadProvider::new("other", "linkedudp", CONVENTION, |form| {
            if form.forms.name() == "a" {
                compile_read(form)
            } else {
                Err(CoreError::UnsupportedOperation(
                    clinkz_wot_core::host_consumer::context(
                        clinkz_wot_core::ErrorPhase::Prepare,
                        "test provider only supports a",
                    ),
                ))
            }
        }),
    ]
}

#[test]
fn late_worker_refusal_returns_definition_and_temporary_pressure_is_at_use() {
    run(async {
        let peers = Peers::new().await;
        let http = Arc::new(HttpReadWorker::new().unwrap());
        let mut td = description(&peers.http_url(), &peers.udp_url());
        td["properties"]["b"]["forms"][0]["response"] = json!({"contentType": LONG_MEDIA});
        let bytes = serde_json::to_vec(&td).unwrap();
        let source = IndividualSource::json(&bytes);
        let independent = std::thread::scope(|thread| {
            thread
                .spawn(|| {
                    assert!(tokio::runtime::Handle::try_current().is_err());
                    target().prepare(source).unwrap()
                })
                .join()
                .unwrap()
        });
        assert_eq!(independent.properties().len(), 2);
        let host = Servient::with_limits(ConsumerLimits {
            things: 1,
            candidates: 1,
            reads: 3,
            ..ConsumerLimits::default()
        })
        .with_binding(ConsumerBinding::read(
            "http",
            "http",
            "wot-http-property",
            clinkz_wot_binding_http::compile_read,
            http.clone(),
        ))
        .unwrap()
        .with_binding(ConsumerBinding::read(
            "udp",
            "linkedudp",
            CONVENTION,
            compile_read,
            udp_worker(DecoderConfig {
                media_bytes: 17,
                ..DecoderConfig::default()
            }),
        ))
        .unwrap();
        let count = Arc::strong_count(&http);
        let Err(ConsumeError::Install(refused)) = host.consume(source).await else {
            panic!("worker with a short label cell was admitted");
        };
        assert_eq!(
            refused.location,
            Some(InstallLocation::Property("b".into()))
        );
        assert!(matches!(refused.error, CoreError::UnsupportedOperation(_)));
        assert_eq!(refused.definition.id(), Some(ID));
        assert_eq!(refused.definition.properties().len(), 2);
        assert!(matches!(
            host.consumed().get(ID),
            Err(CoreError::NotFound(_))
        ));
        assert!(host.consumed().list().unwrap().is_empty());
        assert_eq!(Arc::strong_count(&http), count);
        peers.quiet().await;

        let bad_layout = workers(
            http.clone(),
            udp_worker(DecoderConfig {
                layout: Decoder::SameExclusiveCell,
                ..DecoderConfig::default()
            }),
        );
        let refused = host
            .consumed()
            .install(None, refused.definition, &bad_layout)
            .unwrap_err();
        assert_eq!(
            refused.location,
            Some(InstallLocation::Property("b".into()))
        );
        // A manual socket supplies no Host wake-driven worker implementation.
        let mut manual = ConsumerWorkers::default();
        manual.add("http", http.clone()).unwrap();
        manual
            .add("udp", Arc::new(RawUdp::bind("127.0.0.1:0").unwrap()))
            .unwrap();
        let refused = host
            .consumed()
            .install(None, refused.definition, &manual)
            .unwrap_err();
        assert_eq!(
            refused.location,
            Some(InstallLocation::Property("b".into()))
        );
        assert!(host.consumed().list().unwrap().is_empty());
        peers.quiet().await;

        let definition = refused.definition;
        drop(bytes); // the source-free worker only needs the definition
        let installed = workers(http, udp_worker(DecoderConfig::default()));
        let thing = host
            .consumed()
            .install(None, definition.clone(), &installed)
            .unwrap();
        both(&thing, &peers, "a", "b", ["1", "2"]).await;

        let read = spawn_read(&thing, "b");
        udp_request(&peers.udp).await.reply(&peers.udp, b"11").await;
        let held = read.await.unwrap().unwrap();
        assert_eq!(held.media(), LONG_MEDIA);

        let other = ConsumerScope::new();
        let second = other.install(None, definition.clone(), &installed).unwrap();
        let pressure = second.read_property("b").await.unwrap_err();
        assert!(matches!(pressure.cause(), CoreError::Backpressure(_)));
        assert!(!pressure.evidence().unwrap().may_have_effect);
        peers.quiet().await;
        drop(held);
        both(&second, &peers, "a", "b", ["3", "4"]).await;

        let separate = workers(
            Arc::new(HttpReadWorker::new().unwrap()),
            udp_worker(DecoderConfig {
                layout: Decoder::DisjointScratch,
                ..DecoderConfig::default()
            }),
        );
        let third = ConsumerScope::new();
        let third = third.install(None, definition, &separate).unwrap();
        both(&third, &peers, "a", "b", ["5", "6"]).await;
    });
}

struct LastHttp(HttpReadProgram);
struct LastWorker {
    http: HttpReadWorker,
    earlier: Arc<UdpReadWorker>,
    change: AtomicBool,
    incumbent: Mutex<Option<clinkz_wot::host::ConsumerClient>>,
}

impl NativePropertyRead for LastHttp {
    type Worker = LastWorker;
    fn qualify(&self, worker: &LastWorker) -> CoreResult<Option<WorkerStamp>> {
        let ready = self.0.qualify(&worker.http)?;
        // Linked qualification can reenter management. Invalidate the actual
        // first decoder after both native entries have individually qualified.
        if let Some(client) = worker.incumbent.lock().unwrap().take() {
            client.get(ID)?;
        }
        if worker.change.load(Relaxed) {
            worker.earlier.set_decoder(DecoderConfig {
                layout: Decoder::SameExclusiveCell,
                ..DecoderConfig::default()
            })?;
        }
        Ok(ready)
    }

    fn read<'a>(
        &'a self,
        worker: &'a LastWorker,
        call: &'a ReadCall<'_>,
    ) -> CoreResult<ReadFuture<'a>> {
        self.0.read(&worker.http, call)
    }
}

#[test]
fn replacement_rechecks_all_dependencies_and_settles_pending_original_work() {
    run(async {
        let old = Peers::new().await;
        let next = Peers::new().await;
        let host = site(ConsumerLimits {
            things: 1,
            candidates: 1,
            reads: 3,
            ..ConsumerLimits::default()
        });
        let initial = serde_json::to_vec(&description(&old.udp_url(), &old.http_url())).unwrap();
        let first = host
            .consume(IndividualSource::json(&initial))
            .await
            .unwrap();
        let initial_id = first.id().clone();

        let udp = udp_worker(DecoderConfig::default());
        let last = Arc::new(LastWorker {
            http: HttpReadWorker::new().unwrap(),
            earlier: udp.clone(),
            change: AtomicBool::new(true),
            incumbent: Mutex::new(Some(host.consumed().client())),
        });
        let mut workers = ConsumerWorkers::default();
        workers.add("udp", udp.clone()).unwrap();
        workers.add("late-http", last.clone()).unwrap();
        let candidate_target = ConsumerTarget::new(
            vec![
                provider("udp"),
                ReadProvider::new("late-http", "http", "wot-http-property", |f| {
                    clinkz_wot_binding_http::compile_read(f).map(LastHttp)
                }),
            ],
            ReadSelection::Unpinned,
        )
        .unwrap();
        let candidate =
            serde_json::to_vec(&description(&next.udp_url(), &next.http_url())).unwrap();
        let baseline = Arc::strong_count(&last);
        let definition = candidate_target
            .prepare(IndividualSource::json(&candidate))
            .unwrap();
        let Err(refused) = host
            .consumed()
            .replace_if_current(&first, definition, &workers)
        else {
            panic!("candidate with changed decoder was committed");
        };
        assert_eq!(
            refused.location,
            Some(InstallLocation::Property("a".into()))
        );
        assert_eq!(Arc::strong_count(&last), baseline);
        assert_eq!(refused.definition.properties().len(), 2);
        assert_eq!(host.consumed().list().unwrap().len(), 1);
        next.quiet().await;
        let incumbent = host.consumed().get(ID).unwrap();
        assert_eq!(incumbent.id(), &initial_id);
        both(&incumbent, &old, "b", "a", ["31", "32"]).await;

        let original = spawn_read(&first, "b");
        let ongoing = http_request(&old.http, "GET /read HTTP/1.1\r\n").await;
        ongoing.writable().await.unwrap();
        last.change.store(false, Relaxed);
        udp.set_decoder(DecoderConfig::default()).unwrap();
        let (successor, displaced) = host
            .consumed()
            .replace_if_current(&first, refused.definition, &workers)
            .unwrap();
        assert_ne!(successor.id(), &initial_id);
        assert!(matches!(
            host.consumed().remove_if_current(&first),
            Err(CoreError::StaleHandle(_))
        ));
        assert!(matches!(
            first.read_property("a").await.unwrap_err().cause(),
            CoreError::StaleHandle(_)
        ));
        assert!(!original.is_finished());
        assert!(!displaced.is_drained());
        // Queue a late reply before this single-threaded executor can poll
        // the displaced call. Closing with unread bytes can reset TCP.
        let late =
            b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\n\r\n33";
        assert_eq!(ongoing.try_write(late).unwrap(), late.len());
        let settled = original.await.unwrap().unwrap_err();
        assert_eq!(settled.id(), &initial_id);
        assert!(matches!(settled.cause(), CoreError::StaleHandle(_)));
        assert!(settled.evidence().is_none());
        loop {
            ongoing.readable().await.unwrap();
            match ongoing.try_read(&mut [0]) {
                Ok(0) => break,
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => break,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                result => panic!("displaced socket still active: {result:?}"),
            }
        }
        displaced.drained().await;
        drop(successor);
        both(
            &host.consumed().get(ID).unwrap(),
            &next,
            "b",
            "a",
            ["71", "72"],
        )
        .await;
    });
}

#[test]
fn client_revocation_wakes_a_silent_read_and_send_and_disclosure_are_separate() {
    run(async {
        let peers = Peers::new().await;
        let host = site(ConsumerLimits {
            reads: 1,
            ..ConsumerLimits::default()
        });
        let source = serde_json::to_vec(&description(&peers.http_url(), &peers.udp_url())).unwrap();
        let thing = host.consume(IndividualSource::json(&source)).await.unwrap();
        let client = host.consumed().client();
        let (task, polls) = tracked_read(&client.get(ID).unwrap(), "a");
        let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
        parked(&task, &polls).await;
        client.revoke().unwrap();
        let failure = task.await.unwrap().unwrap_err();
        assert!(matches!(failure.cause(), CoreError::Security { .. }));
        assert_eq!(failure.id(), thing.id());
        assert!(failure.evidence().is_none() && failure.status().is_none());
        assert_eq!(tcp_read(&socket, &mut [0]).await, 0);

        let sender = host.consumed().client();
        let view = sender.get(ID).unwrap();
        let read = spawn_read(&view, "b");
        let request = udp_request(&peers.udp).await;
        sender.revoke_sends().unwrap();
        request.reply(&peers.udp, b"18").await;
        assert_eq!(read.await.unwrap().unwrap().body(), b"18");
        let denied = view.read_property("b").await.unwrap_err();
        assert!(matches!(denied.cause(), CoreError::Security { .. }));
        assert!(!denied.evidence().unwrap().may_have_effect);
        peers.quiet().await;

        let recipient = host.consumed().client();
        let read = spawn_read(&recipient.get(ID).unwrap(), "b");
        let request = udp_request(&peers.udp).await;
        recipient.revoke_disclosure().unwrap();
        request.reply(&peers.udp, b"19").await;
        let hidden = read.await.unwrap().unwrap_err();
        assert!(hidden.disclosure_refusal().is_some());
        assert!(hidden.value().is_none() && hidden.evidence().is_none());
        assert!(host.consumed().remove(ID).unwrap().is_drained());
    });
}

#[test]
fn removing_a_parked_read_releases_the_only_slot_without_a_peer_reply() {
    run(async {
        let peers = Peers::new().await;
        let host = site(ConsumerLimits {
            reads: 1,
            ..ConsumerLimits::default()
        });
        let bytes = serde_json::to_vec(&description(&peers.http_url(), &peers.udp_url())).unwrap();
        let source = IndividualSource::json(&bytes);
        let first = host.consume(source).await.unwrap();
        let sibling = host.consume_as(ALIAS, source).await.unwrap();
        let (pending, polls) = tracked_read(&first, "a");
        let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
        parked(&pending, &polls).await;
        let retired = host.consumed().remove(ID).unwrap();
        assert!(!retired.is_drained());
        assert!(matches!(
            sibling.read_property("b").await.unwrap_err().cause(),
            CoreError::Backpressure(_)
        ));
        let failure = pending.await.unwrap().unwrap_err();
        assert_eq!(failure.id(), first.id());
        assert!(matches!(failure.cause(), CoreError::StaleHandle(_)));
        assert!(failure.evidence().is_none());
        assert_eq!(tcp_read(&socket, &mut [0]).await, 0);
        retired.drained().await;
        let next = spawn_read(&sibling, "a");
        let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
        http_reply(&socket, 200, MEDIA, "42").await;
        assert_eq!(next.await.unwrap().unwrap().body(), b"42");
    });
}

#[test]
fn withdrawn_read_retires_on_the_first_poll_with_no_tokio_task_budget() {
    run(async {
        let peers = Peers::new().await;
        let host = site(ConsumerLimits {
            reads: 1,
            ..ConsumerLimits::default()
        });
        let bytes = serde_json::to_vec(&description(&peers.http_url(), &peers.udp_url())).unwrap();
        let source = IndividualSource::json(&bytes);
        let first = host.consume(source).await.unwrap();
        let sibling = host.consume_as(ALIAS, source).await.unwrap();
        let mut read = std::pin::pin!(first.read_property("a"));
        let mut receive = std::pin::pin!(http_request(&peers.http, "GET /read HTTP/1.1\r\n"));
        let socket = poll_fn(|cx| {
            assert!(read.as_mut().poll(cx).is_pending());
            receive.as_mut().poll(cx)
        })
        .await;

        let retired = host.consumed().remove(ID).unwrap();
        assert!(!retired.is_drained());
        let (tx, mut traffic) = tokio::sync::mpsc::channel(1024);
        for _ in 0..1024 {
            tx.try_send(()).unwrap();
        }
        let failure = poll_fn(|cx| {
            assert!((0..1024).any(|_| traffic.poll_recv(cx).is_pending()));
            assert!(!tokio::task::coop::has_budget_remaining());
            let Poll::Ready(result) = read.as_mut().poll(cx) else {
                panic!("withdrawn Read still held the slot after a local poll");
            };
            Poll::Ready(result.unwrap_err())
        })
        .await;
        assert_eq!(failure.id(), first.id());
        assert!(matches!(failure.cause(), CoreError::StaleHandle(_)));
        assert!(retired.is_drained());
        assert_eq!(tcp_read(&socket, &mut [0]).await, 0);

        let next = spawn_read(&sibling, "a");
        let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
        http_reply(&socket, 200, MEDIA, "42").await;
        assert_eq!(next.await.unwrap().unwrap().body(), b"42");
    });
}

#[test]
fn only_the_last_manager_drop_fences_clients_and_wakes_parked_reads() {
    run(async {
        let peers = Peers::new().await;
        let host = site(ConsumerLimits::default());
        let bytes = serde_json::to_vec(&description(&peers.http_url(), &peers.udp_url())).unwrap();
        let thing = host.consume(IndividualSource::json(&bytes)).await.unwrap();
        let manager = host.consumed().clone();
        let client = manager.client();
        drop(host);
        let (pending, polls) = tracked_read(&client.get(ID).unwrap(), "b");
        udp_request(&peers.udp).await;
        parked(&pending, &polls).await;
        drop(manager);
        assert!(matches!(client.get(ID), Err(CoreError::StaleHandle(_))));
        assert!(matches!(
            thing.read_property("a").await.unwrap_err().cause(),
            CoreError::StaleHandle(_)
        ));
        let failure = pending.await.unwrap().unwrap_err();
        assert_eq!(failure.id(), thing.id());
        assert!(matches!(failure.cause(), CoreError::StaleHandle(_)));
        peers.quiet().await;
    });
}

#[test]
fn silent_peers_time_out_and_abandoned_waiters_release_original_sockets() {
    run(async {
        let peers = Peers::new().await;
        let local = RawUdp::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let udp = UdpReadWorker::new(local, DecoderConfig::default()).unwrap();
        let host = Servient::new()
            .with_binding(clinkz_wot_binding_http::client().unwrap())
            .unwrap()
            .with_binding(udp.into_binding())
            .unwrap();
        let bytes = serde_json::to_vec(&description(&peers.http_url(), &peers.udp_url())).unwrap();
        let thing = host.consume(IndividualSource::json(&bytes)).await.unwrap();

        for property in ["a", "b"] {
            let view = thing.clone();
            let timed = tokio::spawn(async move {
                view.read_property_until(property, Instant::now() + Duration::from_millis(200))
                    .await
                    .unwrap_err()
            });
            let http = if property == "a" {
                Some(http_request(&peers.http, "GET /read HTTP/1.1\r\n").await)
            } else {
                udp_request(&peers.udp).await;
                None
            };
            let outcome = timed.await.unwrap();
            assert!(matches!(outcome.cause(), CoreError::TimedOut(_)));
            assert!(outcome.evidence().unwrap().may_have_effect);
            if let Some(socket) = http {
                assert_eq!(tcp_read(&socket, &mut [0]).await, 0);
            } else {
                drop(RawUdp::bind(local).unwrap());
            }
        }

        let http = spawn_read(&thing, "a");
        let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
        http.abort();
        assert!(http.await.unwrap_err().is_cancelled());
        assert_eq!(tcp_read(&socket, &mut [0]).await, 0);

        let abandoned = spawn_read(&thing, "b");
        let original = udp_request(&peers.udp).await;
        abandoned.abort();
        assert!(abandoned.await.unwrap_err().is_cancelled());
        drop(RawUdp::bind(local).unwrap());

        let (successor, _) = host
            .replace_if_current(&thing, IndividualSource::json(&bytes))
            .await
            .unwrap();
        let pending = spawn_read(&successor, "b");
        let current = udp_request(&peers.udp).await;
        assert_eq!(current.addr, original.addr);
        assert_ne!(current.nonce, original.nonce);
        original.reply(&peers.udp, b"1").await;
        sleep(PAUSE).await;
        assert!(!pending.is_finished());
        current.reply(&peers.udp, b"2").await;
        assert_eq!(pending.await.unwrap().unwrap().body(), b"2");
        both(
            &host.consumed().get(ID).unwrap(),
            &peers,
            "a",
            "b",
            ["9", "10"],
        )
        .await;
    });
}

#[test]
fn datagram_can_arrive_before_receive_registers_its_waker() {
    run(async {
        let peers = Peers::new().await;
        let peer = RawUdp::bind("127.0.0.1:0").unwrap();
        peer.set_nonblocking(true).unwrap();
        let url = format!("linkedudp://{}/read", peer.local_addr().unwrap());
        let udp = UdpReadWorker::new("127.0.0.1:0".parse().unwrap(), DecoderConfig::default())
            .unwrap()
            .before_receive(move || {
                let mut bytes = [0; 256];
                let (n, addr) = peer.recv_from(&mut bytes).unwrap();
                assert_eq!(&bytes[8..n], b"READ /read\n");
                bytes[8] = b'7';
                peer.send_to(&bytes[..9], addr).unwrap();
            });
        let bytes = serde_json::to_vec(&description(&peers.http_url(), &url)).unwrap();
        let host = Servient::new()
            .with_binding(clinkz_wot_binding_http::client().unwrap())
            .unwrap()
            .with_binding(udp.into_binding())
            .unwrap();
        let thing = host.consume(IndividualSource::json(&bytes)).await.unwrap();
        let result = thing.read_property("b").await.unwrap();
        assert_eq!(result.body(), b"7");
    });
}

#[test]
fn held_result_keeps_its_scope_slot_across_replacement() {
    run(async {
        let old = Peers::new().await;
        let new = Peers::new().await;
        let host = site(ConsumerLimits {
            reads: 1,
            ..ConsumerLimits::default()
        });
        let source = serde_json::to_vec(&description(&old.http_url(), &old.udp_url())).unwrap();
        let first = host.consume(IndividualSource::json(&source)).await.unwrap();
        let read = spawn_read(&first, "b");
        udp_request(&old.udp).await.reply(&old.udp, b"1").await;
        let held = read.await.unwrap().unwrap();

        let source = serde_json::to_vec(&description(&new.http_url(), &new.udp_url())).unwrap();
        let (current, removed) = host
            .replace_if_current(&first, IndividualSource::json(&source))
            .await
            .unwrap();
        assert!(!removed.is_drained());
        assert_eq!(held.body(), b"1");
        assert!(matches!(
            current.read_property("a").await.unwrap_err().cause(),
            CoreError::Backpressure(_)
        ));
        new.quiet().await;
        drop(held);
        removed.drained().await;

        let a = current.clone();
        let b = current.clone();
        let a = tokio::spawn(async move { a.read_property("a").await });
        let b = tokio::spawn(async move { b.read_property("a").await });
        let socket = http_request(&new.http, "GET /read HTTP/1.1\r\n").await;
        http_reply(&socket, 200, MEDIA, "2").await;
        match (a.await.unwrap(), b.await.unwrap()) {
            (Ok(outcome), Err(failure)) | (Err(failure), Ok(outcome)) => {
                assert!(matches!(failure.cause(), CoreError::Backpressure(_)));
                assert_eq!(outcome.body(), b"2");
                assert_eq!(outcome.id(), current.id());
            }
            other => panic!("the two callers did not share the last scope slot: {other:?}"),
        }
        new.quiet().await;
    });
}

#[test]
fn the_read_timer_follows_its_retained_clock_when_the_caller_clock_leads_or_lags() {
    run(async {
        let peers = Peers::new().await;
        let host = site(ConsumerLimits::default());
        let source = serde_json::to_vec(&description(&peers.http_url(), &peers.udp_url())).unwrap();
        let thing = host.consume(IndividualSource::json(&source)).await.unwrap();
        for leading in [true, false] {
            let view = thing.clone();
            let end = Instant::now() + Duration::from_millis(400);
            let timed = tokio::spawn(async move {
                let out = view.read_property_until("a", end).await.unwrap_err();
                (out, Instant::now())
            });
            let original = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
            tokio::time::pause();
            if leading {
                tokio::time::advance(Duration::from_secs(2)).await;
                assert!(
                    !timed.is_finished(),
                    "advancing the caller clock expired the Read"
                );
            }
            let parked = tokio::time::Instant::now();
            let (settled, observed) = timed.await.unwrap();
            assert_eq!(tokio::time::Instant::now(), parked);
            tokio::time::resume();
            assert!(observed >= end);
            assert!(matches!(settled.cause(), CoreError::TimedOut(_)));
            assert!(settled.evidence().unwrap().may_have_effect);
            assert_eq!(tcp_read(&original, &mut [0]).await, 0);
        }
    });
}

#[test]
fn inadmissible_absolute_scheme_and_invalid_document_keep_distinct_locations() {
    run(async {
        let peers = Peers::new().await;
        let host = site(ConsumerLimits::default());
        let mut td = description(&peers.http_url(), &peers.udp_url());
        td["base"] = json!("coap://127.0.0.1/");
        let long_coap = json!({"href": format!("coap://127.0.0.1/{}", "x".repeat(3000))});
        td["properties"]["a"]["forms"]
            .as_array_mut()
            .unwrap()
            .insert(0, long_coap);
        td["properties"]["a"]["forms"]
            .as_array_mut()
            .unwrap()
            .insert(0, json!({"href": "relative".repeat(400)}));

        let bytes = serde_json::to_vec(&td).unwrap();
        let thing = host.consume(IndividualSource::json(&bytes)).await.unwrap();
        both(&thing, &peers, "a", "b", ["41", "72"]).await;
        host.consumed().remove_if_current(&thing).unwrap();

        td["properties"]["b"]["forms"][0]["op"] = json!("invokeaction");
        let bytes = serde_json::to_vec(&td).unwrap();
        let source = IndividualSource::json(&bytes);
        let Err(ConsumeError::Prepare(PrepareError::Invalid(error))) = host.consume(source).await
        else {
            panic!("an invalid Property operation was admitted");
        };
        assert_eq!(error.location, Location::Property("b".into()));
        assert_eq!(
            error.reason,
            InvalidIndividual::Basic {
                field: "op",
                form: Some(0),
                rule: BasicViolation::InvalidOperation(Operation::InvokeAction),
            }
        );
        assert!(
            matches!(host.inspect(source, 0).admission, Err(PrepareError::Invalid(e)) if e == error)
        );

        td.as_object_mut().unwrap().remove("properties");
        let empty = serde_json::to_vec(&td).unwrap();
        host.consume(IndividualSource::json(&empty)).await.unwrap();
        td["@context"] = json!("https://example.org/inventory");
        let invalid = serde_json::to_vec(&td).unwrap();
        assert!(matches!(target().prepare(IndividualSource::json(&invalid)),
            Err(PrepareError::Invalid(error)) if error.location == Location::Thing && error.reason == InvalidIndividual::RootContext));
        peers.quiet().await;
    });
}

#[test]
fn default_language_preserves_root_and_form_meaning() {
    run(async {
        let peers = Peers::new().await;
        let host = site(ConsumerLimits::default());
        let mut td = description(&peers.http_url(), &peers.udp_url());
        td["@context"] = json!([STD_CONTEXT, {"@language": "en"}]);
        td["@type"] = json!("https://www.w3.org/2019/wot/td#Thing");
        let properties = td.as_object_mut().unwrap().remove("properties").unwrap();
        let empty = serde_json::to_vec(&td).unwrap();
        let thing = host.consume(IndividualSource::json(&empty)).await.unwrap();
        td["properties"] = properties;
        let bytes = serde_json::to_vec(&td).unwrap();
        let (thing, _) = host
            .replace_if_current(&thing, IndividualSource::json(&bytes))
            .await
            .unwrap();
        td["@type"] = json!("tm:ThingModel");
        let bytes = serde_json::to_vec(&td).unwrap();
        assert!(matches!(
            host.replace_if_current(&thing, IndividualSource::json(&bytes)).await,
            Err(ConsumeError::Prepare(PrepareError::Invalid(e)))
                if e.reason == InvalidIndividual::ThingModel
        ));
        both(&thing, &peers, "a", "b", ["41", "8"]).await;
    });
}

#[test]
fn individual_admission_refuses_models_with_or_without_local_forms() {
    run(async {
        let peers = Peers::new().await;
        let host = site(ConsumerLimits::default());
        let mut td = description(&peers.http_url(), &peers.udp_url());
        td["links"] = json!([{"rel": "type", "href": "https://example.org/parent.tm.jsonld"}]);
        let bytes = serde_json::to_vec(&td).unwrap();
        let incumbent = host.consume(IndividualSource::json(&bytes)).await.unwrap();

        td["links"][0]["rel"] = json!("tm:extends");
        td["@type"] = json!("tm:ThingModel");
        let bytes = serde_json::to_vec(&td).unwrap();
        assert!(matches!(
            host.replace_if_current(&incumbent, IndividualSource::json(&bytes)).await,
            Err(ConsumeError::Prepare(PrepareError::Invalid(e)))
                if e.reason == InvalidIndividual::ThingModel && e.location == Location::Thing
        ));
        assert_eq!(host.consumed().get(ID).unwrap().id(), incumbent.id());

        td.as_object_mut().unwrap().remove("properties");
        td["@context"] =
            json!([STD_CONTEXT, {"BuildingModel": "https://www.w3.org/2019/wot/tm#ThingModel"}]);
        for tag in ["https://www.w3.org/2019/wot/tm#ThingModel", "BuildingModel"] {
            td["@type"] = json!(["Equipment", tag]);
            let bytes = serde_json::to_vec(&td).unwrap();
            let src = IndividualSource::json(&bytes);
            assert!(matches!(
                host.consume_as("model", src).await,
                Err(ConsumeError::Prepare(PrepareError::Invalid(e))) if e.reason == InvalidIndividual::ThingModel
            ));
            assert!(matches!(
                host.inspect(src, 8).admission,
                Err(PrepareError::Invalid(e)) if e.reason == InvalidIndividual::ThingModel
            ));
        }
        assert!(host.consumed().get("model").is_err());
        peers.quiet().await;
        both(&incumbent, &peers, "a", "b", ["41", "72"]).await;
    });
}

#[test]
fn typed_form_errors_keep_the_exact_affordance_index_and_field() {
    let mut td = description("http://127.0.0.1:1/read", "linkedudp://127.0.0.1:1/read");
    let props = td["properties"].as_object_mut().unwrap();
    let original = props.remove("b").unwrap();
    props.insert("b/~".into(), original);
    let target = target();
    for (invalid, field) in [
        (json!({}), "href"),
        (
            json!({"href": "http://127.0.0.1:1/read", "response": {}}),
            "response/contentType",
        ),
        (
            json!({"href": "http://127.0.0.1:1/read", "additionalResponses": [{}, {"schema": false}]}),
            "additionalResponses/1/schema",
        ),
    ] {
        td["properties"]["b/~"]["forms"]
            .as_array_mut()
            .unwrap()
            .truncate(1);
        td["properties"]["b/~"]["forms"]
            .as_array_mut()
            .unwrap()
            .push(invalid);
        let bytes = serde_json::to_vec(&td).unwrap();
        let source = IndividualSource::json(&bytes);
        let Err(PrepareError::Invalid(error)) = target.prepare(source) else {
            panic!("invalid typed Form passed admission");
        };
        assert_eq!(error.location, Location::Property("b/~".into()));
        assert_eq!(
            error.reason,
            InvalidIndividual::Decode {
                path: format!("/properties/b~1~0/forms/1/{field}").into_boxed_str(),
                form: Some(1),
            },
        );
        assert!(matches!(
            target.inspect(source, 8).admission,
            Err(PrepareError::Invalid(inspected)) if inspected == error
        ));
    }
}

#[test]
fn changing_a_public_id_requires_an_explicit_alias() {
    run(async {
        let peers = Peers::new().await;
        let host = site(ConsumerLimits::default());
        let mut td = description(&peers.http_url(), &peers.udp_url());
        let initial = serde_json::to_vec(&td).unwrap();
        let by_id = host
            .consume(IndividualSource::json(&initial))
            .await
            .unwrap();

        td["id"] = json!("urn:example:successor");
        let candidate = serde_json::to_vec(&td).unwrap();
        let source = IndividualSource::json(&candidate);
        let Err(ConsumeError::Install(refused)) = host.replace_if_current(&by_id, source).await
        else {
            panic!("replacement changed an ID-addressed admission's public ID");
        };
        assert_eq!(refused.definition.id(), Some("urn:example:successor"));
        assert_eq!(host.consumed().get(ID).unwrap().id(), by_id.id());
        assert!(matches!(
            host.consumed().get("urn:example:successor"),
            Err(CoreError::NotFound(_))
        ));
        peers.quiet().await;

        let alias = host
            .consume_as(ALIAS, IndividualSource::json(&initial))
            .await
            .unwrap();
        let (next, _) = host
            .consumed()
            .replace_if_current(&alias, refused.definition, &ordinary_workers())
            .unwrap();
        assert_ne!(alias.id(), next.id());
        both(
            &host.consumed().get(ALIAS).unwrap(),
            &peers,
            "a",
            "b",
            ["1", "2"],
        )
        .await;
    });
}

#[test]
fn admissions_and_readiness_survive_the_executor_used_for_configuration() {
    run(async {
        let peers = Peers::new().await;
        let bytes = serde_json::to_vec(&description(&peers.http_url(), &peers.udp_url())).unwrap();
        // Configure and admit on an executor with neither Tokio I/O nor time.
        // Its thread exits before the first waiter starts on another executor.
        let host = std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap()
                .block_on(async {
                    let host = site(ConsumerLimits::default());
                    drop(host.consume(IndividualSource::json(&bytes)).await.unwrap());
                    host
                })
        })
        .join()
        .unwrap();
        let thing = host.consumed().get(ID).unwrap();
        both(&thing, &peers, "a", "b", ["4", "5"]).await;
    });
}

struct CheckedHttp(HttpReadProgram);

struct HttpParticipation {
    http: Arc<HttpReadWorker>,
    on_check: Option<Box<dyn Fn() + Send + Sync>>,
    on_start: Option<Box<dyn Fn() + Send + Sync>>,
    on_release: Option<Box<dyn FnOnce() + Send + Sync>>,
}

impl Drop for HttpParticipation {
    fn drop(&mut self) {
        if let Some(release) = self.on_release.take() {
            release();
        }
    }
}

impl NativePropertyRead for CheckedHttp {
    type Worker = HttpParticipation;

    fn qualify(&self, worker: &Self::Worker) -> CoreResult<Option<WorkerStamp>> {
        let result = self.0.qualify(&worker.http)?;
        if let Some(check) = &worker.on_check {
            check();
        }
        Ok(result)
    }

    fn read<'a>(
        &'a self,
        worker: &'a Self::Worker,
        call: &'a ReadCall<'_>,
    ) -> CoreResult<ReadFuture<'a>> {
        if let Some(start) = &worker.on_start {
            let permit = call.authorize_send()?;
            start();
            drop(permit);
            assert!(matches!(
                call.authorize_send(),
                Err(CoreError::StaleHandle(_))
            ));
            return Ok(Box::pin(std::future::pending()));
        }
        self.0.read(&worker.http, call)
    }
}

fn http_participation_target() -> ConsumerTarget {
    ConsumerTarget::new(
        vec![
            ReadProvider::new("http", "http", "wot-http-property", |form| {
                clinkz_wot_binding_http::compile_read(form).map(CheckedHttp)
            }),
            provider("udp"),
        ],
        ReadSelection::Unpinned,
    )
    .unwrap()
}

#[test]
fn removal_keeps_original_membership_owned_through_its_final_release() {
    run(async {
        let peers = Peers::new().await;
        let scope = ConsumerScope::new();
        let http = Arc::new(HttpReadWorker::new().unwrap());
        let monitor = Arc::new(Mutex::new(None::<ConsumerDrain>));
        let active = Arc::new(AtomicUsize::new(2));
        let worker_set = |on_release: Box<dyn FnOnce() + Send + Sync>| {
            let mut workers = ConsumerWorkers::default();
            workers
                .add(
                    "http",
                    Arc::new(HttpParticipation {
                        http: http.clone(),
                        on_check: None,
                        on_start: None,
                        on_release: Some(on_release),
                    }),
                )
                .unwrap();
            workers
                .add("udp", udp_worker(DecoderConfig::default()))
                .unwrap();
            workers
        };

        let reading = monitor.clone();
        let owned = active.clone();
        let first_worker = worker_set(Box::new(move || {
            // The old registration has left the scope but still owns this
            // membership while its actual release code runs.
            assert!(!reading.lock().unwrap().as_ref().unwrap().is_drained());
            assert_eq!(owned.fetch_sub(1, Relaxed), 2);
        }));
        let owned = active.clone();
        let sibling_worker = worker_set(Box::new(move || {
            assert_eq!(owned.fetch_sub(1, Relaxed), 1);
        }));
        let bytes = serde_json::to_vec(&description(&peers.http_url(), &peers.udp_url())).unwrap();
        let definition = http_participation_target()
            .prepare(IndividualSource::json(&bytes))
            .unwrap();
        let first = scope
            .install(None, definition.clone(), &first_worker)
            .unwrap();
        let sibling = scope
            .install(Some(ALIAS), definition, &sibling_worker)
            .unwrap();
        drop((first_worker, sibling_worker));

        let pending = spawn_read(&first, "a");
        let original = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
        let retired = scope.remove_if_current(&first).unwrap();
        assert!(!retired.is_drained());
        *monitor.lock().unwrap() = Some(retired);
        pending.abort();
        assert!(pending.await.unwrap_err().is_cancelled());
        assert_eq!(tcp_read(&original, &mut [0]).await, 0);
        assert!(monitor.lock().unwrap().as_ref().unwrap().is_drained());
        assert_eq!(active.load(Relaxed), 1);
        both(&sibling, &peers, "a", "b", ["3", "4"]).await;
        assert!(scope.remove_if_current(&sibling).unwrap().is_drained());
        assert_eq!(active.load(Relaxed), 0);
    });
}

fn pausing_workers() -> (
    ConsumerWorkers,
    std::sync::mpsc::Receiver<()>,
    std::sync::mpsc::Sender<()>,
) {
    let mut workers = ConsumerWorkers::default();
    let (entered, check) = std::sync::mpsc::channel();
    let (resume, wait) = std::sync::mpsc::channel();
    let wait = Mutex::new(Some(wait));
    workers
        .add(
            "http",
            Arc::new(HttpParticipation {
                http: Arc::new(HttpReadWorker::new().unwrap()),
                on_start: None,
                on_check: Some(Box::new(move || {
                    if let Some(wait) = wait.lock().unwrap().take() {
                        entered.send(()).unwrap();
                        wait.recv_timeout(Duration::from_secs(3)).unwrap();
                    }
                })),
                on_release: None,
            }),
        )
        .unwrap();
    workers
        .add("udp", udp_worker(DecoderConfig::default()))
        .unwrap();

    (workers, check, resume)
}

#[test]
fn shutdown_fences_a_qualifying_install_and_tracks_earlier_removals_and_values() {
    run(async {
        let peers = Peers::new().await;
        let scope = ConsumerScope::new();
        let client = scope.client();
        let bytes = serde_json::to_vec(&description(&peers.http_url(), &peers.udp_url())).unwrap();
        let source = IndividualSource::json(&bytes);
        let definition = target().prepare(source).unwrap();
        let first = scope
            .install(None, definition.clone(), &ordinary_workers())
            .unwrap();
        let second = scope
            .install(Some(ALIAS), definition, &ordinary_workers())
            .unwrap();
        let read = spawn_read(&first, "b");
        udp_request(&peers.udp).await.reply(&peers.udp, b"43").await;
        let held = read.await.unwrap().unwrap();
        let old = scope.remove(ID).unwrap();
        let (pending, polls) = tracked_read(&second, "a");
        let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
        parked(&pending, &polls).await;

        let (workers, check, resume) = pausing_workers();
        let candidate = http_participation_target().prepare(source).unwrap();
        let install = {
            let scope = scope.clone();
            std::thread::spawn(move || scope.install(None, candidate, &workers))
        };
        check.recv_timeout(Duration::from_secs(3)).unwrap();
        let drain = scope.shutdown();
        assert!(matches!(client.list(), Err(CoreError::StaleHandle(_))));
        assert!(matches!(
            second.properties(),
            Err(CoreError::StaleHandle(_))
        ));
        let stale = pending.await.unwrap().unwrap_err();
        assert_eq!(stale.id(), second.id());
        assert!(matches!(stale.cause(), CoreError::StaleHandle(_)));
        assert_eq!(tcp_read(&socket, &mut [0]).await, 0);
        assert_eq!(held.body(), b"43");
        assert!(!old.is_drained() && !drain.is_drained());
        drop(held);
        old.drained().await;
        assert!(!scope.shutdown().is_drained());
        resume.send(()).unwrap();
        let rejected = install.join().unwrap().unwrap_err();
        assert!(matches!(rejected.error, CoreError::StaleHandle(_)));
        assert_eq!(rejected.definition.id(), Some(ID));
        drain.drained().await;
        assert!(scope.shutdown().is_drained());
        assert!(matches!(client.get(ID), Err(CoreError::StaleHandle(_))));
        let refused = scope
            .install(None, rejected.definition, &ConsumerWorkers::default())
            .unwrap_err();
        assert!(matches!(refused.error, CoreError::StaleHandle(_)));
        peers.quiet().await;
    });
}

#[test]
fn shutdown_during_a_pinned_start_cannot_lose_the_withdrawal_wake() {
    run(async {
        let peers = Peers::new().await;
        let scope = ConsumerScope::new();
        let bytes = serde_json::to_vec(&description(&peers.http_url(), &peers.udp_url())).unwrap();
        let definition = http_participation_target()
            .prepare(IndividualSource::json(&bytes))
            .unwrap();
        let mut workers = ConsumerWorkers::default();
        let owner = scope.clone();
        workers
            .add(
                "http",
                Arc::new(HttpParticipation {
                    http: Arc::new(HttpReadWorker::new().unwrap()),
                    on_check: None,
                    on_start: Some(Box::new(move || assert!(!owner.shutdown().is_drained()))),
                    on_release: None,
                }),
            )
            .unwrap();
        workers
            .add("udp", udp_worker(DecoderConfig::default()))
            .unwrap();
        let thing = scope.install(None, definition, &workers).unwrap();
        let failure = thing.read_property("a").await.unwrap_err();
        assert_eq!(failure.id(), thing.id());
        assert!(matches!(failure.cause(), CoreError::StaleHandle(_)));
        assert!(scope.shutdown().is_drained());
        peers.quiet().await;
    });
}

#[test]
fn shutdown_fences_every_name_before_reentrant_worker_disposal() {
    run(async {
        let peers = Peers::new().await;
        let scope = ConsumerScope::new();
        let bytes = serde_json::to_vec(&description(&peers.http_url(), &peers.udp_url())).unwrap();
        let source = IndividualSource::json(&bytes);
        let definition = http_participation_target().prepare(source).unwrap();
        let released = Arc::new(AtomicUsize::new(0));
        for (key, other) in [(ID, ALIAS), (ALIAS, ID)] {
            let client = scope.client();
            let count = released.clone();
            let mut workers = ConsumerWorkers::default();
            workers
                .add(
                    "http",
                    Arc::new(HttpParticipation {
                        http: Arc::new(HttpReadWorker::new().unwrap()),
                        on_check: None,
                        on_start: None,
                        on_release: Some(Box::new(move || {
                            assert!(matches!(client.get(other), Err(CoreError::StaleHandle(_))));
                            count.fetch_add(1, Relaxed);
                        })),
                    }),
                )
                .unwrap();
            workers
                .add("udp", udp_worker(DecoderConfig::default()))
                .unwrap();
            scope
                .install(Some(key), definition.clone(), &workers)
                .unwrap();
        }
        assert_eq!(released.load(Relaxed), 0);
        scope.shutdown().drained().await;
        assert_eq!(released.load(Relaxed), 2);
    });
}

#[test]
fn candidate_capacity_counts_installation_and_releases_for_retry() {
    run(async {
        let peers = Peers::new().await;
        let scope = ConsumerScope::with_limits(ConsumerLimits {
            candidates: 1,
            ..ConsumerLimits::default()
        });
        let (workers, check, resume) = pausing_workers();
        let bytes = serde_json::to_vec(&description(&peers.http_url(), &peers.udp_url())).unwrap();
        let target = http_participation_target();
        let definition = target.prepare(IndividualSource::json(&bytes)).unwrap();
        let workers = Arc::new(workers);
        let first = {
            let scope = scope.clone();
            let workers = workers.clone();
            std::thread::spawn(move || scope.install(None, definition, &workers).unwrap())
        };
        check.recv_timeout(Duration::from_secs(3)).unwrap();
        let second = target.prepare(IndividualSource::json(&bytes)).unwrap();
        let refused = scope.install(Some(ALIAS), second, &workers).unwrap_err();
        assert!(matches!(refused.error, CoreError::Backpressure(_)));
        assert!(scope.client().list().unwrap().is_empty());
        resume.send(()).unwrap();
        let first = first.join().unwrap();
        let second = scope
            .install(Some(ALIAS), refused.definition, &workers)
            .unwrap();
        assert_eq!(scope.client().list().unwrap().len(), 2);
        peers.quiet().await;
        both(&first, &peers, "a", "b", ["31", "32"]).await;
        both(&second, &peers, "a", "b", ["71", "72"]).await;
    });
}

enum Framing {
    Length,
    Chunks,
    Eof,
}

fn http_wire(status: u16, body: &[u8], framing: Framing, padding: usize) -> Vec<u8> {
    use std::io::Write;
    let mut response = Vec::new();
    write!(
        response,
        "HTTP/1.1 {status} Peer\r\nContent-Type: application/json\r\nConnection: close\r\n"
    )
    .unwrap();
    match framing {
        Framing::Length => {
            write!(response, "Content-Length: {}\r\n\r\n", body.len()).unwrap();
            response.extend_from_slice(body);
        }
        Framing::Chunks => {
            response.extend_from_slice(b"Transfer-Encoding: chunked\r\n\r\n");
            let mut head = vec![b'0'; padding];
            head.extend_from_slice(b"1\r\n");
            for byte in body {
                response.extend_from_slice(&head);
                response.push(*byte);
                response.extend_from_slice(b"\r\n");
            }
            response.extend_from_slice(b"0\r\n\r\n");
        }
        Framing::Eof => {
            response.extend_from_slice(b"\r\n");
            response.extend_from_slice(body);
        }
    }
    response
}

#[test]
fn http_preserves_a_mapped_response_before_representation_checks() {
    run(async {
        let peers = Peers::new().await;
        let host = site(ConsumerLimits::default());
        let mut td = description(&peers.http_url(), &peers.udp_url());
        td["properties"]["a"]["forms"][0]["additionalResponses"] =
            json!([{"htv:statusCodeValue": 422}]);
        let bytes = serde_json::to_vec(&td).unwrap();
        let thing = host.consume(IndividualSource::json(&bytes)).await.unwrap();
        for (code, branch, status) in [
            (
                422,
                Some(ResponseSelection::Additional(0)),
                Some(InteractionStatus::ApplicationError),
            ),
            (
                200,
                Some(ResponseSelection::Primary),
                Some(InteractionStatus::Ok),
            ),
            (418, None, None),
        ] {
            let read = spawn_read(&thing, "a");
            let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
            http_reply(&socket, code, "text/plain", "42").await;
            let failure = read.await.unwrap().unwrap_err();
            assert_eq!(failure.cause().context().cause_code(), Some(606));
            assert_eq!(failure.status(), status);
            let evidence = failure.evidence().unwrap();
            assert!(evidence.may_have_effect);
            assert_eq!(evidence.response, branch);
            assert!(failure.value().is_none());
        }
    });
}

#[test]
fn http_attributes_only_complete_supported_status_lines_before_header_refusal() {
    run(async {
        let peers = Peers::new().await;
        let host = site(ConsumerLimits::default());
        let mut td = description(&peers.http_url(), &peers.udp_url());
        td["properties"]["a"]["forms"][0]["additionalResponses"] =
            json!([{"htv:statusCodeValue": 422}]);
        let bytes = serde_json::to_vec(&td).unwrap();
        let thing = host.consume(IndividualSource::json(&bytes)).await.unwrap();
        let mapped = Some(ResponseSelection::Additional(0));
        for (line, fields, expected) in [
            ("HTTP/1.1 422 Test", 32, mapped),
            ("HTTP/1.1 422 Test", 33, mapped),
            ("HTTP/1.1 422 ", 33, mapped),
            ("HTTP/1.1 418 Test", 33, None),
            ("HTTP/1.0 422 Test", 33, None),
            ("HTTP/1.1 422x", 33, None),
            ("HTTP/1.1 422 Test\x01", 33, None),
        ] {
            let read = spawn_read(&thing, "a");
            let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
            let extra = "X-Info: a\r\n".repeat(fields - 2);
            let wire =
                format!("{line}\r\nContent-Type: {MEDIA}\r\nContent-Length: 1\r\n{extra}\r\n7");
            write_http(&socket, wire.as_bytes()).await.unwrap();
            drop(socket);
            let failure = read.await.unwrap().unwrap_err();
            let evidence = failure.evidence().unwrap();
            assert!(evidence.may_have_effect);
            assert_eq!(evidence.response, expected, "{line}, {fields} fields");
            assert_eq!(
                failure.status(),
                expected.map(|_| InteractionStatus::ApplicationError)
            );
            if fields == 32 {
                assert_eq!(failure.value().unwrap().body(), b"7");
            } else {
                assert_eq!(failure.cause().context().cause_code(), Some(606));
                assert!(failure.value().is_none());
            }
        }
    });
}

#[test]
fn http_body_and_wire_limits_are_distinct_and_keep_the_mapped_failure() {
    run(async {
        use clinkz_wot_binding_http::DEFAULT_READ_BODY_BYTES;
        let peers = Peers::new().await;
        let host = site(ConsumerLimits::default());
        let mut td = description(&peers.http_url(), &peers.udp_url());
        td["@context"] = json!([STD_CONTEXT, {"h":"http://www.w3.org/2011/http#"}]);
        td["properties"]["a"]["type"] = json!("string");
        td["properties"]["a"]["forms"][0]["additionalResponses"] =
            json!([{"h:statusCodeValue":422}]);
        let bytes = serde_json::to_vec(&td).unwrap();
        let definition = target().prepare(IndividualSource::json(&bytes)).unwrap();

        let small = 4096;
        let actual = workers_with_http_limit(small);
        let thing = host
            .consumed()
            .install(None, definition.clone(), &actual)
            .unwrap();
        let response = format!("\"{}\"", "x".repeat(small - 1));
        assert_eq!(response.len(), small + 1);
        let mut small_policy = None;
        for framing in [Framing::Length, Framing::Chunks, Framing::Eof] {
            let read = spawn_read(&thing, "a");
            let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
            let wire = http_wire(422, response.as_bytes(), framing, 0);
            let _ = write_http(&socket, &wire).await;
            drop(socket);
            let outcome = read.await.unwrap().unwrap_err();
            assert_eq!(outcome.cause().context().cause_code(), Some(608));
            let context = outcome.cause().context();
            let (policy, domain, _, _) = context.resource_failure().unwrap();
            assert_eq!(
                domain,
                clinkz_wot_core::ResourceFailureDomain::BindingPolicy
            );
            assert!(context.redacted_cause().unwrap().contains("4096 bytes"));
            if let Some(previous) = small_policy.replace(policy) {
                assert_eq!(policy, previous);
            }
            assert_eq!(outcome.status(), Some(InteractionStatus::ApplicationError));
            let evidence = outcome.evidence().unwrap();
            assert!(evidence.may_have_effect);
            assert_eq!(evidence.response, Some(ResponseSelection::Additional(0)));
        }

        let within = format!("\"{}\"", "x".repeat(small - 2));
        let read = spawn_read(&thing, "a");
        let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
        let _ = write_http(
            &socket,
            &http_wire(200, within.as_bytes(), Framing::Chunks, 32),
        )
        .await;
        drop(socket);
        let outcome = read.await.unwrap().unwrap_err();
        assert_eq!(outcome.cause().context().cause_code(), Some(611));
        assert_eq!(
            outcome.cause().context().resource_failure().unwrap().0,
            small_policy.unwrap()
        );
        assert_eq!(
            outcome.evidence().unwrap().response,
            Some(ResponseSelection::Primary)
        );

        let larger = ordinary_workers();
        let (thing, _) = host
            .consumed()
            .replace_if_current(&thing, definition.clone(), &larger)
            .unwrap();
        let excess = format!("\"{}\"", "x".repeat(DEFAULT_READ_BODY_BYTES - 1));
        let read = spawn_read(&thing, "a");
        let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
        let wire = http_wire(200, excess.as_bytes(), Framing::Length, 0);
        let _ = write_http(&socket, &wire).await;
        drop(socket);
        let failure = read.await.unwrap().unwrap_err();
        let context = failure.cause().context();
        assert_eq!(context.cause_code(), Some(608));
        assert!(context.redacted_cause().unwrap().contains("65536 bytes"));
        assert_ne!(context.resource_failure().unwrap().0, small_policy.unwrap());
        let response = format!("\"{}\"", "x".repeat(DEFAULT_READ_BODY_BYTES - 2));
        for framing in [Framing::Length, Framing::Chunks, Framing::Eof] {
            let read = spawn_read(&thing, "a");
            let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
            let wire = http_wire(200, response.as_bytes(), framing, 0);
            assert!(wire.len() > 32768);
            write_http(&socket, &wire).await.unwrap();
            drop(socket);
            let outcome = read.await.unwrap().unwrap();
            assert_eq!(outcome.body(), response.as_bytes());
        }

        assert!(HttpReadWorker::with_body_limit(0).is_err());
        assert!(HttpReadWorker::with_body_limit(usize::MAX).is_err());
        let larger_limit = 300 * 1024;
        let largest = workers_with_http_limit(larger_limit);
        let (thing, _) = host
            .consumed()
            .replace_if_current(&thing, definition, &largest)
            .unwrap();
        let response = format!("\"{}\"", "x".repeat(larger_limit - 2));
        let read = spawn_read(&thing, "a");
        let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
        let wire = http_wire(200, response.as_bytes(), Framing::Length, 0);
        write_http(&socket, &wire).await.unwrap();
        drop(socket);
        let outcome = read.await.unwrap().unwrap();
        assert_eq!(outcome.body(), response.as_bytes());
    });
}

#[test]
fn http_qualifies_the_exponent_and_mantissa_of_the_same_integer() {
    run(async {
        let peers = Peers::new().await;
        let target = target();
        for sign in [1i64, -1] {
            let scope = ConsumerScope::default();
            let limit = if sign > 0 { 3 } else { 4 };
            let definition = |near: i64| {
                let mut td = description(&peers.http_url(), &peers.udp_url());
                let far = sign * 10_000_000_000;
                let near = sign * near;
                td["properties"]["a"]["minimum"] = json!(near.min(far));
                td["properties"]["a"]["maximum"] = json!(near.max(far));
                let bytes = serde_json::to_vec(&td).unwrap();
                target.prepare(IndividualSource::json(&bytes)).unwrap()
            };
            let refused = scope
                .install(
                    None,
                    definition(9_000_000_001),
                    &workers_with_http_limit(limit),
                )
                .unwrap_err();
            assert_eq!(
                refused.location,
                Some(InstallLocation::Property("a".into()))
            );
            assert_eq!(refused.error.context().cause_code(), Some(608));
            assert!(matches!(scope.get(ID), Err(CoreError::NotFound(_))));
            let thing = scope
                .install(
                    None,
                    refused.definition,
                    &workers_with_http_limit(limit + 1),
                )
                .unwrap();
            let value = format!("{sign}e10");
            both(&thing, &peers, "a", "b", [&value, "8"]).await;
            let (neighbor, _) = scope
                .replace_if_current(
                    &thing,
                    definition(9_000_000_000),
                    &workers_with_http_limit(limit),
                )
                .unwrap();
            let value = format!("{}e9", sign * 9);
            both(&neighbor, &peers, "a", "b", [&value, "9"]).await;
        }
    });
}

#[test]
fn actual_http_policy_refuses_a_known_impossible_value_and_accepts_its_neighbor() {
    run(async {
        let peers = Peers::new().await;
        let host = site(ConsumerLimits::default());
        let small = workers_with_http_limit(4096);
        let larger = ordinary_workers();
        let mut td = description(&peers.http_url(), &peers.udp_url());
        let target = target();
        td["properties"]["a"] = json!({
            "type": "object", "readOnly": true, "required": ["n", "s"],
            "properties": {
                "n": {"type": "integer", "minimum": 1234, "maximum": 1235},
                "s": {"type": "string", "minLength": 4080}
            },
            "forms": [{"href": peers.http_url()}],
        });
        let bytes = serde_json::to_vec(&td).unwrap();
        let definition = target.prepare(IndividualSource::json(&bytes)).unwrap();
        let refused = host
            .consumed()
            .install(None, definition, &small)
            .unwrap_err();
        assert_eq!(
            refused.location,
            Some(InstallLocation::Property("a".into()))
        );
        assert!(matches!(refused.error, CoreError::UnsupportedOperation(_)));
        assert!(
            refused
                .error
                .context()
                .redacted_cause()
                .unwrap()
                .contains("4096 bytes (at least 4097)")
        );
        assert!(matches!(
            host.consumed().get(ID),
            Err(CoreError::NotFound(_))
        ));
        peers.quiet().await;

        td["properties"]["a"]["properties"]["s"]["minLength"] = json!(4079);
        let neighbor = serde_json::to_vec(&td).unwrap();
        let neighbor = target.prepare(IndividualSource::json(&neighbor)).unwrap();
        let fitting = host.consumed().install(None, neighbor, &small).unwrap();
        let value = format!("{{\"n\":1234,\"s\":\"{}\"}}", "x".repeat(4079));
        assert_eq!(value.len(), 4096);
        both(&fitting, &peers, "a", "b", [&value, "9"]).await;

        let (fitting, _) = host
            .consumed()
            .replace_if_current(&fitting, refused.definition, &larger)
            .unwrap();
        let value = format!("{{\"n\":1234,\"s\":\"{}\"}}", "x".repeat(4080));
        assert_eq!(value.len(), 4097);
        both(&fitting, &peers, "a", "b", [&value, "10"]).await;
        let mut compact = description(&peers.http_url(), &peers.udp_url());
        compact["properties"]["a"]["exclusiveMinimum"] = json!(999);
        compact["properties"]["a"]["maximum"] = json!(1003);
        let bytes = serde_json::to_vec(&compact).unwrap();
        let def = target.prepare(IndividualSource::json(&bytes)).unwrap();
        let refused = host
            .consumed()
            .replace_if_current(&fitting, def, &workers_with_http_limit(2))
            .unwrap_err();
        assert_eq!(
            refused.location,
            Some(InstallLocation::Property("a".into()))
        );
        let (three, _) = host
            .consumed()
            .replace_if_current(&fitting, refused.definition, &workers_with_http_limit(3))
            .unwrap();
        both(&three, &peers, "a", "b", ["1e3", "11"]).await;

        // The alternate response has a different schema from the primary.
        // Refuse its known contradiction even when the primary fits.
        let mut alternate = description(&peers.http_url(), &peers.udp_url());
        alternate["schemaDefinitions"] =
            json!({"failure": {"type": "integer", "minimum": 10, "maximum": 99}});
        alternate["properties"]["a"]["forms"][0]["additionalResponses"] =
            json!([{"htv:statusCodeValue": 422, "schema": "failure"}]);
        let bytes = serde_json::to_vec(&alternate).unwrap();
        let definition = target.prepare(IndividualSource::json(&bytes)).unwrap();
        let refused = host
            .consumed()
            .replace_if_current(&three, definition, &workers_with_http_limit(1))
            .unwrap_err();
        assert_eq!(
            refused.location,
            Some(InstallLocation::Property("a".into()))
        );
        assert_eq!(host.consumed().get(ID).unwrap().id(), three.id());
        peers.quiet().await;
        alternate["schemaDefinitions"]["failure"]["minimum"] = json!(9);
        let bytes = serde_json::to_vec(&alternate).unwrap();
        let definition = target.prepare(IndividualSource::json(&bytes)).unwrap();
        let (one, _) = host
            .consumed()
            .replace_if_current(&three, definition, &workers_with_http_limit(1))
            .unwrap();
        let read = spawn_read(&one, "a");
        let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
        http_reply(&socket, 422, MEDIA, "9").await;
        let declared = read.await.unwrap().unwrap_err();
        assert_eq!(declared.status(), Some(InteractionStatus::ApplicationError));
        assert_eq!(declared.value().unwrap().body(), b"9");
    });
}

#[test]
fn concurrent_operators_keep_their_own_device_credentials_and_disclosure() {
    use clinkz_wot_core::security::{Principal, PrincipalId};
    run(async {
        let peers = Peers::new().await;
        let peer = peers.udp.local_addr().unwrap();
        let alice = PrincipalId::from("alice");
        let bob = PrincipalId::from("bob");
        let worker = UdpReadWorker::for_operators(
            "127.0.0.1:0".parse().unwrap(),
            peer,
            [(alice.clone(), 41), (bob.clone(), 73)],
        )
        .unwrap();
        let site = Servient::new()
            .with_binding(clinkz_wot_binding_http::client().unwrap())
            .unwrap()
            .with_binding(worker.into_binding())
            .unwrap();
        let mut td = description(&peers.http_url(), &peers.udp_url());
        td["securityDefinitions"]["device"] =
            json!({"scheme": "apikey", "in": "header", "name": "Fixture-Key"});
        td["properties"]["b"]["forms"][0]["security"] = json!("device");
        let bytes = serde_json::to_vec(&td).unwrap();
        let thing = site.consume(IndividualSource::json(&bytes)).await.unwrap();
        let denied = thing.read_property("b").await.unwrap_err();
        assert!(matches!(denied.cause(), CoreError::Security { .. }));
        assert!(!denied.evidence().unwrap().may_have_effect);
        peers.quiet().await;

        let clients = site.consumed();
        let operator = |id| clients.client_for(Arc::new(Principal { id, scopes: vec![] }));
        let alice = operator(alice);
        let bob = operator(bob);
        let a = spawn_read(&alice.get(ID).unwrap(), "b");
        let b = spawn_read(&bob.get(ID).unwrap(), "b");
        let mut replies = Vec::new();
        for _ in 0..2 {
            let mut bytes = [0; 32];
            let (n, addr) = peers.udp.recv_from(&mut bytes).await.unwrap();
            assert_eq!(&bytes[9..n], b"READ /read\n");
            replies.push((
                bytes[8],
                Datagram {
                    addr,
                    nonce: bytes[..8].try_into().unwrap(),
                },
            ));
        }
        replies.sort_by_key(|r| r.0);
        assert_eq!([replies[0].0, replies[1].0], [41, 73]);
        alice.clone().revoke().unwrap();
        // Alice's peer stays silent. Observe retirement before allowing
        // either peer to answer. Bob retains his own outstanding exchange.
        let withheld = a.await.unwrap().unwrap_err();
        assert!(!b.is_finished());
        assert!(RawUdp::bind(replies[0].1.addr).is_ok());
        replies[1].1.reply(&peers.udp, b"22").await;
        let value = b.await.unwrap().unwrap();
        assert_eq!(value.body(), b"22");
        assert_eq!(value.id(), thing.id());
        assert!(matches!(withheld.cause(), CoreError::Security { .. }));
        assert!(withheld.evidence().is_none() && withheld.value().is_none());
        assert_eq!(withheld.id(), thing.id());

        let foreign = Peers::new().await;
        td["properties"]["b"]["forms"][0]["href"] = json!(foreign.udp_url());
        let bytes = serde_json::to_vec(&td).unwrap();
        let Err(ConsumeError::Install(refusal)) =
            site.replace(ID, IndividualSource::json(&bytes)).await
        else {
            panic!("a device key was qualified for a different destination");
        };
        assert_eq!(
            refusal.location,
            Some(InstallLocation::Property("b".into()))
        );
        assert_eq!(clients.get(ID).unwrap().id(), thing.id());
        foreign.quiet().await;
        let retired = clients.remove_if_current(&thing).unwrap();
        assert!(!retired.is_drained());
        drop(value);
        retired.drained().await;
    });
}

#[test]
fn anonymous_names_and_declared_failure_values_survive_scoped_management() {
    run(async {
        let peers = Peers::new().await;
        let site = site(ConsumerLimits::default());
        let mut td = description(&peers.http_url(), &peers.udp_url());
        td.as_object_mut().unwrap().remove("id");
        td["@context"] = json!([STD_CONTEXT, {"h":"http://www.w3.org/2011/http#"}]);
        td["properties"]["a"]["forms"][0]["additionalResponses"] =
            json!([{"h:statusCodeValue": 422}]);
        let bytes = serde_json::to_vec(&td).unwrap();
        let source = IndividualSource::json(&bytes);
        // The next generated name is already explicitly provisioned.
        let alias = site.consume_as("local-2", source).await.unwrap();
        let key = site.consume(source).await.unwrap().key().to_owned();
        let another = site.consume(source).await.unwrap();
        assert_ne!(key, alias.key());
        assert_ne!(another.key(), key);
        assert_eq!(site.consumed().list().unwrap().len(), 3);
        let original = site.consumed().get(&key).unwrap();
        let read = spawn_read(&original, "a");
        let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
        http_reply(&socket, 422, MEDIA, "9").await;
        let failure = read.await.unwrap().unwrap_err();
        assert!(matches!(failure.cause(), CoreError::Application(_)));
        assert_eq!(failure.value().unwrap().body(), b"9");
        assert_eq!(failure.status(), Some(InteractionStatus::ApplicationError));
        let (next, retired) = site.replace(&key, source).await.unwrap();
        assert_ne!(next.id(), original.id());
        assert!(!retired.is_drained());
        drop(failure);
        retired.drained().await;
        assert!(site.consumed().remove(&key).unwrap().is_drained());
    });
}

#[path = "support/host_action.rs"]
mod continuing;

#[test]
fn queued_and_partial_reads_need_send_authority_but_keep_distinct_effect_evidence() {
    struct ParkedRead {
        partial: bool,
    }
    impl NativePropertyRead for ParkedRead {
        type Worker = AtomicBool;
        fn qualify(&self, _: &AtomicBool) -> CoreResult<Option<WorkerStamp>> {
            Ok(None)
        }
        fn read<'a>(
            &'a self,
            started: &'a AtomicBool,
            call: &'a ReadCall<'_>,
        ) -> CoreResult<ReadFuture<'a>> {
            let permit = call.authorize_send()?;
            if self.partial {
                permit.mark_partial_effect();
            }
            drop(permit);
            started.store(true, Relaxed);
            Ok(Box::pin(std::future::pending()))
        }
    }
    run(async {
        let peers = Peers::new().await;
        for partial in [false, true] {
            let started = Arc::new(AtomicBool::new(false));
            let host = Servient::new()
                .with_binding(ConsumerBinding::read(
                    "partial",
                    "http",
                    "partial",
                    move |_| Ok(ParkedRead { partial }),
                    started.clone(),
                ))
                .unwrap();
            let bytes =
                serde_json::to_vec(&description(&peers.http_url(), &peers.http_url())).unwrap();
            host.consume(IndividualSource::json(&bytes)).await.unwrap();
            let client = host.consumed().client();
            let waiting = spawn_read(&client.get(ID).unwrap(), "a");
            while !started.load(Relaxed) {
                tokio::task::yield_now().await;
            }
            client.revoke_sends().unwrap();
            let failure = waiting.await.unwrap().unwrap_err();
            assert!(matches!(failure.cause(), CoreError::Security { .. }));
            assert_eq!(failure.evidence().unwrap().may_have_effect, partial);

            for withdrawal_first in [false, true] {
                let client = host.consumed().client();
                let view = client.get(ID).unwrap();
                let deadline = Instant::now() + Duration::from_millis(100);
                let mut waiting = std::pin::pin!(view.read_property_until("a", deadline));
                poll_to_wait(waiting.as_mut()).await;
                if withdrawal_first {
                    client.revoke_sends().unwrap();
                    assert!(Instant::now() < deadline);
                }
                async_io::Timer::at(deadline).await;
                client.revoke_sends().unwrap();
                let failure = waiting.await.unwrap_err();
                assert_eq!(failure.evidence().unwrap().may_have_effect, partial);
                if withdrawal_first {
                    assert!(
                        matches!(failure.cause(), CoreError::Security { .. }),
                        "{failure:?}"
                    );
                } else {
                    assert!(
                        matches!(failure.cause(), CoreError::TimedOut(_)),
                        "{failure:?}"
                    );
                }
            }
        }
    });
}

#[test]
fn send_withdrawal_allows_a_checked_local_read_but_no_wire_fallback() {
    use clinkz_wot_core::host_consumer::ReadValue;
    use independent_open_consumer::async_read::UdpReadProgram;

    struct Latest {
        udp: UdpReadProgram,
        // One checked value per selected anonymous Read.
        value: std::sync::OnceLock<Vec<u8>>,
    }
    struct CacheWorker {
        udp: Arc<UdpReadWorker>,
        visits: AtomicUsize,
    }
    impl NativePropertyRead for Latest {
        type Worker = CacheWorker;
        fn qualify(&self, worker: &CacheWorker) -> CoreResult<Option<WorkerStamp>> {
            self.udp.qualify(&worker.udp)
        }
        fn read<'a>(
            &'a self,
            worker: &'a CacheWorker,
            call: &'a ReadCall<'_>,
        ) -> CoreResult<ReadFuture<'a>> {
            worker.visits.fetch_add(1, Relaxed);
            Ok(Box::pin(async move {
                if let Some(value) = self.value.get() {
                    // Even a local lookup may take more than one poll.
                    tokio::task::yield_now().await;
                    call.observe_response(ResponseSelection::Primary);
                    return Ok(ReadValue::owned(value.clone(), MEDIA));
                }
                let checked = self.udp.read(&worker.udp, call)?.await?;
                let _ = self.value.set(checked.body().to_vec());
                Ok(checked)
            }))
        }
    }

    run(async {
        let peers = Peers::new().await;
        let worker = Arc::new(CacheWorker {
            udp: udp_worker(DecoderConfig::default()),
            visits: AtomicUsize::default(),
        });
        let host = Servient::new()
            .with_binding(ConsumerBinding::read(
                "cache",
                "linkedudp",
                CONVENTION,
                |form| {
                    Ok(Latest {
                        udp: compile_read(form)?,
                        value: Default::default(),
                    })
                },
                worker.clone(),
            ))
            .unwrap();
        let bytes = serde_json::to_vec(&description(&peers.udp_url(), &peers.udp_url())).unwrap();
        host.consume(IndividualSource::json(&bytes)).await.unwrap();
        let client = host.consumed().client();
        let view = client.get(ID).unwrap();
        let first = spawn_read(&view, "a");
        udp_request(&peers.udp).await.reply(&peers.udp, b"18").await;
        assert!(first.await.unwrap().unwrap().evidence().may_have_effect);

        client.revoke_sends().unwrap();
        let hit = view.read_property("a").await.unwrap();
        assert_eq!(hit.body(), b"18");
        assert!(!hit.evidence().may_have_effect);
        let miss = view.read_property("b").await.unwrap_err();
        assert!(matches!(miss.cause(), CoreError::Security { .. }));
        assert!(!miss.evidence().unwrap().may_have_effect);
        client.revoke_disclosure().unwrap();
        let hidden = view.read_property("a").await.unwrap_err();
        assert!(hidden.disclosure_refusal().is_some());
        assert!(hidden.value().is_none() && hidden.evidence().is_none());
        client.revoke().unwrap();
        assert!(view.read_property("a").await.is_err());
        assert_eq!(worker.visits.load(Relaxed), 4);
        peers.quiet().await;
    });
}

#[test]
fn a_refused_withdrawal_cannot_win_at_the_next_send_attempt() {
    use clinkz_wot_core::host_consumer::{AccessGate, CallAuthority, ClientAccess};

    let access = ClientAccess::default();
    let registration = AccessGate::default();
    let mut authority = CallAuthority {
        access: &access,
        registration: &registration,
        principal: None,
        stamp: None,
        deadline: None,
    };
    let permit = authority.authorize_send().unwrap();
    assert!(matches!(
        access.revoke_sends(),
        Err(CoreError::Backpressure(_))
    ));
    drop(permit);
    drop(authority.authorize_send().unwrap());
    let deadline = Instant::now();
    access.revoke_sends().unwrap();
    authority.deadline = Some(deadline);
    assert!(matches!(
        authority.authorize_send(),
        Err(CoreError::TimedOut(_))
    ));
    authority.deadline = Some(Instant::now() + Duration::from_secs(1));
    assert!(matches!(
        authority.authorize_send(),
        Err(CoreError::Security { .. })
    ));
    assert!(authority.disclose().is_ok());
}
