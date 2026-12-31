//! Wire projection for an ordinary line 9 drive. The simulation has already
//! run and Status has refreshed before this code is entered. The pilot still
//! observes all road vehicles, pedestrian probes, sealed rail bodies and
//! every tram within its longest lookout distance.
use crate::App;
use serde_json::{Value, json};

// The walking survey checks a 7 m circle at each of our three sections.
// A second probe can be 110 m away at another tram plus 16.55 m of
// track and a 1.70 m circle. Keep a conservative square around the cab's
// middle section. Only JSON construction sees this predicate.
fn in_walk_survey(origin: Option<[f64; 2]>, x: f64, y: f64) -> bool {
    origin.is_none_or(|[u, v]| {
        !x.is_finite() || !y.is_finite() || !((x - u).abs() > 144. || (y - v).abs() > 144.)
    })
}

pub(super) fn candidate(s: &Value) -> bool {
    let b = &s["batch"];
    let Some(n) = b["requested"].as_u64() else {
        return false;
    };
    (1..=120).contains(&n)
        && b["completed"].as_u64().is_some_and(|k| k > 0 && k <= n)
        && matches!(b["reason"].as_str(), Some("complete" | "yield"))
        && b["dt"].as_f64() == Some(1. / 60.)
        && b["simulation_seconds"]
            .as_f64()
            .is_some_and(|d| d.is_finite() && d > 0.)
        && s["ready"] == true
        && s["ground_ready"] == true
        && s["game"]["paused"] == false
        && s["game"]["driving"] == false
        && s["error"].is_null()
        && s["failure"].is_null()
}

// Keep the full diagnostic path on a producer fault, an unsupported
// footprint, a paused trip, a handover or an incomplete readiness reply.
pub(super) fn clean(s: &Value) -> bool {
    s["trams"]["runtime"]["driving"] == true
        && s["trams"]["runtime"]["trip"]["phase"] == "driving"
        && s["physics"]["r2_ready"] == true
        && s["physics"]["held_source_prefix"] == false
        && s["physics"]["scene"]["fault"] == false
        && s["traffic"]["poses"].is_array()
        && s["crowd"]["state"]["poses"].is_array()
        && [
            "/error",
            "/failure",
            "/presentation_error",
            "/scripted_first_producer_error",
            "/physics/error",
            "/physics/io/upgrade/error",
            "/physics/r2_unsupported_trunk",
            "/physics/r2_consumer_wait",
            "/traffic/state/fault",
            "/motion/fault",
            "/crowd/state/fault",
        ]
        .iter()
        .all(|p| s.pointer(p).is_none_or(Value::is_null))
        && [
            "/tile_errors",
            "/navigation/errors",
            "/navigation/metadata/errors",
        ]
        .iter()
        .all(|p| {
            s.pointer(p)
                .is_none_or(|v| v.as_array().is_some_and(Vec::is_empty))
        })
        && [
            "police",
            "fire",
            "medical",
            "refuse",
            "boat",
            "ferry",
            "funicular",
            "buses",
            "trams",
            "player_air",
        ]
        .iter()
        .all(|name| {
            let f = &s[*name];
            f.is_object()
                && f["error"].is_null()
                && f["gpu_error"].is_null()
                && f["runtime"]["fault"].is_null()
        })
}

impl App {
    pub(super) fn profile_cab(&self) -> Option<crate::profiling::Cab> {
        if !self.options.profile_drive_telemetry || !self.tram_service.driving() {
            return None;
        }
        let id = self.tram_service.owner.as_ref()?.ride.vehicle?;
        Some((self.scene_epoch, id.0))
    }

    // Live feedback only. A regular Status would refresh every owner and
    // add work to the measured redraws. Keep it for platform inspections.
    pub(super) fn tram_profile_reply(&self) -> Value {
        json!({
            "drive_telemetry":true, "frames":self.frames, "focused":self.input_focused,
            "game":{"paused":self.game.paused,"view":self.game.view},
            "progress":{"clock":self.progress.clock.t}, "trams":self.tram_command_status(true),
            "motion":self.city_motion.as_ref().map(|(m,b)| b.command_status(m, true)),
            "traffic":{
                "poses":self.city_traffic.as_ref().map(|t| crate::native_traffic::CommandPoses(t.poses(), true)),
                "cycle_poses":self.city_motion.as_ref().map(|(_,b)| b.traffic_cycle_poses())
            }
        })
    }

    pub(super) fn tram_drive_physics(&self) -> Value {
        #[cfg(not(feature = "rapier-physics"))]
        { self.physics_status() }
        #[cfg(feature = "rapier-physics")]
        {
            let mut s = self.physics.tram_drive_status();
            s["held_source_prefix"] = self.r2_prefix.is_some_and(|p| p.epoch == self.scene_epoch).into();
            s["io"] = self.streaming.as_ref().map(|s| s.physics_io_status()).into();
            s
        }
    }

    pub(super) fn tram_drive_crowd(&self) -> Value {
        let Some(c) = self.city_crowd.as_ref() else {
            return Value::Null;
        };
        let people = c.poses();
        let mut v = json!({"requested":self.options.crowd, "state":{
            "fault":c.fault().map(|e|format!("{e:?}")),"active":people.len()
        }});
        let origin = self.tram_service.owner.as_ref().and_then(|owner| {
            if !owner.driving() { return None; }
            let p = owner.ride.actual(&owner.service).ok()?.parts[1];
            Some([p.x, p.y])
        });
        v["state"]["poses"]=Value::Array(people.iter()
            .filter(|p| in_walk_survey(origin, p.x, p.y)).map(|p|json!({
            "id":p.id,"x":p.x,"y":p.y,"height":p.height,"level":p.level,"state":p.state,"held":p.held
        })).collect());
        v
    }

