use super::*;
use clinkz_wot::host::{
    ActionFailure, ActionProvider, ActionResponse::*, ControlResult, Invocation, Terminal,
};
use clinkz_wot_core::host_consumer::ThingDefinition;
use independent_open_consumer::async_action::{Hold, Worker, compile};

const JOB: &str = "calibrate";
const PROVIDER: &str = "jobs";

fn description(peers: &Peers) -> Value {
    let form = |path| {
        json!({
            "href": format!("linkedudp://{}/{path}", peers.udp.local_addr().unwrap()),
            "subprotocol": "fixture-job", "contentType": "text/plain"
        })
    };
    let mut query = form("query");
    query["op"] = json!("queryaction");
    let mut cancel = form("cancel");
    cancel["op"] = json!("cancelaction");
    json!({
        "@context": STD_CONTEXT, "title":"Pump", "id":ID,
        "securityDefinitions":{"anon":{"scheme":"nosec"}}, "security":"anon",
        "properties":{"pressure":{"type":"integer","readOnly":true,"forms":[{"href":peers.http_url()}]}},
        "actions": {JOB:{
            "input":{"type":"integer","minimum":1,"maximum":4},
            "output":{"type":"integer","minimum":10,"exclusiveMaximum":50},
            "forms":[form("invoke"), query, cancel]
        }}
    })
}

fn worker(peers: &Peers) -> Worker {
    Worker::new(peers.udp.local_addr().unwrap()).unwrap()
}

fn integrated(jobs: Arc<Worker>) -> Servient {
    Servient::new()
        .with_binding(clinkz_wot_binding_http::client().unwrap())
        .unwrap()
        .with_binding(ConsumerBinding::action(PROVIDER, compile, jobs))
        .unwrap()
}

fn offline(peers: &Peers) -> ThingDefinition {
    let bytes = serde_json::to_vec(&description(peers)).unwrap();
    std::thread::spawn(move || {
        assert!(tokio::runtime::Handle::try_current().is_err());
        ConsumerTarget::new(
            vec![clinkz_wot_binding_http::read_provider("http")],
            ReadSelection::Unpinned,
        )
        .unwrap()
        .with_action_provider(ActionProvider::new(PROVIDER, compile))
        .unwrap()
        .prepare(IndividualSource::json(&bytes))
        .unwrap()
    })
    .join()
    .unwrap()
}

fn facilities(worker: Arc<Worker>) -> ConsumerWorkers {
    let mut workers = ConsumerWorkers::default();
    workers
        .add("http", Arc::new(HttpReadWorker::new().unwrap()))
        .unwrap();
    workers.add(PROVIDER, worker).unwrap();
    workers
}

async fn consume(host: &Servient, peers: &Peers) -> ConsumedThing {
    let source = serde_json::to_vec(&description(peers)).unwrap();
    host.consume(IndividualSource::json(&source)).await.unwrap()
}

struct Packet {
    key: [u8; 16],
    addr: SocketAddr,
}

impl Packet {
    fn token(&self) -> u64 {
        u64::from_be_bytes(self.key[8..].try_into().unwrap())
    }

    async fn reply(&self, peers: &Peers, body: &[u8]) {
        let bytes = [self.key.as_slice(), body].concat();
        peers.udp.send_to(&bytes, self.addr).await.unwrap();
    }
}

async fn packet(peers: &Peers, command: &[u8], token: Option<u64>) -> Packet {
    let mut buf = [0; 64];
    let (n, addr) = peers.udp.recv_from(&mut buf).await.unwrap();
    assert_eq!(&buf[16..n], command);
    let packet = Packet {
        key: buf[..16].try_into().unwrap(),
        addr,
    };
    if let Some(expected) = token {
        assert_eq!(packet.token(), expected);
    }
    packet
}

async fn invoke(view: &ConsumedThing, peers: &Peers) -> (Arc<Invocation>, u64) {
    let thing = view.clone();
    let task = tokio::spawn(async move { thing.invoke_action(JOB, 3).await });
    let request = packet(peers, b"INVOKE 3", None).await;
    request.reply(peers, b"ACCEPT").await;
    let invocation = task.await.unwrap().unwrap();
    assert_eq!(invocation.id().registration(), view.id());
    (Arc::new(invocation), request.token())
}

