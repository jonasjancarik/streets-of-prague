//! Christmas tree and market surfaces, grouped by Source material and ground anchor.
use super::{Instance, Ready, Surface};
use crate::{Renderer, diagnostics::DrawStats};
use anyhow::{Context, Result, ensure};
use sop_world::festive::{Catalogue, GEOMETRY_BYTES};
use std::sync::Mutex;
use wgpu::BufferUsages as Usage;
#[path="festive_lights.rs"]
mod lights;
#[path="park_perennials.rs"]
mod park;
pub use lights::Anchor;
const MAX: usize = 279;
const POSES:usize=MAX+lights::BULBS;
pub const CPU: usize = park::CPU + lights::CPU + GEOMETRY_BYTES + 40 * 1024 * 1024;
pub const GPU: usize = park::GPU + GEOMETRY_BYTES + 26 * 1024 * 1024 + POSES * 80 + 12 * 44 + 16;
pub type Locations = [[Option<[f32; 3]>; 13]; 4];
pub struct Assets {
    catalogue: Catalogue,
    data: Vec<u8>,
    images: Vec<image::RgbaImage>,
}
pub fn load() -> Result<Assets> {
    let (catalogue, data) = sop_world::festive::geometry()?;
    ensure!(catalogue.ranges.len() == MAX, "festive ranges");
    let mut images = Vec::new();
    for (bytes, dims) in [
        (
            include_bytes!("../../../../public/street-trees.webp").as_slice(),
            (1536, 512),
        ),
        (
            include_bytes!("../../../../public/market-planks.webp").as_slice(),
            (1024, 1024),
        ),
        (
            include_bytes!("../../../../public/market-shingles.webp").as_slice(),
            (1024, 1024),
        ),
        (
            include_bytes!("../../../../public/market-goods.webp").as_slice(),
            (1024, 1280),
        ),
        (
            include_bytes!("../../../../public/market-planks-normal.webp").as_slice(),
            (512, 512),
        ),
        (
            include_bytes!("../../../../public/market-shingles-normal.webp").as_slice(),
            (512, 512),
        ),
    ] {
        let rgba =
            image::load_from_memory_with_format(bytes, image::ImageFormat::WebP)?.into_rgba8();
        ensure!(rgba.dimensions() == dims, "market source texture");
        images.push(rgba);
    }
    Ok(Assets {
        catalogue,
        data,
        images,
    })
}
crate::antialiasing::visit::fields!(Bank;lit,glow,plants);
pub(super) struct Bank {
    lit: crate::antialiasing::Pipeline,
    plants: crate::antialiasing::Pipeline,
    glow: crate::antialiasing::Pipeline,
    shadow: wgpu::RenderPipeline,
    bulb: wgpu::Buffer,
    mesh: wgpu::Buffer,
    buffer: wgpu::Buffer,
    poses: wgpu::BindGroup,
    season: wgpu::Buffer,
    materials: Vec<wgpu::BindGroup>,
    catalogue: Catalogue,
    upload: Mutex<Upload>,
}
struct Upload {
    beds:park::Beds,
    lights:lights::Lights,
    instances: Vec<Instance>,
    draws: Vec<[u32; 3]>,
    last: Option<(Locations, f32, f32)>,
    dirty: bool,
    sent_season: Option<[f32; 4]>,
}

