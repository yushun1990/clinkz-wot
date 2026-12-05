#![cfg(feature = "prepare")]
#[path = "support/collection_write.rs"]
mod collection_write;
#[path = "support/composition.rs"]
mod composition;
#[path = "support/finite_selection.rs"]
mod finite_selection;
use clinkz_wot_core::{
    consumer::{
        ConsumerDefinition, ConsumerExecutionInput, ConsumerExecutionRegistry, ConsumerInstance,
    },
    host_accounts::HostResourceAccounts,
    thing::AffordanceSite,
    *,
};
use clinkz_wot_foundation::*;
use clinkz_wot_planning::open_consumer::*;
use clinkz_wot_servient_finite::consumer::*;
use independent_open_consumer::{prepare::*, *};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{TcpListener, UdpSocket},
    sync::{Arc, atomic::Ordering},
    task::{Context, Poll, Waker},
    time::{Duration, Instant},
};
fn work() -> WorkBudget {
    WorkClass::ALL
        .into_iter()
        .fold(WorkBudget::new(), |b, w| b.with_remaining(w, 1_000_000))
}
fn now() -> MonotonicInstant {
    MonotonicInstant::new(ClockId::new(99), 1)
}
fn source(forms: Value) -> clinkz_wot_td::thing::Thing {
    serde_json::from_value(json!({"@context":"https://www.w3.org/2022/wot/td/v1.1", "title":"anonymous downstream Thing", "security":["none"], "securityDefinitions":{"none":{"scheme":"nosec"}}, "properties":{"a":{"type":"integer","readOnly":true,"forms":forms}}})).unwrap()
}
fn registry(
    inputs: Vec<(ConsumerPreparationTarget, ConsumerExecutionInput)>,
) -> (ConsumerRegistry, ConsumerExecutionRegistry) {
    let (targets, inputs) = inputs.into_iter().unzip();
    // Startup services have a separate original owner from mapping and call banks.
    let services = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    (
        ConsumerRegistry::try_new(targets).unwrap_or_else(|e| panic!("{:?}", e.error())),
        ConsumerExecutionRegistry::try_new(inputs, &services)
            .unwrap_or_else(|e| panic!("{:?}", e.error())),
    )
}
fn prepare(
    registry: &ConsumerRegistry,
    source: &clinkz_wot_td::thing::Thing,
    bank: Arc<HostResourceAccounts>,
) -> PreparedConsumerInterface {
    registry
        .prepare(
            source,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            Default::default(),
        )
        .map_err(ConsumerPreparationError::into_core)
        .unwrap()
}
fn instance() -> ConsumerInstance {
    ConsumerInstance::new(ThingSlotId::new(SlotIndex::new(0), Generation::INITIAL))
}
struct Runtime {
    inner: (StandaloneConsumerAssociation, ConsumerCalls),
    _instance: ConsumerInstance,
}
impl core::ops::Deref for Runtime {
    type Target = (StandaloneConsumerAssociation, ConsumerCalls);
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}
fn runtime(
    execution: &ConsumerExecutionRegistry,
    definitions: &[Arc<ConsumerDefinition>],
    bank: Arc<HostResourceAccounts>,
) -> Runtime {
    let (defs, funding) = execution.install(definitions, bank.clone()).unwrap();
    let owner = instance();
    let inner =
        StandaloneConsumerAssociation::try_new(owner.reference(), defs, funding, bank.clone())
            .map(|association| (association, ConsumerCalls::try_new(bank, 1).unwrap()))
            .unwrap_or_else(|e| panic!("{:?}", e.error()));
    Runtime {
        inner,
        _instance: owner,
    }
}
fn poll(call: &mut ConsumerCall) -> ConsumerSettlement {
    let start = Instant::now();
    loop {
        if let Poll::Ready(Ok(settlement)) =
            call.poll(&mut Context::from_waker(Waker::noop()), now())
        {
            return settlement;
        }
        assert!(start.elapsed() < Duration::from_secs(5), "call stalled");
        std::thread::sleep(Duration::from_millis(1));
    }
}
fn clean(bank: &HostResourceAccounts) {
    let used: Vec<_> = ResourceKind::ALL
        .iter()
        .filter_map(|&k| {
            let n = bank.account(k).used();
            (n != 0).then_some((k, n))
        })
        .collect();
    assert!(used.is_empty(), "leaked {used:?}");
}
fn udp() -> (UdpSocket, String) {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let target = format!("linkedudp://{}/temperature", socket.local_addr().unwrap());
    (socket, target)
}
fn exchange(socket: &UdpSocket, bytes: &[u8]) {
    let mut request = [0u8; 256];
    let (n, from) = socket.recv_from(&mut request).unwrap();
    assert_eq!(&request[..n], b"READ /temperature\n");
    socket.send_to(bytes, from).unwrap();
}
#[test]
fn one_offline_definition_installs_on_independent_executors_and_instances() {
    let (peer, target) = udp();
    let prep_probe = Arc::new(Probe::default());
    let limits = GatewayDefaultV1::LIMITS
        .clone()
        .with_limit(ResourceKind::PendingHandlerCallsGlobalMax, Some(0))
        .with_limit(ResourceKind::BindingResponseBufferBytesGlobalMax, Some(0));
    let prep_bank = Arc::new(HostResourceAccounts::new(&limits));
    let definition = {
        let td = source(json!([{"href":target}]));
        let registry = ConsumerRegistry::try_new(vec![preparation_target(1, prep_probe.clone())])
            .unwrap_or_else(|_| panic!());
        prepare(&registry, &td, prep_bank.clone()).definitions()[0].clone()
    };
    assert_eq!(prep_probe.compiler_drops.load(Ordering::Relaxed), 1);
    let install = |id: u16, denied: bool| {
        let probe = Arc::new(Probe::default());
        probe.denied.store(denied, Ordering::Relaxed);
        let limits = GatewayDefaultV1::LIMITS
            .clone()
            .with_limit(ResourceKind::PendingHandlerCallsGlobalMax, Some(1));
        let bank = Arc::new(HostResourceAccounts::new(&limits));
        let execution =
            ConsumerExecutionRegistry::try_new(vec![execution_input(id, probe.clone())], &bank)
                .unwrap_or_else(|_| panic!());
        let installed = execution
            .install_definition(&definition, BindingId::new(id.into()), bank.clone())
            .unwrap();
        assert!(Arc::ptr_eq(installed.definition(), &definition));
        assert_eq!(installed.binding().binding_id(), BindingId::new(id.into()));
        let owner = instance();
        let association = StandaloneConsumerAssociation::try_new(
            owner.reference(),
            vec![installed],
            vec![],
            bank.clone(),
        )
        .unwrap_or_else(|_| panic!());
        let calls = ConsumerCalls::try_new(bank.clone(), 1).unwrap();
        (owner, association, calls, probe, bank)
    };
    let (owner_a, a, calls_a, probe_a, bank_a) = install(21, true);
    let (owner_b, b, calls_b, _, bank_b) = install(22, false);
    drop(definition);

    let read = |association: &StandaloneConsumerAssociation, calls: &ConsumerCalls| {
        association.read_property(calls, "a", Deadline::NONE, now())
    };
    assert!(read(&a, &calls_a).is_err());
    assert_eq!(probe_a.native.load(Ordering::Relaxed), 0);
    let wire_call = |mut call: ConsumerCall| {
        assert!(
            call.poll(&mut Context::from_waker(Waker::noop()), now())
                .is_pending()
        );
        exchange(&peer, b"7");
        let settlement = poll(&mut call);
        assert_eq!(settlement.result().unwrap().data().unwrap().body, b"7");
        settlement
    };
    let held = wire_call(read(&b, &calls_b).unwrap());
    assert!(
        read(&b, &calls_b).is_err(),
        "the original result still owns outstanding-call capacity"
    );
    probe_a.denied.store(false, Ordering::Relaxed);
    let independent = wire_call(read(&a, &calls_a).unwrap());
    assert_eq!(independent.consumer(), &owner_a.reference());
    owner_a.revoke();
    assert!(matches!(read(&a, &calls_a), Err(CoreError::StaleHandle(_))));
    drop((independent, a, calls_a, owner_a));
    clean(&bank_a);
    drop(held);
    let later = wire_call(read(&b, &calls_b).unwrap());
    assert_eq!(later.consumer(), &owner_b.reference());
    drop((later, b, calls_b, owner_b));
    assert_eq!(prep_probe.starts.load(Ordering::Relaxed), 1);
    assert_eq!(prep_probe.programs.load(Ordering::Relaxed), 1);
    clean(&prep_bank);
    clean(&bank_b);
}

