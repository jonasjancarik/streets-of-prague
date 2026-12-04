//! Actual Source collection rounds. Traffic owns the car/mover; this owner
//! keeps logical jobs, real crew leases and bins. Draw16/32 never clips policy.
use crate::{
    native_motion::{HostBodies, Key, NativeMotion},
    native_refuse_assets::Assets,
    native_refuse_bins::Bins,
    native_refuse_people::Member,
    native_refuse_pose::{self, Scratch},
    native_traffic::NativeTraffic,
};
use sop_core::{
    city_identity::{ActorCapacity, CityActorId, CityIds},
    network::{DriveGraph, DriveGraphIdentity, GraphMemory, NetworkError, Point},
    play::Ground,
    refuse::{self, Cart, DustmanFrame, Job, Phase},
    support::Support,
    traffic::RefuseCart,
};
use std::sync::Arc;
#[path = "native_refuse_environment.rs"]
mod environment;
pub(crate) use environment::Environment;
struct Round {
    token: RefuseCart,
    policy: refuse::Round,
    members: [Member; refuse::CREW],
    memo: Cart,
}
#[derive(Clone, Copy)]
struct Credit {
    epoch: u32,
    stamp: u64,
    dt: f64,
    me: Point,
}
enum Stage {
    Send,
    Rounds(usize),
    Walk(usize, usize),
    Finish,
}
#[allow(
    clippy::large_enum_variant,
    reason = "One inline precharged Source continuation avoids allocating or cloning a linear round intent on readiness holds"
)]
enum Prepared {
    Round {
        index: usize,
        advance: refuse::Advance,
        support: [Option<Support>; 2],
    },
    Walk {
        index: usize,
        member: usize,
        policy: refuse::Dustman,
        bin: Option<refuse::Bin>,
        support: Option<Support>,
    },
}
pub(crate) struct Start {
    pub epoch: u32,
    pub stamp: u64,
    pub dt: f64,
    pub me: Point,
    pub hour: f64,
    pub quiet: bool,
}
pub(crate) struct State {
    owner: DriveGraphIdentity,
    ids: CityIds,
    pub assets: Arc<Assets>,
    rounds: Vec<Round>,
    bins: Bins,
    pub scratch: Scratch,
    spawn_t: f64,
    next_crew: u64,
    next_bin: u64,
    credit: Option<Credit>,
    stage: Stage,
    prepared: Option<Prepared>,
    completed: Option<u64>,
    hold: Option<&'static str>,
    #[cfg(feature = "rapier-physics")]
    pub rigid: crate::native_crowd::rigid_contacts::Frame<1024>,
    #[cfg(feature = "rapier-physics")]
    skins: [Option<Box<crate::native_police::r2_bounds::Cache>>; 2],
    charged: usize,
    _memory: GraphMemory,
}
pub(crate) struct Frame<'a, E: Environment, H: HostBodies> {
    pub graph: &'a DriveGraph,
    pub traffic: &'a mut NativeTraffic,
    pub motion: &'a NativeMotion,
    pub host: &'a H,
    pub environment: &'a E,
    pub epoch: u32,
    pub stamp: u64,
    pub dt: f64,
    pub me: Point,
}
impl State {
    pub fn capacity_bytes(population: usize) -> usize {
        let bytes = std::mem::size_of::<Self>() + population * std::mem::size_of::<Round>();
        #[cfg(feature = "rapier-physics")]
        let bytes = bytes
            + 2 * (std::mem::size_of::<crate::native_police::r2_bounds::Cache>()
                + 2 * std::mem::size_of::<usize>());
        bytes
    }
    pub fn new(
        graph: &DriveGraph,
        ids: CityIds,
        assets: Arc<Assets>,
    ) -> Result<Self, NetworkError> {
        let population = ids.capacity();
        if population == 0 || population > 1024 {
            return Err(NetworkError::Limit(
                "Refuse actual shared primary namespace",
            ));
        }
        let charged = Self::capacity_bytes(population);
        let memory = graph.budget().reserve_memory(charged)?;
        let bins = Bins::new(graph.budget())?;
        let scratch = Scratch::new(&assets, graph.budget())
            .map_err(|_| NetworkError::Invalid("Refuse actual shared role evaluator"))?;
        Ok(Self {
            owner: graph.identity(),
            ids,
            assets,
            rounds: Vec::with_capacity(population),
            bins,
            scratch,
            spawn_t: 0.,
            next_crew: 0,
            next_bin: 0,
            credit: None,
            stage: Stage::Send,
            prepared: None,
            completed: None,
            hold: None,
            #[cfg(feature = "rapier-physics")]
            rigid: Default::default(),
            #[cfg(feature = "rapier-physics")]
            skins: [None, None],
            charged,
            _memory: memory,
        })
    }
    /// Reserve actual crew obligations before the Source car constructor. This
    /// reserves no actor ID early and cannot borrow the Crowd allocation pool.
    pub fn reserve_crew(&self) -> Result<ActorCapacity, NetworkError> {
        if self.rounds.len() == self.rounds.capacity() || self.ids.available() < 3 {
            return Err(NetworkError::Limit(
                "Refuse actual car and two crew obligations",
            ));
        }
        self.ids.reserve_capacity(refuse::CREW)
    }
    pub fn adopt(
        &mut self,
        traffic: &mut NativeTraffic,
        id: CityActorId,
        mut capacity: ActorCapacity,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        if !traffic.police_ids().same_pool(&self.ids)
            || self.rounds.iter().any(|r| r.token.id() == id)
            || self.rounds.len() == self.rounds.capacity()
        {
            return Err(NetworkError::Invalid("Refuse actual Source round owner"));
        }
        let vehicle = traffic
            .vehicle(id)
            .ok_or(NetworkError::Invalid("Refuse actual Garbage birth"))?;
        let cart = Cart::from_car(id, &vehicle.car)?;
        let policy = refuse::Round::new(cart, self.next_crew, random)?;
        let next = self
            .next_crew
            .checked_add(2)
            .ok_or(NetworkError::Limit("Refuse logical Source crew IDs"))?;
        let members = [
            Member::adopt(&self.ids, &mut capacity)?,
            Member::adopt(&self.ids, &mut capacity)?,
        ];
        let token = traffic.configure_refuse(id)?;
        self.rounds.push(Round {
            token,
            policy,
            members,
            memo: cart,
        });
        self.next_crew = next;
        Ok(())
    }
    pub fn pending(&self) -> bool {
        self.credit.is_some()
    }
    /// Only the first Source entry consumes this timer. Main completes the real
    /// send intent (or empty result) before calling sent(), never on resume.
    pub fn begin(&mut self, graph: &DriveGraph, start: Start) -> Result<bool, NetworkError> {
        let Start {
            epoch,
            stamp,
            dt,
            me,
            hour,
            quiet,
        } = start;
        if !graph.owns_identity(&self.owner)
            || !dt.is_finite()
            || !(0. ..=0.05).contains(&dt)
            || !me.into_iter().all(f64::is_finite)
        {
            return Err(NetworkError::Invalid("Refuse actual Source frame"));
        }
        if let Some(c) = self.credit {
            if c.epoch != epoch || c.stamp != stamp || c.dt != dt || c.me != me {
                return Err(NetworkError::Invalid("Refuse retained Source frame"));
            }
            return Ok(matches!(self.stage, Stage::Send));
        }
        if self.completed.is_some_and(|s| s >= stamp) {
            return Err(NetworkError::Invalid(
                "Refuse Source frame already consumed",
            ));
        }
        self.credit = Some(Credit {
            epoch,
            stamp,
            dt,
            me,
        });
        self.hold = None;
        self.spawn_t -= dt;
        let due = self.spawn_t < 0.;
        if due {
            self.spawn_t = 2.;
        }
        let want = refuse::wanted(hour, me, quiet);
        let send = due
            && self
                .rounds
                .iter()
                .filter(|r| !matches!(r.policy.phase, Phase::Taken | Phase::Gone))
                .count()
                < want;
        self.stage = if send { Stage::Send } else { Stage::Rounds(0) };
        Ok(send)
    }
    pub fn sent(&mut self) -> Result<(), NetworkError> {
        if self.credit.is_none() || !matches!(self.stage, Stage::Send) {
            return Err(NetworkError::Invalid("Refuse Source send phase"));
        }
        self.stage = Stage::Rounds(0);
        Ok(())
    }
    fn wait(&mut self, reason: &'static str) -> Result<bool, NetworkError> {
        self.hold = Some(reason);
        Ok(false)
    }
    fn cart<E: Environment, H: HostBodies>(
        round: &Round,
        f: &Frame<'_, E, H>,
    ) -> Result<Cart, NetworkError> {
        let id = round.token.id();
        if let Some(body) = f.host.body(Key::City(id)) {
            return Cart::from_car(id, body.car);
        }
        if let Some(vehicle) = f.traffic.vehicle(id).or_else(|| f.motion.vehicle(id)) {
            return Cart::from_car(id, &vehicle.car);
        }
        if let Some(car) = f.host.logical_car(Key::City(id)) {
            return Cart::from_car(id, car);
        }
        // Source Round retains a reference after Traffic/body retirement; its
        // last true car snapshot is policy geography, never an actor or mover.
        Ok(round.memo)
    }
    pub fn update<E: Environment, H: HostBodies>(
        &mut self,
        f: &mut Frame<'_, E, H>,
        random: &mut impl FnMut() -> f64,
    ) -> Result<bool, NetworkError> {
        let c = self
            .credit
            .ok_or(NetworkError::Invalid("Refuse Source credit absent"))?;
        if (c.epoch, c.stamp, c.dt, c.me) != (f.epoch, f.stamp, f.dt, f.me)
            || !f.graph.owns_identity(&self.owner)
        {
            return Err(NetworkError::Invalid("Refuse resumed frame mismatch"));
        }
        loop {
            match self.stage {
                Stage::Send => return self.wait("actual_refuse_send_intent"),
                Stage::Rounds(index) => {
                    if index == self.rounds.len() {
                        self.stage = Stage::Walk(0, 0);
                        continue;
                    }
                    if self.prepared.is_none() {
                        let round = &self.rounds[index];
                        let cart = Self::cart(round, f)?;
                        if let Some(point) = round.policy.house_probe(
                            f.traffic.core_traffic(),
                            &round.token,
                            cart,
                            c.dt,
                        ) && !f.environment.scope(point, 20.)?
                        {
                            return self.wait("actual_refuse_house_source");
                        }
                        let mut feet = environment::Feet {
                            environment: f.environment,
                            traffic: f.traffic,
                        };
                        let advance = round.policy.prepare(
                            refuse::RoundFrame {
                                traffic: f.traffic.core_traffic(),
                                token: &round.token,
                                cart,
                                dt: c.dt,
                                driven: f.host.controlled_key() == Key::City(cart.id)
                                    && f.host.game().driving,
                            },
                            &mut feet,
                            &mut |p, r| f.environment.tram_near(p, r),
                            random,
                        )?;
                        self.rounds[index].memo = cart;
                        self.prepared = Some(Prepared::Round {
                            index,
                            advance,
                            support: [None, None],
                        });
                    }
                    let Some(Prepared::Round {
                        index: prepared,
                        advance,
                        support,
                    }) = &mut self.prepared
                    else {
                        return Err(NetworkError::Invalid("Refuse prepared round phase"));
                    };
                    if *prepared != index {
                        return Err(NetworkError::Invalid("Refuse prepared round identity"));
                    }
                    for (i, p) in advance.next().crew.iter().enumerate() {
                        if !p.gone && p.walking() {
                            if !f.environment.scope(p.point, 8.)? {
                                return self.wait("actual_refuse_crew_chosen_support");
                            }
                            support[i] = self.rounds[index].members[i]
                                .prepare_support(p, f.environment.world())?;
                        }
                    }
                    let Some(Prepared::Round {
                        advance, support, ..
                    }) = self.prepared.take()
                    else {
                        unreachable!()
                    };
                    let round = &mut self.rounds[index];
                    let offscreen = Offscreen(f.environment);
                    f.traffic.commit_refuse_round(
                        advance,
                        &mut round.policy,
                        f.graph,
                        &round.token,
                        self.bins.values_mut(),
                        &offscreen,
                    )?;
                    for (i, s) in support.into_iter().enumerate() {
                        if round.members[i].id().is_some() {
                            round.members[i].publish(s)?;
                        }
                    }
                    self.stage = Stage::Rounds(index + 1);
                }
                Stage::Walk(index, member) => {
                    if index == self.rounds.len() {
                        self.stage = Stage::Finish;
                        continue;
                    }
                    if member == refuse::CREW {
                        self.stage = Stage::Walk(index + 1, 0);
                        continue;
                    }
                    if self.rounds[index].policy.crew[member].gone {
                        let actor = &mut self.rounds[index].members[member];
                        #[cfg(feature = "rapier-physics")]
                        if let Some(id) = actor.id() {
                            self.rigid.retired(id);
                        }
                        actor.retire(&mut |_| {});
                        self.stage = Stage::Walk(index, member + 1);
                        continue;
                    }
                    if self.prepared.is_none() {
                        let round = &self.rounds[index];
                        let mut policy = round.policy.crew[member];
                        if policy.walking() && !f.environment.scope(policy.point, 8.)? {
                            return self.wait("actual_refuse_walk_source");
                        }
                        if policy.job == Job::In && policy.time + c.dt >= 0. {
                            self.bins.reserve_birth(f.graph.budget())?;
                        }
                        let mut feet = environment::Feet {
                            environment: f.environment,
                            traffic: f.traffic,
                        };
                        let bin = policy.step(
                            DustmanFrame {
                                cart: round.memo,
                                phase: round.policy.phase,
                                bin: policy.bin.and_then(|id| self.bins.get(id)),
                                next_bin: self.next_bin,
                            },
                            c.dt,
                            &mut feet,
                            random,
                        )?;
                        self.prepared = Some(Prepared::Walk {
                            index,
                            member,
                            policy,
                            bin,
                            support: None,
                        });
                    }
                    let Some(Prepared::Walk {
                        index: prepared,
                        member: chosen,
                        policy,
                        support,
                        ..
                    }) = &mut self.prepared
                    else {
                        return Err(NetworkError::Invalid("Refuse prepared walk phase"));
                    };
                    if *prepared != index || *chosen != member {
                        return Err(NetworkError::Invalid("Refuse prepared crew identity"));
                    }
                    if !policy.gone && policy.walking() {
                        if !f.environment.scope(policy.point, 8.)? {
                            return self.wait("actual_refuse_chosen_foot_support");
                        }
                        *support = self.rounds[index].members[member]
                            .prepare_support(policy, f.environment.world())?;
                    }
                    let Some(Prepared::Walk {
                        policy,
                        bin,
                        support,
                        ..
                    }) = self.prepared.take()
                    else {
                        unreachable!()
                    };
                    let round = &mut self.rounds[index];
                    let before = round.policy.crew[member].bin;
                    if before.is_none() && bin.is_some() {
                        self.next_bin = self
                            .next_bin
                            .checked_add(1)
                            .ok_or(NetworkError::Limit("Refuse logical bin identity"))?;
                    }
                    self.bins.publish(before, bin)?;
                    round.policy.crew[member] = policy;
                    round.members[member].publish(support)?;
                    if policy.gone {
                        let id = round.members[member].id();
                        #[cfg(feature = "rapier-physics")]
                        if let Some(id) = id {
                            self.rigid.retired(id);
                        }
                        let _ = id;
                        round.members[member].retire(&mut |_| {});
                    }
                    self.stage = Stage::Walk(index, member + 1);
                }
                Stage::Finish => {
                    self.rounds
                        .retain(|r| r.policy.phase != Phase::Gone || !r.policy.empty());
                    self.bins.retire_left(c.me, &|p| f.environment.offscreen(p));
                    self.credit = None;
                    self.prepared = None;
                    self.completed = Some(c.stamp);
                    self.hold = None;
                    return Ok(true);
                }
            }
        }
    }
    pub fn bins(&self) -> &[refuse::Bin] {
        self.bins.values()
    }
    pub fn retained_bytes(&self) -> usize {
        self.charged + self.bins.retained_bytes() + native_refuse_pose::SCRATCH_BYTES
    }
}
/// Abandon only observes the already-frozen camera. No geometry query occurs
/// while the same Traffic flags are synchronously published.
struct Offscreen<'a, E>(&'a E);
impl<E: Environment> refuse::Environment for Offscreen<'_, E> {
    fn cell(&mut self, _: Point) -> Result<bool, NetworkError> {
        Err(NetworkError::Invalid(
            "Refuse unexpected abandon grid query",
        ))
    }
    fn body_at(&mut self, _: Point, _: f64, _: Option<CityActorId>) -> Result<bool, NetworkError> {
        Err(NetworkError::Invalid(
            "Refuse unexpected abandon body query",
        ))
    }
    fn offscreen(&self, p: Point) -> bool {
        self.0.offscreen(p)
    }
}
