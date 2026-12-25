//! Retained actual Source standing tree pages; placement and NativeKnown cells
//! are immutable World outputs. Physics remains with the World owner.
crate::antialiasing::visit::fields!(Ready; pipeline,root_pipeline,soil_pipeline; owner,samples=>{owner.samples=samples;});
mod filtering;
pub mod assets;
mod frame;
mod visibility;
mod car_outline;
mod species;
pub use car_outline::CarOutline;
const FRAME_BYTES:usize=std::mem::size_of::<[f32;32]>();
mod fine_leaves;
pub const LOOK_CPU_BYTES:usize=std::mem::size_of::<(wgpu::Buffer,wgpu::Buffer,std::sync::Mutex<Option<(roots::Mesh,sop_world::streaming::TemporaryCpu)>>,std::sync::Mutex<[u32;2]>,[crate::antialiasing::Pipeline;2])>()+std::mem::size_of::<CarOutline>()+std::mem::size_of::<(std::sync::Arc<sop_world::models::standing_trees::wood::PreparedWood>,wgpu::Buffer,wgpu::Buffer)>()+fine_leaves::CPU_BYTES + std::mem::size_of::<(Input,Status,bool,std::sync::Mutex<[bool;2]>)>()
    + visibility::CPU_BYTES;
/// Complete immutable model, images and pose bank, unchanged by the leaf chip.
use sop_world::street_vegetation::roots;
pub const GPU_RETAINED_BYTES:u64=roots::BYTES as u64+assets::GPU_BYTES+sop_world::models::standing_trees::GPU_BYTES as u64+sop_world::models::standing_trees::wood::GPU_BYTES as u64+(frame::MAX_PACKED*128+FRAME_BYTES) as u64;
/// Cold image+geometry Queue staging (about 12 MB), including the temporary
/// 32B mip uniforms, is smaller than the bounded once-per-render pose upload.
pub const GPU_QUEUE_BYTES:u64=roots::BYTES as u64+(frame::MAX_PACKED*128+FRAME_BYTES) as u64;
pub const GPU_ALLOWANCE_BYTES:u64=GPU_RETAINED_BYTES+GPU_QUEUE_BYTES;
// 24 MiB until the leaf atlas grew from 4.2 to 11.2 MB and the leaves by 1.1 MB; the conifers
// and bushes near by added 1.0 MB.
const RETAINED_LIMIT: u64 = 35 * 1024 * 1024;
const _:()=assert!(GPU_RETAINED_BYTES<=RETAINED_LIMIT&&GPU_ALLOWANCE_BYTES<512*1024*1024);
use anyhow::{Context, Result, ensure};
pub use frame::{Input, Status};
use sop_world::models::standing_trees::{PreparedTrees,wood::PreparedWood};
use std::{mem::size_of, sync::Arc, time::Duration};
use wgpu::util::DeviceExt;
pub fn shader() -> Result<String> {
    let s = crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World)?;
    let prefix_at = s
        .find("struct Camera")
        .context("standing shared light prefix")?;
    let actual=fine_leaves::shader(concat!(include_str!("../../../shaders/standing_trees.wgsl"),"\n",include_str!("standing_trees/crowns.wgsl")))?;
    let at=actual.find("@fragment fn fs_tree(").context("actual Source tree fragment")?;let end=actual[at..].find(" c*=1.-frame.weather.y").context("actual Source leaf alpha closure")?+at;
    let alpha=actual[at..end].replace("||i.part.y< -1.5","").replace("*card_facing(i)","").replace("@fragment fn fs_tree(i:Out,@builtin(front_facing) front:bool)->@location(0) vec4<f32>","@fragment fn fs_tree_shadow(i:Out,@builtin(front_facing) front:bool)").replace("if(frame.cut.w>0.&&i.world.y>frame.cut.y&&distance(i.world.xz,frame.cut.xz)<frame.cut.w){discard;}","");
    Ok(format!(
        "{}\n{}\n{alpha}}}",
        &s[..prefix_at],
        actual
    ))
}
fn casts_shadow(kind:usize,street:bool)->bool{!matches!(kind,6|7)&&(kind!=8||street)}
pub(crate) struct Ready {
    owner: Arc<()>,
    shared: Arc<()>,
    samples: u32,
    source: Arc<PreparedTrees>,
    wood: Arc<PreparedWood>,
    wood_vertices: wgpu::Buffer,
    wood_indices: wgpu::Buffer,
    pipeline: crate::antialiasing::Pipeline,
    shadow_pipeline:wgpu::RenderPipeline,
    root_pipeline:crate::antialiasing::Pipeline,
    soil_pipeline:crate::antialiasing::Pipeline,
    root_vertices:wgpu::Buffer,
    root_indices:wgpu::Buffer,
    roots:std::sync::Mutex<Option<(roots::Mesh,sop_world::streaming::TemporaryCpu)>>,
    root_counts:std::sync::Mutex<[u32;2]>,
    bind: wgpu::BindGroup,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    poses: wgpu::Buffer,
    uniform: wgpu::Buffer,
    _textures: [wgpu::Texture; 2],
    frame: frame::Frame,
    blocks: visibility::Blocks,
    upload: std::sync::Mutex<[bool;2]>,
}
// The main camera alone has a street occlusion sweep. Every other pass
// must test the same world bounds against its own projection.
#[derive(Clone, Copy)]
enum View<'a> {
    Main(crate::source_scene::MainView<'a>),
    Shadow(&'a [[f32; 4]; 4]),
    Reflected(&'a [[f32; 4]; 4]),
}

impl Ready {
    fn check(&self, r: &crate::Renderer) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, &r.lighting_owner)
                && r.shared_atmosphere
                    .as_ref()
                    .is_some_and(|s| Arc::ptr_eq(&self.shared, &s.token)),
            "standing Renderer/shared owner"
        );
        if let Some(source) = &r.source_scene {
            ensure!(
                source.sample_count() == self.samples,
                "standing actual sample count"
            );
        }
        r.device_loss.check_owner(&r.lighting_owner)?;
        Ok(())
    }
    pub(crate) fn draw_main<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stats: &mut crate::diagnostics::DrawStats,
        main: crate::source_scene::MainView<'_>,
    ) {
        self.draw_mode_with(pass, stats, View::Main(main), None);
    }
    pub(crate) fn draw_reflected<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stats: &mut crate::diagnostics::DrawStats,
        projection: &[[f32; 4]; 4],
        probe: Option<&'a wgpu::RenderPipeline>,
    ) {
        self.draw_mode_with(pass, stats, View::Reflected(projection), probe);
    }
    pub(crate) fn draw_sun_shadow<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stats: &mut crate::diagnostics::DrawStats,
        projection: &[[f32; 4]; 4],
    ) {
        let before = stats.standing_tree_draws;
        self.draw_mode_with(pass, stats, View::Shadow(projection), None);
        stats.sun_shadow_vegetation_draws += stats.standing_tree_draws - before;
    }
    fn draw_mode_with<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        stats: &mut crate::diagnostics::DrawStats,
        view: View<'_>,
        probe: Option<&'a wgpu::RenderPipeline>,
    ) {
        let shadow = matches!(view, View::Shadow(_));
        let (matrix, main) = match view {
            View::Main(main) => (main.matrix, Some(main)),
            View::Shadow(p) | View::Reflected(p) => (p, None),
        };
        if !shadow && probe.is_none() {
            let [solid,total]=*self.root_counts.lock().unwrap();
            if total>0 {
                pass.set_bind_group(1,&self.bind,&[]);
                pass.set_vertex_buffer(0,self.root_vertices.slice(..));
                pass.set_index_buffer(self.root_indices.slice(..),wgpu::IndexFormat::Uint16);
                for (pipeline,range) in [(&self.root_pipeline,0..solid),(&self.soil_pipeline,solid..total)]{
                    if range.is_empty(){continue;}
                    pass.set_pipeline(pipeline);
                    pass.draw_indexed(range,0,0..1);
                    stats.standing_tree_draws+=1;
                }
                stats.triangles+=u64::from(total/3);
                stats.standing_tree_triangles += u64::from(total / 3);
            }
        }
        if self.frame.status.packed == 0 {
            return;
        }
        pass.set_pipeline(probe.unwrap_or(if shadow{&self.shadow_pipeline}else{&self.pipeline}));
        pass.set_bind_group(1, &self.bind, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        let mut using_wood=false;
        for (part, instances) in self.source.parts().iter().zip(&self.frame.ranges) {
            // Far shrubs cast in street views only.
            if shadow && !casts_shadow(part.kind,self.frame.status.detail) { continue; }
            if instances.is_empty() {
                continue;
            }
            // Same accepted instance ranges and wind attributes in every pass.
            // Only kind4/5 tube tessellation changes; High uses the original bank.
            // A shadow needs neither the finest wood nor every leaf.
            let variant=self.wood.part(if shadow{0.5}else{self.frame.status.wood_detail},part.kind);
            let part=variant.as_ref().unwrap_or(part);
            if using_wood!=variant.is_some(){using_wood=variant.is_some();
                pass.set_vertex_buffer(0,if using_wood{self.wood_vertices.slice(..)}else{self.vertices.slice(..)});
                pass.set_index_buffer(if using_wood{self.wood_indices.slice(..)}else{self.indices.slice(..)},wgpu::IndexFormat::Uint32);
            }
            let (first, count) = if let (true, Some(p)) = (shadow, part.shadow) {
                (p[0], p[1])
            } else if self.frame.status.detail && part.kind < 2 {
                part.simple
                    .map_or((part.first, part.count), |p| (p[0], p[1]))
            } else {
                (part.first, part.count)
            };
            let mut submitted = 0u64;
            let mut draw = |range: std::ops::Range<u32>| {
                submitted += u64::from(range.end - range.start);
                pass.draw_indexed(first..first + count, 0, range);
                stats.standing_tree_draws += 1;
            };
            if !shadow && !self.frame.status.detail && matches!(part.kind, 0 | 1 | 6 | 7) {
                // From above, whole map tiles fall outside the picture first, then
                // single crowns of those that cross its edge.
                for (kind, range, bounds) in &self.frame.chunks {
                    if *kind == part.kind && bounds.is_none_or(|b| sop_world::chunks::bounds_visible(b, glam::Mat4::from_cols_array_2d(matrix))) {
                        visibility::draw_ranges(&self.blocks, &self.frame.packed, range.clone(), part.bounds, matrix, |_| false, &mut draw);
                    }
                }
            } else if !matches!(part.kind, 4 | 5) {
                // Street sweep results are valid only in the main view.
                // In particular a tree behind the eye can cast into view.
                let sweep = main.filter(|_| self.frame.status.detail && (part.kind < 4 || part.kind > 8));
                visibility::draw_ranges(
                    &self.blocks, &self.frame.packed, instances.clone(), part.bounds, matrix,
                    |b| sweep.is_some_and(|view| view.hidden(b)), draw,
                );
            } else {
                draw(instances.clone());
            }
            let omitted = u64::from(instances.end - instances.start) - submitted;
            stats.standing_tree_culled_pictures += omitted;
            stats.standing_tree_culled_triangles += u64::from(count) * omitted / 3;
            stats.standing_tree_triangles += u64::from(count) * submitted / 3;
            if shadow {
                stats.sun_shadow_tree_instances += submitted;
            }
            stats.triangles += u64::from(count) * submitted / 3;
        }
        stats.standing_tree_instances += self.frame.status.trees as u64;
        stats.standing_tree_pictures += self.frame.status.packed as u64;
    }
}
impl crate::Renderer {
    pub async fn prepare_standing_trees(
        &mut self,
        source: Arc<PreparedTrees>,
        wood: Arc<PreparedWood>,
        pixels: &assets::Prepared,
        samples: u32,
    ) -> Result<()> {
        ensure!(
            self.standing_trees.is_none(),
            "standing trees already prepared"
        );
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("standing requires actual source atmosphere")?;
        let light = self
            .shared_lighting
            .as_ref()
            .context("standing source lighting")?;
        shared.check(&self.lighting_owner, light.atmosphere_resources().3)?;
        let l = self.device.limits();
        ensure!(
            [1, 2, 4, 8].contains(&samples)
                && l.max_vertex_attributes >= 9
                && l.max_vertex_buffer_array_stride >= 108
                && l.max_inter_stage_shader_variables >= 13
                && l.max_texture_dimension_2d >= assets::LEAVES[0]
                && l.max_storage_buffers_per_shader_stage >= 1
                && l.max_storage_buffer_binding_size
                    >= (frame::MAX_PACKED * size_of::<frame::Packed>()) as u64
                && l.max_bind_groups >= 4
                && l.max_bindings_per_bind_group >= 6
                && l.max_sampled_textures_per_shader_stage >= 8
                && l.max_samplers_per_shader_stage >= 5
                && l.max_uniform_buffers_per_shader_stage >= 4,
            "standing hardware capability"
        );
        crate::building_plaster_mips::validate_format(
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Rgba8UnormSrgb),
            self.adapter.get_downlevel_capabilities().flags,
        )?;
        let bytes = roots::BYTES as u64 + assets::GPU_BYTES
            + (source.vertices().len() * 108
                + source.indices().len() * 4
                + frame::MAX_PACKED * size_of::<frame::Packed>()
                + FRAME_BYTES + sop_world::models::standing_trees::wood::GPU_BYTES) as u64;
        ensure!(bytes == GPU_RETAINED_BYTES && bytes <= RETAINED_LIMIT, "standing retained GPU cap/invoice");
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let leaves_picture=self.picture(&pixels.leaves,assets::LEAVES,true)?;
        let bark_picture=self.picture(&pixels.bark,assets::BARK,true)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let leaves = leaves_picture.prepare_mips(wgpu::TextureFormat::Rgba8UnormSrgb);
        let bark = bark_picture.prepare_mips(wgpu::TextureFormat::Rgba8UnormSrgb);
        let entries = [
            (
                0,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(FRAME_BYTES as u64),
                },
            ),
            (
                1,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(128),
                },
            ),
            (
                2,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            (
                3,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            (
                4,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ),
            (
                5,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ),
        ]
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            ty,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            count: None,
        });
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source standing trees"),
                entries: &entries,
            });
        let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("standing actual season/weather/sway/cut"),
            size: FRAME_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let poses = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("standing complete bounded pages"),
            size: (frame::MAX_PACKED * 128) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let view = leaves.create_view(&Default::default());
        let bv = bark.create_view(&Default::default());
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: self.texture_filtering.authored(4),
            ..Default::default()
        });
        let bark_sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: self.texture_filtering.authored(4),
            ..Default::default()
        });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("standing retained material/pages"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: poses.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&bv),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&bark_sampler),
                },
            ],
        });
        let empty = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("standing empty group2"),
                entries: &[],
            });
        let pipeline_layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("standing Source shared light"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(&empty),
                    Some(&shared.layout),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source trees/season/bark/cards"),
                source: wgpu::ShaderSource::Wgsl(shader()?.into()),
            },self.shadow_quality());
        let attrs = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3,3=>Float32x3,4=>Float32x3,5=>Float32x3,6=>Float32x2,7=>Float32x4,8=>Float32x3];
        let root_attrs=wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x2,3=>Float32x4];
        let colour = |slot:usize| crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
                label: Some("standing Source DoubleSide opaque alpha-cut"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(if slot==0{"vs_tree"}else{"vs_root"}),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: if slot==0{108}else{48},
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: if slot==0{&attrs}else{&root_attrs},
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(if slot==0{"fs_tree"}else{"fs_root"}),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: crate::source_scene::SCENE_FORMAT,
                        blend: (slot==3).then_some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: (slot>=2).then_some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(slot!=3),
                    depth_compare: Some(wgpu::CompareFunction::Less),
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
        let caster=|| crate::sun_shadows::vertex_pipeline(&self.device,&module,&[Some(&self.camera_layout),Some(&layout),Some(&empty),Some(&shared.layout)],"vs_tree",&[Some(wgpu::VertexBufferLayout{array_stride:108,step_mode:wgpu::VertexStepMode::Vertex,attributes:&attrs})],None,Some("fs_tree_shadow"));
        use crate::antialiasing::street_variants;
        enum Pass {
            Colour(crate::antialiasing::Pipeline),
            Caster(wgpu::RenderPipeline),
        }
        let (passes, workers) = street_variants::prepare(
            self,
            |slot| if slot != 1 { Pass::Colour(colour(slot)) } else { Pass::Caster(caster()) },
            street_variants::pop,
        );
        let [Pass::Colour(pipeline), Pass::Caster(shadow_pipeline),Pass::Colour(root_pipeline),Pass::Colour(soil_pipeline)] = passes
            else { unreachable!("fixed standing tree pipeline slots") };
        let root_buffer=|size,usage|self.device.create_buffer(&wgpu::BufferDescriptor{
            label:Some("Source exposed roots"),size,usage:usage|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
        let root_vertices=root_buffer((roots::VERTICES*48) as u64,wgpu::BufferUsages::VERTEX);
        let root_indices=root_buffer((roots::INDICES*2) as u64,wgpu::BufferUsages::INDEX);
        let vertices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("canonical standing vertices"),
                contents: bytemuck::cast_slice(source.vertices()),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let indices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("canonical standing indices"),
                contents: bytemuck::cast_slice(source.indices()),
                usage: wgpu::BufferUsages::INDEX,
            });
        let wood_vertices=self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Source .5/.75 wood vertices"),contents:bytemuck::cast_slice(wood.vertices()),usage:wgpu::BufferUsages::VERTEX});
        let wood_indices=self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Source .5/.75 wood indices"),contents:bytemuck::cast_slice(wood.indices()),usage:wgpu::BufferUsages::INDEX});
        let submission = self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(Duration::from_secs(30)),
        })?;
        let validation = validation.await;
        let oom = oom.await;
        for errors in workers { errors.await?; }
        ensure!(
            validation.is_none() && oom.is_none(),
            "standing preparation {validation:?} {oom:?}"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        self.standing_trees = Some(Ready {
            owner: self.lighting_owner.clone(),
            shared: shared.token.clone(),
            samples,
            source,wood,wood_vertices,wood_indices,
            pipeline,shadow_pipeline,root_pipeline,soil_pipeline,root_vertices,root_indices,
            roots:std::sync::Mutex::new(None),root_counts:std::sync::Mutex::new([0;2]),
            bind,
            vertices,
            indices,
            poses,
            uniform,
            _textures: [leaves, bark],
            frame: frame::Frame::new()?,
            blocks: visibility::Blocks::new()?,
            upload: std::sync::Mutex::new([false;2]),
        });
        Ok(())
    }
    pub fn update_standing_trees(
        &mut self,
        input: Input,
        mut worlds: impl FnMut(&mut dyn FnMut(&Arc<sop_world::bounded::World>)),
    ) -> Result<Status> {
        if let Some(ready) = &self.standing_trees {
            ready.check(self)?;
        }
        let ready = self
            .standing_trees
            .as_mut()
            .context("standing model/material bank unavailable")?;
        let changed = match ready.frame.prepare(input, &mut worlds) {
            Ok(v) => v,
            Err(e) => {
                ready.frame.status = Status::default();
                return Err(e);
            }
        };
        if changed {
            for (kind, range, bounds) in &mut ready.frame.chunks {
                *bounds = visibility::around(&ready.frame.packed[range.start as usize..range.end as usize], ready.source.parts()[*kind].bounds);
            }
            ready.blocks.rebuild(&ready.frame.packed, &ready.source);
        }
        let dirty=ready.upload.get_mut().unwrap();
        dirty[0]=true;dirty[1]|=changed;
        Ok(ready.frame.status)
    }
    pub fn check_standing_tree_canopy(&self,canopy:bool,detail:bool,mut worlds:impl FnMut(&mut dyn FnMut(&Arc<sop_world::bounded::World>)))->Result<()> {
        let ready=self.standing_trees.as_ref().context("standing model/material bank unavailable")?;ready.check(self)?;ready.frame.check_canopy(canopy,detail,&mut worlds)
    }
    pub fn standing_tree_canopy_ready(&self,canopy:bool,detail:bool,mut worlds:impl FnMut(&mut dyn FnMut(&Arc<sop_world::bounded::World>)))->Result<bool>{
        let ready=self.standing_trees.as_ref().context("standing model/material bank unavailable")?;ready.check(self)?;ready.frame.canopy_ready(canopy,detail,&mut worlds)
    }
    /// The paused whole-preset owner keeps the accepted HDR picture visible.
    /// Flush this SAME already-paid bank/Queue share and fence its real writes
    /// before publication, or before rollback permits a normal world draw.
    #[cfg(not(target_arch="wasm32"))]
    pub async fn acknowledge_standing_tree_picture(&self)->Result<()>{
        self.flush_standing_trees()?;
        self.wait_source_preparation().await
    }
    /// Before all shadow/reflection/main consumers, once per actual render.
    pub(crate) fn flush_standing_trees(&self)->Result<(u64,u64)>{
        let Some(ready)=&self.standing_trees else{return Ok((0,0));};ready.check(self)?;
        let mut dirty=ready.upload.lock().unwrap();let mut bytes=0;let mut calls=0;
        if dirty[0]{self.queue.write_buffer(&ready.uniform,0,bytemuck::cast_slice(&ready.frame.uniform));bytes+=FRAME_BYTES as u64;calls+=1;}
        if dirty[1]&&!ready.frame.packed.is_empty(){self.queue.write_buffer(&ready.poses,0,bytemuck::cast_slice(&ready.frame.packed));bytes+=(ready.frame.packed.len()*128) as u64;calls+=1;}
        if let Some((mesh,_credit))=ready.roots.lock().unwrap().take(){
            if !mesh.indices.is_empty(){
                self.queue.write_buffer(&ready.root_vertices,0,bytemuck::cast_slice(&mesh.vertices));
                self.queue.write_buffer(&ready.root_indices,0,bytemuck::cast_slice(&mesh.indices));
                bytes+=(mesh.vertices.len()*48+mesh.indices.len()*2) as u64;
                calls+=2;
            }
            *ready.root_counts.lock().unwrap()=[mesh.solid,mesh.indices.len() as u32];
        }
        *dirty=[false;2];Ok((bytes,calls))
    }
    pub fn stage_tree_roots(&self,mesh:Option<(roots::Mesh,sop_world::streaming::TemporaryCpu)>){
        if let Some(ready)=&self.standing_trees{
            if mesh.is_none(){*ready.root_counts.lock().unwrap()=[0;2];}
            *ready.roots.lock().unwrap()=mesh;
        }
    }
    pub fn standing_tree_look_ready(&self)->bool{self.standing_trees.as_ref().is_some_and(|r|r.check(self).is_ok())}
    pub fn standing_tree_status(&self) -> Option<Status> {
        self.standing_trees.as_ref().map(|r| r.frame.status)
    }
    /// The actual retained model bank, not a numerically equal second asset.
    pub fn standing_tree_owns(&self,source:&PreparedTrees)->bool{
        self.standing_trees.as_ref().is_some_and(|r|source.owns(&r.source.identity())&&r.check(self).is_ok())
    }
    pub fn standing_tree_wood_owns(&self,source:&Arc<PreparedWood>)->bool {
        self.standing_trees.as_ref().is_some_and(|r|Arc::ptr_eq(source,&r.wood)&&r.check(self).is_ok())
    }
    pub fn standing_tree_bytes(&self) -> (usize, u64) {
        self.standing_trees.as_ref().map_or((0, 0), |r| {
            (
                r.frame.cpu_bytes() + visibility::CPU_BYTES,
                r._textures.iter().map(crate::texture_resolution::rgba_texture_bytes).sum::<u64>()
                    + roots::BYTES as u64 + (r.source.vertices().len() * 108
                        + r.source.indices().len() * 4
                        + frame::MAX_PACKED * 128
                        + FRAME_BYTES + sop_world::models::standing_trees::wood::GPU_BYTES) as u64,
            )
        })
    }
    pub(crate) fn retained_standing_tree_buffer_bytes(&self) -> u64 {
        self.standing_trees.as_ref().map_or(0, |ready| {
            ready.root_vertices.size()+ready.root_indices.size()+ready.vertices.size() + ready.indices.size() + ready.wood_vertices.size() + ready.wood_indices.size() + ready.poses.size() + ready.uniform.size()
        })
    }
    pub(crate) fn retained_standing_tree_texture_bytes(&self) -> u64 {
        self.standing_trees.as_ref().map_or(0, |r|r._textures.iter().map(crate::texture_resolution::rgba_texture_bytes).sum())
    }
}

#[cfg(not(target_arch="wasm32"))]
impl Ready{pub(crate) fn probe_recipes(&self)->[&crate::antialiasing::Pipeline;1]{[&self.pipeline]}}
