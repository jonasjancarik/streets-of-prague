//! Source wet-street "Full mirror" (src/mirror.ts renderMirror): the objects
//! Source marks `mirrored` (MIRROR_LAYER: buildings and walls, trees, lamps,
//! signals, road vehicles and trams) drawn once more, at half the drawing
//! buffer's size, from the camera reflected in the ground under the view and
//! clipped at it; no ground, sky, weather or people. The Source ground
//! materials read it (webgpu.ts mirrorOf) through their group 2.
//!
//! Ownership: the renderer owns the ground hook (layout, sampler, the "off"
//! binding and the frame uniform) from the first ground material on, and the
//! mirror owner (its own camera uniform, never the scene camera buffer). Each
//! scene target owns its mirror textures and ground binding, so startup,
//! resize, capture and GPU recovery prepare them with the target, atomically.
mod frame;
pub use frame::*;

use crate::Renderer;
use crate::source_streaks::Receivers;
use anyhow::{Context, Result, ensure};
use std::sync::Arc;
use wgpu::util::DeviceExt;

const HDR: wgpu::TextureFormat = crate::source_scene::SCENE_FORMAT;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// The "off" binding's 1x1 transparent texel.
pub const OFF_TEXTURE_BYTES: u64 = 8;
/// Both bindings share the same street light list. The portable ground
/// layout, like its dirt cues, can omit the light buffer.
pub const GROUND_RETAINED_BYTES: u64 = 2 * GROUND_UNIFORM_BYTES + OFF_TEXTURE_BYTES
    + if cfg!(target_arch = "wasm32") { 0 } else { crate::source_streaks::street::BYTES };

/// Group 2 of the Source ground materials (asphalt, setts, pavement, land).
pub(crate) struct GroundMirror {
    pub(crate) layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// Written only on frames whose mirror is drawn; bound with that target.
    uniform: wgpu::Buffer,
    _off_uniform: wgpu::Buffer,
    _off_texture: wgpu::Texture,
    pub(crate) lights: Receivers,
    /// Source MIRROR = 0: the ground keeps its mirror of the sky.
    pub(crate) off: wgpu::BindGroup,
}

impl GroundMirror {
    fn buffer_bytes(&self) -> u64 {
        self.uniform.size() + self._off_uniform.size()
            + self.lights.buffer.as_ref().map_or(0, wgpu::Buffer::size)
    }
}

