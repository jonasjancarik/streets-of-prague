use serde_json::{Value, json};
use sop_core::{
    driving::{
        Car, Controls,
        body_contact::{self as contact, Role},
        native_coast,
    },
    play::Ground,
    vehicle::{self, FourWheelClass},
};
struct Flat;
impl Ground for Flat {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-7, "{a} != {b}");
}
fn compare(a: &Value, b: &Value) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => close(a.as_f64().unwrap(), b.as_f64().unwrap()),
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len());
            for (a, b) in a.iter().zip(b) {
                compare(a, b);
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            for (k, b) in b {
                compare(&a[k], b);
            }
        }
        _ => assert_eq!(a, b),
    }
}
fn numbers(v: &Value) -> Vec<f64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect()
}
fn make(kind: &str, p: &Value) -> Car {
    let kind: FourWheelClass = serde_json::from_value(json!(kind)).unwrap();
    let p = numbers(p);
    let mut c = Car::from_profile(vehicle::profile(kind, None).unwrap(), p[0], p[1], p[2]).unwrap();
    c.vx = p[3];
    c.vy = p[4];
    c.w = p[5];
    c.spin = p[6];
    c
}
fn body(c: &Car) -> Value {
    json!([
        c.x,
        c.y,
        c.h,
        c.vx,
        c.vy,
        c.w,
        c.spin,
        c.damage,
        c.skid_front,
        c.skid_back,
        c.lean()
    ])
}
fn snapshot(c: &Car) -> Value {
    json!({"body":body(c),"physical":c.physical.is_some(),"roll":c.rollover().map(|r|r.snapshot()),"damage":c.damage_state()})
}
fn role(v: &Value) -> Role {
    match v.as_str().unwrap() {
        "player" => Role::Player,
        "traffic" => Role::Traffic,
        _ => Role::Loose,
    }
}
fn fixture() -> Value {
    serde_json::from_slice(include_bytes!("../../../tests/fixtures/body-contact.json")).unwrap()
}
#[test]
fn actual_source_pairs_and_undriven_coast() {
    let fixture = fixture();
    for case in fixture["pairs"].as_array().unwrap() {
        let d = &case["def"];
        let mut a = make("hatch", &d["a"]);
        let mut b = make(d["kind"].as_str().unwrap(), &d["b"]);
        let ca = a.collision_circles().unwrap();
        let cb = b.collision_circles().unwrap();
        compare(&json!(ca.points()), &case["ca"]);
        compare(&json!(cb.points()), &case["cb"]);
        let ia = 1. / a.mass();
        let ib = if d["immovable"] == true {
            0.
        } else {
            1. / b.mass()
        };
        let c = contact::resolve(
            &mut a,
            role(&d["roleA"]),
            &ca,
            ia,
            &mut b,
            role(&d["roleB"]),
            &cb,
            ib,
        )
        .unwrap();
        close(c.hit, case["hit"].as_f64().unwrap());
        compare(&snapshot(&a), &case["resolved"][0]);
        compare(&snapshot(&b), &case["resolved"][1]);
        if c.hit > 0. {
            compare(
                &json!({"x":c.point[0],"y":c.point[1],"nx":c.normal[0],"ny":c.normal[1]}),
                &case["contact"],
            );
        }
        contact::smash(&mut a, &mut b, c, d["immovable"] != true, false).unwrap();
        compare(&snapshot(&a), &case["final"][0]);
        compare(&snapshot(&b), &case["final"][1]);
    }
    for case in fixture["coast"].as_array().unwrap() {
        let mut c = make(case["kind"].as_str().unwrap(), &case["initial"]);
        for f in case["frames"].as_array().unwrap() {
            native_coast::coast_velocity(
                &mut c,
                case["slope"].as_f64().unwrap(),
                f["dt"].as_f64().unwrap(),
            )
            .unwrap();
            compare(&body(&c), &f["body"]);
        }
    }
}
#[test]
fn retained_physical_absorbs_body_impulse_once() {
    for case in fixture()["absorb"].as_array().unwrap() {
        let mut c = Car::new(0., 0., 0.);
        let dt = case["dt"].as_f64().unwrap();
        for _ in 0..60 {
            c.velocity(
                Controls {
                    throttle: 1.,
                    ..Default::default()
                },
                &Flat,
                dt,
            )
            .unwrap();
            c.x += c.vx * dt;
            c.y += c.vy * dt;
        }
        let mut b = make("sedan", &json!([c.x + 3.2, c.y + 0.3, 0.05, 0, 0, 0, 0]));
        c.vx = case["speed"].as_f64().unwrap();
        let ca = c.collision_circles().unwrap();
        let cb = b.collision_circles().unwrap();
        let ia = 1. / c.mass();
        let ib = 1. / b.mass();
        let hit =
            contact::resolve(&mut c, Role::Player, &ca, ia, &mut b, Role::Loose, &cb, ib).unwrap();
        close(hit.hit, case["hit"].as_f64().unwrap());
        compare(&snapshot(&c), &case["before"]);
        for f in case["frames"].as_array().unwrap() {
            c.velocity(Controls::default(), &Flat, dt).unwrap();
            c.x += c.vx * dt;
            c.y += c.vy * dt;
            compare(&body(&c), &f["body"]);
            compare(&json!(c.origin), &f["origin"]);
            compare(
                &json!(c.axes.into_iter().flatten().collect::<Vec<_>>()),
                &f["axes"],
            );
        }
    }
}
#[test]
fn height_separation_spin_serde_and_nonfinite_admission() {
    assert!(!contact::apart(Some(0.), Some(3.)));
    assert!(contact::apart(Some(0.), Some(3.00001)));
    assert!(!contact::apart(None, Some(8.)));
    let mut c = Car::new(0., 0., 0.);
    let wire = serde_json::to_value(&c).unwrap();
    assert!(wire.get("spin").is_none());
    c.spin = 0.4;
    let restored: Car = serde_json::from_value(serde_json::to_value(&c).unwrap()).unwrap();
    assert_eq!(restored.spin, c.spin);
    c.spin = f64::NAN;
    assert_eq!(c.collision_circles().unwrap_err(), contact::Error::Invalid);
}
#[test]
fn shared_native_motion_preserves_coast_and_holds_unknown_tiles() {
    use sop_core::{play::native_car, support::Support};
    let mut c = Car::new(0., 0., 0.);
    let mut support = Support::default();
    c.vx = 5.;
    let step = native_car::advance(&mut c, &mut support, &Flat, None, 0.02).unwrap();
    close(c.vx, 4.9);
    close(c.x, 0.098);
    close(step.distance, 0.098);
    assert!(
        c.physical.is_none(),
        "AI loose coast must not create Physical"
    );
    c.velocity(Controls::default(), &Flat, 0.02).unwrap();
    assert!(c.physical.is_some());
    for _ in 0..120 {
        c.velocity(Controls::default(), &Flat, 0.01).unwrap();
    }
    assert!(c.physical.as_ref().unwrap().planted());
    native_car::advance(&mut c, &mut support, &Flat, None, 0.01).unwrap();
    assert!(
        c.physical.is_none(),
        "source clears old Physical after planting"
    );
    struct Missing;
    impl Ground for Missing {
        fn height(&self, _: f64, _: f64) -> f64 {
            panic!("unready height queried")
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            panic!("unready solid queried")
        }
        fn ready(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    let before = serde_json::to_value(&c).unwrap();
    assert_eq!(
        native_car::advance(&mut c, &mut support, &Missing, None, 0.01).unwrap_err(),
        native_car::Error::Unready
    );
    assert_eq!(before, serde_json::to_value(&c).unwrap());
    let mut game = sop_core::play::Game::default();
    let elapsed = game.elapsed;
    game.tick(&Missing, Controls::default(), 0.01);
    assert_eq!(game.elapsed, elapsed);
}
#[test]
fn real_tram_endpoint_uses_shared_response_without_car_smash_or_a_fake_car() {
    let mut car = Car::new(0.,2.,0.);
    car.x = 0.;
    car.y = 2.;
    car.h = 0.;
    car.vx = 0.;
    car.vy = 0.;
    let before = serde_json::to_value(car.damage_state()).unwrap();
    let circles = car.collision_circles().unwrap();
    let offsets = [-3.85, -2.57, -1.28, 0., 1.28, 2.57, 3.85];
    let tram = std::array::from_fn(|i| [((i / 7) as f64 - 1.) * 10.45 + offsets[i % 7], 0.]);
    let hit = contact::resolve_tram(
        contact::KinematicTram {
            position: [0., 0.],
            velocity: [0., 5.],
            circles: &tram,
        },
        &mut car,
        Role::Player,
        &circles,
    )
    .unwrap();
    close(hit.hit, 5.);
    assert!(hit.impulse);
    close(car.vy, 6.25);
    close(car.y, 1.25 + circles.radius);
    assert_eq!(
        serde_json::to_value(car.damage_state()).unwrap(),
        before,
        "tram contact does not invent the car-pair smash/dent callback"
    );
    let after = body(&car);
    assert!(
        contact::resolve_tram(
            contact::KinematicTram {
                position: [f64::NAN, 0.],
                velocity: [0., 5.],
                circles: &tram
            },
            &mut car,
            Role::Player,
            &circles
        )
        .is_err()
    );
    assert_eq!(body(&car), after);
}
