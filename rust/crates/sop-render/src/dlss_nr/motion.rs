//! Resolve conventional 0..1 depth and reproject into the previous rendered
//! frame. The first instance covers static geometry. Moving actors override
//! only the depth samples inside their oriented, model-space bounds.
use super::skin;
use super::{Renderer, Session};
use glam::{DMat4, DVec2, DVec3, Mat4};
use sop_core::Camera;
use sop_world::models::avatar::AvatarBodyUniform;
use wgpu::*;

const SHADER: &str = include_str!("../../../../shaders/dlss_nr_motion.wgsl");
const LIMIT: usize = 2048;
pub(super) fn cpu_bytes() -> usize {
    skin::CPU
        + 2 * CAPACITY.iter().sum::<usize>() * std::mem::size_of::<Actor>()
        + (LIMIT + 1) * std::mem::size_of::<Row>()
}
const VERTEX_BYTES: u64 = (LIMIT as u64 + 1) * std::mem::size_of::<Row>() as u64;
pub(super) fn gpu_bytes(width: u32, height: u32) -> u64 {
    // One shared allocation per plane, counted once across both Vulkan devices.
    // 2 RGBA16F + R32F + RG16F, plus the local resolve pair and instance data.
    u64::from(width) * u64::from(height) * 32 + VERTEX_BYTES + skin::GPU
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Row {
    rect: [f32; 4],
    previous: [[f32; 4]; 4],
    local: [[f32; 4]; 4],
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Group {
    Tram,
    Bus,
    Traffic,
    Heavy,
    Police,
    Ambulance,
    Fire,
    Cycles,
    Boat,
    Ferry,
    Funicular,
    Aircraft,
    Hatch,
    SecondHatch,
    Crowd,
    Middle,
    Detailed,
    Player,
}
const GROUPS: usize = Group::Player as usize + 1;
// Bound the independent history banks, including sparsely populated types.
const CAPACITY: [usize; GROUPS] = {
    let mut caps = [LIMIT; GROUPS];
    caps[Group::Hatch as usize] = 1;
    caps[Group::SecondHatch as usize] = 1;
    caps[Group::Player as usize] = 1;
    caps[Group::Police as usize] = 1024;
    caps[Group::Heavy as usize] = 1024;
    caps[Group::Ambulance as usize] = crate::ambulance_service::CAPACITY;
    caps[Group::Fire as usize] = crate::fire_service::CAPACITY;
    caps[Group::Cycles as usize] = crate::city_cycles::MAX_INSTANCES;
    caps[Group::Boat as usize] = 128;
    caps[Group::Ferry as usize] = 64;
    caps[Group::Funicular as usize] = 4;
    caps[Group::Aircraft as usize] = 64;
    caps
};
#[derive(Clone, Copy)]
pub(crate) struct Actor {
    key: (u64, usize),
    model: Mat4,
    low: [f32; 3],
    high: [f32; 3],
}
impl Actor {
    pub(crate) fn new(
        id: u64,
        part: usize,
        model: [[f32; 4]; 4],
        [low, high]: [[f32; 3]; 2],
    ) -> Self {
        Self {
            key: (id, part),
            model: Mat4::from_cols_array_2d(&model),
            low,
            high,
        }
    }
    pub(crate) fn from_world(
        id: u64,
        part: usize,
        model: [[f64; 4]; 4],
        bounds: [[f64; 3]; 2],
    ) -> Self {
        Self::new(
            id,
            part,
            model.map(|c| c.map(|x| x as f32)),
            bounds.map(|p| p.map(|x| x as f32)),
        )
    }
    pub(crate) fn person(id: u64, model: [[f32; 4]; 4], scale: f32) -> Self {
        // Body roots are published in render metres. Ignore scale baked into a
        // skin's basis, while retaining the actual rotation and visible size.
        let mut pose = Mat4::from_cols_array_2d(&model);
        for col in [&mut pose.x_axis, &mut pose.y_axis, &mut pose.z_axis] {
            *col = col.normalize_or_zero();
        }
        let size = 0.46 * scale;
        Self::new(
            id,
            0,
            pose.to_cols_array_2d(),
            [[-size, 0.025, -size], [size, 2.02 * scale, size]],
        )
    }
    pub(crate) fn car(id: u64, model: [[f32; 4]; 4]) -> Self {
        Self::new(id, 0, model, [[-2.15, 0.04, -0.98], [2.15, 1.65, 0.98]])
    }
}
#[derive(Default)]
pub(super) struct Tracks {
    current: [Vec<Actor>; GROUPS],
    previous: [Vec<Actor>; GROUPS],
    player: Option<Box<AvatarBodyUniform>>,
}
impl Session {
    pub(crate) fn player_pose(&mut self, pose: &AvatarBodyUniform) {
        if !self.failed {
            if let Some(current) = self.tracks.player.as_mut() {
                **current = *pose
            } else {
                self.tracks.player = Some(Box::new(*pose));
            }
            self.tracks
                .store(Group::Player, [Actor::person(0, pose.model, 1.)]);
        }
    }
}
impl Renderer {
    pub(crate) fn nr_reset_scene(&mut self) {
        if let Some(s) = self.dlss_nr.as_mut().and_then(|s| s.get_mut().ok()) {
            s.tracks = Tracks::default();
            s.previous = None;
        }
    }
    pub(crate) fn nr_actors(&mut self, group: Group, actors: impl IntoIterator<Item = Actor>) {
        if let Some(s) = self
            .dlss_nr
            .as_mut()
            .and_then(|s| s.get_mut().ok())
            .filter(|s| !s.failed)
        {
            s.tracks.store(group, actors);
        }
    }
}
impl Tracks {
    pub(super) fn people(&mut self, r: &Renderer) {
        self.store(
            Group::Crowd,
            r.simple_people.iter().flat_map(|b| b.nr_roots()),
        );
        self.store(
            Group::Detailed,
            r.city_avatars
                .iter()
                .chain(r.police_people.iter().flatten())
                .chain(r.medical_people.iter().flatten())
                .chain(r.refuse_people.iter().flatten())
                .chain(r.fire_people.iter().flatten())
                .flat_map(|b| b.nr_roots()),
        );
        if !r.detailed_avatar_visible || r.cockpit_self_hidden() {
            self.current[Group::Player as usize].clear();
        }
        if !r.original_hatch_visible {
            self.current[Group::Hatch as usize].clear();
        }
    }
    fn store(&mut self, group: Group, actors: impl IntoIterator<Item = Actor>) {
        let rows = &mut self.current[group as usize];
        rows.clear();
        let actors = actors.into_iter().take(CAPACITY[group as usize]);
        rows.reserve_exact(actors.size_hint().1.unwrap_or(CAPACITY[group as usize]));
        rows.extend(actors);
        rows.sort_unstable_by_key(|a| a.key);
        rows.dedup_by_key(|a| a.key);
    }
}

struct Reprojection {
    current: DMat4,
    inverse: DMat4,
    previous: DMat4,
    sky: DMat4,
}
fn vp(camera: Camera, aspect: f32) -> DMat4 {
    let (p, v) = camera.matrices(aspect);
    p * v
}
impl Reprojection {
    fn new(camera: Camera, old: Camera, aspect: f32) -> Self {
        let current = vp(camera, aspect);
        let previous = vp(old, aspect);
        let inverse = current.inverse();
        let delta = DVec3::from(old.eye) - DVec3::from(camera.eye);
        Self {
            current,
            inverse,
            previous,
            sky: previous * DMat4::from_translation(delta) * inverse,
        }
    }
    fn world(&self) -> Row {
        Row {
            rect: [-1., -1., 1., 1.],
            previous: (self.previous * self.inverse).as_mat4().to_cols_array_2d(),
            local: self.sky.as_mat4().to_cols_array_2d(),
        }
    }
    fn actor(&self, now: &Actor, old: &Actor) -> Option<Row> {
        if now.model == old.model || now.model.w_axis.distance_squared(old.model.w_axis) > 64.0 {
            return None;
        }
        let min = DVec3::from(now.low.map(f64::from));
        let max = DVec3::from(now.high.map(f64::from));
        let half = (max - min) * 0.5;
        if half.min_element() <= 0. || now.model.determinant().abs() < 1e-8 {
            return None;
        }
        let model = now.model.as_dmat4();
        let clip = self.current * model;
        let mut lo = DVec2::ONE;
        let mut hi = -DVec2::ONE;
        let mut front = false;
        let mut outside = 0b111111u8;
        for i in 0..8 {
            let p = clip
                * DVec3::new(
                    if i & 1 == 0 { min.x } else { max.x },
                    if i & 2 == 0 { min.y } else { max.y },
                    if i & 4 == 0 { min.z } else { max.z },
                )
                .extend(1.);
            // Reject volumes wholly outside one frustum plane even when
            // some corners are behind the camera (close passing trams).
            outside &= u8::from(p.x < -p.w)
                | u8::from(p.x > p.w) << 1
                | u8::from(p.y < -p.w) << 2
                | u8::from(p.y > p.w) << 3
                | u8::from(p.z < 0.) << 4
                | u8::from(p.z > p.w) << 5;
            if p.w <= 0. {
                lo = -DVec2::ONE;
                hi = DVec2::ONE;
            } else {
                front = true;
                let ndc = p.truncate().truncate() / p.w;
                lo = lo.min(ndc);
                hi = hi.max(ndc);
            }
        }
        lo = lo.max(-DVec2::ONE);
        hi = hi.min(DVec2::ONE);
        if outside != 0 || !front || lo.cmpge(hi).any() {
            return None;
        }
        let unproject = model.inverse() * self.inverse;
        let local =
            DMat4::from_scale(half.recip()) * DMat4::from_translation(-(min + half)) * unproject;
        let previous = self.previous * old.model.as_dmat4() * unproject;
        if !local.is_finite() || !previous.is_finite() {
            return None;
        }
        Some(Row {
            rect: [lo.x as f32, lo.y as f32, hi.x as f32, hi.y as f32],
            previous: previous.as_mat4().to_cols_array_2d(),
            local: local.as_mat4().to_cols_array_2d(),
        })
    }
}
impl Tracks {
    fn rows(&mut self, rows: &mut Vec<Row>, reproject: &Reprojection, reset: bool) {
        rows.clear();
        rows.push(reproject.world());
        for (now, old) in self.current.iter().zip(&mut self.previous) {
            if !reset {
                let mut prev = old.iter().peekable();
                for actor in now {
                    if rows.len() > LIMIT {
                        break;
                    }
                    while prev.peek().is_some_and(|p| p.key < actor.key) {
                        prev.next();
                    }
                    if let Some(p) = prev.peek().filter(|p| p.key == actor.key)
                        && let Some(row) = reproject.actor(actor, p)
                    {
                        rows.push(row);
                    }
                }
            }
            // Staging may be skipped on a held picture. Retain the current roots.
            old.clear();
            old.reserve_exact(now.len());
            old.extend_from_slice(now);
        }
    }
}
pub(super) struct Motion {
    pub depth: Texture,
    pub motion: Texture,
    targets: [TextureView; 2],
    bind: BindGroup,
    source: TextureView,
    pipeline: RenderPipeline,
    instances: Buffer,
    rows: Vec<Row>,
    skin: skin::Skin,
    pub skin_draws: usize,
}
pub(super) fn source_code(multisampled: bool) -> String {
    if multisampled {
        SHADER.into()
    } else {
        SHADER
            .replace("texture_depth_multisampled_2d", "texture_depth_2d")
            .replace("textureNumSamples(source_depth)", "1u")
    }
}
impl Motion {
    pub fn new(device: &Device, source: &TextureView) -> Self {
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("DLSS NR depth and motion"),
            source: ShaderSource::Wgsl(source_code(source.texture().sample_count() > 1).into()),
        });
        let formats = [TextureFormat::R32Float, TextureFormat::Rg16Float];
        let pipeline=device.create_render_pipeline(&RenderPipelineDescriptor{
            label:Some("DLSS NR scene reprojection"),
            layout:None,
            vertex:VertexState{
                module:&module,entry_point:Some("vs_main"),compilation_options:Default::default(),
                buffers:&[Some(VertexBufferLayout{
                    array_stride:std::mem::size_of::<Row>() as u64,
                    step_mode:VertexStepMode::Instance,
                    attributes:&wgpu::vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4,3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4,8=>Float32x4]
                })]
            },
            fragment:Some(FragmentState{
                module:&module,entry_point:Some("fs_main"),compilation_options:Default::default(),
                targets:&formats.map(|format|Some(ColorTargetState{format,blend:None,write_mask:ColorWrites::ALL}))
            }),
            primitive:PrimitiveState{topology:PrimitiveTopology::TriangleStrip,..Default::default()},
            depth_stencil:None,multisample:Default::default(),multiview_mask:None,cache:None
        });
        let bind = device.create_bind_group(&BindGroupDescriptor {
            label: Some("DLSS NR world depth"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[BindGroupEntry {
                binding: 0,
                resource: BindingResource::TextureView(source),
            }],
        });
        let [depth, motion] = formats.map(|format| {
            device.create_texture(&TextureDescriptor {
                label: Some("DLSS NR resolved inputs"),
                size: source.texture().size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
                view_formats: &[],
            })
        });
        let targets = [&depth, &motion].map(|t| t.create_view(&Default::default()));
        let instances = device.create_buffer(&BufferDescriptor {
            label: Some("DLSS NR actor transforms"),
            size: VERTEX_BYTES,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            depth,
            motion,
            targets,
            bind,
            source: source.clone(),
            pipeline,
            instances,
            rows: Vec::with_capacity(LIMIT + 1),
            skin: skin::Skin::new(device, source),
            skin_draws: 0,
        }
    }
    pub fn matches(&self, source: &TextureView) -> bool {
        &self.source == source
    }
    pub fn resolve(
        &mut self,
        r: &Renderer,
        camera: Camera,
        previous: Option<Camera>,
        aspect: f32,
        tracks: &mut Tracks,
    ) -> usize {
        let transform = Reprojection::new(camera, previous.unwrap_or(camera), aspect);
        tracks.rows(&mut self.rows, &transform, previous.is_none());
        self.skin.prepare(
            r,
            tracks.player.as_deref(),
            camera.matrix(aspect),
            previous.is_none(),
        );
        let bytes = bytemuck::cast_slice(&self.rows);
        r.queue.write_buffer(&self.instances, 0, bytes);
        r.record_upload(bytes.len() as u64, 1);
        let mut encoder = r.device.create_command_encoder(&Default::default());
        {
            let attachments = self.targets.each_ref().map(|view| {
                Some(RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                })
            });
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("DLSS NR motion and nearest depth"),
                color_attachments: &attachments,
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            pass.draw(0..4, 0..self.rows.len() as u32);
            self.skin_draws = self.skin.draw(&mut pass);
        }
        r.queue.submit([encoder.finish()]);
        self.rows.len() - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{DVec4, Vec3};
    fn camera(x: f64) -> Camera {
        Camera {
            eye: [x, 1., 0.],
            target: [x, 1., -1.],
            up: [0., 1., 0.],
            near: 0.1,
            fov: 90.,
        }
    }
    fn actor(id: u64, x: f32) -> Actor {
        Actor::car(
            id,
            Mat4::from_translation(Vec3::new(x, 0., -10.)).to_cols_array_2d(),
        )
    }
    fn apply(m: [[f32; 4]; 4], p: DVec4) -> DVec3 {
        let clip = Mat4::from_cols_array_2d(&m).as_dmat4() * p;
        clip.truncate() / clip.w
    }
    #[test]
    fn both_msaa_and_single_depth_parse_and_validate() {
        for msaa in [true, false] {
            let s = skin::Skin::source(msaa);
            let m = wgpu::naga::front::wgsl::parse_str(&s)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&s)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::empty(),
            )
            .validate(&m)
            .unwrap();
        }
    }
    #[test]
    fn camera_motion_is_backwards_in_pixels_and_sky_ignores_translation() {
        let p = Reprojection::new(camera(1.), camera(0.), 1.);
        let here = p.current * DVec4::new(1., 1., -10., 1.);
        let row = p.world();
        let delta = apply(row.previous, here).x * 500.;
        assert!((delta - 50.).abs() < 0.001, "{delta}");
        assert!(apply(row.local, here).x.abs() < 1e-5);
        let same = Reprojection::new(camera(1.), camera(1.), 1.);
        assert!(apply(same.world().previous, here).x.abs() < 1e-5);
    }
    #[test]
    fn depth_gate_rejects_occluders_and_uses_previous_object_pose() {
        let p = Reprojection::new(camera(0.), camera(0.), 1.);
        let row = p.actor(&actor(3, 0.), &actor(3, -1.)).unwrap();
        let at = |z| p.current * DVec4::new(0., 1., z, 1.);
        assert!(apply(row.local, at(-10.)).abs().max_element() < 1.);
        assert!(apply(row.local, at(-5.)).abs().max_element() > 1.);
        assert!(apply(row.local, at(-12.)).abs().max_element() > 1.);
        assert!((apply(row.previous, at(-10.)).x * 500. + 50.).abs() < 0.001);
        assert!(p.actor(&actor(3, 0.), &actor(3, -100.)).is_none());
        assert!(p.actor(&actor(3, 70.), &actor(3, 71.)).is_none());
    }
    #[test]
    fn held_pose_reorder_despawn_and_camera_cut_keep_history_coherent() {
        let p = Reprojection::new(camera(0.), camera(0.), 1.);
        let mut tracks = Tracks::default();
        let mut rows = Vec::new();
        tracks.store(Group::Traffic, [actor(1, 1.), actor(2, 2.)]);
        tracks.rows(&mut rows, &p, true);
        assert_eq!(rows.len(), 1);
        tracks.store(Group::Traffic, [actor(2, 3.), actor(1, 1.), actor(4, -2.)]);
        tracks.rows(&mut rows, &p, false);
        assert_eq!(rows.len(), 2);
        tracks.rows(&mut rows, &p, false);
        assert_eq!(rows.len(), 1);
        tracks.store(Group::Traffic, [actor(5, 2.)]);
        tracks.rows(&mut rows, &p, false);
        assert_eq!(rows.len(), 1);
        tracks.store(Group::Traffic, [actor(5, 1.)]);
        tracks.rows(&mut rows, &p, true);
        assert_eq!(rows.len(), 1);
        use super::super::camera_cut;
        assert!(!camera_cut(camera(0.), camera(0.5)));
        assert!(camera_cut(camera(0.), camera(25.)));
        assert!(camera_cut(
            camera(0.),
            Camera {
                target: [1., 1., 0.],
                ..camera(0.)
            }
        ));
        assert!(camera_cut(
            camera(0.),
            Camera {
                fov: 48.,
                ..camera(0.)
            }
        ));
    }
    #[test]
    fn vehicle_across_near_plane_does_not_cover_screen_when_off_camera() {
        let transform = Reprojection::new(camera(0.), camera(0.), 1.);
        let at = |x| {
            Actor::car(
                1,
                Mat4::from_translation(Vec3::new(x, 0., 0.)).to_cols_array_2d(),
            )
        };
        assert!(transform.actor(&at(10.), &at(9.)).is_none());
        assert!(transform.actor(&at(0.), &at(1.)).is_some());
    }
    #[test]
    fn separate_groups_and_independent_tram_segments_preserve_identities() {
        let mut tracks = Tracks::default();
        let p = Reprojection::new(camera(0.), camera(0.), 1.);
        let mut rows = Vec::new();
        let tram = |x| {
            let mut segment = actor(9, x);
            segment.key.1 = 1;
            [actor(9, -x), segment]
        };
        tracks.store(Group::Police, [actor(9, 0.)]);
        tracks.store(Group::Tram, tram(1.));
        tracks.rows(&mut rows, &p, true);
        tracks.store(Group::Police, [actor(9, 1.)]);
        tracks.store(Group::Tram, tram(2.));
        tracks.rows(&mut rows, &p, false);
        assert_eq!(rows.len(), 4);
        let point = p.current * DVec4::new(0., 1., -10., 1.);
        assert!(apply(rows[1].previous, point).x > 0.);
        assert!(apply(rows[2].previous, point).x < 0.);
    }
    #[test]
    fn shared_images_are_credited_once_at_every_scale() {
        use crate::source_scene::{SourceExtent, TargetQuote};
        let extent = SourceExtent::new(1152, 720).unwrap();
        let q = TargetQuote::new(extent, 4, true, true, false).unwrap();
        let nr = q.with_nr(extent, true);
        assert_eq!(nr.gpu - q.gpu, 1152 * 720 * 36 + VERTEX_BYTES + skin::GPU);
        assert_eq!(q.with_nr(extent, false).gpu, q.gpu);
        let small = crate::render_resolution::Resolution::new(0.75, None)
            .unwrap()
            .extent(extent, 1.)
            .unwrap();
        let scaled = TargetQuote::new(small, 1, false, false, false).unwrap();
        assert_eq!(
            scaled.with_nr(small, true).gpu - scaled.gpu,
            gpu_bytes(small.width(), small.height())
        );
    }
    #[test]
    #[ignore = "requires a Windows NVIDIA Vulkan adapter and exclusive game queue"]
    fn vulkan_depth_and_motion_pixels() {
        use crate::test_device::ready;
        let mut desc = InstanceDescriptor::new_without_display_handle();
        desc.backends = Backends::VULKAN;
        let instance = Instance::new(desc);
        let mut r = ready(Renderer::new_with_nr_device(
            &instance,
            None,
            &sop_world::Mesh::default(),
            crate::Profile::Native,
            true,
        ))
        .unwrap();
        let validation = r.device.push_error_scope(ErrorFilter::Validation);
        let size = Extent3d {
            width: 128,
            height: 128,
            depth_or_array_layers: 1,
        };
        let scene = camera(0.);
        let at = vp(scene, 1.) * DVec4::new(0., 1., -10., 1.);
        let d = (at.z / at.w) as f32;
        for samples in [1, 4] {
            let depth = r.device.create_texture(&TextureDescriptor {
                label: Some("NR test plane"),
                size,
                format: TextureFormat::Depth32Float,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
                dimension: TextureDimension::D2,
                mip_level_count: 1,
                sample_count: samples,
                view_formats: &[],
            });
            let view = depth.create_view(&Default::default());
            let mut enc = r.device.create_command_encoder(&Default::default());
            drop(enc.begin_render_pass(&RenderPassDescriptor {
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &view,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(d),
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            }));
            r.queue.submit([enc.finish()]);
            let mut inputs = Motion::new(&r.device, &view);
            let mut tracks = Tracks::default();
            let read = |tex: &Texture| {
                let buf = r.device.create_buffer(&BufferDescriptor {
                    label: None,
                    size: 512 * 128,
                    usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                let mut enc = r.device.create_command_encoder(&Default::default());
                enc.copy_texture_to_buffer(
                    tex.as_image_copy(),
                    TexelCopyBufferInfo {
                        buffer: &buf,
                        layout: TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(512),
                            rows_per_image: None,
                        },
                    },
                    size,
                );
                r.queue.submit([enc.finish()]);
                buf.slice(..)
                    .map_async(MapMode::Read, |result| result.unwrap());
                r.device
                    .poll(PollType::Wait {
                        submission_index: None,
                        timeout: Some(std::time::Duration::from_secs(10)),
                    })
                    .unwrap();
                buf.slice(..).get_mapped_range().unwrap().to_vec()
            };
            let vector = |bytes: &[u8], x: usize, y: usize| {
                let f = |i| half::f16::from_le_bytes([bytes[i], bytes[i + 1]]).to_f32();
                let i = y * 512 + x * 4;
                [f(i), f(i + 2)]
            };
            tracks.store(Group::Traffic, [actor(7, -1.)]);
            assert_eq!(inputs.resolve(&r, scene, None, 1., &mut tracks), 0);
            let actual_depth = read(&inputs.depth);
            assert!(
                actual_depth
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|v| f32::from_le_bytes(*v) == d)
            );
            assert_eq!(vector(&read(&inputs.motion), 64, 64), [0., 0.]);
            tracks.store(Group::Traffic, [actor(7, 0.)]);
            assert_eq!(inputs.resolve(&r, scene, Some(scene), 1., &mut tracks), 1);
            let data = read(&inputs.motion);
            let center = vector(&data, 64, 64);
            assert!(
                (center[0] + 6.4).abs() < 0.01 && center[1].abs() < 0.01,
                "{samples}x {center:?}"
            );
            assert_eq!(vector(&data, 96, 64), [0., 0.]);
            assert_eq!(
                inputs.resolve(&r, camera(1.), Some(scene), 1., &mut tracks),
                0
            );
            let moved = vector(&read(&inputs.motion), 96, 64);
            assert!(
                (moved[0] - 6.4).abs() < 0.01 && moved[1].abs() < 0.01,
                "{samples}x {moved:?}"
            );
            inputs
                .skin
                .test_joint(&r, scene.matrix(1.), &inputs.targets);
            let joints = read(&inputs.motion);
            let hand = vector(&joints, 64, 64);
            assert!(
                hand[0].abs() < 0.01 && (hand[1] + 6.4).abs() < 0.01,
                "{samples}x {hand:?}"
            );
            assert_eq!(vector(&joints, 96, 64), [0., 0.]);
            eprintln!(
                "{samples}x MSAA, depth {d}, car {center:?}, camera {moved:?}, joint {hand:?}"
            );
        }
        // Simulate process loss after the host has submitted the input
        // signal, but before any return semaphore has been submitted.
        struct Disconnect;
        impl crate::dlss_nr::Worker for Disconnect {
            fn start(&mut self, _: [u32; 2], _: crate::dlss_nr::Handles) -> anyhow::Result<()> {
                Ok(())
            }
            fn ready(&mut self) -> anyhow::Result<bool> {
                Ok(true)
            }
            fn frame(&mut self, reset: bool) -> anyhow::Result<()> {
                assert!(reset);
                anyhow::bail!("simulated worker exit")
            }
            fn stop(&mut self) {}
        }
        let create = |format, usage| {
            r.device.create_texture(&TextureDescriptor {
                label: Some("NR fallback fixture"),
                size,
                format,
                usage,
                dimension: TextureDimension::D2,
                mip_level_count: 1,
                sample_count: 1,
                view_formats: &[],
            })
        };
        let canvas = create(
            TextureFormat::Rgba8Unorm,
            TextureUsages::COPY_SRC | TextureUsages::COPY_DST,
        );
        let depth = create(
            TextureFormat::Depth32Float,
            TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
        )
        .create_view(&Default::default());
        let pixels = [7u8, 43, 189, 255].repeat(128 * 128);
        let layout = TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(512),
            rows_per_image: None,
        };
        r.queue
            .write_texture(canvas.as_image_copy(), &pixels, layout, size);
        r.enable_dlss_nr(Box::new(Disconnect));
        for _ in 0..2 {
            r.dlss_nr
                .as_ref()
                .unwrap()
                .lock()
                .unwrap()
                .process(&r, &canvas, &depth, scene, 1.);
            let status = r.dlss_nr_status().unwrap();
            assert!(status.failed && !status.active);
            assert_eq!(status.sessions, 1);
            assert_eq!(status.frames, 0);
        }
        let buffer = r.device.create_buffer(&BufferDescriptor {
            label: None,
            size: pixels.len() as u64,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = r.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            canvas.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout,
            },
            size,
        );
        r.queue.submit([enc.finish()]);
        buffer
            .slice(..)
            .map_async(MapMode::Read, |result| result.unwrap());
        r.device
            .poll(PollType::Wait {
                submission_index: None,
                timeout: Some(std::time::Duration::from_secs(10)),
            })
            .unwrap();
        assert!(&*buffer.slice(..).get_mapped_range().unwrap() == pixels.as_slice());
        eprintln!("All 16,384 original pixels survived worker disconnect and next frame");
        assert!(ready(validation.pop()).is_none());
    }
}
