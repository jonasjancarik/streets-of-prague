//! Source blinkers.ts amber Glow planes over the actual controlled body.
//! A Native-only kit: nothing exists until the funded Native host explicitly
//! prepares it during cold renderer preparation (the browser host never does).
//! Its single 96B uniform is staged on the CPU and written at most once per
//! rendered frame, at the common render boundary before that frame's submit.
#[path="steer_guide.rs"]
pub mod steer_guide;
crate::antialiasing::visit::fields!(Kit; pipeline, guide; owner,samples=>{owner.samples=samples;});
#[path="navigation_destinations.rs"]
pub(crate) mod destinations;
pub use destinations::Destination;
use anyhow::{Context, Result, ensure};
use std::{
    mem::size_of,
    sync::{Arc, Mutex},
};

/// One frame's lit side: the caller already applied the Source rule, blink
/// phase and actual pose. A dark half-beat or no signal publishes None.
#[derive(Clone, Copy, Debug)]
pub struct Picture {
    /// Actual body render matrix (x forward, y up, z right: Source car space).
    pub model: [[f32; 4]; 4],
    /// Front and back lamp centres of the indicated side, in body metres.
    pub lamps: [[f32; 3]; 2],
}
impl Picture {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.model.iter().flatten().chain(self.lamps.iter().flatten()).all(|v| v.is_finite()),
            "indicator picture numbers"
        );
        // The actual pose is rigid; a sheared/scaled body would misplace lamps.
        for a in 0..3 {
            for b in a..3 {
                let dot = (0..3).map(|k| self.model[a][k] * self.model[b][k]).sum::<f32>();
                ensure!(
                    (dot - if a == b { 1. } else { 0. }).abs() < 0.001,
                    "indicator body pose must be rigid"
                );
            }
        }
        ensure!(
            self.lamps
                .iter()
                .all(|l| l[0].abs() <= 16. && (0. ..=8.).contains(&l[1]) && l[2].abs() <= 4.),
            "indicator lamp outside a Source road body"
        );
        Ok(())
    }
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    model: [[f32; 4]; 4],
    lamps: [[f32; 4]; 2],
}
pub const UNIFORM_BYTES: u64 = size_of::<Uniform>() as u64;
/// Outstanding submissions holding a staged 96B write: the surface's
/// `desired_maximum_frame_latency` (wgpu `get_default_config`: 2) plus the
/// frame being recorded. A write exists only in a rendered frame, once.
pub const QUEUE_IMAGES: u64 = 3;
/// Retained buffer plus every possibly outstanding staged Queue image.
pub const GPU_ALLOWANCE_BYTES: u64 = UNIFORM_BYTES * (1 + QUEUE_IMAGES);
const SHADER: &str = include_str!("navigation_indicators.wgsl");
/// Retained renderer headers: the kit (buffer, bind group, pipeline, staged
/// uniform, owner tokens) plus the layout/pipeline-layout handles wgpu keeps
/// referenced from the bind group and pipeline.
pub const RETAINED_CPU_BYTES: usize = size_of::<Option<Kit>>()
    + size_of::<wgpu::BindGroupLayout>()
    + 2 * size_of::<wgpu::PipelineLayout>();
/// Cold preparation only: shader source copy, parsed module and the
/// transient module handle (three source copies, the LightFx convention).
pub const COLD_CPU_BYTES: usize = 3 * (SHADER.len()+steer_guide::SHADER.len()) + size_of::<wgpu::ShaderModule>();
const _: () = assert!(UNIFORM_BYTES == 96 && GPU_ALLOWANCE_BYTES == 384);