#[test]
fn downstream_owned_incremental_and_http_use_one_public_selection_path_after_sources_die() {
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let probe = Arc::new(Probe::default());
    let (udp, target) = udp();
    let http = TcpListener::bind("127.0.0.1:0").unwrap();
    let http_target = format!("http://{}/b", http.local_addr().unwrap());
    let peer = std::thread::spawn(move || {
        for _ in 0..2 {
            exchange(&udp, b"7");
        }
    });
    let http_peer = std::thread::spawn(move || {
        let (mut stream, _) = http.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut bytes = [0; 2048];
        let n = stream.read(&mut bytes).unwrap();
        assert!(
            std::str::from_utf8(&bytes[..n])
                .unwrap()
                .starts_with("GET /b HTTP/1.1\r\n")
        );
        stream
            .write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 1\r\n\r\n9",
            )
            .unwrap();
        assert_eq!(
            stream.read(&mut bytes).unwrap(),
            0,
            "connection physically released"
        );
    });
    let mut value = serde_json::to_value(source(
        json!([{"href":"unknown:alternative"},{"href":target}]),
    ))
    .unwrap();
    value["properties"]["a"]["forms"][1]["op"] = json!(["readproperty", "observeproperty"]);
    value["properties"]["a"]["observable"] = json!(true);
    value["properties"]["b"] = json!({"type":"integer","readOnly":true,"forms":[{"href":http_target}]});
    let with_observe = serde_json::from_value(value.clone()).unwrap();
    let registry = registry(vec![
        registration(1, probe.clone()),
        clinkz_wot_binding_http::try_consumer_registration(
            clinkz_wot_binding_http::HttpConsumerConfig::for_cleartext_ip().unwrap(),
            BindingId::new(2),
            BindingGeneration::INITIAL,
            2,
        )
        .unwrap(),
    ]);
    // Complete-interface admission refuses unsupported observeproperty on the finite path;
    // inspection reports the exact unsupported obligation without opening I/O.
    assert!(matches!(
        registry
            .0
            .prepare(
                &with_observe,
                &ConsumerPreparationCapacity::in_host_pool(&bank),
                Default::default()
            )
            .map_err(ConsumerPreparationError::into_core),
        Err(CoreError::UnsupportedOperation(_))
    ));
    let report = registry
        .0
        .inspect(
            &with_observe,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            Default::default(),
        )
        .map_err(ConsumerPreparationError::into_core)
        .unwrap();
    assert!(report.entries().iter().any(|s| {
        s.operation == Operation::ObserveProperty
            && s.qualification == ConsumerQualification::Unsupported(ConsumerUnsupported::Operation)
    }));
    drop(report);
    // Remove unsupported observeproperty; redundant unknown:alternative on form 0 falls back to UDP on form 1.
    value["properties"]["a"]["forms"][1]["op"] = json!(["readproperty"]);
    value["properties"]["a"]
        .as_object_mut()
        .unwrap()
        .remove("observable");
    let thing = serde_json::from_value(value).unwrap();
    let starts_before = probe.starts.load(Ordering::Relaxed);
    let steps_before = probe.steps.load(Ordering::Relaxed);
    let prepared = prepare(&registry.0, &thing, bank.clone());
    assert_eq!(prepared.definitions()[0].form(), 1);
    assert_eq!(probe.starts.load(Ordering::Relaxed) - starts_before, 1);
    assert_eq!(
        probe.steps.load(Ordering::Relaxed) - steps_before,
        "temperature".len() + 1
    );
    assert_eq!(probe.native.load(Ordering::Relaxed), 0, "pure preparation");
    drop(thing);
    let (preparation, execution) = registry;
    drop(preparation);
    assert_eq!(probe.compiler_drops.load(Ordering::Relaxed), 1);
    let rt = {
        let bound = runtime(&execution, prepared.definitions(), bank.clone());
        drop(prepared);
        bound
    };
    drop(execution);
    let read_a = rt.0.bind_property_read("a").unwrap();
    let read_b = rt.0.bind_property_read("b").unwrap();
    let io = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .unwrap();
    io.block_on(async {
        for name in ["a", "a", "b"] {
            let read = if name == "a" { &read_a } else { &read_b };
            let mut call = read.read(&rt.1, Deadline::NONE, now()).unwrap();
            let start = Instant::now();
            let settlement = loop {
                if let Poll::Ready(Ok(s)) =
                    call.poll(&mut Context::from_waker(Waker::noop()), now())
                {
                    break s;
                }
                assert!(start.elapsed() < Duration::from_secs(5));
                tokio::time::sleep(Duration::from_millis(1)).await;
            };
            assert!(settlement.first_cause().is_none());
            assert!(
                matches!(
                    settlement.native_outcome(),
                    ConsumerNativeOutcome::Returned(Ok(_))
                ),
                "{name}: {:?}",
                settlement.native_outcome()
            );
            drop(settlement);
        }
    });
    assert_eq!(
        probe.starts.load(Ordering::Relaxed) - starts_before,
        1,
        "no warm lowering"
    );
    assert_eq!(probe.validates.load(Ordering::Relaxed), 2);
    drop((read_a, read_b, rt));
    assert!(probe.programs.load(Ordering::Relaxed) >= 1);
    clean(&bank);
    peer.join().unwrap();
    http_peer.join().unwrap();
    for &port in probe.ports.lock().unwrap().iter() {
        drop(UdpSocket::bind(port).expect("final physical datagram socket release"));
    }
}
#[test]
fn ambiguous_actual_providers_refuse_and_selector_cannot_weaken_schema_or_security() {
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let p = Arc::new(Probe::default());
    let (_socket, target) = udp();
    let registry = registry(vec![registration(1, p.clone()), registration(2, p.clone())]);
    let thing = source(json!([{"href":target}]));
    assert!(
        registry
            .0
            .prepare(
                &thing,
                &ConsumerPreparationCapacity::in_host_pool(&bank),
                Default::default()
            )
            .map_err(ConsumerPreparationError::into_core)
            .is_err()
    );
    clean(&bank);
    let selected = ConsumerSelector {
        binding: Some(BindingId::new(2)),
        form: Some(0),
    };
    let prepared = registry
        .0
        .prepare(
            &thing,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            ConsumerSelectionPolicy {
                selector: selected,
                ..Default::default()
            },
        )
        .map_err(ConsumerPreparationError::into_core)
        .unwrap();
    assert_eq!(prepared.definitions()[0].binding(), BindingId::new(2));
    drop(prepared);
    clean(&bank);
    for edit in ["schema", "type", "security", "proxy", "format"] {
        let mut v = serde_json::to_value(&thing).unwrap();
        match edit {
            "schema" => v["properties"]["a"]["minimum"] = json!(0),
            "type" => v["properties"]["a"]["type"] = json!("string"),
            "security" => {
                v["securityDefinitions"]["none"] = json!({"scheme":"basic","in":"header"})
            }
            "proxy" => v["securityDefinitions"]["none"]["proxy"] = json!("http://127.0.0.1/"),
            _ => v["properties"]["a"]["forms"][0]["contentType"] = json!("application/cbor"),
        }
        let td = serde_json::from_value(v).unwrap();
        assert!(
            registry
                .0
                .prepare(
                    &td,
                    &ConsumerPreparationCapacity::in_host_pool(&bank),
                    ConsumerSelectionPolicy {
                        selector: selected,
                        ..Default::default()
                    },
                )
                .map_err(ConsumerPreparationError::into_core)
                .is_err(),
            "{edit}"
        );
        clean(&bank);
    }
    assert_eq!(p.native.load(Ordering::Relaxed), 0);
}
#[test]
fn incompatible_executor_refuses_installation_before_io() {
    use clinkz_wot_planning::HostBindingCompilerRegistration;
    let p = Arc::new(Probe::default());
    let other = ConsumerBindingConfiguration::for_semantic_host(
        256,
        BindingConfigurationDigest::new([180; 32]),
        configuration().native_compatibility(),
        1024,
        1024,
        16,
    )
    .unwrap();
    let compiler = HostBindingCompilerRegistration::try_new_consumer_extension(Compiler {
        probe: p.clone(),
        config: other,
        oversized_work: false,
    })
    .unwrap_or_else(|_| panic!());
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let definition = {
        let (_, target) = udp();
        let td = source(json!([{"href": target}]));
        let registry = ConsumerRegistry::try_new(vec![target_with_compiler(1, compiler)])
            .unwrap_or_else(|_| panic!());
        prepare(&registry, &td, bank.clone()).definitions()[0].clone()
    };
    assert_eq!(definition.configuration(), other);
    let execution = ConsumerExecutionRegistry::try_new(vec![execution_input(1, p.clone())], &bank)
        .unwrap_or_else(|_| panic!());
    assert!(
        execution
            .install_definition(&definition, BindingId::new(1), bank.clone())
            .is_err()
    );
    assert_eq!(p.native.load(Ordering::Relaxed), 0);
    assert_eq!(p.starts.load(Ordering::Relaxed), 1);
    drop((definition, execution));
    clean(&bank);
}

