use super::*;
use clinkz_wot::host::{
    ActionFailure, ActionProvider, ActionResponse::*, ControlResult, Invocation, Terminal,
};
use clinkz_wot_core::host_consumer::ThingDefinition;
use independent_open_consumer::async_action::{Hold, Program, Worker, compile};
use independent_open_consumer::async_read::UdpReadProgram;

// The concrete HTTP implementation owns private TCP sockets and decoded
// bodies. Its private lane cannot be lent to the UDP worker. Only the exact
// program types qualify by construction, never wrappers sharing their IDs.
fn http_jobs(_: &HttpReadWorker, _: &Worker) -> CoreResult<()> {
    Ok(())
}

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
        .with_pair::<HttpReadProgram, Program>(http_jobs)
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
    workers.pair::<HttpReadProgram, Program>(http_jobs);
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
        let addr = paused.await.unwrap();
        client.revoke_sends().unwrap();
        let failure = waiting.await.unwrap().unwrap_err();
        assert!(resume.send(()).is_err());
        assert!(!jobs.busy(2));
        assert!(RawUdp::bind(addr).is_ok());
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
            ("/forms/1/subprotocol", json!("other-job-convention")),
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
            .unwrap()
            .with_pair::<UdpReadProgram, Program>(Worker::qualify_with_read);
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

#[test]
fn control_dependencies_follow_the_receipt_while_invoke_needs_every_role() {
    run(async {
        for (query_lost, shared) in [(true, false), (false, false), (true, true), (false, true)] {
            let peers = Peers::new().await;
            let jobs = Arc::new(worker(&peers));
            let host = integrated(jobs.clone());
            let view = consume(&host, &peers).await;
            let (job, token) = invoke(&view, &peers).await;
            let (queued, resume) = jobs.hold_next(Hold::BeforeSend);
            let sibling = if query_lost {
                cancel(&job)
            } else {
                query(&job)
            };
            let addr = queued.await.unwrap();

            // A new job also waits at the last reversible handoff.
            let (queued, start) = jobs.hold_next(Hold::BeforeSend);
            let next = view.clone();
            let creating = tokio::spawn(async move { next.invoke_action(JOB, 3).await });
            let invoke_addr = queued.await.unwrap();
            if shared {
                jobs.change().unwrap();
            } else if query_lost {
                jobs.change_query().unwrap();
            } else {
                jobs.change_cancel().unwrap();
            }
            let failed = creating.await.unwrap().unwrap_err();
            assert!(matches!(failed.cause(), CoreError::UnsupportedOperation(_)));
            assert!(start.send(()).is_err());
            assert!(!jobs.busy(0) && RawUdp::bind(invoke_addr).is_ok());
            assert!(!failed.evidence().unwrap().submitted);
            assert!(matches!(
                view.invoke_action(JOB, 3).await.unwrap_err().cause(),
                CoreError::UnsupportedOperation(_)
            ));

            if shared {
                let failure = sibling.await.unwrap().unwrap_err();
                assert!(matches!(
                    failure.cause(),
                    CoreError::UnsupportedOperation(_)
                ));
                assert!(!failure.evidence().unwrap().submitted);
                assert!(resume.send(()).is_err());
                assert!(RawUdp::bind(addr).is_ok());
            } else {
                resume.send(()).unwrap();
                let (command, reply, expected): (&[u8], &[u8], _) = if query_lost {
                    (b"CANCEL", b"ACK", CancelAcknowledged)
                } else {
                    (b"QUERY", b"WAIT", Pending)
                };
                let sent = packet(&peers, command, Some(token)).await;
                assert_eq!(sent.addr, addr);
                sent.reply(&peers, reply).await;
                assert_eq!(sibling.await.unwrap().unwrap().response(), expected);
            }
            let lost = if query_lost {
                job.query().await
            } else {
                job.cancel().await
            };
            assert!(!lost.unwrap_err().evidence().unwrap().submitted);
            drop(pressure(&view, &peers).await);
            peers.quiet().await;
        }
    });
}

