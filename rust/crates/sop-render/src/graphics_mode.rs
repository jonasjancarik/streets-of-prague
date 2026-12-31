//! One renderer configuration per native process. The host initializes it
//! before constructing the city, pricing shadow resources or building shaders.
//! A menu edit only changes the profile for the next launch.
use std::sync::OnceLock;

struct Mode {
    enhanced: bool,
    street_taa: bool,
}

static MODE: OnceLock<Mode> = OnceLock::new();

impl Mode {
    fn new(enhanced: bool, neural: bool, taa: Option<&str>) -> Self {
        // Decide before pricing targets. Neural rendering owns its own history.
        Self {
            enhanced,
            street_taa: !neural && switch(taa, enhanced),
        }
    }
}

pub fn initialize(enhanced: bool, neural: bool) {
    let taa = std::env::var("SOP_STREET_TAA").ok();
    assert!(
        MODE.set(Mode::new(enhanced, neural, taa.as_deref()))
            .is_ok(),
        "graphics mode initialized twice"
    );
}

pub fn enhanced() -> bool {
    MODE.get().is_some_and(|mode| mode.enhanced)
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn street_taa() -> bool {
    MODE.get().is_some_and(|mode| mode.street_taa)
}

/// Preserve explicit per-effect overrides for capture and comparison tools.
pub fn feature(name: &str) -> bool {
    switch(std::env::var(name).ok().as_deref(), enhanced())
}

fn switch(value: Option<&str>, default: bool) -> bool {
    match value {
        Some("1") => true,
        Some("0") => false,
        _ => default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn street_temporal_default_and_overrides() {
        assert!(Mode::new(true, false, None).street_taa);
        assert!(!Mode::new(false, false, None).street_taa);
        assert!(!Mode::new(true, false, Some("0")).street_taa);
        assert!(Mode::new(false, false, Some("1")).street_taa);
        assert!(!Mode::new(true, true, None).street_taa);
        assert!(!Mode::new(true, true, Some("1")).street_taa);
    }
}
