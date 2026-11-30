//! Actual authored hatch glazing readbacks. CPU planning never creates a GPU.
#[path = "support/source_fixture.rs"]
mod fixture;
use anyhow::{Result, ensure};
use fixture::{
    Assets, PROFILE, asset, camera, lighting, matrices, oracle, output, packet, read, sky,
};
use glam::{Mat4, Quat, Vec3};
use serde_json::{Value, json};
use sop_render::{
    Renderer,
    capabilities::Profile,
    hatch::{HatchAppearance, HatchMotion, HatchPose},
    source_scene::{OutputAttachment, OutputFormat, SourceExtent},
};
use sop_world::{
    Mesh,
    models::{Model, PreparedHatch},
};

const WIDTH: u32 = 192;
const HEIGHT: u32 = 128;
const PAINT: &str = "#385878";
fn views(hatch: &PreparedHatch) -> Result<Value> {
    let frame = sky(43200., false, 0.4)?;
    let extent = SourceExtent::new(WIDTH, HEIGHT)?;
    let l = frame.lighting;
    let fog = frame.atmosphere.fog;
    let mut rows = Vec::new();
    for (name, distance) in [
        ("near", 8_f64),
        ("partial", (fog.near + fog.far) * 0.5),
        ("full", fog.far + 12.),
    ] {
        for heading in [0_f32, std::f32::consts::PI] {
            let mut c = camera();
            c.fov = 2. * (2. / distance).atan().to_degrees();
            let (uniform, inverse) = matrices(c, extent);
            packet(&frame, c, extent)?; // CPU-only exact centered-camera admission.
            let model = Mat4::from_rotation_translation(
                Quat::from_rotation_y(heading),
                Vec3::new(0., -1.05, -distance as f32),
            );
            rows.push(json!({"name":format!("{name}-{}",if heading==0.{"left"}else{"right"}),"distance":distance,
                "heading":heading,"fov":c.fov,"model":model.to_cols_array_2d(),"matrix":uniform.view_projection,
                "inverse_projection":inverse,"frame":oracle(&frame),
                "lighting":{"sun":l.sun_direction,"radiance":l.sun_radiance,"sky":l.hemi_sky,"ground":l.hemi_ground,"cloud":l.cloud},
                "fog":{"color":fog.color,"near":fog.near,"far":fog.far,"enabled":fog.enabled},
                "background":frame.atmosphere.plain_background}));
        }
    }
    Ok(
        json!({"version":1,"extent":[WIDTH,HEIGHT],"paint":PAINT,"rows":rows,
        "vertices":hatch.model.vertices.len(),"indices":hatch.model.indices.len(),
        "draws":hatch.draws.iter().map(|d|json!({"start":d.indices.start,"count":d.indices.end-d.indices.start,"surface":format!("{:?}",d.surface)})).collect::<Vec<_>>(),
        "qualification":"Explicit fixed-framing test cameras, actual current Core Camera80 matrices and actual SkyFrame; no GPU, gameplay-camera policy or scene-performance qualification."}),
    )
}
fn checked_plan(path: &str) -> Result<Value> {
    use std::io::Read;
    let input = std::fs::File::open(path)?;
    let meta = input.metadata()?;
    ensure!(meta.len() <= 512 * 1024, "glazing probe plan exceeds cap");
    let mut bytes = Vec::new();
    input.take(512 * 1024 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 512 * 1024,
        "glazing probe plan grew past cap"
    );
    let plan: Value = serde_json::from_slice(&bytes)?;
    ensure!(
        plan["version"] == 1 && plan["extent"] == json!([WIDTH, HEIGHT]) && plan["paint"] == PAINT,
        "glazing plan version/extent/appearance mismatch"
    );
    let rows = plan["rows"]
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("glazing probe rows"))?;
    ensure!(rows.len() == 6, "glazing probe view count");
    for row in rows {
        let pixels = row["probes"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("glazing probe pixels"))?;
        ensure!(
            !pixels.is_empty() && pixels.len() <= 32,
            "glazing probe pixel cap"
        );
        for p in pixels {
            let a = p["pixel"]
                .as_array()
                .ok_or_else(|| anyhow::anyhow!("probe coordinate"))?;
            ensure!(
                a.len() == 2
                    && a[0].as_u64().is_some_and(|x| x < u64::from(WIDTH))
                    && a[1].as_u64().is_some_and(|y| y < u64::from(HEIGHT)),
                "invalid glazing pixel"
            );
        }
    }
    Ok(plan)
}
fn same_json_values(a: &Value, b: &Value) -> bool {
    match (a, b) {
        // The Node round trip writes 0.0 as 0, and -0 as 0. Compare exact
        // numeric values rather than serde_json's integer/float variants.
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_json_values(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, a)| b.get(k).is_some_and(|b| same_json_values(a, b)))
        }
        _ => a == b,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn node_json_number_spelling_does_not_relax_numeric_validation() {
        let native = json!({"m":[0.0,-0.0,1.05],"name":"view"});
        let mut node: Value = serde_json::from_str(r#"{"m":[0,0,1.05],"name":"view"}"#).unwrap();
        assert!(same_json_values(&native, &node));
        node["m"][2] = json!(f64::from_bits(1.05f64.to_bits() + 1));
        assert!(!same_json_values(&native, &node));
        node["m"][2] = json!(1.05);
        node["name"] = json!("other");
        assert!(!same_json_values(&native, &node));
    }
}
#[tokio::main]
async fn main() -> Result<()> {
    let args = std::env::args().collect::<Vec<_>>();
    if args.iter().any(|a| a == "--cpu-plan") {
        let hatch = Model::prepare_formed_hatch(&asset("cars.glb")?, &asset("hatch-street.glb")?)?;
        println!("{}", views(&hatch)?);
        return Ok(());
    }
    ensure!(
        args.iter().any(|a| a == "--gpu-authorized"),
        "GPU execution requires serialized wrapper authorization"
    );
    let path = args
        .iter()
        .position(|a| a == "--plan")
        .and_then(|i| args.get(i + 1))
        .ok_or_else(|| anyhow::anyhow!("--plan required"))?;
    let plan = checked_plan(path)?;
    let assets = Assets::new()?;
    let actual = views(&assets.hatch)?;
    ensure!(
        plan["vertices"] == actual["vertices"]
            && plan["indices"] == actual["indices"]
            && plan["draws"] == actual["draws"],
        "glazing source geometry identity mismatch"
    );
    let extent = SourceExtent::new(WIDTH, HEIGHT)?;
    let frame = sky(43200., false, 0.4)?;
    let instance = wgpu::Instance::default();
    let mut r = Renderer::new(&instance, None, &Mesh::default(), Profile::Native).await?;
    lighting(&mut r, &frame).await?;
    assets.families(&mut r).await?;
    let mut first = camera();
    first.fov = actual["rows"][0]["fov"].as_f64().unwrap();
    let initial = packet(&frame, first, extent)?;
    let ready = r.prepare_atmosphere(&assets.sky, &initial).await?;
    r.install_atmosphere(ready)?;
    let scene = r.prepare_source_scene(PROFILE, &initial).await?;
    let target = r.prepare_source_target(&scene, extent).await?;
    r.install_source_scene(scene)?;
    let mut records = Vec::new();
    for (index, row) in actual["rows"].as_array().unwrap().iter().enumerate() {
        let input = &plan["rows"][index];
        for key in [
            "name",
            "model",
            "fov",
            "matrix",
            "fog",
            "lighting",
            "background",
            "heading",
            "distance",
            "frame",
            "inverse_projection",
        ] {
            ensure!(
                same_json_values(&input[key], &row[key]),
                "glazing planned {key} differs from current camera/packet"
            );
        }
        let mut c = camera();
        c.fov = row["fov"].as_f64().unwrap();
        let p = packet(&frame, c, extent)?;
        let heading = row["heading"].as_f64().unwrap() as f32;
        let distance = row["distance"].as_f64().unwrap();
        let model = Mat4::from_rotation_translation(
            Quat::from_rotation_y(heading),
            Vec3::new(0., -1.05, -distance as f32),
        );
        let mut motion = HatchMotion::new(&assets.hatch.fittings, [0.; 2])?;
        let pose = HatchPose::new(
            model.to_cols_array_2d(),
            HatchAppearance::from_hex(PAINT, 0)?,
            [0.; 4],
            motion.update([0.; 2], 0., 0., [0.; 4])?,
        )?;
        r.hatch_pose(&assets.hatch.model, &pose)?;
        for format in [OutputFormat::Rgba8Unorm, OutputFormat::Bgra8Unorm] {
            let out = output(&r, extent, format);
            let view = out.create_view(&Default::default());
            let stats = r.draw_source_frame(
                &target,
                OutputAttachment {
                    view: &view,
                    extent,
                    format,
                },
                c,
                &p,
            )?;
            ensure!(
                stats.actor_draws == 2 && stats.background_draws == 0,
                "glazing probe must draw only actual hatch opaque/glazing"
            );
            let pixels = read(&r, &out, extent, format)?;
            for probe in input["probes"].as_array().unwrap() {
                let x = probe["pixel"][0].as_u64().unwrap();
                let y = probe["pixel"][1].as_u64().unwrap();
                records.push(json!({"view":row["name"],"format":format!("{format:?}"),"pixel":[x,y],"rgba":pixels[(y*u64::from(WIDTH)+x)as usize]}));
            }
        }
    }
    println!(
        "{}",
        json!({"adapter":format!("{:?}",r.adapter.get_info()),"records":records,"profile":"BaseLightingAtmosphereNoPost",
        "performance_qualified":false,"complete_car_material_qualified":false,"glazing_fog_qualified":false})
    );
    Ok(())
}
