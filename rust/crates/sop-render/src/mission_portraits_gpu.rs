//! Mission-only textures; resource and Queue owners live with their actual bank.
use crate::{
    mission_portraits::{self as pictures, Decoded, Image, Speaker},
    portraits::{Instance, Output, Status},
    portraits_gpu,
};
use anyhow::{Result, ensure};
use sop_world::streaming::{TemporaryCpu, TemporaryGpu};
use std::{
    mem::size_of,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
struct Credit {
    _cpu: TemporaryCpu,
    _gpu: TemporaryGpu,
}
// Payload precedes credits: the real pixels/resources die before their loans.
struct Upload {
    _pixels: Option<(Decoded, TemporaryCpu)>,
    _queue: TemporaryGpu,
    _bank: Arc<Credit>,
}
struct Pending {
    done: Arc<AtomicBool>,
    _hold: Arc<Upload>,
    image: Option<Image>,
}
pub(crate) struct Gpu {
    inner: portraits_gpu::Gpu,
    pending: Option<Pending>,
    skyline: bool,
    speaker: Option<Speaker>,
    queue: wgpu::Queue,
    credit: Arc<Credit>,
}
/// Exact typed host buffers plus the maximum one outstanding upload headers.
/// The Vec capacities are validated against this quote before publication.
pub const SLOT_CPU_BYTES: usize = size_of::<Option<Box<Gpu>>>();
pub const CPU_BYTES: usize = size_of::<Gpu>()
    + size_of::<Credit>()
    + 2 * size_of::<usize>()
    + crate::portraits::MAX_QUADS * (size_of::<crate::portraits::Quad>() + size_of::<Instance>())
    + 3 * size_of::<(wgpu::TextureFormat, wgpu::RenderPipeline)>()
    + size_of::<Upload>()
    + 2 * size_of::<usize>()
    + size_of::<(usize, usize, AtomicBool)>()
    + size_of::<(Arc<Upload>, Arc<AtomicBool>)>()
    + 12 * size_of::<Box<dyn FnOnce() + Send>>()
    + size_of::<Arc<Credit>>();
impl Drop for Gpu {
    fn drop(&mut self) {
        // One fence at actual bank retirement, not per draw. Includes every
        // previously submitted use; cancellation/recovery never refunds a
        // texture while its final draw is queued. Fields drop handles first.
        let hold = self.credit.clone();
        self.queue.on_submitted_work_done(move || drop(hold));
    }
}
impl Gpu {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        cpu: TemporaryCpu,
        gpu: TemporaryGpu,
    ) -> Result<Self> {
        ensure!(
            cpu.bytes() >= CPU_BYTES && gpu.bytes() >= pictures::GPU_BYTES as usize,
            "mission texture bank prepaid owners"
        );
        let inner = portraits_gpu::Gpu::new_mission(device, format)?;
        ensure!(
            inner.cpu_bytes() <= CPU_BYTES,
            "mission bank actual host allocation"
        );
        Ok(Self {
            inner,
            pending: None,
            skyline: false,
            speaker: None,
            queue: queue.clone(),
            credit: Arc::new(Credit {
                _cpu: cpu,
                _gpu: gpu,
            }),
        })
    }
    pub fn poll(&mut self) {
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.done.load(Ordering::Acquire))
        {
            let p = self.pending.take().expect("checked upload");
            match p.image {
                Some(Image::Skyline) => self.skyline = true,
                Some(Image::Portrait(s)) => self.speaker = Some(s),
                None => {}
            }
            // callback has completed; payload is dropped before its CPU/Queue loan.
            drop(p);
        }
    }
    fn acknowledge(
        &mut self,
        queue: &wgpu::Queue,
        pixels: Option<(Decoded, TemporaryCpu)>,
        credit: TemporaryGpu,
        image: Option<Image>,
    ) {
        let done = Arc::new(AtomicBool::new(false));
        let hold = Arc::new(Upload {
            _pixels: pixels,
            _queue: credit,
            _bank: self.credit.clone(),
        });
        let callback = hold.clone();
        let flag = done.clone();
        queue.submit([]);
        queue.on_submitted_work_done(move || {
            drop(callback);
            flag.store(true, Ordering::Release);
        });
        self.pending = Some(Pending {
            done,
            _hold: hold,
            image,
        });
    }
    pub fn upload(
        &mut self,
        queue: &wgpu::Queue,
        image: Decoded,
        cpu: TemporaryCpu,
        credit: TemporaryGpu,
    ) -> Result<()> {
        self.poll();
        ensure!(
            self.pending.is_none(),
            "mission previous upload acknowledgement"
        );
        ensure!(
            credit.bytes() >= image.image.upload_bytes(),
            "mission actual aligned Queue owner"
        );
        ensure!(
            cpu.bytes() >= image.retained_bytes(),
            "mission retained decoded CPU owner"
        );
        self.inner.upload_mission(queue, &image)?;
        let kind = image.image;
        self.acknowledge(queue, Some((image, cpu)), credit, Some(kind));
        Ok(())
    }
    pub fn update(
        &mut self,
        queue: &wgpu::Queue,
        rows: &[Instance],
        credit: TemporaryGpu,
    ) -> Result<u64> {
        self.poll();
        ensure!(
            self.pending.is_none(),
            "mission previous picture acknowledgement"
        );
        ensure!(
            credit.bytes() >= std::mem::size_of_val(rows),
            "mission quad Queue owner"
        );
        let bytes = self.inner.mission_instances(queue, rows)?;
        self.acknowledge(queue, None, credit, None);
        Ok(bytes)
    }
    pub fn hide(&mut self) {
        self.inner.hide();
    }
    pub fn show(&mut self) {
        self.inner.show();
    }
    pub fn ready(&self, s: Speaker) -> bool {
        self.skyline && self.speaker == Some(s) && self.pending.is_none()
    }
    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }
    pub fn skyline(&self) -> bool {
        self.skyline
    }
    pub fn speaker(&self) -> Option<Speaker> {
        self.speaker
    }
    pub fn status(&self) -> Status {
        self.inner.status()
    }
    pub fn visible(&self) -> bool {
        self.inner.visible()
    }
    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        format: wgpu::TextureFormat,
        output: Output,
    ) -> Option<portraits_gpu::Drawn> {
        self.inner.draw(pass, format, output)
    }
    pub fn submitted(&self, drawn: portraits_gpu::Drawn) {
        self.inner.submitted(drawn);
    }
}
impl crate::Renderer {
    pub fn prepare_mission_portraits(
        &mut self,
        cpu: TemporaryCpu,
        gpu: TemporaryGpu,
    ) -> Result<()> {
        ensure!(
            self.mission_portraits.is_none(),
            "mission bank already prepared"
        );
        self.mission_portraits = Some(Box::new(Gpu::new(
            &self.device,
            &self.queue,
            self.format,
            cpu,
            gpu,
        )?));
        Ok(())
    }
    pub fn poll_mission_portraits(&mut self) {
        let _ = self.device.poll(wgpu::PollType::Poll);
        if let Some(g) = &mut self.mission_portraits {
            g.poll();
        }
    }
    pub fn release_mission_portraits(&mut self) {
        self.mission_portraits = None;
    }
    pub fn hide_mission_portraits(&mut self) {
        if let Some(g) = &mut self.mission_portraits {
            g.hide();
        }
    }
    pub fn show_mission_portraits(&mut self) {
        if let Some(g) = &mut self.mission_portraits {
            g.show();
        }
    }
    pub fn mission_portraits_status(&self) -> Option<Status> {
        self.mission_portraits.as_deref().map(Gpu::status)
    }
    pub fn mission_portraits_ready(&self, s: Speaker) -> bool {
        self.mission_portraits.as_ref().is_some_and(|g| g.ready(s))
    }
    pub fn mission_portraits_pending(&self) -> bool {
        self.mission_portraits.as_deref().is_some_and(Gpu::pending)
    }
    pub fn mission_skyline_ready(&self) -> bool {
        self.mission_portraits.as_deref().is_some_and(Gpu::skyline)
    }
    pub fn mission_speaker_ready(&self) -> Option<Speaker> {
        self.mission_portraits.as_deref().and_then(Gpu::speaker)
    }
    pub fn upload_mission_portrait(
        &mut self,
        image: Decoded,
        cpu: TemporaryCpu,
        credit: TemporaryGpu,
    ) -> Result<()> {
        let bytes = image.level.pixels.len() as u64;
        self.mission_portraits
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("mission bank absent"))?
            .upload(&self.queue, image, cpu, credit)?;
        if self.profiling {
            let mut u = self.uploads.lock().unwrap();
            u.0 += bytes;
            u.1 += 1;
        }
        Ok(())
    }
    pub fn mission_portrait_instances(
        &mut self,
        rows: &[Instance],
        credit: TemporaryGpu,
    ) -> Result<()> {
        let bytes = self
            .mission_portraits
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("mission bank absent"))?
            .update(&self.queue, rows, credit)?;
        if self.profiling && bytes > 0 {
            let mut u = self.uploads.lock().unwrap();
            u.0 += bytes;
            u.1 += 1;
        }
        Ok(())
    }
}