#[derive(Clone,Copy,Debug)]
pub struct TaxiMarker {
    pub position: [f32; 3],
    pub clock: f64,
    pub near: bool,
}
impl TaxiMarker {
    fn uniform(self) -> Option<Uniform> {
        if !self.position.into_iter().all(f32::is_finite) || !self.clock.is_finite() {
            return None;
        }
        let [x,y,z] = self.position;
        let mut u = Uniform { model:[[0.;4];4],lamps:[[0.;4];2] };
        u.model[0] = [x,y,z,(3.4+(self.clock*3.).sin()*0.3) as f32];
        u.lamps[0] = if self.near {
            [125./255.,1.,154./255.,0.45]
        } else {
            [1.,210./255.,58./255.,(0.22+(self.clock*4.).sin()*0.06) as f32]
        };
        Some(u)
    }
}
/// Source people.ts Walker.sync. The ring is a sibling of the animated
/// figure. Ground and perch remain, while the jump or fall height cancels.
#[derive(Clone, Copy, Debug)]
pub struct WalkerRing {
    pub point: [f64; 2],
    pub ground: f64,
    pub perch: f64,
    pub depth_test: bool,
    pub heading: f64,
    pub fog: Option<crate::atmosphere::FogState>,
}
impl WalkerRing {
    fn uniform(self) -> Option<Uniform> {
        let [x,y] = self.point;
        let mut u = Uniform { model:[[0.;4];4],lamps:[[0.;4];2] };
        u.model[0] = [x as f32, (self.ground+self.perch+0.05) as f32, -y as f32, self.heading as f32];
        if let Some(f) = self.fog.filter(|f| f.enabled) {
            u.model[1] = [f.color[0] as f32, f.color[1] as f32, f.color[2] as f32, 1.];
            u.model[2] = [f.near as f32, f.far as f32, 0., 0.];
            if u.model[2][1] <= u.model[2][0] { return None; }
        }
        u.model[2][2] = f32::from(self.depth_test);
        u.model.iter().flatten().all(|v| v.is_finite()).then_some(u)
    }
}
struct MarkerBuffer {
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    current: Option<Uniform>,
}

