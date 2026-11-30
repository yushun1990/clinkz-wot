//! cargo run -p clinkz-wot-binding-http --example read_property -- TD.json PROPERTY
use clinkz_wot_binding_http::{
    HttpConsumerConfig, HttpConsumerSecurity, try_consumer_execution, try_consumer_preparation,
};
use clinkz_wot_core::consumer::{ConsumerExecutionInput, ConsumerExecutionRegistry};
use clinkz_wot_core::{host_accounts::HostResourceAccounts, thing::AffordanceSite, *};
use clinkz_wot_foundation::*;
use clinkz_wot_planning::open_consumer::{ConsumerOperation, ConsumerRegistry, ConsumerSelector};
use clinkz_wot_servient_finite::consumer::{
    ConsumerCalls, ConsumerOwner, StandaloneConsumerAssociation,
};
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
    assert_eq!(args.len(), 3, "provide TD.json and property name");
    let thing: clinkz_wot_td::thing::Thing =
        serde_json::from_slice(&std::fs::read(&args[1]).unwrap()).unwrap();
    let bank = Arc::new(HostResourceAccounts::new(&GatewayDefaultV1::LIMITS));
    let config = HttpConsumerConfig::for_cleartext_ip()?;
    let binding = BindingId::new(600);
    let target = try_consumer_preparation(config, binding, HttpConsumerSecurity::NoSec)?;
    let registry =
        ConsumerRegistry::try_new(vec![target]).map_err(|e| e.error().error().clone())?;
    let prepared = registry.prepare_required(
        &thing,
        &GatewayDefaultV1::LIMITS,
        bank.clone(),
        &[ConsumerOperation {
            site: AffordanceSite::Property(&args[2]),
            operation: Operation::ReadProperty,
            selector: ConsumerSelector::default(),
        }],
        &mut work(),
        |job| {
            while !job.is_finished() {
                job.step(&mut work(), false);
            }
        },
    )?;
    drop(registry);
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
    let owner = ConsumerOwner::try_new(bank.clone(), 1, 1).unwrap();
    let registered = clinkz_wot_servient::consumer::register_thing(&owner, &thing, &mut work())
        .expect("ID-addressed registration requires a unique TD id");
    let thing_id = registered.thing_id().to_owned();
    drop((registered, thing));
    // This move-only startup input is transferred into the managed owner. It
    // is not an application-owned registered lifetime or a retained handle table.
    let standalone = StandaloneConsumerAssociation::try_new(
        owner.instance(&thing_id).unwrap().consumer(),
        definitions,
        funding,
        bank.clone(),
    )
    .unwrap_or_else(|e| panic!("{:?}", e.error()));
    drop(
        owner
            .set_configuration(&thing_id, "default", standalone, &mut work())
            .unwrap_or_else(|e| panic!("{:?}", e.error())),
    );
    // Retain the selected operation for repeated use without another name
    // lookup or fixed-target resolution. Each read still checks live permission.
    let read = owner
        .association(&thing_id, "default")
        .unwrap()
        .bind_property_read(&args[2])
        .unwrap();
    let calls = ConsumerCalls::try_new(bank.clone(), 1).unwrap();
    let clock = Instant::now();
    let now = || MonotonicInstant::new(ClockId::new(600), clock.elapsed().as_millis() as u64);
    let io = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .unwrap();
    let outcome = io.block_on(async {
        let mut call = read.read(&calls, Deadline::NONE, now()).unwrap();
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
    owner.remove_thing(&thing_id, &mut work()).unwrap();
    drop((owner, calls, read));
    assert!(
        ResourceKind::ALL
            .iter()
            .all(|&kind| bank.account(kind).used() == 0)
    );
    outcome
}
