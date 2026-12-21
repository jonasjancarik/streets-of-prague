//! On DX12, wgpu replays the pass commands at finish(). Let one worker
//! finish the opaque city while the render thread records the rest. The
//! queue stays on the render thread and receives both lists in frame order.
use anyhow::{Context, Result};
use std::sync::{
    Mutex, MutexGuard, OnceLock,
    mpsc::{Receiver, SyncSender, sync_channel},
};
use std::thread::{self, JoinHandle};
use web_time::Instant;
use wgpu::{CommandBuffer, CommandEncoder};

type Job = (CommandEncoder, bool);
type Done = (CommandBuffer, f64);

struct Worker {
    jobs: Option<SyncSender<Job>>,
    results: Receiver<Done>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    fn new() -> Option<Mutex<Self>> {
        // Leave capacity for simulation, the driver and city streaming.
        if thread::available_parallelism().ok()?.get() < 6 {
            return None;
        }
        let (jobs, input) = sync_channel::<Job>(1);
        let (output, results) = sync_channel(1);
        let thread = thread::Builder::new()
            .name("sop-dx12-city".into())
            .spawn(move || {
                while let Ok((encoder, profile)) = input.recv() {
                    let start = profile.then(Instant::now);
                    let command = encoder.finish();
                    let ms = start.map_or(0., |s| s.elapsed().as_secs_f64() * 1000.);
                    if output.send((command, ms)).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Mutex::new(Self {
            jobs: Some(jobs),
            results,
            thread: Some(thread),
        }))
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        drop(self.jobs.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[derive(Default)]
pub(super) struct Lane(OnceLock<Option<Mutex<Worker>>>);

pub(super) struct Frame<'a> {
    worker: MutexGuard<'a, Worker>,
    pending: bool,
}

impl Lane {
    pub fn checkout(&self) -> Option<Frame<'_>> {
        // A concurrent capture may always use its own single encoder.
        Some(Frame {
            worker: self.0.get_or_init(Worker::new).as_ref()?.try_lock().ok()?,
            pending: false,
        })
    }
}

impl Frame<'_> {
    pub fn start(&mut self, encoder: CommandEncoder, profile: bool) -> Result<()> {
        self.worker
            .jobs
            .as_ref()
            .unwrap()
            .send((encoder, profile))
            .map_err(|_| anyhow::anyhow!("DX12 city encoder stopped"))?;
        self.pending = true;
        Ok(())
    }

    pub fn receive(mut self, stats: &mut crate::diagnostics::DrawStats, profile: bool) -> Result<CommandBuffer> {
        let start = profile.then(Instant::now);
        let (commands, ms) = self.worker.results.recv().context("DX12 city encoder failed")?;
        self.pending = false;
        stats.city_finish_ms = ms;
        stats.city_wait_ms = start.map_or(0., |s| s.elapsed().as_secs_f64() * 1000.);
        Ok(commands)
    }
}

impl Drop for Frame<'_> {
    fn drop(&mut self) {
        // A later pass may have failed validation. Never submit that work
        // or let the next frame consume its result.
        if self.pending {
            drop(self.worker.results.recv());
        }
    }
}
