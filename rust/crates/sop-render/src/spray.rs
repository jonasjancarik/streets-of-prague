//! Source tyre spray: no texture, body, independent clock or per-step Queue writes.
crate::antialiasing::visit::fields!(Ready; pipeline, skids);
use crate::{CameraUniform, Renderer, diagnostics::DrawStats};
use anyhow::{Context, Result, ensure};
use sop_world::{
    MapIndex,
    spray::{DROP_BYTES, DROPS, Drop},
};
use std::{
    mem::size_of,
    sync::{Arc, Mutex, Weak},
};
pub const BUFFER_BYTES: u64 = (DROPS * DROP_BYTES + 96) as u64 * 2;
pub const GPU_ALLOWANCE_BYTES: u64 = BUFFER_BYTES + (DROPS * DROP_BYTES + 96) as u64;
pub const RETAINED_CPU_BYTES: usize = size_of::<Option<Ready>>() + DROPS * DROP_BYTES + size_of::<MapIndex>() + 16;
pub const CPU_ALLOWANCE_BYTES: usize = RETAINED_CPU_BYTES + 128 * 1024;
/// Portable shader creation owns the same bounded depth/filter adapter strings.
pub const PORTABLE_PREPARATION_CPU_BYTES: usize = 128 * 1024 + crate::shadow_quality::SHADER_CPU_BYTES;
#[repr(C)]
#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Frame {
    view: [[f32; 4]; 4],
    tint: [f32; 4],
    control: [f32; 4],
}
impl Frame {
    pub fn new(
        camera: sop_core::Camera,
        extent: [u32; 2],
        time: f64,
        sky: &crate::atmosphere::SourceSkyFrame,
    ) -> Result<(Self, CameraUniform)> {
        ensure!(extent[0] > 0 && extent[1] > 0, "spray actual extent");
        let aspect = extent[0] as f32 / extent[1] as f32;
        let (projection, view) = camera.matrices(aspect);
        let f = Self {
            view: view.as_mat4().to_cols_array_2d(),
            tint: [
                sky.atmosphere.tint[0] as f32,
                sky.atmosphere.tint[1] as f32,
                sky.atmosphere.tint[2] as f32,
                sky.lighting.exposure as f32,
            ],
            // Reciprocal vertical scale converts the Source quad's screen
            // radius to metres at the actual depth, including camera zoom.
            control: [extent[0] as f32, extent[1] as f32, time as f32, projection.y_axis.y.recip() as f32],
        };
        ensure!(
            bytemuck::cast_slice::<Frame, f32>(&[f])
                .iter()
                .all(|n| n.is_finite()),
            "spray actual finite frame"
        );
        Ok((f, CameraUniform::new(camera, aspect)))
    }
}
/// Half-open ranges in physical buffer order. The CPU stage and both GPU
/// slots can be at different points in the same logical emission stream.
pub(crate) fn ring_ranges<const N: usize>(previous: Option<u64>, next: u64) -> [std::ops::Range<usize>; 2] {
    let Some((before, count)) = previous.and_then(|n| Some((n, next.checked_sub(n)?)))
        .filter(|&(_, count)| count < N as u64) else {
        return [0..N, 0..0];
    };
    let start = (before % N as u64) as usize;
    let tail = (count as usize).min(N - start);
    [start..start + tail, 0..count as usize - tail]
}

