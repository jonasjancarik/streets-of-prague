//! Native application wiring for the bounded save-transfer owner.
use crate::{App, Event, native_save_dialog, native_save_transfer, native_save_transfer_host};
use anyhow::{Context, Result, ensure};
use std::path::PathBuf;
use winit::{
    event_loop::ActiveEventLoop,
};

impl App {
    fn transfer_profile(&self) -> Result<PathBuf> {
        ensure!(
            self.saved_games.is_open() && self.game.paused,
            "open Saved Games first"
        );
        ensure!(
            !self.audio_settings.is_open()
                && !self.transfer.is_open()
                && !self.transfer.busy()
                && self.saved_io.is_none()
                && !self.menu_loading
                && self.pending_restore.is_none()
                && !self.saves.busy()
                && !self.exit_requested,
            "profile operation is busy"
        );
        ensure!(
            self.saves.enabled() && self.started.is_some(),
            "native profile is unavailable"
        );
        self.options
            .save_dir
            .clone()
            .context("native profile is off")
    }
    pub(super) fn transfer_import(&mut self, path: PathBuf) -> Result<()> {
        ensure!(path.is_absolute(), "select an absolute save path");
        // Its preview/confirm keys would sit unreachable behind the start screen.
        ensure!(!self.start.screen.is_open(), "the start screen is open");
        let profile = self.transfer_profile()?;
        let mvp = self.mvp.as_ref().context("game is preparing")?;
        let proxy = self.proxy.clone();
        self.transfer
            .begin_import(
                path,
                mvp.world.index.clone(),
                mvp.car_paint.clone(),
                self.pause_menu.status().language,
                self.options.police,
                self.options.rapier_r2,
                self.scene_epoch,
                profile,
                self.runtime.handle(),
                move |completion| {
                    let _ = proxy.send_event(Event::SaveTransfer(completion));
                },
            )
            .map_err(|error| anyhow::anyhow!("save import: {error:?}"))?;
        self.clear_play_input();
        Ok(())
    }
    pub(super) fn transfer_export(&mut self, explicit: Option<PathBuf>) -> Result<()> {
        ensure!(
            explicit.as_ref().is_none_or(|path| path.is_absolute()),
            "select an absolute export path"
        );
        let profile = self.transfer_profile()?;
        let snapshot = self.saved_snapshot();
        let slot = self
            .saved_games
            .export_selected(snapshot)
            .context("select a readable manual save")?;
        let proxy = self.proxy.clone();
        self.transfer
            .begin_export(
                slot,
                explicit,
                self.scene_epoch,
                profile,
                self.runtime.handle(),
                move |completion| {
                    let _ = proxy.send_event(Event::SaveTransfer(completion));
                },
            )
            .map_err(|error| anyhow::anyhow!("save export: {error:?}"))?;
        self.clear_play_input();
        Ok(())
    }
    pub(super) fn transfer_key(&mut self, key: native_save_transfer::Key) -> Result<()> {
        self.pointer.invalidate();
        let profile = self
            .options
            .save_dir
            .clone()
            .context("native profile is off")?;
        let now = u64::try_from(self.civil_clock.now()?.at_millis)
            .context("import timestamp precedes the source epoch")?;
        let proxy = self.proxy.clone();
        let effect = self
            .transfer
            .input(
                key,
                now,
                self.scene_epoch,
                &profile,
                self.runtime.handle(),
                move |completion| {
                    let _ = proxy.send_event(Event::SaveTransfer(completion));
                },
            )
            .map_err(|error| anyhow::anyhow!("save transfer: {error:?}"))?;
        ensure!(
            matches!(effect, native_save_transfer_host::Effect::None),
            "unexpected synchronous transfer effect"
        );
        self.clear_play_input();
        Ok(())
    }
    fn choose_export_path(&self) -> Result<Option<PathBuf>> {
        native_save_dialog::select(
            self.window.as_ref().and_then(|v| v.window()).context("native window is unavailable")?,
            self.pause_menu.status().language,
            native_save_dialog::Purpose::Export,
        ).map_err(|error| anyhow::anyhow!("native Save As: {error:?}"))
    }
    pub(super) fn choose_import_path(&mut self) -> Result<()> {
        // Scripted transfers have an explicit path. A synthetic key must
        // never block the runner behind a modal system dialog.
        ensure!(!self.options.scripted && !self.start.screen.is_open(), "interactive Saved Games only");
        self.transfer_profile()?;
        self.saved_games.report(crate::native_saved_games::Notice::None);
        self.clear_play_input();
        let selection = native_save_dialog::select(
            self.window.as_ref().and_then(|v| v.window()).context("native window is unavailable")?,
            self.pause_menu.status().language,
            native_save_dialog::Purpose::Import,
        );
        self.last_frame = std::time::Instant::now();
        match selection {
            Ok(Some(path)) => self.transfer_import(path),
            Ok(None) => Ok(()),
            Err(error) => {
                self.saved_games.report(crate::native_saved_games::Notice::PickerFailed);
                anyhow::bail!("native import selection: {error:?}")
            }
        }
    }
    pub(super) fn transfer_completed(
        &mut self,
        completion: native_save_transfer_host::Completion,
        event_loop: &ActiveEventLoop,
    ) -> Result<()> {
        let profile = self
            .options
            .save_dir
            .clone()
            .context("native profile is off")?;
        let effect = self.transfer.ack(completion, self.scene_epoch, &profile);
        if self.exit_requested {
            if matches!(effect, native_save_transfer_host::Effect::WriteFailed) {
                // Leave the actual write result on screen for acknowledgement.
                self.cancel_exit();
            } else {
                self.transfer.cancel_read();
                self.resume_profile_exit(event_loop);
            }
            return Ok(());
        }
        match effect {
            native_save_transfer_host::Effect::None | native_save_transfer_host::Effect::WriteFailed => {}
            native_save_transfer_host::Effect::Imported(slot) => {
                tracing::debug!(%slot,"imported new manual save");
                self.refresh_saved_catalog()?;
            }
            native_save_transfer_host::Effect::ChooseDestination(destination) => {
                let selected = match destination.explicit_destination() {
                    Some(path) => Some(path.to_path_buf()),
                    None => match self.choose_export_path() {
                        Ok(selected) => selected,
                        Err(error) => {
                            self.transfer
                                .fail_destination(
                                    destination,
                                    self.scene_epoch,
                                    &profile,
                                    if cfg!(windows) {
                                        crate::saves::transfer::Error::Write
                                    } else {
                                        crate::saves::transfer::Error::Unsupported
                                    },
                                )
                                .map_err(|failure| {
                                    anyhow::anyhow!("export failure receipt: {failure:?}")
                                })?;
                            return Err(error);
                        }
                    },
                };
                let proxy = self.proxy.clone();
                self.transfer
                    .resolve_destination(
                        destination,
                        selected,
                        self.scene_epoch,
                        &profile,
                        self.runtime.handle(),
                        move |completion| {
                            let _ = proxy.send_event(Event::SaveTransfer(completion));
                        },
                    )
                    .map_err(|error| anyhow::anyhow!("save export selection: {error:?}"))?;
            }
        }
        Ok(())
    }
}
