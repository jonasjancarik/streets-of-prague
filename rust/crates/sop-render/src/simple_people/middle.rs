//! src/streetCrowd.ts. CPU offers follow the completed full-rig claim pass.
//! The selected prefix shares one animated texture and one clothing atlas.
use super::*;
use sop_core::{
    Camera,
    player::{AnimationState, Clip},
};
use sop_world::models::avatar::{
    AvatarDye, AvatarDyeRegions, AvatarWardrobe,
    middle::{Atlas, Model as Member},
    source_outfit,
};
use std::ops::Range;
const MAX: usize = 64;
pub const QUEUE: usize = MAX * size_of::<PackedRow>();
pub const GPU: usize = 13 * 1024 * 1024;
pub const CPU: usize = 256 * 1024;
pub const PREPARE: usize = 48 * 1024 * 1024;
struct Offer {
    frame: [[f32; 4]; 4],
    motion: Clip,
    phase: f64,
    person: usize,
    member: usize,
    look: Option<Look>,
}
#[derive(Clone, Copy)]
struct Cone {
    eye: [f64; 2],
    forward: [f64; 2],
    sin: f64,
    cos: f64,
    range: f64,
    limit: usize,
}
impl Cone {
    fn distance(&self, frame: &[[f32; 4]; 4]) -> Option<f64> {
        self.distance_xz(frame[3][0], frame[3][2])
    }
    fn distance_xz(&self, x: f32, z: f32) -> Option<f64> {
        let x = f64::from(x) - self.eye[0];
        let z = f64::from(z) - self.eye[1];
        let d = x * x + z * z;
        let [fx, fz] = self.forward;
        let ahead = x * fx + z * fz;
        let side = (z * fx - x * fz).abs();
        (d >= 0.09
            && d <= self.range
            && (self.cos <= 0. || (ahead >= -4. && side * self.cos - ahead * self.sin <= 4.)))
            .then_some(d)
    }
}
pub struct Selection {
    cone: Option<Cone>,
    rows: Vec<Offer>,
    nearest: [f64; MAX],
    offers: usize,
    reach: f64,
    elapsed: f64,
    enabled: bool,
    aspect: f64,
}
impl Default for Selection {
    fn default() -> Self {
        Self {
            cone: None,
            rows: Vec::with_capacity(MAX),
            nearest: [f64::INFINITY; MAX],
            offers: 0,
            reach: 0.,
            elapsed: 0.,
            enabled: false,
            aspect: 1.,
        }
    }
}
impl Selection {
    /// Same f32 coordinates as the root matrix the offer would consume.
    pub fn may_offer(&self, [east, north, _]: [f64; 3]) -> bool {
        self.cone.is_some_and(|c| c.distance_xz(east as f32, -north as f32).is_some())
    }
    pub const BYTES: usize = MAX * size_of::<Offer>();
    pub fn retained_bytes(&self) -> usize {
        self.rows.capacity() * size_of::<Offer>()
    }
    pub fn bind(&mut self, ready: bool, aspect: f64) {
        self.enabled = ready;
        self.aspect = aspect;
        if !ready {
            self.cone = None;
        }
    }
    pub fn reset(&mut self) {
        self.begin();
        self.cone = None;
        self.elapsed = 0.;
        self.reach = 0.;
        self.enabled = false;
    }
    pub fn begin(&mut self) {
        self.nearest.fill(f64::INFINITY);
        self.offers = 0;
        self.rows.clear();
    }
    pub fn offer(
        &mut self,
        frame: [[f32; 4]; 4],
        member: usize,
        person: usize,
        a: AnimationState,
        look: Option<Look>,
    ) -> bool {
        let Some(c) = self.cone else { return false };
        if !matches!(a.name, Clip::Idle | Clip::Walk | Clip::Jog | Clip::Run)
            || member >= 14
            || !a.phase.is_finite()
            || !a.gait.is_finite()
            || !frame.iter().flatten().all(|v| v.is_finite())
        {
            return false;
        }
        let Some(d) = c.distance(&frame) else {
            return false;
        };
        self.offers += 1;
        let index = self.nearest.partition_point(|x| *x <= d);
        if index < MAX {
            self.nearest.copy_within(index..MAX - 1, index + 1);
            self.nearest[index] = d;
        }
        if self.rows.len() >= c.limit || d > self.reach {
            return false;
        }
        let motion = if !a.blend {
            a.name
        } else if a.gait < 0.5 {
            Clip::Walk
        } else if a.gait < 1.5 {
            Clip::Jog
        } else {
            Clip::Run
        };
        self.rows.push(Offer {
            frame,
            motion,
            phase: a.phase,
            person,
            member,
            look,
        });
        true
    }
    /// Replace the root immediately after an accepted offer. The distance,
    /// cone, budget and next pass's nearest list use the current fixed pose.
    pub fn set_last_frame(&mut self, frame: [[f32; 4]; 4]) {
        if let Some(row) = self.rows.last_mut() && frame.iter().flatten().all(|v| v.is_finite()) {
            row.frame = frame;
        }
    }
    pub fn finish(&mut self, camera: Camera, dt: f64, street: bool, budget: u8, reach: f64) {
        if !self.enabled || !street || budget < 12 {
            self.cone = None;
            self.rows.clear();
            return;
        }
        let limit = (usize::from(budget) * 2).min(MAX);
        let range = (reach * 1.9).min(85.).powi(2);
        self.reach = if self.offers > limit {
            self.nearest[limit - 1]
        } else {
            range
        };
        self.elapsed += dt;
        let v = (glam::DVec3::from_array(camera.target) - glam::DVec3::from_array(camera.eye))
            .normalize_or_zero();
        let f = glam::DVec2::new(v.x, v.z);
        let half = (((camera.fov.to_radians() * 0.5).tan() * self.aspect).atan() + 0.08)
            .min(std::f64::consts::FRAC_PI_2);
        self.cone = Some(Cone {
            eye: [camera.eye[0], camera.eye[2]],
            forward: f.normalize_or_zero().to_array(),
            sin: half.sin(),
            cos: if f.length_squared() < 0.04 {
                0.
            } else {
                half.cos()
            },
            range,
            limit,
        });
    }
    pub fn visible(&self) -> usize {
        self.rows.len()
    }
}
#[test]
fn display_motion_preserves_accepted_middle_distance_and_order() {
    let mut selection = Selection::default();
    selection.bind(true, 1.);
    selection.finish(Camera {
        eye: [0., 1., 0.], target: [5., 1., 0.], up: [0., 1., 0.],
        fov: 60., near: 0.1,
    }, 0., true, 24, 36.);
    let frame = |x| glam::Mat4::from_translation(glam::vec3(x, 0., 0.)).to_cols_array_2d();
    assert!(selection.offer(frame(4.), 0, 7, AnimationState::default(), None));
    let accepted = selection.nearest;
    selection.set_last_frame(frame(3.75));
    assert_eq!(selection.nearest, accepted);
    assert_eq!(selection.offers, 1);
    assert_eq!(selection.rows[0].person, 7);
    assert_eq!(selection.rows[0].frame, frame(3.75));
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PackedRow {
    model: [[f32; 4]; 4],
    pose: [f32; 4],
    dye: AvatarDye,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Material {
    dye: AvatarDyeRegions,
    cell: [f32; 4],
}
struct Draw {
    member: Member,
    wardrobe: AvatarWardrobe,
    bind: wgpu::BindGroup,
    uv: u64,
    instances: Range<u32>,
}
pub(super) struct Bank {
    pipeline: crate::sun_shadows::Pipeline,
    uv: wgpu::Buffer,
    indices: wgpu::Buffer,
    instances: wgpu::Buffer,
    bind: wgpu::BindGroup,
    draws: Vec<Draw>,
    packed: Vec<PackedRow>,
    textures: u64,
}
crate::antialiasing::visit::fields!(Bank;pipeline);
impl Bank {
    pub(super) fn buffer_bytes(&self) -> u64 {
        self.uv.size()
            + self.indices.size()
            + self.instances.size()
            + (self.draws.len() * size_of::<Material>()) as u64
    }
    pub(super) fn texture_bytes(&self) -> u64 {
        self.textures
    }
    pub(super) fn heap_bytes(&self) -> usize {
        self.draws.capacity() * size_of::<Draw>()
            + self.packed.capacity() * size_of::<PackedRow>()
            + self
                .draws
                .iter()
                .map(|d| {
                    d.member.name.capacity() + d.wardrobe.retained_bytes()
                        - size_of::<AvatarWardrobe>()
                })
                .sum::<usize>()
    }
    pub(super) fn clear(&mut self) {
        self.packed.clear();
    }
    fn stage(&mut self, frame: &Selection) -> Result<()> {
        self.packed.clear();
        for (i, d) in self.draws.iter_mut().enumerate() {
            let start = self.packed.len() as u32;
            for row in frame.rows.iter().filter(|r| r.member == i) {
                let clips = &d.member.clips;
                let clip = match row.motion {
                    Clip::Idle => clips.idle,
                    Clip::Walk => clips.walk,
                    Clip::Jog => clips.jog,
                    Clip::Run => clips.run,
                    _ => anyhow::bail!("unsupported street crowd motion"),
                };
                let phase = if row.motion == Clip::Idle {
                    frame.elapsed / clip.duration + row.person as f64 * 0.618034
                } else {
                    row.phase
                };
                ensure!(phase.is_finite(), "street crowd pose clock");
                let pos = (phase - phase.floor()) * f64::from(clip.frames);
                let k = pos.floor() as u32;
                let outfit = row
                    .look
                    .map_or(-1, |l| source_outfit(&d.wardrobe.matching, l));
                let dye = d.wardrobe.wear(outfit)?;
                self.packed.push(PackedRow {
                    model: row.frame,
                    pose: [
                        (clip.row + k) as f32,
                        (clip.row + (k + 1) % clip.frames) as f32,
                        pos.fract() as f32,
                        0.,
                    ],
                    dye,
                });
            }
            d.instances = start..self.packed.len() as u32;
        }
        ensure!(
            frame.visible() == self.packed.len(),
            "unmatched street crowd donor"
        );
        Ok(())
    }
    pub(super) fn flush(&self, r: &Renderer) -> bool {
        if self.packed.is_empty() {
            return false;
        }
        let bytes = bytemuck::cast_slice(&self.packed);
        r.queue.write_buffer(&self.instances, 0, bytes);
        if r.profiling {
            let mut u = r.uploads.lock().unwrap();
            u.0 += bytes.len() as u64;
            u.1 += 1;
        }
        true
    }
    pub(super) fn draw<'a>(
        &'a self,
        p: &mut wgpu::RenderPass<'a>,
        stats: &mut DrawStats,
        shadow: bool,
    ) {
        if self.packed.is_empty() {
            return;
        }
        p.set_pipeline(if shadow {
            crate::sun_shadows::Pipeline::depth_ref(&self.pipeline)
        } else {
            &self.pipeline
        });
        p.set_bind_group(1, &self.bind, &[]);
        p.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        p.set_vertex_buffer(1, self.instances.slice(..));
        for d in &self.draws {
            if d.instances.is_empty() {
                continue;
            }
            p.set_bind_group(2, &d.bind, &[]);
            p.set_vertex_buffer(0, self.uv.slice(d.uv..));
            let m = &d.member;
            p.draw_indexed(
                m.index as u32..(m.index + m.indices) as u32,
                0,
                d.instances.clone(),
            );
            stats.actor_draws += 1;
            stats.simple_person_draws += 1;
            stats.simple_person_instances += d.instances.len() as u64;
            stats.triangles += (m.indices / 3 * d.instances.len()) as u64;
        }
    }
}

pub fn shader(profile: SourceProfile) -> Result<String> {
    let mut code = super::shader(Some(profile))?;
    let start = code
        .find("struct SimplePerson")
        .context("street crowd world prelude")?;
    let end = code.find("@fragment").context("street crowd lighting")?;
    let source = include_str!("../../../../shaders/avatar.wgsl");
    let regions = &source[source.find("struct Regions").context("avatar regions")?
        ..source.find("struct Material").context("avatar material")?];
    let dye = source[source.find("fn in_rect").context("avatar dye")?
        ..source.find("// Three187").context("avatar dye end")?]
        .replace(
            "fn dyed(c:vec3<f32>,uv:vec2<f32>)",
            "fn dyed(c:vec3<f32>,uv:vec2<f32>,top:vec4<f32>,bottom:vec4<f32>)",
        )
        .replace("let top=pose.body.top;let bottom=pose.body.bottom;", "");
    let body=r#"
struct Cloth {dye:Regions, cell:vec4<f32>}
@group(1) @binding(0) var vat:texture_2d<f32>;
@group(1) @binding(1) var atlas:texture_2d<f32>;
@group(1) @binding(2) var cloth_sampler:sampler;
@group(2) @binding(0) var<uniform> material:Cloth;
fn crowd_normal(word:f32)->vec3<f32>{
    var p=vec2(word%32.,floor(word/32.))*(2./31.)-1.;
    let z=1.-abs(p.x)-abs(p.y);
    if(z<0.){p=(1.-abs(p.yx))*sign(p);}
    return vec3(p,z);
}
@vertex fn vs_crowd(@builtin(vertex_index) v:u32,@location(0) uv:vec2<f32>,
    @location(1) a:vec4<f32>,@location(2) b:vec4<f32>,@location(3) c:vec4<f32>,@location(4) d:vec4<f32>,
    @location(5) pose:vec4<f32>,@location(6) top:vec4<f32>,@location(7) bottom:vec4<f32>)->Output{
    let first=textureLoad(vat,vec2<i32>(i32(v),i32(pose.x)),0);
    let next=textureLoad(vat,vec2<i32>(i32(v),i32(pose.y)),0);
    let world=mat4x4(a,b,c,d)*vec4(mix(first.xyz,next.xyz,pose.z),1.);
    var out:Output;
    out.clip=camera.view_projection*world;out.world=world.xyz;out.color=vec3(1.);
    out.normal=normalize(mat3x3(a.xyz,b.xyz,c.xyz)*mix(crowd_normal(first.w),crowd_normal(next.w),pose.z));
    out.uv=uv;out.top=top;out.bottom=bottom;
    DEPTH
    return out;
}
@fragment fn fs_shadow(in:Output){if(textureSample(atlas,cloth_sampler,in.uv).a<.35){discard;}}
"#.replace("DEPTH",if profile==SourceProfile::BaseLightingAtmosphereNoPost{"out.view_depth=out.clip.w;"}else{""});
    code.replace_range(start..end, &format!("{regions}\n{body}\n{dye}\n"));
    let at = code
        .find("struct Output {")
        .context("street crowd varyings")?
        + "struct Output {".len();
    code.insert_str(
        at,
        "@location(6) uv:vec2<f32>, @location(7) top:vec4<f32>, @location(8) bottom:vec4<f32>,",
    );
    let at = code
        .find("@fragment fn fs_double_sided")
        .context("street crowd two-sided lighting")?;
    let at = at + code[at..].find('{').context("street crowd fragment")? + 1;
    code.insert_str(at,"let pixel=textureSample(atlas,cloth_sampler,in.uv);if(pixel.a<.35){discard;} let cloth=dyed(pixel.rgb,(in.uv*material.cell.xy+material.cell.zw)/512.,in.top,in.bottom);");
    let at = at
        + code[at..]
            .find("in.color")
            .context("street crowd diffuse")?;
    code.replace_range(at..at + 8, "cloth");
    Ok(code)
}

pub fn atlas_pixels(webp: &[u8]) -> Result<Vec<u8>> {
    use image::ImageDecoder;
    ensure!(webp.len() <= 1024 * 1024, "street crowd atlas encoded size");
    let decoder = image::codecs::webp::WebPDecoder::new(std::io::Cursor::new(webp))?;
    ensure!(
        decoder.dimensions() == (1024, 1024) && decoder.color_type() == image::ColorType::Rgba8,
        "street crowd atlas dimensions"
    );
    let mut pixels = Vec::with_capacity(5592404);
    pixels.resize(1024 * 1024 * 4, 0);
    decoder.read_image(&mut pixels)?;
    // Filter in linear light and encode back to sRGB for each smaller level.
    let mut linear = [0f64; 256];
    for (i, c) in linear.iter_mut().enumerate() {
        let v = i as f64 / 255.;
        *c = if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        };
    }
    let mut side = 1024;
    while side > 1 {
        let at = pixels.len() - side * side * 4;
        for y in 0..side / 2 {
            for x in 0..side / 2 {
                let k = at + (y * side + x) * 8;
                for channel in 0..4 {
                    let b = k + channel;
                    let values = [
                        pixels[b],
                        pixels[b + 4],
                        pixels[b + 4 * side],
                        pixels[b + 4 * side + 4],
                    ];
                    let c = if channel == 3 {
                        ((values.iter().map(|&v| u32::from(v)).sum::<u32>() + 2) / 4) as u8
                    } else {
                        let v = values.iter().map(|&v| linear[v as usize]).sum::<f64>() * 0.25;
                        let encoded = if v <= 0.0031308 {
                            12.92 * v
                        } else {
                            1.055 * v.powf(1. / 2.4) - 0.055
                        };
                        (encoded * 255.).round() as u8
                    };
                    pixels.push(c);
                }
            }
        }
        side /= 2;
    }
    Ok(pixels)
}

