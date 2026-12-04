//! Settings "Motion blur when driving" seam with the postprocessing owner
//! (Source post.ts blurOn/setMotionBlur/motionBlurOn). The UI owner persists the
//! Source `motionBlur` key; the post owner draws. Nothing here creates GPU
//! resources or changes render ownership: pipelines are prepared at startup
//! whenever `--post` is not off (native_post_main / renderer). Only
//! `motion_blur_preference` is written; the other PostState fields stay the
//! post owner's.
//!
//! Integrated native adapter: shared Source preference -> existing PostState.
use crate::App;

impl App {
    /// Hands the stored Source choice to the driving motion-blur owner and records
    /// the Source motionBlurOn() value the Settings row shows; None = gate.
    pub(super) fn apply_motion_blur(&mut self) {
        // Source blurOn: the stored choice (default on).
        self.post.motion_blur_preference = self.audio_preferences.motion_blur();
        // Source motionBlurOn() = blurOn && ?motionblur != off. The row is live
        // whenever this run draws the post chain that carries the blur (Source
        // POST.on; native_post_main::post_packet_for uses the same gate).
        let settings = self.post.settings();
        let drawn = self.options.source_atmosphere && settings.on();
        self.settings_motion_blur = drawn.then_some(settings.motion_blur);
    }
}
