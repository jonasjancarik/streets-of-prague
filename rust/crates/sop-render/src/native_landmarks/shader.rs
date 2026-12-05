use anyhow::{Context, Result, ensure};
pub fn shader() -> Result<String> {
    let full = crate::source_shaders::atmosphere_shader(crate::source_shaders::Family::World)?;
    let mut source = full[..full
        .find("@fragment")
        .context("landmark actual Source World prefix")?]
        .to_owned();
    let at = source
        .find("struct Output")
        .context("landmark Source output")?;
    let end = at
        + source[at..]
            .find("};")
            .context("landmark Source output end")?;
    source.insert_str(end, "@location(6) landmark_uv:vec2<f32>,");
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
            "@location(2) landmark_uv:vec2<f32>)",
        )
        .replace("out.color = color;out.world=position;out.wear_local=vec3(0.);out.wear_original=color;", "out.color = vec3(1.);out.world=position;out.wear_local=vec3(0.);out.wear_original=vec3(1.);")
        .replace(
            "out.view_depth=out.clip.w;return out;",
            "out.landmark_uv=landmark_uv;out.view_depth=out.clip.w;return out;",
        );
    source.push_str(include_str!("../../../../shaders/native_landmarks.wgsl"));
    Ok(source)
}