#[test]
fn preparation_charges_static_provider_probes_before_entry() {
    let (_peer, target) = udp();
    let td = source(json!([{"href":target}]));
    for credit in [0, 1] {
        let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = calls.clone();
        let profile = preparation_target(1, Arc::new(Probe::default())).with_capabilities(
            move |_content, _media| {
                counter.fetch_add(1, Ordering::Relaxed);
                true
            },
        );
        let registry = ConsumerRegistry::try_new(vec![profile]).unwrap_or_else(|_| panic!());
        let limits = GatewayDefaultV1::LIMITS.clone().with_limit(
            ResourceKind::BindingAndContributorProbesPerAdmissionMax,
            Some(credit),
        );
        let bank = Arc::new(HostResourceAccounts::new(&limits));
        let result = registry
            .prepare(
                &td,
                &ConsumerPreparationCapacity::in_host_pool(&bank),
                Default::default(),
            )
            .map_err(ConsumerPreparationError::into_core);
        assert_eq!(calls.load(Ordering::Relaxed), credit as usize);
        assert_eq!(result.is_ok(), credit == 1);
        drop(result);
        clean(&bank);
    }
}

#[test]
fn unfunded_and_incompatible_compiler_declarations_preserve_every_owner() {
    let p = Arc::new(Probe::default());
    let (_peer, target) = udp();
    let thing = source(json!([{"href":target}]));
    let registry = registry(vec![registration(1, p.clone())]);
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let short = GatewayDefaultV1::LIMITS
        .clone()
        .with_limit(ResourceKind::BindingArtifactsGlobalMax, Some(0));
    let short = Arc::new(HostResourceAccounts::new(&short));
    let starts = p.starts.load(Ordering::Relaxed);
    assert!(
        registry
            .0
            .prepare(
                &thing,
                &ConsumerPreparationCapacity::in_host_pool(&short),
                Default::default()
            )
            .map_err(ConsumerPreparationError::into_core)
            .is_err()
    );
    assert_eq!(p.starts.load(Ordering::Relaxed), starts);
    clean(&short);
    let compiler =
        clinkz_wot_planning::HostBindingCompilerRegistration::try_new_consumer_extension(
            Compiler {
                probe: p.clone(),
                config: configuration(),
                oversized_work: true,
            },
        )
        .unwrap_or_else(|_| panic!());
    let bad = ConsumerRegistry::try_new(vec![target_with_compiler(2, compiler)])
        .unwrap_or_else(|_| panic!());
    assert!(
        bad.prepare(
            &thing,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            Default::default()
        )
        .map_err(ConsumerPreparationError::into_core)
        .is_err()
    );
    drop(bad);
    clean(&bank);
    assert_eq!(p.native.load(Ordering::Relaxed), 0);
}
#[test]
fn validation_unread_results_configuration_loss_and_original_account_pressure() {
    let p = Arc::new(Probe::default());
    let (peer, target) = udp();
    let registry = registry(vec![registration(1, p.clone())]);
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let thing = source(json!([{"href":target}]));
    let rt = runtime(
        &registry.1,
        prepare(&registry.0, &thing, bank.clone()).definitions(),
        bank.clone(),
    );
    drop(registry);
    drop(thing);
    let peer = std::thread::spawn(move || {
        exchange(&peer, b"\"wrong\"");
        exchange(&peer, b"7");
    });
    p.changed.store(true, Ordering::Relaxed);
    assert!(
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .is_err()
    );
    assert_eq!(p.native.load(Ordering::Relaxed), 0);
    p.changed.store(false, Ordering::Relaxed);
    p.denied.store(true, Ordering::Relaxed);
    assert!(
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .is_err()
    );
    p.denied.store(false, Ordering::Relaxed);
    let mut call =
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .unwrap();
    assert!(
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .is_err(),
        "occupied logical slot"
    );
    let invalid = poll(&mut call);
    assert!(matches!(invalid.result(), Err(CoreError::Validation(_))));
    assert!(invalid.rejected_output().is_some());
    assert!(
        bank.account(ResourceKind::PendingHandlerCallsGlobalMax)
            .used()
            > 0,
        "unread external result owns original reservation"
    );
    drop(invalid);
    drop(call);
    let amount = bank
        .account(ResourceKind::PendingHandlerCallsGlobalMax)
        .limit();
    let pressure = bank
        .reserve(ResourceKind::PendingHandlerCallsGlobalMax, amount)
        .unwrap();
    assert!(
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .is_err()
    );
    drop(pressure);
    let mut call =
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .unwrap();
    let settlement = poll(&mut call);
    drop(rt);
    assert!(bank.account(ResourceKind::EngineLiveBytesGlobalMax).used() > 0);
    drop(settlement);
    drop(call);
    peer.join().unwrap();
    clean(&bank);
}
#[test]
fn real_late_result_after_revocation_retains_first_cause_and_original_binding() {
    let p = Arc::new(Probe::default());
    p.late_on_cancel.store(true, Ordering::Relaxed);
    let (peer, target) = udp();
    let registry = registry(vec![registration(7, p.clone())]);
    let thing = source(json!([{"href":target}]));
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let rt = runtime(
        &registry.1,
        prepare(&registry.0, &thing, bank.clone()).definitions(),
        bank.clone(),
    );
    let mut call =
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .unwrap();
    assert!(
        call.poll(&mut Context::from_waker(Waker::noop()), now())
            .is_pending()
    );
    rt.1.begin_close();
    assert!(
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .is_err()
    );
    exchange(&peer, b"11");
    let settlement = poll(&mut call);
    assert!(settlement.first_cause().is_some());
    assert_eq!(settlement.binding().binding_id(), BindingId::new(7));
    assert!(
        matches!(
            settlement.native_outcome(),
            ConsumerNativeOutcome::Returned(Ok(_))
        ),
        "late original result preserved: {:?}",
        settlement.native_outcome()
    );
    assert_eq!(p.validates.load(Ordering::Relaxed), 0);
    drop(rt);
    drop(registry);
    drop(settlement);
    drop(call);
    drop(thing);
    clean(&bank);
}
#[test]
fn lost_handles_failed_and_pending_cleanup_stay_funded_until_final_release() {
    let p = Arc::new(Probe::default());
    let (_peer, target) = udp();
    let registry = registry(vec![registration(1, p.clone())]);
    let thing = source(json!([{"href":target}]));
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let rt = runtime(
        &registry.1,
        prepare(&registry.0, &thing, bank.clone()).definitions(),
        bank.clone(),
    );
    drop(registry);
    drop(thing);
    let mut call =
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .unwrap();
    assert!(
        call.poll(&mut Context::from_waker(Waker::noop()), now())
            .is_pending()
    );
    p.fail_close.store(true, Ordering::Relaxed);
    drop(call);
    rt.1.step(&mut Context::from_waker(Waker::noop()), now())
        .unwrap();
    assert!(!rt.1.is_idle());
    assert_eq!(p.calls.load(Ordering::Relaxed), 0);
    p.fail_close.store(false, Ordering::Relaxed);
    p.pending_close.store(1, Ordering::Relaxed);
    rt.1.step(&mut Context::from_waker(Waker::noop()), now())
        .unwrap();
    assert!(!rt.1.is_idle());
    rt.1.step(&mut Context::from_waker(Waker::noop()), now())
        .unwrap();
    assert!(rt.1.is_idle());
    assert_eq!(p.calls.load(Ordering::Relaxed), 1);
    drop(rt);
    clean(&bank);
    assert_eq!(p.programs.load(Ordering::Relaxed), 1);
}

