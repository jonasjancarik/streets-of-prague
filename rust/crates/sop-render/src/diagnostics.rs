//! Optional, bounded GPU timing. Readback is asynchronous; a full ring skips a
//! sample instead of waiting. CPU submission and GPU pass time are distinct.
use serde::Serialize;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use web_time::Instant;

#[derive(Clone, Debug, Default, Serialize)]
pub struct DrawStats {
    pub world_encode_ms: f64,
    pub actors_encode_ms: f64,
    pub hud_encode_ms: f64,
    pub total_cpu_ms: f64,
    pub encode_ms: f64,
    pub submit_ms: f64,
    pub upload_bytes: u64,
    pub upload_calls: u64,
    pub world_draws: u64,
    pub world_chunks: u64,
    pub world_culled: u64,
    pub world_hidden: u64,
    pub actor_draws: u64,
    pub background_draws: u64,
    pub hud_draws: u64,
    pub triangles: u64,
}
#[derive(Clone, Debug, Serialize)]
pub struct GpuSample {
    pub frame: u64,
    pub scene_ms: f64,
    pub hud_ms: Option<f64>,
    pub readback_latency_ms: f64,
}
struct Slot {
    query: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    ready: Receiver<Result<(), wgpu::BufferAsyncError>>,
    send: mpsc::Sender<Result<(), wgpu::BufferAsyncError>>,
    pending: Option<(u64, bool, Instant)>,
}
pub struct GpuTimer {
    slots: Vec<Slot>,
    period: f64,
    pub skipped: u64,
    pub errors: u64,
    pub sampled: u64,
}
impl GpuTimer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let period = queue.get_timestamp_period() as f64;
        if !period.is_finite() || period <= 0. {
            return None;
        }
        let slots = (0..16)
            .map(|_| {
                let (send, ready) = mpsc::channel();
                Slot {
                    query: device.create_query_set(&wgpu::QuerySetDescriptor {
                        label: Some("frame pass timestamps"),
                        ty: wgpu::QueryType::Timestamp,
                        count: 4,
                    }),
                    resolve: device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("timestamp resolve"),
                        size: 32,
                        usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                        mapped_at_creation: false,
                    }),
                    read: device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some("asynchronous timestamp readback"),
                        size: 32,
                        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                        mapped_at_creation: false,
                    }),
                    ready,
                    send,
                    pending: None,
                }
            })
            .collect();
        Some(Self {
            slots,
            period,
            skipped: 0,
            errors: 0,
            sampled: 0,
        })
    }
    pub fn acquire(&mut self) -> Option<usize> {
        let at = self.slots.iter().position(|s| s.pending.is_none());
        if at.is_none() {
            self.skipped += 1;
        }
        at
    }
    pub fn writes(&self, index: usize, hud: bool) -> wgpu::RenderPassTimestampWrites<'_> {
        wgpu::RenderPassTimestampWrites {
            query_set: &self.slots[index].query,
            beginning_of_pass_write_index: Some(if hud { 2 } else { 0 }),
            end_of_pass_write_index: Some(if hud { 3 } else { 1 }),
        }
    }
    pub fn resolve(&self, index: usize, encoder: &mut wgpu::CommandEncoder, hud: bool) {
        let s = &self.slots[index];
        let count = if hud { 4 } else { 2 };
        encoder.resolve_query_set(&s.query, 0..count, &s.resolve, 0);
        encoder.copy_buffer_to_buffer(&s.resolve, 0, &s.read, 0, (count * 8) as u64);
    }
    pub fn map(&mut self, index: usize, frame: u64, hud: bool) {
        let s = &mut self.slots[index];
        s.pending = Some((frame, hud, Instant::now()));
        let send = s.send.clone();
        s.read.map_async(wgpu::MapMode::Read, .., move |result| {
            let _ = send.send(result);
        });
    }
    pub fn collect(&mut self) -> Vec<GpuSample> {
        let mut samples = Vec::new();
        for s in &mut self.slots {
            let Some((frame, hud, submitted)) = s.pending else {
                continue;
            };
            match s.ready.try_recv() {
                Ok(Ok(())) => {
                    let Ok(data) = s.read.get_mapped_range(..) else {
                        self.errors += 1;
                        s.read.unmap();
                        s.pending = None;
                        continue;
                    };
                    let values: Vec<_> = data
                        .as_chunks::<8>()
                        .0
                        .iter()
                        .map(|b| u64::from_le_bytes(*b))
                        .collect();
                    if let Some((scene_ms, hud_ms)) = durations(&values, self.period, hud) {
                        samples.push(GpuSample {
                            frame,
                            scene_ms,
                            hud_ms,
                            readback_latency_ms: submitted.elapsed().as_secs_f64() * 1000.,
                        });
                        self.sampled += 1;
                    } else {
                        self.errors += 1;
                    }
                    drop(data);
                    s.read.unmap();
                    s.pending = None;
                }
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => {
                    self.errors += 1;
                    s.read.unmap();
                    s.pending = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        samples
    }
}
fn durations(v: &[u64], period: f64, hud: bool) -> Option<(f64, Option<f64>)> {
    if v.len() < if hud { 4 } else { 2 } || !period.is_finite() || period <= 0. {
        return None;
    }
    let scene = v[1].checked_sub(v[0])? as f64 * period / 1_000_000.;
    let hud = if hud {
        Some(v[3].checked_sub(v[2])? as f64 * period / 1_000_000.)
    } else {
        None
    };
    Some((scene, hud))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timestamp_units_and_invalid_order() {
        assert_eq!(
            durations(&[100, 120, 130, 140], 1_000_000., true),
            Some((20., Some(10.)))
        );
        let n = 1_u64 << 60;
        assert_eq!(durations(&[n, n + 25], 2., false), Some((0.00005, None)));
        assert!(durations(&[2, 1], 1., false).is_none());
        assert!(durations(&[1, 2], 0., false).is_none());
    }
}
