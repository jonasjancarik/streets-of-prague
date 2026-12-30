//! Wet light reflections. At pedestrian height each wet material shades its
//! own highlights from a shared angular light list. Overhead and portable
//! views keep the additive Source strips (src/streaks.ts).
//!
//! Ownership: the renderer owns one retained instance buffer sized for
//! Source's MAX, its frame uniform and the CPU list it is built into. The
//! native frame chain stages the streaks for the camera it draws with (live
//! frame and Photo capture alike); the draw writes them only for that same
//! camera, so a stale staging is never shown from another view.
crate::antialiasing::visit::fields!(Ready; pipeline; owner,samples=>{owner.samples=samples;});
mod frame;
pub use frame::*;
mod receivers;
pub(crate) use receivers::Receivers;
pub(crate) mod street;
pub(crate) mod rays;
pub use street::{Census, Street};

use crate::{CameraUniform, Renderer, diagnostics::DrawStats};
use anyhow::{Context, Result, ensure};
use std::sync::{Arc, Mutex};

/// Retained GPU: the instance buffer (MAX records) and the frame uniform.
pub const GPU_BYTES: u64 = BUFFER_BYTES + FRAME_BYTES;

struct Staged {
    builder: Builder,
    frame: StreakFrame,
    /// The camera the list was built for; None when nothing is staged.
    camera: Option<CameraUniform>,
    /// Bytes last written (count) and whether this staging was written.
    written: Option<usize>,
    surface_live: bool,
    stale: u64,
}
pub struct Ready {
    owner: Arc<()>,
    scene: Arc<()>,
    generation: u64,
    samples: u32,
    storage: wgpu::Buffer,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    pipeline: crate::antialiasing::Pipeline,
    staged: Mutex<Staged>,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Status {
    pub samples: u32,
    pub staged: usize,
    pub gather: Gather,
    pub surface: Option<Census>,
    pub eye: [f64; 3],
    pub written: Option<usize>,
    /// Draws whose camera was not the staged one (nothing drawn then).
    pub stale: u64,
    pub gpu_bytes: u64,
    pub cpu_bytes: usize,
}
pub fn shader() -> Result<String> {
    let s = crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World)?;
    let at = s.find("struct Camera").context("streak shared Source prefix")?;
    Ok(format!("{}\n{}", &s[..at], include_str!("source_streaks/streaks.wgsl")))
}
fn entry(binding: u32, ty: wgpu::BindingType, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None }
}
impl Renderer {
    /// Prepared with the installed Source scene (startup and GPU recovery).
    pub async fn prepare_source_streaks(&mut self, samples: u32) -> Result<()> {
        ensure!(self.source_streaks.is_none(), "streak bank already installed");
        let source = self.source_scene.as_ref().context("streaks need the installed Source scene")?;
        self.check_source_owner(source)?;
        ensure!(samples == source.sample_count(), "streak/scene sample count");
        let shared = self.shared_atmosphere.as_ref().context("streaks need the coherent atmosphere")?;
        let code = shader()?;
        let l = self.device.limits();
        ensure!(
            l.max_storage_buffer_binding_size >= BUFFER_BYTES && l.max_buffer_size >= BUFFER_BYTES,
            "streak hardware buffer limits"
        );
        let mut builder = Builder::new()?;
        if let Some(g) = &self.ground_mirror && g.lights.buffer.is_some() {
            builder.surface = Some(Street::new(g.lights.rays.is_some())?);
        }
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let storage = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source streaks fixed"),
            size: BUFFER_BYTES,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Source streak frame"),
            size: FRAME_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        // common.ts NOISE: linear, repeating, read at level 0 (as the ground's).
        let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source streak noise"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Source streaks"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(STREAK_BYTES),
                    },
                    wgpu::ShaderStages::VERTEX_FRAGMENT,
                ),
                entry(
                    1,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(FRAME_BYTES),
                    },
                    wgpu::ShaderStages::FRAGMENT,
                ),
                entry(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Source streaks"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: storage.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        let empty = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("streak empty2"), entries: &[] });
        let pl = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Source streaks"),
            bind_group_layouts: &[Some(&self.camera_layout), Some(&layout), Some(&empty), Some(&shared.layout)],
            immediate_size: 0,
        });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
            label: Some("Source streaks additive"),
            source: wgpu::ShaderSource::Wgsl(code.into()),
        },self.shadow_quality());
        let pipeline = crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
            label: Some("Source streaks after opaque"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_streak"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_streak"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: crate::source_scene::SCENE_FORMAT,
                    // AdditiveBlending, as the lamps' glows (alpha kept).
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
                        alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            // FrontSide faces up; update() makes a streak only for a camera at
            // least 1 m over the streak's own ground, so it is always seen from
            // above and no face is ever culled: no culling is the same picture.
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
            multiview_mask: None,
            cache: None,
        });
        // Pop both scopes before any await, in LIFO order.
        let validation = validation.pop();
        let oom = oom.pop();
        let validation = validation.await;
        let oom = oom.await;
        ensure!(validation.is_none() && oom.is_none(), "streak GPU preparation: {validation:?} {oom:?}");
        self.device_loss.poll_and_check(&self.device, &self.lighting_owner)?;
        self.source_streaks = Some(Ready {
            owner: self.lighting_owner.clone(),
            scene: source.city_token().clone(),
            generation: self.source_generation,
            samples,
            storage,
            uniform,
            bind,
            pipeline,
            staged: Mutex::new(Staged { builder, frame: StreakFrame::default(), camera: None, written: None, surface_live: false, stale: 0 }),
        });
        Ok(())
    }
    pub fn source_streaks_ready(&self) -> bool {
        self.source_streaks.as_ref().is_some_and(|s| self.streak_owner(s).is_ok())
    }
    fn streak_owner(&self, s: &Ready) -> Result<()> {
        self.device_loss.check_owner(&s.owner)?;
        ensure!(
            Arc::ptr_eq(&s.owner, &self.lighting_owner)
                && s.generation == self.source_generation
                && self.source_scene.as_ref().is_some_and(|scene| Arc::ptr_eq(&s.scene, scene.city_token()) && scene.sample_count() == s.samples),
            "streak device/scene owner"
        );
        Ok(())
    }
    /// Stage this frame's streaks for `camera` at the drawing buffer `extent`
    /// (the CameraUniform the draw will use). `frame` None is update()'s gate
    /// (nothing drawn); otherwise `fill` offers the lights in Source order.
    pub fn stage_source_streaks(
        &self,
        camera: sop_core::Camera,
        extent: [u32; 2],
        radius: f64,
        frame: Option<StreakFrame>,
        fill: impl FnOnce(&mut Builder) -> Result<()>,
    ) -> Result<Gather> {
        let s = self.source_streaks.as_ref().context("streak bank unavailable")?;
        self.streak_owner(s)?;
        ensure!(extent[0] > 0 && extent[1] > 0, "streak extent");
        let mut staged = s.staged.lock().unwrap();
        staged.written = None;
        staged.camera = None;
        let Some(frame) = frame else {
            staged.builder.clear();
            return Ok(Gather::default());
        };
        staged.builder.begin(camera.eye, radius)?;
        let result = fill(&mut staged.builder);
        if let Err(error) = result {
            staged.builder.clear();
            return Err(error);
        }
        staged.frame = frame;
        staged.camera = Some(CameraUniform::new(camera, extent[0] as f32 / extent[1] as f32));
        Ok(staged.builder.gather())
    }
    /// The lit shop windows and street furniture whose light lies on this frame's streets.
    pub fn window_lights(&self) -> impl Iterator<Item = (Light, [f32; 2])> + '_ {
        let shop = sop_world::native_bins::street_props::ShopLight::REACH;
        self.furniture_bins.as_ref().map_or(&[][..], |b| b.prop_lights()).iter().map(move |p| {
            // A shop's pool of light lies in front of its window, a poster's under it.
            let window = p.shape[2..] == shop;
            let [back, up, wide, gain] = if window { [1.1, 1.7, 1.1, 2.6] } else { [0., 1.3, 0.5, 1.6] };
            (Light {
                at: [f64::from(p.at[0] - p.shape[0] * back), f64::from(p.at[2] + up), f64::from(p.at[1] - p.shape[1] * back)],
                size: f64::from(p.colour[..3].iter().fold(0., |m: f32, c| m.max(*c)) > 0.01),
                colour: [p.colour[0] * gain, p.colour[1] * gain, p.colour[2] * gain],
                wide: f64::from(wide),
            }, if window { [p.shape[0], p.shape[1]] } else { [0.; 2] })
        })
    }
    /// Nothing staged (e.g. the frame chain failed or the profile went away).
    pub fn clear_source_streaks(&self) {
        if let Some(s) = &self.source_streaks {
            let mut staged = s.staged.lock().unwrap();
            staged.builder.clear();
            staged.camera = None;
            staged.written = None;
        }
    }
    /// Before the passes: the staged list for exactly this draw's camera, or
    /// none. Returns the count to draw and the bytes/calls written.
    pub(crate) fn flush_source_streaks(&self, encoder: &mut wgpu::CommandEncoder, camera: &CameraUniform, lamps: bool) -> Result<(u32, u64, u64)> {
        let Some(s) = &self.source_streaks else {
            return Ok((0, 0, 0));
        };
        self.streak_owner(s)?;
        let mut staged = s.staged.lock().unwrap();
        let n = staged.builder.gather().drawn;
        let same = staged.camera.is_some_and(|c| c.view_projection == camera.view_projection && c.eye == camera.eye);
        if !same && n > 0 && lamps {
            staged.stale = staged.stale.saturating_add(1);
        }
        let mut cleared = 0;
        if let Some(ground) = &self.ground_mirror && let Some(buffer) = &ground.lights.buffer {
            // An empty street list can mean every light is hidden. Keep the
            // material path active then, so legacy glints cannot shine through.
            if same && lamps && let Some(surface) = staged.builder.active_surface() {
                if staged.written == Some(n) && staged.surface_live {
                    return Ok((0, 0, 0));
                }
                if n > 0 && let Some(scene) = &ground.lights.rays {
                    scene.lock().unwrap().rebuild(encoder, surface);
                }
                let bytes = surface.bytes();
                self.queue.write_buffer(buffer, 0, bytes);
                let size = bytes.len() as u64;
                staged.written = Some(n);
                staged.surface_live = true;
                return Ok((0, size, 1));
            }
            // Both the mirror and sky-only bindings see this buffer. Never
            // carry a light list across a camera change, dry frame or failure.
            if staged.surface_live {
                self.queue.write_buffer(buffer, 0, &[0; 16]);
                staged.surface_live = false;
                cleared = 1;
            }
        }
        if !same || n == 0 || !lamps {
            return Ok((0, 16 * cleared, cleared));
        }
        if staged.written == Some(n) {
            return Ok((n as u32, 0, 0));
        }
        self.queue.write_buffer(&s.storage, 0, bytemuck::cast_slice(staged.builder.streaks()));
        self.queue.write_buffer(&s.uniform, 0, bytemuck::bytes_of(&staged.frame));
        staged.written = Some(n);
        Ok((n as u32, n as u64 * STREAK_BYTES + FRAME_BYTES + 16 * cleared, 2 + cleared))
    }
    pub fn source_streaks_status(&self) -> Option<Status> {
        self.source_streaks.as_ref().map(|s| {
            let staged = s.staged.lock().unwrap();
            Status {
                samples: s.samples,
                staged: staged.builder.gather().drawn,
                gather: staged.builder.gather(),
                surface: staged.builder.active_surface().map(|s| s.census),
                eye: staged.builder.eye(),
                written: staged.written,
                stale: staged.stale,
                gpu_bytes: GPU_BYTES,
                cpu_bytes: staged.builder.retained_bytes(),
            }
        })
    }
    pub(crate) fn retained_source_streak_buffer_bytes(&self) -> u64 {
        if self.source_streaks.is_some() { GPU_BYTES } else { 0 }
    }
}
impl Ready {
    pub(crate) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, count: u32, stats: &mut DrawStats) {
        if count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.bind, &[]);
        pass.draw(0..6, 0..count);
        stats.streak_draws += 1;
        stats.streaks += u64::from(count);
        stats.triangles += 2 * u64::from(count);
    }
}
