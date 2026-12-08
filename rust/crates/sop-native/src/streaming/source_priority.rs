//! Ordering of the existing Source worker and initial page uploads. No owner,
//! reservation or readiness is minted here; callers retain all existing gates.

pub(crate) fn optional_source(scene: bool, capture: bool) -> bool {
    !scene && !capture
}

pub(crate) fn prepare_source(cpu_needed: bool, scene: bool, capture: bool) -> bool {
    !cpu_needed || !optional_source(scene, capture)
}

pub(crate) fn initial_capture_prerequisite(
    scene_required: bool,
    requested: bool,
    source_ir_missing: bool,
) -> bool {
    scene_required && requested && source_ir_missing
}

pub(crate) fn initial_upload(
    collision: bool,
    requested: bool,
    protected: bool,
    union_complete: bool,
    scene_required: bool,
) -> bool {
    collision && requested && (protected || union_complete || scene_required)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_swan_cold_sources_finish_before_restarting_visual_work() {
        // R214a: 52_58:g8 is an initial Collision upload already requested and
        // reserved (6,746,168 B), outside the protected camera union. Scene CPU
        // preparation prevents that union from being complete. 54_60:g19 is
        // joined noncapture visual work, cancelled/recreated 206 times.
        assert!(initial_upload(true, true, false, false, true));
        assert!(!prepare_source(true, false, false));
        assert!(prepare_source(true, true, true));
        assert!(prepare_source(true, false, true));
        // A preempted optional candidate cannot immediately regain the same
        // lane; after the actual source is installed ordinary visuals resume.
        assert!(!prepare_source(true, false, false));
        assert!(prepare_source(false, false, false));
        assert!(initial_capture_prerequisite(true, true, true));
        assert!(!initial_capture_prerequisite(true, true, false),
            "accepted IR ends the temporary GPU prerequisite, even while CPU support stays required");
    }

    #[test]
    fn source_priority_never_invents_gpu_demand_or_general_readiness() {
        assert!(!initial_upload(true, false, false, false, true));
        assert!(!initial_upload(false, true, false, false, true));
        assert!(!initial_upload(true, true, false, false, false));
        assert!(!initial_capture_prerequisite(true, false, true));
        assert!(!initial_capture_prerequisite(false, true, true));
        assert!(initial_upload(true, true, true, false, false));
        assert!(initial_upload(true, true, false, true, false));
        // A changing Scene requirement simply removes the exception; the
        // ordinary reserve/upload/Queue ACK/cancellation owners are untouched.
        assert!(!initial_upload(true, true, false, false, false));
    }
}
