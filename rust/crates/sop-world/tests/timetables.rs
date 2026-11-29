use serde_json::Value;
use sop_core::clock::Clock;
use sop_world::timetables::{self, DecodeError, Limits};

fn fixture() -> Value {
    serde_json::from_slice(include_bytes!("../../../tests/fixtures/timetables.json")).unwrap()
}
fn parse(raw: &[u8], kind: &str, limits: Limits) -> Result<(Value, Vec<bool>), DecodeError> {
    if kind == "tram" {
        let doc = timetables::parse_trams(raw, limits)?;
        let runnable = (0..doc.lines().len())
            .map(|i| doc.timetable(i).is_ok())
            .collect();
        Ok((doc.raw().clone(), runnable))
    } else {
        let doc = timetables::parse_metro(raw, limits)?;
        let runnable = (0..doc.lines().len())
            .map(|i| doc.timetable(i).is_ok())
            .collect();
        Ok((doc.raw().clone(), runnable))
    }
}

#[test]
fn actual_source_shape_acceptance_is_separate_from_schedule_readiness() {
    for case in fixture()["cases"].as_array().unwrap() {
        let raw = case["raw"].as_str().unwrap();
        let actual = parse(
            raw.as_bytes(),
            case["kind"].as_str().unwrap(),
            Limits::default(),
        );
        assert_eq!(
            actual.is_ok(),
            case["accepted"].as_bool().unwrap(),
            "{} {}: {actual:?}",
            case["kind"],
            case["name"]
        );
        if let Ok((document, runnable)) = actual {
            assert_eq!(
                document,
                serde_json::from_str::<Value>(raw).unwrap(),
                "opaque fields retained"
            );
            for ready in runnable {
                assert_eq!(
                    ready,
                    case["runnable"].as_bool().unwrap(),
                    "{} {}",
                    case["kind"],
                    case["name"]
                );
            }
        }
    }
}

#[test]
fn existing_generated_tram_and_metro_assets_match_actual_source_observations() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../");
    for case in fixture()["real_documents"].as_array().unwrap() {
        let bytes = std::fs::read(root.join(case["path"].as_str().unwrap())).unwrap();
        let records = case["records"].as_array().unwrap();
        if case["kind"] == "tram" {
            let doc = timetables::parse_trams(&bytes, Limits::default()).unwrap();
            assert_eq!(doc.lines().len(), records.len());
            for (i, record) in records.iter().enumerate() {
                assert_eq!(doc.lines()[i]["ref"], record["ref"]);
                assert_eq!(
                    doc.lines()[i]["pts"].as_array().unwrap().len(),
                    record["points"].as_u64().unwrap() as usize
                );
                assert_eq!(
                    doc.lines()[i]["stops"].as_array().unwrap().len(),
                    record["stops"].as_u64().unwrap() as usize
                );
                let schedule = doc.timetable(i).unwrap();
                for sample in record["samples"].as_array().unwrap() {
                    let c = Clock {
                        t: sample["t"].as_f64().unwrap(),
                        linked_time: false,
                    };
                    assert_eq!(
                        schedule.trips_per_hour(&c).unwrap().to_bits(),
                        sample["per_hour"].as_f64().unwrap().to_bits(),
                        "tram {} at {}",
                        record["ref"],
                        c.t
                    );
                }
            }
        } else {
            let doc = timetables::parse_metro(&bytes, Limits::default()).unwrap();
            assert_eq!(doc.lines().len(), records.len());
            for (i, record) in records.iter().enumerate() {
                assert_eq!(doc.lines()[i]["ref"], record["ref"]);
                assert_eq!(
                    doc.lines()[i]
                        .get("path")
                        .map_or(0, |v| v.as_array().unwrap().len()),
                    record["points"].as_u64().unwrap() as usize
                );
                assert_eq!(
                    doc.lines()[i]["stations"].as_array().unwrap().len(),
                    record["stops"].as_u64().unwrap() as usize
                );
                let schedule = doc.timetable(i).unwrap();
                for sample in record["samples"].as_array().unwrap() {
                    let c = Clock {
                        t: sample["t"].as_f64().unwrap(),
                        linked_time: false,
                    };
                    assert_eq!(
                        schedule.per_hour(&c).unwrap().to_bits(),
                        sample["per_hour"].as_f64().unwrap().to_bits()
                    );
                    assert_eq!(schedule.metro_opens(&c), sample["opens"].as_f64());
                }
            }
        }
    }
}

#[test]
fn explicit_resource_caps_and_narrow_json_boundary() {
    let limits = Limits::default();
    assert!(matches!(
        timetables::parse_trams(b"{\"lines\":[]}", Limits { bytes: 3, ..limits }),
        Err(DecodeError::Resource("byte"))
    ));
    assert!(matches!(
        timetables::parse_trams(b"{\"lines\":[{}]}", Limits { lines: 0, ..limits }),
        Err(DecodeError::Resource("line count"))
    ));
    assert!(matches!(
        timetables::parse_trams(
            b"{\"lines\":[],\"extra\":[0,0,0]}",
            Limits { nodes: 4, ..limits }
        ),
        Err(DecodeError::Resource("node count"))
    ));
    for requested_depth in [64, 100_000] {
        let raw = format!(
            "{{\"lines\":[],\"extra\":{}0{}}}",
            "[".repeat(100_000),
            "]".repeat(100_000)
        );
        assert!(matches!(
            timetables::parse_trams(
                raw.as_bytes(),
                Limits {
                    depth: requested_depth,
                    ..limits
                }
            ),
            Err(DecodeError::Resource("depth"))
        ));
    }
    for raw in [
        "{",
        "{\"lines\":[],\"extra\":1e999}",
        "{\"lines\":[],\"extra\":\"\\ud800\"}",
    ] {
        assert!(matches!(
            timetables::parse_trams(raw.as_bytes(), limits),
            Err(DecodeError::Json(_))
        ));
    }
    for case in fixture()["profile_cases"].as_array().unwrap() {
        assert_eq!(case["source"], true, "source permits these opaque values");
        let error =
            timetables::parse_trams(case["raw"].as_str().unwrap().as_bytes(), limits).unwrap_err();
        match case["boundary"].as_str().unwrap() {
            "json" => assert!(matches!(error, DecodeError::Json(_))),
            "depth" => assert!(matches!(error, DecodeError::Resource("depth"))),
            _ => unreachable!(),
        }
    }
}

#[test]
fn malformed_source_helper_observations_do_not_become_runnable_schedules() {
    for case in fixture()["malformed_samples"].as_array().unwrap() {
        let per_hour = &case["per_hour_input"];
        let raw=serde_json::to_vec(&serde_json::json!({"lines":[{"ref":"9","colour":null,"from":"a","to":"b","night":false,"pts":[],"ends":[0,1],"stops":[],"turns":[],"speed":[],"perHour":per_hour}]})).unwrap();
        let doc = timetables::parse_trams(&raw, Limits::default()).unwrap();
        let falsey = per_hour.is_null() || *per_hour == false || *per_hour == 0 || *per_hour == "";
        let extracted = doc.timetable(0);
        assert_eq!(extracted.is_ok(), falsey, "{case}");
        if let Ok(schedule) = extracted {
            let c = Clock {
                t: 0.0,
                linked_time: false,
            };
            assert_eq!(
                schedule.trips_per_hour(&c).unwrap(),
                case["tram_per_hour"].as_f64().unwrap()
            );
            assert_eq!(
                schedule.target(1000.0, &c),
                case["tram_target"].as_f64().unwrap()
            );
        }
    }
}
