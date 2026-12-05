//! Web of Things preparation and explicitly composed execution capabilities.
#![no_std]
pub mod core {
    pub use clinkz_wot_core::*;
}
pub mod td {
    pub use clinkz_wot_td::*;
}
pub mod planning {
    pub use clinkz_wot_planning::*;
}
pub mod discovery {
    pub use clinkz_wot_discovery::*;
}
pub mod servient {
    pub use clinkz_wot_servient::*;
}
#[cfg(feature = "cbor")]
pub mod cbor {
    pub use clinkz_wot_codec_cbor::*;
}
pub mod prelude {
    pub use crate::core::{
        CoreError, CoreResult, InteractionInput, InteractionOutput, Payload, ReadPropertyHandler,
    };
    #[cfg(all(feature = "std", target_has_atomic = "ptr"))]
    pub use crate::servient::consumer::{
        ConsumeOptions, ConsumedThing, ConsumerAdmissionError, ConsumerBindingEntry,
        ConsumerDeployment, ConsumerKeySpec, ConsumerPoolLimits, ConsumerPreparationCapacity,
        ConsumerPreparationLimits, ConsumerResource, ConsumerResourcePool, ConsumerResourceUsage,
        ConsumerThingKey, HostConsumer, HostConsumerLimits, PreparedConsumerInterface,
        SemanticLimit,
    };
    #[cfg(feature = "std")]
    pub use crate::servient::host_producer::{
        ExposurePolicy, FiniteProducerRegistration, HostProducer, HostProducerLimits,
    };
    #[cfg(feature = "std")]
    pub use crate::servient::{Servient, ServientBuilder};
    pub use crate::servient::{ServientError, ServientResult};
}