#[test]
fn a_retiring_exchange_updates_the_job_without_replacing_its_first_result() {
    run(async {
        for (late, terminal) in [
            (&b"CANCELLED"[..], Terminal::Conflicting),
            (b"DONE 31", Terminal::Known(Completed(31))),
            (b"WAIT", Terminal::Known(Completed(31))),
            (b"ACK", Terminal::Known(Completed(31))),
        ] {
            let peers = Peers::new().await;
            let jobs = Arc::new(worker(&peers));
            let host = integrated(jobs.clone());
            let view = consume(&host, &peers).await;
            let (job, token) = invoke(&view, &peers).await;
            let (retiring, release) = jobs.hold_next(Hold::Retirement);
            let first = query(&job);
            let q = packet(&peers, b"QUERY", Some(token)).await;
            q.reply(&peers, b"DONE 31").await;
            let result = first.await.unwrap().unwrap();
            assert_eq!(retiring.await.unwrap(), q.addr);
            q.reply(&peers, late).await;
            release.send(()).unwrap();
            while jobs.busy(1) {
                tokio::task::yield_now().await;
            }
            assert_eq!(result.response(), Completed(31));
            assert_eq!(result.evidence().response, Some(Completed(31)));
            let state = job.state().unwrap();
            assert_eq!(state.terminal, Some(terminal));
            assert!(!state.cancel_acknowledged);
            if terminal == Terminal::Conflicting {
                assert!(job.query().await.is_err());
            } else {
                let cached = job.query().await.unwrap();
                assert_eq!(cached.response(), Completed(31));
                assert!(!cached.evidence().submitted);
            }
            assert!(job.cancel().await.is_err());
            peers.quiet().await;
        }
    });
}

#[test]
fn done_classification_precedes_conversion_live_and_late() {
    run(async {
        for late in [false, true] {
            for body in [&b"DONE 9223372036854775808"[..], b"DONE nope"] {
                let peers = Peers::new().await;
                let jobs = Arc::new(worker(&peers));
                let host = integrated(jobs.clone());
                let view = consume(&host, &peers).await;
                let (job, token) = invoke(&view, &peers).await;
                let hold = late.then(|| jobs.hold_next(Hold::Retirement));
                let waiting = query(&job);
                let q = packet(&peers, b"QUERY", Some(token)).await;
                if let Some((retiring, release)) = hold {
                    q.reply(&peers, b"WAIT").await;
                    let original = waiting.await.unwrap().unwrap();
                    retiring.await.unwrap();
                    let (parked, resume) = jobs.hold_next(Hold::BeforeSend);
                    let stop = cancel(&job);
                    parked.await.unwrap();
                    q.reply(&peers, body).await;
                    release.send(()).unwrap();
                    assert!(
                        !stop
                            .await
                            .unwrap()
                            .unwrap_err()
                            .evidence()
                            .unwrap()
                            .submitted
                    );
                    assert!(resume.send(()).is_err());
                    assert_eq!(original.response(), Pending);
                } else {
                    q.reply(&peers, body).await;
                    let failure = waiting.await.unwrap().unwrap_err();
                    assert!(matches!(failure.cause(), CoreError::Validation(_)));
                    let evidence = failure.evidence().unwrap();
                    assert!(evidence.invalid_output && evidence.response.is_none());
                }
                assert_eq!(job.state().unwrap().terminal, Some(Terminal::InvalidOutput));
                assert!(job.query().await.is_err() && job.cancel().await.is_err());
                peers.quiet().await;
            }
        }
    });
}

