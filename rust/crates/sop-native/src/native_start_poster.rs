//! Source loading illustration for the paused launch menu. No simulated
//! actors or game random draws. Keep one selection through device changes.
use crate::{App, assets::Assets, native_start_place, streaming::ActorGpuRequest};
use anyhow::{Context, Result, ensure};
use sop_app::start::{Phase, Time};
use sop_render::start_poster::{self as poster, Light, Pick, Picture, Sheet};
use sop_world::streaming::{TemporaryCpu, TemporaryGpu};
use tokio::sync::oneshot;

type PaidSheet = (Sheet, TemporaryCpu);
pub(super) struct Cold {
    worker: tokio::task::JoinHandle<Result<PaidSheet>>,
    cpu: TemporaryCpu,
    gpu: TemporaryGpu,
}

pub(super) async fn install_if_ready(
    task: &mut Option<Cold>,
    renderer: &mut sop_render::Renderer,
) -> Result<()> {
    if task.as_ref().is_none_or(|p| !p.worker.is_finished()) {
        return Ok(());
    }
    let Cold { worker, cpu, gpu } = task.take().unwrap();
    let (sheet, credit) = worker.await.context("cold poster decoder")??;
    renderer.install_start_poster(sheet, credit, cpu, gpu)?;
    Ok(())
}
#[derive(Default)]
pub struct State {
    pick: Option<Pick>,
    worker: Option<oneshot::Receiver<Result<PaidSheet>>>,
    decoded: Option<PaidSheet>,
    request: Option<ActorGpuRequest>,
    failed: bool,
}

fn select() -> Pick {
    // Same splice order as portraits.ts. Independent launch entropy, like
    // randomStart. The upper half of the product is floor(random * count).
    Pick::draw(|n| ((u128::from(native_start_place::draw_entropy()) * n as u128) >> 64) as usize)
}

async fn read(assets: Assets, pick: Pick, credit: TemporaryCpu) -> Result<PaidSheet> {
    let mut files = std::array::from_fn(|_| Vec::new());
    for (out, (path, limit)) in files.iter_mut().zip(pick.files()) {
        *out = assets.read_bounded(path, limit).await?;
        ensure!(out.capacity() <= 2 * limit + 1024, "poster file allocation");
    }
    tokio::task::spawn_blocking(move || Ok((pick.decode(&files)?, credit))).await?
}

impl App {
    // Optional cold overlap uses only spare capacity after mandatory kits.
    // A denial leaves no waiter. The normal live owner retries after adoption.
    pub(super) fn cold_start_poster(&mut self) -> Option<Cold> {
        if !self.start.holds()
            || self.start.screen.phase() != Phase::Choosing
            || self.start.poster.failed
            || self.start.poster.worker.is_some()
            || self.start.poster.decoded.is_some()
        {
            return None;
        }
        let assets @ Assets::Local(_) = Assets::new(&self.options.assets).ok()? else {
            return None;
        };
        let stream = self.streaming.as_mut()?;
        let cpu = stream.cache.reserve_temporary_cpu(poster::CPU_BYTES)?;
        let credit = stream.cache.reserve_temporary_cpu(poster::WORKER_BYTES)?;
        let mut funding = stream.actor_funding();
        let mut pending = None;
        let Ok(Some(gpu)) = funding.reserve_scoped(poster::GPU_BYTES, &mut pending) else {
            funding.cancel_scoped(&mut pending);
            return None;
        };
        let pick = *self.start.poster.pick.get_or_insert_with(select);
        Some(Cold {
            worker: self.runtime.spawn(read(assets, pick, credit)),
            cpu,
            gpu,
        })
    }

    pub(super) fn adopt_start_poster(&self, renderer: &mut sop_render::Renderer) {
        if !self.start.holds()
            || self.start.screen.phase() != Phase::Choosing
            || !self
                .streaming
                .as_ref()
                .is_some_and(|s| renderer.start_poster_funded(&s.cache))
        {
            renderer.release_start_poster();
        }
    }

    pub(super) fn stop_poster_preparation(&mut self) {
        let state = &mut self.start.poster;
        if let Some(stream) = &mut self.streaming {
            stream.actor_funding().cancel_scoped(&mut state.request);
        }
        // A cancelled receiver never takes the worker's memory permit.
        state.worker = None;
        state.decoded = None;
    }

    pub(super) fn release_start_poster(&mut self) {
        self.stop_poster_preparation();
        if let Some(gpu) = &mut self.gpu {
            gpu.renderer.release_start_poster();
        }
    }

