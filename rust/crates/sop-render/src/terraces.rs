//! Café parasols reuse the double-sided lamp-lit canopy paths. Timber uses
//! the already resident furniture atlas, without the bench wear shader.
use super::{Instance, Ready};
use crate::{Renderer, diagnostics::DrawStats};
use anyhow::{Context, Result, ensure};
use sop_world::terraces::{
    BARE_VERTICES, CLOSE, FRAME_BYTES, GEOMETRY_BYTES, MENU_VERTICES, MOST, SERVED_VERTICES, Table,
};
use std::sync::Mutex;
use wgpu::BufferUsages as Usage;

pub const SHOP_DISPLAYS:usize=35*sop_world::building_close::MAX_SOURCE_WALLS;
const STALLS:usize=59+SHOP_DISPLAYS;
const CAP: usize = MOST + CLOSE + STALLS;
use sop_world::terraces::{MARKET_SIZE,STALL_VERTICES};
#[derive(Clone,Copy,PartialEq)]
pub struct Stall {pub pose:[f32;4],pub kind:usize}
pub const GPU_BYTES: usize = GEOMETRY_BYTES + CAP * 80 + MARKET_SIZE - 48 - 512*1024*4 + 2_796_204;
pub const CPU_BYTES: usize =
    2 * MARKET_SIZE + 2 * GEOMETRY_BYTES + STALLS*size_of::<Stall>() + 256 * 1024 + MOST * size_of::<Table>() + CAP * 160 + size_of::<Bank>();
crate::antialiasing::visit::fields!(Bank;wood,market);
pub(super) struct Bank {
    market:crate::antialiasing::Pipeline,
    market_shadow:wgpu::RenderPipeline,
    stalls:wgpu::Buffer,
    cards:wgpu::BindGroup,
    geometry: wgpu::Buffer,
    buffer: wgpu::Buffer,
    bind: wgpu::BindGroup,
    material: wgpu::BindGroup,
    wood: crate::antialiasing::Pipeline,
    shadow: wgpu::RenderPipeline,
    upload: Mutex<Upload>,
}
struct Upload {
    previous_stalls:Vec<Stall>,
    ends:[usize;12],
    previous: Vec<Table>,
    rows: Vec<Instance>,
    far: usize,
    street: bool,
    served: usize,
    dirty: bool,
}
// Use the fixed table position so walking past, changing LOD or reordering
// a batch never moves a drink from one table to another.
fn has_coffee([x, _, z, _]: [f32; 4]) -> bool {
    let a = (x * 100.).round() as i32;
    let b = (z * 100.).round() as i32;
    (a.wrapping_mul(73_856_093) ^ b.wrapping_mul(19_349_663)) >= 0
}