#[test]
fn tuple_diagnostics_track_effective_roles_and_joint_refusals() {
    run(async {
        let peers = Peers::new().await;
        let other = Peers::new().await;
        let host = integrated(Arc::new(worker(&peers)));
        let no_jobs = Servient::new()
            .with_binding(clinkz_wot_binding_http::client().unwrap())
            .unwrap();
        for (role, op) in [
            (0, Operation::InvokeAction),
            (1, Operation::QueryAction),
            (2, Operation::CancelAction),
        ] {
            for index in [0, 1, 2] {
                let mut td = description(&peers);
                let forms = td["actions"][JOB]["forms"].as_array_mut().unwrap();
                forms.swap(role, index);
                forms[index]["contentType"] = json!("image/jpeg");
                let bytes = serde_json::to_vec(&td).unwrap();
                assert!(matches!(host.consume(IndividualSource::json(&bytes)).await,
                    Err(ConsumeError::Prepare(PrepareError::Uncovered {operation:Some(actual),form:Some(i),..}))
                    if actual==op && i as usize==index));
            }
        }
        let mut td = description(&peers);
        let forms = td["actions"][JOB]["forms"].as_array_mut().unwrap();
        forms[2]["href"] = json!(format!(
            "linkedudp://{}/cancel",
            other.udp.local_addr().unwrap()
        ));
        forms.swap(0, 2);
        let bytes = serde_json::to_vec(&td).unwrap();
        for site in [&host, &no_jobs] {
            assert!(matches!(
                site.consume(IndividualSource::json(&bytes)).await,
                Err(ConsumeError::Prepare(PrepareError::Uncovered {
                    location: Location::Action(_),
                    operation: None,
                    form: None,
                    ..
                }))
            ));
        }
    });
}

#[test]
fn an_old_accept_cannot_settle_a_read_reusing_the_invocation_address() {
    run(async {
        let peers = Peers::new().await;
        let mut host = integrated(Arc::new(worker(&peers)));
        let view = consume(&host, &peers).await;
        let old = view.clone();
        let task = tokio::spawn(async move { old.invoke_action(JOB, 3).await });
        let original = packet(&peers, b"INVOKE 3", None).await;
        original.reply(&peers, b"ACCEPT").await;
        drop(task.await.unwrap().unwrap());
        host.add_binding(
            UdpReadWorker::new(original.addr, DecoderConfig::default())
                .unwrap()
                .into_binding(),
        )
        .unwrap();
        let mut td = description(&peers);
        td.as_object_mut().unwrap().remove("actions");
        td["properties"]["pressure"]["forms"][0]["href"] = json!(peers.udp_url());
        let bytes = serde_json::to_vec(&td).unwrap();
        let (next, drain) = host
            .replace_if_current(&view, IndividualSource::json(&bytes))
            .await
            .unwrap();
        drain.drained().await;
        for _ in 0..2 {
            let read = spawn_read(&next, "pressure");
            let current = udp_request(&peers.udp).await;
            assert_eq!(current.addr, original.addr);
            assert_ne!(current.nonce[7] & 1, original.key[7] & 1);
            original.reply(&peers, b"ACCEPT").await;
            current.reply(&peers.udp, b"44").await;
            assert_eq!(read.await.unwrap().unwrap().body(), b"44");
        }
    });
}

