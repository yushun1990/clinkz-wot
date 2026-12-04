//! cargo run -p clinkz-wot-binding-http --example read_property -- TD.json PROPERTY
use clinkz_wot_binding_http::{HttpConsumerConfig, try_consumer_registration};
use clinkz_wot_core::*;
use clinkz_wot_foundation::*;
use clinkz_wot_servient::consumer::{ConsumerDeployment, HostConsumer, HostConsumerLimits};
use std::{
    task::{Context, Poll, Waker},
    time::{Duration, Instant},
};

fn main() -> CoreResult<()> {
    let args: Vec<_> = std::env::args().collect();
    assert_eq!(args.len(), 3, "provide TD.json and property name");
    let thing: clinkz_wot_td::thing::Thing =
        serde_json::from_slice(&std::fs::read(&args[1]).unwrap()).unwrap();

    let config = HttpConsumerConfig::for_cleartext_ip()?;
    let deployment = ConsumerDeployment::new().with_pair(try_consumer_registration(
        config,
        BindingId::new(600),
        BindingGeneration::INITIAL,
        600,
    )?);
    let consumer = HostConsumer::try_new(
        deployment,
        HostConsumerLimits {
            max_things: 1,
            max_calls: 1,
            ..HostConsumerLimits::default()
        },
    )?;

    // Admit the complete described interface once, drop the initial view, and
    // recover the Thing by its scoped name.
    let initial = consumer
        .consume(&thing)
        .map_err(|err| err.into_core())?;
    let key = initial.key().clone();
    drop((initial, thing));

    let recovered = consumer.thing(&key)?;
    let read = recovered.bind_property_read(&args[2])?;
    let clock = Instant::now();
    let now = || MonotonicInstant::new(ClockId::new(600), clock.elapsed().as_millis() as u64);
    let io = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .enable_time()
        .build()
        .unwrap();
    let outcome = io.block_on(async {
        let mut call = read.read(consumer.calls(), Deadline::NONE, now())?;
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

    consumer.remove(&key)?;
    drop((recovered, read));
    let accounts = consumer.accounts().clone();
    drop(consumer);
    assert!(
        ResourceKind::ALL
            .iter()
            .all(|&kind| accounts.account(kind).used() == 0)
    );
    outcome
}
