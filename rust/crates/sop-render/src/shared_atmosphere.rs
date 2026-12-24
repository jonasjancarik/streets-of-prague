//! Retained source fog/dome resources; only the explicit atmosphere profile uses them.
use crate::{
    CameraUniform, Renderer,
    atmosphere::SourceSkyFrame,
    sky_admission::CanonicalSkyTextures,
    sky_composition::SkyRay,
    sky_textures::{BANK_HEIGHT, BANK_WIDTH, NOISE_R8},
    source_scene::{SourceExtent, SourceFramePacket},
};
use anyhow::{Context, Result, ensure};
use std::sync::Arc;
use wgpu::util::DeviceExt;
pub const ATMOSPHERE_BUFFER_BYTES: u64 = 304 + crate::street_lamps::UNIFORM_BYTES+480+crate::lamp_shadows::GPU_BUFFER_BYTES;
pub const ATMOSPHERE_TEXTURE_BYTES: u64 = 17_839_936 + crate::street_lamps::MAP_BYTES+crate::sun_shadows::TEXTURE_BYTES+4+crate::lamp_shadows::close::DISABLED_BYTES;
/// Actual host camera matrices/physical viewport. Current source draw admission
/// requires a centered Core perspective camera, not the pure off-axis ray oracle.
#[derive(Clone, Copy, Debug)]
pub struct AtmosphereView {
    camera: CameraUniform,
    extent: SourceExtent,
    inverse_projection: [[f32; 4]; 4],
    rotation: [[f32; 4]; 3],
}
impl AtmosphereView {
    pub fn new(
        camera: CameraUniform,
        inverse_projection: [[f64; 4]; 4],
        camera_world: [[f64; 4]; 4],
        extent: SourceExtent,
    ) -> Result<Self> {
        ensure!(
            camera
                .view_projection
                .into_iter()
                .flatten()
                .chain(camera.eye)
                .all(f32::is_finite)
                && camera.eye[3] == 1.,
            "atmosphere camera80 invalid"
        );
        ensure!(
            inverse_projection[3][0] == 0. && inverse_projection[3][1] == 0.,
            "atmosphere draw currently requires centered Core projection"
        );
        let size = [extent.width(), extent.height()];
        let center = [f64::from(size[0]) * 0.5, f64::from(size[1]) * 0.5];
        SkyRay::perspective(inverse_projection, camera_world, center, size)?;
        for i in 0..3 {
            ensure!(
                (f64::from(camera.eye[i]) - camera_world[3][i]).abs()
                    <= 2. * f64::from(f32::EPSILON) * f64::from(camera.eye[i]).abs().max(1.),
                "atmosphere camera eye/world matrix mismatch"
            );
        }
        // The actual perspective far plane bounds the equal-edge no-fog sentinel.
        let far_w = inverse_projection[2][3] + inverse_projection[3][3];
        let far = -inverse_projection[3][2] / far_w;
        ensure!(
            far_w > 0. && far.is_finite() && far > 0. && far < 100000.,
            "atmosphere requires actual finite far plane below100000"
        );
        for i in 0..3 {
            ensure!(
                (f64::from(camera.view_projection[i][3]) + camera_world[2][i]).abs() < 4e-6,
                "atmosphere clip.w must retain source view-depth scale"
            );
        }
        // Check actual projection/rotation against the supplied Camera80. There
        // is no derived FOV/aspect/near policy and no large-world subtraction.
        for ndc in [[0., 0.], [-0.8, -0.8], [0.8, 0.8], [-0.8, 0.8], [0.8, -0.8]] {
            let sample = [
                (ndc[0] + 1.) * 0.5 * f64::from(size[0]),
                (1. - ndc[1]) * 0.5 * f64::from(size[1]),
            ];
            let d = SkyRay::perspective(inverse_projection, camera_world, sample, size)?.direction;
            let clip: [f64; 4] = std::array::from_fn(|r| {
                (0..3)
                    .map(|c| f64::from(camera.view_projection[c][r]) * d[c])
                    .sum()
            });
            ensure!(
                clip[3] > 0.
                    && (clip[0] / clip[3] - ndc[0]).abs() < 2e-5
                    && (clip[1] / clip[3] - ndc[1]).abs() < 2e-5,
                "atmosphere inverse projection/rotation disagrees with camera80"
            );
        }
        let inverse_projection = inverse_projection.map(|c| c.map(|x| x as f32));
        let rotation = std::array::from_fn(|i| {
            [
                camera_world[i][0] as f32,
                camera_world[i][1] as f32,
                camera_world[i][2] as f32,
                0.,
            ]
        });
        ensure!(
            inverse_projection
                .into_iter()
                .chain(rotation)
                .flatten()
                .all(f32::is_finite),
            "atmosphere camera conversion overflowed"
        );
        Ok(Self {
            camera,
            extent,
            inverse_projection,
            rotation,
        })
    }
    pub fn extent(&self) -> SourceExtent {
        self.extent
    }
    pub fn camera(&self) -> &CameraUniform {
        &self.camera
    }
    pub fn check_camera(&self, camera: &CameraUniform, extent: SourceExtent) -> Result<()> {
        ensure!(
            extent == self.extent && bytemuck::bytes_of(camera) == bytemuck::bytes_of(&self.camera),
            "atmosphere packet/draw camera80 or physical extent mismatch"
        );
        Ok(())
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct AtmosphereUniform {
    // CUTAWAY xyzw occupies zenith/horizon/lit/base.w; DIG xyzw occupies
    // disc/glow/dusk/fog_color.w. Every colour consumer reads RGB only. Keep
    // this304B ABI and the default zero values; no new binding/upload owner.
    zenith: [f32; 4],
    horizon: [f32; 4],
    lit: [f32; 4],
    base: [f32; 4],
    disc: [f32; 4],
    glow: [f32; 4],
    dusk: [f32; 4],
    sun: [f32; 4],
    shade: [f32; 4],
    air: [f32; 4],
    fog_color: [f32; 4],
    fog_control: [f32; 4],
    inverse_projection: [[f32; 4]; 4],
    rotation: [[f32; 4]; 3],
}
impl AtmosphereUniform {
    pub fn from_sky_frame(frame: &SourceSkyFrame, view: AtmosphereView) -> Result<Self> {
        let d = frame.atmosphere.dome;
        let fog = frame.atmosphere.fog;
        fog.factor(0.)?;
        ensure!(
            [
                d.zenith,
                d.horizon,
                d.cloud_lit,
                d.cloud_base,
                d.disc,
                d.glow,
                d.dusk,
                fog.color
            ]
            .into_iter()
            .flatten()
            .all(|x| x.is_finite() && (0. ..=65504.).contains(&x)),
            "atmosphere HDR colors outside supported HalfFloat range"
        );
        ensure!(
            d.sun
                .into_iter()
                .chain(d.shade)
                .chain(d.air)
                .all(f64::is_finite)
                && d.air.into_iter().all(|x| (0. ..=1.).contains(&x))
                && d.sun[3] > -1.
                && d.sun[3] < 1.
                && (d.sun[0] != 0. || d.sun[2] != 0.),
            "atmosphere dome vectors invalid/degenerate"
        );
        let rgb = |v: [f64; 3]| [v[0] as f32, v[1] as f32, v[2] as f32, 0.];
        let value = Self {
            zenith: rgb(d.zenith),
            horizon: rgb(d.horizon),
            lit: rgb(d.cloud_lit),
            base: rgb(d.cloud_base),
            disc: rgb(d.disc),
            glow: rgb(d.glow),
            dusk: rgb(d.dusk),
            sun: d.sun.map(|x| x as f32),
            shade: d.shade.map(|x| x as f32),
            air: d.air.map(|x| x as f32),
            fog_color: rgb(fog.color),
            fog_control: [
                fog.near as f32,
                fog.far as f32,
                f32::from(fog.enabled),
                f32::from(frame.atmosphere.show_dome),
            ],
            inverse_projection: view.inverse_projection,
            rotation: view.rotation,
        };
        ensure!(
            bytemuck::cast_slice::<Self, f32>(std::slice::from_ref(&value))
                .iter()
                .all(|x| x.is_finite()),
            "atmosphere uniform conversion overflow"
        );
        ensure!(
            !fog.enabled || value.fog_control[1] > value.fog_control[0],
            "atmosphere fog edges collapsed in f32"
        );
        Ok(value)
    }
    pub fn bytes(&self) -> &[u8] {
        bytemuck::bytes_of(self)
    }
    pub fn show_dome(&self) -> bool {
        self.fog_control[3] == 1.
    }
    pub fn with_cutaway(mut self,p:sop_core::source_cutaway::Picture)->Result<Self>{
        ensure!(p.valid(),"actual Source CUTAWAY/DIG picture");
        [self.zenith[3],self.horizon[3],self.lit[3],self.base[3]]=p.cut;
        [self.disc[3],self.glow[3],self.dusk[3],self.fog_color[3]]=p.dig;
        Ok(self)
    }
    pub fn cutaway(&self)->sop_core::source_cutaway::Picture{sop_core::source_cutaway::Picture{
        cut:[self.zenith[3],self.horizon[3],self.lit[3],self.base[3]],
        dig:[self.disc[3],self.glow[3],self.dusk[3],self.fog_color[3]],
    }}
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AtmosphereBytes {
    pub uniform: u64,
    pub bank: u64,
    pub noise: u64,
    pub lamps:u64,
    pub sun_shadows:u64,
    pub lamp_close:u64,
}
impl AtmosphereBytes {
    pub const SOURCE: Self = Self {
        uniform: 304 + crate::street_lamps::UNIFORM_BYTES+480+crate::lamp_shadows::GPU_BUFFER_BYTES,
        bank: 17_774_400,
        noise: 65_536,lamps:crate::street_lamps::MAP_BYTES,sun_shadows:crate::sun_shadows::TEXTURE_BYTES+4,lamp_close:crate::lamp_shadows::close::DISABLED_BYTES,
    };
    pub const fn textures(self) -> u64 {
        self.bank + self.noise+self.lamps+self.sun_shadows+self.lamp_close
    }
    pub const fn total(self) -> u64 {
        self.uniform + self.textures()
    }
}
pub fn validate_limits(l: &wgpu::Limits) -> Result<AtmosphereBytes> {
    crate::shared_lighting::validate_limits(l)?;
    ensure!(
        l.max_texture_dimension_2d >= BANK_WIDTH
            && l.max_bindings_per_bind_group >= 19
            && l.max_uniform_buffers_per_shader_stage >= 7
            && l.max_sampled_textures_per_shader_stage >= 15
            && l.max_samplers_per_shader_stage >= 10
            && l.max_buffers_and_acceleration_structures_per_shader_stage >= 7
            && l.max_non_sampler_bindings >= 15
            && l.max_uniform_buffer_binding_size >= crate::street_lamps::UNIFORM_BYTES
            && l.max_buffer_size >= 304,
        "source atmosphere family aggregate limits unsupported (bank needs2760)"
    );
    Ok(AtmosphereBytes::SOURCE)
}
pub fn validate_formats(
    bank: wgpu::TextureFormatFeatures,
    noise: wgpu::TextureFormatFeatures,
) -> Result<()> {
    for f in [bank, noise] {
        ensure!(
            f.allowed_usages
                .contains(wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST)
                && f.flags
                    .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE),
            "source atmosphere RGBA8/R8 copy/filter unsupported"
        );
    }
    Ok(())
}
pub fn layout_entries() -> [wgpu::BindGroupLayoutEntry; 19] {
    let old = crate::shared_lighting::layout_entries();
    std::array::from_fn(|i| {
        if i==18 {wgpu::BindGroupLayoutEntry{binding:18,visibility:wgpu::ShaderStages::VERTEX_FRAGMENT,count:None,ty:wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)}}else if i==17 {wgpu::BindGroupLayoutEntry{binding:17,visibility:wgpu::ShaderStages::VERTEX_FRAGMENT,count:None,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Depth,view_dimension:wgpu::TextureViewDimension::D2,multisampled:false}}}else if i>=15 {wgpu::BindGroupLayoutEntry{binding:i as u32,visibility:wgpu::ShaderStages::VERTEX_FRAGMENT,count:None,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false}}}else if i>=12 {wgpu::BindGroupLayoutEntry{binding:i as u32,visibility:if i==12{wgpu::ShaderStages::VERTEX_FRAGMENT}else{wgpu::ShaderStages::FRAGMENT},count:None,ty:match i{12=>wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:wgpu::BufferSize::new(80)},13=>wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Depth,view_dimension:wgpu::TextureViewDimension::D2,multisampled:false},_=>wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)}}}else if i >= 8 {
            wgpu::BindGroupLayoutEntry { binding:i as u32,visibility:wgpu::ShaderStages::VERTEX_FRAGMENT,count:None,ty:match i {8=>wgpu::BindingType::Buffer {ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:wgpu::BufferSize::new(crate::street_lamps::UNIFORM_BYTES)},11=>wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),_=>wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2,multisampled:false}} }
        } else if i < 5 {
            old[i]
        } else {
            wgpu::BindGroupLayoutEntry {
                binding: i as u32,
                visibility: wgpu::ShaderStages::FRAGMENT,
                count: None,
                ty: if i == 5 {
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(304),
                    }
                } else {
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    }
                },
            }
        }
    })
}
pub fn layout_entries_portable()->[wgpu::BindGroupLayoutEntry;20]{
    let old=layout_entries();
    std::array::from_fn(|i|if i<19{old[i]}else{wgpu::BindGroupLayoutEntry{
        binding:19,visibility:wgpu::ShaderStages::FRAGMENT,
        count:None,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Depth,
            view_dimension:wgpu::TextureViewDimension::D2,multisampled:false}}})
}
/// GLES mosaic reads every ordinary ground input except the sky cloud bank.
/// Preserve binding numbers, raw/comparison view identity and all other stages.
pub(crate) fn tram_layout_entries_portable()->[wgpu::BindGroupLayoutEntry;19]{
    let entries=layout_entries_portable();
    std::array::from_fn(|i|entries[if i<6{i}else{i+1}])
}
pub struct ReadyAtmosphere {
    owner: Arc<()>,
    light: Arc<()>,
    pub(super) token: Arc<()>,
    pub(super) uniform: wgpu::Buffer,
    pub(super) layout: wgpu::BindGroupLayout,
    pub(super) bind: wgpu::BindGroup,
    pub(crate) tram_layout:Option<wgpu::BindGroupLayout>,
    pub(crate) tram_bind:Option<wgpu::BindGroup>,
    pub(crate) shadow_bind:wgpu::BindGroup,
    pub(crate) _textures: [wgpu::Texture; 2],
    pub(crate) lamps:crate::street_lamps::Maps,
    pub(crate) sun_shadows:crate::sun_shadows::Maps,
    pub(crate) _point_sampler: Option<wgpu::Sampler>,
}
impl ReadyAtmosphere {
    pub fn bytes(&self) -> AtmosphereBytes {
        AtmosphereBytes { lamp_close:u64::from(self.lamps.close.texture.width())*u64::from(self.lamps.close.texture.height())*4,sun_shadows:self.sun_shadows.size as u64*self.sun_shadows.size as u64*4+4,
            lamps:self.lamps.textures.iter().map(|t|u64::from(t.width())*u64::from(t.height())*8).sum(),bank:u64::from(self._textures[0].width())*u64::from(self._textures[0].height())*4,..AtmosphereBytes::SOURCE }
    }
    pub fn preparation_upload_bytes(&self) -> u64 {
        self.bytes().total()
    }
    pub(super) fn check(&self, owner: &Arc<()>, light: &Arc<()>) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, owner) && Arc::ptr_eq(&self.light, light),
            "atmosphere renderer/installed-light owner mismatch"
        );
        Ok(())
    }
}
impl Renderer {
    pub async fn prepare_atmosphere(
        &self,
        canonical: &CanonicalSkyTextures,
        initial: &SourceFramePacket,
    ) -> Result<ReadyAtmosphere> {
        let initial = initial
            .atmospheric()
            .context("atmosphere preparation requires coherent sky frame packet")?;
        validate_limits(&self.device.limits())?;
        let raw_alias=crate::shadow_quality::portable::needed(&self.device);
        if raw_alias{crate::shadow_quality::portable::limits(&self.device.limits())?;}
        validate_formats(
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Rgba8Unorm),
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::R8Unorm),
        )?;
        let light = self
            .shared_lighting
            .as_ref()
            .context("prepare/install source lighting before atmosphere")?;
        let (_, _, _, light_token) = light.atmosphere_resources();
        let bank_picture=self.picture(canonical.bank_rgba(),[BANK_WIDTH,BANK_HEIGHT],false)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let entries=layout_entries_portable();
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("source lighting+fog+dome retained group3"),
                entries: &entries[..if raw_alias{20}else{19}],
            });
        let tram_layout=raw_alias.then(||self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{
            label:Some("Source GLES mosaic G3 without unused cloud bank"),entries:&tram_layout_entries_portable(),
        }));
        let uniform = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("source atmosphere304"),
                contents: initial.uniform.bytes(),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let texture = |label, width, height, format, bytes: &[u8], row| {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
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
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            texture
        };
        let bank = bank_picture.prepare_base(wgpu::TextureFormat::Rgba8Unorm);
        let noise = texture(
            "source NOISE lattice",
            256,
            256,
            wgpu::TextureFormat::R8Unorm,
            NOISE_R8,
            256,
        );
        let lamps=crate::street_lamps::Maps::new(self)?;
        let sun_shadows=crate::sun_shadows::Maps::new(self)?;
        // Only GLES needs another sampler object; Native/WebGPU alias the existing
        // comparison sampler in the otherwise unused additive binding.
        let point_sampler=crate::portable_depth::is_gl(&self.device).then(|| self.device.create_sampler(&wgpu::SamplerDescriptor {
            label:Some("Source posed-lamp exact texel comparison (GLES)"),
            mag_filter:wgpu::FilterMode::Nearest,min_filter:wgpu::FilterMode::Nearest,
            compare:Some(wgpu::CompareFunction::LessEqual),..Default::default()
        }));
        let sun_view=sun_shadows.texture.create_view(&Default::default());
        let close_view=lamps.close.texture.create_view(&Default::default());
        let fallback_view=sun_shadows.fallback.create_view(&Default::default());
        let bind=shadow_bind(self,&layout,&uniform,&bank,&noise,&lamps,&sun_shadows,&lamps.textures,point_sampler.as_ref(),&sun_view,&close_view,None,None,false)?;
        let shadow_bind=shadow_bind(self,&layout,&uniform,&bank,&noise,&lamps,&sun_shadows,&lamps.textures,point_sampler.as_ref(),&fallback_view,&fallback_view,None,None,false)?;
        let tram_bind=tram_layout.as_ref().map(|layout|self::shadow_bind(self,layout,&uniform,&bank,&noise,&lamps,&sun_shadows,&lamps.textures,point_sampler.as_ref(),&sun_view,&close_view,None,None,true)).transpose()?;
        let validation = validation.pop();
        let oom = oom.pop();
        let validation = validation.await;
        let oom = oom.await;
        ensure!(
            validation.is_none() && oom.is_none(),
            "atmosphere resource preparation failed: {validation:?} {oom:?}"
        );
        Ok(ReadyAtmosphere {
            owner: Arc::clone(&self.lighting_owner),
            light: Arc::clone(light_token),
            token: Arc::new(()),
            uniform,
            layout,
            bind,shadow_bind,tram_layout,tram_bind,
            _textures: [bank, noise],lamps,sun_shadows,_point_sampler:point_sampler,
        })
    }
    pub fn shadow_close_texture_bytes(&self)->Option<u64>{self.shared_atmosphere.as_ref().map(|a|{let s=a.lamps.close.texture.size();u64::from(s.width)*u64::from(s.height)*u64::from(s.depth_or_array_layers)*4})}
    pub fn shadow_map_sizes(&self)->Option<[u32;2]>{self.shared_atmosphere.as_ref().map(|a|[a.sun_shadows.size,a.lamps.size])}
    pub fn install_atmosphere(&mut self, ready: ReadyAtmosphere) -> Result<()> {
        let generation = self.next_source_generation()?;
        let light = self
            .shared_lighting
            .as_ref()
            .context("source lighting not installed")?;
        ready.check(&self.lighting_owner, light.atmosphere_resources().3)?;
        let resources=self.shadow_resources();
        ensure!(ready.sun_shadows.size==resources.sun_size()&&ready.lamps.size==resources.lamp_size()
            &&ready.bytes().lamps==resources.lamp_texture_bytes()&&ready.bytes().lamp_close==resources.close_texture_bytes(),"prepared atmosphere shadow descriptor changed before install");
        self.native_stone = None;
        self.native_display = None;
        self.native_windows = None;
        self.street_lamps=None;
        self.shared_atmosphere = Some(ready);
        self.source_generation = generation;
        Ok(())
    }
    pub fn retained_atmosphere_buffer_bytes(&self) -> u64 {
        self.shared_atmosphere
            .as_ref()
            .map_or(0, |x| x.bytes().uniform)
    }
    pub fn retained_atmosphere_texture_bytes(&self) -> u64 {
        self.shared_atmosphere
            .as_ref()
            .map_or(0, |x| x.bytes().textures())
    }
    pub fn retained_atmosphere_bytes(&self) -> u64 {
        self.shared_atmosphere
            .as_ref()
            .map_or(0, |x| x.bytes().total())
    }
}

