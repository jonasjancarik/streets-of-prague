//! Linear capacity reservation for the one genuinely controlled city body.
//! This is not an actor allocator. The city lease stays in the actual body
//! envelope; dropping this private slot permit only cancels reserved capacity.
use super::*;

#[test]
fn refused_shared_lane_preserves_packed_order_and_global_lease_ranks() {
    use sop_core::{
        city_identity::CityIds, network::DriveGraph,
        traffic::{SpawnKind, SpawnOutcome, SpawnSampler, Traffic},
    };
    struct Flat;
    impl Ground for Flat {
        fn solid(&self, _: f64, _: f64) -> bool { false }
        fn ready(&self, _: f64, _: f64) -> bool { true }
        fn height(&self, _: f64, _: f64) -> f64 { 0. }
    }
    let raw: serde_json::Value =
        serde_json::from_slice(include_bytes!("../../../../tests/fixtures/traffic.json")).unwrap();
    let mut graph = DriveGraph::default();
    let _roads = graph.add_batch(serde_json::from_value(raw["raws"].clone()).unwrap()).unwrap();
    let ids = CityIds::new(graph.budget(), 3).unwrap();
    let mut traffic = Traffic::new(&graph, ids.clone(), Default::default()).unwrap();
    let mut motion = NativeMotion::with_graph(Limits::default(), graph.budget()).unwrap();
    let lane = &graph.edges()[0];
    let sampler = SpawnSampler::new(&graph, vec![lane.clone()], SpawnKind::Explicit("mini".into())).unwrap();
    let [a, b, c] = [10., 30., 50.].map(|s| {
        let SpawnOutcome::Spawned(id) = traffic.spawn(
            &graph, &sampler, &mut || 0.5, &mut |_, _, _| true, &mut |_| true,
        ).unwrap() else { panic!("missing test car") };
        let p = lane.path().at(s);
        let mut v = traffic.detach_after_body_contact(id).unwrap();
        assert!(v.complete_source_contact_release());
        v.car.x = p.x;
        v.car.y = p.y;
        v.car.h = p.ang;
        v.car.vx = 0.;
        v.car.vy = 0.;
        v.publish_source_loose().unwrap();
        v
    });
    let order = [c.id(), a.id(), b.id()];
    for v in [c, a, b] {
        assert!(motion.insert_source_loose(v, &ids, &Flat).is_ok());
    }
    let id = order[0];
    motion.loose[0].vehicle.car.h += 1.;
    let scope = ids.source_loose_scope().unwrap();
    let ordinal = |m: &NativeMotion| scope.position(m.vehicle(id).unwrap().car.source_loose()).unwrap();
    let before = ordinal(&motion);
    assert!(!motion.rejoin_shared_lane(id, &mut traffic, &graph, &mut || panic!("route draw")).unwrap());
    assert_eq!(motion.loose.iter().map(|b| b.vehicle.id()).collect::<Vec<_>>(), order);
    assert_eq!(ordinal(&motion), before);
    assert_eq!(motion.reserved_returns(), 0);
    assert_eq!(ids.available(), 0);
    drop(scope);
    motion.loose[0].vehicle.car.h -= 1.;
    assert!(motion.rejoin_shared_lane(id, &mut traffic, &graph, &mut || 0.5).unwrap());
    assert_eq!(traffic.agents()[0].vehicle().id(), id);
    assert!(motion.vehicle(id).is_none());
    for (i, &other) in order[1..].iter().enumerate() {
        assert_eq!(motion.indices.get(&other), Some(&i));
        assert_eq!(motion.vehicle(other).unwrap().id(), other);
    }
    assert_eq!(ids.available(), 0);
}

// Build only after a complete miss validates all sources. Each 16 m cell
// records the sleeping origins whose strict 7 m box can reach it. Hash
// collisions and shared bits across groups of 64 only add exact tests.
// Enumerate in loose order so the first contact/error is unchanged.
struct ParkedWindow([u64; 256]);

