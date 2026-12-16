//! Source loading illustration for the paused launch menu. No simulated
//! actors or game random draws. Keep one selection through device changes.
use crate::{App, assets::Assets, native_start_place, streaming::ActorGpuRequest};
use anyhow::{Context, Result, ensure};
use sop_app::start::{Phase, Time};
use sop_render::start_poster::{self as poster, Light, Pick, Picture, Sheet};
use sop_world::streaming::TemporaryCpu;
use tokio::sync::oneshot;

type PaidSheet = (Sheet, TemporaryCpu);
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
    pub(super) fn release_start_poster(&mut self) {
        let state = &mut self.start.poster;
        if let Some(stream) = &mut self.streaming {
            stream.actor_funding().cancel_scoped(&mut state.request);
        }
        // A cancelled receiver never takes the worker's memory permit.
        state.worker = None;
        state.decoded = None;
        if let Some(gpu) = &mut self.gpu {
            gpu.renderer.release_start_poster();
        }
    }

    pub(super) fn start_poster_frame(&mut self) {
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
        let (time, weather, season) = self.start.screen.poster_look();
        let light = match time {
            Time::Morning => Light::Morning,
            Time::Midday => Light::Midday,
            Time::Evening => Light::Evening,
            Time::Night => Light::Night,
            Time::Now => anyhow::bail!("unresolved Prague poster hour"),
        };
        let seconds = if self.reduced_motion.value == Some(true) {
            0.
        } else {
            self.launched.elapsed().as_secs_f32()
        };
        let show = !self.start.place.map_up() && !self.start.screen.picker_open();
        gpu.renderer.update_start_poster(show.then_some(Picture {
            extent: [gpu.config.width, gpu.config.height],
            light,
            weather,
            season,
            seconds,
        }));
        Ok(())
    }
}
