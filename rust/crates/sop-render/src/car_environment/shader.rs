//! The car environment's shader assembly: pure text, no device (portable,
//! and checked by the lane carrier on the actual family sources).
use super::frame;
use anyhow::{Context, Result, ensure};

/// Flat varying that carries the body's kind of area to the fragment.
pub const AREA_LOCATION: u32 = 10;
fn replace_once(s: &mut String, old: &str, new: &str) -> Result<()> {
    ensure!(
        s.matches(old).count() == 1,
        "car environment shader contract moved: {old}"
    );
    *s = s.replacen(old, new, 1);
    Ok(())
}
/// Inserts a field before the end of `struct Output`.
pub fn output_field(s: &mut String, field: &str) -> Result<()> {
    let start = s.find("struct Output").context("car shader Output moved")?;
    let end = start + s[start..].find("};").context("car shader Output end moved")?;
    let comma = if s[..end].trim_end().ends_with(',') { "" } else { "," };
    s.insert_str(end, &format!("{comma}{field},"));
    Ok(())
}
/// The Source-profile Hatch family (Original Hatch, near and police banks,
/// city cycles): `car.ts` close-body Phong plus `carCoat` x `vWheelCoat`
/// (opaque) or x 1 (`passengerGlass`), with the paint's snow and wet
/// darkening. `paint_w` is the vertex stage's `paint.w` expression.
pub fn hatch_family(code: &str, paint_w: &str) -> Result<String> {
    let mut s = code.to_owned();
    output_field(
        &mut s,
        &format!("@location({AREA_LOCATION}) @interpolate(flat) car_area:u32"),
    )?;
    replace_once(
        &mut s,
        "return out;",
        &format!("out.car_area=(u32({paint_w})/{step}u)%{kinds}u;return out;", step = frame::AREA_STEP, kinds = frame::DENT_STEP / frame::AREA_STEP),
    )?;
    let begin = s
        .find("fn lighting(in:Output,front:bool,plate_color:vec3<f32>,coat:f32)->vec3<f32>{")
        .context("Source Hatch lighting moved")?;
    replace_once(
        &mut s,
        "let color=in.color*plate_color;let n=normalize(select(-in.normal,in.normal,front));",
        "let n=normalize(select(-in.normal,in.normal,front));let color=car_weather(in.color*plate_color,n);",
    )?;
    let lamp = if s.contains("fn source_lamp_light(") {
        replace_once(&mut s, "+color*source_lamp_light(in.world,n,false);",
            "+color*source_lamp_diffuse(lamps,n);")?;
        let body = begin + s[begin..].find("return ").context("Source Hatch lamp input")?;
        s.insert_str(body, "let lamps=source_lamp_base(in.world,n,true,false);\n ");
        "lamps"
    } else {
        "vec3(0.)"
    };
    let ret = begin + s[begin..].find("return ").context("Source Hatch lighting return")?;
    let end = ret + s[ret..].find(';').context("Source Hatch lighting end")?;
    s.insert_str(end, &format!("+coat*car_coat(color,n,v,{lamp},f32(in.car_area))"));
    replace_once(&mut s, "base_phong_specular(n,v,light.sun.xyz,light.radiance.xyz,vec3(.22*coat),45.,cloud)", "car_highlight(color,n,v,coat,cloud)")?;
    s.push_str(&frame::wgsl());
    let mut s=crate::source_wear::hatch(&s)?;
    // Cycles share this shader family but have no blow rows.
    if s.contains("fn impact_vertex(") {
        // vehicles.ts emits vTint before cracks, snow, wet darkening and wear.
        replace_once(&mut s,"+color*max(in.lit,0.)*1.6","")?;
        output_field(&mut s,"@location(7) impact:vec4<f32>")?;
        let instance=if s.contains("var<uniform> original_dents:") {"0u"} else {"instance"};
        let own="let own=f32(u32(floor(painted))%16u);";
        replace_once(&mut s,own,&format!("{own}out.impact=impact_vertex(position,normal,color,painted,p-position,false,{instance});"))?;
        replace_once(&mut s,"vec4(lighting(in,front,plate_color,in.coat),1.)",
            "hatch_finish(in,front,plate_color,in.coat,1.)")?;
        replace_once(&mut s,"vec4(lighting(in,front,vec3(1.),1.),select(.7,1.,in.lit< -1.5))",
            "hatch_finish(in,front,vec3(1.),1.,select(.7,1.,in.lit< -1.5))")?;
        s.push_str(r#"
fn hatch_finish(input:Output,front:bool,plate:vec3<f32>,coat:f32,alpha:f32)->vec4<f32>{
 let hit=impact_finish(input.color*plate,input.wear_local,input.impact,alpha<1.);
 var body=input;
 body.color=select(hit.rgb,input.color*plate,input.lit< -.5);
 return vec4(lighting(body,front,vec3(1.),coat)+input.color*max(input.lit,0.)*1.6,select(alpha,impact_alpha(alpha,hit.a),alpha<1.));
}
"#);
    } else {
        replace_once(&mut s,"+color*max(in.lit,0.)*1.6","+in.color*max(in.lit,0.)*1.6")?;
    }
    Ok(s)
}
