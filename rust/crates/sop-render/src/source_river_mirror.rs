//! Source river model mirror (src/mirror.ts renderRiverMirror): what Source
//! puts on RIVER_MODEL_LAYER, drawn from the camera reflected in the river's
//! bank plane into a small retained target, so the hulls, piers and bridge
//! fixtures meet their reflections at the waterline. The open water reads it
//! (src/webgpu/water.ts waterShine) through the mapped water's group 2.
//!
//! Ownership: the mapped water owns the one retained sink (Source's single
//! RIVER_MIRROR.target), its uniform and its state (the serial of the picture
//! it holds, what was last written, and whether the water drew last frame),
//! because every water bind group references it. The river owner here keeps
//! its own camera uniform (never the scene's or the wet-street mirror's: both
//! mirrors and the scene can draw in one submission) and the multisampled
//! attachments the scene's pipelines draw into. Both are prepared at startup
//! and GPU recovery; neither depends on the scene target's extent.
mod frame;
pub use frame::*;

use crate::Renderer;
use anyhow::{Context, Result, ensure};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

const HDR: wgpu::TextureFormat = crate::source_scene::SCENE_FORMAT;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// Source RIVER_MIRROR.target and RIVER_MIRROR.{matrix, active} as the water
/// binds them (group 2, bindings 4 and 5), with the sink's picture state.
pub(crate) struct RiverSink {
    pub(crate) uniform: wgpu::Buffer,
    _texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    /// The serial of the picture the sink holds (0: none yet).
    serial: AtomicU64,
    /// Whether the uniform last written says active.
    active: AtomicBool,
    /// RIVER_MIRROR.waterDrawn: the open or still water drew in the last scene.
    water_drawn: AtomicBool,
}
impl RiverSink {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        use wgpu::util::DeviceExt;
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Source river mirror (RIVER_MIRROR matrix/active)"),
            contents: bytemuck::bytes_of(&RiverUniform::OFF),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Source RIVER_MIRROR.target (HalfFloat, the water reads)"),
            size: wgpu::Extent3d { width: SINK, height: SINK, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        Self {
            uniform,
            _texture: texture,
            view,
            serial: AtomicU64::new(0),
            active: AtomicBool::new(false),
            water_drawn: AtomicBool::new(false),
        }
    }
    pub(crate) fn serial(&self) -> u64 {
        self.serial.load(Ordering::Relaxed)
    }
    pub(crate) fn set_serial(&self, serial: u64) {
        self.serial.store(serial, Ordering::Relaxed);
    }
    /// The uniform for this frame: written when active, or once on turning off.
    /// Returns the bytes written.
    pub(crate) fn upload(&self, queue: &wgpu::Queue, uniform: Option<&RiverUniform>) -> u64 {
        match uniform {
            Some(u) => {
                queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(u));
                self.active.store(true, Ordering::Relaxed);
                UNIFORM_BYTES
            }
            None if self.active.swap(false, Ordering::Relaxed) => {
                queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&RiverUniform::OFF));
                UNIFORM_BYTES
            }
            None => 0,
        }
    }
    pub(crate) fn note_water(&self, drawn: bool) {
        self.water_drawn.store(drawn, Ordering::Relaxed);
    }
    pub(crate) fn water_drawn(&self) -> bool {
        self.water_drawn.load(Ordering::Relaxed)
    }
    pub(crate) const fn bytes() -> (u64, u64) {
        (UNIFORM_BYTES, SINK_BYTES)
    }
}
/// The water's group-2 river entries (layout).
pub(crate) fn sink_layout_entries() -> [wgpu::BindGroupLayoutEntry; 2] {
    [
        wgpu::BindGroupLayoutEntry {
            binding: 4,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: std::num::NonZeroU64::new(UNIFORM_BYTES),
            },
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
    ]
}
/// The water's group-2 river entries (one bind group).
pub(crate) fn sink_entries(sink: &RiverSink) -> [wgpu::BindGroupEntry<'_>; 2] {
    [
        wgpu::BindGroupEntry { binding: 4, resource: sink.uniform.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&sink.view) },
    ]
}