    pub(super) fn complete_tram_drive_reply(&self, s: &mut Value) {
        s["parking"] = self.parking.status(
            [self.game.walker.x, self.game.walker.y],
            self.city_motion.as_ref().map(|(m, _)| m),
        );
        s["shared_bikes"] = self.shared_bikes_status();
        s["pause_menu"] = json!({"scene_epoch":self.scene_epoch});
        s["signal_heads"] = self.signal_heads_status();
        s["stop_waiting"] = self.stop_waiting.status();
        s["stop_waiting"]["requested"] = self.options.stop_waiting.into();
        // The lookout visits only the occupied prefix
        // of each 64-slot contact array. Never truncate the backing actor.
        if let Some(actors) = s["trams"]["runtime"]["actors"].as_array_mut() {
            for actor in actors {
                if let Some(n) = actor["shove_count"].as_u64()
                    && let Some(entries) = actor["shove"].as_array_mut()
                {
                    entries.truncate(n as usize);
                }
            }
        }
        s["brief_tram_drive"] = true.into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_road_poses_drop_only_wheel_picture_and_paint() {
        use crate::native_traffic::{CommandPoses, Pose};
        use sop_core::{city_identity::CityIds, network::DriveGraph, presentation::Transform,
            vehicle::FourWheelClass};
        let graph = DriveGraph::default();
        let ids = CityIds::new(graph.budget(), 2).unwrap();
        let owners = [ids.allocate().unwrap(), ids.allocate().unwrap()];
        let sample = |i: usize| Pose {
            id: owners[i].id(), class: FourWheelClass::Hatch, paint: [0.2; 4],
            x: 10.1, y: -3.2, h: 1.2, height: 8.5, level: (i == 0).then_some(1),
            vx: -1., vy: 0.21, angular_velocity: -0.5, braking: i == 1, loose: i == 1,
            broken: 2, seated_after_crash: i == 1, wheel_picture: None,
            transform: Transform {
                origin: [10.1, -3.2, 8.46],
                axes: [[1., 0., 0.], [0., 0., 1.], [0., -1., 0.]],
            },
        };
        let rows = [sample(1), sample(0)];
        let mut expected = json!(rows);
        assert_eq!(json!(CommandPoses(&rows, false)), expected);
        for p in expected.as_array_mut().unwrap() {
            let map = p.as_object_mut().unwrap();
            map.remove("paint").unwrap();
            map.remove("wheel_picture").unwrap();
        }
        assert_eq!(json!(CommandPoses(&rows, true)), expected);
        assert_eq!(json!(CommandPoses(&[], true)), json!([]));
    }

    #[test]
    fn reduced_reply_keeps_walking_probes_on_both_rails() {
        let centre = Some([-2270., 2420.]);
        for degree in 0..360 {
            let (s, c) = f64::from(degree).to_radians().sin_cos();
            for distance in [0., 7., 17.4, 110. + 16.55 + 1.70, 144.] {
                assert!(in_walk_survey(centre, -2270. + c * distance, 2420. + s * distance));
            }
        }
        assert!(!in_walk_survey(centre, -2414.01, 2420.));
        assert!(!in_walk_survey(centre, -2270., 2564.01));
        assert!(in_walk_survey(None, 4000., -4000.));
        assert!(in_walk_survey(centre, f64::NAN, -4000.));
    }

    fn driving() -> Value {
        let mut s = json!({"batch":{"requested":12,"completed":12,"reason":"complete","dt":1./60.,"simulation_seconds":0.2},
           "game":{"paused":false,"driving":false},"ready":true,"ground_ready":true,
           "crowd":{"state":{"poses":[]}},"traffic":{"poses":[]},
           "physics":{"r2_ready":true,"held_source_prefix":false,"scene":{"fault":false}},
           "trams":{"runtime":{"driving":true,"trip":{"phase":"driving"}}}});
        for n in [
            "police",
            "fire",
            "medical",
            "refuse",
            "boat",
            "ferry",
            "funicular",
            "buses",
            "player_air",
        ] {
            s[n] = json!({});
        }
        s
    }
    #[test]
    fn only_a_live_drive_with_completed_steps_can_use_a_short_reply() {
        let mut s = driving();
        assert!(candidate(&s) && clean(&s));
        s["batch"]["reason"] = "yield".into();
        s["batch"]["completed"] = 1.into();
        assert!(candidate(&s));
        s["batch"]["reason"] = "ground".into();
        assert!(!candidate(&s));
        s["batch"]["reason"] = "complete".into();
        s["batch"]["completed"] = 0.into();
        assert!(!candidate(&s));
        s["batch"]["completed"] = 13.into();
        assert!(!candidate(&s));
        let mut s = driving();
        s["trams"]["runtime"]["trip"]["phase"] = "finished".into();
        assert!(!clean(&s));
    }
    #[test]
    fn waits_and_faults_keep_full_status() {
        let mut s = driving();
        s["physics"]["r2_consumer_wait"] = "actual_police_patrol_first_physical_support".into();
        assert!(!clean(&s));
        let mut s = driving();
        s["fire"]["gpu_error"] = "bad upload".into();
        assert!(!clean(&s));
        let mut s = driving();
        s["crowd"]["state"]["fault"] = "missing".into();
        assert!(!clean(&s));
        let mut s = driving();
        s["navigation"] = json!({"metadata":{"errors":["missing"]}});
        assert!(!clean(&s));
        let mut s = driving();
        s["physics"]["scene"]["fault"] = true.into();
        assert!(!clean(&s));
        let mut s = driving();
        s["presentation_error"] = "failed".into();
        assert!(!clean(&s));
    }
}
