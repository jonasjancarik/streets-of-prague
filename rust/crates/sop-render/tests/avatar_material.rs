//! Actual Three TSL callback outputs vs actual WGSL Naga IR on CPU. No adapter.
#[path = "support/shader_math.rs"]
mod shader_math;
use serde_json::Value;
use shader_math::{Value as V, run};
fn vector(v: &Value) -> V {
    V::vector(
        &v.as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect::<Vec<_>>(),
    )
}
fn near(actual: V, want: &Value, tolerance: f64) {
    let expected: Vec<_> = if let Some(v) = want.as_array() {
        v.iter().map(|v| v.as_f64().unwrap()).collect()
    } else {
        vec![want.as_f64().unwrap()]
    };
    let actual = actual.components();
    assert_eq!(actual.len(), expected.len());
    for (i, (&a, &b)) in actual.iter().zip(&expected).enumerate() {
        assert!(
            (f64::from(a) - b).abs() <= tolerance * (1. + b.abs()),
            "component {i}: {a} != {b}"
        );
    }
}
#[test]
fn source_normal_mapping_ggx_and_geometry_roughness_match_executed_shader_helpers() {
    let fixture: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/avatar-material.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(fixture["three"], "187");
    let module =
        wgpu::naga::front::wgsl::parse_str(include_str!("../../../shaders/avatar.wgsl")).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    for c in fixture["roughness"].as_array().unwrap() {
        near(
            run(
                &module,
                "material_roughness",
                &[
                    V::float(c["base"].as_f64().unwrap()),
                    vector(&c["dx"]),
                    vector(&c["dy"]),
                ],
            ),
            &c["value"],
            2e-7,
        );
    }
    for c in fixture["lighting"].as_array().unwrap() {
        near(
            run(
                &module,
                "ggx_brdf",
                &[
                    vector(&c["f0"]),
                    V::float(c["rough"].as_f64().unwrap()),
                    vector(&c["n"]),
                    vector(&c["eye"]),
                    vector(&c["light"]),
                ],
            ),
            &c["value"],
            2e-5,
        );
    }
    for c in fixture["normals"].as_array().unwrap() {
        near(
            run(
                &module,
                "tangent_normal",
                &[
                    vector(&c["normal"]),
                    vector(&c["q0"]),
                    vector(&c["q1"]),
                    vector(&c["du"]),
                    vector(&c["dv"]),
                    vector(&c["map"]),
                    V::Bool(c["front"].as_bool().unwrap()),
                ],
            ),
            &c["value"],
            2e-6,
        );
    }
    for c in fixture["cameras"].as_array().unwrap() {
        let flat: Vec<_> = c["vp"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap() as f32)
            .collect();
        near(
            run(
                &module,
                "world_to_view_normal",
                &[
                    vector(&c["normal"]),
                    V::Matrix(flat.as_chunks::<4>().0.iter().map(|v| v.to_vec()).collect()),
                ],
            ),
            &c["value"],
            2e-6,
        );
    }
}
