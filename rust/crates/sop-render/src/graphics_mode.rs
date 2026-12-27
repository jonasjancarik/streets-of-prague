//! One renderer configuration per native process. The host initializes it
//! before constructing the city, pricing shadow resources or building shaders.
//! A menu edit only changes the profile for the next launch.
use std::sync::OnceLock;

static ENHANCED: OnceLock<bool> = OnceLock::new();

pub fn initialize(enhanced: bool) {
    ENHANCED.set(enhanced).expect("graphics mode initialized twice");
    sop_world::building_close::initialize_window_falloff(feature("SOP_EMISSIVE_VOXELS"));
}

pub fn enhanced() -> bool {
    ENHANCED.get().copied().unwrap_or(false)
}

/// Preserve explicit per-effect overrides for capture and comparison tools.
pub fn feature(name: &str) -> bool {
    match std::env::var(name).as_deref() {
        Ok("1") => true,
        Ok("0") => false,
        _ => enhanced(),
    }
}
