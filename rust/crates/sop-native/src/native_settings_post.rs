//! Settings "Motion blur when driving" seam with the postprocessing owner
//! (Source post.ts blurOn/setMotionBlur/motionBlurOn). The UI owner persists the
//! Source `motionBlur` key; the post owner draws. Nothing here creates GPU
//! resources or changes render ownership.
//!
//! This branch has no native driving motion-blur owner, so the Settings row is an
//! explicit gate and the stored value is preserved unchanged. When the
//! postprocessing branch (`native_post_main::PostState`) is integrated, replace
//! this body with `.codex-attachments/integration/native_settings_post.merged.rs`.
use crate::App;

impl App {
    /// Hands the stored Source choice to the driving motion-blur owner and records
    /// the Source motionBlurOn() value the Settings row shows; None = gate.
    pub(super) fn apply_motion_blur(&mut self) {
        self.settings_motion_blur = None;
    }
}
