//! Installed Photo controls and owned export. Camera math stays in native_photo;
//! Game, Clock, Renderer and the live HWND retain their existing owners.
use crate::{App, Ground, GroundView, View, native_photo, native_save_dialog};
use anyhow::{Context, Result, ensure};
use sop_app::mvp::PhotoAction;
use sop_render::source_scene::SourceOverlays;
use std::path::{Path, PathBuf};
use winit::{
    keyboard::KeyCode,
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
};
impl App {
    pub(super) fn render_detail(&self) -> bool {
        self.photo
            .picture()
            .map_or(self.game.view != View::Overhead, |p| p.detail())
    }
    pub(super) fn render_life_size(&self) -> bool {
        !self.photo.active() && self.game.view != View::Overhead
    }
    pub(super) fn photo_overlays(&self) -> SourceOverlays {
        if self.metro_trip.active() || self.navigation_map.active() {
            SourceOverlays::PanelOnly
        } else if !self.photo.active() {
            SourceOverlays::Game
        } else if self.photo.hidden() {
            SourceOverlays::None
        } else {
            SourceOverlays::PanelOnly
        }
    }
    pub(super) fn photo_available(&self) -> bool {
        !self.police.active() && self.game.view == View::Overhead
            && !self.metro_trip.active() && !self.navigation_map.active()
            && self.overhead_input_available()
            && self
                .gpu
                .as_ref()
                .is_some_and(|g| g.renderer.source_scene().is_some())
            && !self.missions.as_ref().is_some_and(|m| m.dialog_active())
            && self.recovery.pending.is_none()
            && self.recovery.state.frozen <= 0.
    }
    pub(super) fn photo_action(&mut self, action: PhotoAction) -> Result<()> {
        match action {
            PhotoAction::Toggle if !self.photo.active() => {
                ensure!(
                    self.photo_available(),
                    "Photo requires actual ready overhead view without a modal/dialog"
                );
                let mvp = self.mvp.as_ref().context("Photo world unavailable")?;
                let world = GroundView::new(&mvp.world, self.streaming.as_ref());
                let c = self.camera.context("Photo camera unavailable")?;
                ensure!(
                    world.ready(c.target[0], -c.target[2])
                        && world.ground(c.target[0], -c.target[2]).is_finite(),
                    "Photo terrain is preparing"
                );
                self.photo
                    .enter(self.scene_epoch, c, self.progress.clock.t, self.game.paused)?;
                self.game.paused = true;
                self.keys.clear();
                self.keyboard_keys.clear();
                self.pad.suspend();
                self.input = Default::default();
                self.photo_drag = None;
            }
            PhotoAction::Toggle | PhotoAction::Back => {
                let restore = self.photo.close(self.scene_epoch)?;
                self.progress.clock.set_time(restore.seconds_of_day);
                self.game.paused = restore.paused;
                self.game.camera.fresh = true;
                self.photo_drag = None;
                self.keys.clear();
                self.keyboard_keys.clear();
                self.pad.suspend();
                self.input = Default::default();
            }
            PhotoAction::Hide => self.photo.hide(self.scene_epoch)?,
            PhotoAction::Drag { dx, dy, turn } => {
                let window = self.window.as_ref().context("Photo viewport unavailable")?;
                let height = f64::from(window.inner_size().height) / window.scale_factor();
                self.photo.drag(self.scene_epoch, dx, dy, turn, height)?;
            }
            PhotoAction::Time { minutes } => {
                let seconds = self.photo.time(self.scene_epoch, minutes)?;
                self.progress.clock.set_time(seconds);
            }
            PhotoAction::Tilt { degrees } => {
                let p = self.photo.wanted().context("Photo inactive")?;
                self.photo.orbit(self.scene_epoch, p.heading, degrees)?;
            }
            PhotoAction::Rotation { degrees } => {
                let p = self.photo.wanted().context("Photo inactive")?;
                self.photo.orbit(self.scene_epoch, degrees, p.tilt)?;
            }
            PhotoAction::Save { path } => {
                ensure!(
                    self.photo.active() && !self.photo.waiting(),
                    "Photo terrain is not ready"
                );
                let path = match path {
                    Some(path) => {
                        ensure!(
                            self.options.scripted,
                            "explicit Photo path requires scripted mode"
                        );
                        Some(scripted_path(&path)?)
                    }
                    None => self.photo_save_as()?,
                };
                if let Some(path) = path {
                    ensure!(
                        path.extension()
                            .is_some_and(|e| e.eq_ignore_ascii_case("png")),
                        "Photo export requires PNG"
                    );
                    self.refresh(0.);
                    self.capture_photo(&path)?;
                }
            }
        }
        self.sync_audio_state();
        self.refresh(0.);
        if let Some(w) = &self.window {
            w.request_redraw();
        }
        Ok(())
    }
    pub(super) fn photo_key(&mut self, key: KeyCode) -> Result<()> {
        let c = self.photo.wanted().context("Photo inactive")?;
        let selected = self.photo.selected();
        match key {
            KeyCode::KeyC | KeyCode::Escape => return self.photo_action(PhotoAction::Back),
            KeyCode::KeyH => return self.photo_action(PhotoAction::Hide),
            KeyCode::ArrowUp => self.photo.select(self.scene_epoch, -1)?,
            KeyCode::ArrowDown => self.photo.select(self.scene_epoch, 1)?,
            KeyCode::ArrowLeft | KeyCode::ArrowRight => {
                let d = if key == KeyCode::ArrowLeft { -1. } else { 1. };
                match selected {
                    0 => {
                        let m = (self.progress.clock.t % 86400. / 300.).floor() * 5.;
                        return self.photo_action(PhotoAction::Time {
                            minutes: (m + 5. * d).clamp(0., 1435.),
                        });
                    }
                    1 => {
                        return self.photo_action(PhotoAction::Tilt {
                            degrees: c.tilt + d,
                        });
                    }
                    2 => {
                        return self.photo_action(PhotoAction::Rotation {
                            degrees: c.heading + d,
                        });
                    }
                    _ => {}
                }
            }
            KeyCode::Enter => match selected {
                3 => return self.photo_action(PhotoAction::Save { path: None }),
                4 => return self.photo_action(PhotoAction::Back),
                _ => {}
            },
            _ => {}
        }
        self.refresh(0.);
        Ok(())
    }
    fn photo_save_as(&self) -> Result<Option<PathBuf>> {
        let handle = self
            .window
            .as_ref()
            .context("Photo window unavailable")?
            .window_handle()?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            anyhow::bail!("native Photo Save As unavailable");
        };
        // Synchronous call on the live window's owning event thread.
        match unsafe {
            native_save_dialog::save_picture_as(
                handle.hwnd.get() as *mut _,
                self.pause_menu.status().language,
            )
        }
        .map_err(|e| anyhow::anyhow!("Photo Save As: {e:?}"))?
        {
            native_save_dialog::Selection::Cancelled => Ok(None),
            native_save_dialog::Selection::File(path) => Ok(Some(path)),
        }
    }
    pub(super) fn photo_status(&self) -> serde_json::Value {
        let p = self.photo.wanted();
        let picture = self.photo.picture();
        let free = |p: native_photo::Free| serde_json::json!({"x":p.x,"y":p.y,"height":p.height,"tilt":p.tilt,"heading":p.heading});
        serde_json::json!({"profile":"native_source_photo","active":self.photo.active(),"available":self.photo_available(),
            "window_input":{"focused":self.input_focused,"occluded":self.occluded,"suspended":self.suspended,"exit_requested":self.exit_requested},
            "waiting":self.photo.waiting(),"hidden":self.photo.hidden(),"wanted":p.map(free),"picture":picture.map(free),
            "detail":self.render_detail(),"sky":picture.is_some_and(|p|p.sky()),"life_size":self.render_life_size(),
            "fov":native_photo::FOV,"near":1.,"last_export":self.photo_export,"error":self.photo_error,
            "coverage":"native_radius2","source_full_camera_coverage":false})
    }
}
/// Automated export is confined to the existing repository's owned evidence
/// directory. Canonicalizing the existing parent also rejects junction escapes.
fn scripted_path(path:&Path)->Result<PathBuf>{scripted_export_path(path,"png")}
pub(super) fn scripted_export_path(path: &Path,extension:&str) -> Result<PathBuf> {
    ensure!(
        path.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(extension)),
        "export requires its actual file extension"
    );
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .context("Photo repository unavailable")?;
    let root = repo.join("docs/evidence").canonicalize()?;
    let absolute = if path.is_absolute() {
        path.to_owned()
    } else {
        std::env::current_dir()?.join(path)
    };
    let parent = absolute
        .parent()
        .context("Photo parent unavailable")?
        .canonicalize()?;
    ensure!(
        parent.starts_with(&root),
        "scripted Photo export must stay in this repository docs/evidence"
    );
    ensure!(!absolute.exists(), "Photo destination already exists");
    Ok(parent.join(absolute.file_name().context("Photo filename unavailable")?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scripted_picture_path_is_owned_existing_parent_png_and_no_overwrite() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .unwrap();
        let dir = repo.join("docs/evidence").join(format!(
            "photo-path-cpu-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("actual picture.png");
        assert_eq!(
            scripted_path(&file).unwrap(),
            dir.canonicalize().unwrap().join("actual picture.png")
        );
        assert!(scripted_path(&dir.join("not-json.json")).is_err());
        assert!(scripted_path(&repo.join("outside-evidence.png")).is_err());
        assert!(scripted_path(&dir.join("absent/child.png")).is_err());
        std::fs::write(&file, b"retained owned picture").unwrap();
        assert!(scripted_path(&file).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"retained owned picture");
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
