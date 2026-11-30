#[path = "support/shader_math.rs"]
mod shader_math;
use serde_json::Value;
use shader_math::{Value as V, run};
fn v(v: &Value) -> V {
    let a = v.as_array().unwrap();
    if a.len() == 1 {
        V::float(a[0].as_f64().unwrap())
    } else {
        V::vector(&a.iter().map(|x| x.as_f64().unwrap()).collect::<Vec<_>>())
    }
}
fn near(actual: V, expected: &Value) {
    let actual = actual.components();
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    for (a, b) in actual.iter().zip(expected) {
        let b = b.as_f64().unwrap();
        assert!(
            (f64::from(*a) - b).abs() <= 4e-5 * (1. + b.abs()),
            "{a} != {b}"
        );
    }
}
#[test]
fn source_ready_bank_ray_interpolation_channels_and_noise_uv_match_pure_wgsl() {
    let fixture: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/sky-samples.json.gz"
        ))
        .unwrap(),
    )
    .unwrap();
    let module = wgpu::naga::front::wgsl::parse_str(sop_render::sky_textures::WGSL).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    assert_eq!(fixture["cases"].as_array().unwrap().len(), 396);
    for c in fixture["cases"].as_array().unwrap() {
        let i = &c["input"];
        let o = &c["output"];
        near(
            run(&module, "sky_along", &[v(&i["direction"])]),
            &o["along"],
        );
        near(
            run(
                &module,
                "sky_origin",
                &[v(&i["over"]), v(&i["shade"]), v(&i["cloud"])],
            ),
            &o["origin"],
        );
        near(
            run(&module, "sky_point", &[v(&o["origin"]), v(&o["along"])]),
            &o["point"],
        );
        near(
            run(&module, "sky_angles", &[v(&i["direction"])]),
            &serde_json::json!([o["az"][0], o["el"][0]]),
        );
        near(
            run(&module, "sky_views", &[v(&o["az"]), v(&o["el"])]),
            &serde_json::json!([o["left"][0], o["right"][0], o["lo"][0], o["hi"][0]]),
        );
        for (view, uv) in [
            [&o["left"][0], &o["lo"][0]],
            [&o["right"][0], &o["lo"][0]],
            [&o["left"][0], &o["hi"][0]],
            [&o["right"][0], &o["hi"][0]],
        ]
        .iter()
        .zip(o["uv"].as_array().unwrap())
        {
            near(
                run(
                    &module,
                    "sky_bank_uv",
                    &[v(&o["point"]), v(&serde_json::json!(view))],
                ),
                uv,
            );
        }
        let samples = i["samples"].as_array().unwrap();
        let mut args = samples.iter().map(v).collect::<Vec<_>>();
        args.extend([v(&o["az"]), v(&o["el"])]);
        near(run(&module, "sky_view_mix", &args), &o["sample"]);
        near(
            run(&module, "sky_cover", &[v(&o["sample"]), v(&o["details"])]),
            &o["coverFair"],
        );
        near(
            run(
                &module,
                "sky_lit",
                &[v(&o["sample"]), v(&i["shade"]), v(&o["details"])],
            ),
            &o["lit"],
        );
    }
    for c in fixture["noise_cases"].as_array().unwrap() {
        near(run(&module, "sky_noise_uv", &[v(&c["p"])]), &c["uv"]);
    }
}