type ControlTask = JoinHandle<Result<ControlResult, ActionFailure>>;
fn query(job: &Arc<Invocation>) -> ControlTask {
    let job = job.clone();
    tokio::spawn(async move { job.query().await })
}
fn cancel(job: &Arc<Invocation>) -> ControlTask {
    let job = job.clone();
    tokio::spawn(async move { job.cancel().await })
}

async fn pressure(thing: &ConsumedThing, peers: &Peers) -> PropertyValue {
    let task = spawn_read(thing, "pressure");
    let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
    http_reply(&socket, 200, MEDIA, "44").await;
    let value = task.await.unwrap().unwrap();
    assert_eq!(value.body(), b"44");
    value
}

#[test]
fn one_offline_assignment_one_commit_and_one_physical_drain() {
    run(async {
        let peers = Peers::new().await;
        let scope = ConsumerScope::with_limits(ConsumerLimits {
            reads: 1,
            invocations: 1,
            controls_per_kind: 1,
            ..ConsumerLimits::default()
        });
        let definition = offline(&peers);
        assert_eq!(definition.actions().len(), 1);
        assert_eq!(definition.properties().len(), 1);
        let incompatible = facilities(Arc::new(worker(&peers).single_control_socket()));
        let error = scope.install(None, definition, &incompatible).unwrap_err();
        assert_eq!(error.location, Some(InstallLocation::Action(JOB.into())));
        assert!(scope.list().unwrap().is_empty());
        peers.quiet().await;

        let jobs = Arc::new(worker(&peers));
        let old = scope
            .install(None, error.definition, &facilities(jobs.clone()))
            .unwrap();
        let rejected = scope
            .replace_if_current(&old, offline(&peers), &incompatible)
            .unwrap_err();
        // Invalidation of a dependency returned by qualification must also
        // be visible at the one publication commit.
        let invalidated = Arc::new_cyclic(|weak: &std::sync::Weak<Worker>| {
            let this = weak.clone();
            worker(&peers).on_check(move || this.upgrade().unwrap().change().unwrap())
        });
        let refused = scope
            .replace_if_current(&old, rejected.definition, &facilities(invalidated))
            .unwrap_err();
        assert_eq!(refused.location, Some(InstallLocation::Action(JOB.into())));
        assert_eq!(scope.get(ID).unwrap().id(), old.id());
        peers.quiet().await;
        drop(pressure(&old, &peers).await);
        let (view, displaced) = scope
            .replace_if_current(&old, refused.definition, &facilities(jobs.clone()))
            .unwrap();
        displaced.drained().await;
        assert_ne!(view.id(), old.id());
        assert!(old.invoke_action(JOB, 3).await.is_err());
        drop(view);
        let thing = scope.get(ID).unwrap();
        assert_eq!(&*thing.actions().unwrap()[0], JOB);
        let (job, token) = invoke(&thing, &peers).await;
        let (retiring, release) = jobs.hold_next(Hold::Retirement);
        let pending = query(&job);
        let q = packet(&peers, b"QUERY", Some(token)).await;
        let value = pressure(&thing, &peers).await;
        let stop = cancel(&job);
        let c = packet(&peers, b"CANCEL", Some(token)).await;
        assert!(job.state().unwrap().cancel_submitted);
        assert!(!job.state().unwrap().cancel_acknowledged);
        c.reply(&peers, b"ACK").await;
        let receipt = stop.await.unwrap().unwrap();
        assert_eq!(receipt.id(), job.id());
        assert_eq!(receipt.response(), CancelAcknowledged);
        assert!(job.state().unwrap().cancel_acknowledged);
        assert!(matches!(
            job.cancel().await.unwrap_err().cause(),
            CoreError::Lifecycle(_)
        ));
        assert!(job.state().unwrap().terminal.is_none());
        assert!(!pending.is_finished());
        q.reply(&peers, b"WAIT").await;
        let result = pending.await.unwrap().unwrap();
        assert_eq!(result.id(), job.id());
        assert_eq!(result.response(), Pending);
        let address = retiring.await.unwrap();
        assert_eq!(address, q.addr);
        assert!(RawUdp::bind(address).is_err());

        let retired = scope.remove_if_current(&thing).unwrap();
        let shutdown = scope.shutdown();
        assert!(job.cancel().await.is_err());
        drop((value, receipt, job, result));
        assert!(!retired.is_drained() && !shutdown.is_drained());
        peers.quiet().await;
        release.send(()).unwrap();
        retired.drained().await;
        shutdown.drained().await;
        assert!(RawUdp::bind(address).is_ok());
    });
}

