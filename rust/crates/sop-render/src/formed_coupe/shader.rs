use crate::{city_cars::near, source_scene::SourceProfile};
use anyhow::{Context, Result, ensure};
fn replace(s: &mut String, old: &str, new: &str) -> Result<()> {
    ensure!(
        s.matches(old).count() == 1,
        "formed Coupe source shader contract moved: {old}"
    );
    *s = s.replacen(old, new, 1);
    Ok(())
}
pub fn shader(profile: SourceProfile) -> Result<String> {
    // Reuse the actual common144B pose/wheel/door/plate path, without Sedan's
    // normalized phase, tyre flattening, Physical closure or gauge resources.
    let mut s = near::chassis_shader(Some(profile))?;
    replace(
        &mut s,
        "@group(2) @binding(1) var registration_sampler:sampler;",
        "@group(2) @binding(1) var registration_sampler:sampler;\n@group(2) @binding(2) var<uniform> weather:vec4<f32>;",
    )?;
    let start = s.find("struct Output").context("Coupe output moved")?;
    let end = start + s[start..].find("};").context("Coupe output end")?;
    s.insert_str(end,"@location(9) finish:f32,");
    if profile == SourceProfile::BaseLightingNoPost {
        let end = s.find("struct Output").unwrap()
            + s[s.find("struct Output").unwrap()..].find("};").unwrap();
        s.insert_str(end, "@location(6) view_depth:f32,");
        replace(
            &mut s,
            "return out;",
            "out.view_depth=out.clip.w;return out;",
        )?;
    }
    replace(
        &mut s,
        "out.world=world.xyz;",
        "out.world=world.xyz;out.finish=round(fract(painted)*16.);",
    )?;
    s.truncate(
        s.find("fn lighting(")
            .context("Coupe source lighting moved")?,
    );
    let fragment = include_str!("fragment.wgsl")
        .replace(
            "COUPE_FOG",
            if profile == SourceProfile::BaseLightingAtmosphereNoPost {
                "return source_apply_fog(c,depth);"
            } else {
                "return c;"
            },
        )
        .replace(
            "COUPE_SUN",
            if s.contains("fn source_sun_visibility(") {
                "source_sun_visibility(i.world,n)"
            } else {
                "1."
            },
        )
        .replace(
            "CAR_LAMP",
            if s.contains("fn source_lamp_light(") {
                "source_lamp_base(i.world,n,true,false)"
            } else {
                "vec3(0.)"
            },
        )
        .replace("COUPE_DIFFUSE", if s.contains("fn source_lamp_light(") {
            "source_lamp_diffuse(lamps,n)"
        } else { "lamps" });
    s.push_str(&fragment);
    s.push_str(crate::source_wear::WGSL);
    // car.ts carCoat (the near shader's copy went with its lighting above).
    s.push_str(&crate::car_environment::frame::wgsl());
    s.push_str(crate::city_cars::near::dents::WGSL);
    crate::hero_sky::append(&mut s,profile);
    Ok(s)
}
