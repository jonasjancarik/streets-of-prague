//! Retained standing tram wires, traction poles and wall rosettes (source
//! src/wires.ts), one GPU entry per streamed tile ticket. Geometry comes from
//! sop_world tram_wires (CPU, retained across GPU loss); this bank only owns
//! buffers, pipelines and its material uniform. No collision or physics.
//!
//! Inputs stay explicit: the device and layouts at construction, one tile's
//! geometry at install, the wear value when it changes, and the pass plus the
//! camera matrix at draw. Pipelines, bind groups and buffers are created at
//! construction/install only; drawing allocates nothing.
//!
//! The module names only `super::{ground_bags, source_scene}` so a carrier test
//! can compile it by path before the crate declares it.
crate::antialiasing::visit::fields!(ReadyTramWires; legacy, source);
crate::antialiasing::visit::fields!(Pipelines; wires, poles, actors, garlands);
use super::{
    ground_bags,
    source_scene::{SCENE_FORMAT, SourceProfile},
};
use anyhow::Context;
use sop_world::{
    chunks::Chunk,
    streaming::{Ticket, TileId},
};
use std::collections::BTreeMap;
use wgpu::util::DeviceExt;

/// Resident tiles and their vertex bytes. A 3x3..5x5 neighbourhood of real
/// tram tiles uses well under 1 MiB (praha 44_63: 1734 wire + 9120 pole vertices).
pub const MAX_TILES: usize = 128;
pub const MAX_GPU_BYTES: u64 = 64 * 1024 * 1024;
pub const WIRE_STRIDE: u64 = 12;
pub const GARLAND_STRIDE: u64 = 28;
pub const POLE_STRIDE: u64 = 28;
#[path="tram_wires/poles.rs"]
mod poles;
pub use poles::{ACTOR_GPU_BYTES,ACTOR_GPU_ALLOWANCE_BYTES,ACTOR_UPLOAD_BYTES,ACTOR_METADATA_BYTES,PoleView};

const MATERIAL_BYTES: u64 = 48;
pub(crate) type Beams = [[f32; 12]; 4];
const NO_BEAMS: Beams = [[0.; 12]; 4];
const GLINT_MATERIAL_BYTES: u64 = MATERIAL_BYTES + std::mem::size_of::<Beams>() as u64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid(&'static str),
    Limit(&'static str),
    /// The exact ticket is already resident.
    Duplicate,
    /// Another generation of the tile is resident: retire it first.
    TileResident,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(w) => write!(f, "tram wire bank: invalid {w}"),
            Self::Limit(w) => write!(f, "tram wire bank: {w} exceeds its budget"),
            Self::Duplicate => write!(f, "tram wire bank: ticket already resident"),
            Self::TileResident => write!(
                f,
                "tram wire bank: another generation of the tile is resident"
            ),
        }
    }
}
impl std::error::Error for Error {}

/// One tile's prepared wires, borrowed from sop_world tram_wires::PreparedWires
/// (`wires`, `poles`, `bounds`).
#[derive(Clone, Copy)]
pub struct Geometry<'a> {
    pub wires: &'a [[f32; 3]],
    pub garlands: &'a [[f32; 7]],
    /// [position xyz, normal xyz, wear_h].
    pub poles: &'a [[f32; 7]],
    pub bounds: Option<[[f32; 3]; 2]>,
}

/// Source material colours (linear): sop_world tram_wires::linear_rgb of
/// WIRE_SRGB and POLE_SRGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colours {
    pub wire: [f32; 3],
    pub pole: [f32; 3],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrawCounts {
    pub draws: u64,
    pub triangles: u64,
    pub tiles: u64,
    pub culled: u64,
    pub pole_actors:u64,
}

struct Stream<B> {
    buffer: B,
    vertices: u32,
}
struct Resident<B> {
    wires: Option<Stream<B>>,
    garlands: Option<Stream<B>>,
    poles: Option<Stream<B>>,
    bounds: [[f32; 3]; 2],
    bytes: u64,
}
impl<B> Resident<B> {
    fn visible(&self, view_projection: [[f32; 4]; 4]) -> bool {
        // Vec::new does not allocate: the shared conservative chunk test.
        Chunk {
            vertices: Vec::new(),
            indices: Vec::new(),
            bounds: self.bounds,
            double_sided: false,
            visibility: Default::default(),
            material: Default::default(),
            role: Default::default(),
        }
        .visible(view_projection)
    }
}

