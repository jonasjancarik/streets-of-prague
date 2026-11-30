use serde::Deserialize;
use serde_json::Value;
use sop_core::{driving::Controls, two_wheel::*};
use std::io::Read;
#[derive(Deserialize)]
struct Golden {
    profiles: Vec<Value>,
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    definition: Definition,
    initial: Initial,
    inputs: Vec<Input>,
    samples: Vec<Sample>,
    fall: Option<Fall>,
}
#[derive(Deserialize)]
struct Definition {
    name: String,
    kind: Kind,
    tuning: Tuning,
    terrain: String,
}
#[derive(Deserialize)]
struct Initial {
    car: Body,
    state: State,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Body {
    x: f64,
    y: f64,
    h: f64,
    w: f64,
    vx: f64,
    vy: f64,
    braking: bool,
    skid_front: f64,
    skid_back: f64,
    lean: f64,
    pedaling: bool,
}
impl Body {
    fn rider(&mut self) -> Rider<'_> {
        Rider {
            x: self.x,
            y: self.y,
            h: &mut self.h,
            w: &mut self.w,
            vx: &mut self.vx,
            vy: &mut self.vy,
            braking: &mut self.braking,
            skid_front: &mut self.skid_front,
            skid_back: &mut self.skid_back,
            lean: &mut self.lean,
            pedaling: &mut self.pedaling,
        }
    }
    fn values(&self) -> [f64; 7] {
        [
            self.h,
            self.w,
            self.vx,
            self.vy,
            self.skid_front,
            self.skid_back,
            self.lean,
        ]
    }
}
#[derive(Deserialize)]
struct Input {
    x: f64,
    y: f64,
    dt: f64,
    controls: Controls,
    thrust: f64,
    road: f64,
    slope: f64,
    probes: Vec<Probe>,
}
#[derive(Deserialize)]
struct Probe {
    x: f64,
    y: f64,
    z: f64,
}
#[derive(Deserialize)]
struct Sample {
    frame: usize,
    car: [f64; 7],
    braking: bool,
    pedaling: bool,
    state: State,
    fall: Option<Fall>,
}
fn golden() -> Golden {
    const CAP: usize = 32 * 1024 * 1024;
    let compressed = include_bytes!("../../../tests/fixtures/two-wheel.json.gz");
    let decoder = flate2::read::GzDecoder::new(&compressed[..]);
    let mut bytes = Vec::new();
    decoder
        .take(CAP as u64 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= CAP, "bounded source oracle decode");
    serde_json::from_slice(&bytes).unwrap()
}
fn close(a: f64, b: f64, label: &str) {
    assert!((a - b).abs() < 1e-7, "{label}: {a}!={b}");
}
fn state_close(a: State, b: State, label: &str) {
    for (a, b) in [a.lean, a.slip, a.squeeze, a.bump]
        .into_iter()
        .zip([b.lean, b.slip, b.squeeze, b.bump])
    {
        close(a, b, label);
    }
}
#[test]
fn actual_source_bicycle_moto_profiles_steps_probe_order_and_falls() {
    let fixture = golden();
    assert_eq!(fixture.cases.len(), 63);
    for p in &fixture.profiles {
        let kind: Kind = serde_json::from_value(p["kind"].clone()).unwrap();
        let profile = profile(kind);
        assert_eq!(profile.body_key(), p["kind"].as_str().unwrap());
        let expected = &p["spec"];
        let actual = serde_json::to_value(profile.spec()).unwrap();
        for (k, v) in actual.as_object().unwrap() {
            close(v.as_f64().unwrap(), expected[k].as_f64().unwrap(), k);
        }
        let shape = profile.dimensions();
        assert_eq!(shape.length, profile.spec().length);
        assert_eq!(shape.width, profile.spec().width);
        assert_eq!(shape.height, profile.spec().height);
    }
    let (mut count, mut slides, mut overs, mut kerbs) = (0, 0, 0, 0);
    for c in fixture.cases {
        let mut body = c.initial.car;
        let mut wheel = TwoWheel::from_state(c.initial.state).unwrap();
        let mut samples = c.samples.iter().peekable();
        let mut observed = None;
        for (frame, input) in c.inputs.into_iter().enumerate() {
            count += 1;
            body.x = input.x;
            body.y = input.y;
            let mut probes = input.probes.into_iter();
            let mut height = |x, y| {
                let p = probes.next().expect("no extra source terrain probe");
                close(x, p.x, "probe x");
                close(y, p.y, "probe y");
                p.z
            };
            let absent = c.definition.terrain == "absent";
            let outcome = wheel
                .step(
                    profile(c.definition.kind),
                    body.rider(),
                    Inputs {
                        controls: input.controls,
                        thrust: input.thrust,
                        road: input.road,
                        slope: input.slope,
                        dt: input.dt,
                        tuning: c.definition.tuning,
                    },
                    if absent { None } else { Some(&mut height) },
                )
                .unwrap();
            assert!(probes.next().is_none(), "all actual source probes consumed");
            assert_eq!(
                [body.x, body.y],
                [input.x, input.y],
                "borrowed helper owns no position integration"
            );
            if let Some(s) = samples.peek().filter(|s| s.frame == frame + 1) {
                let label = format!(
                    "{} {:?} frame{}",
                    c.definition.name,
                    c.definition.kind,
                    frame + 1
                );
                for (a, b) in body.values().into_iter().zip(s.car) {
                    close(a, b, &label);
                }
                assert_eq!(body.braking, s.braking, "{label}");
                assert_eq!(body.pedaling, s.pedaling, "{label}");
                state_close(wheel.state(), s.state, &label);
                assert_eq!(outcome, s.fall, "{label}");
                samples.next();
            }
            if outcome.is_some() {
                observed = outcome;
                break;
            }
        }
        assert!(samples.next().is_none());
        assert_eq!(observed, c.fall);
        match observed {
            Some(Fall::Slide) => slides += 1,
            Some(Fall::Over) => overs += 1,
            Some(Fall::Kerb) => kerbs += 1,
            None => {}
        }
    }
    assert_eq!((count, slides, overs, kerbs), (49_381, 22, 5, 2));
}
#[test]
fn absent_terrain_and_invalid_inputs_never_invent_falls_or_mutate_the_borrowed_body() {
    let mut body = Body {
        x: 0.,
        y: 0.,
        h: 0.,
        w: 0.,
        vx: 6.,
        vy: 0.,
        braking: false,
        skid_front: 0.,
        skid_back: 0.,
        lean: 0.,
        pedaling: false,
    };
    let original = body.clone();
    let mut wheel = TwoWheel::default();
    let before = wheel.state();
    let input = Inputs {
        controls: Controls {
            throttle: 1.,
            steer: 0.4,
            ..Controls::default()
        },
        thrust: 1.,
        road: 1.,
        slope: 0.,
        dt: 1. / 60.,
        tuning: Tuning::default(),
    };
    let mut unready = |_, _| f64::NAN;
    assert!(
        wheel
            .step(profile(Kind::Bike), body.rider(), input, Some(&mut unready))
            .is_err()
    );
    assert_eq!(body.values(), original.values());
    assert_eq!(body.braking, original.braking);
    assert_eq!(body.pedaling, original.pedaling);
    state_close(wheel.state(), before, "readiness rollback");
    for bad in [
        Inputs {
            dt: f64::NAN,
            ..input
        },
        Inputs {
            thrust: f64::INFINITY,
            ..input
        },
        Inputs {
            tuning: Tuning {
                radius: 0.,
                ..Tuning::default()
            },
            ..input
        },
        Inputs {
            tuning: Tuning {
                vmax: f64::MAX,
                ..Tuning::default()
            },
            ..input
        },
    ] {
        assert!(
            wheel
                .step(profile(Kind::Bike), body.rider(), bad, None)
                .is_err()
        );
        assert_eq!(body.values(), original.values());
        state_close(wheel.state(), before, "input rollback");
    }
    assert!(
        TwoWheel::from_state(State {
            squeeze: 1.1,
            ..State::default()
        })
        .is_err()
    );
    assert!(
        wheel
            .step(profile(Kind::Bike), body.rider(), input, None)
            .unwrap()
            .is_none()
    );
    assert_ne!(body.values(), original.values());
    assert_eq!([body.x, body.y], [original.x, original.y]);
}
