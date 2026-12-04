//! Native compatibility path; pure linear ownership is shared with browser.
#[cfg(not(test))]
pub use sop_app::road_player::*;
#[cfg(test)]
#[path="../../sop-app/src/road/native_player_vehicle.rs"]
mod canonical;
#[cfg(test)]
pub use canonical::*;