pub struct ReadyMirror {
    owner: Arc<()>,
    token: Arc<()>,
    samples: u32,
    /// The reflected camera (CameraUniform layout), separate from the scene's.
    camera: wgpu::Buffer,
    camera_bind: wgpu::BindGroup,
    /// The reflected camera for families that do not project through group 0:
    /// the facade kits' StoneTransforms (group 2) and the signal heads' View
    /// (group 1). Never the scene's buffers, so neither pass sees the other's.
    facade: wgpu::Buffer,
    signal: wgpu::Buffer,
    /// Their bind groups, made on first use for the family owner actually
    /// installed (layout/poses identity) and remade if that owner is replaced.
    binds: std::sync::Mutex<FamilyBinds>,
    /// Latest successfully submitted wet-mirror accepted-driver count.
    driver_instances:std::sync::atomic::AtomicU64,
}
#[derive(Default)]
pub(crate) struct FamilyBinds {
    facade: Option<(std::sync::Weak<()>, wgpu::BindGroup)>,
    signal: Option<(wgpu::Buffer, wgpu::BindGroup)>,
    /// Bind groups made so far (status; bounded by owner replacements).
    pub(crate) made: u64,
}
impl FamilyBinds {
    pub(crate) fn facade(&self) -> Option<&wgpu::BindGroup> {
        self.facade.as_ref().map(|(_, b)| b)
    }
    pub(crate) fn signal(&self) -> Option<&wgpu::BindGroup> {
        self.signal.as_ref().map(|(_, b)| b)
    }
}
/// One scene target's mirror: half its size, drawn with the scene's own
/// pipelines (same format and sample count), resolved for the ground to read.
pub struct MirrorTarget {
    mirror: Arc<()>,
    extent: [u32; 2],
    bytes: u64,
    _textures: Vec<wgpu::Texture>,
    pub(crate) color: wgpu::TextureView,
    pub(crate) resolve: Option<wgpu::TextureView>,
    pub(crate) depth: wgpu::TextureView,
    pub(crate) ground: wgpu::BindGroup,
}
impl MirrorTarget {
    pub const fn bytes(&self) -> u64 {
        self.bytes
    }
    pub const fn extent(&self) -> [u32; 2] {
        self.extent
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Status {
    pub samples: u32,
    pub camera_bytes: u64,
    /// The reflected StoneTransforms + signal View (retained with the owner).
    pub family_uniform_bytes: u64,
    /// Family bind groups made so far (owner first use and replacements).
    pub family_binds_made: u64,
    pub driver_instances:u64,
    pub ground_retained_bytes: u64,
    pub layer: &'static str,
}
/// Retained with the mirror owner: reflected camera, StoneTransforms, View.
pub const OWNER_BUFFER_BYTES: u64 = CAMERA_BYTES + FACADE_TRANSFORM_BYTES + SIGNAL_VIEW_BYTES;
/// Two possible current/candidate owner headers and the submitted/snapshot
/// scalars. DrawStats and every retained profiling Frame stay unchanged.
pub const DRIVER_HEADER_CPU_BYTES:usize=2*std::mem::size_of::<std::sync::atomic::AtomicU64>()+2*std::mem::size_of::<u64>();

fn ground_layout(d: &wgpu::Device, lights: &Receivers) -> wgpu::BindGroupLayout {
    let [relief_uniform, relief_maps, relief_sampler] = crate::ground_relief::layout_entries();
    let mut entries = vec![
        wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(GROUND_UNIFORM_BYTES),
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
            relief_uniform,
            relief_maps,
            relief_sampler,
    ];
    entries.extend(crate::ground_relief::cue_layout_entry(d));
    lights.extend_layout(&mut entries);
    d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Source ground wet mirror + relief/sky view (group 2)"),
        entries: &entries,
    })
}
fn ground_bind(d: &wgpu::Device, g: &GroundMirror, relief: &crate::ground_relief::Atlas, uniform: &wgpu::Buffer, view: &wgpu::TextureView, label: &str) -> wgpu::BindGroup {
    let [a, b, c] = relief.entries();
    let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(view) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&g.sampler) },
            a,
            b,
            c,
    ];
    entries.extend(relief.cue_entry());
    g.lights.bind(d, &g.layout, label, &entries)
}

