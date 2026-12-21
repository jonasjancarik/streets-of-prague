//! Retained global lighting resources. Legacy drawing ignores these bindings;
//! the explicit coherent source_scene profile consumes them after preparation.
use crate::{Renderer, lighting::SourceLightingSnapshot, material_closure::DFG_HALF};
use anyhow::{Result, ensure};
use std::sync::Arc;
use wgpu::util::DeviceExt;
pub const CLOUD_R8: &[u8; 65536] = include_bytes!("../assets/cloud-r8.bin");
pub const STATIC_SOURCE_BYTES: u64 = 66560;
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct LightingUniform {
    /// xyz actual sun direction; w exact Source Look-off flag (0 keeps old High).
    sun_direction: [f32; 4],
    sun_radiance: [f32; 4],
    hemi_sky: [f32; 4],
    hemi_ground: [f32; 4],
    // The fourth channel is local game time in hours for shop lighting.
    sky_ref: [f32; 4],
    street_ref: [f32; 4],
    cloud: [f32; 4],
    /// exposure,night,dark,window occupancy; LOOK/full output grade is separate.
    control: [f32; 4],
}
impl LightingUniform {
    pub fn from_snapshot(s: &SourceLightingSnapshot) -> Result<Self> {
        let v = |v: [f64; 3]| -> [f32; 4] { [v[0] as f32, v[1] as f32, v[2] as f32, 0.] };
        let uniform = Self {
            sun_direction: v(s.sun_direction),
            sun_radiance: v(s.sun_radiance),
            hemi_sky: v(s.hemi_sky),
            hemi_ground: v(s.ground_light()),
            sky_ref: [s.sky_ref[0] as f32,s.sky_ref[1] as f32,s.sky_ref[2] as f32,s.hour as f32],
            street_ref: v(s.street_ref),
            cloud: [
                s.cloud[0] as f32,
                s.cloud[1] as f32,
                s.cloud[2] as f32,
                2400.,
            ],
            control: [
                s.exposure as f32,
                s.night as f32,
                s.dark as f32,
                s.windows as f32,
            ],
        };
        uniform.validate()?;
        Ok(uniform)
    }
    /// Same 128-byte ABI: this audited padding word had no shader consumers.
    /// Native/browser High constructors stay zero; no family or binding grows.
    pub fn with_look(mut self,on:bool)->Self{self.sun_direction[3]=f32::from(!on);self}
    pub(crate) fn dial_minute(&self)->u32{(self.sky_ref[3]*60.).floor() as u32%720}
    pub fn look(&self)->bool{self.sun_direction[3]==0.}
    pub fn bytes(&self) -> &[u8] {
        bytemuck::bytes_of(self)
    }
    pub const fn upload_bytes(&self) -> u64 {
        128
    }
    fn validate(&self) -> Result<()> {
        let values: &[f32] = bytemuck::cast_slice(self.bytes());
        ensure!(
            values.iter().copied().all(f32::is_finite),
            "shared lighting uniform must be finite/representable as f32"
        );
        for v in [
            self.sun_radiance,
            self.hemi_sky,
            self.hemi_ground,

            self.street_ref,
        ] {
            ensure!(
                v[..3].iter().all(|v| *v >= 0.) && v[3] == 0.,
                "shared lighting radiance/padding invalid"
            );
        }
        ensure!(self.sky_ref[..3].iter().all(|v|*v>=0.) && (0. ..=24.).contains(&self.sky_ref[3]),"shared sky and shop hour");
        let d = self.sun_direction;
        ensure!(
            matches!(d[3],0.|1.) && (d[0] * d[0] + d[1] * d[1] + d[2] * d[2] - 1.).abs() <= 1e-5,
            "shared lighting direction must be normalized"
        );
        // Source double UV immediately below1 can round to1 in a GPU float;
        // repeating sampling preserves that boundary rather than rejecting it.
        ensure!(
            (0. ..=1.).contains(&self.cloud[0])
                && (0. ..=1.).contains(&self.cloud[1])
                && (0. ..=0.6).contains(&self.cloud[2])
                && self.cloud[3] == 2400.,
            "shared cloud state invalid"
        );
        ensure!(
            self.control[1..].iter().all(|x| (0. ..=1.).contains(x)),
            "shared lighting night/dark/windows invalid"
        );
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightingBytes {
    pub uniform: u64,
    pub dfg: u64,
    pub cloud: u64,
}
impl LightingBytes {
    pub const SOURCE: Self = Self {
        uniform: 128,
        dfg: 1024,
        cloud: 65536,
    };
    pub const fn textures(self) -> u64 {
        self.dfg + self.cloud
    }
    pub const fn total(self) -> u64 {
        self.uniform + self.textures()
    }
}
/// Worst currently prepared family plus group3. Existing family validation still
/// owns its vertex/large-pose bounds; this does not reserve device descriptor heaps.
pub fn validate_limits(l: &wgpu::Limits) -> Result<LightingBytes> {
    ensure!(
        l.max_bind_groups >= 4
            && l.max_bind_groups_plus_vertex_buffers >= 6
            && l.max_bindings_per_bind_group >= 5
            && l.max_uniform_buffers_per_shader_stage >= 4
            && l.max_sampled_textures_per_shader_stage >= 4
            && l.max_samplers_per_shader_stage >= 3
            && l.max_buffers_and_acceleration_structures_per_shader_stage >= 4,
        "shared lighting family aggregate binding limits unsupported"
    );
    ensure!(
        l.max_uniform_buffer_binding_size >= 128
            && l.max_buffer_size >= 128
            && l.max_texture_dimension_2d >= 256
            && l.max_texture_array_layers >= 1
            && l.max_non_sampler_bindings >= 3,
        "shared lighting uniform/texture limits unsupported"
    );
    Ok(LightingBytes::SOURCE)
}
pub fn validate_formats(
    dfg: wgpu::TextureFormatFeatures,
    cloud: wgpu::TextureFormatFeatures,
) -> Result<()> {
    for f in [dfg, cloud] {
        ensure!(
            f.allowed_usages
                .contains(wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST)
                && f.flags
                    .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE),
            "shared lighting RG16F/R8 source filtering unsupported"
        );
    }
    Ok(())
}
pub fn sampler(repeat: bool) -> wgpu::SamplerDescriptor<'static> {
    let wrap = if repeat {
        wgpu::AddressMode::Repeat
    } else {
        wgpu::AddressMode::ClampToEdge
    };
    wgpu::SamplerDescriptor {
        label: Some(if repeat {
            "source cloud repeat-linear"
        } else {
            "source DFG clamp-linear"
        }),
        address_mode_u: wrap,
        address_mode_v: wrap,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        lod_min_clamp: 0.,
        lod_max_clamp: 0.,
        anisotropy_clamp: 1,
        ..Default::default()
    }
}
pub fn layout_entries() -> [wgpu::BindGroupLayoutEntry; 5] {
    let texture = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    let types = [
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: wgpu::BufferSize::new(128),
        },
        texture,
        sampler,
        texture,
        sampler,
    ];
    std::array::from_fn(|i| wgpu::BindGroupLayoutEntry {
        binding: i as u32,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: types[i],
        count: None,
    })
}
pub struct ReadyLighting {
    token: Arc<()>,
    owner: Arc<()>,
    uniform: wgpu::Buffer,
    layout: wgpu::BindGroupLayout,
    bind: wgpu::BindGroup,
    _textures: [wgpu::Texture; 2],
    _samplers: [wgpu::Sampler; 2],
}
impl ReadyLighting {
    pub(super) fn atmosphere_resources(
        &self,
    ) -> (
        &wgpu::Buffer,
        &[wgpu::Texture; 2],
        &[wgpu::Sampler; 2],
        &Arc<()>,
    ) {
        (&self.uniform, &self._textures, &self._samplers, &self.token)
    }
    pub const fn bytes(&self) -> LightingBytes {
        LightingBytes::SOURCE
    }
    pub const fn preparation_upload_bytes(&self) -> u64 {
        LightingBytes::SOURCE.total()
    }
    /// Retained future group3 layout; exposing it does not activate a scene path.
    pub fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }
    pub fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind
    }
    fn owns(&self, owner: &Arc<()>) -> bool {
        Arc::ptr_eq(&self.owner, owner)
    }
}
impl Renderer {
    pub async fn prepare_lighting(&self, initial: &LightingUniform) -> Result<ReadyLighting> {
        initial.validate()?;
        validate_limits(&self.device.limits())?;
        validate_formats(
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Rg16Float),
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::R8Unorm),
        )?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("inactive shared lighting group3"),
                entries: &layout_entries(),
            });
        let uniform = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("retained shared lighting128"),
                contents: initial.bytes(),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let texture = |size: u32, format, data: &[u8], stride: u32, label| {
            let gpu = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &gpu,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: Some(size),
                },
                wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 1,
                },
            );
            gpu
        };
        let dfg = texture(
            16,
            wgpu::TextureFormat::Rg16Float,
            DFG_HALF,
            64,
            "source authored DFG16",
        );
        let cloud = texture(
            256,
            wgpu::TextureFormat::R8Unorm,
            CLOUD_R8,
            256,
            "source retained cloud256",
        );
        let dfg_view = dfg.create_view(&Default::default());
        let cloud_view = cloud.create_view(&Default::default());
        let clamp = self.device.create_sampler(&sampler(false));
        let repeat = self.device.create_sampler(&sampler(true));
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("inactive retained shared lighting"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&dfg_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&clamp),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&cloud_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&repeat),
                },
            ],
        });
        // Obtain both LIFO futures before awaiting either: retain Send on wgpu30.
        let validation = validation.pop();
        let oom = oom.pop();
        let validation = validation.await;
        let oom = oom.await;
        ensure!(
            validation.is_none() && oom.is_none(),
            "shared lighting preparation failed: {validation:?} {oom:?}"
        );
        Ok(ReadyLighting {
            token: Arc::new(()),
            owner: Arc::clone(&self.lighting_owner),
            uniform,
            layout,
            bind,
            _textures: [dfg, cloud],
            _samplers: [clamp, repeat],
        })
    }
    pub fn install_lighting(&mut self, ready: ReadyLighting) -> Result<()> {
        let generation = self.next_source_generation()?;
        ensure!(
            ready.owns(&self.lighting_owner),
            "shared lighting renderer owner mismatch"
        );
        self.shared_lighting = Some(ready);
        self.shared_atmosphere = None;
        self.native_stone = None;
        self.native_display = None;
        self.native_windows = None;
        self.source_generation = generation;
        Ok(())
    }
    pub fn lighting_uniform(&self, input: &LightingUniform) -> Result<()> {
        input.validate()?;
        let ready = self
            .shared_lighting
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("shared lighting not prepared/installed"))?;
        ensure!(
            ready.owns(&self.lighting_owner),
            "shared lighting renderer owner mismatch"
        );
        self.queue.write_buffer(&ready.uniform, 0, input.bytes());
        if self.profiling {
            let mut upload = self.uploads.lock().unwrap();
            upload.0 += input.upload_bytes();
            upload.1 += 1;
        }
        Ok(())
    }
    pub fn retained_lighting_buffer_bytes(&self) -> u64 {
        self.shared_lighting
            .as_ref()
            .map_or(0, |r| r.bytes().uniform)
    }
    pub fn retained_lighting_texture_bytes(&self) -> u64 {
        self.shared_lighting
            .as_ref()
            .map_or(0, |r| r.bytes().textures())
    }
    pub fn retained_lighting_bytes(&self) -> u64 {
        self.shared_lighting
            .as_ref()
            .map_or(0, |r| r.bytes().total())
    }
}