struct Stage {
    current: Uniform,
    visible: bool,
    ring: bool,
    written: Option<Uniform>,
    published: u64,
    writes: u64,
}
pub(crate) struct Kit {
    owner: Arc<()>,
    scene: Arc<()>,
    generation: u64,
    samples: u32,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
    pipeline: crate::antialiasing::Pipeline,
    marker: Option<MarkerBuffer>,
    guide: Option<steer_guide::Guide>,
    stage: Mutex<Stage>,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Status {
    pub prepared: bool,
    pub current: bool,
    pub visible: bool,
    pub published: u64,
    pub queue_writes: u64,
    pub buffer_bytes: u64,
    pub taxi_buffer_bytes: u64,
    pub guide_buffer_bytes:u64,
    pub guide_visible:bool,
    pub walker_ring: bool,
    pub taxi_visible: bool,
    pub job_visible: bool,
    pub pin_visible: bool,
    pub gpu_allowance_bytes: u64,
    pub retained_cpu_bytes: usize,
}
impl crate::Renderer {
    /// Explicit Native cold preparation after the Source scene is installed.
    /// LIFO error scopes and a device-owner check precede installation; a
    /// refusal installs nothing (its caller retains the funding credit).
    pub async fn prepare_navigation_indicators(&mut self) -> Result<()> {
        self.prepare_indicator_kit(false).await
    }
    pub async fn prepare_road_indicators(&mut self) -> Result<()> {
        self.prepare_indicator_kit(true).await
    }
    async fn prepare_indicator_kit(&mut self, taxi: bool) -> Result<()> {
        ensure!(self.navigation_indicators.is_none(), "indicator kit already installed");
        let source = self.source_scene.as_ref().context("indicators need the installed Source scene")?;
        self.check_source_owner(source)?;
        let samples = source.sample_count();
        let scene = source.city_token().clone();
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("source indicator body/lamps"),
            size: UNIFORM_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("source indicator body/lamps"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(UNIFORM_BYTES),
                },
                count: None,
            }],
        });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("source indicator body/lamps"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
        });
        let marker = taxi.then(|| {
            let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Source taxi marker"),
                size: UNIFORM_BYTES,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Source taxi marker"),
                layout: &layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
            });
            MarkerBuffer { uniform, bind, current: None }
        });
        // Same shader-creation boundary as the route ribbon; no shadow adapter.
        let module = crate::portable_depth::create(
            &self.device,
            wgpu::ShaderModuleDescriptor {
                label: Some("Source blinkers Glow"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            },
        );
        let pl = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("source indicators"),
            bind_group_layouts: &[Some(&self.camera_layout), Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
            label: Some("Source unlit indicator Glow"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: crate::source_scene::SCENE_FORMAT,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            // Facing is decided per lamp in the vertex stage (FrontSide).
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            // The route ribbon's depth convention without its -4 bias.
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
        drop(module);
        let guide=taxi.then(||steer_guide::Guide::new(self,samples));
        // Pop both scopes before any await, in LIFO order.
        let validation = validation.pop();
        let oom = oom.pop();
        let validation = validation.await;
        let oom = oom.await;
        ensure!(validation.is_none() && oom.is_none(), "indicator GPU preparation: {validation:?} {oom:?}");
        self.device_loss.poll_and_check(&self.device, &self.lighting_owner)?;
        self.navigation_indicators = Some(Kit {
            owner: self.lighting_owner.clone(),
            scene,
            generation: self.source_generation,
            samples,
            uniform,
            bind,
            pipeline,
            marker,
            guide,
            stage: Mutex::new(Stage {
                current: Uniform { model: [[0.; 4]; 4], lamps: [[0.; 4]; 2] },
                visible: false,
                ring: false,
                written: None,
                published: 0,
                writes: 0,
            }),
        });
        Ok(())
    }
    fn indicator_kit(&self) -> Option<&Kit> {
        let k = self.navigation_indicators.as_ref()?;
        let scene = self.source_scene.as_ref()?;
        (self.device_loss.check_owner(&k.owner).is_ok()
            && Arc::ptr_eq(&k.owner, &self.lighting_owner)
            && k.generation == self.source_generation
            && Arc::ptr_eq(&k.scene, scene.city_token())
            && scene.sample_count() == k.samples)
            .then_some(k)
    }
    /// Stage this frame's picture (CPU only; no Queue write here). Without a
    /// prepared kit (browser, unfunded) the picture is not drawn.
    pub fn update_navigation_indicators(&mut self, picture: Option<Picture>) -> Result<()> {
        let Some(k) = self.navigation_indicators.as_ref() else {
            return Ok(());
        };
        let mut s = k.stage.lock().unwrap();
        s.visible = false;
        s.ring = false;
        let Some(p) = picture else {
            return Ok(());
        };
        p.validate()?;
        let lamp = |l: [f32; 3]| [l[0], l[1], l[2], 1.];
        s.current = Uniform { model: p.model, lamps: [lamp(p.lamps[0]), lamp(p.lamps[1])] };
        s.visible = true;
        s.published = s.published.saturating_add(1);
        Ok(())
    }
    /// Called after the current vehicle picture. Walking and driving are
    /// mutually exclusive, so both can use the same paid buffer and pipeline.
    pub fn update_walker_ring(&mut self, ring: Option<WalkerRing>) {
        if let Some(k) = &self.navigation_indicators {
            let mut s = k.stage.lock().unwrap();
            s.ring = false;
            if !s.visible && let Some(u) = ring.and_then(WalkerRing::uniform) {
                s.current = u;
                s.ring = true;
            }
        }
    }
    /// Every route update hides the staged glow until this frame's own
    /// actual body/rule publication replaces it: never a stale picture.
    pub(crate) fn hide_navigation_indicators(&self) {
        if let Some(k) = &self.navigation_indicators {
            let mut s = k.stage.lock().unwrap();
            s.visible = false;
            s.ring = false;
        }
    }
    /// The common render boundary, before the frame's submit: one 96B write
    /// only when the staged picture differs from the buffer. Returns whether
    /// to draw the driving glow or the independent pedestrian ring.
    pub(crate) fn flush_navigation_indicators(&self) -> (bool, bool, u64, u64) {
        let route = self.navigation_route.as_ref().is_some_and(|r| r.visible());
        let Some(k) = self.indicator_kit() else {
            return (false, false, 0, 0);
        };
        let mut s = k.stage.lock().unwrap();
        if !s.ring && (!route || !s.visible) {
            return (false, false, 0, 0);
        }
        let current = s.current;
        if s.written == Some(current) {
            return (s.visible, s.ring, 0, 0);
        }
        self.queue.write_buffer(&k.uniform, 0, bytemuck::bytes_of(&current));
        s.written = Some(current);
        s.writes = s.writes.saturating_add(1);
        (s.visible, s.ring, UNIFORM_BYTES, 1)
    }
    /// Source renderOrder 2: directly after the route ribbon (renderOrder 1).
    /// Group 0 must hold the scene camera.
    pub(crate) fn draw_navigation_indicators(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        stats: &mut crate::diagnostics::DrawStats,
    ) {
        if let Some(k) = self.indicator_kit() {
            pass.set_pipeline(&k.pipeline);
            pass.set_bind_group(1, &k.bind, &[]);
            pass.draw(0..12, 0..1);
            stats.navigation_indicator_draws += 1;
            stats.triangles += 4;
        }
    }
    pub(crate) fn draw_walker_ring(&self, pass: &mut wgpu::RenderPass<'_>, stats: &mut crate::diagnostics::DrawStats) {
        if let Some(k) = self.indicator_kit() {
            pass.set_pipeline(&k.pipeline);
            pass.set_bind_group(1, &k.bind, &[]);
            pass.draw(132..132+32*6, 0..1);
            stats.triangles += 64;
        }
    }
    /// One packed 96-byte image for all three markers. No additional Queue
    /// writes or uniform owners when a taxi and both destinations are visible.
    pub fn update_road_markers(&mut self, taxi:Option<TaxiMarker>, goals:[Option<Destination>;2]) {
        if let Some(m) = self.navigation_indicators.as_mut().and_then(|k| k.marker.as_mut()) {
            let mut u=taxi.and_then(TaxiMarker::uniform).unwrap_or(Uniform{model:[[0.;4];4],lamps:[[0.;4];2]});
            for (i,goal) in goals.into_iter().enumerate(){
                if let Some(d)=goal {d.stage(i,&mut u);}
            }
            m.current=(u.lamps[0][3]>0. || u.model[3][0]>0. || u.model[3][1]>0.).then_some(u);
        }
    }
    pub(crate) fn flush_road_markers(&self) -> bool {
        let Some(m) = self.indicator_kit().and_then(|k| k.marker.as_ref()) else {return false;};
        let Some(u) = &m.current else {return false;};
        self.queue.write_buffer(&m.uniform,0,bytemuck::bytes_of(u));
        true
    }
    pub(crate) fn draw_road_markers(&self, pass: &mut wgpu::RenderPass<'_>, stats: &mut crate::diagnostics::DrawStats) {
        if let Some(k) = self.indicator_kit() && let Some(m) = &k.marker {
            pass.set_pipeline(&k.pipeline);
            pass.set_bind_group(1, &m.bind, &[]);
            let Some(u)=&m.current else{return};
            for slot in 0..3 {
                let present=if slot==0 {u.lamps[0][3]>0.}else{u.model[3][slot-1]>0.};
                if !present {continue;}
                let first=if slot==0||u.lamps[1][slot-1]>0. {12}else{108};
                pass.draw(first..132,slot as u32..slot as u32+1);
                stats.triangles+=u64::from((132-first)/3);
            }
        }
    }
    pub fn stage_steer_guide(&mut self, picture: Option<steer_guide::Picture>) {
        if let Some(g)=self.navigation_indicators.as_mut().and_then(|k|k.guide.as_mut()){
            g.picture=picture.filter(|p|p.iter().flatten().all(|v|v.is_finite()));
        }
    }
    pub(crate) fn flush_steer_guide(&self)->bool {
        let Some(g)=self.indicator_kit().and_then(|k|k.guide.as_ref()) else{return false};
        let Some(p)=&g.picture else{return false};
        self.queue.write_buffer(&g.vertices,0,bytemuck::cast_slice(p));
        true
    }
    pub(crate) fn draw_steer_guide(&self, pass:&mut wgpu::RenderPass<'_>,stats:&mut crate::diagnostics::DrawStats){
        if let Some(g)=self.indicator_kit().and_then(|k|k.guide.as_ref()) && g.picture.is_some(){
            pass.set_pipeline(&g.pipeline);
            pass.set_bind_group(0,&self.bind,&[]);
            pass.set_vertex_buffer(0,g.vertices.slice(..));
            pass.draw(0..75,0..1);
            stats.steer_guide_draws+=1;
            stats.triangles+=25;
        }
    }
    pub fn navigation_indicators_status(&self) -> Status {
        let Some(k) = &self.navigation_indicators else {
            return Status { gpu_allowance_bytes: GPU_ALLOWANCE_BYTES, retained_cpu_bytes: RETAINED_CPU_BYTES, ..Default::default() };
        };
        let s = k.stage.lock().unwrap();
        Status {
            prepared: true,
            current: self.indicator_kit().is_some(),
            visible: s.visible,
            walker_ring: s.ring,
            published: s.published,
            queue_writes: s.writes,
            buffer_bytes: k.uniform.size(),
            guide_buffer_bytes:k.guide.as_ref().map_or(0,|g|g.vertices.size()),
            guide_visible:k.guide.as_ref().is_some_and(|g|g.picture.is_some()),
            taxi_buffer_bytes: k.marker.as_ref().map_or(0, |m| m.uniform.size()),
            taxi_visible:k.marker.as_ref().and_then(|m|m.current).is_some_and(|u|u.lamps[0][3]>0.),
            job_visible:k.marker.as_ref().and_then(|m|m.current).is_some_and(|u|u.model[3][0]>0.),
            pin_visible:k.marker.as_ref().and_then(|m|m.current).is_some_and(|u|u.model[3][1]>0.),
            gpu_allowance_bytes: if k.marker.is_some() {2*GPU_ALLOWANCE_BYTES+steer_guide::BYTES*(1+QUEUE_IMAGES)} else {GPU_ALLOWANCE_BYTES},
            retained_cpu_bytes: RETAINED_CPU_BYTES,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picture_rejects_non_body_poses_and_lamps() {
        // Shader validation joins the existing tests/navigation.rs list.
        let mut p = Picture {
            model: (glam::Mat4::from_translation(glam::Vec3::new(-4191., 180., -2248.))
                * glam::Mat4::from_rotation_y(0.7))
            .to_cols_array_2d(),
            lamps: [[1.9, 1.55, -0.8], [-1.9, 1.55, -0.8]],
        };
        p.validate().unwrap();
        p.model[0][0] *= 1.2;
        assert!(p.validate().is_err(), "scaled body");
        p.model[0][0] /= 1.2;
        p.lamps[0][1] = f32::NAN;
        assert!(p.validate().is_err());
        p.lamps[0][1] = 20.;
        assert!(p.validate().is_err());
    }
    #[test]
    fn walker_ring_uses_perch_and_no_jump_height_and_preserves_fog() {
        let ring = WalkerRing {
            point: [-48., 25.], ground: 301., perch: 1.25, heading: 0.75, depth_test:false,
            fog: Some(crate::atmosphere::FogState {color:[0.5;3], near:50., far:160., enabled:true}),
        };
        let u = ring.uniform().unwrap();
        assert_eq!(u.model[0], [-48.,302.3,-25.,0.75]);
        assert_eq!(u.model[1], [0.5,0.5,0.5,1.]);
        assert_eq!(u.model[2], [50.,160.,0.,0.]);
        let tilted = WalkerRing {depth_test:true,..ring};
        assert_eq!(tilted.uniform().unwrap().model[2],[50.,160.,1.,0.]);
        assert_eq!(WalkerRing {fog:None,..tilted}.uniform().unwrap().model[2],[0.,0.,1.,0.]);
        assert!(WalkerRing {ground:f64::NAN,..ring}.uniform().is_none());
        let module = wgpu::naga::front::wgsl::parse_str(SHADER)
            .unwrap_or_else(|e|panic!("{}",e.emit_to_string(SHADER)));
        wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty()).validate(&module).unwrap();
    }
    #[test]
    fn funded_invoice_covers_retained_buffer_and_every_outstanding_write() {
        assert_eq!(GPU_ALLOWANCE_BYTES, UNIFORM_BYTES + QUEUE_IMAGES * UNIFORM_BYTES);
        assert!(COLD_CPU_BYTES >= 3 * SHADER.len());
        assert!(RETAINED_CPU_BYTES >= size_of::<Kit>());
    }
}
