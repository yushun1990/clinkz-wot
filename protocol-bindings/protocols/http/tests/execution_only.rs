//! HTTP installation and execution with only runtime dependencies.
use clinkz_wot_binding_http::{HttpConsumerConfig, try_consumer_execution};
use clinkz_wot_core::{consumer::*, data_schema::*, host_accounts::HostResourceAccounts, *};
use clinkz_wot_foundation::{GatewayDefaultV1, Generation, SlotIndex, StaticResourceProfile};
use std::sync::Arc;

#[test]
fn artifact_handoff_returns_vacant_storage_and_accepts_an_optional_native_value() {
    let slot: Box<dyn HostArtifactStorage> = Box::new(None::<u32>);
    let original = std::ptr::from_ref(slot.as_ref());
    let returned = HostBindingArtifact::try_from_storage(slot).expect_err("vacant program slot");
    assert!(std::ptr::eq(original, returned.as_ref()));
    assert!(returned.payload().is_none());

    let slot = Box::new(Some(None::<u32>));
    let artifact = HostBindingArtifact::try_from_storage(slot)
        .unwrap_or_else(|_| panic!("the optional native program occupies its slot"));
    let artifact = artifact.into_payload::<u32>().unwrap_err();
    assert_eq!(artifact.into_payload::<Option<u32>>().unwrap(), None);
}

#[test]
fn runtime_installation_rejects_foreign_native_data_without_an_io_runtime() {
    let config = HttpConsumerConfig::for_cleartext_ip().unwrap();
    let id = BindingId::new(601);
    let runtime = try_consumer_execution(config, id, BindingGeneration::INITIAL, 0).unwrap();
    let configuration = runtime.consumer_configuration().unwrap();
    let backing = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let registry = ConsumerExecutionRegistry::try_new(
        vec![ConsumerExecutionInput {
            execution: runtime,
            services: config.consumer_services(),
        }],
        &backing,
    )
    .unwrap_or_else(|e| panic!("{:?}", e.error()));
    let content = ConsumerExecutionContent::try_new(
        AffordanceTarget::Property("level".into()),
        Operation::ReadProperty,
        ConsumerFiniteSchemas::Value(ValueSchemas {
            input: None,
            output: Some(PreparedSchema::Type(ValueType::Integer)),
        }),
    )
    .unwrap();
    let bounds = BindingArtifactFootprint::new(1, 0);
    let definition = Arc::new(
        ConsumerDefinition::try_new(ConsumerDefinitionInput {
            content: PreparedConsumerContent::try_new(content, &backing)
                .unwrap_or_else(|e| panic!("{:?}", e.error())),
            binding: id,
            form: 0,
            plan: PlanId::new(SlotIndex::new(0), Generation::INITIAL),
            target: "http://127.0.0.1:1/level".into(),
            configuration,
            content_type: "application/json".into(),
            artifact: BindingArtifact::new(
                configuration.native_compatibility(),
                bounds,
                HostBindingArtifact::try_from_storage(Box::new(Some(())))
                    .unwrap_or_else(|_| panic!("occupied foreign program slot")),
            ),
            funding: Vec::new(),
        })
        .unwrap_or_else(|e| panic!("{:?}", e.error())),
    );
    assert!(
        registry
            .install_definition(&definition, id, backing.clone())
            .is_err()
    );
    assert_eq!(Arc::strong_count(&definition), 1);
}

