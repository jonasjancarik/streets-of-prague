//! Opt-in source variants preserve legacy vertex/material input contracts.
use anyhow::{Result, ensure};
#[derive(Clone, Copy, Debug)]
pub enum Family {
    World,
    Actor,
    Canopy,
    Tunnel,
    Hatch,
    Avatar,
    Hud,
    Output,
}
const BINDINGS: &str = r#"
struct SharedLight {sun:vec4<f32>,radiance:vec4<f32>,sky:vec4<f32>,ground:vec4<f32>,sky_ref:vec4<f32>,street_ref:vec4<f32>,cloud:vec4<f32>,control:vec4<f32>};
@group(3) @binding(0) var<uniform> light:SharedLight;
@group(3) @binding(1) var dfg:texture_2d<f32>;
@group(3) @binding(2) var dfg_sampler:sampler;
@group(3) @binding(3) var clouds:texture_2d<f32>;
@group(3) @binding(4) var cloud_sampler:sampler;
fn source_cloud(world:vec3<f32>)->f32{let uv=base_cloud_uv(world.xz,light.cloud.xy,light.cloud.w);return base_cloud_lit(textureSampleLevel(clouds,cloud_sampler,uv,0.).r,light.cloud.z);}
fn source_lambert(color:vec3<f32>,n:vec3<f32>,world:vec3<f32>)->vec3<f32>{return base_lambert(color,n,light.sun.xyz,light.radiance.xyz,base_hemi(n,light.sky.xyz,light.ground.xyz),source_cloud(world),1.);}
"#;
fn replace(s: &mut String, old: &str, new: &str) -> Result<()> {
    ensure!(
        s.matches(old).count() == 1,
        "legacy shader contract moved: {old}"
    );
    *s = s.replacen(old, new, 1);
    Ok(())
}
fn prefix(s: &str) -> String {
    format!(
        "{}\n{}\n{BINDINGS}\n{s}",
        crate::material_closure::WGSL,
        crate::light_models::WGSL
    )
}
pub fn shader(f: Family) -> Result<String> {
    let mut s = match f {
        Family::World => include_str!("../../../shaders/mesh.wgsl"),
        Family::Actor => include_str!("../../../shaders/actor.wgsl"),
        Family::Canopy => include_str!("../../../shaders/canopy.wgsl"),
        Family::Tunnel => include_str!("../../../shaders/tunnel.wgsl"),
        Family::Hatch => include_str!("../../../shaders/hatch.wgsl"),
        Family::Avatar => include_str!("../../../shaders/avatar.wgsl"),
        Family::Hud => include_str!("../../../shaders/hud.wgsl"),
        Family::Output => "",
    }
    .to_owned();
    match f {
        Family::World => {
            replace(
                &mut s,
                "@location(1) color: vec3<f32>,",
                "@location(1) color: vec3<f32>, @location(2) world:vec3<f32>,",
            )?;
            replace(
                &mut s,
                "out.color = color;",
                "out.color = color;out.world=position;",
            )?;
            s.truncate(s.find("@fragment").unwrap());
            s.push_str(r#"
@fragment fn fs_main(in:Output)->@location(0) vec4<f32>{return vec4(source_lambert(in.color,normalize(in.normal),in.world),1.);}
@fragment fn fs_double_sided(in:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return vec4(source_lambert(in.color,normalize(select(-in.normal,in.normal,front)),in.world),1.);}
"#);
        }
        Family::Actor => {
            replace(
                &mut s,
                "@location(1) color:vec3<f32>",
                "@location(1) color:vec3<f32>,@location(2) world:vec3<f32>",
            )?;
            replace(
                &mut s,
                "n=(actor.model*vec4(normalize(vat(normal_frames,vertex)),0.)).xyz;",
                "n=base_transform_normal(actor.model,normalize(vat(normal_frames,vertex)));",
            )?;
            replace(
                &mut s,
                "n=(model*vec4(normal,0.)).xyz;",
                "n=base_transform_normal(actor.model,(skin*vec4(normal,0.)).xyz);",
            )?;
            replace(
                &mut s,
                "out.color=color;return out;",
                "out.color=color;out.world=p.xyz;return out;",
            )?;
            s.truncate(s.find("@fragment").unwrap());
            s.push_str("@fragment fn fs_main(in:Output)->@location(0) vec4<f32>{return vec4(source_lambert(in.color,normalize(in.normal),in.world),1.);}");
        }
        Family::Canopy => {
            replace(
                &mut s,
                "@location(1) color:vec3<f32>,",
                "@location(1) color:vec3<f32>,@location(2) world:vec3<f32>,",
            )?;
            replace(
                &mut s,
                "out.clip=camera.view_projection*canopy.model*vec4(position,1.);",
                "let world=canopy.model*vec4(position,1.);out.clip=camera.view_projection*world;",
            )?;
            replace(
                &mut s,
                "out.color=color;",
                "out.color=color;out.world=world.xyz;",
            )?;
            s.truncate(s.find("@fragment").unwrap());
            s.push_str(r#"
@fragment fn fs_wing(in:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{return vec4(source_lambert(in.color,normalize(select(-in.normal,in.normal,front)),in.world),1.);}
@fragment fn fs_cords(in:Output)->@location(0) vec4<f32>{return vec4(in.color,1.);}
"#);
        }
        Family::Tunnel => {}
        Family::Hatch => {
            let begin = s.find("fn light(").unwrap();
            let end = s.find("@fragment").unwrap();
            s.replace_range(begin..end,r#"
fn lighting(in:Output,front:bool,plate_color:vec3<f32>,coat:f32)->vec3<f32>{
 let color=in.color*plate_color;let n=normalize(select(-in.normal,in.normal,front));let v=normalize(camera.eye.xyz-in.world);let cloud=source_cloud(in.world);
 return base_lambert(color,n,light.sun.xyz,light.radiance.xyz,base_hemi(n,light.sky.xyz,light.ground.xyz),cloud,1.)+base_phong_specular(n,v,light.sun.xyz,light.radiance.xyz,vec3(.22*coat),45.,cloud)+color*max(in.lit,0.)*1.6;
}
"#);
            s = s.replace("vec4(light(in,", "vec4(lighting(in,");
        }
        Family::Avatar => {
            let begin = s.find("fn standard_light(").unwrap();
            let end = s.find("@fragment fn fs_body").unwrap();
            s.replace_range(begin..end,r#"
fn standard_light(color:vec3<f32>,n:vec3<f32>,world:vec3<f32>,rough:f32)->vec3<f32>{
 let sun=light.sun.xyz;let v=normalize(camera.eye.xyz-world);let metallic=material.flags.w;let f0=vec3(.04);let blended=mix(f0,color,metallic);let diffuse=color*(1.-metallic);
 let fab=textureSampleLevel(dfg,dfg_sampler,vec2(rough,clamp(dot(n,v),0.,1.)),0.).rg;
 let ss=source_single_scatter(fab,f0,1.);let ms=source_multi_scatter(fab,f0,1.);let radiance=light.radiance.xyz*source_cloud(world);
 return source_direct_diffuse(n,v,sun,radiance,diffuse,f0,1.)+source_direct_specular(n,sun,radiance,ggx_brdf(blended,rough,n,v,sun),source_direct_compensation(fab,blended))+source_indirect_diffuse(base_hemi(n,light.sky.xyz,light.ground.xyz),diffuse,ss,ms);
}
"#);
            s.truncate(s.find("@fragment fn fs_phone").unwrap());
            s.push_str("@fragment fn fs_phone(in:Output)->@location(0) vec4<f32>{return vec4(source_lambert(material.base.rgb,normalize(in.normal),in.world),1.);}");
        }
        Family::Hud => {
            replace(
                &mut s,
                "vec4(in.color,1.)",
                "vec4(source_srgb_encode(in.color),1.)",
            )?;
            return Ok(format!("{}\n{s}", crate::grade::WGSL));
        }
        Family::Output => {
            return Ok(format!(
                "{}\n{}",
                crate::grade::WGSL,
                r#"
struct Grade {control:vec4<f32>,shadow:vec4<f32>,light:vec4<f32>};
@group(0) @binding(0) var scene:texture_2d<f32>;
@group(0) @binding(1) var<uniform> grade:Grade;
@vertex fn vs_main(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32>{let x=f32((i<<1u)&2u);let y=f32(i&2u);return vec4(x*2.-1.,y*2.-1.,0.,1.);}
@fragment fn fs_main(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32>{return source_render_output(textureLoad(scene,vec2<i32>(p.xy),0),grade.control.x,grade.shadow.xyz,grade.light.xyz,grade.shadow.w,grade.light.w,grade.control.y>.5);}
"#
            ));
        }
    }
    Ok(prefix(&s))
}
#[cfg(test)]
mod tests {
    #[test]
    fn every_coherent_family_shader_validates_without_gpu() {
        for family in [
            super::Family::World,
            super::Family::Actor,
            super::Family::Canopy,
            super::Family::Tunnel,
            super::Family::Hatch,
            super::Family::Avatar,
            super::Family::Hud,
            super::Family::Output,
        ] {
            let source = super::shader(family).unwrap();
            let module = wgpu::naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|e| panic!("{family:?}: {}", e.emit_to_string(&source)));
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::empty(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{family:?}: {e:?}"));
        }
    }
}
