use serde_json::{Value, json, value::RawValue};
use sop_app::persistence::{
    self, DecodeError, SaveData,
    live::{
        self, AdapterError, CaptureInput, CarCapture, FreshCaptureInput, FreshCar, FreshTicket,
        LocalPose, QualifiedCarDescriptor, QualifiedCarInput, TicketCapture,
    },
};
use sop_core::{
    clock::Clock,
    health::Health,
    money::{HeldTicket, Wallet},
};
use sop_world::MapIndex;

fn fixture() -> Value {
    serde_json::from_slice(include_bytes!("../../../tests/fixtures/fresh-save.json")).unwrap()
}
fn n(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn index(frame: &Value) -> MapIndex {
    let mut value = frame.clone();
    for(k,v)in json!({"format":2,"built":"source-fixture","tile":250,"cols":1,"rows":1,"tiles":[],"terrain":{"n":63,"step":250.0/62.0,"min":0,"max":0}}).as_object().unwrap(){value[k]=v.clone();}
    serde_json::from_value(value).unwrap()
}
fn held(v: &Value) -> Option<HeldTicket> {
    v.as_object().map(|_| HeldTicket {
        from: n(&v["from"]),
        minutes: n(&v["minutes"]),
    })
}
fn raw(v: &Value) -> Box<RawValue> {
    RawValue::from_string(v.as_str().unwrap().into()).unwrap()
}
fn field(source: &SaveData, path: &[&str]) -> Option<String> {
    source.field_raw(path).unwrap().map(|v| v.get().to_owned())
}
fn pose(case: &Value) -> LocalPose {
    LocalPose {
        east: n(&case["pose"]["east"]),
        north: n(&case["pose"]["north"]),
        heading: n(&case["pose"]["heading"]),
    }
}
fn descriptor(case: &Value) -> QualifiedCarDescriptor<'_> {
    QualifiedCarDescriptor {
        type_key: case["descriptor"]["type_key"].as_str().unwrap(),
        paint: case["descriptor"]["paint"].as_str().unwrap(),
        model: case["descriptor"]["model"].as_str(),
    }
}
fn capture(case: &Value) -> Result<SaveData, AdapterError> {
    let clock = Clock {
        t: n(&case["clock"]),
        linked_time: false,
    };
    let mut wallet = Wallet::default();
    wallet.balance = n(&case["money"]);
    wallet.set_held(held(&case["held"]));
    let health = Health {
        value: n(&case["health"]),
        ..Health::default()
    };
    let street = raw(&case["street_raw"]);
    let weather = raw(&case["weather_raw"]);
    let jobs = raw(&case["jobs_raw"]);
    let rep = raw(&case["rep_raw"]);
    let car = raw(&case["car_raw"]);
    let ticket = raw(&case["ticket_raw"]);
    let car = if case["descriptor"].is_null() {
        FreshCar::OnFoot
    } else {
        FreshCar::Occupied(QualifiedCarInput {
            descriptor: descriptor(case),
            raw: &car,
        })
    };
    let ticket = match case["ticket_mode"].as_str().unwrap() {
        "held" => FreshTicket::HeldRaw(&ticket),
        "purchased" => FreshTicket::Purchased,
        "absent" => FreshTicket::Absent,
        _ => unreachable!(),
    };
    live::capture_fresh(
        &index(&case["frame"]),
        FreshCaptureInput {
            at: n(&case["at"]),
            pose: pose(case),
            clock: &clock,
            wallet: &wallet,
            health: &health,
            street: &street,
            heat: n(&case["heat"]),
            season: case["season"].as_f64(),
            weather: &weather,
            jobs: &jobs,
            rep: &rep,
            car,
            ticket,
        },
    )
}

#[test]
fn complete_actual_source_captures_and_schema_rejections_match() {
    for case in fixture()["cases"].as_array().unwrap() {
        let result = capture(case);
        assert_eq!(
            result.is_ok(),
            case["accepted"].as_bool().unwrap(),
            "{}: {result:?}",
            case["name"]
        );
        if let Ok(result) = result {
            let expected = persistence::decode(case["expected_raw"].as_str().unwrap()).unwrap();
            for key in [
                "v", "area", "at", "heading", "street", "car", "money", "ticket", "health", "heat",
                "clock", "season", "weather", "jobs", "rep",
            ] {
                assert_eq!(
                    field(&result, &[key]),
                    field(&expected, &[key]),
                    "{} {key}",
                    case["name"]
                );
            }
            let a = result.position();
            let b = expected.position();
            assert!(
                (a.lat - b.lat).abs() < 1e-10 && (a.lon - b.lon).abs() < 1e-10,
                "source CRS"
            );
            if case["name"] == "undefined-optionals-omitted" {
                assert!(field(&result, &["season"]).is_none());
                for key in ["box", "radio", "broken", "ram"] {
                    assert!(field(&result, &["car", key]).is_none(), "undefined {key}");
                }
            }
        }
    }
}

