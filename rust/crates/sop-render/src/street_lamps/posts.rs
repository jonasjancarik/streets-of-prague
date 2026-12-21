//! Bounded independent matrices for fallen Source lamp posts. All model
//! geometry/material pipelines are the established canonical lamp kit.
use super::*;
use std::sync::Mutex;
pub const POST_CAPACITY: usize = 32;
pub const POST_GPU_BYTES: u64 = (2 * POST_CAPACITY * 64) as u64;
pub const POST_UPLOAD_BYTES: u64 = (POST_CAPACITY * 64) as u64;
pub const POST_PEAK_BYTES: u64 = POST_GPU_BYTES + POST_UPLOAD_BYTES;
#[derive(Clone, Copy, Debug)]
pub struct Post {
    pub key: [u8; 32],
    pub model: u8,
    pub matrix: [[f32; 4]; 4],
}
struct Frame {
    buffer: wgpu::Buffer,
    bind: wgpu::BindGroup,
    rows: [Option<Post>; POST_CAPACITY],
    ranges: [Range<u32>; sop_world::models::street_lamps::CLOSE_PARTS.len()],
    len: usize,
    uploaded: Mutex<[[[f32; 4]; 4]; POST_CAPACITY]>,
}
pub(super) struct Posts {
    frames: [Frame; 2],
    active: usize,
}
pub const POST_CPU_BYTES: usize = std::mem::size_of::<Posts>();
impl Posts {
    pub fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        glows: &wgpu::Buffer,
        zinc_view: &wgpu::TextureView,
        zinc_sampler: &wgpu::Sampler,
    ) -> Self {
        Self {
            active: 0,
            frames: std::array::from_fn(|_| {
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("prepaid Source fallen lamp matrices"),
                    size: POST_UPLOAD_BYTES,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Source fallen lamps existing model arrays"),
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: buffer.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: glows.as_entire_binding(),
                        },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(zinc_view) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(zinc_sampler) },
                    ],
                });
                Frame {
                    buffer,
                    bind,
                    rows: [None; POST_CAPACITY],
                    ranges: std::array::from_fn(|_| 0..0),
                    len: 0,
                    uploaded: Mutex::new([[[0.; 4]; 4]; POST_CAPACITY]),
                }
            }),
        }
    }
    pub fn prepare(&mut self, source: &Prepared, rows: &[Post]) -> Result<usize> {
        ensure!(
            rows.len() <= POST_CAPACITY,
            "fallen lamp SAME32 actor draw capacity"
        );
        for (i, row) in rows.iter().enumerate() {
            ensure!(
                row.key != [0; 32]
                    && row.matrix.iter().flatten().all(|v| v.is_finite())
                    && matches!(row.model, 0 | 1 | 2 | 4)
                    && !rows[..i].iter().any(|o| o.key == row.key)
                    && source.mesh(row.model, false).is_some(),
                "actual unique Source fallen lamp/model pose"
            );
        }
        let next = 1 - self.active;
        let f = &mut self.frames[next];
        if rows.is_empty() && f.len == 0 {
            return Ok(next);
        }
        f.rows.fill(None);
        f.len = 0;
        for (part, range) in source.meshes().iter().zip(&mut f.ranges) {
            let begin = f.len;
            if !part.info.close {
                for row in rows.iter().filter(|r| r.model == part.info.model) {
                    f.rows[f.len] = Some(*row);
                    f.len += 1;
                }
            }
            *range = begin as u32..f.len as u32;
        }
        ensure!(
            f.len == rows.len(),
            "every actual fallen lamp has exactly one canonical coarse part"
        );
        Ok(next)
    }
    pub fn publish(&mut self, token: usize) {
        debug_assert!(token < 2 && token != self.active);
        self.active = token;
    }
    pub fn flush(&self, queue: &wgpu::Queue) -> Result<(u64, u64)> {
        let f = &self.frames[self.active];
        if f.len == 0 {
            return Ok((0, 0));
        }
        let mut uploaded = f
            .uploaded
            .lock()
            .map_err(|_| anyhow::anyhow!("lamp post upload cache poisoned"))?;
        let (mut bytes, mut calls) = (0, 0);
        for (i, row) in f.rows[..f.len].iter().enumerate() {
            let row = row.as_ref().context("lamp post published matrix hole")?;
            if uploaded[i] != row.matrix {
                queue.write_buffer(
                    &f.buffer,
                    (i * 64) as u64,
                    bytemuck::cast_slice(&row.matrix),
                );
                uploaded[i] = row.matrix;
                bytes += 64;
                calls += 1;
            }
        }
        debug_assert!(bytes <= POST_UPLOAD_BYTES);
        Ok((bytes, calls))
    }
    pub fn draw<'a>(
        &'a self,
        ready: &'a Ready,
        p: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        pipeline:&'a wgpu::RenderPipeline,
    ) {
        let f = &self.frames[self.active];
        if f.len == 0 {
            return;
        }
        p.set_bind_group(1, &f.bind, &[]);
        p.set_pipeline(pipeline);
        for (part, range) in ready.parts.iter().zip(&f.ranges) {
            if range.is_empty() {
                continue;
            }
            debug_assert!(!part.close);
            p.set_vertex_buffer(0, part.buffer.slice(..));
            p.draw(0..part.vertices, range.clone());
            stats.street_lamp_draws += 1;
            stats.street_lamp_models += u64::from(range.end - range.start);
            stats.street_lamp_post_actors += u64::from(range.end - range.start);
            stats.triangles += u64::from(part.vertices) * u64::from(range.end - range.start) / 3;
        }
    }
}
