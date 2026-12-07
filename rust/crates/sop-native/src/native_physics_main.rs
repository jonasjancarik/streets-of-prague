//! Native Source R2 host integration, plus explicit historical R1 qualification.
//! Foundation/demo remains unrequested; unavailable engines refuse before loading.
#[path = "native_physics_main/clock.rs"]
#[cfg_attr(not(feature="rapier-physics"),allow(dead_code,reason="Default host uses only the scripted DT validator; scheduler is R1-only"))]
pub mod clock;
use anyhow::{Result, ensure};
pub(super) const SCENE_RESERVATION:usize=96*1024*1024;
// R156's actual seventh-owner+eighth-candidate shape overlap is135,732,092B.
// This explicit Native full-city profile prepays192MiB shapes+19MiB records;
// shared/browser125+19 and all explicit low-budget Scene constructors stay fixed.
pub(super) const R2_SCENE_RESERVATION:usize=211*1024*1024;
/// Same finite Native render/CPU page-owner capacity; no additional byte credit.
pub(super) const SOURCE_CHUNKS:usize=49;
#[cfg(feature="rapier-physics")]
const _:()=assert!(SOURCE_CHUNKS==crate::native_physics::NATIVE_R2_SOURCE_CHUNKS);
#[cfg(feature="rapier-physics")]
pub(super) const R2_MEMORY_PROFILE:&str="native_full_city_192_19_cache2048_tiles49";
pub(super) fn scene_reservation(r2:bool)->usize{if r2{R2_SCENE_RESERVATION}else{SCENE_RESERVATION}}
pub use clock::DT;
impl State {
    pub fn new_mode(requested:bool,r2:bool)->Result<Self>{let mut state=Self::new(requested);state.enable_r2(r2)?;Ok(state)}
}
#[path="native_physics_main/map_scope.rs"]
mod map_scope;
pub use map_scope::MapScope;
pub fn validate_request(requested: bool) -> Result<()> {
    ensure!(
        !requested || cfg!(feature = "rapier-physics"),
        "--rapier-r1 requires a native build with feature rapier-physics"
    );
    Ok(())
}
#[cfg(feature = "rapier-physics")]
#[path = "native_physics_main/enabled.rs"]
mod enabled;
#[cfg(feature = "rapier-physics")]
pub use enabled::{Finished, Key, State, Work};
#[cfg(not(feature = "rapier-physics"))]
#[path = "native_physics_main/disabled.rs"]
mod disabled;
#[cfg(not(feature = "rapier-physics"))]
pub use disabled::{Finished, Key, State, Work};

#[cfg(feature = "rapier-physics")]
pub use crate::native_physics::LegacyHatchRole;
#[cfg(not(feature = "rapier-physics"))]
#[derive(Clone, Copy)]
pub enum LegacyHatchRole {
    DrivenPhysical,
    NullControl,
}
