//! Optional worker-side GPU timings. Read a slot only after wgpu has retired
//! its submission. A busy ring drops measurements instead of stalling gameplay.
use ash::vk;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use wgpu::{Device, Queue, hal::api::Vulkan};

const SLOTS: usize = 16;
pub struct Timer {
    device: Device,
    raw: ash::Device,
    pool: vk::QueryPool,
    period: f64,
    mask: u64,
    completed: Arc<AtomicU64>,
    pending: [u64; SLOTS],
    frame: u64,
    samples: Vec<f64>,
    histogram: Vec<u64>,
    dropped: u64,
}
impl Timer {
    pub fn new(device: &Device) -> Option<Self> {
        std::env::var_os("SOP_NR_TIMINGS")?;
        unsafe {
            let hal = device.as_hal::<Vulkan>()?;
            let i = hal.shared_instance().raw_instance();
            let gpu = hal.raw_physical_device();
            let family = i.get_physical_device_queue_family_properties(gpu)
                [hal.queue_family_index() as usize];
            if family.timestamp_valid_bits == 0 {
                return None;
            }
            let mask = u64::MAX >> (64 - family.timestamp_valid_bits);
            let period = f64::from(
                i.get_physical_device_properties(gpu)
                    .limits
                    .timestamp_period,
            );
            let raw = hal.raw_device().clone();
            let pool = raw
                .create_query_pool(
                    &vk::QueryPoolCreateInfo::default()
                        .query_type(vk::QueryType::TIMESTAMP)
                        .query_count(SLOTS as u32 * 2),
                    None,
                )
                .ok()?;
            Some(Self {
                device: device.clone(),
                raw,
                pool,
                period,
                mask,
                completed: Arc::default(),
                pending: [0; SLOTS],
                frame: 0,
                samples: Vec::with_capacity(120),
                histogram: vec![0; 100_001],
                dropped: 0,
            })
        }
    }
    fn collect(&mut self) {
        let done = self.completed.load(Ordering::Acquire);
        for slot in 0..SLOTS {
            let frame = self.pending[slot];
            if frame == 0 || frame > done {
                continue;
            }
            let mut data = [0u64; 2];
            if unsafe {
                self.raw.get_query_pool_results(
                    self.pool,
                    (slot * 2) as u32,
                    &mut data,
                    vk::QueryResultFlags::TYPE_64,
                )
            }
            .is_ok()
            {
                self.pending[slot] = 0;
                let ms = (data[1].wrapping_sub(data[0]) & self.mask) as f64 * self.period / 1e6;
                if frame == 1 {
                    eprintln!("NR GPU first {ms:.3} ms");
                } else {
                    let bucket = (ms * 1000.).round() as usize;
                    self.histogram[bucket.min(100_000)] += 1;
                    self.samples.push(ms);
                    if self.samples.len() == 120 {
                        self.report();
                    }
                }
            }
        }
    }
    fn report(&mut self) {
        if self.samples.is_empty() {
            return;
        }
        self.samples.sort_unstable_by(f64::total_cmp);
        let n = self.samples.len();
        let p50 = (self.samples[(n - 1) / 2] + self.samples[n / 2]) * 0.5;
        let p95 = self.samples[(n * 95).div_ceil(100) - 1];
        eprintln!(
            "NR GPU evaluation frames={n} p50_ms={p50:.3} p95_ms={p95:.3} dropped={}",
            self.dropped
        );
        self.samples.clear();
    }
    pub fn begin(&mut self, cmd: vk::CommandBuffer) -> Option<u32> {
        self.collect();
        self.frame += 1;
        let Some(slot) = self.pending.iter().position(|&n| n == 0) else {
            self.dropped += 1;
            return None;
        };
        let base = 2 * slot as u32;
        unsafe {
            self.raw.cmd_reset_query_pool(cmd, self.pool, base, 2);
            self.raw
                .cmd_write_timestamp(cmd, vk::PipelineStageFlags::TOP_OF_PIPE, self.pool, base);
        }
        Some(base)
    }
    pub fn end(&mut self, cmd: vk::CommandBuffer, base: u32) {
        unsafe {
            self.raw.cmd_write_timestamp(
                cmd,
                vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                self.pool,
                base + 1,
            );
        }
        self.pending[base as usize / 2] = self.frame;
    }
    pub fn submitted(&self, q: &Queue) {
        let completed = self.completed.clone();
        let n = self.frame;
        q.on_submitted_work_done(move || {
            completed.fetch_max(n, Ordering::Release);
        });
    }
}
impl Drop for Timer {
    fn drop(&mut self) {
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        self.collect();
        self.report();
        let n = self.histogram.iter().sum::<u64>();
        if n > 0 {
            let quantile = |percent: u64| {
                let rank = (n * percent).div_ceil(100);
                let mut count = 0;
                let index = self
                    .histogram
                    .iter()
                    .position(|&x| {
                        count += x;
                        count >= rank
                    })
                    .unwrap();
                index as f64 / 1000.
            };
            eprintln!(
                "NR GPU session frames={n} p50_ms={:.3} p95_ms={:.3} dropped={} clipped={}",
                quantile(50),
                quantile(95),
                self.dropped,
                self.histogram[100_000]
            );
        }
        unsafe {
            self.raw.destroy_query_pool(self.pool, None);
        }
    }
}