#[test]
fn mixed_installation_checks_the_selected_read_loan_and_cancel_frame() {
    run(async {
        let peers = Peers::new().await;
        let mut td = description(&peers);
        td["properties"]["pressure"]["forms"][0]["href"] = json!(peers.udp_url());
        let bytes = serde_json::to_vec(&td).unwrap();
        let source = IndividualSource::json(&bytes);
        let reads = udp_worker(DecoderConfig::default());
        let jobs = Arc::new(worker(&peers).share_cancel_frame(&reads));
        let host = Servient::new()
            .with_binding(ConsumerBinding::read(
                "udp",
                "linkedudp",
                CONVENTION,
                compile_read,
                reads.clone(),
            ))
            .unwrap()
            .with_binding(ConsumerBinding::action(PROVIDER, compile, jobs.clone()))
            .unwrap();
        // No assembler, a check for a different implementation, and the
        // actual incompatible pair all fail before any interaction.
        assert!(matches!(
            host.consume(source).await,
            Err(ConsumeError::Install(_))
        ));
        let host = host.with_pair::<HttpReadProgram, Program>(http_jobs);
        assert!(matches!(
            host.consume(source).await,
            Err(ConsumeError::Install(_))
        ));
        let host = host.with_pair::<UdpReadProgram, Program>(Worker::qualify_with_read);
        assert!(matches!(
            host.consume(source).await,
            Err(ConsumeError::Install(_))
        ));
        assert!(host.consumed().list().unwrap().is_empty());

        let definition = target()
            .with_action_provider(ActionProvider::new(PROVIDER, compile))
            .unwrap()
            .prepare(source)
            .unwrap();
        let pair = |read: Arc<UdpReadWorker>| {
            let mut workers = ConsumerWorkers::default();
            workers.add("udp", read).unwrap();
            workers.add(PROVIDER, jobs.clone()).unwrap();
            workers.pair::<UdpReadProgram, Program>(Worker::qualify_with_read);
            workers
        };
        let scope = ConsumerScope::default();
        let good = pair(udp_worker(DecoderConfig::default()));
        let view = scope.install(None, definition.clone(), &good).unwrap();
        let refused = scope
            .replace_if_current(&view, definition, &pair(reads))
            .unwrap_err();
        assert_eq!(refused.location, Some(InstallLocation::Action(JOB.into())));
        assert_eq!(scope.get(ID).unwrap().id(), view.id());
        peers.quiet().await;
        let (job, token) = invoke(&view, &peers).await;
        let read = spawn_read(&view, "pressure");
        udp_request(&peers.udp).await.reply(&peers.udp, b"44").await;
        let loan = read.await.unwrap().unwrap();
        let pending = query(&job);
        let q = packet(&peers, b"QUERY", Some(token)).await;
        let stop = cancel(&job);
        packet(&peers, b"CANCEL", Some(token))
            .await
            .reply(&peers, b"ACK")
            .await;
        assert_eq!(stop.await.unwrap().unwrap().response(), CancelAcknowledged);
        assert!(job.cancel().await.is_err());
        q.reply(&peers, b"WAIT").await;
        assert_eq!(pending.await.unwrap().unwrap().response(), Pending);
        assert_eq!(loan.body(), b"44");
    });
}

#[test]
fn send_withdrawal_releases_queued_invoke_and_keeps_sent_work_wakeable() {
    run(async {
        let peers = Peers::new().await;
        let jobs = Arc::new(worker(&peers));
        let host = integrated(jobs.clone());
        consume(&host, &peers).await;
        let client = host.consumed().client();
        let view = client.get(ID).unwrap();
        let (job, token) = invoke(&view, &peers).await;
        let sent = query(&job);
        packet(&peers, b"QUERY", Some(token)).await;
        let (queued, resume) = jobs.hold_next(Hold::BeforeSend);
        let creating = tokio::spawn(async move { view.invoke_action(JOB, 3).await });
        let addr = queued.await.unwrap();
        client.revoke_sends().unwrap();
        assert!(
            !creating
                .await
                .unwrap()
                .unwrap_err()
                .evidence()
                .unwrap()
                .submitted
        );
        assert!(resume.send(()).is_err());
        assert!(RawUdp::bind(addr).is_ok());
        peers.quiet().await;
        assert!(!sent.is_finished() && jobs.busy(1));
        client.revoke().unwrap();
        assert!(sent.await.unwrap().unwrap_err().evidence().is_none());
        assert!(!jobs.busy(1));
    });
}

