use serde::Deserialize;
use serde_json::{Value, json};
use sop_core::{
    driving::{Car, Controls},
    play::Ground,
    vehicle::{self, BodyStyle, FourWheelClass, Profile, RoadConditions},
};
#[derive(Deserialize)]
struct Input {
    dt: f64,
    #[serde(flatten)]
    controls: Controls,
}
#[derive(Deserialize)]
struct Sample {
    frame: usize,
    state: Vec<f64>,
    braking: bool,
    landing: f64,
}
#[derive(Deserialize)]
struct Trace {
    profile: usize,
    condition: RoadConditions,
    road: f64,
    slope: f64,
    samples: Vec<Sample>,
}
#[derive(Deserialize)]
struct DoorPoint {
    seat: [f64; 2],
    beside: [f64; 2],
}
#[derive(Deserialize)]
struct Weather {
    profile: usize,
    condition: RoadConditions,
    road: f64,
}
#[derive(Deserialize)]
struct Catalogue {
    source_admission: Vec<Admission>,
    profiles: Vec<Profile>,
    door_points: Vec<Vec<DoorPoint>>,
    weather_queries: Vec<Weather>,
}
#[derive(Deserialize)]
struct Golden {
    profiles: Vec<Profile>,
    inputs: Vec<Input>,
    cases: Vec<Trace>,
}
#[derive(Deserialize)]
struct Admission {
    kind: String,
    physical: bool,
}
struct Plane(f64);
impl Ground for Plane {
    fn height(&self, x: f64, y: f64) -> f64 {
        self.0 * x + 0.01 * y
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
fn golden() -> Golden {
    serde_json::from_slice(include_bytes!("../../../tests/fixtures/vehicles.json")).unwrap()
}
#[test]
fn exported_source_profiles_and_prepared_asset_geometry_are_the_catalog() {
    let fixture:Catalogue=serde_json::from_slice(include_bytes!("../../../tests/fixtures/vehicles-e0af0444.json")).unwrap();
    assert_eq!(fixture.profiles.len(), 117);
    let hatch = vehicle::profile(FourWheelClass::Hatch, None).unwrap();
    let default = Car::new(0., 0., 0.);
    assert_eq!(default.four_wheel().unwrap().physical_spec, hatch.spec);
    assert_eq!(default.four_wheel().unwrap().axles, hatch.axles);
    assert_eq!(
        serde_json::to_value(default.interaction_geometry).unwrap(),
        serde_json::to_value(hatch.geometry).unwrap()
    );
    assert_eq!(vehicle::profiles().count(), fixture.profiles.len());
    assert_eq!(fixture.source_admission.len(), 22);
    for row in &fixture.source_admission {
        assert_eq!(
            vehicle::profiles().any(|p| p.class.body_key() == row.kind),
            row.physical,
            "actual source Physical selector for {}",
            row.kind
        );
    }
    for (i, p) in fixture.profiles.iter().enumerate() {
        assert!(p.valid());
        let key = p.variant.as_ref().map(|v| v.name.as_str());
        let actual = vehicle::profile_with_style(p.class, p.body_style, key).unwrap();
        assert_eq!(
            serde_json::to_value(actual.clone()).unwrap(),
            serde_json::to_value(p).unwrap()
        );
        let car = Car::from_profile(actual, 0., 0., 0.).unwrap();
        let d = car.dimensions();
        assert_eq!(d, p.dimensions());
        let vehicle = car.interaction_vehicle();
        for (door, points) in p.geometry.doors.iter().zip(&fixture.door_points[i]) {
            assert_eq!(vehicle.seat(*door), points.seat);
            assert_eq!(vehicle.beside(*door, 0.55), points.beside);
        }
        let outline: Vec<_> = car.outline().collect();
        for [x, y] in &outline {
            assert!(x.abs() <= d.length / 2. + 1e-12 && y.abs() <= d.width / 2. + 1e-12);
        }
        assert!(outline.iter().any(|[x, _]| *x == d.length / 2.));
        assert!(outline.iter().any(|[_, y]| *y == d.width / 2.));
        assert_eq!(car.body_key(), p.body_key());
    }
    for q in fixture.weather_queries {
        assert_eq!(
            q.condition.multiplier(fixture.profiles[q.profile].spec),
            q.road
        );
    }
}
#[test]
fn police_body_styles_pin_different_authored_chassis_and_old_snapshots_default() {
    let base = vehicle::profile(FourWheelClass::Police, None).unwrap();
    let city =
        vehicle::profile_with_style(FourWheelClass::Police, BodyStyle::PoliceCity, None).unwrap();
    assert_eq!(base.class, city.class);
    assert_eq!(base.spec, city.spec);
    assert_eq!(base.body_key(), "police");
    assert_eq!(city.body_key(), "police_city");
    assert_ne!(base.axles, city.axles);
    assert_ne!(base.geometry.doors, city.geometry.doors);
    let mut car = Car::from_profile(base, 0., 0., 0.).unwrap();
    car.velocity(
        Controls {
            throttle: 1.,
            ..Controls::default()
        },
        &Plane(0.),
        1. / 60.,
    )
    .unwrap();
    assert!(car.physical.is_some());
    let mut bad = city.clone();
    bad.class = FourWheelClass::Hatch;
    assert!(!bad.valid());
    assert!(!car.admit_profile(bad));
    assert_eq!(car.body_key(), "police");
    assert!(car.physical.is_some());
    assert!(car.admit_profile(city));
    assert_eq!(car.body_key(), "police_city");
    assert!(car.physical.is_none());
    assert!(
        vehicle::profile_with_style(FourWheelClass::Hatch, BodyStyle::PoliceCity, None).is_none()
    );
    let mut old = serde_json::to_value(Car::new(0., 0., 0.)).unwrap();
    old.as_object_mut().unwrap().remove("body_style");
    let restored: Car = serde_json::from_value(old).unwrap();
    assert_eq!(
        restored.four_wheel().unwrap().body_style,
        BodyStyle::Default
    );
    assert_eq!(restored.body_key(), "hatch");
}
#[test]
fn physical_per_variant_weather_slope_drivetrain_and_speed_cap_match_source() {
    let fixture = golden();
    for c in fixture.cases {
        let p = fixture.profiles[c.profile].clone();
        let label = format!("{} {:?}", p.class.body_key(), p.variant);
        assert_eq!(c.condition.multiplier(p.spec), c.road);
        let mut car = Car::from_profile(p, 0., 0., 0.).unwrap();
        let ground = Plane(c.slope);
        let mut samples = c.samples.iter().peekable();
        for (i, input) in fixture.inputs.iter().enumerate() {
            let landing = car
                .velocity_on(input.controls, &ground, input.dt, c.condition)
                .unwrap();
            car.x += car.vx * input.dt;
            car.y += car.vy * input.dt;
            if samples.peek().is_some_and(|s| s.frame == i + 1) {
                let s = samples.next().unwrap();
                let mut actual = vec![car.x, car.y, car.h, car.vx, car.vy, car.w];
                actual.extend(car.origin);
                for a in car.axes {
                    actual.extend(a);
                }
                actual.push(car.steer);
                actual.extend(car.travel);
                actual.extend([car.skid_front, car.skid_back]);
                for (k, (a, b)) in actual.iter().zip(&s.state).enumerate() {
                    assert!(
                        (a - b).abs() < 1e-7,
                        "{label} road{} frame{} field{k}: {a}!={b}",
                        c.road,
                        i + 1
                    );
                }
                assert_eq!(car.braking, s.braking, "{label} frame{}", i + 1);
                assert!((landing - s.landing).abs() < 1e-7, "{label} landing");
            }
        }
    }
}
#[test]
fn admission_is_bounded_atomic_and_resets_cached_physics_without_unknown_chassis_fallback() {
    let mut car = Car::new(0., 0., 0.);
    car.velocity(Controls::default(), &Plane(0.), 1. / 60.)
        .unwrap();
    assert!(car.physical.is_some());
    car.open_door(1, true);
    let old = serde_json::to_value(&car).unwrap();
    let mut bad = vehicle::profile(FourWheelClass::Van, None).unwrap();
    bad.spec.mass = f64::INFINITY;
    assert!(!car.admit_profile(bad));
    assert_eq!(old, serde_json::to_value(&car).unwrap());
    assert!(car.physical.is_some());
    let profile = vehicle::profile(FourWheelClass::Van, None).unwrap();
    assert!(car.admit_profile(profile));
    assert!(car.physical.is_none());
    assert!(car.door.is_none());
    assert_eq!(car.travel, [0.; 4]);
    assert_eq!(car.dimensions().length, 5.2);
    let mut bad = vehicle::profile(FourWheelClass::Hatch, None).unwrap();
    bad.geometry.doors.swap(0, 1);
    assert!(!bad.valid());
    for class in [
        "bike",
        "moto",
        "boat",
        "helicopter",
        "truck",
        "artic",
    ] {
        assert!(serde_json::from_value::<FourWheelClass>(json!(class)).is_err());
    }
    assert!(vehicle::profile(FourWheelClass::Hatch, Some("missing|variant|engine")).is_none());
    let mut legacy = serde_json::to_value(Car::new(0., 0., 0.)).unwrap();
    for field in ["class", "variant", "physical_spec", "axles"] {
        legacy.as_object_mut().unwrap().remove(field);
    }
    let restored: Car = serde_json::from_value(legacy).unwrap();
    assert_eq!(restored.four_wheel().unwrap().class, FourWheelClass::Hatch);
    assert_eq!(
        restored.four_wheel().unwrap().physical_spec,
        Default::default()
    );
    assert_eq!(restored.four_wheel().unwrap().axles, Default::default());
    let controls: Controls = serde_json::from_value(Value::Object(Default::default())).unwrap();
    assert!(controls.cap.is_none());
}
#[test]
fn driving_camera_uses_admitted_dimensions_with_existing_chase_equations() {
    use sop_core::play::Game;
    for class in [
        FourWheelClass::Hatch,
        FourWheelClass::Sedan,
        FourWheelClass::Suv,
        FourWheelClass::Van,
    ] {
        let mut game = Game::default();
        game.car = Car::from_profile(vehicle::profile(class, None).unwrap(), 0., 0., 0.).unwrap();
        game.driving = true;
        struct Flat;
        impl Ground for Flat {
            fn height(&self, _: f64, _: f64) -> f64 {
                0.
            }
            fn solid(&self, _: f64, _: f64) -> bool {
                false
            }
        }
        let camera = game.camera(&Flat, 1. / 60.);
        let d = game.car.dimensions();
        assert_eq!(camera.eye[0], -(d.length / 2. + 5.5));
        assert_eq!(camera.eye[1], d.height + 1.9);
        assert_eq!(camera.target[0], d.length);
        assert_eq!(camera.target[1], d.height * 0.5);
    }
}

#[test]
fn tagged_bikes_have_no_four_wheel_state_and_legacy_helpers_refuse_atomically() {
    use sop_core::{
        driving::VehicleKind,
        physical::Physics,
        two_wheel::{self, Kind},
    };
    for kind in [Kind::Bike, Kind::Moto] {
        let mut car = Car::from_two_wheel(kind, 1., 2., 0.4).unwrap();
        assert_eq!(car.kind(), VehicleKind::TwoWheel(kind));
        assert!(car.four_wheel().is_none());
        assert!(car.physical.is_none());
        assert!(car.two_wheel().unwrap().wheels.is_none());
        let p = two_wheel::profile(kind);
        assert_eq!(car.dimensions(), p.dimensions());
        assert_eq!(car.body_key(), p.body_key());
        assert_eq!(car.logical_key(), p.body_key());
        assert_eq!(car.mass(), p.spec().mass);
        assert_eq!(car.vmax(), p.spec().vmax);
        assert!(car.interaction_geometry.doors.is_empty());
        let before = serde_json::to_value(&car).unwrap();
        for field in ["class", "body_style", "variant", "physical_spec", "axles"] {
            assert!(before.get(field).is_none(), "no dormant {field} on bike");
        }
        assert_eq!(before["two"], json!(kind));
        assert!(
            car.velocity(Controls::default(), &Plane(0.), 1. / 60.)
                .is_err()
        );
        assert!(Physics::new(&mut car, &Plane(0.)).is_err());
        assert_eq!(serde_json::to_value(&car).unwrap(), before);
        let restored: Car = serde_json::from_value(before.clone()).unwrap();
        assert_eq!(restored.kind(), car.kind());
        assert_eq!(serde_json::to_value(restored).unwrap(), before);
        let mut old = before.clone();
        old.as_object_mut().unwrap().remove("interaction_geometry");
        let restored: Car = serde_json::from_value(old).unwrap();
        assert_eq!(restored.dimensions(), p.dimensions());
        assert!(restored.interaction_geometry.doors.is_empty());
        for (field, value) in [
            ("two", json!("truck")),
            ("two", Value::Null),
            ("physical_spec", json!(vehicle::PhysicalSpec::default())),
            ("class", json!("hatch")),
            (
                "interaction_geometry",
                json!(
                    vehicle::profile(FourWheelClass::Hatch, None)
                        .unwrap()
                        .geometry
                ),
            ),
            ("two_state", json!({"tipped": 0})),
            ("two_state", json!({"wheels": {"squeeze": 2}})),
        ] {
            let mut bad = before.clone();
            bad[field] = value;
            assert!(
                serde_json::from_value::<Car>(bad).is_err(),
                "reject {field}"
            );
        }
    }
    assert!(Car::from_two_wheel(Kind::Bike, f64::NAN, 0., 0.).is_none());
    let mut bad = serde_json::to_value(Car::new(0., 0., 0.)).unwrap();
    bad["body_style"] = json!("police_city");
    assert!(serde_json::from_value::<Car>(bad).is_err());
}

#[test]
fn actual_traffic_bus_cabin_absence_keeps_source_fallbacks_and_player_gate_closed(){
 for class in [FourWheelClass::Bus,FourWheelClass::Minibus]{
  let p=vehicle::profile(class,None).unwrap();assert!(p.valid());assert_eq!(p.spec.cabin,None);
  let spec=serde_json::to_value(p.spec).unwrap();assert!(spec.get("cabin").is_none());
  assert_eq!(serde_json::from_value::<vehicle::PhysicalSpec>(spec).unwrap().cabin,None);
  let mut c=Car::from_profile(p,0.,0.,0.).unwrap();
  assert!(vehicle::matches_car(&c));
  assert!(!sop_core::traffic::CityVehicle::supported_player_four_wheel(&c));
  let shape=c.dimensions();let capsule=sop_core::person_contact::Capsule::from_car(&c,Some(0.)).unwrap();
  assert_eq!(capsule.top_at([shape.length/2.,0.]).unwrap(),shape.height);
  assert_eq!(capsule.top_at([-shape.length/2.,0.]).unwrap(),shape.height);
  c.passenger_doors(true);assert_eq!(c.door.unwrap()[6..],[1.45f32,1.45]);
  assert_eq!(c.swing_doors(0.5),0);assert!((c.door.unwrap()[2]-0.575).abs()<1e-6);
  c.passenger_doors(false);assert_eq!(c.swing_doors(1.),0);assert!(c.door.is_none());
 }
 assert_eq!(serde_json::to_value(vehicle::PhysicalSpec::default()).unwrap()["cabin"],json!([-1.15,0.85]));
}
