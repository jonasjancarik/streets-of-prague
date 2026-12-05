//! Native compatibility path; pure linear ownership is shared with browser.
#[cfg(not(test))]
pub use sop_app::road_motion::*;
#[cfg(test)]
#[path="../../sop-app/src/road/native_motion.rs"]
#[cfg_attr(not(feature="rapier-physics"), allow(dead_code, reason="Default Native private-test carrier uses legacy adapters; external host methods are checked in shared App and feature builds"))]
mod canonical;
#[cfg(test)]
pub use canonical::*;
