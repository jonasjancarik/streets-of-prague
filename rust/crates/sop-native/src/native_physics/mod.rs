//! Native compatibility path for the one shared CPU Scene.
#[cfg(not(test))]
pub use sop_physics::*;
// Existing private CPU carriers compile the identical canonical source under
// their own test cfg; production always uses the shared crate/re-export above.
#[cfg(test)]
#[path="../../../sop-physics/src/engine/mod.rs"]
mod canonical;
#[cfg(test)]
pub use canonical::*;
#[cfg(test)]
#[path="../../../sop-physics/src/people_primitives.rs"]
pub mod people_primitives;
