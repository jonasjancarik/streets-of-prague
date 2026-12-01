#[allow(dead_code)]
#[path = "../src/native_crowd.rs"]
mod native_crowd;
#[allow(dead_code)]
#[path = "../src/native_mission_passenger.rs"]
mod native_mission_passenger;
#[allow(dead_code)]
#[path = "../src/native_motion.rs"]
mod native_motion;
#[allow(dead_code)]
#[path = "../src/native_motion_bridge.rs"]
mod native_motion_bridge;
#[allow(dead_code)]
#[path = "../src/native_traffic.rs"]
mod native_traffic;
use native_crowd::NativeCrowd;
use native_mission_passenger::{ActualCar, Context, NativeMissionPassenger, RenderReady};
use native_motion::Key;
use sop_core::{
    city_identity::CityIds,
    crowd::{Person, Wardrobe},
    driving::Car,
    money::{MoneyEvent, Wallet},
    network::{RawStreetEdge, WalkGraph},
    play::Ground,
    taxi_mission::{
        self as tm, Error, Host, Input, Key as JobKey, Outcome, PassengerStep, Place, Places,
        Progress, TaxiMission, Vehicle,
    },
    vehicle::{self, FourWheelClass},
};
use std::{cell::Cell, sync::Arc};
struct World {
    missing: Cell<bool>,
    blocked: Cell<bool>,
}
impl Ground for World {
    fn ready(&self, _: f64, _: f64) -> bool {
        !self.missing.get()
    }
    fn height(&self, x: f64, y: f64) -> f64 {
        assert!(self.ready(x, y));
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        self.blocked.get()
    }
}
struct Ready {
    accept: bool,
    person: bool,
}
impl RenderReady for Ready {
    fn preflight(&mut self) -> Result<(), Error> {
        if self.accept {
            Ok(())
        } else {
            Err(Error::Unready("real source figure bank"))
        }
    }
    fn person(&mut self, _: &Person) -> bool {
        self.person
    }
}
struct PlanHost(Arc<Places>);
impl Host<Key> for PlanHost {
    type Dialog = ();
    fn places(&mut self) -> Result<Arc<Places>, Error> {
        Ok(self.0.clone())
    }
    fn rng(&mut self) -> Result<f64, Error> {
        Ok(0.)
    }
    fn preflight_accept(&mut self, _: &tm::Plan, _: bool) -> Result<(), Error> {
        Err(Error::Unready("test only prepares plan"))
    }
    fn cargo_burnt(&mut self, _: Key) -> Result<bool, Error> {
        unreachable!()
    }
    fn begin_dialog(&mut self, _: u64, _: &tm::Plan, _: &[&str]) -> Result<(), Error> {
        unreachable!()
    }
    fn dialog_finished(&mut self, _: &()) -> Result<bool, Error> {
        unreachable!()
    }
    fn end_dialog(&mut self, _: ()) -> Result<(), Error> {
        unreachable!()
    }
    fn passenger_tick(
        &mut self,
        _: u64,
        _: PassengerStep,
        _: &tm::Plan,
        _: Option<Key>,
        _: f64,
    ) -> Result<Outcome<Key>, Error> {
        unreachable!()
    }
    fn passenger_end(&mut self, _: u64, _: PassengerStep) -> Result<(), Error> {
        unreachable!()
    }
    fn on_earn(&mut self, _: &Wallet, _: MoneyEvent<'_>, _: Progress) {
        unreachable!()
    }
}
fn plan() -> TaxiMission<Key, ()> {
    let mut m = TaxiMission::new(Progress::default()).unwrap();
    let mut h = PlanHost(
        Places::new(vec![
            Place {
                name: "source test pickup".into(),
                x: 0.,
                y: 0.,
            },
            Place {
                name: "source test destination".into(),
                x: 600.,
                y: 0.,
            },
        ])
        .unwrap(),
    );
    m.key(
        JobKey::J,
        Input {
            me: [-100., 0.],
            vehicle: Some(Vehicle::Taxi),
            car: Some(tm::Car {
                key: Key::Foreground,
            }),
            busy: false,
            allowed: true,
        },
        &mut h,
    )
    .unwrap();
    m
}
fn graph() -> (WalkGraph, sop_core::network::WalkBatch) {
    let fixture: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/crowd.json")).unwrap();
    let raw: Vec<RawStreetEdge> =
        serde_json::from_value(fixture["cases"][0]["definition"]["edges"].clone()).unwrap();
    let mut g = WalkGraph::default();
    let b = g.add_batch(raw).unwrap();
    (g, b)
}
fn car() -> Car {
    Car::from_profile(
        vehicle::profile(FourWheelClass::Taxi, Some("Schade|Avanta|1.5 T")).unwrap(),
        8.,
        0.,
        0.,
    )
    .unwrap()
}