/// Ticket ownership, caps and culling, independent of the buffer type.
pub struct Bank<B> {
    tiles: BTreeMap<Ticket, Resident<B>>,
    bytes: u64,
    beam_allowance: u64,
}
impl<B> Default for Bank<B> {
    fn default() -> Self {
        Self {
            tiles: BTreeMap::new(),
            bytes: 0,
            beam_allowance: 0,
        }
    }
}
impl<B> Bank<B> {
    /// Validates, then uploads both streams and makes the tile resident at
    /// once; on any refusal nothing is uploaded or changed. An empty tile is
    /// resident with nothing to draw, so its ticket still records ownership.
    fn plan_install(&self, ticket: Ticket, g: Geometry<'_>) -> Result<([[f32; 3]; 2], u64), Error> {
        if self.tiles.contains_key(&ticket) {
            return Err(Error::Duplicate);
        }
        if self.tiles.keys().any(|t| t.tile == ticket.tile) {
            return Err(Error::TileResident);
        }
        if self.tiles.len() >= MAX_TILES {
            return Err(Error::Limit("resident tiles"));
        }
        if !g.wires.len().is_multiple_of(3) || !g.poles.len().is_multiple_of(3) {
            return Err(Error::Invalid("incomplete triangle list"));
        }
        let empty = g.wires.is_empty() && g.poles.is_empty() && g.garlands.is_empty();
        let bounds = match g.bounds {
            None if empty => [[0.; 3]; 2],
            Some(b)
                if !empty
                    && b.iter().flatten().all(|v| v.is_finite())
                    && (0..3).all(|k| b[0][k] <= b[1][k]) =>
            {
                b
            }
            _ => return Err(Error::Invalid("bounds")),
        };
        let inside = |p: &[f32]| {
            (0..3).all(|k| p[k].is_finite() && bounds[0][k] <= p[k] && p[k] <= bounds[1][k])
        };
        if !g.wires.iter().all(|p| inside(&p[..]))
            || !g
                .poles
                .iter()
                .all(|p| inside(&p[..3]) && p[3..].iter().all(|v| v.is_finite()))
        {
            return Err(Error::Invalid("vertex outside bounds"));
        }
        if !g.garlands.iter().all(|p| inside(&p[..3]) && inside(&p[3..6]) && matches!(p[6],0.|1.)) {
            return Err(Error::Invalid("garland instance"));
        }
        let bytes = g.wires.len() as u64 * WIRE_STRIDE + g.poles.len() as u64 * POLE_STRIDE
            + g.garlands.len() as u64 * GARLAND_STRIDE;
        if g.wires.len() > u32::MAX as usize
            || g.poles.len() > u32::MAX as usize
            || self.bytes + bytes + ACTOR_GPU_ALLOWANCE_BYTES + MATERIAL_BYTES + self.beam_allowance > MAX_GPU_BYTES
        {
            return Err(Error::Limit("vertex bytes"));
        }
        Ok((bounds, bytes))
    }
    pub fn validate_install(&self, ticket: Ticket, g: Geometry<'_>) -> Result<(), Error> {
        self.plan_install(ticket, g).map(|_| ())
    }
    pub fn install(
        &mut self,
        ticket: Ticket,
        g: Geometry<'_>,
        mut upload: impl FnMut(&'static str, &[u8]) -> B,
    ) -> Result<(), Error> {
        let (bounds, bytes) = self.plan_install(ticket, g)?;
        let mut stream = |label, data: &[u8], vertices: usize| {
            (vertices > 0).then(|| Stream {
                buffer: upload(label, data),
                vertices: vertices as u32,
            })
        };
        let wires = stream(
            "standing tram contact and span wires",
            bytemuck::cast_slice(g.wires),
            g.wires.len(),
        );
        let poles = stream(
            "standing tram poles and rosettes",
            bytemuck::cast_slice(g.poles),
            g.poles.len(),
        );
        let garlands = stream("Source Christmas lights", bytemuck::cast_slice(g.garlands), g.garlands.len());
        self.tiles.insert(
            ticket,
            Resident {
                wires,
                garlands,
                poles,
                bounds,
                bytes,
            },
        );
        self.bytes += bytes;
        Ok(())
    }
    /// The exact ticket only; a newer generation is never retired by an old one.
    pub fn retire(&mut self, ticket: Ticket) -> bool {
        let Some(r) = self.tiles.remove(&ticket) else {
            return false;
        };
        self.bytes -= r.bytes;
        true
    }
    /// Every generation of the tile.
    pub fn retire_tile(&mut self, tile: TileId) -> usize {
        let before = self.tiles.len();
        let bytes = &mut self.bytes;
        self.tiles.retain(|t, r| {
            let keep = t.tile != tile;
            if !keep {
                *bytes -= r.bytes;
            }
            keep
        });
        before - self.tiles.len()
    }
    pub fn clear(&mut self) {
        self.tiles.clear();
        self.bytes = 0;
    }
    pub fn contains(&self, ticket: Ticket) -> bool {
        self.tiles.contains_key(&ticket)
    }
    pub fn tickets(&self) -> impl Iterator<Item = Ticket> + '_ {
        self.tiles.keys().copied()
    }
    pub fn len(&self) -> usize {
        self.tiles.len()
    }
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }
    pub fn bytes(&self) -> u64 {
        self.bytes
    }
    /// Visits the drawable streams of the tiles in view, in ticket order:
    /// (wires, poles) per tile. Returns (tiles visited, tiles culled). No
    /// allocation.
    pub fn visit<'s>(&'s self,view_projection:[[f32;4];4],mut each:impl FnMut(Option<(&'s B,u32)>,Option<(&'s B,u32)>))->(u64,u64){
        self.visit_tickets(view_projection,|_,wires,poles|each(wires,poles))
    }
    pub fn visit_tickets<'s>(
        &'s self,
        view_projection: [[f32; 4]; 4],
        mut each: impl FnMut(Ticket,Option<(&'s B, u32)>, Option<(&'s B, u32)>),
    ) -> (u64, u64) {
        let (mut tiles, mut culled) = (0, 0);
        for (ticket,r) in &self.tiles {
            if r.wires.is_none() && r.poles.is_none() {
                continue;
            }
            if !r.visible(view_projection) {
                culled += 1;
                continue;
            }
            tiles += 1;
            let s = |s: &'s Option<Stream<B>>| s.as_ref().map(|s| (&s.buffer, s.vertices));
            each(*ticket,s(&r.wires), s(&r.poles));
        }
        (tiles, culled)
    }
}

