//! Actual source handParcel actor/interaction owner. No Walker/Crowd movement,
//! alternate actor identity, payout or renderer is implemented here.
use crate::{
    native_crowd::{NativeCrowd, mission::MissionToken},
    native_mission_passenger::RenderReady,
};
use sop_core::{
    city_identity::CityActorId,
    crowd::{Look, State, Wardrobe},
    driving::cycle::bags::Carried,
    interaction::distance,
    network::{NetworkError, WalkGraph},
    play::{Game, Ground, View},
    taxi_mission::{Error, Failure, Outcome, PassengerStep, Plan},
};
use sop_world::models::ModelIdentity;
const MAX_WORK: usize = 100_000;
pub struct Context<'a, G> {
    pub graph: &'a WalkGraph,
    pub ground: &'a G,
    pub crowd: &'a mut NativeCrowd,
    pub game: &'a Game,
    pub busy: bool,
    pub wardrobe: Wardrobe,
    pub random: &'a mut dyn FnMut() -> f64,
    pub render: &'a mut dyn RenderReady,
    pub protected: Result<usize, Error>,
}
#[derive(Clone, Copy, serde::Serialize)]
pub struct Release {
    pub person: CityActorId,
    pub state: State,
    pub time: f64,
    pub look: Look,
}
#[derive(Clone, Copy, serde::Serialize)]
pub struct Availability {
    pub pickup: bool,
    pub person: Option<CityActorId>,
    pub target: [f64; 2],
    pub label: &'static str,
    pub near: bool,
    pub exchanged: bool,
    pub hold: Option<&'static str>,
    pub last_release: Option<Release>,
}
pub struct NativeMissionHandoff {
    token: Option<MissionToken>,
    run: Option<u64>,
    people: [Option<CityActorId>; 2],
    exchanged: [bool; 2],
    hold: Option<&'static str>,
    last_release: Option<Release>,
    pending: Option<(PassengerStep, [f64; 2])>,
    picture_owner: Option<ModelIdentity>,
}
impl Default for NativeMissionHandoff {
    fn default() -> Self {
        Self::new()
    }
}
fn net(e: NetworkError) -> Error {
    match e {
        NetworkError::Invalid(s) => Error::Invalid(s),
        NetworkError::Limit(s) => Error::Limit(s),
    }
}
fn index(step: PassengerStep) -> usize {
    usize::from(step == PassengerStep::Dropoff)
}
fn picture_ready(
    owner: Option<&ModelIdentity>,
    ready: &mut dyn RenderReady,
    p: &sop_core::crowd::Person,
) -> bool {
    ready.person(p) || owner.is_some_and(|o| ready.retained_person(o, p))
}
fn point(plan: &Plan, step: PassengerStep) -> Result<[f64; 2], Error> {
    if plan.pedestrian().is_none() {
        return Err(Error::Invalid("not a pedestrian Courier recipe"));
    }
    let s = if step == PassengerStep::Pickup {
        plan.from()
    } else {
        plan.to()
    };
    Ok([s.x, s.y])
}
/// SAME pure eligibility is used by HUD and actual exchange. This NativeKnown
/// profile has no transit/arrest ownership; the real host's busy flag covers its
/// installed modes and dialog. No absent mode is advertised as Source-ready.
pub fn eligible(game: &Game, busy: bool) -> Result<bool, Error> {
    let w = &game.walker;
    if ![w.x, w.y, w.h, w.z, w.perch, w.down]
        .into_iter()
        .all(f64::is_finite)
    {
        return Err(Error::Invalid("actual handoff player"));
    }
    Ok(!busy
        && !game.paused
        && !game.driving
        && game.boarding.play.is_none()
        && w.flight.is_none()
        && w.down <= 0.
        && w.z + w.perch < 1.
        && game.walker_support.level.is_none_or(|l| l == 0))
}
fn charge(work: &mut usize, n: usize) -> Result<(), Error> {
    if n > *work {
        return Err(Error::Limit("native foot access work"));
    }
    *work -= n;
    Ok(())
}
/// Existing NativeKnown foot collision policy, with explicit missing support.
/// It does not certify full Source fence/country/effective-ground equivalence.
pub fn accessible(
    world: &impl Ground,
    a: [f64; 2],
    b: [f64; 2],
    work: &mut usize,
) -> Result<bool, Error> {
    if !a
        .into_iter()
        .chain(b)
        .all(|n| n.is_finite() && n.abs() < 1e8)
    {
        return Err(Error::Invalid("native foot access point"));
    }
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let d = distance(dx, dy);
    if d > 64. {
        return Err(Error::Limit("native foot access distance"));
    }
    let level = |p: [f64; 2], work: &mut usize| -> Result<f64, Error> {
        charge(work, 2)?;
        if !world.ready(p[0], p[1]) {
            return Err(Error::Unready("actual foot support coverage"));
        }
        Ok(world.level_height(p[0], p[1], 0))
    };
    let mut previous = level(a, work)?;
    if !previous.is_finite() {
        return Ok(false);
    }
    let n = ((d / 0.4).ceil() as usize).max(1);
    let divisor = if d == 0. { 1. } else { d };
    let nx = -0.25 * dy / divisor;
    let ny = 0.25 * dx / divisor;
    for i in 1..=n {
        let x = a[0] + dx * i as f64 / n as f64;
        let y = a[1] + dy * i as f64 / n as f64;
        let z = level([x, y], work)?;
        if !z.is_finite() || (z - previous).abs() > 0.75 {
            return Ok(false);
        }
        for [ox, oy] in [
            [0., 0.],
            [0.3, 0.],
            [-0.3, 0.],
            [0., 0.3],
            [0., -0.3],
            [nx, ny],
            [-nx, -ny],
        ] {
            charge(work, 2)?;
            if !world.ready(x + ox, y + oy) {
                return Err(Error::Unready("actual foot clearance coverage"));
            }
            if world.cell_at(x + ox, y + oy, 0, z) != 0 {
                return Ok(false);
            }
        }
        previous = z;
    }
    Ok(true)
}
impl NativeMissionHandoff {
    pub fn new() -> Self {
        Self {
            token: None,
            run: None,
            people: [None; 2],
            exchanged: [false; 2],
            hold: None,
            last_release: None,
            pending: None,
            picture_owner: None,
        }
    }
    pub fn owns(&self) -> bool {
        self.token.is_some()
    }
    pub fn exchanged(&self, step: PassengerStep) -> bool {
        self.exchanged[index(step)]
    }
    /// Call before Core stop/confirmed give-up mutates the scheduler. A real
    /// temporary readiness refusal must not fuse it or abandon construction.
    pub fn preflight_end<G: Ground>(&self, c: &mut Context<'_, G>) -> Result<(), Error> {
        if self.pending.is_some()
            && !c
                .crowd
                .contact_cleanup_ready(self.token()?, c.ground, &mut |p| {
                    picture_ready(self.picture_owner.as_ref(), c.render, p)
                })
                .map_err(net)?
        {
            return Err(Error::Unready(
                "pending handoff release needs actual appearance/support",
            ));
        }
        Ok(())
    }
    pub fn reserve<G: Ground>(&mut self, plan: &Plan, c: &mut Context<'_, G>) -> Result<(), Error> {
        point(plan, PassengerStep::Pickup)?;
        if self.owns() {
            return Err(Error::Invalid("handoff already reserved"));
        }
        let protected = c.protected?;
        // The entire configured Crowd envelope covers pending contacts and
        // ambient/ejection admissions, not merely the last rendered cohort.
        // Mounted riders and the genuine foreground role can share this bank.
        let required = c
            .crowd
            .picture_capacity_bound()
            .checked_add(protected)
            .and_then(|n| n.checked_add(1))
            .ok_or(Error::Limit("handoff picture obligations"))?;
        c.render.preflight_people(required)?;
        let picture_owner = c.render.admission_owner();
        self.token = Some(
            c.crowd
                .reserve_contact_mission(c.graph, protected)
                .map_err(net)?,
        );
        self.run = None;
        self.people = [None; 2];
        self.exchanged = [false; 2];
        self.hold = None;
        self.last_release = None;
        self.pending = None;
        self.picture_owner = picture_owner;
        Ok(())
    }
    fn token(&self) -> Result<&MissionToken, Error> {
        self.token
            .as_ref()
            .ok_or(Error::Unready("actual handoff reservation"))
    }
    fn bind(&mut self, run: u64) -> Result<(), Error> {
        if run == 0 || self.run.is_some_and(|r| r != run) {
            return Err(Error::Invalid("foreign handoff run"));
        }
        self.token()?;
        self.run = Some(run);
        Ok(())
    }
    fn release_reference(
        &mut self,
        step: PassengerStep,
        crowd: &mut NativeCrowd,
    ) -> Result<(), Error> {
        let i = index(step);
        if self.people[i].is_some() {
            let actual = crowd.mission_person(self.token()?).map_err(net)?;
            if actual.is_some_and(|p| Some(p.id) == self.people[i])
                && let Some(p) = crowd.release_contact_mission(self.token()?).map_err(net)?
            {
                self.last_release = Some(Release {
                    person: p.id,
                    state: p.state,
                    time: p.time,
                    look: p.look,
                });
            }
            self.people[i] = None;
        }
        Ok(())
    }
    pub fn tick<G: Ground>(
        &mut self,
        run: u64,
        step: PassengerStep,
        plan: &Plan,
        c: &mut Context<'_, G>,
    ) -> Result<Outcome<crate::native_motion::Key>, Error> {
        self.bind(run)?;
        let i = index(step);
        let spot = point(plan, step)?;
        self.hold = None;
        if self.exchanged[i] {
            return Ok(Outcome::Done { cargo: None });
        }
        let me = if c.game.driving {
            [c.game.car.x, c.game.car.y]
        } else {
            [c.game.walker.x, c.game.walker.y]
        };
        if !me.into_iter().all(|n| n.is_finite() && n.abs() < 1e8) {
            return Err(Error::Invalid("actual handoff frame"));
        }
        if distance(me[0] - spot[0], me[1] - spot[1]) > 75. {
            self.release_reference(step, c.crowd)?;
            self.hold = Some("source distant handoff");
            return Ok(Outcome::Pending);
        }
        if !c.ground.ready(spot[0], spot[1]) {
            self.hold = Some("actual handoff support unavailable");
            return Ok(Outcome::Pending);
        }
        let mut actual = c
            .crowd
            .mission_person(self.token()?)
            .map_err(net)?
            .filter(|p| Some(p.id) == self.people[i]);
        if actual.is_none() {
            self.people[i] = None;
            let protected = c.protected?;
            if !c
                .crowd
                .ensure_contact_capacity(
                    self.token()?,
                    c.graph,
                    if i == 0 { 2 } else { 1 },
                    protected,
                )
                .map_err(net)?
            {
                self.hold = Some("protected handoff capacity unavailable");
                return Ok(Outcome::Pending);
            }
            let id = c
                .crowd
                .spawn_contact_mission(
                    self.token()?,
                    c.graph,
                    c.ground,
                    spot,
                    i == 0,
                    c.wardrobe,
                    c.random,
                    &mut |p| picture_ready(self.picture_owner.as_ref(), c.render, p),
                    MAX_WORK,
                )
                .map_err(net)?;
            let Some(id) = id else {
                if c.crowd.mission_pending(self.token()?).map_err(net)? {
                    self.pending = Some((step, spot));
                }
                self.hold = Some("actual handoff appearance/support pending");
                return Ok(Outcome::Pending);
            };
            self.pending = None;
            self.people[i] = Some(id);
            actual = c.crowd.mission_person(self.token()?).map_err(net)?;
        }
        if actual.is_some_and(|p| p.state == State::Down) {
            return Ok(Outcome::Failed(Failure::HandoffInterrupted));
        }
        c.crowd
            .hold_contact_mission(self.token()?, spot, me, c.ground)
            .map_err(net)?;
        Ok(Outcome::Pending)
    }
    pub fn availability(
        &self,
        step: PassengerStep,
        plan: &Plan,
        game: &Game,
        ground: &impl Ground,
        crowd: &NativeCrowd,
        busy: bool,
    ) -> Result<Availability, Error> {
        let i = index(step);
        let spot = point(plan, step)?;
        let actual = crowd
            .mission_person(self.token()?)
            .map_err(net)?
            .filter(|p| Some(p.id) == self.people[i]);
        let mut near = false;
        if actual.is_some_and(|p| p.state != State::Down)
            && !self.exchanged[i]
            && eligible(game, busy)?
        {
            let w = &game.walker;
            let dx = spot[0] - w.x;
            let dy = spot[1] - w.y;
            let d = distance(dx, dy);
            if d < 2.8
                && !(game.view == View::Eye
                    && d > 0.55
                    && dx * w.h.cos() + dy * w.h.sin() < 0.35 * d)
            {
                let mut work = MAX_WORK;
                near = accessible(ground, [w.x, w.y], spot, &mut work)?;
            }
        }
        Ok(Availability {
            pickup: i == 0,
            person: actual.map(|p| p.id),
            target: spot,
            label: if i == 0 {
                "Take parcel"
            } else {
                "Hand over parcel"
            },
            near,
            exchanged: self.exchanged[i],
            hold: self.hold,
            last_release: self.last_release,
        })
    }
    pub fn exchange<G: Ground>(
        &mut self,
        run: u64,
        step: PassengerStep,
        plan: &Plan,
        c: &mut Context<'_, G>,
        carried: &mut Carried,
    ) -> Result<bool, Error> {
        self.bind(run)?;
        if !self
            .availability(step, plan, c.game, c.ground, c.crowd, c.busy)?
            .near
        {
            return Ok(false);
        }
        let i = index(step);
        self.exchanged[i] = true;
        carried.carry_parcel(i == 0);
        self.release_reference(step, c.crowd)?;
        Ok(true)
    }
    pub fn end_step<G: Ground>(
        &mut self,
        run: u64,
        step: PassengerStep,
        c: &mut Context<'_, G>,
        carried: &mut Carried,
    ) -> Result<(), Error> {
        self.bind(run)?;
        if let Some((pending_step, point)) = self.pending
            && pending_step == step
        {
            let id = c
                .crowd
                .spawn_contact_mission(
                    self.token()?,
                    c.graph,
                    c.ground,
                    point,
                    step == PassengerStep::Pickup,
                    c.wardrobe,
                    c.random,
                    &mut |p| picture_ready(self.picture_owner.as_ref(), c.render, p),
                    MAX_WORK,
                )
                .map_err(net)?;
            let Some(id) = id else {
                return Err(Error::Unready(
                    "pending handoff release needs actual appearance/support",
                ));
            };
            self.people[index(step)] = Some(id);
            self.pending = None;
            let me = if c.game.driving {
                [c.game.car.x, c.game.car.y]
            } else {
                [c.game.walker.x, c.game.walker.y]
            };
            c.crowd
                .hold_contact_mission(self.token()?, point, me, c.ground)
                .map_err(net)?;
        }
        self.release_reference(step, c.crowd)?;
        if step == PassengerStep::Pickup && self.exchanged[0] {
            carried.carry_parcel(false);
        }
        Ok(())
    }
    pub fn release(&mut self, crowd: &mut NativeCrowd) -> Result<(), Error> {
        if self.pending.is_some() || self.people.iter().any(Option::is_some) {
            return Err(Error::Unready("source handoff cleanup required"));
        }
        if let Some(t) = &self.token {
            crowd.finish_mission(t).map_err(net)?;
        }
        let last = self.last_release;
        *self = Self::new();
        self.last_release = last;
        Ok(())
    }
    pub fn reset_epoch(&mut self, crowd: &mut NativeCrowd) -> Result<(), Error> {
        if let Some(t) = &self.token {
            crowd.abandon_mission_epoch(t).map_err(net)?;
        }
        *self = Self::new();
        Ok(())
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"reserved":self.owns(),"run":self.run,"people":self.people,"exchanged":self.exchanged,"hold":self.hold,"last_release":self.last_release,"pending":self.pending.map(|(step,point)|(step==PassengerStep::Pickup,point))})
    }
}
