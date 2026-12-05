use super::*;
use clinkz_wot_binding_http::{HttpConsumerConfig, try_consumer_registration};

fn http(id: u32) -> (ConsumerPreparationTarget, ConsumerExecutionInput) {
    try_consumer_registration(
        HttpConsumerConfig::for_cleartext_ip().unwrap(),
        BindingId::new(id),
        BindingGeneration::INITIAL,
        id,
    )
    .unwrap()
}

fn read(name: &str) -> ConsumerOperation<'_> {
    ConsumerOperation {
        site: AffordanceSite::Property(name),
        operation: Operation::ReadProperty,
        selector: ConsumerSelector::default(),
    }
}

fn assert_ambiguous<T>(result: CoreResult<T>, form: u32) {
    assert!(matches!(
        result,
        Err(CoreError::Selection {
            reason: SelectionFailureReason::AmbiguousBindingOwner,
            context,
        }) if context.operation() == Some(Operation::ReadProperty)
            && context.form_index() == Some(form)
    ));
}

fn read_udp(runtime: &Runtime, peer: &UdpSocket) {
    let mut call = runtime
        .0
        .read_property(&runtime.1, "a", Deadline::NONE, now())
        .unwrap();
    assert!(
        call.poll(&mut Context::from_waker(Waker::noop()), now())
            .is_pending()
    );
    exchange(peer, b"7");
    let result = poll(&mut call);
    assert_eq!(&*result.result().unwrap().data().unwrap().body, b"7");
}

#[test]
fn semantic_profile_limits_leave_the_next_form_eligible() {
    use ConsumerQualification::*;
    use clinkz_wot_td::semantic::RESOLUTION_WORK;

    let (peer, target) = udp();
    let (unused, alternative) = udp();
    unused.set_nonblocking(true).unwrap();
    let nested = (0..16).fold(json!(0), |value, _| json!([value]));
    let p = Arc::new(Probe::default());
    let (preparation, execution) = registry(vec![registration(1, p.clone())]);
    let limits = GatewayDefaultV1::LIMITS;
    let bank = Arc::new(HostResourceAccounts::new(limits));
    let supported = Qualified(BindingId::new(1));
    for (profile_bound, first_form) in [
        (
            SemanticLimit::Nodes,
            json!({"href":alternative, "ex:metadata":vec![0;128]}),
        ),
        (
            SemanticLimit::Scopes,
            json!({"href":alternative, "additionalResponses":vec![json!({"success":true});29]}),
        ),
        (
            SemanticLimit::Depth,
            json!({"href":alternative, "ex:metadata":nested}),
        ),
        (
            SemanticLimit::Work,
            json!({"href":alternative, "ex:metadata":"x".repeat(RESOLUTION_WORK as usize)}),
        ),
    ] {
        let td = source(json!([first_form, {"href":target}]));
        let unavailable = Limited(profile_bound);
        let starts = p.starts.load(Ordering::Relaxed);
        let prepared = prepare(&preparation, &td, bank.clone());
        assert_eq!(prepared.definitions()[0].form(), 1, "{profile_bound:?}");
        let selected = preparation
            .prepare_required(
                &td,
                &ConsumerPreparationCapacity::in_host_pool(&bank),
                &[read("a")],
            )
            .unwrap();
        assert_eq!(selected.definitions()[0].form(), 1, "{profile_bound:?}");
        drop(selected);
        let report = preparation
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
                .map(|entry| (entry.form, entry.qualification))
                .collect::<Vec<_>>(),
            [(0, unavailable), (1, supported)],
            "{profile_bound:?}"
        );
        drop(report);
        assert_eq!(
            p.starts.load(Ordering::Relaxed) - starts,
            3,
            "{profile_bound:?}"
        );

        let rt = {
            let bound = runtime(&execution, prepared.definitions(), bank.clone());
            drop(prepared);
            bound
        };
        read_udp(&rt, &peer);
        assert_eq!(
            unused.recv(&mut [0]).unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
        drop(rt);
        clean(&bank);
    }
}

#[test]
fn semantic_fallback_spends_the_remaining_admission_work() {
    let target = "linkedudp://127.0.0.1:39991/temperature";
    let td = source(json!([{"href":target},{"href":target}]));
    let p = Arc::new(Probe::default());
    let (preparation, _) = registry(vec![registration(1, p.clone())]);
    let limits = GatewayDefaultV1::LIMITS.clone().with_limit(
        ResourceKind::DocumentValidationWorkUnitsMax,
        Some(clinkz_wot_td::semantic::RESOLUTION_WORK - 1),
    );
    let bank = Arc::new(HostResourceAccounts::new(&limits));
    let result = preparation
        .inspect(
            &td,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            Default::default(),
        )
        .map_err(ConsumerPreparationError::into_core);
    assert!(matches!(
        result,
        Err(CoreError::LimitExceeded {
            resource: ResourceKind::DocumentValidationWorkUnitsMax,
            ..
        })
    ));
    assert_eq!(p.starts.load(Ordering::Relaxed), 0);
    clean(&bank);
}