/// The shader for the legacy surface (None) or a source scene profile.
pub fn shader(profile: Option<SourceProfile>) -> anyhow::Result<String> {
    wire_shader(profile, false)
}

pub(crate) fn wire_shader(profile: Option<SourceProfile>, glints: bool) -> anyhow::Result<String> {
    // The source lighting/atmosphere prefix of the World family, as the
    // stop-sign poles take it: everything before the camera block.
    let prefix = match profile {
        None => String::new(),
        Some(p) => {
            let code = ground_bags::shader(Some(p))?;
            code[..code
                .find("struct Camera")
                .context("source light prefix moved")?]
                .to_owned()
        }
    };
    let signs = include_str!("../../../shaders/stop_signs.wgsl");
    let begin = signs.find("fn wear_hash").context("stop-sign wear moved")?;
    let end = signs[begin..]
        .find("@fragment")
        .context("stop-sign wear end moved")?
        + begin;
    let wear = &signs[begin..end];
    let source_wear=if profile.is_some(){wear.replace("material.control.z);","material.control.z*select(1.,0.,light.sun.w>.5));")}else{wear.to_owned()};
    anyhow::ensure!(
        wear.contains("fn pole_wear(") && wear.contains("material.control.z"),
        "stop-sign pole wear contract moved"
    );
    let lambert = if profile.is_some() {
        "return source_lambert(c,n,w);"
    } else {
        "return c*(.48+.52*max(dot(n,normalize(vec3(-.4,.8,.3))),0.));"
    };
    let fog = if profile == Some(SourceProfile::BaseLightingAtmosphereNoPost) {
        "return source_apply_fog(c,depth);"
    } else {
        "return c;"
    };
    let basic = r#"struct WireOut {@builtin(position) clip:vec4<f32>,@location(0) depth:f32};
@vertex fn vs_wire(@location(0) position:vec3<f32>)->WireOut{
 var out:WireOut;out.clip=camera.view_projection*vec4(position,1.);out.depth=out.clip.w;return out;
}
@fragment fn fs_wire(in:WireOut)->@location(0) vec4<f32>{return wire_fog(vec4(material.wire.rgb,1.),in.depth);}"#;
    let code = include_str!("../../../shaders/tram_wires.wgsl")
        .replace("WIRE_BEAMS", if glints { "beams:array<vec4<f32>,12>," } else { "" })
        .replace("WIRE_BODY", if glints { include_str!("../../../shaders/wire_glints.wgsl") } else { basic })
        .replace("LAMBERT_BODY", lambert)
        .replace("FOG_BODY", fog)
        .replace("WEAR_FUNCTIONS", &source_wear);
    Ok(format!("{prefix}\n{code}"))
}

