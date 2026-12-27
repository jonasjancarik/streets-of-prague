use super::{frame, recipes};
use crate::{Renderer, source_scene::SCENE_FORMAT};
use anyhow::{Context, Result, ensure};
use sop_world::streaming::{Cache, TemporaryCpu, TemporaryGpu};
use std::{
    mem::size_of,
    sync::{Arc, Mutex},
    time::Duration,
};
use wgpu::util::DeviceExt;
const OFF_TEXTURE_BYTES: u64 = 18 * 8;
pub const OFF_GPU_BYTES: u64 = OFF_TEXTURE_BYTES + 2 * frame::UNIFORM_BYTES;
const ARC_HEADER: usize = 2 * size_of::<usize>();
pub const OFF_CPU_BYTES: usize = size_of::<Option<Box<Ready>>>()
    + size_of::<Option<Reservation>>()
    + size_of::<CacheHandoff>()
    + size_of::<Sampling>()
    + ARC_HEADER
    + 8 * size_of::<Arc<Sampling>>()
    + size_of::<wgpu::TextureDescriptor<'static>>()
    + size_of::<wgpu::SamplerDescriptor<'static>>()
    + size_of::<[wgpu::BindGroupLayoutEntry; 16]>()
    + size_of::<[wgpu::BindGroupEntry<'static>; 16]>()
    + 2 * size_of::<Vec<wgpu::BindGroupEntry<'static>>>();
const SAMPLING_GPU: u64 = frame::CUBES_BYTES + 2 * frame::UNIFORM_BYTES;
const VIEW_BYTES: u64 = crate::source_mirror::OWNER_BUFFER_BYTES;
const CAPTURE_GPU: u64 =
    frame::DEPTH_BYTES + frame::FACE_BYTES + 2 * (frame::UNIFORM_BYTES + VIEW_BYTES + crate::street_lamps::UNIFORM_BYTES + 80);
const SAMPLING_CPU: usize =
    size_of::<Sampling>() + ARC_HEADER + size_of::<Mutex<Credit>>() + ARC_HEADER;
const CAPTURE_CPU: usize =
    size_of::<Ready>() + size_of::<Mutex<Credit>>() + 2 * ARC_HEADER + 2 * size_of::<Advance>();
const COLD_SCRATCH: usize = recipes::CUE_SCRATCH_BYTES + crate::antialiasing::probe_scratch_bytes()
    + size_of::<crate::car_environment::CarEnvironment>()
    + size_of::<[wgpu::BindGroupEntry<'static>; 19]>()
    + size_of::<[wgpu::BindGroup; 5]>()
    + size_of::<wgpu::RenderPipelineDescriptor<'static>>()
    + size_of::<wgpu::TextureDescriptor<'static>>()
    + size_of::<crate::source_mirror::FamilyUploads>()
    + size_of::<[wgpu::BindGroupEntry<'static>; 22]>()
    + size_of::<[wgpu::TextureView; 12]>();
struct Credit {
    cpu: TemporaryCpu,
    gpu: TemporaryGpu,
}
impl Credit {
    fn reserve<T>(cache: &Cache<T>, cpu: usize, gpu: u64) -> Result<Self> {
        let cpu = cache
            .reserve_temporary_cpu(cpu)
            .context("same-cache Source probe CPU credit")?;
        let gpu = cache
            .reserve_temporary_gpu(usize::try_from(gpu)?)
            .context("same-cache Source probe GPU/current/Queue credit")?;
        Ok(Self { cpu, gpu })
    }
    fn owns<T>(&self, cache: &Cache<T>) -> bool {
        cache.owns_temporary_cpu(&self.cpu) && cache.owns_temporary_gpu(&self.gpu)
    }
}
/// Own both actual reservations before any image, bind or pipeline allocation.
#[derive(Clone)]
pub struct Reservation {
    sampling: Arc<Mutex<Credit>>,
    capture: Arc<Mutex<Credit>>,
}
impl Reservation {
    pub fn reserve<T>(cache: &Cache<T>) -> Result<Self> {
        let sampling = Credit::reserve(cache, SAMPLING_CPU, SAMPLING_GPU)?;
        let capture = Credit::reserve(cache, CAPTURE_CPU + COLD_SCRATCH, CAPTURE_GPU)?;
        Ok(Self {
            sampling: Arc::new(Mutex::new(sampling)),
            capture: Arc::new(Mutex::new(capture)),
        })
    }
    fn retained(&self) -> Result<()> {
        self.capture.lock().unwrap().cpu.shrink_to(CAPTURE_CPU)
    }
}
pub(crate) struct Sampling {
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    // Last: all actual views/resources drop before their permits.
    credit: Option<Arc<Mutex<Credit>>>,
}
impl Sampling {
    pub fn layouts() -> [wgpu::BindGroupLayoutEntry; 3] {
        [
            wgpu::BindGroupLayoutEntry {
                binding: 11,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(frame::UNIFORM_BYTES),
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 12,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::CubeArray,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 13,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ]
    }
    pub fn entries(&self) -> [wgpu::BindGroupEntry<'_>; 3] {
        [
            wgpu::BindGroupEntry {
                binding: 11,
                resource: self.uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 12,
                resource: wgpu::BindingResource::TextureView(&self.view),
            },
            wgpu::BindGroupEntry {
                binding: 13,
                resource: wgpu::BindingResource::Sampler(&self.sampler),
            },
        ]
    }
    pub fn off(device: &wgpu::Device, queue: &wgpu::Queue) -> Arc<Self> {
        Self::new(device, queue, None)
    }
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        credit: Option<Arc<Mutex<Credit>>>,
    ) -> Arc<Self> {
        let full = credit.is_some();
        let size = if full { frame::SIZE } else { 1 };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Source three HDR probe cubes"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 18,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SCENE_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::CubeArray),
            array_layer_count: Some(18),
            ..Default::default()
        });
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Source probe position, fade, cube roles and street planes"),
            contents: bytemuck::bytes_of(&frame::Uniform::default()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Source probe linear single-mip cube"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            lod_max_clamp: 0.,
            ..Default::default()
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Source probe initial transparent faces"),
        });
        for layer in 0..18 {
            let face = texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: layer,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Source probe clear one face"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &face,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        }
        queue.submit([encoder.finish()]);
        Arc::new(Self {
            texture,
            view,
            uniform,
            sampler,
            credit,
        })
    }
}
// Candidate colour handles drop before their same-Cache temporary loan. This
// slot also retains uncertain preparation until actual GPU retirement.
struct FamilyJoin {
    pipelines: recipes::Pipelines,
    _credit: TemporaryCpu,
}
const FAMILY_JOIN_CPU:usize=size_of::<recipes::Pipelines>()+recipes::FILTER_SCRATCH_BYTES
    +size_of::<TemporaryCpu>()+size_of::<wgpu::RenderPipelineDescriptor<'static>>();
fn reserve_family_join<T>(cache:&Cache<T>,sampling:&Credit,capture:&Credit)->Result<Option<TemporaryCpu>>{
    ensure!(sampling.owns(cache)&&capture.owns(cache),"Source probe family requires its exact current Cache");
    Ok(cache.reserve_temporary_cpu(FAMILY_JOIN_CPU))
}
pub(crate) struct Ready {
    pub capture_environment: wgpu::BindGroup,
    capture_uniform: wgpu::Buffer,
    face: wgpu::Texture,
    pub colour: wgpu::TextureView,
    _depth: wgpu::Texture,
    pub depth: wgpu::TextureView,
    pub camera: crate::source_mirror::ReadyMirror,
    pub pipelines: recipes::Pipelines,
    pub lamp: wgpu::Buffer,
    pub sun: wgpu::Buffer,
    pub shared: Mutex<wgpu::BindGroup>,
    owner: Arc<()>,
    generation: u64,
    pub state: Mutex<frame::State>,
    pub uploaded: Mutex<frame::Uniform>,
    pub pending: Mutex<Option<wgpu::SubmissionIndex>>,
    family_join: Option<FamilyJoin>,
    // Keep this last image-owner pin until all face views and bindings are gone.
    pub sampling: Arc<Sampling>,
    credit: Arc<Mutex<Credit>>,
}
/// No writes or role publication while a later scene encoding can still fail.
/// The Source frame uploads this accepted packet just before its real submit.
pub(crate) struct Advance {
    pub next: frame::State,
    pub camera: Option<frame::Face>,
    pub families: Option<crate::source_mirror::FamilyUploads>,
    pub lamp: crate::street_lamps::Uniform,
    pub sun: crate::sun_shadows::Uniform,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Status {
    pub supported: bool,
    pub prepared: bool,
    pub completed: u64,
    pub face: u32,
    pub active: bool,
    pub projected_walls: usize,
    pub mix: f32,
    pub queue_pending: bool,
    pub uncertain: bool,
    pub retained_cpu_bytes: usize,
    pub cold_cpu_bytes: usize,
    pub reserved_gpu_bytes: u64,
    pub retained_gpu_bytes: u64,
    pub recurring_queue_bytes: u64,
    pub cube_array_layers: u32,
    pub size: u32,
}
impl Ready {
    // Capture can itself read earlier cubes via tram glass. Sampling a view
    // spanning all 18 layers while attaching one of them is invalid in wgpu.
    pub fn finish_face(&self, encoder: &mut wgpu::CommandEncoder, layer: u32) {
        let mut destination = self.sampling.texture.as_image_copy();
        destination.origin.z = layer;
        encoder.copy_texture_to_texture(self.face.as_image_copy(), destination, self.face.size());
    }
    pub fn upload(&self, r: &Renderer, advance: &Advance) -> (u64, u64) {
        let (mut bytes, mut calls) = (frame::UNIFORM_BYTES, 1);
        if let Some(face) = advance.camera {
            r.queue.write_buffer(&self.capture_uniform, 0, bytemuck::bytes_of(&face.previous));
            bytes += frame::UNIFORM_BYTES;
            calls += 1;
            bytes += self.camera.upload(&r.queue, &face.frame);
            calls += 1;
            if let Some(families) = &advance.families {
                let (b, c) = self.camera.upload_families(&r.queue, families);
                bytes += b;
                calls += c;
            }
            r.queue
                .write_buffer(&self.lamp, 0, bytemuck::bytes_of(&advance.lamp));
            r.queue
                .write_buffer(&self.sun, 0, bytemuck::bytes_of(&advance.sun));
            bytes += crate::street_lamps::UNIFORM_BYTES + 80;
            calls += 2;
        }
        r.queue.write_buffer(
            &self.sampling.uniform,
            0,
            bytemuck::bytes_of(&advance.next.uniform),
        );
        (bytes, calls)
    }
    pub fn submitted(&self, advance: Advance, submission: wgpu::SubmissionIndex) {
        *self.uploaded.lock().unwrap() = advance.next.uniform;
        *self.state.lock().unwrap() = advance.next;
        *self.pending.lock().unwrap() = Some(submission);
    }
    pub fn queue_ready(&self, r: &Renderer) -> Result<bool> {
        let mut pending = self.pending.lock().unwrap();
        let Some(submission) = pending.as_ref() else {
            return Ok(true);
        };
        r.device_loss.poll_and_check(&r.device, &r.lighting_owner)?;
        match r.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission.clone()),
            timeout: Some(Duration::ZERO),
        }) {
            Ok(_) => {
                r.device_loss.poll_and_check(&r.device, &r.lighting_owner)?;
                *pending = None;
                Ok(true)
            }
            Err(wgpu::PollError::Timeout) => Ok(false),
            Err(e) => Err(e.into()),
        }
    }
    fn check_owner(&self,r:&Renderer)->Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, &r.lighting_owner) && self.generation == r.source_generation,
            "Source probe renderer generation changed"
        );
        Ok(())
    }
    pub fn check(&self,r:&Renderer)->Result<()>{
        self.check_owner(r)?;
        ensure!(self.family_join.is_none(),"Source probe family preparation awaits acknowledgement/recovery");
        self.pipelines.check(r)
    }
}
pub struct CacheHandoff {
    sampling: Option<Credit>,
    capture: Option<Credit>,
}
impl CacheHandoff {
    pub fn prepare<T>(cache: &Cache<T>, r: Option<&Renderer>) -> Result<Self> {
        let Some(r) = r else {
            return Ok(Self {
                sampling: None,
                capture: None,
            });
        };
        ensure!(
            r.car_probe_failed.is_none(),
            "unacknowledged probe preparation retains its old Cache"
        );
        let Some(ready) = &r.car_probe else {
            return Ok(Self {
                sampling: None,
                capture: None,
            });
        };
        ensure!(ready.family_join.is_none(),"pending Source probe family retains its exact Cache");
        ensure!(
            ready.queue_ready(r)?,
            "pending Source probe submission retains its old Cache"
        );
        let sampling = ready.sampling.credit.as_ref().map(|p| p.lock().unwrap());
        let capture = ready.credit.lock().unwrap();
        Ok(Self {
            sampling: if sampling.as_ref().is_some_and(|p| !p.owns(cache)) {
                Some(Credit::reserve(cache, SAMPLING_CPU, SAMPLING_GPU)?)
            } else {
                None
            },
            capture: if !capture.owns(cache) {
                Some(Credit::reserve(cache, CAPTURE_CPU, CAPTURE_GPU)?)
            } else {
                None
            },
        })
    }
    pub fn publish(self, r: Option<&mut Renderer>) {
        if let Some(r) = r
            && let Some(ready) = &r.car_probe
        {
            if let Some(next) = self.sampling {
                *ready.sampling.credit.as_ref().unwrap().lock().unwrap() = next;
            }
            if let Some(next) = self.capture {
                *ready.credit.lock().unwrap() = next;
            }
        }
    }
}
impl Renderer {
    /// Join only newly installed MIRROR families. Existing pipelines and the
    /// accepted cube/role state stay intact; no second image bank is allocated.
    pub async fn join_car_probe_families<T>(&mut self,cache:&Cache<T>)->Result<bool>{
        ensure!(self.car_probe_failed.is_none(),"Source probe preparation needs GPU recovery");
        let Some(current)=self.car_probe.as_ref() else{return Ok(true);};
        current.check_owner(self)?;
        ensure!(current.family_join.is_none(),"Source probe family acknowledgement needs GPU recovery");
        if !current.pipelines.join_required(self)?{return Ok(true);}
        let credit={
            let sampling=current.sampling.credit.as_ref().context("Source probe real sampling credit absent")?.lock().unwrap();
            let capture=current.credit.lock().unwrap();
            reserve_family_join(cache,&sampling,&capture)?
        };
        let Some(credit)=credit else{return Ok(false);};
        if !current.queue_ready(self)?{return Ok(false);}
        self.device_loss.poll_and_check(&self.device,&self.lighting_owner)?;
        let oom=self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation=self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let built=current.pipelines.prepare_join(self);
        let validation=validation.pop();let oom=oom.pop();
        // Both candidate handles and their temporary construction loan survive
        // an uncertain ACK. Publication never occurs on timeout/device loss.
        if let Ok(pipelines)=built.as_ref(){
            self.car_probe.as_mut().unwrap().family_join=Some(FamilyJoin{pipelines:pipelines.clone(),_credit:credit});
        }
        let submit=self.queue.submit([]);
        crate::gpu_ready::wait(&self.device,&self.queue,submit,&self.device_loss,&self.lighting_owner,
            Duration::from_secs(30),"Source probe newly installed MIRROR families").await?;
        let validation=validation.await;let oom=oom.await;
        ensure!(validation.is_none()&&oom.is_none(),"Source probe family GPU preparation refused: {validation:?} {oom:?}");
        drop(built?);
        let current=self.car_probe.as_ref().unwrap();current.check_owner(self)?;
        current.family_join.as_ref().context("Source probe family candidate absent")?.pipelines.check(self)?;
        let current=self.car_probe.as_mut().unwrap();
        let FamilyJoin{pipelines,_credit}=current.family_join.take().unwrap();
        let previous=std::mem::replace(&mut current.pipelines,pipelines);
        drop(previous);drop(_credit);
        Ok(true)
    }
    /// Owned same-Cache reservations precede every allocation. On an uncertain
    /// ACK, the failed reservation remains with this GPU until real teardown.
    pub async fn prepare_car_probe(&mut self, reservation: Reservation) -> Result<()> {
        ensure!(
            self.car_probe_failed.is_none(),
            "previous Source probe acknowledgement requires GPU recovery"
        );
        if self.car_probe_ready() {
            return Ok(());
        }
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        validate_adapter(&self.adapter)?;
        ensure!(
            self.source_scene
                .as_ref()
                .is_some_and(|s| s.profile()
                    == crate::source_scene::SourceProfile::BaseLightingAtmosphereNoPost),
            "Source probe needs the actual HDR atmosphere scene"
        );
        let camera = self.prepare_probe_camera().await?;
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let (colours,workers)=recipes::cold::prepare(self);
        let built = (|| -> Result<_> {
            camera.prepare_bindings(
                &self.device,
                self.native_stone.as_ref(),
                self.signal_heads.as_ref(),
            )?;
            let pipelines = colours?;
            let sampling = Sampling::new(
                &self.device,
                &self.queue,
                Some(Arc::clone(&reservation.sampling)),
            );
            let face = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Source HDR working probe face"),
                size: wgpu::Extent3d { width: frame::SIZE, height: frame::SIZE, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: SCENE_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let depth = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Source probe one-sample face depth128"),
                size: wgpu::Extent3d {
                    width: frame::SIZE,
                    height: frame::SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            let depth_view = depth.create_view(&Default::default());
            let buffer = |label, size| {
                self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),
                    size,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            };
            let lamp = buffer("Source probe lamp snapshot", crate::street_lamps::UNIFORM_BYTES);
            let sun = buffer("Source probe previous completed sun matrix", 80);
            let a = self
                .shared_atmosphere
                .as_ref()
                .context("Source probe genuine atmosphere owner")?;
            let sun_view = a.sun_shadows.texture.create_view(&Default::default());
            let close_view = a.lamps.close.texture.create_view(&Default::default());
            let shared = crate::shared_atmosphere::shadow_bind(
                self,
                &a.layout,
                &a.uniform,
                &a._textures[0],
                &a._textures[1],
                &a.lamps,
                &a.sun_shadows,
                &a.lamps.textures,
                a._point_sampler.as_ref(),
                &sun_view,
                &close_view,
                Some(&lamp),
                Some(&sun),
                false,
            )?;
            let environment = self
                .car_environment()?
                .with_probe_sampling(&self.device, Arc::clone(&sampling));
            let sampler = self.hatch.as_ref().map(|h| h.probe_registration_sampler());
            ensure!(
                (self.near_city_cars.is_none()
                    && self.police_cars.is_none()
                    && self.formed_sedan.is_none()
                    && self.formed_coupe.is_none())
                    || sampler.is_some(),
                "Source probe actual shared registration sampler"
            );
            let near = self
                .near_city_cars
                .as_ref()
                .map(|c| c.stage_filtering(&self.device, sampler.unwrap(), &environment));
            let police = self
                .police_cars
                .as_ref()
                .map(|c| c.stage_filtering(&self.device, sampler.unwrap(), &environment));
            let sedan = self.formed_sedan.as_ref().map(|c| {
                c.ready.stage_filtering(
                    &self.device,
                    self.texture_filtering,
                    sampler.unwrap(),
                    &environment,
                )
            });
            let coupe = self.formed_coupe.as_ref().map(|c| {
                c.ready
                    .stage_filtering(&self.device, sampler.unwrap(), &environment)
            });
            let capture_uniform = buffer("Source probe prior cube roles", frame::UNIFORM_BYTES);
            let capture_environment = {
                let mut entries = environment.binding_entries(&[]);
                entries.iter_mut().find(|e| e.binding == 11)
                    .context("Source rail probe uniform binding")?.resource = capture_uniform.as_entire_binding();
                self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Source rail reflections during probe capture"),
                    layout: &environment.layout,
                    entries: &entries,
                })
            };
            let ready = Ready {
                capture_environment,
                capture_uniform,
                sampling,
                colour: face.create_view(&Default::default()),
                face,
                _depth: depth,
                depth: depth_view,
                camera,
                pipelines,
                lamp,
                sun,
                shared: Mutex::new(shared),
                owner: Arc::clone(&self.lighting_owner),
                generation: self.source_generation,
                state: Mutex::default(),
                uploaded: Mutex::default(),
                pending: Mutex::default(),
                family_join: None,
                credit: Arc::clone(&reservation.capture),
            };
            Ok((ready, environment, near, police, sedan, coupe))
        })();
        let validation = validation.pop();
        let oom = oom.pop();
        let submission = self.queue.submit([]);
        if let Err(error) = crate::gpu_ready::wait(
            &self.device,
            &self.queue,
            submission,
            &self.device_loss,
            &self.lighting_owner,
            Duration::from_secs(30),
            "Source car probe complete preparation",
        )
        .await
        {
            self.car_probe_failed = Some(reservation);
            return Err(error);
        }
        let validation = validation.await;
        let oom = oom.await;
        ensure!(
            validation.is_none() && oom.is_none(),
            "Source probe GPU preparation refused: {validation:?} {oom:?}"
        );
        for worker in workers { worker.await?; }
        let (ready, environment, near, police, sedan, coupe) = built?;
        ready.check(self)?;
        // All preparation, owner checks and ACKs precede this infallible publication.
        if let (Some(c), Some(bind)) = (&mut self.near_city_cars, near) {
            c.publish_filtering(bind);
            c.probe_sampling = Some(Arc::clone(&ready.sampling));
        }
        if let (Some(c), Some(bind)) = (&mut self.police_cars, police) {
            c.publish_filtering(bind);
            c.probe_sampling = Some(Arc::clone(&ready.sampling));
        }
        if let (Some(c), Some(bind)) = (&mut self.formed_sedan, sedan) {
            c.ready.publish_filtering(bind);
            c.ready.probe_sampling = Some(Arc::clone(&ready.sampling));
        }
        if let (Some(c), Some(bind)) = (&mut self.formed_coupe, coupe) {
            c.ready.publish_filtering(bind);
            c.ready.probe_sampling = Some(Arc::clone(&ready.sampling));
        }
        self.car_environment = Some(environment);
        self.car_probe = Some(Box::new(ready));
        // Staging values are moved/dropped before returning the same cold loan's
        // unused descriptor scratch. This changes no effect preference by itself.
        reservation.retained()?;
        Ok(())
    }
    pub fn car_probe_status(&self) -> Status {
        let ready = self.car_probe.as_ref();
        let state = ready.map(|r| *r.state.lock().unwrap());
        Status {
            supported: self.car_probe_supported(),
            prepared: ready.is_some(),
            completed: state.map_or(0, |s| s.completed()),
            face: state.map_or(0, |s| s.next_face()),
            active: state.is_some_and(|s| s.uniform.at[3] > 0.5),
            projected_walls: state.map_or(0, |s| s.projected_walls()),
            mix: state.map_or(1., |s| s.uniform.fade[0]),
            queue_pending: ready.is_some_and(|r| r.pending.lock().unwrap().is_some()),
            uncertain: self.car_probe_failed.is_some() || ready.is_some_and(|p|p.family_join.is_some()),
            retained_cpu_bytes: ready.map_or(0, |_| SAMPLING_CPU + CAPTURE_CPU),
            cold_cpu_bytes: SAMPLING_CPU + CAPTURE_CPU + COLD_SCRATCH,
            reserved_gpu_bytes: ready.map_or(0, |_| SAMPLING_GPU + CAPTURE_GPU),
            retained_gpu_bytes: ready.map_or(0, |_| {
                frame::CUBES_BYTES
                    + frame::DEPTH_BYTES + frame::FACE_BYTES
                    + 2 * frame::UNIFORM_BYTES
                    + VIEW_BYTES
                    + crate::street_lamps::UNIFORM_BYTES
                    + 80
            }),
            recurring_queue_bytes: 2 * frame::UNIFORM_BYTES
                + VIEW_BYTES
                + crate::street_lamps::UNIFORM_BYTES
                + 80,
            cube_array_layers: 18,
            size: frame::SIZE,
        }
    }
    pub fn car_probe_capture_anchor(&self)->Option<[f64;2]>{self.car_probe.as_ref().and_then(|p|p.state.lock().unwrap().capture_anchor())}
    pub fn car_probe_starts_cube(&self) -> bool {
        self.car_probe.as_ref().is_some_and(|p| p.state.lock().unwrap().starts_cube())
    }
    pub fn car_probe_ready(&self) -> bool {
        self.car_probe_failed.is_none()
            && self
                .car_probe
                .as_ref()
                .is_some_and(|p| p.check(self).is_ok())
    }
    pub fn car_probe_queue_ready(&self) -> Result<bool> {
        ensure!(
            self.car_probe_failed.is_none(),
            "Source probe preparation needs GPU recovery"
        );
        if let Some(p)=&self.car_probe {ensure!(p.family_join.is_none(),"Source probe family acknowledgement needs GPU recovery");}
        self.car_probe
            .as_ref()
            .map_or(Ok(true), |p| p.queue_ready(self))
    }
    pub(crate) fn reset_car_probe(&self) {
        if let Some(p) = &self.car_probe {
            p.state.lock().unwrap().reset();
        }
    }
}
pub(crate) fn validate_adapter(adapter: &wgpu::Adapter) -> Result<()> {
    ensure!(
        adapter
            .get_downlevel_capabilities()
            .flags
            .contains(wgpu::DownlevelFlags::CUBE_ARRAY_TEXTURES),
        "Native Source probe requires genuine CubeArray support; this Native adapter compatibility gate remains open"
    );
    let limits = adapter.limits();
    ensure!(
        limits.max_texture_array_layers >= 18
            && limits.max_texture_dimension_2d >= frame::SIZE
            && limits.max_bindings_per_bind_group >= 14,
        "Native Source probe array/binding limits"
    );
    let format = adapter.get_texture_format_features(SCENE_FORMAT);
    ensure!(
        format.allowed_usages.contains(
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST
        ) && format
            .flags
            .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE),
        "Source probe genuine filterable HDR cube format"
    );
    Ok(())
}
