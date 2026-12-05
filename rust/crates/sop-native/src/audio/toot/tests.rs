use super::*;
use crate::audio::{self, Bus, MixSubmit};
use std::cell::Cell;
fn gate() -> Gate {
    Gate {
        running: true,
        on: true,
        playing: false,
    }
}
fn input() -> Input {
    Input {
        distance: 5.,
        east: 5.,
        north: 0.,
        right: None,
        kind: Kind::Car,
        long: false,
    }
}
fn rms(voice: &mut audio::Voice, frames: usize) -> f64 {
    let mut sum = 0.;
    for _ in 0..frames * 2 {
        let x = voice.next().unwrap();
        assert!(x.is_finite());
        sum += f64::from(x).powi(2)
    }
    (sum / (frames * 2) as f64).sqrt()
}
#[test]
fn actual_source_recipe_clock_guard_pitch_pan_envelope_and_range() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../../../../../tests/fixtures/toot.json")).unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let i = &case["input"];
        let (mut c, _) = Control::new();
        c.set_state(Gate {
            running: i["running"].as_bool().unwrap_or(true),
            on: i["on"].as_bool().unwrap_or(true),
            playing: false,
        });
        let calls = Cell::new(0);
        let draws = Cell::new(0);
        let result = c.submit(
            Input {
                distance: i["d"].as_f64().unwrap(),
                east: i["dx"].as_f64().unwrap(),
                north: i["dy"].as_f64().unwrap(),
                right: if i["right"].is_null() {
                    None
                } else {
                    Some(EarRight {
                        x: i["right"]["x"].as_f64().unwrap(),
                        z: i["right"]["z"].as_f64().unwrap(),
                    })
                },
                long: i["long"].as_bool().unwrap(),
                kind: Kind::Car,
            },
            || {
                calls.set(calls.get() + 1);
                11025
            },
            || {
                let n = draws.get();
                draws.set(n + 1);
                [0.2, 0.8][n]
            },
        );
        assert_eq!(calls.get(), case["clock_reads"].as_u64().unwrap());
        assert_eq!(draws.get() as u64, case["random_draws"].as_u64().unwrap());
        if draws.get() == 0 {
            assert!(matches!(result, Submit::Inactive | Submit::OutOfRange));
            continue;
        }
        assert_eq!(result, Submit::Queued);
        let w = c.shared.queue.pop().unwrap();
        let osc: Vec<_> = case["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| n["type"] == "sawtooth")
            .collect();
        assert_eq!(osc.len(), 2);
        for (n, word) in osc.iter().zip([5, 6]) {
            assert_eq!(f64::from_bits(w[word]), n["frequency"].as_f64().unwrap());
        }
        let targets: Vec<_> = case["calls"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["op"] == "target")
            .collect();
        assert_eq!(targets.len(), 2);
        assert_eq!(f64::from_bits(w[7]), targets[0]["value"].as_f64().unwrap());
        assert_eq!(targets[0]["tau"], 0.012);
        assert_eq!(targets[1]["tau"], 0.04);
        assert_eq!(w[2], 11025);
        assert_eq!(
            w[3],
            (targets[1]["time"].as_f64().unwrap() * RATE).ceil() as u64
        );
        let pan = case["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["type"] == "pan")
            .unwrap()["pan"]
            .as_f64()
            .unwrap();
        assert_eq!(
            f64::from_bits(w[8]),
            ((pan + 1.) * std::f64::consts::FRAC_PI_4).cos()
        );
        assert_eq!(
            f64::from_bits(w[9]),
            ((pan + 1.) * std::f64::consts::FRAC_PI_4).sin()
        );
    }
}
#[test]
fn all_resources_precede_clock_rng_invalid_provider_releases_reservation() {
    let (mut c, mut d) = Control::new();
    c.set_state(gate());
    for _ in 0..16 {
        assert_eq!(c.submit(input(), || 0, || 0.5), Submit::Queued);
    }
    assert_eq!(c.stats().reserved, 16);
    assert_eq!(
        c.submit(
            input(),
            || panic!("clock on full"),
            || panic!("rng on full")
        ),
        Submit::Full
    );
    assert_eq!(c.stats().tails_full, 1);
    for _ in 0..44100 {
        d.frame();
    }
    assert_eq!(c.stats().reserved, 0);
    for _ in 0..64 {
        assert!(c.shared.queue.push([0; 12]));
    }
    assert_eq!(
        c.submit(
            input(),
            || panic!("clock on queue full"),
            || panic!("rng on queue full")
        ),
        Submit::Full
    );
    assert_eq!(c.stats().reserved, 0);
    assert_eq!(c.stats().queue_full, 1);
    while c.shared.queue.pop().is_some() {}
    assert_eq!(c.submit(input(), || 0, || f64::NAN), Submit::Invalid);
    assert_eq!(c.stats().reserved, 0);
    assert_eq!(c.shared.queue.pop(), Some([0; 12]));
    assert_eq!(
        c.submit(
            Input {
                kind: Kind::Bike,
                ..input()
            },
            || 0,
            || panic!("a source bell takes no pitch draw")
        ),
        Submit::Queued
    );
}
#[test]
fn actual_voice_spatial_toot_tail_hold_mute_epoch_and_horns_gain_are_connected() {
    let (mut sound, mut voice) = audio::traffic_test_support::context();
    sound.sync_source_state(gate(), false);
    let rng = audio::traffic_test_support::random(&sound);
    assert_eq!(sound.toot(input()), Submit::Queued);
    assert_ne!(audio::traffic_test_support::random(&sound), rng);
    let mut energy = [0.; 2];
    let mut peak = 0f32;
    for _ in 0..4410 {
        for e in &mut energy {
            let x = voice.next().unwrap();
            *e += f64::from(x).powi(2);
            peak = peak.max(x.abs());
        }
    }
    assert!(energy[1] > energy[0]);
    assert!(peak > 0.01 && peak < 0.4);
    eprintln!(
        "5m car toot first100ms: RMS {:.2}dBFS, peak {:.2}dBFS (source gain, no tuning)",
        10. * ((energy[0] + energy[1]) / (4410. * 2.)).log10(),
        20. * f64::from(peak).log10()
    );
    let clock = sound.clock_frames();
    sound.sync_source_state(
        Gate {
            running: false,
            ..gate()
        },
        false,
    );
    assert_eq!(rms(&mut voice, 4096), 0.);
    assert_eq!(sound.clock_frames(), clock);
    assert_eq!(sound.toot(input()), Submit::Inactive);
    sound.sync_source_state(gate(), false);
    sound.begin_epoch(5);
    assert!(rms(&mut voice, 4410) > 0.001);
    assert_eq!(sound.toot_stats().admitted, 1);
    assert_eq!(sound.set_source_on(false), MixSubmit::Queued);
    sound.sync_source_state(
        Gate {
            on: false,
            ..gate()
        },
        false,
    );
    let c = sound.clock_frames();
    rms(&mut voice, 44100);
    assert!(sound.clock_frames() > c);
    assert_eq!(sound.toot_stats().reserved, 0);
    assert_eq!(sound.toot_stats().retired, 1);
    assert_eq!(sound.set_source_on(true), MixSubmit::Queued);
    sound.sync_source_state(gate(), false);
    assert_eq!(sound.set_volume(Bus::Horns, 0.), MixSubmit::Queued);
    rms(&mut voice, 44100);
    assert_eq!(sound.toot(input()), Submit::Queued);
    assert!(rms(&mut voice, 44100) < 1e-6);
}
#[test]
fn submission_render_retirement_and_epoch_do_not_allocate_or_release_pcm_owners() {
    let (mut sound, mut voice) = audio::traffic_test_support::context();
    sound.sync_source_state(gate(), false);
    rms(&mut voice, 128);
    for kind in [Kind::Car, Kind::Heavy, Kind::Moto, Kind::Bike] {
        audio::traffic_test_support::audit_allocations(|| {
            assert_eq!(sound.toot(Input { kind, ..input() }), Submit::Queued);
            sound.begin_epoch(55);
            assert!(rms(&mut voice, 4410) > 0.001);
            rms(&mut voice, 44100);
            assert_eq!(sound.toot_stats().reserved, 0);
        });
    }
}

