//! Source skids.ts and webgpu/glows.ts. The vehicle picture owns the camera,
//! time, map and epoch. GPU replacement starts with no uploaded slots.
use crate::{Renderer, diagnostics::DrawStats};
use anyhow::{Context, Result, ensure};
use std::mem::size_of;

pub const SLOTS: usize = 4096;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Piece {
    pub corners: [[f32; 3]; 4],
    pub mark: [f32; 3],
}
pub const BUFFER_BYTES: u64 = (SLOTS * size_of::<Piece>()) as u64;
pub const GPU_ALLOWANCE_BYTES: u64 = 2 * BUFFER_BYTES;
pub const CPU_ALLOWANCE_BYTES: usize = BUFFER_BYTES as usize + 128 * 1024;
const ATTRS: [wgpu::VertexAttribute; 5] =
    wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x3,4=>Float32x3];

pub(crate) struct Ready {
    pipeline: crate::antialiasing::Pipeline,
    buffer: wgpu::Buffer,
}
crate::antialiasing::visit::fields!(Ready; pipeline);
pub(crate) struct Upload {
    pieces: Vec<Piece>,
    laid: u64,
    uploaded: u64,
    token: Option<u64>,
    pub bytes: u64,
    pub calls: u64,
}
impl Upload {
    pub fn new() -> Result<Self> {
        let mut pieces = Vec::new();
        pieces.try_reserve_exact(SLOTS)?;
        ensure!(pieces.capacity() == SLOTS, "skid staging capacity");
        Ok(Self {
            pieces,
            laid: 0,
            uploaded: 0,
            token: None,
            bytes: 0,
            calls: 0,
        })
    }
    pub fn reset(&mut self) {
        self.pieces.clear();
        self.laid = 0;
        self.uploaded = 0;
        self.token = None;
    }
    pub fn stage(&mut self, token: u64, pieces: &[Piece], laid: u64) -> Result<()> {
        ensure!(
            laid >= self.laid && pieces.len() == laid.min(SLOTS as u64) as usize,
            "skid picture sequence"
        );
        if self.laid != laid {
            // The ring grows linearly until full, then overwrites in place.
            let old = self.pieces.len();
            self.pieces.extend_from_slice(&pieces[old..]);
            for range in ranges(self.laid, laid) {
                let prior = range.start.min(old)..range.end.min(old);
                self.pieces[prior.clone()].copy_from_slice(&pieces[prior]);
            }
            self.laid = laid;
        }
        self.token = Some(token);
        Ok(())
    }
}
fn ranges(uploaded: u64, laid: u64) -> [std::ops::Range<usize>; 2] {
    crate::spray::ring_ranges::<SLOTS>(Some(uploaded), laid)
}
pub fn shader() -> Result<String> {
    let s = crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World)?;
    let end = s.find("@vertex fn vs_main").context("skid Source prefix")?;
    ensure!(
        s.len() + include_str!("skids.wgsl").len() < 64 * 1024,
        "skid shader size"
    );
    Ok(format!("{}\n{}", &s[..end], include_str!("skids.wgsl")))
}
impl Ready {
    pub fn new(r: &Renderer, layout: &wgpu::PipelineLayout, samples: u32, code: String) -> Self {
        let buffer = r.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source skid pieces"),
            size: BUFFER_BYTES,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let module = crate::portable_depth::create_with_quality(
            &r.device,
            wgpu::ShaderModuleDescriptor {
                label: Some("Source tyre marks"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },
            r.shadow_quality(),
        );
        let blend = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = crate::antialiasing::create(
            &r.device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("Source skid and snow tracks"),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_skid"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<Piece>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &ATTRS,
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_skid"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: crate::source_scene::SCENE_FORMAT,
                        blend: Some(wgpu::BlendState {
                            color: blend,
                            alpha: blend,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState {
                        constant: -12,
                        slope_scale: -2.,
                        clamp: 0.,
                    },
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            },
        );
        Self { pipeline, buffer }
    }
    pub fn flush(&self, q: &wgpu::Queue, u: &mut Upload, token: u64) -> Result<(u64, u64)> {
        ensure!(u.token == Some(token), "skid picture not joined");
        let mut bytes = 0;
        let mut calls = 0;
        for range in ranges(u.uploaded, u.laid) {
            if range.is_empty() {
                continue;
            }
            let offset = (range.start * size_of::<Piece>()) as u64;
            let data = bytemuck::cast_slice(&u.pieces[range]);
            q.write_buffer(&self.buffer, offset, data);
            bytes += data.len() as u64;
            calls += 1;
        }
        u.uploaded = u.laid;
        u.bytes += bytes;
        u.calls += calls;
        Ok((bytes, calls))
    }
    pub fn draw<'a>(
        &'a self,
        u: &Upload,
        token: u64,
        now: f32,
        bind: &'a wgpu::BindGroup,
        pass: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
    ) {
        if u.laid == 0
            || u.uploaded != u.laid
            || u.token != Some(token)
            || now - u.pieces[((u.laid - 1) as usize) % SLOTS].mark[0] >= 60.
        {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, bind, &[]);
        pass.set_vertex_buffer(0, self.buffer.slice(..));
        pass.draw(0..6, 0..u.pieces.len() as u32);
        stats.skid_draws += 1;
        stats.skid_pieces += u.pieces.len() as u64;
        stats.triangles += u.pieces.len() as u64 * 2;
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn ranges_are_bounded_on_wrap_and_recovery() {
        use super::{SLOTS, ranges};
        assert_eq!(ranges(0, 0), [0..0, 0..0]);
        assert_eq!(ranges(1, 4), [1..4, 0..0]);
        assert_eq!(ranges(4094, 4099), [4094..SLOTS, 0..3]);
        assert_eq!(ranges(128, 9000), [0..SLOTS, 0..0]);
    }
}
