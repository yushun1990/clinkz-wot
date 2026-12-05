#[path = "../../../../../servient/finite/tests/support/composed_notification.rs"]
mod composed_fixture;
use super::*;
use clinkz_wot_core::{consumer::*, notification::*};
use clinkz_wot_servient_finite::notification::*;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, VecDeque},
    convert::Infallible,
    net::SocketAddr,
    rc::{Rc, Weak},
};

fn mixed(target: &str) -> clinkz_wot_td::thing::Thing {
    let mut td = serde_json::to_value(source(json!([{"href":target}]))).unwrap();
    td["actions"] = json!({"a":{"synchronous":true,"input":{"type":"integer"},"output":{"type":"integer"},"forms":[{"href":target,"op":"invokeaction"}]}});
    serde_json::from_value(td).unwrap()
}
fn finite(
    owner: &ConsumerInstance,
    execution: &ConsumerExecutionRegistry,
    definitions: &[Arc<ConsumerDefinition>],
    bank: Arc<HostResourceAccounts>,
) -> (StandaloneConsumerAssociation, ConsumerCalls) {
    let (defs, funding) = execution.install(definitions, bank.clone()).unwrap();
    StandaloneConsumerAssociation::try_new(owner.reference(), defs, funding, bank.clone())
        .map(|association| (association, ConsumerCalls::try_new(bank, 2).unwrap()))
        .unwrap_or_else(|e| panic!("{:?}", e.error()))
}
fn integer(n: &str) -> Option<Payload> {
    Some(Payload::new(n.as_bytes(), "application/json"))
}

#[test]
fn downstream_write_uses_its_own_native_completion_and_retains_late_success_without_replay() {
    for late in [false, true] {
        let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
        let probe = Arc::new(Probe::default());
        let (peer, target) = udp();
        let mut td = serde_json::to_value(source(json!([{"href":target}]))).unwrap();
        td["properties"]["a"]
            .as_object_mut()
            .unwrap()
            .remove("readOnly");
        let td = serde_json::from_value(td).unwrap();
        let registrations = registry(vec![registration(1, probe.clone())]);
        let prepared = prepare(&registrations.0, &td, bank.clone());
        assert_eq!(prepared.definitions().len(), 2);
        drop(td);
        let (preparation, execution) = registrations;
        drop(preparation);
        let owner = instance();
        let rt = {
            let bound = finite(&owner, &execution, prepared.definitions(), bank.clone());
            drop(prepared);
            bound
        };
        drop(execution);
        let mut read =
            rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
                .unwrap();
        assert!(
            read.poll(&mut Context::from_waker(Waker::noop()), now())
                .is_pending()
        );
        exchange(&peer, b"11");
        drop(poll(&mut read));
        drop(read);
        let mut call =
            rt.0.write_property(
                &rt.1,
                "a",
                Payload::new(b"7".as_slice(), "application/json"),
                Deadline::NONE,
                now(),
            )
            .unwrap_or_else(|_| panic!());
        assert!(
            call.poll(&mut Context::from_waker(Waker::noop()), now())
                .is_pending()
        );
        let mut bytes = [0; 256];
        let (n, from) = peer.recv_from(&mut bytes).unwrap();
        assert_eq!(&bytes[..n], b"WRITE /temperature 7\n");
        if late {
            probe.late_on_cancel.store(true, Ordering::Relaxed);
            call.cancel();
        }
        peer.send_to(b"WRITTEN", from).unwrap();
        let settlement = poll(&mut call);
        assert_eq!(settlement.result().is_ok(), !late);
        assert_eq!(settlement.operation(), Operation::WriteProperty);
        assert_eq!(settlement.consumer(), &owner.reference());
        assert_eq!(settlement.effect(), ConsumerEffect::Completed);
        assert!(
            matches!(settlement.native_outcome(),ConsumerNativeOutcome::Returned(Ok(o)) if o.data().is_none() && o.metadata().binding_response().unwrap().status_code().unwrap()==0)
        );
        assert!(bank.account(ResourceKind::CleanupBytesMax).used() > 0);
        drop(rt);
        assert!(bank.account(ResourceKind::EngineLiveBytesGlobalMax).used() > 0);
        drop(call);
        drop(settlement);
        clean(&bank);
        let port = *probe.ports.lock().unwrap().last().unwrap();
        drop(UdpSocket::bind(port).unwrap());
        peer.set_nonblocking(true).unwrap();
        assert!(
            matches!(peer.recv_from(&mut bytes),Err(e) if e.kind()==std::io::ErrorKind::WouldBlock)
        );
        assert_eq!(
            probe.starts.load(Ordering::Relaxed),
            2,
            "no warm recompilation or replay"
        );
    }
}

#[test]
fn same_named_property_and_action_have_distinct_definitions_inputs_results_and_warm_io() {
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let p = Arc::new(Probe::default());
    let (peer, target) = udp();
    let td = mixed(&target);
    let registrations = registry(vec![registration(1, p.clone())]);
    let prepared = prepare(&registrations.0, &td, bank.clone());
    assert_eq!(prepared.definitions().len(), 2);
    drop(td);
    let (preparation, execution) = registrations;
    drop(preparation);
    assert_eq!(p.compiler_drops.load(Ordering::Relaxed), 1);
    let peer = std::thread::spawn(move || {
        let mut bytes = [0; 256];
        for expected in [
            b"READ /temperature\n".as_slice(),
            b"INVOKE /temperature 7\n",
            b"INVOKE /temperature 8\n",
        ] {
            let (n, from) = peer.recv_from(&mut bytes).unwrap();
            assert_eq!(&bytes[..n], expected);
            peer.send_to(b"11", from).unwrap();
        }
    });
    let owner = instance();
    let rt = {
        let bound = finite(&owner, &execution, prepared.definitions(), bank.clone());
        drop(prepared);
        bound
    };
    drop(execution);
    let mut read =
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .unwrap();
    let result = poll(&mut read);
    assert_eq!(result.operation(), Operation::ReadProperty);
    assert!(matches!(
        result.affordance(),
        clinkz_wot_core::thing::AffordanceSite::Property("a")
    ));
    drop(result);
    for n in ["7", "8"] {
        let mut call =
            rt.0.invoke_action(&rt.1, "a", integer(n), Deadline::NONE, now())
                .unwrap_or_else(|e| panic!("{:?}", e));
        let result = poll(&mut call);
        assert_eq!(result.consumer(), &owner.reference());
        assert_eq!(result.operation(), Operation::InvokeAction);
        assert!(matches!(
            result.affordance(),
            clinkz_wot_core::thing::AffordanceSite::Action("a")
        ));
        assert_eq!(&*result.result().unwrap().data().unwrap().body, b"11");
    }
    assert_eq!(p.starts.load(Ordering::Relaxed), 2, "no warm compilation");
    drop(read);
    drop(rt);
    clean(&bank);
    peer.join().unwrap();
}

