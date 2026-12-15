//! Source main.ts visibilitychange and pagehide. A focus change alone isn't
//! a visibility transition. The existing writer still owns every save.
use super::App;

#[derive(Default)]
pub(super) struct Visibility {
    hidden: bool,
    pending: Option<u32>,
}

impl Visibility {
    pub(super) fn hidden(&self) -> bool { self.hidden }
    fn observe(&mut self, hidden: bool, playable: Option<u32>) -> bool {
        let entering = hidden && !self.hidden;
        if entering {
            self.pending = playable;
        }
        self.hidden = hidden;
        entering
    }
    fn take(&mut self, playable: Option<u32>, busy: bool) -> bool {
        if self.pending != playable {
            self.pending = None;
        }
        !busy && self.pending.take().is_some()
    }
}

impl App {
    fn playable_save_epoch(&self) -> Option<u32> {
        (self.saves.enabled()
            && self.started.is_some()
            && self.mvp.is_some()
            && !self.start.holds()
            && !self.startup_pending()
            && !self.menu_loading
            && !self.exit_requested
            && self.exit_after_source.is_none()
            && !self.transfer.is_open()
            && !self.transfer.busy()
            && self.saved_io.is_none()
            && !self.player_air.active()
            && self.player_settled())
        .then_some(self.scene_epoch)
    }
    pub(super) fn observe_visibility(&mut self) {
        let hidden = self.suspended
            || self.occluded
            || self.window.as_ref().is_some_and(|w| {
                let size = w.inner_size();
                size.width == 0 || size.height == 0 || w.is_minimized() == Some(true)
            });
        if hidden == self.visibility.hidden() {
            return;
        }
        if self.visibility.observe(hidden, self.playable_save_epoch()) {
            // A minimized/zero-size window need not emit Occluded or
            // Focused(false). Release all real holds on the first edge
            // even if the autosave is busy or this profile has no saves.
            self.cancel_desktop_input();
            self.pad.focus_lost();
            self.clear_play_input();
            self.sync_haptics();
        } else {
            self.live_weather.resume_visible(std::time::Instant::now());
        }
        self.sync_audio_state();
        self.flush_hidden_save();
    }
    pub(super) fn flush_hidden_save(&mut self) {
        if self.visibility.pending.is_none() {
            return;
        }
        let busy = self.saves.busy()
            || self.manual_after_source.is_some()
            || self.retained_r2_frame()
            || self.player_air.pending()
            || self.medical.pending()
            || self.fire.pending()
            || self.refuse.pending();
        if self.visibility.take(self.playable_save_epoch(), busy) {
            if let Err(error) = self.request_save(Some("auto".into())) {
                tracing::warn!(%error, "hidden autosave unavailable");
            } else {
                tracing::info!(epoch = self.scene_epoch, "hidden autosave started");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hide_minimize_suspend_share_one_write_and_restore_rearms() {
        let mut v = Visibility::default();
        for (hidden, save) in [
            (false, false),
            (true, true),
            (true, false),
            (true, false),
            (false, false),
            (true, true),
        ] {
            v.observe(hidden, Some(7));
            assert_eq!(v.take(Some(7), false), save);
        }
    }
    #[test]
    fn minimized_without_focus_loss_cancels_input_even_without_a_save() {
        let mut v = Visibility::default();
        for epoch in [None, Some(4)] {
            assert!(v.observe(true, epoch));
            assert!(v.hidden());
            assert!(!v.take(epoch, true));
            assert!(!v.observe(true, epoch));
            assert!(!v.observe(false, epoch));
            assert!(!v.hidden());
            assert_eq!(v.take(epoch, false), epoch.is_some());
            assert!(!v.take(epoch, false));
        }
    }
    #[test]
    fn real_frame_or_manual_write_can_outlast_the_hidden_period() {
        let mut v = Visibility::default();
        v.observe(true, Some(2));
        assert!(!v.take(Some(2), true));
        v.observe(false, Some(2));
        assert!(v.take(Some(2), false));
        assert!(!v.take(Some(2), false));
    }
    #[test]
    fn never_save_a_preview_replacement_scene_or_ineligible_player() {
        for (before, after) in [(None, Some(1)), (Some(1), None), (Some(1), Some(2))] {
            let mut v = Visibility::default();
            v.observe(true, before);
            assert!(!v.take(after, false));
            assert!(!v.take(before, false));
        }
    }
}
