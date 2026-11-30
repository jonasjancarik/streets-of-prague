#[path = "support/shader_math.rs"]
mod shader_math;
use serde_json::Value;
use shader_math::{Value as V, run};
use sop_render::{
    atmosphere::{SourceAtmosphereInput, SourceSkyFrame, source_sky},
    lighting::{GradeTune, LightTune, LightingWeather, SourceLightingInput},
    sky_composition::{
        self, FairCloudBranch, SkyRay, SkySamplePlan, SkySamples, compose_sky,
        compose_sky_with_star_seed,
    },
};
fn fixture() -> Value {
    serde_json::from_slice(
        &sop_world::unpack(include_bytes!(
            "../../../tests/fixtures/sky-composition.json.gz"
        ))
        .unwrap(),
    )
    .unwrap()
}
fn a<const N: usize>(v: &Value) -> [f64; N] {
    std::array::from_fn(|i| v[i].as_f64().unwrap())
}
fn frame(c: &Value) -> SourceSkyFrame {
    let i = &c["input"];
    let w = &i["weather"];
    let n = |v: &Value, k: &str| v[k].as_f64().unwrap();
    source_sky(
        SourceAtmosphereInput {
            lighting: SourceLightingInput {
                sec_of_day: n(i, "sec_of_day"),
                day_of_year: n(i, "day_of_year"),
                weather: LightingWeather {
                    cloud: n(w, "cloud"),
                    mist: n(w, "mist"),
                    cover: n(w, "cover"),
                    flash: n(w, "flash"),
                },
                street: i["street"].as_bool().unwrap(),
                real_seconds: n(i, "real_seconds"),
                curve: i["curve"].as_bool().unwrap(),
            },
            rain: n(w, "rain"),
            storm: n(w, "storm"),
            snow: n(w, "snow"),
            sky_height: n(i, "sky_height"),
            eye_reach: n(i, "eye_reach"),
            mist_haze: n(i, "mist_haze"),
            show_dome: i["show_dome"].as_bool().unwrap(),
        },
        LightTune::SOURCE,
        GradeTune::SOURCE,
    )
    .unwrap()
}
fn ray(c: &Value) -> SkyRay {
    SkyRay {
        direction: a(&c["direction"]),
        over: a(&c["over"]),
    }
}
fn samples(c: &Value) -> SkySamples {
    SkySamples {
        deck_noise: a(&c["deck_noise"]),
        bank: std::array::from_fn(|i| a(&c["bank"][i])),
        cloud: a(&c["cloud"]),
        bank_ready: c["bank_ready"].as_bool().unwrap(),
    }
}
fn near64(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-11 * (1. + b.abs()), "{a} != {b}");
}
fn vec64<const N: usize>(a: [f64; N], b: &Value) {
    assert_eq!(N, b.as_array().unwrap().len());
    for (a, b) in a.iter().zip(b.as_array().unwrap()) {
        near64(*a, b.as_f64().unwrap());
    }
}
fn v(x: &Value) -> V {
    let a = x.as_array().unwrap();
    if a.len() == 1 {
        V::float(a[0].as_f64().unwrap())
    } else {
        V::vector(&a.iter().map(|x| x.as_f64().unwrap()).collect::<Vec<_>>())
    }
}
fn near32(a: V, b: &Value) {
    let a = a.components();
    let b = b.as_array().unwrap();
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(b) {
        let b = b.as_f64().unwrap();
        assert!(
            (f64::from(*a) - b).abs() <= 4e-5 * (1. + b.abs()),
            "{a} != {b}"
        );
    }
}
#[test]
fn full_actual_source_sky_composition_and_sample_plan_match() {
    let f = fixture();
    assert_eq!(f["three"], "187");
    assert_eq!(f["cases"].as_array().unwrap().len(), 2400);
    assert_eq!(f["stars"].as_array().unwrap().len(), 12);
    let mut branches = [0; 3];
    let mut visible_stars = 0;
    let mut hdr = false;
    for c in f["cases"].as_array().unwrap() {
        let frame = frame(&c["frame"]);
        let ray = ray(&c["ray"]);
        let samples = samples(&c["samples"]);
        let plan = SkySamplePlan::new(&frame, ray, samples.bank_ready).unwrap();
        let o = &c["output"];
        hdr |= o["rgba"].as_array().unwrap()[..3]
            .iter()
            .any(|x| x.as_f64().unwrap() > 1.);
        assert_eq!(o["noise_uv"].as_array().unwrap().len(), 4);
        vec64(compose_sky(&frame, ray, samples).unwrap(), &o["rgba"]);
        vec64(
            compose_sky_with_star_seed(&frame, ray, samples, o["seed"].as_f64().unwrap()).unwrap(),
            &o["rgba"],
        );
        near64(
            sky_composition::source_hash12(plan.star_hash_input),
            o["seed"].as_f64().unwrap(),
        );
        for (uv, b) in plan
            .deck_noise_uv
            .iter()
            .zip(o["noise_uv"].as_array().unwrap())
        {
            vec64(*uv, b);
        }
        match plan.branch {
            FairCloudBranch::Skipped => {
                branches[0] += 1;
                assert!(o["bank_uv"].as_array().unwrap().is_empty());
                assert!(o["cloud_uv"].as_array().unwrap().is_empty());
            }
            FairCloudBranch::ReadyBank => {
                assert_eq!(o["bank_uv"].as_array().unwrap().len(), 4);
                assert_eq!(o["cloud_uv"].as_array().unwrap().len(), 2);
                branches[1] += 1;
                for (uv, b) in plan.bank_uv.iter().zip(o["bank_uv"].as_array().unwrap()) {
                    vec64(*uv, b);
                }
                for (uv, b) in plan.cloud_uv[..2]
                    .iter()
                    .zip(o["cloud_uv"].as_array().unwrap())
                {
                    vec64(*uv, b);
                }
                near64(plan.bank_weights.iter().sum(), 1.);
            }
            FairCloudBranch::LoadingFallback => {
                assert_eq!(o["cloud_uv"].as_array().unwrap().len(), 1);
                branches[2] += 1;
                assert!(o["bank_uv"].as_array().unwrap().is_empty());
                vec64(plan.cloud_uv[2], &o["cloud_uv"][0]);
            }
        }
        if o["locals"]["star"][0].as_f64().unwrap() > 0. {
            visible_stars += 1;
        }
    }
    assert!(branches.into_iter().all(|n| n > 0));
    assert!(visible_stars > 0);
    assert!(hdr, "source HDR highlights must not be clamped/graded here");
}
#[test]
fn continuous_helpers_and_separate_discrete_hash_match_actual_f32_source_operations() {
    let f = fixture();
    let module = wgpu::naga::front::wgsl::parse_str(&format!(
        "{}\n{}",
        sop_render::sky_textures::WGSL,
        sky_composition::WGSL
    ))
    .unwrap();
    wgpu::naga::valid::Validator::new(
        wgpu::naga::valid::ValidationFlags::all(),
        wgpu::naga::valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
    for c in f["hash_cases"].as_array().unwrap() {
        let actual = run(&module, "sky_hash12", &[v(&c["p"])]).components()[0];
        assert_eq!(
            actual.to_bits(),
            (c["f32"].as_f64().unwrap() as f32).to_bits()
        );
    }
    assert_eq!(f["classification_differences"], 208);
    // Source f64 vs per-operation f32 crosses the discrete threshold: do not hide
    // this with an RGB tolerance or claim a GPU-independent star catalogue.
    for c in f["cases"].as_array().unwrap() {
        let u = &c["frame"]["output"]["dome"];
        let o = &c["f32"];
        let l = &o["locals"];
        let s = &o["stages"];
        let rgb = |k: &str| v(&u[k]);
        let scalar = |k: &str| v(&l[k]);
        let d = v(&l["d"]);
        let sun = V::vector(&a::<4>(&u["sun"])[..3]);
        near32(
            run(&module, "sky_sunward", &[d.clone(), sun.clone()]),
            &l["sunward"],
        );
        near32(
            run(
                &module,
                "sky_base",
                &[
                    d.clone(),
                    sun,
                    rgb("zenith"),
                    rgb("horizon"),
                    rgb("dusk"),
                    rgb("glow"),
                    V::float(u["air"][3].as_f64().unwrap()),
                ],
            ),
            &s[1],
        );
        near32(
            run(&module, "sky_deck_noise", &[v(&c["samples"]["deck_noise"])]),
            &l["deckNoise"],
        );
        near32(
            run(
                &module,
                "sky_deck",
                &[scalar("deckNoise"), V::float(u["air"][1].as_f64().unwrap())],
            ),
            &l["deck"],
        );
        near32(
            run(
                &module,
                "sky_deck_shade",
                &[scalar("deckNoise"), V::float(u["air"][1].as_f64().unwrap())],
            ),
            &l["deckShade"],
        );
        near32(
            run(
                &module,
                "sky_deck_color",
                &[rgb("cloudLit"), rgb("cloudBase"), scalar("deckShade")],
            ),
            &l["deckColor"],
        );
        near32(
            run(
                &module,
                "sky_deck_blend",
                &[
                    v(&s[1]),
                    rgb("horizon"),
                    scalar("deckColor"),
                    scalar("distanceHaze"),
                    scalar("deck"),
                ],
            ),
            &s[2],
        );
        near32(
            run(
                &module,
                "sky_fair_cloud",
                &[
                    rgb("cloudLit"),
                    rgb("cloudBase"),
                    rgb("dusk"),
                    rgb("glow"),
                    scalar("sunward"),
                    V::float(u["air"][3].as_f64().unwrap()),
                    scalar("lit"),
                    scalar("mu"),
                ],
            ),
            &l["cloud"],
        );
        near32(
            run(
                &module,
                "sky_fair_blend",
                &[
                    v(&s[2]),
                    rgb("horizon"),
                    scalar("cloud"),
                    scalar("distanceHaze"),
                    scalar("fair"),
                ],
            ),
            &s[3],
        );
        near32(
            run(
                &module,
                "sky_disc",
                &[
                    v(&s[3]),
                    rgb("disc"),
                    rgb("sun"),
                    d.clone(),
                    scalar("cover"),
                ],
            ),
            &s[4],
        );
        near32(
            run(&module, "sky_star", &[d.clone(), scalar("seed")]),
            &l["star"],
        );
        near32(
            run(
                &module,
                "sky_stars",
                &[
                    v(&s[4]),
                    scalar("star"),
                    V::float(u["air"][2].as_f64().unwrap()),
                    scalar("cover"),
                    d.clone(),
                ],
            ),
            &s[5],
        );
        near32(
            run(&module, "sky_horizon", &[v(&s[5]), rgb("horizon"), d]),
            &o["rgba"],
        );
    }
}
#[test]
fn explicit_perspective_samples_match_three_raycaster_and_background_sphere() {
    let f = fixture();
    let module = wgpu::naga::front::wgsl::parse_str(&format!(
        "{}\n{}",
        sop_render::sky_textures::WGSL,
        sky_composition::WGSL
    ))
    .unwrap();
    assert_eq!(f["cameras"].as_array().unwrap().len(), 48);
    for c in f["cameras"].as_array().unwrap() {
        let matrix = |k: &str| {
            std::array::from_fn(|col| {
                std::array::from_fn(|row| c[k][col * 4 + row].as_f64().unwrap())
            })
        };
        let e = &c["extent"];
        let m = |k: &str| {
            V::Matrix(
                (0..4)
                    .map(|col| {
                        (0..4)
                            .map(|row| c[k][col * 4 + row].as_f64().unwrap() as f32)
                            .collect()
                    })
                    .collect(),
            )
        };
        near32(
            run(
                &module,
                "sky_perspective_ray",
                &[
                    m("inverse_projection"),
                    m("camera_world"),
                    v(&c["sample"]),
                    v(&c["extent"]),
                ],
            ),
            &c["direction"],
        );
        let ray = SkyRay::perspective(
            matrix("inverse_projection"),
            matrix("camera_world"),
            a(&c["sample"]),
            [e[0].as_u64().unwrap() as u32, e[1].as_u64().unwrap() as u32],
        )
        .unwrap();
        for (a, b) in ray.direction.iter().zip(a::<3>(&c["direction"])) {
            assert!((*a - b).abs() < 2e-10, "{a} != {b}");
        }
        // Authored Float32 sphere vertices normalize before interpolation; allow the
        // measured vertex quantization, not arbitrary camera-ray error.
        for (a, b) in ray.direction.iter().zip(a::<3>(&c["sphere_direction"])) {
            assert!((*a - b).abs() < 1e-7);
        }
        vec64(ray.over, &c["over"]);
    }
}
#[test]
fn invalid_degenerate_inputs_fail_and_show_dome_policy_is_independent() {
    let f = fixture();
    let c = &f["cases"][0];
    let mut frame = frame(&c["frame"]);
    let mut ray = ray(&c["ray"]);
    let mut s = samples(&c["samples"]);
    let expected = compose_sky(&frame, ray, s).unwrap();
    frame.atmosphere.show_dome = !frame.atmosphere.show_dome;
    assert_eq!(expected, compose_sky(&frame, ray, s).unwrap());
    for d in [[0.; 3], [0., 1., 0.], [0., -1., 0.], [f64::NAN, 1., 0.]] {
        ray.direction = d;
        assert!(compose_sky(&frame, ray, s).is_err());
    }
    ray = ray_from(c);
    s.deck_noise[0] = 1.001;
    assert!(compose_sky(&frame, ray, s).is_err());
    s = samples(&c["samples"]);
    assert!(compose_sky_with_star_seed(&frame, ray, s, 1.).is_err());
    let camera = &f["cameras"][0];
    let m = |k: &str| {
        std::array::from_fn(|col| {
            std::array::from_fn(|row| camera[k][col * 4 + row].as_f64().unwrap())
        })
    };
    let projection = m("inverse_projection");
    let world = m("camera_world");
    assert!(SkyRay::perspective(projection, world, [0., 0.], [0, 1]).is_err());
    assert!(SkyRay::perspective(projection, world, [-1., 0.], [100, 100]).is_err());
    let mut scaled = world;
    scaled[0][0] *= 2.;
    assert!(SkyRay::perspective(projection, scaled, [0., 0.], [100, 100]).is_err());
    let mut ortho = projection;
    ortho[2][2] = 1.;
    assert!(SkyRay::perspective(ortho, world, [0., 0.], [100, 100]).is_err());
}
fn ray_from(c: &Value) -> SkyRay {
    ray(&c["ray"])
}
