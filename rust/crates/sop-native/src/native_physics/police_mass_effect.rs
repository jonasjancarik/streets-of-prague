//! Parameter-only Source response effects inside the existing solved prefix.
//! Presolve contacts keep their original mass/impulse/stamp; no second step or
//! collision pass is permitted here.
use super::*;
impl Scene {
    pub fn sync_police_roadblock_mass(
        &mut self,
        effect: sop_core::police::roadblock::MassEffect,
        car: &Car,
    ) -> Result<(), Error> {
        let (key, id) = effect.owner();
        let epoch = u64::from(key.epoch);
        self.check_epoch(epoch)?;
        if !effect.authenticates(car) {
            return Err(Error::ForeignSource);
        }
        let r = self.r2.as_mut().ok_or(Error::ForeignSource)?;
        if !r.pending || r.last_step != Some(self.steps) {
            return Err(Error::ForeignSource);
        }
        let controller = if let Some(owned) = r.owned.as_mut().filter(|v| v.id == id) {
            Some(&mut owned.hatch)
        } else {
            r.riders
                .slots
                .iter_mut()
                .flatten()
                .find(|v| v.id == id)
                .map(|v| &mut v.bike)
        };
        let Some(controller) = controller else {
            // A genuine new offscreen Source constructor has not entered the
            // local finite envelope. It has no body whose mass could change.
            if car.external_motion.is_some()
                || r.proxies
                    .snapshots()
                    .any(|s| s.key == actors::Key::Car(Some(id)))
            {
                return Err(Error::ForeignSource);
            }
            return Ok(());
        };
        if car.physical.is_some()
            || car.external_motion.is_none_or(|m| {
                m.owner != epoch
                    || m.sequence != self.steps
                    || m.wheel_count != 4
                    || !m.valid_wheels()
            })
        {
            return Err(Error::ForeignSource);
        }
        controller.sync_roadblock_transition(effect, &mut self.backend, car, epoch, id)
    }
}
