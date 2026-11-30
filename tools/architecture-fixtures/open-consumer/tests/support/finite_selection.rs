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

fn assert_ambiguous(result: CoreResult<PreparedConsumer>, form: u32) {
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
    let mut jobs = 0;
    let prepared = preparation
        .prepare(
            &td,
            &GatewayDefaultV1::LIMITS,
            bank.clone(),
            ConsumerSelector::default(),
            &mut work().with_remaining(WorkClass::ProviderProbes, 3),
            |job| {
                jobs += 1;
                drive(job);
            },
        )
        .unwrap();
    assert_eq!(jobs, 3, "only providers on the first Form ran native jobs");
    assert_eq!(p.starts.load(Ordering::Relaxed), 1);
    assert_eq!(prepared.definitions()[0].form(), 0);
    assert_eq!(
        prepared
            .support()
            .iter()
            .map(|s| (s.qualification, s.selected))
            .collect::<Vec<_>>(),
        [
            (Qualified(BindingId::new(1)), true),
            (Unexamined, false),
            (Unexamined, false)
        ]
    );
    let rt = runtime(&execution, prepared, bank.clone());

    let inspection = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let short = preparation.inspect(
        &td,
        &GatewayDefaultV1::LIMITS,
        inspection.clone(),
        &mut work().with_remaining(WorkClass::ProviderProbes, 3),
        drive,
    );
    assert!(matches!(short, Err(CoreError::Backpressure(_))));
    clean(&inspection);
    let mut jobs = 0;
    let report = preparation
        .inspect(
            &td,
            &GatewayDefaultV1::LIMITS,
            inspection.clone(),
            &mut work(),
            |job| {
                jobs += 1;
                drive(job);
            },
        )
        .unwrap();
    assert_eq!(
        jobs, 8,
        "inspection ran the first and last Forms and both HTTP competitors"
    );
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
fn unrelated_ambiguity_leaves_named_and_default_reads_callable() {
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
    let limit = &GatewayDefaultV1::LIMITS;
    let prepare_required = |td, requests: &[ConsumerOperation<'_>], probes| {
        preparation.prepare_required(
            td,
            limit,
            bank.clone(),
            requests,
            &mut work().with_remaining(WorkClass::ProviderProbes, probes),
            drive,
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
    let named = runtime(&execution, named, bank.clone());

    let default = prepare(&preparation, &td, bank.clone());
    assert_eq!(default.definitions().len(), 1);
    assert_eq!(
        default
            .support()
            .iter()
            .map(|s| (s.site.site(), s.qualification))
            .collect::<Vec<_>>(),
        [(a.site, Qualified(BindingId::new(1))), (b.site, Ambiguous)]
    );
    let default = runtime(&execution, default, bank.clone());
    assert_ambiguous(prepare_required(&td, &[b], 3), 0);
    assert_ambiguous(prepare_required(&td, &[a, b], 6), 0);

    let inventory = preparation
        .inspect(&td, limit, bank.clone(), &mut work(), drive)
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
        preparation.prepare(
            &ambiguous_only,
            limit,
            bank.clone(),
            ConsumerSelector::default(),
            &mut work(),
            drive,
        ),
        0,
    );
    let inventory = preparation
        .inspect(&ambiguous_only, limit, bank.clone(), &mut work(), drive)
        .unwrap();
    let [entry] = inventory.entries() else {
        panic!("expected one assessed Form");
    };
    assert_eq!(entry.qualification, Ambiguous);
    drop(inventory);

    value["properties"]["b"]["forms"]
        .as_array_mut()
        .unwrap()
        .push(json!({"href":target}));
    let with_later_form = serde_json::from_value(value).unwrap();
    assert_ambiguous(prepare_required(&with_later_form, &[b], 3), 0);
    let default_with_later = prepare(&preparation, &with_later_form, bank.clone());
    assert!(
        default_with_later
            .support()
            .iter()
            .any(|s| s.site.site() == b.site && s.form == 1 && s.qualification == Unexamined)
    );
    drop(default_with_later);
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
    let pinned_provider = runtime(&execution, pinned_provider, bank.clone());
    assert_eq!(p.native.load(Ordering::Relaxed), 0);
    assert_eq!(
        tcp.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );

    read_udp(&named, &peer);
    read_udp(&default, &peer);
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
    drop((named, default, pinned_provider));
    clean(&bank);
}
