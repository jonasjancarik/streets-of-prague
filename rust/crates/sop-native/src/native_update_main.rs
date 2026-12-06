//! Existing Help pause ownership and fixed-link launcher; no game/save changes.
use crate::{App, Event, native_update};
use anyhow::{Context, Result};
use sop_app::mvp::ControlsHelpAction;
impl App {
    pub(super) fn version_notice_action(&mut self, action: ControlsHelpAction) -> Result<()> {
        anyhow::ensure!(self.controls_help.is_open(), "open help first");
        if matches!(action, ControlsHelpAction::OpenPublishedGame) {
            anyhow::ensure!(
                self.controls_help.updates_open(),
                "open version panel first"
            );
            let result = self
                .source_links
                .open(sop_app::credits::Destination::PublishedGame);
            self.controls_help.report_link(result.is_ok());
            return result;
        }
        if matches!(action, ControlsHelpAction::Updates) {
            anyhow::ensure!(
                self.controls_help.services_open(),
                "open web services first"
            );
            self.controls_help.show_updates(&self.update_notice);
            self.clear_play_input();
            return Ok(());
        }
        anyhow::ensure!(
            self.controls_help.updates_open(),
            "open version panel first"
        );
        let work = (|| {
            let budget = self
                .streaming
                .as_ref()
                .context("Start a streamed city before checking published versions")?
                .navigation
                .drive
                .budget()
                .clone();
            self.update_notice
                .request(&budget, self.scene_epoch, std::time::Instant::now())
        })();
        let work = match work {
            Ok(work) => work,
            Err(e) => {
                self.update_notice.refused();
                self.controls_help.show_updates(&self.update_notice);
                return Err(e);
            }
        };
        if let Some(work) = work {
            let proxy = self.proxy.clone();
            let task = self.runtime.spawn(async move {
                let done = work.fetch().await;
                let _ = proxy.send_event(Event::PublishedVersion(Box::new(done)));
            });
            self.update_notice.attach(task);
        }
        self.controls_help.show_updates(&self.update_notice);
        self.clear_play_input();
        if let Some(window) = &self.window {
            window.request_redraw();
        }
        Ok(())
    }
    pub(super) fn published_version_finished(&mut self, done: native_update::Finished) {
        self.update_notice
            .finish(done, self.scene_epoch, self.controls_help.updates_open());
        if self.controls_help.updates_open() {
            self.controls_help.show_updates(&self.update_notice);
        }
        self.refresh(0.);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
