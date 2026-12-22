//! Retained genuine mapped-water picture bank; no gameplay water owner.
crate::antialiasing::visit::fields!(Ready; pipelines, depth; owner,samples=>{owner.samples=samples;});
pub mod assets;
mod pair;
use anyhow::{Context, Result};
pub const FRAME_BYTES:u64=80;
/// Additional current16B + candidate16B settings and actual16B Queue staging, prepaid
/// from the existing World tile GPU envelope before family allocation.
pub const QUALITY_GPU_ALLOWANCE_BYTES:u64=48;
fn ground_prefix(extra: &str) -> Result<String> {
    let source = crate::native_asphalt::shader()?;
    let at = source
        .find("@fragment fn fs_asphalt")
        .context("water shared ground seam")?;
    let mut s = source[..at].to_owned();
    let o = s.find("struct Output").context("water output")?;
    let end = o + s[o..].find("};").context("water output end")?;
    s.insert_str(end, extra);
    Ok(s)
}
fn bank_shader() -> Result<String> {
    let mut s = crate::source_mirror::ground_shader(&ground_prefix("@location(6) bank:vec2<f32>,")?)?;
    s.push_str(include_str!("../../../shaders/paving_finish.wgsl"));
    s.push_str(include_str!("../../../shaders/mapped_bank.wgsl"));
    Ok(s)
}
pub fn shader() -> Result<String> {
    let mut s = ground_prefix("@location(6) scalar:f32,")?;
    s.push_str(crate::sky_textures::WGSL);
    s.push_str(crate::sky_composition::WGSL);
    // Same skyAt kernel as the dome and detailed-car coat. Keep the actual
    // water world-position argument, not the dome's camera-origin argument.
    s.push_str(crate::hero_sky::SAMPLING);
    s.push_str("fn water_sky(direction:vec3<f32>,point:vec2<f32>)->vec4<f32>{return source_sky_at(direction,point);}\n");
    s.push_str(include_str!("../../../shaders/mapped_water.wgsl"));
    Ok(s)
}
#[cfg(test)]
mod tests {
    #[test]
    fn water_boundary_upload_accepts_raw_and_lossless_indexed_triangles(){
        use sop_world::{Vertex,mapped_water::{weir::Boundary,Indices}};
        let vertex=|x|Vertex{position:[x,0.,0.],normal:[0.,1.,0.],color:[0.3,0.4,0.5],uv:[x,0.]};
        // Four shared vertices cannot be checked as a raw triangle stream.
        let mut indexed=Boundary{chunk:0,vertices:vec![vertex(0.),vertex(1.),vertex(2.),vertex(3.)],indices:Indices::new(vec![0,1,2,2,1,3])};
        assert!(super::validate_boundary(&indexed).is_ok());
        let mut raw=Boundary{chunk:0,vertices:indexed.indices.iter().map(|i|indexed.vertices[i as usize]).collect(),indices:Indices::new(Vec::new())};
        assert!(super::validate_boundary(&raw).is_ok());
        indexed.indices=Indices::new(vec![0,1,2,2,1,4]);assert!(super::validate_boundary(&indexed).is_err());
        indexed.indices=Indices::new(vec![0,1,2,2,1]);assert!(super::validate_boundary(&indexed).is_err());
        raw.vertices.pop();assert!(super::validate_boundary(&raw).is_err());raw.vertices.push(vertex(f32::NAN));assert!(super::validate_boundary(&raw).is_err());
    }
    #[test]
    fn solid_bank_uses_ground_mirror() {
        let bank = super::bank_shader().unwrap();
        assert!(bank.contains("textureSampleLevel(ground_mirror_map"));
        assert!(bank.contains("source_wet_mirror(i.world,shine)*shine"));
        assert!(!bank.contains("var river_models"));
        let m = wgpu::naga::front::wgsl::parse_str(&bank)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&bank)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        ).validate(&m).unwrap();
        for entry in ["vs_bank", "fs_bank"] {
            assert!(m.entry_points.iter().any(|e| e.name == entry));
        }
    }
    #[test]
    fn water_complete_shader() {
        let s = super::shader().unwrap();
        assert_eq!(s.matches("fn source_sky_at(").count(),1);
        assert!(s.contains("return source_sky_at(direction,point);"));
        let m = wgpu::naga::front::wgsl::parse_str(&s)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&s)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&m)
        .unwrap();
        for entry in ["vs_water", "fs_water", "vs_water_depth", "fs_water_depth"] {
            assert!(m.entry_points.iter().any(|e| e.name == entry));
        }
        assert!(s.contains("abs(water_frame.settings.y)"));
        assert!(s.contains("source_ground_lit(c,facing,i.world,.35)+light.sky_ref.rgb*.35"));
        let (_,ty)=m.types.iter().find(|(_,t)|t.name.as_deref()==Some("WaterFrame")).expect("actual water frame type");
        let wgpu::naga::TypeInner::Struct{span,..}=ty.inner else{panic!("actual water frame struct")};
        assert_eq!(u64::from(span),super::FRAME_BYTES);
        assert!(s.contains("fn water_slope(p:vec2<f32>,time:f32,quiet:bool)->vec2<f32>{if(water_frame.settings.x<.5){return vec2(0.);}"));
        assert!(s.contains("quiet:bool,lamps:vec3<f32>)->vec3<f32>{if(water_frame.settings.x<.5){return vec3(0.);}"));
    }
}

