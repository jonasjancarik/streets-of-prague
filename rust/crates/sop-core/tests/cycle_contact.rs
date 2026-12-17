use serde_json::{Value, json};
use sop_core::{
    driving::{
        Car,
        body_contact::{self as contact, Role},
        native_coast,
    },
    play::Ground,
    presentation,
    support::Support,
    two_wheel::Kind,
};
fn fixture() -> Value {
    serde_json::from_slice(include_bytes!("../../../tests/fixtures/cycle-contact.json")).unwrap()
}
fn make(kind: &str, p: &Value) -> Car {
    let v: Vec<_> = p
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_f64().unwrap())
        .collect();
    let mut c = match kind {
        "bike" => Car::from_two_wheel(Kind::Bike, v[0], v[1], v[2]).unwrap(),
        "moto" => Car::from_two_wheel(Kind::Moto, v[0], v[1], v[2]).unwrap(),
        _ => Car::new(v[0], v[1], v[2]),
    };
    c.vx = v[3];
    c.vy = v[4];
    c.w = v[5];
    c.spin = v[6];
    c
}
fn role(v: &Value) -> Role {
    match v.as_str().unwrap() {
        "player" => Role::Player,
        "traffic" => Role::Traffic,
        _ => Role::Loose,
    }
}
fn state(c: &Car) -> Value {
    json!({"p":[c.x,c.y,c.h,c.vx,c.vy,c.w,c.spin,c.damage,c.skid_front,c.skid_back,c.lean()],"tipped":c.two_wheel().and_then(|s|s.tipped),"physical":c.physical.is_some(),"roll":c.rollover().is_some(),"blows":c.damage_state().map(|d|d.blows()).unwrap_or(&[]),"broken":c.damage_state().map_or(0,|d|d.broken())})
}
fn compare(a: &Value, b: &Value) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => assert!(
            (a.as_f64().unwrap() - b.as_f64().unwrap()).abs() < 1e-8,
            "{a}!={b}"
        ),
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len());
            for (a, b) in a.iter().zip(b) {
                compare(a, b);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len());
            for (k, b) in b {
                compare(&a[k], b);
            }
        }
        _ => assert_eq!(a, b),
    }
}
#[test]
fn actual_cycle_source_impulses_smash_tip_and_undriven_coast() {
    let f = fixture();
    for d in f["pairs"].as_array().unwrap() {
        let mut a = make(d["kindA"].as_str().unwrap(), &d["pa"]);
        let mut b = make(d["kindB"].as_str().unwrap(), &d["pb"]);
        let ca = a.collision_circles().unwrap();
        let cb = b.collision_circles().unwrap();
        compare(&json!(ca.points()), &d["ca"]);
        compare(&json!(cb.points()), &d["cb"]);
        let ar = role(&d["roleA"]);
        let br = role(&d["roleB"]);
        let ia = 1. / a.mass();
        let ib = if br == Role::Traffic {
            0.
        } else {
            1. / b.mass()
        };
        let c = contact::resolve(&mut a, ar, &ca, ia, &mut b, br, &cb, ib).unwrap();
        compare(&json!(c.hit), &d["hit"]);
        compare(&json!([state(&a), state(&b)]), &d["resolved"]);
        contact::smash_for_roles(&mut a, ar, &mut b, br, c, br != Role::Traffic, false).unwrap();
        compare(&json!([state(&a), state(&b)]), &d["final"]);
    }
    for d in f["coast"].as_array().unwrap() {
        let mut c = make(d["kind"].as_str().unwrap(), &d["p"]);
        for frame in d["frames"].as_array().unwrap() {
            native_coast::coast_velocity(
                &mut c,
                d["slope"].as_f64().unwrap(),
                frame["dt"].as_f64().unwrap(),
            )
            .unwrap();
            compare(&state(&c), &frame["state"]);
            assert!(c.physical.is_none() && c.rollover().is_none());
        }
    }
}
struct Slope;
impl Ground for Slope {
    fn height(&self, x: f64, y: f64) -> f64 {
        9. + 0.04 * x - 0.07 * y
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
#[test]
fn actual_source_render_lean_tipped_lift_and_same_plain_transform() {
    let f = fixture();
    for d in f["render"].as_array().unwrap() {
        let mut c = make(
            d["kind"].as_str().unwrap(),
            &json!([1., 3., 3.1, 5., 1., 0., 0.]),
        );
        if d["rider"] == true {
            c.rider = Some(sop_core::crowd::Look {
                hex: [0x3b4a63, 0x23272e, 0xe3b99a, 0x2a1d15],
                sleeves: true,
            });
        }
        for frame in d["frames"].as_array().unwrap() {
            c.h = frame["h"].as_f64().unwrap();
            if let Some(t) = frame["tip"].as_array() {
                c.tip_cycle(t[0].as_f64().unwrap(), t[1].as_f64().unwrap())
                    .unwrap();
            }
            c.advance_cycle_lean(frame["dt"].as_f64().unwrap()).unwrap();
            compare(&state(&c), &frame["state"]);
            compare(&json!(c.two_wheel().unwrap().last_h), &frame["lastH"]);
            let p = presentation::car_transform(&c, &Support::default(), &Slope).unwrap();
            compare(
                &json!(p.render_matrix().into_iter().flatten().collect::<Vec<_>>()),
                &frame["matrix"],
            );
        }
    }
    for d in f["tipCases"].as_array().unwrap() {
        let mut w =
            serde_json::to_value(Car::from_two_wheel(Kind::Bike, 0., 0., 0.).unwrap()).unwrap();
        w["two_state"]["lean"] = d["lean"].clone();
        let mut c: Car = serde_json::from_value(w).unwrap();
        let dx = d["dx"].as_f64().unwrap();
        let dy = d["dy"].as_f64().unwrap();
        assert!(c.tip_cycle(dx, dy).unwrap());
        compare(&json!(c.two_wheel().unwrap().tipped), &d["first"]);
        assert!(!c.tip_cycle(-dx, -dy).unwrap());
        compare(&json!(c.two_wheel().unwrap().tipped), &d["second"]);
    }
    let mut c = Car::from_two_wheel(Kind::Moto, 0., 0., 0.).unwrap();
    let before = serde_json::to_value(&c).unwrap();
    assert!(c.advance_cycle_lean(f64::NAN).is_err());
    assert!(c.tip_cycle(f64::NAN, 0.).is_err());
    assert_eq!(serde_json::to_value(&c).unwrap(), before);
}

#[test]
fn shared_native_loose_cycle_keeps_chassis_and_refuses_unavailable_ground() {
    use sop_core::{driving::Controls, play::native_car};
    struct Unknown;
    impl Ground for Unknown {
        fn height(&self, _: f64, _: f64) -> f64 {
            panic!("held cycle queried unknown terrain")
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            panic!("held cycle queried unknown collision")
        }
        fn ready(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    let mut c = Car::from_two_wheel(Kind::Bike, 0., 0., 0.).unwrap();
    c.vx = 4.;
    let mut support = Support::default();
    let before = serde_json::to_value(&c).unwrap();
    assert_eq!(
        native_car::advance(
            &mut c,
            &mut support,
            &Slope,
            Some(Controls::default()),
            1. / 60.
        )
        .unwrap_err(),
        native_car::Error::Unsupported
    );
    assert_eq!(serde_json::to_value(&c).unwrap(), before);
    native_car::advance(&mut c, &mut support, &Slope, None, 1. / 60.).unwrap();
    assert!(c.x > 0.);
    assert!(c.four_wheel().is_none() && c.physical.is_none());
    let before = serde_json::to_value(&c).unwrap();
    assert_eq!(
        native_car::advance(&mut c, &mut support, &Unknown, None, 1. / 60.).unwrap_err(),
        native_car::Error::Unready
    );
    assert_eq!(serde_json::to_value(&c).unwrap(), before);
}

#[test]
fn actual_close_rider_claim_is_transient_and_not_a_city_identity() {
    let mut c = Car::from_two_wheel(Kind::Bike, 0., 0., 0.).unwrap();
    assert_eq!(c.claim_cycle_rider_seed(0).unwrap(), None);
    c.rider = Some(sop_core::crowd::Look {
        hex: [0, 0, 0, 0],
        sleeves: true,
    });
    assert_eq!(c.claim_cycle_rider_seed(0).unwrap(), Some(104729));
    assert_eq!(c.claim_cycle_rider_seed(999).unwrap(), Some(104729));
    assert_eq!(c.cycle_rider().unwrap().seed, Some(104729));
    let wire = serde_json::to_value(&c).unwrap();
    assert!(wire.get("rider_seed").is_none());
    let restored: Car = serde_json::from_value(wire).unwrap();
    assert_eq!(restored.rider_seed, None);
    assert_eq!(restored.rider, c.rider);
    let mut c = restored;
    assert!(c.claim_cycle_rider_seed(u64::MAX).is_err());
    assert!(c.rider_seed.is_none());
}

#[test]
fn actual_ride_clock_foot_down_coasting_and_crank_instances() {
    let f = fixture();
    for d in f["riding"].as_array().unwrap() {
        let c = make(
            d["kind"].as_str().unwrap(),
            &json!([1., 3., 0.4, 0., 0., 0., 0.]),
        );
        let mut w = serde_json::to_value(c).unwrap();
        w["two_state"]["pedaling"] = d["pedaling"].clone();
        let mut c: Car = serde_json::from_value(w).unwrap();
        c.rider = Some(sop_core::crowd::Look {
            hex: [0, 0, 0, 0],
            sleeves: true,
        });
        for frame in d["frames"].as_array().unwrap() {
            let speed = frame["speed"].as_f64().unwrap();
            c.vx = c.h.cos() * speed;
            c.vy = c.h.sin() * speed;
            let a = c
                .advance_cycle_rider(0.033, d["driven"].as_bool().unwrap())
                .unwrap()
                .unwrap();
            compare(&json!(a.time), &frame["t"]);
            compare(&json!(a.foot_down), &frame["footDown"]);
            compare(&json!(a.duration()), &frame["duration"]);
            compare(&json!(a.crank_phase()), &frame["phase"]);
        }
        let phase = c.cycle_crank_phase();
        c.rider = None;
        assert_eq!(c.advance_cycle_rider(1., false).unwrap(), None);
        assert_eq!(c.cycle_crank_phase(), phase);
    }
    let pedals:Value=serde_json::from_slice(include_bytes!("../../../tests/fixtures/cycle-pedals-v2.json")).unwrap();
    for d in pedals.as_array().unwrap() {
        let m: Vec<_> = d["frame"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_f64().unwrap())
            .collect();
        let m = glam::DMat4::from_cols_array(m.as_slice().try_into().unwrap());
        let out =
            sop_core::driving::cycle::pedal_matrices(m, d["phase"].as_f64().unwrap(), 1.,d["bracing"].as_f64().unwrap()).unwrap();
        compare(&json!(out), &d["matrices"]);
    }
}
