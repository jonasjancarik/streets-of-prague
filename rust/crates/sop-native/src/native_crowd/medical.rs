//! Ambulance callbacks target the existing actual Crowd patient and retirement
//! witnesses. They allocate no person/lease and never manufacture a replacement.
use super::*;
use sop_core::ambulance::PatientTarget;

impl NativeCrowd {
    pub(crate) fn medical_patients(
        &self,
        me: [f64; 2],
    ) -> impl Iterator<Item = PatientTarget> + '_ {
        self.core
            .people()
            .iter()
            .filter(move |p| PatientTarget::needs_call(p.person(), me))
            .map(|p| PatientTarget::from_person(p.id(), p.person()))
    }
    pub(crate) fn medical_patient(&self, id: CityActorId) -> Option<PatientTarget> {
        self.core
            .people()
            .iter()
            .find(|p| p.id() == id)
            .map(|p| PatientTarget::from_person(id, p.person()))
    }
    pub(crate) fn medical_revive(&mut self, id: CityActorId) -> Result<bool, NetworkError> {
        if !self.core.people().iter().any(|p| p.id() == id) {
            return Ok(false);
        }
        self.core.revive(id)?;
        self.prepared = false;
        Ok(true)
    }
    pub(crate) fn medical_carry(
        &mut self,
        id: CityActorId,
        point: Option<[f64; 2]>,
        heading: Option<f64>,
        ground: &impl Ground,
    ) -> Result<bool, NetworkError> {
        let Some(actual) = self.core.people().iter().find(|p| p.id() == id) else {
            return Ok(false);
        };
        let mut support = actual.person().support.clone();
        if let Some([x, y]) = point {
            if !ground.ready(x, y) {
                return Err(NetworkError::Invalid("medical patient support preparing"));
            }
            support.track(ground, x, y);
            if support.height.is_none_or(|h| !h.is_finite()) {
                return Err(NetworkError::Invalid("medical patient support preparing"));
            }
        }
        if !self.core.carry_patient(id, point, heading)? {
            return Ok(false);
        }
        *self
            .core
            .people_mut()
            .iter_mut()
            .find(|p| p.id() == id)
            .unwrap()
            .support_mut() = support;
        self.prepared = false;
        Ok(true)
    }
}
