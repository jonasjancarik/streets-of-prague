//! Opt-in waiting/owned-drive transport projections. Known waits can finish
//! after their unchanged validation producers, before unused full diagnostics.
use serde_json::{Value, json};

/// Wall time after Step dispatch returns: the SAME validation/full diagnostic
/// producers, sampled before projection. Excludes inner Status, simulation,
/// JSON serialization, socket/event-loop/client time. No non-Step metadata.
pub fn record_outer_status(value:&mut Value,started:Option<std::time::Instant>){
    if let Some(started)=started&&let Some(batch)=value.get_mut("batch").and_then(Value::as_object_mut){
        batch.insert("outer_status_wall_ms".into(),json!(started.elapsed().as_secs_f64()*1000.));
    }
}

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
            "player_air",
            "boat", "ferry", "funicular", "buses", "trams",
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
            "reservation_bytes", "supplementary_shape_credit_bytes",
            "ready",
            "r2_ready",
        ],
    );
    keep_at(
        &mut result,
        "/physics/scene",
        &[
            "fault",
            "steps",
            "solve_timing_enabled", "solve_count", "solve_ms",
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
    keep_at(&mut result, "/player_air", &["source_detail_policy", "requested", "error", "gpu_error", "runtime"]);
    for family in ["/fire", "/medical", "/refuse"] {
        keep_at(&mut result, family, &["role_lod", "error", "gpu_error", "runtime"]);
    }
    for family in ["/boat","/ferry","/funicular","/buses","/trams"]{keep_at(&mut result,family,&["error","gpu_error","runtime"]);}
    for path in ["/fire/runtime","/medical/runtime","/refuse/runtime","/boat/runtime","/ferry/runtime","/funicular/runtime","/buses/runtime","/trams/runtime","/player_air/runtime"]{keep_at(&mut result,path,&["fault"]);}
    keep_at(&mut result, "/crowd", &["state"]);
    keep_at(&mut result, "/crowd/state", &["poses", "fault"]);
    keep_at(&mut result, "/traffic", &["cycle_poses", "state"]);
    keep_at(&mut result, "/traffic/state", &["fault", "retired_source_ids"]);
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
pub fn take_waiting_reply(value: &mut Value, requested: bool) -> Option<Value> {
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
            "/traffic/state/fault",
            "/motion/fault",
            "/crowd/state/fault",
            "/police/error",
            "/police/gpu_error",
            "/police/runtime/fault",
        ]
        .iter()
        .any(|p| value.pointer(p).is_some_and(|v| !v.is_null()))
        || ["fire","medical","refuse","boat","ferry","funicular","buses","trams","player_air"].iter().any(|family|{
            let f=&value[*family];!f["error"].is_null()||!f["gpu_error"].is_null()||!f["runtime"]["fault"].is_null()
        })
        // These measured Source holds are readiness, not faults. Preserve
        // their exact label/epoch/Scene step in the same zero-progress scope.
        // Unknown waits retain FULL diagnostics and their existing validators.
        || !(value["physics"]["r2_consumer_wait"].is_null()
            || matches!(value["physics"]["r2_consumer_wait"].as_str(),Some("actual_source_tile_parking"|"actual_source_crowd_place"|"actual_legacy_consumer_swept_support")))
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
        return None;
    }
    let batch = value["batch"].take();
    let paused = value["game"]["paused"].take();
    let validation = validation(value);
    Some(json!({"brief_wait":true,"validation_scope":SCOPE,"batch":batch,"game":{"paused":paused},"validation":validation}))
}
pub fn reply(mut value: Value, requested: bool) -> Value {
    take_waiting_reply(&mut value,requested).unwrap_or(value)
}

