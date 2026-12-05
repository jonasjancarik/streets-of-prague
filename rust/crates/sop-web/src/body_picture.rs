//! Same pure Native body identity/SELF cycle frame, without a second poser.
#[path = "../../sop-native/src/presentation/hatch_input.rs"]
mod hatch_input;
pub use hatch_input::HatchInput;
#[path = "../../sop-native/src/presentation/bodies.rs"]
pub mod bodies;
pub use bodies::{BodyContext, BodyFrame, ControlledAppearance, MountedSelf};

#[path = "../../sop-native/src/presentation/carried_bag.rs"]
mod carried_bag;
pub use carried_bag::carried_bag_instance;
