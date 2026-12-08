//! cargo run -p clinkz-wot-binding-http --example read_property -- TD.json PROPERTY [ALIAS]
//!
//! The TD must describe an individual whose entire interface fits the supplied
//! HTTP/IP Read deployment. An anonymous TD uses the provided local alias.
use clinkz_wot::core::InteractionStatus;
use clinkz_wot::host::{
    HostConsumer, IndividualSource, ReadDeployment, ReadSelection, ReadTarget, ReadWorkers,
};
use clinkz_wot_binding_http::{HttpReadWorker, read_provider};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !(2..=3).contains(&args.len()) {
        return Err("usage: read_property TD.json PROPERTY [ALIAS]".into());
    }
    let json = std::fs::read(&args[0])?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let mut workers = ReadWorkers::default();
        workers.add("http", Arc::new(HttpReadWorker::current()?))?;
        let deployment = ReadDeployment {
            target: ReadTarget::new(vec![read_provider("http")], ReadSelection::Unpinned)?,
            workers,
        };
        let host = HostConsumer::new()?;
        let thing = host.consume(
            IndividualSource::json(&json),
            &deployment,
            args.get(2).map(String::as_str),
        )?;
        let key = thing.key().to_owned();
        drop(thing);

        let thing = host.lookup(&key)?.ok_or("consumed Thing disappeared")?;
        let outcome = thing
            .read_until(&args[1], Instant::now() + Duration::from_secs(10))
            .await?;
        let value = outcome.result().map_err(Clone::clone)?;
        if outcome.status() != Some(InteractionStatus::Ok) {
            return Err("the selected Read returned a declared failure".into());
        }
        println!("{}", std::str::from_utf8(value.body())?);
        Ok(())
    })
}
