//! Life-size source Rocketbox preparation, separate from the simple 64-bone kit.
//! CPU preparation is not renderer readiness or native visual qualification.
mod clips;
mod controller;
mod driver_seat;
mod dye;
pub use controller::*;
pub use driver_seat::*;
pub use dye::*;
mod source;
pub use clips::*;
mod sampler;
mod source_action;
pub use source_action::MountedWeights;
pub use sampler::*;
mod footing;
mod math;
mod placement;
mod prepared;
pub use footing::*;
pub use placement::*;
pub use prepared::*;
pub mod texture;
pub(super) use source::preflight;
pub use source::*;

#[cfg(not(target_arch="wasm32"))]
pub mod middle;
