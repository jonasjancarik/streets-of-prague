#[path = "support/shader_math.rs"]
mod shader_math;
use serde_json::Value;
use shader_math::{Value as V, run};
use sop_render::{
    atmosphere::{SourceAtmosphereInput, SourceSkyFrame, source_sky},
    lighting::{GradeTune, LightTune, LightingWeather, SourceLightingInput},
    sky_composition::{self, SkyRay, SkySeen, compose_sky, compose_sky_with_star_seed, see_sky},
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
    let mut frame = source_sky(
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
    .unwrap();
    // The clear high sun has a colour of our own (tests/lighting.rs); the composition is
    // still compared under the source's.
    let dome = &c["output"]["dome"];
    frame.atmosphere.dome.disc = a(&dome["disc"]);
    frame.atmosphere.dome.glow = a(&dome["glow"]);
    frame
}
fn ray(c: &Value) -> SkyRay {
    SkyRay {
        direction: a(&c["direction"]),
        over: a(&c["over"]),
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
fn bank() -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../public/e0af0444/cloud-bank.webp");
    sop_render::sky_textures::PreparedSkyTextures::decode(&std::fs::read(path).unwrap(), 4096)
        .unwrap()
        .bank_rgba()
        .to_vec()
}
fn weather(hour: f64, cloud: f64) -> SourceSkyFrame {
    source_sky(
        SourceAtmosphereInput {
            lighting: SourceLightingInput {
                sec_of_day: hour * 3600.,
                day_of_year: 172.,
                weather: LightingWeather {
                    cloud,
                    mist: 0.,
                    cover: 0.,
                    flash: 0.,
                },
                street: true,
                real_seconds: 0.,
                curve: true,
            },
            rain: 0.,
            storm: 0.,
            snow: 0.,
            sky_height: 300.,
            eye_reach: 400.,
            mist_haze: 0.06,
            show_dome: true,
        },
        LightTune::SOURCE,
        GradeTune::SOURCE,
    )
    .unwrap()
}
fn direction(heading: f64, height: f64) -> [f64; 3] {
    let (h, e) = (heading.to_radians(), height.to_radians());
    [h.sin() * e.cos(), e.sin(), -h.cos() * e.cos()]
}
#[test]
fn colours_follow_the_clouds_and_empty_sky_matches_the_source() {
    let f = fixture();
    let (mut skies, mut stars) = (0, 0);
    for c in f["cases"].as_array().unwrap() {
        // The native game's own light has moved on from the fixture's, so take the colours there.
        let mut frame = frame(&c["frame"]);
        let source = &c["frame"]["output"]["dome"];
        let dome = &mut frame.atmosphere.dome;
        for (to, name) in [
            (&mut dome.zenith, "zenith"),
            (&mut dome.horizon, "horizon"),
            (&mut dome.dusk, "dusk"),
            (&mut dome.glow, "glow"),
            (&mut dome.disc, "disc"),
        ] {
            *to = a(&source[name]);
        }
        (dome.sun, dome.air) = (a(&source["sun"]), a(&source["air"]));
        let (ray, seed) = (ray(&c["ray"]), c["output"]["seed"].as_f64().unwrap());
        let d: [f64; 3] = a(&c["f32"]["locals"]["d"]);
        if frame.atmosphere.dome.air[2] > 0. {
            let seen = SkySeen::default();
            assert_eq!(
                compose_sky(&frame, ray, seen).unwrap(),
                compose_sky_with_star_seed(&frame, ray, seen, seed).unwrap()
            );
        }
        // Without clouds, above the haze on the horizon, nothing of the source's sky changed.
        let stages = &c["f32"]["stages"];
        if d[1] > 0.06 && frame.atmosphere.dome.air[2] == 0. {
            let sky = compose_sky_with_star_seed(&frame, ray, SkySeen::default(), seed).unwrap();
            let base: [f64; 3] = a(&stages[1]);
            if frame.atmosphere.dome.disc.iter().all(|x| *x == 0.) {
                for i in 0..3 {
                    assert!(
                        (sky[i] - base[i]).abs() < 1e-4 * (1. + base[i]),
                        "{sky:?} {base:?}"
                    );
                }
                skies += 1;
            }
        }
        stars += usize::from(c["f32"]["locals"]["star"][0].as_f64().unwrap() > 0.);
    }
    assert!(skies > 0 && stars > 0, "{skies} {stars}");
}
#[test]
fn clouds_stand_over_their_shadows_and_the_clock_starts_again_unseen() {
    let bank = bank();
    let frame = weather(13., 0.);
    let sun = frame.atmosphere.dome.shade;
    let (mut shaded, mut lit) = ((0., 0), (0., 0));
    for i in 0..900 {
        let over = [
            f64::from(i % 30) * 331. - 4900.,
            f64::from(i / 30) * 277. - 4100.,
        ];
        let uv = [over[0] / 2400., over[1] / 2400.];
        let rank = sop_render::sky_textures::sample_linear::<1>(
            sop_render::shared_lighting::CLOUD_R8,
            [256, 256],
            uv,
            true,
        )
        .unwrap()[0];
        let ray = SkyRay {
            direction: [sun[0], sun[1], sun[2]],
            over,
        };
        let cover = see_sky(&frame, ray, &bank).unwrap().fair[0];
        let sum = if rank > 0.66 {
            &mut shaded
        } else if rank < 0.56 {
            &mut lit
        } else {
            continue;
        };
        sum.0 += cover;
        sum.1 += 1;
    }
    let (shaded, lit) = (shaded.0 / f64::from(shaded.1), lit.0 / f64::from(lit.1));
    assert!(
        shaded > 0.75 && lit < 0.2,
        "sun covered over shade {shaded}, over sunlit ground {lit}"
    );
    for cloud in [0., 0.35, 0.85] {
        let (mut before, mut after) = (weather(13., cloud), weather(13., cloud));
        before.lighting.cloud = [1. - 1e-9, 1. - 1e-9, before.lighting.cloud[2]];
        after.lighting.cloud = [0., 0., after.lighting.cloud[2]];
        for i in 0..200 {
            let ray = SkyRay {
                direction: direction(f64::from(i) * 7.3, 4. + f64::from(i % 80)),
                over: [310., -820.],
            };
            let (x, y) = (
                see_sky(&before, ray, &bank).unwrap(),
                see_sky(&after, ray, &bank).unwrap(),
            );
            assert!(
                (x.fair[0] - y.fair[0]).abs() < 1e-3
                    && (x.deck[1] - y.deck[1]).abs() < 1e-3
                    && (x.veil - y.veil).abs() < 1e-3,
                "{x:?} {y:?}"
            );
        }
    }
}
#[test]
fn each_weather_keeps_its_cover_and_far_clouds_sink_into_the_haze() {
    let bank = bank();
    let mean = |frame: &SourceSkyFrame, height: f64| {
        let seen = (0..720).map(|i| {
            let ray = SkyRay {
                direction: direction(f64::from(i) * 0.5, height),
                over: [f64::from(i) * 173., f64::from(i % 27) * 411.],
            };
            see_sky(frame, ray, &bank).unwrap()
        });
        seen.fold([0.; 3], |s, x| {
            [
                s[0] + x.fair[0].max(x.deck[0]) / 720.,
                s[1] + x.fair[2] / 720.,
                s[2] + x.veil / 720.,
            ]
        })
    };
    let clear = weather(13., 0.);
    let overhead = mean(&clear, 80.);
    assert!(
        (0.22..0.40).contains(&overhead[0]),
        "fair weather {overhead:?}"
    );
    assert!(overhead[2] < 0.06, "ice cloud stays a trace {overhead:?}");
    let (near, far) = (mean(&clear, 30.), mean(&clear, 6.));
    assert!(far[1] < near[1] * 0.75, "haze {near:?} {far:?}");
    assert_eq!(
        see_sky(
            &clear,
            SkyRay {
                direction: direction(10., 1.),
                over: [0.; 2]
            },
            &bank
        )
        .unwrap(),
        SkySeen::default()
    );
    let closed = weather(13., 0.85);
    assert!(mean(&closed, 80.)[0] > 0.98 && mean(&closed, 12.)[0] > 0.98);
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
                "sky_deck_color",
                &[rgb("cloudLit"), rgb("cloudBase"), scalar("deckShade")],
            ),
            &l["deckColor"],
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
    let mut s = SkySeen {
        fair: [0.4, 0.8, 0.7],
        deck: [0.2, 0.5, 0.9],
        veil: 0.1,
    };
    let expected = compose_sky(&frame, ray, s).unwrap();
    frame.atmosphere.show_dome = !frame.atmosphere.show_dome;
    assert_eq!(expected, compose_sky(&frame, ray, s).unwrap());
    for d in [[0.; 3], [0., 1., 0.], [0., -1., 0.], [f64::NAN, 1., 0.]] {
        ray.direction = d;
        assert!(compose_sky(&frame, ray, s).is_err());
    }
    ray = ray_from(c);
    s.fair[0] = 1.001;
    assert!(compose_sky(&frame, ray, s).is_err());
    s = SkySeen::default();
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
