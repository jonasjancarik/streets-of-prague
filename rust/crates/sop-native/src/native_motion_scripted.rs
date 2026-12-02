//! One real Police.update return, after loose advancement/before its snapshot.
//! Normal input/restore returns retain their strict original phase contract.
use super::*;
#[derive(Debug)]
pub struct PreSnapshotReturn {
    owner: Arc<AtomicU64>,
    generation: u64,
    epoch: u64,
    stamp: u64,
    id: CityActorId,
}
impl NativeMotion {
    pub(crate) fn source_frame_stamp(&self)->Option<u64>{(self.advanced&&!self.standing_pending&&self.fatal.is_none()).then_some(self.phase_generation)}
    pub(crate) fn pre_snapshot_return(
        &self,
        epoch: u64,
        stamp: u64,
        id: CityActorId,
    ) -> Result<PreSnapshotReturn, Error> {
        let permit = PreSnapshotReturn {
            owner: self.return_slot.clone(),
            generation: self.phase_generation,
            epoch,
            stamp,
            id,
        };
        self.pre_snapshot_ready(&permit, epoch, stamp, id)?;
        Ok(permit)
    }
    pub(crate) fn pre_snapshot_ready(
        &self,
        permit: &PreSnapshotReturn,
        epoch: u64,
        stamp: u64,
        id: CityActorId,
    ) -> Result<(), Error> {
        if self.fatal.is_some()
            || !self.advanced
            || self.standing_pending
            || self.scripted_return.is_some()
            || permit.epoch != epoch
            || epoch == 0
            || permit.stamp != stamp
            || permit.generation != self.phase_generation
            || permit.id != id
            || !Arc::ptr_eq(&permit.owner, &self.return_slot)
            || self.return_slot.load(Ordering::Acquire) != id.encoded()
        {
            return Err(Error::Sequence);
        }
        if self.loose.len() >= self.limits.loose || self.active.len() >= self.active.capacity() {
            return Err(Error::Limit);
        }
        if self
            .indices
            .get(id.slot() as usize)
            .is_none_or(Option::is_some)
            || self.active.contains(&id)
            || self.loose.iter().any(|v| v.vehicle.id() == id)
        {
            return Err(Error::Provider);
        }
        Ok(())
    }
    #[allow(
        clippy::result_large_err,
        reason = "Refusal retains the actual body and its reserved return"
    )]
    pub(crate) fn return_before_snapshot(
        &mut self,
        mut transfer: ControlTransfer,
        permit: PreSnapshotReturn,
        epoch: u64,
        stamp: u64,
        original: bool,
    ) -> Result<(), RejectedTransfer> {
        let result = (|| {
            self.pre_snapshot_ready(&permit, epoch, stamp, transfer.vehicle().id())?;
            if !Arc::ptr_eq(&transfer.reservation.owner, &self.return_slot)
                || transfer.reservation.id() != permit.id
            {
                return Err(Error::Provider);
            }
            if original
                && transfer
                    .state
                    .source_index
                    .is_none_or(|i| i > self.loose.len())
            {
                return Err(Error::Sequence);
            }
            if transfer.state.transform.is_none() {
                return Err(Error::MissingBody);
            }
            body_contact::validate(&transfer.vehicle.car).map_err(Error::Contact)
        })();
        if let Err(error) = result {
            return Err(RejectedTransfer { error, transfer });
        }
        let id = permit.id;
        transfer.state.active = true;
        transfer.state.already_advanced = true;
        self.publish_return(transfer, original);
        let insertion = self.index(id).expect("published same body");
        let active = self
            .active
            .iter()
            .take_while(|&&id| self.index(id).is_some_and(|i| i < insertion))
            .count();
        self.active.insert(active, id);
        self.scripted_return = Some(id);
        Ok(())
    }
    pub(super) fn consume_scripted_return(&mut self) -> Result<(), Error> {
        if let Some(id) = self.scripted_return.take() {
            let i = self.index(id).ok_or(Error::Provider)?;
            self.loose[i].already_advanced = false;
        }
        Ok(())
    }
}