#[allow(clippy::too_many_arguments,reason="One exact group3 resource/layout declaration shared by cold and staged preparation")]
pub(crate) fn shadow_bind(r:&Renderer,layout:&wgpu::BindGroupLayout,uniform:&wgpu::Buffer,
 bank:&wgpu::Texture,noise:&wgpu::Texture,lamps:&crate::street_lamps::Maps,sun_shadows:&crate::sun_shadows::Maps,
 lamp_textures:&[wgpu::Texture;4],point_sampler:Option<&wgpu::Sampler>,sun_view:&wgpu::TextureView,close_view:&wgpu::TextureView,lamp_uniform:Option<&wgpu::Buffer>,sun_uniform:Option<&wgpu::Buffer>,tram:bool)->Result<wgpu::BindGroup>{
 let light=r.shared_lighting.as_ref().context("Source lighting owner absent")?;
 let (light_buffer,light_textures,samplers,_)=light.atmosphere_resources();
 let views=[light_textures[0].create_view(&Default::default()),light_textures[1].create_view(&Default::default()),bank.create_view(&Default::default()),noise.create_view(&Default::default())];
 let lamp_views=lamp_textures.each_ref().map(|t|t.create_view(&Default::default()));
 let entries=[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: light_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&samplers[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&views[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&samplers[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&views[2]),
                },
                wgpu::BindGroupEntry {binding:7,resource:wgpu::BindingResource::TextureView(&views[3])},
                wgpu::BindGroupEntry {binding:8,resource:lamp_uniform.unwrap_or(&lamps.uniform).as_entire_binding()},
                wgpu::BindGroupEntry {binding:9,resource:wgpu::BindingResource::TextureView(&lamp_views[0])},
                wgpu::BindGroupEntry {binding:10,resource:wgpu::BindingResource::TextureView(&lamp_views[1])},
                wgpu::BindGroupEntry {binding:11,resource:wgpu::BindingResource::Sampler(&lamps.sampler)},
                wgpu::BindGroupEntry {binding:15,resource:wgpu::BindingResource::TextureView(&lamp_views[2])},
                wgpu::BindGroupEntry {binding:16,resource:wgpu::BindingResource::TextureView(&lamp_views[3])},
                wgpu::BindGroupEntry{binding:12,resource:sun_uniform.unwrap_or(&sun_shadows.uniform).as_entire_binding()},
                wgpu::BindGroupEntry{binding:13,resource:wgpu::BindingResource::TextureView(sun_view)},
                wgpu::BindGroupEntry{binding:14,resource:wgpu::BindingResource::Sampler(&sun_shadows.sampler)},
                wgpu::BindGroupEntry{binding:17,resource:wgpu::BindingResource::TextureView(close_view)},
                wgpu::BindGroupEntry{binding:18,resource:wgpu::BindingResource::Sampler(point_sampler.unwrap_or(&sun_shadows.sampler))},
                // The raw and comparison bindings ALWAYS reference this SAME
                // accepted/candidate/fallback/private-probe view.
                wgpu::BindGroupEntry{binding:19,resource:wgpu::BindingResource::TextureView(sun_view)},
            ];
 // The reduced bind is made from these SAME accepted/candidate views. Ground
 // never joins MIRROR/probe/caster passes, so their normal/private G3 stays full.
 let reduced:[wgpu::BindGroupEntry<'_>;19]=std::array::from_fn(|i|entries[if i<6{i}else{i+1}].clone());
 ensure!(!tram||crate::shadow_quality::portable::needed(&r.device),"Source reduced mosaic bind is GLES-only");
 Ok(r.device.create_bind_group(&wgpu::BindGroupDescriptor{
     label:Some("source complete atmosphere group3 with Source lamps"),layout,
     entries:if tram{&reduced}else{&entries[..if crate::shadow_quality::portable::needed(&r.device){20}else{19}]},
 }))
}

#[cfg(test)]
mod cutaway_tests{
    use super::*;
    #[test]
    fn source_cutaway_reuses_only_eight_colour_alpha_lanes(){
        let before:AtmosphereUniform=bytemuck::Zeroable::zeroed();
        let p=sop_core::source_cutaway::Picture{cut:[12.,4.5,-8.,9.],dig:[12.,-8.,9.,0.]};
        let after=before.with_cutaway(p).unwrap();assert_eq!(after.cutaway(),p);
        assert_eq!(std::mem::size_of::<AtmosphereUniform>(),304);
        let a:&[f32]=bytemuck::cast_slice(std::slice::from_ref(&before));let b:&[f32]=bytemuck::cast_slice(std::slice::from_ref(&after));
        for i in 0..a.len(){if ![3,7,11,15,19,23,27,43].contains(&i){assert_eq!(a[i].to_bits(),b[i].to_bits(),"colour/camera/light lane {i}");}}
        assert!(before.with_cutaway(sop_core::source_cutaway::Picture{cut:[f32::NAN;4],..p}).is_err());
    }
}
