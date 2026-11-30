//! Actual reference Chrome Sky/main/Fog CPU states; no scene/device.
#[path = "support/shader_math.rs"]
mod shader_math;
use serde_json::Value;
use shader_math::{Value as V, run};
use sop_render::{
    atmosphere::{self, SourceAtmosphereInput},
    lighting::{GradeTune, LightTune, LightingWeather, SourceLightingInput},
};
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap()
}
fn input(v: &Value) -> SourceAtmosphereInput {
    let w = &v["weather"];
    SourceAtmosphereInput {
        lighting: SourceLightingInput {
            sec_of_day: n(v, "sec_of_day"),
            day_of_year: n(v, "day_of_year"),
            weather: LightingWeather {
                cloud: n(w, "cloud"),
                mist: n(w, "mist"),
                cover: n(w, "cover"),
                flash: n(w, "flash"),
            },
            street: v["street"].as_bool().unwrap(),
            real_seconds: n(v, "real_seconds"),
            curve: v["curve"].as_bool().unwrap(),
        },
        rain: n(w, "rain"),
        storm: n(w, "storm"),
        snow: n(w, "snow"),
        sky_height: n(v, "sky_height"),
        eye_reach: n(v, "eye_reach"),
        mist_haze: n(v, "mist_haze"),
        show_dome: v["show_dome"].as_bool().unwrap(),
    }
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() <= 3e-12 * (1. + b.abs()), "{a} != {b}");
}
fn vector<const N: usize>(a: [f64; N], b: &Value) {
    assert_eq!(b.as_array().unwrap().len(), N);
    for (a, b) in a.into_iter().zip(b.as_array().unwrap()) {
        near(a, b.as_f64().unwrap());
    }
}
fn fixture() -> Value {
    serde_json::from_slice(
        &sop_world::unpack(include_bytes!("../../../tests/fixtures/atmosphere.json.gz")).unwrap(),
    )
    .unwrap()
}
#[test]
fn full_cpu_dome_and_fog_inputs_preserve_actual_chrome_source_order() {
    let f = fixture();
    assert_eq!(f["three"], "187");
    assert_eq!(f["chrome"]["version"]["product"], "Chrome/158.0.8127.89");
    assert_eq!(f["comparison"]["float32_differences"], 0);
    let cases = f["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 1718);
    for (case, c) in cases.iter().enumerate() {
        let a = atmosphere::source_sky(input(&c["input"]), LightTune::SOURCE, GradeTune::SOURCE)
            .unwrap()
            .atmosphere;
        let w = &c["output"];
        for (i, a) in a.fog.color.into_iter().enumerate() {
            let b = w["fog"]["color"][i].as_f64().unwrap();
            assert!(
                (a - b).abs() <= 3e-12 * (1. + b.abs()),
                "case {case} fog component{i}: {a}!={b}; {:?}",
                c["input"]
            );
        }
        vector(a.fog.color, &w["fog"]["color"]);
        near(a.fog.near, n(&w["fog"], "near"));
        near(a.fog.far, n(&w["fog"], "far"));
        assert_eq!(a.fog.enabled, w["fog"]["enabled"].as_bool().unwrap());
        for (key, v) in [
            ("zenith", a.dome.zenith),
            ("horizon", a.dome.horizon),
            ("cloudLit", a.dome.cloud_lit),
            ("cloudBase", a.dome.cloud_base),
            ("disc", a.dome.disc),
            ("glow", a.dome.glow),
            ("dusk", a.dome.dusk),
        ] {
            vector(v, &w["dome"][key]);
        }
        for (key, v) in [
            ("sun", a.dome.sun),
            ("shade", a.dome.shade),
            ("air", a.dome.air),
        ] {
            vector(v, &w["dome"][key]);
        }
        vector(a.haze, &w["haze"]);
        vector(a.tint, &w["tint"]);
        vector(a.plain_background, &w["plain_background"]);
        near(a.murk, n(w, "murk"));
        assert_eq!(a.show_dome, w["show_dome"].as_bool().unwrap());
    }
}
fn v(v: &Value) -> V {
    V::vector(
        &v.as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect::<Vec<_>>(),
    )
}
#[test]
fn source_view_depth_fog_is_hdr_alpha_preserving_and_matches_wgsl() {
    let f = fixture();
    let module = wgpu::naga::front::wgsl::parse_str(atmosphere::FOG_WGSL).unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    for c in f["fog_samples"].as_array().unwrap() {
        let i = c["case"].as_u64().unwrap() as usize;
        let state = atmosphere::source_sky(
            input(&f["cases"][i]["input"]),
            LightTune::SOURCE,
            GradeTune::SOURCE,
        )
        .unwrap()
        .atmosphere
        .fog;
        let depth = n(c, "depth");
        near(state.factor(depth).unwrap(), n(c, "factor"));
        let rgba: [f64; 4] = c["rgba"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap())
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        vector(state.blend(rgba, depth).unwrap(), &c["output"]);
        let factor = run(
            &module,
            "atmosphere_fog_factor",
            &[
                V::float(depth),
                V::float(state.near),
                V::float(state.far),
                V::Bool(state.enabled),
            ],
        );
        assert!((f64::from(factor.components()[0]) - n(c, "factor")).abs() < 3e-5);
        let output = run(
            &module,
            "atmosphere_fog",
            &[v(&c["rgba"]), V::vector(&state.color), factor],
        )
        .components();
        for (a, b) in output.into_iter().zip(c["output"].as_array().unwrap()) {
            assert!((f64::from(a) - b.as_f64().unwrap()).abs() < 3e-5);
        }
    }
    for c in f["cameras"].as_array().unwrap() {
        near(n(c, "view_depth"), n(c, "clip_w"));
    }
}
#[test]
fn no_fabricated_view_defaults_or_equal_edge_undefined_admission() {
    let f = fixture();
    let mut i = input(&f["cases"][0]["input"]);
    i.lighting.weather = LightingWeather {
        cloud: 0.,
        mist: 0.,
        cover: 0.,
        flash: 0.,
    };
    i.rain = 0.;
    i.snow = 0.;
    i.storm = 0.;
    i.lighting.street = false;
    let off = atmosphere::source_sky(i, LightTune::SOURCE, GradeTune::SOURCE)
        .unwrap()
        .atmosphere
        .fog;
    assert!(!off.enabled);
    assert!(off.factor(100000.).is_err());
    i.lighting.street = true;
    let street = atmosphere::source_sky(i, LightTune::SOURCE, GradeTune::SOURCE)
        .unwrap()
        .atmosphere;
    assert_eq!(street.fog.near, 120.);
    assert_eq!(street.fog.far, i.eye_reach);
    assert_ne!(street.fog.color, street.haze);
    i.eye_reach = 0.;
    assert!(atmosphere::source_sky(i, LightTune::SOURCE, GradeTune::SOURCE).is_err());
}
