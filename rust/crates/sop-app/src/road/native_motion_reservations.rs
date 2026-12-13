//! Linear capacity reservation for the one genuinely controlled city body.
//! This is not an actor allocator. The city lease stays in the actual body
//! envelope; dropping this private slot permit only cancels reserved capacity.
use super::*;

// After a full miss the immutable roster has passed every owner, epoch
// and floor check. Index by X for this pass only. Walking set bits from
// low to high preserves the original first hit and first error even when
// the sorted X order differs. Larger or invalid rosters use the full scan.
const PARKED_WORDS: usize = 8;
struct ParkedWindow {
    by_x: [u16; PARKED_WORDS * 64],
    len: usize,
}

impl ParkedWindow {
    fn build(loose: &[LooseVehicle]) -> Option<Self> {
        if loose.len() > PARKED_WORDS * 64 { return None; }
        let mut window = Self { by_x: [0; PARKED_WORDS * 64], len: 0 };
        for (i, v) in loose.iter().enumerate() {
            let car = &v.vehicle.car;
            if !v.vehicle.source_parked_origin() || car.requires_external_import() {
                continue;
            }
            if car.external_motion.is_some_and(|m| {
                m.sleeping && m.linear_velocity == [0.; 3] && m.angular_velocity == [0.; 3]
            }) {
                if !car.x.is_finite() {
                    return None;
                }
                window.by_x[window.len] = i as u16;
                window.len += 1;
            }
        }
        let x = |&i: &u16| loose[usize::from(i)].vehicle.car.x;
        window.by_x[..window.len].sort_unstable_by(|a, b| x(a).total_cmp(&x(b)));
        Some(window)
    }

    fn candidates(&self, loose: &[LooseVehicle], x: f64) -> [u64; PARKED_WORDS] {
        let mut words = [0; PARKED_WORDS];
        let rows = &self.by_x[..self.len];
        let dx = |&i: &u16| loose[usize::from(i)].vehicle.car.x - x;
        let start = rows.partition_point(|i| dx(i) <= -7.);
        for &i in rows[start..].iter().take_while(|i| dx(i) < 7.) {
            let i = usize::from(i);
            words[i / 64] |= 1 << (i % 64);
        }
        words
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
        move |parked| {
            let hit = self.sleeping_parked_scan(epoch, parked, ids, checked, window.as_ref())?;
            if !hit && !checked {
                checked = true;
                window = ParkedWindow::build(&self.loose);
            }
            Ok(hit)
        }
    }

    fn sleeping_parked_scan(&self,epoch:u32,parked:&sop_core::traffic::ParkedCar,ids:&sop_core::city_identity::CityIds,checked:bool,window:Option<&ParkedWindow>)->Result<bool,Error>{
        if let Some(error)=self.fatal{return Err(error);}
        if epoch==0||!ids.is_parked_pool()||!parked.has_city_owner(ids)||self.indices.contains_key(&parked.id()){return Err(Error::Provider);}
        let target=parked.car();let height=parked.support().height.filter(|h|h.is_finite()).ok_or(Error::MissingBody)?;
        body_contact::validate(target).map_err(Error::Contact)?;
        let mut bits = window.map(|w| w.candidates(&self.loose, target.x));
        let mut all = self.loose.iter();
        let mut word = 0;
        let rows = std::iter::from_fn(|| {
            let Some(words) = &mut bits else { return all.next(); };
            while let Some(mask) = words.get_mut(word) {
                if *mask != 0 {
                    let i = word * 64 + mask.trailing_zeros() as usize;
                    *mask &= *mask - 1;
                    return Some(&self.loose[i]);
                }
                word += 1;
            }
            None
        });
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