fn same_layout(old: Option<&(Locations, f32, f32)>, at: &Locations, dark: f32, moved: bool) -> bool {
    // At daylight the glow draws and crown bulbs disappear. Other changes
    // in the light or snow leave the instance list and its order intact.
    !moved && old.is_some_and(|(prior, d, _)| (*d > 0.) == (dark > 0.) && prior == at)
}
fn shader(vertex: bool) -> Result<String> {
    let s = super::terraces::timber_shader(vertex)?;
    let (vs, _) = s
        .split_once("@fragment fn fs_umbrella")
        .context("market vertex")?;
    let out = vs
        .replace(
            "@location(4)uv:vec2<f32>};",
            "@location(4)uv:vec2<f32>,@location(5)@interpolate(flat)season:vec3<f32>};",
        )
        .replace(
            "o.colour=vec4(c*a.colour.rgb,a.colour.w);",
            "o.season=a.colour.xyz;o.colour=vec4(c,1.);",
        );
    ensure!(
        out.contains("o.season=") && out.contains("season:vec3"),
        "market instance contract"
    );
    Ok(out + include_str!("festive.wgsl"))
}
impl Renderer {
    pub async fn prepare_festive(&mut self, assets: Assets, samples: u32) -> Result<()> {
        let kit = self.umbrellas.as_ref().context("Christmas canopy")?;
        let light = self.shared_atmosphere.as_ref().context("Christmas light")?;
        let code = shader(kit.vertex_instances)?;
        let mut instances = Vec::new();
        instances.try_reserve_exact(POSES)?;
        let beds=park::Beds::new(&self.device)?;
        let lights=lights::Lights::new(&assets.catalogue,&assets.data)?;
        let mut draws = Vec::new();
        draws.try_reserve_exact(MAX)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let mesh = crate::buffer_upload::create(
            &self.device,
            "Christmas trees and market huts",
            &assets.data,
            Usage::VERTEX|Usage::COPY_DST,
        );
        let bulb=crate::buffer_upload::create(&self.device,"Christmas crown bulb",bytemuck::cast_slice(&lights::tetrahedron()),Usage::VERTEX);
        let layout = kit.pipeline.get_bind_group_layout(1);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Christmas locations"),
            size: ((POSES + park::CAP) * 80) as u64,
            usage: Usage::COPY_DST
                | if kit.vertex_instances {
                    Usage::VERTEX
                } else {
                    Usage::STORAGE
                },
            mapped_at_creation: false,
        });
        let entries = [wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }];
        let poses = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Christmas poses"),
            layout: &layout,
            entries: if kit.vertex_instances { &[] } else { &entries },
        });
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let season = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Market light and snow"),
            size: 16,
            usage: Usage::UNIFORM | Usage::COPY_DST,
            mapped_at_creation: false,
        });
        let atlas = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Christmas surfaces"),
                entries: &[
                    texture(0),
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    texture(2),
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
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
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let views: Vec<_> = assets
            .images
            .into_iter()
            .enumerate()
            .map(|(i, rgba)| {
                let (w, h) = rgba.dimensions();
                let format = if i < 4 {
                    wgpu::TextureFormat::Rgba8UnormSrgb
                } else {
                    wgpu::TextureFormat::Rgba8Unorm
                };
                crate::formed_sedan::upload_mips_levels(
                    self,
                    &mut encoder,
                    &rgba,
                    w,
                    h,
                    format,
                    w.max(h).ilog2() + 1,
                )
                .create_view(&Default::default())
            })
            .collect();
        self.queue.submit([encoder.finish()]);
        let materials = [(0, 4), (1, 4), (2, 5), (3, 4)]
            .into_iter()
            .map(|(i, n)| {
                let mut options = crate::formed_sedan::textures::sampler(i == 0 || i == 3);
                options.anisotropy_clamp = if i == 0 { 4 } else { 8 };
                let sampler = self.device.create_sampler(&options);
                self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("festive maps"),
                    layout: &atlas,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&views[i]),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(&views[n]),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: season.as_entire_binding(),
                        },
                    ],
                })
            })
            .collect();
        let pl = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("festive surfaces"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(&atlas),
                    Some(&light.layout),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(
            &self.device,
            wgpu::ShaderModuleDescriptor {
                label: Some("Christmas trees and stalls"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },
            self.shadow_quality(),
        );
        let (lit, shadow, workers) = self.canopy_pipelines(
            &pl,
            &module,
            samples,
            kit.vertex_instances,
            Surface::Festive,
        );
        let (plants,_,plant_workers)=self.canopy_pipelines(&pl,&module,samples,kit.vertex_instances,Surface::Tent);
        let (glow, _, extra) =
            self.canopy_pipelines(&pl, &module, samples, kit.vertex_instances, Surface::Glow);
        let validation = validation.pop();
        let oom = oom.pop();
        let (v, o) = (validation.await, oom.await);
        for w in workers.into_iter().chain(extra).chain(plant_workers) {
            w.await?;
        }
        ensure!(
            v.is_none() && o.is_none(),
            "Christmas preparation {v:?} {o:?}"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        self.umbrellas.as_mut().unwrap().festive = Some(Bank {
            lit,
            plants,
            shadow,
            glow,
            mesh: mesh?,
            bulb: bulb?,
            buffer,
            poses,
            season,
            materials,
            catalogue: assets.catalogue,
            upload: Mutex::new(Upload {
                beds,
                lights,
                instances,
                draws,
                last: None,
                dirty: false,
                sent_season: None,
            }),
        });
        Ok(())
    }
    pub fn stage_festive(&self, at: Locations, anchors:[Option<Anchor<'_>>;4], night: f32, snow: f32) -> Result<()> {
        let Some(bank) = self.umbrellas.as_ref().and_then(|u| u.festive.as_ref()) else {
            ensure!(
                at.iter().flatten().all(Option::is_none),
                "festive models unavailable"
            );
            return Ok(());
        };
        let dark = (night * 3.).min(1.);
        let mut u = bank.upload.lock().unwrap();
        let moved = u.lights.stage(anchors)?;
        if same_layout(u.last.as_ref(), &at, dark, moved) {
            let (_, prior_dark, prior_snow) = u.last.as_mut().unwrap();
            *prior_dark = dark;
            *prior_snow = snow;
            return Ok(());
        }
        if u.last.as_ref().is_none_or(|(old,_,_)|old!=&at){self.stage_stove_pipes(&at,&bank.catalogue.flues);}
        u.instances.clear();
        u.draws.clear();
        for kind in 0..=6 {
            if kind == 6 && dark <= 0. {
                continue;
            }
            for &[site, anchor, k, first, n] in &bank.catalogue.ranges {
                if k != kind {
                    continue;
                }
                let Some([x, y, z]) = at[site as usize][anchor as usize] else {
                    continue;
                };
                u.instances.push(Instance {
                    matrix: [
                        [1., 0., 0., 0.],
                        [0., 1., 0., 0.],
                        [0., 0., 1., 0.],
                        [x, z, -y, 1.],
                    ],
                    colour: [kind as f32, 0., 0., 1.],
                });
                u.draws.push([kind, first, n]);
            }
        }
        let Upload{lights,instances,..}=&mut *u;
        lights.append(instances,&at,dark);
        u.dirty = true;
        u.last = Some((at, dark, snow));
        Ok(())
    }
    pub(super) fn flush_festive(&self) -> (u64, u64) {
        let Some(b) = self.umbrellas.as_ref().and_then(|u| u.festive.as_ref()) else {
            return (0, 0);
        };
        let mut u = b.upload.lock().unwrap();
        let (mut park_bytes, mut park_writes) = u.beds.flush(&self.queue, &b.buffer);
        if !u.instances.is_empty() {
            let &(_, dark, snow) = u.last.as_ref().expect("staged market poses");
            let season = [dark, snow, 0., 0.];
            if u.sent_season != Some(season) {
                self.queue.write_buffer(&b.season, 0, bytemuck::bytes_of(&season));
                u.sent_season = Some(season);
                park_bytes += 16;
                park_writes += 1;
            }
        }
        if !u.dirty {
            return (park_bytes,park_writes);
        }
        u.dirty = false;
        if u.instances.is_empty() {
            return (park_bytes,park_writes);
        }
        let (bytes,writes)=u.lights.flush(&self.queue,&b.mesh);
        let data = bytemuck::cast_slice(&u.instances);
        self.queue.write_buffer(&b.buffer, 0, data);
        (park_bytes+bytes+data.len() as u64, park_writes+writes+1)
    }
}
impl Ready {
    pub(super) fn draw_festive(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        stats: &mut DrawStats,
        shadow: bool,
    ) {
        if !shadow{self.draw_park_beds(pass,stats);}
        let Some(b) = &self.festive else { return };
        let u = b.upload.lock().unwrap();
        if u.dirty || u.instances.is_empty() {
            return;
        }
        pass.set_bind_group(1, &b.poses, &[]);
        pass.set_vertex_buffer(0, b.mesh.slice(..));
        if self.vertex_instances {
            pass.set_vertex_buffer(1, b.buffer.slice(..));
        }
        let mut prev = None;
        for (i, &[kind, start, n]) in u.draws.iter().enumerate() {
            if shadow && kind >= 5 {
                break;
            }
            if prev != Some(kind) {
                pass.set_pipeline(if shadow {
                    &b.shadow
                } else if kind == 6 {
                    &b.glow
                } else {
                    &b.lit
                });
                pass.set_bind_group(
                    2,
                    &b.materials[match kind {
                        2..=4 => kind as usize - 1,
                        _ => 0,
                    }],
                    &[],
                );
                prev = Some(kind);
            }
            pass.draw(start..start + n, i as u32..i as u32 + 1);
            stats.actor_draws += 1;
            stats.triangles += u64::from(n / 3);
        }
        if !shadow && u.instances.len()>u.draws.len() {
            pass.set_pipeline(&b.lit);
            pass.set_bind_group(2,&b.materials[0],&[]);
            pass.set_vertex_buffer(0,b.bulb.slice(..));
            pass.draw(0..12,u.draws.len() as u32..u.instances.len() as u32);
            stats.actor_draws+=1;
            stats.triangles+=4*(u.instances.len()-u.draws.len()) as u64;
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn dusk_and_snow_reuse_positions_but_daylight_and_anchor_changes_rebuild() {
        let mut at = super::Locations::default();
        at[2][0] = Some([123., 20., -8.]);
        let old = (at, 0.2, 0.);
        assert!(super::same_layout(Some(&old), &at, 0.201, false));
        assert!(super::same_layout(Some(&(at, 0.2, 1.)), &at, 0.2, false));
        assert!(!super::same_layout(None, &at, 0.2, false));
        assert!(!super::same_layout(Some(&old), &at, 0., false));
        assert!(!super::same_layout(Some(&(at, 0., 1.)), &at, 0.2, false));
        assert!(!super::same_layout(Some(&old), &at, 0.2, true));
        at[2][0] = None;
        assert!(!super::same_layout(Some(&old), &at, 0.2, false));
    }
    #[test]
    fn validate_markets() {
        for vertex in [true, false] {
            let s = super::shader(vertex).unwrap();
            let m = wgpu::naga::front::wgsl::parse_str(&s).unwrap();
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::empty(),
            )
            .validate(&m)
            .unwrap();
        }
    }
}