pub struct ReadyRiver {
    owner: Arc<()>,
    samples: u32,
    bytes: u64,
    /// The river camera (CameraUniform layout), separate from every other.
    camera: wgpu::Buffer,
    camera_bind: wgpu::BindGroup,
    _textures: Vec<wgpu::Texture>,
    /// Multisampled colour (resolved into the water's sink), or none when
    /// single-sampled (drawn straight into the sink).
    pub(crate) color: Option<wgpu::TextureView>,
    pub(crate) depth: wgpu::TextureView,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Status {
    pub samples: u32,
    pub camera_bytes: u64,
    pub texture_bytes: u64,
    pub sink: u32,
    pub layer: &'static str,
}
impl ReadyRiver {
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn aa_key(&self)->&wgpu::Buffer{&self.camera}
    pub const fn sample_count(&self) -> u32 {
        self.samples
    }
    pub(crate) fn check(&self, owner: &Arc<()>) -> Result<()> {
        ensure!(Arc::ptr_eq(&self.owner, owner), "river mirror owner belongs to another renderer");
        Ok(())
    }
    pub(crate) fn camera_bind(&self) -> &wgpu::BindGroup {
        &self.camera_bind
    }
    /// The river camera only (its own buffer): 80 B.
    pub(crate) fn upload(&self, queue: &wgpu::Queue, frame: &RiverFrame) -> u64 {
        let camera = crate::CameraUniform { view_projection: frame.mirror.view_projection, eye: frame.mirror.eye };
        queue.write_buffer(&self.camera, 0, bytemuck::bytes_of(&camera));
        CAMERA_BYTES
    }
}

fn river_attachments(device:&wgpu::Device,samples:u32)->(Vec<wgpu::Texture>,Option<wgpu::TextureView>,wgpu::TextureView){
    let make=|label,format|device.create_texture(&wgpu::TextureDescriptor{label:Some(label),size:wgpu::Extent3d{width:SINK,height:SINK,depth_or_array_layers:1},mip_level_count:1,sample_count:samples,dimension:wgpu::TextureDimension::D2,format,usage:wgpu::TextureUsages::RENDER_ATTACHMENT,view_formats:&[]});
    let depth=make("Source river mirror depth",DEPTH);let depth_view=depth.create_view(&Default::default());
    let mut textures=Vec::with_capacity(2);textures.push(depth);
    let color=(samples>1).then(||{let texture=make("Source river mirror multisampled HDR",HDR);let view=texture.create_view(&Default::default());textures.push(texture);view});
    (textures,color,depth_view)
}

#[cfg(not(target_arch="wasm32"))]
pub(crate) struct AaPreparation {owner:Arc<()>,camera:wgpu::Buffer,camera_bind:wgpu::BindGroup}
#[cfg(not(target_arch="wasm32"))]
impl AaPreparation {
    pub(crate) fn borrowed_gpu_bytes(&self)->u64{self.camera.size()}
    pub(crate) fn prepare(&self,device:&wgpu::Device,samples:u32)->Result<ReadyRiver>{
        let (textures,color,depth)=river_attachments(device,samples);
        Ok(ReadyRiver{owner:self.owner.clone(),samples,bytes:owner_texture_bytes(samples)?,camera:self.camera.clone(),camera_bind:self.camera_bind.clone(),_textures:textures,color,depth})
    }
}
impl Renderer {
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn prepare_river_aa(&self,samples:u32)->Result<Option<ReadyRiver>>{
        self.river_aa_preparation()?.map(|p|p.prepare(&self.device,samples)).transpose()
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn river_aa_preparation(&self)->Result<Option<AaPreparation>>{
        self.source_river.as_ref().map(|old|{old.check(&self.lighting_owner)?;Ok(AaPreparation{owner:old.owner.clone(),camera:old.camera.clone(),camera_bind:old.camera_bind.clone()})}).transpose()
    }
    /// The river owner for this scene's sample count (Source makes its
    /// RIVER_MIRROR target whatever the setting; natively it is prepared when
    /// the reflections are not `none`, and released with them).
    pub async fn prepare_source_river_mirror(&self, samples: u32) -> Result<ReadyRiver> {
        if let Some(scene) = &self.source_scene {
            ensure!(scene.sample_count() == samples, "river mirror/scene sample count mismatch");
        }
        crate::source_scene::validate_multisample_formats(
            self.adapter.get_texture_format_features(HDR),
            self.adapter.get_texture_format_features(DEPTH),
            samples,
        )?;
        let bytes = owner_texture_bytes(samples)?;
        let d = &self.device;
        let oom = d.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = d.push_error_scope(wgpu::ErrorFilter::Validation);
        let camera = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source river mirror reflected camera"),
            size: CAMERA_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let camera_bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source river mirror reflected camera"),
            layout: &self.camera_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: camera.as_entire_binding() }],
        });
        let (textures,color,depth_view)=river_attachments(d,samples);
        let validation = validation.pop();
        let oom = oom.pop();
        let validation = validation.await;
        let oom = oom.await;
        ensure!(validation.is_none() && oom.is_none(), "river mirror owner preparation failed: {validation:?} {oom:?}");
        Ok(ReadyRiver {
            owner: Arc::clone(&self.lighting_owner),
            samples,
            bytes,
            camera,
            camera_bind,
            _textures: textures,
            color,
            depth: depth_view,
        })
    }
    pub fn install_source_river_mirror(&mut self, ready: ReadyRiver) -> Result<()> {
        self.replace_source_river_mirror(ready).map(drop)
    }
    /// As install, returning the previous owner for a caller's rollback.
    pub fn replace_source_river_mirror(&mut self, ready: ReadyRiver) -> Result<Option<ReadyRiver>> {
        ready.check(&self.lighting_owner)?;
        if let Some(scene) = &self.source_scene {
            ensure!(scene.sample_count() == ready.samples, "river mirror/scene sample count mismatch");
        }
        Ok(self.source_river.replace(ready))
    }
    pub fn restore_source_river_mirror(&mut self, previous: Option<ReadyRiver>) {
        self.source_river = previous;
    }
    /// Reflections set to none: release the owner. The water then reads the
    /// "off" uniform (written once on the next frame it draws).
    pub fn deactivate_source_river_mirror(&mut self) -> Option<ReadyRiver> {
        self.source_river.take()
    }
    /// The owner alone (the setting wants it).
    pub fn source_river_mirror_installed(&self) -> bool {
        self.source_river.is_some()
    }
    /// The owner and the water that reads it are both installed.
    pub fn source_river_mirror_ready(&self) -> bool {
        self.source_river.is_some() && self.mapped_water.is_some()
    }
    /// RIVER_MIRROR.waterDrawn: the open or still water drew in the last scene.
    pub fn river_water_drawn(&self) -> bool {
        self.mapped_water.as_ref().is_some_and(|w| w.river().water_drawn())
    }
    /// The serial of the picture the water's sink holds (0: none).
    pub fn river_sink_serial(&self) -> Option<u64> {
        self.mapped_water.as_ref().map(|w| w.river().serial())
    }
    pub fn source_river_mirror_status(&self) -> Option<Status> {
        self.source_river.as_ref().map(|r| Status {
            samples: r.samples,
            camera_bytes: CAMERA_BYTES,
            texture_bytes: r.bytes,
            sink: SINK,
            layer: "Source RIVER_MODEL_LAYER: bridge slabs (deck, fascia, parapets/balustrades, steel: BridgeSlab chunks), boat hulls (not occupants or wakes), ferry bodies and pontoon piers, Charles arches, ON_PARAPET lamp models (far and close), current-deck Charles statues/cutwaters and ready Nepomuk detail",
        })
    }
    /// The water's sink (Source RIVER_MIRROR.target + uniform), retained with
    /// the mapped water whatever the setting: (uniform, texture) bytes.
    pub fn river_sink_gpu_bytes(&self) -> (u64, u64) {
        self.mapped_water.as_ref().map_or((0, 0), |_| RiverSink::bytes())
    }
    /// The owner's camera and the water's sink uniform.
    pub(crate) fn retained_source_river_buffer_bytes(&self) -> u64 {
        self.source_river.as_ref().map_or(0, |_| CAMERA_BYTES) + self.river_sink_gpu_bytes().0
    }
    /// The owner's attachments and the water's sink.
    pub(crate) fn retained_source_river_texture_bytes(&self) -> u64 {
        self.source_river.as_ref().map_or(0, |r| r.bytes) + self.river_sink_gpu_bytes().1
    }
}

