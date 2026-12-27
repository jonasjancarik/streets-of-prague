//! Draws a station, its trains and its people, and joins the picture to the city's.
use crate::layout::*;
use crate::mesh::{self, Mesh};
use crate::sky::Day;
use crate::text::{self, Atlas};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4, vec4};
use wgpu::util::DeviceExt;
use wgpu::*;

pub const HDR: TextureFormat = TextureFormat::Rgba16Float;
pub const DEPTH: TextureFormat = TextureFormat::Depth32Float;
const LAMPS: usize = 16;
const FLIGHTS: usize = 64;
pub const THINGS: usize = 24;
pub const PEOPLE: usize = 160;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Scene {
    vp: Mat4,
    eye: Vec4,
    player: Vec4,
    sky: Vec4,
    misc: Vec4,
    lamps: [Vec4; LAMPS * 2],
    flights: [Vec4; FLIGHTS * 3],
    /// Zenith and haze, horizon and dark, ground, way to the sun and halls with glass, its beam.
    day: [Vec4; 5],
    /// Two halls with glass: place and way, half length to height, ridge to windows, spring to columns, columns.
    glass: [Vec4; 10],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Thing {
    pub model: Mat4,
    /// Doors on the left and right, half length.
    pub info: Vec4,
    pub light: [Vec4; 12],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Seam {
    undo: Mat4,
    eye: Vec4,
    grade: Vec4,
    edge: [Vec4; 32],
    /// The city's grade: shadows and saturation, lights and contrast, how much of it and of the glow.
    look: [Vec4; 3],
    /// The way to the sun and how dark its shadows are.
    sun: Vec4,
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Sun {
    map: Mat4,
    control: Vec4,
    count: Vec4,
    mouths: [Vec4; 8],
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Person {
    /// Feet and heading.
    pub at: Vec4,
    /// Two rows of the pose table, the way between them, size.
    pub pose: Vec4,
    pub light: Vec4,
    pub tint: Vec4,
}
/// The game's own street figures, handed over by whoever has them loaded.
pub struct Cast {
    pub size: [u32; 2],
    pub poses: Vec<u8>,
    /// 1024² with all its smaller levels.
    pub cloth: Vec<u8>,
    pub geometry: Vec<u8>,
    pub members: Vec<Member>,
}
impl Cast {
    pub fn street(a: sop_world::models::avatar::middle::Atlas, cloth: Vec<u8>) -> Self {
        let clip = |c: sop_world::models::avatar::middle::Clip| (c.row, c.frames, c.duration as f32);
        let members = a.members.iter().map(|(m, _)| Member { vertices: m.vertices, uv: m.uv, index: m.index, indices: m.indices, idle: clip(m.clips.idle), walk: clip(m.clips.walk) }).collect();
        Self { size: [a.width, a.height], poses: a.texels, cloth, geometry: a.geometry, members }
    }
}
#[derive(Clone, Copy)]
pub struct Member {
    pub vertices: usize,
    pub uv: usize,
    pub index: usize,
    pub indices: usize,
    /// (row, frames, seconds) of standing and walking.
    pub idle: (u32, u32, f32),
    pub walk: (u32, u32, f32),
}
pub struct Drawn {
    vertices: Buffer,
    indices: Buffer,
    solid: u32,
    clear: u32,
    pub bytes: u64,
}
pub struct View<'a> {
    pub vp: Mat4,
    pub eye: Vec3,
    /// Feet of whoever the player moves, and their heading.
    pub player: Vec3,
    pub yaw: f32,
    pub top: bool,
    /// How far above the player's feet the overhead view cuts.
    pub cut: f32,
    pub time: f32,
    pub day: Day,
    /// How much of the city's grade lies over the picture.
    pub graded: f32,
    pub exposure: f32,
    pub fade: f32,
    /// The city's depth for this frame, where it is drawn behind the station.
    pub city: Option<(&'a TextureView, u32)>,
    pub openings: &'a [&'a [Vec3]],
    /// The city's picture of the sun's shadows, the way there from the station's metres and its filter.
    pub sun: Option<(&'a TextureView, Mat4, f32)>,
    /// Kinds of the full bodies in the picture, by the slot of their pose.
    pub own: &'a [u8],
}
struct Targets {
    size: [u32; 2],
    colour: TextureView,
    depth: TextureView,
    flat: TextureView,
    /// What glows, at a quarter and twice at a sixteenth of the size.
    glow: [TextureView; 3],
}
/// The player's figure as the street draws it: its buffers, clothes and layouts.
pub struct OwnParts {
    pub pose_layout: BindGroupLayout,
    pub material_layout: BindGroupLayout,
    pub vertices: [Buffer; 2],
    pub indices: Buffer,
    pub draws: Vec<(BindGroup, std::ops::Range<u32>)>,
    pub buffers: [VertexBufferLayout<'static>; 2],
}
struct Own {
    pipeline: RenderPipeline,
    kinds: std::collections::HashMap<u8, OwnParts>,
    poses: Vec<(Buffer, BindGroup)>,
}
/// How many people can have a full body in one picture, the player first.
pub const BODIES: usize = 9;
/// The player's own kind; the street's people are 0..14.
pub const PLAYER: u8 = 255;
/// Bytes of the figure's pose; the last three rows hold its light.
pub const POSE: usize = 5376;
/// What every picture of a station reads.
struct Common {
    letters: TextureView,
    linear: Sampler,
    stuff: TextureView,
    grain: Sampler,
}
pub struct Painter {
    own: Option<Own>,
    module: ShaderModule,
    scene_layout: BindGroupLayout,
    solid: RenderPipeline,
    clear: RenderPipeline,
    thing_solid: RenderPipeline,
    thing_clear: RenderPipeline,
    person: RenderPipeline,
    person_layout: BindGroupLayout,
    finish: std::collections::HashMap<(usize, TextureFormat), RenderPipeline>,
    finish_shader: [ShaderModule; 2],
    glow: [RenderPipeline; 3],
    glow_layout: BindGroupLayout,

    scene: Buffer,
    hush: Echo,
    linear: Sampler,
    common: Common,
    fold: RenderPipeline,
    fold_layout: BindGroupLayout,
    seam: Buffer,
    sun: Buffer,
    sun_layout: BindGroupLayout,
    sun_sampler: Sampler,
    /// Without the city's shadows, for pictures of the surroundings.
    no_sun: BindGroup,
    things: Buffer,
    things_bind: BindGroup,
    people: Buffer,
    cast: Option<(BindGroup, Buffer, Vec<u64>, Buffer, Vec<Member>)>,
    empty: TextureView,
    targets: Option<Targets>,
    pub atlas: Atlas,
}
const STRIDE: u64 = 512;
/// Places whose surroundings polished surfaces mirror.
pub const PLACES: usize = 40;
const FOLD: u32 = 256;
const FOLDS: u32 = 6;
/// Pictures of the surroundings from places about a station.
pub struct Echo {
    bind: BindGroup,
    table: Buffer,
    all: Texture,
    /// Place and half length, axis and left wall, right wall, floor, ceiling.
    rows: Vec<[Vec4; 3]>,
    done: usize,
    /// Places still to be taken again, and the daylight they are taken in.
    stale: usize,
    sky: Day,
}
impl Echo {
    pub fn ready(&self) -> bool {
        self.done == self.rows.len()
    }
}
/// Where to listen: along every platform, middle vault and escalator, and at the joints of corridors.
fn places(s: &Station) -> Vec<[Vec4; 3]> {
    let mut out: Vec<[Vec4; 3]> = Vec::new();
    let mut add = |at: Vec3, axis: Vec3, half: f32| {
        if out.len() >= PLACES || !s.inside(at) {
            return;
        }
        let axis = axis.normalize_or(Vec3::X);
        let left = axis.truncate().perp().normalize_or(glam::Vec2::Y).extend(0.);
        let up = axis.cross(left);
        let far = |d: Vec3| [-0.45f32, 0., 0.45].iter().map(|k| s.sight(at, (d + axis * *k).normalize(), 30.)).fold(0.3, f32::max);
        out.push([at.extend(half), axis.extend(-far(-left)), vec4(far(left), -far(-up), far(up), 0.)]);
    };
    for h in &s.halls {
        let n = (h.length / 14.).round().max(1.) as i32;
        for i in 0..n {
            let u = ((i as f32 + 0.5) / n as f32 - 0.5) * h.length;
            for side in [-1i8, 1] {
                add(h.point(u, h.lane(side), h.floor(side) + 1.6), h.dir.extend(0.), h.length / n as f32 * 0.5);
            }
            if h.form == Form::Trivault && u > h.reach[0] && u < h.reach[1] {
                add(h.point(u, 0., h.z[0] + 1.6), h.dir.extend(0.), h.length / n as f32 * 0.5);
            }
        }
    }
    for i in &s.inclines {
        let n = (i.run() / 22.).ceil().clamp(1., 4.) as i32;
        for k in 0..n {
            add(i.point((k as f32 + 0.5) / n as f32 * i.run(), 0.) + Vec3::Z * 1.7, i.b - i.a, i.a.distance(i.b) / n as f32 * 0.5);
        }
    }
    for p in &s.places {
        add(*p + Vec3::Z * 1.5, Vec3::X, 4.);
    }
    out
}
fn upload(device: &Device, m: &Mesh) -> Drawn {
    let mut all = m.indices.clone();
    all.extend(&m.clear);
    let vertices = device.create_buffer_init(&util::BufferInitDescriptor { label: Some("metro vertices"), contents: bytemuck::cast_slice(&m.vertices), usage: BufferUsages::VERTEX });
    let indices = device.create_buffer_init(&util::BufferInitDescriptor { label: Some("metro indices"), contents: bytemuck::cast_slice(&all), usage: BufferUsages::INDEX });
    Drawn { bytes: vertices.size() + indices.size(), vertices, indices, solid: m.indices.len() as u32, clear: m.clear.len() as u32 }
}
impl Painter {
    pub fn new(device: &Device, queue: &Queue) -> Self {
        let atlas = Atlas::new();
        let module = device.create_shader_module(ShaderModuleDescriptor { label: Some("metro station"), source: ShaderSource::Wgsl(concat!(include_str!("station.wgsl"), "\n", include_str!("own.wgsl")).into()) });
        let finish_shader = ["texture_depth_2d", "texture_depth_multisampled_2d"].map(|t| {
            device.create_shader_module(ShaderModuleDescriptor { label: Some("metro finish"), source: ShaderSource::Wgsl(include_str!("finish.wgsl").replace("CITY", t).into()) })
        });
        let uniform = |binding, visibility, dynamic, size| BindGroupLayoutEntry { binding, visibility, ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: dynamic, min_binding_size: BufferSize::new(size) }, count: None };
        let texture = |binding, visibility, filterable| BindGroupLayoutEntry { binding, visibility, ty: BindingType::Texture { sample_type: TextureSampleType::Float { filterable }, view_dimension: TextureViewDimension::D2, multisampled: false }, count: None };
        let sampler = |binding| BindGroupLayoutEntry { binding, visibility: ShaderStages::FRAGMENT, ty: BindingType::Sampler(SamplerBindingType::Filtering), count: None };
        let scene_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("metro scene"), entries: &[uniform(0, ShaderStages::VERTEX_FRAGMENT, false, size_of::<Scene>() as u64), texture(1, ShaderStages::FRAGMENT, true), sampler(2),
            BindGroupLayoutEntry { binding: 3, visibility: ShaderStages::FRAGMENT, ty: BindingType::Texture { sample_type: TextureSampleType::Float { filterable: true }, view_dimension: TextureViewDimension::D2Array, multisampled: false }, count: None },
            uniform(4, ShaderStages::FRAGMENT, false, (PLACES * 48) as u64),
            BindGroupLayoutEntry { binding: 5, visibility: ShaderStages::FRAGMENT, ty: BindingType::Texture { sample_type: TextureSampleType::Float { filterable: true }, view_dimension: TextureViewDimension::D2Array, multisampled: false }, count: None }, sampler(6)] });
        let things_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("metro things"), entries: &[uniform(0, ShaderStages::VERTEX, true, size_of::<Thing>() as u64)] });
        let person_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("metro people"), entries: &[texture(0, ShaderStages::VERTEX, false), texture(1, ShaderStages::FRAGMENT, true), sampler(2)] });
        let sun_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("metro sun"), entries: &[uniform(0, ShaderStages::FRAGMENT, false, size_of::<Sun>() as u64),
            BindGroupLayoutEntry { binding: 1, visibility: ShaderStages::FRAGMENT, ty: BindingType::Texture { sample_type: TextureSampleType::Depth, view_dimension: TextureViewDimension::D2, multisampled: false }, count: None },
            BindGroupLayoutEntry { binding: 2, visibility: ShaderStages::FRAGMENT, ty: BindingType::Sampler(SamplerBindingType::Comparison), count: None }] });
        let plain = device.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&scene_layout), None, None, Some(&sun_layout)], immediate_size: 0 });
        let with_thing = device.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&scene_layout), Some(&things_layout), None, Some(&sun_layout)], immediate_size: 0 });
        let with_person = device.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&scene_layout), Some(&person_layout), None, Some(&sun_layout)], immediate_size: 0 });
        let make = |layout: &PipelineLayout, vs: &str, fs: &str, buffers: &[Option<VertexBufferLayout>], clear: bool, cull: Option<Face>| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(vs),
                layout: Some(layout),
                vertex: VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers },
                fragment: Some(FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(ColorTargetState {
                        format: HDR,
                        blend: clear.then_some(BlendState { color: BlendState::ALPHA_BLENDING.color, alpha: BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::OneMinusSrcAlpha, operation: BlendOperation::Add } }),
                        write_mask: ColorWrites::ALL,
                    })],
                }),
                primitive: PrimitiveState { cull_mode: cull, ..Default::default() },
                depth_stencil: Some(DepthStencilState { format: DEPTH, depth_write_enabled: Some(!clear), depth_compare: Some(CompareFunction::LessEqual), stencil: Default::default(), bias: Default::default() }),
                multisample: MultisampleState { count: 4, ..Default::default() },
                multiview_mask: None,
                cache: None,
            })
        };
        let mesh = [Some(mesh::LAYOUT)];
        let row = vertex_attr_array![1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4];
        let person_buffers = [
            Some(VertexBufferLayout { array_stride: 4, step_mode: VertexStepMode::Vertex, attributes: &vertex_attr_array![0 => Unorm16x2] }),
            Some(VertexBufferLayout { array_stride: size_of::<Person>() as u64, step_mode: VertexStepMode::Instance, attributes: &row }),
        ];
        let back = Some(Face::Back);
        let buffer = |label, size, usage| device.create_buffer(&BufferDescriptor { label: Some(label), size, usage: usage | BufferUsages::COPY_DST, mapped_at_creation: false });
        let scene = buffer("metro scene", size_of::<Scene>() as u64, BufferUsages::UNIFORM);
        let things = buffer("metro things", STRIDE * THINGS as u64, BufferUsages::UNIFORM);
        let letters = device.create_texture_with_data(
            queue,
            &TextureDescriptor {
                label: Some("metro letters"),
                size: Extent3d { width: text::SIDE, height: text::SIDE, depth_or_array_layers: 1 },
                mip_level_count: 6, sample_count: 1, dimension: TextureDimension::D2, format: TextureFormat::R8Unorm,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, view_formats: &[],
            },
            util::TextureDataOrder::LayerMajor,
            &levels(&atlas.pixels, text::SIDE as usize, 6),
        );
        let linear = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, mipmap_filter: MipmapFilterMode::Linear, ..Default::default() });
        let common = Common { letters: letters.create_view(&Default::default()), linear: linear.clone(), stuff: crate::stuff::texture(device, queue), grain: crate::stuff::sampler(device) };
        let fold_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("metro echo"), entries: &[
            BindGroupLayoutEntry { binding: 0, visibility: ShaderStages::FRAGMENT, ty: BindingType::Texture { sample_type: TextureSampleType::Float { filterable: true }, view_dimension: TextureViewDimension::D2Array, multisampled: false }, count: None },
            sampler(1), uniform(2, ShaderStages::FRAGMENT, false, 16)] });
        let folding = device.create_shader_module(ShaderModuleDescriptor { label: Some("metro echo"), source: ShaderSource::Wgsl(include_str!("echo.wgsl").into()) });
        let fold = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("metro echo"),
            layout: Some(&device.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&fold_layout)], immediate_size: 0 })),
            vertex: VertexState { module: &folding, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(FragmentState { module: &folding, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(HDR.into())] }),
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None, cache: None,
        });
        let glow_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some("metro glow"), entries: &[uniform(0, ShaderStages::FRAGMENT, false, 96), texture(1, ShaderStages::FRAGMENT, true), sampler(2)] });
        let glowing = device.create_shader_module(ShaderModuleDescriptor { label: Some("metro glow"), source: ShaderSource::Wgsl(include_str!("glow.wgsl").into()) });
        let glow_way = device.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&glow_layout)], immediate_size: 0 });
        let glow = ["fs_bright", "fs_down", "fs_wide"].map(|fs| device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("metro glow"),
            layout: Some(&glow_way),
            vertex: VertexState { module: &glowing, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(FragmentState { module: &glowing, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(HDR.into())] }),
            primitive: Default::default(), depth_stencil: None, multisample: Default::default(), multiview_mask: None, cache: None,
        }));
        let hush = echo(device, &scene_layout, &scene, &common, Vec::new());
        let things_bind = device.create_bind_group(&BindGroupDescriptor { label: Some("metro things"), layout: &things_layout, entries: &[BindGroupEntry { binding: 0, resource: BindingResource::Buffer(BufferBinding { buffer: &things, offset: 0, size: BufferSize::new(size_of::<Thing>() as u64) }) }] });
        let empty = device.create_texture(&TextureDescriptor { label: None, size: Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: DEPTH, usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT, view_formats: &[] }).create_view(&Default::default());
        let sun = buffer("metro sun", size_of::<Sun>() as u64, BufferUsages::UNIFORM);
        let sun_sampler = device.create_sampler(&SamplerDescriptor { label: Some("metro sun"), compare: Some(CompareFunction::LessEqual), mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..Default::default() });
        let dim = device.create_buffer_init(&util::BufferInitDescriptor { label: Some("metro sun"), contents: bytemuck::bytes_of(&Sun::zeroed()), usage: BufferUsages::UNIFORM });
        let no_sun = sun_bind(device, &sun_layout, &dim, &empty, &sun_sampler);
        Self {
            sun,
            sun_sampler,
            no_sun,
            sun_layout,
            solid: make(&plain, "vs", "fs", &mesh, false, back),
            clear: make(&plain, "vs", "fs", &mesh, true, back),
            thing_solid: make(&with_thing, "vs_thing", "fs", &mesh, false, back),
            thing_clear: make(&with_thing, "vs_thing", "fs", &mesh, true, back),
            person: make(&with_person, "vs_person", "fs_person", &person_buffers, false, None),
            person_layout,
            finish: Default::default(),
            finish_shader,
            glow,
            glow_layout,

            seam: buffer("metro seam", size_of::<Seam>() as u64, BufferUsages::UNIFORM),
            people: buffer("metro people", (PEOPLE * size_of::<Person>()) as u64, BufferUsages::VERTEX),
            cast: None,
            scene_layout,
            scene,
            hush,
            linear,
            common,
            fold,
            fold_layout,
            things,
            things_bind,
            empty,
            targets: None,
            atlas,
            own: None,
            module,
        }
    }
    /// Whether the player's figure on hand is still the one with these indices.
    pub fn owns(&self, indices: &Buffer) -> bool {
        self.own.as_ref().and_then(|o| o.kinds.get(&PLAYER)).is_some_and(|k| k.indices == *indices)
    }
    pub fn knows(&self, kind: u8) -> bool {
        self.own.as_ref().is_some_and(|o| o.kinds.contains_key(&kind))
    }
    pub fn set_own(&mut self, device: &Device, kind: u8, parts: OwnParts) {
        // Everybody's layouts are alike, so one pipeline draws them all.
        if kind == PLAYER || self.own.is_none() {
            let kinds = self.own.take().map(|o| o.kinds).unwrap_or_default();
            let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&self.scene_layout), Some(&parts.pose_layout), Some(&parts.material_layout), Some(&self.sun_layout)], immediate_size: 0 });
            let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("vs_own"),
                layout: Some(&layout),
                vertex: VertexState { module: &self.module, entry_point: Some("vs_own"), compilation_options: Default::default(), buffers: &parts.buffers.clone().map(Some) },
                fragment: Some(FragmentState { module: &self.module, entry_point: Some("fs_own"), compilation_options: Default::default(), targets: &[Some(HDR.into())] }),
                primitive: Default::default(),
                depth_stencil: Some(DepthStencilState { format: DEPTH, depth_write_enabled: Some(true), depth_compare: Some(CompareFunction::LessEqual), stencil: Default::default(), bias: Default::default() }),
                multisample: MultisampleState { count: 4, ..Default::default() },
                multiview_mask: None,
                cache: None,
            });
            let poses = (0..BODIES).map(|_| {
                let pose = device.create_buffer(&BufferDescriptor { label: Some("metro body"), size: POSE as u64, usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST, mapped_at_creation: false });
                let bind = device.create_bind_group(&BindGroupDescriptor { label: Some("metro body"), layout: &parts.pose_layout, entries: &[BindGroupEntry { binding: 0, resource: pose.as_entire_binding() }] });
                (pose, bind)
            }).collect();
            self.own = Some(Own { pipeline, kinds, poses });
        }
        if let Some(o) = &mut self.own { o.kinds.insert(kind, parts); }
    }
    /// A body's pose for the next picture, and what light falls on it.
    pub fn pose_own(&self, queue: &Queue, slot: usize, kind: u8, pose: &[u8], light: Vec4) -> bool {
        let Some(o) = self.own.as_ref().filter(|o| pose.len() <= POSE && !pose.is_empty() && o.kinds.contains_key(&kind)) else { return false };
        let Some((buffer, _)) = o.poses.get(slot) else { return false };
        queue.write_buffer(buffer, 0, pose);
        queue.write_buffer(buffer, POSE as u64 - 48, bytemuck::bytes_of(&light));
        true
    }
    pub fn upload(&self, device: &Device, m: &Mesh) -> Drawn {
        upload(device, m)
    }
    pub fn echo(&self, device: &Device, s: &Station) -> Echo {
        echo(device, &self.scene_layout, &self.scene, &self.common, places(s))
    }
    /// Takes the next few pictures; a station is finished over several frames.
    pub fn listen(&self, device: &Device, queue: &Queue, e: &mut Echo, station: &Station, parts: &[&Drawn], day: &Day, count: usize) -> Option<CommandBuffer> {
        if e.ready() && e.stale == 0 && ((e.sky.share - day.share).abs().max_element() > 0.12 * e.sky.share.max_element().max(0.3) || e.sky.city.to_sun.dot(day.city.to_sun) < 0.99) {
            // The day outside has changed: the same places once more, one by one.
            e.stale = e.rows.len();
        }
        if e.ready() && e.stale == 0 {
            return None;
        }
        if e.done == 0 || e.stale == e.rows.len() {
            e.sky = *day;
        }
        let day = e.sky;
        const SIDE: u32 = 256;
        let texture = |samples, layers, format, usage| device.create_texture(&TextureDescriptor { label: Some("metro echo"), size: Extent3d { width: SIDE, height: SIDE, depth_or_array_layers: layers }, mip_level_count: 1, sample_count: samples, dimension: TextureDimension::D2, format, usage: usage | TextureUsages::RENDER_ATTACHMENT, view_formats: &[] });
        let msaa = texture(4, 1, HDR, TextureUsages::empty()).create_view(&Default::default());
        let depth = texture(4, 1, DEPTH, TextureUsages::empty()).create_view(&Default::default());
        let mut enc = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("metro echo") });
        for _ in 0..count {
            if e.ready() && e.stale == 0 {
                break;
            }
            let row = if e.ready() { e.rows.len() - e.stale } else { e.done };
            let at = e.rows[row][0].truncate();
            let faces = texture(1, 6, HDR, TextureUsages::TEXTURE_BINDING);
            let ways = [(Vec3::X, Vec3::Z), (-Vec3::X, Vec3::Z), (Vec3::Y, Vec3::Z), (-Vec3::Y, Vec3::Z), (Vec3::Z, Vec3::X), (-Vec3::Z, Vec3::X)];
            for (k, (f, up)) in ways.into_iter().enumerate() {
                let mut scene = Scene {
                    vp: Mat4::perspective_rh(2. * 1.02f32.atan(), 1., 0.05, 400.) * Mat4::look_to_rh(at, f, up),
                    eye: at.extend(0.), player: at.extend(0.), sky: day.share.extend(1.), misc: vec4(9., 0., 0., 1.),
                    lamps: [Vec4::ZERO; LAMPS * 2], flights: [Vec4::ZERO; FLIGHTS * 3], day: outside(&day), glass: [Vec4::ZERO; 10],
                };
                flights(&mut scene, station);
                glass(&mut scene, station);
                let own = device.create_buffer_init(&util::BufferInitDescriptor { label: Some("metro echo"), contents: bytemuck::bytes_of(&scene), usage: BufferUsages::UNIFORM });
                let quiet = scene_bind(device, &self.scene_layout, &own, &self.common, &self.hush.all, &self.hush.table);
                let view = faces.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2), base_array_layer: k as u32, array_layer_count: Some(1), ..Default::default() });
                let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                    label: Some("metro echo"),
                    color_attachments: &[Some(RenderPassColorAttachment { view: &msaa, depth_slice: None, resolve_target: Some(&view), ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Discard } })],
                    depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &depth, depth_ops: Some(Operations { load: LoadOp::Clear(1.), store: StoreOp::Discard }), stencil_ops: None }),
                    ..Default::default()
                });
                pass.set_bind_group(0, &quiet, &[]);
                pass.set_bind_group(3, &self.no_sun, &[]);
                for clear in [false, true] {
                    pass.set_pipeline(if clear { &self.clear } else { &self.solid });
                    for d in parts {
                        paint(&mut pass, d, clear);
                    }
                }
            }
            let seen = faces.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() });
            for level in 0..FOLDS {
                let fold = [level as f32 * 0.16, (FOLD >> level) as f32, 0., 0.];
                let own = device.create_buffer_init(&util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&fold), usage: BufferUsages::UNIFORM });
                let bind = device.create_bind_group(&BindGroupDescriptor { label: None, layout: &self.fold_layout, entries: &[
                    BindGroupEntry { binding: 0, resource: BindingResource::TextureView(&seen) },
                    BindGroupEntry { binding: 1, resource: BindingResource::Sampler(&self.linear) },
                    BindGroupEntry { binding: 2, resource: own.as_entire_binding() },
                ] });
                let view = e.all.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2), base_mip_level: level, mip_level_count: Some(1), base_array_layer: row as u32, array_layer_count: Some(1), ..Default::default() });
                let mut pass = enc.begin_render_pass(&RenderPassDescriptor { label: Some("metro echo"), color_attachments: &[Some(RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Store } })], ..Default::default() });
                pass.set_pipeline(&self.fold);
                pass.set_bind_group(0, &bind, &[]);
                pass.draw(0..3, 0..1);
            }
            if e.ready() { e.stale -= 1 } else { e.done += 1 }
        }
        queue.write_buffer(&e.table, 0, bytemuck::cast_slice(&e.rows[..e.done]));
        Some(enc.finish())
    }
    pub fn members(&self) -> &[Member] {
        self.cast.as_ref().map_or(&[], |c| &c.4)
    }
    pub fn set_cast(&mut self, device: &Device, queue: &Queue, c: &Cast) {
        let texture = |[width, height]: [u32; 2], levels, format, data: &[u8]| {
            device.create_texture_with_data(queue, &TextureDescriptor { label: Some("metro people"), size: Extent3d { width, height, depth_or_array_layers: 1 }, mip_level_count: levels, sample_count: 1, dimension: TextureDimension::D2, format, usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, view_formats: &[] }, util::TextureDataOrder::LayerMajor, data).create_view(&Default::default())
        };
        let poses = texture(c.size, 1, TextureFormat::Rgba16Float, &c.poses);
        let cloth = texture([1024, 1024], 11, TextureFormat::Rgba8UnormSrgb, &c.cloth);
        let sampler = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, mipmap_filter: MipmapFilterMode::Linear, anisotropy_clamp: 4, ..Default::default() });
        let bind = device.create_bind_group(&BindGroupDescriptor { label: Some("metro people"), layout: &self.person_layout, entries: &[
            BindGroupEntry { binding: 0, resource: BindingResource::TextureView(&poses) },
            BindGroupEntry { binding: 1, resource: BindingResource::TextureView(&cloth) },
            BindGroupEntry { binding: 2, resource: BindingResource::Sampler(&sampler) },
        ] });
        let mut uv = Vec::new();
        let mut at = Vec::new();
        for m in &c.members {
            at.push(uv.len() as u64);
            uv.extend_from_slice(&c.geometry[m.uv * 2..][..m.vertices * 4]);
        }
        let uv = device.create_buffer_init(&util::BufferInitDescriptor { label: Some("metro people"), contents: &uv, usage: BufferUsages::VERTEX });
        let index = device.create_buffer_init(&util::BufferInitDescriptor { label: Some("metro people"), contents: &c.geometry, usage: BufferUsages::INDEX });
        self.cast = Some((bind, uv, at, index, c.members.clone()));
    }
    fn fit(&mut self, device: &Device, size: [u32; 2]) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let make = |size: [u32; 2], format, samples, usage| device.create_texture(&TextureDescriptor { label: Some("metro picture"), size: Extent3d { width: size[0].max(1), height: size[1].max(1), depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: samples, dimension: TextureDimension::D2, format, usage: usage | TextureUsages::RENDER_ATTACHMENT, view_formats: &[] }).create_view(&Default::default());
        let part = |k: u32| make([size[0].div_ceil(k), size[1].div_ceil(k)], HDR, 1, TextureUsages::TEXTURE_BINDING);
        let glow = [part(4), part(16), part(16)];
        let make = |format, samples, usage| make(size, format, samples, usage);
        self.targets = Some(Targets { glow, size, colour: make(HDR, 4, TextureUsages::empty()), depth: make(DEPTH, 4, TextureUsages::TEXTURE_BINDING), flat: make(HDR, 1, TextureUsages::TEXTURE_BINDING) });
    }
    /// Lets go of the big targets while nobody is underground.
    pub fn rest(&mut self) {
        self.targets = None;
    }
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, device: &Device, queue: &Queue, out: (&TextureView, TextureFormat), size: [u32; 2], v: &View, station: Option<(&Station, &[&Drawn], &Echo)>, things: &[(&Drawn, Thing)], people: &[(usize, Person)]) -> CommandBuffer {
        self.fit(device, size);
        let mut scene = Scene {
            vp: v.vp,
            eye: v.eye.extend(v.time),
            player: v.player.extend(v.top as u8 as f32),
            sky: v.day.share.extend(0.),
            misc: vec4(v.cut, 0., v.city.is_some() as u8 as f32, 0.),
            lamps: [Vec4::ZERO; LAMPS * 2],
            flights: [Vec4::ZERO; FLIGHTS * 3],
            day: outside(&v.day),
            glass: [Vec4::ZERO; 10],
        };
        if let Some((s, _, echo)) = station {
            scene.sky.w = echo.done as f32;
            // The lamps whose mirror images matter: the nearest ones, fading at the end of the list.
            let mut near: Vec<(f32, &Lamp)> = s.lamps.iter().filter(|l| (l.at.z - v.player.z).abs() < 9.).map(|l| (l.at.distance_squared(v.eye), l)).collect();
            let count = near.len().min(LAMPS);
            if near.len() > LAMPS {
                near.select_nth_unstable_by(LAMPS, |a, b| a.0.total_cmp(&b.0));
            }
            let edge = if near.len() > LAMPS { near[LAMPS].0.sqrt() } else { f32::MAX };
            for (i, (d, l)) in near[..count].iter().enumerate() {
                let fade = ((edge - d.sqrt()) / (edge * 0.25)).clamp(0., 1.);
                scene.lamps[i * 2] = l.at.extend(l.along.length());
                scene.lamps[i * 2 + 1] = (l.colour * 1.4 * fade).extend(l.along.y.atan2(l.along.x));
            }
            scene.misc.y = count as f32;
            flights(&mut scene, s);
            glass(&mut scene, s);
        }
        queue.write_buffer(&self.scene, 0, bytemuck::bytes_of(&scene));
        let things = &things[..things.len().min(THINGS)];
        for (i, (_, t)) in things.iter().enumerate() {
            queue.write_buffer(&self.things, i as u64 * STRIDE, bytemuck::bytes_of(t));
        }
        // People of one identity share a draw.
        let mut rows: Vec<Person> = Vec::with_capacity(people.len());
        let mut runs: Vec<(usize, u32, u32)> = Vec::new();
        for k in 0..self.members().len() {
            let start = rows.len() as u32;
            rows.extend(people.iter().take(PEOPLE).filter(|p| p.0 == k).map(|p| p.1));
            if rows.len() as u32 > start {
                runs.push((k, start, rows.len() as u32));
            }
        }
        if !rows.is_empty() {
            queue.write_buffer(&self.people, 0, bytemuck::cast_slice(&rows));
        }
        let mut seam = Seam { undo: v.vp.inverse(), eye: v.eye.extend(v.city.is_some() as u8 as f32), grade: vec4(v.exposure, v.openings.len().min(4) as f32, v.fade, !out.1.is_srgb() as u8 as f32), edge: [Vec4::ZERO; 32], look: [v.day.city.shadow.extend(v.day.city.sat), v.day.city.light.extend(v.day.city.contrast), vec4(v.graded, v.day.city.glow as u8 as f32, 0., 0.)], sun: Vec4::ZERO };
        // How a shadow on level paving looks next to the sunlit part, on the finished picture.
        let direct = scene.day[4].truncate().element_sum() * 2.1 * v.day.city.to_sun.z.max(0.);
        seam.sun = v.day.city.to_sun.extend(1. - (v.day.share.element_sum() / (v.day.share.element_sum() + direct)).powf(0.55));
        let mut sun = Sun { map: v.sun.map_or(Mat4::ZERO, |s| s.1), control: vec4(v.sun.map_or(0., |s| s.2), v.sun.is_some() as u8 as f32, v.day.city.wet, v.day.city.snow), ..Sun::zeroed() };
        if let Some((s, ..)) = station {
            let mut near: Vec<&Exit> = s.exits.iter().filter(|e| e.opening.len() > 2).collect();
            near.sort_by(|a, b| a.at.distance_squared(v.eye).total_cmp(&b.at.distance_squared(v.eye)));
            for (m, e) in sun.mouths.chunks_exact_mut(2).zip(&near) { m.copy_from_slice(&crate::entrance::mouth(e)); }
            sun.count.x = near.len().min(4) as f32;
        }
        queue.write_buffer(&self.sun, 0, bytemuck::bytes_of(&sun));
        let shadows = v.sun.map_or(&self.empty, |s| s.0);
        let sun_bind = sun_bind(device, &self.sun_layout, &self.sun, shadows, &self.sun_sampler);
        for (e, o) in seam.edge.chunks_exact_mut(8).zip(v.openings) {
            for (e, p) in e.iter_mut().zip(*o) { *e = p.extend(o.len().min(8) as f32); }
        }
        queue.write_buffer(&self.seam, 0, bytemuck::bytes_of(&seam));
        let kind = match v.city { None => 0, Some((_, 1)) => 1, Some(_) => 2 };
        let pipeline = self.finish.entry((kind, out.1)).or_insert_with(|| {
            let module = &self.finish_shader[(kind == 2) as usize];
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some("metro finish"),
                layout: None,
                vertex: VertexState { module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                fragment: Some(FragmentState { module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format: out.1, blend: (kind > 0).then_some(BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: ColorWrites::ALL })] }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        });
        let t = self.targets.as_ref().expect("fitted");
        let finish_bind = device.create_bind_group(&BindGroupDescriptor { label: None, layout: &pipeline.get_bind_group_layout(0), entries: &[
            BindGroupEntry { binding: 0, resource: self.seam.as_entire_binding() },
            BindGroupEntry { binding: 1, resource: BindingResource::TextureView(&t.flat) },
            BindGroupEntry { binding: 2, resource: BindingResource::TextureView(&t.depth) },
            BindGroupEntry { binding: 3, resource: BindingResource::TextureView(v.city.map_or(&self.empty, |c| c.0)) },
            BindGroupEntry { binding: 4, resource: BindingResource::TextureView(&t.glow[0]) },
            BindGroupEntry { binding: 5, resource: BindingResource::TextureView(&t.glow[2]) },
            BindGroupEntry { binding: 6, resource: BindingResource::Sampler(&self.linear) },
            BindGroupEntry { binding: 7, resource: self.sun.as_entire_binding() },
            BindGroupEntry { binding: 8, resource: BindingResource::TextureView(shadows) },
            BindGroupEntry { binding: 9, resource: BindingResource::Sampler(&self.sun_sampler) },
        ] });
        let mut enc = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("metro") });
        {
            let alpha = if v.city.is_some() && v.openings.iter().any(|o| v.eye.z > o[0].z) { 0. } else { 1. };
            // Until the street over the stairs is there, its daylight is.
            let sky = v.city.is_none() && !v.top && station.is_some_and(|(s, ..)| s.exits.iter().any(|e| !e.opening.is_empty() && v.eye.z > e.at.z - 5. && v.eye.distance(e.at) < 25.));
            let back = if sky { v.day.city.horizon * v.day.scale * 0.9 } else { Vec3::new(0.004, 0.005, 0.007) * alpha as f32 }.as_dvec3();
            let back = Color { r: back.x, g: back.y, b: back.z, a: alpha };
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("metro station"),
                color_attachments: &[Some(RenderPassColorAttachment { view: &t.colour, depth_slice: None, resolve_target: Some(&t.flat), ops: Operations { load: LoadOp::Clear(back), store: StoreOp::Discard } })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &t.depth, depth_ops: Some(Operations { load: LoadOp::Clear(1.), store: StoreOp::Store }), stencil_ops: None }),
                ..Default::default()
            });
            pass.set_bind_group(3, &sun_bind, &[]);
            pass.set_bind_group(0, station.map_or(&self.hush.bind, |s| &s.2.bind), &[]);
            let parts = station.map_or(&[][..], |s| s.1);
            for clear in [false, true] {
                pass.set_pipeline(if clear { &self.clear } else { &self.solid });
                for d in parts {
                    paint(&mut pass, d, clear);
                }
                if !clear && let Some((bind, uv, at, index, members)) = &self.cast {
                    pass.set_pipeline(&self.person);
                    pass.set_bind_group(1, bind, &[]);
                    pass.set_vertex_buffer(1, self.people.slice(..));
                    pass.set_index_buffer(index.slice(..), IndexFormat::Uint16);
                    for &(k, a, b) in &runs {
                        pass.set_vertex_buffer(0, uv.slice(at[k]..));
                        pass.draw_indexed(members[k].index as u32..(members[k].index + members[k].indices) as u32, 0, a..b);
                    }
                }
                if !clear && let Some(o) = &self.own {
                    if !v.own.is_empty() { pass.set_pipeline(&o.pipeline); }
                    for (kind, (_, pose)) in v.own.iter().zip(&o.poses) {
                        let Some(k) = o.kinds.get(kind) else { continue };
                        pass.set_bind_group(1, pose, &[]);
                        for (i, b) in k.vertices.iter().enumerate() { pass.set_vertex_buffer(i as u32, b.slice(..)); }
                        pass.set_index_buffer(k.indices.slice(..), IndexFormat::Uint32);
                        for (cloth, range) in &k.draws {
                            pass.set_bind_group(2, cloth, &[]);
                            pass.draw_indexed(range.clone(), 0, 0..1);
                        }
                    }
                }
                pass.set_pipeline(if clear { &self.thing_clear } else { &self.thing_solid });
                for (i, (d, _)) in things.iter().enumerate() {
                    pass.set_bind_group(1, &self.things_bind, &[(i as u64 * STRIDE) as u32]);
                    paint(&mut pass, d, clear);
                }
            }
        }
        if v.day.city.glow {
            for (i, (from, to)) in [(&t.flat, &t.glow[0]), (&t.glow[0], &t.glow[1]), (&t.glow[1], &t.glow[2])].into_iter().enumerate() {
                let bind = device.create_bind_group(&BindGroupDescriptor { label: Some("metro glow"), layout: &self.glow_layout, entries: &[
                    BindGroupEntry { binding: 0, resource: self.seam.as_entire_binding() },
                    BindGroupEntry { binding: 1, resource: BindingResource::TextureView(from) },
                    BindGroupEntry { binding: 2, resource: BindingResource::Sampler(&self.linear) },
                ] });
                let mut pass = enc.begin_render_pass(&RenderPassDescriptor { label: Some("metro glow"), color_attachments: &[Some(RenderPassColorAttachment { view: to, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Store } })], ..Default::default() });
                pass.set_pipeline(&self.glow[i]);
                pass.set_bind_group(0, &bind, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        {
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("metro finish"),
                color_attachments: &[Some(RenderPassColorAttachment { view: out.0, depth_slice: None, resolve_target: None, ops: Operations { load: if kind > 0 { LoadOp::Load } else { LoadOp::Clear(Color::BLACK) }, store: StoreOp::Store } })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &finish_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        enc.finish()
    }
}
fn paint(pass: &mut RenderPass, d: &Drawn, clear: bool) {
    let range = if clear { d.solid..d.solid + d.clear } else { 0..d.solid };
    if range.is_empty() {
        return;
    }
    pass.set_vertex_buffer(0, d.vertices.slice(..));
    pass.set_index_buffer(d.indices.slice(..), IndexFormat::Uint32);
    pass.draw_indexed(range, 0, 0..1);
}
fn levels(base: &[u8], mut side: usize, count: usize) -> Vec<u8> {
    let mut all = base.to_vec();
    let mut last = base.to_vec();
    for _ in 1..count {
        let half = side / 2;
        let next: Vec<u8> = (0..half * half).map(|i| {
            let (x, y) = (i % half * 2, i / half * 2);
            ((last[y * side + x] as u32 + last[y * side + x + 1] as u32 + last[(y + 1) * side + x] as u32 + last[(y + 1) * side + x + 1] as u32) / 4) as u8
        }).collect();
        all.extend(&next);
        last = next;
        side = half;
    }
    all
}
fn flights(scene: &mut Scene, s: &Station) {
    for (i, f) in s.inclines.iter().take(FLIGHTS).enumerate() {
        scene.flights[i * 3] = f.a.extend(f.run());
        scene.flights[i * 3 + 1] = f.b.extend(ESCALATOR_SPEED * f.run() / f.a.distance(f.b));
    }
}
fn outside(d: &Day) -> [Vec4; 5] {
    let c = &d.city;
    // Low sun reddens and reaches in; under the horizon there is none.
    let beam = c.sun * d.scale * 0.24 * (c.to_sun.z * 12.).clamp(0., 1.);
    [(c.zenith * d.scale * 0.6).extend(c.haze), (c.horizon * d.scale * 0.6).extend(c.dark), ((c.sky * 0.75 + c.sun * 0.17) * d.scale * 0.6).extend(0.), c.to_sun.extend(0.), beam.extend(0.)]
}
fn glass(scene: &mut Scene, s: &Station) {
    let mut n = 0;
    for h in &s.halls {
        let Some(g) = h.panes().filter(|_| n < 2) else { continue };
        let rows: Vec<f32> = h.columns.iter().map(|c| c.y.abs()).collect();
        let mut along: Vec<f32> = h.columns.iter().map(|c| c.x).collect();
        along.sort_by(f32::total_cmp);
        along.dedup_by(|a, b| (*a - *b).abs() < 0.2);
        let columns = if along.len() > 1 { vec4(along[0], along[1] - along[0], rows[0], 0.35) } else { Vec4::ZERO };
        scene.glass[n * 5] = vec4(h.at.x, h.at.y, h.dir.x, h.dir.y);
        scene.glass[n * 5 + 1] = vec4(h.length * 0.5, g.half, h.z[0], h.height);
        scene.glass[n * 5 + 2] = vec4(g.ridge, g.spring, g.band[0], g.band[1]);
        scene.glass[n * 5 + 3] = vec4(g.sides[0] as u8 as f32, g.sides[1] as u8 as f32, 0., 0.);
        scene.glass[n * 5 + 4] = columns;
        n += 1;
    }
    scene.day[3].w = n as f32;
}
fn sun_bind(device: &Device, layout: &BindGroupLayout, sun: &Buffer, shadows: &TextureView, sampler: &Sampler) -> BindGroup {
    device.create_bind_group(&BindGroupDescriptor { label: Some("metro sun"), layout, entries: &[
        BindGroupEntry { binding: 0, resource: sun.as_entire_binding() },
        BindGroupEntry { binding: 1, resource: BindingResource::TextureView(shadows) },
        BindGroupEntry { binding: 2, resource: BindingResource::Sampler(sampler) },
    ] })
}
fn scene_bind(device: &Device, layout: &BindGroupLayout, scene: &Buffer, common: &Common, all: &Texture, table: &Buffer) -> BindGroup {
    let view = all.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() });
    device.create_bind_group(&BindGroupDescriptor { label: Some("metro scene"), layout, entries: &[
        BindGroupEntry { binding: 0, resource: scene.as_entire_binding() },
        BindGroupEntry { binding: 1, resource: BindingResource::TextureView(&common.letters) },
        BindGroupEntry { binding: 2, resource: BindingResource::Sampler(&common.linear) },
        BindGroupEntry { binding: 3, resource: BindingResource::TextureView(&view) },
        BindGroupEntry { binding: 4, resource: table.as_entire_binding() },
        BindGroupEntry { binding: 5, resource: BindingResource::TextureView(&common.stuff) },
        BindGroupEntry { binding: 6, resource: BindingResource::Sampler(&common.grain) },
    ] })
}
fn echo(device: &Device, layout: &BindGroupLayout, scene: &Buffer, common: &Common, rows: Vec<[Vec4; 3]>) -> Echo {
    let side = if rows.is_empty() { 32 } else { FOLD };
    let all = device.create_texture(&TextureDescriptor { label: Some("metro echo"), size: Extent3d { width: side, height: side, depth_or_array_layers: rows.len().max(1) as u32 }, mip_level_count: FOLDS, sample_count: 1, dimension: TextureDimension::D2, format: HDR, usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT, view_formats: &[] });
    let table = device.create_buffer(&BufferDescriptor { label: Some("metro echo"), size: (PLACES * 48) as u64, usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST, mapped_at_creation: false });
    Echo { bind: scene_bind(device, layout, scene, common, &all, &table), table, all, rows, done: 0, stale: 0, sky: Day::default() }
}
