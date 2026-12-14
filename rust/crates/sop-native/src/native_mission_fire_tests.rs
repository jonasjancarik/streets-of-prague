use super::*;
use crate::native_mission_fire::{FireJobs, Ignition};
use sop_core::{
    city_identity::CityIds, network::DriveGraph, support::Support, traffic::CityVehicle, vehicle,
};
struct World;
impl Ground for World {
    fn ready(&self, _: f64, _: f64) -> bool {
        true
    }
    fn height(&self, _: f64, _: f64) -> f64 {
        0.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
struct Effects {
    checks: usize,
    offscreen: bool,
    removed: Option<CityVehicle>,
}
impl FireJobs for Effects {
    fn ready(&self, e: u64) -> Result<(), mission::Error> {
        if e == 7 {
            Ok(())
        } else {
            Err(mission::Error::Invalid("fixture epoch"))
        }
    }
    fn contains(&self, _: Key) -> bool {
        self.checks > 0
    }
    fn spawn_ready(&self, e: u64) -> Result<(), mission::Error> {
        self.ready(e)
    }
    fn preflight(
        &self,
        e: u64,
        _: Key,
        _: &sop_core::driving::Car,
        s: &Support,
    ) -> Result<(), mission::Error> {
        self.ready(e)?;
        if s.height != Some(0.) {
            return Err(mission::Error::Unready("fixture support"));
        }
        Ok(())
    }
    fn check(
        &mut self,
        e: u64,
        k: Key,
        c: &sop_core::driving::Car,
        s: &Support,
    ) -> Result<(), mission::Error> {
        self.preflight(e, k, c, s)?;
        assert_eq!(c.damage, 95.);
        self.checks += 1;
        Ok(())
    }
    fn offscreen(&self, _: [f64; 2]) -> bool {
        self.offscreen
    }
    fn preflight_remove(
        &self,
        e: u64,
        key: Key,
        motion: &NativeMotion,
        traffic: &NativeTraffic,
    ) -> Result<(), mission::Error> {
        self.ready(e)?;
        let Key::City(id) = key else {
            return Err(mission::Error::Invalid("fixture made ID"));
        };
        motion
            .mission_retirement_ready(id)
            .map_err(|_| mission::Error::Unready("fixture phase"))?;
        traffic
            .source_loose_retirement_ready(motion.vehicle(id).unwrap())
            .map_err(|_| mission::Error::Invalid("fixture actual scope"))
    }
    fn remove(
        &mut self,
        e: u64,
        key: Key,
        motion: &mut NativeMotion,
        traffic: &mut NativeTraffic,
    ) -> Result<(), mission::Error> {
        self.preflight_remove(e, key, motion, traffic)?;
        assert!(self.removed.is_none());
        let Key::City(id) = key else { unreachable!() };
        traffic
            .mark_source_loose_retired(motion.vehicle(id).unwrap())
            .unwrap();
        self.removed = Some(motion.retire_mission_loose(id).unwrap());
        Ok(())
    }
}
#[test]
fn fire_ignition_preflights_epoch_and_support_then_changes_only_same_actual_car_damage() {
    let graph = DriveGraph::default();
    let ids = CityIds::new(graph.budget(), 4).unwrap();
    let mut support = Support::default();
    support.place(&World, 20., 0., 0);
    let car = sop_core::driving::Car::from_profile(
        vehicle::profile(FourWheelClass::Van, None).unwrap(),
        20.,
        0.,
        0.,
    )
    .unwrap();
    let v = CityVehicle::from_restored_four_wheel(graph.budget(), &ids, car, support, "#112233")
        .unwrap();
    let key = Key::City(v.id());
    let mut motion = NativeMotion::with_graph(crate::native_motion::Limits {
        loose: 4,
        slots: 4,
        candidates: 8,
        pairs: 16,
        events: 32,
    }, &sop_core::network::GraphBudget::new(Default::default()))
    .unwrap();
    motion.insert_source_loose(v, &ids, &World).unwrap();
    let mut host = sop_core::play::Game::default();
    let mut effects = Effects {
        checks: 0,
        offscreen: false,
        removed: None,
    };
    let car = &motion
        .vehicle(match key {
            Key::City(id) => id,
            _ => unreachable!(),
        })
        .unwrap()
        .car;
    let before = [car.x, car.y, car.h, car.vx, car.vy];
    let bad = Ignition::new(key, car);
    assert!(commit_ignition(8, &mut host, &mut motion, None, None, &mut effects, bad).is_err());
    assert_eq!(effects.checks, 0);
    assert_eq!(
        motion
            .vehicle(match key {
                Key::City(id) => id,
                _ => unreachable!(),
            })
            .unwrap()
            .car
            .damage,
        0.
    );
    let proof = Ignition::new(
        key,
        &motion
            .vehicle(match key {
                Key::City(id) => id,
                _ => unreachable!(),
            })
            .unwrap()
            .car,
    );
    commit_ignition(7, &mut host, &mut motion, None, None, &mut effects, proof).unwrap();
    let actual = motion
        .vehicle(match key {
            Key::City(id) => id,
            _ => unreachable!(),
        })
        .unwrap();
    assert_eq!(actual.car.damage, 95.);
    assert_eq!(
        before,
        [
            actual.car.x,
            actual.car.y,
            actual.car.h,
            actual.car.vx,
            actual.car.vy
        ]
    );
    assert_eq!(effects.checks, 1);
    assert!(ids.is_live(actual.id()));
    let wrong = Ignition::new(key, &actual.car);
    motion.vehicle_mut(actual.id()).unwrap().car.damage = 94.;
    assert!(commit_ignition(7, &mut host, &mut motion, None, None, &mut effects, wrong).is_err());
    assert_eq!(effects.checks, 1);
}

#[test]
fn fire_cleanup_preserves_existing_and_visible_cars_then_transfers_only_one_made_offscreen_lease() {
    let graph = DriveGraph::default();
    let ids = CityIds::new(graph.budget(), 4).unwrap();
    let mut support = Support::default();
    support.place(&World, 20., 0., 0);
    let car = sop_core::driving::Car::from_profile(
        vehicle::profile(FourWheelClass::Van, None).unwrap(),
        20.,
        0.,
        0.,
    )
    .unwrap();
    let v = CityVehicle::from_restored_four_wheel(graph.budget(), &ids, car, support, "#112233")
        .unwrap();
    let id = v.id();
    let key = Key::City(id);
    let mut motion = NativeMotion::with_graph(crate::native_motion::Limits {
        loose: 4,
        slots: 4,
        candidates: 8,
        pairs: 16,
        events: 32,
    }, &sop_core::network::GraphBudget::new(Default::default()))
    .unwrap();
    motion.insert_source_loose(v, &ids, &World).unwrap();
    let mut traffic = NativeTraffic::new(
        &graph,
        ids.clone(),
        crate::native_traffic::Limits {
            agents: 4,
            ..Default::default()
        },
    )
    .unwrap();
    let host = sop_core::play::Game::default();
    let mut effects = Effects {
        checks: 0,
        offscreen: true,
        removed: None,
    };
    for (made, offscreen, remove) in [
        (false, true, false),
        (true, false, false),
        (true, true, true),
    ] {
        effects.offscreen = offscreen;
        let mut target = crate::native_mission_fire::NativeMissionFire {
            run: Some(9),
            mark: Some(key),
            made,
            ..Default::default()
        };
        let mut cargo = Cargo {offer_busy:false,tram:None,parked:None,retired_parked:None,
            epoch: 7,
            ground: &World,
            budget: graph.budget(),
            queries: None,
            pictures: true,
            fetch_enabled: true,
            pending_wanted: None,
            fire: Some(&mut effects),
            retired: &[],
            pending_ignition: None,
            pending_cleanup: None,
            bodies: &host,
            traffic: &traffic,
            motion: &mut motion,
        };
        CargoLookup::fire_end(&mut cargo, &mut target, 9).unwrap();
        assert!(target.mark.is_none());
        assert_eq!(cargo.pending_cleanup.is_some(), remove);
        CargoLookup::fire_end(&mut cargo, &mut target, 9).unwrap();
        let command = cargo.pending_cleanup;
        assert!(cargo.motion.vehicle(id).is_some());
        if let Some(key) = command {
            effects.remove(7, key, &mut motion, &mut traffic).unwrap();
        }
        if remove {
            assert!(motion.vehicle(id).is_none() && traffic.retired_before_contacts(id));
            assert_eq!(effects.removed.as_ref().unwrap().id(), id);
            assert!(ids.is_live(id));
        } else {
            assert!(motion.vehicle(id).is_some() && effects.removed.is_none());
        }
    }
    drop(effects);
    assert!(!ids.is_live(id));
}
