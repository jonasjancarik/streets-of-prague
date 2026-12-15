//! Source CAR_WEAR at the actual unmodified geometry position. The existing
//! Coupe closure is shared; no pose/buffer ABI, texture, clock or actor changes.
use anyhow::{Context,Result,ensure};
pub const WGSL:&str=include_str!("source_wear.wgsl");
// Eighteen concrete Source profile/family variants, each with the actual retained
// string plus its two cold transformed copies; adapter text is bounded below.
pub const CPU_BYTES:usize=3*(18*(WGSL.len()+include_str!("city_cars/near/impact.wgsl").len())+32*1024);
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
 replace(&mut s,"out.world=world.xyz;","out.world=world.xyz;out.wear_local=position;out.wear_original=color;")?;
 replace(&mut s,"let color=car_weather(in.color*plate_color,n);","let color=source_car_wear(car_weather(in.color*plate_color,n),in.wear_local,in.world,in.wear_original,n,1.);")?;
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
 s.push_str("\nfn source_world_color(i:Output)->vec3<f32>{let worn=source_car_wear(i.color,i.wear_local,i.world,i.wear_original,normalize(i.normal),1.);return worn;}");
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

#[cfg(test)]
mod tests {
    use glam::Vec3;
    #[test]
    fn captured_eye_roof_quad_keeps_finite_wear_normal_and_source_nonzero_path() {
        // R176 genuine Original Hatch Eye, row0/1 columns16/17, opaque roof
        // triangle9037. Actual source GLB hashes match formed-hatch.json.gz.
        // At this footprint absolute world x/z lose the subpixel differences.
        let p10=Vec3::new(-4198.08935546875,13.717233657836914,-2246.77099609375);
        let p01=Vec3::new(-4198.08935546875,13.717081069946289,-2246.77099609375);
        let p11=Vec3::new(-4198.08935546875,13.717124938964844,-2246.77099609375);
        let geometric=(p11-p01).cross(p11-p10);
        assert_eq!(geometric,Vec3::ZERO);
        assert!(!geometric.normalize().is_finite(),"old producer feeds NaN into wear/bloom");
        let fallback=Vec3::new(0.11013292,-0.86123353,0.49266884).normalize();
        let to_eye=Vec3::new(-0.74,-0.27,-0.61);
        let selected=|g:Vec3,f:Vec3|{let l=g.length_squared();let face=if l>0.&&l.is_finite(){g.normalize()}else{f};if face.dot(to_eye)<0.{-face}else{face}};
        let repaired=selected(geometric,fallback);assert!(repaired.is_finite());assert!((repaired.length()-1.).abs()<1e-6);assert!(repaired.dot(to_eye)>=0.);
        for valid in [Vec3::X,Vec3::Y*0.1,Vec3::new(1.,2.,3.)]{let face=valid.normalize();let original=if face.dot(to_eye)<0.{-face}else{face};assert_eq!(selected(valid,fallback),original,"valid Source derivative path changed");}
        for invalid in [Vec3::NAN,Vec3::splat(f32::INFINITY)]{assert_eq!(selected(invalid,fallback),repaired);}
        assert_eq!(selected(geometric,-fallback),repaired,"backface fallback orientation");
        assert!(super::WGSL.contains("var face=fallback_normal;"));
        assert!(super::WGSL.contains("if length2>0. && length2<=bitcast<f32>(0x7f7fffffu){face=normalize(geometric);}"));
    }
}
