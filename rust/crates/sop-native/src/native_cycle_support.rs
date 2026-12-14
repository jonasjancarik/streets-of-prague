//! One exact late contact support witness. No birth, movement or world pin.
use super::*;
use sop_core::{play::native_car, presentation};
#[derive(Clone, Copy, PartialEq)]
struct Body {
    key: Key,
    pose: [f64; 6],
    dimensions: [f64; 3],
    level: Option<i32>,
}
#[derive(Clone, Copy)]
pub(super) struct Hold {
    scope: (u64, u64),
    bodies: [Option<Body>; 2],
    pub(super) region: [[f64; 2]; 2],
}
impl Hold {
    pub(super) fn scope(&self) -> (u64, u64) {
        self.scope
    }
    pub(super) fn status(&self) -> serde_json::Value {
        serde_json::json!({"scope":self.scope,"bodies":self.bodies.iter().flatten().map(|b|serde_json::json!({"key":format!("{:?}",b.key),"pose":b.pose,"dimensions":b.dimensions,"level":b.level})).collect::<Vec<_>>()})
    }
}
impl NativeCycleContacts {
    pub(super) fn prepare_contact_support(
        &mut self,
        world: &impl Ground,
        bodies: &[(Key, native_motion::Body<'_>)],
    ) -> Result<(), native_motion::Error> {
        use native_motion::Error as E;
        let scope = self.contact_scope.ok_or(E::Unready)?;
        if !self.source_open
            || self.actual.as_ref().is_some_and(|a| a.stamp != scope)
            || bodies.is_empty()
            || bodies.len() > 2
        {
            return Err(E::Sequence);
        }
        let mut records = [None; 2];
        let mut region = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
        let mut ready = true;
        for (i, &(key, body)) in bodies.iter().enumerate() {
            if bodies[..i].iter().any(|&(old, _)| old == key) {
                return Err(E::Provider);
            }
            let car = body.car;
            let d = car.dimensions();
            let bounds = native_car::readiness_region(car, 0.05).map_err(E::Motion)?;
            if let Some(stamp) = car.external_motion
                && (stamp.owner, stamp.sequence) != scope
            {
                return Err(E::Sequence);
            }
            records[i] = Some(Body {
                key,
                pose: [car.x, car.y, car.h, car.vx, car.vy, car.w],
                dimensions: [d.length, d.width, d.height],
                level: body.support.level,
            });
            for axis in 0..2 {
                region[0][axis] = region[0][axis].min(bounds[0][axis]);
                region[1][axis] = region[1][axis].max(bounds[1][axis]);
            }
            if !native_car::ready(car, world, 0.05) {
                ready = false;
                continue;
            }
            match presentation::car_transform(car, body.support, world) {
                Ok(_) => {}
                Err(presentation::ExtractError::Unready) => ready = false,
                Err(_) => return Err(E::MissingBody),
            }
        }
        if self.contact_support.as_ref().is_some_and(|old| {
            old.scope != scope
                || old
                    .bodies
                    .iter()
                    .flatten()
                    .any(|body| !records.contains(&Some(*body)))
        }) {
            return Err(E::Sequence);
        }
        if !ready {
            self.contact_support = Some(Hold {
                scope,
                bodies: records,
                region,
            });
            return Err(E::Held);
        }
        self.contact_support = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    // Captured canonical SUV/tram circles and real lease keys isolate the held
    // protocol on analytic NativeKnown support. Terrain/device acceptance stays
    // with the existing ordinary-control line9 scenario; no geometry is waived.
    use super::*;
    use native_motion::{Candidates, StandingCircles, StandingTrafficAccess, TrafficAccess};
    use sop_core::{
        city_identity::CityIds,
        network::GraphBudget,
        play::Game,
        support::Support,
        traffic::CityVehicle,
        vehicle::{FourWheelClass, profile},
    };
    use std::{cell::Cell, sync::Arc};
    struct Pages(Cell<bool>);
    impl Ground for Pages {
        fn ready(&self, x: f64, y: f64) -> bool {
            let ij = (
                ((x + 17313.84) / 250.).floor() as i32,
                ((y + 13069.33) / 250.).floor() as i32,
            );
            matches!(ij, (51, 61) | (52, 61) | (52, 62)) || (self.0.get() && ij == (51, 62))
        }
        fn height(&self, _: f64, _: f64) -> f64 {
            14.18417914894963
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    struct Candidate(Key);
    impl TrafficAccess for Candidate {
        fn candidates(
            &self,
            _: [f64; 2],
            _: f64,
            out: &mut Candidates,
        ) -> Result<(), native_motion::Error> {
            out.push(self.0)
        }
        fn vehicle(&self, _: sop_core::city_identity::CityActorId) -> Option<&CityVehicle> {
            None
        }
        fn vehicle_mut(
            &mut self,
            _: sop_core::city_identity::CityActorId,
        ) -> Option<&mut CityVehicle> {
            None
        }
        fn take_for_shunt(
            &mut self,
            _: sop_core::city_identity::CityActorId,
        ) -> Option<CityVehicle> {
            None
        }
    }
    impl StandingTrafficAccess for Candidate {
        fn traffic_actors(&self, _: &mut Candidates) -> Result<(), native_motion::Error> {
            Ok(())
        }
        fn resting_circles(
            &self,
            _: [f64; 2],
            _: f64,
            _: &mut StandingCircles,
        ) -> Result<(), native_motion::Error> {
            Ok(())
        }
    }
    struct Sealed;
    impl native_motion::trams::RigidContacts for Sealed {
        fn stamp(&self) -> Result<(u64, u64), native_motion::Error> {
            Ok((2, 10669))
        }
        fn covers(&self, _: u32, _: &native_motion::trams::TramBody) -> bool {
            false
        }
        fn contact(
            &self,
            _: u32,
            _: sop_core::trams::TramId,
            _: Key,
        ) -> Option<sop_core::driving::body_contact::Contact> {
            None
        }
    }
    #[test]
    fn captured_held_suv_tram_support_resumes_zero_rider_scope_once() {
        use crate::native_motion_bridge::cycles::{Inputs, NativeCycleContacts};
        let graph = WalkGraph::default();
        let budget: GraphBudget = graph.budget().clone();
        let ids = CityIds::new(&budget, 128).unwrap();
        let mut leases = (0..84).map(|_| ids.allocate().unwrap()).collect::<Vec<_>>();
        drop(leases.pop());
        let mut car = Car::from_profile(
            profile(FourWheelClass::Suv, Some("Sakura|Tano|2.5 Hybrid")).unwrap(),
            -4379.95633235669,
            2557.6013584830016,
            5.321255480285838,
        )
        .unwrap();
        car.physical = None;
        let mut support = Support::default();
        support.height = Some(14.18417914894963);
        support.level = Some(0);
        let mut vehicle =
            CityVehicle::from_restored_four_wheel(&budget, &ids, car, support, "#efddbd").unwrap();
        let id = vehicle.id();
        assert_eq!((id.slot(), id.generation()), (83, 2));
        vehicle.car.vx = -1.094353706665543;
        vehicle.car.vy = -0.8432636546579608;
        let world = Pages(Cell::new(true));
        let pose = presentation::car_transform(&vehicle.car, &vehicle.support, &world).unwrap();
        let mut motion = native_motion::NativeMotion::with_graph(Default::default(), &sop_core::network::GraphBudget::new(Default::default())).unwrap();
        motion.prepare_rigid_trams(&budget).unwrap();
        let slot = motion.reserve_city_control_slot(id).unwrap();
        motion
            .return_controlled(slot.attach_with_state(
                vehicle,
                native_motion::ReturnMotionState {
                    transform: Some(pose),
                    ..Default::default()
                },
            ))
            .unwrap();
        world.0.set(false);
        assert!(
            motion
                .advance_loose_guarded(&world, 1. / 60., false)
                .unwrap()
        );
        assert!(motion.loose()[0].held());
        let key = Key::City(id);
        let mut access = Candidate(key);
        let mut game = Game::default();
        game.driving = false;
        motion
            .collide_owned_without_cycles(&mut game, &mut access, &world)
            .unwrap();
        motion
            .collide_standing_owned_without_cycles(&mut game, &mut access, &world)
            .unwrap();
        let source_parts = [
            [-4377.7325963918465, 2582.8892815715794, -1.5775185250288846],
            [-4377.772589692344, 2572.439483472583, -1.5688746972738605],
            [-4377.734860657985, 2561.989597498296, -1.5663353898430958],
        ];
        let parts = source_parts.map(|[x, y, angle]| sop_core::trams::Part { x, y, angle });
        let circles = std::array::from_fn(|i| {
            let p = parts[i / 7];
            let d = [-3.85, -2.57, -1.28, 0., 1.28, 2.57, 3.85][i % 7];
            [p.x + p.angle.cos() * d, p.y + p.angle.sin() * d]
        });
        let scope = Arc::new(());
        let tid = sop_core::trams::TramId(401); // Captured Source full64 ID, not a city lease.
        let mut shove = [None; 64];
        shove[0] = Some(sop_core::traffic::CarKey(id.encoded()));
        let bodies = [native_motion::trams::TramBody {
            key: native_motion::trams::TramKey::new(scope.clone(), 2, tid),
            point: [parts[1].x, parts[1].y],
            velocity: [parts[1].angle.cos() * 1.5, parts[1].angle.sin() * 1.5],
            height: Some(14.18417914894963),
            circles,
            parts,
            heights: [Some(14.18417914894963); 3],
            shove,
            shove_count: 1,
        }];
        let frame =
            native_motion::trams::Frame::new(&scope, 2, 10669, &bodies, None).with_rigid(&Sealed);
        let mut contacts = NativeCycleContacts::new(&budget).unwrap();
        let mut crowd = NativeCrowd::new(&graph, ids.clone(), 1).unwrap();
        let available = ids.available();
        let mut random = || panic!("contact support cannot draw Source RNG");
        let mut ready = |_: &Person| true;
        let mut input = Inputs {
            crash: None,
            crowd: &mut crowd,
            graph: &graph,
            wardrobe: Wardrobe::default(),
            random: &mut random,
            ready: &mut ready,
        };
        let before = [
            motion.vehicle(id).unwrap().car.x,
            motion.vehicle(id).unwrap().car.y,
        ];
        {
            let mut step = contacts
                .begin_step(1, 1. / 60., [-4355., 2317.], &world, &mut input)
                .unwrap();
            assert_eq!(
                motion.collide_trams(&mut game, &mut access, &world, &mut step, frame),
                Err(native_motion::Error::Held)
            );
        }
        assert_eq!(contacts.held_scope(), Some((2, 10669)));
        assert!(contacts.actual.is_none() && contacts.external.is_none());
        assert_eq!(
            contacts.support_region(),
            Some([
                [before[0] - 8., before[1] - 8.],
                [before[0] + 8., before[1] + 8.]
            ])
        );
        for _ in 0..3 {
            let mut step = contacts.resume_step(1, &world, &mut input).unwrap();
            assert_eq!(
                motion.collide_trams(&mut game, &mut access, &world, &mut step, frame),
                Err(native_motion::Error::Held)
            );
        }
        assert!(motion.tram_events().is_empty());
        assert_eq!(ids.available(), available);
        assert_eq!(
            [
                motion.vehicle(id).unwrap().car.x,
                motion.vehicle(id).unwrap().car.y
            ],
            before
        );
        let body = native_motion::Body {
            car: &motion.vehicle(id).unwrap().car,
            support: &motion.vehicle(id).unwrap().support,
            held: true,
            transform: Some(pose),
        };
        assert_eq!(
            contacts.prepare_contact_support(&world, &[(Key::City(leases[0].id()), body)]),
            Err(native_motion::Error::Sequence)
        );
        world.0.set(true);
        {
            let mut step = contacts.resume_step(1, &world, &mut input).unwrap();
            motion
                .collide_trams(&mut game, &mut access, &world, &mut step, frame)
                .unwrap();
        }
        assert!(!motion.loose()[0].held());
        assert_eq!(motion.tram_events().len(), 1);
        assert!(!motion.frame_pending());
        assert_eq!(contacts.held_scope(), None);
        assert_eq!(ids.available(), available);
        assert_eq!(contacts.stamp, Some(1));
        assert_eq!(game.elapsed, 0.);
        let after = [
            motion.vehicle(id).unwrap().car.x,
            motion.vehicle(id).unwrap().car.y,
        ];
        assert_ne!(after, before);
        {
            let mut step = contacts
                .begin_step(2, 1. / 60., [-4355., 2317.], &world, &mut input)
                .unwrap();
            assert_eq!(
                motion.collide_trams(&mut game, &mut access, &world, &mut step, frame),
                Err(native_motion::Error::Sequence)
            );
        }
        assert_eq!(motion.tram_events().len(), 1);
        assert_eq!(
            [
                motion.vehicle(id).unwrap().car.x,
                motion.vehicle(id).unwrap().car.y
            ],
            after
        );
        contacts.cancel_external(&mut crowd).unwrap();
        assert!(contacts.contact_support.is_none() && contacts.contact_scope.is_none());
        eprintln!(
            "captured SUV83:g2/tram401: actual guard hold, 8m required region, zero-rider sealed scope, 3 unchanged retries, no RNG/birth/ID/clock replay, one contact then duplicate Sequence; holdRecord{}B actualOwner{}B",
            std::mem::size_of::<Option<Hold>>(),
            NativeCycleContacts::actual_record_bytes()
        );
    }
}
