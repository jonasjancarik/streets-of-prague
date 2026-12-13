use serde_json::{Value, json};
use sop_app::recovery::{
    self, Action, Capabilities, Context, Dependency, HelicopterTransfer, HospitalTarget,
    RecoveryEffects, RecoveryError, RecoveryState, TeleportOutcome,
};
use sop_core::{clock::Clock, health::Health};
use sop_world::MapIndex;
fn fixture() -> Value {
    serde_json::from_slice(include_bytes!("../../../tests/fixtures/recovery.json")).unwrap()
}
fn n(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn context(v: &Value) -> Context {
    Context {
        mission: v["mission"].as_bool().unwrap(),
        funicular: v["funicular"].as_bool().unwrap(),
        ferry: v["ferry"].as_bool().unwrap(),
        bus: v["bus"].as_bool().unwrap(),
        boat: v["boat"].as_bool().unwrap(),
        helicopter: v["helicopter"].as_object().map(|_| HelicopterTransfer {
            east: n(&v["helicopter"]["east"]),
            north: n(&v["helicopter"]["north"]),
            level: v["helicopter"]["level"].as_i64().map(|v| v as i32),
            height: n(&v["helicopter"]["height"]),
        }),
        car: v["car"].as_bool().unwrap(),
        inspector: v["inspector"].as_bool().unwrap(),
        police: v["police"].as_bool().unwrap(),
        arrest: v["arrest"].as_bool().unwrap(),
    }
}
fn map(v: &Value) -> MapIndex {
    let mut v = v.clone();
    for(k,x)in json!({"format":2,"built":"source-fixture","size":[1000,1000],"origin":[1234,-5678],"tile":250,"cols":1,"rows":1,"tiles":[],"terrain":{"n":63,"step":250.0/62.0,"min":0,"max":0}}).as_object().unwrap(){v[k]=x.clone();}
    serde_json::from_value(v).unwrap()
}
fn equal(a: &Value, b: &Value, path: &str) {
    if a.is_number() && b.is_number() {
        let a = n(a);
        let b = n(b);
        if path.contains("target") {
            assert!((a - b).abs() < 1e-6, "{path}: {a} != {b}");
        } else {
            assert_eq!(a.to_bits(), b.to_bits(), "{path}: {a} != {b}");
        }
    } else if let (Some(a), Some(b)) = (a.as_object(), b.as_object()) {
        assert_eq!(a.len(), b.len(), "{path}");
        for (k, v) in b {
            equal(&a[k], v, &format!("{path}.{k}"));
        }
    } else if let (Some(a), Some(b)) = (a.as_array(), b.as_array()) {
        assert_eq!(a.len(), b.len(), "{path}: {a:?} != {b:?}");
        for (i, (a, b)) in a.iter().zip(b).enumerate() {
            equal(a, b, &format!("{path}[{i}]"));
        }
    } else {
        assert_eq!(a, b, "{path}");
    }
}
struct Effects {
    owned_health: Health,
    health_at_mission: Option<f64>,
    draws: Vec<f64>,
    used: usize,
    actions: Vec<Value>,
    consume_mission: bool,
    consume_exit: bool,
    throw_on: Option<String>,
    outcome: TeleportOutcome,
}
impl Effects {
    fn from_input(v: &Value) -> Self {
        Self {
            owned_health: Health::default(),
            health_at_mission: None,
            draws: v["draws"].as_array().unwrap().iter().map(n).collect(),
            used: 0,
            actions: Vec::new(),
            consume_mission: v["consume_mission"].as_bool().unwrap(),
            consume_exit: v["consume_exit"].as_bool().unwrap(),
            throw_on: v["throw_on"].as_str().map(str::to_owned),
            outcome: match v["teleport"].as_str().unwrap() {
                "completed" => TeleportOutcome::Completed,
                "failed" => TeleportOutcome::Failed,
                "pending" => TeleportOutcome::Pending,
                _ => unreachable!(),
            },
        }
    }
    fn record(&mut self, action: &str, extra: Value, state: RecoveryState) -> Result<(), String> {
        let mut value = json!({"action":action,"frozen":state.frozen,"wasted_t":state.wasted_t});
        for (k, v) in extra.as_object().unwrap() {
            value[k] = v.clone();
        }
        self.actions.push(value);
        if self.throw_on.as_deref() == Some(action) {
            Err(action.into())
        } else {
            Ok(())
        }
    }
}
impl RecoveryEffects for Effects {
    type Error = String;
    fn random(&mut self) -> f64 {
        let v = self.draws[self.used];
        self.used += 1;
        v
    }
    fn emit(&mut self, a: Action, state: RecoveryState) -> Result<(), String> {
        let (name, extra) = match a {
            Action::MissionWasted { active } => ("mission_wasted", json!({"active":active})),
            Action::LeaveFunicular => ("leave_funicular", json!({})),
            Action::LeavePid => ("leave_pid", json!({})),
            Action::LeaveFerry => ("leave_ferry", json!({})),
            Action::LeaveBus => ("leave_bus", json!({})),
            Action::ClearBoat { active } => ("clear_boat", json!({"active":active})),
            Action::HelicopterToWalker(t) => (
                "helicopter_to_walker",
                json!({"transfer":{"east":t.east,"north":t.north,"level":t.level,"height":t.height}}),
            ),
            Action::ClearHelicopter => ("clear_helicopter", json!({})),
            Action::SyncWalker => ("sync_walker", json!({})),
            Action::ExitCar => ("exit_car", json!({})),
            Action::ShowWalker => ("show_walker", json!({})),
            Action::Knock { east, north } => ("knock", json!({"east":east,"north":north})),
            Action::Down(v) => ("down", json!({"value":v})),
            Action::ResetInspector { active } => ("reset_inspector", json!({"active":active})),
            Action::ClearInspectorOwed => ("clear_inspector_owed", json!({})),
            Action::PoliceForgive { live } => ("police_forgive", json!({"live":live})),
            Action::IncrementWasted => ("increment_wasted", json!({})),
            Action::TelemetryKilled => ("telemetry_killed", json!({})),
            Action::ShowWastedBanner => ("show_wasted_banner", json!({})),
            Action::PlayIdle => ("play_idle", json!({})),
        };
        if name == "mission_wasted" {
            self.health_at_mission=Some(self.owned_health.value);
        }
        self.record(name, extra, state)?;
        if name == "mission_wasted" && self.consume_mission
            || name == "exit_car" && self.consume_exit
        {
            self.random();
        }
        Ok(())
    }
    fn teleport(
        &mut self,
        target: HospitalTarget,
        state: RecoveryState,
    ) -> Result<TeleportOutcome, String> {
        let outcome = match self.outcome {
            TeleportOutcome::Pending => "pending",
            TeleportOutcome::Completed => "completed",
            TeleportOutcome::Failed => "failed",
        };
        self.record(
            "teleport",
            json!({"target":target.local,"outcome":outcome}),
            state,
        )?;
        Ok(self.outcome)
    }
}
fn all_caps() -> Capabilities {
    Capabilities {
        mission: true,
        funicular: true,
        ferry: true,
        bus: true,
        boat: true,
        helicopter: true,
        car_exit: true,
        inspector: true,
        police: true,
        arrest: true,
    }
}

#[test]
fn wasted_and_recovery_match_source_order_rng_and_async_teleport_outcomes() {
    for case in fixture()["cases"].as_array().unwrap() {
        let input = &case["input"];
        let context = context(&input["context"]);
        let mut effects = Effects::from_input(input);
        let mut state = RecoveryState::default();
        let mut health = Health::default();
        let mut clock = Clock {
            t: n(&input["clock"]),
            linked_time: false,
        };
        let map = map(&input["frame"]);
        let position = [n(&input["position"][0]), n(&input["position"][1])];
        for step in case["steps"].as_array().unwrap() {
            let op = &step["op"];
            let mut freeze = None;
            let result: Result<(), RecoveryError<String>> = if op["op"] == "hurt" {
                state
                    .hurt(
                        &mut health,
                        n(&op["value"]),
                        input["unhurt"].as_bool().unwrap(),
                        context,
                        all_caps(),
                        &mut effects,
                    )
                    .map(|_| ())
            } else {
                let dt = n(&op["value"]);
                freeze = Some(state.before_arrest(&mut clock, dt));
                effects
                    .record("arrest_step", json!({"active":context.arrest}), state)
                    .map_err(RecoveryError::Effect)
                    .and_then(|()| {
                        state
                            .after_arrest(&mut health, &mut clock, dt, position, &map, &mut effects)
                            .map(|_| ())
                    })
            };
            let error = result.err().map(|e| match e {
                RecoveryError::Effect(e) => e,
                _ => panic!("unexpected recovery error: {e:?}"),
            });
            let actual = json!({"op":op,"error":error,"freeze":freeze,"health":{"value":health.value,"quiet":health.quiet,"flash":health.flash},"clock":clock.t,"frozen":state.frozen,"wasted_t":state.wasted_t,"used":effects.used,"actions":std::mem::take(&mut effects.actions)});
            equal(&actual, step, &format!("{} {op}", case["name"]));
        }
    }
}

#[test]
fn same_host_damage_exposes_health_before_mission_and_knock_draws() {
    let source = fixture();
    let input = &source["cases"][0]["input"];
    let mut effects = Effects::from_input(input);
    effects.consume_mission = true;
    effects.throw_on = None;
    effects.draws = vec![0.9, 0.125, 0.75];
    let ctx = Context {
        mission: true, inspector: true, police: true,
        funicular: false, ferry: false, bus: false, boat: false,
        helicopter: None, car: false, arrest: false,
    };
    let mut state = RecoveryState::default();
    let hit = |state: &mut RecoveryState, e: &mut Effects, points, caps| {
        state.hurt_owner(e, |host| &mut host.owned_health, points, ctx, caps)
    };
    assert!(matches!(hit(&mut state,&mut effects,12.,Capabilities::default()),
        Err(RecoveryError::Unsupported(Dependency::Mission))));
    assert_eq!(effects.owned_health.value,100.);
    assert_eq!(hit(&mut state,&mut effects,12.,all_caps()).unwrap(),recovery::DamageOutcome::Hurt);
    assert_eq!(effects.owned_health.value,88.);
    assert!(effects.actions.is_empty());
    assert_eq!(effects.used,0);
    assert_eq!(hit(&mut state,&mut effects,88.,all_caps()).unwrap(),recovery::DamageOutcome::Wasted);
    assert!(effects.owned_health.dead());
    assert_eq!(effects.health_at_mission,Some(0.));
    assert_eq!(effects.used,3);
    assert_eq!(effects.actions[0]["action"],"mission_wasted");
    let knock=effects.actions.iter().find(|e|e["action"]=="knock").unwrap();
    assert_eq!(knock["east"],-0.75);
    assert_eq!(knock["north"],0.5);
    assert_eq!(state.wasted_t,3.);
    let count=effects.actions.len();
    assert_eq!(hit(&mut state,&mut effects,12.,all_caps()).unwrap(),recovery::DamageOutcome::Ignored);
    assert_eq!((effects.used,effects.actions.len()),(3,count));
}

#[test]
fn actual_hospital_catalogue_strict_filter_and_local_nearest_match() {
    let f = fixture();
    for (i, (ll, name)) in recovery::HOSPITALS.iter().enumerate() {
        assert_eq!(json!(ll), f["hospitals"][i]);
        assert_eq!(*name, f["names"][i].as_str().unwrap());
    }
    for case in f["selection"].as_array().unwrap() {
        let map = map(&case["frame"]);
        let selected =
            recovery::select_hospital(&map, [n(&case["position"][0]), n(&case["position"][1])])
                .unwrap();
        if case["target"].is_null() {
            assert!(selected.is_none());
        } else {
            equal(
                &json!(selected.unwrap().local),
                &case["target"],
                "hospital target",
            );
        }
    }
}

#[test]
fn active_unimplemented_dependencies_gate_before_damage_or_effects() {
    let f = fixture();
    let empty = context(&f["cases"][0]["input"]["context"]);
    for dep in [
        Dependency::Mission,
        Dependency::Funicular,
        Dependency::Ferry,
        Dependency::Bus,
        Dependency::Boat,
        Dependency::Helicopter,
        Dependency::CarExit,
        Dependency::Inspector,
        Dependency::Police,
        Dependency::Arrest,
    ] {
        let mut active = empty;
        match dep {
            Dependency::Mission => active.mission = true,
            Dependency::Funicular => active.funicular = true,
            Dependency::Ferry => active.ferry = true,
            Dependency::Bus => active.bus = true,
            Dependency::Boat => active.boat = true,
            Dependency::Helicopter => {
                active.helicopter = Some(HelicopterTransfer {
                    east: 0.0,
                    north: 0.0,
                    level: None,
                    height: 5.0,
                })
            }
            Dependency::CarExit => active.car = true,
            Dependency::Inspector => active.inspector = true,
            Dependency::Police => active.police = true,
            Dependency::Arrest => active.arrest = true,
        }
        let mut state = RecoveryState::default();
        let mut health = Health::default();
        let mut effects = Effects::from_input(&f["cases"][0]["input"]);
        assert!(
            matches!(state.hurt(&mut health,100.0,false,active,Capabilities::default(),&mut effects),Err(RecoveryError::Unsupported(found))if found==dep)
        );
        assert_eq!(health.value, 100.0);
        assert_eq!(state, RecoveryState::default());
        assert_eq!(effects.used, 0);
        assert!(effects.actions.is_empty());
    }
}
