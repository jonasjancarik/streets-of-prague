//! One retained Source tram bank; pose rows batch by actual part/material draw.
crate::antialiasing::visit::fields!(ReadyTrams; opaque, glass, fleet; owner,samples=>{owner.samples=samples;});
mod filtering;
use crate::{
    Renderer,
    diagnostics::DrawStats,
    source_scene::{SCENE_FORMAT, SourceProfile},
    source_shaders,
};
use anyhow::{Context, Result, ensure};
use sop_world::models::{ModelIdentity, tram_service::PreparedTrams};
use std::{mem::size_of, ops::Range, sync::Arc};
pub mod cab;
pub(crate) mod mirrors;
mod lights;
mod saloon;
mod vertices;
pub use lights::{FittedLight, LightPicture};
pub const MAX_INSTANCES: usize = sop_core::trams::MAX_TRAMS * 32;
const SALOON: usize = cab::WIPER + 1;
const CAB_PANE: usize = SALOON + 1;
const BAYS: usize = CAB_PANE + 1;
const DRAWS: usize = BAYS + 1;
const CAB_RANGES: usize = DRAWS - cab::DESK;
// Original 64 MiB vehicle bank plus a bounded driver desk and camera targets.
const CAMERA_BYTES: u64 = 3 * crate::source_mirror::OWNER_BUFFER_BYTES + mirrors::SCREEN_BYTES;
const GPU_LIMIT: u64 = 64 * 1024 * 1024 + mirrors::TARGET_BYTES + CAMERA_BYTES
    + 2_159_640; // original allowance for desk, mask and indices
