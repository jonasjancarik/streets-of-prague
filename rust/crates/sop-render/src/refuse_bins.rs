//! Actual moving240L Source bins; no mapped OSM identity, rigid actor or texture.
crate::antialiasing::visit::fields!(ReadyBins; pipeline; owner,samples=>{owner.samples=samples;});
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
};
use anyhow::{Context, Result, ensure};
use sop_world::models::{ModelIdentity, refuse_bins::PreparedRefuseBins};
use std::{mem::size_of, sync::Arc};
use wgpu::util::DeviceExt;
pub const CAPACITY: usize = sop_core::refuse::BIN_DRAWS;
pub const GPU_BYTES: u64 = 32 * 1024;
pub const PICTURE_GPU_BYTES: u64 = 96 * 1024 * 1024;
pub const CPU_PREPARATION_BYTES: usize = 256 * 1024;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub id: u64,
    pub model: [[f64; 4]; 4],
    pub colour: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Packed {
    model: [[f32; 4]; 4],
    colour: [f32; 4],
}
const _: () = assert!(size_of::<Packed>() == 80);
#[derive(Clone, Copy, Default, serde::Serialize)]
pub struct Status {
    pub visible: usize,
    pub street: bool,
    pub buffers: u64,
    pub sequence: u64,
}
struct Frame {
    rows: [Packed; CAPACITY],
    input: [Option<Instance>; CAPACITY],
    options: [f32; 4],
    status: Status,
}
impl Frame {
    fn new() -> Self {
        Self {
            rows: [bytemuck::Zeroable::zeroed(); CAPACITY],
            input: [None; CAPACITY],
            options: [-1.; 4],
            status: Default::default(),
        }
    }
    fn prepare(&mut self, input: &[Instance], street: bool, wear: f32) -> Result<bool> {
        ensure!(
            input.len() <= CAPACITY && wear.is_finite() && (0. ..=1.).contains(&wear),
            "actual Refuse draw/wear bound"
        );
        for (i, row) in input.iter().enumerate() {
            ensure!(
                row.model
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && (*v as f32).is_finite())
                    && row
                        .colour
                        .into_iter()
                        .all(|v| v.is_finite() && (0. ..=1.).contains(&v)),
                "actual Refuse finite bin pose/colour"
            );
            ensure!(
                input[..i].iter().all(|old| old.id != row.id),
                "duplicate logical Refuse bin"
            );
        }
        let options = [wear, f32::from(street), 0., 0.];
        if self.status.visible == input.len()
            && self.options == options
            && self.input[..input.len()]
                .iter()
                .zip(input)
                .all(|(old, next)| old.as_ref() == Some(next))
        {
            return Ok(false);
        }
        ensure!(
            self.status.sequence < u64::MAX,
            "Refuse bin picture sequence"
        );
        self.input.fill(None);
        for (i, row) in input.iter().enumerate() {
            self.rows[i] = Packed {
                model: row.model.map(|c| c.map(|v| v as f32)),
                colour: row.colour,
            };
            self.input[i] = Some(*row);
        }
        self.options = options;
        self.status.visible = input.len();
        self.status.street = street;
        self.status.sequence += 1;
        Ok(true)
    }
}
pub struct ReadyBins {
    asset: ModelIdentity,
    renderer: Arc<()>,
    scene: Arc<()>,
    lighting: Arc<()>,
    generation: u64,
    samples: u32,
    vertices: wgpu::Buffer,
    poses: wgpu::Buffer,
    options: wgpu::Buffer,
    bind: wgpu::BindGroup,
    empty: wgpu::BindGroup,
    pipeline: crate::sun_shadows::Pipeline,
    frame: Frame,
}
impl ReadyBins {
    fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        let scene = r
            .source_scene
            .as_ref()
            .context("Refuse Source scene absent")?;
        r.check_source_owner(scene)?;
        let lighting = r
            .shared_lighting
            .as_ref()
            .context("Refuse shared light absent")?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner)
                && self.generation == r.source_generation
                && Arc::ptr_eq(&self.scene, scene.city_token())
                && scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost
                && scene.sample_count() == self.samples
                && Arc::ptr_eq(&self.lighting, lighting.atmosphere_resources().3),
            "Refuse actual device/scene/light owner"
        );
        Ok(())
    }
    pub fn buffer_bytes(&self) -> u64 {
        self.vertices.size() + self.poses.size() + self.options.size()
    }
    pub fn retained_cpu_bytes(&self) -> usize {
        size_of::<Self>()
    }
    pub(crate) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        shadow: bool,
    ) {
        if self.frame.status.visible == 0 {
            return;
        }
        pass.set_pipeline(if shadow {
            crate::sun_shadows::Pipeline::depth_ref(&self.pipeline)
        } else {
            &self.pipeline
        });
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_bind_group(2, &self.empty, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.draw(
            0..sop_world::models::refuse_bins::VERTICES as u32,
            0..self.frame.status.visible as u32,
        );
        stats.actor_draws += 1;
        stats.refuse_bin_draws += 1;
        stats.refuse_bin_instances += self.frame.status.visible as u64;
        stats.triangles +=
            (sop_world::models::refuse_bins::VERTICES / 3 * self.frame.status.visible) as u64;
    }
}
pub fn buffer_bytes() -> u64 {
    (sop_world::models::refuse_bins::VERTICES * sop_world::models::refuse_bins::STRIDE
        + CAPACITY * size_of::<Packed>()
        + 16) as u64
}
pub fn shader() -> String {
    let fog = include_str!("formed_sedan/atmosphere.wgsl").replace("formed_fog", "bins_fog");
    format!(
        "{}\n{}\n{}\n{}\n{fog}",
        crate::sun_shadows::WGSL,
        crate::material_closure::WGSL,
        crate::light_models::WGSL,
        include_str!("refuse_bins.wgsl").replace("return mix(c,vec3(.27,.24,.195),d*.3*.5);","return mix(c0,(mix(c,vec3(.27,.24,.195),d*.3*.5)),select(1.,0.,light.sun.w>.5));")
    )
}
/// Actual new pair plus its bin buffers. Shared lighting/noise/fog resources
/// stay in their existing owner, and are not charged a second time here.
pub fn picture_gpu_bytes(roles:[&sop_world::models::avatar::PreparedAvatar;2],limits:&wgpu::Limits)->Result<crate::avatar::AvatarGpuBytes>{
    ensure!(roles[0].source.choice.index()==10&&roles[1].source.choice.index()==12,"actual Source dustman role/order");
    let mut total=crate::avatar::AvatarGpuBytes{buffers:buffer_bytes(),textures:0};
    for role in roles {let bytes=crate::avatar::city::medical_people_gpu_bytes(role,limits,sop_core::refuse::FIGURES)?;total.buffers+=bytes.buffers;total.textures+=bytes.textures;}
    ensure!(total.total()<=PICTURE_GPU_BYTES,"Refuse complete actual picture family");Ok(total)
}
impl Renderer {
    pub fn refuse_bins_queue_bytes(&self)->u64{(CAPACITY*size_of::<Packed>())as u64}
    /// Performed before any new family resource is allocated. A complete
    /// sequential role payload is a conservative upload overlap ceiling.
    pub fn preflight_refuse_pictures(&self,roles:[&sop_world::models::avatar::PreparedAvatar;2])->Result<crate::avatar::AvatarGpuBytes>{
        let limits=self.device.limits();let bytes=picture_gpu_bytes(roles,&limits)?;
        let retained=self.refuse_people_status().map_or(0,|p|p.buffers+p.textures)+self.retained_refuse_bin_buffer_bytes();
        let upload=crate::avatar::city::medical_people_gpu_bytes(roles[0],&limits,sop_core::refuse::FIGURES)?.total().max(crate::avatar::city::medical_people_gpu_bytes(roles[1],&limits,sop_core::refuse::FIGURES)?.total());
        ensure!(retained+bytes.total()+upload<=PICTURE_GPU_BYTES,"Refuse actual old/new/upload picture family");Ok(bytes)
    }
    pub async fn prepare_refuse_bins(&self, source: &PreparedRefuseBins) -> Result<ReadyBins> {
        let scene = self.source_scene.as_ref().context("Refuse Source scene")?;
        self.check_source_owner(scene)?;
        ensure!(
            scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost,
            "Refuse coherent Source profile"
        );
        let shared = &self
            .shared_atmosphere
            .as_ref()
            .context("Refuse shared atmosphere")?
            .layout;
        let lighting = self
            .shared_lighting
            .as_ref()
            .context("Refuse shared light")?;
        let limits = self.device.limits();
        ensure!(
            limits.max_buffer_size >= buffer_bytes()
                && limits.max_storage_buffer_binding_size as usize
                    >= CAPACITY * size_of::<Packed>()
                && limits.max_vertex_attributes >= 3
                && limits.max_vertex_buffer_array_stride >= 36
                && limits.max_bind_groups >= 4,
            "Refuse actual GPU layout limits"
        );
        let code = shader();
        ensure!(
            code.len() + size_of::<ReadyBins>() + size_of::<Frame>() + source.vertices().len()
                <= CPU_PREPARATION_BYTES,
            "Refuse cold shader/frame CPU bound"
        );
        let retained = self.refuse_bins.as_ref().map_or(0, ReadyBins::buffer_bytes);
        ensure!(
            retained + buffer_bytes() + source.vertices().len() as u64 <= GPU_BYTES,
            "Refuse real old/new/upload family invoice"
        );
        crate::source_scene::validate_multisample_formats(
            self.adapter.get_texture_format_features(SCENE_FORMAT),
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Depth32Float),
            scene.sample_count(),
        )?;
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("same32 actual Refuse bin poses/wear"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage { read_only: true },
                            has_dynamic_offset: false,
                            min_binding_size: wgpu::BufferSize::new(
                                (CAPACITY * size_of::<Packed>()) as u64,
                            ),
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: wgpu::BufferSize::new(16),
                        },
                        count: None,
                    },
                ],
            });
        let poses = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source Refuse32 pose stream"),
            size: (CAPACITY * size_of::<Packed>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let options = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source Refuse wear/view"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("same Source Refuse pose owner"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: poses.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: options.as_entire_binding(),
                },
            ],
        });
        let vertices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("authentic Source Refuse240L geometry"),
                contents: source.vertices(),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let empty_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Refuse unused material group"),
                entries: &[],
            });
        let empty = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Refuse unused material group"),
            layout: &empty_layout,
            entries: &[],
        });
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Refuse existing Source layouts"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(&empty_layout),
                    Some(shared),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source Refuse worn plastic"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },self.shadow_quality());
        const ATTR: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3];
        let pipeline = crate::sun_shadows::Pipeline::new(
            &self.device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("Source Refuse actual bin family"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_refuse_bin"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: 36,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &ATTR,
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_refuse_bin"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: SCENE_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: scene.sample_count(),
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            },
        );
        let validation = validation.pop();
        let oom = oom.pop();
        self.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(std::time::Duration::from_secs(30)),
        })?;
        let validation = validation.await;
        let oom = oom.await;
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "Refuse GPU preparation: {validation:?} {oom:?}"
        );
        Ok(ReadyBins {
            asset: source.identity(),
            renderer: self.hatch_owner.clone(),
            scene: scene.city_token().clone(),
            lighting: lighting.atmosphere_resources().3.clone(),
            generation: self.source_generation,
            samples: scene.sample_count(),
            vertices,
            poses,
            options,
            bind,
            empty,
            pipeline,
            frame: Frame::new(),
        })
    }
    pub fn install_refuse_bins(
        &mut self,
        ready: ReadyBins,
        source: &PreparedRefuseBins,
    ) -> Result<()> {
        ready.check(self)?;
        ensure!(source.owns(&ready.asset), "Refuse immutable bin owner");
        self.refuse_bins = Some(ready);
        Ok(())
    }
    pub fn refuse_bins_ready(&self, source: &PreparedRefuseBins) -> bool {
        self.refuse_bins
            .as_ref()
            .is_some_and(|p| source.owns(&p.asset) && p.check(self).is_ok())
    }
    pub fn update_refuse_bins(
        &mut self,
        source: &PreparedRefuseBins,
        input: &[Instance],
        street: bool,
        wear: f32,
    ) -> Result<()> {
        let p = self
            .refuse_bins
            .as_ref()
            .context("actual Refuse bin kit preparing")?;
        p.check(self)?;
        ensure!(source.owns(&p.asset), "Refuse bin update owner");
        let p = self.refuse_bins.as_mut().unwrap();
        if p.frame.prepare(input, street, wear)? {
            if !input.is_empty() {
                let bytes = bytemuck::cast_slice(&p.frame.rows[..input.len()]);
                self.queue.write_buffer(&p.poses, 0, bytes);
                if self.profiling {
                    let mut n = self.uploads.lock().unwrap();
                    n.0 += bytes.len() as u64;
                    n.1 += 1;
                }
            }
            self.queue
                .write_buffer(&p.options, 0, bytemuck::cast_slice(&p.frame.options));
            if self.profiling {
                let mut n = self.uploads.lock().unwrap();
                n.0 += 16;
                n.1 += 1;
            }
        }
        Ok(())
    }
    pub fn clear_refuse_bins(&mut self) {
        if let Some(p) = &mut self.refuse_bins {
            p.frame.status.visible = 0;
            p.frame.input.fill(None);
        }
    }
    pub fn refuse_bin_status(&self) -> Option<Status> {
        self.refuse_bins.as_ref().map(|p| Status {
            buffers: p.buffer_bytes(),
            ..p.frame.status
        })
    }
    pub fn retained_refuse_bin_buffer_bytes(&self) -> u64 {
        self.refuse_bins.as_ref().map_or(0, ReadyBins::buffer_bytes)
    }
    pub fn retained_refuse_bin_cpu_bytes(&self) -> usize {
        self.refuse_bins
            .as_ref()
            .map_or(0, ReadyBins::retained_cpu_bytes)
    }
    pub(crate) fn check_refuse_bins_source(&self) -> Result<()> {
        if let Some(p) = &self.refuse_bins {
            p.check(self)?;
        }
        Ok(())
    }
}
