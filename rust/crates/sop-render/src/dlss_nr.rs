//! Windows offscreen pass. Process lifetime and filesystem belong to sop-native.
use super::{Renderer, nr_share::Mailbox};
use anyhow::Result;
use sop_core::Camera;
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use wgpu::{Texture, TextureView};

mod capture;
#[cfg(feature = "nr-direct")]
mod direct;
mod motion;
mod skin;
pub use super::nr_share::Handles;
pub use capture::Capture;
pub(crate) use motion::{Actor, Group};
use motion::{Motion, Tracks};
pub(crate) use skin::Body as SkinBody;

pub trait Worker: Send {
    fn start(&mut self, size: [u32; 2], handles: Handles) -> Result<()>;
    fn ready(&mut self) -> Result<bool>;
    fn frame(&mut self, reset: bool) -> Result<()>;
    fn stop(&mut self);
}
struct Surface {
    size: [u32; 2],
    #[cfg(feature = "nr-direct")]
    direct: Option<direct::Direct>,
    shared: Mailbox,
    inputs: Motion,
}
#[derive(Clone, Copy, Default, serde::Serialize)]
pub struct Status {
    pub extent: Option<[u32; 2]>,
    pub active: bool,
    pub direct_preset: Option<u32>,
    pub strengths: [u8; 4],
    pub suspended: bool,
    pub pending_extent: Option<[u32; 2]>,
    pub unsupported_extent: Option<[u32; 2]>,
    pub failed: bool,
    pub frames: u64,
    pub resets: u64,
    pub sessions: u32,
    pub moving: usize,
    pub peak_moving: usize,
    pub skin_draws: usize,
    pub peak_skin_draws: usize,
    pub last_ack_us: u64,
}
pub(super) struct Session {
    worker: Box<dyn Worker>,
    surface: Option<Surface>,
    tracks: Tracks,
    previous: Option<Camera>,
    frames: u64,
    failed: bool,
    started: Instant,
    capture: std::sync::Weak<Capture>,
    status: Status,
    resize: Resize,
}
pub(super) fn gpu_bytes(width: u32, height: u32) -> u64 {
    motion::gpu_bytes(width, height)
}
pub(super) fn cpu_bytes() -> usize {
    motion::cpu_bytes() + std::mem::size_of::<Session>()
}
impl Renderer {
    /// Keep a single renderer construction future on the native startup stack.
    pub async fn new_with_nr_device(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
        mesh: &sop_world::Mesh,
        profile: super::Profile,
        requested: bool,
    ) -> Result<Self> {
        Self::new_configured(instance, surface, mesh, profile, None, requested).await
    }
    pub fn enable_dlss_nr(&mut self, worker: Box<dyn Worker>) {
        self.dlss_nr = Some(Box::new(Mutex::new(Session {
            worker,
            surface: None,
            tracks: Tracks::default(),
            previous: None,
            frames: 0,
            failed: false,
            started: Instant::now(),
            capture: std::sync::Weak::new(),
            status: Status::default(),
            resize: Resize::default(),
        })));
    }
    #[cfg(feature = "nr-direct")]
    pub fn use_direct_nr(&mut self, preset: u32) -> Result<()> {
        anyhow::ensure!((1..=2).contains(&preset));
        let s = self
            .dlss_nr
            .as_mut()
            .and_then(|s| s.get_mut().ok())
            .ok_or_else(|| anyhow::anyhow!("missing NR session"))?;
        anyhow::ensure!(s.surface.is_none() && !s.failed);
        s.status.direct_preset = Some(preset);
        s.status.strengths = [100; 4];
        Ok(())
    }
    #[cfg(feature = "nr-direct")]
    pub fn configure_direct_nr(&mut self, preset: Option<u32>, strengths: [u8; 4]) -> Result<()> {
        anyhow::ensure!(matches!(preset, None | Some(1 | 2)) && strengths.iter().all(|v| *v <= 100));
        let s = self.dlss_nr.as_mut().and_then(|s| s.get_mut().ok())
            .filter(|s| s.status.direct_preset.is_some())
            .ok_or_else(|| anyhow::anyhow!("no direct NR session"))?;
        if preset != s.status.direct_preset || s.failed {
            s.teardown();
            s.tracks = Tracks::default();
            s.resize = Resize::default();
            s.failed = false;
        }
        // Keep the direct backend selected even when suspended. Never start the worker.
        s.status.suspended = preset.is_none();
        if let Some(p) = preset { s.status.direct_preset = Some(p); }
        if s.status.strengths != strengths {
            s.previous = None;
            s.status.strengths = strengths;
        }
        Ok(())
    }
    pub fn dlss_nr_status(&self) -> Option<Status> {
        let session = self.dlss_nr.as_ref()?.lock().ok()?;
        Some(Status {
            extent: session.surface.as_ref().map(|s| s.size),
            active: session.frames > 0 && !session.failed,
            pending_extent: session.resize.0.map(|x| x.0),
            failed: session.failed,
            ..session.status
        })
    }
}
/// During window drags and successive settings clicks keep displaying the
/// original canvas. Never launch a new model for every intermediate extent.
#[derive(Default)]
struct Resize(Option<([u32; 2], Instant)>);
impl Resize {
    fn waiting(&mut self, size: [u32; 2], now: Instant) -> bool {
        const SETTLE: Duration = Duration::from_millis(450);
        let (candidate, start) = self.0.get_or_insert((size, now));
        if *candidate != size {
            *candidate = size;
            *start = now;
        }
        if now.duration_since(*start) < SETTLE {
            return true;
        }
        self.0 = None;
        false
    }
}
impl Session {
    pub(super) fn process(
        &mut self,
        r: &Renderer,
        canvas: &Texture,
        depth: &TextureView,
        camera: Camera,
        aspect: f32,
    ) {
        if self.failed || self.status.suspended {
            return;
        }
        if let Err(error) = self.exchange(r, canvas, depth, camera, aspect) {
            tracing::warn!(?error, "DLSS NR disabled, keeping original world canvas");
            self.failed = true;
            self.teardown();
            self.tracks = Tracks::default();
        }
    }
    fn teardown(&mut self) {
        // Drain the local queue (including any pending return semaphore) before
        // terminating the worker. Imported memory remains valid in the worker.
        self.surface = None;
        self.worker.stop();
        self.previous = None;
        self.frames = 0;
    }
    fn exchange(
        &mut self,
        r: &Renderer,
        canvas: &Texture,
        depth: &TextureView,
        camera: Camera,
        aspect: f32,
    ) -> Result<()> {
        let size = [canvas.width(), canvas.height()];
        if self.surface.as_ref().map(|p| p.size) != Some(size) {
            if self.surface.is_some() {
                self.teardown();
            }
            if !Mailbox::supports_size(size) {
                if self.status.unsupported_extent.is_none() {
                    tracing::warn!(
                        ?size,
                        "DLSS NR suspended until a supported extent is restored"
                    );
                }
                self.status.unsupported_extent = Some(size);
                self.resize = Resize::default();
                return Ok(());
            }
            self.status.unsupported_extent = None;
            if self.status.sessions > 0 && self.resize.waiting(size, Instant::now()) {
                return Ok(());
            }
            self.started = Instant::now();
            #[cfg(feature = "nr-direct")]
            let direct = self
                .status
                .direct_preset
                .map(|p| direct::Direct::new(r, size, p))
                .transpose()?;
            let shared = if self.status.direct_preset.is_some() {
                Mailbox::local(&r.device, size)?
            } else {
                let shared = Mailbox::new(&r.device, size, None)?;
                self.worker.start(size, shared.export()?)?;
                shared
            };
            self.status.sessions += 1;
            let inputs = Motion::new(&r.device, depth);
            self.surface = Some(Surface {
                size,
                #[cfg(feature = "nr-direct")]
                direct,
                shared,
                inputs,
            });
        }
        let Surface {
            shared,
            inputs,
            #[cfg(feature = "nr-direct")]
            direct,
            ..
        } = self.surface.as_mut().unwrap();
        if !inputs.matches(depth) {
            // Changes to the sample count or a replaced world target invalidate
            // the stored depth binding, even for an unchanged render extent.
            *inputs = Motion::new(&r.device, depth);
            self.previous = None;
        }
        if self.status.direct_preset.is_none() && !self.worker.ready()? {
            return Ok(());
        }
        let previous = self.previous.filter(|&old| !camera_cut(old, camera));
        let reset = previous.is_none();
        let capture = std::mem::take(&mut self.capture)
            .upgrade()
            .filter(|c| c.size() == size);
        if !reset && let Some(c) = &capture {
            c.previous(r, &inputs.motion, self.frames);
        }
        self.tracks.people(r);
        let moving = inputs.resolve(r, camera, previous, aspect, &mut self.tracks);
        if let Some(c) = &capture {
            c.copy(r, 0, &[canvas, &inputs.depth, &inputs.motion]);
        }
        shared.send(
            &r.queue,
            canvas,
            &inputs.depth,
            &inputs.motion,
            self.frames == 0,
        );
        let sent = Instant::now();
        #[cfg(feature = "nr-direct")]
        if let Some(direct) = direct {
            direct.frame(shared, &r.queue, size, reset, self.status.strengths)?;
        }
        if self.status.direct_preset.is_none() {
            self.worker.frame(reset)?;
        }
        let ack_us = sent.elapsed().as_micros() as u64;
        shared.receive(&r.queue, canvas);
        self.frames += 1;
        self.status.frames += 1;
        self.status.resets += u64::from(reset);
        self.status.moving = moving;
        let skin_draws = inputs.skin_draws;
        self.status.skin_draws = skin_draws;
        self.status.peak_skin_draws = self.status.peak_skin_draws.max(skin_draws);
        self.status.peak_moving = self.status.peak_moving.max(moving);
        self.status.last_ack_us = ack_us;
        if let Some(c) = capture {
            c.copy(r, 3, &[canvas]);
            c.finish(self.frames);
        }
        if reset || self.frames.is_multiple_of(120) {
            tracing::info!(
                ?size,
                frames = self.frames,
                reset,
                moving,
                skin_draws,
                ack_us,
                samples = depth.texture().sample_count(),
                elapsed_ms = self.started.elapsed().as_millis() as u64,
                "DLSS NR Vulkan pre-HUD frame"
            );
        }
        self.previous = Some(camera);
        Ok(())
    }
}
fn camera_cut(a: Camera, b: Camera) -> bool {
    use glam::DVec3;
    let direction = |c: Camera| (DVec3::from(c.target) - DVec3::from(c.eye)).normalize_or_zero();
    DVec3::from(a.eye).distance(DVec3::from(b.eye)) > 8.
        || direction(a).dot(direction(b)) < 0.7
        || DVec3::from(a.up)
            .normalize_or_zero()
            .dot(DVec3::from(b.up).normalize_or_zero())
            < 0.7
        || (a.fov - b.fov).abs() > 10.
        || (a.near - b.near).abs() > 0.01
}
impl Drop for Session {
    fn drop(&mut self) {
        self.teardown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn intermediate_resize_targets_do_not_start_workers() {
        let mut resize = Resize::default();
        let start = Instant::now();
        let ms = |t| start + Duration::from_millis(t);
        assert!(resize.waiting([1024, 640], ms(0)));
        assert!(resize.waiting([960, 600], ms(150)));
        assert!(resize.waiting([864, 540], ms(300)));
        assert!(resize.waiting([864, 540], ms(650)));
        assert!(!resize.waiting([864, 540], ms(800)));
        assert!(resize.0.is_none());
        assert!(resize.waiting([1152, 720], ms(900)));
        assert!(!Mailbox::supports_size([0, 5]));
        assert!(!Mailbox::supports_size([5120, 1440]));
        assert!(Mailbox::supports_size([3840, 2160]));
    }
}