#[test]
fn compiler_failure_invalid_artifact_and_exhausted_lifetime_rollback_without_io() {
    let (_peer, target) = udp();
    let thing = source(json!([{"href":target}]));
    for failure in ["step", "artifact", "lifetime", "native_work"] {
        let p = Arc::new(Probe::default());
        match failure {
            "step" => p.step_failure.store(true, Ordering::Relaxed),
            "artifact" => p.invalid_artifact.store(true, Ordering::Relaxed),
            "native_work" => p.short_compile_budget.store(true, Ordering::Relaxed),
            _ => p.stall_compiler.store(true, Ordering::Relaxed),
        }
        let registry = registry(vec![registration(1, p.clone())]);
        let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
        assert!(
            registry
                .0
                .prepare(
                    &thing,
                    &ConsumerPreparationCapacity::in_host_pool(&bank),
                    Default::default()
                )
                .map_err(ConsumerPreparationError::into_core)
                .is_err(),
            "{failure}"
        );
        assert_eq!(p.native.load(Ordering::Relaxed), 0);
        assert!(p.steps.load(Ordering::Relaxed) <= 256);
        clean(&bank);
        assert_eq!(
            p.aborts.load(Ordering::Relaxed),
            usize::from(failure != "artifact")
        );
        assert_eq!(
            p.programs.load(Ordering::Relaxed),
            usize::from(failure == "artifact")
        );
    }
}
#[test]
fn later_failure_reclaims_earlier_owned_output_and_runtime_rejects_a_foreign_bank() {
    let p = Arc::new(Probe::default());
    let (_peer, target) = udp();
    let registry = registry(vec![registration(1, p.clone())]);
    let mut v = serde_json::to_value(source(json!([{"href":target}]))).unwrap();
    v["properties"]["b"] = json!({"forms":[{"href":target.replace("temperature","failure")}]});
    let bad = serde_json::from_value(v).unwrap();
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    assert!(
        registry
            .0
            .prepare(
                &bad,
                &ConsumerPreparationCapacity::in_host_pool(&bank),
                Default::default()
            )
            .map_err(ConsumerPreparationError::into_core)
            .is_err()
    );
    assert_eq!(p.programs.load(Ordering::Relaxed), 1);
    clean(&bank);
    let thing = source(json!([{"href":target}]));
    let prepared = prepare(&registry.0, &thing, bank.clone());
    let (defs, funding) = registry
        .1
        .install(prepared.definitions(), bank.clone())
        .unwrap();
    drop(prepared);
    let foreign = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let owner = instance();
    let rejected =
        StandaloneConsumerAssociation::try_new(owner.reference(), defs, funding, foreign.clone())
            .map(|association| {
                (
                    association,
                    ConsumerCalls::try_new(foreign.clone(), 1).unwrap(),
                )
            })
            .err()
            .unwrap();
    clean(&foreign);
    let (defs, funding) = rejected.into_input();
    let rt = StandaloneConsumerAssociation::try_new(owner.reference(), defs, funding, bank.clone())
        .map(|association| {
            (
                association,
                ConsumerCalls::try_new(bank.clone(), 1).unwrap(),
            )
        })
        .unwrap_or_else(|_| panic!());
    drop(rt);
    clean(&bank);
}
#[test]
fn selected_service_loss_deadline_clock_errors_and_root_loss_fence_real_calls() {
    let p = Arc::new(Probe::default());
    let (_peer, target) = udp();
    let registry = registry(vec![registration(1, p.clone())]);
    let thing = source(json!([{"href":target}]));
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let rt = runtime(
        &registry.1,
        prepare(&registry.0, &thing, bank.clone()).definitions(),
        bank.clone(),
    );
    drop(registry);
    drop(thing);
    assert!(matches!(
        rt.0.read_property(&rt.1, "a", Deadline::at(now()), now()),
        Err(CoreError::TimedOut(_))
    ));
    assert!(
        rt.0.read_property(
            &rt.1,
            "a",
            Deadline::at(MonotonicInstant::new(ClockId::new(100), 2)),
            now()
        )
        .is_err()
    );
    p.data_lost.set_available(false);
    assert!(
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .is_err()
    );
    assert_eq!(p.native.load(Ordering::Relaxed), 0);
    p.data_lost.set_available(true);
    let mut call =
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .unwrap();
    assert!(!rt.1.is_idle());
    assert_eq!(p.native.load(Ordering::Relaxed), 0);
    assert!(
        call.poll(&mut Context::from_waker(Waker::noop()), now())
            .is_pending()
    );
    let later = MonotonicInstant::new(ClockId::new(100), 2);
    let settlement = loop {
        if let Poll::Ready(Ok(s)) = call.poll(&mut Context::from_waker(Waker::noop()), later) {
            break s;
        }
    };
    assert!(matches!(
        settlement.first_cause(),
        Some(CoreError::InternalInvariant(_))
    ));
    drop(settlement);
    drop(call);
    let mut call =
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .unwrap();
    drop(rt);
    let settlement = poll(&mut call);
    assert!(settlement.result().is_err());
    drop(settlement);
    drop(call);
    clean(&bank);
    for &port in p.ports.lock().unwrap().iter() {
        drop(UdpSocket::bind(port).unwrap());
    }
}
#[test]
fn replacement_and_unread_results_never_gain_the_new_incarnations_authority() {
    let p = Arc::new(Probe::default());
    p.late_on_cancel.store(true, Ordering::Relaxed);
    let (peer, target) = udp();
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let thing = source(json!([{"href":target}]));
    let old_reg = registry(vec![registration(1, p.clone())]);
    let old = runtime(
        &old_reg.1,
        prepare(&old_reg.0, &thing, bank.clone()).definitions(),
        bank.clone(),
    );
    let new_reg = registry(vec![registration(2, p.clone())]);
    let new = runtime(
        &new_reg.1,
        prepare(&new_reg.0, &thing, bank.clone()).definitions(),
        bank.clone(),
    );
    let mut old_call = old
        .0
        .read_property(&old.1, "a", Deadline::NONE, now())
        .unwrap();
    assert!(
        old_call
            .poll(&mut Context::from_waker(Waker::noop()), now())
            .is_pending()
    );
    old.1.begin_close();
    exchange(&peer, b"7");
    let old_result = poll(&mut old_call);
    assert_eq!(old_result.binding().binding_id(), BindingId::new(1));
    assert!(old_result.result().is_err());
    let mut new_call = new
        .0
        .read_property(&new.1, "a", Deadline::NONE, now())
        .unwrap();
    assert!(
        new_call
            .poll(&mut Context::from_waker(Waker::noop()), now())
            .is_pending()
    );
    exchange(&peer, b"9");
    // Drive to an unread terminal slot, then revoke before handoff.
    new.1
        .step(&mut Context::from_waker(Waker::noop()), now())
        .unwrap();
    new.1.begin_close();
    let new_result = poll(&mut new_call);
    assert_eq!(new_result.binding().binding_id(), BindingId::new(2));
    assert!(new_result.result().is_err());
    assert!(matches!(
        new_result.native_outcome(),
        ConsumerNativeOutcome::Returned(Ok(_))
    ));
    drop(old);
    drop(new);
    drop(old_call);
    drop(new_call);
    drop(old_result);
    drop(new_result);
    drop(old_reg);
    drop(new_reg);
    drop(thing);
    clean(&bank);
}

