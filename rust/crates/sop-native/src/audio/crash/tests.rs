use super::*;
use serde_json::{Value, json};
fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../tests/fixtures/crash-audio.json"
    ))
    .unwrap()
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 2e-12 * b.abs().max(1.0), "{a} != {b}");
}
fn equivalent(actual: &Value, expected: &Value) {
    match (actual, expected) {
        (Value::Number(a), Value::Number(b)) => close(a.as_f64().unwrap(), b.as_f64().unwrap()),
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len());
            for (a, b) in a.iter().zip(b) {
                equivalent(a, b);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len());
            for (k, a) in a {
                equivalent(a, &b[k]);
            }
        }
        _ => assert_eq!(actual, expected),
    }
}
fn durations() -> [Option<f64>; 13] {
    std::array::from_fn(|i| Some(recordings::NAMES[i].source_frames() as f64 / 44100.0))
}
fn random(seed: &mut u64) -> f64 {
    *seed = *seed * 16807 % 2147483647;
    *seed as f64 / 2147483647.0
}
#[test]
fn actual_source_all_kinds_pick_boundaries_and_partial_readiness() {
    let f = fixture();
    for c in f["recipes"].as_array().unwrap() {
        let input = &c["input"];
        let kind: Kind = serde_json::from_value(input["kind"].clone()).unwrap();
        let m = mix(
            input["speed"].as_f64().unwrap(),
            kind,
            input["mass"].as_f64().unwrap(),
        )
        .unwrap();
        equivalent(&serde_json::to_value(m).unwrap(), &c["mix"]);
        let selected: recordings::Name = serde_json::from_value(c["selected"].clone()).unwrap();
        let mut d = durations();
        match input["ready"].as_str().unwrap() {
            "none" => d = [None; 13],
            "except-selected" => d[selected as usize] = None,
            _ => {}
        }
        let mut seed = 17;
        let mut draws = 0;
        let r = recipe::build(m, 0.83, 9750.0, 2.125, &d, || {
            draws += 1;
            random(&mut seed)
        })
        .unwrap();
        assert_eq!(r.selected, selected);
        assert_eq!(r.recorded, c["recorded"].as_bool().unwrap());
        assert_eq!(draws, c["draws"].as_u64().unwrap());
        close(r.end, c["end"].as_f64().unwrap());
        equivalent(
            &serde_json::to_value(r.parts().collect::<Vec<_>>()).unwrap(),
            &c["parts"],
        );
    }
    let curve = recipe::saturate();
    for (i, v) in f["curve"].as_array().unwrap().iter().enumerate() {
        assert_eq!(curve[i], v.as_f64().unwrap() as f32);
    }
}
#[test]
fn actual_source_impact_delivery_is_ordered_and_reuses_its_event() {
    let trace = &fixture()["impact_trace"];
    assert_eq!(trace["delivered"], json!([1.2, 15]));
    assert_eq!(trace["order"], json!(["audio", "later", "audio", "later"]));
    assert_eq!(trace["copied"], json!([1.2, 15]));
    assert_eq!(trace["aliased"], json!([15, 15]));
    assert_eq!(trace["same_object"], true);
    for speed in trace["speeds"].as_array().unwrap() {
        let speed = speed.as_f64().unwrap();
        assert_eq!(
            source_emits(speed, true),
            trace["delivered"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v.as_f64() == Some(speed))
        );
    }
    // Native packet is a copied snapshot; the caller must take it at Sound's
    // listener invocation rather than retaining the source reused event alias.
    let first = input(0);
    let second = Input {
        speed: 3.0,
        ..first
    };
    assert_eq!(first.speed, 15.0);
    assert_eq!(second.speed, 3.0);
}
#[test]
fn actual_source_controller_listener_cooldown_cap_and_clock_order() {
    for c in fixture()["controls"].as_array().unwrap() {
        let mut control = Control::default();
        for step in c["steps"].as_array().unwrap() {
            let i = &step["input"];
            let l = &i["listener"];
            let n = |v: &Value, k: &str| v[k].as_f64().unwrap();
            let time = n(i, "time");
            control.set_state(Gate {
                running: i["running"] != false,
                on: i["on"] != false,
                playing: false,
            });
            if let Some(epoch) = i["epoch"].as_u64() {
                control.begin_epoch(epoch);
            }
            let input = Input {
                a: i["a"].as_u64().unwrap(),
                b: i["b"].as_u64(),
                speed: n(i, "speed"),
                kind: serde_json::from_value(i["kind"].clone()).unwrap(),
                x: n(i, "x"),
                y: n(i, "y"),
                mass: n(i, "mass"),
            };
            let listener = Listener {
                x: n(l, "x"),
                y: n(l, "y"),
                occupied: l["occupied"].as_u64(),
                right: l["right"].as_object().map(|_| EarRight {
                    x: n(&l["right"], "x"),
                    z: n(&l["right"], "z"),
                }),
            };
            let mut reads = 0;
            let mut draws = 0;
            let mut seed = 17;
            match control
                .inspect(input, listener, || {
                    reads += 1;
                    time
                })
                .unwrap()
            {
                Inspection::Ready(p) => {
                    assert!(
                        !step["parts"].as_array().unwrap().is_empty(),
                        "{} {time}",
                        c["name"]
                    );
                    // StereoPanner.pan.value is Float32 in the actual node.
                    assert_eq!(p.pan as f32, step["pan"].as_f64().unwrap() as f32);
                    let r = p
                        .recipe(&durations(), || {
                            draws += 1;
                            random(&mut seed)
                        })
                        .unwrap();
                    equivalent(
                        &serde_json::to_value(r.parts().collect::<Vec<_>>()).unwrap(),
                        &step["parts"],
                    );
                    p.commit(r.end).unwrap();
                }
                Inspection::Suppressed(_) => assert!(
                    step["parts"].as_array().unwrap().is_empty(),
                    "{} {time}",
                    c["name"]
                ),
            }
            assert_eq!(reads, step["reads"].as_u64().unwrap());
            assert_eq!(draws, step["draws"].as_u64().unwrap());
            equivalent(
                &json!(control.state.ends.iter().flatten().collect::<Vec<_>>()),
                &step["ends"],
            );
            // WeakMap retains old keys; bounded native eviction removes only entries
            // proven inert at >=1 s. Compare every source entry still relevant.
            for e in step["recent"].as_array().unwrap() {
                if time - n(e, "time") < 1.0 {
                    let actual = control
                        .state
                        .recent
                        .iter()
                        .flatten()
                        .find(|a| a.key == e["key"].as_u64().unwrap())
                        .unwrap();
                    close(actual.time, n(e, "time"));
                    close(actual.speed, n(e, "speed"));
                }
            }
        }
    }
}
fn input(a: u64) -> Input {
    Input {
        a,
        b: None,
        speed: 15.0,
        kind: Kind::Car,
        x: 0.0,
        y: 0.0,
        mass: 1400.0,
    }
}
fn listener(occupied: Option<u64>) -> Listener {
    Listener {
        x: 0.0,
        y: 0.0,
        occupied,
        right: None,
    }
}
fn running() -> Control {
    let mut c = Control::default();
    c.set_state(Gate {
        running: true,
        on: true,
        playing: false,
    });
    c
}
#[test]
fn explicit_native_bounds_and_transactional_errors_distinct_from_source_suppression() {
    let mut c = running();
    for key in 0..16 {
        match c.inspect(input(key), listener(Some(key)), || 0.0).unwrap() {
            Inspection::Ready(p) => p.commit(10.0).unwrap(),
            _ => panic!("mine must bypass source six cap"),
        }
    }
    assert_eq!(
        c.inspect(input(16), listener(Some(16)), || 0.0).err(),
        Some(Error::EventSlotsFull)
    );
    assert!(!c.state.recent.iter().flatten().any(|e| e.key == 16));
    assert!(matches!(
        c.inspect(input(16), listener(None), || 0.0).unwrap(),
        Inspection::Suppressed(Suppressed::SourceVoices)
    ));
    assert!(c.state.recent.iter().flatten().any(|e| e.key == 16));
    for key in 17..512 {
        assert!(matches!(
            c.inspect(input(key), listener(None), || 0.0).unwrap(),
            Inspection::Suppressed(Suppressed::SourceVoices)
        ));
    }
    assert_eq!(
        c.inspect(input(512), listener(None), || 0.0).err(),
        Some(Error::RecentFull)
    );
    assert_eq!(c.state.recent.iter().flatten().count(), 512);
    // All keys become inert exactly at one second, allowing bounded reuse.
    assert!(matches!(
        c.inspect(input(512), listener(None), || 1.0).unwrap(),
        Inspection::Suppressed(Suppressed::SourceVoices)
    ));
    assert_eq!(c.state.recent.iter().flatten().count(), 1);
    assert_eq!(
        c.inspect(input(513), listener(None), || 0.5).err(),
        Some(Error::ClockReversed)
    );
    let mut c = running();
    {
        let Inspection::Ready(p) = c.inspect(input(0), listener(None), || 0.0).unwrap() else {
            panic!()
        };
        assert_eq!(
            p.recipe(&durations(), || f64::NAN).err(),
            Some(Error::Random)
        );
        // Dropping uncommitted Pending models full queue / invalid random rollback.
    }
    assert!(c.state.recent.iter().all(Option::is_none));
    assert!(c.state.ends.iter().all(Option::is_none));
    assert!(!source_emits(f64::NAN, true));
    assert!(!source_emits(1.199999, true));
    assert!(source_emits(1.2, true));
    assert!(!source_emits(15.0, false));
}
#[test]
fn fixed_recipe_and_controller_have_no_heap_work() {
    let d = durations();
    let mut c = running();
    super::super::oneshot::audit_allocations(|| {
        for i in 0..1024 {
            let time = i as f64 * 4.0;
            let mut seed = 17;
            let Inspection::Ready(p) = c.inspect(input(i), listener(None), || time).unwrap() else {
                panic!()
            };
            let r = p
                .recipe(if i % 2 == 0 { &d } else { &[None; 13] }, || {
                    random(&mut seed)
                })
                .unwrap();
            assert!(r.count() <= 128);
            p.commit(r.end).unwrap();
            c.begin_epoch(i);
        }
    });
    assert!(std::mem::size_of::<recipe::Recipe>() <= 16 * 1024);
    assert!(std::mem::size_of::<Control>() <= 32 * 1024);
    println!(
        "crash control={} recipe={} part={} bytes",
        std::mem::size_of::<Control>(),
        std::mem::size_of::<recipe::Recipe>(),
        std::mem::size_of::<recipe::Part>()
    );
}
#[test]
fn actual_mono_aac_edits_sparse_pcm_and_optional_full_export() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/audio");
    let output = std::env::var_os("SOP_CRASH_PROBE_DIR").map(std::path::PathBuf::from);
    if let Some(p) = &output {
        std::fs::create_dir_all(p).unwrap();
    }
    let f = fixture();
    let mut bank = recordings::Bank::default();
    let view = bank.view();
    let mut metadata = Vec::new();
    assert_eq!(view.durations(), [None; 13]);
    for (i, name) in recordings::NAMES.into_iter().enumerate() {
        let bytes = std::fs::read(root.join(format!("{}.m4a", name.tag()))).unwrap();
        let encoded = bytes.len();
        let r = recordings::decode(name, bytes).unwrap();
        let expected = &f["assets"][i];
        assert_eq!(expected["name"], name.tag());
        assert_eq!(r.samples().len(), name.source_frames());
        assert_eq!(expected["length"], name.source_frames());
        assert_eq!(expected["channels"], 1);
        assert_eq!(expected["rate"], 44100);
        assert_eq!(r.priming, 1024);
        for s in expected["samples"].as_array().unwrap() {
            let frame = s["frame"].as_u64().unwrap() as usize;
            assert!(
                (f64::from(r.samples()[frame]) - s["output"].as_f64().unwrap()).abs() < 0.0002,
                "{} {frame}",
                name.tag()
            );
        }
        if let Some(p) = &output {
            let pcm: Vec<_> = r.samples().iter().flat_map(|v| v.to_le_bytes()).collect();
            std::fs::write(p.join(format!("native-{}.f32", name.tag())), pcm).unwrap();
        }
        metadata.push(json!({"name":name.tag(),"frames":r.samples().len(),"priming":r.priming,"trailing":r.trailing,"edit":r.edit,"encoded_bytes":encoded,"pcm_bytes":r.pcm_bytes()}));
        bank.attach(r).unwrap();
        assert!(view.get(name).is_some());
        assert_eq!(bank.ready_count(), i + 1);
    }
    assert_eq!(
        bank.pcm_bytes(),
        recordings::NAMES
            .iter()
            .map(|n| n.source_frames() * 4)
            .sum::<usize>()
    );
    if let Some(p) = &output {
        std::fs::write(
            p.join("native-metadata.json"),
            serde_json::to_vec_pretty(&metadata).unwrap(),
        )
        .unwrap();
    }
    assert_eq!(
        recordings::decode(recordings::Name::Car1, vec![0; 256 * 1024 + 1])
            .err()
            .unwrap()
            .failure,
        recordings::Failure::EncodedLimit
    );
    assert_eq!(
        recordings::decode(recordings::Name::Car1, vec![0; 8])
            .err()
            .unwrap()
            .failure,
        recordings::Failure::Edit
    );
    let duplicate = recordings::decode(
        recordings::Name::Car1,
        std::fs::read(root.join("crash-car-1.m4a")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        bank.attach(duplicate).err().unwrap().failure,
        recordings::Failure::Duplicate
    );
    let wrong = std::fs::read(root.join("crash-car-2.m4a")).unwrap();
    assert_eq!(
        recordings::decode(recordings::Name::Car1, wrong)
            .err()
            .unwrap()
            .failure,
        recordings::Failure::Frames
    );
}
