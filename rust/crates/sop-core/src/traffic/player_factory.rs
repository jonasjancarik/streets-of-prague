//! Cold player-owned cabin admission. Generic detach never proves vacancy;
//! the separate completed source contact-release path is the only traffic proof.
use super::*;
use crate::vehicle::{self, BodyStyle};

impl CityVehicle {
    /// Exact first owned Taxi profile; source TYPES.taxi forces this paint even
    /// when a saved/requested colour differs. Other Taxi variants remain gated.
    pub const PLAYER_TAXI_NAME: &'static str = "Schade|Avanta|1.5 T";
    pub const PLAYER_TAXI_PAINT: &'static str = "#e9c62f";
    /// Source-restored player or completed ordinary contact-release cabin. Proof
    /// stays private in the linear owner through entry/exit; no setter exists.
    pub fn has_empty_cabin(&self) -> bool {
        matches!(
            self.cabin,
            CabinProvenance::RestoredPlayer | CabinProvenance::SourceContactReleased
        ) && self.car.four_wheel().is_some()
    }
    /// Exact profile admission shared by live ownership and cold restore. Sedan
    /// admits every genuine default/named SourceCatalogue profile; Van None is its source base
    /// (the source has no VARIANTS.van). SUV/Estate require exact named id=suv /
    /// id=estate profiles; Coupe/Pickup require their actual named flat6/v8. Unknown names
    /// never repair to a base profile.
    pub fn supported_player_four_wheel(car: &Car) -> bool {
        let Some(c) = car.four_wheel() else {
            return false;
        };
        if car.burnt == Some(true)
            || c.body_style != BodyStyle::Default
            || !match c.class {
                FourWheelClass::Sedan | FourWheelClass::Hatch => true,
                FourWheelClass::Van => c.variant.is_none(),
                FourWheelClass::Suv => c.variant.as_ref().is_some_and(|v| v.id == "suv"),
                FourWheelClass::Estate => c.variant.as_ref().is_some_and(|v| v.id == "estate"),
                FourWheelClass::Coupe => c.variant.as_ref().is_some_and(|v| v.id == "flat6"),
                FourWheelClass::Pickup => c.variant.as_ref().is_some_and(|v| v.id == "v8"),
                FourWheelClass::Taxi => c
                    .variant
                    .as_ref()
                    .is_some_and(|v| v.id == "taxi" && v.name == Self::PLAYER_TAXI_NAME),
                _ => false,
            }
        {
            return false;
        }
        vehicle::matches_car(car)
    }
    pub fn validate_restored_four_wheel(
        car: &Car,
        support: &Support,
        paint: &str,
    ) -> Result<(), NetworkError> {
        if !(Self::supported_player_four_wheel(car)||Self::supported_bus_body(car)||Self::supported_ambulance_body(car)||Self::supported_fire_body(car))
            || crate::driving::body_contact::validate(car).is_err()
            || car.physical.is_some()
            || car.tree_escape.is_some()
            || car.rollover().is_some()
            || car.bridge().is_none_or(|b| !b.is_default())
            || car.door.is_some()
            || car.braking
            || car.steer != 0.
            || car.lean() != 0.
            || car.travel.into_iter().any(|v| v != 0.)
            || car.rider.is_some()
            || car.rider_seed.is_some()
            || car.courier.is_some()
            || car
                .damage_state()
                // Canonical service cabins retain validated Source saved dents.
                // Their private released-crew owner remains the vacancy proof.
                .is_none_or(|d| d.ram() || (!d.blows().is_empty()
                    && !car.four_wheel().is_some_and(|c|c.class==FourWheelClass::Hatch)
                    && !Self::supported_bus_body(car)
                    && !Self::supported_ambulance_body(car)
                    && !Self::supported_fire_body(car)))
            || [
                car.vx,
                car.vy,
                car.w,
                car.spin,
                car.skid_front,
                car.skid_back,
                car.roll,
                car.pitch,
            ]
            .into_iter()
            .any(|v| v != 0.)
            || support.height.is_some_and(|h| !h.is_finite())
            || support.overboard.is_some()
        {
            return Err(NetworkError::Invalid(
                "restored player four-wheel body/support",
            ));
        }
        if paint.len() != 7
            || paint.as_bytes()[0] != b'#'
            || !paint.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
            || (car
                .four_wheel()
                .is_some_and(|c| c.class == FourWheelClass::Taxi)
                && paint != Self::PLAYER_TAXI_PAINT)
            || (Self::supported_bus_body(car)&&paint!=Self::SOURCE_BUS_PAINT)
            || (Self::supported_ambulance_body(car)&&paint!=Self::SOURCE_AMBULANCE_PAINT)
            || (Self::supported_fire_body(car)&&paint!=Self::SOURCE_FIRE_PAINT)
        {
            return Err(NetworkError::Invalid(
                "unsupported restored four-wheel paint",
            ));
        }
        Ok(())
    }
    /// Validate every descriptor/support field before allocating body budget or
    /// a fresh city lease. Source saves omit dynamics and runtime actor IDs.
    pub fn from_restored_four_wheel(
        budget: &GraphBudget,
        ids: &CityIds,
        car: Car,
        support: Support,
        paint: &str,
    ) -> Result<Self, NetworkError> {
        Self::validate_restored_four_wheel(&car, &support, paint)?;
        let allocation = budget.reserve_owned(0, 8192 + 64)?;
        let mut owned_paint = String::new();
        owned_paint
            .try_reserve_exact(paint.len())
            .map_err(|_| NetworkError::Limit("restored four-wheel paint allocation"))?;
        if owned_paint.capacity() > 64 {
            return Err(NetworkError::Limit("restored four-wheel paint capacity"));
        }
        owned_paint.push_str(paint);
        let identity = ids.allocate()?;
        Ok(Self {
            identity,
            cabin: if Self::supported_bus_body(&car){CabinProvenance::SourceBusDriverReleased}else if Self::supported_ambulance_body(&car){CabinProvenance::SourceAmbulanceCrewReleased}else{CabinProvenance::RestoredPlayer},
            car,support,paint:Cow::Owned(owned_paint),
            _allocation: allocation,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn car() -> Car {
        let profile = vehicle::profiles()
            .find(|p| {
                p.class == FourWheelClass::Sedan
                    && p.body_style == BodyStyle::Default
                    && p.variant.as_ref().is_some_and(|v| v.id == "sedan")
            })
            .unwrap();
        Car::from_profile(profile, 1., 2., 0.4).unwrap()
    }
    #[test]
    fn actual_hatch_catalogue_damage_and_vacancy_keep_one_identity(){
        let budget=GraphBudget::new(Default::default());let ids=CityIds::new(&budget,1).unwrap();let before=budget.usage().bytes;let mut count=0;
        for p in vehicle::profiles().filter(|p|p.class==FourWheelClass::Hatch){
            count+=1;let mut car=Car::from_profile(p,1.,2.,0.4).unwrap();car.knock_dent(1.,2.,12.,None).unwrap();
            assert!(CityVehicle::supported_player_four_wheel(&car));
            let shape=car.interaction_geometry.clone();let dents=*car.damage_state().unwrap();
            let v=CityVehicle::from_restored_four_wheel(&budget,&ids,car,Support::default(),"#123456").unwrap();let id=v.id();assert!(v.has_empty_cabin());
            let (mut car,support,owner)=v.into_parts();assert_eq!(*car.damage_state().unwrap(),dents);assert_eq!(car.interaction_geometry.doors,shape.doors);
            let spec=car.four_wheel().unwrap().physical_spec;car.interaction_geometry.doors[0].front+=0.01;assert!(!CityVehicle::supported_player_four_wheel(&car));car.interaction_geometry=shape;assert_eq!(car.four_wheel().unwrap().physical_spec,spec);
            let v=owner.join(car,support);assert_eq!(v.id(),id);drop(v);assert_eq!(ids.available(),1);assert_eq!(budget.usage().bytes,before);
        }assert_eq!(count,14);
    }
    #[test]
    fn restored_sedan_vacancy_and_exact_profile_follow_one_lease() {
        let budget = GraphBudget::new(Default::default());
        let ids = CityIds::new(&budget, 1).unwrap();
        let before = budget.usage().bytes;
        let mut car = car();
        car.damage = 0.25;
        let exact = car.four_wheel().unwrap().variant.clone();
        let vehicle = CityVehicle::from_restored_four_wheel(
            &budget,
            &ids,
            car,
            Support::default(),
            "#abC012",
        )
        .unwrap();
        let id = vehicle.id();
        assert!(vehicle.has_empty_cabin());
        assert_eq!(ids.available(), 0);
        let (car, support, owner) = vehicle.into_parts();
        assert_eq!(car.four_wheel().unwrap().variant, exact);
        let joined = owner.join(car, support);
        assert_eq!(joined.id(), id);
        assert!(joined.has_empty_cabin());
        assert_eq!(joined.car.damage, 0.25);
        assert_eq!(joined.paint(), "#abC012");
        drop(joined);
        assert_eq!(ids.available(), 1);
        assert_eq!(budget.usage().bytes, before);
    }
    #[test]
    fn damaged_service_restore_retains_dents_and_one_vacant_lease() {
        for (class, paint) in [(FourWheelClass::Ambulance,CityVehicle::SOURCE_AMBULANCE_PAINT),
                               (FourWheelClass::Fire,CityVehicle::SOURCE_FIRE_PAINT)] {
            let budget=GraphBudget::new(Default::default());
            let ids=CityIds::new(&budget,1).unwrap();let before=budget.usage().bytes;
            let mut car=Car::from_profile(vehicle::profile(class,None).unwrap(),1.,2.,0.4).unwrap();
            car.damage=3.067213025813853;
            let dents=crate::damage::DentState::from_saved(Some(&[crate::damage::Blow{
                x:1.,y:0.,z:0.6,dx:-1.,dy:0.,dz:0.,depth:0.03,r:0.35,landed:false,
            }]),11,false).unwrap();
            car.restore_dents(dents).unwrap();
            let v=CityVehicle::from_restored_four_wheel(&budget,&ids,car,Support::default(),paint).unwrap();
            let id=v.id();assert_eq!(ids.available(),0);
            assert!(if class==FourWheelClass::Ambulance{v.empty_source_ambulance()}else{v.empty_source_fire()});
            assert_eq!(v.car.damage,3.067213025813853);assert_eq!(v.car.damage_state(),Some(&dents));
            let (car,support,owner)=v.into_parts();let v=owner.join(car,support);
            assert_eq!(v.id(),id);assert_eq!(v.car.damage_state(),Some(&dents));
            drop(v);assert_eq!(ids.available(),1);assert_eq!(budget.usage().bytes,before);
        }
    }
    #[test]
    fn genuine_base_van_profile_and_vacancy_retain_one_lease() {
        let profiles: Vec<_> = vehicle::profiles()
            .filter(|p| p.class == FourWheelClass::Van)
            .collect();
        // Actual source VARIANTS has no van entry. Do not invent a named model.
        assert_eq!(profiles.len(), 1);
        assert!(profiles[0].variant.is_none());
        assert!(vehicle::profile(FourWheelClass::Van, Some("Schade|Avanta|1.4 T")).is_none());
        let budget = GraphBudget::new(Default::default());
        let ids = CityIds::new(&budget, 1).unwrap();
        let before = budget.usage().bytes;
        let mut c = Car::from_profile(profiles.into_iter().next().unwrap(), 1., 2., 0.4).unwrap();
        c.damage = 0.25;
        let shape = c.interaction_geometry.clone();
        let v =
            CityVehicle::from_restored_four_wheel(&budget, &ids, c, Support::default(), "#aBc012")
                .unwrap();
        let id = v.id();
        assert!(v.has_empty_cabin());
        let (car, support, owner) = v.into_parts();
        assert_eq!(car.four_wheel().unwrap().class, FourWheelClass::Van);
        assert!(car.four_wheel().unwrap().variant.is_none());
        assert_eq!(car.interaction_geometry.doors, shape.doors);
        assert_eq!(car.damage, 0.25);
        let v = owner.join(car, support);
        assert_eq!(v.id(), id);
        assert!(v.has_empty_cabin());
        assert_eq!(ids.available(), 0);
        drop(v);
        assert_eq!(ids.available(), 1);
        assert_eq!(budget.usage().bytes, before);
    }
    #[test]
    fn corrupted_van_geometry_and_cold_dents_refuse_before_identity_or_budget() {
        let budget = GraphBudget::new(Default::default());
        let ids = CityIds::new(&budget, 1).unwrap();
        let before = budget.usage().bytes;
        for dent in [false, true] {
            let mut c = Car::from_profile(
                vehicle::profile(FourWheelClass::Van, None).unwrap(),
                0.,
                0.,
                0.,
            )
            .unwrap();
            if dent {
                c.restore_dents(
                    crate::damage::DentState::from_saved(
                        Some(&[crate::damage::Blow {
                            x: 1.,
                            y: 0.,
                            z: 0.6,
                            dx: -1.,
                            dy: 0.,
                            dz: 0.,
                            depth: 0.03,
                            r: 0.35,
                            landed: false,
                        }]),
                        0,
                        false,
                    )
                    .unwrap(),
                )
                .unwrap();
                assert!(
                    CityVehicle::supported_player_four_wheel(&c),
                    "live faithful save profile remains supported"
                );
            } else {
                c.interaction_geometry.doors[0].front += 0.01;
            }
            assert!(
                CityVehicle::from_restored_four_wheel(
                    &budget,
                    &ids,
                    c,
                    Support::default(),
                    "#123456"
                )
                .is_err()
            );
            assert_eq!(ids.available(), 1);
            assert_eq!(budget.usage().bytes, before);
        }
        for p in vehicle::profiles() {
            let allowed = p.body_style == BodyStyle::Default
                && match p.class {
                    FourWheelClass::Sedan | FourWheelClass::Hatch => true,
                    FourWheelClass::Van => p.variant.is_none(),
                    FourWheelClass::Suv => p.variant.as_ref().is_some_and(|v| v.id == "suv"),
                    FourWheelClass::Estate => p.variant.as_ref().is_some_and(|v| v.id == "estate"),
                    FourWheelClass::Coupe => p.variant.as_ref().is_some_and(|v| v.id == "flat6"),
                    FourWheelClass::Pickup => p.variant.as_ref().is_some_and(|v| v.id == "v8"),
                    FourWheelClass::Taxi => p
                        .variant
                        .as_ref()
                        .is_some_and(|v| v.id == "taxi" && v.name == CityVehicle::PLAYER_TAXI_NAME),
                    _ => false,
                };
            let c = Car::from_profile(p, 0., 0., 0.).unwrap();
            assert_eq!(CityVehicle::supported_player_four_wheel(&c), allowed);
        }
    }
    #[test]
    fn exact_taxi_restored_owner_requires_source_yellow_before_budget_or_identity() {
        let budget = GraphBudget::new(Default::default());
        let ids = CityIds::new(&budget, 1).unwrap();
        let before = budget.usage().bytes;
        let p =
            vehicle::profile(FourWheelClass::Taxi, Some(CityVehicle::PLAYER_TAXI_NAME)).unwrap();
        let c = Car::from_profile(p, 1., 2., 0.4).unwrap();
        assert!(CityVehicle::supported_player_four_wheel(&c));
        assert!(
            CityVehicle::from_restored_four_wheel(
                &budget,
                &ids,
                c.clone(),
                Support::default(),
                "#123456"
            )
            .is_err()
        );
        assert_eq!(ids.available(), 1);
        assert_eq!(budget.usage().bytes, before);
        let v = CityVehicle::from_restored_four_wheel(
            &budget,
            &ids,
            c,
            Support::default(),
            CityVehicle::PLAYER_TAXI_PAINT,
        )
        .unwrap();
        assert!(v.has_empty_cabin());
        let id = v.id();
        let (c, s, owner) = v.into_parts();
        let v = owner.join(c, s);
        assert_eq!(v.id(), id);
        assert_eq!(v.paint(), CityVehicle::PLAYER_TAXI_PAINT);
        assert!(v.has_empty_cabin());
        drop(v);
        assert_eq!(ids.available(), 1);
        assert_eq!(budget.usage().bytes, before);
    }
    #[test]
    fn detached_actual_traffic_sedan_never_becomes_a_vacant_cabin() {
        let f: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/traffic.json"))
                .unwrap();
        let mut graph = DriveGraph::default();
        let _batch = graph
            .add_batch(serde_json::from_value(f["raws"].clone()).unwrap())
            .unwrap();
        let ids = CityIds::new(graph.budget(), 1).unwrap();
        let mut traffic = Traffic::new(
            &graph,
            ids.clone(),
            TrafficLimits {
                agents: 1,
                ..Default::default()
            },
        )
        .unwrap();
        let sampler = SpawnSampler::new(
            &graph,
            vec![graph.edges()[0].clone()],
            SpawnKind::Explicit("sedan".into()),
        )
        .unwrap();
        let SpawnOutcome::Spawned(id) = traffic
            .spawn(
                &graph,
                &sampler,
                &mut || 0.5,
                &mut |_, _, _| true,
                &mut |_| true,
            )
            .unwrap()
        else {
            panic!("actual source Sedan spawn refused")
        };
        assert!(!traffic.agents()[0].vehicle().has_empty_cabin());
        let vehicle = traffic.detach(id).unwrap();
        assert!(!vehicle.has_empty_cabin());
        let (car, support, owner) = vehicle.into_parts();
        assert!(!owner.join(car, support).has_empty_cabin());
    }

    #[test]
    fn refused_descriptor_never_allocates_or_spends_identity() {
        let budget = GraphBudget::new(Default::default());
        let ids = CityIds::new(&budget, 1).unwrap();
        let before = budget.usage().bytes;
        for (mut c, paint) in [
            (Car::from_profile(vehicle::profile(FourWheelClass::Suv, None).unwrap(),0.,0.,0.).unwrap(), "#123456"),
            (car(), "red"),
            (car(), "#123456"),
        ] {
            if paint == "#123456" && c.four_wheel().unwrap().class == FourWheelClass::Sedan {
                c.vx = 1.
            }
            assert!(
                CityVehicle::from_restored_four_wheel(&budget, &ids, c, Support::default(), paint)
                    .is_err()
            );
            assert_eq!(ids.available(), 1);
            assert_eq!(budget.usage().bytes, before);
        }
        for p in vehicle::profiles().filter(|p| p.class == FourWheelClass::Sedan) {
            let allowed = p.body_style == BodyStyle::Default;
            let c = Car::from_profile(p, 0., 0., 0.).unwrap();
            assert_eq!(
                CityVehicle::validate_restored_four_wheel(&c, &Support::default(), "#123456")
                    .is_ok(),
                allowed
            );
        }
    }
}
