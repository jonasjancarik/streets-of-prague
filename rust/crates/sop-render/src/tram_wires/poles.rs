//! Fixed prepaid current/candidate actor bank. Source static ranges withdraw only
//! with the same descriptor/sole Scene authority and a completed draw publication.
use super::*;
use sop_world::native_wire_poles::Pole;
use std::sync::{Arc, Weak};
pub const CAPACITY: usize = 32;
const VERTICES: usize = sop_world::native_wire_poles::VERTICES;
const VERTEX_BYTES: u64 = (CAPACITY * VERTICES * 28) as u64;
const POSE_BYTES: u64 = (CAPACITY * 64) as u64;
pub const ACTOR_METADATA_BYTES: usize = std::mem::size_of::<Actors>();
pub const ACTOR_GPU_BYTES: u64 = 2 * (VERTEX_BYTES + POSE_BYTES);
pub const ACTOR_UPLOAD_BYTES: u64 = VERTEX_BYTES + POSE_BYTES;
pub const ACTOR_GPU_ALLOWANCE_BYTES: u64 = ACTOR_GPU_BYTES + ACTOR_UPLOAD_BYTES;
pub struct PoleView<'a> {
    pub source: &'a Arc<Pole>,
    pub delta: [[f64; 4]; 4],
    pub detached: bool,
    pub static_ticket: Option<Ticket>,
}
#[derive(Default)]
struct Slot {
    source: Weak<Pole>,
    delta: [[f32; 4]; 4],
    detached: bool,
    static_ticket: Option<Ticket>,
}
#[derive(Default)]
struct Uploaded {
    key: Option<[u8; 32]>,
    delta: [[f32; 4]; 4],
}
struct Frame {
    vertices: wgpu::Buffer,
    poses: wgpu::Buffer,
    slots: [Slot; CAPACITY],
    len: usize,
    uploaded: std::sync::Mutex<[Uploaded; CAPACITY]>,
}
pub(super) struct Actors {
    frames: [Frame; 2],
    active: usize,
}
pub(super) fn layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTR: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4];
    wgpu::VertexBufferLayout {
        array_stride: 64,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &ATTR,
    }
}
impl Actors {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            active: 0,
            frames: std::array::from_fn(|_| Frame {
                vertices: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("prepaid Source traction actor vertices"),
                    size: VERTEX_BYTES,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                poses: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("prepaid Source traction current poses"),
                    size: POSE_BYTES,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                slots: std::array::from_fn(|_| Slot::default()),
                len: 0,
                uploaded: std::sync::Mutex::new(std::array::from_fn(|_| Uploaded::default())),
            }),
        }
    }
    pub fn clear(&mut self) {
        for f in &mut self.frames {
            f.len = 0;
            for s in &mut f.slots {
                *s = Slot::default();
            }
        }
    }
    pub fn prepare(&mut self, views: &[PoleView<'_>]) -> anyhow::Result<usize> {
        anyhow::ensure!(views.len() <= CAPACITY, "traction actor same32 capacity");
        for (i, v) in views.iter().enumerate() {
            anyhow::ensure!(
                v.delta
                    .iter()
                    .flatten()
                    .all(|n| n.is_finite() && (*n as f32).is_finite())
                    && !views[..i].iter().any(|o| o.source.same_source(v.source)),
                "traction actor finite unique Source pose"
            );
        }
        let next = 1 - self.active;
        let f = &mut self.frames[next];
        for (i, v) in views.iter().enumerate() {
            let slot = &mut f.slots[i];
            let delta = v.delta.map(|r| r.map(|n| n as f32));
            *slot = Slot {
                source: Arc::downgrade(v.source),
                delta,
                detached: v.detached,
                static_ticket: v.static_ticket,
            };
        }
        for s in &mut f.slots[views.len()..] {
            *s = Slot::default();
        }
        f.len = views.len();
        Ok(next)
    }
    /// Called only at the actual pass boundary, after current source/device
    /// validation. Fixed-step refreshes stage CPU descriptors, never an
    /// unbounded chain of queued geometry uploads before the batch submits.
    pub fn flush(&self, queue: &wgpu::Queue) -> anyhow::Result<(u64, u64)> {
        let frame = &self.frames[self.active];
        let mut uploaded = frame
            .uploaded
            .lock()
            .map_err(|_| anyhow::anyhow!("Source post upload cache poisoned"))?;
        let (mut bytes, mut calls) = (0, 0);
        for (i, slot) in frame.slots[..frame.len].iter().enumerate() {
            let source = slot
                .source
                .upgrade()
                .context("Source post retained draw owner absent")?;
            let old = &mut uploaded[i];
            let key = source.key().geometry_digest;
            if old.key != Some(key) {
                queue.write_buffer(
                    &frame.vertices,
                    (i * VERTICES * 28) as u64,
                    bytemuck::cast_slice(source.authored()),
                );
                old.key = Some(key);
                bytes += (VERTICES * 28) as u64;
                calls += 1;
            }
            if old.delta != slot.delta {
                queue.write_buffer(
                    &frame.poses,
                    (i * 64) as u64,
                    bytemuck::cast_slice(&slot.delta),
                );
                old.delta = slot.delta;
                bytes += 64;
                calls += 1;
            }
        }
        debug_assert!(bytes <= ACTOR_UPLOAD_BYTES);
        Ok((bytes, calls))
    }
    pub fn publish(&mut self, token: usize) {
        debug_assert!(token < 2 && token != self.active);
        self.active = token;
    }
    pub fn draw_static(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        ticket: Ticket,
        pole: bool,
        vertices: u32,
        draws: &mut u64,
        triangles: &mut u64,
    ) {
        let frame = &self.frames[self.active];
        let mut cursor = 0;
        while cursor < vertices {
            let mut start = vertices;
            let mut end = vertices;
            for s in &frame.slots[..frame.len] {
                if !s.detached {
                    continue;
                }
                let Some(source) = s.source.upgrade() else {
                    continue;
                };
                if s.static_ticket != Some(ticket) {
                    continue;
                }
                let r = if pole {
                    source.vertices()
                } else {
                    source.span()
                };
                if r.end > cursor && r.start < start {
                    start = r.start.max(cursor);
                    end = r.end.min(vertices);
                }
            }
            if start > cursor {
                pass.draw(cursor..start, 0..1);
                *draws += 1;
                *triangles += u64::from((start - cursor) / 3);
            }
            cursor = end;
        }
    }
    pub fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        pipeline: &'a wgpu::RenderPipeline,
        projection: [[f32; 4]; 4],
        draws: &mut u64,
        triangles: &mut u64,
    ) -> u64 {
        let mut visible = 0;
        let f = &self.frames[self.active];
        for (i, s) in f.slots[..f.len].iter().enumerate() {
            // A live physical pole must stay visible when optional static
            // residency retires. Its existing actor vertices are identical;
            // the authenticated static ticket takes over when available.
            if !s.detached && s.static_ticket.is_some() {
                continue;
            }
            let Some(source) = s.source.upgrade() else {
                continue;
            };
            let m = glam::Mat4::from_cols_array_2d(&s.delta);
            let raw = source.bounds();
            let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
            for x in [raw[0][0], raw[1][0]] {
                for y in [raw[0][1], raw[1][1]] {
                    for z in [raw[0][2], raw[1][2]] {
                        let v = m.transform_point3(glam::Vec3::new(x, y, z)).to_array();
                        for k in 0..3 {
                            bounds[0][k] = bounds[0][k].min(v[k]);
                            bounds[1][k] = bounds[1][k].max(v[k]);
                        }
                    }
                }
            }
            if !(Chunk {
                vertices: Vec::new(),
                indices: Vec::new(),
                bounds,
                double_sided: false,
                visibility: Default::default(),
                material: Default::default(),
                role: Default::default(),
            })
            .visible(projection)
            {
                continue;
            }
            pass.set_pipeline(pipeline);
            pass.set_vertex_buffer(
                0,
                f.vertices
                    .slice((i * VERTICES * 28) as u64..((i + 1) * VERTICES * 28) as u64),
            );
            pass.set_vertex_buffer(1, f.poses.slice((i * 64) as u64..((i + 1) * 64) as u64));
            pass.draw(0..VERTICES as u32, 0..1);
            *draws += 1;
            visible += 1;
            *triangles += (VERTICES / 3) as u64;
        }
        visible
    }
}