    /// Keep a completed, paid illustration over the unpublished scene after
    /// the press. Never queue work or retain a claim needed by the new game.
    pub(super) fn starting_poster_frame(&mut self) {
        let Some(gpu)=&self.gpu else{return};
        let Some(status)=gpu.renderer.start_poster_status() else{return};
        if status.quads==0 || !self.streaming.as_ref().is_some_and(|s|
            gpu.renderer.start_poster_funded(&s.cache) && s.start_poster_spare())
        {
            self.release_start_poster();
            return;
        }
        let size=[gpu.config.width,gpu.config.height];
        if let Ok(Some(picture))=self.poster_picture(size) && let Some(gpu)=&mut self.gpu {
            gpu.renderer.update_start_poster_with_timetable(Some(picture), self.start.screen.departure().is_some());
        }
    }

    pub(super) fn start_poster_frame(&mut self) {
        // LoadedMvp also pumps the menu *before* initialize sets its flag.
        // Leave the worker loan to cold_start_poster through that entire
        // interval or every borrowed stage HUD gets the plain fallback.
        if cold_owns_decode(self.loading_page.is_some(), self.generation, self.gpu.is_some()) {
            return;
        }
        if self.start.screen.phase() != Phase::Choosing || self.start.poster.failed {
            return;
        }
        if let Err(e) = self.update_start_poster() {
            tracing::warn!(error=%e,"Source illustrated menu unavailable");
            self.release_start_poster();
            self.start.poster.failed = true;
        }
    }

    fn update_start_poster(&mut self) -> Result<()> {
        let Some(stream) = &mut self.streaming else {
            return Ok(());
        };
        let state = &mut self.start.poster;
        let pick = *state.pick.get_or_insert_with(select);
        if let Some(worker) = &mut state.worker {
            match worker.try_recv() {
                Ok(result) => {
                    state.worker = None;
                    let paid = result?;
                    if stream.cache.owns_temporary_cpu(&paid.1) {
                        state.decoded = Some(paid);
                    }
                }
                Err(oneshot::error::TryRecvError::Empty) => return Ok(()),
                Err(oneshot::error::TryRecvError::Closed) => {
                    anyhow::bail!("poster worker did not join")
                }
            }
        }
        let installed = self
            .gpu
            .as_ref()
            .is_some_and(|g| g.renderer.start_poster_status().is_some());
        if !installed && state.decoded.is_none() {
            let Some(credit) = stream.cache.reserve_temporary_cpu(poster::WORKER_BYTES) else {
                return Ok(());
            };
            let assets = Assets::new(&self.options.assets)?;
            let (send, recv) = oneshot::channel();
            state.worker = Some(recv);
            self.runtime.spawn(async move {
                let _ = send.send(read(assets, pick, credit).await);
            });
            return Ok(());
        }
        let Some(gpu) = &mut self.gpu else {
            return Ok(());
        };
        if !installed {
            let Some(cpu) = stream.cache.reserve_temporary_cpu(poster::CPU_BYTES) else {
                return Ok(());
            };
            let Some(loan) = stream
                .actor_funding()
                .reserve_scoped(poster::GPU_BYTES, &mut state.request)?
            else {
                return Ok(());
            };
            let (sheet, credit) = state
                .decoded
                .take()
                .context("missing launch illustration")?;
            gpu.renderer
                .install_start_poster(sheet, credit, cpu, loan)?;
        }
        let extent = [gpu.config.width, gpu.config.height];
        let picture = self.poster_picture(extent)?;
        if let Some(gpu) = &mut self.gpu {
            gpu.renderer.update_start_poster_with_timetable(picture, self.start.screen.departure().is_some());
        }
        Ok(())
    }
    pub(super) fn poster_picture(&self, extent: [u32; 2]) -> Result<Option<Picture>> {
        if !self.start.screen.is_open()
            || self.start.place.map_up()
            || self.start.screen.picker_open()
        {
            return Ok(None);
        }
        let (time, weather, season) = self.start.screen.poster_look();
        let light = match time {
            Time::Morning => Light::Morning,
            Time::Midday => Light::Midday,
            Time::Evening => Light::Evening,
            Time::Night => Light::Night,
            Time::Now => anyhow::bail!("unresolved Prague poster hour"),
        };
        Ok(Some(Picture {
            extent,
            light,
            weather,
            season,
            seconds: self.launched.elapsed().as_secs_f32(),
            reduced_motion: self.reduced_motion.value == Some(true),
        }))
    }
}

fn cold_owns_decode(loading: bool, generation: u64, device_ready: bool) -> bool {
    loading && generation == 0 && !device_ready
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loaded_mvp_defers_live_decode_until_the_cold_hud_returns() {
        assert!(cold_owns_decode(true, 0, false));
        // Late loading-page retirement cannot strand the live fallback.
        assert!(!cold_owns_decode(true, 0, true));
        assert!(!cold_owns_decode(false, 0, false));
        assert!(!cold_owns_decode(true, 1, false));
    }
}
