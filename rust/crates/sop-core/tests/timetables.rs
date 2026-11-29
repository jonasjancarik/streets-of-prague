use serde_json::Value;
use sop_core::{
    clock::Clock,
    timetables::{HourlySchedule, MetroClockProgress, TramScheduleClock, TramTimetable},
};

fn fixture() -> Value {
    serde_json::from_slice(include_bytes!("../../../tests/fixtures/timetables.json")).unwrap()
}
fn n(value: &Value) -> f64 {
    match value.as_str() {
        Some("@NaN") => f64::NAN,
        Some("@Infinity") => f64::INFINITY,
        Some("@-Infinity") => f64::NEG_INFINITY,
        Some("@-0") => -0.0,
        _ => value.as_f64().unwrap(),
    }
}
fn equal(actual: f64, expected: &Value, context: &str) {
    let expected = n(expected);
    assert!(
        actual.to_bits() == expected.to_bits() || actual.is_nan() && expected.is_nan(),
        "{context}: {actual} != {expected}"
    );
}
fn schedule(value: &Value) -> HourlySchedule {
    let rows = ["weekday", "saturday", "sunday"].map(|day| {
        let mut row = [0.0; 24];
        for (dst, src) in row.iter_mut().zip(value[day].as_array().unwrap()) {
            *dst = n(src);
        }
        row
    });
    HourlySchedule::new(rows[0], rows[1], rows[2]).unwrap()
}

#[test]
fn source_tram_fallback_target_and_metro_opening_hours() {
    for case in fixture()["schedule_cases"].as_array().unwrap() {
        let profile = &case["profile"];
        let tram = TramTimetable {
            night: profile["night"].as_bool().unwrap(),
            per_hour: profile.get("perHour").map(schedule),
        };
        for sample in case["samples"].as_array().unwrap() {
            let c = Clock {
                t: n(&sample["t"]),
                linked_time: false,
            };
            let context = format!("{} at {}", profile["name"], c.t);
            equal(
                tram.trips_per_hour(&c).unwrap(),
                &sample["per_hour"],
                &context,
            );
            equal(
                tram.target(n(&sample["path_length"]), &c),
                &sample["target"],
                &context,
            );
            if let Some(table) = &tram.per_hour {
                let actual = table.metro_opens(&c);
                if sample["opens"].is_null() {
                    assert!(actual.is_none(), "{context}");
                } else {
                    equal(actual.unwrap(), &sample["opens"], &context);
                }
            }
        }
    }
}

#[test]
fn source_clock_jump_threshold_and_management_order() {
    for case in fixture()["jump_cases"].as_array().unwrap() {
        let mut c = Clock {
            t: n(&case["initial"]),
            linked_time: false,
        };
        let mut schedule = TramScheduleClock::new(&c);
        for step in case["steps"].as_array().unwrap() {
            c.t = n(&step["input"]["now"]);
            let update = schedule.update(&c, n(&step["input"]["dt"]));
            equal(schedule.clock_t, &step["clock_t"], "last clock");
            equal(schedule.manage_t, &step["manage_t"], "manage timer");
            let mut calls = Vec::new();
            if update.relayout {
                calls.push("lay");
            }
            if update.manage {
                calls.push("manage");
            }
            assert_eq!(
                serde_json::to_value(calls).unwrap(),
                step["calls"],
                "{}: {step}",
                case["name"]
            );
        }
    }
}

#[test]
fn source_metro_progress_only_advances_new_elapsed_time() {
    for case in fixture()["progress_cases"].as_array().unwrap() {
        let mut c = Clock {
            t: n(&case["initial"]),
            linked_time: false,
        };
        let mut progress = MetroClockProgress::default();
        for step in case["steps"].as_array().unwrap() {
            progress.move_to(&mut c, n(&step["target"]));
            equal(progress.t, &step["t"], "metro monotonic progress");
            equal(c.t, &step["clock"], "metro clock");
        }
    }
}

#[test]
fn runnable_schedule_refuses_nonfinite_rows_and_invalid_clock_indices() {
    let row = [1.0; 24];
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut invalid = row;
        invalid[23] = value;
        assert!(HourlySchedule::new(row, row, invalid).is_none());
    }
    let schedule = HourlySchedule::new(row, row, row).unwrap();
    for t in [-1.0, f64::NAN, f64::INFINITY] {
        let c = Clock {
            t,
            linked_time: false,
        };
        assert!(schedule.per_hour(&c).is_none());
    }
}