use anyhow::ensure;
use sop_world::{
    mapped_water::{Kind, Part, Prepared},
    streaming::Ticket,
};
use std::sync::{Arc, Weak};
#[derive(Clone, Copy, Debug)]
pub struct Input {
    map: usize,
    values: [[f32; 4]; 5],
}
impl Input {
    pub fn with_water(mut self,on:bool)->Self{self.values[4][0]=f32::from(on);self}
    pub fn water_enabled(self)->bool{self.values[4][0]>0.5}
    pub fn from_source(
        index: &Arc<sop_world::MapIndex>,
        controls: [f64; 4],
        a: [f64; 4],
        b: [f64; 4],
        cut: Option<[f32; 4]>,
    ) -> Result<Self> {
        ensure!(
            controls
                .iter()
                .all(|v| v.is_finite() && (0. ..=1.).contains(v))
                && (controls[2] == 0. || controls[2] == 1.),
            "water actual bank controls"
        );
        ensure!(
            a.iter()
                .chain(&b)
                .all(|v| v.is_finite() && (v.abs() <= 1e6))
                && [a[3], b[3]]
                    .iter()
                    .all(|v| *v >= 0. && *v < 38. && v.fract() == 0.),
            "water genuine station observations"
        );
        ensure!(
            cut.is_none_or(|c| c.iter().all(|v| v.is_finite()) && c[3] > 0.),
            "water actual Metro cut"
        );
        Ok(Self {
            map: Arc::as_ptr(index) as usize,
            values: [
                controls.map(|v| v as f32),
                a.map(|v| v as f32),
                b.map(|v| v as f32),
                cut.unwrap_or([0.; 4]),
                [1.,0.,0.,0.],
            ],
        })
    }
}
pub struct Upload {
    ticket: Ticket,
    owner: Weak<()>,
    bank: Weak<Prepared>,
    bytes: usize,
}
impl Upload {
    pub fn ticket(&self) -> Ticket {
        self.ticket
    }
    pub fn bytes(&self) -> usize {
        self.bytes
    }
}
struct GpuPart {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_format: wgpu::IndexFormat,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    count: u32,
    bounds: [[f32; 3]; 2],
    kind: Kind,
}
impl GpuPart {
    fn bytes(&self) -> u64 {
        self.vertices.size() + self.indices.size() + self.uniform.size()
    }
    fn visible(&self, matrix: [[f32; 4]; 4]) -> bool {
        sop_world::chunks::Chunk {
            vertices: Vec::new(),
            indices: Vec::new(),
            bounds: self.bounds,
            double_sided: true,
            visibility: Default::default(),
            material: Default::default(),
            role: Default::default(),
        }
        .visible(matrix)
    }
}
struct Overlay {
    ticket: Ticket,
    bank: Weak<Prepared>,
    parts: Vec<GpuPart>,
    pair: Option<Box<pair::GpuPair>>,
}
pub(crate) struct Ready {
    owner: Arc<()>,
    shared: Arc<()>,
    samples: u32,
    source: Weak<assets::Prepared>,
    pipelines: [crate::antialiasing::Pipeline; 3],
    depth: [crate::antialiasing::Pipeline; 2],
    asphalt: wgpu::BindGroup,
    layout: wgpu::BindGroupLayout,
    frame: crate::frame_uniform::FrameUniform<80>,
    _atlas: wgpu::Texture,
    view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    /// Source RIVER_MIRROR target/uniform the open water reads (bindings 4, 5).
    river: crate::source_river_mirror::RiverSink,
    overlays: Vec<Overlay>,
    quality_queued:std::sync::atomic::AtomicU8,
}
impl Ready {
    pub(crate) fn publish_filtering(&mut self,asphalt:wgpu::BindGroup){self.asphalt=asphalt;}
    pub(crate) fn river(&self) -> &crate::source_river_mirror::RiverSink {
        &self.river
    }
    pub(crate) fn check(&self, r: &crate::Renderer) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, &r.lighting_owner)
                && r.shared_atmosphere
                    .as_ref()
                    .is_some_and(|s| Arc::ptr_eq(&self.shared, &s.token))
                && self.source.strong_count() > 0
                && r.source_scene
                    .as_ref()
                    .is_none_or(|s| s.sample_count() == self.samples),
            "water resource/sample owner"
        );
        r.device_loss.check_owner(&r.lighting_owner)?;
        Ok(())
    }
    pub(crate) fn upload(&self, q: &wgpu::Queue, mut input: Input, exposure: f32, stats: &mut crate::diagnostics::DrawStats) {
        input.values[4][1] = exposure;
        self.frame.upload(q, bytemuck::cast_slice(&input.values), stats);
        self.quality_queued.store(if input.water_enabled(){2}else{1},std::sync::atomic::Ordering::Relaxed);
    }
    #[allow(clippy::too_many_arguments, reason="Borrow the same target-specific wet mirror as the adjacent ground draws")]
    pub(crate) fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        pages: &'a std::collections::BTreeMap<Ticket, crate::pages::Page>,
        camera: [[f32; 4]; 4],
        input: Input,
        paired: bool,
        ground: (&'a wgpu::BindGroup, bool),
        stats: &mut crate::diagnostics::DrawStats,
    ) {
        // Source opaque ground layers precede its transparent shoreline skirts.
        for shade in [false, true] {
            for o in &self.overlays {
                if !pages.get(&o.ticket).is_some_and(|p| p.renderable()) {
                    continue;
                }
                let Some(bank) = o.bank.upgrade() else {
                    continue;
                };
                if bank.map_id() != Some(input.map) {
                    continue;
                }
                if bank.pair().is_none() {
                    let page=&pages[&o.ticket];
                    if !page.land_source || !page.water_chunks.as_ref().is_some_and(|owner|bank.matches_chunks(owner)) {
                        continue;
                    }
                }
                if bank.pair().is_some()
                    && (!paired
                        || self
                            .active_pair(o.ticket, pages.get(&o.ticket).unwrap(), input)
                            .is_none())
                {
                    continue;
                }
                for part in &o.parts {
                    if !part.visible(camera) {
                        continue;
                    }
                    if (part.kind == Kind::ShoreShade) != shade {
                        continue;
                    }
                    let solid = matches!(part.kind, Kind::Rim | Kind::Weir | Kind::WeirFoam);
                    let slot = if solid { 2 } else { usize::from(shade) };
                    p.set_pipeline(&self.pipelines[slot]);
                    p.set_bind_group(1, &self.asphalt, &[]);
                    let instance = if solid {
                        p.set_bind_group(2, ground.0, &[]);
                        stats.ground_mirror_binds += u64::from(ground.1);
                        part.kind as u32
                    } else {
                        p.set_bind_group(2, &part.bind, &[]);
                        0
                    };
                    p.set_vertex_buffer(0, part.vertices.slice(..));
                    p.set_index_buffer(part.indices.slice(..), part.index_format);
                    p.draw_indexed(0..part.count, 0, instance..instance+1);
                    stats.mapped_water_draws += 1;
                    stats.mapped_water_open_draws += u64::from(part.kind == Kind::Open);
                    stats.mapped_water_quiet_draws += u64::from(part.kind == Kind::Quiet);
                    stats.mapped_water_shore_draws += u64::from(shade);
                    stats.mapped_water_weir_draws += u64::from(part.kind == Kind::Weir);
                    stats.mapped_water_foam_draws += u64::from(part.kind == Kind::WeirFoam);
                    stats.mapped_water_indices += u64::from(part.count);
                    stats.triangles += u64::from(part.count) / 3;
                }
            }
        }
    }
}
impl crate::Renderer {
    pub fn mapped_water_page_ready(&self, ticket: Ticket) -> bool {
        self.pages.get(&ticket).is_some_and(|p| p.ready)
    }
    pub fn mapped_water_ready(&self) -> bool {
        self.mapped_water.is_some()
    }
    pub fn mapped_water_cpu_bytes(&self) -> usize {
        self.mapped_water.as_ref().map_or(0, |r| {
            std::mem::size_of::<Ready>()
                + r.overlays.capacity() * std::mem::size_of::<Overlay>()
                + r.overlays
                    .iter()
                    .map(|o| {
                        o.parts.capacity() * std::mem::size_of::<GpuPart>()
                            + o.pair.as_ref().map_or(0, |p| p.cpu_bytes())
                    })
                    .sum::<usize>()
        })
    }
    pub fn mapped_water_effects_queued(&self)->Option<bool>{self.mapped_water.as_ref().and_then(|r|match r.quality_queued.load(std::sync::atomic::Ordering::Relaxed){1=>Some(false),2=>Some(true),_=>None})}
    pub fn mapped_water_texture_bytes(&self) -> u64 {
        self.mapped_water
            .as_ref()
            .map_or(0, |r|crate::texture_resolution::rgba_texture_bytes(&r._atlas))
    }
    pub fn mapped_water_buffer_bytes(&self) -> u64 {
        self.mapped_water.as_ref().map_or(0, |r| {
            r.frame.size()
                + r.overlays
                    .iter()
                    .flat_map(|o| &o.parts)
                    .map(GpuPart::bytes)
                    .sum::<u64>()
                + r.overlays
                    .iter()
                    .filter_map(|o| o.pair.as_ref())
                    .map(|p| p.bytes())
                    .sum::<u64>()
        })
    }
    pub async fn prepare_mapped_water(
        &mut self,
        source: &Arc<assets::Prepared>,
        samples: u32,
    ) -> Result<()> {
        crate::source_shaders::require_world_extension(&self.device)?;
        ensure!(self.mapped_water.is_none(), "water already prepared");
        self.ensure_ground_mirror().await?;
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("water shared atmosphere")?;
        let asphalt = self
            .native_asphalt
            .as_ref()
            .context("water actual ground/weather")?;
        asphalt.check(&self.lighting_owner, &shared.token, samples)?;
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let code=shader()?;
        let bank_code = bank_shader()?;
        let ground_layout = self.ground_mirror_layout()?;
        let bank_picture=self.picture(source.pixels(),[assets::WIDTH,assets::HEIGHT],false)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let river = crate::source_river_mirror::sink_layout_entries();
        // The shared ground's relief/sky view (open water and paved banks).
        let relief = crate::ground_relief::layout_entries();
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source river atlas/frame/layer/model mirror"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: std::num::NonZeroU64::new(FRAME_BYTES),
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
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: std::num::NonZeroU64::new(16),
                        },
                        count: None,
                    },
                    river[0],
                    river[1],
                    relief[0],
                    relief[1],
                    relief[2],
                ],
            });
        let frame = crate::buffer_upload::create(
            &self.device,
            "actual Source water frame",
            bytemuck::cast_slice(&[0f32; 20]),
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        )?;
        let atlas = bank_picture.prepare_base(wgpu::TextureFormat::Rgba8UnormSrgb);
        let view = atlas.create_view(&Default::default());
        let river = crate::source_river_mirror::RiverSink::new(&self.device);
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source river linear clamp, no mips"),
            min_filter: wgpu::FilterMode::Linear,
            mag_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source mapped water/waves/banks"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },self.shadow_quality());
        let bank_module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
            label: Some("Source solid river banks and weirs"),
            source: wgpu::ShaderSource::Wgsl(bank_code.into()),
        },self.shadow_quality());
        let bank_layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Source wet ground at mapped water"),
            bind_group_layouts: &[
                Some(&self.camera_layout), Some(&asphalt.layout),
                Some(ground_layout), Some(&shared.layout),
            ],
            immediate_size: 0,
        });
        let pl = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source water retained layout"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&asphalt.layout),
                    Some(&layout),
                    Some(&shared.layout),
                ],
                immediate_size: 0,
            });
        let attrs = wgpu::vertex_attr_array![0=>Float32x3,1=>Float32];
        use crate::antialiasing::street_variants;
        let ([surface,shore,base,front_depth,bank],workers)=street_variants::prepare(self,|slot|{
            if slot<2 || slot==4 {
            let solid = slot==4;
            let material = if solid { &bank_module } else { &module };
            let shade=slot==1;
            crate::antialiasing::create_world(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some("Source water/shore ordered picture"),
                    layout: Some(if solid { &bank_layout } else { &pl }),
                    vertex: wgpu::VertexState {
                        module: material,
                        entry_point: Some(if solid { "vs_bank" } else { "vs_water" }),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: 16,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &attrs,
                        })],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: material,
                        entry_point: Some(if solid { "fs_bank" } else { "fs_water" }),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: crate::source_scene::SCENE_FORMAT,
                            blend: if shade {
                                Some(wgpu::BlendState::ALPHA_BLENDING)
                            } else {
                                None
                            },
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: if shade { Some(wgpu::Face::Back) } else { None },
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
                })
            }else{
            let front=slot==3;
            crate::antialiasing::create_world(&self.device,&wgpu::RenderPipelineDescriptor {
                    label: Some("Source Base minus0.3 street depth, exact paired water"),
                    layout: Some(&pl),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_water_depth"),
                        compilation_options: Default::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: 16,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &attrs,
                        })],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs_water_depth"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: crate::source_scene::SCENE_FORMAT,
                            blend: None,
                            write_mask: wgpu::ColorWrites::empty(),
                        })],
                    }),
                    primitive: wgpu::PrimitiveState {
                        cull_mode: front.then_some(wgpu::Face::Back),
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
                        count: samples,
                        ..Default::default()
                    },
                    multiview_mask: None,
                    cache: None,
                })
            }
        },street_variants::pop);
        let pipelines=[surface,shore,bank];
        let depth=[base,front_depth];
        let asphalt_bind = asphalt.bind.clone();
        let v = validation.pop();
        let o = oom.pop();
        let v = v.await;
        let o = o.await;
        for worker in workers{worker.await?;}
        if let Some(e) = v.or(o) {
            anyhow::bail!("water pipeline/resource preparation: {e}");
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        self.mapped_water = Some(Ready {
            owner: self.lighting_owner.clone(),
            shared: shared.token.clone(),
            samples,
            source: Arc::downgrade(source),
            pipelines,
            depth,
            asphalt: asphalt_bind,
            layout,
            frame: frame.into(),
            _atlas: atlas,
            view,
            sampler,
            river,
            overlays: Vec::new(),
            quality_queued:std::sync::atomic::AtomicU8::new(0),
        });
        Ok(())
    }
    pub fn can_install_mapped_water(&self, ticket: Ticket, bank: &Arc<Prepared>) -> Result<usize> {
        self.poll_device_loss()?;
        let r = self
            .mapped_water
            .as_ref()
            .context("water kit unavailable")?;
        r.check(self)?;
        ensure!(
            self.pages.get(&ticket).is_some_and(|p| p.ready)
                && bank.tile == ticket.tile
                && bank.map_id().is_some(),
            "water actual committed Page/World"
        );
        let page = &self.pages[&ticket];
        ensure!(
            page.land_source && self.land_use.is_some()
                && page.water_chunks.as_ref().is_some_and(|owner|bank.matches_chunks(owner)),
            "water actual Page/ChunkArc/land source"
        );
        if let Some(pair)=bank.pair() {
            for k in &pair.kept {
                let c = page
                    .chunks
                    .get(k.chunk)
                    .context("water Page chunk ordinal")?;
                ensure!(
                    c.role == sop_world::render_roles::Role::GroundBase
                        && k.indices.len().is_multiple_of(3)
                        && k.original_count
                            .is_none_or(|n| n == c.count && k.indices.is_empty())
                        && k.indices
                            .iter()
                            .all(|i| (i as u64) * 44 < c.sizes()[0] as u64),
                    "water exact kept indices"
                );
            }
            for p in &pair.boundary {
                ensure!(
                    page.chunks
                        .get(p.chunk)
                        .is_some_and(|c| c.role == sop_world::render_roles::Role::GroundBase),
                    "water actual boundary cohort"
                );
                validate_boundary(p)?;
            }
            validate(&pair.base)?;
        }
        ensure!(
            bank.parts.len() <= 6
                && bank.retained_bytes() <= sop_world::mapped_water::PAIR_LIMIT
                && !r.overlays.iter().any(|o| o.ticket == ticket),
            "water complete bounded tile/unique upload"
        );
        for p in &bank.parts {
            validate(p)?;
        }
        let bytes = bank.gpu_bytes()
            .checked_add((bank.parts.len() + usize::from(bank.pair().is_some())) * 16)
            .context("water GPU accounting")?;
        ensure!(bytes <= sop_world::mapped_water::PAIR_LIMIT, "water GPU packet limit");
        Ok(bytes)
    }
    pub fn install_mapped_water(&mut self, ticket: Ticket, bank: &Arc<Prepared>) -> Result<Upload> {
        let expected = self.can_install_mapped_water(ticket, bank)?;
        let r = self.mapped_water.as_ref().unwrap();
        let mut parts = Vec::new();
        parts.try_reserve_exact(bank.parts.len())?;
        let river = crate::source_river_mirror::sink_entries(&r.river);
        let relief = self.ground_relief_atlas()?.entries();
        for p in &bank.parts {
            let vertices = crate::buffer_upload::create(
                &self.device,
                "Source water positions/scalars",
                bytemuck::cast_slice(&p.vertices),
                wgpu::BufferUsages::VERTEX,
            )?;
            let indices = crate::buffer_upload::create(
                &self.device,
                "Source water complete indices",
                p.indices.bytes(),
                wgpu::BufferUsages::INDEX,
            )?;
            let uniform = crate::buffer_upload::create(
                &self.device,
                "Source water layer kind",
                bytemuck::cast_slice(&[p.kind as u8 as f32, 0., 0., 0.]),
                wgpu::BufferUsages::UNIFORM,
            )?;
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("one shared Source bank atlas"),
                layout: &r.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: r.frame.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&r.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&r.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: uniform.as_entire_binding(),
                    },
                    river[0].clone(),
                    river[1].clone(),
                    relief[0].clone(),
                    relief[1].clone(),
                    relief[2].clone(),
                ],
            });
            parts.push(GpuPart {
                vertices,
                indices,
                index_format: if p.indices.is_u16(){wgpu::IndexFormat::Uint16}else{wgpu::IndexFormat::Uint32},
                uniform,
                bind,
                count: u32::try_from(p.indices.len())?,
                bounds: p.bounds,
                kind: p.kind,
            });
        }
        let pair = bank
            .pair()
            .map(|p| pair::GpuPair::upload(self, self.mapped_water.as_ref().unwrap(), p))
            .transpose()?
            .map(Box::new);
        self.poll_device_loss()?;
        let r = self.mapped_water.as_mut().unwrap();
        ensure!(r.overlays.len() < 49, "water tile GPU bound");
        r.overlays.try_reserve(1)?;
        r.overlays.push(Overlay {
            ticket,
            bank: Arc::downgrade(bank),
            parts,
            pair,
        });
        Ok(Upload {
            ticket,
            owner: Arc::downgrade(&r.owner),
            bank: Arc::downgrade(bank),
            bytes: expected,
        })
    }
    pub fn owns_mapped_water_upload(&self, u: &Upload) -> bool {
        self.mapped_water
            .as_ref()
            .is_some_and(|r| u.owner.ptr_eq(&Arc::downgrade(&r.owner)))
    }
    pub fn forget_mapped_water(&mut self, u: &Upload) -> bool {
        let Some(r) = self
            .mapped_water
            .as_mut()
            .filter(|r| u.owner.ptr_eq(&Arc::downgrade(&r.owner)))
        else {
            return false;
        };
        let Some(i) = r
            .overlays
            .iter()
            .position(|o| o.ticket == u.ticket && o.bank.ptr_eq(&u.bank))
        else {
            return false;
        };
        r.overlays.remove(i);
        true
    }
}
fn validate(p: &Part) -> Result<()> {
    ensure!(
        !p.vertices.is_empty()
            && !p.indices.is_empty()
            && p.indices.len().is_multiple_of(3)
            && p.vertices
                .iter()
                .all(|v| v.position.iter().all(|v| v.is_finite()) && v.scalar.is_finite())
            && p.indices.iter().all(|i| (i as usize) < p.vertices.len()),
        "water complete finite picture"
    );
    Ok(())
}

/// The producer retains either its original 44 B triangle stream or a lossless
/// indexed stream. Vertex sharing changes storage, never the triangle count,
/// authored attributes, winding, finite-position rule or committed chunk owner.
fn validate_boundary(p:&sop_world::mapped_water::weir::Boundary)->Result<()>{
    let count=if p.indices.is_empty(){p.vertices.len()}else{p.indices.len()};
    ensure!(!p.vertices.is_empty()&&count.is_multiple_of(3)&&u32::try_from(count).is_ok()
        &&p.vertices.iter().all(|v|v.position.into_iter().all(f32::is_finite))
        &&p.indices.iter().all(|i|(i as usize)<p.vertices.len()),
        "water complete raw/indexed boundary triangles");
    Ok(())
}