#[test]
fn unsupported_semantic_alternative_keeps_the_supported_form_executable() {
    let p = Arc::new(Probe::default());
    let (peer, target) = udp();
    let registry = registry(vec![registration(1, p.clone())]);
    let thing = source(
        json!([{"href":target,"@context":"https://unsupported.example/native-context"},{"href":target}]),
    );
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let prepared = prepare(&registry.0, &thing, bank.clone());
    let report = registry
        .0
        .inspect(
            &thing,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            Default::default(),
        )
        .unwrap();
    assert_eq!(
        report.entries()[0].qualification,
        ConsumerQualification::Unsupported(ConsumerUnsupported::SemanticMeaning)
    );
    drop(report);
    assert!(
        prepared
            .definitions()
            .iter()
            .any(|s| s.form() == 1 && s.operation() == Operation::ReadProperty)
    );
    let rt = {
        let bound = runtime(&registry.1, prepared.definitions(), bank.clone());
        drop(prepared);
        bound
    };
    drop(thing);
    drop(registry);
    let mut call =
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .unwrap();
    assert!(
        call.poll(&mut Context::from_waker(Waker::noop()), now())
            .is_pending()
    );
    exchange(&peer, b"7");
    let result = poll(&mut call);
    assert!(result.result().is_ok());
    drop(result);
    drop(call);
    drop(rt);
    clean(&bank);
}

#[test]
fn unread_native_failure_wins_over_later_cancel_and_fabricated_transfer_stays_owned() {
    let p = Arc::new(Probe::default());
    let (peer, target) = udp();
    let registry = registry(vec![registration(1, p.clone())]);
    let thing = source(json!([{"href":target}]));
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let rt = runtime(
        &registry.1,
        prepare(&registry.0, &thing, bank.clone()).definitions(),
        bank.clone(),
    );
    let mut call =
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .unwrap();
    assert!(
        call.poll(&mut Context::from_waker(Waker::noop()), now())
            .is_pending()
    );
    exchange(&peer, &[b'x'; 1025]);
    rt.1.step(&mut Context::from_waker(Waker::noop()), now())
        .unwrap();
    call.cancel();
    let outcome = poll(&mut call);
    assert!(
        matches!(outcome.first_cause(), Some(CoreError::Validation(_))),
        "the earlier native failure wins"
    );
    drop(outcome);
    drop(call);
    p.transfer_once.store(true, Ordering::Relaxed);
    let mut call =
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .unwrap();
    call.cancel();
    assert!(
        call.poll(&mut Context::from_waker(Waker::noop()), now())
            .is_pending(),
        "transfer was never acknowledged"
    );
    assert_eq!(
        bank.account(ResourceKind::PendingHandlerCallsGlobalMax)
            .used(),
        1
    );
    let result = poll(&mut call);
    assert!(result.refused_transfer().is_some());
    assert!(result.cleanup_error().is_some());
    assert!(result.result().is_err());
    drop(result);
    drop(call);
    drop(rt);
    drop(registry);
    drop(thing);
    clean(&bank);
}
#[test]
fn plain_compiler_erasure_cannot_supply_consumer_qualification() {
    use clinkz_wot_planning::HostBindingCompilerRegistration;
    let probe = Arc::new(Probe::default());
    let compiler = HostBindingCompilerRegistration::new(Compiler {
        probe: probe.clone(),
        config: configuration(),
        oversized_work: false,
    });
    let rejected = ConsumerRegistry::try_new(vec![target_with_compiler(1, compiler)])
        .err()
        .expect("Consumer compiler contract is required");
    assert_eq!(rejected.input().len(), 1);
    assert_eq!(probe.compiler_drops.load(Ordering::Relaxed), 0);
    drop(rejected);
    assert_eq!(probe.compiler_drops.load(Ordering::Relaxed), 1);
}

#[test]
fn unavailable_selected_codec_is_never_called_for_a_late_native_result() {
    let p = Arc::new(Probe::default());
    p.late_on_cancel.store(true, Ordering::Relaxed);
    let (peer, target) = udp();
    let registry = registry(vec![registration(1, p.clone())]);
    let thing = source(json!([{"href":target}]));
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let rt = runtime(
        &registry.1,
        prepare(&registry.0, &thing, bank.clone()).definitions(),
        bank.clone(),
    );
    drop(registry);
    drop(thing);
    let mut call =
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .unwrap();
    assert!(
        call.poll(&mut Context::from_waker(Waker::noop()), now())
            .is_pending()
    );
    p.data_lost.set_available(false);
    exchange(&peer, b"7");
    let result = poll(&mut call);
    assert!(result.result().is_err());
    let ConsumerNativeOutcome::Returned(Ok(value)) = result.native_outcome() else {
        panic!("original native response");
    };
    assert_eq!(value.data().unwrap().body, b"7");
    assert_eq!(p.validates.load(Ordering::Relaxed), 0);
    drop(result);
    drop(call);
    drop(rt);
    clean(&bank);
}

#[test]
fn review_long_unselected_alternative_does_not_hide_supported_form() {
    let p = Arc::new(Probe::default());
    let (_peer, target) = udp();
    let registry = registry(vec![registration(1, p)]);
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let control = source(json!([{"href":format!("unknown:{}", "x".repeat(100))},{"href":target}]));
    drop(prepare(&registry.0, &control, bank.clone()));
    clean(&bank);
    let long = format!("unknown:{}", "x".repeat(300));
    let thing = source(json!([{"href":long},{"href":target}]));
    let prepared = registry
        .0
        .prepare(
            &thing,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            ConsumerSelectionPolicy {
                selector: ConsumerSelector {
                    binding: None,
                    form: Some(1),
                },
                ..Default::default()
            },
        )
        .map_err(ConsumerPreparationError::into_core);
    assert!(
        prepared.is_ok(),
        "explicitly selected short Form was rejected: {:?}",
        prepared.err()
    );
}

