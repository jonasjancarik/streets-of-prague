//! Source walking-tour groups borrow existing civilians. Crowd remains their
//! sole mover; this bounded owner supplies route/hold/umbrella intent only.
use super::*;
use crate::network::{GraphMemory, WalkGraphIdentity};
mod corners;
mod grouping;
mod pending;
mod route;
pub mod source;
mod stepping;
#[cfg(test)]
mod tests;
use route::Route;
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub name: &'static str,
    pub point: [f64; 2],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Actor {
    id: CityActorId,
    serial: u64,
}
impl Actor {
    fn index(self, crowd: &Crowd) -> Option<usize> {
        crowd
            .people
            .iter()
            .position(|p| p.id() == self.id && p.data.serial == self.serial)
    }
    fn person(self, crowd: &Crowd) -> Option<&Person> {
        self.index(crowd).map(|i| &crowd.people[i].data)
    }
}
#[derive(Clone, Copy)]
struct Member {
    actor: Actor,
    hold: Hold,
    back: f64,
    side: f64,
    away: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
enum Phase {
    Talk,
    Walk,
    Lost,
}
struct Group {
    guide: Actor,
    hold: Hold,
    speed: f64,
    umbrella: u64,
    members: Vec<Member>,
    trail: Vec<[f64; 2]>,
    phase: Phase,
    until: f64,
    at: usize,
    next: Option<usize>,
    target: Option<Spot>,
    visited: [bool; 23],
    left: usize,
    check: [f64; 3],
    route: Option<Route>,
    _memory: GraphMemory,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Input {
    pub stamp: (u64, u64),
    /// Host-issued local generation after exact current World/occupancy checks.
    /// Only pure preflight may restart on this change; Source phases never do.
    pub geometry: u64,
    pub dt: f64,
    pub at: [f64; 2],
    pub share: f64,
    pub far: f64,
}
#[derive(Clone, Copy)]
struct Frame {
    input: Input,
    group: isize,
    spawn: bool,
    work: usize,
}
/// A rare discontinuous Source write, held before publication. No actor/lease
/// is cloned; only the person's pending data is copied under an owned charge.
pub struct Placement {
    actor: Actor,
    revision: PoseRevision,
    data: Person,
    requires_floor: bool,
    _memory: GraphMemory,
}
impl Placement {
    pub fn id(&self) -> CityActorId {
        self.actor.id
    }
    pub fn person(&self) -> &Person {
        &self.data
    }
    pub fn requires_floor(&self) -> bool {
        self.requires_floor
    }
}
#[allow(
    clippy::large_enum_variant,
    reason = "One prepaid inline release Person avoids another allocation/owner"
)]
enum Pending {
    Start {
        group: Box<Group>,
        people: Vec<Placement>,
        _memory: GraphMemory,
    },
    Release {
        group: usize,
        member: usize,
        reason: EndReason,
        person: Option<Placement>,
    },
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(rename_all = "snake_case")]
enum EndReason {
    GuideGone,
    Far,
    NobodyLeft,
    Done,
    NowhereToGo,
    Lost,
    HeldUp,
}
impl EndReason {
    fn index(self) -> usize {
        self as usize
    }
}
pub struct Tours {
    graph: WalkGraphIdentity,
    sights: [Sight; 23],
    groups: Vec<Group>,
    clock: f64,
    spawn_at: f64,
    serial: u64,
    frame: Option<Frame>,
    pending: Option<Pending>,
    corners: [Option<corners::Corner>; 92],
    corner_stamp: Option<u64>,
    corner_cursor: usize,
    ended: [u64; 7],
    started: u64,
    scope: usize,
    work_limit: usize,
    bright: fn(f64) -> Result<u64, Error>,
    _memory: GraphMemory,
}
#[derive(serde::Serialize)]
pub struct Status {
    clock: f64,
    pending: bool,
    started: u64,
    ended: [u64; 7],
    groups: [Option<GroupStatus>; 23],
}
#[derive(serde::Serialize)]
pub struct GroupStatus {
    guide: CityActorId,
    serial: u64,
    phase: Phase,
    at: &'static str,
    next: Option<&'static str>,
    members: [Option<CityActorId>; 16],
    left: usize,
    umbrella: u64,
    route: Option<usize>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Ready,
    Support,
}
impl Tours {
    pub fn sights(&self) -> &[Sight] { &self.sights }
    pub fn new(
        crowd: &Crowd,
        graph: &WalkGraph,
        sights: [Sight; 23],
        bright: fn(f64) -> Result<u64, Error>,
    ) -> Result<Box<Self>, Error> {
        if sights
            .iter()
            .any(|s| s.point.iter().any(|v| !v.is_finite()))
        {
            return Err(Error::Invalid("Source tour sights"));
        }
        let memory = graph.budget().reserve_memory(
            2 * std::mem::size_of::<Self>() + source::CAPACITY * std::mem::size_of::<Group>() + 128,
        )?;
        let mut groups = Vec::new();
        groups
            .try_reserve_exact(source::CAPACITY)
            .map_err(|_| Error::Limit("Source tour groups"))?;
        if groups.capacity() > source::CAPACITY {
            return Err(Error::Limit("Source tour actual groups"));
        }
        let mut boxed = Box::new(Self {
            graph: graph.identity(),
            sights,
            groups,
            clock: 0.,
            spawn_at: 2.,
            serial: 0,
            frame: None,
            pending: None,
            corners: std::array::from_fn(|_| None),
            corner_stamp: None,
            corner_cursor: 0,
            ended: [0; 7],
            started: 0,
            scope: crowd.hold_scope,
            work_limit: crowd.limits.work,
            bright,
            _memory: memory,
        });
        // The construction overlap is paid before Box/Vec allocation. Once
        // boxed, retain this actual owner/header once; Native stores one pointer.
        boxed._memory.retain_bytes(
            std::mem::size_of::<Self>()
                + boxed.groups.capacity() * std::mem::size_of::<Group>()
                + 128,
        )?;
        Ok(boxed)
    }
    pub fn pending(&self) -> bool {
        self.frame.is_some()
    }
    pub fn pending_share(&self) -> Option<f64> {
        self.frame.map(|f| f.input.share)
    }
    pub fn owns_graph(&self, graph: &WalkGraph) -> bool {
        graph.owns_identity(&self.graph)
    }
    fn group_of(&self, id: CityActorId, serial: u64) -> Option<usize> {
        self.groups.iter().position(|g| {
            g.guide == Actor { id, serial }
                || g.members.iter().any(|m| m.actor == Actor { id, serial })
        })
    }
    pub(super) fn same_group(&self, a: CityActorId, sa: u64, b: CityActorId, sb: u64) -> bool {
        self.group_of(a, sa)
            .is_some_and(|g| self.group_of(b, sb) == Some(g))
    }
    pub(super) fn grouped(&self, id: CityActorId, serial: u64) -> bool {
        self.group_of(id, serial).is_some()
    }
    pub fn has_route(&self, id: CityActorId, serial: u64) -> bool {
        self.groups
            .iter()
            .any(|g| g.guide == Actor { id, serial } && g.route.is_some())
    }
    pub fn umbrella(&self, id: CityActorId, serial: u64) -> Option<u64> {
        self.groups
            .iter()
            .find(|g| g.guide == Actor { id, serial })
            .map(|g| g.umbrella)
    }
    pub fn guide_umbrella(&self, id: CityActorId) -> Option<(u64, u64)> {
        self.groups
            .iter()
            .find(|g| g.guide.id == id)
            .map(|g| (g.guide.serial, g.umbrella))
    }
    pub(super) fn turn(&mut self, id: CityActorId, person: &mut Person) -> bool {
        let Some(g) = self.groups.iter_mut().find(|g| {
            g.guide
                == Actor {
                    id,
                    serial: person.serial,
                }
        }) else {
            return false;
        };
        if let Some(route) = &mut g.route {
            if route.turn(person) {
                return true;
            }
            g.route = None;
        }
        false
    }
    /// Unpublished starts have made no actor changes. Preserve this
    /// step's completed groups, spawn timer and consumed random draws.
    /// The caller resumes the same input to finish existing corner work.
    pub fn skip_unavailable_start(&mut self) -> bool {
        if self.frame.is_some_and(|f| f.spawn) && matches!(self.pending, Some(Pending::Start { .. })) {
            self.pending = None;
            true
        } else {
            false
        }
    }