#[test]
fn real_spawn_flee_board_retire_true_cargo_new_dropoff_and_capacity() {
    let (g, _batch) = graph();
    let ids = CityIds::new(g.budget(), 32).unwrap();
    let mut crowd = NativeCrowd::new_with_capacity(&g, ids.clone(), 0, 8).unwrap();
    crowd.sync_graph(&g, 1).unwrap();
    let world = World {
        missing: Cell::new(false),
        blocked: Cell::new(false),
    };
    let mut r = Ready {
        accept: true,
        person: true,
    };
    let mut provider = NativeMissionPassenger::new();
    assert!(provider.reserve(&mut crowd, &g, 8, &mut r).is_err());
    assert_eq!(ids.available(), 32);
    provider.reserve(&mut crowd, &g, 0, &mut r).unwrap();
    assert_eq!(ids.available(), 31);
    assert_eq!(crowd.spare_ejections(), 7);
    assert!(crowd.poses().is_empty());
    let owner = plan();
    let p = owner.plan().unwrap();
    let mut body = car();
    let mut draws = 0;
    let mut random = || {
        draws += 1;
        0.5
    };
    let mut tick = |step,
                    cargo,
                    body: &Car,
                    crowd: &mut NativeCrowd,
                    provider: &mut NativeMissionPassenger| {
        provider
            .tick(
                1,
                step,
                p,
                cargo,
                0.1,
                &mut Context {
                    graph: &g,
                    ground: &world,
                    crowd,
                    me: [0., 0.],
                    car: Some(ActualCar {
                        key: Key::Foreground,
                        car: body,
                    }),
                    wardrobe: Wardrobe::default(),
                    random: &mut random,
                    render: &mut r,
                },
            )
            .unwrap()
    };
    assert_eq!(
        tick(
            PassengerStep::Pickup,
            None,
            &body,
            &mut crowd,
            &mut provider
        ),
        Outcome::Pending
    );
    let original = crowd.poses()[0].id;
    let serial = crowd.poses()[0].appearance.person;
    assert!(ids.is_live(original));
    assert_eq!(crowd.poses()[0].state, sop_core::crowd::State::Flee);
    let mut result = Outcome::Pending;
    let mut moving_target = false;
    for _ in 0..60 {
        crowd.test_advance_existing_flee(&g, &world, 0.1).unwrap();
        let actual = crowd.poses().iter().find(|p| p.id == original).unwrap();
        let target = provider
            .step_at(PassengerStep::Pickup, p, &crowd)
            .unwrap()
            .unwrap();
        assert_eq!(target, [actual.x, actual.y]);
        moving_target |= target != [p.from().x, p.from().y];
        result = tick(
            PassengerStep::Pickup,
            None,
            &body,
            &mut crowd,
            &mut provider,
        );
        if !matches!(result, Outcome::Pending) {
            break;
        }
    }
    assert_eq!(
        result,
        Outcome::Done {
            cargo: Some(Key::Foreground)
        }
    );
    assert!(crowd.poses().is_empty());
    assert!(moving_target);
    assert!(!ids.is_live(original));
    assert_eq!(ids.available(), 31);
    assert_eq!(crowd.spare_ejections(), 7);
    body.x = 600.;
    let other_body = ids.allocate().unwrap();
    assert_eq!(
        tick(
            PassengerStep::Dropoff,
            Some(Key::City(other_body.id())),
            &body,
            &mut crowd,
            &mut provider
        ),
        Outcome::Pending
    );
    assert_eq!(
        tick(
            PassengerStep::Dropoff,
            Some(Key::Foreground),
            &body,
            &mut crowd,
            &mut provider
        ),
        Outcome::Done { cargo: None }
    );
    let departed = crowd.poses()[0].id;
    assert_ne!(departed, original);
    assert!(crowd.poses()[0].appearance.person > serial);
    provider
        .end_step(
            1,
            PassengerStep::Pickup,
            &mut Context {
                graph: &g,
                ground: &world,
                crowd: &mut crowd,
                me: [600., 0.],
                car: Some(ActualCar {
                    key: Key::Foreground,
                    car: &body,
                }),
                wardrobe: Wardrobe::default(),
                random: &mut random,
                render: &mut r,
            },
        )
        .unwrap();
    provider.release(&mut crowd).unwrap();
    assert!(ids.is_live(departed));
    assert_eq!(crowd.poses().len(), 1);
    assert!(draws > 0);
}