#[test]
fn query_evidence_controls_eligibility_while_its_socket_is_still_owned() {
    run(async {
        for terminal in [false, true] {
            let peers = Peers::new().await;
            let jobs = Arc::new(worker(&peers));
            let host = integrated(jobs.clone());
            let thing = consume(&host, &peers).await;
            let (job, token) = invoke(&thing, &peers).await;
            let (retiring, release) = jobs.hold_next(Hold::Retirement);
            let pending = query(&job);
            let q = packet(&peers, b"QUERY", Some(token)).await;
            let (parked, send) = jobs.hold_next(Hold::BeforeSend);
            let stop = cancel(&job);
            let acquired = parked.await.unwrap();
            assert!(RawUdp::bind(acquired).is_err());
            q.reply(&peers, if terminal { b"DONE 31" } else { b"WAIT" })
                .await;
            let reply = pending.await.unwrap().unwrap();
            let addr = retiring.await.unwrap();
            assert!(RawUdp::bind(addr).is_err());
            if terminal {
                assert_eq!(reply.response(), Completed(31));
                // The terminal wake reaches a parked, reversible Cancel
                // without requiring its queue to resume.
                let error = stop.await.unwrap().unwrap_err();
                assert_eq!(error.invocation(), Some(job.id()));
                assert!(!error.evidence().unwrap().submitted);
                assert!(send.send(()).is_err());
                assert!(RawUdp::bind(acquired).is_ok());
                assert!(job.cancel().await.is_err());
                let cached = job.query().await.unwrap();
                assert_eq!(cached.response(), Completed(31));
                assert!(!cached.evidence().submitted);
                assert!(!job.state().unwrap().cancel_submitted);
                peers.quiet().await;
            } else {
                assert_eq!(reply.response(), Pending);
                send.send(()).unwrap();
                let c = packet(&peers, b"CANCEL", Some(token)).await;
                c.reply(&peers, b"CANCELLED").await;
                assert_eq!(stop.await.unwrap().unwrap().response(), Cancelled);
                let state = job.state().unwrap();
                assert_eq!(state.terminal, Some(Terminal::Known(Cancelled)));
                assert!(!state.cancel_acknowledged);
            }
            let retired = host.consumed().remove(ID).unwrap();
            drop((job, reply));
            assert!(!retired.is_drained());
            release.send(()).unwrap();
            retired.drained().await;
        }
    });
}

#[test]
fn controls_that_already_escaped_settle_independently_in_either_order() {
    run(async {
        for (cancel_first, conflict) in [(false, false), (true, false), (true, true)] {
            let peers = Peers::new().await;
            let host = integrated(Arc::new(worker(&peers)));
            let thing = consume(&host, &peers).await;
            let (job, token) = invoke(&thing, &peers).await;
            let pending = query(&job);
            let q = packet(&peers, b"QUERY", Some(token)).await;
            let stop = cancel(&job);
            let c = packet(&peers, b"CANCEL", Some(token)).await;
            let duplicate = job.cancel().await.unwrap_err();
            assert!(matches!(duplicate.cause(), CoreError::Backpressure(_)));
            assert!(!duplicate.evidence().unwrap().submitted);
            if cancel_first {
                c.reply(&peers, b"CANCELLED").await;
                assert_eq!(stop.await.unwrap().unwrap().response(), Cancelled);
                q.reply(&peers, if conflict { b"DONE 48" } else { b"WAIT" })
                    .await;
                let answer = pending.await.unwrap().unwrap();
                if conflict {
                    assert_eq!(answer.response(), Completed(48));
                    assert_eq!(job.state().unwrap().terminal, Some(Terminal::Conflicting));
                    assert!(job.query().await.is_err());
                } else {
                    assert_eq!(answer.response(), Pending);
                    assert_eq!(
                        job.state().unwrap().terminal,
                        Some(Terminal::Known(Cancelled))
                    );
                }
            } else {
                q.reply(&peers, b"DONE 48").await;
                assert_eq!(pending.await.unwrap().unwrap().response(), Completed(48));
                c.reply(&peers, b"ACK").await;
                assert_eq!(stop.await.unwrap().unwrap().response(), CancelAcknowledged);
                let state = job.state().unwrap();
                assert!(state.cancel_acknowledged);
                assert_eq!(state.terminal, Some(Terminal::Known(Completed(48))));
            }
            peers.quiet().await;
        }
    });
}