// One immutable Motion borrow covers the whole promotion scan. A clear
// slot bit proves absence even for another generation. Hits (including
// aliases) always consult the authoritative full-ID map.
struct OccupiedSlots([u64; 64]);

impl OccupiedSlots {
    fn build(slots: impl Iterator<Item = u32>) -> Self {
        let mut out = Self([0; 64]);
        for slot in slots {
            out.0[((slot >> 6) & 63) as usize] |= 1 << (slot & 63);
        }
        out
    }

    fn possible(&self, slot: u32) -> bool {
        self.0[((slot >> 6) & 63) as usize] & (1 << (slot & 63)) != 0
    }
}

#[cfg(test)]
#[test]
fn occupied_slots_only_reject_proven_absences() {
    let slots = [0, 63, 64, 4095, 4096, 9123, u32::MAX];
    let mask = OccupiedSlots::build(slots.into_iter());
    for slot in slots {
        assert!(mask.possible(slot));
        assert!(mask.possible(slot ^ 4096));
    }
    assert!(!mask.possible(65));
    assert!(!OccupiedSlots::build(std::iter::empty()).possible(0));
}

impl ParkedWindow {
    fn cell(v: f64) -> i32 { (v / 16.).floor() as i32 }

    fn bucket(x: i32, y: i32) -> usize {
        ((x.wrapping_mul(73) ^ y.wrapping_mul(151)) & 255) as usize
    }

    fn mark(&mut self, i: usize, x: f64, y: f64) -> Option<()> {
        if !(x.abs() <= 1e7 && y.abs() <= 1e7) { return None; }
        // One metre of slack keeps rounding outside the strict test.
        for cy in Self::cell(y - 8.)..=Self::cell(y + 8.) {
            for cx in Self::cell(x - 8.)..=Self::cell(x + 8.) {
                self.0[Self::bucket(cx, cy)] |= 1 << (i & 63);
            }
        }
        Some(())
    }

    fn build(loose: &[LooseVehicle]) -> Option<Self> {
        if loose.len() > 512 { return None; }
        let mut window = Self([0; 256]);
        for (i, v) in loose.iter().enumerate() {
            let car = &v.vehicle.car;
            if v.vehicle.source_parked_origin() && !car.requires_external_import()
                && car.external_motion.is_some_and(|m| {
                    m.sleeping && m.linear_velocity == [0.; 3] && m.angular_velocity == [0.; 3]
                })
            {
                window.mark(i, car.x, car.y)?;
            }
        }
        Some(window)
    }

    fn candidates(&self, x: f64, y: f64) -> u64 {
        self.0[Self::bucket(Self::cell(x), Self::cell(y))]
    }

    fn indices(bits: u64, len: usize) -> impl Iterator<Item = usize> {
        let mut mask = bits;
        let mut base = 0;
        std::iter::from_fn(move || {
            if mask == 0 {
                base += 64;
                if bits == 0 || base >= len { return None; }
                mask = bits;
            }
            let i = base + mask.trailing_zeros() as usize;
            mask &= mask - 1;
            (i < len).then_some(i)
        }).fuse()
    }
}

#[cfg(test)]
#[test]
fn sleeping_window_covers_edges_and_returns_aliases_in_source_order() {
    for x in [-6144., -16.01, -8., -0.001, 0., 8., 32., 1e7] {
        let mut w = ParkedWindow([0; 256]);
        for i in [511, 65, 130, 0] {
            w.mark(i, x, -x).unwrap();
        }
        for dx in [-7., 0., 7.] {
            for dy in [-7., 0., 7.] {
                let bits = w.candidates(x + dx, -x + dy);
                let rows = ParkedWindow::indices(bits, 512).collect::<Vec<_>>();
                assert!(rows.windows(2).all(|p| p[0] < p[1]));
                assert!([511, 65, 130, 0].iter().all(|i| rows.contains(i)));
                assert_eq!(ParkedWindow::indices(bits, 65).collect::<Vec<_>>(), [0,1,2,63,64]);
            }
        }
        assert!(w.mark(0, f64::NAN, x).is_none());
    }
}

