//! Actual source base-family math vs inactive WGSL IR, no GPU.
#[path = "support/shader_math.rs"]
mod shader_math;
use serde_json::Value;
use shader_math::{Value as V, run};
fn v(v: &Value) -> V {
    V::vector(
        &v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap())
            .collect::<Vec<_>>(),
    )
}
fn f(v: &Value) -> V {
    V::float(v.as_f64().unwrap())
}
fn near(a: V, b: &Value) {
    let a = a.components();
    let b: Vec<_> = if let Some(b) = b.as_array() {
        b.iter().map(|x| x.as_f64().unwrap()).collect()
    } else {
        vec![b.as_f64().unwrap()]
    };
    assert_eq!(a.len(), b.len());
    for (a, b) in a.into_iter().zip(b) {
        assert!(
            (f64::from(a) - b).abs() <= 3e-5 * (1. + b.abs()),
            "{a} != {b}"
        );
    }
}
#[test]
fn lambert_phong_f0_hemisphere_cloud_and_inverse_transpose_match_source() {
    let fixture: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/light-models.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(fixture["three"], "187");
    assert_eq!(fixture["cases"].as_array().unwrap().len(), 768);
    let source = format!(
        "{}\n{}",
        sop_render::material_closure::WGSL,
        sop_render::light_models::WGSL
    );
    let module = wgpu::naga::front::wgsl::parse_str(&source).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    for c in fixture["cases"].as_array().unwrap() {
        let p = &c["input"];
        let w = &c["output"];
        let hemi = run(
            &module,
            "base_hemi",
            &[v(&p["normal"]), v(&p["sky"]), v(&p["ground"])],
        );
        near(hemi.clone(), &w["hemi"]);
        let cloud = run(
            &module,
            "base_cloud_lit",
            &[f(&p["sample"]), f(&p["strength"])],
        );
        near(cloud.clone(), &w["cloud"]);
        near(
            run(
                &module,
                "base_lambert",
                &[
                    v(&p["color"]),
                    v(&p["normal"]),
                    v(&p["sun"]),
                    v(&p["radiance"]),
                    hemi,
                    cloud.clone(),
                    V::float(1.),
                ],
            ),
            &w["lambert"],
        );
        let f0 = 0.22 * p["finish"].as_f64().unwrap();
        near(
            run(
                &module,
                "base_phong_specular",
                &[
                    v(&p["normal"]),
                    v(&p["view"]),
                    v(&p["sun"]),
                    v(&p["radiance"]),
                    V::vector(&[f0; 3]),
                    V::float(45.),
                    cloud,
                ],
            ),
            &w["phong"]["specular"],
        );
        near(
            run(
                &module,
                "base_cloud_uv",
                &[
                    V::vector(&[3., -5.]),
                    V::vector(&[0.123, 0.456]),
                    V::float(2400.),
                ],
            ),
            &w["uv"],
        );
    }
    for c in fixture["normals"].as_array().unwrap() {
        let flat: Vec<_> = c["model"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap() as f32)
            .collect();
        near(
            run(
                &module,
                "base_transform_normal",
                &[
                    V::Matrix(flat.as_chunks::<4>().0.iter().map(|x| x.to_vec()).collect()),
                    v(&c["normal"]),
                ],
            ),
            &c["output"],
        );
    }
}
