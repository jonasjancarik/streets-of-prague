//! One movement algorithm, with an explicitly partial legacy view and a fully
//! prepared ordinary Physical view. No native producer is supplied here.
use super::{Car, Contact, Impact, ImpactKind, MotionError, MotionWorld, PlayerInput, Role};
use crate::{
    driving::bridge,
    physical::{Landing, LiveRimInput, Rim, RimError, RimLimits},
    play::Ground,
    support::Overboard,
    tree_escape::Trunk,
};
use std::cell::Cell;

pub trait LiveMotionWorld: MotionWorld {
    type Height: Ground;
    /// Full potential solver/movement/collision/egress footprint and all actual
    /// producers must be leased before this returns. Failure is still clean.
    fn prepare_live(&mut self, car: &Car, input: PlayerInput) -> Result<(), MotionError>;
    /// Copy this actual Car overboard state to external Support, THEN track.
    fn track_live(&mut self, car: &Car, overboard: Option<Overboard>) -> Result<(), bridge::Error>;
    /// Owned handle for the solver phase only. Source view.height reads level,
    /// which Physical does not mutate before publish/handoff. None certifies
    /// the source callback is absent; missing data must return an error.
    fn physical_height(&mut self, car: &Car) -> Result<Option<Self::Height>, bridge::Error>;
    fn has_rim(&self) -> bool;
    fn has_water(&self) -> bool;
    /// Certified source callback presence, never inferred from missing tiles.
    fn has_trunks(&self) -> bool;
    /// Genuinely raw grid.at, BEFORE core tree identity/rim exemptions.
    fn raw_at_live(&self, car: &Car, x: f64, y: f64) -> Result<u8, bridge::Error>;
    /// Actual source object alias at this cell/current actor level. None means
    /// ready with no unique owner; unavailable producer data is an error.
    /// Source TileWorld.view uses exact level Some(0), including undefined != 0.
    fn trunk_at_live(&self, car: &Car, x: f64, y: f64) -> Result<Option<&Trunk>, bridge::Error>;
    fn height_live(&self, car: &Car, x: f64, y: f64) -> Result<Option<f64>, bridge::Error>;
    fn rim_live(&self, car: &Car, x: f64, y: f64) -> Result<Option<Rim>, bridge::Error>;
    fn water_live(&self, car: &Car, x: f64, y: f64) -> Result<Option<f64>, bridge::Error>;
    fn surface_live(&self, car: &Car) -> Result<bridge::Surface, bridge::Error>;
    /// Apply exact historical level/gz/_tx/_ty and clear Support.overboard.
    /// Do not call Support::place or query a replacement shore height.
    fn restore_shore_live(&mut self, car: &Car, shore: bridge::Shore) -> Result<(), bridge::Error>;
}
#[derive(Default)]
pub(super) struct Collision {
    ignored: Option<Trunk>,
    seeking: bool,
}
pub(super) trait Context {
    fn prepare(&mut self, car: &Car, input: PlayerInput) -> Result<(), MotionError>;
    fn has_height(&self) -> bool;
    fn height(&self, car: &Car, x: f64, y: f64) -> Result<f64, MotionError>;
    fn collision(&self, car: &Car) -> Collision;
    fn at(&self, car: &Car, x: f64, y: f64, filter: &Collision) -> Result<u8, MotionError>;
    fn outline_hit(
        &mut self,
        car: &mut Car,
        x: f64,
        y: f64,
        filter: &Collision,
    ) -> Result<(), MotionError>;
    fn velocity(
        &mut self,
        car: &mut Car,
        input: PlayerInput,
    ) -> Result<Option<Landing>, MotionError>;
    fn after_motion(
        &mut self,
        car: &mut Car,
        input: PlayerInput,
    ) -> Result<Option<bridge::Step>, MotionError>;
    fn furniture(&mut self, car: &mut Car);
    fn glass(&mut self, car: &mut Car);
    fn posts(&mut self, car: &mut Car) -> f64;
    fn fences(&mut self, car: &mut Car) -> (f64, ImpactKind);
    fn tree_begin(&mut self, car: &mut Car, direction: f64);
    fn tree_end(&mut self, car: &mut Car, dt: f64);
    fn knock(&mut self, car: &mut Car, contact: Contact);
    fn crash(&mut self, car: &Car, impact: Impact);
}
macro_rules! observers {
    () => {
        fn furniture(&mut self, car: &mut Car) {
            self.world.furniture(car);
        }
        fn glass(&mut self, car: &mut Car) {
            self.world.glass(car);
        }
        fn posts(&mut self, car: &mut Car) -> f64 {
            self.world.posts(car)
        }
        fn fences(&mut self, car: &mut Car) -> (f64, ImpactKind) {
            self.world.fences(car)
        }
        fn tree_begin(&mut self, car: &mut Car, direction: f64) {
            self.world.tree_begin(car, direction);
        }
        fn tree_end(&mut self, car: &mut Car, dt: f64) {
            self.world.tree_end(car, dt);
        }
        fn knock(&mut self, car: &mut Car, contact: Contact) {
            self.world.knock(car, contact);
        }
        fn crash(&mut self, car: &Car, impact: Impact) {
            self.world.crash(car, impact);
        }
    };
}
pub(super) struct Legacy<'a, W> {
    pub world: &'a mut W,
}
impl<W: MotionWorld> Context for Legacy<'_, W> {
    fn prepare(&mut self, car: &Car, input: PlayerInput) -> Result<(), MotionError> {
        self.world.prepare(car, input.dt)
    }
    fn has_height(&self) -> bool {
        self.world.has_height()
    }
    fn height(&self, _: &Car, x: f64, y: f64) -> Result<f64, MotionError> {
        Ok(self.world.height(x, y))
    }
    fn collision(&self, _: &Car) -> Collision {
        Collision::default()
    }
    fn at(&self, car: &Car, x: f64, y: f64, _: &Collision) -> Result<u8, MotionError> {
        Ok(self.world.at(car, x, y))
    }
    fn outline_hit(
        &mut self,
        _: &mut Car,
        _: f64,
        _: f64,
        _: &Collision,
    ) -> Result<(), MotionError> {
        Ok(())
    }
    fn velocity(
        &mut self,
        car: &mut Car,
        input: PlayerInput,
    ) -> Result<Option<Landing>, MotionError> {
        car.velocity_contact_on(
            input.controls,
            &super::PhysicalHeight(&*self.world),
            input.dt,
            input.conditions,
        )
        .map_err(velocity_error)
    }
    fn after_motion(
        &mut self,
        car: &mut Car,
        _: PlayerInput,
    ) -> Result<Option<bridge::Step>, MotionError> {
        if car.physical.is_some() && self.has_height() {
            self.world.height(car.x, car.y);
        }
        Ok(None)
    }
    observers!();
}
fn velocity_error(e: crate::driving::VelocityError) -> MotionError {
    use crate::driving::VelocityError as E;
    match e {
        E::Bridge(e) => MotionError::Bridge(e),
        E::RequiresFourWheel | E::RolloverActive => MotionError::Controller,
        E::Damage(e) => MotionError::Damage(e),
        E::Rim(e) => MotionError::Rim(e),
    }
}
pub(super) struct Live<'a, W> {
    pub world: &'a mut W,
    pub admitted: bool,
    pub solver: bool,
    pub role: Role,
}
struct CheckedHeight<H> {
    inner: Option<H>,
    invalid: Cell<bool>,
}
impl<H: Ground> Ground for CheckedHeight<H> {
    fn height(&self, x: f64, y: f64) -> f64 {
        if self.invalid.get() {
            return f64::NAN;
        }
        if !x.is_finite() || !y.is_finite() {
            self.invalid.set(true);
            return f64::NAN;
        }
        let z = self.inner.as_ref().map_or(0., |h| h.height(x, y));
        if !z.is_finite() {
            self.invalid.set(true);
        }
        z
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.inner.as_ref().is_some_and(|h| h.solid(x, y))
    }
}
fn rim_error(e: bridge::Error) -> RimError {
    match e {
        bridge::Error::Unready => RimError::Unready,
        bridge::Error::Limit => RimError::Limit,
        bridge::Error::Fatal(bridge::Fault::Unready) => {
            RimError::Fatal(crate::physical::RimFault::Unready)
        }
        bridge::Error::Fatal(bridge::Fault::Limit) => {
            RimError::Fatal(crate::physical::RimFault::Limit)
        }
        _ => RimError::Invalid,
    }
}
fn valid_rim(r: Rim) -> Result<Rim, bridge::Error> {
    if let Rim::Wall { top, foot, nx, ny } = r
        && (![top, foot, nx, ny].into_iter().all(f64::is_finite)
            || top < foot
            || (crate::interaction::distance(nx, ny) - 1.).abs() > 1e-6)
    {
        return Err(bridge::Error::Invalid);
    }
    Ok(r)
}
impl<W: LiveMotionWorld> Context for Live<'_, W> {
    fn prepare(&mut self, car: &Car, input: PlayerInput) -> Result<(), MotionError> {
        if self.solver
            && let Some(roll) = car.rollover()
        {
            roll.substeps(input.dt, input.limits.rollover_substeps)
                .map_err(MotionError::Rollover)?;
        }
        if self.solver
            && car.rollover().is_none()
            && self.world.has_rim()
            && crate::physical::Physics::rim_query_bound(car.dimensions(), input.dt)
                .map_err(MotionError::Rim)?
                > input.limits.rim_queries
        {
            return Err(MotionError::Limit);
        }
        self.world.prepare_live(car, input)?;
        self.admitted = true;
        self.world
            .track_live(car, car.bridge().and_then(|b| b.snapshot().overboard))
            .map_err(MotionError::Bridge)
    }
    fn has_height(&self) -> bool {
        self.world.has_height()
    }
    fn height(&self, car: &Car, x: f64, y: f64) -> Result<f64, MotionError> {
        let z = self
            .world
            .height_live(car, x, y)
            .map_err(MotionError::Bridge)?
            .ok_or(MotionError::Bridge(bridge::Error::Unready))?;
        if !z.is_finite() {
            return Err(MotionError::Bridge(bridge::Error::Invalid));
        }
        Ok(z)
    }
    fn collision(&self, car: &Car) -> Collision {
        if self.role == Role::Player
            && self.world.has_trunks()
            && let Some(escape) = car.tree_escape.as_ref()
        {
            Collision {
                ignored: escape.ignored().cloned(),
                seeking: escape.seeking(),
            }
        } else {
            Collision::default()
        }
    }
    fn at(&self, car: &Car, x: f64, y: f64, filter: &Collision) -> Result<u8, MotionError> {
        let raw = self
            .world
            .raw_at_live(car, x, y)
            .map_err(MotionError::Bridge)?;
        if raw == 0 {
            return Ok(0);
        }
        if let Some(ignored) = filter.ignored.as_ref()
            && self
                .world
                .trunk_at_live(car, x, y)
                .map_err(MotionError::Bridge)?
                .is_some_and(|trunk| ignored.same(trunk))
        {
            return Ok(0);
        }
        if let Some(ph) = car.physical.as_ref()
            && self.world.has_rim()
        {
            let r = self
                .world
                .rim_live(car, x, y)
                .map_err(MotionError::Bridge)?
                .ok_or(MotionError::Bridge(bridge::Error::Unready))?;
            let r = valid_rim(r).map_err(MotionError::Bridge)?;
            let open = match r {
                Rim::Clear => false,
                Rim::Air => true,
                Rim::Wall { top, .. } => {
                    car.bridge()
                        .is_some_and(|b| b.snapshot().overboard.is_some())
                        || ph.low_at(x, y) > top - 0.15
                }
            };
            if open {
                return Ok(0);
            }
        }
        Ok(raw)
    }
    fn outline_hit(
        &mut self,
        car: &mut Car,
        x: f64,
        y: f64,
        filter: &Collision,
    ) -> Result<(), MotionError> {
        if filter.seeking {
            let trunk = self
                .world
                .trunk_at_live(car, x, y)
                .map_err(MotionError::Bridge)?;
            if let Some(escape) = car.tree_escape.as_mut() {
                escape.hit(trunk);
            }
        }
        Ok(())
    }
    fn velocity(
        &mut self,
        car: &mut Car,
        input: PlayerInput,
    ) -> Result<Option<Landing>, MotionError> {
        let inner = self
            .world
            .physical_height(car)
            .map_err(MotionError::Bridge)?;
        if inner.is_some() != self.world.has_height() {
            return Err(MotionError::Bridge(bridge::Error::Unready));
        }
        let height = CheckedHeight {
            inner,
            invalid: Cell::new(false),
        };
        let mut callback = |actor: &Car, x, y| {
            if height.invalid.get() {
                return Err(RimError::Invalid);
            }
            self.world
                .rim_live(actor, x, y)
                .map_err(rim_error)?
                .ok_or(RimError::Unready)
        };
        let has_rim = self.world.has_rim();
        let result = car
            .velocity_contact_live_rims_on(
                input.controls,
                &height,
                input.dt,
                input.conditions,
                LiveRimInput {
                    callback: if has_rim { Some(&mut callback) } else { None },
                    limits: RimLimits {
                        queries: input.limits.rim_queries,
                    },
                },
            )
            .map_err(velocity_error);
        if height.invalid.get() {
            return Err(MotionError::Bridge(bridge::Error::Invalid));
        }
        result
    }
    fn after_motion(
        &mut self,
        car: &mut Car,
        input: PlayerInput,
    ) -> Result<Option<bridge::Step>, MotionError> {
        if car.physical.is_none() {
            return Ok(None);
        }
        let step = car
            .over_side(&mut BridgeAdapter(&mut *self.world), input.touch_driving)
            .map_err(MotionError::Bridge)?;
        if let Some(shore) = step.shore {
            self.world
                .restore_shore_live(car, shore)
                .map_err(MotionError::Bridge)?;
        }
        Ok(Some(step))
    }
    observers!();
}
struct BridgeAdapter<'a, W>(&'a mut W);
impl<W: LiveMotionWorld> bridge::World for BridgeAdapter<'_, W> {
    fn prepare(&mut self, _: &Car) -> Result<(), bridge::Error> {
        Ok(())
    } // Outer full footprint is already prepared.
    fn surface(&mut self, car: &Car) -> Result<bridge::Surface, bridge::Error> {
        self.0.surface_live(car)
    }
    fn height(&mut self, car: &Car, x: f64, y: f64) -> Result<Option<f64>, bridge::Error> {
        if !self.0.has_height() {
            return Ok(None);
        }
        self.0
            .height_live(car, x, y)?
            .ok_or(bridge::Error::Unready)
            .map(Some)
    }
    fn rim(&mut self, car: &Car, x: f64, y: f64) -> Result<Option<Rim>, bridge::Error> {
        if !self.0.has_rim() {
            return Ok(None);
        }
        self.0
            .rim_live(car, x, y)?
            .ok_or(bridge::Error::Unready)
            .map(Some)
    }
    fn water(&mut self, car: &Car, x: f64, y: f64) -> Result<Option<f64>, bridge::Error> {
        if !self.0.has_water() {
            return Ok(None);
        }
        self.0
            .water_live(car, x, y)?
            .ok_or(bridge::Error::Unready)
            .map(Some)
    }
}
pub(super) fn fatal_cause(error: MotionError) -> bridge::Fault {
    match error {
        MotionError::Unready | MotionError::Bridge(bridge::Error::Unready) => {
            bridge::Fault::Unready
        }
        MotionError::Limit | MotionError::Bridge(bridge::Error::Limit) => bridge::Fault::Limit,
        MotionError::Rollover(crate::rollover::Error::Limit) => bridge::Fault::Limit,
        MotionError::Bridge(bridge::Error::Fatal(f)) => f,
        MotionError::Rim(
            RimError::Unready | RimError::Fatal(crate::physical::RimFault::Unready),
        ) => bridge::Fault::Unready,
        MotionError::Rim(RimError::Limit | RimError::Fatal(crate::physical::RimFault::Limit)) => {
            bridge::Fault::Limit
        }
        _ => bridge::Fault::Invalid,
    }
}
#[cfg(test)]
#[path = "motion_live_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "motion_trunk_tests.rs"]
mod trunk_tests;
