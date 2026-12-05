//! Source crash control, recipes and qualified retained DSP. Actual ordered
//! gameplay collision events remain an integration-owned admission requirement.
//! `control`, `names`, `recipe`, `dsp`, `shaper` (and `../wave.rs`) are pure
//! Source behavior the browser host compiles unchanged through #[path].
#[cfg(test)]
use sop_app::sound::{EarRight, Gate};
mod control;
pub use control::*;
mod dsp;
mod names;
pub mod recipe;
pub mod recordings;
mod shaper;
#[cfg(test)]
mod tests;
pub(super) mod transport;
