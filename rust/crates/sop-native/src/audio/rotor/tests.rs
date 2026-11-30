use super::*;
use serde_json::Value;
use sop_app::sound::{EarRight, Gate};
use std::sync::Arc;
fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../tests/fixtures/rotor-audio.json"
    ))
    .unwrap()
}
fn number(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn sources(v: &Value) -> Vec<Input> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|r| Input {
            key: r["key"].as_u64().unwrap(),
            x: number(&r["x"]),
            y: number(&r["y"]),
            z: number(&r["z"]),
            vx: number(&r["vx"]),
            vy: number(&r["vy"]),
            spin: number(&r["spin"]),
            mine: r["mine"].as_bool().unwrap(),
        })
        .collect()
}
fn frame<'a>(v: &Value, sources: &'a [Input]) -> Frame<'a> {
    let l = &v["listener"];
    Frame {
        sources,
        listener: Listener {
            x: number(&l["x"]),
            y: number(&l["y"]),
            z: number(&l["z"]),
            occupied_car_velocity: l["occupied_car_velocity"]
                .as_array()
                .map(|v| [number(&v[0]), number(&v[1])]),
            right: (!l["right"].is_null()).then(|| EarRight {
                x: number(&l["right"]["x"]),
                z: number(&l["right"]["z"]),
            }),
        },
    }
}
fn gate() -> Gate {
    Gate {
        on: true,
        running: true,
        playing: false,
    }
}
fn noise() -> Arc<[f32]> {
    let mut seed = 17u64;
    (0..88200)
        .map(|_| {
            seed = seed * 16807 % 2147483647;
            (seed as f64 / 2147483647. * 2. - 1.) as f32
        })
        .collect()
}
fn equal(a: f64, b: f64) {
    assert!(
        (a - b).abs() <= 1e-11 * a.abs().max(b.abs()).max(1.),
        "{a} != {b}"
    );
}
#[test]
fn actual_source_selection_parameters_clock_order_and_source_keys() {
    let f = fixture();
    for c in f["hypot"].as_array().unwrap() {
        let v = &c["input"];
        let d = controller::distance3(number(&v[0]), number(&v[1]), number(&v[2]));
        assert_eq!(d, number(&c["result"]), "source 3D distance {v}");
    }
    for c in f["logs"].as_array().unwrap() {
        let mut model = controller::Model::default();
        for step in c["steps"].as_array().unwrap() {
            let input = &step["input"];
            let sources = sources(&input["sources"]);
            let frame = frame(input, &sources);
            let active = input["on"] != false && input["running"] != false;
            let mut p = if active {
                model.plan(frame).unwrap()
            } else {
                Plan::default()
            };
            let clocks = step["clocks"].as_array().unwrap();
            assert_eq!(p.count, clocks.len());
            for (o, at) in p.ops[..p.count].iter_mut().zip(clocks) {
                o.at = (number(at) * RATE).round() as u64;
            }
            for (i, k) in model.keys.iter().enumerate() {
                assert_eq!(*k, step["keys"][i].as_u64(), "{}", c["name"]);
            }
            let mut actual = Vec::new();
            let names = [
                "mod",
                "thud",
                "whine",
                "whine_gain",
                "out",
                "pan",
                "mine",
                "other",
            ];
            for o in &p.ops[..p.count] {
                if o.release {
                    actual.push((o.slot, "out", "target", 0., o.at as f64 / RATE, Some(0.5)));
                } else {
                    for (i, v) in o.values.into_iter().enumerate() {
                        let set = i < 3 && o.fresh;
                        let tau = match i {
                            0 | 1 | 5 => 0.15,
                            2 | 3 | 6 | 7 => 0.3,
                            4 => {
                                if o.fresh {
                                    0.5
                                } else {
                                    0.15
                                }
                            }
                            _ => unreachable!(),
                        };
                        actual.push((
                            o.slot,
                            names[i],
                            if set { "set" } else { "target" },
                            v,
                            o.at as f64 / RATE,
                            (!set).then_some(tau),
                        ));
                    }
                }
            }
            let expected = step["writes"].as_array().unwrap();
            assert_eq!(actual.len(), expected.len());
            for (a, b) in actual.iter().zip(expected) {
                assert_eq!(a.0, b["slot"].as_u64().unwrap() as usize);
                assert_eq!(a.1, b["param"].as_str().unwrap());
                assert_eq!(a.2, b["op"].as_str().unwrap());
                equal(a.3, number(&b["value"]));
                equal(a.4, number(&b["time"]));
                if let Some(t) = a.5 {
                    equal(t, number(&b["tau"]));
                }
            }
        }
    }
}
#[test]
fn source_raw_four_channel_and_shared_stereo_graphs() {
    use crate::audio::mixer::{self, Bus};
    let f = fixture();
    let path = std::env::var_os("SOP_ROTOR_PROBE_DIR").map(std::path::PathBuf::from);
    if let Some(p) = &path {
        std::fs::create_dir_all(p).unwrap();
    }
    let noise = noise();
    let mut worst = 0f64;
    for c in f["cases"].as_array().unwrap() {
        let (mut control, mut dsp) = Control::new(noise.clone()).unwrap();
        let mut state = gate();
        control.set_state(state);
        let (mut mix, mut processor) = mixer::Control::new();
        mix.source_state(Gate {
            playing: true,
            ..state
        });
        let mixed = c["mixed"] == true;
        let channels = c["channels"].as_u64().unwrap() as usize;
        let length = c["length"].as_u64().unwrap();
        let events = c["events"].as_array().unwrap();
        let mut event = 0;
        let mut pcm = Vec::with_capacity(length as usize * channels);
        for at in 0..length {
            while event < events.len() && events[event]["frame"].as_u64() == Some(at) {
                let e = &events[event];
                match e["kind"].as_str().unwrap() {
                    "frame" => {
                        let sources = sources(&e["sources"]);
                        if mixed && state.on {
                            mix.set_state(
                                Gate {
                                    playing: true,
                                    ..state
                                },
                                false,
                            );
                            assert_eq!(
                                mix.traffic_environment(e["aloft"].as_f64().unwrap_or(0.)),
                                mixer::Submit::Queued
                            );
                        }
                        let mut reads = 0;
                        let r = control.submit(frame(e, &sources), || {
                            let time = at + reads * e["clock_step"].as_u64().unwrap_or(0);
                            reads += 1;
                            time
                        });
                        assert!(
                            if state.on {
                                matches!(r, Submit::Queued { .. })
                            } else {
                                r == Submit::Held
                            },
                            "{} {at} {r:?}",
                            c["name"]
                        );
                    }
                    "toggle" => {
                        state.on = !state.on;
                        control.set_state(state);
                        if mixed {
                            assert_eq!(mix.source_on(state.on), mixer::Submit::Queued);
                            mix.source_state(Gate {
                                playing: true,
                                ..state
                            });
                        }
                    }
                    "hold" => {
                        control.set_state(Gate {
                            running: false,
                            ..state
                        });
                        mix.source_state(Gate {
                            running: false,
                            playing: true,
                            ..state
                        });
                        let before = dsp.frames;
                        let mb = processor.frames;
                        crate::audio::oneshot::audit_allocations(|| {
                            for _ in 0..e["silence_frames"].as_u64().unwrap() {
                                assert_eq!(dsp.frame(), [[0.; 2]; 2]);
                                assert_eq!(processor.frame([[0.; 2]; 9]), [0.; 2]);
                            }
                        });
                        assert_eq!(dsp.frames, before);
                        assert_eq!(processor.frames, mb);
                        control.set_state(state);
                        mix.source_state(Gate {
                            playing: true,
                            ..state
                        });
                    }
                    "epoch" => control.begin_epoch(9),
                    "anc" => assert_eq!(
                        mix.anc(e["value"].as_bool().unwrap()),
                        mixer::Submit::Queued
                    ),
                    "volume" => assert_eq!(
                        mix.volume(
                            if e["bus"] == "engine" {
                                Bus::Engine
                            } else {
                                Bus::Traffic
                            },
                            number(&e["value"]) as f32
                        ),
                        mixer::Submit::Queued
                    ),
                    "duck" => assert_eq!(
                        mix.duck(
                            sop_app::sound::EventStamp {
                                epoch: 0,
                                sequence: event as u64
                            },
                            number(&e["value"])
                        ),
                        mixer::Submit::Queued
                    ),
                    "quiet" => mix.set_state(
                        Gate {
                            playing: true,
                            ..state
                        },
                        e["value"].as_bool().unwrap(),
                    ),
                    _ => panic!("unknown event"),
                }
                event += 1;
            }
            let raw = dsp.frame();
            if mixed {
                let mut buses = [[0.; 2]; 9];
                buses[Bus::Engine as usize] = raw[0];
                buses[Bus::Traffic as usize] = raw[1];
                pcm.extend(processor.frame(buses));
            } else {
                pcm.extend(raw.into_iter().flatten());
            }
        }
        let mut error = 0f64;
        for s in c["samples"].as_array().unwrap() {
            let i = s["frame"].as_u64().unwrap() as usize;
            for ch in 0..channels {
                error =
                    error.max((f64::from(pcm[i * channels + ch]) - number(&s["output"][ch])).abs());
            }
        }
        eprintln!("{} sparse maxabs {error}", c["name"]);
        worst = worst.max(error);
        if let Some(p) = &path {
            let bytes: Vec<_> = pcm.iter().flat_map(|v| v.to_le_bytes()).collect();
            std::fs::write(
                p.join(format!("native-{}.f32", c["name"].as_str().unwrap())),
                bytes,
            )
            .unwrap();
        }
    }
    assert!(worst < 0.03, "source rotor drift {worst}");
}
#[test]
fn complete_frame_resources_rollback_and_lifecycle_have_explicit_outcomes() {
    let f = fixture();
    let input = &f["logs"][0]["steps"][1]["input"];
    let sources = sources(&input["sources"]);
    let frame = frame(input, &sources);
    let (mut c, mut d) = Control::new(noise()).unwrap();
    assert_eq!(c.submit(frame, || panic!()), Submit::Held);
    c.set_state(gate());
    let keys = c.model.keys;
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || c.submit(frame, || panic!("clock unwind"))
        ))
        .is_err()
    );
    assert_eq!(c.model.keys, keys);
    let mut calls = 0;
    assert_eq!(
        c.submit(frame, || {
            calls += 1;
            if calls == 1 { 100 } else { 0 }
        }),
        Submit::Rejected(Error::Clock)
    );
    assert_eq!(c.model.keys, keys);
    assert!(matches!(c.submit(frame, || 0), Submit::Queued { heard: 2 }));
    for _ in 1..transport::CAPACITY {
        assert!(matches!(c.submit(frame, || 0), Submit::Queued { .. }));
    }
    let before = c.model.keys;
    assert_eq!(c.submit(frame, || panic!()), Submit::Rejected(Error::Full));
    assert_eq!(c.model.keys, before);
    let stats: Stats = c.stats();
    assert_eq!(stats.queue_full, 1);
    assert_eq!(stats.invalid, 1);
    d.frame();
    let duplicate = [sources[0]; 2];
    assert_eq!(
        c.submit(
            Frame {
                sources: &duplicate,
                ..frame
            },
            || panic!()
        ),
        Submit::Rejected(Error::DuplicateKey)
    );
    let too_many = vec![sources[0]; controller::LIMIT + 1];
    assert_eq!(
        c.submit(
            Frame {
                sources: &too_many,
                ..frame
            },
            || panic!()
        ),
        Submit::Rejected(Error::TooMany)
    );
    let mut bad = sources.clone();
    bad[0].spin = 1.0000000000000002;
    assert_eq!(
        c.submit(
            Frame {
                sources: &bad,
                ..frame
            },
            || panic!()
        ),
        Submit::Rejected(Error::Invalid)
    );
    bad[0].spin = f64::NAN;
    assert_eq!(
        c.submit(
            Frame {
                sources: &bad,
                ..frame
            },
            || panic!()
        ),
        Submit::Rejected(Error::Invalid)
    );
    let mut colliding = Vec::new();
    let mut key = 0u64;
    while colliding.len() < 182 {
        if (key.wrapping_mul(0x9e3779b97f4a7c15) >> 32) & 2047 == 0 {
            colliding.push(Input { key, ..sources[0] });
        }
        key += 1;
    }
    assert_eq!(
        c.submit(
            Frame {
                sources: &colliding,
                ..frame
            },
            || panic!()
        ),
        Submit::Rejected(Error::KeyBudget)
    );
    assert_eq!(c.model.keys, before);
    c.set_state(Gate {
        on: false,
        ..gate()
    });
    assert_eq!(c.submit(frame, || panic!()), Submit::Held);
    assert!(Control::new(Arc::from([0.; 3])).is_err());
    let mut bad = vec![0.; 88200];
    bad[0] = f32::NAN;
    assert!(Control::new(bad.into()).is_err());
}
#[test]
fn callback_submission_hold_mute_epochs_do_no_heap_or_pcm_owner_work() {
    let f = fixture();
    let input = &f["logs"][1]["steps"][2]["input"];
    let mut sources = sources(&input["sources"]);
    let base = frame(input, &[]);
    let noise = noise();
    let (mut c, mut d) = Control::new(noise.clone()).unwrap();
    c.set_state(gate());
    let refs = Arc::strong_count(&noise);
    assert_eq!(c.retained_pcm_bytes(), 352800);
    assert_eq!(c.retained_table_bytes(), 129008);
    crate::audio::oneshot::audit_allocations(|| {
        for i in 0..1024 {
            sources[0].x += 0.1;
            let at = d.frames;
            assert!(matches!(
                c.submit(
                    Frame {
                        sources: &sources,
                        ..base
                    },
                    || at
                ),
                Submit::Queued { .. }
            ));
            c.begin_epoch(i);
            if i % 64 == 0 {
                c.set_state(Gate {
                    on: false,
                    ..gate()
                });
                assert_eq!(c.submit(base, || panic!()), Submit::Held);
            }
            for _ in 0..128 {
                d.frame();
            }
            if i % 64 == 0 {
                c.set_state(Gate {
                    running: false,
                    ..gate()
                });
                let before = d.frames;
                for _ in 0..31 {
                    assert_eq!(d.frame(), [[0.; 2]; 2]);
                }
                assert_eq!(d.frames, before);
                c.set_state(gate());
            }
        }
    });
    assert_eq!(Arc::strong_count(&noise), refs);
    assert_eq!(c.stats().queue_full, 0);
    assert_eq!(d.frames, 1024 * 128);
}
