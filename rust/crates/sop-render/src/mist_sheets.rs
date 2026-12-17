//! Source WeatherFx's default world-anchored mist sheets. One retained alpha
//! draw; no actor, collision, gameplay random stream or independent clock.
crate::antialiasing::visit::fields!(Ready; pipeline);
use crate::{Renderer, diagnostics::DrawStats};
use anyhow::{Context, Result, ensure};
pub const UNIFORM_BYTES: u64 = 96;
pub const WGSL: &str = concat!(
    include_str!("street_lamps/lookup.wgsl"),
    "\n",
    include_str!("../../../shaders/mist_sheets.wgsl"),
);
#[derive(Clone, Copy, Debug)]
pub(crate) struct Input {
    values: [[f32; 4]; 6],
    low:f64,
    pub sheets: u32,
}
impl Input {
    pub fn origin(&mut self, origin: Option<([f64; 3], f64)>) -> Result<()> {
        let Some((point, radius)) = origin else {
            self.sheets = 0;
            return Ok(());
        };
        ensure!(
            point.into_iter().chain([radius]).all(f64::is_finite) && radius > 0.,
            "mist actual Source view/ground"
        );
        self.values[0] = [
            point[0] as f32,
            (point[1] + self.low) as f32,
            point[2] as f32,
            (2.6 * radius + 60.) as f32,
        ];
        ensure!(
            self.values[0].into_iter().all(f32::is_finite),
            "mist Source view representability"
        );
        Ok(())
    }
    pub fn from_source(
        v: &crate::precipitation::View,
        mist: f64,
        sky: &crate::atmosphere::SourceSkyFrame,
        m:crate::local_mist::Sheets,
    ) -> Result<Self> {
        ensure!(
            mist.is_finite() && (0. ..=1.).contains(&mist),
            "mist actual weather amount"
        );
        ensure!((0. ..=0.6).contains(&m.most) && (0.2..=1.).contains(&m.from)
            && (0.01..=0.6).contains(&m.soft) && (40. ..=800.).contains(&m.bank_size)
            && (8. ..=150.).contains(&m.wisp_size) && (3. ..=50.).contains(&m.fine_size)
            && (0. ..=1.2).contains(&m.bank_share) && (0. ..=1.2).contains(&m.wisp_share)
            && (0. ..=5.).contains(&m.low) && (2. ..=40.).contains(&m.high)
            && (0. ..=0.8).contains(&m.thin) && (2. ..=14.).contains(&m.sheets)
            && (0. ..=8.).contains(&m.speed), "mist sheet controls");
        // Source THIN_MIST preserves optical weight in light precipitation.
        let full = m.sheets.round();
        let sheets = (full * (mist / 0.4).min(1.)).round().max(3.).min(full) as u32;
        let values = [
            [
                v.camera.target[0] as f32,
                (v.ground + m.low) as f32,
                v.camera.target[2] as f32,
                (2.6 * v.radius + 60.) as f32,
            ],
            [
                ((m.high - m.low).max(0.1) / f64::from(sheets - 1)) as f32,
                1. / (sheets - 1) as f32,
                (v.time * m.speed) as f32,
                (mist * m.most * full / sheets as f64) as f32,
            ],
            [
                sky.atmosphere.haze[0] as f32,
                sky.atmosphere.haze[1] as f32,
                sky.atmosphere.haze[2] as f32,
                sky.lighting.exposure as f32,
            ],
            [m.bank_size as f32,m.wisp_size as f32,m.fine_size as f32,m.thin as f32],
            [m.bank_share as f32,m.wisp_share as f32,m.from as f32,(m.from + m.soft) as f32],
            [f32::from(v.street),0.,0.,0.],
        ];
        ensure!(
            values.iter().flatten().all(|v| v.is_finite())
                && values[0][3] > 0.
                && values[2][3] != 0.,
            "mist representable current source frame"
        );
        Ok(Self {
            values,
            low:m.low,
            sheets: if mist > 0.01 && (!v.street || mist>=0.4) { sheets } else { 0 },
        })
    }
}
pub(crate) struct Ready {
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    empty: wgpu::BindGroup,
    pub(crate) empty_layout:wgpu::BindGroupLayout,
    pipeline: crate::antialiasing::Pipeline,
}
impl Ready {
    /// Called within precipitation's existing device validation/OOM scopes.
    /// Reuse the current atmosphere noise/lamp maps; allocate no texture bank.
    pub fn new(r: &Renderer, samples: u32) -> Result<Self> {
        let atmosphere = r
            .shared_atmosphere
            .as_ref()
            .context("mist actual atmosphere owner")?;
        let uniform = r.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source mist current frame96"),
            size: UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = r
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source mist frame"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(UNIFORM_BYTES),
                    },
                    count: None,
                }],
            });
        let bind = r.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source mist frame"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let empty_layout = r
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source mist empty2"),
                entries: &[],
            });
        let empty = r.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source mist empty2"),
            layout: &empty_layout,
            entries: &[],
        });
        let pipeline_layout = r
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source mist existing atmosphere"),
                bind_group_layouts: &[
                    Some(&r.camera_layout),
                    Some(&layout),
                    Some(&empty_layout),
                    Some(&atmosphere.layout),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&r.device, wgpu::ShaderModuleDescriptor {
            label: Some("Source mist sheets"),
            source: wgpu::ShaderSource::Wgsl(WGSL.into()),
        },r.shadow_quality());
        let pipeline = crate::antialiasing::create(&r.device,&wgpu::RenderPipelineDescriptor {
                label: Some("Source mist sheets before precipitation"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("mist_vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("mist_fragment"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: crate::source_scene::SCENE_FORMAT,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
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
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            });
        Ok(Self {
            uniform,
            bind,
            empty,empty_layout,
            pipeline,
        })
    }
    pub fn upload(&self, queue: &wgpu::Queue, input: Input) {
        queue.write_buffer(&self.uniform, 0, bytemuck::cast_slice(&input.values));
    }
    pub fn bind_shared<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>,atmosphere:&'a wgpu::BindGroup){pass.set_bind_group(2,&self.empty,&[]);pass.set_bind_group(3,atmosphere,&[]);}
    pub fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        input: Input,
        atmosphere: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
    ) {
        if input.sheets == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_bind_group(2, &self.empty, &[]);
        pass.set_bind_group(3, atmosphere, &[]);
        pass.draw(0..6, 0..input.sheets);
        stats.mist_draws += 1;
        stats.mist_sheets += u64::from(input.sheets);
        stats.triangles += u64::from(input.sheets) * 2;
    }
}
