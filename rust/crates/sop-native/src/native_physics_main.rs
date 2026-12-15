//! Native Source R2 host integration, plus explicit historical R1 qualification.
//! Foundation/demo remains unrequested; unavailable engines refuse before loading.
#[path = "native_physics_main/clock.rs"]
#[cfg_attr(not(feature="rapier-physics"),allow(dead_code,reason="Default host uses only the scripted DT validator; scheduler is R1-only"))]
pub mod clock;
use anyhow::{Result, ensure};
pub(super) const SCENE_RESERVATION:usize=96*1024*1024;
// R156's actual seventh-owner+eighth-candidate shape overlap is135,732,092B.
// Native Cache49 prepays the combined Scene and host, including the full
// 160-prop furniture bank. The engine's own 19 MiB cap stays in force.
// shared/browser125+19 and all explicit low-budget Scene constructors stay fixed.
pub(super) const NATIVE_R2_RECORD_BYTES:usize=20*1024*1024;
pub(super) const R2_SCENE_RESERVATION:usize=192*1024*1024+NATIVE_R2_RECORD_BYTES;
/// Same finite Native render/CPU page-owner capacity; no additional byte credit.
pub(super) const SOURCE_CHUNKS:usize=49;
#[cfg(feature="rapier-physics")]
const _:()=assert!(SOURCE_CHUNKS==crate::native_physics::NATIVE_R2_SOURCE_CHUNKS);
#[cfg(feature="rapier-physics")]
pub(super) const R2_MEMORY_PROFILE:&str="native_full_city_192_20_adaptive_v1_tiles49";
pub(super) fn scene_reservation(r2:bool)->usize{if r2{R2_SCENE_RESERVATION}else{SCENE_RESERVATION}}
/// Same validated cold constructor choice as the Native Cache49 Scene.
pub(crate) fn source_work_for_mode(requested:bool,r2:bool)->sop_world::ground_work::Profile{
    #[cfg(feature="rapier-physics")]
    if requested&&r2{return sop_world::ground_work::Profile::NativeFullCityCache49;}
    let _=(requested,r2);sop_world::ground_work::Profile::Shared
}
pub use clock::DT;
impl State {
    pub fn new_mode(requested:bool,r2:bool)->Result<Self>{let mut state=Self::new(requested);state.enable_r2(r2)?;Ok(state)}
    pub fn source_ground_work_profile(&self)->sop_world::ground_work::Profile{
        let selected=self.native_full_city_cache49_selected();source_work_for_mode(selected,selected)
    }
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

#[cfg(test)]
mod work_profile_tests {
    use super::*;
    use sop_world::ground_work::Profile;
    #[test]
    fn source_work_selection_requires_the_native_r2_constructor() {
        for (requested,r2) in [(false,false),(false,true),(true,false)] {
            assert_eq!(source_work_for_mode(requested,r2),Profile::Shared);
        }
        #[cfg(feature="rapier-physics")]
        {
            assert_eq!(source_work_for_mode(true,true),Profile::NativeFullCityCache49);
            let cold=State::new_mode(true,true).unwrap();
            assert_eq!(cold.source_ground_work_profile(),Profile::NativeFullCityCache49);
            assert_eq!(State::new_mode(true,false).unwrap().source_ground_work_profile(),Profile::Shared);
        }
        #[cfg(not(feature="rapier-physics"))]
        assert_eq!(source_work_for_mode(true,true),Profile::Shared);
        assert_eq!(State::new(false).source_ground_work_profile(),Profile::Shared);
    }
}