/// Candidate Cache credits, paid alongside the still-live old owner.
pub struct CacheHandoff {
    owner: crate::RendererOwner,
    cpu: TemporaryCpu,
    gpu: TemporaryGpu,
}
impl crate::Renderer {
    pub fn prepare_mission_portrait_cache_handoff<T>(
        &self,
        cache: &sop_world::streaming::Cache<T>,
    ) -> Result<Option<CacheHandoff>> {
        let Some(g) = &self.mission_portraits else {
            return Ok(None);
        };
        ensure!(
            !g.pending() && Arc::strong_count(&g.credit) == 1,
            "mission actual Queue ACK before Cache handoff"
        );
        if cache.owns_temporary_cpu(&g.credit._cpu) && cache.owns_temporary_gpu(&g.credit._gpu) {
            return Ok(None);
        }
        let cpu = cache
            .reserve_temporary_cpu(CPU_BYTES)
            .ok_or_else(|| anyhow::anyhow!("incoming Cache mission texture host"))?;
        let gpu = cache
            .reserve_temporary_gpu(pictures::GPU_BYTES as usize)
            .ok_or_else(|| anyhow::anyhow!("incoming Cache mission texture GPU"))?;
        Ok(Some(CacheHandoff {
            owner: self.owner_stamp(),
            cpu,
            gpu,
        }))
    }
    pub fn publish_mission_portrait_cache_handoff(&mut self, ready: CacheHandoff) {
        assert!(
            ready.owner.current(self),
            "same mission renderer Cache handoff"
        );
        let g = self.mission_portraits.as_mut().expect("same mission bank");
        assert!(
            !g.pending() && Arc::strong_count(&g.credit) == 1,
            "actual mission ACK before publication"
        );
        g.credit = Arc::new(Credit {
            _cpu: ready.cpu,
            _gpu: ready.gpu,
        });
    }
}

#[derive(Clone, Copy, serde::Serialize)]
pub struct Credits {
    pub retained_cpu: usize,
    pub retained_gpu: usize,
    pub decoded_cpu: usize,
    pub queue_gpu: usize,
}
impl crate::Renderer {
    pub fn mission_portrait_credits(&self) -> Option<Credits> {
        let g = self.mission_portraits.as_ref()?;
        Some(Credits {
            retained_cpu: g.credit._cpu.bytes(),
            retained_gpu: g.credit._gpu.bytes(),
            decoded_cpu: g
                .pending
                .as_ref()
                .and_then(|p| p._hold._pixels.as_ref())
                .map_or(0, |(_, c)| c.bytes()),
            queue_gpu: g.pending.as_ref().map_or(0, |p| p._hold._queue.bytes()),
        })
    }
}
