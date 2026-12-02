//! Private Source taken() splice, used only with the kept-at-busted witness.
use super::*;
impl NativeMotion {
    pub(crate) fn taken_ready(&self) -> Result<(), Error> {
        self.return_phase()
    }
    pub(crate) fn retire_taken(
        &mut self,
        id: CityActorId,
        owner: &ReturnOwner,
    ) -> Result<CityVehicle, Error> {
        if !owner.same(self) {
            return Err(Error::Provider);
        }
        self.return_phase()?;
        if self.return_slot.load(Ordering::Acquire) == id.encoded() {
            return Err(Error::Sequence);
        }
        let index = self.index(id).ok_or(Error::MissingBody)?;
        let body = self.loose.get(index).ok_or(Error::MissingBody)?;
        if body.vehicle.id() != id {
            return Err(Error::MissingBody);
        }
        let body = self.loose.remove(index);
        self.indices[id.slot() as usize] = None;
        for (i, body) in self.loose.iter().enumerate().skip(index) {
            self.indices[body.vehicle.id().slot() as usize] = Some(i);
        }
        Ok(body.vehicle)
    }
}
