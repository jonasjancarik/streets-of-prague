use super::*;
use crate::audio::tram::{
    controller::{self, Error},
    transport::{self, Control, Submit},
};
use serde_json::Value;
use sop_app::sound::Gate;
use std::sync::OnceLock;
fn bank() -> Arc<super::super::recordings::Bank> {
    static BANK: OnceLock<Arc<super::super::recordings::Bank>> = OnceLock::new();
    BANK.get_or_init(load_bank).clone()
}
fn load_bank() -> Arc<super::super::recordings::Bank> {
    struct Files;
    impl sop_world::AssetSource for Files {
        async fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
            Ok(std::fs::read(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../public")
                    .join(path),
            )?)
        }
    }
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime
        .block_on(crate::audio::prepare_tram_bank(&Files))
        .unwrap()
}
fn random(seed: &mut u64) -> f64 {
    *seed = *seed * 16807 % 2147483647;
    *seed as f64 / 2147483647.
}
fn gate() -> Gate {
    Gate {
        on: true,
        running: true,
        playing: false,
    }
}
#[test]
fn actual_source_buffer_loop_and_fractional_nonlooping_end_interpolation() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../tests/fixtures/tram-dsp-audio.json"
    ))
    .unwrap();
    for c in fixture["boundaries"].as_array().unwrap() {
        let input: Vec<_> = c["input"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap() as f32)
            .collect();
        let looping = c["loop"].as_bool().unwrap();
        let rate = f64::from(c["rate"].as_f64().unwrap() as f32);
        let mut position = 0.;
        for v in c["output"].as_array().unwrap() {
            let actual = if !looping && position >= input.len() as f64 {
                0.
            } else {
                interpolate(&input, position, looping)
            };
            assert!(
                (f64::from(actual) - v.as_f64().unwrap()).abs() < 1e-6,
                "{c}"
            );
            position += rate;
            if looping {
                position %= input.len() as f64;
            }
        }
    }
}
#[test]
fn actual_source_retained_tram_raw_graphs() {
    source_graphs(false);
}
#[test]
fn actual_source_trams_through_real_voice_iterator() {
    source_graphs(true);
}
#[test]
fn real_voice_callback_submit_mute_hold_epoch_have_no_heap_or_pcm_owner_work() {
    use crate::audio::{OneShots, Parameters, Voice, foreground, mixer};
    let bank = load_bank();
    let mut seed = 17;
    let clack = transport::prepare_clack(|| random(&mut seed)).unwrap();
    let (mut control, dsp) = Control::new(clack).unwrap();
    control
        .attach(bank.clone(), || 0, || random(&mut seed))
        .unwrap();
    control.set_state(gate());
    let (mix, processor) = mixer::Control::new();
    mix.source_state(gate());
    let clips = Arc::new(Vec::new());
    let events = OneShots::new(&clips);
    let (_, foreground) = foreground::Foreground::new(7);
    let mut voice = Voice::with_shots(
        clips,
        Arc::new(Parameters::default()),
        events.shared,
        foreground,
        processor,
    )
    .with_trams(dsp);
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../tests/fixtures/tram-audio-control.json"
    ))
    .unwrap();
    let input = &fixture["cases"][0]["steps"][0]["input"];
    let mut actors = controller::tests::actors(input);
    let base = controller::tests::frame(input, &[]);
    let refs = Arc::strong_count(&bank);
    crate::audio::oneshot::audit_allocations(|| {
        for i in 0..1024 {
            actors[0].front += 0.1;
            let at = voice.mix.frames;
            assert!(matches!(
                control.submit(
                    controller::Frame {
                        sources: &actors,
                        ..base
                    },
                    || at,
                    || random(&mut seed)
                ),
                Submit::Queued { .. }
            ));
            control.begin_epoch(i);
            if i % 64 == 0 {
                // Master mute advances both retained clocks; Playing stays false.
                assert_eq!(mix.source_on(false), mixer::Submit::Queued);
                mix.source_state(Gate {
                    on: false,
                    ..gate()
                });
                control.set_state(Gate {
                    on: false,
                    ..gate()
                });
            }
            for _ in 0..128 {
                let before = voice.mix.frames;
                let _ = voice.next().unwrap();
                assert_eq!(voice.mix.frames, before + 1);
                let _ = voice.next().unwrap();
                assert_eq!(voice.mix.frames, before + 1);
                assert_eq!(voice.trams.as_ref().unwrap().frames, before + 1);
            }
            if i % 64 == 0 {
                assert_eq!(mix.source_on(true), mixer::Submit::Queued);
                mix.source_state(gate());
                control.set_state(gate());
                mix.source_state(Gate {
                    running: false,
                    ..gate()
                });
                control.set_state(Gate {
                    running: false,
                    ..gate()
                });
                let before = voice.mix.frames;
                for _ in 0..31 {
                    assert_eq!([voice.next().unwrap(), voice.next().unwrap()], [0.; 2]);
                }
                assert_eq!(voice.mix.frames, before);
                assert_eq!(voice.trams.as_ref().unwrap().frames, before);
                mix.source_state(gate());
                control.set_state(gate());
            }
        }
    });
    assert_eq!(Arc::strong_count(&bank), refs);
    assert_eq!(control.stats().queue_full, 0);
    assert_eq!(voice.mix.frames, 1024 * 128);
}
fn source_graphs(real_voice: bool) {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../tests/fixtures/tram-dsp-audio.json"
    ))
    .unwrap();
    let path = std::env::var_os(if real_voice {
        "SOP_TRAM_VOICE_PROBE_DIR"
    } else {
        "SOP_TRAM_DSP_PROBE_DIR"
    })
    .map(std::path::PathBuf::from);
    if let Some(p) = &path {
        std::fs::create_dir_all(p).unwrap();
    }
    let bank = bank();
    let mut total_worst = 0f64;
    for case in fixture["cases"].as_array().unwrap() {
        if real_voice && case["real_voice"] != true {
            continue;
        }
        use crate::audio::mixer::{self, Bus};
        let mut seed = 17;
        let clack = transport::prepare_clack(|| random(&mut seed)).unwrap();
        let (mut control, dsp) = Control::new(clack).unwrap();
        let mut state = gate();
        control.set_state(state);
        let initial = &case["initial"];
        let volumes = initial["volumes"]
            .as_array()
            .map_or(mixer::Volumes::default(), |v| {
                mixer::Volumes(std::array::from_fn(|i| v[i].as_f64().unwrap() as f32))
            });
        let (mut mix, processor) = mixer::Control::with_settings(
            volumes,
            initial["anc"].as_bool().unwrap_or(false),
            initial["on"].as_bool().unwrap_or(true),
        )
        .unwrap();
        let mixed = case["mixed"] == true;
        mix.source_state(Gate {
            playing: true,
            ..state
        });
        let (mut dsp, mut processor) = (Some(dsp), Some(processor));
        let mut voice = if real_voice {
            use crate::audio::{OneShots, Parameters, Voice, foreground};
            let clips = Arc::new(Vec::new());
            let events = OneShots::new(&clips);
            let (_, foreground) = foreground::Foreground::new(7);
            Some(
                Voice::with_shots(
                    clips,
                    Arc::new(Parameters::default()),
                    events.shared,
                    foreground,
                    processor.take().unwrap(),
                )
                .with_trams(dsp.take().unwrap()),
            )
        } else {
            None
        };
        let events = case["events"].as_array().unwrap();
        let mut event = 0;
        let length = case["length"].as_u64().unwrap();
        let mut pcm = Vec::with_capacity(length as usize * 2);
        let mut worst = 0f64;
        for frame in 0..length {
            while event < events.len() && events[event]["frame"].as_u64() == Some(frame) {
                let e = &events[event];
                match e["kind"].as_str().unwrap() {
                    "attach" => {
                        let step = e["clock_step"].as_u64().unwrap();
                        let mut reads = 0;
                        control
                            .attach(
                                bank.clone(),
                                || {
                                    let now = frame + reads * step;
                                    reads += 1;
                                    now
                                },
                                || random(&mut seed),
                            )
                            .unwrap();
                        assert_eq!(reads, 4);
                    }
                    "frame" => {
                        let actors = controller::tests::actors(e);
                        let input = controller::tests::frame(e, &actors);
                        if mixed && state.on && state.running {
                            mix.set_state(
                                Gate {
                                    playing: true,
                                    ..state
                                },
                                e["quiet"].as_bool().unwrap_or(false),
                            );
                            assert_eq!(
                                mix.tram_environment(e["aloft"].as_f64().unwrap_or(0.)),
                                mixer::Submit::Queued
                            );
                        }
                        let result = control.submit(input, || frame, || random(&mut seed));
                        if state.on && state.running {
                            assert!(
                                matches!(result, Submit::Queued { .. }),
                                "{} {frame} {result:?}",
                                case["name"]
                            );
                        } else {
                            assert_eq!(result, Submit::Held);
                        }
                    }
                    "on" => {
                        state.on = e["value"].as_bool().unwrap();
                        control.set_state(state);
                        if mixed {
                            assert_eq!(mix.source_on(state.on), mixer::Submit::Queued);
                            mix.source_state(Gate {
                                playing: true,
                                ..state
                            });
                        }
                    }
                    "volume" => assert_eq!(
                        mix.volume(Bus::Trams, e["value"].as_f64().unwrap() as f32),
                        mixer::Submit::Queued
                    ),
                    "anc" => assert_eq!(
                        mix.anc(e["value"].as_bool().unwrap()),
                        mixer::Submit::Queued
                    ),
                    "duck" => assert_eq!(
                        mix.duck(
                            sop_app::sound::EventStamp {
                                epoch: 0,
                                sequence: event as u64
                            },
                            e["value"].as_f64().unwrap()
                        ),
                        mixer::Submit::Queued
                    ),
                    "hold" => {
                        let before = voice.as_ref().map_or_else(
                            || dsp.as_ref().unwrap().frames,
                            |v| v.trams.as_ref().unwrap().frames,
                        );
                        let mixer_before = voice
                            .as_ref()
                            .map_or_else(|| processor.as_ref().unwrap().frames, |v| v.mix.frames);
                        control.set_state(Gate {
                            running: false,
                            ..state
                        });
                        mix.source_state(Gate {
                            running: false,
                            playing: true,
                            ..state
                        });
                        crate::audio::oneshot::audit_allocations(|| {
                            for _ in 0..e["silence_frames"].as_u64().unwrap() {
                                if let Some(v) = &mut voice {
                                    assert_eq!([v.next().unwrap(), v.next().unwrap()], [0.; 2]);
                                } else {
                                    assert_eq!(dsp.as_mut().unwrap().frame(), [0.; 2]);
                                    if mixed {
                                        assert_eq!(
                                            processor.as_mut().unwrap().frame([[0.; 2]; 9]),
                                            [0.; 2]
                                        );
                                    }
                                }
                            }
                        });
                        assert_eq!(
                            voice.as_ref().map_or_else(
                                || dsp.as_ref().unwrap().frames,
                                |v| v.trams.as_ref().unwrap().frames
                            ),
                            before
                        );
                        assert_eq!(
                            voice.as_ref().map_or_else(
                                || processor.as_ref().unwrap().frames,
                                |v| v.mix.frames
                            ),
                            mixer_before
                        );
                        control.set_state(state);
                        mix.source_state(Gate {
                            playing: true,
                            ..state
                        });
                    }
                    "epoch" => control.begin_epoch(9),
                    _ => panic!(),
                }
                event += 1;
            }
            let output = if let Some(v) = &mut voice {
                let before = v.mix.frames;
                let left = v.next().unwrap();
                assert_eq!(v.mix.frames, before + 1);
                assert_eq!(v.trams.as_ref().unwrap().frames, before + 1);
                let right = v.next().unwrap();
                assert_eq!(v.mix.frames, before + 1);
                [left, right]
            } else {
                let tram = dsp.as_mut().unwrap().frame();
                if mixed {
                    let mut buses = [[0.; 2]; 9];
                    buses[Bus::Trams as usize] = tram;
                    processor.as_mut().unwrap().frame(buses)
                } else {
                    tram
                }
            };
            pcm.extend(output);
        }
        assert_eq!(
            voice.as_ref().map_or_else(
                || dsp.as_ref().unwrap().frames,
                |v| v.trams.as_ref().unwrap().frames
            ),
            length
        );
        for sample in case["samples"].as_array().unwrap() {
            let i = sample["frame"].as_u64().unwrap() as usize;
            for ch in 0..2 {
                let error =
                    (f64::from(pcm[i * 2 + ch]) - sample["output"][ch].as_f64().unwrap()).abs();
                worst = worst.max(error);
            }
        }
        eprintln!("{} sparse maxabs={worst}", case["name"]);
        total_worst = total_worst.max(worst);
        if let Some(p) = &path {
            let bytes: Vec<_> = pcm.iter().flat_map(|v| v.to_le_bytes()).collect();
            std::fs::write(
                p.join(format!("native-{}.f32", case["name"].as_str().unwrap())),
                bytes,
            )
            .unwrap();
        }
    }
    assert!(
        total_worst < 0.03,
        "source raw tram DSP drift {total_worst}"
    );
}
#[test]
fn full_queues_invalid_rng_clock_and_unwind_are_transactional_before_source_commit() {
    let mut seed = 17;
    let clack = transport::prepare_clack(|| random(&mut seed)).unwrap();
    let (mut c, mut d) = Control::new(clack).unwrap();
    let bank = bank();
    c.set_state(gate());
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../tests/fixtures/tram-audio-control.json"
    ))
    .unwrap();
    let input = &fixture["cases"][0]["steps"][0]["input"];
    let actors = controller::tests::actors(input);
    let frame = controller::tests::frame(input, &actors);
    assert_eq!(
        c.submit(frame, || panic!(), || panic!()),
        Submit::Rejected(Error::MissingBank)
    );
    c.set_state(Gate {
        on: false,
        running: false,
        playing: false,
    });
    assert_eq!(c.submit(frame, || panic!(), || panic!()), Submit::Held);
    c.attach(bank.clone(), || 0, || 0.5).unwrap();
    assert!(c.ready());
    assert_eq!(
        c.attach(bank.clone(), || panic!(), || panic!()),
        Err(Error::AlreadyAttached)
    );
    c.set_state(gate());
    for _ in 0..transport::CAPACITY {
        assert!(matches!(
            c.submit(frame, || 0, || 0.5),
            Submit::Queued { .. }
        ));
    }
    assert_eq!(
        c.submit(frame, || panic!(), || panic!()),
        Submit::Rejected(Error::Full)
    );
    assert_eq!(c.stats().queue_full, 1);
    d.frame();
    let mut changed = actors.clone();
    changed[0].dwell = 0.;
    changed[0].ring = Some(1);
    let frame = controller::Frame {
        sources: &changed,
        ..frame
    };
    let outstanding = c.stats().outstanding;
    assert_eq!(
        c.submit(frame, || 1, || f64::NAN),
        Submit::Rejected(Error::Random)
    );
    assert_eq!(c.stats().outstanding, outstanding);
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| c.submit(
            frame,
            || 1,
            || panic!("injected RNG unwind")
        )))
        .is_err()
    );
    assert_eq!(c.stats().outstanding, outstanding);
    assert!(matches!(
        c.submit(frame, || 1, || 0.5),
        Submit::Queued { shots: 2, .. }
    ));
    assert_eq!(
        c.submit(frame, || 0, || panic!()),
        Submit::Rejected(Error::Clock)
    );
    let refs = Arc::strong_count(&bank);
    crate::audio::oneshot::audit_allocations(|| {
        for _ in 0..2048 {
            d.frame();
        }
    });
    assert_eq!(Arc::strong_count(&bank), refs);
}