const MIPS: u32 = 9;
fn texture_bytes(layers: usize) -> u64 {
    (0..MIPS)
        .map(|m| u64::from((448u32 >> m).max(1) * (72u32 >> m).max(1)) * layers as u64 * 4)
        .sum()
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Surface {
    Compact,
    Body,
    Glass,
    Display,
    Fleet,
    Driver,
    Roof,
    Cab,
}
impl Surface {
    // trams.ts sets castShadow on each section. tramStreet.ts swaps the
    // shell's geometry but only adds the other surfaces as child meshes.
    fn casts_shadow(self) -> bool {
        matches!(self, Self::Compact | Self::Body)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instance {
    pub id: u64,
    pub route: usize,
    pub kind: usize,
    pub part: usize,
    pub draw: usize,
    pub surface: Surface,
    pub model: [[f64; 4]; 4],
    /// Normalized travel for the two door groups. In the 15T cab the
    /// same CPU-only pair carries pan/tilt (DESK left, LEVER right)
    /// or the wiper crank and armrest (WIPER).
    pub opening: f32,
    pub aft_opening: f32,
    pub instruments: [f32;8],
    /// Packs in the 4-byte alignment hole before the model. On the GPU the
    /// upper 29 bits of the integer surface word are free on cab draws.
    pub cab_indications: u32,
    pub destination: usize,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Packed {
    model: [[f32; 4]; 4],
    control: u32,
    surface: u32,
    // Integer throughout. The desk carries 24 switch bits and an
    // eight-bit CCTV mask. Vehicle labels use the same word.
    caption: u32,
    aft: u32,
    text: [f32; 4],
}
const _:()=assert!(size_of::<Packed>()==96);
const POSE_BYTES:u64=(MAX_INSTANCES*size_of::<Packed>())as u64;
/// Same actual resident assembly and the two genuine upload lifetimes. No
/// gameplay/model/cache ownership is inferred from this allocation-free quote.
#[derive(Clone,Copy,Debug)]
pub struct PreparationQuote {
    pub cpu_bytes:usize,
    pub resident_gpu:u64,
    pub recurring_gpu:u64,
    pub upload_gpu:u64,
}
fn quote(source:&PreparedTrams,mode:crate::road_pose::Mode)->Result<PreparationQuote>{
    let vertices=(source.vertices.len() as u64).checked_mul(vertices::STRIDE as u64)
        .and_then(|b|b.checked_add(cab::BYTES)).context("tram actual vertices invoice")?;
    let pose=crate::road_pose::Bank::padded_bytes(POSE_BYTES,mode)?;
    let upload=vertices.checked_add(texture_bytes(source.images.len()) + cab::mask::BYTES as u64).context("tram actual upload invoice")?;
    let resident=upload.checked_add(pose + mirrors::TARGET_BYTES + CAMERA_BYTES).context("tram actual resident invoice")?;
    ensure!(resident<=GPU_LIMIT,"tram GPU family byte bound");
    Ok(PreparationQuote{
        // Frame rows/input and actual ReadyTrams/Bank headers before allocation;
        // padding/current-next mip Vecs coexist only in the cold factory.
        // The unpacked cab and packing batch are dropped before the mask is decoded.
        cpu_bytes:vertices::STAGING.max(cab::mask::BYTES)+size_of::<ReadyTrams>()+MAX_INSTANCES*(size_of::<Packed>()+size_of::<Instance>()+size_of::<u64>())+448*72*4+224*36*4,
        resident_gpu:resident,recurring_gpu:POSE_BYTES + CAMERA_BYTES,upload_gpu:upload,
    })
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    pub instances: usize,
    pub actors: usize,
    pub saloon_figures: usize,
    pub draws: usize,
    pub buffer_bytes: u64,
    pub texture_bytes: u64,
    pub sequence: u64,
}
struct Frame {
    rows: Vec<Packed>,
    input: Vec<Instance>,
    // Scratch stays separate so rejected packets leave the last picture intact.
    keys: Vec<u64>,
    surfaces: [Surface; DRAWS],
    ranges: [Range<u32>; DRAWS],
    status: Status,
}
impl Frame {
    fn new() -> Self {
        Self {
            rows: Vec::with_capacity(MAX_INSTANCES),
            input: Vec::with_capacity(MAX_INSTANCES),
            keys: Vec::with_capacity(MAX_INSTANCES),
            surfaces: [Surface::Compact; DRAWS],
            ranges: std::array::from_fn(|_| 0..0),
            status: Status::default(),
        }
    }
    fn prepare(&mut self, source: &PreparedTrams, input: &[Instance]) -> Result<bool> {
        ensure!(
            input.len() <= MAX_INSTANCES && self.status.sequence < u64::MAX,
            "tram retained pose capacity/sequence"
        );
        let mut counts = [0u32; DRAWS];
        self.keys.clear();
        for i in input {
            ensure!(
                i.id <= u64::from(u32::MAX)
                    && i.destination < 2
                    && i.route < source.metadata.labels.len()
                    && i.instruments.iter().all(|v| v.is_finite())
                    && i.cab_indications < (1<<29)
                    && (0. ..=1.).contains(&i.aft_opening)
                    && i.opening.is_finite()
                    && (0. ..=1.).contains(&i.opening),
                "tram actual pose fields"
            );
            ensure!(
                i.model
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && v.abs() <= 1e7),
                "tram finite rigid model"
            );
            let m = glam::DMat4::from_cols_array_2d(&i.model);
            ensure!(
                (m.determinant() - 1.).abs() < 1e-5
                    && (m.x_axis.length() - 1.).abs() < 1e-5
                    && (m.y_axis.length() - 1.).abs() < 1e-5
                    && (m.z_axis.length() - 1.).abs() < 1e-5
                    && m.x_axis.w == 0.
                    && m.y_axis.w == 0.
                    && m.z_axis.w == 0.
                    && m.w_axis.w == 1.,
                "tram actual unscaled rigid body"
            );
            let k = source
                .metadata
                .kinds
                .get(i.kind)
                .context("tram actual kind")?;
            let s = k.sections.get(i.part).context("tram actual part")?;
            let draw = match i.surface {
                Surface::Compact => i.draw == s.compact,
                Surface::Body => i.draw == s.body,
                Surface::Glass => i.draw == s.glass,
                Surface::Display => s.displays.contains(&i.draw),
                Surface::Fleet => s.numbers == Some(i.draw),
                Surface::Driver => {
                    i.part == 0
                        && s.driver.is_some()
                        && i.draw == source.metadata.driver_draws[(i.id % 2) as usize]
                }
                Surface::Cab => i.part == 0 && i.kind == 0 && (cab::DESK..SALOON).contains(&i.draw),
                Surface::Roof => i.part == 0 && i.draw == source.metadata.roof_draw,
            };
            ensure!(draw && i.draw < DRAWS, "tram Source geometry/material ownership");
            counts[i.draw] += 1;
            self.keys.push((i.id << 32) | i.draw as u64);
        }
        if self.input == input {
            return Ok(false);
        }
        // Sort only validated keys. Keep caller order for actors within a draw,
        // lamps and all transparent passes, even with nonconsecutive IDs.
        self.keys.sort_unstable();
        let mut actors = 0;
        let mut previous = None;
        for &key in &self.keys {
            ensure!(previous != Some(key), "duplicate tram actual draw");
            if previous.map(|p| p >> 32) != Some(key >> 32) {
                actors += 1;
            }
            previous = Some(key);
        }
        let mut first = 0;
        for (range, count) in self.ranges.iter_mut().zip(counts) {
            *range = first..first;
            first += count;
        }
        let driver=input.iter().find(|r|r.draw==cab::DESK);
        let blade=input.iter().find(|r|r.draw==cab::WIPER);
        let (feeds,counters)=driver.and_then(|desk|input.iter().find(|r|r.draw==cab::LEVER && r.id==desk.id))
            .map_or((0,0),|r|(mirrors::camera_mask(r.instruments[5] as u32),r.instruments[7] as u32));
        let load=driver.and_then(|desk|saloon::Load::from_desk(input,desk));
        self.rows.resize(input.len(), bytemuck::Zeroable::zeroed());
        for i in input {
            let range = &mut self.ranges[i.draw];
            if range.start == range.end {
                self.surfaces[i.draw] = i.surface;
            }
            let fleet_number=||source.metadata.kinds[i.kind].sections[i.part].fleet_series
                .map_or(0.,|[first,last]|(first+i.id%(last-first+1)) as f32);
            // The body still needs both exact f32 door strokes. The
            // desk uses the same slots as two 24-bit words plus the
            // two bytes of the clock and odometer, entirely as integers.
            let (control,aft)=if i.surface==Surface::Cab {
                let more=match i.draw {
                    cab::DESK=>counters,
                    // Wiper crank occupies the full control word. Reuse
                    // only the spare byte of aft for the armrest angle.
                    cab::WIPER=>((i.aft_opening*255.).round() as u32)<<8,
                    _=>0,
                };
                let signals=if i.draw==cab::WIPER {i.opening.to_bits()}else{i.instruments[6] as u32};
                (signals|(more<<24),i.instruments[7] as u32|((more>>8)<<24))
            }else{(i.opening.to_bits(),i.aft_opening.to_bits())};
            let interior=if i.surface==Surface::Body && driver.is_some_and(|d|d.id==i.id) {
                load.map_or(0,|l|1|(u32::from(l.lamps)<<1))
            }else{0};
            self.rows[range.end as usize] = Packed {
                model: i.model.map(|c| c.map(|v| v as f32)),
                control,
                surface: i.surface as u32 | ((i.cab_indications|interior)<<3),
                caption: match i.surface {
                    Surface::Cab => {
                        // The terminal has no live camera mask. Use that byte
                        // for the hem position: control holds a full f32 crank.
                        let mask=match i.draw {
                            cab::DESK=>feeds,
                            cab::WIPER=>driver.filter(|d|d.id==i.id)
                                .map_or(0,|d|(d.instruments[6] as u32>>12)&255),
                            _=>0,
                        };
                        i.instruments[4] as u32 | (mask<<24)
                    }
                    Surface::Roof => source.metadata.labels[i.route].roof as u32,
                    Surface::Fleet => source.metadata.fleet.unwrap() as u32,
                    _ => {
                        let labels=&source.metadata.labels[i.route];
                        (if i.kind==1 {labels.classic[i.destination]}
                            else {labels.modern[i.destination]}) as u32
                    }
                },
                aft,
                text: if i.surface==Surface::Cab {
                        let mut text:[f32;4]=i.instruments[..4].try_into().unwrap();
                        // Negative motion selects the fixed terminal in vs_tram.
                        // Retain the three pressure bits above the fleet number.
                        if i.draw==cab::WIPER {
                            let pressure=text[0] as u32 & (7<<21);
                            let seat=(i.instruments[6] as u32>>17)&127;
                            text[0]=-((pressure | seat<<14 | fleet_number() as u32) as f32);
                        }
                        text
                    }
                    else if matches!(i.surface,Surface::Body|Surface::Glass) && i.part==0
                        && let Some(desk)=driver.filter(|d|d.id==i.id) {
                        let mut text=[desk.instruments[3],desk.instruments[6]+1.,desk.instruments[1],0.];
                        if let Some(aux)=blade.filter(|r|r.id==i.id) {
                            if i.surface==Surface::Glass {
                                text[3]=aux.instruments[5];
                                // Rate, mist and illumination of the reflected red lip.
                                let mist=(aux.instruments[6] as u32 >>9)&255;
                                let lamps=(desk.instruments[4] as u32 >>21)&3;
                                text[1]=((lamps | (desk.instruments[6] as u32 & (3<<7)) | (mist<<9))+1) as f32;
                            } else {
                                text[3]=(aux.instruments[6] as u32 & 511) as f32;
                            }
                        } else {text[3]=511.;}
                        text
                    } else { [
                    fleet_number(),
                    0.,
                    0.,
                    0.,
                ] },
            };
            range.end += 1;
        }
        if let Some(load)=load {
            load.append(&mut self.rows);
            self.surfaces[SALOON]=Surface::Cab;
            self.ranges[SALOON]=input.len() as u32..self.rows.len() as u32;
        }
        self.status.saloon_figures=self.rows.len()-input.len();
        if let Some(load)=load {
            let first=self.rows.len() as u32;
            load.bays(&mut self.rows);
            self.surfaces[BAYS]=Surface::Cab;
            self.ranges[BAYS]=first..self.rows.len() as u32;
        }
        if driver.is_some() {
            // The one transparent cab range uses the very same pose and
            // door fraction as the opaque leaf. No new instance or upload.
            self.surfaces[CAB_PANE]=Surface::Glass;
            self.ranges[CAB_PANE]=self.ranges[cab::DESK].clone();
        }
        self.input.clear();
        self.input.extend_from_slice(input);
        self.status.sequence += 1;
        self.status.instances = input.len();
        self.status.actors = actors;
        self.status.draws = self.ranges.iter().filter(|r| !r.is_empty()).count();
        Ok(true)
    }
}
pub struct ReadyTrams {
    pub(crate) mirrors: mirrors::Mirrors,
    asset: ModelIdentity,
    renderer: Arc<()>,
    generation: u64,
    scene: Arc<()>,
    samples: u32,
    vertices: wgpu::Buffer,
    poses: crate::road_pose::Bank,
    bind: wgpu::BindGroup,
    environment: Arc<()>,
    _texture: wgpu::Texture,
    print: wgpu::TextureView,
    opaque: crate::antialiasing::Pipeline,
    glass: crate::antialiasing::Pipeline,
    fleet: crate::antialiasing::Pipeline,
    shell_depth: wgpu::RenderPipeline,
    geometry: [(u32, u32); DRAWS],
    frame: Frame,
}
pub struct Admission<'a> {
    _bank: &'a ReadyTrams,
}
impl ReadyTrams {
    pub(crate) fn cab_view(&self, eye: [f64;3]) -> Option<glam::DMat4> {
        if self.frame.ranges[cab::DESK].is_empty() { return None; }
        let row = self.frame.input.iter().find(|r| r.draw == cab::DESK)?;
        let cab = glam::DMat4::from_cols_array_2d(&row.model);
        cab::view::inside(cab,eye.into()).then_some(cab)
    }
    fn check(&self, r: &Renderer) -> Result<()> {
        r.device_loss.check_owner(&r.lighting_owner)?;
        ensure!(Arc::ptr_eq(&self.environment,&r.car_environment()?.token),"rail environment owner replaced");
        let scene = r
            .source_scene
            .as_ref()
            .context("tram actual Source scene absent")?;
        ensure!(
            Arc::ptr_eq(&self.renderer, &r.hatch_owner)
                && self.generation == r.source_generation
                && Arc::ptr_eq(&self.scene, scene.city_token())
                && self.samples == scene.sample_count(),
            "tram renderer/scene ownership"
        );
        Ok(())
    }
    pub(crate) fn draw<'a>(&'a self,p:&mut wgpu::RenderPass<'a>,environment:&'a wgpu::BindGroup,shared:&'a wgpu::BindGroup,stats:&mut DrawStats){self.draw_with(p,environment,shared,stats,None);}
    pub(crate) fn draw_with<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        environment: &'a wgpu::BindGroup,
        shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
        probe:Option<[&'a wgpu::RenderPipeline;3]>,
    ) {
        let opaque:&wgpu::RenderPipeline=probe.map_or(&self.opaque,|p|p[0]);let glass:&wgpu::RenderPipeline=probe.map_or(&self.glass,|p|p[1]);let fleet:&wgpu::RenderPipeline=probe.map_or(&self.fleet,|p|p[2]);
        if self.frame.rows.is_empty() {
            return;
        }
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, environment, &[]);
        p.set_bind_group(3, shared, &[]);
        let body=self.vertices.size()-cab::BYTES;
        for transparent in [false, true] {
            p.set_vertex_buffer(0, self.vertices.slice(..body));
            let mut indexed=false;
            p.set_pipeline(if transparent {
                glass
            } else {
                opaque
            });
            for (d, range) in self.frame.ranges.iter().enumerate() {
                if range.is_empty() {
                    continue;
                }
                let is_glass = self.frame.surfaces[d] == Surface::Glass;
                if is_glass != transparent {
                    continue;
                }
                if !transparent {
                    p.set_pipeline(
                        if self.frame.surfaces[d] == Surface::Fleet {
                            fleet
                        } else {
                            opaque
                        },
                    );
                }
                let (first, count) = self.geometry[d];
                if d>=cab::DESK {
                    // The last draws use cab-relative indices. Rebase
                    // the slice so the portable path needs no baseVertex.
                    if !indexed {
                        let split=body+cab::INDEX_OFFSET;
                        p.set_vertex_buffer(0,self.vertices.slice(body..split));
                        p.set_index_buffer(self.vertices.slice(split..),wgpu::IndexFormat::Uint16);
                        indexed=true;
                    }
                    p.draw_indexed(first..first+count,0,range.clone());
                } else {
                    p.draw(first..first + count, range.clone());
                }
                stats.actor_draws += 1;
                stats.triangles += u64::from(count) * u64::from(range.end - range.start) / 3;
            }
        }
    }
    pub(crate) fn draw_sun_shadow<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        environment: &'a wgpu::BindGroup,
        _shared: &'a wgpu::BindGroup,
        stats: &mut DrawStats,
    ) {
        if self.frame.rows.is_empty() {
            return;
        }
        p.set_bind_group(1, &self.bind, &[]);
        p.set_bind_group(2, environment, &[]);
        p.set_vertex_buffer(0, self.vertices.slice(..));
        p.set_pipeline(&self.shell_depth);
        for (d, range) in self.frame.ranges.iter().enumerate() {
            if range.is_empty() || !self.frame.surfaces[d].casts_shadow() {
                continue;
            }
            let (first, count) = self.geometry[d];
            p.draw(first..first + count, range.clone());
            stats.actor_draws += 1;
            stats.triangles += u64::from(count) * u64::from(range.end - range.start) / 3;
        }
    }
}
pub fn shader() -> Result<String> {
    let s = source_shaders::vehicle_atmosphere()?;
    let at = s
        .find("@vertex fn vs_main")
        .context("tram Source vertex seam")?;
    // Keep source comments in the repository, and keep each WGSL line
    // number in diagnostics. The cold shader envelope also has to fit
    // the generated portable pose reader and shadow filter.
    let mut shader = format!(
        "{}\n{}\n{}\n",
        s[..at].replace(
            "struct Camera { view_projection: mat4x4<f32> }",
            "struct Camera{view_projection:mat4x4<f32>,eye:vec4<f32>}"
        ),
        crate::eye_relative::WGSL,
        crate::car_environment::frame::rail_wgsl(),
    );
    // Air, ferry and funicular share the wear helpers before fs_tram.
    // Keep functions involving the driver's TramOutput separate.
    let cab = concat!(
        include_str!("tram_service/instruments.wgsl"), "\n",
        include_str!("tram_service/equipment.wgsl"), "\n",
        include_str!("tram_service/glass.wgsl"), "\n",
        include_str!("tram_service/finish.wgsl"), "\n",
        include_str!("tram_service/saloon.wgsl"), "\n",
        include_str!("tram_service.wgsl")
    );
    let lines = cab.lines().map(|line| {
        line.split_once("//").map_or(line, |(code, _)| code).trim()
    });
    let bytes = lines.clone().map(|line|line.len()+1).sum::<usize>();
    shader.reserve_exact(bytes);
    for line in lines {
        shader.push_str(line);
        shader.push('\n');
    }
    Ok(shader)
}
fn shader_for(mode:crate::road_pose::Mode)->Result<String>{crate::road_pose::tram(shader()?,mode)}
pub(crate) fn pose_layout_entries(mode:crate::road_pose::Mode)->[wgpu::BindGroupLayoutEntry;4]{
    [mode.entry(0,POSE_BYTES),
     wgpu::BindGroupLayoutEntry{binding:1,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Texture{sample_type:wgpu::TextureSampleType::Float{filterable:true},view_dimension:wgpu::TextureViewDimension::D2Array,multisampled:false},count:None},
     wgpu::BindGroupLayoutEntry{binding:2,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),count:None},cab::mask::ENTRY]
}