#[test]
fn failed_and_timed_out_controls_keep_the_job_and_late_evidence() {
    run(async {
        let peers = Peers::new().await;
        let jobs = Arc::new(worker(&peers));
        let host = integrated(jobs.clone());
        let thing = consume(&host, &peers).await;
        let (job, token) = invoke(&thing, &peers).await;
        let failed = query(&job);
        packet(&peers, b"QUERY", Some(token))
            .await
            .reply(&peers, b"BROKEN")
            .await;
        let error = failed.await.unwrap().unwrap_err();
        assert!(matches!(error.cause(), CoreError::Binding(_)));
        assert_eq!(error.invocation(), Some(job.id()));
        assert!(error.evidence().unwrap().submitted);
        let (retiring, release) = jobs.hold_next(Hold::Retirement);
        let waiting = job.clone();
        let timed = tokio::spawn(async move {
            waiting
                .query_until(Instant::now() + Duration::from_millis(100))
                .await
        });
        let q = packet(&peers, b"QUERY", Some(token)).await;
        let failure = timed.await.unwrap().unwrap_err();
        assert!(matches!(failure.cause(), CoreError::TimedOut(_)));
        assert_eq!(failure.evidence().unwrap().response, None);
        assert_eq!(retiring.await.unwrap(), q.addr);

        let stop = cancel(&job);
        packet(&peers, b"CANCEL", Some(token))
            .await
            .reply(&peers, b"ACK")
            .await;
        let ack = stop.await.unwrap().unwrap();
        assert_eq!(ack.id(), job.id());
        assert_eq!(ack.response(), CancelAcknowledged);
        q.reply(&peers, b"DONE 25").await;
        release.send(()).unwrap();
        while jobs.busy(1) {
            tokio::task::yield_now().await;
        }
        assert!(matches!(failure.cause(), CoreError::TimedOut(_)));
        assert_eq!(failure.evidence().unwrap().response, Some(Completed(25)));
        assert_eq!(job.query().await.unwrap().response(), Completed(25));
        assert!(job.cancel().await.is_err());
        peers.quiet().await;
    });
}

#[test]
fn original_client_authority_at_send_and_at_buffered_delivery() {
    use clinkz_wot_core::security::{Principal, PrincipalId};
    run(async {
        let peers = Peers::new().await;
        let id = PrincipalId::from("operator");
        let jobs = Arc::new(worker(&peers).for_operator(id.clone()));
        let host = integrated(jobs.clone());
        let view = consume(&host, &peers).await;
        let denied = view.invoke_action(JOB, 1).await.unwrap_err();
        assert!(matches!(denied.cause(), CoreError::Security { .. }));
        assert!(!denied.evidence().unwrap().submitted);
        let operator = || {
            host.consumed().client_for(Arc::new(Principal {
                id: id.clone(),
                scopes: vec![],
            }))
        };
        let sender = operator();
        let (job, token) = invoke(&sender.get(ID).unwrap(), &peers).await;
        let (buffered, release) = jobs.hold_next(Hold::BeforeDelivery);
        let stop = cancel(&job);
        packet(&peers, b"CANCEL", Some(token))
            .await
            .reply(&peers, b"ACK")
            .await;
        buffered.await.unwrap();
        assert!(job.state().unwrap().cancel_acknowledged);
        sender.revoke_sends().unwrap();
        release.send(()).unwrap();
        assert_eq!(stop.await.unwrap().unwrap().response(), CancelAcknowledged);
        assert!(matches!(
            job.query().await.unwrap_err().cause(),
            CoreError::Security { .. }
        ));

        let recipient = operator();
        let (second, other) = invoke(&recipient.get(ID).unwrap(), &peers).await;
        assert_ne!(second.id(), job.id());
        let (buffered, release) = jobs.hold_next(Hold::BeforeDelivery);
        let waiting = query(&second);
        packet(&peers, b"QUERY", Some(other))
            .await
            .reply(&peers, b"DONE 23")
            .await;
        buffered.await.unwrap();
        recipient.revoke_disclosure().unwrap();
        release.send(()).unwrap();
        let failure = waiting.await.unwrap().unwrap_err();
        assert!(matches!(failure.cause(), CoreError::Security { .. }));
        assert!(failure.evidence().is_none());
        assert!(second.state().is_err() && second.query().await.is_err());

        let client = operator();
        let (third, _) = invoke(&client.get(ID).unwrap(), &peers).await;
        let (paused, resume) = jobs.hold_next(Hold::BeforeSend);
        let waiting = cancel(&third);
        paused.await.unwrap();
        client.revoke_sends().unwrap();
        resume.send(()).unwrap();
        let failure = waiting.await.unwrap().unwrap_err();
        assert!(matches!(failure.cause(), CoreError::Security { .. }));
        assert!(!failure.evidence().unwrap().submitted);
        assert!(!third.state().unwrap().cancel_submitted);
        peers.quiet().await;
    });
}