fn layouts() -> [wgpu::VertexBufferLayout<'static>; 2] {
    const WIRE: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![0 => Float32x3];
    const POLE: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32];
    [
        wgpu::VertexBufferLayout {
            array_stride: WIRE_STRIDE,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &WIRE,
        },
        wgpu::VertexBufferLayout {
            array_stride: POLE_STRIDE,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &POLE,
        },
    ]
}

/// The scene the bank draws into.
#[derive(Clone, Copy)]
pub struct SourceTarget<'a> {
    pub profile: SourceProfile,
    /// The shared lighting (or lighting+atmosphere) layout bound at group 3.
    pub shared_layout: &'a wgpu::BindGroupLayout,
    pub samples: u32,
    pub quality:crate::shadow_quality::Quality,
}
#[derive(Clone, Copy)]
pub struct Inputs<'a> {
    pub device: &'a wgpu::Device,
    /// Group 0: the renderer's CameraUniform layout (view_projection, eye).
    pub camera_layout: &'a wgpu::BindGroupLayout,
    /// The legacy surface colour format (single-sampled).
    pub surface_format: wgpu::TextureFormat,
    /// Some when the renderer draws a source scene; None for legacy only.
    pub source: Option<SourceTarget<'a>>,
    pub colours: Colours,
}

struct Pipelines {
    garlands: crate::sun_shadows::Pipeline,
    wires: crate::sun_shadows::Pipeline,
    poles: crate::sun_shadows::Pipeline,
    actors: crate::sun_shadows::Pipeline,
}
pub struct ReadyTramWires {
    device: wgpu::Device,
    bank: Bank<wgpu::Buffer>,
    actors:poles::Actors,
    legacy: Pipelines,
    source: Option<(SourceProfile, u32, Pipelines)>,
    material: wgpu::Buffer,
    material_bind: wgpu::BindGroup,
    _material_layout: wgpu::BindGroupLayout,
    empty: wgpu::BindGroup,
    _empty_layout: wgpu::BindGroupLayout,
    colours: Colours,
    wear: f32,
    festive: bool,
    glow: f32,
    beams: Option<Beams>,
}

fn material_bytes(c: Colours, wear: f32, glow: f32) -> [f32; 12] {
    let [r, g, b] = c.wire;
    let [pr, pg, pb] = c.pole;
    [r, g, b, 1., pr, pg, pb, 1., glow, 0., wear, 0.]
}

fn pipeline(
    device: &wgpu::Device,
    code: &str,
    groups: &[Option<&wgpu::BindGroupLayout>],
    format: wgpu::TextureFormat,
    samples: u32,
    quality:crate::shadow_quality::Quality,
) -> Pipelines {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("standing tram wire layouts"),
        bind_group_layouts: groups,
        immediate_size: 0,
    });
    let module = crate::portable_depth::create_with_quality(device, wgpu::ShaderModuleDescriptor {
        label: Some("source wires.ts materials"),
        source: wgpu::ShaderSource::Wgsl(code.into()),
    },quality);
    let [wire, pole] = layouts();
    let make = |label, vs, fs, buffers: &[Option<wgpu::VertexBufferLayout<'_>>], cull| {
        crate::sun_shadows::Pipeline::new(device,&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(vs),
                compilation_options: Default::default(),
                buffers,
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(fs),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: cull,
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
    };
    let actor_layout=poles::layout();
    let mut garland = pole.clone();
    garland.step_mode = wgpu::VertexStepMode::Instance;
    Pipelines {
        garlands: make("Source Christmas lights", "vs_garland", "fs_garland", &[Some(garland)], None),
        actors:make("Source moving traction poles","vs_pole_actor","fs_pole",&[Some(pole.clone()),Some(actor_layout)],Some(wgpu::Face::Back)),
        // MeshBasicMaterial side: DoubleSide; MeshLambertMaterial: FrontSide.
        wires: make("standing tram wires", "vs_wire", "fs_wire", &[Some(wire)], None),
        poles: make(
            "standing tram poles",
            "vs_pole",
            "fs_pole",
            &[Some(pole.clone())],
            Some(wgpu::Face::Back),
        ),
    }
}

