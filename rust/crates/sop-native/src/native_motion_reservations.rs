//! Linear capacity reservation for the one genuinely controlled city body.
//! This is not an actor allocator. The city lease stays in the actual body
//! envelope; dropping this private slot permit only cancels reserved capacity.
use super::*;

#[derive(Debug)]
pub struct ReturnReservation {
    pub(super) owner: Arc<AtomicU64>,
    id: CityActorId,
}
#[derive(Debug)]
pub(crate) struct ReturnOwner(Arc<AtomicU64>);
impl ReturnOwner {
    pub(crate) fn same(&self, motion: &NativeMotion) -> bool {
        Arc::ptr_eq(&self.0, &motion.return_slot)
    }
}
impl ReturnReservation {
    pub(crate) fn owner(&self) -> ReturnOwner { ReturnOwner(self.owner.clone()) }
    pub fn id(&self) -> CityActorId {
        self.id
    }
    pub(crate) fn attach(self, vehicle: CityVehicle) -> ControlTransfer {
        self.attach_with_state(vehicle, ReturnMotionState::default())
    }
    pub(crate) fn attach_with_state(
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
pub(crate) struct ReturnMotionState {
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
    pub(crate) fn into_parts(self) -> (CityVehicle, ReturnReservation, ReturnMotionState) {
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
    pub(crate) fn source_owner(&self)->ReturnOwner{ReturnOwner(self.return_slot.clone())}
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
        if id.slot() as usize >= self.indices.len() {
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
    pub(crate) fn reserve_city_control_slot(&self,id:CityActorId)->Result<ReturnReservation,Error>{self.reserve_slot(id,false)}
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
                .get(id.slot() as usize)
                .is_some_and(Option::is_some)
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
    pub(crate) fn source_loose_room(&self)->Result<(),Error>{
        if let Some(e)=self.fatal{return Err(e);}
        if self.standing_pending||self.car_cursor.is_some()||self.standing_cursor.is_some()||self.tram_cursor.is_some(){return Err(Error::Sequence);}
        if self.loose.len()+self.reserved_returns()>=self.limits.loose{return Err(Error::Limit);}
        Ok(())
    }
    /// Append the real freshly placed Source car without borrowing the return
    /// reservation already owned by a different controlled body.
    #[allow(clippy::result_large_err,reason="Refusal retains the same real body and lease")]
    pub(crate) fn insert_source_loose(&mut self,vehicle:CityVehicle,ids:&sop_core::city_identity::CityIds,world:&impl Ground)->Result<(),RejectedVehicle>{
        let id=vehicle.id();
        let checked=(||{
            self.source_loose_room()?;
            if !vehicle.has_city_owner(ids)||self.indices.get(id.slot()as usize).is_none_or(Option::is_some){return Err(Error::Provider);}
            if self.loose.len()+self.reserved_returns()>=self.limits.loose {return Err(Error::Limit);}
            body_contact::validate(&vehicle.car).map_err(Error::Contact)?;
            if !native_car::ready(&vehicle.car,world,0.05){return Err(Error::Unready);}
            presentation::car_transform(&vehicle.car,&vehicle.support,world).map_err(|_|Error::Unready)
        })();
        let transform=match checked{Ok(t)=>t,Err(error)=>return Err(RejectedVehicle{error,vehicle})};
        self.indices[id.slot()as usize]=Some(self.loose.len());
        self.loose.push(LooseVehicle{vehicle,settled:false,held:false,transform:Some(transform),active:self.advanced,already_advanced:self.advanced});
        if self.advanced {self.active.push(id);}
        Ok(())
    }
    /// Same existing loose body/lease, removed in source splice order. No new
    /// ID/model/Physics or vacant placeholder body is created.
    pub fn take_for_control(&mut self, id: CityActorId) -> Result<ControlTransfer, Error> {
        self.return_phase()?;
        let i = self
            .indices
            .get(id.slot() as usize)
            .copied()
            .flatten()
            .ok_or(Error::MissingBody)?;
        let v = self.loose.get(i).ok_or(Error::MissingBody)?;
        if v.vehicle.id() != id {
            return Err(Error::MissingBody);
        }
        let reservation = self.reserve_slot(id, true)?;
        let v = self.loose.remove(i);
        self.indices[id.slot() as usize] = None;
        for (index, v) in self.loose.iter().enumerate().skip(i) {
            self.indices[v.vehicle.id().slot() as usize] = Some(index);
        }
        Ok(reservation.attach_with_state(
            v.vehicle,
            ReturnMotionState {
                settled: v.settled,
                transform: v.transform,
                held: v.held,
                active: v.active,
                source_index: Some(i),
                already_advanced: false,
            },
        ))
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
        let slot = self
            .indices
            .get(reservation.id.slot() as usize)
            .ok_or(Error::Limit)?;
        if slot.is_some() {
            return Err(Error::Provider);
        }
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
    pub(crate) fn return_cancelled_entry(
        &mut self,
        transfer: ControlTransfer,
    ) -> Result<(), RejectedTransfer> {
        self.return_controlled_ordered(transfer, true)
    }
    #[allow(
        clippy::result_large_err,
        reason = "Timed left retains its actual body and source insertion position"
    )]
    pub(crate) fn return_borrowed_loose(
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
        self.publish_return(transfer,original);
        Ok(())
    }
    pub(super) fn publish_return(&mut self,transfer:ControlTransfer,original:bool){
        let (vehicle, reservation, state) = transfer.into_parts();
        let i = if original {
            state.source_index.expect("preflight original insertion")
        } else {
            self.loose.len()
        };
        self.loose.insert(
            i,
            LooseVehicle {
                vehicle,
                settled: state.settled,
                held: false,
                transform: state.transform,
                active: state.already_advanced && state.active,
                already_advanced: state.already_advanced,
            },
        );
        for (index, v) in self.loose.iter().enumerate().skip(i) {
            self.indices[v.vehicle.id().slot() as usize] = Some(index)
        }
        drop(reservation);
    }
}
