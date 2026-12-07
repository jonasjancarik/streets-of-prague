//! Native captured-neighbor transaction. Actor motion/clock/RNG remain owned by
//! Game; the old resident stays usable until all candidate consumers are ready.
mod enabled;
pub(crate) use enabled::{Finished, RequiredRender, State,FALLBACK_CPU_BYTES};
