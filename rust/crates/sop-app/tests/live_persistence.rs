use serde_json::{Value, json};
use sop_app::persistence::{
    self, SaveData,
    live::{
        self, AdapterError, CaptureInput, CarCapture, LocalPose, QualifiedCarDescriptor,
        TicketCapture,
    },
};
use sop_core::{
    clock::Clock,
    health::Health,
    money::{HeldTicket, Wallet},
};
use sop_world::MapIndex;

fn fixture() -> Value {
    serde_json::from_slice(include_bytes!("../../../tests/fixtures/live-save.json")).unwrap()
}
fn n(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn index(frame: &Value) -> MapIndex {
    let mut value = frame.clone();
    for (key,value_to_add) in json!({"format":2,"built":"source-fixture","tile":250,"cols":1,"rows":1,"tiles":[],"terrain":{"n":63,"step":250.0/62.0,"min":0,"max":0}}).as_object().unwrap(){value[key]=value_to_add.clone();}
    serde_json::from_value(value).unwrap()
}
fn held(value: &Value) -> Option<HeldTicket> {
    value.as_object().map(|_| HeldTicket {
        from: n(&value["from"]),
        minutes: n(&value["minutes"]),
    })
}
fn near(actual: f64, expected: f64, tolerance: f64, name: &str) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{name}: {actual} != {expected}"
    );
}
fn raw(source: &SaveData, path: &[&str]) -> String {
    source.field_raw(path).unwrap().unwrap().get().to_owned()
}
fn capture_case(case: &Value) -> SaveData {
    let baseline = persistence::decode(case["baseline_raw"].as_str().unwrap()).unwrap();
    let source = &case["input"];
    let clock = Clock {
        t: n(&source["clock"]),
        linked_time: true,
    };
    let mut wallet = Wallet::new(None);
    wallet.balance = n(&source["money"]);
    wallet.set_held(held(&source["ticket"]));
    let mut health = Health::new();
    health.value = n(&source["health"]);
    let car = match case["car_mode"].as_str().unwrap() {
        "foot" => CarCapture::StillOnFoot,
        "exited" => CarCapture::Exited,
        "occupied" => CarCapture::Occupied {
            descriptor: QualifiedCarDescriptor {
                type_key: source["descriptor"]["type_key"].as_str().unwrap(),
                paint: source["descriptor"]["paint"].as_str().unwrap(),
                model: source["descriptor"]["model"].as_str(),
            },
            damage: n(&source["damage"]),
        },
        _ => unreachable!(),
    };
    let ticket = match case["ticket_mode"].as_str().unwrap() {
        "unchanged" => TicketCapture::Unchanged,
        "purchased" => TicketCapture::Purchased,
        "expired" => TicketCapture::Expired,
        _ => unreachable!(),
    };
    live::capture_existing(
        &baseline,
        &index(&case["frame"]),
        CaptureInput {
            at: n(&source["at"]),
            pose: LocalPose {
                east: n(&source["pose"]["east"]),
                north: n(&source["pose"]["north"]),
                heading: n(&source["pose"]["heading"]),
            },
            clock: &clock,
            wallet: &wallet,
            health: &health,
            car,
            ticket,
        },
    )
    .unwrap()
}

