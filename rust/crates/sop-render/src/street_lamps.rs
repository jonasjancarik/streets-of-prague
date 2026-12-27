//! Source bounded low/high/open/near light-map resources. Shared once by every
//! atmospheric material; valid cleared black maps exist even without survey IO.
use anyhow::{Result, ensure};
use wgpu::util::DeviceExt;
pub const SIZE: u32 = 2048;
pub const MAP_BYTES: u64 = (2 * SIZE as u64 * SIZE as u64 + (SIZE as u64 / 4)*(SIZE as u64 / 4) + SIZE as u64*(SIZE as u64 / 2))*8;
pub const UNIFORM_BYTES: u64 = 480;
/// Source main.ts flashing and lamps.ts strobe. Both the roof geometry
/// and its reflected street light use time.value, independent of civil time.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ServiceBar {
    Police,
    Fire,
    Ambulance,
    Refuse,
}
impl ServiceBar {
    fn recipe(self) -> (f64, f32) {
        match self {
            Self::Police => (1.4, 19.),
            Self::Fire => (1.2, 24.),
            Self::Ambulance => (1.6, 18.),
            Self::Refuse => (1., 14.),
        }
    }
    pub fn reach(self) -> f32 { self.recipe().1 }

    /// Left then right, as viewed from the driver's seat.
    pub fn flash(self, time: f64) -> [f32; 2] {
        let p = (time * self.recipe().0) % 1.;
        let on = |q: f64| f32::from((0. ..0.5).contains(&q) && q % 0.25 < 0.13);
        [on(p), on(p - 0.5)]
    }
}
#[test]
fn two_pulses_per_side_keep_strict_source_edges() {
    let bar = ServiceBar::Refuse;
    for (t, expected) in [(0.,[1.,0.]),(0.13,[0.,0.]),(0.25,[1.,0.]),(0.38,[0.,0.]),
        (0.5,[0.,1.]),(0.63,[0.,0.]),(0.75,[0.,1.]),(0.88,[0.,0.]),(1.,[1.,0.])] {
        assert_eq!(bar.flash(t), expected);
    }
}
mod types;
mod local_light;
mod emissive;
pub(crate) use emissive::{levels, lighting_reserve};
pub use types::*;
pub(crate) fn map_usage(layer: usize) -> wgpu::TextureUsages {
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    if layer == 2 { usage | wgpu::TextureUsages::COPY_DST } else { usage }
}
pub(crate) struct Maps {
    pub(crate) emission: Option<emissive::Key>,
    pub(crate) window_shadow: Option<crate::source_scene::window_shadow::Shadow>,
    pub(crate) window_view: Option<crate::source_scene::window_shadow::View>,
    pub(crate) bounce: Option<local_light::Cache>,
    // Status can gather the next street view before its lights are composed.
    // Keep only the mode of the last submitted main picture for the UI.
    pub(crate) submitted_indirect: std::sync::atomic::AtomicBool,
    pub size:u32,
    pub uniform: wgpu::Buffer,
    pub textures: [wgpu::Texture; 4],
    pub blocks:wgpu::Buffer,
    pub picks:wgpu::Buffer,
    pub sampler: wgpu::Sampler,
    pub close:crate::lamp_shadows::posed::Maps,
}
impl Maps {
    pub(crate) fn clear_window_lighting(&mut self) {
        self.emission = None;
        self.window_view = None;
        self.window_shadow = None;
    }

    pub fn new(r: &crate::Renderer) -> Result<Self> {
        let resources=r.shadow_resources();let size=resources.lamp_size();
        let l = r.device.limits();
        let f = r
            .adapter
            .get_texture_format_features(wgpu::TextureFormat::Rgba16Float);
        ensure!(
            l.max_texture_dimension_2d >= size
                && l.max_bindings_per_bind_group >= 17
                && l.max_sampled_textures_per_shader_stage >= 14
                && l.max_uniform_buffers_per_shader_stage >= 7
                && l.max_samplers_per_shader_stage >= 9
                && l.max_non_sampler_bindings >= 14,
            "lamp aggregate group3 capabilities"
        );
        ensure!(
            f.allowed_usages.contains(map_usage(2)) && f.flags.contains(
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
        let textures = std::array::from_fn(|i| {
            r.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Source High low/high/open/near RGBA16F"),
                size: wgpu::Extent3d {
                    width: resources.lamp_extent(i)[0],
                    height: resources.lamp_extent(i)[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: levels(i, size),
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: map_usage(i),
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
            emission: None,
            window_shadow: None,
            window_view: None,
            bounce: None,
            submitted_indirect: Default::default(),
            size,uniform,
            close:crate::lamp_shadows::posed::Maps::new(r)?,
            textures,
            sampler,
            blocks:r.device.create_buffer(&wgpu::BufferDescriptor{label:Some("Source1024 lamplight block records"),size:(crate::lamp_shadows::BLOCKS*32)as u64,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false}),
            picks:r.device.create_buffer(&wgpu::BufferDescriptor{label:Some("Source6000 pools twelve block ordinals"),size:(crate::lamp_shadows::POOLS*48)as u64,usage:wgpu::BufferUsages::STORAGE|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false}),
        };
        let mut encoder = r
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Source lamp cold black fallback"),
            });
        for t in &maps.textures {
            let view = t.create_view(&wgpu::TextureViewDescriptor {mip_level_count:Some(1),..Default::default()});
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
pub use bank::{police_searchlight_pool,PoolFamily,Banner,BANNER_CAPACITY,BANNER_CPU_BYTES,BANNER_GPU_ALLOWANCE_BYTES,Status,MAX_CABLE_VERTICES,Post,POST_CPU_BYTES,POST_GPU_BYTES,POST_PEAK_BYTES,POST_UPLOAD_BYTES};