#[test]
fn inline_completion_and_reentrant_withdrawal_between_submission_attempts() {
    use clinkz_wot_core::host_consumer::action::*;
    use std::sync::mpsc;
    // Model an SDK with a bounded doorbell write and immediate callbacks.
    // Only the write can run under the Engine pins. A full doorbell has
    // accepted no work. The SDK can reenter before trying again.
    struct Doorbell<'a>(&'a AtomicUsize, bool);
    impl NonReentrantSend for Doorbell<'_> {
        fn try_send(&mut self) -> CoreResult<bool> {
            if self.1 {
                self.0.fetch_add(1, Relaxed);
            }
            Ok(self.1)
        }
    }
    struct Inline;
    struct Sdk {
        effects: AtomicUsize,
        yield_reply: bool,
        callback: Mutex<Option<Box<dyn FnOnce() + Send>>>,
        completed: mpsc::Sender<Arc<dyn ActionRetirement>>,
    }
    impl NativeAction for Inline {
        type Worker = Sdk;
        fn qualify(&self, _: &Sdk) -> CoreResult<ExplicitControls<Option<WorkerStamp>>> {
            Ok(ExplicitControls(None))
        }
        fn invoke<'a>(
            self: Arc<Self>,
            sdk: Arc<Sdk>,
            call: &'a ActionCall<'_>,
            _: i64,
        ) -> CoreResult<ActionFuture<'a, Continuation>> {
            Ok(Box::pin(async move {
                let owner = call.retirement();
                assert!(call.submit(&mut Doorbell(&sdk.effects, true))?);
                let receipt = Arc::new(Receipt(sdk)) as Continuation;
                owner.accepted(receipt.clone())?;
                Ok(receipt)
            }))
        }
    }
    struct Receipt(Arc<Sdk>);
    impl NativeInvocation for Receipt {
        fn query<'a>(&'a self, call: &'a ActionCall<'_>) -> CoreResult<ActionFuture<'a, ()>> {
            Ok(Box::pin(async move {
                let owner = call.retirement();
                assert!(call.submit(&mut Doorbell(&self.0.effects, true))?);
                let close = self.0.callback.lock().unwrap().take();
                let response = if let Some(close) = close {
                    close();
                    Completed(31)
                } else {
                    Pending
                };
                owner.observe(Ok(response))?;
                self.0.completed.send(owner).unwrap();
                if self.0.yield_reply {
                    tokio::task::yield_now().await;
                }
                Ok(())
            }))
        }
        fn cancel<'a>(&'a self, call: &'a ActionCall<'_>) -> CoreResult<ActionFuture<'a, ()>> {
            Ok(Box::pin(async move {
                let owner = call.retirement();
                assert!(!call.submit(&mut Doorbell(&self.0.effects, false))?);
                let callback = self.0.callback.lock().unwrap().take().unwrap();
                callback();
                assert!(call.submit(&mut Doorbell(&self.0.effects, true))?);
                owner.observe(Ok(CancelAcknowledged))
            }))
        }
    }

    // A timer polled by the same thread cannot catch a reentrant deadlock.
    let (done, watchdog) = mpsc::channel();
    let thread = std::thread::spawn(move || {
        run(async {
            for race in [
                "close inline",
                "close yielding",
                "settle first",
                "send first",
                "terminal first",
                "withdraw first",
                "close first",
            ] {
                let (completed, callback) = mpsc::channel();
                let sdk = Arc::new(Sdk {
                    effects: AtomicUsize::new(0),
                    yield_reply: race == "close yielding",
                    callback: Mutex::default(),
                    completed,
                });
                let action = PreparedAction::new(
                    PROVIDER,
                    ExplicitControls(Inline),
                    ActionData {
                        input: 1..=4,
                        output: 10..=49,
                    },
                );
                let definition = ThingDefinition::from_author(
                    Some(ID.into()),
                    vec![],
                    vec![(JOB.into(), action)],
                )
                .unwrap();
                let mut workers = ConsumerWorkers::default();
                workers.add(PROVIDER, sdk.clone()).unwrap();
                let scope = ConsumerScope::default();
                scope.install(None, definition, &workers).unwrap();
                let client = scope.client();
                let view = client.get(ID).unwrap();
                let job = Arc::new(view.invoke_action(JOB, 3).await.unwrap());
                if matches!(race, "close inline" | "close yielding") {
                    let current = job.clone();
                    *sdk.callback.lock().unwrap() = Some(Box::new(move || current.close()));
                    let failure = job.query().await.unwrap_err();
                    assert!(matches!(failure.cause(), CoreError::Cancelled(_)));
                    let evidence = failure.evidence().unwrap();
                    assert!(evidence.submitted);
                    assert_eq!(evidence.response, Some(Completed(31)));
                    assert_eq!(
                        job.state().unwrap().terminal,
                        Some(Terminal::Known(Completed(31)))
                    );
                    assert!(job.query().await.is_err());
                    drop(callback.try_recv().unwrap());
                    continue;
                }
                let answer = job.query().await.unwrap();
                let owner = callback.try_recv().unwrap();
                if race == "settle first" {
                    job.close();
                    owner.observe(Ok(Completed(31))).unwrap();
                    assert_eq!(answer.response(), Pending);
                    assert!(answer.evidence().submitted);
                    assert_eq!(
                        job.state().unwrap().terminal,
                        Some(Terminal::Known(Completed(31)))
                    );
                    continue;
                }
                let late = owner.clone();
                let current = job.clone();
                *sdk.callback.lock().unwrap() = Some(Box::new(move || {
                    assert!(!current.state().unwrap().cancel_submitted);
                    match race {
                        "terminal first" => {
                            std::thread::spawn(move || late.observe(Ok(Completed(23))).unwrap())
                                .join()
                                .unwrap()
                        }
                        "withdraw first" => client.revoke_sends().unwrap(),
                        "close first" => current.close(),
                        _ => {}
                    }
                }));
                let result = job.cancel().await;
                if race == "send first" {
                    assert_eq!(result.unwrap().response(), CancelAcknowledged);
                    owner.observe(Ok(Completed(23))).unwrap();
                    assert_eq!(sdk.effects.load(Relaxed), 3);
                } else {
                    assert!(!result.unwrap_err().evidence().unwrap().submitted);
                    assert_eq!(sdk.effects.load(Relaxed), 2);
                }
                assert_eq!(answer.response(), Pending);
                assert_eq!(job.state().unwrap().cancel_submitted, race == "send first");
                let drain = scope.remove(ID).unwrap();
                drop((job, answer));
                assert!(!drain.is_drained());
                drop(owner);
                drain.drained().await;
            }
        });
        done.send(()).unwrap();
    });
    watchdog.recv_timeout(Duration::from_secs(5)).unwrap();
    thread.join().unwrap();
}

