//! Actual detached Source firefighter identities. All three members are
//! prepared before any City lease or aboard flag changes; the local24 skin
//! envelope is independent of this global City population owner.
use crate::native_fire_assets::Assets;
use sop_core::{
    brigade::{self, EngineCar, Fighter as Policy, FighterFrame, Phase, Target},
    city_identity::{ActorCapacity, ActorLease, CityActorId, CityIds},
    network::{NetworkError, Point},
    play::Ground,
    support::Support,
};
#[derive(Clone, Copy)]
pub(crate) struct Memo {
    pub car: EngineCar,
    pub target: Target,
    pub phase: Phase,
    pub wrecked: bool,
    pub time: f64,
}
pub(crate) struct Fighter {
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
    pub fn new(
        assets: &Assets,
        member: u8,
        point: Point,
        spot: Point,
        support: Support,
        memo: Memo,
    ) -> Result<Self, NetworkError> {
        if support.height.is_none_or(|h| !h.is_finite()) || member >= 3 {
            return Err(NetworkError::Invalid("fire actual exit support/member"));
        }
        let role = assets.fighter(member);
        if !["hose", "hosewalk"]
            .into_iter()
            .all(|n| role.clips.index(n).is_some())
        {
            return Err(NetworkError::Invalid("actual firefighter hose actions"));
        }
        Ok(Self {
            policy: Policy::new(member, point, memo.car.heading, spot)?,
            support,
            memo,
        })
    }
    pub fn adopt(
        self,
        ids: &CityIds,
        capacity: &mut ActorCapacity,
    ) -> Result<Fighter, NetworkError> {
        Ok(Fighter {
            lease: ids.allocate_reserved(capacity)?,
            policy: self.policy,
            support: self.support,
            memo: self.memo,
            revision: 1,
        })
    }
}
impl Fighter {
    pub fn id(&self) -> CityActorId {
        self.lease.id()
    }
    pub(super) fn lease(&self) -> &ActorLease {
        &self.lease
    }
    fn changed(&mut self) -> Result<(), NetworkError> {
        self.revision = self
            .revision
            .checked_add(1)
            .ok_or(NetworkError::Limit("fire Source pose revision"))?;
        Ok(())
    }
    pub fn knock(&mut self, velocity: Point) -> Result<(), NetworkError> {
        self.policy.knock(velocity)?;
        self.changed()
    }
    #[allow(clippy::too_many_arguments,reason="Actual Source person, environment, support and shared RNG remain separately borrowed")]
    pub fn step(
        &mut self,
        memo: Memo,
        engine_live: bool,
        me: Point,
        dt: f64,
        world: &mut impl brigade::FootEnvironment,
        ground: &impl Ground,
        random: &mut impl FnMut() -> f64,
    ) -> Result<Option<(sop_core::fire::Key, f64)>, NetworkError> {
        self.memo = memo;
        let douse = self.policy.walk(
            FighterFrame {
                target: memo.target,
                car: memo.car,
                engine_live,
                wrecked: memo.wrecked,
                phase: memo.phase,
                time: memo.time,
                me,
            },
            dt,
            world,
            random,
        )?;
        self.refresh(ground)?;
        self.changed()?;
        Ok(douse)
    }
    pub fn refresh(&mut self, ground: &impl Ground) -> Result<(), NetworkError> {
        let [x, y] = self.policy.point;
        if !ground.ready(x, y) {
            return Err(NetworkError::Invalid("fire foot support preparing"));
        }
        self.support.track(ground, x, y);
        if self.support.height.is_none_or(|h| !h.is_finite()) {
            return Err(NetworkError::Invalid("fire foot support preparing"));
        }
        Ok(())
    }
    pub fn push(&mut self, to: Point, ground: &impl Ground) -> Result<(), NetworkError> {
        if to.into_iter().any(|v| !v.is_finite()) || !ground.ready(to[0], to[1]) {
            return Err(NetworkError::Invalid("fire corrected support preparing"));
        }
        let mut support = self.support.clone();
        support.track(ground, to[0], to[1]);
        if support.height.is_none_or(|h| !h.is_finite()) {
            return Err(NetworkError::Invalid("fire corrected support preparing"));
        }
        self.policy.point = to;
        self.support = support;
        self.changed()
    }
}