#[test]
fn opaque_raw_fields_are_retained_and_ticket_intent_is_explicit() {
    let f = fixture();
    let mut case = f["cases"][0].clone();
    case["street_raw"] = json!("\"\\ud800\"");
    case["weather_raw"] =
        json!("{\"kind\":\"rain\",\"fixed\":true,\"opaque\":{\"\\ud800\":\"\\udfff\"}}");
    case["rep_raw"] = json!("{\"resident\":2,\"\\ud800\":[\"\\udfff\"]}");
    let result = capture(&case).unwrap();
    assert!(result.try_value().is_err());
    for key in ["street", "weather", "jobs", "rep", "ticket"] {
        assert_eq!(
            field(&result, &[key]).unwrap(),
            case[format!("{key}_raw")].as_str().unwrap()
        );
    }
    case["held"]["from"] = json!(11);
    assert!(matches!(
        capture(&case),
        Err(AdapterError::TicketLifecycleMismatch)
    ));
    case["ticket_mode"] = json!("absent");
    assert!(matches!(
        capture(&case),
        Err(AdapterError::TicketLifecycleMismatch)
    ));
    case["ticket_mode"] = json!("purchased");
    let result = capture(&case).unwrap();
    assert_eq!(
        result.field_value(&["ticket"]).unwrap().unwrap(),
        json!({"from":11,"minutes":90})
    );
    case["held"] = Value::Null;
    assert!(matches!(
        capture(&case),
        Err(AdapterError::TicketLifecycleMismatch)
    ));
    case["ticket_mode"] = json!("held");
    case["ticket_raw"] = json!("null");
    assert!(matches!(
        capture(&case),
        Err(AdapterError::TicketLifecycleMismatch)
    ));
}

#[test]
fn qualified_new_vehicle_is_explicit_and_failures_preserve_imported_state() {
    let f = fixture();
    let baseline = capture(&f["cases"][0]).unwrap();
    let before = persistence::encode(&baseline).unwrap();
    let driving = &f["cases"][1];
    let clock = Clock {
        t: n(&driving["clock"]),
        linked_time: false,
    };
    let mut wallet = Wallet::default();
    wallet.balance = n(&driving["money"]);
    wallet.set_held(held(&driving["held"]));
    let health = Health {
        value: n(&driving["health"]),
        ..Health::default()
    };
    let raw = raw(&driving["car_raw"]);
    let descriptor = descriptor(driving);
    let map = index(&driving["frame"]);
    let input = |damage| CaptureInput {
        at: n(&driving["at"]),
        pose: pose(driving),
        clock: &clock,
        wallet: &wallet,
        health: &health,
        car: CarCapture::Occupied { descriptor, damage },
        ticket: TicketCapture::Unchanged,
    };
    assert!(matches!(
        live::capture_existing(&baseline, &map, input(9.0)),
        Err(AdapterError::MissingLiveField("saved car baseline"))
    ));
    assert!(matches!(
        live::capture_new_vehicle(
            &baseline,
            &map,
            input(8.0),
            QualifiedCarInput {
                descriptor,
                raw: &raw
            }
        ),
        Err(AdapterError::InvalidLiveField(
            "qualified car damage mismatch"
        ))
    ));
    let wrong = QualifiedCarDescriptor {
        paint: "unqualified",
        ..descriptor
    };
    assert!(matches!(
        live::capture_new_vehicle(
            &baseline,
            &map,
            input(9.0),
            QualifiedCarInput {
                descriptor: wrong,
                raw: &raw
            }
        ),
        Err(AdapterError::CarDescriptorMismatch)
    ));
    let result = live::capture_new_vehicle(
        &baseline,
        &map,
        input(9.0),
        QualifiedCarInput {
            descriptor,
            raw: &raw,
        },
    )
    .unwrap();
    assert_eq!(field(&result, &["car"]).unwrap(), raw.get());
    for key in [
        "jobs", "rep", "weather", "heat", "season", "street", "ticket",
    ] {
        assert_eq!(field(&result, &[key]), field(&baseline, &[key]));
    }
    assert_eq!(persistence::encode(&baseline).unwrap(), before);
}

#[test]
fn fresh_composition_rejects_descriptor_and_resource_errors_before_any_side_effect() {
    let f = fixture();
    let mut case = f["cases"][1].clone();
    case["descriptor"]["paint"] = json!("mismatch");
    assert!(matches!(
        capture(&case),
        Err(AdapterError::CarDescriptorMismatch)
    ));
    let mut case = f["cases"][0].clone();
    case["jobs_raw"] = json!(format!(
        "{{\"done\":{{\"large\":\"{}\"}},\"failed\":0,\"earned\":0}}",
        "x".repeat(16 * 1024 * 1024)
    ));
    assert!(matches!(
        capture(&case),
        Err(AdapterError::Save(DecodeError::ResourceLimit))
    ));
    let mut case = f["cases"][0].clone();
    case["weather_raw"] = json!(format!(
        "{{\"kind\":\"rain\",\"fixed\":true,\"deep\":{}0{}}}",
        "[".repeat(65_536),
        "]".repeat(65_536)
    ));
    assert!(matches!(
        capture(&case),
        Err(AdapterError::Save(DecodeError::ResourceLimit))
    ));
}