#[derive(Debug)]
pub struct ReturnReservation {
    pub(super) owner: Arc<AtomicU64>,
    id: CityActorId,
}
#[derive(Debug)]
pub struct ReturnOwner(Arc<AtomicU64>);
impl ReturnOwner {
    pub fn same(&self, motion: &NativeMotion) -> bool {
        Arc::ptr_eq(&self.0, &motion.return_slot)
    }
}
impl ReturnReservation {
    pub fn owner(&self) -> ReturnOwner { ReturnOwner(self.owner.clone()) }
    pub fn id(&self) -> CityActorId {
        self.id
    }
    pub fn attach(self, vehicle: CityVehicle) -> ControlTransfer {
        self.attach_with_state(vehicle, ReturnMotionState::default())
    }
    pub fn attach_with_state(
        self,
        vehicle: CityVehicle,
        state: ReturnMotionState,
    ) -> ControlTransfer {
        debug_assert_eq!(self.id, vehicle.id());
        ControlTransfer {
            vehicle,
            reservation: self,
            state,
        }
    }
}
impl Drop for ReturnReservation {
    fn drop(&mut self) {
        let _ =
            self.owner
                .compare_exchange(self.id.encoded(), 0, Ordering::AcqRel, Ordering::Acquire);
    }
}
#[derive(Debug)]
pub struct ControlTransfer {
    pub(super) vehicle: CityVehicle,
    pub(super) reservation: ReturnReservation,
    pub(super) state: ReturnMotionState,
}
/// Source Car.settled survives changing who controls the same object. Current
/// genuine pose can be refreshed while controlled; no source wheel reset is
/// invented by leaving the seat itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct ReturnMotionState {
    pub standing: loose_life::Standing,
    pub settled: bool,
    pub transform: Option<Transform>,
    pub held: bool,
    pub active: bool,
    pub source_index: Option<usize>,
    pub already_advanced: bool,
}
impl ControlTransfer {
    pub fn vehicle(&self) -> &CityVehicle {
        &self.vehicle
    }
    pub fn vehicle_mut(&mut self) -> &mut CityVehicle {
        &mut self.vehicle
    }
    pub fn reservation(&self) -> &ReturnReservation {
        &self.reservation
    }
    pub fn into_parts(self) -> (CityVehicle, ReturnReservation, ReturnMotionState) {
        (self.vehicle, self.reservation, self.state)
    }
}
#[derive(Debug)]
pub struct RejectedVehicle {
    pub error: Error,
    pub vehicle: CityVehicle,
}
#[derive(Debug)]
pub struct RejectedTransfer {
    pub error: Error,
    pub transfer: ControlTransfer,
}

