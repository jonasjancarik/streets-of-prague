use crate::{
    source_scene::SourceProfile,
    source_shaders::{self, Family},
};
use anyhow::{Context, Result};
pub fn shader(profile: SourceProfile) -> Result<String> {
    let parent = if profile == SourceProfile::BaseLightingAtmosphereNoPost {
        source_shaders::atmosphere_shader(Family::World)?
    } else {
        source_shaders::shader(Family::World)?
    };
    let prefix = &parent[..parent
        .find("struct Camera")
        .context("source signal lighting prefix moved")?];
    let body = include_str!("heads.wgsl").replace(
        "FOG_BODY",
        if profile == SourceProfile::BaseLightingAtmosphereNoPost {
            "return source_apply_fog(c,depth);"
        } else {
            "return c;"
        },
    );
    let cues=include_str!("cues.wgsl").replace("SIGNAL_LAMP_ON",if profile==SourceProfile::BaseLightingAtmosphereNoPost{"lamp_frame.control.y"}else{"light.control.z"});
    Ok(format!("{prefix}\n{body}\n{cues}"))
}
