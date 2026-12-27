//! Actual caster-input availability, separate from the user's saved Quality.
use super::Quality;
/// Absent means the host supplies neither directional nor lamp caster input.
/// It is not a quality tier. Active input requires a paid, acknowledged swap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub enum Inputs { #[default] Active, Absent }
impl Inputs {
 pub(crate) fn check(self,sun:bool,lamps:bool)->anyhow::Result<()>{
  anyhow::ensure!(self==Self::Active||(!sun&&!lamps),"actual shadow input requires paid active resources");Ok(())
 }
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Resources { pub quality: Quality, pub inputs: Inputs }
impl Resources {
 pub const fn active(quality:Quality)->Self{Self{quality,inputs:Inputs::Active}}
 pub const fn sun_size(self)->u32{match self.inputs{Inputs::Active=>self.quality.sun_size,Inputs::Absent=>1}}
 pub const fn lamp_extent(self,index:usize)->[u32;2]{
  match self.inputs{Inputs::Absent=>[1,1],Inputs::Active=>{let s=self.quality.lamp_size;[if index==2{s/4}else{s},if index==2{s/4}else if index==3{s/2}else{s}]}}
 }
 pub const fn lamp_size(self)->u32{self.lamp_extent(0)[0]}
 pub const fn close(self)->bool{matches!(self.inputs,Inputs::Active)&&self.quality.lamp_level>=3}
 pub const fn sun_texture_bytes(self)->u64{let s=self.sun_size()as u64;s*s*4}
 pub const fn lamp_texture_bytes(self)->u64{let mut n=0;let mut i=0;while i<4{let [w,h]=self.lamp_extent(i);n+=w as u64*h as u64*8;i+=1;}n}
 pub const fn close_texture_bytes(self)->u64{crate::lamp_shadows::close::texture_bytes(self.close())}
 pub const fn atmosphere(self)->crate::shared_atmosphere::AtmosphereBytes{
  crate::shared_atmosphere::AtmosphereBytes{lamps:self.lamp_texture_bytes(),sun_shadows:self.sun_texture_bytes()+4,lamp_close:self.close_texture_bytes(),..crate::shared_atmosphere::AtmosphereBytes::SOURCE}
 }
 /// Retained maps plus unchanged uniforms/caster buffers and bounded writes.
 pub fn gpu_allowance_bytes(self)->u64{
  self.quality.gpu_allowance_bytes()-self.quality.sun_texture_bytes()-self.quality.lamp_texture_bytes()-self.quality.close_texture_bytes()
    +self.sun_texture_bytes()+self.lamp_texture_bytes()+self.close_texture_bytes()
    -if self.inputs==Inputs::Absent{crate::street_lamps::lighting_reserve(self.quality.lamp_size)}else{0}
 }
 /// Whole fixed material resident bill. The caller separately prepays the
 /// existing material upload overlap and its actual target/actor resources.
 pub fn material_gpu_bytes(self)->anyhow::Result<usize>{
  use anyhow::Context;
  self.quality.validate()?;
  let bytes=crate::source_material_assets::Prepared::gpu_bound().checked_sub(crate::shared_atmosphere::AtmosphereBytes::SOURCE.total())
   .and_then(|b|b.checked_add(self.atmosphere().total()))
   .and_then(|b|b.checked_add(crate::street_lamps::lighting_reserve(self.lamp_size())))
   .context("Source material GPU bound overflow")?;
  Ok(usize::try_from(bytes)?)
 }
 pub(crate) fn check_gpu_credit<T>(self,previous:Self,cache:&sop_world::streaming::Cache<T>,gpu:&sop_world::streaming::TemporaryGpu)->anyhow::Result<()>{
  let needed=usize::try_from(previous.replacement_bytes(self))?;
  anyhow::ensure!(cache.owns_temporary_gpu(gpu)&&gpu.bytes()>=needed,"same-cache complete shadow candidate GPU quote");Ok(())
 }
 pub fn replacement_bytes(self,next:Self)->u64{
  (if self.sun_size()!=next.sun_size(){next.sun_texture_bytes()}else{0})
  +(if self.lamp_size()!=next.lamp_size(){next.lamp_texture_bytes()+crate::street_lamps::lighting_reserve(next.lamp_size())}else{0})
  +(if self.close()!=next.close(){next.close_texture_bytes()}else{0})
 }
}

#[cfg(test)]
mod tests {
 use super::*;
 use sop_world::streaming::{Budget,Cache};
 #[test]
 fn absent_inputs_quote_real_neutral_bindings_and_preserve_every_active_tier(){
  let q=Quality::default();let active=Resources::active(q);let absent=Resources{quality:q,inputs:Inputs::Absent};
  assert_eq!(Inputs::default(),Inputs::Active);
  assert_eq!(active.atmosphere(),crate::shared_atmosphere::AtmosphereBytes::SOURCE);
  assert_eq!(active.sun_texture_bytes()+4+active.lamp_texture_bytes()+active.close_texture_bytes(),102_760_456);
  assert_eq!(absent.sun_texture_bytes()+4+absent.lamp_texture_bytes()+absent.close_texture_bytes(),44);
  let extra=crate::street_lamps::lighting_reserve(q.lamp_size);
  assert_eq!(active.material_gpu_bytes().unwrap()-absent.material_gpu_bytes().unwrap(),102_760_412+extra as usize);
  eprintln!("active_material={} absent_material={} atmosphere_active={:?} atmosphere_absent={:?} upload_overlap={} unchanged_gpu_allowance_tail={}",active.material_gpu_bytes().unwrap(),absent.material_gpu_bytes().unwrap(),active.atmosphere(),absent.atmosphere(),crate::source_material_assets::Prepared::upload_overlap_bound(),absent.gpu_allowance_bytes());
  assert_eq!(absent.replacement_bytes(active),102_760_448+extra); // fallback/close already real owners
  assert_eq!(active.replacement_bytes(absent),36);
  assert_eq!(absent.replacement_bytes(absent),0);
  for sun in [512,1024,2048,4096,8192]{for lamp in [1024,2048]{for level in 0..=3{
   let q=Quality{sun_size:sun,lamp_size:lamp,lamp_level:level,..q};q.validate().unwrap();
   let a=Resources::active(q);assert_eq!(a.sun_texture_bytes(),q.sun_texture_bytes());assert_eq!(a.lamp_texture_bytes(),q.lamp_texture_bytes());assert_eq!(a.close_texture_bytes(),q.close_texture_bytes());assert_eq!(a.gpu_allowance_bytes(),q.gpu_allowance_bytes());
   let off=Resources{quality:q,inputs:Inputs::Absent};assert_eq!(off.quality,q);assert_eq!(off.lamp_texture_bytes(),32);assert_eq!(off.close_texture_bytes(),4);
   for i in 0..4{assert_eq!(off.lamp_extent(i),[1,1]);}
  }}}
  for (sun,lamp) in [(true,false),(false,true),(true,true)]{assert!(Inputs::Absent.check(sun,lamp).is_err());assert!(Inputs::Active.check(sun,lamp).is_ok());}assert!(Inputs::Absent.check(false,false).is_ok());
 }
 #[test]
 fn first_activation_cancellation_and_publication_keep_actual_same_cache_overlap_paid(){
  let q=Quality::default();let a=Resources::active(q);let off=Resources{quality:q,inputs:Inputs::Absent};
  let old=off.material_gpu_bytes().unwrap();let next=a.material_gpu_bytes().unwrap();let maps=off.replacement_bytes(a)as usize;
  let budget=Budget{gpu_bytes:old+maps,cpu_bytes:1024,..Default::default()};
  let cache=Cache::<()>::new(budget).unwrap();let foreign=Cache::<()>::new(budget).unwrap();
  let mut current=cache.reserve_temporary_gpu(old).unwrap();
  let wrong=foreign.reserve_temporary_gpu(maps).unwrap();assert!(a.check_gpu_credit(off,&cache,&wrong).is_err());drop(wrong);
  let small=cache.reserve_temporary_gpu(maps-1).unwrap();assert!(a.check_gpu_credit(off,&cache,&small).is_err());drop(small);
  {let cancelled=cache.reserve_temporary_gpu(maps).unwrap();a.check_gpu_credit(off,&cache,&cancelled).unwrap();assert_eq!(cache.counts().external_gpu_bytes,old+maps);}
  assert_eq!(cache.counts().external_gpu_bytes,old); // cancelled candidate alone refunded
  let mut candidate=cache.reserve_temporary_gpu(maps).unwrap();a.check_gpu_credit(off,&cache,&candidate).unwrap();
  assert!(cache.reserve_temporary_gpu(1).is_none());
  {let transfer=current.prepare_transfer(&mut candidate,next).unwrap();drop(transfer);}
  assert_eq!(current.bytes(),old);assert_eq!(candidate.bytes(),maps); // no publication/ACK, no refund
  current.prepare_transfer(&mut candidate,next).unwrap().publish();
  assert_eq!(current.bytes(),next);assert_eq!(candidate.bytes(),36);
  assert_eq!(cache.counts().external_gpu_bytes,next+36); // actual old neutral maps remain charged until their owner drops
  drop(candidate);assert_eq!(cache.counts().external_gpu_bytes,next);
  drop(cache);assert_eq!(current.bytes(),next);drop(current);
 }
}