#[test]
fn actual_source_cycle_family_recipes_keep_their_notes_rng_and_bell_schedule() {
    let data: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../../../../tests/fixtures/cycle-toot.json"
    ))
    .unwrap();
    for case in data["cases"].as_array().unwrap() {
        let i = &case["input"];
        let kind = match i["kind"].as_str().unwrap() {
            "bike" => Kind::Bike,
            "moto" => Kind::Moto,
            _ => Kind::Heavy,
        };
        let (mut c, _) = Control::new();
        c.set_state(Gate {
            on: i["on"].as_bool().unwrap_or(true),
            ..gate()
        });
        let reads = Cell::new(0);
        let draws = Cell::new(0);
        let submitted = c.submit(
            Input {
                kind,
                distance: i["d"].as_f64().unwrap(),
                east: i["dx"].as_f64().unwrap(),
                north: i["dy"].as_f64().unwrap(),
                long: i["long"].as_bool().unwrap(),
                right: i["right"].as_object().map(|r| EarRight {
                    x: r["x"].as_f64().unwrap(),
                    z: r["z"].as_f64().unwrap(),
                }),
            },
            || {
                reads.set(reads.get() + 1);
                11025
            },
            || {
                let n = draws.get();
                draws.set(n + 1);
                [0.2, 0.8][n]
            },
        );
        assert_eq!(reads.get(), case["clock_reads"].as_u64().unwrap());
        assert_eq!(draws.get() as u64, case["random_draws"].as_u64().unwrap());
        if reads.get() == 0 {
            assert_eq!(submitted, Submit::Inactive);
            continue;
        }
        assert_eq!(submitted, Submit::Queued);
        let w = c.shared.queue.pop().unwrap();
        assert_eq!(w[10], kind as u64);
        assert_eq!(w[2], 11025);
        let nodes = case["nodes"].as_array().unwrap();
        let notes: Vec<_> = nodes
            .iter()
            .filter(|n| {
                n["type"]
                    == if kind == Kind::Bike {
                        "sine"
                    } else {
                        "sawtooth"
                    }
            })
            .collect();
        assert_eq!(notes.len(), 2);
        let stop = case["calls"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["op"] == "stop")
            .unwrap()["time"]
            .as_f64()
            .unwrap();
        assert_eq!(w[4], (stop * RATE).ceil() as u64);
        if kind == Kind::Bike {
            assert_eq!(notes[0]["frequency"], 2350.);
            assert_eq!(notes[1]["frequency"], 3130.);
            assert_eq!(w[4] - w[2], 44100);
            assert_eq!(
                f64::from_bits(w[7]),
                nodes.iter().find(|n| n["type"] == "gain").unwrap()["gain"]
                    .as_f64()
                    .unwrap()
            );
        } else {
            assert_eq!(
                f64::from_bits(w[5]),
                notes[0]["frequency"].as_f64().unwrap()
            );
            assert_eq!(
                f64::from_bits(w[6]),
                notes[1]["frequency"].as_f64().unwrap()
            );
        }
    }
}