#[test]
fn action_roles_refuse_missing_invalid_oversize_input_and_unsupported_continuations_before_io() {
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let p = Arc::new(Probe::default());
    let (_peer, target) = udp();
    let mut value = serde_json::to_value(mixed(&target)).unwrap();
    value["actions"]["unknown"] = value["actions"]["a"].clone();
    value["actions"]["unknown"]
        .as_object_mut()
        .unwrap()
        .remove("synchronous");
    value["actions"]["continuing"] = value["actions"]["a"].clone();
    value["actions"]["continuing"]["synchronous"] = json!(false);
    value["actions"]["a"]["forms"][0]["op"] =
        json!(["invokeaction", "queryaction", "cancelaction"]);
    let td = serde_json::from_value(value).unwrap();
    let registrations = registry(vec![registration(1, p.clone())]);
    // Complete-interface admission refuses unsupported continuing Action controls on the finite path.
    assert!(matches!(
        registrations
            .0
            .prepare(
                &td,
                &ConsumerPreparationCapacity::in_host_pool(&bank),
                Default::default()
            )
            .map_err(ConsumerPreparationError::into_core),
        Err(CoreError::UnsupportedOperation(_))
    ));
    let report = registrations
        .0
        .inspect(
            &td,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            Default::default(),
        )
        .map_err(ConsumerPreparationError::into_core)
        .unwrap();
    assert_eq!(
        report
            .entries()
            .iter()
            .filter(|s| matches!(
                s.site,
                clinkz_wot_planning::producer_composition::FormSite::Action(_)
            ) && !matches!(s.qualification, ConsumerQualification::Qualified(_)))
            .count(),
        4
    );
    drop(report);
    let prepared = registrations
        .0
        .prepare_required(
            &td,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            &[
                ConsumerOperation {
                    site: AffordanceSite::Property("a"),
                    operation: Operation::ReadProperty,
                    selector: ConsumerSelector::default(),
                },
                ConsumerOperation {
                    site: AffordanceSite::Action("a"),
                    operation: Operation::InvokeAction,
                    selector: ConsumerSelector::default(),
                },
            ],
        )
        .unwrap();
    assert_eq!(prepared.definitions().len(), 2);
    let owner = instance();
    let rt = {
        let bound = finite(
            &owner,
            &registrations.1,
            prepared.definitions(),
            bank.clone(),
        );
        drop(prepared);
        bound
    };
    let baseline = bank.account(ResourceKind::EngineLiveBytesGlobalMax).used();
    for input in [None, integer("false"), integer(&"7".repeat(1025))] {
        let original = input.clone();
        let error =
            rt.0.invoke_action(&rt.1, "a", input, Deadline::NONE, now())
                .err()
                .unwrap();
        assert_eq!(error.into_input(), original);
        assert_eq!(
            bank.account(ResourceKind::EngineLiveBytesGlobalMax).used(),
            baseline
        );
    }
    assert!(
        rt.0.invoke_action(&rt.1, "continuing", integer("7"), Deadline::NONE, now())
            .is_err()
    );
    assert_eq!(p.native.load(Ordering::Relaxed), 0);
    drop(rt);
    clean(&bank);
}

