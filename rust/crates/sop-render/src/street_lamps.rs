//! Source shadow-level-0 low/high light-map resources. Shared once by every
//! atmospheric material; valid cleared black maps exist even without survey IO.
use anyhow::{Result, ensure};
use wgpu::util::DeviceExt;
pub const SIZE: u32 = 1024;
pub const MAP_BYTES: u64 = 2 * 1024 * 1024 * 8;
pub const UNIFORM_BYTES: u64 = 32;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Uniform {
    pub box_xz: [f32; 4],
    pub control: [f32; 4],
}
#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub(super) uniform: Uniform,
}
impl Input {
    pub fn from_source(
        point: [f64; 2],
        radius: f64,
        overhead_box: Option<[f64; 2]>,
        reference: f64,
        on: f64,
        seconds: f64,
        high: bool,
    ) -> Result<Self> {
        ensure!(
            point
                .into_iter()
                .chain([radius, reference, on, seconds])
                .all(f64::is_finite)
                && radius > 0.
                && radius <= 3000.
                && (0. ..=1.).contains(&on),
            "lamp actual frame"
        );
        let half = overhead_box.unwrap_or([radius; 2]).map(|n| n + 20.);
        ensure!(
            half.into_iter()
                .all(|n| n.is_finite() && n > 20. && n <= 4000.),
            "lamp actual map extent"
        );
        let texel = half.map(|n| 2. * n / f64::from(SIZE));
        // JS Math.round ties towards +infinity, including negative positions.
        let round = |n: f64| (n + 0.5).floor();
        let uniform = Uniform {
            box_xz: [
                (round(point[0] / texel[0]) * texel[0]) as f32,
                (round(-point[1] / texel[1]) * texel[1]) as f32,
                (1. / half[0]) as f32,
                (1. / half[1]) as f32,
            ],
            control: [
                reference as f32,
                on as f32,
                if seconds.rem_euclid(86400.) >= 43200. {
                    1.
                } else {
                    (1. - seconds.rem_euclid(86400.) / 3600. * 6.).clamp(0., 1.) as f32
                },
                f32::from(high),
            ],
        };
        ensure!(
            bytemuck::cast_slice::<Uniform, f32>(std::slice::from_ref(&uniform))
                .iter()
                .all(|v| v.is_finite()),
            "lamp frame f32"
        );
        Ok(Self { uniform })
    }
}
pub(crate) struct Maps {
    pub uniform: wgpu::Buffer,
    pub textures: [wgpu::Texture; 2],
    pub sampler: wgpu::Sampler,
}
impl Maps {
    pub fn new(r: &crate::Renderer) -> Result<Self> {
        let l = r.device.limits();
        let f = r
            .adapter
            .get_texture_format_features(wgpu::TextureFormat::Rgba16Float);
        ensure!(
            l.max_texture_dimension_2d >= SIZE
                && l.max_bindings_per_bind_group >= 12
                && l.max_sampled_textures_per_shader_stage >= 11
                && l.max_uniform_buffers_per_shader_stage >= 6
                && l.max_samplers_per_shader_stage >= 8
                && l.max_non_sampler_bindings >= 10,
            "lamp aggregate group3 capabilities"
        );
        ensure!(
            f.allowed_usages.contains(
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING
            ) && f.flags.contains(
                wgpu::TextureFormatFeatureFlags::FILTERABLE
                    | wgpu::TextureFormatFeatureFlags::BLENDABLE
            ),
            "lamp RGBA16F render/filter/additive capability"
        );
        let uniform = r
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Source lamp box/ref/on32"),
                contents: bytemuck::bytes_of(&Uniform::default()),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let textures = std::array::from_fn(|_| {
            r.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Source lamp map1024 RGBA16F"),
                size: wgpu::Extent3d {
                    width: SIZE,
                    height: SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        });
        let sampler = r.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source lamp linear clamp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let maps = Self {
            uniform,
            textures,
            sampler,
        };
        let mut encoder = r
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Source lamp cold black fallback"),
            });
        for t in &maps.textures {
            let view = t.create_view(&Default::default());
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Source lamp initial wipe"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        }
        r.queue.submit(Some(encoder.finish()));
        Ok(maps)
    }
}
pub const WGSL: &str = include_str!("street_lamps/lookup.wgsl");
mod bank;
pub(crate) use bank::Ready;
pub use bank::{Banner,BANNER_CAPACITY,BANNER_CPU_BYTES,BANNER_GPU_ALLOWANCE_BYTES,Glow, Model, Pool, Status,MAX_CABLE_VERTICES,Post,POST_CPU_BYTES,POST_GPU_BYTES,POST_PEAK_BYTES,POST_UPLOAD_BYTES};
