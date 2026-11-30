//! Actual source methods vs executed inactive WGSL helper IR; no GPU/adapter.
#[path = "support/shader_math.rs"]
mod shader_math;
use serde_json::Value;
use shader_math::{Value as V, run};
use sop_render::material_closure::{DFG_HALF, DFG_SIZE, WGSL};
fn vector(v: &Value) -> V {
    V::vector(
        &v.as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect::<Vec<_>>(),
    )
}
fn f(v: &Value) -> V {
    V::float(v.as_f64().unwrap())
}
fn fixture() -> Value {
    serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/material-closure.json.gz"
        ))
        .unwrap(),
    )
    .unwrap()
}
fn near(a: V, w: &Value, case: usize, name: &str) {
    let expected: Vec<_> = if let Some(a) = w.as_array() {
        a.iter().map(|v| v.as_f64().unwrap()).collect()
    } else {
        vec![w.as_f64().unwrap()]
    };
    let actual = a.components();
    assert_eq!(actual.len(), expected.len(), "case {case} {name} length");
    for (a, b) in actual.into_iter().zip(expected) {
        assert!(
            (f64::from(a) - b).abs() <= 2e-5 * (1. + b.abs()),
            "case {case} {name}: {a} != {b}"
        );
    }
}
fn module(source: &str) -> wgpu::naga::Module {
    let m = wgpu::naga::front::wgsl::parse_str(source).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&m)
    .unwrap();
    m
}
#[test]
fn fresnel_mix_direct_compensation_and_separate_ibl_scattering_match_actual_three() {
    let fixture = fixture();
    assert_eq!(fixture["three"], "187");
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 3249);
    let m = module(WGSL);
    let avatar = module(include_str!("../../../shaders/avatar.wgsl"));
    for (i, c) in cases.iter().enumerate() {
        let p = &c["input"];
        let w = &c["output"];
        let dfg = vector(&w["dfg"]);
        let dielectric = vector(&w["dielectric_f0"]);
        let blended = vector(&w["blended_f0"]);
        let f90 = f(&w["f90"]);
        assert_eq!(w["dielectric_f0"], serde_json::json!([0.04, 0.04, 0.04]));
        assert_eq!(w["f90"], 1.);
        let ss = run(
            &m,
            "source_single_scatter",
            &[dfg.clone(), dielectric.clone(), f90.clone()],
        );
        let ms = run(
            &m,
            "source_multi_scatter",
            &[dfg.clone(), dielectric.clone(), f90.clone()],
        );
        let metal_ss = run(
            &m,
            "source_single_scatter",
            &[dfg.clone(), vector(&p["color"]), f90.clone()],
        );
        let metal_ms = run(
            &m,
            "source_multi_scatter",
            &[dfg.clone(), vector(&p["color"]), f90.clone()],
        );
        let compensation = run(&m, "source_direct_compensation", &[dfg, blended.clone()]);
        for (name, value) in [
            ("dielectric_ss", ss.clone()),
            ("dielectric_ms", ms.clone()),
            ("metallic_ss", metal_ss.clone()),
            ("metallic_ms", metal_ms.clone()),
            ("compensation", compensation.clone()),
        ] {
            near(value, &w[name], i, name);
        }
        // Existing source-qualified GGX helper has source Standard F90=1; no new BRDF
        // or extra environment is fabricated by the energy-conservation helpers.
        let brdf = run(
            &avatar,
            "ggx_brdf",
            &[
                blended,
                f(&p["rough"]),
                vector(&p["n"]),
                vector(&p["v"]),
                vector(&p["l"]),
            ],
        );
        near(brdf.clone(), &w["ggx"], i, "ggx");
        near(
            run(
                &m,
                "source_direct_diffuse",
                &[
                    vector(&p["n"]),
                    vector(&p["v"]),
                    vector(&p["l"]),
                    vector(&p["radiance"]),
                    vector(&w["diffuse"]),
                    dielectric,
                    f90,
                ],
            ),
            &w["direct_diffuse"],
            i,
            "direct_diffuse",
        );
        near(
            run(
                &m,
                "source_direct_specular",
                &[
                    vector(&p["n"]),
                    vector(&p["l"]),
                    vector(&p["radiance"]),
                    brdf,
                    compensation,
                ],
            ),
            &w["direct_specular"],
            i,
            "direct_specular",
        );
        let ambient = run(
            &m,
            "source_indirect_diffuse",
            &[
                vector(&p["ambient"]),
                vector(&w["diffuse"]),
                ss.clone(),
                ms.clone(),
            ],
        );
        near(ambient.clone(), &w["ambient_diffuse"], i, "ambient_diffuse");
        let ibl_diffuse = run(
            &m,
            "source_ibl_diffuse",
            &[
                vector(&p["ibl_irradiance"]),
                vector(&w["diffuse"]),
                ss.clone(),
                ms.clone(),
            ],
        );
        near(ibl_diffuse.clone(), &w["ibl_diffuse"], i, "ibl_diffuse");
        let ibl_specular = run(
            &m,
            "source_ibl_specular",
            &[
                vector(&p["ibl_radiance"]),
                vector(&p["ibl_irradiance"]),
                ss,
                ms,
                metal_ss,
                metal_ms,
                f(&p["metal"]),
            ],
        );
        near(ibl_specular.clone(), &w["ibl_specular"], i, "ibl_specular");
        let nv = V::float(p["v"][1].as_f64().unwrap());
        let occlusion = run(
            &m,
            "source_specular_occlusion",
            &[nv, f(&p["rough"]), f(&p["ao"])],
        )
        .components()[0];
        let ao = p["ao"].as_f64().unwrap() as f32;
        near(
            V::Vector(
                ambient
                    .components()
                    .iter()
                    .zip(ibl_diffuse.components())
                    .map(|(a, b)| (a + b) * ao)
                    .collect(),
            ),
            &w["occluded_diffuse"],
            i,
            "occluded_diffuse",
        );
        near(
            V::Vector(
                ibl_specular
                    .components()
                    .iter()
                    .map(|s| s * occlusion)
                    .collect(),
            ),
            &w["occluded_specular"],
            i,
            "occluded_specular",
        );
    }
}
fn half(v: u16) -> f32 {
    let exponent = i32::from((v >> 10) & 31);
    let mantissa = f32::from(v & 1023);
    assert_eq!(v >> 15, 0);
    assert_ne!(exponent, 31);
    if exponent == 0 {
        mantissa * 2f32.powi(-24)
    } else {
        (1. + mantissa / 1024.) * 2f32.powi(exponent - 15)
    }
}
fn sample(u: f32, v: f32) -> [f32; 2] {
    let x = u * 16. - 0.5;
    let y = v * 16. - 0.5;
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - x.floor();
    let fy = y - y.floor();
    let at = |x: i32, y: i32, c: usize| {
        let at = ((y.clamp(0, 15) * 16 + x.clamp(0, 15)) as usize * 2 + c) * 2;
        half(u16::from_le_bytes([DFG_HALF[at], DFG_HALF[at + 1]]))
    };
    std::array::from_fn(|c| {
        (at(ix, iy, c) * (1. - fx) + at(ix + 1, iy, c) * fx) * (1. - fy)
            + (at(ix, iy + 1, c) * (1. - fx) + at(ix + 1, iy + 1, c) * fx) * fy
    })
}
#[test]
fn authored_half_bits_and_source_sampler_coordinates_are_preserved() {
    let f = fixture();
    assert_eq!(DFG_SIZE, 16);
    assert_eq!(DFG_HALF.len(), 1024);
    assert_eq!(f["lut_half"].as_array().unwrap().len(), 512);
    for (i, v) in f["lut_half"].as_array().unwrap().iter().enumerate() {
        let bits = u16::from_le_bytes([DFG_HALF[i * 2], DFG_HALF[i * 2 + 1]]);
        assert_eq!(bits, v.as_u64().unwrap() as u16);
        assert!(half(bits).is_finite() && half(bits) >= 0.);
    }
    for texel in DFG_HALF.as_chunks::<4>().0 {
        let ess = half(u16::from_le_bytes([texel[0], texel[1]]))
            + half(u16::from_le_bytes([texel[2], texel[3]]));
        assert!(ess > 0. && ess.is_finite());
    }
    assert_eq!(
        f["lut_state"],
        serde_json::json!({"width":16,"height":16,"format":1030,"type":1016,"min":1006,"mag":1006,"wrap_s":1001,"wrap_t":1001,"mips":false,"flip_y":false})
    );
    for (i, c) in f["samples"].as_array().unwrap().iter().enumerate() {
        let sampled = sample(
            c["uv"][0].as_f64().unwrap() as f32,
            c["uv"][1].as_f64().unwrap() as f32,
        );
        for (a, b) in sampled.into_iter().zip(c["value"].as_array().unwrap()) {
            assert!((f64::from(a) - b.as_f64().unwrap()).abs() <= 2e-6);
        }
        near(V::Vector(sampled.to_vec()), &c["value"], i, "dfg sampler");
    }
    // No runtime model/camera/material bindings or GPU resources in this inactive module.
    assert!(!WGSL.contains("@group"));
    assert!(!WGSL.contains("@binding"));
}