#[test]
fn action_absent_data_roles_allow_empty_success_but_reject_unexpected_output() {
    for explicit_form_media in [false, true] {
        for explicit_response_media in [false, true] {
            for reply in [b"".as_slice(), b"11"] {
                let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
                let p = Arc::new(Probe::default());
                let (peer, target) = udp();
                let mut value = serde_json::to_value(mixed(&target)).unwrap();
                value["actions"]["a"]
                    .as_object_mut()
                    .unwrap()
                    .remove("input");
                value["actions"]["a"]
                    .as_object_mut()
                    .unwrap()
                    .remove("output");
                if explicit_form_media {
                    value["actions"]["a"]["forms"][0]["contentType"] = json!("application/json");
                }
                if explicit_response_media {
                    value["actions"]["a"]["forms"][0]["response"] =
                        json!({"contentType":"application/json"});
                }
                let td = serde_json::from_value(value).unwrap();
                let registrations = registry(vec![registration(1, p.clone())]);
                let owner = instance();
                let rt = finite(
                    &owner,
                    &registrations.1,
                    prepare(&registrations.0, &td, bank.clone()).definitions(),
                    bank.clone(),
                );
                let mut call =
                    rt.0.invoke_action(&rt.1, "a", None, Deadline::NONE, now())
                        .unwrap_or_else(|_| panic!());
                let mut cx = Context::from_waker(Waker::noop());
                assert!(call.poll(&mut cx, now()).is_pending());
                let mut bytes = [0; 256];
                let (n, from) = peer.recv_from(&mut bytes).unwrap();
                assert_eq!(&bytes[..n], b"INVOKE /temperature\n");
                peer.send_to(reply, from).unwrap();
                let mut result = None;
                for _ in 0..100 {
                    if let Poll::Ready(Ok(settlement)) = call.poll(&mut cx, now()) {
                        result = Some(settlement);
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                let result = result.expect("absent output role must settle without codec credit");
                assert_eq!(result.result().is_ok(), reply.is_empty());
                assert_eq!(p.validates.load(Ordering::Relaxed), 0);
                if !reply.is_empty() {
                    assert!(result.rejected_output().is_some());
                }
                drop(result);
                drop(call);
                drop(rt);
                clean(&bank);
            }
        }
    }
}

#[test]
fn action_without_output_declines_unqualified_different_response_media_before_native_start() {
    for response in [
        json!({"response":{"contentType":"image/jpeg"}}),
        json!({"additionalResponses":[{"contentType":"image/jpeg","success":true}]}),
    ] {
        let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
        let p = Arc::new(Probe::default());
        let (_peer, target) = udp();
        let mut value = serde_json::to_value(mixed(&target)).unwrap();
        value["actions"]["a"]
            .as_object_mut()
            .unwrap()
            .remove("output");
        value["actions"]["a"]["forms"][0]
            .as_object_mut()
            .unwrap()
            .extend(response.as_object().unwrap().clone());
        let td = serde_json::from_value(value).unwrap();
        let registrations = registry(vec![registration(1, p.clone())]);
        let starts_before = p.starts.load(Ordering::Relaxed);
        assert!(matches!(
            registrations
                .0
                .prepare(
                    &td,
                    &ConsumerPreparationCapacity::in_host_pool(&bank),
                    Default::default()
                )
                .map_err(ConsumerPreparationError::into_core),
            Err(CoreError::UnsupportedOperation(_))
        ));
        let report = registrations
            .0
            .inspect(
                &td,
                &ConsumerPreparationCapacity::in_host_pool(&bank),
                Default::default(),
            )
            .map_err(ConsumerPreparationError::into_core)
            .unwrap();
        let action = report
            .entries()
            .iter()
            .find(|s| s.operation == Operation::InvokeAction)
            .unwrap();
        assert!(!matches!(
            action.qualification,
            ConsumerQualification::Qualified(_)
        ));
        drop(report);
        assert_eq!(
            p.starts.load(Ordering::Relaxed) - starts_before,
            2,
            "only Property a compiled during prepare+inspect; InvokeAction declined before native start"
        );
        assert_eq!(p.native.load(Ordering::Relaxed), 0);
        clean(&bank);
    }
}

#[test]
fn unread_validated_result_rechecks_permission_without_repeating_decoding() {
    for change in [
        "none",
        "revoke",
        "drop",
        "cancel",
        "access",
        "configuration",
        "data",
    ] {
        let p = Arc::new(Probe::default());
        let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
        let (peer, target) = udp();
        let registrations = registry(vec![registration(1, p.clone())]);
        let mut owner = Some(instance());
        let original = owner.as_ref().unwrap().reference();
        let rt = finite(
            owner.as_ref().unwrap(),
            &registrations.1,
            prepare(
                &registrations.0,
                &source(json!([{"href":target}])),
                bank.clone(),
            )
            .definitions(),
            bank.clone(),
        );
        let mut call =
            rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
                .unwrap();
        let mut cx = Context::from_waker(Waker::noop());
        let _ = call.progress(&mut cx, now());
        exchange(&peer, b"7");
        for _ in 0..100 {
            let _ = call.progress(&mut cx, now());
            if p.validates.load(Ordering::Relaxed) != 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(
            p.validates.load(Ordering::Relaxed),
            1,
            "{change}: result validated once before final-probe yield"
        );
        match change {
            "none" => {}
            "revoke" => owner.as_ref().unwrap().revoke(),
            "drop" => drop(owner.take()),
            "cancel" => call.cancel(),
            "access" => p.denied.store(true, Ordering::Relaxed),
            "configuration" => p.changed.store(true, Ordering::Relaxed),
            "data" => p.data_lost.set_available(false),
            _ => unreachable!(),
        }
        let charged: Vec<_> = ResourceKind::ALL
            .iter()
            .map(|&kind| bank.account(kind).used())
            .collect();
        assert!(!rt.1.is_idle());
        // Collection checks current permission for the retained original value.
        let Poll::Ready(Ok(result)) = call.poll(&mut cx, now()) else {
            panic!("{change}: unread result must settle");
        };
        assert_eq!(result.consumer(), &original);
        match change {
            "none" => assert!(result.result().is_ok()),
            "revoke" | "drop" => assert!(matches!(result.result(), Err(CoreError::StaleHandle(_)))),
            "cancel" => assert!(matches!(result.result(), Err(CoreError::Cancelled(_)))),
            _ => assert!(matches!(result.result(), Err(CoreError::Validation(_)))),
        }
        assert!(matches!(
            result.native_outcome(),
            ConsumerNativeOutcome::Returned(Ok(_))
        ));
        assert_eq!(p.validates.load(Ordering::Relaxed), 1);
        assert_eq!(p.calls.load(Ordering::Relaxed), 1);
        assert_eq!(
            charged,
            ResourceKind::ALL
                .iter()
                .map(|&kind| bank.account(kind).used())
                .collect::<Vec<_>>()
        );
        drop(result);
        assert_eq!(p.calls.load(Ordering::Relaxed), 1);
        drop(call);
        drop(rt);
        clean(&bank);
    }
}

#[test]
fn instance_and_operation_policy_and_callback_revocation_are_checked_before_effects() {
    struct Scope {
        inner: Arc<dyn ConsumerAccessService>,
        allowed: ConsumerInstanceRef,
        owner: Arc<ConsumerInstance>,
        revoke: std::sync::atomic::AtomicBool,
    }
    impl ConsumerAccessService for Scope {
        fn qualification_revision(&self) -> u64 {
            self.inner.qualification_revision()
        }

        fn authorize(
            &self,
            id: BindingRegistrationIdentity,
            target: &str,
            op: Operation,
        ) -> CoreResult<()> {
            self.inner.authorize(id, target, op)
        }
        fn authorize_instance(
            &self,
            consumer: &ConsumerInstanceRef,
            id: BindingRegistrationIdentity,
            target: &str,
            op: Operation,
        ) -> CoreResult<()> {
            if self.revoke.swap(false, Ordering::Relaxed) {
                self.owner.revoke();
            }
            if consumer != &self.allowed || op == Operation::InvokeAction {
                return Err(invalid());
            }
            self.authorize(id, target, op)
        }
        fn work(&self) -> u64 {
            self.inner.work()
        }
        fn retained_bytes(&self) -> u64 {
            self.inner.retained_bytes() + 128
        }
    }
    let owner = Arc::new(instance());
    let foreign = instance();
    let p = Arc::new(Probe::default());
    let (_peer, target) = udp();
    let td = mixed(&target);
    let mut registration = registration(1, p.clone());
    let policy = Arc::new(Scope {
        inner: registration.1.services.access.clone(),
        allowed: owner.reference(),
        owner: owner.clone(),
        revoke: std::sync::atomic::AtomicBool::new(false),
    });
    registration.1.services.access = policy.clone();
    let registrations = registry(vec![registration]);
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let rt = finite(
        &owner,
        &registrations.1,
        prepare(&registrations.0, &td, bank.clone()).definitions(),
        bank.clone(),
    );
    let other = finite(
        &foreign,
        &registrations.1,
        prepare(&registrations.0, &td, bank.clone()).definitions(),
        bank.clone(),
    );
    assert!(
        other
            .0
            .read_property(&other.1, "a", Deadline::NONE, now())
            .is_err()
    );
    assert_eq!(
        rt.0.invoke_action(&rt.1, "a", integer("7"), Deadline::NONE, now())
            .err()
            .unwrap()
            .into_input(),
        integer("7")
    );
    policy.revoke.store(true, Ordering::Relaxed);
    assert!(matches!(
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now()).err(),
        Some(CoreError::StaleHandle(_))
    ));
    assert_eq!(p.native.load(Ordering::Relaxed), 0);
    drop(rt);
    drop(other);
    clean(&bank);
}

#[test]
fn input_and_result_codec_callbacks_recheck_both_authority_and_changed_policy() {
    struct RevokeData {
        inner: Arc<dyn ConsumerDataService>,
        owner: Arc<ConsumerInstance>,
        denied: Option<Arc<Probe>>,
    }
    impl ConsumerDataService for RevokeData {
        fn minimum_body_bytes(&self, body: ConsumerDataBody<'_>, media: &str) -> Option<u64> {
            self.inner.minimum_body_bytes(body, media)
        }
        fn qualification_revision(&self) -> u64 {
            self.inner.qualification_revision()
        }

        fn content_type(&self) -> &str {
            self.inner.content_type()
        }
        fn validate(
            &self,
            schema: &clinkz_wot_core::data_schema::PreparedSchema,
            payload: &Payload,
        ) -> CoreResult<()> {
            self.inner.validate(schema, payload)?;
            if let Some(probe) = &self.denied {
                probe.denied.store(true, Ordering::Relaxed);
            } else {
                self.owner.revoke();
            }
            Ok(())
        }
        fn policy(&self) -> ConsumerDataPolicy {
            self.inner.policy()
        }
        fn supports_schema(&self, schema: &clinkz_wot_core::data_schema::PreparedSchema) -> bool {
            self.inner.supports_schema(schema)
        }
    }
    for (input_callback, change_policy) in
        [(true, false), (true, true), (false, false), (false, true)]
    {
        let owner = Arc::new(instance());
        let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
        let p = Arc::new(Probe::default());
        let (peer, target) = udp();
        let mut registration = registration(1, p.clone());
        registration.1.services.data = Arc::new(RevokeData {
            inner: registration.1.services.data.clone(),
            owner: owner.clone(),
            denied: change_policy.then(|| p.clone()),
        });
        let registrations = registry(vec![registration]);
        let rt = finite(
            &owner,
            &registrations.1,
            prepare(&registrations.0, &mixed(&target), bank.clone()).definitions(),
            bank.clone(),
        );
        if input_callback {
            let rejected =
                rt.0.invoke_action(&rt.1, "a", integer("7"), Deadline::NONE, now())
                    .err()
                    .unwrap();
            assert_eq!(
                matches!(rejected.error().error(), CoreError::StaleHandle(_)),
                !change_policy
            );
            assert_eq!(rejected.into_input(), integer("7"));
            assert_eq!(p.native.load(Ordering::Relaxed), 0);
        } else {
            let peer = std::thread::spawn(move || exchange(&peer, b"7"));
            let mut call =
                rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
                    .unwrap();
            let result = poll(&mut call);
            assert!(result.result().is_err());
            assert_eq!(
                matches!(result.result(), Err(CoreError::StaleHandle(_))),
                !change_policy
            );
            assert!(matches!(
                result.native_outcome(),
                ConsumerNativeOutcome::Returned(Ok(_))
            ));
            peer.join().unwrap();
        }
        drop(rt);
        clean(&bank);
    }
}

#[test]
fn cancelled_action_releases_its_socket_and_retains_the_original_input_result_and_quota() {
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let p = Arc::new(Probe::default());
    p.late_on_cancel.store(true, Ordering::Relaxed);
    let (peer, target) = udp();
    let registrations = registry(vec![registration(1, p.clone())]);
    let owner = instance();
    let rt = finite(
        &owner,
        &registrations.1,
        prepare(&registrations.0, &mixed(&target), bank.clone()).definitions(),
        bank.clone(),
    );
    let baseline = bank.account(ResourceKind::EngineLiveBytesGlobalMax).used();
    let mut call =
        rt.0.invoke_action(&rt.1, "a", integer("7"), Deadline::NONE, now())
            .unwrap_or_else(|_| panic!());
    assert!(
        call.poll(&mut Context::from_waker(Waker::noop()), now())
            .is_pending()
    );
    let mut bytes = [0; 256];
    let (n, from) = peer.recv_from(&mut bytes).unwrap();
    assert_eq!(&bytes[..n], b"INVOKE /temperature 7\n");
    call.cancel();
    peer.send_to(b"17", from).unwrap();
    let late = poll(&mut call);
    assert_eq!(late.operation(), Operation::InvokeAction);
    assert_eq!(late.effect(), ConsumerEffect::Unknown);
    assert!(matches!(late.result(), Err(CoreError::Cancelled(_))));
    assert!(matches!(
        late.native_outcome(),
        ConsumerNativeOutcome::Returned(Ok(_))
    ));
    assert!(bank.account(ResourceKind::EngineLiveBytesGlobalMax).used() > baseline);
    assert_eq!(p.calls.load(Ordering::Relaxed), 1);
    drop(UdpSocket::bind(from).expect("acknowledged exchange released its socket"));
    drop(late);
    assert_eq!(p.calls.load(Ordering::Relaxed), 1);
    drop(call);
    drop(rt);
    clean(&bank);
}

// A test-only native observation facet. The Binding owns the shared socket,
// matching keys and bounded per-participation queues. Core sees no datagram case.
type Inbox = Rc<RefCell<VecDeque<Payload>>>;
struct Hub {
    socket: UdpSocket,
    peer: SocketAddr,
    next: Cell<u64>,
    receivers: RefCell<BTreeMap<u64, Weak<RefCell<VecDeque<Payload>>>>>,
    deny: Cell<bool>,
    hook: RefCell<Option<Box<dyn FnOnce()>>>,
    closes: Cell<usize>,
}
#[derive(Clone)]
struct Observe(Rc<Hub>);
struct Participation {
    hub: Rc<Hub>,
    inbox: Inbox,
    key: u64,
    id: NotificationIdentity,
}
impl ConsumerNotificationBinding for Observe {
    type Program = ();
    type Configuration = u8;
    type Participation = Participation;
    fn identity(&self) -> (BindingId, BindingGeneration) {
        (BindingId::new(70), BindingGeneration::INITIAL)
    }
    fn configuration(&self) -> &u8 {
        &1
    }
    fn support(&self, _: &(), kind: NotificationKind) -> CoreResult<NotificationSupport> {
        assert_eq!(kind, NotificationKind::PropertyObservation);
        Ok(NotificationSupport {
            event_responses: false,
            cancellation: false,
        })
    }
    fn prepare(
        &mut self,
        _: (),
        id: &NotificationIdentity,
    ) -> Result<Participation, BindingInputRejection<()>> {
        let key = self.0.next.get();
        self.0.next.set(key.checked_add(1).unwrap());
        let inbox = Rc::new(RefCell::new(VecDeque::with_capacity(2)));
        self.0
            .receivers
            .borrow_mut()
            .insert(key, Rc::downgrade(&inbox));
        Ok(Participation {
            hub: self.0.clone(),
            inbox,
            key,
            id: id.clone(),
        })
    }
}
impl NotificationParticipation for Participation {
    type Response = Infallible;
    fn poll_start(&mut self, _: &mut Context<'_>, _: &SubscriptionInput) -> Poll<CoreResult<()>> {
        self.hub
            .socket
            .send_to(format!("OBSERVE {}", self.key).as_bytes(), self.hub.peer)
            .unwrap();
        Poll::Ready(Ok(()))
    }
    fn poll_next(
        &mut self,
        _: &mut Context<'_>,
        _: usize,
    ) -> Poll<CoreResult<NotificationSignal<Infallible>>> {
        let mut bytes = [0; 128];
        match self.hub.socket.recv_from(&mut bytes) {
            Ok((n, from)) => {
                assert_eq!(from, self.hub.peer);
                let (key, value) = std::str::from_utf8(&bytes[..n])
                    .unwrap()
                    .split_once(':')
                    .unwrap();
                if let Some(inbox) = self
                    .hub
                    .receivers
                    .borrow()
                    .get(&key.parse().unwrap())
                    .and_then(Weak::upgrade)
                {
                    let mut inbox = inbox.borrow_mut();
                    assert!(inbox.len() < 2, "native test envelope");
                    inbox.push_back(Payload::new(value.as_bytes(), "application/json"));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            other => panic!("{other:?}"),
        }
        if let Some(hook) = self.hub.hook.borrow_mut().take() {
            hook();
        }
        self.inbox
            .borrow_mut()
            .pop_front()
            .map_or(Poll::Pending, |data| {
                Poll::Ready(Ok(NotificationSignal::Data(NativeNotification {
                    recipient: self.id.clone(),
                    target: AffordanceTarget::Property(Arc::from("a")),
                    data: Some(data),
                    response: None,
                })))
            })
    }
    fn poll_close(
        &mut self,
        _: &mut Context<'_>,
        cancel: Option<&CancellationInput>,
    ) -> Poll<CoreResult<RemoteCancellation>> {
        assert!(cancel.is_none());
        self.hub.closes.set(self.hub.closes.get() + 1);
        Poll::Ready(Ok(RemoteCancellation::Unsupported))
    }
    fn abort_local(self) {
        self.hub.receivers.borrow_mut().remove(&self.key);
    }
}
struct Access(Rc<Hub>);
impl NotificationAuthorizer for Access {
    fn authorize(
        &self,
        request: NotificationAuthorization<'_>,
    ) -> CoreResult<NotificationDecision> {
        assert!(request.recipient.consumer.is_current());
        if self.0.deny.get() {
            Err(invalid())
        } else {
            Ok(NotificationDecision::Allow)
        }
    }
}
struct Observations {
    inner: RawNotificationServient<Observe, Access>,
    consumer: ConsumerInstanceRef,
    hub: Rc<Hub>,
}
impl core::ops::Deref for Observations {
    type Target = RawNotificationServient<Observe, Access>;
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}
impl core::ops::DerefMut for Observations {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}
fn observations(owner: &ConsumerInstance, hub: Rc<Hub>) -> Observations {
    Observations {
        inner: RawNotificationServient::try_new(RawNotificationLimits {
            subscriptions: 2,
            queue_items: 2,
            queue_payload_bytes: 1024,
            payload_backing_bytes: 512,
            control_backing_bytes: 0,
            target_name_bytes: 256,
            engine_bytes: 32768,
        })
        .unwrap(),
        consumer: owner.reference(),
        hub,
    }
}

fn hub(peer: SocketAddr) -> Rc<Hub> {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.set_nonblocking(true).unwrap();
    Rc::new(Hub {
        socket,
        peer,
        next: Cell::new(0),
        receivers: RefCell::new(BTreeMap::new()),
        deny: Cell::new(false),
        hook: RefCell::new(None),
        closes: Cell::new(0),
    })
}
fn subscribe(root: &mut Observations) -> NotificationCursor {
    let context = RawNotificationContext::try_new(
        Observe(root.hub.clone()),
        1,
        Access(root.hub.clone()),
        root.consumer.clone(),
        None,
    )
    .unwrap_or_else(|_| panic!());
    root.inner
        .subscribe(
            RawNotificationRequest {
                target: AffordanceTarget::Property(Arc::from("a")),
                kind: NotificationKind::PropertyObservation,
                subscription: SubscriptionInput(None),
                responses: ResponseRequirement::None,
                overflow: NotificationOverflow::Terminate,
            },
            (),
            context,
            &mut work(),
        )
        .unwrap_or_else(|_| panic!())
}
fn progress(root: &mut Observations, cursor: &NotificationCursor) -> NotificationState {
    root.progress(
        cursor.identity(),
        &mut Context::from_waker(Waker::noop()),
        &mut work(),
    )
    .unwrap()
}
fn deliver(root: &mut Observations, cursor: &mut NotificationCursor) {
    let start = Instant::now();
    loop {
        progress(root, cursor);
        if let Some(view) = root.front(cursor, &mut work()).unwrap() {
            assert_eq!(view.data.unwrap().body, b"17");
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(5));
        std::thread::yield_now();
    }
}

#[test]
fn owner_cleanup_drains_external_revocation_with_retained_cursor_and_preserves_sibling() {
    for cause in ["revoke", "drop", "stop_then_revoke"] {
        let peer = UdpSocket::bind("127.0.0.1:0").unwrap();
        let hub = hub(peer.local_addr().unwrap());
        let local = hub.socket.local_addr().unwrap();
        let mut owner = Some(instance());
        let sibling_owner = instance();
        let mut root = observations(owner.as_ref().unwrap(), hub.clone());
        let baseline = root.reserved_engine_bytes();
        let cursor = subscribe(&mut root);
        assert_eq!(progress(&mut root, &cursor), NotificationState::Active);
        let mut sibling = observations(&sibling_owner, hub.clone());
        let mut sibling_cursor = subscribe(&mut sibling);
        assert_eq!(
            progress(&mut sibling, &sibling_cursor),
            NotificationState::Active
        );
        match cause {
            "revoke" => owner.as_ref().unwrap().revoke(),
            "drop" => drop(owner.take()),
            "stop_then_revoke" => {
                cursor.stop_handle().request_stop();
                owner.as_ref().unwrap().revoke();
            }
            _ => unreachable!(),
        }
        let mut cx = Context::from_waker(Waker::noop());
        assert_eq!(
            root.status(cursor.identity()).unwrap().state,
            NotificationState::Closing
        );
        assert!(root.step_cleanup(&mut cx, &mut WorkBudget::new()).is_err());
        assert_eq!(hub.closes.get(), 0);
        assert_eq!(root.retained_subscriptions(), 1);
        let mut result = None;
        for _ in 0..8 {
            if let Some(settlement) = root.step_cleanup(&mut cx, &mut work()).unwrap() {
                result = Some(settlement);
                break;
            }
        }
        let result = result.expect("owner cleanup must observe independent Consumer revocation");
        assert_eq!(
            &result.identity,
            cursor.identity(),
            "the original cursor is still retained"
        );
        if cause == "stop_then_revoke" {
            assert!(matches!(result.first_cause, Some(CoreError::Cancelled(_))));
        } else {
            assert!(matches!(
                result.first_cause,
                Some(CoreError::StaleHandle(_))
            ));
        }
        assert_eq!(result.remote_cancellation, RemoteCancellation::Unsupported);
        assert_eq!(hub.closes.get(), 1);
        assert_eq!(root.retained_subscriptions(), 0);
        assert_eq!(root.reserved_engine_bytes(), baseline);
        assert!(root.status(cursor.identity()).is_err());
        assert_eq!(hub.receivers.borrow().len(), 1);
        assert!(hub.receivers.borrow().contains_key(&1));
        peer.send_to(b"1:17", local).unwrap();
        deliver(&mut sibling, &mut sibling_cursor);
        drop(root);
        drop(sibling);
        drop(hub);
        drop(UdpSocket::bind(local).expect("shared physical owner releases its final socket"));
    }
}

#[test]
fn one_consumer_fences_calls_and_notifications_without_retargeting_replacement_or_stopping_siblings()
 {
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let p = Arc::new(Probe::default());
    p.late_on_cancel.store(true, Ordering::Relaxed);
    let (peer, target) = udp();
    let observation_peer = UdpSocket::bind("127.0.0.1:0").unwrap();
    observation_peer
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let hub = hub(observation_peer.local_addr().unwrap());
    let local = hub.socket.local_addr().unwrap();
    let owner = instance();
    let sibling_owner = instance();
    assert_ne!(
        owner.reference(),
        sibling_owner.reference(),
        "same numeric slot is not the same incarnation"
    );
    let registrations = registry(vec![registration(1, p.clone())]);
    let td = mixed(&target);
    let rt = finite(
        &owner,
        &registrations.1,
        prepare(&registrations.0, &td, bank.clone()).definitions(),
        bank.clone(),
    );
    let mut first = observations(&owner, hub.clone());
    let mut sibling = observations(&sibling_owner, hub.clone());
    let mut a = subscribe(&mut first);
    let mut b = subscribe(&mut sibling);
    assert_eq!(a.identity().consumer, rt.0.consumer());
    assert_eq!(progress(&mut first, &a), NotificationState::Active);
    assert_eq!(progress(&mut sibling, &b), NotificationState::Active);
    assert!(
        first.front(&mut a, &mut work()).unwrap().is_none(),
        "no invented initial value"
    );
    let mut bytes = [0; 128];
    for _ in 0..2 {
        observation_peer.recv_from(&mut bytes).unwrap();
    }
    observation_peer.send_to(b"0:17", local).unwrap();
    deliver(&mut first, &mut a);
    let mut call =
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .unwrap();
    let mut cx = Context::from_waker(Waker::noop());
    assert!(!rt.1.is_idle());
    assert!(call.poll(&mut cx, now()).is_pending());
    exchange(&peer, b"7");
    drop(owner); // sole logical authority; all retained references now fence
    assert!(first.front(&mut a, &mut WorkBudget::new()).is_err());
    let late = poll(&mut call);
    assert!(matches!(
        late.first_cause(),
        Some(CoreError::StaleHandle(_))
    ));
    assert!(matches!(
        late.native_outcome(),
        ConsumerNativeOutcome::Returned(Ok(_))
    ));
    let replacement = instance();
    assert_ne!(late.consumer(), &replacement.reference());
    let mut replacement_root = observations(&replacement, hub.clone());
    assert!(
        replacement_root.front(&mut a, &mut work()).is_err(),
        "foreign cursor cannot retarget"
    );
    drop(replacement_root);
    for _ in 0..6 {
        progress(&mut first, &a);
    }
    let closed = first.take_settlement(a.identity()).unwrap();
    assert_eq!(closed.remote_cancellation, RemoteCancellation::Unsupported);
    assert!(matches!(
        closed.first_cause,
        Some(CoreError::StaleHandle(_))
    ));
    assert!(hub.receivers.borrow().contains_key(&1));
    observation_peer.send_to(b"1:17", local).unwrap();
    deliver(&mut sibling, &mut b);
    rt.1.begin_close();
    assert!(sibling_owner.reference().is_current());
    drop(late);
    drop(call);
    drop(rt);
    drop(first);
    drop(sibling);
    drop(hub);
    clean(&bank);
    drop(UdpSocket::bind(local).expect("shared socket released after final native owner"));
}

#[test]
fn closing_finite_facet_keeps_same_consumers_notification_live_and_callback_revoke_fences_late_data()
 {
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let p = Arc::new(Probe::default());
    let (_peer, target) = udp();
    let owner = Rc::new(instance());
    let registrations = registry(vec![registration(1, p)]);
    let rt = finite(
        &owner,
        &registrations.1,
        prepare(&registrations.0, &mixed(&target), bank.clone()).definitions(),
        bank.clone(),
    );
    let peer = UdpSocket::bind("127.0.0.1:0").unwrap();
    let hub = hub(peer.local_addr().unwrap());
    let local = hub.socket.local_addr().unwrap();
    let mut notifications = observations(&owner, hub.clone());
    let mut cursor = subscribe(&mut notifications);
    progress(&mut notifications, &cursor);
    rt.1.begin_close();
    drop(rt);
    peer.send_to(b"0:17", local).unwrap();
    deliver(&mut notifications, &mut cursor);
    notifications.advance(&mut cursor, &mut work()).unwrap();
    let revoke = owner.clone();
    *hub.hook.borrow_mut() = Some(Box::new(move || revoke.revoke()));
    peer.send_to(b"0:99", local).unwrap();
    assert_eq!(
        progress(&mut notifications, &cursor),
        NotificationState::Closing
    );
    assert!(notifications.front(&mut cursor, &mut work()).is_err());
    assert!(
        notifications
            .status(cursor.identity())
            .unwrap()
            .has_retained_handoff
    );
    for _ in 0..6 {
        progress(&mut notifications, &cursor);
    }
    assert!(matches!(
        notifications
            .take_settlement(cursor.identity())
            .unwrap()
            .first_cause,
        Some(CoreError::StaleHandle(_))
    ));
    clean(&bank);
}

struct ObserveAccess;
thread_local! {
    static ON_ACCESS_DROP: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
}
impl Drop for ObserveAccess {
    fn drop(&mut self) {
        if let Some(callback) = ON_ACCESS_DROP.take() {
            callback();
        }
    }
}
impl ConsumerAccessService for ObserveAccess {
    fn qualification_revision(&self) -> u64 {
        0
    }

    fn authorize(
        &self,
        id: BindingRegistrationIdentity,
        endpoint: &str,
        op: Operation,
    ) -> CoreResult<()> {
        assert_eq!(id.binding_id(), BindingId::new(70));
        assert!(endpoint.starts_with("testobserve://127.0.0.1:"));
        assert!(matches!(
            op,
            Operation::ObserveProperty | Operation::UnobserveProperty
        ));
        Ok(())
    }
    fn authorize_instance(
        &self,
        consumer: &ConsumerInstanceRef,
        id: BindingRegistrationIdentity,
        endpoint: &str,
        op: Operation,
    ) -> CoreResult<()> {
        assert!(consumer.is_current());
        self.authorize(id, endpoint, op)
    }
    fn work(&self) -> u64 {
        1
    }
    fn retained_bytes(&self) -> u64 {
        0
    }
}
// A downstream Cargo-linked Binding implements the same typed Property facet.
impl ConsumerNotificationPreparation for Observe {
    fn registration_identity(&self) -> BindingRegistrationIdentity {
        BindingRegistrationIdentity::new(
            BindingId::new(70),
            BindingGeneration::INITIAL,
            BindingConfigurationDigest::new([70; 32]),
            BindingArtifactCompatibility::new(*b"downstream-obs01"),
            0,
        )
    }
    fn preparation_bounds(&self) -> ConsumerPreparationBounds {
        ConsumerPreparationBounds {
            work: 256,
            temporary_bytes: 256,
            retained_bytes: 256,
        }
    }
    fn compile_notification_form(
        &self,
        input: ConsumerNotificationInput<'_>,
    ) -> CoreResult<Option<()>> {
        if input.facts.content_coding.is_some() {
            return Ok(None);
        }
        assert_eq!(input.target, &AffordanceTarget::Property(Arc::from("a")));
        assert_eq!(input.schemas.kind(), NotificationKind::PropertyObservation);
        assert_eq!(input.endpoint, format!("testobserve://{}", self.0.peer));
        assert!(input.document.property().observable);
        Ok(Some(()))
    }
}
fn prepared_observations(
    owner: &ConsumerInstance,
    hub: &Rc<Hub>,
    bank: &Arc<HostResourceAccounts>,
) -> composed_fixture::NotificationFixture<Observe> {
    let definition = {
        let mut td = serde_json::to_value(source(
            json!([{"href":format!("testobserve://{}",hub.peer),"op":"observeproperty"}]),
        ))
        .unwrap();
        td["properties"]["a"]["observable"] = json!(true);
        let thing = serde_json::from_value(td).unwrap();
        let registry = ConsumerNotificationRegistry::try_new(
            vec![ConsumerNotificationRegistration {
                binding: Observe(hub.clone()),
                services: ConsumerServices {
                    data: services(Arc::new(Probe::default())).data,
                    access: Arc::new(ObserveAccess),
                },
            }],
            bank,
        )
        .unwrap();
        registry
            .prepare_notification(
                &thing,
                &AffordanceTarget::Property(Arc::from("a")),
                NotificationKind::PropertyObservation,
                ConsumerSelector::default(),
                &GatewayDefaultV1::LIMITS,
                bank.clone(),
                &mut work(),
            )
            .unwrap()
    };
    composed_fixture::NotificationFixture::try_new(
        owner.reference(),
        definition,
        Arc::new(ObserveAccess),
        RawNotificationLimits {
            subscriptions: 2,
            queue_items: 2,
            queue_payload_bytes: 1024,
            payload_backing_bytes: 512,
            control_backing_bytes: 0,
            target_name_bytes: 256,
            engine_bytes: 32768,
        },
    )
    .unwrap_or_else(|e| panic!("{e:?}"))
}

#[test]
fn notification_report_and_last_idle_view_guard_service_disposal_against_udp_read() {
    for collect_report in [true, false] {
        let notify_peer = UdpSocket::bind("127.0.0.1:0").unwrap();
        let hub = hub(notify_peer.local_addr().unwrap());
        let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
        let owner = instance();
        let mut root = prepared_observations(&owner, &hub, &bank);
        let view = root.association.clone();
        let mut cx = Context::from_waker(Waker::noop());
        let report = collect_report.then(|| {
            let cursor = root
                .subscribe(
                    SubscriptionInput(None),
                    ResponseRequirement::None,
                    NotificationOverflow::Terminate,
                    &mut work(),
                )
                .unwrap_or_else(|e| panic!("{:?}", e.error()));
            root.progress(cursor.identity(), &mut cx, &mut work())
                .unwrap();
            root.stop(&cursor, None, &mut work())
                .unwrap_or_else(|_| panic!());
            for _ in 0..8 {
                if root
                    .progress(cursor.identity(), &mut cx, &mut work())
                    .unwrap()
                    == NotificationState::Closed
                {
                    return root.take_settlement(cursor.identity()).unwrap();
                }
            }
            panic!("observation did not close");
        });
        let (peer, target) = udp();
        let registrations = registry(vec![registration(1, Arc::new(Probe::default()))]);
        let (association, calls) = finite(
            &owner,
            &registrations.1,
            prepare(
                &registrations.0,
                &source(json!([{"href":target}])),
                bank.clone(),
            )
            .definitions(),
            bank.clone(),
        );
        let call = Rc::new(
            association
                .read_property(&calls, "a", Deadline::NONE, now())
                .unwrap(),
        );
        let nested = call.clone();
        let fired = Rc::new(Cell::new(false));
        let flag = fired.clone();
        ON_ACCESS_DROP.set(Some(Box::new(move || {
            flag.set(true);
            assert!(matches!(
                nested.progress(&mut Context::from_waker(Waker::noop()), now()),
                Poll::Ready(Err(CoreError::Lifecycle(_)))
            ));
        })));
        drop(root.association);
        assert!(!fired.get());
        if let Some(report) = report {
            drop(view);
            drop(root.work);
            assert!(!fired.get());
            // Public fields can outlive the private validation owner.
            let target = report.target;
            drop(report.identity);
            assert!(matches!(target, AffordanceTarget::Property(_)));
        } else {
            drop(view);
            assert_eq!(root.work.retained_subscriptions(), 0);
            drop(root.work);
        }
        assert!(fired.get());
        peer.set_nonblocking(true).unwrap();
        assert_eq!(
            peer.peek_from(&mut [0; 64]).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        peer.set_nonblocking(false).unwrap();
        let mut call = Rc::try_unwrap(call).ok().unwrap();
        assert!(call.progress(&mut cx, now()).is_pending());
        exchange(&peer, b"7");
        assert_eq!(poll(&mut call).result().unwrap().data().unwrap().body, b"7");
        drop((call, calls, association, registrations));
        clean(&bank);
    }
}

#[test]
fn notification_callbacks_cannot_drive_a_finite_handle_or_its_capacity() {
    let notify_peer = UdpSocket::bind("127.0.0.1:0").unwrap();
    let hub = hub(notify_peer.local_addr().unwrap());
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let owner = instance();
    let mut root = prepared_observations(&owner, &hub, &bank);
    let cursor = root
        .subscribe(
            SubscriptionInput(None),
            ResponseRequirement::None,
            NotificationOverflow::Terminate,
            &mut work(),
        )
        .unwrap_or_else(|e| panic!("{:?}", e.error()));
    let mut cx = Context::from_waker(Waker::noop());
    assert_eq!(
        root.progress(cursor.identity(), &mut cx, &mut work())
            .unwrap(),
        NotificationState::Active
    );

    let (peer, target) = udp();
    let registrations = registry(vec![registration(1, Arc::new(Probe::default()))]);
    let td = source(json!([{"href":target}]));
    let (association, calls) = finite(
        &owner,
        &registrations.1,
        prepare(&registrations.0, &td, bank.clone()).definitions(),
        bank.clone(),
    );
    let calls = Rc::new(calls);
    for capacity_turn in [false, true] {
        let call = Rc::new(
            association
                .read_property(&calls, "a", Deadline::NONE, now())
                .unwrap(),
        );
        let nested = call.clone();
        let nested_calls = calls.clone();
        *hub.hook.borrow_mut() = Some(Box::new(move || {
            let mut cx = Context::from_waker(Waker::noop());
            assert!(matches!(
                nested.progress(&mut cx, now()),
                Poll::Ready(Err(CoreError::Lifecycle(_)))
            ));
            assert!(matches!(
                nested_calls.step(&mut cx, now()),
                Err(CoreError::Lifecycle(_))
            ));
        }));
        if capacity_turn {
            root.step(&mut cx, &mut work()).unwrap();
        } else {
            root.progress(cursor.identity(), &mut cx, &mut work())
                .unwrap();
        }
        assert!(hub.hook.borrow().is_none());
        peer.set_nonblocking(true).unwrap();
        assert_eq!(
            peer.peek_from(&mut [0; 64]).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        peer.set_nonblocking(false).unwrap();
        let mut call = Rc::try_unwrap(call).ok().unwrap();
        assert!(call.progress(&mut cx, now()).is_pending());
        exchange(&peer, b"7");
        assert_eq!(poll(&mut call).result().unwrap().data().unwrap().body, b"7");
    }
    drop((cursor, root, association, calls, registrations));
    clean(&bank);
}

#[test]
fn downstream_property_preparation_uses_real_datagrams_after_source_and_registry_drop() {
    let peer = UdpSocket::bind("127.0.0.1:0").unwrap();
    peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let hub = hub(peer.local_addr().unwrap());
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let owner = instance();
    let mut root = prepared_observations(&owner, &hub, &bank);
    let mut cursor = root
        .subscribe(
            SubscriptionInput(None),
            ResponseRequirement::None,
            NotificationOverflow::Terminate,
            &mut work(),
        )
        .unwrap_or_else(|_| panic!());
    let mut cx = Context::from_waker(Waker::noop());
    assert_eq!(
        root.progress(cursor.identity(), &mut cx, &mut work())
            .unwrap(),
        NotificationState::Active
    );
    let mut wire = [0; 128];
    let (n, from) = peer.recv_from(&mut wire).unwrap();
    assert_eq!(&wire[..n], b"OBSERVE 0");
    assert!(root.front(&mut cursor, &mut work()).unwrap().is_none());
    peer.send_to(b"0:17", from).unwrap();
    let start = Instant::now();
    loop {
        root.progress(cursor.identity(), &mut cx, &mut work())
            .unwrap();
        if let Some(view) = root.front(&mut cursor, &mut work()).unwrap() {
            assert_eq!(view.data.unwrap().body, b"17");
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(2));
    }
    root.advance(&mut cursor, &mut work()).unwrap();
    root.stop(&cursor, None, &mut work())
        .unwrap_or_else(|_| panic!());
    while root
        .progress(cursor.identity(), &mut cx, &mut work())
        .unwrap()
        != NotificationState::Closed
    {
        assert!(start.elapsed() < Duration::from_secs(2));
    }
    assert_eq!(
        root.take_settlement(cursor.identity())
            .unwrap()
            .delivered_items,
        1
    );
    drop(root);
    clean(&bank);
}