impl ReadyTramWires {
    /// Builds every pipeline, layout and the material uniform once. Recreate
    /// the bank (and reinstall the retained CPU tiles) after device loss or a
    /// source profile/sample change: see [`Self::matches`].
    pub async fn new(i: Inputs<'_>) -> anyhow::Result<Self> {
        let c = i.colours;
        anyhow::ensure!(
            c.wire
                .iter()
                .chain(&c.pole)
                .all(|v| v.is_finite() && (0. ..=1.).contains(v)),
            "tram wire colours"
        );
        let legacy_code = shader(None)?;
        let glints = i.source.is_some_and(|s| s.profile == SourceProfile::BaseLightingAtmosphereNoPost)
            && std::env::var("SOP_WIRE_GLINTS").as_deref() == Ok("1");
        let material_size = if glints { GLINT_MATERIAL_BYTES } else { MATERIAL_BYTES };
        let source_code = i.source.map(|s| wire_shader(Some(s.profile), glints)).transpose()?;
        let device = i.device;
        let oom = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tram wire material"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(material_size),
                },
                count: None,
            }],
        });
        let mut initial = [0u8; GLINT_MATERIAL_BYTES as usize];
        initial[..MATERIAL_BYTES as usize].copy_from_slice(bytemuck::bytes_of(&material_bytes(c, 1., 0.)));
        let material = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("tram wire colours and wear"),
            contents: &initial[..material_size as usize],
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let material_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tram wire material"),
            layout: &material_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: material.as_entire_binding(),
            }],
        });
        let empty_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tram wire unused slot"),
            entries: &[],
        });
        let empty = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tram wire unused slot"),
            layout: &empty_layout,
            entries: &[],
        });
        let legacy = pipeline(
            device,
            &legacy_code,
            &[Some(i.camera_layout), Some(&material_layout)],
            i.surface_format,
            1,
            Default::default(),
        );
        let source = i.source.zip(source_code).map(|(s, code)| {
            let groups = [
                Some(i.camera_layout),
                Some(&material_layout),
                Some(&empty_layout),
                Some(s.shared_layout),
            ];
            (
                s.profile,
                s.samples,
                pipeline(device, &code, &groups, SCENE_FORMAT, s.samples,s.quality),
            )
        });
        let actors=poles::Actors::new(device);
        let validation = validation.pop();
        let oom = oom.pop();
        if let Some(e) = validation.await.or(oom.await) {
            anyhow::bail!("tram wire GPU preparation: {e}");
        }
        Ok(Self {
            device: device.clone(),
            // Prepay the retained beam tail and one full staging write.
            bank: Bank { beam_allowance: 2 * (material_size - MATERIAL_BYTES), ..Bank::default() },
            actors,
            legacy,
            source,
            material,
            material_bind,
            _material_layout: material_layout,
            empty,
            _empty_layout: empty_layout,
            colours: c,
            wear: 1.,
            festive: false,
            glow: 0.,
            beams: glints.then_some(NO_BEAMS),
        })
    }
    /// Whether the bank's pipelines fit the renderer's current target:
    /// None for legacy only, else the source profile and sample count.
    pub fn matches(&self, source: Option<(SourceProfile, u32)>) -> bool {
        match (source, &self.source) {
            (None, _) => true,
            (Some((p, n)), Some((q, m, _))) => p == *q && n == *m,
            (Some(_), None) => false,
        }
    }
    pub fn install(&mut self, ticket: Ticket, g: Geometry<'_>) -> Result<(), Error> {
        let device = &self.device;
        self.bank.install(ticket, g, |label, contents| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage: wgpu::BufferUsages::VERTEX,
            })
        })
    }
    pub fn retire(&mut self, ticket: Ticket) -> bool {
        self.bank.retire(ticket)
    }
    pub fn retire_tile(&mut self, tile: TileId) -> usize {
        self.bank.retire_tile(tile)
    }
    /// With Renderer::begin_streaming: every tile retired, pipelines kept.
    pub fn clear(&mut self) {
        self.bank.clear();
        self.actors.clear();
    }
    pub fn bank(&self) -> &Bank<wgpu::Buffer> {
        &self.bank
    }
    pub(crate) fn festive(&self) -> bool { self.festive }
    pub(crate) fn segment_count(&self) -> usize {
        self.bank.tiles.values().filter_map(|t|t.garlands.as_ref()).map(|g|g.vertices as usize).sum()
    }
    pub(crate) fn set_festive(&mut self, queue:&wgpu::Queue, enabled:bool, windows:f32) -> bool {
        self.festive=enabled;
        let glow=(windows*3.).clamp(0.,1.);
        if glow!=self.glow {
            queue.write_buffer(&self.material, 32, bytemuck::bytes_of(&glow));
            self.glow=glow;
            true
        }else{false}
    }
    /// wear.ts WEAR.value (graphics DIRT), written only when it changes.
    pub fn set_wear(&mut self, queue: &wgpu::Queue, wear: f32) -> Result<(), Error> {
        if !(wear.is_finite() && (0. ..=1.).contains(&wear)) {
            return Err(Error::Invalid("wear"));
        }
        if wear != self.wear {
            queue.write_buffer(
                &self.material,
                0,
                bytemuck::cast_slice(&material_bytes(self.colours, wear, self.glow)),
            );
            self.wear = wear;
        }
        Ok(())
    }
    pub(crate) fn prepare_poles(&mut self,views:&[PoleView<'_>])->anyhow::Result<usize>{self.actors.prepare(views)}
    pub(crate) fn flush_poles(&self,queue:&wgpu::Queue)->anyhow::Result<(u64,u64)>{self.actors.flush(queue)}
    pub(crate) fn publish_poles(&mut self,token:usize){self.actors.publish(token);}
    pub fn buffer_bytes(&self) -> u64 {
        self.bank.bytes() + self.material.size() + ACTOR_GPU_BYTES
    }
    pub(crate) fn glint_beams(&self) -> usize {
        self.beams.as_ref().map_or(0, |b| b.iter().filter(|beam| beam[3] > 0.).count())
    }
    pub(crate) fn set_beams(&mut self, queue: &wgpu::Queue, gather: impl FnOnce() -> Option<Beams>) -> u64 {
        let Some(old) = &mut self.beams else { return 0 };
        let next = gather().unwrap_or(NO_BEAMS);
        if *old == next { return 0; }
        queue.write_buffer(&self.material, MATERIAL_BYTES, bytemuck::bytes_of(&next));
        *old = next;
        std::mem::size_of::<Beams>() as u64
    }
    /// After the opaque world, inside the same pass. Group 0 (camera) and, for a
    /// source scene, group 3 (shared lighting) are the caller's; this binds
    /// groups 1 and 2. A source draw with a bank that does not `matches` the
    /// scene draws nothing.
    pub fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        source: bool,
        view_projection: [[f32; 4]; 4],
        counts: &mut DrawCounts,
    ) {
        let pipelines = if source {
            match &self.source {
                Some((_, _, p)) => p,
                None => return,
            }
        } else {
            &self.legacy
        };
        pass.set_bind_group(1, &self.material_bind, &[]);
        if source {
            pass.set_bind_group(2, &self.empty, &[]);
        }
        let mut pipeline: Option<bool> = None;
        let (mut draws, mut triangles) = (0, 0);
        // Every tile's wires then its poles; the pipeline switches only on change.
        let (tiles, culled) = self.bank.visit_tickets(view_projection, |ticket,wires, poles| {
            for (is_pole, stream) in [(false, wires), (true, poles)] {
                let Some((buffer, vertices)) = stream else {
                    continue;
                };
                if pipeline != Some(is_pole) {
                    pass.set_pipeline(if is_pole {
                        &pipelines.poles
                    } else {
                        &pipelines.wires
                    });
                    pipeline = Some(is_pole);
                }
                pass.set_vertex_buffer(0, buffer.slice(..));
                self.actors.draw_static(pass,ticket,is_pole,vertices,&mut draws,&mut triangles);
            }
        });
        if self.festive {
            let mut bound=false;
            for tile in self.bank.tiles.values() {
                let Some(stream)=&tile.garlands else {continue};
                if !tile.visible(view_projection) {continue}
                if !bound {
                    pass.set_pipeline(&pipelines.garlands);
                    bound=true;
                }
                pass.set_vertex_buffer(0,stream.buffer.slice(..));
                pass.draw(0..30,0..stream.vertices);
                draws+=1;
                triangles+=10*u64::from(stream.vertices);
            }
        }
        counts.pole_actors+=self.actors.draw(pass,&pipelines.actors,view_projection,&mut draws,&mut triangles);
        counts.draws += draws;
        counts.triangles += triangles;
        counts.tiles += tiles;
        counts.culled += culled;
    }
    pub fn draw_sun_shadow<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        source: bool,
        view_projection: [[f32; 4]; 4],
        counts: &mut DrawCounts,
    ) {
        let pipelines = if source {
            match &self.source {
                Some((_, _, p)) => p,
                None => return,
            }
        } else {
            &self.legacy
        };
        pass.set_bind_group(1, &self.material_bind, &[]);
        if source {
            pass.set_bind_group(2, &self.empty, &[]);
        }
        let mut pipeline: Option<bool> = None;
        let (mut draws, mut triangles) = (0, 0);
        // Every tile's wires then its poles; the pipeline switches only on change.
        let (tiles, culled) = self.bank.visit_tickets(view_projection, |ticket,wires, poles| {
            for (is_pole, stream) in [(false, wires), (true, poles)] {
                let Some((buffer, vertices)) = stream else {
                    continue;
                };
                if pipeline != Some(is_pole) {
                    pass.set_pipeline(crate::sun_shadows::Pipeline::depth_ref(if is_pole {
                        &pipelines.poles
                    } else {
                        &pipelines.wires
                    }));
                    pipeline = Some(is_pole);
                }
                pass.set_vertex_buffer(0, buffer.slice(..));
                self.actors.draw_static(pass,ticket,is_pole,vertices,&mut draws,&mut triangles);
            }
        });
        counts.pole_actors+=self.actors.draw(pass,pipelines.actors.depth_ref(),view_projection,&mut draws,&mut triangles);
        counts.draws += draws;
        counts.triangles += triangles;
        counts.tiles += tiles;
        counts.culled += culled;
    }
}

