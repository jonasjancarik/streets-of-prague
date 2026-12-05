//! Only the actual missions.ts Object.assign intents. Existing Crowd.update is
//! the sole Flee movement/collision/animation owner.
use super::*;
/// A constructed source person, not a second actor or a reroll request. The
/// non-Clone receipt can return ONLY to the Crowd that executed its constructor.
pub struct ParkedPerson {
    owner: Arc<std::sync::atomic::AtomicBool>,
    person: Option<Person>,
    request: Option<ejection::SpawnAt>,
    reuse: Option<(CityActorId,PoseRevision)>,
    _allocation: OwnedAllocation,
}

impl ParkedPerson {
    pub fn person(&self) -> &Person {
        self.person.as_ref().expect("owned parked person")
    }
}
impl Drop for ParkedPerson {
    fn drop(&mut self) {
        self.owner
            .store(false, std::sync::atomic::Ordering::Release)
    }
}
impl Crowd {
    /// Source handParcel.tick holds the exact contact EVERY tick, including
    /// sub-three-metre drift. Unlike pickUp.wait this always restores x/y.
    /// Existing Crowd.update owns the following Flee movement and animation.
    pub fn source_hand_parcel_hold(
        &mut self,
        id: CityActorId,
        point: [f64; 2],
        me: [f64; 2],
    ) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if !point
            .into_iter()
            .chain(me)
            .all(|v| v.is_finite() && v.abs() < 1e8)
        {
            return Err(Error::Invalid("source handParcel points"));
        }
        let p = &mut self
            .people
            .iter_mut()
            .find(|p| p.id() == id)
            .ok_or(Error::Invalid("source handParcel actor"))?
            .data;
        if p.state == State::Down {
            return Err(Error::Invalid("holding down handParcel actor"));
        }
        [p.x, p.y] = point;
        p.state = State::Flee;
        p.time = 1.;
        p.vx = 0.;
        p.vy = 0.;
        p.heading = (me[1] - p.y).atan2(me[0] - p.x);
        Ok(())
    }
    /// Frees the shared constructor staging slot for protected ejections while
    /// retaining this exact pending person/request elsewhere under native caps.
    pub fn park_pending(&mut self) -> Result<Option<ParkedPerson>, Error> {
        if self.pending.is_none() {
            return Ok(None);
        }
        let allocation = self
            .graph_budget
            .reserve_owned(0, std::mem::size_of::<ParkedPerson>() + 64)?;
        if self
            .pending_owner
            .compare_exchange(
                false,
                true,
                std::sync::atomic::Ordering::AcqRel,
                std::sync::atomic::Ordering::Acquire,
            )
            .is_err()
        {
            return Err(Error::Limit("one parked person per Crowd"));
        }
        Ok(Some(ParkedPerson {
            owner: self.pending_owner.clone(),
            person: self.pending.take(),
            request: self.pending_spawn.take(),
            reuse: self.pending_reuse.take(),
            _allocation: allocation,
        }))
    }
    /// Unconsumed cycle E only: discard this same issuer's LAST unpublished
    /// callback constructor. No actor, session RNG or prior callback is rewound.
    /// A later constructor or busy staging slot refuses without taking the receipt.
    pub fn discard_unpublished_parked(&mut self,parked:&mut Option<ParkedPerson>)->Result<(),Error>{
        let p=parked.as_ref().ok_or(Error::Invalid("missing unconsumed parked constructor"))?;
        if !Arc::ptr_eq(&p.owner,&self.pending_owner)||!p.owner.load(std::sync::atomic::Ordering::Acquire)||self.pending.is_some()||p.request.is_none(){return Err(Error::Invalid("unconsumed parked constructor issuer/phase"));}
        let serial=p.person().serial;
        if p.reuse.is_none()&&serial.checked_add(1)!=Some(self.serial){return Err(Error::Invalid("intervening Crowd constructor"));}
        if p.reuse.is_none(){self.serial=serial;}
        drop(parked.take());Ok(())
    }
    /// Refusals leave the owned receipt intact, so a foreign or busy Crowd
    /// cannot steal/lose the original constructor result.
    pub fn restore_parked(&mut self, parked: &mut Option<ParkedPerson>) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        let p = parked
            .as_ref()
            .ok_or(Error::Invalid("missing parked person"))?;
        if !Arc::ptr_eq(&p.owner, &self.pending_owner) {
            return Err(Error::Invalid("foreign parked person"));
        }
        if self.pending.is_some() || self.people.len() >= self.limits.people && p.reuse.is_none() {
            return Err(Error::Limit("parked person staging capacity"));
        }
        let mut p = parked.take().expect("validated parked person");
        self.pending = p.person.take();
        self.pending_spawn = p.request.take();
        self.pending_reuse=p.reuse.take();
        Ok(())
    }
    /// A native future-person lease is capacity, not a rendered actor. Refusal
    /// leaves it with its caller; never consumes a foreign allocator's identity.
    pub fn admit_reserved(
        &mut self,
        ids: &CityIds,
        lease: &mut Option<ActorLease>,
        ready: &mut dyn FnMut(&Person) -> bool,
    ) -> Result<Option<CityActorId>, Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        let Some(p) = self.pending.as_ref() else {
            return Ok(None);
        };
        if self.pending_reuse.is_some(){
            if !ready(p){ return Ok(None); }
            return self.admit_reused(ids);
        }
        let Some(l) = lease.as_ref() else {
            return Err(Error::Invalid("missing reserved person lease"));
        };
        if !ids.owns(l) {
            return Err(Error::Invalid("foreign reserved person lease"));
        }
        if !ready(p) {
            return Ok(None);
        }
        if self.people.len() >= self.limits.people {
            return Err(Error::Limit("reserved person capacity"));
        }
        let lease = lease.take().expect("validated lease");
        let id = lease.id();
        self.pending_spawn = None;
        self.people.push(Civilian {
            revision:PoseRevision::default(),
            lease,
            data: self.pending.take().expect("candidate"),
        });
        Ok(Some(id))
    }
    pub fn source_passenger_wait(
        &mut self,
        id: CityActorId,
        stand: [f64; 2],
        me: [f64; 2],
    ) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if !stand
            .into_iter()
            .chain(me)
            .all(|v| v.is_finite() && v.abs() < 1e8)
        {
            return Err(Error::Invalid("passenger waiting points"));
        }
        let p = &mut self
            .people
            .iter_mut()
            .find(|p| p.id() == id)
            .ok_or(Error::Invalid("passenger actor"))?
            .data;
        if p.state == State::Down {
            return Err(Error::Invalid("waiting intent on down passenger"));
        }
        if distance(p.x - stand[0], p.y - stand[1]) > 3. {
            [p.x, p.y] = stand
        }
        p.state = State::Flee;
        p.time = 1.;
        p.vx = 0.;
        p.vy = 0.;
        p.heading = (me[1] - p.y).atan2(me[0] - p.x);
        Ok(())
    }
    pub fn source_passenger_approach(
        &mut self,
        id: CityActorId,
        car: [f64; 2],
    ) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if !car.into_iter().all(|v| v.is_finite() && v.abs() < 1e8) {
            return Err(Error::Invalid("passenger approach point"));
        }
        let p = &mut self
            .people
            .iter_mut()
            .find(|p| p.id() == id)
            .ok_or(Error::Invalid("passenger actor"))?
            .data;
        let d = distance(car[0] - p.x, car[1] - p.y);
        if p.state == State::Down || d == 0. {
            return Err(Error::Invalid("passenger approach branch"));
        }
        p.state = State::Flee;
        p.time = 1.;
        p.vx = (car[0] - p.x) / d * 1.9;
        p.vy = (car[1] - p.y) / d * 1.9;
        Ok(())
    }
    pub fn source_passenger_depart(
        &mut self,
        id: CityActorId,
        velocity: [f64; 2],
    ) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if !velocity
            .into_iter()
            .all(|v| v.is_finite() && v.abs() <= 100.)
        {
            return Err(Error::Invalid("passenger departure velocity"));
        }
        let p = &mut self
            .people
            .iter_mut()
            .find(|p| p.id() == id)
            .ok_or(Error::Invalid("passenger actor"))?
            .data;
        p.state = State::Flee;
        p.time = 2.5;
        [p.vx, p.vy] = velocity;
        Ok(())
    }
    /// Source pickUp.end releases a waiting actor back to its ordinary walk.
    /// It does not retire the person or revive/alter a Down actor.
    pub fn source_passenger_release(&mut self, id: CityActorId) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if let Some(p) = self
            .people
            .iter_mut()
            .find(|p| p.id() == id)
            .map(|p| &mut p.data)
            && p.state == State::Flee
        {
            p.time = 0.
        }
        Ok(())
    }
    /// Only whole-scene/epoch teardown may abandon an unadmitted construction.
    /// Constructor serial/RNG are intentionally not rewound.
    pub fn abandon_pending_for_epoch(&mut self) {
        self.pending = None;
        self.pending_spawn = None;
    }
}

