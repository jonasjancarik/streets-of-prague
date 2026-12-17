//! Actual source Sky.update CPU oracle, no adapter or device.
use serde_json::Value;
use sop_render::lighting::{
    GradeTune, LightTune, LightingWeather, SourceLightingInput, SourceLightingSnapshot,
    source_lighting,
};
fn n(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap()
}
fn input(v: &Value) -> SourceLightingInput {
    let w = &v["weather"];
    SourceLightingInput {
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
    }
}
fn near(a: f64, b: f64, case: usize, key: &str) {
    assert!(
        (a - b).abs() <= 2e-12 * (1. + b.abs()),
        "case {case} {key}: {a} != {b}"
    );
}
fn check(s: SourceLightingSnapshot, w: &Value, case: usize) {
    for (key, value) in [
        ("elevation", s.elevation),
        ("azimuth", s.azimuth),
        ("exposure", s.exposure),
        ("night", s.night),
        ("dark", s.dark),
        ("windows", s.windows),
    ] {
        near(value, n(w, key), case, key);
    }
    for (key, v) in [
        ("offset", s.offset),
        ("sun_direction", s.sun_direction),
        ("sun_radiance", s.sun_radiance),
        ("hemi_sky", s.hemi_sky),
        ("hemi_ground", s.hemi_ground),
        ("sky_ref", s.sky_ref),
        ("street_ref", s.street_ref),
        ("cloud", s.cloud),
    ] {
        for (a, b) in v.into_iter().zip(w[key].as_array().unwrap()) {
            near(a, b.as_f64().unwrap(), case, key);
        }
    }
    for (key, v) in [("shadow", s.look.shadow), ("light", s.look.light)] {
        for (a, b) in v.into_iter().zip(w["look"][key].as_array().unwrap()) {
            near(a, b.as_f64().unwrap(), case, key);
        }
    }
    near(s.look.sat, n(&w["look"], "sat"), case, "look.sat");
    near(
        s.look.contrast,
        n(&w["look"], "contrast"),
        case,
        "look.contrast",
    );
}
#[test]
fn source_sky_colors_hemisphere_refs_exposure_and_cloud_clocks_match() {
    let fixture: Value = serde_json::from_slice(
        &sop_world::unpack(include_bytes!("../../../tests/fixtures/lighting-e0af0444.json.gz")).unwrap(),
    )
    .unwrap();
    assert_eq!(fixture["three"], "187");
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 2920);
    for (i, c) in cases.iter().enumerate() {
        let l = &c["light"];
        let g = &c["tune"];
        let light = LightTune {
            fill: n(l, "fill"),
            bounce: n(l, "bounce"),
            sun: n(l, "sun"),
            sky: n(l, "sky"),
        };
        let grade = GradeTune {
            exposure: n(g, "exposure"),
            look: n(g, "look"),
            sat: n(g, "sat"),
            contrast: n(g, "contrast"),
        };
        check(
            source_lighting(input(&c["input"]), light, grade).unwrap(),
            &c["output"],
            i,
        );
    }
    // Stateless/reordered evaluations cannot retain a prior weather/view/tune.
    for &i in &[2919, 900, 0, 900, 2880, 1] {
        let c = &cases[i];
        let l = &c["light"];
        let g = &c["tune"];
        check(
            source_lighting(
                input(&c["input"]),
                LightTune {
                    fill: n(l, "fill"),
                    bounce: n(l, "bounce"),
                    sun: n(l, "sun"),
                    sky: n(l, "sky"),
                },
                GradeTune {
                    exposure: n(g, "exposure"),
                    look: n(g, "look"),
                    sat: n(g, "sat"),
                    contrast: n(g, "contrast"),
                },
            )
            .unwrap(),
            &c["output"],
            i,
        );
    }
}
fn clear() -> SourceLightingInput {
    SourceLightingInput {
        sec_of_day: 43200.,
        day_of_year: 172.,
        weather: LightingWeather {
            cloud: 0.,
            mist: 0.,
            cover: 0.,
            flash: 0.,
        },
        street: false,
        real_seconds: 0.,
        curve: true,
    }
}
#[test]
fn source_order_clocks_and_invalid_inputs_are_explicit() {
    let a = source_lighting(clear(), LightTune::SOURCE, GradeTune::SOURCE).unwrap();
    let b = source_lighting(
        SourceLightingInput {
            street: true,
            real_seconds: 9999.,
            ..clear()
        },
        LightTune::SOURCE,
        GradeTune::SOURCE,
    )
    .unwrap();
    assert_eq!(a.sky_ref, b.sky_ref);
    assert_eq!(a.street_ref, b.street_ref);
    assert_eq!(a.sun_radiance, b.sun_radiance);
    assert_eq!(a.cloud[2], 0.6);
    assert_ne!(a.cloud[..2], b.cloud[..2]);
    for i in 0..3 {
        near(b.hemi_sky[i], a.hemi_sky[i] * 1.3, 0, "street fill");
        near(b.hemi_ground[i], a.hemi_ground[i] * 1.3, 0, "street fill");
    }
    for bad in [
        SourceLightingInput {
            sec_of_day: 86400.,
            ..clear()
        },
        SourceLightingInput {
            day_of_year: 0.,
            ..clear()
        },
        SourceLightingInput {
            real_seconds: f64::NAN,
            ..clear()
        },
        SourceLightingInput {
            real_seconds: f64::MAX,
            ..clear()
        },
        SourceLightingInput {
            weather: LightingWeather {
                cloud: 1.1,
                ..clear().weather
            },
            ..clear()
        },
    ] {
        assert!(source_lighting(bad, LightTune::SOURCE, GradeTune::SOURCE).is_err());
    }
    assert!(
        source_lighting(
            clear(),
            LightTune {
                sky: 0.,
                ..LightTune::SOURCE
            },
            GradeTune::SOURCE
        )
        .is_err()
    );
}