#[test]
fn one_slot_per_turn_retires_a_sibling_while_original_cleanup_fails() {
    let first = Arc::new(Probe::default());
    let second = Arc::new(Probe::default());
    first.fail_close.store(true, Ordering::Relaxed);
    let (_peer_a, target_a) = udp();
    let (_peer_b, target_b) = udp();
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let reg_a = registry(vec![registration(1, first.clone())]);
    let reg_b = registry(vec![registration(2, second.clone())]);
    let source_a = source(json!([{"href":target_a}]));
    let mut value_b = serde_json::to_value(source(json!([{"href":target_b}]))).unwrap();
    value_b["properties"]["b"] = value_b["properties"]["a"].take();
    value_b["properties"].as_object_mut().unwrap().remove("a");
    let source_b = serde_json::from_value(value_b).unwrap();
    let (mut defs_a, mut funding_a) = reg_a
        .1
        .install(
            prepare(&reg_a.0, &source_a, bank.clone()).definitions(),
            bank.clone(),
        )
        .unwrap();
    let (mut defs_b, mut funding_b) = reg_b
        .1
        .install(
            prepare(&reg_b.0, &source_b, bank.clone()).definitions(),
            bank.clone(),
        )
        .unwrap();
    defs_a.append(&mut defs_b);
    funding_a.append(&mut funding_b);
    let owner = instance();
    let rt =
        StandaloneConsumerAssociation::try_new(owner.reference(), defs_a, funding_a, bank.clone())
            .map(|association| {
                (
                    association,
                    ConsumerCalls::try_new(bank.clone(), 2).unwrap(),
                )
            })
            .unwrap_or_else(|e| panic!("{:?}", e.error()));
    let mut a =
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .unwrap();
    let mut b =
        rt.0.read_property(&rt.1, "b", Deadline::NONE, now())
            .unwrap();
    assert!(
        a.poll(&mut Context::from_waker(Waker::noop()), now())
            .is_pending()
    );
    assert!(
        b.poll(&mut Context::from_waker(Waker::noop()), now())
            .is_pending()
    );
    drop(a);
    drop(b);
    let mut cx = Context::from_waker(Waker::noop());
    rt.1.step(&mut cx, now()).unwrap();
    assert_eq!(first.calls.load(Ordering::Relaxed), 0);
    assert_eq!(second.calls.load(Ordering::Relaxed), 0);
    rt.1.step(&mut cx, now()).unwrap();
    assert_eq!(second.calls.load(Ordering::Relaxed), 1);
    assert!(!rt.1.is_idle());
    first.fail_close.store(false, Ordering::Relaxed);
    rt.1.step(&mut cx, now()).unwrap();
    assert!(rt.1.is_idle());
    drop(rt);
    drop(reg_a);
    drop(reg_b);
    clean(&bank);
}

#[test]
fn installation_capacity_refusal_leaves_artifact_funded_until_disposal() {
    let p = Arc::new(Probe::default());
    let (_peer, target) = udp();
    let prep = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    *p.review_bank.lock().unwrap() = Some(prep.clone());
    let prepared = {
        let registry = ConsumerRegistry::try_new(vec![preparation_target(1, p.clone())])
            .unwrap_or_else(|_| panic!());
        prepare(&registry, &source(json!([{"href":target}])), prep.clone())
    };
    let execution = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let calls = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let registry =
        ConsumerExecutionRegistry::try_new(vec![execution_input(1, p.clone())], &execution)
            .unwrap_or_else(|_| panic!());
    let kind = ResourceKind::EngineLiveBytesGlobalMax;
    let competing = calls.reserve(kind, calls.account(kind).limit()).unwrap();
    assert!(
        registry
            .install(prepared.definitions(), calls.clone())
            .is_err()
    );
    assert_eq!(p.programs.load(Ordering::Relaxed), 0);
    assert_eq!(p.native.load(Ordering::Relaxed), 0);
    drop((competing, registry));
    clean(&calls);
    clean(&execution);
    drop(prepared);
    assert_eq!(p.programs.load(Ordering::Relaxed), 1);
    assert!(
        p.review_drop_charge.load(Ordering::Relaxed) > 0,
        "artifact was funded at destruction"
    );
    clean(&prep);
}

#[test]
fn service_accounting_refuses_independently_and_definition_keeps_original_artifact_funding() {
    use clinkz_wot_core::consumer::{
        ConsumerAvailability, ConsumerDataBody, ConsumerDataPolicy, ConsumerDataService,
    };
    use clinkz_wot_core::data_schema::PreparedSchema;
    struct DeclaredBacking {
        inner: Arc<dyn ConsumerDataService>,
        bytes: u64,
    }
    impl ConsumerDataService for DeclaredBacking {
        fn minimum_body_bytes(&self, body: ConsumerDataBody<'_>, media: &str) -> Option<u64> {
            self.inner.minimum_body_bytes(body, media)
        }
        fn qualification_revision(&self) -> u64 {
            self.inner.qualification_revision()
        }

        fn content_type(&self) -> &str {
            self.inner.content_type()
        }
        fn validate(&self, schema: &PreparedSchema, output: &Payload) -> CoreResult<()> {
            self.inner.validate(schema, output)
        }
        fn policy(&self) -> ConsumerDataPolicy {
            ConsumerDataPolicy {
                retained_bytes: self.bytes,
                ..self.inner.policy()
            }
        }
        fn supports_schema(&self, schema: &PreparedSchema) -> bool {
            self.inner.supports_schema(schema)
        }
        fn availability(&self) -> ConsumerAvailability {
            self.inner.availability()
        }
    }
    let (_peer, target) = udp();
    let thing = source(json!([{"href":target}]));
    for failure in ["service_sum", "owner_sum", "definition"] {
        let p = Arc::new(Probe::default());
        let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
        *p.review_bank.lock().unwrap() = Some(bank.clone());
        let registry = ConsumerRegistry::try_new(vec![preparation_target(1, p.clone())])
            .unwrap_or_else(|_| panic!());
        let prepared = prepare(&registry, &thing, bank.clone());
        drop(registry);
        let mut input = execution_input(1, p.clone());
        if failure != "definition" {
            let bytes = if failure == "service_sum" {
                u64::MAX
            } else {
                u64::MAX - input.services.access.retained_bytes()
            };
            input.services.data = Arc::new(DeclaredBacking {
                inner: input.services.data,
                bytes,
            });
        }
        let retained = ConsumerExecutionRegistry::try_new(vec![input], &bank);
        if failure == "definition" {
            let execution = retained.unwrap_or_else(|_| panic!());
            p.changed.store(true, Ordering::Relaxed);
            assert!(
                execution
                    .install(prepared.definitions(), bank.clone())
                    .is_err()
            );
        } else {
            assert!(retained.is_err(), "{failure}");
        }
        assert_eq!(p.programs.load(Ordering::Relaxed), 0);
        drop(prepared);
        assert_eq!(p.programs.load(Ordering::Relaxed), 1, "{failure}");
        assert!(
            p.review_drop_charge.load(Ordering::Relaxed) > 0,
            "{failure} refunded the original artifact before destruction"
        );
        assert_eq!(p.native.load(Ordering::Relaxed), 0);
        clean(&bank);
    }
}