fn pipeline(
    r: &Renderer,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    samples: u32,
    glass: bool,
    fleet: bool,
) -> (crate::antialiasing::Pipeline, Option<wgpu::RenderPipeline>) {
    let descriptor = wgpu::RenderPipelineDescriptor {
            label: Some("Source retained tram family"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_tram"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: vertices::STRIDE as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &vertices::ATTR,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("fs_tram"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: SCENE_FORMAT,
                    blend: glass.then_some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: if glass { None } else { Some(wgpu::Face::Back) },
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(!glass),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: if fleet {
                    wgpu::DepthBiasState {
                        constant: 0,
                        slope_scale: -1.,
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
        };
    let colour = crate::antialiasing::create(&r.device, &descriptor);
    let depth = (!glass && !fleet).then(|| crate::sun_shadows::pipeline(&r.device, &descriptor, None));
    (colour, depth)
}
impl Renderer {
    pub fn tram_preparation_quote(&self,source:&PreparedTrams)->Result<PreparationQuote>{
        let mode=crate::road_pose::Mode::for_renderer(self);let q=quote(source,mode)?;
        let l=self.device.limits();
        ensure!(l.max_inter_stage_shader_variables>=12,"tram actual vertex/fragment interface");
        if mode==crate::road_pose::Mode::Storage{
            ensure!(l.max_storage_buffers_per_shader_stage>=1&&l.max_storage_buffer_binding_size>=POSE_BYTES&&l.max_buffer_size>=POSE_BYTES,"tram storage pose limits");
        }else{
            ensure!(l.max_texture_dimension_2d>=crate::road_pose::WIDTH&&q.resident_gpu>=q.upload_gpu&&(q.resident_gpu-q.upload_gpu-mirrors::TARGET_BYTES-CAMERA_BYTES)/4096<=u64::from(l.max_texture_dimension_2d),"tram Uint pose texture limits");
            let frame=pose_layout_entries(mode);let camera=crate::camera_layout_entries();let portable=crate::shared_atmosphere::layout_entries_portable();let storage=crate::shared_atmosphere::layout_entries();
            let atmosphere=if crate::shadow_quality::portable::needed(&self.device){&portable[..]}else{&storage[..]};
            let environment=self.car_environment()?.material_layout_entries(&[]);
            crate::shadow_quality::portable::layout_limits(&l,&[&camera,&frame,&environment,atmosphere])?;
        }
        Ok(q)
    }
    pub async fn prepare_trams(&self, source: &PreparedTrams) -> Result<ReadyTrams> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let scene = self
            .source_scene
            .as_ref()
            .context("tram actual Source scene")?;
        self.check_source_owner(scene)?;
        ensure!(
            scene.profile() == SourceProfile::BaseLightingAtmosphereNoPost
                && !source.images.is_empty()
                && source.images.len() <= sop_world::models::tram_service::MAX_TEXTURES,
            "tram actual coherent scene/Source labels"
        );
        let quote=self.tram_preparation_quote(source)?;
        let mode=crate::road_pose::Mode::for_renderer(self);
        ensure!(
            source.images.len() <= self.device.limits().max_texture_array_layers as usize
                && cab::mask::WIDTH <= self.device.limits().max_texture_dimension_2d,
            "actual tram atlas exceeds adapter layer/dimension limits"
        );
        let shared = &self
            .shared_atmosphere
            .as_ref()
            .context("tram actual atmosphere")?
            .layout;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let environment = self.car_environment()?;
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let vertices = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tram bodies and driver instruments"),
            size: (source.vertices.len() * vertices::STRIDE) as u64 + cab::BYTES,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::INDEX,
            mapped_at_creation: true,
        });
        let cab_ranges;
        {
            let mut mapped = vertices.get_mapped_range_mut(..).context("map tram geometry")?;
            cab_ranges=vertices::write(source,|offset,bytes| {
                mapped.slice(offset..offset+bytes.len()).copy_from_slice(bytes);
            });
        }
        vertices.unmap();
        let poses=crate::road_pose::Bank::new_padded(&self.device,"retained actual tram poses",POSE_BYTES,mode)?;
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("actual Source Canvas tram labels"),
            size: wgpu::Extent3d {
                width: 448,
                height: 72,
                depth_or_array_layers: source.images.len() as u32,
            },
            mip_level_count: MIPS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let filter = crate::srgb_mip::Filter::new();
        for (i, image) in source.images.iter().enumerate() {
            // Cold bounded padding keeps each actual source image's clamped edge,
            // including small roof/fleet canvases, through the retained mip chain.
            let mut pixels = vec![0u8; 448 * 72 * 4];
            for y in 0..72usize {
                for x in 0..448usize {
                    let src = ((y.min(image.height as usize - 1) * image.width as usize)
                        + x.min(image.width as usize - 1))
                        * 4;
                    pixels[(y * 448 + x) * 4..(y * 448 + x + 1) * 4]
                        .copy_from_slice(&image.rgba[src..src + 4]);
                }
            }
            let (mut w, mut h) = (448u32, 72u32);
            for mip in 0..MIPS {
                self.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: mip,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: 0,
                            z: i as u32,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &pixels,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(w * 4),
                        rows_per_image: Some(h),
                    },
                    wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );
                if mip + 1 < MIPS {
                    pixels = filter.downsample(&pixels, w, h);
                    w = (w / 2).max(1);
                    h = (h / 2).max(1);
                }
            }
        }
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source tram label sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: self.texture_filtering.authored(4),
            ..Default::default()
        });
        let print = cab::mask::prepare(&self.device,&self.queue)?;
        let frame_layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source tram pose/label layout"),
                entries: &pose_layout_entries(mode),
            });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("retained Source tram bindings"),
            layout: &frame_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: poses.binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry{binding:3,resource:wgpu::BindingResource::TextureView(&print)},
            ],
        });
        let layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source tram coherent layout"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&frame_layout),
                    Some(&environment.layout),
                    Some(shared),
                ],
                immediate_size: 0,
            });
        let module = self.create_car_shader(wgpu::ShaderModuleDescriptor {
                label: Some("Source tram moving parts/materials"),
                source: wgpu::ShaderSource::Wgsl(shader_for(mode)?.into()),
            });
        use crate::antialiasing::street_variants;
        let (passes, workers) = street_variants::prepare(
            self,
            |slot| pipeline(self, &module, &layout, scene.sample_count(), slot == 1, slot == 2),
            street_variants::pop,
        );
        let [(opaque, Some(shell_depth)), (glass, None), (fleet, None)] = passes
            else { unreachable!("only the tram shell casts a shadow") };
        let validation = validation.pop();
        let oom = oom.pop();
        let submit = self.queue.submit([]);
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submit),
            timeout: Some(std::time::Duration::from_secs(30)),
        })?;
        for errors in workers {
            errors.await?;
        }
        if let Some(e) = validation.await.or(oom.await) {
            anyhow::bail!("tram GPU preparation: {e}")
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let mut frame = Frame::new();
        frame.status.buffer_bytes = vertices.size() + poses.buffer_bytes() + CAMERA_BYTES;
        frame.status.texture_bytes = texture_bytes(source.images.len())+cab::mask::BYTES as u64+poses.texture_bytes()+mirrors::TARGET_BYTES;
        ensure!(frame.status.buffer_bytes+frame.status.texture_bytes==quote.resident_gpu,"actual tram retained quote changed");
        let mirrors = mirrors::Mirrors::prepare(self, scene.sample_count()).await?;
        Ok(ReadyTrams {
            mirrors,
            asset: source.identity(),
            renderer: self.hatch_owner.clone(),
            generation: self.source_generation,
            scene: scene.city_token().clone(),
            samples: scene.sample_count(),
            vertices,
            poses,
            bind,
            environment: environment.token.clone(),
            _texture: texture,
            print,
            opaque,
            glass,
            fleet,
            shell_depth,
            geometry: std::array::from_fn(|i| {
                if i >= cab::DESK {
                    return cab_ranges[i-cab::DESK];
                }
                let d = &source.metadata.draws[i];
                (d.first, d.count)
            }),
            frame,
        })
    }
    pub fn install_trams(&mut self, ready: ReadyTrams, source: &PreparedTrams) -> Result<()> {
        ready.check(self)?;
        ensure!(
            ready.asset.same_asset(&source.identity()),
            "tram installed Source identity"
        );
        self.tram_service = Some(ready);
        Ok(())
    }
    pub fn trams_admission<'a>(&'a self, source: &PreparedTrams) -> Result<Admission<'a>> {
        let b = self
            .tram_service
            .as_ref()
            .context("tram GPU family unavailable")?;
        b.check(self)?;
        ensure!(
            b.asset.same_asset(&source.identity()),
            "tram actual Source owner"
        );
        Ok(Admission { _bank: b })
    }
    pub fn update_trams(&mut self, source: &PreparedTrams, input: &[Instance]) -> Result<()> {
        self.trams_admission(source)?;
        let b = self.tram_service.as_mut().unwrap();
        if b.frame.prepare(source, input)? && !b.frame.rows.is_empty() {
            let bytes = bytemuck::cast_slice(&b.frame.rows);
            let calls=b.poses.write(&self.queue,bytes);
            if self.profiling {
                let mut u = self.uploads.lock().unwrap();
                u.0 += bytes.len() as u64;
                u.1 += calls;
            }
        }
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Tram, input.iter().filter(|i| i.surface.casts_shadow()).map(|i| {
            let bounds = source.metadata.draws[i.draw].bounds.map(|p| p.map(|x| x as f32));
            crate::dlss_nr::Actor::new(i.id, i.part, i.model.map(|p| p.map(|x| x as f32)), bounds)
        }));
        Ok(())
    }
    pub fn clear_trams(&mut self) {
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Tram, []);
        if let Some(b) = &mut self.tram_service {
            b.frame.rows.clear();
            b.frame.input.clear();
            b.frame.ranges = std::array::from_fn(|_| 0..0);
            b.frame.status.instances = 0;
            b.frame.status.actors = 0;
            b.frame.status.draws = 0;
        }
    }
    pub(crate) fn check_trams_source(&self) -> Result<()> {
        if let Some(bank) = &self.tram_service {
            bank.check(self)?;
        }
        Ok(())
    }
    pub fn trams_status(&self) -> Option<Status> {
        self.tram_service
            .as_ref()
            .filter(|b| b.check(self).is_ok())
            .map(|b| b.frame.status)
    }
    pub fn retained_tram_buffer_bytes(&self) -> u64 {
        self.tram_service
            .as_ref()
            .map_or(0, |b| b.frame.status.buffer_bytes)
    }
    pub fn retained_tram_texture_bytes(&self) -> u64 {
        self.tram_service
            .as_ref()
            .map_or(0, |b| b.frame.status.texture_bytes)
    }
    pub fn retained_tram_cpu_bytes(&self) -> usize {
        self.tram_service.as_ref().map_or(0, |b| {
            size_of::<ReadyTrams>()
                + b.frame.rows.capacity() * size_of::<Packed>()
                + b.frame.input.capacity() * size_of::<Instance>()
                + b.frame.keys.capacity() * size_of::<u64>()
        })
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn only_the_original_section_mesh_casts_at_either_detail() {
        use super::Surface::*;
        assert_eq!([Compact, Body, Glass, Display, Fleet, Driver, Roof].map(super::Surface::casts_shadow),
            [true, true, false, false, false, false, false]);
    }
    #[test]
    fn coherent_tram_shader_is_valid_without_a_device() {
        let tram = super::shader().unwrap();
        let fallback = super::shader_for(crate::road_pose::Mode::UintTexture).unwrap();
        eprintln!("tram shader {} bytes, {} bytes with portable poses", tram.len(), fallback.len());
        for s in [tram, fallback, include_str!("tram_service/mirrors.wgsl").to_owned()] {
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
}

#[cfg(not(target_arch="wasm32"))]
impl ReadyTrams{pub(crate) fn probe_recipes(&self)->[&crate::antialiasing::Pipeline;3]{[&self.opaque,&self.glass,&self.fleet]}}