#[cfg(test)]
mod festive_tests {
    use super::*;
    #[test]
    fn seasonal_shader_valid_for_legacy_and_source_with_and_without_fog() {
        for profile in [None, Some(SourceProfile::BaseLightingNoPost),
                        Some(SourceProfile::BaseLightingAtmosphereNoPost)] {
            for glints in [false, true] {
                let code = wire_shader(profile, glints).unwrap();
                assert_eq!(code.contains("offset_side"), glints);
                let module = wgpu::naga::front::wgsl::parse_str(&code)
                    .unwrap_or_else(|e|panic!("{}",e.emit_to_string(&code)));
                wgpu::naga::valid::Validator::new(
                    wgpu::naga::valid::ValidationFlags::all(),
                    wgpu::naga::valid::Capabilities::empty(),
                ).validate(&module).unwrap();
            }
        }
    }
    #[test]
    fn a_street_without_tram_tracks_keeps_bulbs_on_its_own_ticket() {
        let t=Ticket{tile:TileId(3,5),generation:4};
        let mut bank=Bank::<usize>::default();
        let segments=[[0.,5.,0.,0.5,4.9,0.,0.],[0.5,4.9,0.,1.,5.,0.,1.]];
        let g=Geometry{wires:&[],poles:&[],garlands:&segments,bounds:Some([[0.,4.,0.],[1.,6.,0.]])};
        let invalid=Geometry{bounds:Some([[0.,4.,0.],[0.9,6.,0.]]),..g};
        assert_eq!(bank.validate_install(t,invalid),Err(Error::Invalid("garland instance")));
        assert!(bank.is_empty());
        bank.install(t,g,|_,data|data.len()).unwrap();
        assert_eq!(bank.bytes(),2*GARLAND_STRIDE);
        assert_eq!(bank.tiles[&t].garlands.as_ref().unwrap().vertices,2);
        assert!(!bank.retire(Ticket{generation:3,..t}));
        assert!(bank.retire(t));
        assert_eq!(bank.bytes(),0);
    }
}