#[test]
fn abandoned_invoke_keeps_its_original_socket_until_late_accept_retires() {
    run(async {
        let peers = Peers::new().await;
        let jobs = Arc::new(worker(&peers));
        let host = integrated(jobs.clone());
        let view = consume(&host, &peers).await;
        let (retiring, release) = jobs.hold_next(Hold::Retirement);
        let creating = tokio::spawn(async move { view.invoke_action(JOB, 3).await });
        let original = packet(&peers, b"INVOKE 3", None).await;
        creating.abort();
        assert!(creating.await.unwrap_err().is_cancelled());
        assert_eq!(retiring.await.unwrap(), original.addr);
        let bytes = serde_json::to_vec(&description(&peers)).unwrap();
        let (next, drain) = host
            .replace(ID, IndividualSource::json(&bytes))
            .await
            .unwrap();
        assert!(!drain.is_drained() && RawUdp::bind(original.addr).is_err());
        original.reply(&peers, b"ACCEPT").await;
        release.send(()).unwrap();
        drain.drained().await;
        assert!(!jobs.busy(0) && RawUdp::bind(original.addr).is_ok());
        peers.quiet().await;
        let (_, token) = invoke(&next, &peers).await;
        assert_ne!(original.token(), token);
    });
}

#[test]
fn stale_controls_release_the_lane_and_cannot_consume_a_fresh_queue_entry() {
    run(async {
        for is_query in [true, false] {
            let peers = Peers::new().await;
            let jobs = Arc::new(worker(&peers));
            let host = integrated(jobs.clone());
            let view = consume(&host, &peers).await;
            let (old, _) = invoke(&view, &peers).await;
            let start = if is_query { query } else { cancel };
            let invalidate = if is_query {
                Worker::change_query
            } else {
                Worker::change_cancel
            };
            let lane = if is_query { 1 } else { 2 };
            let (queued, resume) = jobs.hold_next(Hold::BeforeSend);
            let pending = start(&old);
            let addr = queued.await.unwrap();
            invalidate(&jobs).unwrap();
            let failure = pending.await.unwrap().unwrap_err();
            assert!(matches!(
                failure.cause(),
                CoreError::UnsupportedOperation(_)
            ));
            assert!(!failure.evidence().unwrap().submitted);
            assert!(resume.send(()).is_err());
            assert!(!jobs.busy(lane) && RawUdp::bind(addr).is_ok());

            let fresh = integrated(jobs.clone());
            let next = consume(&fresh, &peers).await;
            let (current, token) = invoke(&next, &peers).await;
            let (queued, resume) = jobs.hold_next(Hold::BeforeSend);
            let stale = start(&old).await.unwrap().unwrap_err();
            assert!(matches!(stale.cause(), CoreError::UnsupportedOperation(_)));
            assert!(!jobs.busy(lane));
            peers.quiet().await;
            let live = start(&current);
            queued.await.unwrap();
            resume.send(()).unwrap();
            let (command, reply, expected): (&[u8], &[u8], _) = if is_query {
                (b"QUERY", b"WAIT", Pending)
            } else {
                (b"CANCEL", b"ACK", CancelAcknowledged)
            };
            let sent = packet(&peers, command, Some(token)).await;
            // Losing the same generation after submission cannot cancel delivery.
            invalidate(&jobs).unwrap();
            sent.reply(&peers, reply).await;
            assert_eq!(live.await.unwrap().unwrap().response(), expected);
        }
    });
}

