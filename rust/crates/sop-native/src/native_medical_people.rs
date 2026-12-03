//! Actual global City leases, Source Medic policy and the same male10 visual
//! evaluator. Preparation owns no identity until the whole two-person exit is
//! ready. The shared City pool bounds detached crews; no local16 global cap.
use crate::native_medical_assets::Assets;
use sop_core::{
    ambulance::{self, Medic as Policy, MedicFrame, MedicalCar, PatientTarget, Phase},
    city_identity::{ActorCapacity, ActorLease, CityActorId, CityIds},
    network::{GraphBudget, GraphMemory, NetworkError, Point},
    play::Ground,
    support::Support,
};
use sop_world::models::avatar::AvatarController;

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
    pub controller: Box<AvatarController>,
    #[cfg(feature = "rapier-physics")]
    pub skin: Option<Box<crate::native_police::r2_bounds::Cache>>,
    _memory: GraphMemory,
}
pub(crate) struct Prepared {
    policy: Policy,
    support: Support,
    memo: Memo,
    controller: Box<AvatarController>,
    memory: GraphMemory,
}
impl Prepared {
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual two-person Source exit retains independent member/pose/support/patient and model owners"
    )]
    pub fn new(
        assets: &Assets,
        budget: &GraphBudget,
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
        // Existing PreparedAvatar validates this bound before returning its
        // controller. Keep cold credit until the real retained credit exists.
        let cold =
            budget.reserve_memory(256 * 1024 + std::mem::size_of::<Self>() + skin_bytes() + 256)?;
        let controller = Box::new(
            assets
                .medic
                .civilian_controller(0, 0)
                .map_err(|_| NetworkError::Invalid("actual medic uniform controller"))?,
        );
        let retained =
            std::mem::size_of::<Medic>() + controller.retained_bytes() + skin_bytes() + 256;
        let memory = budget.reserve_memory(retained)?;
        drop(cold);
        Ok(Self {
            policy,
            support,
            memo,
            controller,
            memory,
        })
    }
    pub fn adopt(self, ids: &CityIds, capacity: &mut ActorCapacity) -> Result<Medic, NetworkError> {
        let lease = ids.allocate_reserved(capacity)?;
        Ok(Medic {
            lease,
            policy: self.policy,
            support: self.support,
            memo: self.memo,
            controller: self.controller,
            #[cfg(feature = "rapier-physics")]
            skin: None,
            _memory: self.memory,
        })
    }
}
fn skin_bytes() -> usize {
    #[cfg(feature = "rapier-physics")]
    {
        std::mem::size_of::<crate::native_police::r2_bounds::Cache>()
            + 2 * std::mem::size_of::<usize>()
    }
    #[cfg(not(feature = "rapier-physics"))]
    {
        0
    }
}
impl Medic {
    pub fn id(&self) -> CityActorId {
        self.lease.id()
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
        self.refresh(ground)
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
        Ok(())
    }
}