impl Renderer {
    /// renderRiverMirror's drawPlane, encoded before the scene pass (and before
    /// the wet-street mirror, as main.ts orders them): only what Source puts on
    /// RIVER_MODEL_LAYER, from the river camera (its own uniform and bind
    /// group), into the top-left `extent` of the water's sink, cleared
    /// transparent with no sky, so the water keeps its sky and banks where
    /// nothing stands. Visibility is this camera's own: every family below
    /// stages by owner or distance, never by the scene camera's frustum.
    #[allow(clippy::too_many_arguments, reason = "the scene pass's resolved owners, passed through unchanged")]
    pub(crate) fn encode_river_mirror(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        source: &crate::source_scene::ReadySourceScene,
        river: &ReadyRiver,
        sink: &RiverSink,
        frame: &RiverFrame,
        lamps: bool,
        arches: bool,
        statues:(u64,bool),
        stone:bool,
        stats: &mut crate::diagnostics::DrawStats,
    ) -> Result<()> {
        let shared = self.shared_atmosphere.as_ref().map(|a| &a.bind).context("river mirror shared atmosphere owner absent")?;
        let empty = source.empty_bind();
        let [w, h] = frame.extent;
        ensure!(w <= SINK && h <= SINK && w > 0 && h > 0, "river mirror extent outside its sink");
        let mut d = crate::diagnostics::DrawStats::default();
        {
            let (view, resolve) = match &river.color {
                Some(ms) => (ms, Some(&sink.view)),
                None => (&sink.view, None),
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Source river mirror: RIVER_MODEL_LAYER from the river camera"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: resolve,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: if resolve.is_some() { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store },
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &river.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_viewport(0., 0., w as f32, h as f32, 0., 1.);
            pass.set_bind_group(0, river.camera_bind(), &[]);
            pass.set_bind_group(1, empty, &[]);
            pass.set_bind_group(2, empty, &[]);
            pass.set_bind_group(3, shared, &[]);
            // surface.ts l.slab (renderOrder -600, so first among the opaque):
            // the bridges' slabs, fascias, parapets and steel, exactly the
            // retained chunks the World tagged BridgeSlab, in the scene's own
            // world material (DoubleSide) and visibility policy, culled by
            // this camera's frustum alone.
            self.draw_river_slabs(&mut pass, source, frame.mirror.view_projection, river.samples, stone, &mut d);
            pass.set_bind_group(1, empty, &[]);
            pass.set_bind_group(2, empty, &[]);
            // Opaque first, then the see-through groups, as three sorts them.
            for glass in [false, true] {
                // boats.ts hulls (the far or street model, never occupants or wakes).
                if let Some(p) = &self.river_boats {
                    p.draw_river(&mut pass, shared, glass, &mut d);
                    pass.set_bind_group(1, empty, &[]);
                    pass.set_bind_group(2, empty, &[]);
                }
                // ferries.ts bodies and their pontoon piers.
                if let Some(p) = &self.ferry_service {
                    p.draw_river(&mut pass, shared, glass, &mut d);
                    pass.set_bind_group(1, empty, &[]);
                    pass.set_bind_group(2, empty, &[]);
                }
                // The actual current Source fixture subset, independently culled by this camera.
                if !glass && statues.0!=0 && let Some(a)=&self.charles_statues{
                    a.check(self)?;
                    a.draw(&mut pass,crate::charles_statues::Pass{camera:river.camera_bind(),atmosphere:shared,matrix:frame.mirror.view_projection,samples:river.samples,mask:statues.0,detail:statues.1},&mut d);
                    pass.set_bind_group(1,empty,&[]);pass.set_bind_group(2,empty,&[]);
                }
                if !glass && let Some(signs)=&self.road_signs{signs.draw(&mut pass,river.camera_bind(),shared,river.samples,false,&mut d);pass.set_bind_group(1,empty,&[]);pass.set_bind_group(2,empty,&[]);}
                // Authentic vaults use this pass's camera and independent visibility.
                if !glass && arches && let Some(a) = &self.charles_arches {
                    a.check(self)?;
                    a.draw(&mut pass, river.camera_bind(), shared,
                        frame.mirror.view_projection, river.samples, &mut d);
                    pass.set_bind_group(1, empty, &[]);
                    pass.set_bind_group(2, empty, &[]);
                }
                // lamps.ts models[ON_PARAPET] and its close lanterns.
                if lamps && let Some(l) = &self.street_lamps {
                    l.draw_river(&mut pass, &mut d, glass);
                    pass.set_bind_group(1, empty, &[]);
                    pass.set_bind_group(2, empty, &[]);
                }
            }
        }
        stats.river_mirror_passes = 1;
        stats.river_mirror_slab_draws = d.river_mirror_slab_draws;
        stats.river_mirror_slab_culled = d.river_mirror_slab_culled;
        stats.river_mirror_stone_draws=d.river_mirror_stone_draws;
        stats.river_mirror_boat_draws = d.boat_draws;
        stats.river_mirror_ferry_draws = d.ferry_draws;
        stats.river_mirror_arch_draws = d.charles_arch_draws;
        stats.river_mirror_statue_draws=d.charles_statue_draws;
        stats.river_mirror_lamp_draws = d.street_lamp_draws;
        stats.river_mirror_triangles = d.triangles;
        Ok(())
    }
    /// Every ready page's BridgeSlab chunks (sop-world render role minted on
    /// bridges::slab only: never ground, roads or decks by bounds/material).
    fn draw_river_slabs<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        source: &'a crate::source_scene::ReadySourceScene,
        view_projection: [[f32; 4]; 4],
        samples:u32,
        stone:bool,
        d: &mut crate::diagnostics::DrawStats,
    ) {
        let mut bound = None;
        for page in self.pages.values().filter(|p| p.ready) {
            for chunk in page.chunks.iter().filter(|c| c.role == sop_world::render_roles::Role::BridgeSlab) {
                if !chunk.visibility.visible(self.world_view.0, self.world_view.1) {
                    continue;
                }
                if !chunk.visible(view_projection) {
                    d.river_mirror_slab_culled += 1;
                    continue;
                }
                let skin=stone && chunk.material==sop_world::MaterialFamily::CharlesStone;
                if bound != Some((chunk.double_sided,skin)) {
                    if skin {self.charles_stone.as_ref().expect("checked stone kit").bind(pass,chunk.double_sided,samples,&self.ground_mirror.as_ref().expect("actual ground kit").off);} else {pass.set_pipeline(source.world_pipeline(chunk.double_sided));pass.set_bind_group(1,source.empty_bind(),&[]);pass.set_bind_group(2,source.empty_bind(),&[]);}
                    bound = Some((chunk.double_sided,skin));
                }
                pass.set_vertex_buffer(0, chunk.vertices.slice(..));
                pass.set_index_buffer(chunk.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..chunk.count, 0, 0..1);
                d.river_mirror_stone_draws+=u64::from(skin);
                d.river_mirror_slab_draws += 1;
                d.triangles += u64::from(chunk.count) / 3;
            }
        }
    }
}