#[test]
fn withdrawal_wakes_every_dependent_wait_without_a_remote_cancel() {
    run(async {
        for close in [true, false] {
            let peers = Peers::new().await;
            let jobs = Arc::new(worker(&peers));
            let host = integrated(jobs.clone());
            let other = consume(&host, &peers).await;
            let client = host.consumed().client();
            let view = client.get(ID).unwrap();
            let (job, token) = invoke(&view, &peers).await;
            let (retiring, release) = jobs.hold_next(Hold::Retirement);
            let pending = query(&job);
            let q = packet(&peers, b"QUERY", Some(token)).await;
            let (queued, resume) = jobs.hold_next(Hold::BeforeSend);
            let stop = cancel(&job);
            let addr = queued.await.unwrap();
            if close {
                job.close();
                assert!(job.state().unwrap().closed);
            } else {
                client.revoke().unwrap();
                assert!(job.state().is_err());
            }
            let attempted = stop.await.unwrap().unwrap_err();
            let sent = pending.await.unwrap().unwrap_err();
            if close {
                assert!(matches!(sent.cause(), CoreError::Cancelled(_)));
                assert!(!attempted.evidence().unwrap().submitted);
                assert!(sent.evidence().unwrap().submitted);
                assert!(!job.state().unwrap().cancel_submitted);
            } else {
                assert!(matches!(sent.cause(), CoreError::Security { .. }));
                assert!(sent.evidence().is_none() && attempted.evidence().is_none());
            }
            assert!(resume.send(()).is_err());
            assert!(RawUdp::bind(addr).is_ok());
            assert_eq!(retiring.await.unwrap(), q.addr);
            assert!(job.cancel().await.is_err());
            drop(pressure(&other, &peers).await);
            peers.quiet().await;
            let retired = host.consumed().remove(ID).unwrap();
            drop((sent, attempted, job));
            assert!(!retired.is_drained());
            release.send(()).unwrap();
            retired.drained().await;
        }
    });
}

#[test]
fn abandoned_query_keeps_its_callback_and_cannot_reopen_a_cancelled_job() {
    run(async {
        let peers = Peers::new().await;
        let jobs = Arc::new(worker(&peers));
        let host = integrated(jobs.clone());
        let view = consume(&host, &peers).await;
        let (job, token) = invoke(&view, &peers).await;
        let (retiring, release) = jobs.hold_next(Hold::Retirement);
        let pending = query(&job);
        let q = packet(&peers, b"QUERY", Some(token)).await;
        pending.abort();
        assert!(pending.await.unwrap_err().is_cancelled());
        assert_eq!(retiring.await.unwrap(), q.addr);
        let stop = cancel(&job);
        packet(&peers, b"CANCEL", Some(token))
            .await
            .reply(&peers, b"CANCELLED")
            .await;
        assert_eq!(stop.await.unwrap().unwrap().response(), Cancelled);
        q.reply(&peers, b"WAIT").await;
        release.send(()).unwrap();
        while jobs.busy(1) {
            tokio::task::yield_now().await;
        }
        assert_eq!(
            job.state().unwrap().terminal,
            Some(Terminal::Known(Cancelled))
        );
        peers.quiet().await;
    });
}

