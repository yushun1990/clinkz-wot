//! cargo run -p clinkz-wot-binding-http --example read_multiple_properties -- TD.json level on
use clinkz_wot_binding_http::{
    HttpConsumerConfig, HttpConsumerSecurity, try_consumer_execution, try_consumer_preparation,
};
use clinkz_wot_core::consumer::{ConsumerExecutionInput, ConsumerExecutionRegistry};
use clinkz_wot_core::{host_accounts::HostResourceAccounts, *};
use clinkz_wot_foundation::*;
use clinkz_wot_planning::open_consumer::{ConsumerRegistry, ConsumerSelector};
use clinkz_wot_servient_finite::consumer::{ConsumerCalls, StandaloneConsumerAssociation};
use std::{
    sync::Arc,
    task::{Context, Poll, Waker},
    time::{Duration, Instant},
};
fn work() -> WorkBudget {
    WorkClass::ALL
        .into_iter()
        .fold(WorkBudget::new(), |b, w| b.with_remaining(w, 1_000_000))
}
fn main() -> CoreResult<()> {
    let args: Vec<_> = std::env::args().collect();
    assert!(
        args.len() >= 2,
        "provide TD.json followed by Property names"
    );
    let names: Vec<_> = args[2..].iter().map(String::as_str).collect();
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
            GatewayDefaultV1::LIMITS,
            bank.clone(),
            ConsumerSelector::default(),
            &mut work(),
            |job| {
                while !job.is_finished() {
                    job.step(&mut work(), false);
                }
            },
        )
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
            .read_multiple_properties(&calls, &names, Deadline::NONE, now())
            .unwrap();
        let result = loop {
            if let Poll::Ready(result) = call.poll(&mut Context::from_waker(Waker::noop()), now()) {
                break result?;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        };
        match result.result() {
            Ok(output) => println!("{}", String::from_utf8_lossy(&output.data().unwrap().body)),
            Err(error) => eprintln!("{error:?}"),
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
