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
    let ret = begin + s[begin..].find("return ").context("Source Hatch lighting return")?;
    let end = ret + s[ret..].find(';').context("Source Hatch lighting end")?;
    let lamp = if s.contains("fn source_lamp_light(") {
        "source_lamp_light(in.world,n,false)"
    } else {
        "vec3(0.)"
    };
    s.insert_str(end, &format!("+coat*car_coat(color,n,v,{lamp},f32(in.car_area))"));
    s.push_str(&frame::wgsl());
    crate::source_wear::hatch(&s)
}
