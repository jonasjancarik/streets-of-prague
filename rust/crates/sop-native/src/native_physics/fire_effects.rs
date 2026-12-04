//! Sealed Source fire effects on the SAME finite body after its sole step.
//! Changes of Source velocity are applied to that Rapier authority and then
//! read back without advancing Scene/controller sequence or a second solver.
use super::{actors::Key as ActorKey, *};
use rapier3d_f64::math::Vector;
use sop_core::{
    driving::Car,
    fire::{Burn, Key},
};
impl Scene {
    pub(super) fn fire_body(&self, epoch: u64, key: Key, car: &Car) -> Result<(Body, Vector), Error> {
        self.check_epoch(epoch)?;
        let r = self.r2.as_ref().ok_or(Error::ForeignSource)?;
        // Source fire callbacks are inside the retained post-solve prefix,
        // before its one final acknowledgement. A completed/old step cannot
        // receive a newly replayed Source effect.
        if !r.pending||r.last_step!=Some(self.steps)
            || car
                .external_motion
                .is_none_or(|m| m.owner != epoch || m.sequence != self.steps || !m.valid_wheels())
            || car.physical.is_some()
        {
            return Err(Error::ForeignSource);
        }
        match key {
            Key::Original => {
                let h = r.hatch.as_ref().ok_or(Error::ForeignSource)?;
                if !h.matches(car) {
                    return Err(Error::ForeignSource);
                }
                Ok((
                    Body {
                        body: h.body(),
                        collider: h.collider(),
                    },
                    h.source_reference(&self.backend),
                ))
            }
            Key::City(id) => {
                let h = if let Some(v) = r.owned.as_ref().filter(|v| v.id == id) {
                    &v.hatch
                } else {
                    &r.riders
                        .slots
                        .iter()
                        .flatten()
                        .find(|v| v.id == id)
                        .ok_or(Error::ForeignSource)?
                        .bike
                };
                if !h.matches(car)
                    || r.proxies
                        .snapshots()
                        .any(|s| s.key == ActorKey::Car(Some(id)))
                {
                    return Err(Error::ForeignSource);
                }
                Ok((
                    Body {
                        body: h.body(),
                        collider: h.collider(),
                    },
                    h.source_reference(&self.backend),
                ))
            }
        }
    }
    pub(super) fn refresh_fire_body(&mut self, epoch: u64, key: Key, car: &mut Car) -> Result<(), Error> {
        let r = self.r2.as_mut().ok_or(Error::ForeignSource)?;
        match key {
            Key::Original => {
                r.hatch
                    .as_mut()
                    .ok_or(Error::ForeignSource)?
                    .refresh_source_effect(&self.backend, epoch, car)?;
                r.last = Some(super::readback(car)?);
            }
            Key::City(id) => {
                let h = if let Some(v) = r.owned.as_mut().filter(|v| v.id == id) {
                    &mut v.hatch
                } else {
                    &mut r
                        .riders
                        .slots
                        .iter_mut()
                        .flatten()
                        .find(|v| v.id == id)
                        .ok_or(Error::ForeignSource)?
                        .bike
                };
                h.refresh_source_effect(&self.backend, epoch, car)?;
                if let Some(v)=r.owned.as_mut().filter(|v|v.id==id){v.last=Some(super::readback(car)?);}
            }
        }
        Ok(())
    }
    /// Full token key, actual Scene readback and Native Source stamp are all
    /// checked before mutating this body. The caller retains the token on IO
    /// holds and hands it here exactly once, in Source explode order.
    pub fn commit_source_burn(
        &mut self,
        proof: Burn,
        car: &mut Car,
        source_stamp: u64,
    ) -> Result<(), Error> {
        let epoch = u64::from(proof.epoch());
        let key = proof.key();
        let spin = proof.spin();
        if !spin.is_finite() || proof.stamp() != source_stamp || !proof.accepts(car) {
            return Err(Error::ForeignSource);
        }
        let (body, reference) = self.fire_body(epoch, key, car)?;
        let b = &mut self.backend.world.bodies[body.body];
        let omega = Vector::Y * spin;
        // Source w changes at its current reference point; preserve the SAME
        // point's linear velocity while updating Rapier's COM velocity.
        b.set_linvel(
            b.linvel() + omega.cross(b.center_of_mass() - reference),
            true,
        );
        b.set_angvel(b.angvel() + omega, true);
        self.refresh_fire_body(epoch, key, car)?;
        car.burn_from_source(proof)
            .map_err(|_| Error::ForeignSource)?;
        Ok(())
    }
    /// Actual Source blast callback only: it names an eligible real car, not
    /// every nearby Rapier prop, tree or rail body. No spatial blast is solved
    /// a second time and no additional contact receipt/impulse is invented.
    pub fn apply_source_fire_motion(
        &mut self,
        epoch: u64,
        key: Key,
        car: &mut Car,
        delta: [f64; 2],
        spin: f64,
    ) -> Result<(), Error> {
        if delta.into_iter().chain([spin]).any(|v| !v.is_finite()) {
            return Err(Error::Invalid);
        }
        let (body, reference) = self.fire_body(epoch, key, car)?;
        let b = &mut self.backend.world.bodies[body.body];
        let omega = Vector::Y * spin;
        b.set_linvel(
            b.linvel()
                + Vector::new(delta[0], 0., -delta[1])
                + omega.cross(b.center_of_mass() - reference),
            true,
        );
        b.set_angvel(b.angvel() + omega, true);
        self.refresh_fire_body(epoch, key, car)
    }
}