#[test]
fn actual_cycle_voice_is_spatial_held_and_retired_on_the_shared_context() {
    for kind in [Kind::Bike, Kind::Moto, Kind::Heavy] {
        let (mut sound, mut voice) = audio::traffic_test_support::context();
        sound.sync_source_state(gate(), false);
        let before = audio::traffic_test_support::random(&sound);
        assert_eq!(sound.toot(Input { kind, ..input() }), Submit::Queued);
        assert_eq!(
            audio::traffic_test_support::random(&sound) == before,
            kind == Kind::Bike
        );
        let mut energy = [0.; 2];
        let mut peak = 0f32;
        for _ in 0..4410 {
            for e in &mut energy {
                let x = voice.next().unwrap();
                assert!(x.is_finite());
                *e += f64::from(x).powi(2);
                peak = peak.max(x.abs());
            }
        }
        assert!(energy[1] > energy[0]);
        assert!(peak > 0.01 && peak < 0.7);
        eprintln!(
            "5m {kind:?} source toot first100ms RMS {:.2}dBFS peak {:.2}dBFS",
            10. * ((energy[0] + energy[1]) / 8820.).log10(),
            20. * f64::from(peak).log10()
        );
        sound.sync_source_state(
            Gate {
                running: false,
                ..gate()
            },
            false,
        );
        let clock = sound.clock_frames();
        assert_eq!(rms(&mut voice, 4410), 0.);
        assert_eq!(sound.clock_frames(), clock);
        sound.begin_epoch(77);
        sound.sync_source_state(gate(), false);
        assert!(rms(&mut voice, 4410) > 1e-5);
        rms(&mut voice, 50000);
        assert_eq!(sound.toot_stats().reserved, 0);
        assert_eq!(sound.set_volume(Bus::Horns, 0.), MixSubmit::Queued);
        rms(&mut voice, 44100);
        assert_eq!(sound.toot(Input { kind, ..input() }), Submit::Queued);
        assert!(rms(&mut voice, 50000) < 1e-6);
    }
}
#[test]
fn late_command_never_catches_up_oscillator_history_and_pending_freezes_on_hold() {
    let (mut c, mut d) = Control::new();
    c.set_state(gate());
    for _ in 0..256 {
        d.frame();
    }
    assert_eq!(c.submit(input(), || 0, || 0.5), Submit::Queued);
    c.set_state(Gate {
        running: false,
        ..gate()
    });
    assert_eq!(d.frame(), [0.; 2]);
    assert_eq!(d.frames, 256);
    c.set_state(gate());
    let first = d.frame();
    assert_eq!(first, [0.; 2]);
    assert!(d.frame().iter().any(|x| *x != 0.));
}
#[test]
fn unwinding_provider_publishes_inert_queue_slot_and_releases_tail_before_resuming_panic() {
    let (mut c, mut d) = Control::new();
    c.set_state(gate());
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        c.submit(input(), || panic!("provider contract violation"), || 0.5);
    }));
    assert!(result.is_err());
    assert_eq!(c.stats().reserved, 0);
    assert_eq!(c.submit(input(), || 0, || 0.5), Submit::Queued);
    for _ in 0..44100 {
        d.frame();
    }
    assert_eq!(c.stats().reserved, 0);
    assert_eq!(c.stats().retired, 1);
}
#[test]
fn static_invoice_equals_the_actual_retained_heap_before_any_submission() {
    // Browser hosts prepay this bound before construction; it must name the
    // same Arc blocks, banks and tables the Control actually retains.
    let (mut c, mut d) = Control::new();
    assert_eq!(c.retained_bytes(), Control::retained_bytes_bound());
    c.set_state(gate());
    assert_eq!(c.submit(input(), || 0, || 0.5), Submit::Queued);
    for _ in 0..44100 {
        d.frame();
    }
    assert_eq!(c.retained_bytes(), Control::retained_bytes_bound());
    assert!(Control::retained_bytes_bound() < 1024 * 1024);
}
#[test]
fn fixed_prepared_tables_queue_and_callback_voice_owners_fit_declared_bound() {
    let (c, d) = Control::new();
    // Both frequency banks, the prepared bell, envelopes and complete owner
    // storage. No recordings or decoder scratch are retained for Toot.
    let bytes = c.stats().retained_bytes;
    assert!(bytes < 1024 * 1024);
    assert_eq!(Arc::strong_count(&c._prepared), 2);
    assert_eq!(Arc::strong_count(&c.shared), 2);
    eprintln!(
        "toot retained requested bytes={bytes}, context tail capacity={}, queue64",
        d.voices.len()
    );
}
