use crate::{
    source_scene::SourceProfile,
    source_shaders::{self, Family},
};
use anyhow::{Context, Result, ensure};
pub fn shader(profile: Option<SourceProfile>) -> Result<String> { shader_for_storage(profile,true) }
/// The exact6272-byte Source draw ABI is uniform-compatible on storage-less
/// GL2. Native/WebGPU keep their original storage declaration and math.
pub fn shader_for_storage(profile:Option<SourceProfile>,storage:bool)->Result<String>{
    let prefix = match profile {
        None => String::new(),
        Some(p) => {
            let code = if p == SourceProfile::BaseLightingAtmosphereNoPost {
                source_shaders::atmosphere_shader(Family::World)?
            } else {
                source_shaders::shader(Family::World)?
            };
            code[..code
                .find("struct Camera")
                .context("source stop light prefix moved")?]
                .to_owned()
        }
    };
    let mut code = include_str!("../../../../shaders/metro_markers.wgsl").to_owned();
    if !storage{
        let source="@group(1) @binding(0) var<storage,read> draw_data:DrawData;";
        ensure!(code.matches(source).count()==1,"Metro pose buffer declaration moved");
        code=code.replacen(source,"@group(1) @binding(0) var<uniform> draw_data:DrawData;",1);
    }
    let lambert = if profile.is_some() {
        "return source_lambert(c,n,w);"
    } else {
        "return c*(.48+.52*max(dot(n,normalize(vec3(-.4,.8,.3))),0.));"
    };
    let standard = if profile.is_some() {
        r#"
 let sun=light.sun.xyz;let v=normalize(camera.eye.xyz-w);let metallic=material.control.y;let d=max(abs(dpdx(view_normal)),abs(dpdy(view_normal)));let rough=min(max(material.control.x,.045)+max(max(d.x,d.y),d.z),1.);let f0=vec3(.04);let blended=mix(f0,c,metallic);let diffuse=c*(1.-metallic);
 let fab=textureSampleLevel(dfg,dfg_sampler,vec2(rough,clamp(dot(n,v),0.,1.)),0.).rg;
 let ss=source_single_scatter(fab,f0,1.);let ms=source_multi_scatter(fab,f0,1.);let radiance=light.radiance.xyz*source_cloud(w);
 return source_direct_diffuse(n,v,sun,radiance,diffuse,f0,1.)+source_direct_specular(n,sun,radiance,ggx_brdf(blended,rough,n,v,sun),source_direct_compensation(fab,blended))+source_indirect_diffuse(base_hemi(n,light.sky.xyz,light.ground.xyz),diffuse,ss,ms);
"#
    } else {
        r#"
 let sun=normalize(vec3(-.4,.8,.3));let eye=normalize(camera.eye.xyz-w);let nl=max(dot(n,sun),0.);let metallic=material.control.y;let f0=mix(vec3(.04),c,metallic);
 return c*.48+(.52*3.141592654)*((c*(1.-metallic))*(1./3.141592654)+ggx_brdf(f0,material.control.x,n,eye,sun))*nl;
"#
    };
    code = code
        .replace("LAMBERT_BODY", lambert)
        .replace("STANDARD_BODY", standard)
        .replace(
            "FOG_BODY",
            if profile == Some(SourceProfile::BaseLightingAtmosphereNoPost) {
                "return source_apply_fog(c,depth);"
            } else {
                "return c;"
            },
        );
    if profile.is_some(){code=code.replace("material.control.z);","material.control.z*select(1.,0.,light.sun.w>.5));");}
    Ok(format!("{prefix}\n{code}"))
}
