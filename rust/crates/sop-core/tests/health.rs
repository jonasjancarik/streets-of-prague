use serde_json::Value;
use sop_core::health::{HEAL_AFTER, HEAL_RATE, Health, MAX_HEALTH, damage_allowed};

fn fixture() -> Value {
    serde_json::from_slice(include_bytes!("../../../tests/fixtures/health.json")).unwrap()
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

#[test]
fn health_matches_actual_source_transitions() {
    for case in fixture()["cases"].as_array().unwrap() {
        let mut health = Health::default();
        for (i, step) in case["steps"].as_array().unwrap().iter().enumerate() {
            let op = &step["op"];
            let result = match op["op"].as_str().unwrap() {
                "initial" => Value::Null,
                "hurt" => Value::Bool(health.hurt(n(&op["value"]))),
                "update" => {
                    health.update(n(&op["value"]));
                    Value::Null
                }
                "reset" => {
                    health.reset();
                    Value::Null
                }
                "resume" => {
                    health.resume_value(n(&op["value"]));
                    Value::Null
                }
                "assign" => {
                    for (key, value) in op["value"].as_object().unwrap() {
                        match key.as_str() {
                            "value" => health.value = n(value),
                            "quiet" => health.quiet = n(value),
                            "flash" => health.flash = n(value),
                            _ => unreachable!(),
                        }
                    }
                    Value::Null
                }
                _ => unreachable!(),
            };
            let context = format!("{} step {i} {op}", case["name"]);
            assert_eq!(result, step["result"], "{context}");
            equal(health.value, &step["state"]["value"], &context);
            equal(health.quiet, &step["state"]["quiet"], &context);
            equal(health.flash, &step["state"]["flash"], &context);
            assert_eq!(
                health.dead(),
                step["state"]["dead"].as_bool().unwrap(),
                "{context}"
            );
        }
    }
}

#[test]
fn source_damage_guard_is_separate_from_state_and_death_dispatch() {
    for case in fixture()["guards"].as_array().unwrap() {
        let unhurt = case["testkit"]["unhurt"].as_bool().unwrap_or(false);
        assert_eq!(
            damage_allowed(unhurt, n(&case["wasted_t"])),
            case["expected"].as_bool().unwrap(),
            "{case}"
        );
    }
    let constants = &fixture()["constants"];
    equal(MAX_HEALTH, &constants["MAX_HEALTH"], "maximum");
    equal(HEAL_AFTER, &constants["HEAL_AFTER"], "delay");
    equal(HEAL_RATE, &constants["HEAL_RATE"], "rate");
}
