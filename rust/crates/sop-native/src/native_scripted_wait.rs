//! Opt-in transport projection only. The ordinary status is still assembled;
//! simulation, readiness and all current diagnostic producers are unchanged.
use serde_json::{Value, json};

pub const SCOPE: &str = "praha_r1_r2_v1";
fn keep(value: &mut Value, keys: &[&str]) {
    if let Value::Object(object) = value {
        object.retain(|key, _| keys.contains(&key.as_str()));
    }
}
fn keep_at(value: &mut Value, path: &str, keys: &[&str]) {
    if let Some(value) = value.pointer_mut(path) {
        keep(value, keys);
    }
}
fn selected_rows(mut rows: Value, selected: &Value, kind: u64) -> Value {
    if let (Value::Array(rows), Value::Array(selected)) = (&mut rows, selected) {
        rows.retain(|row| {
            selected
                .iter()
                .any(|s| s["kind"].as_u64() == Some(kind) && s["id"] == row["id"])
        });
    }
    rows
}
// EXACT inputs of Praha valid(), R2 validate()/naturalM013() and the current
// traffic checkLocalR2()/fault guards, retaining the original hierarchy and
// complete role counts/keysets. Move existing Values;
// there is no actor lookup, sampling, owner mutation or second roster.
pub fn validation(value: &mut Value) -> Value {
    // Retain moved maps rather than synthesizing absent fields as null: both
    // forms have distinct meanings to the existing profile/record validators.
    let mut result = value.take();
    keep(
        &mut result,
        &[
            "handling",
            "presentation_error",
            "tile_errors",
            "physics",
            "navigation",
            "player_vehicle",
            "settings",
            "cycles",
            "police",
            "fire",
            "medical",
            "refuse",
            "capture_draw",
            "crowd",
            "traffic",
            "motion",
        ],
    );
    keep_at(
        &mut result,
        "/physics",
        &[
            "error",
            "scene",
            "io",
            "epoch",
            "held_source_prefix",
            "r2_unsupported_trunk",
            "r2_consumer_wait",
            "r2",
            "compiled",
            "requested",
            "r2_requested",
            "owner_record_reservation_bytes",
            "memory_profile",
            "shape_reservation_limit_bytes",
            "aggregate_owner_record_reservation_bytes",
            "reservation_bytes",
            "ready",
            "r2_ready",
        ],
    );
    keep_at(
        &mut result,
        "/physics/scene",
        &[
            "fault",
            "memory_profile",
            "shape_limit_bytes",
            "static_collider_limit",
            "chunk_limit",
            "chunks",
            "props",
            "owned_bytes",
        ],
    );
    keep_at(
        &mut result,
        "/physics/io",
        &[
            "upgrade",
            "cpu_admission",
            "cache_cpu_bytes_including_temporary",
        ],
    );
    keep_at(&mut result, "/physics/io/upgrade", &["error"]);
    keep_at(&mut result, "/physics/io/cpu_admission", &["limit_bytes"]);
    keep_at(
        &mut result,
        "/physics/r2",
        &[
            "original_present",
            "active",
            "local_envelope",
            "sparse_contact_admission",
            "proxy_slots",
            "known_record_capacity_bytes",
            "primitive_shape_capacity_bytes",
        ],
    );
    keep_at(&mut result, "/player_vehicle", &["original_present"]);
    keep_at(&mut result, "/cycles", &["natural_m013"]);
    keep_at(
        &mut result,
        "/police",
        &["role_lod", "body_presence", "error", "gpu_error", "runtime"],
    );
    keep_at(&mut result, "/police/runtime", &["fault"]);
    for family in ["/fire", "/medical", "/refuse"] {
        keep_at(&mut result, family, &["role_lod"]);
    }
    keep_at(&mut result, "/crowd", &["state"]);
    keep_at(&mut result, "/crowd/state", &["poses", "fault"]);
    keep_at(&mut result, "/traffic", &["cycle_poses", "state"]);
    keep_at(&mut result, "/traffic/state", &["fault"]);
    keep_at(
        &mut result,
        "/motion",
        &["cycle_poses", "loose_life", "fault"],
    );
    keep_at(&mut result, "/motion/loose_life", &["sequence"]);
    for (path, kind) in [
        ("/crowd/state/poses", 0),
        ("/traffic/cycle_poses", 2),
        ("/motion/cycle_poses", 2),
    ] {
        let rows = result.pointer_mut(path).map(Value::take);
        if let Some(rows) = rows {
            let rows = selected_rows(rows, &result["cycles"]["natural_m013"]["selected"], kind);
            *result.pointer_mut(path).unwrap() = rows;
        }
    }
    result
}
pub fn reply(mut value: Value, requested: bool) -> Value {
    if !requested
        || value["batch"]["completed"].as_u64() != Some(0)
        || !value["batch"]["requested"]
            .as_u64()
            .is_some_and(|n| (1..=120).contains(&n))
        || value["batch"]["dt"].as_f64() != Some(1. / 60.)
        || value["batch"]["simulation_seconds"].as_f64() != Some(0.)
        || !matches!(
            value["batch"]["reason"].as_str(),
            Some("ground" | "preparing")
        )
        || !value["game"]["paused"].is_boolean()
        || [
            "/error",
            "/failure",
            "/physics/error",
            "/presentation_error",
            "/physics/io/upgrade/error",
            "/physics/r2_unsupported_trunk",
            "/physics/r2_consumer_wait",
            "/traffic/state/fault",
            "/motion/fault",
            "/crowd/state/fault",
            "/police/error",
            "/police/gpu_error",
            "/police/runtime/fault",
        ]
        .iter()
        .any(|p| value.pointer(p).is_some_and(|v| !v.is_null()))
        || value["physics"]["scene"]["fault"] == true
        || value["tile_errors"]
            .as_array()
            .is_some_and(|errors| !errors.is_empty())
        || ["/navigation/errors", "/navigation/metadata/errors"]
            .iter()
            .any(|path| {
                value
                    .pointer(path)
                    .and_then(Value::as_array)
                    .is_some_and(|errors| !errors.is_empty())
            })
    {
        return value;
    }
    let batch = value["batch"].take();
    let paused = value["game"]["paused"].take();
    let validation = validation(&mut value);
    json!({"brief_wait":true,"validation_scope":SCOPE,"batch":batch,"game":{"paused":paused},"validation":validation})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selected_full_ids_revisions_and_complete_role_keys_survive_projection() {
        // Protocol records only: this constructs no actor, pose or Scene.
        let person =
            json!({"id":{"slot":4,"generation":2},"appearance":{"choice":3},"revision":[2,9]});
        let other =
            json!({"id":{"slot":5,"generation":2},"appearance":{"choice":7},"revision":[1,8]});
        let cycle = json!({"id":{"slot":9,"generation":1},"rider":{"seed":17}});
        let selected = json!([{"id":person["id"],"kind":0,"donor":3,"revision":[2,9]},{"id":cycle["id"],"kind":2,"donor":3}]);
        let role = json!({"full":1,"coarse":1,"capacity":8,"full_keys":[person["id"]],"coarse_keys":[other["id"]]});
        let mut full = json!({"cycles":{"natural_m013":{"selected":selected,"controllers":2,"bank_bound":48}},"crowd":{"state":{"poses":[person,other]}},"traffic":{"cycle_poses":[cycle]},"motion":{"cycle_poses":[]},"police":{"role_lod":role}});
        let projected = validation(&mut full);
        assert_eq!(projected["cycles"]["natural_m013"]["selected"], selected);
        assert_eq!(projected["crowd"]["state"]["poses"], json!([person]));
        assert_eq!(projected["traffic"]["cycle_poses"], json!([cycle]));
        assert_eq!(
            projected["police"]["role_lod"], role,
            "all full/coarse counts and keys remain, not just selected rows"
        );
    }
    #[test]
    fn only_opted_in_zero_step_clean_waits_are_projected() {
        let value = json!({"batch":{"requested":1,"completed":0,"reason":"ground","dt":1./60.,"simulation_seconds":0.},"game":{"paused":false},"physics":{"scene":{"fault":false}},"tile_errors":[]});
        assert_eq!(reply(value.clone(), false), value);
        assert_eq!(reply(value.clone(), true)["brief_wait"], true);
        for path in [
            "/error",
            "/physics/error",
            "/presentation_error",
            "/physics/io/upgrade/error",
            "/physics/r2_unsupported_trunk",
            "/physics/r2_consumer_wait",
        ] {
            let mut failed = value.clone();
            match path {
                "/physics/io/upgrade/error" => {
                    failed["physics"]["io"] = json!({"upgrade":{"error":"actual refusal"}})
                }
                _ => {
                    let mut fields = path[1..].split('/');
                    let first = fields.next().unwrap();
                    if let Some(second) = fields.next() {
                        failed[first][second] = "actual refusal".into();
                    } else {
                        failed[first] = "actual refusal".into();
                    }
                }
            }
            assert_eq!(reply(failed.clone(), true), failed);
        }
        for error in [
            json!({"traffic":{"state":{"fault":"actual refusal"}}}),
            json!({"motion":{"fault":"actual refusal"}}),
            json!({"crowd":{"state":{"fault":"actual refusal"}}}),
            json!({"police":{"runtime":{"fault":"actual refusal"}}}),
            json!({"police":{"gpu_error":"actual refusal"}}),
            json!({"navigation":{"metadata":{"errors":["actual refusal"]}}}),
            json!({"tile_errors":["actual refusal"]}),
            json!({"physics":{"scene":{"fault":true}}}),
        ] {
            let mut failed = value.clone();
            failed
                .as_object_mut()
                .unwrap()
                .extend(error.as_object().unwrap().clone());
            assert_eq!(
                reply(failed.clone(), true),
                failed,
                "fault/error reply retains its complete original diagnostic picture"
            );
        }
        for (completed, reason) in [(1, "ground"), (0, "complete"), (1, "complete")] {
            let mut full = value.clone();
            full["batch"] = json!({"completed":completed,"reason":reason});
            assert_eq!(reply(full.clone(), true), full);
        }
        for (field, bad) in [
            ("requested", json!(0)),
            ("requested", json!(121)),
            ("dt", json!(0.02)),
            ("simulation_seconds", json!(1.)),
            ("requested", Value::Null),
        ] {
            let mut full = value.clone();
            full["batch"][field] = bad;
            assert_eq!(
                reply(full.clone(), true),
                full,
                "invalid native receipt stays complete for diagnosis"
            );
        }
        let mut missing = json!({"physics":{"aggregate_owner_record_reservation_bytes":null,"scene":{"chunk_limit":49}},"traffic":{"state":{"fault":"source fault","profiles":[]}}});
        let projection = validation(&mut missing);
        assert!(
            projection["physics"]
                .get("owner_record_reservation_bytes")
                .is_none()
        );
        assert_eq!(
            projection["physics"]["aggregate_owner_record_reservation_bytes"],
            Value::Null
        );
        assert_eq!(projection["traffic"]["state"]["fault"], "source fault");
        assert_eq!(
            projection["physics"]["scene"]["chunk_limit"], 49,
            "the exact accepted Native item profile remains a validator input"
        );
    }
}