#[cfg(test)]
mod parked_tests {
    use super::*;
    use std::cell::Cell;
    struct Empty;
    impl Environment for Empty {
        fn cell(&self, _: f64, _: f64) -> Result<u8, Error> {
            Ok(0)
        }
        fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> {
            Ok(false)
        }
        fn road(&self, _: f64, _: f64) -> Result<Option<bool>, Error> {
            Ok(None)
        }
        fn obstacles(
            &self,
            _: f64,
            _: f64,
            _: f64,
            _: &mut dyn FnMut(Obstruction),
        ) -> Result<(), Error> {
            Ok(())
        }
    }
    #[test]
    fn source_courier_look_and_exact_contact_hold_release_keep_the_real_actor() {
        let f: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json"))
                .unwrap();
        let mut graph = WalkGraph::default();
        let batch = graph
            .add_batch(
                serde_json::from_value(f["cases"][0]["definition"]["edges"].clone()).unwrap(),
            )
            .unwrap();
        let mut crowd = Crowd::new(
            &graph,
            Limits {
                people: 2,
                ..Default::default()
            },
        )
        .unwrap();
        let ids = CityIds::new(graph.budget(), 8).unwrap();
        let look = courier_look([0.5; 5], Wardrobe::default(), 0xdf921e).unwrap();
        assert_eq!(look.hex, [0xdf921e, 0x23272e, 0xb9825f, 0x1a1a1a]);
        assert!(look.sleeves);
        assert!(courier_look([1.; 5], Wardrobe::default(), 0xdf921e).is_err());
        assert!(courier_look([0.5; 5], Wardrobe::default(), 0x1000000).is_err());
        crowd
            .prepare_spawn_at(
                &graph,
                &Empty,
                [0., 0.],
                Some(crate::driving::cycle::RiderLook { look, seed: None }),
                Wardrobe::default(),
                &mut || 0.5,
            )
            .unwrap();
        let id = crowd.admit(&ids, &mut |_| true).unwrap().unwrap();
        crowd
            .source_hand_parcel_hold(id, [0.1, 0.2], [1.1, 0.2])
            .unwrap();
        let p = crowd.people()[0].person();
        assert_eq!(
            (p.x, p.y, p.vx, p.vy, p.heading, p.state, p.time),
            (0.1, 0.2, 0., 0., 0., State::Flee, 1.)
        );
        assert_eq!(p.appearance.look, look);
        assert!(p.rider_seed.is_none());
        crowd.source_passenger_release(id).unwrap();
        assert_eq!(crowd.people()[0].id(), id);
        assert_eq!(crowd.people()[0].person().time, 0.);
        crowd.knock(id, [1., 0.], 0, &mut || 0.5).unwrap();
        let before = [crowd.people()[0].person().x, crowd.people()[0].person().y];
        assert!(
            crowd
                .source_hand_parcel_hold(id, [2., 3.], [1., 0.])
                .is_err()
        );
        assert_eq!(
            [crowd.people()[0].person().x, crowd.people()[0].person().y],
            before
        );
        assert_eq!(crowd.people()[0].person().state, State::Down);
        drop(crowd);
        drop(graph.release(batch).unwrap());
    }
    #[test]
    fn parked_request_person_and_serial_are_same_owner_and_foreign_refusal_retains_receipt() {
        let f: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json"))
                .unwrap();
        let mut graph = WalkGraph::default();
        let _batch = graph
            .add_batch(
                serde_json::from_value(f["cases"][0]["definition"]["edges"].clone()).unwrap(),
            )
            .unwrap();
        let mut c = Crowd::new(
            &graph,
            Limits {
                people: 2,
                ..Default::default()
            },
        )
        .unwrap();
        let mut foreign = Crowd::new(
            &graph,
            Limits {
                people: 2,
                ..Default::default()
            },
        )
        .unwrap();
        let ids = CityIds::new(graph.budget(), 8).unwrap();
        let foreign_ids = CityIds::new(graph.budget(), 8).unwrap();
        let count = Cell::new(0);
        let mut r = || {
            count.set(count.get() + 1);
            0.5
        };
        c.prepare_spawn_at(&graph, &Empty, [0., 0.], None, Wardrobe::default(), &mut r)
            .unwrap();
        let appearance = c.pending().unwrap().appearance;
        let request = c.pending_spawn;
        let before_park = graph.budget().usage().bytes;
        let mut parked = c.park_pending().unwrap();
        let retained_charge = graph.budget().usage().bytes - before_park;
        assert!(retained_charge >= std::mem::size_of::<ParkedPerson>());
        assert!(c.pending().is_none());
        assert_eq!(c.serial, 1);
        assert!(foreign.restore_parked(&mut parked).is_err());
        assert!(parked.is_some());
        assert!(foreign.pending().is_none());
        c.prepare_spawn_at(&graph, &Empty, [4., 0.], None, Wardrobe::default(), &mut r)
            .unwrap();
        assert!(c.park_pending().is_err()); // one bounded external receipt; second stays staged
        assert!(c.pending().is_some());
        c.admit(&ids, &mut |_| true).unwrap();
        let draws = count.get();
        assert_eq!(c.serial, 2);
        let before_restore = graph.budget().usage().bytes;
        c.restore_parked(&mut parked).unwrap();
        assert_eq!(
            graph.budget().usage().bytes,
            before_restore - retained_charge
        );
        assert!(parked.is_none());
        assert_eq!(c.pending_spawn, request);
        c.prepare_spawn_at(&graph, &Empty, [0., 0.], None, Wardrobe::default(), &mut r)
            .unwrap();
        assert_eq!(count.get(), draws);
        assert_eq!(c.pending().unwrap().appearance, appearance);
        assert_eq!(c.serial, 2);
        let mut wrong = Some(foreign_ids.allocate().unwrap());
        assert!(c.admit_reserved(&ids, &mut wrong, &mut |_| true).is_err());
        assert!(wrong.is_some());
        assert!(c.pending().is_some());
        let mut right = Some(ids.allocate().unwrap());
        let id = c
            .admit_reserved(&ids, &mut right, &mut |_| true)
            .unwrap()
            .unwrap();
        assert!(right.is_none());
        assert_eq!(
            c.people()
                .iter()
                .find(|p| p.id() == id)
                .unwrap()
                .person()
                .appearance,
            appearance
        );
    }

