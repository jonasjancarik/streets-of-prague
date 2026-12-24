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
#[path = "native_refuse_contacts.rs"]
mod contacts;
#[path = "native_refuse_environment.rs"]
mod environment;
pub(crate) use contacts::People;
#[cfg(feature = "rapier-physics")]
#[path = "native_refuse_r2.rs"]
mod r2;
pub(crate) use environment::Environment;
struct Round {
    token: RefuseCart,
    policy: refuse::Round,
    members: [Member; refuse::CREW],
    memo: Cart,
    transform: Option<sop_core::presentation::Transform>,
}
/// Before there is an actor, missing coverage rules out a site for this
/// attempt. The caller still checks the final chassis and occupied space.
pub(crate) fn site_ready(
    world: &impl Ground,
    queries: &impl crate::native_mission_fetch::PlacementQueries,
    epoch: u32,
    point: Point,
) -> Result<bool, NetworkError> {
    if !crate::native_traffic::traffic_footprint_ready_at(world, point) {
        return Ok(false);
    }
    let bounds = [point.map(|v| v - 8.), point.map(|v| v + 8.)];
    match queries.region(u64::from(epoch), bounds) {
        Ok(ready) => Ok(ready),
        Err(sop_core::taxi_mission::Error::Unready(_)) => Ok(false),
        Err(_) => Err(NetworkError::Invalid("Refuse placement region")),
    }
}