#[test]
fn unused_forms_are_qualified_only_by_independent_inspection() {
    use ConsumerQualification::*;
    let (peer, target) = udp();
    let tcp = TcpListener::bind("127.0.0.1:0").unwrap();
    tcp.set_nonblocking(true).unwrap();
    let fallback = format!("http://{}/a", tcp.local_addr().unwrap());
    let td = source(json!([{"href":target},{"href":fallback},{"href":target}]));
    let p = Arc::new(Probe::default());
    let (preparation, execution) = registry(vec![http(3), registration(1, p.clone()), http(2)]);
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let prepared = preparation
        .prepare(
            &td,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            Default::default(),
        )
        .unwrap();
    assert_eq!(p.starts.load(Ordering::Relaxed), 1);
    assert_eq!(prepared.definitions()[0].form(), 0);
    let rt = {
        let bound = runtime(&execution, prepared.definitions(), bank.clone());
        drop(prepared);
        bound
    };
    let short = Arc::new(HostResourceAccounts::new(
        &GatewayDefaultV1::LIMITS.clone().with_limit(
            ResourceKind::BindingAndContributorProbesPerAdmissionMax,
            Some(3),
        ),
    ));
    assert!(
        preparation
            .inspect(
                &td,
                &ConsumerPreparationCapacity::in_host_pool(&short),
                Default::default()
            )
            .is_err()
    );
    clean(&short);
    let inspection = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let report = preparation
        .inspect(
            &td,
            &ConsumerPreparationCapacity::in_host_pool(&inspection),
            Default::default(),
        )
        .map_err(ConsumerPreparationError::into_core)
        .unwrap();
    assert_eq!(
        report
            .entries()
            .iter()
            .map(|s| (s.form, s.qualification, s.selected))
            .collect::<Vec<_>>(),
        [
            (0, Qualified(BindingId::new(1)), false),
            (1, Ambiguous, false),
            (2, Qualified(BindingId::new(1)), false)
        ]
    );
    assert_eq!(
        inspection
            .account(ResourceKind::BindingArtifactsGlobalMax)
            .used(),
        0
    );
    drop(report);
    clean(&inspection);
    assert_eq!(p.native.load(Ordering::Relaxed), 0);
    assert_eq!(
        tcp.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    drop((td, preparation, execution));
    read_udp(&rt, &peer);
    drop(rt);
    clean(&bank);
}

#[test]
fn unrelated_ambiguity_refuses_complete_admission_while_required_policy_and_inspection_resolve_it() {
    use ConsumerQualification::*;
    let (peer, target) = udp();
    let tcp = TcpListener::bind("127.0.0.1:0").unwrap();
    tcp.set_nonblocking(true).unwrap();
    let fallback = format!("http://{}/b", tcp.local_addr().unwrap());
    let mut value = serde_json::to_value(source(json!([{"href":target}]))).unwrap();
    value["properties"]["b"] =
        json!({"type":"integer", "readOnly":true, "forms":[{"href":fallback}]});
    let td = serde_json::from_value(value.clone()).unwrap();
    let p = Arc::new(Probe::default());
    let (preparation, execution) = registry(vec![registration(1, p.clone()), http(2), http(3)]);
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let prepare_required = |td, requests: &[ConsumerOperation<'_>], probes| {
        let limits = GatewayDefaultV1::LIMITS.clone().with_limit(
            ResourceKind::BindingAndContributorProbesPerAdmissionMax,
            Some(probes),
        );
        let pool = Arc::new(HostResourceAccounts::new(&limits));
        preparation.prepare_required(
            td,
            &ConsumerPreparationCapacity::in_host_pool(&pool),
            requests,
        )
    };

    let [a, b] = [read("a"), read("b")];
    assert!(matches!(
        prepare_required(&td, &[a], 2),
        Err(CoreError::Backpressure(_))
    ));
    clean(&bank);
    let named = prepare_required(&td, &[a], 3).unwrap();
    assert_eq!(named.definitions().len(), 1);
    assert_eq!(named.support()[0].site.site(), a.site);
    let named = {
        let bound = runtime(&execution, named.definitions(), bank.clone());
        drop(named);
        bound
    };

    // Under ADR-0026 complete-interface admission, ambiguity on sibling b refuses the whole Thing.
    assert_ambiguous(
        preparation
            .prepare(
                &td,
                &ConsumerPreparationCapacity::in_host_pool(&bank),
                Default::default(),
            )
            .map_err(ConsumerPreparationError::into_core),
        0,
    );
    assert_ambiguous(prepare_required(&td, &[b], 3), 0);
    assert_ambiguous(prepare_required(&td, &[a, b], 6), 0);

    // Deployment preference over the same WireConvention resolves b to http(2) while keeping UDP for a.
    let preferred_ids = [BindingId::new(2)];
    let preferred = preparation
        .prepare(
            &td,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            ConsumerSelectionPolicy {
                prefer: &preferred_ids,
                ..Default::default()
            },
        )
        .map_err(ConsumerPreparationError::into_core)
        .unwrap();
    assert_eq!(preferred.definitions().len(), 2);
    assert_eq!(preferred.definitions()[0].binding(), BindingId::new(1));
    assert_eq!(preferred.definitions()[1].binding(), BindingId::new(2));
    let preferred = {
        let bound = runtime(&execution, preferred.definitions(), bank.clone());
        drop(preferred);
        bound
    };

    let inventory = preparation
        .inspect(
            &td,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            Default::default(),
        )
        .map_err(ConsumerPreparationError::into_core)
        .unwrap();
    assert!(inventory.entries().iter().any(|s| s.site.site() == b.site
        && s.operation == b.operation
        && s.form == 0
        && s.qualification == Ambiguous));
    drop(inventory);

    let mut ambiguous_only = value.clone();
    ambiguous_only["properties"]
        .as_object_mut()
        .unwrap()
        .remove("a");
    let ambiguous_only = serde_json::from_value(ambiguous_only).unwrap();
    assert_ambiguous(
        preparation
            .prepare(
                &ambiguous_only,
                &ConsumerPreparationCapacity::in_host_pool(&bank),
                Default::default(),
            )
            .map_err(ConsumerPreparationError::into_core),
        0,
    );
    let inventory = preparation
        .inspect(
            &ambiguous_only,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            Default::default(),
        )
        .map_err(ConsumerPreparationError::into_core)
        .unwrap();
    let [entry] = inventory.entries() else {
        panic!("expected one assessed Form");
    };
    assert_eq!(entry.qualification, Ambiguous);
    drop(inventory);

    // Ambiguity on the first viable Form refuses instead of silently skipping to a later Form.
    value["properties"]["b"]["forms"]
        .as_array_mut()
        .unwrap()
        .push(json!({"href":target}));
    let with_later_form = serde_json::from_value(value).unwrap();
    assert_ambiguous(prepare_required(&with_later_form, &[b], 3), 0);
    assert_ambiguous(
        preparation
            .prepare(
                &with_later_form,
                &ConsumerPreparationCapacity::in_host_pool(&bank),
                Default::default(),
            )
            .map_err(ConsumerPreparationError::into_core),
        0,
    );
    let pinned = |selector| ConsumerOperation { selector, ..b };
    let pinned_form = prepare_required(
        &with_later_form,
        &[pinned(ConsumerSelector {
            form: Some(1),
            ..Default::default()
        })],
        3,
    )
    .unwrap();
    assert_eq!(pinned_form.definitions()[0].form(), 1);
    assert_eq!(pinned_form.definitions()[0].binding(), BindingId::new(1));
    drop(pinned_form);
    let pinned_provider = prepare_required(
        &td,
        &[
            a,
            pinned(ConsumerSelector {
                binding: Some(BindingId::new(2)),
                ..Default::default()
            }),
        ],
        4,
    )
    .unwrap();
    assert_eq!(pinned_provider.definitions().len(), 2);
    assert_eq!(pinned_provider.definitions()[1].form(), 0);
    assert_eq!(
        pinned_provider.definitions()[1].binding(),
        BindingId::new(2)
    );
    let pinned_provider = {
        let bound = runtime(&execution, pinned_provider.definitions(), bank.clone());
        drop(pinned_provider);
        bound
    };
    assert_eq!(p.native.load(Ordering::Relaxed), 0);
    assert_eq!(
        tcp.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );

    read_udp(&named, &peer);
    read_udp(&preferred, &peer);
    tcp.set_nonblocking(false).unwrap();
    let tcp = std::thread::spawn(move || {
        let (mut stream, _) = tcp.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut request = [0u8; b"GET /b HTTP/1.1\r\n".len()];
        stream.read_exact(&mut request).unwrap();
        assert_eq!(&request, b"GET /b HTTP/1.1\r\n");
        stream
            .write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 1\r\n\r\n9",
            )
            .unwrap();
    });
    tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            let mut call = pinned_provider
                .0
                .read_property(&pinned_provider.1, "b", Deadline::NONE, now())
                .unwrap();
            let result = tokio::time::timeout(
                Duration::from_secs(5),
                std::future::poll_fn(|cx| call.poll(cx, now()).map(|result| result.unwrap())),
            )
            .await
            .unwrap();
            assert_eq!(&*result.result().unwrap().data().unwrap().body, b"9");
            assert_eq!(result.binding().binding_id(), BindingId::new(2));
        });
    tcp.join().unwrap();
    drop((named, preferred, pinned_provider));
    clean(&bank);
}
