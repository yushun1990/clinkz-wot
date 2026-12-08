#![cfg(feature = "prepare")]

use clinkz_wot::{
    host::{
        ConsumeError, ConsumedThing, ConsumerLimits, ConsumerScope, HostConsumer, IndividualSource,
        PrepareError, ReadDeployment, ReadOutcome, ReadProvider, ReadSelection, ReadTarget,
        ReadWorkers,
    },
    planning::host_read::Refusal,
    td::{
        AbsoluteUri,
        individual::{InvalidIndividual, Location},
    },
};
use clinkz_wot_binding_http::{HttpReadProgram, HttpReadWorker};
use clinkz_wot_core::{
    CoreError, CoreResult, InteractionStatus, Operation, ResponseSelection,
    host_read::{NativePropertyRead, ReadCall, ReadContract, ReadFuture, WorkerStamp},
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

fn run<F: Future<Output = ()>>(test: impl FnOnce() -> F) {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            timeout(Duration::from_secs(12), test())
                .await
                .expect("Host integration stalled");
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

fn target() -> ReadTarget {
    ReadTarget::new(
        vec![
            clinkz_wot_binding_http::read_provider("http"),
            provider("udp"),
        ],
        ReadSelection::Unpinned,
    )
    .unwrap()
}

fn udp_worker(decoder: DecoderConfig) -> Arc<UdpReadWorker> {
    Arc::new(UdpReadWorker::current("127.0.0.1:0".parse().unwrap(), decoder).unwrap())
}

fn workers(http: Arc<HttpReadWorker>, udp: Arc<UdpReadWorker>) -> ReadWorkers {
    let mut workers = ReadWorkers::default();
    workers.add("http", http).unwrap();
    workers.add("udp", udp).unwrap();
    workers
}

fn deployment() -> ReadDeployment {
    ReadDeployment {
        target: target(),
        workers: workers(
            Arc::new(HttpReadWorker::current().unwrap()),
            udp_worker(DecoderConfig::default()),
        ),
    }
}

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
    let mut remaining = bytes.as_bytes();
    while !remaining.is_empty() {
        socket.writable().await.unwrap();
        match socket.try_write(remaining) {
            Ok(n) => remaining = &remaining[n..],
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
            Err(e) => panic!("peer write failed: {e}"),
        }
    }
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

fn spawn_read(thing: &ConsumedThing, property: &'static str) -> JoinHandle<ReadOutcome> {
    let thing = thing.clone();
    tokio::spawn(async move { thing.read(property).await.unwrap() })
}

fn tracked_read(
    thing: &ConsumedThing,
    property: &'static str,
) -> (JoinHandle<ReadOutcome>, Arc<AtomicUsize>) {
    let polls = Arc::new(AtomicUsize::new(0));
    let count = polls.clone();
    let thing = thing.clone();
    let task = tokio::spawn(async move {
        let mut read = std::pin::pin!(thing.read(property));
        poll_fn(|cx| {
            count.fetch_add(1, Relaxed);
            read.as_mut().poll(cx)
        })
        .await
        .unwrap()
    });
    (task, polls)
}

async fn parked(task: &JoinHandle<ReadOutcome>, polls: &AtomicUsize) {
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
    let result = task.await.unwrap();
    assert_eq!(result.result().unwrap().body(), values[0].as_bytes());
    assert_eq!(tcp_read(&socket, &mut [0]).await, 0);
    let task = spawn_read(thing, udp);
    udp_request(&peers.udp)
        .await
        .reply(&peers.udp, values[1].as_bytes())
        .await;
    assert_eq!(
        task.await.unwrap().result().unwrap().body(),
        values[1].as_bytes()
    );
}

#[test]
fn public_lookup_and_both_bindings_wake_parked_callers() {
    run(|| async {
        let peers = Peers::new().await;
        let host = HostConsumer::new().unwrap();
        let deployment = deployment();
        let mut td = description(&peers.http_url(), &peers.udp_url());
        td.as_object_mut().unwrap().remove("id");
        let source = serde_json::to_vec(&td).unwrap();
        let first = host
            .consume(IndividualSource::json(&source), &deployment, Some(ALIAS))
            .unwrap();
        let id = first.id().clone();
        drop(first);
        assert_eq!(host.list().unwrap()[0].as_ref(), ALIAS);
        let alice = host.client();
        let bob = host.client();
        let thing = alice.lookup(ALIAS).unwrap().unwrap();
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
        let result = read.await.unwrap();
        assert_eq!(result.result().unwrap().body(), b"41");
        assert_eq!(result.id(), &id);
        let thing = bob.lookup(ALIAS).unwrap().unwrap();
        let (read, polls) = tracked_read(&thing, "b");
        let packet = udp_request(&peers.udp).await;
        parked(&read, &polls).await;
        packet.reply(&peers.udp, b"73").await;
        assert_eq!(read.await.unwrap().result().unwrap().body(), b"73");

        alice.revoke().unwrap();
        assert!(matches!(
            alice.lookup(ALIAS),
            Err(CoreError::Security { .. })
        ));
        assert!(matches!(alice.list(), Err(CoreError::Security { .. })));
        assert!(matches!(
            host.consume(IndividualSource::json(&source), &deployment, Some(ALIAS)),
            Err(ConsumeError::Install(_))
        ));
        let removed = host.remove(ALIAS, &id).unwrap();
        assert!(
            !removed.is_drained(),
            "the caller still owns the original HTTP value"
        );
        drop(result);
        assert!(removed.is_drained());
        assert!(bob.lookup(ALIAS).unwrap().is_none());
        assert!(matches!(
            thing.read("b").await,
            Err(CoreError::StaleHandle(_))
        ));
    });
}

#[test]
fn effective_contexts_origin_response_scope_and_empty_name_agree_on_the_wire() {
    run(|| async {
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
        let udp = ReadProvider::new("udp", "linkedudp", CONVENTION, |form| {
            let (name, var) = form.document.effective_uri_variables().next().unwrap();
            assert_eq!(name, "unused");
            assert_eq!(var.facts().declared_type, Some("integer"));
            compile_read(form)
        });
        let deployment = ReadDeployment {
            target: ReadTarget::new(
                vec![clinkz_wot_binding_http::read_provider("http"), udp],
                ReadSelection::Unpinned,
            )
            .unwrap(),
            workers: workers(
                Arc::new(HttpReadWorker::current().unwrap()),
                udp_worker(DecoderConfig {
                    layout: Decoder::DisjointScratch,
                    ..DecoderConfig::default()
                }),
            ),
        };
        let host = HostConsumer::new().unwrap();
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
            let thing = host.consume(source, &deployment, None).unwrap();
            let task = spawn_read(&thing, "a");
            let peer = http_request(&peers.http, "POST /read HTTP/1.1\r\n").await;
            http_reply(&peer, 201, MEDIA, "3").await;
            let returned = task.await.unwrap();
            assert_eq!(
                returned.evidence().unwrap().response,
                Some(ResponseSelection::Additional(0))
            );
            assert_eq!(returned.result().unwrap().body(), b"3");
            assert_eq!(returned.result().unwrap().media(), MEDIA);
            let task = spawn_read(&thing, "");
            udp_request(&peers.udp).await.reply(&peers.udp, b"9").await;
            assert_eq!(task.await.unwrap().result().unwrap().body(), b"9");
            host.remove(ID, thing.id()).unwrap();
        }
    });
}

#[test]
fn invalid_or_unrealizable_affordances_refuse_the_complete_thing() {
    run(|| async {
        let peers = Peers::new().await;
        let deployment = deployment();
        let host = HostConsumer::new().unwrap();
        let clean = description(&peers.udp_url(), &peers.http_url());
        let mut td = clean.clone();
        td["properties"]["b"]["forms"] = json!([]);
        let bytes = serde_json::to_vec(&td).unwrap();
        let source = IndividualSource::json(&bytes);
        let Err(ConsumeError::Prepare(PrepareError::Invalid(error))) =
            host.consume(source, &deployment, None)
        else {
            panic!("expected shared individual validity refusal");
        };
        assert_eq!(error.location, Location::Property("b".into()));
        assert_eq!(error.reason, InvalidIndividual::MissingForms);
        assert!(
            matches!(deployment.target.inspect(source, 0).admission, Err(PrepareError::Invalid(e)) if e == error)
        );

        let unsupported = |td: &Value, location, operation| {
            let bytes = serde_json::to_vec(td).unwrap();
            assert!(
                matches!(host.consume(IndividualSource::json(&bytes), &deployment, None),
                Err(ConsumeError::Prepare(PrepareError::Uncovered { location: got, operation: Some(op), reason: Refusal::Unsupported, .. }))
                if got == location && op == operation)
            );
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
            deployment
                .target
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
        assert!(host.list().unwrap().is_empty());
        peers.quiet().await;
    });
}

#[test]
fn reports_are_optional_and_unused_forms_do_not_change_the_decision() {
    run(|| async {
        let peers = Peers::new().await;
        let host = HostConsumer::new().unwrap();
        let attempts = Arc::new(AtomicUsize::new(0));
        let count = attempts.clone();
        let deployment = ReadDeployment {
            target: ReadTarget::new(
                vec![
                    clinkz_wot_binding_http::read_provider("http"),
                    ReadProvider::new("udp", "linkedudp", CONVENTION, move |scope| {
                        count.fetch_add(1, Relaxed);
                        assert_eq!(scope.forms.forms().len(), 21);
                        compile_read(scope)
                    }),
                ],
                ReadSelection::Unpinned,
            )
            .unwrap(),
            workers: workers(
                Arc::new(HttpReadWorker::current().unwrap()),
                udp_worker(DecoderConfig::default()),
            ),
        };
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
        let report = deployment.target.inspect(source, 0);
        assert!(report.rows.is_empty() && report.incomplete && report.admission.is_ok());
        let report = deployment.target.inspect(source, 3);
        assert_eq!(report.rows.len(), 3);
        assert!(report.incomplete && report.admission.is_ok());
        assert_eq!(report.rows[2].outcome, Err(Refusal::Unsupported));
        attempts.store(0, Relaxed);
        let thing = host.consume(source, &deployment, None).unwrap();
        assert_eq!(attempts.load(Relaxed), 1);
        both(&thing, &peers, "a", "b", ["1", "2"]).await;

        td["properties"]["a"]["forms"][0]["href"] = json!("read");
        let bytes = serde_json::to_vec(&td).unwrap();
        assert!(
            matches!(deployment.target.prepare(IndividualSource::json(&bytes)),
            Err(PrepareError::Uncovered { location: Location::Property(name), reason: Refusal::DecisionLimit, form: Some(0), .. }) if name.as_ref() == "a")
        );
    });
}

#[test]
fn provider_preference_is_order_independent_and_never_guesses_peer_meaning() {
    run(|| async {
        let peers = Peers::new().await;
        let http = Arc::new(HttpReadWorker::current().unwrap());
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
                            clinkz_wot_core::host_read::context(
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
            ReadTarget::new(compilers, selection).unwrap()
        };
        let td = description(&peers.udp_url(), &peers.udp_url());
        let bytes = serde_json::to_vec(&td).unwrap();
        let source = IndividualSource::json(&bytes);
        let host = HostConsumer::new().unwrap();
        for reverse in [false, true] {
            let target = choose(ReadSelection::Prefer("preferred"), reverse, CONVENTION);
            let td = target.prepare(source).unwrap();
            let thing = host.scope().install(None, td, &registry).unwrap();
            let read_a = spawn_read(&thing, "a");
            udp_request(&peers.udp).await.reply(&peers.udp, b"5").await;
            let held_a = read_a.await.unwrap();
            assert_eq!(held_a.result().unwrap().body(), b"5");
            // Holding A's receive cell cannot occupy B's independent cell.
            let read_b = spawn_read(&thing, "b");
            udp_request(&peers.udp).await.reply(&peers.udp, b"6").await;
            assert_eq!(read_b.await.unwrap().result().unwrap().body(), b"6");
            drop(held_a);
            host.remove(ID, thing.id()).unwrap();
        }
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
        let target = ReadTarget::new(providers, ReadSelection::Unpinned).unwrap();
        let report = target.inspect(source, 8);
        assert!(report.admission.is_ok());
        assert_eq!(report.rows[1].outcome, Err(Refusal::Ambiguous));
        let thing = host
            .scope()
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
                    clinkz_wot_core::host_read::context(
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
    run(|| async {
        let peers = Peers::new().await;
        let host = HostConsumer::with_limits(ConsumerLimits {
            things: 1,
            candidates: 1,
            reads: 3,
        })
        .unwrap();
        let http = Arc::new(HttpReadWorker::current().unwrap());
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
        let deployment = ReadDeployment {
            target: target(),
            workers: workers(
                http.clone(),
                udp_worker(DecoderConfig {
                    media_bytes: 17,
                    ..DecoderConfig::default()
                }),
            ),
        };
        let count = Arc::strong_count(&http);
        let Err(ConsumeError::Install(refused)) = host.consume(source, &deployment, None) else {
            panic!("worker with a short label cell was admitted");
        };
        assert_eq!(refused.property.as_deref(), Some("b"));
        assert!(matches!(refused.error, CoreError::UnsupportedOperation(_)));
        assert_eq!(refused.definition.id(), Some(ID));
        assert_eq!(refused.definition.properties().len(), 2);
        assert!(host.lookup(ID).unwrap().is_none());
        assert!(host.list().unwrap().is_empty());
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
            .scope()
            .install(None, refused.definition, &bad_layout)
            .unwrap_err();
        assert_eq!(refused.property.as_deref(), Some("b"));
        let no_reactor = Arc::new(
            UdpReadWorker::without_reactor(
                "127.0.0.1:0".parse().unwrap(),
                DecoderConfig::default(),
            )
            .unwrap(),
        );
        let refused = host
            .scope()
            .install(None, refused.definition, &workers(http.clone(), no_reactor))
            .unwrap_err();
        assert_eq!(refused.property.as_deref(), Some("b"));
        assert!(host.list().unwrap().is_empty());
        peers.quiet().await;

        let definition = refused.definition;
        drop((deployment, bytes)); // static source and compiler are finished
        let installed = workers(http, udp_worker(DecoderConfig::default()));
        let thing = host
            .scope()
            .install(None, definition.clone(), &installed)
            .unwrap();
        both(&thing, &peers, "a", "b", ["1", "2"]).await;

        let read = spawn_read(&thing, "b");
        udp_request(&peers.udp).await.reply(&peers.udp, b"11").await;
        let held = read.await.unwrap();
        assert_eq!(held.result().unwrap().media(), LONG_MEDIA);

        let other = ConsumerScope::new().unwrap();
        let second = other.install(None, definition.clone(), &installed).unwrap();
        let pressure = second.read("b").await.unwrap();
        assert!(matches!(pressure.result(), Err(CoreError::Backpressure(_))));
        assert!(!pressure.evidence().unwrap().may_have_effect);
        peers.quiet().await;
        drop(held);
        both(&second, &peers, "a", "b", ["3", "4"]).await;

        let separate = workers(
            Arc::new(HttpReadWorker::current().unwrap()),
            udp_worker(DecoderConfig {
                layout: Decoder::DisjointScratch,
                ..DecoderConfig::default()
            }),
        );
        let third = ConsumerScope::new().unwrap();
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
    fn qualify(
        &self,
        worker: &LastWorker,
        contract: &ReadContract,
    ) -> CoreResult<Option<WorkerStamp>> {
        let ready = self.0.qualify(&worker.http, contract)?;
        // Linked qualification can reenter management. Invalidate the actual
        // first decoder after both native entries have individually qualified.
        if let Some(client) = worker.incumbent.lock().unwrap().take() {
            assert!(client.lookup(ID)?.is_some());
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
        contract: &'a ReadContract,
        call: &'a ReadCall<'_>,
    ) -> CoreResult<ReadFuture<'a>> {
        self.0.read(&worker.http, contract, call)
    }
}

#[test]
fn replacement_rechecks_all_dependencies_and_settles_pending_original_work() {
    run(|| async {
        let old = Peers::new().await;
        let next = Peers::new().await;
        let host = HostConsumer::with_limits(ConsumerLimits {
            things: 1,
            candidates: 1,
            reads: 3,
        })
        .unwrap();
        let initial = serde_json::to_vec(&description(&old.udp_url(), &old.http_url())).unwrap();
        let first = host
            .consume(IndividualSource::json(&initial), &deployment(), None)
            .unwrap();
        let initial_id = first.id().clone();

        let udp = udp_worker(DecoderConfig::default());
        let last = Arc::new(LastWorker {
            http: HttpReadWorker::current().unwrap(),
            earlier: udp.clone(),
            change: AtomicBool::new(true),
            incumbent: Mutex::new(Some(host.client())),
        });
        let mut workers = ReadWorkers::default();
        workers.add("udp", udp.clone()).unwrap();
        workers.add("late-http", last.clone()).unwrap();
        let deployment = ReadDeployment {
            target: ReadTarget::new(
                vec![
                    provider("udp"),
                    ReadProvider::new("late-http", "http", "wot-http-property", |f| {
                        clinkz_wot_binding_http::compile_read(f).map(LastHttp)
                    }),
                ],
                ReadSelection::Unpinned,
            )
            .unwrap(),
            workers,
        };
        let candidate =
            serde_json::to_vec(&description(&next.udp_url(), &next.http_url())).unwrap();
        let baseline = Arc::strong_count(&last);
        let Err(ConsumeError::Install(refused)) = host.replace(
            ID,
            &initial_id,
            IndividualSource::json(&candidate),
            &deployment,
        ) else {
            panic!("candidate with changed decoder was committed");
        };
        assert_eq!(refused.property.as_deref(), Some("a"));
        assert_eq!(Arc::strong_count(&last), baseline);
        assert_eq!(refused.definition.properties().len(), 2);
        assert_eq!(host.list().unwrap().len(), 1);
        next.quiet().await;
        let incumbent = host.lookup(ID).unwrap().unwrap();
        assert_eq!(incumbent.id(), &initial_id);
        both(&incumbent, &old, "b", "a", ["31", "32"]).await;

        let original = spawn_read(&first, "b");
        let ongoing = http_request(&old.http, "GET /read HTTP/1.1\r\n").await;
        last.change.store(false, Relaxed);
        udp.set_decoder(DecoderConfig::default()).unwrap();
        let successor = host
            .scope()
            .replace(ID, &initial_id, refused.definition, &deployment.workers)
            .unwrap();
        assert_ne!(successor.id(), &initial_id);
        assert!(matches!(
            host.remove(ID, &initial_id),
            Err(CoreError::StaleHandle(_))
        ));
        assert!(matches!(
            first.read("a").await,
            Err(CoreError::StaleHandle(_))
        ));
        drop(successor);
        both(
            &host.lookup(ID).unwrap().unwrap(),
            &next,
            "b",
            "a",
            ["71", "72"],
        )
        .await;
        assert!(!original.is_finished());
        http_reply(&ongoing, 200, MEDIA, "33").await;
        let settled = original.await.unwrap();
        assert_eq!(settled.id(), &initial_id);
        assert!(matches!(settled.result(), Err(CoreError::StaleHandle(_))));
        assert!(settled.evidence().is_none());
        assert_eq!(tcp_read(&ongoing, &mut [0]).await, 0);
    });
}

#[test]
fn silent_peers_time_out_and_abandoned_waiters_release_original_sockets() {
    run(|| async {
        let peers = Peers::new().await;
        let local = RawUdp::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let udp = Arc::new(UdpReadWorker::current(local, DecoderConfig::default()).unwrap());
        let deployment = ReadDeployment {
            target: target(),
            workers: workers(Arc::new(HttpReadWorker::current().unwrap()), udp),
        };
        let host = HostConsumer::new().unwrap();
        let bytes = serde_json::to_vec(&description(&peers.http_url(), &peers.udp_url())).unwrap();
        let thing = host
            .consume(IndividualSource::json(&bytes), &deployment, None)
            .unwrap();

        for property in ["a", "b"] {
            let view = thing.clone();
            let timed = tokio::spawn(async move {
                view.read_until(property, Instant::now() + Duration::from_millis(200))
                    .await
                    .unwrap()
            });
            let http = if property == "a" {
                Some(http_request(&peers.http, "GET /read HTTP/1.1\r\n").await)
            } else {
                udp_request(&peers.udp).await;
                None
            };
            let outcome = timed.await.unwrap();
            assert!(matches!(outcome.result(), Err(CoreError::TimedOut(_))));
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

        let successor = host
            .replace(ID, thing.id(), IndividualSource::json(&bytes), &deployment)
            .unwrap();
        let pending = spawn_read(&successor, "b");
        let current = udp_request(&peers.udp).await;
        assert_eq!(current.addr, original.addr);
        assert_ne!(current.nonce, original.nonce);
        original.reply(&peers.udp, b"1").await;
        sleep(PAUSE).await;
        assert!(!pending.is_finished());
        current.reply(&peers.udp, b"2").await;
        assert_eq!(pending.await.unwrap().result().unwrap().body(), b"2");
        both(
            &host.lookup(ID).unwrap().unwrap(),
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
    run(|| async {
        let peers = Peers::new().await;
        let peer = RawUdp::bind("127.0.0.1:0").unwrap();
        peer.set_nonblocking(true).unwrap();
        let url = format!("linkedudp://{}/read", peer.local_addr().unwrap());
        let udp = UdpReadWorker::current("127.0.0.1:0".parse().unwrap(), DecoderConfig::default())
            .unwrap()
            .before_receive(move || {
                let mut bytes = [0; 256];
                let (n, addr) = peer.recv_from(&mut bytes).unwrap();
                assert_eq!(&bytes[8..n], b"READ /read\n");
                bytes[8] = b'7';
                peer.send_to(&bytes[..9], addr).unwrap();
            });
        let deployment = ReadDeployment {
            target: target(),
            workers: workers(Arc::new(HttpReadWorker::current().unwrap()), Arc::new(udp)),
        };
        let bytes = serde_json::to_vec(&description(&peers.http_url(), &url)).unwrap();
        let host = HostConsumer::new().unwrap();
        let thing = host
            .consume(IndividualSource::json(&bytes), &deployment, None)
            .unwrap();
        let result = thing.read("b").await.unwrap();
        assert_eq!(result.status(), Some(InteractionStatus::Ok));
        assert_eq!(result.result().unwrap().body(), b"7");
    });
}

#[test]
fn held_result_keeps_its_scope_slot_across_replacement() {
    run(|| async {
        let old = Peers::new().await;
        let new = Peers::new().await;
        let host = HostConsumer::with_limits(ConsumerLimits {
            reads: 1,
            ..ConsumerLimits::default()
        })
        .unwrap();
        let source = serde_json::to_vec(&description(&old.http_url(), &old.udp_url())).unwrap();
        let first = host
            .consume(IndividualSource::json(&source), &deployment(), None)
            .unwrap();
        let read = spawn_read(&first, "b");
        udp_request(&old.udp).await.reply(&old.udp, b"1").await;
        let held = read.await.unwrap();

        let source = serde_json::to_vec(&description(&new.http_url(), &new.udp_url())).unwrap();
        let current = host
            .replace(
                ID,
                first.id(),
                IndividualSource::json(&source),
                &deployment(),
            )
            .unwrap();
        assert_eq!(held.result().unwrap().body(), b"1");
        assert!(matches!(
            current.read("a").await,
            Err(CoreError::Backpressure(_))
        ));
        new.quiet().await;
        drop(held);

        let a = current.clone();
        let b = current.clone();
        let a = tokio::spawn(async move { a.read("a").await });
        let b = tokio::spawn(async move { b.read("a").await });
        let socket = http_request(&new.http, "GET /read HTTP/1.1\r\n").await;
        http_reply(&socket, 200, MEDIA, "2").await;
        match (a.await.unwrap(), b.await.unwrap()) {
            (Ok(outcome), Err(CoreError::Backpressure(_)))
            | (Err(CoreError::Backpressure(_)), Ok(outcome)) => {
                assert_eq!(outcome.result().unwrap().body(), b"2");
                assert_eq!(outcome.id(), current.id());
            }
            other => panic!("the two callers did not share the last scope slot: {other:?}"),
        }
        new.quiet().await;
    });
}

#[test]
fn a_timer_clock_change_cannot_establish_elapsed_read_time() {
    run(|| async {
        let peers = Peers::new().await;
        let host = HostConsumer::new().unwrap();
        let source = serde_json::to_vec(&description(&peers.http_url(), &peers.udp_url())).unwrap();
        let thing = host
            .consume(IndividualSource::json(&source), &deployment(), None)
            .unwrap();
        let timed = tokio::spawn(async move {
            thing
                .read_until("a", Instant::now() + Duration::from_secs(5))
                .await
                .unwrap()
        });
        let started = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
        tokio::time::pause();
        tokio::time::advance(Duration::from_secs(6)).await;
        let settled = timed.await.unwrap();
        tokio::time::resume();
        assert!(matches!(
            settled.result(),
            Err(CoreError::InternalInvariant(_))
        ));
        assert!(settled.evidence().unwrap().may_have_effect);
        assert_eq!(tcp_read(&started, &mut [0]).await, 0);
    });
}