/// Exact successful observeParked pursuit/reverse inputs. All rows used by its
/// corridor, ownership and ordinary validators remain; no actor set is sampled.
/// Unlike a waiting reply, this retains the current game, selected physical body,
/// complete nearby physical/logical obstacles, contacts, and every role proof.
pub fn owned_drive_validation(value: &mut Value) -> Value {
    let mut result = value.take();
    keep(&mut result, &[
        "handling", "presentation_error", "tile_errors", "physics", "navigation",
        "player_vehicle", "settings", "cycles", "police", "fire", "medical", "refuse",
        "capture_draw", "crowd", "traffic", "motion", "game", "progress", "parking", "batch",
    ]);
    keep_at(&mut result, "/physics", &[
        "error", "scene", "io", "epoch", "held_source_prefix", "r2_unsupported_trunk",
        "r2_consumer_wait", "r2", "r2_external_people", "compiled", "requested", "r2_requested",
        "owner_record_reservation_bytes", "memory_profile", "shape_reservation_limit_bytes",
        "aggregate_owner_record_reservation_bytes", "reservation_bytes", "supplementary_shape_credit_bytes", "ready", "r2_ready",
    ]);
    keep_at(&mut result, "/physics/io", &["upgrade", "cpu_admission", "cache_cpu_bytes_including_temporary"]);
    keep_at(&mut result, "/physics/io/upgrade", &["error"]);
    keep_at(&mut result, "/physics/io/cpu_admission", &["limit_bytes"]);
    keep_at(&mut result, "/physics/r2", &[
        "original_present", "active", "local_envelope", "sparse_contact_admission", "proxy_slots",
        "known_record_capacity_bytes", "primitive_shape_capacity_bytes", "owned_four_wheel",
        "nearby_four_wheel", "ridden_bikes", "contacts",
    ]);
    keep_at(&mut result, "/crowd", &["state"]);
    keep_at(&mut result, "/crowd/state", &["poses", "fault"]);
    keep_at(&mut result, "/traffic", &["poses", "cycle_poses", "state"]);
    keep_at(&mut result, "/traffic/state", &["profiles", "fault", "retired_source_ids"]);
    keep_at(&mut result, "/motion", &["poses", "cycle_poses", "loose_life", "fault"]);
    keep_at(&mut result, "/motion/loose_life", &["sequence"]);
    keep_at(&mut result, "/police", &["role_lod", "body_presence", "error", "gpu_error", "runtime"]);
    keep_at(&mut result, "/police/runtime", &["fault", "cars", "patrols", "officers"]);
    for family in ["/fire", "/medical", "/refuse"] {
        keep_at(&mut result, family, &["role_lod"]);
    }
    result
}
pub const OWNED_DRIVE_SCOPE: &str = "praha_parked_owned_drive_v1";
pub fn owned_drive_reply(mut value: Value, requested: bool) -> Value {
    let batch = &value["batch"];
    if !requested
        || !batch["requested"].as_u64().is_some_and(|n| (1..=120).contains(&n))
        || !batch["completed"].as_u64().is_some_and(|n| n > 0 && n <= batch["requested"].as_u64().unwrap_or(0))
        || !matches!(batch["reason"].as_str(), Some("complete" | "yield"))
        || batch["dt"].as_f64() != Some(1. / 60.)
        || !batch["simulation_seconds"].as_f64().is_some_and(|s| s.is_finite() && s > 0.)
        || value["game"]["paused"] != false || value["game"]["driving"] != true
        || !value["game"]["boarding"]["play"].is_null()
        || value["player_vehicle"]["controlled"] != true || value["player_vehicle"]["phase"] != "Seated"
        || !value["player_vehicle"]["id"].is_object()
        || value["player_vehicle"]["id"] != value["physics"]["r2"]["owned_four_wheel"]["id"]
        || value["physics"]["ready"] != true || value["physics"]["r2_ready"] != true
        || value["physics"]["held_source_prefix"] != false
        || ["/error", "/failure", "/physics/error", "/presentation_error", "/physics/io/upgrade/error",
            "/physics/r2_unsupported_trunk", "/physics/r2_consumer_wait", "/traffic/state/fault",
            "/motion/fault", "/crowd/state/fault", "/police/error", "/police/gpu_error", "/police/runtime/fault"]
            .iter().any(|p| value.pointer(p).is_some_and(|v| !v.is_null()))
        || value["physics"]["scene"]["fault"] == true
        || ["/tile_errors", "/navigation/errors", "/navigation/metadata/errors"].iter()
            .any(|p| value.pointer(p).and_then(Value::as_array).is_some_and(|v| !v.is_empty()))
    { return value; }
    let mut projected = owned_drive_validation(&mut value);
    projected["brief_owned_drive"] = true.into();
    projected["validation_scope"] = OWNED_DRIVE_SCOPE.into();
    projected
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn successful_owned_drive_projection_is_opt_in_and_keeps_real_owners() {
        // Protocol records only; actual captured inputs are checked separately
        // against the unchanged Node consumers. No simulated actor is created.
        let id=json!({"slot":3488,"generation":1});
        let mut value=json!({"batch":{"requested":6,"completed":3,"reason":"yield","dt":1./60.,"simulation_seconds":3./60.},"game":{"paused":false,"driving":true,"boarding":{"play":null}},"player_vehicle":{"id":id,"controlled":true,"phase":"Seated"},"physics":{"ready":true,"r2_ready":true,"held_source_prefix":false,"scene":{"steps":100,"chunk_limit":49},"r2":{"owned_four_wheel":{"id":id,"body_handle":[17,2]},"nearby_four_wheel":[{"id":id}],"contacts":[]}},"motion":{"poses":[{"id":id}],"cycle_poses":[]},"traffic":{"state":{"retired_source_ids":[id]}},"not_a_drive_consumer":[1,2,3]});
        // The corridor consumes this paired real full-ID pose/physical shape.
        // Keeping cycle_poses while dropping its R2 witness invents "unknown".
        let bike=json!({"slot":0,"generation":1});
        value["motion"]["cycle_poses"]=json!([{"id":bike,"kind":"bike"}]);
        value["physics"]["r2"]["ridden_bikes"]=json!([{"id":bike,"readback":{"owner":2,"sequence":100},"state":{"kind":"bike","spec":{"length":2.3,"width":0.8}}}]);
        value["physics"]["supplementary_shape_credit_bytes"]=json!(8521592);
        record_outer_status(&mut value,Some(std::time::Instant::now()));
        assert_eq!(owned_drive_reply(value.clone(),false),value);
        let projected=owned_drive_reply(value.clone(),true);
        assert_eq!(projected["brief_owned_drive"],true);
        for path in ["/batch/outer_status_wall_ms","/physics/supplementary_shape_credit_bytes","/game","/player_vehicle","/physics/scene","/physics/r2/owned_four_wheel","/physics/r2/nearby_four_wheel","/physics/r2/ridden_bikes","/physics/r2/contacts","/motion/poses","/motion/cycle_poses","/traffic/state/retired_source_ids"]{assert_eq!(projected.pointer(path),value.pointer(path));}
        assert!(projected.get("not_a_drive_consumer").is_none());
        assert_eq!(reply(projected.clone(),true),projected,"positive and waiting requests keep separate scopes");
        for (path,bad) in [
            ("/batch/completed",json!(0)),("/batch/reason",json!("preparing")),("/batch/dt",json!(0.02)),
            ("/game/paused",json!(true)),("/game/driving",json!(false)),("/game/boarding/play",json!({"phase":"walk"})),
            ("/player_vehicle/id/generation",json!(2)),("/player_vehicle/controlled",json!(false)),
            ("/physics/r2_ready",json!(false)),("/physics/held_source_prefix",json!(true)),
            ("/physics/scene/fault",json!(true)),("/physics/error",json!("actual refusal")),
            ("/presentation_error",json!("actual renderer failure")),("/tile_errors",json!(["actual tile failure"])),
        ]{
            let mut failed=value.clone();
            let (parent,key)=path.rsplit_once('/').unwrap();let target=if parent.is_empty(){&mut failed}else{failed.pointer_mut(parent).unwrap()};target[key]=bad;
            assert_eq!(owned_drive_reply(failed.clone(),true),failed,"{path} must retain the full response");
        }
        let mut wait=value.clone();wait["batch"]=json!({"requested":1,"completed":0,"reason":"ground","dt":1./60.,"simulation_seconds":0.});
        assert_eq!(reply(owned_drive_reply(wait.clone(),true),true),reply(wait,true),"existing compact wait remains exactly unchanged");
    }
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
        let air=json!({"source_detail_policy":{"few_reach":1.25,"enter_m":75.,"keep_m":86.25},"requested":true,"error":null,"entries":[]});
        let mut full=json!({"player_air":air,"fire":{"role_lod":role,"error":"actual Source effects refusal","gpu_error":"actual GPU refusal"}});
        let projected=validation(&mut full);
        for field in ["source_detail_policy","requested","error"]{assert_eq!(projected["player_air"][field],air[field]);}
        assert!(projected["player_air"].get("entries").is_none(),"waiting validation does not copy an unused aircraft roster");
        assert_eq!(projected["fire"]["error"],"actual Source effects refusal");
        assert_eq!(projected["fire"]["gpu_error"],"actual GPU refusal");
    }
    #[test]
    fn only_opted_in_zero_step_clean_waits_are_projected() {
        let value = json!({"batch":{"requested":1,"completed":0,"reason":"ground","dt":1./60.,"simulation_seconds":0.},"game":{"paused":false},"physics":{"scene":{"fault":false}},"tile_errors":[]});
        assert_eq!(reply(value.clone(), false), value);
        assert_eq!(reply(value.clone(), true)["brief_wait"], true);
        for label in ["actual_source_tile_parking","actual_source_crowd_place","actual_legacy_consumer_swept_support"]{
            let mut held=value.clone();held["physics"]["r2_consumer_wait"]=label.into();held["physics"]["epoch"]=7.into();held["physics"]["scene"]["steps"]=1706.into();
            let compact=reply(held.clone(),true);assert_eq!(compact["brief_wait"],true);
            for path in ["/physics/r2_consumer_wait","/physics/epoch","/physics/scene/steps"]{assert_eq!(compact["validation"].pointer(path),held.pointer(path));}
            assert_eq!(compact["batch"],held["batch"]);
            held["batch"]["completed"]=1.into();assert_eq!(reply(held.clone(),true),held,"partial progress remains FULL");
        }
        for family in ["fire","medical","refuse","boat","ferry","funicular","buses","trams","player_air"]{
            for field in ["error","gpu_error","runtime"]{
                let mut failed=value.clone();failed["physics"]["r2_consumer_wait"]="actual_source_crowd_place".into();
                failed[family]=if field=="runtime"{json!({"runtime":{"fault":"actual family failure"}})}else{json!({field:"actual family failure"})};
                assert_eq!(reply(failed.clone(),true),failed,"{family}/{field} must keep full diagnostics");
            }
        }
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
    #[test]
    fn early_wait_finishes_before_full_diagnostics_and_preserves_fallback() {
        // Optional existing captured status tests the production projection on
        // real complete owners. Only the protocol header below is a test DTO;
        // it does not claim that capture itself was a zero-step RPC reply.
        let mut full=if let Some(path)=std::env::var_os("SOP_NATIVE_WAIT_PACKET"){
            let mut capture:Value=serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            if capture.get("last").is_some(){capture["last"].take()}else{capture}
        }else{json!({"game":{"paused":false},"physics":{"scene":{"fault":false}},"tile_errors":[],"parking":{"unused":"complete current diagnostic"}})};
        full["batch"]=json!({"requested":6,"completed":0,"reason":"preparing","dt":1./60.,"simulation_seconds":0.});
        record_outer_status(&mut full,Some(std::time::Instant::now()));
        let mut validation_input=full.clone();
        let expected=json!({"brief_wait":true,"validation_scope":SCOPE,"batch":full["batch"],"game":{"paused":full["game"]["paused"]},"validation":validation(&mut validation_input)});
        let mut early=full.clone();
        let compact=take_waiting_reply(&mut early,true).expect("actual known clean wait");
        assert_eq!(compact,expected,"all exact owner/Scene/fault/role validation fields survive before full diagnostics");
        assert!(early.is_null(),"successful early return moves the same packet once");
        assert_eq!(compact,reply(full.clone(),true));
        for (requested,reason,completed) in [(false,"preparing",0),(true,"complete",1),(true,"yield",0)]{
            let mut fallback=full.clone();fallback["batch"]["reason"]=reason.into();fallback["batch"]["completed"]=completed.into();
            let unchanged=fallback.clone();assert!(take_waiting_reply(&mut fallback,requested).is_none());assert_eq!(fallback,unchanged,"full fallback must retain every diagnostic without rerunning the command");
        }
        for fault in [json!({"fire":{"error":"actual Source failure"}}),json!({"physics":{"r2_consumer_wait":"unknown actual owner"}})]{
            let mut fallback=full.clone();fallback.as_object_mut().unwrap().extend(fault.as_object().unwrap().clone());let unchanged=fallback.clone();
            assert!(take_waiting_reply(&mut fallback,true).is_none());assert_eq!(fallback,unchanged);
        }
        eprintln!("existing full packet {}B -> same authenticated wait {}B; unused outer producers may be skipped, no wall/FPS claim",serde_json::to_vec(&full).unwrap().len(),serde_json::to_vec(&compact).unwrap().len());
    }
    #[test]
    fn outer_step_status_timing_preserves_projection_and_full_fallback(){
        let mut value=json!({"batch":{"requested":1,"completed":0,"reason":"preparing","dt":1./60.,"simulation_seconds":0.},"game":{"paused":false},"physics":{"scene":{"fault":false}},"tile_errors":[]});
        let unchanged=value.clone();record_outer_status(&mut value,None);assert_eq!(value,unchanged,"ordinary Status and other commands stay unchanged");
        let started=std::time::Instant::now();record_outer_status(&mut value,Some(started));
        let elapsed=value["batch"]["outer_status_wall_ms"].as_f64().unwrap();assert!(elapsed.is_finite()&&elapsed>=0.);
        let mut rest=value.clone();rest["batch"].as_object_mut().unwrap().remove("outer_status_wall_ms");assert_eq!(rest,unchanged,"only the actual batch receives timing");
        let compact=reply(value.clone(),true);assert_eq!(compact["brief_wait"],true);assert_eq!(compact["batch"],value["batch"]);
        assert_eq!(reply(value.clone(),false),value);
        for fault in [json!({"fire":{"error":"actual Source failure"}}),json!({"physics":{"r2_consumer_wait":"unknown actual owner"}})]{
            let mut failed=value.clone();failed.as_object_mut().unwrap().extend(fault.as_object().unwrap().clone());assert_eq!(reply(failed.clone(),true),failed,"timing cannot alter fault/unknown full fallback");
        }
        let mut no_batch=json!({"error":"actual Step refusal"});let original=no_batch.clone();record_outer_status(&mut no_batch,Some(started));assert_eq!(no_batch,original);
    }

}