impl Upload {
    fn new() -> Result<Self> {
        let mut previous = Vec::new();
        let mut rows = Vec::new();
        previous.try_reserve_exact(MOST)?;
        rows.try_reserve_exact(CAP)?;
        let mut previous_stalls=Vec::new();
        previous_stalls.try_reserve_exact(STALLS)?;
        Ok(Self {
            previous_stalls,ends:[0;12],
            previous,
            rows,
            far: 0,
            street: false,
            served: 0,
            dirty: false,
        })
    }
    fn stage(&mut self, tables: &[Table], street: bool) -> Result<()> {
        if tables == self.previous && street == self.street {
            return Ok(());
        }
        ensure!(
            tables.len() <= MOST
                && tables.iter().filter(|t| t.close).count() <= CLOSE
                && tables
                    .iter()
                    .all(|t| t.pose.into_iter().all(f32::is_finite)),
            "Source terrace frame"
        );
        self.street = street;
        self.served = 0;
        self.previous_stalls.clear();
        self.ends=[0;12];
        self.previous.clear();
        self.previous.extend_from_slice(tables);
        self.rows.clear();
        for close in [false, true] {
            for t in tables.iter().filter(|t| t.close == close) {
                let [x, y, z, angle] = t.pose;
                let (s, c) = f64::from(angle).sin_cos();
                let (s, c) = (s as f32, c as f32);
                let channel = |shift: u32| {
                    let v = f64::from((t.colour >> shift) & 255) / 255.;
                    if v < 0.04045 {
                        (v / 12.92) as f32
                    } else {
                        ((v + 0.055) / 1.055).powf(2.4) as f32
                    }
                };
                self.rows.push(Instance {
                    matrix: [
                        [c, 0., -s, 0.],
                        [0., 1., 0., 0.],
                        [s, 0., c, 0.],
                        [x, z, -y, 1.],
                    ],
                    colour: [channel(16), channel(8), channel(0), 1.],
                });
            }
            if !close {
                self.far = self.rows.len();
            }
        }
        // Cloth alone takes the place's colour. The furniture has its own tones.
        for i in self.far..tables.len() {
            self.rows.push(Instance {
                matrix: self.rows[i].matrix,
                colour: [1.; 4],
            });
        }
        // Mesh prefixes share the chair and parasol geometry. Only the
        // close timber instances need grouping, leaving stall offsets intact.
        if street {
            let frames = &mut self.rows[tables.len()..];
            frames.sort_unstable_by_key(|row| has_coffee(row.matrix[3]));
            self.served = frames.iter().filter(|row| has_coffee(row.matrix[3])).count();
        }
        self.dirty = true;
        Ok(())
    }
}
pub(super) fn timber_shader(vertex_instances: bool) -> Result<String> {
    let s = super::shader(vertex_instances)?;
    let mut s = s.replace(
        "struct Instance{matrix:",
        r#"@group(2) @binding(0)var timber:texture_2d<f32>;
@group(2) @binding(1)var grain:sampler;
struct Instance{matrix:"#,
    );
    for (from, to) in [
        (
            "@location(3)depth:f32};",
            "@location(3)depth:f32,@location(4)uv:vec2<f32>};",
        ),
        (
            "fn vs_umbrella(",
            "fn vs_umbrella(@location(8)uv:vec2<f32>,",
        ),
        ("var o:Out;o.clip=", "var o:Out;o.uv=uv;o.clip="),
        ("if !front && i.colour.w<0.{discard;}", ""),
        (
            "source_lambert(i.colour.rgb,n,i.world)",
            "source_lambert(i.colour.rgb*textureSample(timber,grain,i.uv).rgb,n,i.world)",
        ),
    ] {
        ensure!(
            s.matches(from).count() == 1,
            "terrace canopy shader contract"
        );
        s = s.replacen(from, to, 1);
    }
    Ok(s)
}
impl Renderer {
    pub async fn prepare_terraces(&mut self, geometry: &[u8], market_data:&[u8], samples: u32) -> Result<()> {
        let kit = self.umbrellas.as_ref().context("terrace canopy kit")?;
        let bins = self
            .furniture_bins
            .as_ref()
            .context("terrace furniture atlas")?;
        let light = self.shared_atmosphere.as_ref().context("terrace light")?;
        ensure!(
            kit.terraces.is_none() && geometry.len() == GEOMETRY_BYTES && market_data.len()==MARKET_SIZE,
            "terrace geometry or owner"
        );
        let upload = Mutex::new(Upload::new()?);
        let code = timber_shader(kit.vertex_instances)?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let geometry = crate::buffer_upload::create(
            &self.device,
            "Source terrace models",
            geometry,
            Usage::VERTEX,
        );
        let layout = kit.pipeline.get_bind_group_layout(1);
        let material = bins.material_bind.clone();
        let atlas = bins.terrace_layout();
        let mut encoder=self.device.create_command_encoder(&Default::default());
        let split=48+512*1024*4;
        let texture=crate::formed_sedan::upload_mips_levels(self,&mut encoder,&market_data[48..split],512,1024,wgpu::TextureFormat::Rgba8UnormSrgb,11);
        self.queue.submit([encoder.finish()]);
        let sampler=self.device.create_sampler(&crate::formed_sedan::textures::sampler(true));
        let cards = bins.market_cards(self, &atlas, &sampler, &texture);
        let stalls=crate::buffer_upload::create(&self.device,"Source market stalls",&market_data[split..],Usage::VERTEX);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source terrace transforms"),
            size: (CAP * 80) as u64,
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
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source terrace poses"),
            layout: &layout,
            entries: if kit.vertex_instances { &[] } else { &entries },
        });
        let pl = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source café chairs"),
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
                label: Some("Source café timber"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },
            self.shadow_quality(),
        );
        let (wood, shadow, workers) =
            self.canopy_pipelines(&pl, &module, samples, kit.vertex_instances, super::Surface::Wood);
        let (market,market_shadow,market_workers)=self.canopy_pipelines(&pl,&module,samples,kit.vertex_instances,super::Surface::Tent);
        let validation = validation.pop();
        let oom = oom.pop();
        let (validation, oom) = (validation.await, oom.await);
        for errors in workers.into_iter().chain(market_workers) { errors.await?; }
        ensure!(
            validation.is_none() && oom.is_none(),
            "terrace GPU preparation: {validation:?} {oom:?}"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        self.umbrellas.as_mut().unwrap().terraces = Some(Bank {
            market,market_shadow,stalls:stalls?,cards,
            geometry: geometry?,
            buffer,
            bind,
            material,
            wood,
            shadow,
            upload,
        });
        Ok(())
    }

    pub fn stage_terraces(&self, tables: &[Table], street: bool) -> Result<()> {
        let Some(bank) = self.umbrellas.as_ref().and_then(|u| u.terraces.as_ref()) else {
            ensure!(tables.is_empty(), "terrace models unavailable");
            return Ok(());
        };
        bank.upload.lock().unwrap().stage(tables, street)
    }
    pub fn stage_stalls(&self, stalls:&[Stall])->Result<()> {
        let Some(bank)=self.umbrellas.as_ref().and_then(|u|u.terraces.as_ref()) else {
            ensure!(stalls.is_empty(),"market models unavailable");return Ok(());
        };
        let mut u=bank.upload.lock().unwrap();
        if u.previous_stalls==stalls{return Ok(());}
        ensure!(stalls.len()<=STALLS && stalls.iter().all(|s|s.kind<12 && s.pose.into_iter().all(f32::is_finite)),"market stall frame");
        let tables=u.previous.len()*2-u.far;
        u.rows.truncate(tables);
        u.previous_stalls.clear();u.previous_stalls.extend_from_slice(stalls);
        for kind in 0..12 {
            for stall in stalls.iter().filter(|s|s.kind==kind) {
                let [x,y,z,a]=stall.pose;
                let (s,c)=a.sin_cos();
                u.rows.push(Instance{matrix:[[c,0.,-s,0.],[0.,1.,0.,0.],[s,0.,c,0.],[x,z,-y,1.]],colour:[1.;4]});
            }
            u.ends[kind]=u.rows.len();
        }
        u.dirty=true;
        Ok(())
    }
    pub(crate) fn flush_terraces(&self) -> (u64,u64) {
        let (b,n)=self.flush_cafe();let (x,y)=self.flush_festive();(b+x,n+y)
    }
    fn flush_cafe(&self) -> (u64, u64) {
        let Some(bank) = self.umbrellas.as_ref().and_then(|u| u.terraces.as_ref()) else {
            return (0, 0);
        };
        let mut u = bank.upload.lock().unwrap();
        if !u.dirty {
            return (0, 0);
        }
        u.dirty = false;
        if u.rows.is_empty() {
            return (0, 0);
        }
        let bytes = bytemuck::cast_slice(&u.rows);
        self.queue.write_buffer(&bank.buffer, 0, bytes);
        (bytes.len() as u64, 1)
    }
}
impl Ready {
    pub(crate) fn draw_terraces(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        stats: &mut DrawStats,
        shadow: bool,
        matrix: &[[f32; 4]; 4],
    ) {
        self.draw_festive(pass, stats, shadow, matrix);
        let Some(bank) = &self.terraces else { return };
        let u = bank.upload.lock().unwrap();
        if u.dirty || u.rows.is_empty() {
            return;
        }
        let n = u.previous.len();
        let end = 2 * n - u.far;
        let clean = if u.street { MENU_VERTICES } else { BARE_VERTICES };
        if !shadow && u.street {
            stats.cafe_menus += (n - u.far) as u64;
            stats.cafe_cups += (2 * u.served) as u64;
        }
        pass.set_bind_group(1, &bank.bind, &[]);
        for (start, end, offset, vertices) in [
            (0, u.far, FRAME_BYTES + 240 * 36, 390),
            (u.far, n, FRAME_BYTES, 240),
            (n, end - u.served, 0, clean),
            (end - u.served, end, 0, SERVED_VERTICES),
        ] {
            if start == end {
                continue;
            }
            if offset == 0 {
                pass.set_pipeline(if shadow { &bank.shadow } else { &bank.wood });
                pass.set_bind_group(2, &bank.material, &[]);
            } else {
                pass.set_pipeline(if shadow { &self.shadow } else { &self.pipeline });
            }
            pass.set_vertex_buffer(0, bank.geometry.slice(offset as u64..));
            let instances = if self.vertex_instances {
                pass.set_vertex_buffer(
                    1,
                    bank.buffer.slice((80 * start) as u64..(80 * end) as u64),
                );
                0..(end - start) as u32
            } else {
                start as u32..end as u32
            };
            pass.draw(0..vertices, instances);
            stats.actor_draws += 1;
            stats.triangles += u64::from(vertices) / 3 * (end - start) as u64;
        }
        if u.previous_stalls.is_empty(){return;}
        pass.set_pipeline(if shadow{&bank.market_shadow}else{&bank.market});
        pass.set_bind_group(2,&bank.cards,&[]);
        pass.set_vertex_buffer(0,bank.stalls.slice(..));
        let mut start=2*n-u.far;
        let mut first=0;
        for (kind,(vertices,end)) in STALL_VERTICES.into_iter().zip(u.ends).enumerate(){
            if end>start {
                let instances=if self.vertex_instances{
                    pass.set_vertex_buffer(1,bank.buffer.slice((80*start)as u64..(80*end)as u64));
                    0..(end-start)as u32
                }else{start as u32..end as u32};
                pass.draw(first..first+vertices,instances);
                if !shadow && (4..8).contains(&kind) {
                    stats.market_counters += (end - start) as u64;
                }
                stats.actor_draws+=1;
                stats.triangles+=u64::from(vertices)/3*(end-start)as u64;
            }
            start=end;first+=vertices;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folding_chairs_share_pose_but_only_cloth_takes_colour() {
        let mut u = Upload::new().unwrap();
        let table = Table {
            pose: [1., 2., 3., 0.],
            colour: 0xb8322c,
            close: true,
        };
        let tables = [
            table,
            Table {
                close: false,
                ..table
            },
        ];
        u.stage(&tables, true).unwrap();
        assert_eq!((u.far, u.rows.len()), (1, 3));
        assert_eq!(u.rows[1].matrix[3], [1., 3., -2., 1.]);
        assert_eq!(u.rows[1].matrix, u.rows[2].matrix);
        assert!(u.rows[1].colour[0] < 0.5);
        assert_eq!(u.rows[2].colour, [1.; 4]);
        u.dirty = false;
        u.stage(&tables, true).unwrap();
        assert!(!u.dirty);
        u.stage(&[], true).unwrap();
        assert!(u.rows.is_empty());
    }
    #[test]
    fn cafe_settings_follow_positions_through_reordering_and_view_changes() {
        let mut u = Upload::new().unwrap();
        let mut tables = (0..CLOSE)
            .map(|i| Table {
                pose: [-3333. + i as f32 * 2.9, 3277., 10., 1.4],
                colour: 0x7a2630,
                close: true,
            })
            .collect::<Vec<_>>();
        let served = |u: &Upload| {
            let mut ids = u.rows[u.rows.len() - u.served..]
                .iter()
                .map(|r| r.matrix[3][0].to_bits())
                .collect::<Vec<_>>();
            ids.sort_unstable();
            ids
        };
        u.stage(&tables, true).unwrap();
        assert!((1..CLOSE).contains(&u.served));
        assert_eq!(u.rows.len(), 2 * CLOSE);
        let before = served(&u);
        tables.reverse();
        u.stage(&tables, true).unwrap();
        assert_eq!(served(&u), before);
        u.stage(&tables, false).unwrap();
        assert_eq!(u.served, 0);
        assert!(!u.street);
        u.stage(&tables, true).unwrap();
        assert_eq!(served(&u), before);
        for table in &mut tables {
            table.close = false;
        }
        u.stage(&tables, true).unwrap();
        assert_eq!(u.rows.len(), CLOSE);
        assert_eq!(u.served, 0);
    }

    #[test]
    fn source_timber_both_instance_paths() {
        for vertex in [false, true] {
            let s = timber_shader(vertex).unwrap();
            let module = wgpu::naga::front::wgsl::parse_str(&s).unwrap();
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .unwrap();
        }
    }
}
