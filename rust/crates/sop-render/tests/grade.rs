//! Pure current-grade/output qualification; no adapter, frame target or GPU.
#[path = "support/shader_math.rs"]
mod shader_math;
use serde_json::Value;
use shader_math::{Value as V, run};
use sop_render::{
    grade::{GradeUniform, WGSL},
    lighting::{GradeTune, LightTune, LightingWeather, SourceLightingInput, source_lighting},
};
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
fn near(a: V, w: &Value, i: usize, key: &str) {
    let a = a.components();
    let w = w.as_array().unwrap();
    assert_eq!(a.len(), w.len());
    for (a, b) in a.into_iter().zip(w) {
        let b = b.as_f64().unwrap();
        assert!(
            (f64::from(a) - b).abs() <= 3e-5 * (1. + b.abs()),
            "case {i} {key}: {a} != {b}"
        );
    }
}
fn args(p: &Value, color: &Value) -> [V; 7] {
    [
        vector(color),
        f(&p["exposure"]),
        vector(&p["look"]["shadow"]),
        vector(&p["look"]["light"]),
        f(&p["look"]["sat"]),
        f(&p["look"]["contrast"]),
        V::Bool(p["look_enabled"].as_bool().unwrap()),
    ]
}
#[test]
fn actual_source_filmic_look_bypass_alpha_and_transfer_match_inactive_wgsl() {
    let fixture: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!("../../../tests/fixtures/grade.json.gz")).unwrap(),
    )
    .unwrap();
    assert_eq!(fixture["three"], "187");
    let module = wgpu::naga::front::wgsl::parse_str(WGSL).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 1760);
    for (i, c) in cases.iter().enumerate() {
        let p = &c["input"];
        let color = &p["color"];
        near(
            run(&module, "source_render_output", &args(p, color)),
            &c["output"],
            i,
            "output",
        );
        let rgb = serde_json::json!(color.as_array().unwrap()[..3]);
        near(
            run(&module, "source_grade_rgb", &args(p, &rgb)),
            &c["grade"],
            i,
            "grade",
        );
    }
    for (i, c) in fixture["transfer"].as_array().unwrap().iter().enumerate() {
        near(
            run(&module, "source_srgb_encode", &[vector(&c["linear"])]),
            &c["encoded"],
            i,
            "OETF",
        );
    }
    for (i, c) in fixture["blends"].as_array().unwrap().iter().enumerate() {
        let p = &c["input"];
        let mut hdr = c["hdr"].as_array().unwrap().clone();
        hdr.push(serde_json::json!(1.));
        let result = run(
            &module,
            "source_render_output",
            &args(p, &serde_json::json!(hdr)),
        );
        near(result, &c["correct"], i, "blend before grade");
        let difference = c["correct"].as_array().unwrap()[..3]
            .iter()
            .zip(c["incorrect"].as_array().unwrap())
            .map(|(a, b)| (a.as_f64().unwrap() - b.as_f64().unwrap()).abs())
            .fold(0., f64::max);
        assert!(
            difference > 0.02,
            "blend control must catch per-material tone mapping"
        );
    }
    assert!(!WGSL.contains("@group"));
    assert!(!WGSL.contains("@fragment"));
}
fn snapshot() -> sop_render::lighting::SourceLightingSnapshot {
    source_lighting(
        SourceLightingInput {
            sec_of_day: 43200.,
            day_of_year: 172.,
            weather: LightingWeather {
                cloud: 0.,
                mist: 0.,
                cover: 0.,
                flash: 0.,
            },
            street: true,
            real_seconds: 0.,
            curve: true,
        },
        LightTune::SOURCE,
        GradeTune::SOURCE,
    )
    .unwrap()
}
#[test]
fn grade48_copies_exposure_once_and_look_controls_without_new_binding() {
    let s = snapshot();
    let grade = GradeUniform::current_from_snapshot(&s, true).unwrap();
    assert_eq!(std::mem::size_of::<GradeUniform>(), 48);
    assert_eq!(grade.upload_bytes(), 48);
    let fields: &[[f32; 4]] = bytemuck::cast_slice(grade.bytes());
    assert_eq!(fields[0], [s.exposure as f32, 1., 0., 0.]);
    assert_eq!(
        fields[1],
        [
            s.look.shadow[0] as f32,
            s.look.shadow[1] as f32,
            s.look.shadow[2] as f32,
            s.look.sat as f32
        ]
    );
    assert_eq!(
        fields[2],
        [
            s.look.light[0] as f32,
            s.look.light[1] as f32,
            s.look.light[2] as f32,
            s.look.contrast as f32
        ]
    );
    let off = GradeUniform::current_from_snapshot(&s, false).unwrap();
    let fields: &[[f32; 4]] = bytemuck::cast_slice(off.bytes());
    assert_eq!(fields[0][1], 0.);
    for invalid in [f64::NAN, f64::INFINITY, f64::MAX, 1e-100] {
        let mut bad = s;
        bad.exposure = invalid;
        assert!(GradeUniform::current_from_snapshot(&bad, true).is_err());
    }
    let mut bad = s;
    bad.look.contrast = -0.6;
    assert!(GradeUniform::current_from_snapshot(&bad, true).is_err());
    let mut bypass = s;
    bypass.exposure = -1.;
    assert!(GradeUniform::current_from_snapshot(&bypass, true).is_ok());
}