impl ReadyMirror {
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn aa_key(&self)->&Arc<()>{&self.token}
    pub(crate) fn submitted_drivers(&self,count:u64){self.driver_instances.store(count,std::sync::atomic::Ordering::Relaxed);}
    pub const fn sample_count(&self) -> u32 {
        self.samples
    }
    pub(crate) fn check(&self, owner: &Arc<()>) -> Result<()> {
        ensure!(Arc::ptr_eq(&self.owner, owner), "mirror owner belongs to another renderer");
        Ok(())
    }
    pub(crate) fn check_target(&self, t: &MirrorTarget, frame: &MirrorFrame) -> Result<()> {
        ensure!(Arc::ptr_eq(&self.token, &t.mirror), "mirror target belongs to another mirror owner");
        ensure!(t.extent == frame.extent, "mirror target/frame extent mismatch");
        Ok(())
    }
    pub(crate) fn camera_bind(&self) -> &wgpu::BindGroup {
        &self.camera_bind
    }
    /// The reflected camera only (its own buffer): 80 B.
    pub(crate) fn upload(&self, queue: &wgpu::Queue, frame: &MirrorFrame) -> u64 {
        let camera = crate::CameraUniform { view_projection: frame.view_projection, eye: frame.eye };
        queue.write_buffer(&self.camera, 0, bytemuck::bytes_of(&camera));
        CAMERA_BYTES
    }
    /// Before any write of the frame: the reflected StoneTransforms and signal
    /// View built from this frame's checked scene state, and bind groups for
    /// the owners installed now. Returns what `upload_families` writes.
    pub(crate) fn prepare_families(
        &self,
        device: &wgpu::Device,
        frame: &MirrorFrame,
        stone: Option<(&crate::native_stone::ReadyNativeStone, &crate::native_stone::NativeStoneFrame)>,
        signals: Option<&crate::signal_heads::ReadySignalHeads>,
    ) -> Result<FamilyUploads> {
        let facade = stone.map(|(_, f)| frame.facade_transforms(f.transforms().bytes())).transpose()?;
        let signal = signals
            .filter(|s| s.status().heads > 0)
            .map(|s| {
                let (eye, controls) = s.mirror_staged();
                frame.signal_view(eye, controls)
            })
            .transpose()?;
        self.prepare_bindings(device,stone.map(|(kit,_)|kit),signals)?;
        Ok(FamilyUploads { facade, signal })
    }
    /// Cold prewarm for a probe's real installed owners, without fabricating a
    /// frame or writing the current scene's uniforms.
    pub(crate) fn prepare_bindings(&self,device:&wgpu::Device,stone:Option<&crate::native_stone::ReadyNativeStone>,signals:Option<&crate::signal_heads::ReadySignalHeads>)->Result<()>{
        let mut binds = self.binds.lock().map_err(|_| anyhow::anyhow!("mirror family bindings poisoned"))?;
        match stone {
            Some(kit) => {
                if !binds.facade.as_ref().is_some_and(|(t, _)| t.upgrade().is_some_and(|t| Arc::ptr_eq(&t, &kit.token))) {
                    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("Source mirror facade reflected StoneTransforms"),
                        layout: &kit.transform_layout,
                        entries: &[wgpu::BindGroupEntry { binding: 0, resource: self.facade.as_entire_binding() }],
                    });
                    binds.facade = Some((Arc::downgrade(&kit.token), bind));
                    binds.made += 1;
                }
            }
            None => binds.facade = None,
        }
        match signals {
            Some(s) => {
                if !binds.signal.as_ref().is_some_and(|(poses, _)| poses == s.mirror_key()) {
                    binds.signal = Some((s.mirror_key().clone(), s.mirror_bind(device, &self.signal)));
                    binds.made += 1;
                }
            }
            None => binds.signal = None,
        }
        Ok(())
    }
    /// The prepared family uploads (their own buffers): (bytes, calls).
    pub(crate) fn upload_families(&self, queue: &wgpu::Queue, u: &FamilyUploads) -> (u64, u64) {
        let (mut bytes, mut calls) = (0, 0);
        if let Some(f) = &u.facade {
            queue.write_buffer(&self.facade, 0, f);
            bytes += FACADE_TRANSFORM_BYTES;
            calls += 1;
        }
        if let Some(s) = &u.signal {
            queue.write_buffer(&self.signal, 0, s);
            bytes += SIGNAL_VIEW_BYTES;
            calls += 1;
        }
        (bytes, calls)
    }
    pub(crate) fn binds(&self) -> std::sync::MutexGuard<'_, FamilyBinds> {
        self.binds.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
/// One frame's reflected family uniforms, built before any write.
pub(crate) struct FamilyUploads {
    facade: Option<[u8; FACADE_TRANSFORM_BYTES as usize]>,
    signal: Option<[u8; SIGNAL_VIEW_BYTES as usize]>,
}
impl FamilyUploads {
    pub(crate) const fn facade_ready(&self) -> bool {
        self.facade.is_some()
    }
    pub(crate) const fn signal_ready(&self) -> bool {
        self.signal.is_some()
    }
}