#[test]
fn actual_source_capture_fields_overlay_without_losing_opaque_state() {
    for case in fixture()["captures"].as_array().unwrap() {
        let source = persistence::decode(case["baseline_raw"].as_str().unwrap()).unwrap();
        assert!(
            source.try_value().is_err(),
            "source fixture exercises opaque lone UTF-16"
        );
        let result = capture_case(case);
        for key in ["at", "lat", "lon", "heading", "clock", "money", "health"] {
            let actual = n(&result.field_value(&[key]).unwrap().unwrap());
            near(
                actual,
                n(&case["expected"][key]),
                if key == "lat" || key == "lon" {
                    1e-10
                } else {
                    0.0
                },
                key,
            );
        }
        for key in [
            "weather",
            "jobs",
            "rep",
            "heat",
            "season",
            "street",
            "extension",
            "area",
        ] {
            assert_eq!(
                raw(&result, &[key]),
                raw(&source, &[key]),
                "{} preserves {key}",
                case["name"]
            );
        }
        match case["car_mode"].as_str().unwrap() {
            "occupied" => {
                assert_eq!(
                    result
                        .field_value(&["car", "damage"])
                        .unwrap()
                        .unwrap()
                        .as_f64(),
                    case["expected_car_damage"].as_f64()
                );
                for key in [
                    "type",
                    "paint",
                    "variant",
                    "box",
                    "radio",
                    "broken",
                    "blows",
                    "ram",
                    "extension",
                ] {
                    assert_eq!(
                        raw(&result, &["car", key]),
                        raw(&source, &["car", key]),
                        "car sibling {key}"
                    );
                }
            }
            _ => assert_eq!(raw(&result, &["car"]), "null"),
        }
        if case["ticket_mode"] == "unchanged" {
            assert_eq!(raw(&result, &["ticket"]), raw(&source, &["ticket"]));
        } else {
            let expected: Value =
                serde_json::from_str(case["expected_ticket_raw"].as_str().unwrap()).unwrap();
            assert_eq!(result.field_value(&["ticket"]).unwrap().unwrap(), expected);
        }
        assert!(persistence::decode(&persistence::encode(&result).unwrap()).is_ok());
    }
}

#[test]
fn source_resume_scalars_and_fallback_are_owned_without_mutating_the_document() {
    for case in fixture()["restores"].as_array().unwrap() {
        let source = persistence::decode(case["raw"].as_str().unwrap()).unwrap();
        let before = persistence::encode(&source).unwrap();
        let plan = live::prepare_restore(&source, &index(&case["frame"])).unwrap();
        let expected = &case["expected"];
        for i in 0..2 {
            near(
                plan.target[i],
                n(&expected["target"][i]),
                1e-6,
                "source local target",
            );
            near(
                plan.unavailable_fallback[i],
                n(&case["fallback"][i]),
                1e-6,
                "source unavailable clamp",
            );
        }
        assert_eq!(plan.car_heading, n(&expected["car_heading"]));
        assert_eq!(plan.clock_t, n(&expected["clock_t"]));
        assert_eq!(plan.night, expected["night"].as_bool().unwrap());
        assert_eq!(plan.vitals.money, n(&expected["money"]));
        assert_eq!(plan.vitals.health, n(&expected["health"]));
        assert_eq!(plan.vitals.heat, n(&expected["heat"]));
        assert_eq!(plan.held_ticket, held(&expected["held"]));
        if let Some(car) = &plan.car {
            assert_eq!(car.raw.get(), raw(&source, &["car"]));
        }
        if case["name"] == "opaque-descriptor" {
            assert!(plan.car.as_ref().unwrap().descriptor.is_none());
        }
        if case["name"] == "unsupported-car-candidate" {
            assert_eq!(
                plan.car
                    .as_ref()
                    .unwrap()
                    .descriptor
                    .as_ref()
                    .unwrap()
                    .type_key,
                "future-unsupported"
            );
        }
        assert_eq!(persistence::encode(&source).unwrap(), before);
    }
}