    #[test]
    fn unconsumed_callback_discard_preserves_issuer_and_next_appearance() {
        let f:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json")).unwrap();
        let mut graph=WalkGraph::default();let _batch=graph.add_batch(serde_json::from_value(f["cases"][0]["definition"]["edges"].clone()).unwrap()).unwrap();
        let mut c=Crowd::new(&graph,Limits{people:4,..Default::default()}).unwrap();let mut foreign=Crowd::new(&graph,Limits{people:4,..Default::default()}).unwrap();
        let ids=CityIds::new(graph.budget(),8).unwrap();
        c.prepare_spawn_at(&graph,&Empty,[0.,0.],None,Wardrobe::default(),&mut||0.5).unwrap();let appearance=c.pending().unwrap().appearance;let mut parked=c.park_pending().unwrap();
        assert_eq!(c.serial,1);assert!(foreign.discard_unpublished_parked(&mut parked).is_err());assert!(parked.is_some());assert_eq!(foreign.serial,0);
        c.discard_unpublished_parked(&mut parked).unwrap();assert!(parked.is_none());assert_eq!(c.serial,0);assert!(c.people().is_empty());
        c.prepare_spawn_at(&graph,&Empty,[0.,0.],None,Wardrobe::default(),&mut||0.5).unwrap();assert_eq!(c.pending().unwrap().appearance,appearance);let mut parked=c.park_pending().unwrap();
        c.prepare_spawn_at(&graph,&Empty,[4.,0.],None,Wardrobe::default(),&mut||0.5).unwrap();assert_eq!(c.serial,2);assert!(c.discard_unpublished_parked(&mut parked).is_err());assert!(parked.is_some());
        c.admit(&ids,&mut |_|true).unwrap();assert!(c.discard_unpublished_parked(&mut parked).is_err());assert_eq!(c.serial,2);assert_eq!(c.people().len(),1);assert!(parked.is_some());
    }
}
