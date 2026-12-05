//! Source CAR_WEAR at the actual unmodified geometry position. The existing
//! Coupe closure is shared; no pose/buffer ABI, texture, clock or actor changes.
use anyhow::{Context,Result,ensure};
pub const WGSL:&str=include_str!("source_wear.wgsl");
// Eighteen concrete Source profile/family variants, each with the actual retained
// string plus its two cold transformed copies; adapter text is bounded below.
pub const CPU_BYTES:usize=3*(18*WGSL.len()+16*1024);
pub(crate) const ORIGINAL_LOCATION:u32=12;
/// A custom non-traffic vertex replaces the World vertex/helper region. Its
/// actual pipelines use fs_main, so the inherited far-car entry must not remain
/// as an invalid reference to the removed car-only helper. Real World traffic
/// never calls this adapter and retains the complete Source wear closure.
pub(crate) fn remove_far_entry(s:&mut String)->Result<()> {
 let marker="@fragment fn fs_traffic(";
 ensure!(s.matches(marker).count()==1,"nontraffic actual far fragment seam");
 let start=s.find(marker).unwrap();
 let body=start+s[start..].find('{').context("nontraffic far fragment body")?;
 let end=body+s[body..].find('}').context("nontraffic far fragment end")?+1;
 ensure!(s[body..end].matches('{').count()==1&&s[body..end].contains("source_world_color(in)"),"nontraffic genuine World car fragment");
 s.replace_range(start..end,"");Ok(())
}
fn replace(s:&mut String,old:&str,new:&str)->Result<()>{ensure!(s.matches(old).count()==1,"Source car wear shader seam moved: {old}");*s=s.replacen(old,new,1);Ok(())}
pub(crate) fn hatch(code:&str)->Result<String>{
 let mut s=code.to_owned();
 crate::car_environment::output_field(&mut s,"@location(11) wear_local:vec3<f32>,@location(12) wear_original:vec3<f32>")?;
 replace(&mut s,"out.clip=camera.view_projection*world;","out.wear_local=position;out.wear_original=color;out.clip=camera.view_projection*world;")?;
 replace(&mut s,"let color=car_weather(in.color*plate_color,n);","let color=source_car_wear(car_weather(in.color*plate_color,n),in.wear_local,in.world,in.wear_original,1.);")?;
 s.push_str(WGSL);Ok(s)
}
/// World geometry remains unworn; only the genuine far-car entry supplies the
/// authenticated local/original attributes and enables the Source car closure.
pub(crate) fn far(s:&mut String)->Result<()>{
 replace(s,"struct Camera { view_projection: mat4x4<f32> }","struct Camera {view_projection:mat4x4<f32>,eye:vec4<f32>}")?;
 let start=s.find("struct Output").context("far car output")?;
 let end=start+s[start..].find("};").context("far car output end")?;
 s.insert_str(end,"@location(4) wear_local:vec3<f32>,@location(5) wear_original:vec3<f32>,");
 replace(s,"out.color = color;out.world=position;","out.color = color;out.world=position;out.wear_local=vec3(0.);out.wear_original=color;")?;
 replace(s,"traffic_out.world=world.xyz;","traffic_out.world=world.xyz;traffic_out.wear_local=position;traffic_out.wear_original=color;")?;
 // Only fs_traffic calls this closure. Ordinary world fragments retain their
 // exact colour and do not pay for per-pixel vehicle wear.
 s.push_str(WGSL);
 s.push_str("\nfn source_world_color(i:Output)->vec3<f32>{let worn=source_car_wear(i.color,i.wear_local,i.world,i.wear_original,1.);return worn;}");
 Ok(())
}

impl crate::Renderer{
 /// All required prepared consumers of this Native Source Look edit. Optional
 /// actor banks use this same immutable shader flag whenever admitted later.
 pub fn source_look_ready(&self)->bool{
  self.source_scene.as_ref().is_some_and(|s|s.profile()==crate::source_scene::SourceProfile::BaseLightingAtmosphereNoPost)
   && self.native_stone_ready() && self.native_windows_ready() && self.native_displays_ready()
   && self.native_masonry_ready() && self.native_metals_ready() && self.native_finish_ready()
   && self.native_paint_ready() && self.native_asphalt_ready() && self.standing_tree_look_ready()
   && self.car_shade_ready() && self.car_environment_status().is_some_and(|s|s.staged&&s.strips_loaded)
 }
}
