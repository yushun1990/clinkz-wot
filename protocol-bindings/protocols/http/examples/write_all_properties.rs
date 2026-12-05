//! cargo run -p clinkz-wot-binding-http --example write_all_properties -- TD.json VALUES.json
use clinkz_wot_binding_http::{
    HttpConsumerConfig, HttpConsumerSecurity, try_consumer_execution, try_consumer_preparation,
};
use clinkz_wot_core::consumer::{ConsumerExecutionInput, ConsumerExecutionRegistry};
use clinkz_wot_core::{host_accounts::HostResourceAccounts, *};
use clinkz_wot_foundation::*;
use clinkz_wot_planning::open_consumer::{
    ConsumerPreparationCapacity, ConsumerPreparationError, ConsumerRegistry,
};
use clinkz_wot_servient_finite::consumer::{ConsumerCalls, StandaloneConsumerAssociation};
use std::{
    sync::Arc,
    task::{Context, Poll, Waker},
    time::{Duration, Instant},
};
fn main() -> CoreResult<()> {
    let args: Vec<_> = std::env::args().collect();
    assert_eq!(
        args.len(),
        3,
        "provide TD.json and complete writable VALUES.json"
    );
    let input = Payload::new(std::fs::read(&args[2]).unwrap(), "application/json");
    let thing: clinkz_wot_td::thing::Thing =
        serde_json::from_slice(&std::fs::read(&args[1]).unwrap()).unwrap();
    let bank = Arc::new(HostResourceAccounts::new(GatewayDefaultV1::LIMITS));
    let config = HttpConsumerConfig::for_cleartext_ip()?;
    let binding = BindingId::new(600);
    let target = try_consumer_preparation(config, binding, HttpConsumerSecurity::NoSec)?;
    let registry =
        ConsumerRegistry::try_new(vec![target]).map_err(|e| e.error().error().clone())?;
    let prepared = registry
        .prepare(
            &thing,
            &ConsumerPreparationCapacity::in_host_pool(&bank),
            Default::default(),
        )
        .map_err(ConsumerPreparationError::into_core)
        .unwrap();
    drop((thing, registry));
    let execution = ConsumerExecutionRegistry::try_new(
        vec![ConsumerExecutionInput {
            execution: try_consumer_execution(config, binding, BindingGeneration::INITIAL, 600)?,
            services: config.consumer_services(),
        }],
        &bank,
    )
    .map_err(|e| e.error().error().clone())?;
    let (definitions, funding) = execution.install(prepared.definitions(), bank.clone())?;
    drop((prepared, execution));
    let consumer =
        clinkz_wot_core::consumer::ConsumerInstance::new(clinkz_wot_core::ThingSlotId::new(
            clinkz_wot_foundation::SlotIndex::new(0),
            clinkz_wot_foundation::Generation::INITIAL,
        ));
    let association = StandaloneConsumerAssociation::try_new(
        consumer.reference(),
        definitions,
        funding,
        bank.clone(),
    )
    .unwrap_or_else(|e| panic!("{:?}", e.error()));
    let calls = ConsumerCalls::try_new(bank.clone(), 1).unwrap();
    let clock = Instant::now();
    let now = || MonotonicInstant::new(ClockId::new(600), clock.elapsed().as_millis() as u64);
    let io = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .unwrap();
    let outcome = io.block_on(async {
        let mut call = association
            .write_all_properties(&calls, input, Deadline::NONE, now())
            .unwrap_or_else(|e| panic!("{:?}", e.error()));
        let result = loop {
            if let Poll::Ready(result) = call.poll(&mut Context::from_waker(Waker::noop()), now()) {
                break result?;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        };
        match result.result() {
            Ok(_) => println!("Collection completed: {:?}", result.effect()),
            Err(error) => eprintln!(
                "{error:?}; effect={:?}; no automatic replay",
                result.effect()
            ),
        }
        Ok(())
    });
    drop((association, calls));
    assert!(
        ResourceKind::ALL
            .iter()
            .all(|&kind| bank.account(kind).used() == 0)
    );
    outcome
}