#[test]
fn worker_destruction_precedes_both_drains_on_silence_and_late_accept() {
    type Drains = Arc<Mutex<Option<(ConsumerDrain, ConsumerDrain)>>>;
    struct Probe {
        drains: Drains,
        observed: Option<tokio::sync::oneshot::Sender<(bool, bool)>>,
    }
    impl Drop for Probe {
        fn drop(&mut self) {
            let drains = self.drains.lock().unwrap();
            let (removed, shutdown) = drains.as_ref().unwrap();
            let _ = self
                .observed
                .take()
                .unwrap()
                .send((removed.is_drained(), shutdown.is_drained()));
        }
    }
    run(async {
        for reply in [false, true] {
            let peers = Peers::new().await;
            let scope = ConsumerScope::default();
            let drains: Drains = Arc::default();
            let (observed, destruction) = tokio::sync::oneshot::channel();
            let probe = Probe {
                drains: drains.clone(),
                observed: Some(observed),
            };
            let jobs = worker(&peers).on_check(move || {
                let _ = &probe;
            });
            let (retiring, release) = jobs.hold_next(Hold::Retirement);
            let view = scope
                .install(None, offline(&peers), &facilities(Arc::new(jobs)))
                .unwrap();
            let creating = tokio::spawn(async move { view.invoke_action(JOB, 3).await });
            let original = packet(&peers, b"INVOKE 3", None).await;
            creating.abort();
            assert!(creating.await.unwrap_err().is_cancelled());
            assert_eq!(retiring.await.unwrap(), original.addr);
            *drains.lock().unwrap() = Some((scope.remove(ID).unwrap(), scope.shutdown()));
            assert!(RawUdp::bind(original.addr).is_err());
            if reply {
                original.reply(&peers, b"ACCEPT").await;
            }
            release.send(()).unwrap();
            assert_eq!(destruction.await.unwrap(), (false, false));
            let (removed, shutdown) = drains.lock().unwrap().take().unwrap();
            removed.drained().await;
            shutdown.drained().await;
            assert!(RawUdp::bind(original.addr).is_ok());
        }
    });
}

#[test]
fn a_delayed_control_poll_preserves_the_first_of_close_and_deadline() {
    run(async {
        let peers = Peers::new().await;
        let host = integrated(Arc::new(worker(&peers)));
        consume(&host, &peers).await;
        for close_first in [true, false] {
            let client = host.consumed().client();
            let (job, token) = invoke(&client.get(ID).unwrap(), &peers).await;
            let deadline = Instant::now() + Duration::from_millis(150);
            let mut query = std::pin::pin!(job.query_until(deadline));
            poll_to_wait(query.as_mut()).await;
            let request = packet(&peers, b"QUERY", Some(token)).await;
            // This Query has already sent. Only close and expiry compete.
            client.revoke_sends().unwrap();
            if close_first {
                job.close();
                assert!(Instant::now() < deadline);
            }
            // Delay repolling the control until both local events occurred.
            async_io::Timer::at(deadline).await;
            job.close();
            let failure = query.await.unwrap_err();
            if close_first {
                assert!(matches!(failure.cause(), CoreError::Cancelled(_)));
            } else {
                assert!(matches!(failure.cause(), CoreError::TimedOut(_)));
            }
            assert!(failure.evidence().unwrap().submitted);
            assert!(RawUdp::bind(request.addr).is_ok());
        }
    });
}