#[test]
fn appearance_pending_not_ambient_cancel_epoch_and_foreign_owner() {
    let (g, _batch) = graph();
    let ids = CityIds::new(g.budget(), 32).unwrap();
    let mut crowd = NativeCrowd::new_with_capacity(&g, ids.clone(), 0, 8).unwrap();
    crowd.sync_graph(&g, 1).unwrap();
    let world = World {
        missing: Cell::new(false),
        blocked: Cell::new(false),
    };
    let mut ready = Ready {
        accept: false,
        person: false,
    };
    let mut p = NativeMissionPassenger::new();
    assert!(p.reserve(&mut crowd, &g, 0, &mut ready).is_err());
    assert_eq!(ids.available(), 32);
    ready.accept = true;
    p.reserve(&mut crowd, &g, 0, &mut ready).unwrap();
    let owner = plan();
    let plan = owner.plan().unwrap();
    let b = car();
    let draws = Cell::new(0);
    let mut r = || {
        draws.set(draws.get() + 1);
        0.5
    };
    let run = |p: &mut NativeMissionPassenger,
               crowd: &mut NativeCrowd,
               ready: &mut Ready,
               r: &mut dyn FnMut() -> f64| {
        p.tick(
            3,
            PassengerStep::Pickup,
            plan,
            None,
            0.1,
            &mut Context {
                graph: &g,
                ground: &world,
                crowd,
                me: [0., 0.],
                car: Some(ActualCar {
                    key: Key::Foreground,
                    car: &b,
                }),
                wardrobe: Wardrobe::default(),
                random: r,
                render: ready,
            },
        )
    };
    world.missing.set(true);
    assert_eq!(
        run(&mut p, &mut crowd, &mut ready, &mut r).unwrap(),
        Outcome::Pending
    );
    assert_eq!(draws.get(), 0);
    assert!(crowd.pending().is_none());
    world.missing.set(false);
    assert_eq!(
        run(&mut p, &mut crowd, &mut ready, &mut r).unwrap(),
        Outcome::Pending
    );
    let count = draws.get();
    let appearance = crowd.pending().unwrap().appearance;
    assert!(
        crowd
            .admit(&world, &mut |_| panic!(
                "ambient cannot steal mission candidate"
            ))
            .unwrap()
            .is_none()
    );
    assert_eq!(
        run(&mut p, &mut crowd, &mut ready, &mut r).unwrap(),
        Outcome::Pending
    );
    assert_eq!(draws.get(), count);
    assert_eq!(crowd.pending().unwrap().appearance, appearance);
    assert!(
        crowd.preflight_cycle_ejection(&g).is_ok(),
        "a retained mission candidate must not block a protected real ejection"
    );
    // Interleave the ACTUAL native/core throwRider path, using an existing
    // source-recorded rider case. No surrogate event or alternate movement.
    let f: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/throw-rider.json")).unwrap();
    let recorded = f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["definition"]["kind"] == "bike" && v["definition"]["box"] == false)
        .unwrap();
    let mut bike = Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, 4., 0., 0.4).unwrap();
    let look = &recorded["person"]["look"];
    bike.rider = Some(sop_core::crowd::Look {
        hex: ["shirt", "trousers", "skin", "hair"].map(|key| {
            u32::from_str_radix(look[key].as_str().unwrap().trim_start_matches('#'), 16).unwrap()
        }),
        sleeves: look["sleeves"].as_bool().unwrap(),
    });
    bike.rider_seed = recorded["definition"]["seed"].as_u64();
    let mut eject = sop_core::driving::cycle::ejection::ThrowRider::default();
    let mut bags = sop_core::driving::cycle::bags::Bags::new(g.budget(), 128).unwrap();
    let ejected = crowd
        .throw_cycle_rider(
            &world,
            &mut bike,
            [8., 2.],
            0,
            &mut native_crowd::EjectionInput {
                graph: &g,
                owner: &mut eject,
                bags: &mut bags,
                wardrobe: Wardrobe::default(),
                random: &mut r,
                ready: &mut |_| true,
            },
        )
        .unwrap()
        .unwrap()
        .person;
    assert!(bike.rider.is_none());
    assert!(ids.is_live(ejected));
    crowd.refresh(&world).unwrap();
    assert_eq!(crowd.pending().unwrap().appearance, appearance);
    let count = draws.get(); // only the genuine ejection consumed its own source RNG
    assert!(matches!(
        p.end_step(
            3,
            PassengerStep::Pickup,
            &mut Context {
                graph: &g,
                ground: &world,
                crowd: &mut crowd,
                me: [0., 0.],
                car: None,
                wardrobe: Wardrobe::default(),
                random: &mut r,
                render: &mut ready,
            }
        ),
        Err(Error::Unready(_))
    ));
    assert_eq!(draws.get(), count);
    assert_eq!(crowd.pending().unwrap().appearance, appearance);
    let mut foreign = NativeCrowd::new_with_capacity(&g, ids.clone(), 0, 8).unwrap();
    assert!(p.reset_epoch(&mut foreign).is_err());
    assert_eq!(ids.available(), 30);
    ready.person = true;
    p.end_step(
        3,
        PassengerStep::Pickup,
        &mut Context {
            graph: &g,
            ground: &world,
            crowd: &mut crowd,
            me: [0., 0.],
            car: None,
            wardrobe: Wardrobe::default(),
            random: &mut r,
            render: &mut ready,
        },
    )
    .unwrap();
    let id = crowd
        .poses()
        .iter()
        .find(|p| p.appearance == appearance)
        .unwrap()
        .id;
    let (_, actual, _) = crowd
        .contact_people()
        .find(|(key, _, _)| *key == id)
        .unwrap();
    assert_eq!(actual.state, sop_core::crowd::State::Flee);
    assert_eq!(actual.time, 0.);
    p.release(&mut crowd).unwrap();
    assert!(ids.is_live(id));
    assert_eq!(crowd.poses().len(), 2);
    assert!(ids.is_live(ejected));
    let mut p = NativeMissionPassenger::new();
    p.reserve(&mut crowd, &g, 0, &mut ready).unwrap();
    ready.person = false;
    run(&mut p, &mut crowd, &mut ready, &mut r).unwrap();
    assert!(crowd.pending().is_some());
    p.reset_epoch(&mut crowd).unwrap();
    assert!(crowd.pending().is_none());
    assert_eq!(ids.available(), 30);
    drop(crowd);
    assert_eq!(ids.available(), 32);
}
