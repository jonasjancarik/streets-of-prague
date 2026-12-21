//! One R2 frame's real count-only capacity. No speculative CityId, constructor,
//! Look, RNG or animation is issued. Actual admission consumes the credit.
use super::*;
#[path = "../native_rider_capacity.rs"]
#[allow(
    clippy::duplicate_mod,
    reason = "Identical pure record layout is also compiled by the standalone physics carrier; no second state/owner is constructed"
)]
mod capacity;
pub(super) use capacity::Reservation;
pub(crate) use capacity::{Request, Token};
#[derive(Clone, Copy)]
pub(crate) enum ActualReadiness {
    Ready,
    Support([[f64; 2]; 2]),
    Picture,
}
pub(crate) fn mounted_requests<'a>(
    vehicles: impl Iterator<Item = (CityActorId, &'a Car)>,
    owned: Option<CityActorId>,
) -> impl Iterator<Item = Request> {
    vehicles.filter_map(move |(id, car)| {
        if Some(id) == owned {
            return None;
        }
        Some(Request {
            id,
            rider: car.cycle_rider()?,
            region: [[car.x, car.y]; 2],
            bag: car.courier.is_some(),
        })
    })
}

impl NativeCrowd {
    /// Finish readiness, not birth, of an already-drawn ambient constructor.
    /// Its ambient vacancy remains charged by spare_ejections. The original
    /// tick_city phase restores/admit it after Game and before Traffic.
    pub(crate) fn prepare_r2_pending(
        &mut self,
        world: &impl Ground,
        ready: &mut dyn FnMut(&Person) -> bool,
    ) -> Result<(), NetworkError> {
        if self.ambient_pending.is_none()
            && self.pending_mission.is_none()
            && self.waiting_spawn.is_none()
            && !self.driver_reserved
            && let Some(p) = self.core.pending()
            && support(world, p)?.is_some()
            && ready(p)
        {
            self.ambient_pending = self.core.park_pending()?;
        }
        Ok(())
    }
    pub(crate) fn reserve_r2_ejections(
        &mut self,
        stamp: (u64, u64),
        graph: &WalkGraph,
        world: &impl Ground,
        requests: &[Option<Request>],
        support: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
    ) -> Result<(Token, crowd::SpawnRegionReceipt), NetworkError> {
        let n = requests.iter().flatten().count();
        if stamp.0 == 0
            || stamp.1 == 0
            || n == 0
            || self.riders.is_some()
            || n>1024
            || self.source_population.is_none() && n > self.spare_ejections()
        {
            return Err(NetworkError::Limit("R2 rider actual capacity"));
        }
        self.core.preflight_spawn_at(graph, &self.ids)?;
        for r in requests.iter().flatten() {
            if requests.iter().flatten().filter(|q| q.id == r.id).count() != 1
                || r.rider.look.hex.iter().any(|&v| v > 0xffffff) || !r.region.iter().flatten().all(|v|v.is_finite()) || (0..2).any(|a|r.region[0][a]>r.region[1][a])
            {
                return Err(NetworkError::Invalid("R2 rider request identity"));
            }
        }
        // Capacity is reserved before the sole solve. Geometry is prepared at
        // the actual Source ejection callback, using its retained chosen birth.
        let _ = (world, support);
        let prepared = crowd::SpawnRegionReceipt::default();
        let people=if self.source_population.is_some(){n.min(self.core.source_vacancies())}else{n};
        let capacity = self.ids.reserve_capacity(people)?;
        self.rider_requests.clear();self.rider_requests.extend_from_slice(requests);
        self.riders = Some(Reservation {
            stamp,
            capacity,
        });
        Ok((
            Token {
                owner: std::sync::Arc::downgrade(&self.mission_owner),
                stamp,
            },
            prepared,
        ))
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual linear event, providers and one retained Source birth"
    )]
    pub(crate) fn prepare_actual_r2_ejection(
        &mut self,
        t: &Token,
        id: CityActorId,
        world: &impl Ground,
        car: &Car,
        velocity: [f64; 2],
        hurt: u8,
        prepared: &mut Option<ejection::PreparedThrow>,
        input: &mut EjectionInput<'_>,
        support_ready: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
    ) -> Result<ActualReadiness, ejection::Error> {
        self.preflight_r2_ejection(t, id, car, input.graph)
            .map_err(ejection::Error::Crowd)?;
        let env = NativeEnvironment {
            ground: world,
            traffic: None,
            velocities: None,
            foreground: None,
        };
        let mut height = |x, y| {
            if world.ready(x, y) {
                let h = world.height(x, y);
                if h.is_finite() {
                    Ok(h)
                } else {
                    Err(bags::Error::Invalid)
                }
            } else {
                Err(bags::Error::Unready)
            }
        };
        let mut c = ejection::Context {
            graph: input.graph,
            env: &env,
            ids: &self.ids,
            crowd: &mut self.core,
            bags: input.bags,
            wardrobe: input.wardrobe,
            random: input.random,
            ready: input.ready,
            height: &mut height,
        };
        if prepared.is_none() {
            let off=car.dimensions().width/2.+0.5;
            let bounds=[[car.x-off,car.y-off],[car.x+off,car.y+off]];
            if !support_ready(bounds){return Ok(ActualReadiness::Support(bounds));}
            *prepared = Some(ejection::ThrowRider::prepare_actual(
                car, velocity, hurt, &mut c,
            )?);
        }
        let pending = prepared.as_mut().unwrap();
        if !pending.matches(car, velocity, hurt) {
            return Err(ejection::Error::Invalid);
        }
        if let crowd::SpawnProgress::Support(bounds) = pending.advance(&mut c, support_ready)? {
            return Ok(ActualReadiness::Support(bounds));
        }
        let p = c.crowd.pending().ok_or(ejection::Error::Invalid)?;
        if support(world, p).map_err(ejection::Error::Crowd)?.is_none() {
            return Ok(ActualReadiness::Support([
                [p.x - 8., p.y - 8.],
                [p.x + 8., p.y + 8.],
            ]));
        }
        if !(c.ready)(p) {
            return Ok(ActualReadiness::Picture);
        }
        Ok(ActualReadiness::Ready)
    }
    pub(crate) fn cancel_actual_r2_ejection(
        &mut self,
        prepared: ejection::PreparedThrow,
    ) -> Result<(), ejection::Error> {
        prepared.cancel(&mut self.core)
    }
    fn check_r2_token(&self, t: &Token) -> Result<(), NetworkError> {
        if !t
            .owner
            .ptr_eq(&std::sync::Arc::downgrade(&self.mission_owner))
            || self.riders.as_ref().is_none_or(|r| r.stamp != t.stamp)
        {
            return Err(NetworkError::Invalid("foreign/stale R2 rider reservation"));
        }
        Ok(())
    }
    pub(crate) fn preflight_r2_ejection(
        &self,
        t: &Token,
        id: CityActorId,
        car: &Car,
        graph: &WalkGraph,
    ) -> Result<(), NetworkError> {
        self.check_r2_token(t)?;
        let r = self.riders.as_ref().unwrap();
        let request = self
            .rider_requests
            .iter()
            .flatten()
            .find(|r| r.id == id)
            .ok_or(NetworkError::Invalid("R2 rider full ID"))?;
        let look = car
            .cycle_rider()
            .ok_or(NetworkError::Invalid("R2 rider absent"))?;
        if look.look != request.rider.look || car.courier.is_some() != request.bag {
            return Err(NetworkError::Invalid("R2 rider actual appearance/bag"));
        }
        if r.capacity.remaining() == 0 && !self.core.source_reuses() {
            return Err(NetworkError::Limit("R2 rider consumed capacity"));
        }
        if self.core.pending().is_none() {
            self.core
                .preflight_spawn_at_with_capacity(graph, &self.ids, &r.capacity)
        } else {
            Ok(())
        }
    }
    pub(crate) fn release_r2_ejections(&mut self, t: Token) -> Result<(), NetworkError> {
        self.check_r2_token(&t)?;
        self.riders.take();self.rider_requests.clear();
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Exact token/full ID plus the existing Source ejection inputs; no copied owner"
    )]
    pub(crate) fn throw_r2_rider(
        &mut self,
        t: &Token,
        id: CityActorId,
        world: &impl Ground,
        car: &mut Car,
        velocity: [f64; 2],
        hurt: u8,
        input: &mut EjectionInput<'_>,
        prepared: Option<&ejection::PreparedThrow>,
    ) -> Result<Option<ejection::Ejected>, ejection::Error> {
        self.preflight_r2_ejection(t, id, car, input.graph)
            .map_err(ejection::Error::Crowd)?;
        let env = NativeEnvironment {
            ground: world,
            traffic: None,
            velocities: None,
            foreground: None,
        };
        let mut height = |x, y| {
            if !world.ready(x, y) {
                return Err(bags::Error::Unready);
            }
            let h = world.height(x, y);
            if h.is_finite() {
                Ok(h)
            } else {
                Err(bags::Error::Invalid)
            }
        };
        let mut context = ejection::Context {
            graph: input.graph,
            env: &env,
            ids: &self.ids,
            crowd: &mut self.core,
            bags: input.bags,
            wardrobe: input.wardrobe,
            random: input.random,
            ready: input.ready,
            height: &mut height,
        };
        let r = self.riders.as_mut().unwrap();
        let result = if let Some(prepared) = prepared {
            input
                .owner
                .run_prepared(car, &mut context, &mut r.capacity, prepared)
        } else {
            input
                .owner
                .run_with_capacity(car, velocity, hurt, &mut context, &mut r.capacity)
        };
        if let Ok(Some(out)) = result {
            let request = self
                .rider_requests
                .iter_mut()
                .find(|r| r.is_some_and(|r| r.id == id))
                .unwrap();
            *request = None;
            self.index_ejected_person(out.person)?;
        }
        if result.is_err() && input.owner.fault().is_some() {
            self.fault = Some(NetworkError::Invalid("R2 rider source execution failed"));
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{
        network::{GraphBudget, GraphLimits},
        two_wheel::Kind,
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
    #[test]
    fn distant_wilsonova_rider_has_exact_credit_before_contacts() {
        let fixture: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json")).unwrap();
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 128).unwrap();
        let mut graph = WalkGraph::with_budget(budget);
        let _batch = graph.add_batch(
            serde_json::from_value(fixture["cases"][0]["definition"]["edges"].clone()).unwrap(),
        ).unwrap();
        let mut crowd = NativeCrowd::new_with_capacity(&graph, ids.clone(), 1, 8).unwrap();
        let leases: Vec<_> = (0..86).map(|_| ids.allocate().unwrap()).collect();
        let id = leases[85].id();
        assert_eq!((id.slot(), id.generation()), (85, 1));
        let mut bike = Car::from_two_wheel(Kind::Bike, -2139.4861, 2922.2793, -3.63136).unwrap();
        bike.seat_cycle(crowd::Look::SOURCE_SELF).unwrap();
        let player = leases[0].id();
        let car = Car::new(-1984.4178, 3309.8038, 0.);
        let requests: Vec<_> = mounted_requests(
            [(player, &bike), (leases[1].id(), &car), (id, &bike)].into_iter(),
            Some(player),
        ).map(Some).collect();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].unwrap().id, id);
        let before = ids.available();
        let (token, _) = crowd.reserve_r2_ejections(
            (2, 3856), &graph, &Flat, &requests, &mut |_| panic!("no speculative ground"),
        ).unwrap();
        assert_eq!(ids.available(), before - 1);
        crowd.preflight_r2_ejection(&token, id, &bike, &graph).unwrap();
        assert!(crowd.preflight_r2_ejection(&token, player, &bike, &graph).is_err());
        crowd.release_r2_ejections(token).unwrap();
        assert_eq!(ids.available(), before);
    }

    #[test]
    fn real_count_quota_refuses_foreign_owner_and_ninth_actor_without_issuing_ids() {
        let fixture: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json"))
                .unwrap();
        let budget = GraphBudget::new(GraphLimits::default());
        let ids = CityIds::new(&budget, 32).unwrap();
        let mut graph = WalkGraph::with_budget(budget);
        let _batch = graph
            .add_batch(
                serde_json::from_value(fixture["cases"][0]["definition"]["edges"].clone()).unwrap(),
            )
            .unwrap();
        let mut a = NativeCrowd::new_with_capacity(&graph, ids.clone(), 1, 8).unwrap();
        let b = NativeCrowd::new_with_capacity(&graph, ids.clone(), 1, 8).unwrap();
        let car_lease = ids.allocate().unwrap();
        let mut car = Car::from_two_wheel(Kind::Bike, 2., 0., 0.).unwrap();
        car.seat_cycle(crowd::Look::SOURCE_SELF).unwrap();
        let request = Request {
            id: car_lease.id(),
            rider: car.cycle_rider().unwrap(),
            region: [[1., -1.], [3., 1.]],
            bag: false,
        };
        let mut requests = [None; 8];
        requests[0] = Some(request);
        let before = ids.available();
        let (token, _) = a
            .reserve_r2_ejections((7, 1), &graph, &Flat, &requests, &mut |_| true)
            .unwrap();
        assert_eq!(ids.available(), before - 1);
        assert!(
            b.preflight_r2_ejection(&token, request.id, &car, &graph)
                .is_err()
        );
        assert!(
            a.preflight_r2_ejection(&token, request.id, &car, &graph)
                .is_ok()
        );
        a.release_r2_ejections(token).unwrap();
        assert_eq!(ids.available(), before);
        let next = ids.allocate().unwrap();
        assert_eq!((next.id().slot(), next.id().generation()), (1, 1));
        // The real configured eight-person envelope retains its vacant ambient
        // slot. Eight future ejections may not manufacture a ninth person.
        requests.fill(Some(request));
        assert!(
            a.reserve_r2_ejections((7, 2), &graph, &Flat, &requests, &mut |_| panic!(
                "capacity refusal precedes queries"
            ))
            .is_err()
        );
        assert_eq!(ids.available(), before - 1);
        assert!(a.riders.is_none() && b.riders.is_none());
        let (token, _) = a
            .reserve_r2_ejections(
                (7, 3),
                &graph,
                &Flat,
                &[Some(request), None, None, None, None, None, None, None],
                &mut |_| true,
            )
            .unwrap();
        assert!(
            a.reserve_contact_mission(&graph, 7).is_err(),
            "mission/officer obligation cannot steal future rider capacity"
        );
        a.release_r2_ejections(token).unwrap();
    }
    #[test]
    fn actual_contact_requests_use_crowd_pool_beyond_seven_without_issuing_people(){
        let fixture:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json")).unwrap();
        let mut graph=WalkGraph::default();let _batch=graph.add_batch(serde_json::from_value(fixture["cases"][0]["definition"]["edges"].clone()).unwrap()).unwrap();
        let settings=crowd::population::Settings::default();let ids=CityIds::new_with_crowd_pool(graph.budget(),1024,settings.capacity()).unwrap();
        let people=ids.crowd_pool().unwrap();let mut c=NativeCrowd::new_source(&graph,ids.clone(),MAX_CIVILIANS,settings).unwrap();
        let leases:Vec<_>=(0..13).map(|_|ids.allocate().unwrap()).collect();
        let mut car=Car::from_two_wheel(sop_core::two_wheel::Kind::Bike,0.,0.,0.).unwrap();car.seat_cycle(crowd::Look::SOURCE_SELF).unwrap();
        let requests:Vec<_>=leases.iter().map(|l|Some(Request{id:l.id(),rider:car.cycle_rider().unwrap(),region:[[0.;2];2],bag:false})).collect();
        let primary=ids.available();let free=people.available();
        let (token,_)=c.reserve_r2_ejections((9,1),&graph,&Flat,&requests,&mut |_|panic!("no speculative Source place query")).unwrap();
        assert_eq!(people.available(),free-13);assert_eq!(ids.available(),primary);assert!(c.core.people().is_empty());
        c.preflight_r2_ejection(&token,leases[12].id(),&car,&graph).unwrap();c.release_r2_ejections(token).unwrap();
        assert_eq!(people.available(),free);assert_eq!(ids.available(),primary);
    }
    #[test]
    fn same_prefix_reused_civilian_cannot_consume_the_solved_old_pose(){
        let fixture:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json")).unwrap();
        let mut graph=WalkGraph::default();let _batch=graph.add_batch(serde_json::from_value(fixture["cases"][0]["definition"]["edges"].clone()).unwrap()).unwrap();
        let ids=CityIds::new(graph.budget(),8).unwrap();let mut c=NativeCrowd::new_with_capacity(&graph,ids.clone(),1,8).unwrap();
        c.core.set_source_room(1).unwrap();let p=graph.edges()[0].path().at(2.);
        c.prepare_first(&graph,&Flat,[p.x,p.y],Wardrobe::default(),&mut||0.4).unwrap();let id=c.admit(&Flat,&mut |_|true).unwrap().unwrap();
        let mut keys=[None;CONTACT_QUERIES];keys[0]=Some(id);let mut revisions=[Default::default();CONTACT_QUERIES];revisions[0]=c.contact_revision(id).unwrap();
        c.rigid_contacts.begin_with_revisions((9,1),keys,revisions).unwrap();
        let env=NativeEnvironment{ground:&Flat,traffic:None,velocities:None,foreground:None};
        c.core.prepare_spawn_at(&graph,&env,[p.x+1.,p.y],None,Wardrobe::default(),&mut||0.4).unwrap();assert_eq!(c.core.admit(&ids,&mut |_|true).unwrap(),Some(id));
        let revision=c.contact_revision(id);assert_eq!(c.rigid_contacts.consume_with_revision((9,1),id,revision).unwrap(),rigid_contacts::Outcome::ReusedBeforeEffects);
        assert!(c.rigid_contacts.consume_with_revision((9,1),id,revision).is_err());assert_eq!(c.core.people().len(),1);
    }

}
