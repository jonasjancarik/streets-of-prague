//! Shared authenticated CPU Rapier Scene. No host scheduler, IO or renderer.
#[path="engine/mod.rs"]
mod native_physics;
pub use native_physics::*;
pub(crate) use sop_world::lamp_post_source as native_lamp_post_source;

pub mod people_primitives;
