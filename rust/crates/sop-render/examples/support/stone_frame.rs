//! Reconstruct only the explicit captured source input; no host defaults/policy.
use super::{
    building_stone_material::StoneFrame,
    gpu::SharedFrame,
    reference::{Reference, array},
};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use sop_render::{
    CameraUniform,
    atmosphere::{SourceAtmosphereInput, source_sky},
    grade::GradeUniform,
    lighting::{GradeTune, LightTune, LightingWeather, SourceLightingInput},
    shared_atmosphere::AtmosphereView,
    source_scene::SourceExtent,
};
pub struct Frame {
    pub shared: SharedFrame,
    pub stone: StoneFrame,
    pub grade: GradeUniform,
}
fn n(v: &Value, k: &str) -> Result<f64> {
    v[k].as_f64()
        .with_context(|| format!("captured finite {k}"))
}
fn b(v: &Value, k: &str) -> Result<bool> {
    v[k].as_bool().with_context(|| format!("captured bool {k}"))
}
fn same(a: &[f64], b: &Value) -> Result<()> {
    let b = b.as_array().context("captured source vector")?;
    ensure!(a.len() == b.len(), "source vector length");
    for (a, b) in a.iter().zip(b) {
        let b = b.as_f64().context("source finite vector")?;
        ensure!(
            (*a - b).abs() <= 1e-12 * a.abs().max(1.),
            "pure source state differs before GPU candidate: {a} vs {b}"
        );
    }
    Ok(())
}
pub fn frame(reference: &Reference, job: &Value) -> Result<Frame> {
    let hdr = reference.companion(job)?;
    let c = &hdr["capture"];
    let f = &c["frame"];
    let i = &f["source_input"];
    let w = &i["weather"];
    let sky = source_sky(
        SourceAtmosphereInput {
            lighting: SourceLightingInput {
                sec_of_day: n(i, "sec_of_day")?,
                day_of_year: n(i, "day_of_year")?,
                real_seconds: n(i, "real_seconds")?,
                street: b(i, "street")?,
                curve: b(i, "curve")?,
                weather: LightingWeather {
                    cloud: n(w, "cloud")?,
                    mist: n(w, "mist")?,
                    cover: n(w, "cover")?,
                    flash: n(w, "flash")?,
                },
            },
            rain: n(w, "rain")?,
            storm: n(w, "storm")?,
            snow: n(w, "snow")?,
            sky_height: n(i, "sky_height")?,
            eye_reach: n(i, "eye_reach")?,
            mist_haze: 0.06,
            show_dome: false,
        },
        LightTune::SOURCE,
        GradeTune::SOURCE,
    )?;
    // MIST.haze=.06 is the pinned source setting, not an inferred host policy.
    for (a, k) in [
        (sky.lighting.sun_direction, "sun_direction"),
        (sky.lighting.sun_radiance, "sun_radiance"),
        (sky.lighting.hemi_sky, "hemi_sky"),
        (sky.lighting.hemi_ground, "hemi_ground"),
        (sky.lighting.cloud, "cloud"),
    ] {
        same(&a, &f["lighting"][k])?;
    }
    same(&sky.atmosphere.fog.color, &f["fog"]["color"])?;
    same(
        &[sky.atmosphere.fog.near],
        &serde_json::json!([f["fog"]["near"]]),
    )?;
    same(
        &[sky.atmosphere.fog.far],
        &serde_json::json!([f["fog"]["far"]]),
    )?;
    same(
        &[sky.lighting.exposure],
        &serde_json::json!([f["grade"]["exposure"]]),
    )?;
    same(&sky.lighting.look.shadow, &f["grade"]["look"]["shadow"])?;
    same(&sky.lighting.look.light, &f["grade"]["look"]["light"])?;
    same(
        &[sky.lighting.look.sat, sky.lighting.look.contrast],
        &serde_json::json!([f["grade"]["look"]["sat"], f["grade"]["look"]["contrast"]]),
    )?;
    let p = glam::DMat4::from_cols_array(&array::<16>(&c["camera"]["projection"])?);
    let v = glam::DMat4::from_cols_array(&array::<16>(&c["camera"]["view"])?);
    let world = glam::DMat4::from_cols_array(&array::<16>(&c["camera"]["world"])?);
    let camera = CameraUniform {
        view_projection: (p * v).as_mat4().to_cols_array_2d(),
        eye: [
            world.w_axis.x as f32,
            world.w_axis.y as f32,
            world.w_axis.z as f32,
            1.,
        ],
    };
    let view = AtmosphereView::new(
        camera,
        p.inverse().to_cols_array_2d(),
        world.to_cols_array_2d(),
        SourceExtent::new(128, 128)?,
    )?;
    Ok(Frame {
        shared: SharedFrame::from_sky(&sky, view)?,
        stone: StoneFrame::new(
            array::<4>(&i["cut"])?.map(|x| x as f32),
            n(i, "wet")? as f32,
            n(i, "dirt")? != 0.,
        )?,
        grade: GradeUniform::current_from_snapshot(&sky.lighting, b(&f["grade"], "look_enabled")?)?,
    })
}
