//! Retained Source asphalt kit. No geometry, support, physics or simulation owner.
crate::antialiasing::visit::fields!(Ready; pipeline; owner,samples=>{owner.samples=samples;});
mod filtering;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod paint_tests;
use anyhow::{Context, Result, ensure};
use std::{sync::Arc, time::Duration};
use wgpu::util::DeviceExt;
pub mod assets;
pub(crate) mod image;
#[derive(Clone, Copy, Debug)]
pub struct Input {
    weather: [f32; 4],
    time: f32,
    street: bool,
    look:bool,
    close_relief:bool,
}
impl Input {
    /// Actual Source unscaled animation phase. The old clock-based constructor
    /// remains compatible for independently qualified callers.
    pub fn with_visual_time(mut self,time:f64)->Result<Self>{ensure!(time.is_finite()&&time>=0.&&(time as f32).is_finite(),"asphalt actual visual phase");self.time=time as f32;Ok(self)}
    pub fn from_source(
        wet: f64,
        cover: f64,
        cleared: f64,
        rain: f64,
        time: f64,
        street: bool,
    ) -> Result<Self> {
        ensure!(
            [wet, cover, cleared, rain]
                .into_iter()
                .all(|v| v.is_finite() && (0. ..=1.).contains(&v))
                && time.is_finite()
                && (0. ..=604800.).contains(&time),
            "asphalt Source weather/clock unavailable or invalid"
        );
        Ok(Self {
            weather: [wet as f32, cover as f32, (1. - cleared) as f32, rain as f32],
            time: time as f32,
            street,look:true,close_relief:true,
        })
    }
    /// Cached Source quality, independent of the actual camera's scan detail.
    pub fn with_ground_controls(mut self,controls:sop_world::ground_quality::Controls)->Self{
        self.look=controls.look;self.close_relief=controls.close_relief;self
    }
    fn bytes(self, eye: [f32; 4]) -> [f32; 12] {
        [
            self.weather[0],
            self.weather[1],
            self.weather[2],
            self.weather[3],
            eye[0],
            eye[1],
            eye[2],
            eye[3],
            self.time,
            f32::from(self.street),
            f32::from(self.look),
            f32::from(self.close_relief),
        ]
    }
}
pub fn shader() -> Result<String> {
    let mut s = crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World)?;
    // Locations 6-9 belong to laying, ground and projected rail data.
    let output = s.find("struct Output").context("paint World output")?;
    let end = output + s[output..].find("};").context("paint World output end")?;
    s.insert_str(end, "@location(10) paint_hold:vec4<f32>,");
    let at = s.find("@fragment").context("asphalt World vertex seam")?;
    // The ground mirror hook (plain: the sky only) precedes the ground code;
    // materials whose group 2 is the ground mirror swap it (source_mirror).
    // Then the relief/sky-view hook every Source ground group 2 carries
    // (ground_relief: bindings 20..22), and the ground's own lighting with
    // Source's LAMP_MIRROR term and the sky view's ambient factor.
    Ok(format!(
        "{}\n{}{}{}{}{}{}{}{}{}{}{}{}",
        &s[..at],
        include_str!("street_lamps/gloss.wgsl"),
        crate::source_mirror::GROUND_PLAIN,
        crate::source_mirror::PLAIN_HIGHLIGHTS,
        crate::ground_relief::WGSL,
        crate::ground_relief::cue_wgsl(),
        crate::source_mirror::ground_light(&s[..at])?,
        crate::surface_sheen::shader()?,
        include_str!("../../../shaders/street_grime.wgsl"),
        include_str!("../../../shaders/wet_ground.wgsl"),
        include_str!("../../../shaders/setts_layout.wgsl"),
        include_str!("../../../shaders/native_asphalt.wgsl"),
        include_str!("../../../shaders/court_paint.wgsl")
    ))
}
pub const GPU_BYTES: u64 = assets::GPU_BYTES + 48;
pub const PREPARATION_BYTES: u64 = 20 * 1024 * 1024;
// The native paint families share fragment, depth bias and vertex layout.
// Select width with first_instance on the original single indexed draw.
// Retain the browser's original zero-based draws and specialized entries.
const COMBINED: bool = !cfg!(target_arch = "wasm32");
const PIPELINES: usize = if COMBINED { 16 } else { 30 };
// Compile each of the nine native shader combinations before its
// depth-only or culling variant. The browser has separate paint entries.
pub(crate) const COMPILE_ORDER: [usize; 16] = [
    0, 1, 6, 8, 10, 4, 5, 14, 12, 2, 3, 7, 9, 11, 15, 13,
];
fn material_slot(family: sop_world::MaterialFamily) -> (usize,u32) {
    use sop_world::MaterialFamily::*;
    let paint = |original, instance| if COMBINED { (6,instance) } else { (original,0) };
    match family {
        AreaAsphalt => (2,0),
        ShelteredAsphalt => (4,0),
        CourtPaint => paint(6,0),
        ZebraPaint => paint(8,1),
        TactileStuds => (if COMBINED {8} else {10},0),
        TactileRibs => (if COMBINED {10} else {12},0),
        LanePaint => paint(14,2),
        ParkingPaint => paint(16,3),
        ArrowPaint => paint(18,4),
        HatchPaint => paint(24,5),
        TaperPaint => paint(26,6),
        CyclePaint => paint(28,7),
        GraniteTread => (if COMBINED {12} else {20},0),
        KerbStone => (if COMBINED {14} else {22},0),
        _ => (0,0),
    }
}
pub(crate) struct Ready {
    owner: Arc<()>,
    shared: Arc<()>,
    samples: u32,
    pipeline: [crate::antialiasing::Pipeline; PIPELINES],
    pub(crate) bind: wgpu::BindGroup,
    pub(crate) layout: wgpu::BindGroupLayout,
    uniform: crate::frame_uniform::FrameUniform<48>,
    _textures: [wgpu::Texture; 2],
    pub(super) paint_setts: Option<wgpu::TextureView>,
}
impl Ready {
    pub(crate) fn frame_buffer(&self) -> &wgpu::Buffer {
        &self.uniform
    }
    pub(crate) fn scan_view(&self) -> wgpu::TextureView {self._textures[0].create_view(&Default::default())}
    pub(crate) fn grit_view(&self) -> wgpu::TextureView {
        self._textures[1].create_view(&Default::default())
    }
    pub(crate) fn check(&self, owner: &Arc<()>, shared: &Arc<()>, samples: u32) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, owner)
                && Arc::ptr_eq(&self.shared, shared)
                && self.samples == samples,
            "asphalt resource owner/sample mismatch"
        );
        Ok(())
    }
    pub(crate) fn upload(&self, queue: &wgpu::Queue, input: Input, mut eye: [f32; 4], viewport_height:u32, from_stairs: bool, stats: &mut crate::diagnostics::DrawStats) {
        eye[3]=viewport_height as f32;
        let mut bytes = input.bytes(eye);
        // Read back by `under_ground`; the look itself is only on or off.
        if from_stairs { bytes[10] += 0.25; }
        self.uniform.upload(queue, bytemuck::cast_slice(&bytes), stats);
    }
    pub(crate) fn bind_for<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        double: bool,
        family: sop_world::MaterialFamily,
    ) -> u32 {
        let (slot, instance) = material_slot(family);
        pass.set_pipeline(&self.pipeline[slot + usize::from(double)]);
        pass.set_bind_group(1, &self.bind, &[]);
        if COMBINED && slot==6 && self.paint_setts.is_none() { instance+8 } else { instance }
    }
}
impl crate::Renderer {
    pub async fn prepare_native_asphalt(
        &mut self,
        source: &assets::Prepared,
        samples: u32,
    ) -> Result<()> {
        let generation = self.next_source_generation()?;
        ensure!(self.native_asphalt.is_none(), "asphalt already prepared");
        self.ensure_ground_mirror().await?;
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("asphalt needs actual shared atmosphere")?;
        let light = self
            .shared_lighting
            .as_ref()
            .context("asphalt shared light")?;
        shared.check(&self.lighting_owner, light.atmosphere_resources().3)?;
        ensure!(
            [1, 2, 4, 8].contains(&samples),
            "asphalt sample count unsupported"
        );
        let limits = self.device.limits();
        ensure!(
            limits.max_texture_dimension_2d >= assets::WIDTH
                && limits.max_bind_groups >= 4
                && limits.max_sampled_textures_per_shader_stage >= 8
                && limits.max_samplers_per_shader_stage >= 4,
            "asphalt resource limits"
        );
        crate::building_plaster_mips::validate_format(
            self.adapter.get_texture_format_features(wgpu::TextureFormat::Rgba8Unorm),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        ensure!(
            GPU_BYTES + assets::SCAN_BYTES as u64 + assets::GRIT_BYTES as u64 + 8
                <= PREPARATION_BYTES,
            "asphalt cold upload/mip overlap"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let scan_picture=self.picture(source.scan(),[assets::WIDTH,assets::WIDTH],true)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let scan = scan_picture.prepare_mips(wgpu::TextureFormat::Rgba8Unorm);
        let grit = image::prepare_image(
            self,
            source.grit(),
            assets::WIDTH,
            assets::WIDTH,
            wgpu::TextureFormat::Rgba8Unorm,
            4,
        );
        let entries = [
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(48),
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 4,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
        ];
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source asphalt scan/grit/frame"),
                entries: &entries,
            });
        let uniform = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("asphalt actual weather clock eye"),
                contents: &[0; 48],
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("asphalt Source repeat linear mip aniso4"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: self.texture_filtering.authored(4),
            ..Default::default()
        });
        let noise = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("asphalt shared noise/GRIT linear repeat"),
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let sv = scan.create_view(&Default::default());
        let gv = grit.create_view(&Default::default());
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained asphalt material"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&sv),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&gv),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&noise),
                },
                // Unused until the sett scan is published. The paint vertex
                // entry disables sampling for asphalt-only renderers.
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&sv),
                },
            ],
        });
        let pl = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("asphalt shared camera/atmosphere"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(self.ground_mirror_layout()?),
                    Some(&shared.layout),
                ],
                immediate_size: 0,
            });
        let code = crate::source_mirror::ground_shader(&shader()?)?;
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source asphalt Lambert scan/weather"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },self.shadow_quality());
        let attrs = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3];
        let court_attrs=wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x2];
        use crate::antialiasing::street_variants;
        let (pipeline, worker) = street_variants::prepare_ordered(self, &COMPILE_ORDER, |slot| {
            let i = if COMBINED {
                match slot { 0..=7 => slot, 8..=11 => slot+2, _ => slot+8 }
            } else { slot };
            let double = i % 2 == 1;
            let kerb=(22..24).contains(&i);let tread=(20..24).contains(&i);let court=i>=6&&!tread;
            let area = i == 2 || i == 3 || court;
            let sheltered = i == 4 || i == 5;
            let paint = court && !(10..14).contains(&i);
            crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some("asphalt unchanged ground HDR/depth"),
                    layout: Some(&pl),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some(if COMBINED && matches!(i,6|7){"vs_paint"}else if tread{"vs_granite_tread"}else if i>=28{"vs_cycle"}else if i>=26{"vs_taper"}else if i>=24{"vs_hatch"}else if i>=18{"vs_arrow"}else if i>=16{"vs_parking_paint"}else if i>=14{"vs_lane_paint"}else if i>=10{"vs_tactile"}else if i>=8{"vs_zebra"}else if court{"vs_court"}else{"vs_main"}),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: 44,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: if court||tread{&court_attrs}else{&attrs},
                        })],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some(if kerb{"fs_kerb_stone"}else if tread{"fs_granite_tread"}else if i>=14{"fs_court"}else if i>=12{"fs_tactile_ribs"}else if i>=10{"fs_tactile_studs"}else if court {"fs_court"}else if sheltered {
                            if double {
                                "fs_asphalt_sheltered_double"
                            } else {
                                "fs_asphalt_sheltered"
                            }
                        } else if double {
                            "fs_asphalt_double"
                        } else {
                            "fs_asphalt"
                        }),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: crate::source_scene::SCENE_FORMAT,
                            // How much of a pixel is paint comes as its alpha.
                            blend: paint.then_some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: if double { None } else { Some(wgpu::Face::Back) },
                        ..Default::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(!area),
                        depth_compare: Some(if area {
                            wgpu::CompareFunction::LessEqual
                        } else {
                            wgpu::CompareFunction::Less
                        }),
                        stencil: Default::default(),
                        bias: if area {
                            wgpu::DepthBiasState {
                                constant: -8,
                                slope_scale: -2.,
                                clamp: 0.,
                            }
                        } else {
                            Default::default()
                        },
                    }),
                    multisample: wgpu::MultisampleState {
                        count: samples,
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: None,
                })
        }, street_variants::pop);
        let submission = self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        crate::gpu_ready::wait(&self.device, &self.queue, submission, &self.device_loss, &self.lighting_owner, Duration::from_secs(30), "bounded native_asphalt resource preparation").await?;
        let validation = validation.await;
        let oom = oom.await;
        for errors in worker { errors.await?; }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "asphalt prepare {validation:?} {oom:?}"
        );
        self.native_asphalt = Some(Ready {
            owner: self.lighting_owner.clone(),
            shared: shared.token.clone(),
            samples,
            pipeline,
            bind,layout,
            uniform: uniform.into(),
            _textures: [scan, grit],
            paint_setts: None,
        });
        self.source_generation = generation;
        Ok(())
    }
    pub fn native_asphalt_ready(&self) -> bool {
        self.native_asphalt.is_some()
    }
    pub fn retained_native_asphalt_gpu_bytes(&self) -> u64 {
        self.retained_native_asphalt_texture_bytes()+self.retained_native_asphalt_uniform_bytes()
    }
    pub(crate) fn retained_native_asphalt_uniform_bytes(&self) -> u64 {
        self.native_asphalt.as_ref().map_or(0, |ready| ready.uniform.size())
    }
    pub(crate) fn retained_native_asphalt_texture_bytes(&self) -> u64 {
        self.native_asphalt.as_ref().map_or(0, |r|crate::texture_resolution::rgba_texture_bytes(&r._textures[0])+crate::texture_resolution::rgba_texture_bytes(&r._textures[1])/2)
    }
    pub fn world_asphalt_chunks(&self) -> usize {
        self.pages
            .values()
            .filter(|p| p.ready)
            .flat_map(|p| &p.chunks)
            .filter(|c| {
                matches!(
                    c.material,
                    sop_world::MaterialFamily::Asphalt
                        | sop_world::MaterialFamily::AreaAsphalt
                        | sop_world::MaterialFamily::ShelteredAsphalt
                )
            })
            .count()
    }
}

#[cfg(test)]
mod material_control_tests{
    #[test]
    fn actual_road_packet_keeps_weather_phase_view_and_allocation_size(){
        use super::*;
        assert_eq!(std::mem::size_of::<Input>(),24);
        let input=Input::from_source(0.6,0.2,0.3,0.4,42.,true).unwrap();
        let before=input.bytes([1.,2.,3.,1.]);
        for look in [false,true]{for close_relief in [false,true]{
            let after=input.with_ground_controls(sop_world::ground_quality::Controls{look,close_relief,..Default::default()}).bytes([1.,2.,3.,1.]);
            assert_eq!(&after[..10],&before[..10]);assert_eq!(after[10],f32::from(look));assert_eq!(after[11],f32::from(close_relief));
        }}
    }
}
#[cfg(test)]mod tests{
 #[test]fn actual_viewport_reaches_unchanged_shared_frame_slot(){
  let input=super::Input::from_source(0.,0.,0.,0.,0.,true).unwrap();
  let bytes=input.bytes([1.,2.,3.,640.]);assert_eq!(&bytes[4..8],&[1.,2.,3.,640.]);assert_eq!(bytes.len(),12);
 }
}
