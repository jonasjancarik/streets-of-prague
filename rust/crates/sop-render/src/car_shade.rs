//! Source CarPool UNDER: one bounded current/candidate cosmetic picture.
//! No actor, support query, pose advance, world pin, texture or reflected caster.
#[cfg(not(target_arch = "wasm32"))]
crate::antialiasing::visit::fields!(Ready; pipeline; owner,samples=>{owner.samples=samples;});
use crate::{Renderer,diagnostics::DrawStats};
use anyhow::{Context,Result,ensure};
use std::{mem::size_of,sync::{Arc,Weak,Mutex},time::Duration};
use wgpu::util::DeviceExt;
pub const MAX:usize=1500;
pub const WGSL:&str=include_str!("car_shade.wgsl");
#[repr(C)]
#[derive(Clone,Copy,Debug,bytemuck::Pod,bytemuck::Zeroable)]
pub struct Instance{pub model:[[f32;4];4]}
impl Instance{
 pub fn from_ground(ground:sop_core::presentation::Transform,length:f64,width:f64)->Result<Self>{
  ensure!([length,width].into_iter().all(|n|n.is_finite()&&n>0.),"Source under-car dimensions");
  let m=ground.render_matrix_f64()*glam::DMat4::from_scale(glam::DVec3::new(length,1.,width));let out=Self{model:m.as_mat4().to_cols_array_2d()};out.validate()?;Ok(out)
 }
 fn validate(&self)->Result<()>{ensure!(self.model.iter().flatten().all(|v|v.is_finite())&&self.model[0][3]==0.&&self.model[1][3]==0.&&self.model[2][3]==0.&&self.model[3][3]==1.,"Source under-car matrix");Ok(())}
}
#[repr(C)]
#[derive(Clone,Copy,bytemuck::Pod,bytemuck::Zeroable)]
struct Vertex{point:[f32;3],alpha:f32}
fn template()->([Vertex;8],[u16;30]){
 let points=[[-1.,-1.],[1.,-1.],[1.,1.],[-1.,1.]];
 let v=std::array::from_fn(|i|{let a=if i<4{1.}else{0.};let half=if i<4{0.4}else{0.6};let p=points[i%4];Vertex{point:[p[0]*half,0.05,p[1]*(half+if i<4{0.}else{0.12})],alpha:a}});
 let mut idx=[0u16;30];idx[..6].copy_from_slice(&[0,2,1,0,3,2]);for k in 0..4{let n=(k+1)%4;idx[6+k*6..12+k*6].copy_from_slice(&[k as u16,(4+n)as u16,(4+k)as u16,k as u16,n as u16,(4+n)as u16]);}(v,idx)
}
struct Picture{current:Vec<Instance>,next:Vec<Instance>,map:Weak<sop_world::MapIndex>,epoch:u32,sequence:u64,dirty:bool,slot:usize}
pub(crate) struct Ready{owner:Arc<()>,shared:Arc<()>,samples:u32,pipeline:crate::antialiasing::Pipeline,bind:wgpu::BindGroup,uniform:wgpu::Buffer,vertices:wgpu::Buffer,indices:wgpu::Buffer,poses:[wgpu::Buffer;2],picture:Mutex<Picture>}
/// Two retained instance buffers plus largest per-picture Queue staging, template and cut.
pub const GPU_BYTES:usize=3*MAX*size_of::<Instance>()+8*size_of::<Vertex>()+30*2+2*16;
pub const CPU_BYTES:usize=2*MAX*size_of::<Instance>()+size_of::<Ready>()+3*WGSL.len();
impl Ready{
 fn check(&self,r:&Renderer)->Result<()>{ensure!(Arc::ptr_eq(&self.owner,&r.lighting_owner)&&r.shared_atmosphere.as_ref().is_some_and(|s|Arc::ptr_eq(&self.shared,&s.token))&&r.source_scene.as_ref().is_some_and(|s|s.sample_count()==self.samples),"Source under-car device/atmosphere owner");r.device_loss.check_owner(&self.owner)}
 pub(crate) fn draw<'a>(&'a self,pass:&mut wgpu::RenderPass<'a>,d:&mut DrawStats){let p=self.picture.lock().unwrap();let count=p.current.len()as u32;if p.map.strong_count()==0||count==0{return;}let slot=p.slot;drop(p);pass.set_pipeline(&self.pipeline);pass.set_bind_group(1,&self.bind,&[]);pass.set_vertex_buffer(0,self.vertices.slice(..));pass.set_vertex_buffer(1,self.poses[slot].slice(..));pass.set_index_buffer(self.indices.slice(..),wgpu::IndexFormat::Uint16);pass.draw_indexed(0..30,0,0..count);d.car_shade_draws+=1;d.car_shade_instances+=u64::from(count);d.triangles+=u64::from(count)*10;}
}
/// Renderer status remains typed; hosts choose their own serialization format.
#[derive(Clone,Copy,Debug,serde::Serialize)]
pub struct Status{
 pub ready:bool,pub rows:usize,pub pending:bool,pub epoch:u32,pub sequence:u64,
 pub gpu_allowance:usize,pub cpu_allowance:usize,
}
impl Renderer{
 /// Caller holds the exact same-Cache GPU region and CPU allowance BEFORE this allocates.
 pub async fn prepare_car_shade(&mut self)->Result<()>{
  ensure!(self.car_shade.is_none(),"Source under-car kit already installed");let shared=self.shared_atmosphere.as_ref().context("under-car atmosphere")?;let samples=self.source_scene.as_ref().context("under-car SourceScene")?.sample_count();
  let l=self.device.limits();ensure!(l.max_vertex_attributes>=6&&l.max_vertex_buffers>=2&&l.max_uniform_buffers_per_shader_stage>=3,"under-car adapter limits");
  let oom=self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);let validation=self.device.push_error_scope(wgpu::ErrorFilter::Validation);
  let layout=self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("Source under-car cut"),entries:&[wgpu::BindGroupLayoutEntry{binding:0,visibility:wgpu::ShaderStages::FRAGMENT,ty:wgpu::BindingType::Buffer{ty:wgpu::BufferBindingType::Uniform,has_dynamic_offset:false,min_binding_size:std::num::NonZeroU64::new(16)},count:None}]});
  let empty=self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor{label:Some("under-car empty group2"),entries:&[]});let pipeline_layout=self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor{label:Some("Source under-car existing camera/atmosphere"),bind_group_layouts:&[Some(&self.camera_layout),Some(&layout),Some(&empty),Some(&shared.layout)],immediate_size:0});
  let module=crate::portable_depth::create(&self.device,wgpu::ShaderModuleDescriptor{label:Some("Source under-car alpha squared"),source:wgpu::ShaderSource::Wgsl(WGSL.into())});
  let vertices_attr=wgpu::vertex_attr_array![0=>Float32x3,1=>Float32];let instance_attr=wgpu::vertex_attr_array![2=>Float32x4,3=>Float32x4,4=>Float32x4,5=>Float32x4];
  let pipeline=crate::antialiasing::create(&self.device,&wgpu::RenderPipelineDescriptor{label:Some("Source under-car depth-tested soft shade"),layout:Some(&pipeline_layout),vertex:wgpu::VertexState{module:&module,entry_point:Some("vs_main"),compilation_options:Default::default(),buffers:&[Some(wgpu::VertexBufferLayout{array_stride:size_of::<Vertex>()as u64,step_mode:wgpu::VertexStepMode::Vertex,attributes:&vertices_attr}),Some(wgpu::VertexBufferLayout{array_stride:size_of::<Instance>()as u64,step_mode:wgpu::VertexStepMode::Instance,attributes:&instance_attr})]},fragment:Some(wgpu::FragmentState{module:&module,entry_point:Some("fs_main"),compilation_options:Default::default(),targets:&[Some(wgpu::ColorTargetState{format:crate::source_scene::SCENE_FORMAT,blend:Some(wgpu::BlendState{color:wgpu::BlendComponent{src_factor:wgpu::BlendFactor::SrcAlpha,dst_factor:wgpu::BlendFactor::OneMinusSrcAlpha,operation:wgpu::BlendOperation::Add},alpha:wgpu::BlendComponent{src_factor:wgpu::BlendFactor::SrcAlpha,dst_factor:wgpu::BlendFactor::OneMinusSrcAlpha,operation:wgpu::BlendOperation::Add}}),write_mask:wgpu::ColorWrites::ALL})]}),primitive:wgpu::PrimitiveState{cull_mode:None,..Default::default()},depth_stencil:Some(wgpu::DepthStencilState{format:wgpu::TextureFormat::Depth32Float,depth_write_enabled:Some(false),depth_compare:Some(wgpu::CompareFunction::LessEqual),stencil:Default::default(),bias:Default::default()}),multisample:wgpu::MultisampleState{count:samples,..Default::default()},multiview_mask:None,cache:None});
  let (v,i)=template();let vertices=self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Source under-car eight vertices"),contents:bytemuck::cast_slice(&v),usage:wgpu::BufferUsages::VERTEX});let indices=self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor{label:Some("Source under-car ten triangles"),contents:bytemuck::cast_slice(&i),usage:wgpu::BufferUsages::INDEX});
  let uniform=self.device.create_buffer(&wgpu::BufferDescriptor{label:Some("Source under-car actual cut"),size:16,usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});let bind=self.device.create_bind_group(&wgpu::BindGroupDescriptor{label:Some("Source under-car cut"),layout:&layout,entries:&[wgpu::BindGroupEntry{binding:0,resource:uniform.as_entire_binding()}]});let poses=std::array::from_fn(|_|self.device.create_buffer(&wgpu::BufferDescriptor{label:Some("Source under-car current/candidate"),size:(MAX*size_of::<Instance>())as u64,usage:wgpu::BufferUsages::VERTEX|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false}));
  let submission=self.queue.submit([]);let validation=validation.pop();let oom=oom.pop();let ack=crate::gpu_ready::wait(&self.device,&self.queue,submission,&self.device_loss,&self.lighting_owner,Duration::from_secs(30),"Source under-car kit").await;let validation=validation.await;let oom=oom.await;ack?;ensure!(validation.is_none()&&oom.is_none(),"Source under-car preparation {validation:?} {oom:?}");
  let reserve=||->Result<Vec<Instance>>{let mut v=Vec::new();v.try_reserve_exact(MAX)?;ensure!(v.capacity()==MAX,"Source under-car exact CPU capacity");Ok(v)};
  self.car_shade=Some(Ready{owner:self.lighting_owner.clone(),shared:shared.token.clone(),samples,pipeline,bind,uniform,vertices,indices,poses,picture:Mutex::new(Picture{current:reserve()?,next:reserve()?,map:Weak::new(),epoch:0,sequence:0,dirty:false,slot:0})});Ok(())
 }
 pub(crate) fn retained_car_shade_buffer_bytes(&self)->u64{self.car_shade.as_ref().map_or(0,|b|b.vertices.size()+b.indices.size()+b.uniform.size()+b.poses.iter().map(wgpu::Buffer::size).sum::<u64>())}
 pub fn car_shade_ready(&self)->bool{self.car_shade.as_ref().is_some_and(|b|b.check(self).is_ok())}
 pub fn stage_car_shade(&self,map:&Arc<sop_world::MapIndex>,epoch:u32,sequence:u64,rows:impl IntoIterator<Item=Instance>)->Result<()>{let b=self.car_shade.as_ref().context("Source under-car bank unavailable")?;b.check(self)?;let mut p=b.picture.lock().unwrap();ensure!(p.current.is_empty()||(p.epoch==epoch&&p.map.ptr_eq(&Arc::downgrade(map))),"Source under-car namespace replacement lacks reset");if p.epoch==epoch&&p.map.ptr_eq(&Arc::downgrade(map))&&p.sequence==sequence{return Ok(());}p.next.clear();for row in rows{row.validate()?;ensure!(p.next.len()<MAX,"complete Source under-car picture overflow");p.next.push(row);}let Picture{current,next,..}=&mut *p;std::mem::swap(current,next);p.next.clear();p.map=Arc::downgrade(map);p.epoch=epoch;p.sequence=sequence;p.dirty=true;Ok(())}
 /// Exact same-map picture handoff after its actual host Scene has stopped.
 pub fn can_rebind_car_shade(&self,map:&Arc<sop_world::MapIndex>,old:u32,next:u32)->Result<()>{ensure!(old.checked_add(1)==Some(next),"Source under-car stopped epoch");if let Some(b)=&self.car_shade{b.check(self)?;let p=b.picture.lock().unwrap();ensure!(p.current.is_empty()||(p.epoch==old&&p.map.ptr_eq(&Arc::downgrade(map))),"Source under-car stopped actual map/epoch");}Ok(())}
 pub fn rebind_car_shade(&self,map:&Arc<sop_world::MapIndex>,old:u32,next:u32)->Result<()>{self.can_rebind_car_shade(map,old,next)?;if let Some(b)=&self.car_shade{let mut p=b.picture.lock().unwrap();if !p.current.is_empty(){p.epoch=next;}}Ok(())}
 pub fn clear_car_shade(&self){if let Some(b)=&self.car_shade{let mut p=b.picture.lock().unwrap();p.current.clear();p.next.clear();p.map=Weak::new();p.sequence=0;p.dirty=false;}}
 pub(crate) fn flush_car_shade(&self,dig:[f32;4])->Result<(u64,u64)>{let Some(b)=&self.car_shade else{return Ok((0,0));};b.check(self)?;ensure!(dig.iter().all(|v|v.is_finite())&&dig[2]>=0.,"Source under-car DIG");let mut p=b.picture.lock().unwrap();if p.map.strong_count()==0||p.current.is_empty(){return Ok((0,0));}let mut bytes=16;let mut calls=1;if p.dirty{p.slot^=1;self.queue.write_buffer(&b.poses[p.slot],0,bytemuck::cast_slice(&p.current));bytes+=(p.current.len()*size_of::<Instance>())as u64;calls+=1;p.dirty=false;}self.queue.write_buffer(&b.uniform,0,bytemuck::cast_slice(&dig));Ok((bytes,calls))}
 pub fn car_shade_status(&self)->Option<Status>{let b=self.car_shade.as_ref()?;let p=b.picture.lock().unwrap();Some(Status{ready:b.check(self).is_ok(),rows:p.current.len(),pending:p.dirty,epoch:p.epoch,sequence:p.sequence,gpu_allowance:GPU_BYTES,cpu_allowance:CPU_BYTES})}
}
