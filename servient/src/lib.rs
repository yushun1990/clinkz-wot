//! Caller-driven Producer installation, composition and static exposure.
#![no_std]

#[cfg(feature = "std")]
extern crate std;

extern crate alloc;

mod error;
#[cfg(feature = "std")]
pub mod host_producer;
#[cfg(feature = "std")]
pub mod producer;
#[cfg(feature = "std")]
pub mod producer_composition;
#[cfg(feature = "std")]
mod producer_execution;
#[cfg(feature = "std")]
pub mod producer_installation;
mod property_read;

pub use clinkz_wot_servient_finite::borrowed_consumer;
pub use error::{ServientError, ServientResult};
pub use property_read::{CompiledPlanSetState, ExposeState, StaticServient, StaticServientBuilder};
