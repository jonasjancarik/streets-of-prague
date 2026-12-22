//! Page-owned Source chimney vapour. No new clock, texture, actor or registry.
crate::antialiasing::visit::fields!(Ready; pipeline);
use crate::{CameraUniform, Renderer, diagnostics::DrawStats};
use anyhow::{Context, Result, ensure};
use sop_world::{MapIndex, chimney_smoke::Prepared, streaming::Ticket};
use std::{
    mem::size_of,
    sync::{Arc, Mutex, Weak},
};
pub const GPU_ALLOWANCE_BYTES: u64 = 112 * 3 + 90*20;
pub const CPU_ALLOWANCE_BYTES: usize =
    size_of::<Option<Ready>>() + 128 * 1024 + size_of::<MapIndex>() + 16;
#[repr(C)]
#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct Frame {
    view: [[f32; 4]; 4],
    tint: [f32; 4],
    control: [f32; 4],
    wind: [f32; 4],
}
struct Upload {
    frame: Frame,
    camera: CameraUniform,
    map: Weak<MapIndex>,
    epoch: u32,
    token: u64,
    flushed: u64,
    slot: usize,
    flues:usize,
}
pub struct Ready {
    owner: Arc<()>,
    scene: Arc<()>,
    generation: u64,
    flues:wgpu::Buffer,
    frames: [wgpu::Buffer; 2],
    binds: [wgpu::BindGroup; 2],
    pipeline: crate::antialiasing::Pipeline,
    upload: Mutex<Upload>,
}
pub(super) struct Part {
    buffer: wgpu::Buffer,
    count: u32,
    bounds: [[f32; 3]; 2],
}
const _: () = assert!(size_of::<Part>() <= 128);
pub(super) struct Page {
    source: Weak<Prepared>,
    parts: Vec<Part>,
    expected: usize,
}
#[derive(serde::Serialize)]
pub struct FrameStatus {
    pub epoch: u32,
    pub time: f32,
    pub amount: f32,
    pub wind: [f32; 4],
    pub current_owner: bool,
    pub token: u64,
    pub flushed: u64,
    pub gpu_retained: u64,
    pub gpu_allowance: u64,
    pub cpu_allowance: usize,
}
#[derive(serde::Serialize)]
pub struct TileStatus {
    pub ticket: Ticket,
    pub sites: u32,
    pub puffs: usize,
    pub gpu_bytes: usize,
    pub sample: Option<[f32; 3]>,
    pub digest: [u8; 32],
}
#[derive(serde::Serialize)]
pub struct Closest {
    pub ticket: Ticket,
    pub point: [f32; 3],
    pub digest: [u8; 32],
}
#[derive(serde::Serialize)]
pub struct Status {
    pub frame: Option<FrameStatus>,
    pub tiles: Vec<TileStatus>,
    pub prepared_puffs: usize,
    pub closest: Option<Closest>,
}
impl Page {
    pub fn bytes(&self) -> u64 {
        self.parts.iter().map(|p| p.buffer.size()).sum()
    }
    pub fn check(&self) -> Result<()> {
        ensure!(
            self.source.strong_count() > 0 && self.parts.len() == self.expected,
            "incomplete/retired Source chimney page"
        );
        Ok(())
    }
}
pub fn shader() -> Result<String> {
    crate::source_shaders::weather_billboard(include_str!("chimney_smoke.wgsl"))
}
impl Renderer {
    pub async fn prepare_chimney_smoke(&mut self, samples: u32) -> Result<()> {
        ensure!(
            self.chimney_smoke.is_none(),
            "chimney shader already installed"
        );
        let scene = self
            .source_scene
            .as_ref()
            .context("chimney actual Source scene")?;
        self.check_source_owner(scene)?;
        ensure!(samples == scene.sample_count(), "chimney Source samples");
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("chimney atmosphere")?;
        let code = shader()?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let frames = std::array::from_fn(|_| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Source chimney current/candidate weather"),
                size: 112,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let layout = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Source chimney weather"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(112),
                    },
                    count: None,
                }],
            });
        let binds = std::array::from_fn(|i| {
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Source chimney weather"),
                layout: &layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frames[i].as_entire_binding(),
                }],
            })
        });
        let empty = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("chimney empty2"),
                entries: &[],
            });
        let pl = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source chimney vapour"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(&empty),
                    Some(&shared.layout),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source chimney wind/life/fade"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },self.shadow_quality());
        const ATTR: [wgpu::VertexAttribute; 2] =
            wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x2];
        let pipeline = crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
                label: Some("Source chimney vapour before mist/rain"),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_smoke"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: 20,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &ATTR,
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_smoke"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: crate::source_scene::SCENE_FORMAT,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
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
            });
        let validation = validation.pop();
        let oom = oom.pop();
        let validation = validation.await;
        let oom = oom.await;
        ensure!(
            validation.is_none() && oom.is_none(),
            "chimney GPU prepare: {validation:?} {oom:?}"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        self.chimney_smoke = Some(Ready {
            flues:self.device.create_buffer(&wgpu::BufferDescriptor{label:Some("Christmas market stove pipes"),size:90*20,usage:wgpu::BufferUsages::VERTEX|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false}),
            owner: self.lighting_owner.clone(),
            scene: scene.city_token().clone(),
            generation: self.source_generation,
            frames,
            binds,
            pipeline,
            upload: Mutex::new(Upload {
                frame: bytemuck::Zeroable::zeroed(),
                camera: bytemuck::Zeroable::zeroed(),
                map: Weak::new(),
                epoch: 0,
                token: 0,
                flushed: 0,
                slot: 0,flues:0,
            }),
        });
        Ok(())
    }
    pub fn chimney_smoke_ready(&self) -> bool {
        self.chimney_smoke.as_ref().is_some_and(|b| {
            Arc::ptr_eq(&b.owner, &self.lighting_owner)
                && b.generation == self.source_generation
                && self
                    .source_scene
                    .as_ref()
                    .is_some_and(|s| Arc::ptr_eq(&b.scene, s.city_token()))
        })
    }
    pub fn expect_tile_chimney_smoke(
        &mut self,
        ticket: Ticket,
        source: Option<&Arc<Prepared>>,
    ) -> Result<()> {
        let Some(source) = source else { return Ok(()) };
        ensure!(
            self.chimney_smoke_ready(),
            "required Source chimney pipeline absent"
        );
        let page = self
            .pages
            .entry(ticket)
            .or_insert_with(crate::pages::Page::empty);
        if let Some(old) = &page.chimney {
            ensure!(
                old.source.ptr_eq(&Arc::downgrade(source)),
                "chimney exact immutable tile owner changed"
            );
        } else {
            ensure!(!page.ready, "chimney source added to committed page");
            let mut parts = Vec::new();
            parts.try_reserve_exact(source.upload_parts())?;
            ensure!(
                parts.capacity() == source.upload_parts(),
                "chimney exact GPU part metadata"
            );
            page.chimney = Some(Page {
                source: Arc::downgrade(source),
                parts,
                expected: source.upload_parts(),
            });
        }
        Ok(())
    }
    pub fn upload_chimney_smoke_part(
        &mut self,
        ticket: Ticket,
        source: &Arc<Prepared>,
        ordinal: usize,
    ) -> Result<()> {
        let page = self
            .pages
            .get(&ticket)
            .context("chimney tile expectation absent")?;
        let old = page
            .chimney
            .as_ref()
            .context("chimney source expectation absent")?;
        ensure!(
            !page.ready && old.source.ptr_eq(&Arc::downgrade(source)) && old.parts.len() == ordinal,
            "chimney ordered current page upload"
        );
        let rows = source.part(ordinal)?;
        self.poll_device_loss()?;
        let buffer = crate::buffer_upload::create(
            &self.device,
            "Source chimney immutable starts/seeds",
            bytemuck::cast_slice(rows),
            wgpu::BufferUsages::VERTEX,
        )?;
        self.poll_device_loss()?;
        self.pages
            .get_mut(&ticket)
            .unwrap()
            .chimney
            .as_mut()
            .unwrap()
            .parts
            .push(Part {
                buffer,
                count: rows.len() as u32,
                bounds: source.bounds,
            });
        let mut u = self.uploads.lock().unwrap();
        u.0 += std::mem::size_of_val(rows) as u64;
        u.1 += 1;
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn stage_chimney_smoke(
        &self,
        map: &Arc<MapIndex>,
        epoch: u32,
        view: &crate::precipitation::View,
        amount: f64,
        storm: f64,
        sky: &crate::atmosphere::SourceSkyFrame,
    ) -> Result<()> {
        ensure!(
            self.chimney_smoke_ready(),
            "chimney actual Source scene/device owner"
        );
        let bank = self
            .chimney_smoke
            .as_ref()
            .context("chimney weather bank unavailable")?;
        self.device_loss.check_owner(&bank.owner)?;
        ensure!(
            (0. ..=1.).contains(&amount) && (0. ..=1.).contains(&storm),
            "chimney real cold/cover/storm"
        );
        // Match the final camera even when the internal render target is
        // rounded to whole pixels at a different scale from the viewport.
        let aspect = view.aspect;
        let (_, matrix) = view.camera.matrices(aspect);
        let frame = Frame {
            view: matrix.as_mat4().to_cols_array_2d(),
            tint: [
                sky.atmosphere.tint[0] as f32,
                sky.atmosphere.tint[1] as f32,
                sky.atmosphere.tint[2] as f32,
                sky.lighting.exposure as f32,
            ],
            control: [
                view.extent[0] as f32,
                view.extent[1] as f32,
                view.time as f32,
                amount as f32,
            ],
            wind: [(1.5 + 5. * storm) as f32, (0.6 + 2. * storm) as f32, 0., 0.],
        };
        ensure!(
            bytemuck::cast_slice::<Frame, f32>(&[frame])
                .iter()
                .all(|n| n.is_finite()),
            "chimney finite weather/camera"
        );
        let mut u = bank.upload.lock().unwrap();
        if u.frame != frame || u.epoch != epoch || !u.map.ptr_eq(&Arc::downgrade(map)) {
            u.token = u.token.checked_add(1).context("chimney frame token")?;
        }
        u.frame = frame;
        u.camera = CameraUniform::new(view.camera, aspect);
        u.epoch = epoch;
        u.map = Arc::downgrade(map);
        Ok(())
    }
    pub(crate) fn flush_chimney_smoke(&self, camera: &CameraUniform) -> Result<(u64, u64)> {
        let Some(b) = &self.chimney_smoke else {
            return Ok((0, 0));
        };
        let mut u = b.upload.lock().unwrap();
        if u.map.strong_count() == 0 {
            return Ok((0, 0));
        }
        ensure!(
            u.camera.view_projection == camera.view_projection && u.camera.eye == camera.eye,
            "chimney exact final weather camera"
        );
        if u.flushed == u.token {
            return Ok((0, 0));
        }
        u.slot ^= 1;
        self.queue
            .write_buffer(&b.frames[u.slot], 0, bytemuck::bytes_of(&u.frame));
        u.flushed = u.token;
        Ok((112, 1))
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn stage_stove_pipes(&self,at:&crate::umbrellas::festive::Locations,flues:&[[f64;5]]) {
        let Some(bank)=&self.chimney_smoke else{return};
        let mut u=bank.upload.lock().unwrap();
        let mut puffs=[sop_world::chimney_smoke::Puff{from:[0.;3],seed:[0.;2]};90];
        let mut count=0;
        for &[site,anchor,dx,dy,dz] in flues{
            let Some([x,y,z])=at[site as usize][anchor as usize] else{continue};
            let from=[x+dx as f32,z+dy as f32,-y+dz as f32];
            let mut r=from[0].to_bits()^from[2].to_bits().rotate_left(11);
            let mut draw=||{r^=r<<13;r^=r>>17;r^=r<<5;f64::from(r)/4294967296.};
            let own=2.+draw();let phase=draw();
            for j in 0..10{
                puffs[count]=sop_world::chimney_smoke::Puff{from,seed:[own as f32,(phase+f64::from(j)/10.)as f32]};
                count+=1;
            }
        }
        if count>0{self.queue.write_buffer(&bank.flues,0,bytemuck::cast_slice(&puffs[..count]));}
        u.flues=count;
    }
    pub fn clear_chimney_smoke(&self) {
        if let Some(b) = &self.chimney_smoke {
            b.upload.lock().unwrap().map = Weak::new();
        }
    }
    pub fn chimney_smoke_status(&self) -> Status {
        let current = self.chimney_smoke.as_ref().map(|b| {
            let u = b.upload.lock().unwrap();
            FrameStatus {
                epoch: u.epoch,
                time: u.frame.control[2],
                amount: u.frame.control[3],
                wind: u.frame.wind,
                current_owner: u.map.strong_count() > 0,
                token: u.token,
                flushed: u.flushed,
                gpu_retained: 224,
                gpu_allowance: GPU_ALLOWANCE_BYTES,
                cpu_allowance: CPU_ALLOWANCE_BYTES,
            }
        });
        let rows = self
            .pages
            .iter()
            .filter(|(_, p)| p.ready)
            .filter_map(|(t, p)| {
                p.chimney
                    .as_ref()
                    .and_then(|c| c.source.upgrade().map(|s| (*t, s)))
            })
            .collect::<Vec<_>>();
        let eye = self
            .chimney_smoke
            .as_ref()
            .map(|b| b.upload.lock().unwrap().camera.eye);
        let closest = eye.and_then(|eye| {
            rows.iter()
                .flat_map(|(ticket, s)| {
                    s.puffs
                        .iter()
                        .step_by(sop_world::chimney_smoke::PUFFS)
                        .map(move |p| (*ticket, s.digest, p.from))
                })
                .min_by(|a, b| {
                    let d = |p: [f32; 3]| (p[0] - eye[0]).hypot(p[2] - eye[2]);
                    d(a.2).total_cmp(&d(b.2))
                })
                .map(|(ticket, digest, point)| Closest {
                    ticket,
                    digest,
                    point,
                })
        });
        Status {
            frame: current,
            tiles: rows
                .iter()
                .map(|(ticket, s)| TileStatus {
                    ticket: *ticket,
                    sites: s.sites,
                    puffs: s.puffs.len(),
                    gpu_bytes: s.gpu_bytes(),
                    sample: s.puffs.first().map(|p| p.from),
                    digest: s.digest,
                })
                .collect(),
            prepared_puffs: rows.iter().map(|(_, s)| s.puffs.len()).sum(),
            closest,
        }
    }
}
impl Ready {
    pub(crate) fn draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        pages: &'a std::collections::BTreeMap<Ticket, crate::pages::Page>,
        stats: &mut DrawStats,
    ) {
        let u = self.upload.lock().unwrap();
        if u.map.strong_count() == 0 || u.token != u.flushed || u.frame.control[3] <= 0.01 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.binds[u.slot], &[]);
        if u.flues>0{
            pass.set_vertex_buffer(0,self.flues.slice(..));
            pass.draw(0..6,0..u.flues as u32);
            stats.chimney_draws+=1;stats.chimney_puffs+=u.flues as u64;
        }
        for page in pages.values().filter(|p| p.renderable()) {
            let Some(chimney) = &page.chimney else {
                continue;
            };
            if chimney.source.strong_count() == 0 {
                continue;
            }
            for part in &chimney.parts {
                let visible = sop_world::chunks::Chunk {
                    vertices: Vec::new(),
                    indices: Vec::new(),
                    bounds: part.bounds,
                    double_sided: true,
                    visibility: sop_world::Visibility::default(),
                    material: sop_world::MaterialFamily::FlatLit,
                    role: Default::default(),
                }
                .visible(u.camera.view_projection);
                if !visible {
                    continue;
                }
                pass.set_vertex_buffer(0, part.buffer.slice(..));
                pass.draw(0..6, 0..part.count);
                stats.chimney_draws += 1;
                stats.chimney_puffs += u64::from(part.count);
                stats.triangles += u64::from(part.count) * 2;
            }
        }
    }
}
