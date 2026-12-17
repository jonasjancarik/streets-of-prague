//! CPU fixtures of actual source graph clocks, without a sound device.
use super::*;
use sop_app::sound::{Contact, Footing, NotPlayed};
fn state(events: &OneShots, mix: &mixer::Control, fg: &foreground::Foreground, gate: Gate) {
    events.set_state(gate, false, false);
    fg.set_state(gate, false);
    mix.set_state(gate, false);
}
#[test]
fn playing_is_admission_not_a_second_audio_clock() {
    let data = Arc::new(vec![0.1f32; 88200]);
    let stereo = Arc::new(vec![[0.1f32; 2]; 88200]);
    let mut clips = vec![Clip::silent(); 7];
    clips[oneshot::FEET] = Clip {
        samples: data,
        stereo,
        rate: 44100,
        channels: 1,
        crash_common: None,
    };
    let (mix, processor) = mixer::Control::new();
    let (fg, dsp) = foreground::Foreground::new(7);
    let mut events = OneShots::new(&clips);
    let gate = Gate {
        running: true,
        on: true,
        playing: true,
    };
    state(&events, &mix, &fg, gate);
    let input = FootfallInput {
        kind: Contact::Step,
        strength: 0.5,
        footing: Some(Footing::Hard),
        shelter: Some(1.0),
        third: false,
        reflections_ready: true,
    };
    assert!(matches!(
        events.footfall(
            EventStamp {
                epoch: 0,
                sequence: 0
            },
            input,
            || 0.5
        ),
        Submit::Queued(_)
    ));
    state(
        &events,
        &mix,
        &fg,
        Gate {
            playing: false,
            ..gate
        },
    );
    assert!(matches!(
        events.footfall(
            EventStamp {
                epoch: 0,
                sequence: 1
            },
            input,
            || panic!("not-playing attempt took RNG")
        ),
        Submit::Dropped(NotPlayed::Inactive)
    ));
    let mut voice = Voice::with_shots(
        Arc::new(clips),
        Arc::new(Parameters::default()),
        events.shared.clone(),
        dsp,
        processor,
    );
    let mut peak = 0.0f32;
    oneshot::audit_allocations(|| {
        for _ in 0..8192 {
            peak = peak.max(voice.next().unwrap().abs());
        }
    });
    assert!(peak > 0.01);
    assert_eq!(voice.mix.frames, 4096);
    assert_eq!(events.stats().lifecycle_drop, 0);
}
#[test]
fn source_suspend_resume_and_mute_preserve_voices_returns_and_compressor() {
    let f: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/audio-lifecycle.json"
    ))
    .unwrap();
    let path = std::env::var_os("SOP_AUDIO_LIFECYCLE_PROBE_DIR").map(std::path::PathBuf::from);
    if let Some(p) = &path {
        std::fs::create_dir_all(p).unwrap();
    }
    let mut worst = 0.0f64;
    for c in f["cases"].as_array().unwrap() {
        let data: Vec<f32> = (0..(44100.0 * 7.25) as usize)
            .map(|i| {
                (0.15 * (2.0 * std::f64::consts::PI * 330.0 * i as f64 / 44100.0).sin()
                    + 0.05 * (2.0 * std::f64::consts::PI * 4100.0 * i as f64 / 44100.0).sin())
                    as f32
            })
            .collect();
        let stereo = data.iter().map(|v| [*v; 2]).collect();
        let mut clips = vec![Clip::silent(); 7];
        clips[oneshot::FEET] = Clip {
            samples: Arc::new(data),
            stereo: Arc::new(stereo),
            rate: 44100,
            channels: 1,
            crash_common: None,
        };
        let (mix, processor) = mixer::Control::new();
        let (fg, dsp) = foreground::Foreground::new(7);
        let mut events = OneShots::new(&clips);
        events.attach_mix(mix.shared.clone());
        let mut gate = Gate {
            running: true,
            on: true,
            playing: true,
        };
        state(&events, &mix, &fg, gate);
        let mut voice = Voice::with_shots(
            Arc::new(clips),
            Arc::new(Parameters::default()),
            events.shared.clone(),
            dsp,
            processor,
        );
        let count = c["length"].as_u64().unwrap() as usize;
        let commands = c["events"].as_array().unwrap();
        let mut at = 0;
        let mut out = Vec::with_capacity(count * 2);
        oneshot::audit_allocations(|| {
            for i in 0..count {
                while at < commands.len() && commands[at]["frame"].as_u64() == Some(i as u64) {
                    let e = &commands[at];
                    assert_eq!(events.last_step(), e["before"].as_i64().unwrap() as i32);
                    let mut draws = 0;
                    let input = FootfallInput {
                        kind: Contact::Step,
                        strength: 0.5,
                        footing: Some(Footing::Hard),
                        shelter: Some(1.0),
                        third: false,
                        reflections_ready: events.reflections_ready(),
                    };
                    let stamp = EventStamp {
                        epoch: 0,
                        sequence: at as u64,
                    };
                    match e["kind"].as_str().unwrap() {
                        "foot" => assert!(matches!(
                            events.footfall(stamp, input, || {
                                draws += 1;
                                0.5
                            }),
                            Submit::Queued(_)
                        )),
                        "toggle" => {
                            gate.on = !gate.on;
                            state(&events, &mix, &fg, gate);
                            if !gate.on {
                                assert!(matches!(
                                    events.footfall(stamp, input, || {
                                        draws += 1;
                                        0.5
                                    }),
                                    Submit::Dropped(NotPlayed::Inactive)
                                ));
                            }
                        }
                        "hold" => {
                            gate.running = false;
                            state(&events, &mix, &fg, gate);
                            assert!(matches!(
                                events.footfall(stamp, input, || {
                                    draws += 1;
                                    0.5
                                }),
                                Submit::Dropped(NotPlayed::Inactive)
                            ));
                            let frames = voice.mix.frames;
                            let fg_frames = voice.foreground.frames;
                            for _ in 0..e["silence_frames"].as_u64().unwrap() {
                                assert_eq!(voice.next(), Some(0.0));
                                assert_eq!(voice.next(), Some(0.0));
                            }
                            assert_eq!(voice.mix.frames, frames);
                            assert_eq!(voice.foreground.frames, fg_frames);
                            gate.running = true;
                            state(&events, &mix, &fg, gate);
                        }
                        _ => panic!(),
                    }
                    assert_eq!(draws, e["draws"].as_u64().unwrap());
                    assert_eq!(events.last_step(), e["last_step"].as_i64().unwrap() as i32);
                    at += 1;
                }
                out.push(voice.next().unwrap());
                out.push(voice.next().unwrap());
            }
        });
        assert_eq!(
            events.stats().lifecycle_drop,
            0,
            "hold/mute retired an admitted voice"
        );
        for sample in c["samples"].as_array().unwrap() {
            let i = sample["frame"].as_u64().unwrap() as usize;
            for ch in 0..2 {
                worst = worst.max(
                    (f64::from(out[i * 2 + ch]) - sample["output"][ch].as_f64().unwrap()).abs(),
                );
            }
        }
        if let Some(p) = &path {
            std::fs::write(
                p.join(format!("native-{}.f32", c["name"].as_str().unwrap())),
                out.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>(),
            )
            .unwrap();
        }
    }
    eprintln!("source audio lifecycle max error {worst}");
    assert!(
        worst < 0.00002,
        "source retained audio lifecycle drift {worst}"
    );
}