#[test]
fn invalidation_between_queue_entry_and_wake_registration_is_observed() {
    use std::task::{Context, Wake, Waker};
    struct Invalidate(Arc<Worker>);
    impl Wake for Invalidate {
        fn wake(self: Arc<Self>) {
            // The fixture signals queue entry before subscribing to changes.
            // Invalidate synchronously inside that signal, with no later wake.
            self.0.change_cancel().unwrap();
        }
    }

    run(async {
        let peers = Peers::new().await;
        let jobs = Arc::new(worker(&peers));
        let host = integrated(jobs.clone());
        let view = consume(&host, &peers).await;
        let (job, _) = invoke(&view, &peers).await;
        let (mut queued, resume) = jobs.hold_next(Hold::BeforeSend);
        let waker = Waker::from(Arc::new(Invalidate(jobs.clone())));
        assert!(
            std::pin::Pin::new(&mut queued)
                .poll(&mut Context::from_waker(&waker))
                .is_pending()
        );
        let failure = job.cancel().await.unwrap_err();
        assert!(matches!(
            failure.cause(),
            CoreError::UnsupportedOperation(_)
        ));
        assert!(!failure.evidence().unwrap().submitted);
        assert!(resume.send(()).is_err());
        assert!(!jobs.busy(2) && RawUdp::bind(queued.await.unwrap()).is_ok());
        peers.quiet().await;
    });
}

#[test]
fn delayed_send_withdrawal_preserves_the_first_cause_on_invoke_and_cancel() {
    run(async {
        let peers = Peers::new().await;
        let jobs = Arc::new(worker(&peers));
        let host = integrated(jobs.clone());
        consume(&host, &peers).await;
        for (withdrawal_first, close_cancel) in
            [(false, false), (false, true), (true, false), (true, true)]
        {
            let client = host.consumed().client();
            let view = client.get(ID).unwrap();
            let (cancel_job, _) = invoke(&view, &peers).await;
            let (query_job, _) = invoke(&view, &peers).await;
            let deadline = Instant::now() + Duration::from_millis(150);
            let (queued, resume) = jobs.hold_next(Hold::BeforeSend);
            let mut invoke = std::pin::pin!(view.invoke_action_until(JOB, 3, deadline));
            poll_to_wait(invoke.as_mut()).await;
            let invoke_addr = queued.await.unwrap();
            let (queued, send) = jobs.hold_next(Hold::BeforeSend);
            let mut cancel = std::pin::pin!(cancel_job.cancel_until(deadline));
            poll_to_wait(cancel.as_mut()).await;
            let cancel_addr = queued.await.unwrap();
            // Exercise the same settlement after a third, later local event.
            let (queued, query_send) = jobs.hold_next(Hold::BeforeSend);
            let mut query = std::pin::pin!(query_job.query_until(deadline));
            poll_to_wait(query.as_mut()).await;
            let query_addr = queued.await.unwrap();
            if withdrawal_first {
                client.revoke_sends().unwrap();
                assert!(Instant::now() < deadline);
            }
            async_io::Timer::at(deadline).await;
            // A second successful withdrawal must keep the original instant.
            client.revoke_sends().unwrap();
            if close_cancel {
                cancel_job.close();
            } else {
                query_job.close();
            }
            for failure in [
                invoke.await.unwrap_err(),
                cancel.await.unwrap_err(),
                query.await.unwrap_err(),
            ] {
                assert!(!failure.evidence().unwrap().submitted);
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
            for release in [resume, send, query_send] {
                assert!(release.send(()).is_err());
            }
            for (lane, addr) in [invoke_addr, query_addr, cancel_addr]
                .into_iter()
                .enumerate()
            {
                assert!(!jobs.busy(lane) && RawUdp::bind(addr).is_ok());
            }
            peers.quiet().await;
        }
    });
}