#[test]
fn target_envelope_is_partial_support_and_selected_short_form_still_executes() {
    let p = Arc::new(Probe::default());
    let (peer, target) = udp();
    let registry = registry(vec![registration(1, p.clone())]);
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    for target_bytes in [256, 257, 308] {
        for form in [None, Some(1)] {
            let long = format!("unknown:{}", "x".repeat(target_bytes - "unknown:".len()));
            let thing = source(json!([{"href":long},{"href":target}]));
            let prepared = registry
                .0
                .prepare(
                    &thing,
                    &ConsumerPreparationCapacity::in_host_pool(&bank),
                    ConsumerSelectionPolicy {
                        selector: ConsumerSelector {
                            binding: None,
                            form,
                        },
                        ..Default::default()
                    },
                )
                .map_err(ConsumerPreparationError::into_core)
                .unwrap();
            let report = registry
                .0
                .inspect(
                    &thing,
                    &ConsumerPreparationCapacity::in_host_pool(&bank),
                    ConsumerSelectionPolicy {
                        selector: ConsumerSelector {
                            form,
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                )
                .unwrap();
            let excluded = report
                .entries()
                .iter()
                .find(|s| s.form == 0 && s.operation == Operation::ReadProperty)
                .unwrap();
            assert_eq!(
                excluded.qualification,
                match form {
                    Some(_) => ConsumerQualification::Excluded,
                    None if target_bytes > 256 => {
                        ConsumerQualification::Unsupported(ConsumerUnsupported::Target)
                    }
                    None => ConsumerQualification::Unsupported(ConsumerUnsupported::NoCompleteProvider),
                }
            );
            assert!(
                prepared
                    .definitions()
                    .iter()
                    .any(|s| s.form() == 1 && s.operation() == Operation::ReadProperty)
            );
            drop((prepared, report));
            clean(&bank);
        }
    }
    let long = format!("unknown:{}", "x".repeat(300));
    let thing = source(json!([{"href":long,"op":"writeproperty"},{"href":target}]));
    // Unsatisfied writeproperty refuses whole-Thing admission; inspect reports Target and
    // scoped prepare_required still selects and executes readproperty on form 1.
    assert!(matches!(
        registry
            .0
            .prepare(
                &thing,
                &ConsumerPreparationCapacity::in_host_pool(&bank),
                Default::default()
            )
            .map_err(ConsumerPreparationError::into_core),
        Err(CoreError::UnsupportedOperation(_))
    ));
    let report = registry
        .0
        .inspect(
            &thing,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            Default::default(),
        )
        .map_err(ConsumerPreparationError::into_core)
        .unwrap();
    assert!(report.entries().iter().any(|s| s.form == 0
        && s.operation == Operation::WriteProperty
        && s.qualification == ConsumerQualification::Unsupported(ConsumerUnsupported::Target)));
    drop(report);
    let prepared = registry
        .0
        .prepare_required(
            &thing,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            &[ConsumerOperation {
                site: AffordanceSite::Property("a"),
                operation: Operation::ReadProperty,
                selector: ConsumerSelector::default(),
            }],
        )
        .unwrap();
    let rt = {
        let bound = runtime(&registry.1, prepared.definitions(), bank.clone());
        drop(prepared);
        bound
    };
    drop(thing);
    drop(registry);
    let mut call =
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .unwrap();
    assert!(
        call.poll(&mut Context::from_waker(Waker::noop()), now())
            .is_pending()
    );
    exchange(&peer, b"7");
    let result = poll(&mut call);
    assert!(result.result().is_ok());
    drop(result);
    drop(call);
    drop(rt);
    clean(&bank);
    for &port in p.ports.lock().unwrap().iter() {
        drop(UdpSocket::bind(port).unwrap());
    }
}

#[test]
fn pending_native_read_cannot_starve_an_independent_ready_result() {
    let first = Arc::new(Probe::default());
    let second = Arc::new(Probe::default());
    let (_peer_a, target_a) = udp();
    let (peer_b, target_b) = udp();
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let reg_a = registry(vec![registration(1, first.clone())]);
    let reg_b = registry(vec![registration(2, second.clone())]);
    let source_a = source(json!([{"href":target_a}]));
    let mut value_b = serde_json::to_value(source(json!([{"href":target_b}]))).unwrap();
    value_b["properties"]["b"] = value_b["properties"]["a"].take();
    value_b["properties"].as_object_mut().unwrap().remove("a");
    let source_b = serde_json::from_value(value_b).unwrap();
    let (mut definitions, mut funding) = reg_a
        .1
        .install(
            prepare(&reg_a.0, &source_a, bank.clone()).definitions(),
            bank.clone(),
        )
        .unwrap();
    let (mut second_definitions, mut second_funding) = reg_b
        .1
        .install(
            prepare(&reg_b.0, &source_b, bank.clone()).definitions(),
            bank.clone(),
        )
        .unwrap();
    definitions.append(&mut second_definitions);
    funding.append(&mut second_funding);
    let owner = instance();
    let rt = StandaloneConsumerAssociation::try_new(
        owner.reference(),
        definitions,
        funding,
        bank.clone(),
    )
    .map(|association| {
        (
            association,
            ConsumerCalls::try_new(bank.clone(), 2).unwrap(),
        )
    })
    .unwrap_or_else(|e| panic!("{:?}", e.error()));
    drop(reg_a);
    drop(reg_b);
    drop(source_a);
    drop(source_b);
    let mut a =
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .unwrap();
    let mut b =
        rt.0.read_property(&rt.1, "b", Deadline::NONE, now())
            .unwrap();
    assert!(
        a.poll(&mut Context::from_waker(Waker::noop()), now())
            .is_pending()
    );
    assert!(
        b.poll(&mut Context::from_waker(Waker::noop()), now())
            .is_pending()
    );
    exchange(&peer_b, b"9");
    for _ in 0..2 {
        rt.1.step(&mut Context::from_waker(Waker::noop()), now())
            .unwrap();
    }
    assert_eq!(
        second.validates.load(Ordering::Relaxed),
        1,
        "ready result starved behind the pending read"
    );
    assert!(b.is_settled());
    let Poll::Ready(Ok(result)) = b.poll(&mut Context::from_waker(Waker::noop()), now()) else {
        panic!("background progress did not retain the ready result");
    };
    assert!(result.result().is_ok());
    assert_eq!(result.binding().binding_id(), BindingId::new(2));
    drop(result);
    drop(b);
    drop(a);
    rt.1.step(&mut Context::from_waker(Waker::noop()), now())
        .unwrap();
    assert!(rt.1.is_idle());
    drop(rt);
    clean(&bank);
    for probe in [first, second] {
        for &port in probe.ports.lock().unwrap().iter() {
            drop(UdpSocket::bind(port).unwrap());
        }
    }
}

#[test]
fn unread_success_cannot_bypass_changed_access() {
    let p = Arc::new(Probe::default());
    let (peer, target) = udp();
    let registry = registry(vec![registration(1, p.clone())]);
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let thing = source(json!([{"href":target}]));
    let rt = runtime(
        &registry.1,
        prepare(&registry.0, &thing, bank.clone()).definitions(),
        bank.clone(),
    );
    let mut call =
        rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
            .unwrap();
    assert!(
        call.poll(&mut Context::from_waker(Waker::noop()), now())
            .is_pending()
    );
    exchange(&peer, b"7");
    let start = Instant::now();
    while p.validates.load(Ordering::Relaxed) == 0 {
        rt.1.step(&mut Context::from_waker(Waker::noop()), now())
            .unwrap();
        assert!(start.elapsed() < Duration::from_secs(5));
    }
    p.denied.store(true, Ordering::Relaxed);
    assert!(call.is_settled());
    let Poll::Ready(Ok(result)) = call.poll(&mut Context::from_waker(Waker::noop()), now()) else {
        panic!("unread value must be collectible");
    };
    assert!(matches!(result.result(), Err(CoreError::Validation(_))));
    drop(result);
    drop(call);
    drop(rt);
    drop(registry);
    clean(&bank);
}

#[test]
fn rereview_inspection_scratch_must_obey_the_admission_limit() {
    use clinkz_wot_planning::*;
    const INSPECTION_BYTES: u64 = 8_388_609;
    struct LargeInspection(Compiler);
    impl ConsumerCompiler for LargeInspection {
        const CONTRACT: ConsumerCompilerContract = ConsumerCompilerContract {
            inspection_temporary_bytes: INSPECTION_BYTES,
            ..<Compiler as ConsumerCompiler>::CONTRACT
        };
        fn configuration(&self) -> ConsumerBindingConfiguration {
            ConsumerCompiler::configuration(&self.0)
        }
    }
    impl BindingCompilerExtension for LargeInspection {
        type Cursor = <Compiler as BindingCompilerExtension>::Cursor;
        type Artifact = <Compiler as BindingCompilerExtension>::Artifact;
        fn compatibility(&self) -> BindingArtifactCompatibility {
            self.0.compatibility()
        }
        fn bounds(&self, input: &BindingCompilerInput<'_>) -> CoreResult<BindingCompilerBounds> {
            let mut scratch = Vec::<u8>::new();
            scratch
                .try_reserve_exact(INSPECTION_BYTES as usize)
                .unwrap();
            std::hint::black_box(scratch.capacity());
            self.0.bounds(input)
        }
        fn start(&self, input: &BindingCompilerInput<'_>) -> CoreResult<Self::Cursor> {
            self.0.start(input)
        }
        fn step(
            &self,
            input: &BindingCompilerInput<'_>,
            cursor: Self::Cursor,
            budget: &mut WorkBudget,
        ) -> BindingCompilerStep<Self::Cursor, Self::Artifact> {
            self.0.step(input, cursor, budget)
        }
        fn abort(&self, cursor: Self::Cursor) {
            self.0.abort(cursor)
        }
    }
    let p = Arc::new(Probe::default());
    let (_peer, target) = udp();
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let thing = source(json!([{"href":target}]));
    let control = registry(vec![registration(1, p.clone())]);
    drop(prepare(&control.0, &thing, bank.clone()));
    drop(control);
    clean(&bank);
    p.bounds.store(0, Ordering::Relaxed);
    let compiler =
        HostBindingCompilerRegistration::try_new_consumer_extension(LargeInspection(Compiler {
            probe: p.clone(),
            config: configuration(),
            oversized_work: false,
        }))
        .unwrap_or_else(|_| panic!("compiler capture"));
    let registry = ConsumerRegistry::try_new(vec![target_with_compiler(1, compiler)])
        .unwrap_or_else(|_| panic!());
    let cap = GatewayDefaultV1::LIMITS
        .get(ResourceKind::AdmissionTemporaryBytesPerOperationMax)
        .unwrap();
    assert!(INSPECTION_BYTES > cap);
    let result = registry
        .prepare(
            &thing,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            Default::default(),
        )
        .map_err(ConsumerPreparationError::into_core);
    assert!(matches!(
        &result,
        Err(CoreError::LimitExceeded {
            resource: ResourceKind::AdmissionTemporaryBytesPerOperationMax,
            limit,
            requested: Some(requested),
            ..
        }) if *limit <= cap && *requested == INSPECTION_BYTES
    ));
    drop(result);
    clean(&bank);
    assert_eq!(p.bounds.load(Ordering::Relaxed), 0, "no bounds callback");

    // Simultaneous live walk/semantic/inspection backing is enforced against both
    // the per-operation and global temporary ceilings without holding the entire
    // per-operation cap across qualification.
    let generous_cap = INSPECTION_BYTES + 1_048_576;
    let limits = GatewayDefaultV1::LIMITS.clone().with_limit(
        ResourceKind::AdmissionTemporaryBytesPerOperationMax,
        Some(generous_cap),
    );
    let bank = Arc::new(HostResourceAccounts::new(&limits));
    let result = registry
        .prepare(
            &thing,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            Default::default(),
        )
        .map_err(ConsumerPreparationError::into_core)
        .unwrap();
    let observed_temp_peak = bank
        .account(ResourceKind::AdmissionTemporaryBytesGlobalMax)
        .peak();
    assert!(
        observed_temp_peak > INSPECTION_BYTES,
        "overlapping walk/semantic scratch and inspection must charge simultaneously"
    );
    assert!(
        observed_temp_peak < generous_cap,
        "walk must not hold the entire per-operation cap across qualification"
    );
    assert!(
        bank.account(ResourceKind::EngineLiveBytesGlobalMax).peak() >= observed_temp_peak
    );
    drop(result);
    clean(&bank);
    assert_eq!(p.bounds.load(Ordering::Relaxed), 1);

    // A locally valid callback cannot run if the overlapping walk/semantic/inspection
    // backing would exceed either the per-operation or global temporary ceiling.
    for (tight_per_op, tight_global) in [
        (observed_temp_peak - 1, generous_cap * 2),
        (generous_cap, observed_temp_peak - 1),
    ] {
        let limits = GatewayDefaultV1::LIMITS
            .clone()
            .with_limit(
                ResourceKind::AdmissionTemporaryBytesPerOperationMax,
                Some(tight_per_op),
            )
            .with_limit(
                ResourceKind::AdmissionTemporaryBytesGlobalMax,
                Some(tight_global),
            );
        let bank = Arc::new(HostResourceAccounts::new(&limits));
        assert!(
            registry
                .prepare(
                    &thing,
                    &ConsumerPreparationCapacity::in_host_pool(&bank),
                    Default::default()
                )
                .map_err(ConsumerPreparationError::into_core)
                .is_err()
        );
        clean(&bank);
    }
    assert_eq!(p.bounds.load(Ordering::Relaxed), 1, "no unpaid callback");
    assert_eq!(p.native.load(Ordering::Relaxed), 0, "pure preparation");
    drop(registry);
    clean(&bank);
}

#[test]
fn unread_result_retains_its_owner_through_fresh_permission_at_handoff() {
    for change in ["none", "access", "configuration", "data"] {
        let p = Arc::new(Probe::default());
        let (peer, target) = udp();
        let registry = registry(vec![registration(1, p.clone())]);
        let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
        let rt = runtime(
            &registry.1,
            prepare(&registry.0, &source(json!([{"href":target}])), bank.clone()).definitions(),
            bank.clone(),
        );
        let mut call =
            rt.0.read_property(&rt.1, "a", Deadline::NONE, now())
                .unwrap();
        assert!(
            call.poll(&mut Context::from_waker(Waker::noop()), now())
                .is_pending()
        );
        exchange(&peer, b"7");
        let start = Instant::now();
        while p.validates.load(Ordering::Relaxed) == 0 {
            rt.1.step(&mut Context::from_waker(Waker::noop()), now())
                .unwrap();
            assert!(start.elapsed() < Duration::from_secs(5));
        }
        match change {
            "none" => {}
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
        let Poll::Ready(Ok(settlement)) = call.poll(&mut Context::from_waker(Waker::noop()), now())
        else {
            panic!("{change}: terminal handoff must check current permission");
        };
        if change == "none" {
            assert!(settlement.result().is_ok());
            assert!(settlement.first_cause().is_none());
        } else {
            assert!(matches!(settlement.result(), Err(CoreError::Validation(_))));
            assert!(matches!(
                settlement.first_cause(),
                Some(CoreError::Validation(_))
            ));
        }
        assert!(matches!(
            settlement.native_outcome(),
            ConsumerNativeOutcome::Returned(Ok(_))
        ));
        assert_eq!(
            charged,
            ResourceKind::ALL.map(|kind| bank.account(kind).used())
        );
        assert!(rt.1.is_idle());
        assert_eq!(p.calls.load(Ordering::Relaxed), 1);
        drop(settlement);
        assert_eq!(p.calls.load(Ordering::Relaxed), 1);
        drop(call);
        drop(rt);
        drop(registry);
        clean(&bank);
        for &port in p.ports.lock().unwrap().iter() {
            drop(UdpSocket::bind(port).unwrap());
        }
    }
}
