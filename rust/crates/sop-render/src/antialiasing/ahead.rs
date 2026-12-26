//! Pipelines of a chosen level, built while its streets are prepared. One
//! after another on the event thread they stopped the game for many seconds.
//! Nothing here is installed: the transaction takes each finished handle and
//! builds whatever is missing itself.
use super::{Pipeline, street_variants, visit::Visit};
use crate::{Renderer, manual_quality};
use anyhow::Result;
use std::mem::size_of;
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

struct Job {
    from: Pipeline,
    new: OnceLock<wgpu::RenderPipeline>,
}
struct Work {
    device: wgpu::Device,
    jobs: Vec<Job>,
    samples: u32,
    /// The filter to build in, when it changes with the level.
    soft: Option<bool>,
    next: AtomicUsize,
    running: AtomicUsize,
    stop: AtomicBool,
    failed: AtomicBool,
}
/// Dropping it stops the workers after the pipeline each has in hand.
pub struct Ahead(Arc<Work>);

impl Renderer {
    fn ahead_jobs(&self, samples: u32) -> Vec<Pipeline> {
        let mut jobs: Vec<Pipeline> = Vec::new();
        self.visit(&mut |p| {
            if p.is_world() && !p.is_depth_reader() && p.samples() != samples
                && !jobs.iter().any(|q| q.same_raw(p))
            {
                jobs.push(p.clone());
            }
        });
        jobs
    }
    /// What `prepare_ahead` holds until it is dropped.
    pub fn ahead_cpu_bytes(&self) -> usize {
        let mut slots = 0;
        self.visit(&mut |p| slots += usize::from(p.is_world()));
        // The list of handles is grown before the jobs are made from it.
        size_of::<Work>() + 2 * slots * (size_of::<Job>() + size_of::<Pipeline>())
            + street_variants::LANES * (super::pipeline::SCRATCH_BYTES + 1024)
    }
    pub fn prepare_ahead(&self, q: manual_quality::Request) -> Ahead {
        let samples = q.samples.physical_samples();
        let jobs: Vec<Job> = self.ahead_jobs(samples).into_iter()
            .map(|from| Job { from, new: OnceLock::new() }).collect();
        let lanes = street_variants::lanes(&self.adapter).min(jobs.len());
        let work = Arc::new(Work {
            device: self.device.clone(),
            jobs,
            samples,
            soft: (q.shadows.soft != self.shadow_quality().soft).then_some(q.shadows.soft),
            next: AtomicUsize::new(0),
            running: AtomicUsize::new(lanes),
            stop: AtomicBool::new(false),
            failed: AtomicBool::new(false),
        });
        for _ in 0..lanes {
            let lane = Lane(work.clone());
            // A lane that can't start is dropped here, which counts it out.
            let _ = std::thread::Builder::new().name("sop-pipelines".into()).spawn(move || lane.run());
        }
        Ahead(work)
    }
}

struct Lane(Arc<Work>);
impl Lane {
    fn run(self) {
        let work = &*self.0;
        let oom = work.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = work.device.push_error_scope(wgpu::ErrorFilter::Validation);
        while !work.stop.load(Ordering::Acquire) {
            let Some(job) = work.jobs.get(work.next.fetch_add(1, Ordering::Relaxed)) else { break };
            match build(&job.from, &work.device, work.samples, work.soft) {
                Ok(new) => { let _ = job.new.set(new); }
                Err(_) => work.failed.store(true, Ordering::Release),
            }
        }
        // Popped in reverse. Any error leaves the whole level to the
        // transaction, which reports it under its own scopes.
        let clean = none(validation.pop()) & none(oom.pop());
        if !clean { work.failed.store(true, Ordering::Release); }
    }
}
impl Drop for Lane {
    fn drop(&mut self) {
        if std::thread::panicking() { self.0.failed.store(true, Ordering::Release); }
        self.0.running.fetch_sub(1, Ordering::AcqRel);
    }
}
fn build(p: &Pipeline, device: &wgpu::Device, samples: u32, soft: Option<bool>) -> Result<wgpu::RenderPipeline> {
    use anyhow::Context;
    match soft {
        Some(soft) => p.prepare_filter(device, samples, soft),
        None => p.prepare_samples(device, samples)?.context("Source colour recipe absent"),
    }
}
/// Native error scopes answer at once. One that doesn't counts as an error.
fn none(scope: impl Future<Output = Option<wgpu::Error>>) -> bool {
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    matches!(std::pin::pin!(scope).poll(&mut context), std::task::Poll::Ready(None))
}

impl Ahead {
    pub fn ready(&self) -> bool {
        self.0.running.load(Ordering::Acquire) == 0
    }
    /// Pipelines built so far, and all of them.
    pub fn progress(&self) -> [usize; 2] {
        [self.0.jobs.iter().filter(|j| j.new.get().is_some()).count(), self.0.jobs.len()]
    }
    pub(super) fn take(&self, old: &Pipeline, samples: u32, soft: Option<bool>) -> Option<wgpu::RenderPipeline> {
        if !self.ready() || self.0.failed.load(Ordering::Acquire)
            || self.0.samples != samples || self.0.soft != soft { return None; }
        self.0.jobs.iter().find(|j| j.from.same_raw(old))?.new.get().cloned()
    }
}
impl Drop for Ahead {
    fn drop(&mut self) {
        self.0.stop.store(true, Ordering::Release);
    }
}