impl NativeMotion {
    pub fn source_owner(&self)->ReturnOwner{ReturnOwner(self.return_slot.clone())}
    pub fn reserved_returns(&self) -> usize {
        usize::from(self.return_slot.load(Ordering::Acquire) != 0)
    }
    pub(super) fn return_phase(&self) -> Result<(), Error> {
        if let Some(error) = self.fatal {
            return Err(error);
        }
        if self.advanced || self.standing_pending {
            return Err(Error::Sequence);
        }
        Ok(())
    }
    fn reserve_slot(&self, id: CityActorId, replacing: bool) -> Result<ReturnReservation, Error> {
        self.return_phase()?;
        if self.indices.len()>=self.limits.slots && !self.indices.contains_key(&id) {
            return Err(Error::Limit);
        }
        let occupied = self
            .loose
            .len()
            .checked_sub(usize::from(replacing))
            .ok_or(Error::MissingBody)?;
        if occupied >= self.limits.loose {
            return Err(Error::Limit);
        }
        self.return_slot
            .compare_exchange(0, id.encoded(), Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| Error::Limit)?;
        Ok(ReturnReservation {
            owner: self.return_slot.clone(),
            id,
        })
    }
    pub fn reserve_city_control_slot(&self,id:CityActorId)->Result<ReturnReservation,Error>{self.reserve_slot(id,false)}
    /// Fresh restore candidate already owns its real city lease. Reserve its
    /// eventual loose destination before moving either it or the original hatch.
    #[allow(
        clippy::result_large_err,
        reason = "Refusal retains the actual linear body without another allocation"
    )]
    pub fn reserve_control_return(
        &self,
        vehicle: CityVehicle,
    ) -> Result<ControlTransfer, RejectedVehicle> {
        let id = vehicle.id();
        let result = (|| {
            if self
                .indices
                .contains_key(&id)
            {
                return Err(Error::Provider);
            }
            body_contact::validate(&vehicle.car).map_err(Error::Contact)?;
            self.reserve_slot(id, false)
        })();
        match result {
            Ok(reservation) => Ok(reservation.attach(vehicle)),
            Err(error) => Err(RejectedVehicle { error, vehicle }),
        }
    }
    pub fn available_source_slots(&self)->usize{self.limits.loose.saturating_sub(self.loose.len()+self.reserved_returns())}
    /// A retained sleeping chassis can wake during the next sole Scene step.
    /// Protect only an already-touching Source footprint, not its broad swept
    /// neighbourhood. The real Registry still prepays/promotes the target.
    pub fn sleeping_parked_contact_relevant(&self,epoch:u32,parked:&sop_core::traffic::ParkedCar,ids:&sop_core::city_identity::CityIds)->Result<bool,Error>{
        self.sleeping_parked_contacts(epoch, ids)(parked)
    }

    /// One promotion pass borrows the same Motion, epoch and parked issuer.
    /// Only a complete scan proves the source checks for a later distant pair.
    /// A hit or an error may have left an unchecked suffix.
    pub fn sleeping_parked_contacts<'a>(
        &'a self,
        epoch: u32,
        ids: &'a sop_core::city_identity::CityIds,
    ) -> impl FnMut(&sop_core::traffic::ParkedCar) -> Result<bool, Error> + 'a {
        let mut checked = false;
        let mut window = None;
        let occupied = OccupiedSlots::build(self.indices.keys().map(|id| id.slot()));
        move |parked| {
            let hit = self.sleeping_parked_scan(epoch, parked, ids, checked, window.as_ref(), &occupied)?;
            if !hit && !checked {
                checked = true;
                window = ParkedWindow::build(&self.loose);
            }
            Ok(hit)
        }
    }

    fn sleeping_parked_scan(&self,epoch:u32,parked:&sop_core::traffic::ParkedCar,ids:&sop_core::city_identity::CityIds,checked:bool,window:Option<&ParkedWindow>,occupied:&OccupiedSlots)->Result<bool,Error>{
        if let Some(error)=self.fatal{return Err(error);}
        if epoch==0||!ids.is_parked_pool()||!parked.has_city_owner(ids)||occupied.possible(parked.id().slot())&&self.indices.contains_key(&parked.id()){return Err(Error::Provider);}
        let target=parked.car();let height=parked.support().height.filter(|h|h.is_finite()).ok_or(Error::MissingBody)?;
        parked.validate_contact().map_err(Error::Contact)?;
        let bits = window.map_or(u64::MAX, |w| w.candidates(target.x, target.y));
        if bits == 0 { return Ok(false); }
        let rows = ParkedWindow::indices(bits, self.loose.len()).map(|i| &self.loose[i]);
        for v in rows {
            let source=&v.vehicle;let car=&source.car;
            // Same strict Source footprint as below. Nearby pairs still use
            // the original ordered lease, readback, floor and circle checks.
            let distant = || (car.x - target.x).abs() >= 7. || (car.y - target.y).abs() >= 7.;
            if checked && distant() { continue; }
            if !source.source_parked_origin()||car.requires_external_import(){continue;}
            let Some(state)=car.external_motion else{continue;};
            if !state.sleeping||state.linear_velocity!=[0.;3]||state.angular_velocity!=[0.;3]{continue;}
            if !source.has_city_owner(ids){return Err(Error::Provider);}
            let current=self.last_external==Some((state.owner,state.sequence));
            let suspended=source.source_parked_readback(u64::from(epoch),state.sequence);
            if state.owner!=u64::from(epoch)||!current&&!suspended||!state.valid_wheels(){return Err(Error::Sequence);}
            let source_height=v.vehicle.support.height.filter(|h|h.is_finite()).ok_or(Error::MissingBody)?;
            if (!checked && distant()) || body_contact::apart(Some(source_height),Some(height)){continue;}
            let a=car.collision_circles().map_err(Error::Contact)?;let b=target.collision_circles().map_err(Error::Contact)?;
            if body_contact::touching(&a,&b){return Ok(true);}
        }
        Ok(false)
    }
    pub fn source_parked_ready(&self,epoch:u32,parked:&sop_core::traffic::ParkedCar,ids:&sop_core::city_identity::CityIds,world:&impl Ground)->Result<(),Error>{
        self.return_phase()?;self.source_loose_room()?;
        if parked.car().requires_external_import()&&!parked.car().stopped_external_matches(Some(parked.id()),u64::from(epoch))||!parked.has_city_owner(ids)||self.indices.contains_key(&parked.id()){return Err(Error::Provider);}
        body_contact::validate(parked.car()).map_err(Error::Contact)?;
        if !native_car::ready(parked.car(),world,0.05){return Err(Error::Unready);}
        presentation::car_transform(parked.car(),parked.support(),world).map_err(|_|Error::Unready)?;Ok(())
    }
    #[allow(clippy::result_large_err,reason="Refusal retains actual unpublished parked owner")]
    pub fn insert_source_parked(&mut self,epoch:u32,vehicle:CityVehicle,ids:&sop_core::city_identity::CityIds,world:&impl Ground)->Result<(),RejectedVehicle>{
        if let Err(error)=self.return_phase(){return Err(RejectedVehicle{error,vehicle});}
        // A Scene stop retains its exact historical velocity until the sole
        // new Scene imports it. It is not an ordinary moving parked car, and
        // preflight already authenticates this same ID/epoch/state witness.
        let stopped=vehicle.car.stopped_external_matches(Some(vehicle.id()),u64::from(epoch));
        if !vehicle.source_parked_origin()||native_coast::moving(&vehicle.car)&&!stopped||vehicle.car.external_motion.is_some_and(|m|!vehicle.source_parked_readback(m.owner,m.sequence)&&!stopped)||vehicle.car.physical.is_some(){return Err(RejectedVehicle{error:Error::Provider,vehicle});}
        let id=vehicle.id();self.insert_source_loose(vehicle,ids,world)?;let i=self.index(id).expect("published same parked ID");self.loose[i].settled=true;self.loose[i].active=false;Ok(())
    }
    pub fn source_loose_room(&self)->Result<(),Error>{
        if let Some(e)=self.fatal{return Err(e);}
        if self.standing_pending||self.car_cursor.is_some()||self.standing_cursor.is_some()||self.tram_cursor.is_some(){return Err(Error::Sequence);}
        if self.loose.len()+self.reserved_returns()>=self.limits.loose{return Err(Error::Limit);}
        Ok(())
    }
    /// Append the real freshly placed Source car without borrowing the return
    /// reservation already owned by a different controlled body.
    #[allow(clippy::result_large_err,reason="Refusal retains the same real body and lease")]
    pub fn insert_source_loose(&mut self,mut vehicle:CityVehicle,ids:&sop_core::city_identity::CityIds,world:&impl Ground)->Result<(),RejectedVehicle>{
        let id=vehicle.id();
        let checked=(||{
            self.source_loose_room()?;
            if !vehicle.has_city_owner(ids)||self.indices.contains_key(&id){return Err(Error::Provider);}
            if self.loose.len()+self.reserved_returns()>=self.limits.loose {return Err(Error::Limit);}
            body_contact::validate(&vehicle.car).map_err(Error::Contact)?;
            if !native_car::ready(&vehicle.car,world,0.05){return Err(Error::Unready);}
            presentation::car_transform(&vehicle.car,&vehicle.support,world).map_err(|_|Error::Unready)
        })();
        let transform=match checked{Ok(t)=>t,Err(error)=>return Err(RejectedVehicle{error,vehicle})};
        if vehicle.publish_source_loose().is_err(){return Err(RejectedVehicle{error:Error::Provider,vehicle});}
        self.indices.insert(id,self.loose.len());
        self.loose.push(LooseVehicle{standing:Default::default(),vehicle,settled:false,held:false,transform:Some(transform),active:self.advanced,already_advanced:self.advanced});
        if self.advanced {self.active.push(id);}
        Ok(())
    }
    /// One solved, seated driver hands the same vehicle straight to Traffic.
    /// No player return reservation or new loose publication is involved.
    /// On refusal put the entire row back in the same slot. The packed row
    /// is not necessarily the rank in the city's global issue order.
    pub fn rejoin_shared_lane(
        &mut self,
        id: CityActorId,
        traffic: &mut sop_core::traffic::Traffic,
        graph: &sop_core::network::DriveGraph,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<bool, Error> {
        self.return_phase()?;
        if self.has_external_contacts() || self.car_cursor.is_some()
            || self.standing_cursor.is_some() || self.tram_cursor.is_some()
        {
            return Ok(false);
        }
        let i = *self.indices.get(&id).ok_or(Error::MissingBody)?;
        let row = self.loose.get(i).ok_or(Error::MissingBody)?;
        if row.vehicle.id() != id {
            return Err(Error::MissingBody);
        }
        if row.held || !row.vehicle.crashed_driver() {
            return Ok(false);
        }
        let row = self.loose.remove(i);
        if let Err(vehicle) = traffic.rejoin_shared_lane(graph, row.vehicle, random) {
            self.loose.insert(i, LooseVehicle { vehicle, ..row });
            return Ok(false);
        }
        self.indices.remove(&id);
        for (index, v) in self.loose.iter().enumerate().skip(i) {
            self.indices.insert(v.vehicle.id(), index);
        }
        self.active.retain(|&key| key != id);
        Ok(true)
    }

    /// Same existing loose body/lease, removed in source splice order. No new
    /// ID/model/Physics or vacant placeholder body is created.
    pub fn take_for_control(&mut self, id: CityActorId) -> Result<ControlTransfer, Error> {
        self.return_phase()?;
        let i = self
            .indices
            .get(&id)
            .copied()
            .ok_or(Error::MissingBody)?;
        let v = self.loose.get(i).ok_or(Error::MissingBody)?;
        if v.vehicle.id() != id {
            return Err(Error::MissingBody);
        }
        let reservation = self.reserve_slot(id, true)?;
        let v = self.loose.remove(i);
        self.indices.remove(&id);
        for (index, v) in self.loose.iter().enumerate().skip(i) {
            self.indices.insert(v.vehicle.id(),index);
        }
        Ok(reservation.attach_with_state(
            v.vehicle,
            ReturnMotionState {
                standing: v.standing,
                settled: v.settled,
                transform: v.transform,
                held: v.held,
                active: v.active,
                source_index: Some(i),
                already_advanced: false,
            },
        ))
    }
    /// The actual Source append ordinal is the anchor; a packed Vec index is
    /// only its current projection. Retiring earlier bodies and appending later
    /// bodies must not move this same car after its genuine later successors.
    pub fn source_return_index(&self,scope:&sop_core::city_identity::SourceLooseScope,car:&sop_core::driving::Car)->Result<usize,Error>{
        let at=scope.position(car.source_loose()).map_err(|_|Error::Provider)?.ok_or(Error::Provider)?;
        let mut rank=0;
        for body in &self.loose{
            let p=scope.position(body.vehicle.car.source_loose()).map_err(|_|Error::Provider)?.ok_or(Error::Provider)?;
            if p==at{return Err(Error::Provider);}
            rank+=usize::from(p<at);
        }
        Ok(rank)
    }
    /// Validate the REAL destination before Game/ownership fields change.
    /// Foreign/cancelled reservations never authorize another Motion owner.
    pub fn return_ready(&self, reservation: &ReturnReservation) -> Result<(), Error> {
        self.return_phase()?;
        if !Arc::ptr_eq(&self.return_slot, &reservation.owner) {
            return Err(Error::Provider);
        }
        if self.return_slot.load(Ordering::Acquire) != reservation.id.encoded() {
            return Err(Error::Sequence);
        }
        if self.loose.len() >= self.limits.loose {
            return Err(Error::Limit);
        }
        if self.indices.contains_key(&reservation.id){return Err(Error::Provider);}
        if self.indices.len()>=self.limits.slots{return Err(Error::Limit);}
        Ok(())
    }
    #[allow(
        clippy::result_large_err,
        reason = "Refusal retains body and reservation; no retry or silent retirement"
    )]
    pub fn return_controlled(&mut self, transfer: ControlTransfer) -> Result<(), RejectedTransfer> {
        self.return_controlled_ordered(transfer, false)
    }
    #[allow(
        clippy::result_large_err,
        reason = "Cancellation retains exact body and lease on refusal"
    )]
    pub fn return_cancelled_entry(
        &mut self,
        transfer: ControlTransfer,
    ) -> Result<(), RejectedTransfer> {
        self.return_controlled_ordered(transfer, true)
    }
    #[allow(
        clippy::result_large_err,
        reason = "Timed left retains its actual body and source insertion position"
    )]
    pub fn return_borrowed_loose(
        &mut self,
        transfer: ControlTransfer,
    ) -> Result<(), RejectedTransfer> {
        self.return_controlled_ordered(transfer, true)
    }
    #[allow(
        clippy::result_large_err,
        reason = "Ordered return retains actual transfer"
    )]
    fn return_controlled_ordered(
        &mut self,
        transfer: ControlTransfer,
        original: bool,
    ) -> Result<(), RejectedTransfer> {
        let result = self.return_ready(transfer.reservation()).and_then(|()| {
            if original
                && transfer
                    .state
                    .source_index
                    .is_none_or(|i| i > self.loose.len())
            {
                return Err(Error::Sequence);
            }
            if transfer.vehicle().id() != transfer.reservation().id() {
                return Err(Error::Provider);
            }
            body_contact::validate(&transfer.vehicle().car).map_err(Error::Contact)
        });
        if let Err(error) = result {
            return Err(RejectedTransfer { error, transfer });
        }
        self.publish_return(transfer,original)
    }
    #[allow(clippy::result_large_err,reason="A refused loose publication returns the same linear body, lease and reservation")]
    pub(super) fn publish_return(&mut self,mut transfer:ControlTransfer,original:bool)->Result<(),RejectedTransfer>{
        // Preflight and publication consume the SAME authenticated append
        // anchor/current-rank pair. A changed topology refuses; never clamp or
        // silently choose a different position in this later phase.
        if original&&transfer.vehicle().car.source_loose().is_member(){
            let valid=transfer.vehicle().source_loose_scope().map_err(|_|Error::Provider)
                .and_then(|scope|self.source_return_index(&scope,&transfer.vehicle().car));
            if !matches!(valid,Ok(index) if Some(index)==transfer.state.source_index){return Err(RejectedTransfer{error:Error::Sequence,transfer});}
        }
        if transfer.vehicle_mut().publish_source_loose().is_err(){return Err(RejectedTransfer{error:Error::Provider,transfer});}
        let (vehicle, reservation, state) = transfer.into_parts();
        let i = if original {
            state.source_index.expect("preflight original insertion")
        } else {
            self.loose.len()
        };
        self.loose.insert(
            i,
            LooseVehicle {
                standing: state.standing,
                vehicle,
                settled: state.settled,
                held: false,
                transform: state.transform,
                active: state.already_advanced && state.active,
                already_advanced: state.already_advanced,
            },
        );
        for (index, v) in self.loose.iter().enumerate().skip(i) {
            self.indices.insert(v.vehicle.id(),index);
        }
        drop(reservation);Ok(())
    }
}
