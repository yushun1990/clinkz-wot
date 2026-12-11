//! cargo run -p clinkz-wot-binding-http --example read_property -- TD.json PROPERTY [ALIAS]
//!
//! The TD must describe an individual whose entire interface fits the supplied
//! HTTP/IP Read deployment. An anonymous TD uses the provided local alias.
use clinkz_wot::{Servient, host::IndividualSource};
use std::time::{Duration, Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !(2..=3).contains(&args.len()) {
        return Err("usage: read_property TD.json PROPERTY [ALIAS]".into());
    }
    let json = std::fs::read(&args[0])?;
    async_io::block_on(async {
        let site = Servient::new().with_binding(clinkz_wot_binding_http::client()?)?;
        let source = IndividualSource::json(&json);
        let thing = match args.get(2) {
            Some(alias) => site.consume_as(alias, source).await?,
            None => site.consume(source).await?,
        };
        let key = thing.key().to_owned();
        drop(thing);
        let thing = site.consumed().get(&key)?;
        let value = thing
            .read_property_until(&args[1], Instant::now() + Duration::from_secs(10))
            .await?;
        println!("{}", std::str::from_utf8(value.body())?);
        Ok(())
    })
}
