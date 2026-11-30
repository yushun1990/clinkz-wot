use super::*;
use clinkz_wot_core::{
    consumer::{
        ConsumerDefinition, ConsumerDefinitionInput, ConsumerExecutionContent,
        ConsumerExecutionInput, ConsumerExecutionRegistry, ConsumerFiniteSchemas, ConsumerInstance,
        PreparedConsumerContent,
    },
    data_schema::{PreparedSchema, ValueSchemas, ValueType},
    host_accounts::HostResourceAccounts,
};
use clinkz_wot_servient_finite::consumer::{ConsumerCalls, StandaloneConsumerAssociation};
use std::{
    io::{Read, Write},
    net::TcpListener,
    time::{Duration, Instant},
};

fn prepared_artifact(target: &str) -> BindingArtifact<HostBindingArtifact> {
    let mut program = HttpArtifact::default();
    program.target[..target.len()].copy_from_slice(target.as_bytes());
    program.target_len = target.len() as u16;
    BindingArtifact::new(
        COMPATIBILITY,
        BindingArtifactFootprint::new(1, size_of::<HttpArtifact>() as u64),
        HostBindingArtifact::try_from_storage(Box::new(Some(program)))
            .unwrap_or_else(|_| panic!("occupied HTTP program slot")),
    )
}

#[test]
fn prepared_http_read_uses_the_same_application_execution_without_preparation() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let target = format!("http://{}/value", listener.local_addr().unwrap());
    let config = HttpConsumerConfig::for_cleartext_ip().unwrap();
    let id = BindingId::new(601);
    let plan = PlanId::new(SlotIndex::new(13), Generation::INITIAL);
    let artifact = prepared_artifact(&target);
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let content = ConsumerExecutionContent::try_new(
        AffordanceTarget::Property("value".into()),
        Operation::ReadProperty,
        ConsumerFiniteSchemas::Value(ValueSchemas {
            input: None,
            output: Some(PreparedSchema::Type(ValueType::Integer)),
        }),
    )
    .unwrap();
    let content =
        PreparedConsumerContent::try_new(content, &bank).unwrap_or_else(|_| panic!("content"));
    let definition = |target: Box<str>, artifact| {
        Arc::new(
            ConsumerDefinition::try_new(ConsumerDefinitionInput {
                content: content.clone(),
                binding: id,
                plan,
                form: 1,
                target,
                artifact,
                configuration: config.configuration,
                content_type: "application/json".into(),
                funding: Vec::new(),
            })
            .unwrap_or_else(|r| panic!("{:?}", r.error())),
        )
    };
    let mapping = definition(target.into(), artifact);
    let provision = |config: HttpConsumerConfig, executor: BindingId| {
        ConsumerExecutionRegistry::try_new(
            vec![ConsumerExecutionInput {
                execution: try_consumer_execution(
                    config,
                    executor,
                    BindingGeneration::new(Generation::INITIAL.checked_next().unwrap()),
                    0,
                )
                .unwrap(),
                services: config.consumer_services(),
            }],
            &bank,
        )
        .unwrap_or_else(|r| panic!("{:?}", r.error()))
    };
    let incompatible = provision(config.with_target_capacity(128).unwrap(), id);
    assert!(
        incompatible
            .install_definition(&mapping, id, bank.clone())
            .is_err()
    );
    drop(incompatible);
    let executor = BindingId::new(602);
    let execution = provision(config, executor);
    let wrong_program = definition(
        mapping.target().into(),
        prepared_artifact("http://127.0.0.1:1/other"),
    );
    assert!(
        execution
            .install_definition(&wrong_program, executor, bank.clone())
            .is_err()
    );
    drop((wrong_program, content));
    let installed = execution
        .install_definition(&mapping, executor, bank.clone())
        .unwrap();
    assert_eq!(installed.binding().binding_id(), executor);
    let instance = ConsumerInstance::new(ThingSlotId::new(SlotIndex::new(1), Generation::INITIAL));
    let association = StandaloneConsumerAssociation::try_new(
        instance.reference(),
        vec![installed],
        Vec::new(),
        bank.clone(),
    )
    .unwrap_or_else(|r| panic!("{:?}", r.error()));
    drop((mapping, execution));
    let read = association.handle().bind_property_read("value").unwrap();
    let calls = ConsumerCalls::try_new(bank.clone(), 1).unwrap();

    listener.set_nonblocking(true).unwrap();
    let peer = std::thread::spawn(move || {
        let end = Instant::now() + Duration::from_secs(5);
        let mut socket = loop {
            match listener.accept() {
                Ok((socket, _)) => break socket,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(Instant::now() < end);
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(e) => panic!("{e}"),
            }
        };
        socket
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            let mut byte = [0];
            socket.read_exact(&mut byte).unwrap();
            head.push(byte[0]);
            assert!(head.len() < 2048);
        }
        assert!(head.starts_with(b"GET /value HTTP/1.1\r\n"));
        socket
            .write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 1\r\n\r\n7",
            )
            .unwrap();
        assert_eq!(socket.read(&mut [0]).unwrap(), 0);
    });
    tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            let now = MonotonicInstant::new(ClockId::new(601), 0);
            let mut call = read.read(&calls, Deadline::NONE, now).unwrap();
            let result = tokio::time::timeout(
                Duration::from_secs(5),
                std::future::poll_fn(|cx| call.poll(cx, now)),
            )
            .await
            .unwrap()
            .unwrap();
            let output = result.result().unwrap();
            assert_eq!(output.data().unwrap().body, b"7");
            assert_eq!(
                output.metadata().binding_response().unwrap().plan_id(),
                plan
            );
            drop(call);
            let outstanding = ResourceKind::PendingHandlerCallsGlobalMax;
            assert_eq!(bank.account(outstanding).used(), 1);
            let pressure = bank
                .reserve(outstanding, bank.account(outstanding).limit() - 1)
                .unwrap();
            assert!(matches!(
                read.read(&calls, Deadline::NONE, now),
                Err(CoreError::LimitExceeded { resource, .. }) if resource == outstanding
            ));
            drop(result);
            let next = read.read(&calls, Deadline::NONE, now).unwrap();
            drop((next, pressure));
        });
    peer.join().unwrap();
    drop((read, association, calls, instance));
    assert!(
        ResourceKind::ALL
            .into_iter()
            .all(|kind| bank.account(kind).used() == 0)
    );
}