#[test]
fn missing_car_and_ticket_lifecycle_gates_leave_the_baseline_unchanged() {
    let f = fixture();
    let baseline = persistence::decode(f["captures"][1]["baseline_raw"].as_str().unwrap()).unwrap();
    let before = persistence::encode(&baseline).unwrap();
    let index = index(&f["captures"][1]["frame"]);
    let clock = Clock {
        t: 36000.0,
        linked_time: false,
    };
    let mut wallet = Wallet::default();
    wallet.set_held(Some(HeldTicket {
        from: 10.0,
        minutes: 90.0,
    }));
    let health = Health::default();
    let attempt = |car, ticket, wallet: &Wallet| {
        live::capture_existing(
            &baseline,
            &index,
            CaptureInput {
                at: 1.0,
                pose: LocalPose {
                    east: 0.0,
                    north: 0.0,
                    heading: 0.0,
                },
                clock: &clock,
                wallet,
                health: &health,
                car,
                ticket,
            },
        )
    };
    assert!(matches!(
        attempt(CarCapture::StillOnFoot, TicketCapture::Unchanged, &wallet),
        Err(AdapterError::MissingLiveField(_))
    ));
    for descriptor in [
        QualifiedCarDescriptor {
            type_key: "other",
            paint: "#123456",
            model: Some("sport"),
        },
        QualifiedCarDescriptor {
            type_key: "hatch",
            paint: "other",
            model: Some("sport"),
        },
        QualifiedCarDescriptor {
            type_key: "hatch",
            paint: "#123456",
            model: None,
        },
    ] {
        assert!(matches!(
            attempt(
                CarCapture::Occupied {
                    descriptor,
                    damage: 0.0
                },
                TicketCapture::Unchanged,
                &wallet
            ),
            Err(AdapterError::CarDescriptorMismatch)
        ));
    }
    assert!(matches!(
        attempt(CarCapture::Exited, TicketCapture::Expired, &wallet),
        Err(AdapterError::TicketLifecycleMismatch)
    ));
    wallet.set_held(None);
    assert!(matches!(
        attempt(CarCapture::Exited, TicketCapture::Unchanged, &wallet),
        Err(AdapterError::TicketLifecycleMismatch)
    ));
    assert!(matches!(
        attempt(CarCapture::Exited, TicketCapture::Purchased, &wallet),
        Err(AdapterError::TicketLifecycleMismatch)
    ));
    assert_eq!(persistence::encode(&baseline).unwrap(), before);
    let no_car = persistence::decode(f["captures"][0]["baseline_raw"].as_str().unwrap()).unwrap();
    let descriptor = QualifiedCarDescriptor {
        type_key: "hatch",
        paint: "#123456",
        model: Some("sport"),
    };
    assert!(matches!(
        live::capture_existing(
            &no_car,
            &index,
            CaptureInput {
                at: 1.0,
                pose: LocalPose {
                    east: 0.0,
                    north: 0.0,
                    heading: 0.0
                },
                clock: &clock,
                wallet: &wallet,
                health: &health,
                car: CarCapture::Occupied {
                    descriptor,
                    damage: 0.0
                },
                ticket: TicketCapture::Cleared
            }
        ),
        Err(AdapterError::MissingLiveField("saved car baseline"))
    ));
}

#[test]
fn explicit_repurchase_replaces_metadata_even_when_numeric_ticket_is_unchanged() {
    let f = fixture();
    let mut case = f["captures"][0].clone();
    case["ticket_mode"] = json!("purchased");
    let result = capture_case(&case);
    assert_eq!(
        result.field_value(&["ticket"]).unwrap().unwrap(),
        json!({"from":10,"minutes":90})
    );
}

#[test]
fn geography_area_and_invalid_live_field_errors_are_explicit() {
    let f = fixture();
    let case = &f["captures"][0];
    let baseline = persistence::decode(case["baseline_raw"].as_str().unwrap()).unwrap();
    let before = persistence::encode(&baseline).unwrap();
    let mut map = index(&case["frame"]);
    map.area = "other".into();
    assert!(matches!(
        live::prepare_restore(&baseline, &map),
        Err(AdapterError::WrongArea)
    ));
    map.area = "ujezd".into();
    map.bbox_wgs84 = None;
    assert!(matches!(
        live::prepare_restore(&baseline, &map),
        Err(AdapterError::Projection(_))
    ));
    let map = index(&case["frame"]);
    let wallet = Wallet::default();
    let health = Health::default();
    let clock = Clock {
        t: f64::NAN,
        linked_time: false,
    };
    assert!(matches!(
        live::capture_existing(
            &baseline,
            &map,
            CaptureInput {
                at: 1.0,
                pose: LocalPose {
                    east: 0.0,
                    north: 0.0,
                    heading: 0.0
                },
                clock: &clock,
                wallet: &wallet,
                health: &health,
                car: CarCapture::StillOnFoot,
                ticket: TicketCapture::Unchanged
            }
        ),
        Err(AdapterError::InvalidLiveField("clock"))
    ));
    assert_eq!(persistence::encode(&baseline).unwrap(), before);
}