#[test]
fn source_free_action_checks_actual_configuration_then_invokes_cancels_and_queries() {
    use clinkz_wot_binding_http::{HttpActionConsumer, HttpActionProgram};
    use clinkz_wot_core::{consumer_action::*, security::SecurityRequirement};
    use clinkz_wot_foundation::{ClockId, MonotonicInstant, ResourceKind};
    use clinkz_wot_servient_finite::consumer_action::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        rc::Rc,
        task::{Context, Waker},
        time::{Duration, Instant},
    };

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = listener.local_addr().unwrap();
    let config = HttpConsumerConfig::for_cleartext_ip()
        .unwrap()
        .with_target_capacity(256)
        .unwrap();
    let label = BindingId::new(1);
    let operation = |operation, path| {
        let target = format!("http://{endpoint}/{path}");
        ConsumerActionOperation {
            program: Box::new(HttpActionProgram::try_new(config, &target, operation).unwrap()),
            binding: label,
            endpoint: target.into(),
            form: 0,
            operation,
            request_media: "application/json".into(),
            response_media: None,
            content_coding: None,
            security: SecurityRequirement::NOSEC,
        }
    };
    let definition = Rc::new(
        ConsumerActionDefinition::try_new(ConsumerActionDefinitionInput {
            target: AffordanceTarget::Action("run".into()),
            schemas: ValueSchemas {
                input: None,
                output: Some(PreparedSchema::Type(ValueType::Integer)),
            },
            invoke: operation(Operation::InvokeAction, "run"),
            query: Some(operation(Operation::QueryAction, "status{?id}")),
            cancel: Some(operation(Operation::CancelAction, "stop{?id}")),
            funding: vec![],
        })
        .ok()
        .unwrap(),
    );
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let actual = |native, policy: HttpConsumerConfig| {
        let executor = Rc::new(HttpActionConsumer::new(
            native,
            BindingId::new(99),
            BindingGeneration::INITIAL,
            0,
        ));
        let services = policy.consumer_services();
        let services = RetainedConsumerServices {
            data: ConsumerServiceOwner::retain_data(services.data, &bank)
                .ok()
                .unwrap(),
            access: ConsumerServiceOwner::retain_access(services.access, &bank)
                .ok()
                .unwrap(),
        };
        ConsumerActionExecutions::for_definition(&definition, |_| {
            ConsumerActionExecution::new(executor.clone(), &services)
        })
    };
    let other = config.with_target_capacity(128).unwrap();
    for (native, access) in [(other, other), (config, other)] {
        let refusal =
            ConsumerActionInstallation::try_new(definition.clone(), actual(native, access), &bank)
                .err()
                .expect("check the concrete HTTP program/configuration and actual access service");
        let ((returned, _), error) = refusal.into_parts();
        assert!(Rc::ptr_eq(&returned, &definition));
        assert!(matches!(error.error(), CoreError::UnsupportedOperation(_)));
        assert!(
            ResourceKind::ALL
                .into_iter()
                .all(|kind| bank.account(kind).used() == 0)
        );
    }
    listener.set_nonblocking(true).unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    listener.set_nonblocking(false).unwrap();

    let installed =
        ConsumerActionInstallation::try_new(definition.clone(), actual(config, config), &bank)
            .unwrap_or_else(|error| panic!("{:?}", error.error()));
    let owner = ConsumerInstance::new(ThingSlotId::new(SlotIndex::new(1), Generation::INITIAL));
    let association =
        ConsumerActionAssociation::try_new(owner.reference(), installed, bank.clone())
            .ok()
            .unwrap();
    let calls = ConsumerActions::try_new(1, bank.clone()).unwrap();
    let server = std::thread::spawn(move || {
        for (line, status, response) in [
            (
                "POST /run HTTP/1.1",
                "202 Accepted",
                r#"{"status":"accepted","id":"0123456789abcdef-1"}"#,
            ),
            (
                "DELETE /stop?id=0123456789abcdef-1 HTTP/1.1",
                "200 OK",
                r#"{"status":"cancelling"}"#,
            ),
            (
                "GET /status?id=0123456789abcdef-1 HTTP/1.1",
                "200 OK",
                r#"{"status":"completed","output":24}"#,
            ),
        ] {
            let (mut peer, _) = listener.accept().unwrap();
            peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut request = BufReader::new(&mut peer);
            let mut text = String::new();
            request.read_line(&mut text).unwrap();
            assert_eq!(text.trim_end(), line);
            while !text.is_empty() && text != "\r\n" {
                text.clear();
                request.read_line(&mut text).unwrap();
            }
            write!(peer, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).unwrap();
        }
    });
    let reactor = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .unwrap();
    reactor.block_on(async {
        let now = MonotonicInstant::new(ClockId::new(1), 0);
        let handle = calls
            .invoke_action(&association, None, Deadline::NONE, now)
            .ok()
            .unwrap();
        let drive = |expected| {
            let handle = &handle;
            async move {
                let end = Instant::now() + Duration::from_secs(2);
                while handle.state().unwrap() != expected {
                    handle
                        .progress(&mut Context::from_waker(Waker::noop()), now)
                        .unwrap();
                    assert!(Instant::now() < end);
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
            }
        };
        drive(ConsumerActionState::Pending).await;
        handle.request_cancel(now).unwrap();
        drive(ConsumerActionState::Pending).await;
        assert_eq!(
            handle.remote_cancellation().unwrap(),
            ConsumerActionCancellation::Requested
        );
        handle.query(now).unwrap();
        drive(ConsumerActionState::Completed).await;
        let settlement = handle.take_settlement(now).unwrap();
        assert_eq!(settlement.result().unwrap().data().unwrap().body, b"24");
        assert_eq!(
            settlement
                .selected_form(Operation::QueryAction)
                .unwrap()
                .0
                .binding_id(),
            BindingId::new(99)
        );
    });
    server.join().unwrap();
    drop((calls, association, definition));
    assert!(
        ResourceKind::ALL
            .into_iter()
            .all(|kind| bank.account(kind).used() == 0)
    );
}