#[test]
fn replacement_drain_covers_both_held_results_and_silent_original_exchanges() {
    run(async {
        let peers = Peers::new().await;
        let host = integrated(Arc::new(worker(&peers)));
        let old = consume(&host, &peers).await;
        let value = pressure(&old, &peers).await;
        let (job, token) = invoke(&old, &peers).await;
        let stop = cancel(&job);
        packet(&peers, b"CANCEL", Some(token))
            .await
            .reply(&peers, b"ACK")
            .await;
        let ack = stop.await.unwrap().unwrap();
        let pending = query(&job);
        let old_packet = packet(&peers, b"QUERY", Some(token)).await;
        let read = spawn_read(&old, "pressure");
        let socket = http_request(&peers.http, "GET /read HTTP/1.1\r\n").await;
        let bytes = serde_json::to_vec(&description(&peers)).unwrap();
        let (new, receipt) = host
            .replace(ID, IndividualSource::json(&bytes))
            .await
            .unwrap();
        assert!(!receipt.is_drained());
        assert!(matches!(
            read.await.unwrap().unwrap_err().cause(),
            CoreError::StaleHandle(_)
        ));
        let stopped = pending.await.unwrap().unwrap_err();
        assert!(matches!(stopped.cause(), CoreError::StaleHandle(_)));
        assert!(stopped.evidence().is_none());
        assert!(job.state().is_err());
        assert_eq!(tcp_read(&socket, &mut [0]).await, 0);
        assert!(RawUdp::bind(old_packet.addr).is_ok());
        assert_eq!(ack.id().registration(), old.id());
        assert_eq!(value.id(), old.id());
        drop((stopped, job, value));
        assert!(
            !receipt.is_drained(),
            "the old Cancel receipt is still held"
        );
        let (next, next_token) = invoke(&new, &peers).await;
        assert_ne!(token, next_token);
        assert_ne!(next.id(), ack.id());
        let status = query(&next);
        let request = packet(&peers, b"QUERY", Some(next_token)).await;
        Packet {
            key: old_packet.key,
            addr: request.addr,
        }
        .reply(&peers, b"DONE 27")
        .await;
        request.reply(&peers, b"DONE 32").await;
        assert_eq!(status.await.unwrap().unwrap().response(), Completed(32));
        drop(ack);
        receipt.drained().await;
        drop(pressure(&new, &peers).await);
    });
}

#[test]
fn complete_coverage_and_both_data_directions_precede_success() {
    run(async {
        let peers = Peers::new().await;
        let jobs = Arc::new(worker(&peers));
        let host = integrated(jobs.clone());
        let foreign = Peers::new().await;
        let mut cases = Vec::new();
        let mut missing = description(&peers);
        missing["actions"][JOB]["forms"]
            .as_array_mut()
            .unwrap()
            .pop();
        cases.push(missing);
        for (key, value) in [
            ("/synchronous", json!(true)),
            ("/input", json!({"type":"integer","minimum":1})),
            (
                "/output",
                json!({"type":"integer","minimum":2,"maximum":100,"multipleOf":3}),
            ),
            ("/forms/1/contentType", json!("image/jpeg")),
            (
                "/forms/2/href",
                json!(format!(
                    "linkedudp://{}/cancel",
                    foreign.udp.local_addr().unwrap()
                )),
            ),
        ] {
            let mut td = description(&peers);
            let action = &mut td["actions"][JOB];
            if key == "/synchronous" {
                action["synchronous"] = value;
            } else {
                *action.pointer_mut(key).unwrap() = value;
            }
            cases.push(td);
        }
        let mut protected = description(&peers);
        protected["securityDefinitions"]["password"] = json!({"scheme":"basic","in":"header"});
        protected["actions"][JOB]["forms"][2]["security"] = json!(["anon", "password"]);
        cases.push(protected);
        let mut extra = description(&peers);
        extra["actions"][JOB]["forms"][1]["additionalResponses"] = json!([{"success":true}]);
        cases.push(extra);
        for td in cases {
            let bytes = serde_json::to_vec(&td).unwrap();
            assert!(matches!(host.consume(IndividualSource::json(&bytes)).await,
                Err(ConsumeError::Prepare(PrepareError::Uncovered {
                    location: Location::Action(name), ..
                })) if name.as_ref() == JOB));
            assert!(host.consumed().list().unwrap().is_empty());
        }
        let bytes = serde_json::to_vec(&description(&peers)).unwrap();
        let source = IndividualSource::json(&bytes);
        let inspection = host.inspect(source, 0);
        assert!(inspection.admission.is_ok() && inspection.rows.is_empty());
        let view = host.consume(source).await.unwrap();
        let bad = view.invoke_action(JOB, 10).await.unwrap_err();
        assert!(matches!(bad.cause(), CoreError::Validation(_)));
        assert!(bad.evidence().is_none());
        peers.quiet().await;
        foreign.quiet().await;
        let (job, token) = invoke(&view, &peers).await;
        let waiting = query(&job);
        packet(&peers, b"QUERY", Some(token))
            .await
            .reply(&peers, b"DONE 50")
            .await;
        let bad = waiting.await.unwrap().unwrap_err();
        assert!(matches!(bad.cause(), CoreError::Validation(_)));
        assert!(bad.evidence().unwrap().invalid_output);
        assert_eq!(job.state().unwrap().terminal, Some(Terminal::InvalidOutput));
        assert!(job.cancel().await.is_err());
        peers.quiet().await;
    });
}

