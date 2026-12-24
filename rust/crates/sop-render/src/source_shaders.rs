//! Opt-in source variants preserve legacy vertex/material input contracts.
use anyhow::{Context, Result, ensure};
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
    Dome,
}
// Locations0..3 are the shared World/fog result;4/5 carry the genuine
// far-car wear attributes. Derived World materials reserve their one extra at6.
pub(crate) fn require_world_extension(device:&wgpu::Device)->Result<()> {
    ensure!(device.limits().max_inter_stage_shader_variables>=7,"actual World/fog/wear/material seven-slot varying layout");Ok(())
}
const BINDINGS: &str = r#"
struct SharedLight {sun:vec4<f32>,radiance:vec4<f32>,sky:vec4<f32>,ground:vec4<f32>,sky_ref:vec4<f32>,street_ref:vec4<f32>,cloud:vec4<f32>,control:vec4<f32>};
@group(3) @binding(0) var<uniform> light:SharedLight;
@group(3) @binding(1) var dfg:texture_2d<f32>;
@group(3) @binding(2) var dfg_sampler:sampler;
@group(3) @binding(3) var clouds:texture_2d<f32>;
@group(3) @binding(4) var cloud_sampler:sampler;
fn source_look_enabled()->bool{return light.sun.w<.5;}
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
/// Added after atmosphere composition. The panes receive sky, sun and lamps
/// without becoming opaque sun receivers or writing depth.
pub(crate) fn station_glass(mut s:String, atmosphere:bool)->String{
    s.push_str(r#"
@fragment fn fs_station(in:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{
 let n=normalize(select(-in.normal,in.normal,front));
 let v=normalize(camera.eye.xyz-in.world);
 let cloud=source_cloud(in.world);
 let diffuse=base_lambert(in.color,n,light.sun.xyz,light.radiance.xyz,base_hemi(n,light.sky.xyz,light.ground.xyz),cloud,1.);
 let spec=base_phong_specular(n,v,light.sun.xyz,light.radiance.xyz,vec3(.7758222,.8962694,.9046612),85.,cloud);
"#);
    s.push_str(if atmosphere{
        "if(source_cut_hidden(in.world)){discard;} return source_apply_fog(vec4(diffuse+spec+in.color*source_lamp_light(in.world,n,false),.18),in.view_depth);}"
    }else{"return vec4(diffuse+spec,.18);}"});
    s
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
        Family::Dome => anyhow::bail!("dome only belongs to the coherent atmosphere profile"),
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
@fragment fn fs_traffic(in:Output)->@location(0) vec4<f32>{return vec4(source_lambert(source_world_color(in),normalize(in.normal),in.world),1.);}
"#);
            let fragment = s.find("@fragment").context("world fragment moved")?;
            s.insert_str(fragment, crate::city_cars::VERTEX_WGSL);
            crate::source_wear::far(&mut s)?;
            let helper=s.split_off(s.find(crate::source_wear::WGSL).context("far Source wear helper")?);
            let fragment=s.find("@fragment").context("far Source wear fragment")?;
            s.insert_str(fragment,&helper);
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
                "vec4(in.color.rgb,alpha)",
                "vec4(source_srgb_encode(in.color.rgb),alpha)",
            )?;
            return Ok(format!("{}\n{s}", crate::grade::WGSL));
        }
        Family::Output => {
            return Ok(format!(
                "{}\n{}\n{}",
                crate::grade::WGSL,
                r#"
struct Grade {control:vec4<f32>,shadow:vec4<f32>,light:vec4<f32>};
@group(0) @binding(0) var scene:texture_2d<f32>;
@group(0) @binding(1) var<uniform> grade:Grade;
@vertex fn vs_main(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32>{let x=f32((i<<1u)&2u);let y=f32(i&2u);return vec4(x*2.-1.,y*2.-1.,0.,1.);}
@fragment fn fs_fade()->@location(0) vec4<f32>{return vec4(0.,0.,0.,grade.control.z);}
@fragment fn fs_main(@builtin(position) p:vec4<f32>)->@location(0) vec4<f32>{return source_render_output(textureLoad(scene,vec2<i32>(p.xy),0),grade.control.x,grade.shadow.xyz,grade.light.xyz,grade.shadow.w,grade.light.w,grade.control.y>.5);}
"#,OUTPUT_SCALE_WGSL
            ));
        }
        Family::Dome => unreachable!(),
    }
    Ok(prefix(&s))
}
// Both weather effects use the same exposure and fog mapping in
// src/webgpu/glows.ts. Share it across the storage and vertex variants.
pub(crate) fn weather_billboard(body: &str) -> Result<String> {
    let source = atmosphere_shader(Family::World)?;
    let end = source.find("@vertex fn vs_main").context("weather Source prefix")?;
    let grade = include_str!("weather_effect.wgsl");
    ensure!(
        source.len() + grade.len() + body.len() + 2 < 64 * 1024,
        "weather billboard shader assembly guard"
    );
    Ok(format!("{}\n{grade}\n{body}", &source[..end]))
}

const ATMOSPHERE_BINDINGS: &str = r#"
struct SharedAtmosphere {
 zenith:vec4<f32>,horizon:vec4<f32>,lit:vec4<f32>,base:vec4<f32>,disc:vec4<f32>,glow:vec4<f32>,dusk:vec4<f32>,
 sun:vec4<f32>,shade:vec4<f32>,air:vec4<f32>,fog_color:vec4<f32>,fog_control:vec4<f32>,
 inverse_projection:mat4x4<f32>,rotation:array<vec4<f32>,3>,
};
@group(3) @binding(5) var<uniform> source_atmosphere:SharedAtmosphere;
@group(3) @binding(6) var cloud_bank:texture_2d<f32>;
@group(3) @binding(7) var source_noise:texture_2d<f32>;
// Atmosphere304 ABI: only these audited colour alpha lanes carry presentation
// CUT/DIG. All colour/fog/dome consumers continue reading their original RGB.
fn source_cutaway()->vec4<f32>{return vec4(source_atmosphere.zenith.w,source_atmosphere.horizon.w,source_atmosphere.lit.w,source_atmosphere.base.w);}
fn source_dig()->vec4<f32>{return vec4(source_atmosphere.disc.w,source_atmosphere.glow.w,source_atmosphere.dusk.w,source_atmosphere.fog_color.w);}
fn source_cut_hidden(world:vec3<f32>)->bool{let c=source_cutaway();return c.w>0.&&world.y>c.y&&distance(world.xz,c.xz)<c.w;}
fn source_apply_fog(rgba:vec4<f32>,depth:f32)->vec4<f32>{
 // Actual disabled sentinel is admitted only below the validated camera far.
 // Do not evaluate equal-edge smoothstep and do not invent an epsilon edge.
 if source_atmosphere.fog_control.z<0.5 {return rgba;}
 return vec4(mix(rgba.rgb,source_atmosphere.fog_color.rgb,smoothstep(source_atmosphere.fog_control.x,source_atmosphere.fog_control.y,depth)),rgba.a);
}
"#;
/// Same Source fog block for effects with no lighting/material/image input.
pub(crate) fn fog_bindings() -> String {
    ATMOSPHERE_BINDINGS
        .replace("@group(3) @binding(6) var cloud_bank:texture_2d<f32>;", "")
        .replace("@group(3) @binding(7) var source_noise:texture_2d<f32>;", "")
}
/// Coherent atmosphere variants only; the baseline shader function is unchanged.
pub fn atmosphere_shader(f: Family) -> Result<String> {
    if matches!(f, Family::Dome) {
        return Ok(prefix(&format!(
            "{ATMOSPHERE_BINDINGS}\n{}\n{}\n{}\n{}",
            crate::sky_textures::WGSL,
            crate::sky_composition::WGSL,
            crate::hero_sky::SAMPLING,
            include_str!("../../../shaders/source_dome.wgsl")
        )));
    }
    let mut s = shader(f)?;
    if matches!(f, Family::Hud | Family::Output) {
        return Ok(s);
    }
    let location = match f {
        Family::World | Family::Actor | Family::Canopy => 3,
        Family::Tunnel => 1,
        Family::Hatch => 6,
        Family::Avatar => 5,
        _ => anyhow::bail!("source family has no qualified atmosphere fog policy"),
    };
    let start = s
        .find("struct Output")
        .context("source family Output moved")?;
    let end = start
        + s[start..]
            .find("};")
            .context("source family Output end moved")?;
    let comma = if s[..end].trim_end().ends_with(',') {
        ""
    } else {
        ","
    };
    s.insert_str(
        end,
        &format!("{comma}@location({location}) view_depth:f32,"),
    );
    if matches!(f, Family::Avatar) {
        for color in ["vec4(in.color,in.alpha)", "vec4(1.)"] {
            let old = format!(
                "return Output(camera.view_projection*world,world.xyz,normal,{color},in.uv,world_to_view_normal(normal,camera.view_projection));"
            );
            let new = format!(
                "let clip=camera.view_projection*world;return Output(clip,world.xyz,normal,{color},in.uv,world_to_view_normal(normal,camera.view_projection),clip.w);"
            );
            replace(&mut s, &old, &new)?;
        }
    } else {
        replace(
            &mut s,
            "return out;",
            "out.view_depth=out.clip.w;return out;",
        )?;
        if matches!(f, Family::World) {
            replace(
                &mut s,
                "return traffic_out;",
                "traffic_out.view_depth=traffic_out.clip.w;return traffic_out;",
            )?;
        }
    }
    let mut index = s.find("@fragment").context("source fragment entry moved")?;
    let mut count = 0;
    while let Some(found) = s[index..].find("return ") {
        let begin = index + found + 7;
        let end = begin
            + s[begin..]
                .find(';')
                .context("source fragment return moved")?;
        let expr = s[begin..end].to_owned();
        let wrapped = format!("source_apply_fog({expr},in.view_depth)");
        s.replace_range(begin..end, &wrapped);
        index = begin + wrapped.len() + 1;
        count += 1;
    }
    let expected = if matches!(f,Family::World){3}else if matches!(f,Family::Canopy|Family::Hatch|Family::Avatar){2}else{1};
    ensure!(count == expected, "source fragment fog membership changed");
    if matches!(f,Family::World){
        replace(&mut s,"@fragment fn fs_main(in:Output)->@location(0) vec4<f32>{", "@fragment fn fs_main(in:Output)->@location(0) vec4<f32>{if(source_cut_hidden(in.world)){discard;}")?;
        replace(&mut s,"@fragment fn fs_double_sided(in:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{", "@fragment fn fs_double_sided(in:Output,@builtin(front_facing) front:bool)->@location(0) vec4<f32>{if(source_cut_hidden(in.world)){discard;}")?;
    }
    let lamp=crate::street_lamps::WGSL;
    let sun=crate::sun_shadows::WGSL;
    s=s.replace("return base_lambert(color,n,light.sun.xyz,light.radiance.xyz,base_hemi(n,light.sky.xyz,light.ground.xyz),source_cloud(world),1.);","return base_lambert(color,n,light.sun.xyz,light.radiance.xyz,base_hemi(n,light.sky.xyz,light.ground.xyz),source_cloud(world),1.)+color*source_lamp_light(world,n,false);");
    s=s.replace("+color*max(in.lit,0.)*1.6;","+color*max(in.lit,0.)*1.6+color*source_lamp_light(in.world,n,false);");
    s=s.replace("source_indirect_diffuse(base_hemi(n,light.sky.xyz,light.ground.xyz),diffuse,ss,ms);","source_indirect_diffuse(base_hemi(n,light.sky.xyz,light.ground.xyz),diffuse,ss,ms)+diffuse*source_lamp_light(world,n,false);");
    s=s.replace("let cloud=source_cloud(in.world);","let cloud=source_cloud(in.world)*source_sun_visibility(in.world,n);");
    s=s.replace("light.radiance.xyz*source_cloud(world)","light.radiance.xyz*source_cloud(world)*source_sun_visibility(world,n)");
    s=s.replace("source_cloud(world),1.)", "source_cloud(world)*source_sun_visibility(world,n),1.)");
    Ok(format!("{ATMOSPHERE_BINDINGS}\n{lamp}\n{sun}\n{s}"))
}
/// CarPool pages and rail vehicles use the same direct light for the
/// Lambert and Phong terms. A separate tram pane does not inherit the
/// shell's receiveShadow, whereas both StreetVehicleMesh groups do.
pub(crate) fn vehicle_atmosphere() -> Result<String> {
    let mut source = atmosphere_shader(Family::World)?;
    let at = source.find("@vertex fn vs_main").context("vehicle lighting seam")?;
    source.insert_str(at, r#"
struct VehicleLight { diffuse: vec3<f32>, lamps: vec3<f32>, direct: f32 };
fn vehicle_light(c:vec3<f32>,n:vec3<f32>,w:vec3<f32>,receiver:bool,lamp_lit:bool)->VehicleLight {
    var direct=source_cloud(w);
    if receiver {direct*=source_sun_visibility(w,n);}
    var lamps=vec3(0.);
    if lamp_lit {lamps=source_lamp_base(w,n,true,false);}
    let hemi=base_hemi(n,light.sky.xyz,light.ground.xyz);
    let diffuse=base_lambert(c,n,light.sun.xyz,light.radiance.xyz,hemi,direct,1.)+c*source_lamp_diffuse(lamps,n);
    return VehicleLight(diffuse,lamps,direct);
}
"#);
    Ok(source)
}

/// Exact clamp-to-edge linear compositing of the finished UNORM world canvas.
/// No additional OETF/grade, sampler or bind-group slot is introduced.
pub const OUTPUT_SCALE_WGSL:&str=r#"
struct SourcePresentVertex{@builtin(position) position:vec4<f32>,@location(0) uv:vec2<f32>};
@vertex fn vs_present(@builtin(vertex_index) i:u32)->SourcePresentVertex{let x=f32((i<<1u)&2u);let y=f32(i&2u);var o:SourcePresentVertex;o.position=vec4(x*2.-1.,y*2.-1.,0.,1.);o.uv=vec2(x,1.-y);return o;}
@fragment fn fs_present(in:SourcePresentVertex)->@location(0) vec4<f32>{
 let dims=vec2<i32>(textureDimensions(scene));let at=in.uv*vec2<f32>(dims)-.5;let lo=vec2<i32>(floor(at));let w=fract(at);let hi=dims-vec2<i32>(1);
 let a=textureLoad(scene,clamp(lo,vec2<i32>(0),hi),0);let b=textureLoad(scene,clamp(lo+vec2(1,0),vec2<i32>(0),hi),0);
 let c=textureLoad(scene,clamp(lo+vec2(0,1),vec2<i32>(0),hi),0);let d=textureLoad(scene,clamp(lo+vec2(1,1),vec2<i32>(0),hi),0);
 return mix(mix(a,b,w.x),mix(c,d,w.x),w.y);
}
"#;

#[cfg(test)]
mod tests {
    #[test]
    fn every_coherent_family_shader_validates_without_gpu() {
        // Actual installed families, the pinned GLES writer and each selected
        // entry's transitive image/sampler mapping. This is the existing coherent
        // validator, not a second runtime parser or a synthetic shader corpus.
        fn portable(source:&str)->Result<(),String>{
            use wgpu::naga::{self,back::glsl};
            let limits=wgpu::Limits::downlevel_webgl2_defaults();
            let mosaic=source.contains("@fragment fn fs_tram_mosaic(");
            if mosaic{
                let full=crate::shared_atmosphere::layout_entries_portable();
                let reduced=crate::shared_atmosphere::tram_layout_entries_portable();
                assert_eq!(reduced.len(),19);
                assert!(!reduced.iter().any(|e|e.binding==6));
                for entry in &reduced{assert_eq!(Some(entry),full.iter().find(|e|e.binding==entry.binding));}
                let camera=crate::camera_layout_entries();let material=crate::native_pavement::layout_entries();let mask=crate::static_tram::layout_entries();
                crate::shadow_quality::portable::layout_limits(&limits,&[&camera,&material,&mask,&reduced]).map_err(|e|format!("actual mosaic bound layouts: {e:#}"))?;
                assert!(crate::shadow_quality::portable::layout_limits(&limits,&[&camera,&material,&mask,&full]).is_err(),"the original17 bound images must still refuse");
            }
            let noise=source.matches("textureSampleLevel(source_noise,asphalt_noise_sampler,").count();
            let source=crate::shadow_quality::portable::adapt_source(source.into(),&limits).map_err(|e|format!("GLES resource preflight: {e:#}"))?;
            if mosaic{assert!(!source.contains("cloud_bank"));}
            if noise>0{
                assert!(!source.contains("textureSampleLevel(source_noise,asphalt_noise_sampler,"));
                assert!(source.matches("textureSampleLevel(source_noise,cloud_sampler,").count()>=noise);
                // Same one-level explicit-LOD0 SourceNoise rules. The gritty
                // image and its authored mip filtering remain a different owner.
                let cloud=crate::shared_lighting::sampler(true);let original=crate::sky_textures::noise_sampler_descriptor();
                assert_eq!(cloud.address_mode_u,original.address_mode_u);assert_eq!(cloud.address_mode_v,original.address_mode_v);
                assert_eq!(cloud.mag_filter,original.mag_filter);assert_eq!(cloud.min_filter,original.min_filter);
                assert_eq!(cloud.anisotropy_clamp,1);assert_eq!(original.anisotropy_clamp,1);
                assert_eq!(cloud.lod_min_clamp,0.);assert_eq!(cloud.lod_max_clamp,0.);
                assert_eq!(crate::sky_textures::NOISE_R8.len(),256*256);
            }
            let module=naga::front::wgsl::parse_str(&source).map_err(|e|e.emit_to_string(&source))?;
            let caps=if source.contains("texture_cube_array"){naga::valid::Capabilities::CUBE_ARRAY_TEXTURES}else{naga::valid::Capabilities::empty()};
            let info=naga::valid::Validator::new(naga::valid::ValidationFlags::all(),caps).validate(&module).map_err(|e|format!("GLES adapted WGSL: {e:?}"))?;
            if source.contains("@interpolate(flat) source_ground:u32"){
                let output=module.types.iter().find(|(_,ty)|ty.name.as_deref()==Some("Output")).map(|(_,ty)|ty).ok_or("actual tram Output absent")?;
                let naga::TypeInner::Struct{members,..}=&output.inner else{return Err("actual tram Output is not a struct".into());};
                let field=members.iter().find(|m|m.name.as_deref()==Some("source_ground")).ok_or("actual ground discriminator absent")?;
                if !matches!(field.binding,Some(naga::Binding::Location{location:7,interpolation:Some(naga::Interpolation::Flat),..}))||!matches!(module.types[field.ty].inner,naga::TypeInner::Scalar(naga::Scalar{kind:naga::ScalarKind::Uint,width:4})){return Err("actual Source ground discriminator must remain flat u32 at7".into());}
                let users=members.iter().filter(|m|matches!(m.binding,Some(naga::Binding::Location{..}))).count();
                if users!=8||users+2>16{return Err(format!("actual tram varying envelope {users}+Position/FrontFacing exceeds admitted16"));}
            }
            for soft in [0.,1.]{
                let mut constants=naga::back::PipelineConstants::default();
                if module.overrides.iter().any(|(_,v)|v.name.as_deref()==Some(crate::shadow_quality::FILTER_OVERRIDE)){constants.insert(crate::shadow_quality::FILTER_OVERRIDE.into(),soft);}
                let mut combined=std::collections::BTreeSet::new();
                for entry in &module.entry_points{
                    let(active,active_info)=naga::back::pipeline_constants::process_overrides(&module,&info,Some((entry.stage,&entry.name)),&constants).map_err(|e|format!("GLES {:?}/{} soft={soft} specialization: {e:?}",entry.stage,entry.name))?;
                    let mut output=String::new();
                    let options=glsl::Options{version:if source.contains("texture_cube_array"){glsl::Version::Desktop(430)}else{glsl::Version::Embedded{version:310,is_webgl:false}},..Default::default()};
                    let pipeline=glsl::PipelineOptions{shader_stage:entry.stage,entry_point:entry.name.clone(),multiview:None};
                    let reflection=glsl::Writer::new(&mut output,&active,&active_info,&options,&pipeline,Default::default()).map_err(|e|format!("GLES {:?}/{} soft={soft} setup: {e:?}",entry.stage,entry.name))?.write().map_err(|e|format!("GLES {:?}/{} soft={soft} write: {e:?}",entry.stage,entry.name))?;
                    if entry.stage==naga::ShaderStage::Vertex&&matches!(entry.name.as_str(),"vs_static_tram"|"vs_deck_paint")&&(!output.contains("gl_InstanceID")||!output.contains("naga_vs_first_instance")){return Err(format!("GLES {} lost actual Source level first_instance transport",entry.name));}
                    let binding=|h:naga::Handle<naga::GlobalVariable>|active.global_variables[h].binding.as_ref().map(|b|(b.group,b.binding)).expect("bound actual GLES image");
                    for(name,mapping)in &reflection.texture_mapping{
                        let key=binding(mapping.texture);
                        if key==(3,19){
                            if mapping.sampler.is_some()||!output.contains(&format!("sampler2D {name};"))||!output.contains(&format!("texelFetch({name},")){return Err(format!("GLES {:?}/{} soft={soft} raw sun alias lost exact fetch semantics",entry.stage,entry.name));}
                        }
                        if key==(3,13)&&mapping.sampler.is_some()&&!output.contains(&format!("sampler2DShadow {name};")){return Err(format!("GLES {:?}/{} original comparison sampler changed",entry.stage,entry.name));}
                        combined.insert((key,mapping.sampler.map(binding)));
                    }
                    if reflection.texture_mapping.len()>16{return Err(format!("GLES {:?}/{} soft={soft} image/sampler unit count {} exceeds16",entry.stage,entry.name,reflection.texture_mapping.len()));}
                }
                if combined.len()>16{return Err(format!("GLES soft={soft} complete entry union {} exceeds16",combined.len()));}
            }
            Ok(())
        }
        fn placed(source:&str)->Result<(),String>{
            use wgpu::naga;
            let source=crate::eye_relative::place(source.into());
            if source.contains("struct Camera")&&source.contains("eye:vec4<f32>")&&source.contains("camera.view_projection*world"){return Err("a plain camera product is left".into());}
            let module=naga::front::wgsl::parse_str(&source).map_err(|e|format!("by way of the eye: {}",e.emit_to_string(&source)))?;
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(),naga::valid::Capabilities::all()).validate(&module).map_err(|e|format!("by way of the eye: {e:?}"))?;
            Ok(())
        }
        fn validate(source:&str)->Result<(),String>{
            placed(source)?;
            portable(source)?;
            #[cfg(not(target_arch="wasm32"))]
            let source=crate::car_probe::installed_shader(source.into()).map_err(|e|format!("Native probe creation adapter: {e:#}"))?;
            #[cfg(not(target_arch="wasm32"))]
            let source=source.as_ref();
            #[cfg(not(target_arch="wasm32"))]
            if source.contains("BEGIN_NATIVE_CAR_PROBE"){portable(source)?;}
            let module=wgpu::naga::front::wgsl::parse_str(source).map_err(|e|e.emit_to_string(source))?;
            let caps=if source.contains("BEGIN_NATIVE_CAR_PROBE"){wgpu::naga::valid::Capabilities::CUBE_ARRAY_TEXTURES}else{wgpu::naga::valid::Capabilities::empty()};
            let info=wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(),caps).validate(&module).map_err(|e|format!("{e:?}"))?;
            #[cfg(not(target_arch="wasm32"))]
            if source.contains("override SOURCE_SUN_SOFT_FILTER:"){
                let again=crate::shadow_quality::declare(source.into(),false).map_err(|error|format!("Native filter repeated creation: {error:#}"))?;
                if again.as_ref()!=source{return Err("Native filter creation duplicated or changed an installed declaration".into());}
                for soft in [0.,1.]{
                    let mut constants=wgpu::naga::back::PipelineConstants::default();constants.insert(crate::shadow_quality::FILTER_OVERRIDE.into(),soft);
                    for entry in &module.entry_points{
                        let (specialized,_)=wgpu::naga::back::pipeline_constants::process_overrides(&module,&info,Some((entry.stage,&entry.name)),&constants).map_err(|error|format!("{:?}/{} soft={soft} specialization: {error:?}",entry.stage,entry.name))?;
                        // Pinned Naga30 restores its override metadata arena
                        // after resolving uses (pipeline_constants.rs:280).
                        // Prove actual expressions are constants, not that this
                        // retained metadata arena happens to be empty.
                        let runtime=|arena:&wgpu::naga::Arena<wgpu::naga::Expression>|arena.iter().any(|(_,e)|matches!(e,wgpu::naga::Expression::Override(_)));
                        if runtime(&specialized.global_expressions)||specialized.functions.iter().any(|(_,f)|runtime(&f.expressions))||specialized.entry_points.iter().any(|e|runtime(&e.function.expressions)){return Err(format!("{} soft={soft} retained an unresolved override expression",entry.name));}
                        for(_,constant)in specialized.constants.iter().filter(|(_,c)|c.name.as_deref()==Some(crate::shadow_quality::FILTER_OVERRIDE)){
                            if !matches!(specialized.global_expressions[constant.init],wgpu::naga::Expression::Literal(wgpu::naga::Literal::Bool(on)) if on==(soft!=0.)){return Err(format!("{} soft={soft} filter constant did not specialize to its requested boolean",entry.name));}
                        }
                        for(_,metadata)in specialized.overrides.iter().filter(|(_,o)|o.name.as_deref()==Some(crate::shadow_quality::FILTER_OVERRIDE)){
                            if !metadata.init.is_some_and(|init|matches!(specialized.global_expressions[init],wgpu::naga::Expression::Literal(wgpu::naga::Literal::Bool(on)) if on==(soft!=0.))){return Err(format!("{} soft={soft} retained metadata has the wrong resolved value",entry.name));}
                        }
                        wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(),caps).validate_resolved_overrides(&specialized).map_err(|error|format!("{} soft={soft} specialized: {error:?}",entry.name))?;
                    }
                }
            }
            // Count the actual active globals of EACH entry; declaring an unused
            // helper does not consume that entry's texture/sampler budget.
            for(i,entry)in module.entry_points.iter().enumerate(){
                let active=info.get_entry_point(i);let(mut images,mut samplers)=(0,0);
                for(handle,g)in module.global_variables.iter(){if active[handle].is_empty(){continue;}match module.types[g.ty].inner{wgpu::naga::TypeInner::Image{..}=>images+=1,wgpu::naga::TypeInner::Sampler{..}=>samplers+=1,_=>{}}}
                if images>16||samplers>16{return Err(format!("{:?}/{} actual Native image/sampler union {images}/{samplers} exceeds16",entry.stage,entry.name));}
            }
            Ok(())
        }
        // One coherent run reports every actual family failure, rather than
        // concealing later failures behind the first parser/validator panic.
        let mut errors=Vec::<String>::new();
        for base in [super::shader(super::Family::World),super::atmosphere_shader(super::Family::World)] {
            let far=crate::city_cars::impacts::shader(base.unwrap()).unwrap();
            validate(&far).unwrap();
            assert!(far.contains("in.normal=select(-vertex.normal,vertex.normal,front)"));
            assert!(far.contains("let highlight=car_highlight(c,n,v,1.,cloud);"));
            #[cfg(not(target_arch="wasm32"))]
            {
                let probe=crate::car_probe::installed_shader(far.as_str().into()).unwrap();
                assert!(probe.contains("car_coat(c,n,v,lamps,f32(in.car_area),in.world)"));
            }
            portable(&far).unwrap();
            assert!(far.contains("p+=movement;n=dent_normal(position,normal,index)"));
            assert!(far.contains("impact_finish(i.color,i.wear_local,i.impact,true)"));
            assert!(far.contains("car_weather(select(hit.rgb,vec3(.05,.05,.055),i.lamp< -.5),normalize(i.normal))"));
        }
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
            if matches!(family,super::Family::World){
                for (s,atmosphere) in [(super::shader(family),false),(super::atmosphere_shader(family),true)]{
                    let shader=super::station_glass(s.unwrap(),atmosphere);
                    validate(&shader).unwrap();
                    validate(&crate::city_cars::impacts::shader(shader).unwrap()).unwrap();
                }
            }
            match super::shader(family){Ok(source)=>{if let Err(error)=validate(&source){errors.push(format!("{family:?}: {error}"));}},Err(error)=>errors.push(format!("{family:?}: {error:#}"))}
        }
        for family in [
            super::Family::World,
            super::Family::Actor,
            super::Family::Canopy,
            super::Family::Tunnel,
            super::Family::Hatch,
            super::Family::Avatar,
            super::Family::Dome,
            super::Family::Hud,
            super::Family::Output,
        ] {
            let source=match super::atmosphere_shader(family){Ok(source)=>source,Err(error)=>{errors.push(format!("atmosphere {family:?}: {error:#}"));continue;}};
            for soft in [false,true] {
                match crate::shadow_quality::adapt(source.clone().into(),soft){
                    Ok(installed)=>{if let Err(error)=validate(&installed){errors.push(format!("Source {family:?} soft={soft}: {error}"));}
                        assert!(installed.contains(if soft{"override SOURCE_SUN_SOFT_FILTER:bool=true;"}else{"override SOURCE_SUN_SOFT_FILTER:bool=false;"}));},
                    Err(error)=>errors.push(format!("Source {family:?} soft={soft}: {error:#}")),
                }
            }
            if let Err(error)=validate(&source){errors.push(format!("atmosphere {family:?}: {error}"));}
            if matches!(family, super::Family::Hud | super::Family::Output) {
                assert_eq!(source, super::shader(family).unwrap());
            } else if !matches!(family, super::Family::Dome) {
                assert!(source.contains("view_depth"));
                assert!(source.contains("source_apply_fog("));
                assert!(!super::shader(family).unwrap().contains("source_atmosphere"));
            }
        }
        // Same installed facade/landmark/formed families, no fake header or
        // geometry fixture. This covers the actual fragment-position declarations.
        for (family,source) in [
            ("Stone",Ok(crate::native_stone::sun_shader())),
            ("Display",Ok(crate::native_display::sun_shader())),
            ("Windows",Ok(crate::native_windows::sun_shader())),
            ("RoofClutter",crate::native_windows::roof_shader()),
            ("Masonry",Ok(crate::native_masonry::shader())),
            ("Metals",Ok(crate::native_metals::shader())),
            ("Paint",Ok(crate::native_paint::shader())),
            ("Finish",Ok(crate::native_finish::shader())),
            ("ShopSigns",Ok(crate::native_shop_signs::shader())),
            ("Asphalt",crate::native_asphalt::shader()),
            ("StreetIronwork",crate::street_ironwork::shader()),
            ("CastleHorizon",Ok(crate::castle_horizon::WGSL.to_owned())),
            ("LandUse",crate::land_use::shader()),
            ("StaticTram",crate::static_tram::shader(false)),
            ("TramPavement",crate::static_tram::shader(true)),
            ("CharlesArches",crate::charles_arches::shader()),
            ("RoadSigns",crate::road_signs::shader()),
            ("CharlesStatues",crate::charles_statues::shader()),
            ("NearCars",crate::near_city_cars::shader(Some(crate::source_scene::SourceProfile::BaseLightingAtmosphereNoPost))),
            ("Coupe",crate::formed_coupe::shader(crate::source_scene::SourceProfile::BaseLightingAtmosphereNoPost)),
            ("Sedan",Ok(crate::formed_sedan::shader(crate::source_scene::SourceProfile::BaseLightingAtmosphereNoPost))),
            ("TramService",crate::tram_service::shader()),
            ("Funicular",crate::funicular::shader()),
            ("Bus",crate::bus_service::shader()),
            ("Heavy",crate::heavy_road::shader()),
            ("Medical",crate::ambulance_service::shader()),
            ("Fire",crate::fire_service::shader()),
            ("StandingFineLeaves",crate::standing_trees::shader()),
            ("RainSnowStorage",crate::precipitation::seed_shader(false)),
            ("RainSnowVertex",crate::precipitation::seed_shader(true)),
            ("SimplePeople",crate::simple_people::shader(Some(crate::source_scene::SourceProfile::BaseLightingAtmosphereNoPost))),
            ("SimplePeopleBase",crate::simple_people::shader(Some(crate::source_scene::SourceProfile::BaseLightingNoPost))),
            ("SimplePeopleLegacy",crate::simple_people::shader(None)),
            #[cfg(not(target_arch="wasm32"))]
            ("SimplePeopleShadow",Ok(crate::simple_people::shadow_shader().to_owned())),
            ("GroundBags",crate::ground_bags::shader(Some(crate::source_scene::SourceProfile::BaseLightingAtmosphereNoPost))),
            ("GroundBagsBase",crate::ground_bags::shader(Some(crate::source_scene::SourceProfile::BaseLightingNoPost))),
            ("GroundBagsLegacy",crate::ground_bags::shader(None)),
            ("CityDrivers",crate::city_cars::near::drivers::shader(Some(crate::source_scene::SourceProfile::BaseLightingAtmosphereNoPost))),
            ("CityDriversBase",crate::city_cars::near::drivers::shader(Some(crate::source_scene::SourceProfile::BaseLightingNoPost))),
            ("Pavement",crate::native_pavement::shader()),
            ("Setts",crate::native_setts::shader()),
            ("CharlesStone",crate::charles_stone::shader()),
            ("CharlesSetts",crate::static_tram::charles_setts_shader()),
            ("MappedWater",crate::mapped_water::shader()),
            ("Landmarks",crate::native_landmarks::shader::shader()),
            ("Passages",crate::native_passages::shader()),
            ("ShelterChips",crate::shelter_chips::shader(true)),
            ("ShelterChipsBase",crate::shelter_chips::shader(false)),
            ("SignalHeads",crate::signal_heads::shader(crate::source_scene::SourceProfile::BaseLightingAtmosphereNoPost)),
            ("SignalHeadsBase",crate::signal_heads::shader(crate::source_scene::SourceProfile::BaseLightingNoPost)),
            ("LightFx",Ok(crate::light_fx::shader())),
            ("Umbrellas",crate::umbrellas::shader(false)),
            ("UmbrellasVertex",crate::umbrellas::shader(true)),
            ("Spray",crate::spray::shader()),
            ("SprayVertex",crate::spray::vertex_shader()),
            #[cfg(not(target_arch="wasm32"))]
            ("ChimneySmoke",crate::chimney_smoke::shader()),
            ("PostAmbientHigh",crate::source_post::module_source(crate::source_post::Module::HighAmbient,1,crate::grade::WGSL)),
            ("PostAmbientOutput",crate::source_post::module_source(crate::source_post::Module::OutputAmbient,1,crate::grade::WGSL)),
            ("PostGtao",crate::source_post::module_source(crate::source_post::Module::Gtao,1,crate::grade::WGSL)),
            ("PostGlowHigh",crate::source_post::module_source(crate::source_post::Module::HighGlow,1,crate::grade::WGSL)),
            ("PostGlowOutput",crate::source_post::module_source(crate::source_post::Module::OutputGlow,1,crate::grade::WGSL)),
        ] {
            let source=match source{Ok(source)=>source,Err(error)=>{errors.push(format!("Source Ultra {family}: {error:#}"));continue;}};
            if matches!(family,"LandUse"|"StaticTram"|"TramPavement"|"Pavement"|"Setts"|"CharlesStone"|"CharlesSetts"|"MappedWater"|"Landmarks"|"Passages"|"ShelterChips"|"ShelterChipsBase"){
                assert!(source.contains("@location(6)"),"{family} actual extension slot");
                assert!(source.contains("@location(4) wear_local:vec3<f32>"),"{family} preserves wear local");
                assert!(source.contains("@location(5) wear_original:vec3<f32>"),"{family} preserves original color");
            }
            if matches!(family,"SimplePeople"|"SimplePeopleBase"|"SimplePeopleLegacy"|"GroundBags"|"GroundBagsBase"|"GroundBagsLegacy"){assert!(!source.contains("@fragment fn fs_traffic("),"{family} has no car fragment");assert!(source.contains("@fragment fn fs_main("));}
            if matches!(family,"TramService"|"Funicular"|"Bus"|"Heavy"|"Medical"|"Fire") {
                assert_eq!(source.matches("direct*=source_sun_visibility(w,n)").count(),1);
                assert!(source.contains("illumination.direct)"),"{family} shared Phong visibility");
                assert!(source.contains("illumination.diffuse"));
                assert!(!source.contains("source_cloud(i.world)"));
                if family=="TramService" {assert!(source.contains("i.surface!=2u&&i.surface!=4u,i.surface<2u"));}
                if family=="Funicular" {assert!(source.contains("i.role!=4u,i.role<2u"));}
            }
            if family=="Landmarks"{assert!(source.contains("out.wear_original=vec3(1.);"));assert!(source.contains("traffic_out.wear_original=color;"));}
            if matches!(family,"ShelterChips"|"ShelterChipsBase"){assert_eq!(source.matches("in.world),in.alpha)").count(),2);assert!(source.contains("source_lambert(source_world_color(in),normalize(in.normal),in.world),1.)"));}
            if family=="LandUse"{assert!(source.contains("@location(6) lay:f32"));assert!(source.contains("@location(4) wear_local:vec3<f32>"));assert!(source.contains("@location(5) wear_original:vec3<f32>"));}
            if family=="Asphalt"{assert!(source.contains("fn fs_kerb_stone("));assert!(source.contains("fn surface_kerb_height("));}
            if matches!(family,"Display"|"Windows"|"Finish") {
                assert!(source.contains("if((u32(frame.parameters.z)&2u)==0u){street=textureSampleLevel("),"{family}");
                assert!(!source.contains("let street=textureSampleLevel(strips"),"{family}");
            }
            if family=="Masonry"{assert!(source.contains("if((u32(frame.parameters.z)&2u)==0u){wall=mix(wall,grime"));assert!(source.contains("(sample.gb-vec2(.5))*.41"));assert!(!source.contains("frame.parameters.y*.41"));}
            if matches!(family,"NearCars"|"Coupe"|"Sedan"|"Bus"|"Heavy"|"Medical"|"Fire"){assert_eq!(source.matches("fn source_car_wear(").count(),1);assert!(source.contains("wear_local"));assert!(source.contains("light.sun.w>.5"));
                assert_eq!(source.matches("fn impact_level(").count(),1,"{family}");
                for call in ["impact_vertex(","impact_finish(","impact_alpha("] {
                    assert_eq!(source.matches(call).count(),2,"{family}: exactly one declaration and one live call to {call}");
                }
            }
            if matches!(family,"Asphalt"|"StaticTram"){assert!(source.contains("max(roughness,.045)+geometry_rough"));assert!(source.contains("let valid=det*det>dot(area,area)*9.094947e-13"));}
            match crate::shadow_quality::adapt(source.into(),true){
                Ok(installed)=>{if let Err(error)=validate(&installed){errors.push(format!("Source Ultra {family}: {error}"));}},
                Err(error)=>errors.push(format!("Source Ultra {family}: {error:#}")),
            }
        }
        assert!(errors.is_empty(),"{}",errors.join("\n\n"));
    }
}
