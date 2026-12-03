//! Actual global City leases, Source Medic policy and the same male10 visual
//! evaluator. Preparation owns no identity until the whole two-person exit is
//! ready. The shared City pool bounds detached crews; no local16 global cap.
use crate::native_medical_assets::Assets;
use sop_core::{
    ambulance::{self, Medic as Policy, MedicFrame, MedicalCar, PatientTarget, Phase},
    city_identity::{ActorCapacity, ActorLease, CityActorId, CityIds},
    network::{GraphBudget, NetworkError, Point},
    play::Ground,
    support::Support,
};

#[derive(Clone, Copy)]
pub(crate) struct Memo {
    pub car: MedicalCar,
    pub patient: PatientTarget,
    pub phase: Phase,
    pub wrecked: bool,
    pub treated: f64,
    pub load: f64,
}
pub(crate) struct Medic {
    lease: ActorLease,
    pub policy: Policy,
    pub support: Support,
    pub memo: Memo,
    pub revision: u64,
}
pub(crate) struct Prepared {
    policy: Policy,
    support: Support,
    memo: Memo,
}
impl Prepared {
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual two-person Source exit retains independent member/pose/support/patient and model owners"
    )]
    pub fn new(
        assets: &Assets,
        member: u8,
        point: Point,
        spot: Point,
        support: Support,
        memo: Memo,
    ) -> Result<Self, NetworkError> {
        if support.height.is_none_or(|h| !h.is_finite()) {
            return Err(NetworkError::Invalid("medical actual exit support"));
        }
        let policy = Policy::new(member, point, memo.car.heading, spot)?;
        if assets.medic(member).clips.index("attend").is_none() {
            return Err(NetworkError::Invalid("actual medic attend action"));
        }
        Ok(Self {
            policy,
            support,
            memo,
        })
    }
    pub fn adopt(self, ids: &CityIds, capacity: &mut ActorCapacity) -> Result<Medic, NetworkError> {
        let lease = ids.allocate_reserved(capacity)?;
        Ok(Medic {
            lease,
            policy: self.policy,
            support: self.support,
            memo: self.memo,
            revision: 1,
        })
    }
}
impl Medic {
    fn changed(&mut self) -> Result<(), NetworkError> {
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or(NetworkError::Limit("medical pose revision"))?;
        Ok(())
    }
    pub fn knock(&mut self, velocity: Point) -> Result<(), NetworkError> {
        self.policy.knock(velocity)?;
        self.changed()
    }
    pub fn id(&self) -> CityActorId {
        self.lease.id()
    }
    pub(super) fn lease(&self) -> &ActorLease {
        &self.lease
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One Source person phase borrows actual policy, support, environment and shared RNG independently"
    )]
    pub fn step(
        &mut self,
        memo: Memo,
        rig_live: bool,
        me: Point,
        dt: f64,
        budget: &GraphBudget,
        world: &mut impl ambulance::FootEnvironment,
        ground: &impl Ground,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        self.memo = memo;
        self.policy.walk(
            MedicFrame {
                patient: memo.patient,
                car: memo.car,
                rig_live,
                wrecked: memo.wrecked,
                phase: memo.phase,
                treated: memo.treated,
                load: memo.load,
                me,
            },
            dt,
            budget,
            world,
            random,
        )?;
        self.refresh(ground)?;
        self.changed()
    }
    pub fn refresh(&mut self, ground: &impl Ground) -> Result<(), NetworkError> {
        let [x, y] = self.policy.point;
        if !ground.ready(x, y) {
            return Err(NetworkError::Invalid("medical foot support preparing"));
        }
        self.support.track(ground, x, y);
        if self.support.height.is_none_or(|h| !h.is_finite()) {
            return Err(NetworkError::Invalid("medical foot support preparing"));
        }
        Ok(())
    }
    pub fn push(&mut self, to: Point, ground: &impl Ground) -> Result<(), NetworkError> {
        if to.into_iter().any(|v| !v.is_finite()) || !ground.ready(to[0], to[1]) {
            return Err(NetworkError::Invalid("medical corrected support preparing"));
        }
        let mut support = self.support.clone();
        support.track(ground, to[0], to[1]);
        if support.height.is_none_or(|h| !h.is_finite()) {
            return Err(NetworkError::Invalid("medical corrected support preparing"));
        }
        self.policy.point = to;
        self.support = support;
        self.changed()
    }
}