#[test]
fn an_invoke_timeout_retains_the_late_right_under_original_authority() {
    run(async {
        let peers = Peers::new().await;
        let jobs = Arc::new(worker(&peers));
        let host = integrated(jobs.clone());
        consume(&host, &peers).await;
        let client = host.consumed().client();
        let view = client.get(ID).unwrap();
        let (retiring, release) = jobs.hold_next(Hold::Retirement);
        let task = tokio::spawn(async move {
            view.invoke_action_until(JOB, 3, Instant::now() + Duration::from_millis(100))
                .await
        });
        let original = packet(&peers, b"INVOKE 3", None).await;
        let failure = task.await.unwrap().unwrap_err();
        assert_eq!(retiring.await.unwrap(), original.addr);
        assert!(failure.evidence().unwrap().submitted);
        assert!(failure.continuing().unwrap().is_none());
        original.reply(&peers, b"ACCEPT").await;
        release.send(()).unwrap();
        while jobs.busy(0) {
            tokio::task::yield_now().await;
        }
        assert!(matches!(failure.cause(), CoreError::TimedOut(_)));
        let recovered = Arc::new(failure.continuing().unwrap().unwrap());
        assert_eq!(failure.invocation(), Some(recovered.id()));
        assert!(recovered.receipt().unwrap().accepted);
        let task = query(&recovered);
        packet(&peers, b"QUERY", Some(original.token()))
            .await
            .reply(&peers, b"DONE 27")
            .await;
        assert_eq!(task.await.unwrap().unwrap().response(), Completed(27));
        client.revoke_sends().unwrap();
        assert_eq!(recovered.query().await.unwrap().response(), Completed(27));
        client.revoke_disclosure().unwrap();
        assert!(failure.continuing().is_err() && failure.evidence().is_none());
        assert!(recovered.receipt().is_err() && recovered.query().await.is_err());
        peers.quiet().await;
    });
}

#[test]
fn late_action_qualification_can_invalidate_the_already_checked_read() {
    run(async {
        let peers = Peers::new().await;
        let mut td = description(&peers);
        td["properties"]["pressure"]["forms"][0]["href"] = json!(peers.udp_url());
        let bytes = serde_json::to_vec(&td).unwrap();
        let reads = udp_worker(DecoderConfig::default());
        let changing = reads.clone();
        let jobs = worker(&peers).on_check(move || {
            changing.set_decoder(DecoderConfig::default()).unwrap();
        });
        let host = Servient::new()
            .with_binding(ConsumerBinding::read(
                "udp",
                "linkedudp",
                CONVENTION,
                compile_read,
                reads,
            ))
            .unwrap()
            .with_binding(ConsumerBinding::action(PROVIDER, compile, Arc::new(jobs)))
            .unwrap();
        let Err(ConsumeError::Install(refusal)) =
            host.consume(IndividualSource::json(&bytes)).await
        else {
            panic!("published a candidate with a stale Read dependency");
        };
        assert_eq!(
            refusal.location,
            Some(InstallLocation::Property("pressure".into()))
        );
        assert!(host.consumed().list().unwrap().is_empty());
        peers.quiet().await;
    });
}
