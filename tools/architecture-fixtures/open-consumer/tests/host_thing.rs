#![cfg(feature = "prepare")]

use clinkz_wot::{
    host::{
        ConsumeError, ConsumedThing, ConsumerLimits, ConsumerScope, HostConsumer, IndividualSource,
        PrepareError, ReadDeployment, ReadOutcome, ReadProvider, ReadSelection, ReadTarget,
        ReadWorkers, RemovedThing, TokioDriver,
    },
    planning::host_read::Refusal,
    td::{
        AbsoluteUri,
        individual::{BasicViolation, InvalidIndividual, Location},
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

fn new_driver() -> TokioDriver {
    TokioDriver::try_from(
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap(),
    )
    .unwrap()
}

fn run<F: Future<Output = ()>>(test: impl FnOnce(TokioDriver) -> F) {
    let driver = new_driver();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let supervised = {
                let _entered = driver.handle().enter();
                timeout(Duration::from_secs(12), test(driver.clone()))
            };
            supervised.await.expect("Host integration stalled");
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

fn udp_worker(driver: &TokioDriver, decoder: DecoderConfig) -> Arc<UdpReadWorker> {
    Arc::new(UdpReadWorker::new(driver.clone(), "127.0.0.1:0".parse().unwrap(), decoder).unwrap())
}

fn workers(http: Arc<HttpReadWorker>, udp: Arc<UdpReadWorker>) -> ReadWorkers {
    let mut workers = ReadWorkers::default();
    workers.add("http", http).unwrap();
    workers.add("udp", udp).unwrap();
    workers
}

fn deployment(driver: &TokioDriver) -> ReadDeployment {
    ReadDeployment {
        target: target(),
        workers: workers(
            Arc::new(HttpReadWorker::new(driver.clone()).unwrap()),
            udp_worker(driver, DecoderConfig::default()),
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
    run(|driver| async move {
        let peers = Peers::new().await;
        let host = HostConsumer::new(driver.clone()).unwrap();
        let deployment = deployment(&driver);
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
    run(|driver| async move {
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
                Arc::new(HttpReadWorker::new(driver.clone()).unwrap()),
                udp_worker(
                    &driver,
                    DecoderConfig {
                        layout: Decoder::DisjointScratch,
                        ..DecoderConfig::default()
                    },
                ),
            ),
        };
        let host = HostConsumer::new(driver.clone()).unwrap();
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
    run(|driver| async move {
        let peers = Peers::new().await;
        let deployment = deployment(&driver);
        let host = HostConsumer::new(driver.clone()).unwrap();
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
    run(|driver| async move {
        let peers = Peers::new().await;
        let host = HostConsumer::new(driver.clone()).unwrap();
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
                Arc::new(HttpReadWorker::new(driver.clone()).unwrap()),
                udp_worker(&driver, DecoderConfig::default()),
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
    run(|driver| async move {
        let peers = Peers::new().await;
        let http = Arc::new(HttpReadWorker::new(driver.clone()).unwrap());
        let a = udp_worker(&driver, DecoderConfig::default());
        let b = udp_worker(&driver, DecoderConfig::default());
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
        let host = HostConsumer::new(driver.clone()).unwrap();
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
    run(|driver| async move {
        let peers = Peers::new().await;
        let host = HostConsumer::with_limits(
            driver.clone(),
            ConsumerLimits {
                things: 1,
                candidates: 1,
                reads: 3,
            },
        )
        .unwrap();
        let http = Arc::new(HttpReadWorker::new(driver.clone()).unwrap());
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
                udp_worker(
                    &driver,
                    DecoderConfig {
                        media_bytes: 17,
                        ..DecoderConfig::default()
                    },
                ),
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
            udp_worker(
                &driver,
                DecoderConfig {
                    layout: Decoder::SameExclusiveCell,
                    ..DecoderConfig::default()
                },
            ),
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
        let installed = workers(http, udp_worker(&driver, DecoderConfig::default()));
        let thing = host
            .scope()
            .install(None, definition.clone(), &installed)
            .unwrap();
        both(&thing, &peers, "a", "b", ["1", "2"]).await;

        let read = spawn_read(&thing, "b");
        udp_request(&peers.udp).await.reply(&peers.udp, b"11").await;
        let held = read.await.unwrap();
        assert_eq!(held.result().unwrap().media(), LONG_MEDIA);

        let other = ConsumerScope::new(driver.clone()).unwrap();
        let second = other.install(None, definition.clone(), &installed).unwrap();
        let pressure = second.read("b").await.unwrap();
        assert!(matches!(pressure.result(), Err(CoreError::Backpressure(_))));
        assert!(!pressure.evidence().unwrap().may_have_effect);
        peers.quiet().await;
        drop(held);
        both(&second, &peers, "a", "b", ["3", "4"]).await;

        let separate = workers(
            Arc::new(HttpReadWorker::new(driver.clone()).unwrap()),
            udp_worker(
                &driver,
                DecoderConfig {
                    layout: Decoder::DisjointScratch,
                    ..DecoderConfig::default()
                },
            ),
        );
        let third = ConsumerScope::new(driver.clone()).unwrap();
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
    run(|driver| async move {
        let old = Peers::new().await;
        let next = Peers::new().await;
        let host = HostConsumer::with_limits(
            driver.clone(),
            ConsumerLimits {
                things: 1,
                candidates: 1,
                reads: 3,
            },
        )
        .unwrap();
        let initial = serde_json::to_vec(&description(&old.udp_url(), &old.http_url())).unwrap();
        let first = host
            .consume(IndividualSource::json(&initial), &deployment(&driver), None)
            .unwrap();
        let initial_id = first.id().clone();

        let udp = udp_worker(&driver, DecoderConfig::default());
        let last = Arc::new(LastWorker {
            http: HttpReadWorker::new(driver.clone()).unwrap(),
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
    run(|driver| async move {
        let peers = Peers::new().await;
        let local = RawUdp::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let udp =
            Arc::new(UdpReadWorker::new(driver.clone(), local, DecoderConfig::default()).unwrap());
        let deployment = ReadDeployment {
            target: target(),
            workers: workers(Arc::new(HttpReadWorker::new(driver.clone()).unwrap()), udp),
        };
        let host = HostConsumer::new(driver.clone()).unwrap();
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
    run(|driver| async move {
        let peers = Peers::new().await;
        let peer = RawUdp::bind("127.0.0.1:0").unwrap();
        peer.set_nonblocking(true).unwrap();
        let url = format!("linkedudp://{}/read", peer.local_addr().unwrap());
        let udp = UdpReadWorker::new(
            driver.clone(),
            "127.0.0.1:0".parse().unwrap(),
            DecoderConfig::default(),
        )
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
            workers: workers(
                Arc::new(HttpReadWorker::new(driver.clone()).unwrap()),
                Arc::new(udp),
            ),
        };
        let bytes = serde_json::to_vec(&description(&peers.http_url(), &url)).unwrap();
        let host = HostConsumer::new(driver.clone()).unwrap();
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
    run(|driver| async move {
        let old = Peers::new().await;
        let new = Peers::new().await;
        let host = HostConsumer::with_limits(
            driver.clone(),
            ConsumerLimits {
                reads: 1,
                ..ConsumerLimits::default()
            },
        )
        .unwrap();
        let source = serde_json::to_vec(&description(&old.http_url(), &old.udp_url())).unwrap();
        let first = host
            .consume(IndividualSource::json(&source), &deployment(&driver), None)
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
                &deployment(&driver),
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
fn the_read_timer_follows_its_retained_clock_when_the_caller_clock_leads_or_lags() {
    run(|driver| async move {
        let peers = Peers::new().await;
        // The timer owner is independent of the caller reactor and the
        // worker's reactor. The installed scope keeps it driven.
        let timer = new_driver();
        let host = HostConsumer::new(timer.clone()).unwrap();
        drop(timer);
        let source = serde_json::to_vec(&description(&peers.http_url(), &peers.udp_url())).unwrap();
        let thing = host
            .consume(IndividualSource::json(&source), &deployment(&driver), None)
            .unwrap();
        for leading in [true, false] {
            let view = thing.clone();
            let end = Instant::now() + Duration::from_millis(400);
            let timed = tokio::spawn(async move {
                let out = view.read_until("a", end).await.unwrap();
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
            assert!(matches!(settled.result(), Err(CoreError::TimedOut(_))));
            assert!(settled.evidence().unwrap().may_have_effect);
            assert_eq!(tcp_read(&original, &mut [0]).await, 0);
        }
    });
}

#[test]
fn inadmissible_absolute_scheme_and_invalid_document_keep_distinct_locations() {
    run(|driver| async move {
        let peers = Peers::new().await;
        let host = HostConsumer::new(driver.clone()).unwrap();
        let deployment = deployment(&driver);
        let mut td = description(&peers.http_url(), &peers.udp_url());
        let long_coap = json!({"href": format!("coap://127.0.0.1/{}", "x".repeat(3000))});
        td["properties"]["a"]["forms"]
            .as_array_mut()
            .unwrap()
            .insert(0, long_coap);
        let bytes = serde_json::to_vec(&td).unwrap();
        let thing = host
            .consume(IndividualSource::json(&bytes), &deployment, None)
            .unwrap();
        both(&thing, &peers, "a", "b", ["41", "72"]).await;
        host.remove(ID, thing.id()).unwrap();

        td["properties"]["b"]["forms"][0]["op"] = json!("invokeaction");
        let bytes = serde_json::to_vec(&td).unwrap();
        let source = IndividualSource::json(&bytes);
        let Err(ConsumeError::Prepare(PrepareError::Invalid(error))) =
            host.consume(source, &deployment, None)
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
            matches!(deployment.target.inspect(source, 0).admission, Err(PrepareError::Invalid(e)) if e == error)
        );

        td.as_object_mut().unwrap().remove("properties");
        let empty = serde_json::to_vec(&td).unwrap();
        host.consume(IndividualSource::json(&empty), &deployment, None)
            .unwrap();
        td["@context"] = json!("https://example.org/inventory");
        let invalid = serde_json::to_vec(&td).unwrap();
        assert!(
            matches!(deployment.target.prepare(IndividualSource::json(&invalid)),
            Err(PrepareError::Invalid(error)) if error.location == Location::Thing && error.reason == InvalidIndividual::RootContext)
        );
        peers.quiet().await;
    });
}

#[test]
fn changing_a_public_id_requires_an_explicit_alias() {
    run(|driver| async move {
        let peers = Peers::new().await;
        let host = HostConsumer::new(driver.clone()).unwrap();
        let deployment = deployment(&driver);
        let mut td = description(&peers.http_url(), &peers.udp_url());
        let initial = serde_json::to_vec(&td).unwrap();
        let by_id = host
            .consume(IndividualSource::json(&initial), &deployment, None)
            .unwrap();

        td["id"] = json!("urn:example:successor");
        let candidate = serde_json::to_vec(&td).unwrap();
        let source = IndividualSource::json(&candidate);
        let Err(ConsumeError::Install(refused)) = host.replace(ID, by_id.id(), source, &deployment)
        else {
            panic!("replacement changed an ID-addressed admission's public ID");
        };
        assert_eq!(refused.definition.id(), Some("urn:example:successor"));
        assert_eq!(host.lookup(ID).unwrap().unwrap().id(), by_id.id());
        assert!(host.lookup("urn:example:successor").unwrap().is_none());
        peers.quiet().await;

        let alias = host
            .consume(IndividualSource::json(&initial), &deployment, Some(ALIAS))
            .unwrap();
        let next = host
            .scope()
            .replace(ALIAS, alias.id(), refused.definition, &deployment.workers)
            .unwrap();
        assert_ne!(alias.id(), next.id());
        both(
            &host.lookup(ALIAS).unwrap().unwrap(),
            &peers,
            "a",
            "b",
            ["1", "2"],
        )
        .await;
    });
}

#[test]
fn actual_reactors_remain_live_after_the_application_releases_its_leases() {
    let stalled = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let rejected = TokioDriver::try_from(stalled);
    assert!(rejected.is_err());
    drop(rejected);

    run(|timer| async move {
        let peers = Peers::new().await;
        let io = new_driver();
        let deployment = deployment(&io);
        let host = HostConsumer::new(timer).unwrap();
        let bytes = serde_json::to_vec(&description(&peers.http_url(), &peers.udp_url())).unwrap();
        let first = host
            .consume(IndividualSource::json(&bytes), &deployment, None)
            .unwrap();
        drop((deployment, first, io));
        let thing = host.lookup(ID).unwrap().unwrap();
        let (read, polls) = tracked_read(&thing, "a");
        let http = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
        parked(&read, &polls).await;
        http_reply(&http, 200, MEDIA, "4").await;
        assert_eq!(read.await.unwrap().result().unwrap().body(), b"4");

        let (read, polls) = tracked_read(&thing, "b");
        let request = udp_request(&peers.udp).await;
        parked(&read, &polls).await;
        request.reply(&peers.udp, b"5").await;
        assert_eq!(read.await.unwrap().result().unwrap().body(), b"5");
    });
}

struct CheckedHttp(HttpReadProgram);

struct HttpParticipation {
    http: Arc<HttpReadWorker>,
    on_check: Option<Box<dyn Fn() + Send + Sync>>,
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

    fn qualify(
        &self,
        worker: &Self::Worker,
        contract: &ReadContract,
    ) -> CoreResult<Option<WorkerStamp>> {
        let result = self.0.qualify(&worker.http, contract)?;
        if let Some(check) = &worker.on_check {
            check();
        }
        Ok(result)
    }

    fn read<'a>(
        &'a self,
        worker: &'a Self::Worker,
        contract: &'a ReadContract,
        call: &'a ReadCall<'_>,
    ) -> CoreResult<ReadFuture<'a>> {
        self.0.read(&worker.http, contract, call)
    }
}

fn http_participation_target() -> ReadTarget {
    ReadTarget::new(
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
    run(|driver| async move {
        let peers = Peers::new().await;
        let scope = ConsumerScope::new(driver.clone()).unwrap();
        let http = Arc::new(HttpReadWorker::new(driver.clone()).unwrap());
        let monitor = Arc::new(Mutex::new(None::<RemovedThing>));
        let active = Arc::new(AtomicUsize::new(2));
        let worker_set = |on_release: Box<dyn FnOnce() + Send + Sync>| {
            let mut workers = ReadWorkers::default();
            workers
                .add(
                    "http",
                    Arc::new(HttpParticipation {
                        http: http.clone(),
                        on_check: None,
                        on_release: Some(on_release),
                    }),
                )
                .unwrap();
            workers
                .add("udp", udp_worker(&driver, DecoderConfig::default()))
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
        let retired = scope.remove(ID, first.id()).unwrap();
        assert!(!retired.is_drained());
        *monitor.lock().unwrap() = Some(retired);
        pending.abort();
        assert!(pending.await.unwrap_err().is_cancelled());
        assert_eq!(tcp_read(&original, &mut [0]).await, 0);
        assert!(monitor.lock().unwrap().as_ref().unwrap().is_drained());
        assert_eq!(active.load(Relaxed), 1);
        both(&sibling, &peers, "a", "b", ["3", "4"]).await;
        assert!(scope.remove(ALIAS, sibling.id()).unwrap().is_drained());
        assert_eq!(active.load(Relaxed), 0);
    });
}

#[test]
fn candidate_capacity_counts_installation_and_releases_for_retry() {
    run(|driver| async move {
        let peers = Peers::new().await;
        let scope = ConsumerScope::with_limits(
            driver.clone(),
            ConsumerLimits {
                candidates: 1,
                ..ConsumerLimits::default()
            },
        )
        .unwrap();
        let mut workers = ReadWorkers::default();
        let (entered, check) = std::sync::mpsc::channel();
        let (resume, wait) = std::sync::mpsc::channel();
        let wait = Mutex::new(Some(wait));
        workers
            .add(
                "http",
                Arc::new(HttpParticipation {
                    http: Arc::new(HttpReadWorker::new(driver.clone()).unwrap()),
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
            .add("udp", udp_worker(&driver, DecoderConfig::default()))
            .unwrap();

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
fn http_body_and_wire_limits_are_distinct_and_keep_the_mapped_failure() {
    run(|driver| async move {
        use clinkz_wot_binding_http::{DEFAULT_READ_BODY_BYTES, MAX_READ_BODY_BYTES};
        let peers = Peers::new().await;
        let host = HostConsumer::new(driver.clone()).unwrap();
        let mut td = description(&peers.http_url(), &peers.udp_url());
        td["@context"] = json!([STD_CONTEXT, {"h":"http://www.w3.org/2011/http#"}]);
        td["properties"]["a"]["type"] = json!("string");
        td["properties"]["a"]["forms"][0]["additionalResponses"] =
            json!([{"h:statusCodeValue":422}]);
        let bytes = serde_json::to_vec(&td).unwrap();
        let definition = target().prepare(IndividualSource::json(&bytes)).unwrap();

        let small = 4096;
        let actual = workers(
            Arc::new(HttpReadWorker::with_body_limit(driver.clone(), small).unwrap()),
            udp_worker(&driver, DecoderConfig::default()),
        );
        let thing = host
            .scope()
            .install(None, definition.clone(), &actual)
            .unwrap();
        let response = format!("\"{}\"", "x".repeat(small - 1));
        assert_eq!(response.len(), small + 1);
        for framing in [Framing::Length, Framing::Chunks, Framing::Eof] {
            let read = spawn_read(&thing, "a");
            let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
            let wire = http_wire(422, response.as_bytes(), framing, 0);
            let _ = write_http(&socket, &wire).await;
            drop(socket);
            let outcome = read.await.unwrap();
            assert_eq!(
                outcome.result().unwrap_err().context().cause_code(),
                Some(608)
            );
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
        let outcome = read.await.unwrap();
        assert_eq!(
            outcome.result().unwrap_err().context().cause_code(),
            Some(611)
        );
        assert_eq!(
            outcome.evidence().unwrap().response,
            Some(ResponseSelection::Primary)
        );

        let larger = deployment(&driver);
        let thing = host
            .scope()
            .replace(ID, thing.id(), definition.clone(), &larger.workers)
            .unwrap();
        let response = format!("\"{}\"", "x".repeat(DEFAULT_READ_BODY_BYTES - 2));
        for framing in [Framing::Length, Framing::Chunks, Framing::Eof] {
            let read = spawn_read(&thing, "a");
            let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
            let wire = http_wire(200, response.as_bytes(), framing, 0);
            assert!(wire.len() > 32768);
            write_http(&socket, &wire).await.unwrap();
            drop(socket);
            let outcome = read.await.unwrap();
            assert_eq!(outcome.result().unwrap().body(), response.as_bytes());
        }

        assert!(HttpReadWorker::with_body_limit(driver.clone(), 0).is_err());
        assert!(HttpReadWorker::with_body_limit(driver.clone(), MAX_READ_BODY_BYTES + 1).is_err());
        let largest = workers(
            Arc::new(HttpReadWorker::with_body_limit(driver.clone(), MAX_READ_BODY_BYTES).unwrap()),
            udp_worker(&driver, DecoderConfig::default()),
        );
        let thing = host
            .scope()
            .replace(ID, thing.id(), definition, &largest)
            .unwrap();
        let response = format!("\"{}\"", "x".repeat(MAX_READ_BODY_BYTES - 2));
        let read = spawn_read(&thing, "a");
        let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
        let wire = http_wire(200, response.as_bytes(), Framing::Length, 0);
        write_http(&socket, &wire).await.unwrap();
        drop(socket);
        let outcome = read.await.unwrap();
        assert_eq!(outcome.result().unwrap().body(), response.as_bytes());
    });
}

#[test]
fn actual_http_policy_refuses_a_known_impossible_value_and_accepts_its_neighbor() {
    run(|driver| async move {
        let peers = Peers::new().await;
        let host = HostConsumer::new(driver.clone()).unwrap();
        let small = workers(
            Arc::new(HttpReadWorker::with_body_limit(driver.clone(), 4096).unwrap()),
            udp_worker(&driver, DecoderConfig::default()),
        );
        let larger = deployment(&driver);
        let mut td = description(&peers.http_url(), &peers.udp_url());
        let target = target();
        td["properties"]["a"] = json!({
            "type": "object", "readOnly": true, "required": ["n", "s"],
            "properties": {
                "n": {"type": "integer", "minimum": 1234, "maximum": 1234},
                "s": {"type": "string", "minLength": 4080}
            },
            "forms": [{"href": peers.http_url()}],
        });
        let bytes = serde_json::to_vec(&td).unwrap();
        let definition = target.prepare(IndividualSource::json(&bytes)).unwrap();
        let refused = host.scope().install(None, definition, &small).unwrap_err();
        assert_eq!(refused.property.as_deref(), Some("a"));
        assert!(matches!(refused.error, CoreError::UnsupportedOperation(_)));
        assert!(host.lookup(ID).unwrap().is_none());
        peers.quiet().await;

        td["properties"]["a"]["properties"]["s"]["minLength"] = json!(4079);
        let neighbor = serde_json::to_vec(&td).unwrap();
        let neighbor = target.prepare(IndividualSource::json(&neighbor)).unwrap();
        let fitting = host.scope().install(None, neighbor, &small).unwrap();
        let value = format!("{{\"n\":1234,\"s\":\"{}\"}}", "x".repeat(4079));
        assert_eq!(value.len(), 4096);
        both(&fitting, &peers, "a", "b", [&value, "9"]).await;

        let fitting = host
            .scope()
            .replace(ID, fitting.id(), refused.definition, &larger.workers)
            .unwrap();
        let value = format!("{{\"n\":1234,\"s\":\"{}\"}}", "x".repeat(4080));
        assert_eq!(value.len(), 4097);
        both(&fitting, &peers, "a", "b", [&value, "10"]).await;
    });
}
