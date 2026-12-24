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
fn cloud_origin_and_noise_uv_match_the_source() {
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
            run(
                &module,
                "sky_origin",
                &[v(&i["over"]), v(&i["shade"]), v(&i["cloud"])],
            ),
            &o["origin"],
        );
    }
    for c in fixture["noise_cases"].as_array().unwrap() {
        near(run(&module, "sky_noise_uv", &[v(&c["p"])]), &c["uv"]);
    }
}
#[test]
fn volume_heights_join_and_distances_unpack() {
    let module = wgpu::naga::front::wgsl::parse_str(sop_render::sky_textures::WGSL).unwrap();
    let uv = |x: f64, y: f64, up: f64| {
        run(
            &module,
            "sky_volume_uv",
            &[V::vector(&[x, y]), V::float(up)],
        )
        .components()
    };
    for level in 0..=24 {
        for (x, y) in [(0., 0.), (0.999, 0.5), (-3.25, 7.75)] {
            let p = uv(x, y, f64::from(level) / 24.);
            // Half a texel of the tile's own border is always left for the filter.
            let (u, v) = (p[0] * 2760. % 690., p[1] * 1610. % 805.);
            assert!(
                (2.9..=687.1).contains(&u) && (2.9..=802.1).contains(&v),
                "{p:?}"
            );
            assert!((0. ..=3.).contains(&p[2]), "{p:?}");
        }
    }
    let read = |t: [f64; 4], within: f64| {
        run(
            &module,
            "sky_volume_distance",
            &[V::vector(&t), V::float(within)],
        )
        .components()[0]
    };
    assert!(read([0.5; 4], 1.5).abs() < 1e-3);
    assert!((read([1.; 4], 0.) - 260.).abs() < 1.);
    assert!((read([0.; 4], 3.) + 260.).abs() < 1.);
    // A whole height reads its own channel.
    for (i, t) in [
        [1., 0.5, 0.5, 0.5],
        [0.5, 1., 0.5, 0.5],
        [0.5, 0.5, 1., 0.5],
        [0.5, 0.5, 0.5, 1.],
    ]
    .into_iter()
    .enumerate()
    {
        assert!(read(t, i as f64) > 250.);
    }
}
