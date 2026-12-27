use anyhow::{Context, Result, ensure};
pub fn shader() -> Result<String> {
    let full = crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World)?;
    let mut source = full[..full
        .find("@fragment")
        .context("landmark actual Source World prefix")?]
        .to_owned();
    // Both landmark walls and roofs receive the floodlight up to the top.
    // Specialize the shared lookup so OPEN, NEAR and posed shadows stay identical.
    const PLAIN: &str = "const source_lamp_tall = false;";
    ensure!(source.matches(PLAIN).count() == 1, "landmark lamp profile");
    source = source.replace(PLAIN, "const source_lamp_tall = true;");
    let at = source
        .find("struct Output")
        .context("landmark Source output")?;
    let end = at
        + source[at..]
            .find("};")
            .context("landmark Source output end")?;
    source.insert_str(end, "@location(6) landmark_uv:vec2<f32>,@location(7) finish:vec4<f32>,");
    ensure!(
        source.matches("@location(2) color: vec3<f32>)").count() == 1
            && source
                .matches("out.view_depth=out.clip.w;return out;")
                .count()
                == 1,
        "landmark Source vertex layout"
    );
    source = source
        .replace(
            "@location(2) color: vec3<f32>)",
            "@location(2) landmark_uv:vec2<f32>,@location(3) finish:vec4<i32>,@builtin(instance_index) landmark_part:u32)",
        )
        .replace("out.color = color;out.world=position;out.wear_local=vec3(0.);out.wear_original=color;", "out.color = vec3(1.-f32(landmark_part&127u)*.01,f32(landmark_part>>7u),1.);out.world=position;out.wear_local=vec3(f32(finish.z&127)*.01,f32(finish.w&7),0.);out.wear_original=vec3(1.);")
        .replace(
            "out.view_depth=out.clip.w;return out;",
            "out.landmark_uv=landmark_uv;out.finish=vec4<f32>(vec4<i32>(finish.xy,finish.z&28672,finish.w&31744))/32767.;out.view_depth=out.clip.w;return out;",
        );
    source.push_str(crate::native_windows::ROOF_TILES);
    source.push_str(include_str!("../../../../shaders/native_skyline.wgsl"));
    source.push_str(include_str!("../../../../shaders/native_landmarks.wgsl"));
    Ok(source)
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_landmarks_use_the_tall_profile_on_both_decks() {
        let landmark = super::shader().unwrap();
        let world = crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World).unwrap();
        assert!(world.contains("const source_lamp_tall = false;"));
        assert!(landmark.contains("const source_lamp_tall = true;"));
        assert!(landmark.contains("color*source_lamp_light(world,n,false)"));
        assert!(landmark.contains("source_lamp_from(low.light,low.reference"));
        assert!(landmark.contains("source_lamp_from(h,h"));
        assert!(landmark.contains("smoothstep(10.,62.,dy)"));
        let haze = include_str!("../../../../shaders/native_skyline.wgsl");
        assert!(landmark.contains(haze));
        // The shared sun assembler normalizes CRLF before inserting lights.
        let assembled = haze.replace("\r\n", "\n");
        assert!(crate::native_windows::shell_shader().contains(assembled.as_str()));
        assert!(landmark.contains("input.view_depth,landmark_cut.parameters.z,"));
        assert!(landmark.contains("input.color.r)")); // per-model opacity
        assert!(landmark.contains("dot(c,vec3(.3,.59,.11))/1.1"));
    }
}