    fn begin(&mut self, input: Input, graph: &WalkGraph) -> Result<(), Error> {
        if !self.owns_graph(graph)
            || input.stamp.0 == 0
            || input.stamp.1 == 0
            || !input.dt.is_finite()
            || !(0. ..=0.1).contains(&input.dt)
            || input.at.iter().any(|n| !n.is_finite())
            || !input.share.is_finite()
            || input.share < 0.
            || !input.far.is_finite()
            || input.far <= 0.
        {
            return Err(Error::Invalid("Source tour frame"));
        }
        if let Some(frame) = self.frame {
            let mut same_source = frame.input;
            same_source.geometry = input.geometry;
            if same_source != input {
                return Err(Error::Invalid("Source tour held frame changed"));
            }
            self.frame.as_mut().unwrap().input.geometry = input.geometry;
            return Ok(());
        }
        self.clock += input.dt;
        self.corner_stamp = None;
        self.corner_cursor = 0;
        self.frame = Some(Frame {
            input,
            group: self.groups.len() as isize - 1,
            spawn: false,
            work: 0,
        });
        Ok(())
    }
    /// Once per Source phase. A support hold owns its exact already drawn
    /// operation; the Native continuation must not run earlier phases again.
    #[allow(
        clippy::too_many_arguments,
        reason = "Distinct Source world callbacks and real floor admission"
    )]
    pub fn update(
        &mut self,
        crowd: &mut Crowd,
        graph: &WalkGraph,
        env: &dyn Environment,
        input: Input,
        random: &mut dyn FnMut() -> f64,
        offscreen: &mut dyn FnMut(f64, f64) -> bool,
        admit: &mut dyn FnMut(&Placement) -> Result<Option<Support>, Error>,
    ) -> Result<Progress, Error> {
        self.begin(input, graph)?;
        if self.scope != crowd.hold_scope {
            return Err(Error::Invalid("foreign Source tour Crowd"));
        }
        loop {
            if self.pending.is_some() {
                if !self.finish_pending(crowd, graph, env, random, offscreen, admit)? {
                    return Ok(Progress::Support);
                }
                continue;
            }
            let frame = self
                .frame
                .ok_or(Error::Invalid("Source tour phase absent"))?;
            if frame.group >= 0 {
                let i = frame.group as usize;
                if let Some(reason) =
                    self.step(crowd, graph, env, i, input.dt, input.at, input.far, random)?
                {
                    self.pending = Some(Pending::Release {
                        group: i,
                        member: 0,
                        reason,
                        person: None,
                    });
                } else {
                    self.frame.as_mut().unwrap().group -= 1;
                }
                continue;
            }
            if !frame.spawn {
                self.frame.as_mut().unwrap().spawn = true;
                if self.clock > self.spawn_at {
                    self.spawn_at = self.clock + 4. + self.random(random)? * 4.;
                    let near = self
                        .sights
                        .iter()
                        .filter(|s| {
                            distance(s.point[0] - input.at[0], s.point[1] - input.at[1])
                                < source::REACH
                        })
                        .count();
                    let wanted =
                        near.min((source::GROUPS as f64 * input.share + 0.5).floor() as usize);
                    if self.groups.len() < wanted {
                        self.start(crowd, graph, env, input.at, random, offscreen)?;
                    }
                }
                continue;
            }
            if !self.prepare_corners(crowd, env, admit)? {
                return Ok(Progress::Support);
            }
            self.frame = None;
            return Ok(Progress::Ready);
        }
    }
    fn random(&mut self, random: &mut dyn FnMut() -> f64) -> Result<f64, Error> {
        self.charge()?;
        let n = random();
        if !n.is_finite() || !(0. ..1.).contains(&n) {
            return Err(Error::Invalid("Source tour RNG"));
        }
        Ok(n)
    }
    fn charge(&mut self) -> Result<(), Error> {
        let f = self
            .frame
            .as_mut()
            .ok_or(Error::Invalid("Source tour work outside frame"))?;
        f.work = f
            .work
            .checked_add(1)
            .ok_or(Error::Limit("Source tour work"))?;
        if f.work > self.work_limit {
            return Err(Error::Limit("Source tour work"));
        }
        Ok(())
    }
    fn blocked(&mut self, env: &dyn Environment, x: f64, y: f64) -> Result<bool, Error> {
        self.charge()?;
        Ok(env.cell(x, y)? != 0 || env.fence(x, y, 0.15, 0.)?)
    }
    // A guide's stored trail can outlive a streamed road mask. Only a
    // known road permits a roadside formation, and only known pavement
    // qualifies for a new off-road spot. Provider errors still propagate.
    fn road(&mut self, env: &dyn Environment, x: f64, y: f64) -> Result<Option<bool>, Error> {
        self.charge()?;
        env.road(x, y)
    }
    fn nearest(
        &mut self,
        crowd: &Crowd,
        env: &dyn Environment,
        x: f64,
        y: f64,
    ) -> Result<Option<Spot>, Error> {
        let remaining = self.work_limit - self.frame.unwrap().work;
        let q = Queries::new(env, remaining);
        let result = crowd.nearest_inner(&q, x, y);
        self.frame.as_mut().unwrap().work += remaining - q.left.get();
        if let Some(e) = q.fault.get() {
            Err(e)
        } else {
            Ok(result)
        }
    }
    fn actor<'a>(&self, crowd: &'a Crowd, key: Actor) -> Result<&'a Person, Error> {
        key.person(crowd)
            .ok_or(Error::Invalid("Source tour person/serial retired"))
    }
    fn candidate(&self, crowd: &Crowd, key: Actor) -> Result<Placement, Error> {
        let i = key
            .index(crowd)
            .ok_or(Error::Invalid("Source tour placement owner"))?;
        let memory = crowd
            .graph_budget
            .reserve_memory(2 * std::mem::size_of::<Placement>() + 64)?;
        let actor = &crowd.people[i];
        Ok(Placement {
            actor: key,
            revision: actor.revision,
            data: actor.data.clone(),
            requires_floor: false,
            _memory: memory,
        })
    }
    fn commit(crowd: &mut Crowd, candidate: Placement, floor: Support) -> Result<(), Error> {
        let i = candidate
            .actor
            .index(crowd)
            .ok_or(Error::Invalid("Source tour placement retired"))?;
        let actor = &mut crowd.people[i];
        if actor.revision != candidate.revision {
            return Err(Error::Invalid("Source tour placement revision changed"));
        }
        let moved = [actor.data.x, actor.data.y, actor.data.heading]
            != [candidate.data.x, candidate.data.y, candidate.data.heading];
        let next = if moved {
            PoseRevision(
                actor
                    .revision
                    .0
                    .checked_add(1)
                    .ok_or(Error::Limit("Source tour pose revision"))?,
            )
        } else {
            actor.revision
        };
        actor.data = candidate.data;
        actor.data.support = floor;
        actor.revision = next;
        Ok(())
    }
    pub fn status(&self) -> Status {
        Status {
            clock: self.clock,
            pending: self.frame.is_some(),
            started: self.started,
            ended: self.ended,
            groups: std::array::from_fn(|i| {
                self.groups.get(i).map(|g| GroupStatus {
                    guide: g.guide.id,
                    serial: g.guide.serial,
                    phase: g.phase,
                    at: self.sights[g.at].name,
                    next: g.next.map(|n| self.sights[n].name),
                    members: std::array::from_fn(|i| g.members.get(i).map(|m| m.actor.id)),
                    left: g.left,
                    umbrella: g.umbrella,
                    route: g.route.as_ref().map(Route::remaining),
                })
            }),
        }
    }
    pub fn retained_bytes(&self) -> usize {
        fn group(g: &Group) -> usize {
            g.members.capacity() * std::mem::size_of::<Member>()
                + g.trail.capacity() * std::mem::size_of::<[f64; 2]>()
                + g.route
                    .as_ref()
                    .map_or(0, |r| r.legs.capacity() * std::mem::size_of::<route::Leg>())
        }
        std::mem::size_of::<Self>()
            + self.groups.capacity() * std::mem::size_of::<Group>()
            + self.groups.iter().map(group).sum::<usize>()
            + match &self.pending {
                Some(Pending::Start {
                    group: g, people, ..
                }) => {
                    std::mem::size_of::<Group>()
                        + group(g)
                        + people.capacity() * std::mem::size_of::<Placement>()
                }
                _ => 0,
            }
    }
}
