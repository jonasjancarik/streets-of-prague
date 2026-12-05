//! An actual host Scene stop, never a Source save or a replacement mover.
use super::{Car, ExternalMotion};
use crate::{
    city_identity::CityActorId,
    network::{GraphBudget, GraphMemory, NetworkError},
};
use std::{
    mem::size_of,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
};
#[derive(Debug)]
pub(super) struct Stopped {
    key: u64,
    from: u32,
    to: u32,
    motion: ExternalMotion,
    state: [f64; 22],
    reference_up: f64,
    claim: AtomicU8,
    _memory: GraphMemory,
}
/// Non-Clone preparation. Ordinary Car clones share the same once-only claim.
pub struct StoppedExternal(Arc<Stopped>);
fn key(id: Option<CityActorId>) -> u64 {
    id.map_or(0, CityActorId::encoded)
}
fn state(c: &Car) -> [f64; 22] {
    let mut out = [0.; 22];
    out[..10].copy_from_slice(&[
        c.x,
        c.y,
        c.h,
        c.vx,
        c.vy,
        c.w,
        c.pitch,
        c.roll,
        c.lean(),
        c.mass(),
    ]);
    out[10..13].copy_from_slice(&c.origin);
    for i in 0..3 {
        out[13 + i * 3..16 + i * 3].copy_from_slice(&c.axes[i]);
    }
    out
}
impl Car {
    pub fn unconsumed_external_stop(&self, id: Option<CityActorId>) -> bool {
        self.external_stop
            .as_ref()
            .is_some_and(|s| self.stopped_external_matches(id, u64::from(s.to)))
    }
    pub fn requires_external_import(&self) -> bool {
        self.external_stop.is_some()
    }
    pub fn stopped_external_matches(&self, id: Option<CityActorId>, epoch: u64) -> bool {
        self.external_stop.as_ref().is_some_and(|s| {
            s.key == key(id)
                && u64::from(s.to) == epoch
                && s.claim.load(Ordering::Acquire) == 0
                && self.external_motion == Some(s.motion)
                && state(self) == s.state
                && self.physical.is_none()
        })
    }
    pub fn stopped_reference_up(&self, id: Option<CityActorId>, epoch: u64) -> Option<f64> {
        self.stopped_external_matches(id, epoch)
            .then(|| self.external_stop.as_ref().unwrap().reference_up)
    }
    pub fn external_stop_preflight(
        &self,
        id: Option<CityActorId>,
        old: u64,
        next: u64,
    ) -> Result<(), NetworkError> {
        let old = u32::try_from(old).map_err(|_| NetworkError::Invalid("stopped Scene epoch"))?;
        let next = u32::try_from(next).map_err(|_| NetworkError::Invalid("stopped Scene epoch"))?;
        if old.checked_add(1) != Some(next) || next == 0 {
            return Err(NetworkError::Invalid("stopped Scene transition"));
        }
        if let Some(s) = &self.external_stop {
            if s.to != old
                || s.key != key(id)
                || s.claim.load(Ordering::Acquire) != 0
                || self.external_motion != Some(s.motion)
                || state(self) != s.state
            {
                return Err(NetworkError::Invalid(
                    "stopped import already consumed or changed",
                ));
            }
        } else if self.external_motion.is_some_and(|m| {
            m.owner != u64::from(old)
                || !m.valid_wheels()
                || !m
                    .linear_velocity
                    .into_iter()
                    .chain(m.angular_velocity)
                    .all(f64::is_finite)
        }) {
            return Err(NetworkError::Invalid("stopped actual readback"));
        }
        if self.external_motion.is_some() && self.physical.is_some() {
            return Err(NetworkError::Invalid("stopped mixed physical authorities"));
        }
        if !state(self).into_iter().all(f64::is_finite) {
            return Err(NetworkError::Invalid("stopped finite Car state"));
        }
        if let Some(b) = self.source_burn {
            b.rebind(
                self,
                old,
                next,
                id.map_or(crate::fire::Key::Original, crate::fire::Key::City),
            )?;
        }
        if let Some(b) = self.source_roadblock {
            b.rebind(
                self,
                old,
                next,
                id.ok_or(NetworkError::Invalid("stopped block City owner"))?,
            )?;
        }
        Ok(())
    }
    pub fn prepare_external_stop(
        &self,
        budget: &GraphBudget,
        id: Option<CityActorId>,
        old: u64,
        next: u64,
        reference_up: Option<f64>,
    ) -> Result<Option<StoppedExternal>, NetworkError> {
        self.external_stop_preflight(id, old, next)?;
        let Some(motion) = self.external_motion else {
            return Ok(None);
        };
        let reference_up = reference_up
            .unwrap_or_else(|| self.external_stop.as_ref().map_or(0., |s| s.reference_up));
        if !reference_up.is_finite()
            || !(0. ..=self.dimensions().height).contains(&reference_up)
            || self
                .external_stop
                .as_ref()
                .is_some_and(|s| s.reference_up != reference_up)
        {
            return Err(NetworkError::Invalid("stopped actual Source reference"));
        }
        let memory = budget.reserve_memory(size_of::<Stopped>() + 2 * size_of::<usize>())?;
        Ok(Some(StoppedExternal(Arc::new(Stopped {
            key: key(id),
            from: self.external_stop.as_ref().map_or(old as u32, |s| s.from),
            to: next as u32,
            motion,
            state: state(self),
            reference_up,
            claim: AtomicU8::new(0),
            _memory: memory,
        }))))
    }
    pub fn external_stop_matches_plan(
        &self,
        p: &StoppedExternal,
        id: Option<CityActorId>,
        old: u64,
        next: u64,
    ) -> bool {
        self.external_stop_preflight(id, old, next).is_ok()
            && p.0.key == key(id)
            && u64::from(p.0.to) == next
            && self.external_motion == Some(p.0.motion)
            && state(self) == p.0.state
            && p.0.claim.load(Ordering::Acquire) == 0
    }
    pub fn apply_external_stop(
        &mut self,
        p: Option<StoppedExternal>,
        id: Option<CityActorId>,
        old: u64,
        next: u64,
    ) -> Result<(), NetworkError> {
        self.external_stop_preflight(id, old, next)?;
        if self.external_motion.is_some() != p.is_some()
            || p.as_ref()
                .is_some_and(|p| !self.external_stop_matches_plan(p, id, old, next))
        {
            return Err(NetworkError::Invalid("foreign stopped import preparation"));
        }
        if let Some(s) = self.external_stop.take() {
            s.claim.store(2, Ordering::Release);
        }
        self.external_stop = p.map(|p| p.0);
        if let Some(b) = self.source_burn {
            self.source_burn = Some(b.rebind(
                self,
                old as u32,
                next as u32,
                id.map_or(crate::fire::Key::Original, crate::fire::Key::City),
            )?);
        }
        if let Some(b) = self.source_roadblock {
            self.source_roadblock = Some(b.rebind(
                self,
                old as u32,
                next as u32,
                id.ok_or(NetworkError::Invalid("stopped block City owner"))?,
            )?);
        }
        Ok(())
    }
    /// Call only after this exact new body and its queries exist. Failure drops
    /// that unpublished body; a cloned old Car cannot consume a second claim.
    pub fn claim_external_stop(
        &self,
        id: Option<CityActorId>,
        epoch: u64,
    ) -> Result<(), NetworkError> {
        if !self.stopped_external_matches(id, epoch) {
            return Err(NetworkError::Invalid("foreign or replayed stopped import"));
        }
        self.external_stop
            .as_ref()
            .unwrap()
            .claim
            .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| NetworkError::Invalid("stopped import already consumed"))?;
        Ok(())
    }
    pub fn finish_external_stop(
        &mut self,
        id: Option<CityActorId>,
        epoch: u64,
    ) -> Result<(), NetworkError> {
        if let Some(s) = &self.external_stop {
            if s.key != key(id)
                || u64::from(s.to) != epoch
                || s.claim.load(Ordering::Acquire) != 1
                || self
                    .external_motion
                    .is_none_or(|m| m.owner != epoch || m.sequence == 0)
            {
                return Err(NetworkError::Invalid(
                    "stopped import fresh readback absent",
                ));
            }
            self.external_stop = None;
        }
        Ok(())
    }
    pub const fn external_stop_bytes() -> usize {
        size_of::<Stopped>() + 2 * size_of::<usize>()
    }
}
