//! Application/worker seam for the actual Source mission illustrations.
use crate::*;
use native_mission_portraits::{Decoded, State};
use sop_render::mission_portraits::{self as pictures, Image, Speaker};
impl App {
    pub(super) fn mission_portraits_frame(&mut self) {
        let Some(gpu) = &mut self.gpu else {
            return;
        };
        gpu.renderer.poll_mission_portraits();

        let active = self.missions.as_ref().is_some_and(|m| m.dialog_active());
        if !active {
            if let Some(stream) = &mut self.streaming {
                stream
                    .actor_funding()
                    .cancel_scoped(&mut self.mission_portraits.gpu_request);
            }
            gpu.renderer.hide_mission_portraits();
            self.mission_portraits.published = false;
            if !gpu.renderer.mission_portraits_pending() {
                gpu.renderer.release_mission_portraits();
                if self.mission_portraits.workers == 0 {
                    self.mission_portraits = State::default();
                }
            }
            return;
        }
        let Some(stream) = &mut self.streaming else {
            self.mission_portraits.wait = Some("mission Source Cache");
            return;
        };
        let runtime = self.missions.as_ref().expect("actual active dialog");
        if !self
            .mission_portraits
            .matches(runtime, self.scene_epoch, &gpu.renderer)
        {
            gpu.renderer.hide_mission_portraits();
            stream
                .actor_funding()
                .cancel_scoped(&mut self.mission_portraits.gpu_request);
            if self
                .mission_portraits
                .same_dialog(runtime, self.scene_epoch)
            {
                self.mission_portraits
                    .rebind_renderer(gpu.renderer.owner_stamp());
            } else {
                // Old image hidden immediately. A worker/queued copy keeps its own loan.
                self.mission_portraits.reset_line();
                let Some(credit) = stream
                    .cache
                    .reserve_temporary_cpu(native_mission_portraits::CPU_BYTES)
                else {
                    self.mission_portraits.wait = Some("mission dialog CPU rows");
                    return;
                };
                let Some(key) = runtime.picture_key() else {
                    return;
                };
                if let Err(e) = self.mission_portraits.begin(
                    key,
                    self.scene_epoch,
                    gpu.renderer.owner_stamp(),
                    credit,
                    gpu.renderer
                        .mission_portraits_status()
                        .map_or(0, |s| s.drawn_source.saturating_add(s.drawn_hud)),
                ) {
                    self.mission_portraits.note(&format!("{e:#}"));
                    return;
                }
            }
        }
        if self.mission_portraits.failed {
            return;
        }
        if gpu.renderer.mission_portraits_status().is_none() {
            let Some(cpu) = stream
                .cache
                .reserve_temporary_cpu(sop_render::MISSION_PORTRAITS_CPU_BYTES)
            else {
                self.mission_portraits.wait = Some("mission picture host credit");
                return;
            };
            let Some(gpu_credit) = (match stream.actor_funding().reserve_scoped(
                pictures::GPU_BYTES as usize,
                &mut self.mission_portraits.gpu_request,
            ) {
                Ok(c) => c,
                Err(e) => {
                    self.mission_portraits.note(&format!("{e:#}"));
                    return;
                }
            }) else {
                self.mission_portraits.wait = Some("mission picture GPU credit");
                return;
            };
            if let Err(e) = gpu.renderer.prepare_mission_portraits(cpu, gpu_credit) {
                self.mission_portraits.note(&format!("{e:#}"));
                return;
            }
        }
        if gpu.renderer.mission_portraits_pending() {
            return;
        }
        if let Some(decoded) = self.mission_portraits.pending.take() {
            let image = match decoded.result {
                Ok(image) => image,
                Err(e) => {
                    self.mission_portraits.note(&e);
                    return;
                }
            };
            let Some(queue) = (match stream.actor_funding().reserve_scoped(
                image.image.upload_bytes(),
                &mut self.mission_portraits.gpu_request,
            ) {
                Ok(c) => c,
                Err(e) => {
                    self.mission_portraits.note(&format!("{e:#}"));
                    return;
                }
            }) else {
                self.mission_portraits.pending = Some(Decoded {
                    request: decoded.request,
                    result: Ok(image),
                    credit: decoded.credit,
                });
                self.mission_portraits.wait = Some("mission image Queue credit");
                return;
            };
            if let Err(e) = gpu
                .renderer
                .upload_mission_portrait(image, decoded.credit, queue)
            {
                self.mission_portraits.note(&format!("{e:#}"));
            }
            return;
        }
        let Some(speaker) = runtime.current_line().and_then(|l| Speaker::from_id(l.who)) else {
            self.mission_portraits
                .note("unknown Source mission speaker");
            return;
        };
        let image = if !gpu.renderer.mission_skyline_ready() {
            Some(Image::Skyline)
        } else if gpu.renderer.mission_speaker_ready() != Some(speaker) {
            Some(Image::Portrait(speaker))
        } else {
            None
        };
        let Some(image) = image else {
            self.mission_portraits.wait = None;
            return;
        };
        if self.mission_portraits.loading.is_some() || self.mission_portraits.error.is_some() {
            return;
        }
        let Some(credit) = stream
            .cache
            .reserve_temporary_cpu(pictures::DECODE_PREPARATION_BYTES)
        else {
            self.mission_portraits.wait = Some("mission decode CPU credit");
            return;
        };
        let Some(request) = self.mission_portraits.request(image) else {
            return;
        };
        let source = assets::Assets::new(&self.options.assets);
        let proxy = self.proxy.clone();
        self.runtime.spawn(async move {
            let result: Result<pictures::Decoded> = async {
                let source = source?;
                let d = image.descriptor();
                let encoded = source.read_bounded(d.path, d.encoded).await?;
                tokio::task::spawn_blocking(move || pictures::decode(image, &encoded)).await?
            }
            .await;
            let result = result.map_err(|e| format!("{e:#}"));
            let _ = proxy.send_event(Event::MissionPortraitDecoded(Box::new(Decoded {
                request,
                result,
                credit,
            })));
        });
    }
    pub(super) fn mission_portrait_context_changed(&mut self) {
        if let Some(stream) = &mut self.streaming {
            stream
                .actor_funding()
                .cancel_scoped(&mut self.mission_portraits.gpu_request);
        }
        self.mission_portraits.invalidate_context();
        if let Some(gpu) = &mut self.gpu {
            gpu.renderer.hide_mission_portraits();
            gpu.renderer.release_mission_portraits();
        }
    }
    pub(super) fn mission_portrait_decoded(&mut self, result: Decoded) {
        self.mission_portraits.decoded(result);
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
/// A semantic Cache handoff cannot orphan a private worker or unacknowledged
/// upload. This handoff is called by the initial LoadedMvp Cache construction;
/// ordinary menu/arrival/recovery retains that same Cache. A foreign lifecycle
/// caller must join its work first rather than orphaning private payloads.
pub(super) struct CacheHandoff {
    bank: Option<sop_render::mission_portraits::CacheHandoff>,
    cpu: Option<sop_world::streaming::TemporaryCpu>,
}
impl CacheHandoff {
    pub(super) fn prepare<T>(cache: &sop_world::streaming::Cache<T>, app: &App) -> Result<Self> {
        anyhow::ensure!(
            app.mission_portraits.workers == 0 && app.mission_portraits.pending.is_none(),
            "mission picture worker/payload still owns old Cache"
        );
        let bank = app
            .gpu
            .as_ref()
            .map(|g| g.renderer.prepare_mission_portrait_cache_handoff(cache))
            .transpose()?
            .flatten();
        let cpu = app.mission_portraits.handoff_prepare(cache)?;
        Ok(Self { bank, cpu })
    }
    pub(super) fn publish(self, app: &mut App) {
        if let Some(bank) = self.bank {
            app.gpu
                .as_mut()
                .expect("same prepared renderer")
                .renderer
                .publish_mission_portrait_cache_handoff(bank);
        }
        app.mission_portraits.handoff_publish(self.cpu);
    }
}