impl Renderer {
    pub fn street_crowd_ready(&self) -> bool {
        self.simple_people
            .as_ref()
            .is_some_and(|b| b.middle.is_some())
    }
    pub fn update_street_crowd(&mut self, frame: &Selection) -> Result<()> {
        let Some(bank) = self.simple_people.as_mut().and_then(|b| b.middle.as_mut()) else {
            ensure!(
                frame.visible() == 0,
                "street crowd retired before publication"
            );
            return Ok(());
        };
        bank.stage(frame)?;
        #[cfg(windows)]
        self.nr_actors(crate::dlss_nr::Group::Middle,
            frame.rows.iter().map(|p| crate::dlss_nr::Actor::person(p.person as u64, p.frame, 1.)));
        self.mark_source_people_dirty();
        Ok(())
    }
    pub async fn prepare_street_crowd(&mut self, bytes: &[u8], webp: &[u8]) -> Result<()> {
        let people = self
            .simple_people
            .as_ref()
            .context("street crowd FigureKit absent")?;
        people.check(self)?;
        let scene = people.scene.as_ref().context("street crowd scene")?;
        ensure!(
            people.middle.is_none() && people.source_queue.is_some(),
            "street crowd pose owner"
        );
        let shared = if scene.profile == SourceProfile::BaseLightingAtmosphereNoPost {
            &self
                .shared_atmosphere
                .as_ref()
                .context("street crowd atmosphere")?
                .layout
        } else {
            self.shared_lighting
                .as_ref()
                .context("street crowd lighting")?
                .layout()
        };
        let data = Atlas::decode(bytes)?;
        let rgba = atlas_pixels(webp)?;
        let code = shader(scene.profile)?;
        let d = &self.device;
        let oom = d.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = d.push_error_scope(wgpu::ErrorFilter::Validation);
        let texture = |width, height, mip_level_count, format, pixels: &[u8]| {
            d.create_texture_with_data(
                &self.queue,
                &wgpu::TextureDescriptor {
                    label: Some("Source Rocketbox crowd"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                pixels,
            )
        };
        let vat = texture(
            data.width,
            data.height,
            1,
            wgpu::TextureFormat::Rgba16Float,
            &data.texels,
        );
        let atlas = texture(1024, 1024, 11, wgpu::TextureFormat::Rgba8UnormSrgb, &rgba);
        let sampler = d.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });
        let tex = |binding, visibility, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("crowd motion and atlas"),
            entries: &[
                tex(0, wgpu::ShaderStages::VERTEX, false),
                tex(1, fragment, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: fragment,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("crowd motion and atlas"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &vat.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        &atlas.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let cloth = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("crowd clothing"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: fragment,
                count: None,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(size_of::<Material>() as u64),
                },
            }],
        });
        let buffer = |usage, contents: &[u8]| {
            d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("street crowd"),
                contents,
                usage,
            })
        };
        let indices = buffer(wgpu::BufferUsages::INDEX, &data.geometry);
        let mut draws = Vec::with_capacity(data.members.len());
        let mut coords = Vec::new();
        for (i, (member, wardrobe)) in data.members.into_iter().enumerate() {
            let x = (i * 4 % 8 * 128 + 4) as f32;
            let y = (i * 4 / 8 * 128 + 4) as f32;
            let material = Material {
                dye: wardrobe.regions(),
                cell: [1024., 1024., -x, -y].map(|v| v * 512. / 120.),
            };
            let uniform = buffer(wgpu::BufferUsages::UNIFORM, bytemuck::bytes_of(&material));
            let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("crowd clothing"),
                layout: &cloth,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                }],
            });
            let uv = coords.len() as u64;
            coords.extend_from_slice(&data.geometry[member.uv * 2..][..member.vertices * 4]);
            draws.push(Draw {
                member,
                wardrobe,
                bind,
                uv,
                instances: 0..0,
            });
        }
        let uv = buffer(wgpu::BufferUsages::VERTEX, &coords);
        let instances = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("street crowd frames"),
            size: QUEUE as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pipeline_layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("street crowd"),
            immediate_size: 0,
            bind_group_layouts: &[
                Some(&self.camera_layout),
                Some(&layout),
                Some(&cloth),
                Some(shared),
            ],
        });
        let module = crate::portable_depth::create_with_quality(
            d,
            wgpu::ShaderModuleDescriptor {
                label: Some("street crowd"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },
            self.shadow_quality(),
        );
        let pipeline = crate::sun_shadows::Pipeline::with_alpha(
            d,
            &wgpu::RenderPipelineDescriptor {
                label: Some("street crowd"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_crowd"),
                    compilation_options: Default::default(),
                    buffers: &[
                        Some(wgpu::VertexBufferLayout {
                            array_stride: 4,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &wgpu::vertex_attr_array![0=>Unorm16x2],
                        }),
                        Some(wgpu::VertexBufferLayout {
                            array_stride: size_of::<PackedRow>() as u64,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: &wgpu::vertex_attr_array![1=>Float32x4,2=>Float32x4,3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4,7=>Float32x4],
                        }),
                    ],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_double_sided"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: SCENE_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: scene.samples,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            },
            Some("fs_shadow"),
        );
        let bank = Bank {
            pipeline,
            uv,
            indices,
            instances,
            bind,
            draws,
            packed: Vec::with_capacity(MAX),
            textures: (data.texels.len() + rgba.len()) as u64,
        };
        let validation = validation.pop();
        let oom = oom.pop();
        self.wait_source_preparation().await?;
        if let Some(e) = validation.await.or(oom.await) {
            anyhow::bail!("Source street crowd preparation: {e}");
        }
        ensure!(
            bank.buffer_bytes() + bank.texture_bytes() <= GPU as u64 && bank.heap_bytes() <= CPU,
            "street crowd bank invoice"
        );
        self.simple_people.as_mut().unwrap().middle = Some(bank);
        Ok(())
    }
}