impl Renderer {
    /// Called by every Source ground material before it builds its pipelines.
    pub(crate) async fn ensure_ground_mirror(&mut self) -> Result<()> {
        if self.ground_mirror.is_some() {
            return Ok(());
        }
        // Relief/sky view share group 2: the host's atlas, or a stand-in.
        self.ensure_ground_relief_layout()?;
        let relief = self.ground_relief_atlas()?;
        let d = &self.device;
        let oom = d.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = d.push_error_scope(wgpu::ErrorFilter::Validation);
        let lights = Receivers::new(d, &self.queue);
        let layout = ground_layout(d, &lights);
        let sampler = d.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source mirror linear clamp (LinearFilter, no mips)"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source ground mirror frame"),
            size: GROUND_UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let off_uniform = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Source ground mirror off"),
            contents: bytemuck::bytes_of(&GroundMirrorUniform::OFF),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let off_texture = d.create_texture_with_data(
            &self.queue,
            &wgpu::TextureDescriptor {
                label: Some("Source ground mirror off texel"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: HDR,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &[0; OFF_TEXTURE_BYTES as usize],
        );
        let [ra, rb, rc] = relief.entries();
        let view = off_texture.create_view(&Default::default());
        let mut entries = vec![
                wgpu::BindGroupEntry { binding: 0, resource: off_uniform.as_entire_binding() },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
                ra,
                rb,
                rc,
        ];
        entries.extend(relief.cue_entry());
        let off = lights.bind(d, &layout, "Source ground mirror off", &entries);
        let validation = validation.pop();
        let oom = oom.pop();
        let validation = validation.await;
        let oom = oom.await;
        ensure!(validation.is_none() && oom.is_none(), "ground mirror hook preparation failed: {validation:?} {oom:?}");
        self.ground_mirror = Some(GroundMirror {
            layout, sampler, uniform, _off_uniform: off_uniform, _off_texture: off_texture,
            off, lights,
        });
        Ok(())
    }
    pub(crate) fn ground_mirror_layout(&self) -> Result<&wgpu::BindGroupLayout> {
        Ok(&self.ground_mirror.as_ref().context("ground mirror hook not prepared")?.layout)
    }
    pub(crate) fn wet_receivers(&self) -> Result<&Receivers> {
        Ok(&self.ground_mirror.as_ref().context("wet ground hook not prepared")?.lights)
    }
    /// The mirror owner for this scene's sample count. Needs the Source ground
    /// hook (a prepared ground material): without ground nothing reads it.
    pub async fn prepare_source_mirror(&self,samples:u32)->Result<ReadyMirror>{self.prepare_mirror_camera(samples,true).await}
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) async fn prepare_probe_camera(&self)->Result<ReadyMirror>{self.prepare_mirror_camera(1,false).await}
    async fn prepare_mirror_camera(&self, samples: u32, match_scene:bool) -> Result<ReadyMirror> {
        ensure!(self.ground_mirror.is_some(), "mirror needs a prepared Source ground material");
        if match_scene&&let Some(scene) = &self.source_scene {
            ensure!(scene.sample_count() == samples, "mirror/scene sample count mismatch");
        }
        crate::source_scene::validate_multisample_formats(
            self.adapter.get_texture_format_features(HDR),
            self.adapter.get_texture_format_features(DEPTH),
            samples,
        )?;
        let d = &self.device;
        let oom = d.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = d.push_error_scope(wgpu::ErrorFilter::Validation);
        let camera = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source mirror reflected camera"),
            size: CAMERA_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let camera_bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source mirror reflected camera"),
            layout: &self.camera_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: camera.as_entire_binding() }],
        });
        let uniform = |label, size| {
            d.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let facade = uniform("Source mirror facade reflected StoneTransforms", FACADE_TRANSFORM_BYTES);
        let signal = uniform("Source mirror signal reflected View", SIGNAL_VIEW_BYTES);
        let validation = validation.pop();
        let oom = oom.pop();
        let validation = validation.await;
        let oom = oom.await;
        ensure!(validation.is_none() && oom.is_none(), "mirror owner preparation failed: {validation:?} {oom:?}");
        Ok(ReadyMirror {
            owner: Arc::clone(&self.lighting_owner),
            token: Arc::new(()),
            samples,
            camera,
            camera_bind,
            facade,
            signal,
            binds: std::sync::Mutex::default(),
            driver_instances:Default::default(),
        })
    }
    pub fn install_source_mirror(&mut self, ready: ReadyMirror) -> Result<()> {
        self.replace_source_mirror(ready).map(drop)
    }
    /// As install, returning the previous owner so a caller whose follow-up
    /// target preparation fails can put it back.
    pub fn replace_source_mirror(&mut self, ready: ReadyMirror) -> Result<Option<ReadyMirror>> {
        ready.check(&self.lighting_owner)?;
        if let Some(scene) = &self.source_scene {
            ensure!(scene.sample_count() == ready.samples, "mirror/scene sample count mismatch");
        }
        Ok(self.source_mirror.replace(ready))
    }
    pub fn restore_source_mirror(&mut self, previous: Option<ReadyMirror>) {
        self.source_mirror = previous;
    }
    /// Release the owner (setting back to none/lights). Targets prepared
    /// afterwards carry no mirror; older ones are simply not drawn into.
    pub fn deactivate_source_mirror(&mut self) -> Option<ReadyMirror> {
        self.source_mirror.take()
    }
    pub fn source_mirror_ready(&self) -> bool {
        self.source_mirror.is_some()
    }
    pub fn ground_mirror_ready(&self) -> bool {
        self.ground_mirror.is_some()
    }
    pub fn source_mirror_status(&self) -> Option<Status> {
        self.source_mirror.as_ref().map(|m| Status {
            samples: m.samples,
            camera_bytes: CAMERA_BYTES,
            family_uniform_bytes: FACADE_TRANSFORM_BYTES + SIGNAL_VIEW_BYTES,
            family_binds_made: m.binds().made,
            driver_instances:m.driver_instances.load(std::sync::atomic::Ordering::Relaxed),
            ground_retained_bytes: self.ground_mirror.as_ref().map_or(0, |g| g.buffer_bytes() + OFF_TEXTURE_BYTES),
            layer: "Source MIRROR_LAYER: facades/walls, standing trees, lamp models/posts/panes/glows, signals, road vehicles incl. seated drivers, two-wheelers and cranks, trams",
        })
    }
    pub(crate) fn check_mirror_target_samples(&self,samples:u32,aa:bool)->Result<()>{
        if let Some(m)=&self.source_mirror{m.check(&self.lighting_owner)?;ensure!(aa||m.samples==samples,"mirror/target sample count mismatch");}
        Ok(())
    }
    pub(crate) fn mirror_target_owner(&self)->Option<Arc<()>>{self.source_mirror.as_ref().map(|m|m.token.clone())}
}
/// New attachments only; binding the current ground atlas is a final checked
/// publication-thread step, so no old atlas/scene textures escape to a worker.
pub(crate) struct TargetPreparation {
    mirror:Arc<()>,extent:[u32;2],bytes:u64,textures:Vec<wgpu::Texture>,
    resolved:wgpu::TextureView,color:wgpu::TextureView,resolve:Option<wgpu::TextureView>,depth:wgpu::TextureView,
}
impl TargetPreparation {
    pub(crate) fn new(device:&wgpu::Device,mirror:Arc<()>,extent:[u32;2],samples:u32)->Result<Self>{
        let bytes = target_bytes(extent, samples)?;
        let [w, h] = mirror_extent(extent);
        let limits = device.limits();
        ensure!(w <= limits.max_texture_dimension_2d && h <= limits.max_texture_dimension_2d, "mirror extent limits");
        let make = |label, format, usage, samples| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let resolved = make(
            "Source mirror resolved HDR (ground reads)",
            HDR,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            1,
        );
        let depth = make("Source mirror depth", DEPTH, wgpu::TextureUsages::RENDER_ATTACHMENT, samples);
        let resolved_view = resolved.create_view(&Default::default());
        let depth_view = depth.create_view(&Default::default());
        let mut textures = vec![resolved, depth];
        let resolved=resolved_view.clone();
        let (color, resolve) = if samples > 1 {
            let ms = make("Source mirror multisampled HDR", HDR, wgpu::TextureUsages::RENDER_ATTACHMENT, samples);
            let view = ms.create_view(&Default::default());
            textures.push(ms);
            (view, Some(resolved_view))
        } else {
            (resolved_view, None)
        };
        Ok(Self{mirror,extent:[w,h],bytes,textures,resolved,color,resolve,depth:depth_view})
    }
    pub(crate) fn finish(self,r:&Renderer)->Result<MirrorTarget>{
        ensure!(r.source_mirror.as_ref().is_some_and(|m|Arc::ptr_eq(&m.token,&self.mirror)),"mirror owner changed before target binding");
        let g=r.ground_mirror.as_ref().context("mirror target needs the ground hook")?;
        let ground=ground_bind(&r.device,g,r.ground_relief_atlas()?,&g.uniform,&self.resolved,"Source ground mirror (this target)");
        Ok(MirrorTarget{mirror:self.mirror,extent:self.extent,bytes:self.bytes,_textures:self.textures,color:self.color,resolve:self.resolve,depth:self.depth,ground})
    }
}
impl Renderer {
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn publish_mirror_samples(&mut self,samples:u32){if let Some(m)=&mut self.source_mirror{m.samples=samples;}}
    /// Writes the ground's frame uniform for a drawn mirror (96 B). The caller
    /// checked the hook and built the uniform before any write of the frame.
    pub(crate) fn upload_ground_mirror(&self, ground: &GroundMirrorUniform) -> u64 {
        let Some(g) = &self.ground_mirror else { return 0 };
        self.queue.write_buffer(&g.uniform, 0, bytemuck::bytes_of(ground));
        GROUND_UNIFORM_BYTES
    }
    pub(crate) fn retained_source_mirror_buffer_bytes(&self) -> u64 {
        self.ground_mirror.as_ref().map_or(0, GroundMirror::buffer_bytes)
            + self.source_mirror.as_ref().map_or(0, |_| OWNER_BUFFER_BYTES)
    }
    pub(crate) fn retained_source_mirror_texture_bytes(&self) -> u64 {
        self.ground_mirror.as_ref().map_or(0, |_| OFF_TEXTURE_BYTES)
    }
}
