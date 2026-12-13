//! Web of Things preparation and explicitly composed execution capabilities.
#![no_std]
#[cfg(feature = "std")]
extern crate std;
#[cfg(feature = "std")]
pub mod host;
#[cfg(feature = "std")]
pub use host::Servient;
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
#[cfg(feature = "cbor")]
pub mod cbor {
    pub use clinkz_wot_codec_cbor::*;
}
pub mod prelude {
    pub use crate::core::{CoreError, CoreResult};
    #[cfg(feature = "std")]
    pub use crate::{Servient, host::IndividualSource};
}