struct Upload {
    ring: u64,
    emitted: u64,
    uploaded: [Option<u64>; 2],
    skids: Option<crate::skids::Upload>,
    data: Vec<Drop>,
    frame: Frame,
    camera: CameraUniform,
    map: Weak<MapIndex>,
    epoch: u32,
    token: u64,
    flushed: u64,
    sequence: u64,
    slot: usize,
    visible: bool,
    dirty: bool,
}
pub struct Ready {
    skids: Option<crate::skids::Ready>,
    owner: Arc<()>,
    scene: Arc<()>,
    generation: u64,
    storage: [wgpu::Buffer; 2],
    frames: [wgpu::Buffer; 2],
    binds: [wgpu::BindGroup; 2],
    pipeline: crate::antialiasing::Pipeline,
    vertex_instances: bool,
    upload: Mutex<Upload>,
}
#[derive(serde::Serialize)]
pub struct Status {
    pub skid_gpu_bytes:u64,
    pub skid_upload_bytes:u64,
    pub skid_upload_calls:u64,
    pub count: usize,
    pub epoch: u32,
    pub token: u64,
    pub flushed: u64,
    pub sequence: u64,
    pub current_owner: bool,
    pub gpu_retained: u64,
    pub gpu_allowance: u64,
    pub cpu_allowance: usize,
    pub vertex_instances: bool,
}
pub fn shader() -> Result<String> {
    crate::source_shaders::weather_billboard(include_str!("spray.wgsl"))
}
/// Exact Drop bytes through instance attributes on a storage-less adapter.
/// Storage and vertex variants share every ballistic, pixel and colour expression.
pub fn vertex_shader() -> Result<String> {
    let mut s=shader()?;
    s=s.replace("@group(1)@binding(0)var<storage,read>drops:array<f32>;", "");
    s=s.replace("@builtin(instance_index)i:u32", "@location(0)spray_from:vec3<f32>,@location(1)born:f32,@location(2)velocity:vec3<f32>");
    s=s.replace("let offset=i*7u;let t=spray.control.z-drops[offset+3u];", "let t=spray.control.z-born;");
    s=s.replace("let start=vec3(drops[offset],drops[offset+1u],drops[offset+2u]);", "let start=spray_from;");
    s=s.replace(" let velocity=vec3(drops[offset+4u],drops[offset+5u],drops[offset+6u]);", "");
    ensure!(!s.contains("drops[")&&!s.contains("var<storage"),"spray exact vertex transport assembly");
    Ok(s)
}
const ATTRIBUTES:[wgpu::VertexAttribute;3]=wgpu::vertex_attr_array![0=>Float32x3,1=>Float32,2=>Float32x3];
impl Renderer {
    pub async fn prepare_spray(&mut self, samples: u32) -> Result<()> {
        self.prepare_spray_bank(samples,false).await
    }
    pub async fn prepare_native_spray(&mut self, samples:u32)->Result<()> {
        self.prepare_spray_bank(samples,true).await
    }
    async fn prepare_spray_bank(&mut self,samples:u32,native_marks:bool)->Result<()> {
        ensure!(self.spray.is_none(), "spray bank already installed");
        let source = self
            .source_scene
            .as_ref()
            .context("spray actual Source scene")?;
        self.check_source_owner(source)?;
        ensure!(
            samples == source.sample_count(),
            "spray actual sample count"
        );
        let shared = self
            .shared_atmosphere
            .as_ref()
            .context("spray actual atmosphere")?;
        let limits=self.device.limits();
        let vertex_instances=limits.max_storage_buffers_per_shader_stage==0;
        let code=if vertex_instances{vertex_shader()?}else{shader()?};
        ensure!(limits.max_uniform_buffer_binding_size>=96 && limits.max_buffer_size>=(DROPS*DROP_BYTES) as u64,"spray hardware buffer limits");
        if vertex_instances{ensure!(limits.max_vertex_attributes>=3&&limits.max_vertex_buffers>=1&&limits.max_vertex_buffer_array_stride>=DROP_BYTES as u32,"spray exact vertex limits");}
        else{ensure!(limits.max_storage_buffer_binding_size as usize>=DROPS*DROP_BYTES,"spray hardware storage limit");}
        let marks = if native_marks {
            ensure!(limits.max_vertex_attributes>=5 && limits.max_vertex_buffers>0 &&
                limits.max_vertex_buffer_array_stride>=size_of::<crate::skids::Piece>() as u32 &&
                limits.max_buffer_size>=crate::skids::BUFFER_BYTES,"Source skid device limits");
            Some((crate::skids::shader()?,crate::skids::Upload::new()?))
        }else{None};
        let mut data = Vec::new();
        data.try_reserve_exact(DROPS)?;
        ensure!(data.capacity() == DROPS, "spray exact latest ring capacity");
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let storage = std::array::from_fn(|_| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Source spray current/candidate ring"),
                size: (DROPS * DROP_BYTES) as u64,
                usage: (if vertex_instances {wgpu::BufferUsages::VERTEX}else{wgpu::BufferUsages::STORAGE}) | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let frames = std::array::from_fn(|_| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Source spray current/candidate frame"),
                size: 96,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let entries=[
            wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::VERTEX,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Storage{read_only:true},has_dynamic_offset:false,min_binding_size:wgpu::BufferSize::new((DROPS*DROP_BYTES)as u64)},count:None},
            wgpu::BindGroupLayoutEntry{binding:1,visibility:wgpu::ShaderStages::VERTEX_FRAGMENT,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:wgpu::BufferSize::new(96)},count:None},
        ];
        let layout=self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Source spray ring/frame"),entries:&entries[usize::from(vertex_instances)..]});
        let binds=std::array::from_fn(|i|{
            let entries=[wgpu::BindGroupEntry{binding:0,resource:storage[i].as_entire_binding()},wgpu::BindGroupEntry{binding:1,resource:frames[i].as_entire_binding()}];
            self.device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Source spray ring/frame"),layout:&layout,entries:&entries[usize::from(vertex_instances)..]})
        });
        let empty = self
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("spray empty2"),
                entries: &[],
            });
        let pl = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Source spray"),
                bind_group_layouts: &[
                    Some(&self.camera_layout),
                    Some(&layout),
                    Some(&empty),
                    Some(&shared.layout),
                ],
                immediate_size: 0,
            });
        let module = crate::portable_depth::create_with_quality(&self.device, wgpu::ShaderModuleDescriptor {
                label: Some("Source spray ballistic alpha"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            },self.shadow_quality());
        let buffers=[Some(wgpu::VertexBufferLayout{array_stride:DROP_BYTES as u64,step_mode:wgpu::VertexStepMode::Instance,attributes:&ATTRIBUTES})];
        let pipeline = crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor {
                label: Some("Source spray before mist/rain"),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_spray"),
                    compilation_options: Default::default(),
                    buffers: if vertex_instances{&buffers}else{&[]},
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_spray"),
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
        let (skids,skid_upload)=match marks {
            Some((code,u))=>(Some(crate::skids::Ready::new(self,&pl,samples,code)),Some(u)),
            None=>(None,None),
        };
        // Pop both scopes before any await, in LIFO order.
        #[cfg(target_arch="wasm32")]
        let submission=self.queue.submit([]);
        let validation = validation.pop();
        let oom = oom.pop();
        #[cfg(target_arch="wasm32")]
        if let Err(error)=crate::gpu_ready::wait(&self.device,&self.queue,submission,&self.device_loss,&self.lighting_owner,std::time::Duration::from_secs(30),"Source spray preparation acknowledgement").await{self.device.destroy();drop(validation);drop(oom);return Err(error);}
        let validation = validation.await;
        let oom = oom.await;
        ensure!(
            validation.is_none() && oom.is_none(),
            "spray GPU preparation: {validation:?} {oom:?}"
        );
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        self.spray = Some(Ready {
            skids,
            owner: self.lighting_owner.clone(),
            scene: source.city_token().clone(),
            generation: self.source_generation,
            storage,
            frames,
            binds,
            pipeline,
            vertex_instances,
            upload: Mutex::new(Upload {
                ring: 0, emitted: 0, uploaded: [None; 2],
                skids:skid_upload,
                data,
                frame: bytemuck::Zeroable::zeroed(),
                camera: bytemuck::Zeroable::zeroed(),
                map: Weak::new(),
                epoch: 0,
                token: 0,
                flushed: 0,
                sequence: 0,
                slot: 0,
                visible: false,
                dirty: true,
            }),
        });
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn stage_spray<K: Copy + Ord>(
        &self,
        map: &Arc<MapIndex>,
        epoch: u32,
        ring: &sop_world::spray::State<K>,
        visible: bool,
        frame: Frame,
        camera: CameraUniform,
    ) -> Result<()> {
        let b = self.spray.as_ref().context("spray GPU unavailable")?;
        self.device_loss.check_owner(&b.owner)?;
        ensure!(
            Arc::ptr_eq(&b.owner, &self.lighting_owner)
                && b.generation == self.source_generation
                && self
                    .source_scene
                    .as_ref()
                    .is_some_and(|s| Arc::ptr_eq(&b.scene, s.city_token()))
                && ring.drops.len() == DROPS
                && ring.next == (ring.emitted % DROPS as u64) as usize,
            "spray actual device/scene/ring"
        );
        let mut u = b.upload.lock().unwrap();
        let owner = u.epoch == epoch && u.map.ptr_eq(&Arc::downgrade(map));
        let reset = !owner || u.ring != ring.ring_id() || u.data.is_empty() || ring.emitted < u.emitted;
        if reset {
            if let Some(m) = &mut u.skids { m.reset(); }
            u.uploaded = [None; 2];
            u.data.clear();
            u.data.extend_from_slice(&ring.drops);
        } else if u.emitted != ring.emitted {
            for range in ring_ranges::<DROPS>(Some(u.emitted), ring.emitted) {
                u.data[range.clone()].copy_from_slice(&ring.drops[range]);
            }
        }
        if reset || u.emitted != ring.emitted {
            u.ring = ring.ring_id();
            u.emitted = ring.emitted;
            u.sequence = ring.sequence;
            u.dirty = true;
        }
        if !owner || u.frame != frame || u.visible != visible || u.dirty {
            u.token = u
                .token
                .checked_add(1)
                .context("spray publication sequence")?;
        }
        u.frame = frame;
        u.camera = camera;
        u.map = Arc::downgrade(map);
        u.epoch = epoch;
        u.visible = visible;
        Ok(())
    }
    pub fn stage_skids(&self,map:&Arc<MapIndex>,epoch:u32,pieces:&[crate::skids::Piece],laid:u64)->Result<()>{
        let b=self.spray.as_ref().context("Source skid bank absent")?;
        self.device_loss.check_owner(&b.owner)?;
        let mut u=b.upload.lock().unwrap();
        ensure!(u.epoch==epoch && u.map.ptr_eq(&Arc::downgrade(map)),"skid picture owner");
        let token=u.token;
        u.skids.as_mut().context("native skid upload absent")?.stage(token,pieces,laid)
    }
    pub(crate) fn flush_spray(&self, camera: &CameraUniform) -> Result<(u64, u64)> {
        let Some(b) = &self.spray else {
            return Ok((0, 0));
        };
        let mut u = b.upload.lock().unwrap();
        if u.map.strong_count() == 0 || u.data.is_empty() {
            return Ok((0, 0));
        }
        ensure!(
            u.camera.view_projection == camera.view_projection && u.camera.eye == camera.eye,
            "spray exact final camera"
        );
        let token=u.token;
        let (skid_bytes,skid_calls)=if let (Some(b),Some(m))=(&b.skids,&mut u.skids){
            b.flush(&self.queue,m,token)?
        }else{(0,0)};
        if u.flushed == u.token {
            return Ok((skid_bytes,skid_calls));
        }
        // Alternate only when the ring changes; a frame-only update uses the current ring.
        let mut bytes = size_of::<Frame>() as u64;
        let mut calls = 1;
        if u.dirty {
            u.slot ^= 1;
            let slot = u.slot;
            for range in ring_ranges::<DROPS>(u.uploaded[slot], u.emitted) {
                if range.is_empty() { continue; }
                let offset = (range.start * DROP_BYTES) as u64;
                let data = bytemuck::cast_slice(&u.data[range]);
                self.queue.write_buffer(&b.storage[slot], offset, data);
                bytes += data.len() as u64;
                calls += 1;
            }
            u.uploaded[slot] = Some(u.emitted);
        }
        self.queue
            .write_buffer(&b.frames[u.slot], 0, bytemuck::bytes_of(&u.frame));
        u.dirty = false;
        u.flushed = u.token;
        Ok((bytes+skid_bytes, calls+skid_calls))
    }
    pub fn spray_status(&self) -> Option<Status> {
        self.spray.as_ref().map(|b| {
            let u = b.upload.lock().unwrap();
            Status {
                skid_gpu_bytes: if b.skids.is_some(){crate::skids::BUFFER_BYTES}else{0},
                skid_upload_bytes:u.skids.as_ref().map_or(0,|m|m.bytes),
                skid_upload_calls:u.skids.as_ref().map_or(0,|m|m.calls),
                count: if u.visible { DROPS } else { 0 },
                epoch: u.epoch,
                token: u.token,
                flushed: u.flushed,
                sequence: u.sequence,
                current_owner: u.map.strong_count() > 0,
                gpu_retained: BUFFER_BYTES,
                gpu_allowance: GPU_ALLOWANCE_BYTES,
                cpu_allowance: CPU_ALLOWANCE_BYTES,
                vertex_instances:b.vertex_instances,
            }
        })
    }
    pub fn clear_spray(&self) {
        if let Some(b) = &self.spray {
            let mut u = b.upload.lock().unwrap();
            u.visible = false;
            u.map = Weak::new();
        }
    }
}
impl Ready {
    pub(crate) fn draw_skids<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>,stats:&mut DrawStats){
        let u=self.upload.lock().unwrap();
        if u.map.strong_count()==0||u.token!=u.flushed{return;}
        if let (Some(m),Some(rows))=(&self.skids,&u.skids){
            m.draw(rows,u.token,u.frame.control[2],&self.binds[u.slot],pass,stats);
        }
    }
    pub(crate) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, stats: &mut DrawStats) {
        let u = self.upload.lock().unwrap();
        if !u.visible || u.map.strong_count() == 0 || u.token != u.flushed {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.binds[u.slot], &[]);
        if self.vertex_instances{pass.set_vertex_buffer(0,self.storage[u.slot].slice(..));}
        pass.draw(0..6, 0..DROPS as u32);
        stats.spray_draws += 1;
        stats.spray_drops += DROPS as u64;
        stats.triangles += DROPS as u64 * 2;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn descending_lidicka_drops_fade_before_the_flat_quad_hits_the_road() {
        // Full-city estate, captured at 24 km/h. The low right drop's
        // projected centre is only 14 cm above the emission road plane.
        let now = 6.083_333_5_f32;
        let clearance = |born: f32, up: f32| {
            let age = now - born;
            0.25 + age * (up - 4.9 * age)
        };
        let fade = |height: f32| {
            let x = (height / 0.25).clamp(0., 1.);
            x * x * (3. - 2. * x)
        };
        let low = clearance(5.680_121_4, 1.710_460_5);
        assert!((0.13..0.15).contains(&low));
        assert!((0.5..0.7).contains(&fade(low)));
        assert_eq!(fade(0.), 0.);
        assert!(fade(0.04) < 0.07);
        assert_eq!(fade(clearance(5.930_576, 1.538_395)), 1.);
        for code in [shader().unwrap(), vertex_shader().unwrap()] {
            assert!(code.contains("smoothstep(0.,.25,i.clearance)"));
            assert!(code.contains("smoothstep(.1,1.,length(i.q))"));
        }
    }
    #[test]
    fn held_world_spray_reprojects_current_camera_and_recovery_without_advancing_ring() {
        use crate::{atmosphere::{SourceAtmosphereInput,source_sky},lighting::{SourceLightingInput,LightingWeather,LightTune,GradeTune}};
        let sky=source_sky(SourceAtmosphereInput{lighting:SourceLightingInput{sec_of_day:43200.,day_of_year:180.,weather:LightingWeather{cloud:0.6,mist:0.2,cover:0.,flash:0.},street:true,real_seconds:1.,curve:true},rain:0.6,storm:0.,snow:0.,sky_height:200.,eye_reach:500.,mist_haze:0.2,show_dome:true},LightTune::SOURCE,GradeTune::SOURCE).unwrap();
        let mut ring=sop_world::spray::State::new(1,0x53505259).unwrap();
        ring.update(1.,1.,1.,&[sop_world::spray::Emitter{key:7u64,point:[10.,20.],heading:0.,ground:3.,velocity:[12.,0.],dimensions:[4.5,1.8],two:false,bike:false}]).unwrap();
        assert!(ring.emitted>0&&ring.live()>0);
        let before=(ring.hash(),ring.time,ring.last,ring.sequence,ring.next,ring.emitted,ring.owners(),ring.drops.as_ptr());
        let street=sop_core::Camera{eye:[8.,4.7,-20.],target:[10.,4.7,-20.],up:[0.,1.,0.],fov:55.,near:0.055};
        let top=sop_core::Camera{eye:[10.,100.,-20.],target:[10.,3.,-20.],up:[0.,0.,-1.],fov:50.,near:0.055};
        let (old,_)=Frame::new(street,[1280,720],ring.time,&sky).unwrap();
        let (current,witness)=Frame::new(top,[1280,720],ring.time,&sky).unwrap();
        assert_ne!(old.view,current.view);
        assert_eq!(old.control[2],current.control[2]);
        let expected=CameraUniform::new(top,1280./720.);
        assert_eq!(witness.view_projection,expected.view_projection);assert_eq!(witness.eye,expected.eye);
        // A recreated GPU bank stages this same retained CPU ring and sequence
        // at its new extent; no emitter/car lookup is needed to reconstruct it.
        let (recovered,witness)=Frame::new(top,[1600,1000],ring.time,&sky).unwrap();
        assert_eq!(&recovered.control[..3], &[1600.,1000.,ring.time as f32]);
        assert_eq!(current.control[3], recovered.control[3]);
        assert!((old.control[3] - (street.fov.to_radians() * 0.5).tan() as f32).abs() < 1e-6);
        assert_eq!(old.view[1][1], 1.);
        assert_eq!(&current.view[1][..2], &[0., 0.]);
        let expected=CameraUniform::new(top,1.6);
        assert_eq!(witness.view_projection,expected.view_projection);assert_eq!(witness.eye,expected.eye);
        assert_eq!((ring.hash(),ring.time,ring.last,ring.sequence,ring.next,ring.emitted,ring.owners(),ring.drops.as_ptr()),before);
        let vertex=vertex_shader().unwrap();
        assert!(!vertex.contains("drops[")&&!vertex.contains("var<storage"));
        assert!(vertex.contains("@location(0)spray_from:vec3<f32>,@location(1)born:f32,@location(2)velocity:vec3<f32>"));
        assert!(vertex.contains("let t=spray.control.z-born;")&&vertex.contains("let start=spray_from;"));
        assert_eq!(ATTRIBUTES.map(|a|a.offset),[0,12,16]);
        assert_eq!(BUFFER_BYTES,229568);assert_eq!(GPU_ALLOWANCE_BYTES,344352);
        assert_eq!(CPU_ALLOWANCE_BYTES,RETAINED_CPU_BYTES+128*1024);
        assert_eq!(PORTABLE_PREPARATION_CPU_BYTES,655360);
    }
}

#[test]
fn alternating_slots_recover_wrapped_and_skipped_spray_publications() {
    let mut slots = [[0u64; 8]; 2];
    let mut prior = [None; 2];
    let mut cpu = [0u64; 8];
    let mut written = 0;
    for (frame, next) in [2, 5, 6, 9, 12, 31, 32, 33].into_iter().enumerate() {
        for i in written..next { cpu[i as usize % 8] = i + 1; }
        written = next;
        let slot = frame % 2;
        for range in ring_ranges::<8>(prior[slot], next) {
            slots[slot][range.clone()].copy_from_slice(&cpu[range]);
        }
        prior[slot] = Some(next);
        assert_eq!(slots[slot], cpu);
    }
    assert_eq!(ring_ranges::<8>(Some(33), 2), [0..8, 0..0]);
    assert_eq!(ring_ranges::<8>(Some(7), 10), [7..8, 0..2]);
}
