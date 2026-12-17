use serde_json::Value;
use sop_app::sound::{
    self, Contact, DoorSpatial, EarRight, FootfallInput, FootfallPicker, Footing, Gate, NotPlayed,
    WalkingGait,
};
fn fixture() -> Value {
    serde_json::from_slice(include_bytes!("../../../tests/fixtures/sound-e0af0444.json")).unwrap()
}
fn n(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
#[test]
fn recorded_door_and_foot_recipes_match_actual_source_nodes() {
    for c in fixture()["cases"].as_array().unwrap() {
        let i = &c["input"];
        let gate = Gate {
            running: i["running"].as_bool().unwrap(),
            on: i["on"].as_bool().unwrap(),
            playing: true,
        };
        let mut used = 0;
        let mut random = || {
            let v = n(&i["random"][used]);
            used += 1;
            v
        };
        let mut picker = FootfallPicker {
            last_step: i["last_step"].as_i64().unwrap_or(-1) as i32,
        };
        let actual = if c["kind"] == "door" {
            sound::door_recipe(
                gate,
                Some(n(&i["seconds"])),
                DoorSpatial {
                    distance: n(&i["distance"]),
                    east: n(&i["east"]),
                    north: n(&i["north"]),
                    right: i["right"].as_object().map(|_| EarRight {
                        x: n(&i["right"]["x"]),
                        z: n(&i["right"]["z"]),
                    }),
                },
                &mut random,
            )
        } else {
            picker.recipe(
                gate,
                Some(n(&i["seconds"])),
                FootfallInput {
                    kind: serde_json::from_value::<Contact>(i["kind"].clone()).unwrap(),
                    strength: n(&i["strength"]),
                    third: i["third"].as_bool().unwrap(),
                    footing: Some(serde_json::from_value::<Footing>(i["footing"].clone()).unwrap()),
                    shelter: Some(0.0),
                    reflections_ready: false,
                },
                &mut random,
            )
        };
        assert_eq!(used, c["used"].as_u64().unwrap() as usize);
        if c["kind"] == "foot" {
            assert_eq!(picker.last_step, c["last_step"].as_i64().unwrap() as i32);
        }
        if c["expected"].is_null() {
            assert!(actual.is_err());
        } else {
            let a = actual.unwrap();
            let e = &c["expected"];
            for (a, key) in [
                (a.offset, "offset"),
                (a.duration, "duration"),
                (a.rate, "rate"),
                (a.gain, "gain"),
                (a.q_db, "q_db"),
            ] {
                assert_eq!(a.to_bits(), n(&e[key]).to_bits(), "{} {key}", c["kind"]);
            }
            assert_eq!(a.pan, e["pan"].as_f64());
            assert_eq!(a.lowpass, e["lowpass"].as_f64());
        }
    }
}
#[test]
fn source_distance_gait_contacts_use_real_motion_and_air_time() {
    for c in fixture()["gait_cases"].as_array().unwrap() {
        let mut g = WalkingGait::default();
        for s in c["steps"].as_array().unwrap() {
            let i = &s["input"];
            let contact = g.advance(
                n(&i["dt"]),
                n(&i["metres"]),
                i["airborne"].as_bool().unwrap(),
            );
            let expected = s["contact"].as_str().map(|v| {
                if v == "step" {
                    Contact::Step
                } else {
                    Contact::Land
                }
            });
            assert_eq!(contact, expected);
            for (a, key) in [
                (g.phase, "phase"),
                (g.strength, "strength"),
                (g.landing, "landing"),
                (g.rise(), "rise"),
                (g.sway(), "sway"),
            ] {
                assert!(
                    (a - n(&s[key])).abs() < 1e-12,
                    "{} {key}: {a} != {}",
                    c["name"],
                    s[key]
                );
            }
        }
    }
}
#[test]
fn unqualified_samples_footing_and_shelter_do_not_consume_audio_rng() {
    let gate = Gate {
        running: true,
        on: true,
        playing: true,
    };
    let mut p = FootfallPicker::default();
    let input = FootfallInput {
        kind: Contact::Land,
        strength: 0.5,
        third: false,
        footing: None,
        shelter: Some(0.0),
        reflections_ready: false,
    };
    let mut random = || panic!("unready audio consumed random");
    assert!(matches!(
        p.recipe(gate, None, input, &mut random),
        Err(NotPlayed::NotReady)
    ));
    assert!(matches!(
        p.recipe(gate, Some(7.25), input, &mut random),
        Err(NotPlayed::MissingFooting)
    ));
    assert!(matches!(
        p.recipe(
            gate,
            Some(7.25),
            FootfallInput {
                footing: Some(Footing::Hard),
                shelter: None,
                ..input
            },
            &mut random
        ),
        Err(NotPlayed::MissingShelter)
    ));
    assert!(matches!(
        p.recipe(
            gate,
            Some(7.25),
            FootfallInput {
                footing: Some(Footing::Hard),
                shelter: Some(0.5),
                ..input
            },
            &mut random
        ),
        Err(NotPlayed::ReflectionsNotReady)
    ));
}