#[derive(Clone, Copy)]
struct Credit {
    epoch: u32,
    stamp: u64,
    dt: f64,
    me: Point,
}
enum Stage {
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
pub(crate) struct Person<'a> {
    pub id: CityActorId,
    pub policy: &'a refuse::Dustman,
    pub support: &'a Support,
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
    published: u64,
    completed: Option<u64>,
    hold: Option<&'static str>,
    pub r2_needed: Option<Point>,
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
    pub motion: &'a mut NativeMotion,
    pub host: &'a mut H,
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
            stage: Stage::Rounds(0),
            prepared: None,
            published: 0,
            completed: None,
            hold: None,
            r2_needed: None,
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
    pub fn namespace(&self)->&CityIds{&self.ids}
    pub fn reserve_crew(&self) -> Result<ActorCapacity, NetworkError> {
        if self.rounds.len() == self.rounds.capacity() || self.ids.available() < 3 {
            return Err(NetworkError::Limit(
                "Refuse actual car and two crew obligations",
            ));
        }
        self.ids.reserve_capacity(refuse::CREW)
    }
    // The Traffic admission, placement query and publication share the
    // current solve. Nothing staged here can outlive its collision receipt.
    pub fn publish_round(
        &mut self,
        traffic: &mut NativeTraffic,
        graph: &DriveGraph,
        mut actual: crate::native_traffic::RefuseStaged,
        mut capacity: ActorCapacity,
        world: &impl Ground,
        queries: &impl crate::native_mission_fetch::PlacementQueries,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        let c = self.credit.ok_or(NetworkError::Invalid("Refuse send without frame"))?;
        if !matches!(self.stage, Stage::Rounds(0)) || !graph.owns_identity(&self.owner)
            || !traffic.police_ids().same_pool(&self.ids)
            || !traffic.refuse_staged_current(graph, &actual)
            || !self.ids.owns_capacity(&capacity) || capacity.remaining() != refuse::CREW
            || self.rounds.len() == self.rounds.capacity()
        {
            return Err(NetworkError::Invalid("Refuse round owner"));
        }
        // A junction can move the route point away from the sampled edge.
        let cart = Cart::from_car(actual.vehicle().id(), &actual.vehicle().car)?;
        let (car, support) = actual.support_mut();
        if crate::native_traffic::birth_outside_map(world, car)?
            || !site_ready(world, queries, c.epoch, [car.x, car.y])?
        {
            return Ok(());
        }
        support.track(world, car.x, car.y);
        let transform = match sop_core::presentation::car_transform(car, support, world) {
            Ok(t) => t,
            Err(sop_core::presentation::ExtractError::Unready) => return Ok(()),
            Err(_) => return Err(NetworkError::Invalid("Refuse birth transform")),
        };
        if !queries.clear(u64::from(c.epoch), car, transform.render_matrix_f64().to_cols_array_2d())
            .map_err(|_| NetworkError::Invalid("Refuse sealed geometry"))?
        {
            return Ok(());
        }
        let next = self.next_crew.checked_add(2)
            .ok_or(NetworkError::Limit("Refuse logical crew IDs"))?;
        let policy = refuse::Round::new(cart, self.next_crew, random)?;
        let members = [
            Member::adopt(&self.ids, &mut capacity)?,
            Member::adopt(&self.ids, &mut capacity)?,
        ];
        let token = traffic.publish_refuse(graph, actual)?;
        self.rounds.push(Round { token, policy, members, memo: cart, transform: Some(transform) });
        self.next_crew = next;
        self.published += 1;
        Ok(())
    }
    pub fn pending(&self) -> bool {
        self.credit.is_some()
    }
    /// Only the first entry can dispatch. Retries resume the live rounds.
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
            return Ok(false);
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
        self.stage = Stage::Rounds(0);
        Ok(send)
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
        if let Some(cart)=f.environment.retained_cart(id)?{return Ok(cart);}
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
            || !f.traffic.police_ids().same_pool(&self.ids)
        {
            return Err(NetworkError::Invalid("Refuse resumed frame mismatch"));
        }
        loop {
            match self.stage {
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
                    #[cfg(feature="rapier-physics")]
                    let walking=round.policy.crew.map(|p|!p.gone&&p.walking());
                    let offscreen = Offscreen(f.environment);
                    f.traffic.commit_refuse_round(
                        advance,
                        &mut round.policy,
                        f.graph,
                        &round.token,
                        self.bins.values_mut(),
                        &offscreen,
                    )?;
                    if matches!(round.policy.phase, Phase::Gone | Phase::Taken) {
                        Self::clear_car_flags(round.token.id(), f.traffic, f.motion, f.host);
                    }
                    for (i, s) in support.into_iter().enumerate() {
                        #[cfg(feature="rapier-physics")]
                        if walking[i]&&(round.policy.crew[i].gone||!round.policy.crew[i].walking())&&let Some(id)=round.members[i].id(){self.rigid.retired(id);}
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
                    #[cfg(feature = "rapier-physics")]
                    if round.policy.crew[member].walking()
                        && !policy.walking()
                        && let Some(id) = round.members[member].id()
                    {
                        self.rigid.retired(id);
                    }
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
    /// The actual first sixteen Source figures in stable crew order. Selection
    /// precedes role splitting and never substitutes another visible person.
    pub fn figures(
        &mut self,
        traffic: &NativeTraffic,
        motion: &NativeMotion,
        host: &impl HostBodies,
        world: &impl Ground,
    ) -> Result<[Option<native_refuse_pose::Figure>; refuse::FIGURES], NetworkError> {
        let mut out = [None; refuse::FIGURES];
        let mut count = 0;
        for round in &mut self.rounds {
            for (policy, member) in round.policy.crew.iter().zip(&round.members) {
                if policy.gone || matches!(policy.job, Job::In | Job::Out) {
                    continue;
                }
                if count == out.len() {
                    return Ok(out);
                }
                let root = if policy.job == Job::Ride && policy.down <= 0. {
                    let id = round.token.id();
                    let current = if let Some(vehicle) = traffic.vehicle(id) {
                        let cart = Cart::from_car(id, &vehicle.car)?;
                        let matrix = traffic
                            .poses()
                            .iter()
                            .find(|p| p.id == id)
                            .map(|p| p.transform)
                            .or_else(|| {
                                sop_core::presentation::car_transform(
                                    &vehicle.car,
                                    &vehicle.support,
                                    world,
                                )
                                .ok()
                            });
                        matrix.map(|matrix| (cart, matrix))
                    } else if let Some(body) = host.body(Key::City(id)) {
                        let cart = Cart::from_car(id, body.car)?;
                        body.transform
                            .or_else(|| {
                                sop_core::presentation::car_transform(body.car, body.support, world)
                                    .ok()
                            })
                            .map(|matrix| (cart, matrix))
                    } else if let Some(vehicle) = motion.vehicle(id) {
                        let cart = Cart::from_car(id, &vehicle.car)?;
                        sop_core::presentation::car_transform(&vehicle.car, &vehicle.support, world)
                            .ok()
                            .map(|matrix| (cart, matrix))
                    } else {
                        round.transform.map(|matrix| (round.memo, matrix))
                    };
                    let (cart, transform) = current.ok_or(NetworkError::Invalid(
                        "Refuse actual car-root picture preparing",
                    ))?;
                    round.transform = Some(transform);
                    native_refuse_pose::Root::Step { cart, transform }
                } else {
                    let height = member
                        .support
                        .height
                        .filter(|h| h.is_finite())
                        .ok_or(NetworkError::Invalid("Refuse actual figure foot support"))?;
                    native_refuse_pose::Root::Foot { height }
                };
                out[count] = Some(native_refuse_pose::Figure {
                    revision:member.revision,
                    id: member
                        .id()
                        .ok_or(NetworkError::Invalid("Refuse live figure lease"))?,
                    policy: *policy,
                    root,
                });
                count += 1;
            }
        }
        Ok(out)
    }
    /// Source walking excludes the step rider and both inside-house jobs.
    /// Real logical crews are never truncated to the sixteen-picture envelope.
    pub fn people(&self) -> impl Iterator<Item = Person<'_>> {
        self.rounds
            .iter()
            .flat_map(|round| round.policy.crew.iter().zip(&round.members))
            .filter_map(|(policy, member)| {
                if policy.gone || !policy.walking() {
                    return None;
                }
                Some(Person {
                    id: member.id()?,
                    policy,
                    support: &member.support,
                })
            })
    }
    fn person_index(&self, id: CityActorId) -> Result<(usize, usize), NetworkError> {
        for (i, round) in self.rounds.iter().enumerate() {
            for (j, member) in round.members.iter().enumerate() {
                if member.id() == Some(id)
                    && !round.policy.crew[j].gone
                    && round.policy.crew[j].walking()
                {
                    return Ok((i, j));
                }
            }
        }
        Err(NetworkError::Invalid("stale actual walking dustman"))
    }
    pub fn knock(&mut self, id: CityActorId, velocity: Point) -> Result<(), NetworkError> {
        let (i, j) = self.person_index(id)?;
        let round = &mut self.rounds[i];
        let policy = &mut round.policy.crew[j];
        let bin = policy
            .bin
            .and_then(|id| self.bins.values_mut().iter_mut().find(|b| b.id == id));
        policy.knock(velocity, bin)?;
        round.members[j].publish(None)
    }
    pub fn push(
        &mut self,
        id: CityActorId,
        point: Point,
        world: &impl Ground,
    ) -> Result<(), NetworkError> {
        let (i, j) = self.person_index(id)?;
        if point.into_iter().any(|v| !v.is_finite()) || !world.ready(point[0], point[1]) {
            return Err(NetworkError::Invalid(
                "dustman corrected Source support preparing",
            ));
        }
        let round = &mut self.rounds[i];
        let mut support = round.members[j].support.clone();
        support.track(world, point[0], point[1]);
        if support.height.is_none_or(|height| !height.is_finite()) {
            return Err(NetworkError::Invalid("dustman corrected actual support"));
        }
        round.policy.crew[j].point = point;
        round.members[j].publish(Some(support))
    }
    fn clear_car_flags(
        id: CityActorId,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
        host: &mut impl HostBodies,
    ) {
        let clear = |car: &mut sop_core::driving::Car| {
            car.working = false;
            car.bin_round = false;
        };
        if let Some(vehicle) = traffic.vehicle_mut(id) {
            clear(&mut vehicle.car);
        } else if let Some(vehicle) = motion.vehicle_mut(id) {
            clear(&mut vehicle.car);
        } else if let Some(car) = host.car_mut(Key::City(id)) {
            clear(car);
        } else if let Some(car) = host.source_storage_car_mut(Key::City(id)) {
            clear(car);
        }
    }
    /// Source take runs before the existing GetIn owner/ordinary generic cab
    /// driver callback. Step riders remain real crew; walking crew leave bins.
    pub fn take(
        &mut self,
        traffic: &mut NativeTraffic,
        id: CityActorId,
        environment: &impl Environment,
    ) -> Result<
        Option<(
            sop_core::traffic::CityVehicle,
            sop_core::traffic::RefuseDriver,
        )>,
        NetworkError,
    > {
        if !traffic.police_ids().same_pool(&self.ids) {
            return Err(NetworkError::Invalid("Refuse foreign scene takeover"));
        }
        if self.pending() {
            return Err(NetworkError::Invalid(
                "Refuse take during held Source phase",
            ));
        }
        let Some(index) = self
            .rounds
            .iter()
            .position(|r| r.token.id() == id && r.policy.phase != Phase::Gone)
        else {
            return Ok(None);
        };
        let round = &mut self.rounds[index];
        let vehicle = traffic
            .vehicle(id)
            .ok_or(NetworkError::Invalid("Refuse real takeover Agent absent"))?;
        let cart = Cart::from_car(id, &vehicle.car)?;
        let taken = traffic.take_refuse(&round.token)?;
        round
            .policy
            .abandon(cart, true, self.bins.values_mut(), &Offscreen(environment));
        round.memo = cart;
        for (policy, member) in round.policy.crew.iter().zip(&mut round.members) {
            if policy.gone {
                member.retire(&mut |id| {
                    #[cfg(feature = "rapier-physics")]
                    self.rigid.retired(id);
                    let _ = id;
                });
            } else {
                member.publish(None)?;
            }
        }
        Ok(Some(taken))
    }
    /// Semantic Source reset only; GPU recovery retains this CPU owner/cursor.
    /// Source keeps the monotonically increasing logical crew number on reset.
    pub fn reset(
        &mut self,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
        host: &mut impl HostBodies,
    ) -> Result<(), NetworkError> {
        self.prepared = None;
        let same_scene = traffic.police_ids().same_pool(&self.ids);
        for round in &mut self.rounds {
            if same_scene {
                traffic.reset_refuse(&round.token)?;
                Self::clear_car_flags(round.token.id(), traffic, motion, host);
            }
            for member in &mut round.members {
                member.retire(&mut |id| {
                    #[cfg(feature = "rapier-physics")]
                    self.rigid.retired(id);
                    let _ = id;
                });
            }
        }
        self.rounds.clear();
        self.bins.clear();
        self.credit = None;
        self.completed = None;
        self.hold = None;
        self.spawn_t = 0.;
        self.stage = Stage::Rounds(0);
        Ok(())
    }
    /// Source refuse.reset clears rounds but leaves the dispatch countdown
    /// and logical crew sequence running in the same scene.
    pub(crate) fn reset_for_arrival(&mut self, traffic:&mut NativeTraffic, motion:&mut NativeMotion, host:&mut impl HostBodies) -> Result<(),NetworkError> {
        let (deadline, completed) = (self.spawn_t, self.completed);
        self.reset(traffic, motion, host)?;
        self.spawn_t = deadline;
        self.completed = completed;
        Ok(())
    }
    pub(crate) fn release_retained_flags(&self, cars: &mut [sop_core::traffic::CityVehicle]) {
        for v in cars {
            if self.references(v.id()) {
                v.car.working = false;
                v.car.bin_round = false;
            }
        }
    }
    pub fn lit_ids(&self)->impl Iterator<Item=u64>+'_ {self.rounds.iter().filter(|r|r.policy.lit()).map(|r|r.token.id().encoded())}
    pub fn references(&self,id:CityActorId)->bool{self.rounds.iter().any(|r|r.token.id()==id&&r.policy.phase!=Phase::Gone)}
    pub fn next_crew(&self) -> u64 {
        self.next_crew
    }
    pub fn restore_crew_counter(&mut self, counter: u64) -> Result<(), NetworkError> {
        if !self.rounds.is_empty()
            || self.credit.is_some()
            || self.next_crew != 0
        {
            return Err(NetworkError::Invalid(
                "Refuse existing Source logical counter",
            ));
        }
        self.next_crew = counter;
        Ok(())
    }
    pub fn bins(&self) -> &[refuse::Bin] {
        self.bins.values()
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"scope":"actual_source_refuse_shared_primary_union","pending":self.credit.map(|c|[u64::from(c.epoch),c.stamp]),"hold":self.hold,"published":self.published,"next_crew":self.next_crew,"spawn_t":self.spawn_t,"bytes":self.retained_bytes(),"draw_capacities":[refuse::FIGURES,refuse::BIN_DRAWS],"r2_needed":self.r2_needed,
            "rounds":self.rounds.iter().map(|r|serde_json::json!({"car":r.token.id(),"phase":format!("{:?}",r.policy.phase),"point":r.memo.point,"heading":r.memo.heading,"lit":r.policy.lit(),"crew":r.policy.crew.iter().zip(&r.members).map(|(p,m)|serde_json::json!({"id":m.id(),"logical":p.logical_id,"job":format!("{:?}",p.job),"point":p.point,"height":m.support.height,"down":p.down,"gone":p.gone,"bin":p.bin})).collect::<Vec<_>>()})).collect::<Vec<_>>(),
            "bins":self.bins().iter().map(|b|serde_json::json!({"id":b.id,"point":b.point,"lift":b.lift,"tilt":b.tilt,"left":b.left})).collect::<Vec<_>>()})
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

#[test]
fn unpublished_site_requires_both_ground_and_current_collision() {
    use crate::native_mission_fetch::PlacementQueries;
    use sop_core::{driving::Car, taxi_mission::Error};
    struct Street(bool);
    impl Ground for Street {
        fn height(&self, _: f64, _: f64) -> f64 { 0. }
        fn solid(&self, _: f64, _: f64) -> bool { false }
        fn ready(&self, x: f64, _: f64) -> bool { self.0 || x < 10. }
    }
    struct Collision(bool);
    impl PlacementQueries for Collision {
        fn region(&self, epoch: u64, bounds: [[f64; 2]; 2]) -> Result<bool, Error> {
            assert_eq!(bounds, [[-6., -4.], [10., 12.]]);
            match epoch {
                1 => Err(Error::Invalid("stale epoch")),
                2 => Err(Error::Unready("pending street")),
                _ => Ok(self.0),
            }
        }
        fn clear(&self, _: u64, _: &Car, _: [[f64; 4]; 4]) -> Result<bool, Error> {
            panic!("clearance requires the constructed chassis")
        }
    }
    let check = |ground, collision, epoch| {
        site_ready(&Street(ground), &Collision(collision), epoch, [2., 4.])
    };
    assert!(!check(false, true, 3).unwrap());
    assert!(!check(true, false, 3).unwrap());
    assert!(!check(true, true, 2).unwrap());
    assert!(check(true, true, 1).is_err());
    assert!(check(true, true, 3).unwrap());
}
