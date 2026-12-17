//! One retained Source response prefix. Missing actual geometry does not replay
//! Wanted, dispatch, timers, constructors or an already completed response stage.
use super::*;
use sop_core::police::roadblock::{self, Ahead, Layout, Spot};
#[path="native_police_block_birth.rs"]
mod block_birth;
pub(super) use block_birth::BlockBirth;

enum Stage {
    Begin,
    Blocks,
    BlockBirth,
    CutsBegin,
    Cuts,
    Done,
}
pub(super) struct Prefix {
    pub epoch: u32,
    pub stamp: u64,
    pub dt: f64,
    pub target: Target,
    policy: police::Step,
    guns: police::GunDifficulty,
    conditions: RoadConditions,
    candidate_checked: bool,
    stage: Stage,
    ahead: Option<Ahead>,
    index: usize,
    tried: usize,
    cuts: Option<CutCursor>,
}
struct CutCursor {
    order: [Option<CityActorId>; MAX_CARS],
    len: usize,
    rank: usize,
    taken: [Option<Point>; MAX_CARS],
    used: usize,
    had: Option<Point>,
    started: bool,
    spot: usize,
    tries: usize,
}
impl Prefix {
    #[allow(
        clippy::too_many_arguments,
        reason = "Original Source response frame retains rule and road-condition snapshots"
    )]
    pub fn new(
        epoch: u32,
        stamp: u64,
        dt: f64,
        target: Target,
        policy: police::Step,
        guns: police::GunDifficulty,
        conditions: RoadConditions,
    ) -> Self {
        Self {
            epoch,
            stamp,
            dt,
            target,
            policy,
            guns,
            conditions,
            candidate_checked: false,
            stage: Stage::Begin,
            ahead: None,
            index: 0,
            tried: 0,
            cuts: None,
        }
    }
}
enum Placement {
    Waiting(Point),
    Blocked,
    Ready(Layout),
}
fn clear_point(world: &impl Ground, point: Point) -> Result<bool, Point> {
    if world.outside_coverage(point[0], point[1]) {
        Ok(false)
    } else if world.ready(point[0], point[1]) {
        Ok(world.grid_at(point[0], point[1]) == 0)
    } else {
        Err(point)
    }
}
fn open(
    spot: Spot,
    side: f64,
    most: f64,
    along: f64,
    world: &impl Ground,
    traffic: &NativeTraffic,
) -> Result<Result<f64, Point>, NetworkError> {
    let (ca, sa) = (spot.heading.cos(), spot.heading.sin());
    let origin = [spot.point[0] + ca * along, spot.point[1] + sa * along];
    let mut c = 0.;
    while c < most {
        let p = [origin[0] - sa * side * c, origin[1] + ca * side * c];
        match clear_point(world, p) {
            Err(p) => return Ok(Err(p)),
            Ok(false) => return Ok(Ok((c - 0.5).max(0.))),
            Ok(true) => {}
        }
        if body_at(traffic, p, 0.3, None)? {
            return Ok(Ok((c - 0.5).max(0.)));
        }
        c += 0.4;
    }
    Ok(Ok(most))
}
fn placement(
    spot: Spot,
    tier: roadblock::Tier,
    env: &impl Environment,
    traffic: &NativeTraffic,
) -> Result<Placement, NetworkError> {
    let world = env.world();
    match clear_point(world, spot.point) {
        Err(p) => return Ok(Placement::Waiting(p)),
        Ok(false) => return Ok(Placement::Blocked),
        Ok(true) => {}
    }
    if body_at(traffic, spot.point, 1., None)? {
        return Ok(Placement::Blocked);
    }
    // These are the actual canonical Police catalogue dimensions, shared by
    // both authentic liveries and the separately authenticated ram variant.
    let profile = sop_core::vehicle::profile_with_style(
        sop_core::vehicle::FourWheelClass::Police,
        sop_core::vehicle::BodyStyle::Default,
        None,
    )
    .ok_or(NetworkError::Invalid("Source roadblock catalogue"))?;
    let (length, width) = (profile.geometry.length, profile.geometry.width);
    let right = match open(spot, -1., spot.right + 0.5, length * 0.3, world, traffic)? {
        Ok(v) => v,
        Err(p) => return Ok(Placement::Waiting(p)),
    };
    let left = match open(spot, 1., spot.left + 0.5, length * 0.3, world, traffic)? {
        Ok(v) => v,
        Err(p) => return Ok(Placement::Waiting(p)),
    };
    let Some(layout) = roadblock::layout(spot, right, left, tier.gap, tier.cars, length, width)?
    else {
        return Ok(Placement::Blocked);
    };
    for q in layout.cars() {
        let (ca, sa) = (q.heading.cos(), q.heading.sin());
        for i in 0..=4 {
            for j in -1..=1 {
                let a = (f64::from(i) / 4. - 0.5) * (length - 0.2);
                let b = f64::from(j) * (width / 2. - 0.1);
                let p = [q.point[0] + ca * a - sa * b, q.point[1] + sa * a + ca * b];
                match clear_point(world, p) {
                    Err(p) => return Ok(Placement::Waiting(p)),
                    Ok(false) => return Ok(Placement::Blocked),
                    Ok(true) => {}
                }
            }
        }
        for i in -1..=1 {
            let a = f64::from(i) * (length - width) / 2.;
            if body_at(
                traffic,
                [q.point[0] + ca * a, q.point[1] + sa * a],
                width / 2.,
                None,
            )? {
                return Ok(Placement::Blocked);
            }
        }
        match env.track_near(q.point, length / 2. + 1.)? {
            None => return Ok(Placement::Waiting(q.point)),
            Some(true) => return Ok(Placement::Blocked),
            Some(false) => {}
        }
        // Door choice and the actual officer's short posted walk are also
        // certified before the first constructor/RNG/lease is consumed.
        for side in [-1., 1.] {
            let arm = width / 2. + 0.7;
            let p = [q.point[0] - sa * side * arm, q.point[1] + ca * side * arm];
            let post = [
                p[0] + spot.heading.cos() * 1.2,
                p[1] + spot.heading.sin() * 1.2,
            ];
            for p in [p, post] {
                if world.outside_coverage(p[0], p[1]) {
                    return Ok(Placement::Blocked);
                }
                if !world.ready(p[0], p[1]) {
                    return Ok(Placement::Waiting(p));
                }
            }
        }
        if !world.height(q.point[0], q.point[1]).is_finite() {
            return Err(NetworkError::Invalid(
                "Source roadblock actual ground height",
            ));
        }
    }
    Ok(Placement::Ready(layout))
}
impl State {
    #[allow(
        clippy::too_many_arguments,
        reason = "The retained actual Source prefix and sole shared motion/contact owners remain explicit"
    )]
    pub(super) fn finish_response<E: Environment, H: HostBodies>(
        &mut self,
        frame: &mut Frame<'_, E, H>,
        traffic: &mut NativeTraffic,
        motion: &mut native_motion::NativeMotion,
        pictures: &impl Pictures,
        random: &mut impl FnMut() -> f64,
        effects: &mut impl FnMut(
            &mut Self,
            &mut H,
            &mut NativeCrowd,
            &mut NativeTraffic,
            &mut native_motion::NativeMotion,
            Effect,
            &mut dyn FnMut() -> f64,
        ) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        let mut prefix = self
            .response_credit
            .take()
            .ok_or(NetworkError::Invalid("Source response prefix absent"))?;
        if prefix.epoch != frame.epoch || prefix.stamp != frame.stamp || prefix.dt != frame.dt {
            self.response_credit = Some(prefix);
            return Err(NetworkError::Invalid("Source response frame changed"));
        }
        frame.target = prefix.target;
        frame.guns = prefix.guns;
        frame.conditions = prefix.conditions;
        self.response_demand = None;
        self.response_wait = None;
        loop {
            match prefix.stage {
                Stage::Begin => {
                    self.block_t -= prefix.dt;
                    self.tend_block(frame, traffic, motion)?;
                    prefix.stage = Stage::Blocks;
                    if self.block.is_some() || self.block_t >= 0. {
                        prefix.stage = Stage::CutsBegin;
                        continue;
                    }
                    self.block_t = 1.5;
                    if self.wanted.stars() < 3
                        || !self.wanted.seen()
                        || !prefix.target.in_car
                        || prefix.target.level != 0
                        || prefix.target.speed <= 6.
                    {
                        prefix.stage = Stage::CutsBegin;
                    }
                }
                Stage::Blocks => {
                    if prefix.ahead.is_none() {
                        match self.routes.ahead(
                            frame.navigation,
                            frame.coverage,
                            prefix.target.point,
                            prefix.target.velocity,
                            false,
                            110.,
                            330.,
                        ) {
                            Ok(ahead) => prefix.ahead = Some(ahead),
                            Err(e) if unavailable(e) => {
                                self.hold = Some(e);
                                self.response_wait = Some("roadblock_actual_route_metadata");
                                self.response_credit = Some(prefix);
                                return Ok(());
                            }
                            Err(e) => return Err(e),
                        }
                    }
                    let Some(spot) = prefix
                        .ahead
                        .as_ref()
                        .unwrap()
                        .spots()
                        .nth(prefix.index)
                        .copied()
                    else {
                        prefix.stage = Stage::CutsBegin;
                        prefix.ahead = None;
                        continue;
                    };
                    if !prefix.candidate_checked
                        && (!frame.environment.offscreen(spot.point)
                            || distance(spot.point, prefix.target.point) < 77.)
                    {
                        prefix.index += 1;
                        continue;
                    }
                    if prefix.tried > 8 {
                        prefix.stage = Stage::CutsBegin;
                        prefix.ahead = None;
                        continue;
                    }
                    prefix.candidate_checked = true;
                    match placement(
                        spot,
                        roadblock::tier(self.wanted.stars())?,
                        frame.environment,
                        traffic,
                    )? {
                        Placement::Waiting(p) => {
                            self.response_demand = Some(p);
                            self.response_wait = Some("roadblock_actual_source_or_tracks");
                            self.hold = Some(NetworkError::Invalid(
                                "roadblock actual source or tracks pending",
                            ));
                            self.response_credit = Some(prefix);
                            return Ok(());
                        }
                        Placement::Blocked => {
                            prefix.index += 1;
                            prefix.tried += 1;
                            prefix.candidate_checked = false;
                        }
                        Placement::Ready(layout) => {
                            if self.full_source(){
                                if self.stage_source_block(frame,pictures,spot,&layout,random)?{prefix.stage=Stage::BlockBirth;}
                                else{prefix.stage=Stage::CutsBegin;prefix.ahead=None;}
                            }else{
                                self.setup_block(frame, traffic, pictures, spot, &layout, random)?;
                                prefix.stage = Stage::CutsBegin;
                                prefix.ahead = None;
                            }
                        }
                    }
                }
                Stage::BlockBirth=>{
                    if !self.finish_source_block(frame,traffic,motion,random)?{
                        self.response_credit=Some(prefix);return Ok(());
                    }
                    prefix.stage=Stage::CutsBegin;prefix.ahead=None;
                }
                Stage::CutsBegin => {
                    self.cut_t -= prefix.dt;
                    if self.cut_t < 0. {
                        self.cut_t = 1.5;
                        prefix.stage = Stage::Cuts;
                    } else {
                        prefix.stage = Stage::Done;
                    }
                }
                Stage::Cuts => {
                    if !self.cutoff_step(frame, &mut prefix, random)? {
                        self.response_credit = Some(prefix);
                        return Ok(());
                    }
                    prefix.stage = Stage::Done;
                }
                Stage::Done => {
                    return self.finish_cars_and_air(
                        frame,
                        traffic,
                        motion,
                        pictures,
                        prefix.policy,
                        random,
                        effects,
                    );
                }
            }
        }
    }
    fn setup_block<E: Environment, H: HostBodies>(
        &mut self,
        frame: &mut Frame<'_, E, H>,
        traffic: &NativeTraffic,
        pictures: &impl Pictures,
        spot: Spot,
        layout: &Layout,
        random: &mut impl FnMut() -> f64,
    ) -> Result<(), NetworkError> {
        let count = layout.len();
        // Pure local resource backpressure leaves this attempt unconsumed and
        // lets ordinary World retirement proceed; it never freezes a full bank.
        self.reserve_source_room(count)?;
        if self.cars.len() + count > self.car_capacity()
            || self.officers.len() + self.crew.len() + count > self.officer_capacity()
            || self
                .controllers
                .iter()
                .any(|v| v.len() < self.crew.len() + count)
            || self.events.len() + count * 2 > self.event_capacity()
            || self.ids.available() < frame.protected_ids + count * 2
        {
            return Ok(());
        }
        pictures.preflight(&self.assets, count)?;
        let mut credits =
            match sop_core::traffic::RoadblockConstructors::reserve(&frame.navigation.drive, count)
            {
                Ok(v) => v,
                Err(NetworkError::Limit(_)) => return Ok(()),
                Err(e) => return Err(e),
            };
        let mut ids = self.ids.reserve_capacity(count * 2)?;
        self.block_serial = self
            .block_serial
            .checked_add(1)
            .ok_or(NetworkError::Limit("Source roadblock serial"))?;
        let key = roadblock::Key {
            epoch: frame.epoch,
            serial: self.block_serial,
        };
        let mut block = roadblock::Block::new(key, spot)?;
        for q in layout.cars() {
            let constructor = credits.construct(&frame.navigation.drive, *q, random)?;
            let mut support = Support::default();
            support.track(frame.environment.world(), q.point[0], q.point[1]);
            let mut vehicle = constructor.adopt_reserved(
                &frame.navigation.drive,
                &self.ids,
                support,
                &mut ids,
            )?;
            if sample(random)? < [0.15, 0.2, 0.35, 0.5, 0.7, 0.85][usize::from(self.wanted.stars())]
            {
                vehicle
                    .car
                    .armour_police()
                    .map_err(|_| NetworkError::Invalid("Source block authentic ram"))?;
            }
            self.publish_block_car(frame,traffic,&mut block,vehicle,None,Some(&mut ids))?;
        }
        self.block = Some(block);
        self.block_t = roadblock::tier(self.wanted.stars())?.rest + sample(random)? * 8.;
        Ok(())
    }

    #[allow(clippy::too_many_arguments,reason="Same Source block publication: actual mass, linear crew, door/post and body owner")]
    fn publish_block_car<E:Environment,H:HostBodies>(&mut self,frame:&mut Frame<'_,E,H>,traffic:&NativeTraffic,block:&mut roadblock::Block,mut vehicle:CityVehicle,crew:Option<Crew>,ids:Option<&mut sop_core::city_identity::ActorCapacity>)->Result<(),NetworkError>{
        let key=block.key();let spot=block.spot;
        let away=[spot.point[0]-spot.heading.cos()*60.,spot.point[1]-spot.heading.sin()*60.];
            let id = vehicle.id();
            let mass = vehicle
                .car
                .park_from_roadblock(block.stand(&vehicle.car, id)?)?;
            (frame.mass)(mass, &vehicle.car)?;
            self.crew.push(Crew {
                car: id,
                lease: match crew { Some(c)=>{if c.car!=id{return Err(NetworkError::Invalid("Source staged block crew owner"));}c.lease},None=>self.ids.allocate_reserved(ids.ok_or(NetworkError::Invalid("Source block crew capacity"))?)? },
            });
            self.get_out(&mut vehicle, traffic, frame.environment, Some(away))?;
            let officer = self
                .officers
                .last_mut()
                .filter(|o| o.car == id)
                .ok_or(NetworkError::Invalid("Source block actual officer"))?;
            let post = [
                officer.actor.point[0] + spot.heading.cos() * 1.2,
                officer.actor.point[1] + spot.heading.sin() * 1.2,
            ];
            officer
                .state
                .set_post(Some(if blocked(frame.environment.world(), post)? {
                    officer.actor.point
                } else {
                    post
                }))?;
            officer.actor.heading = spot.heading + std::f64::consts::PI;
            let transform = presentation::car_transform(
                &vehicle.car,
                &vehicle.support,
                frame.environment.world(),
            )
            .map_err(|_| NetworkError::Invalid("Source block transform"))?;
            self.cars.push(Chase {
                pit: Default::default(),
                vehicle,
                #[cfg(feature = "rapier-physics")]
                r2_controls: Some(Controls {
                    handbrake: true,
                    ..Default::default()
                }),
                follower: Default::default(),
                path: None,
                look: None,
                block: Some(key),
                cut: None,
                side: None,
                reload: None,
                crew: false,
                calm: false,
                wrecked: false,
                passing: false,
                block_loose: false,
                halt: false,
                held: self.full_source(),
                source_birth:if self.full_source(){Some(frame.environment.birth_frame((frame.epoch,frame.stamp))?.marker())}else{None},
                transform,
            });
        Ok(())
    }
    fn tend_block<E: Environment, H: HostBodies>(
        &mut self,
        frame: &mut Frame<'_, E, H>,
        traffic: &NativeTraffic,
        motion: &native_motion::NativeMotion,
    ) -> Result<(), NetworkError> {
        let Some(mut block) = self.block.take() else {
            return Ok(());
        };
        if !block.advance(frame.dt, self.wanted.heat(), frame.target.point)? {
            self.block = Some(block);
            return Ok(());
        }
        let key = block.key();
        let mut members = [None; 4];
        for (slot, id) in members.iter_mut().zip(block.ids()) {
            *slot = Some(id);
        }
        let seen = members.iter().flatten().any(|&id| {
            self.vehicle(id)
                .or_else(|| traffic.vehicle(id))
                .or_else(|| motion.vehicle(id))
                .map(|v| [v.car.x, v.car.y])
                .or_else(|| {
                    frame
                        .bodies
                        .body(native_motion::Key::City(id))
                        .map(|b| [b.car.x, b.car.y])
                })
                .is_some_and(|p| !frame.environment.offscreen(p))
        }) || self
            .officers
            .iter()
            .any(|o| members.contains(&Some(o.car)) && !frame.environment.offscreen(o.actor.point));
        let retiring = self
            .cars
            .iter()
            .filter(|c| c.block == Some(key) && !seen)
            .count();
        if self.events.len() + retiring > 1024 {
            self.block = Some(block);
            return Err(NetworkError::Limit("Source block retirement events"));
        }
        for o in &mut self.officers {
            if members.contains(&Some(o.car)) {
                o.state.set_post(None)?;
                if !seen {
                    o.state.back = true;
                }
            }
        }
        for c in &mut self.cars {
            if c.block == Some(key) {
                let id = c.vehicle.id();
                let mass = c.vehicle.car.clear_from_roadblock(block.release(id)?)?;
                (frame.mass)(mass, &c.vehicle.car)?;
                c.block = None;
                if !c.wrecked { c.block_loose = false; }
                c.calm = true;
            }
        }
        if !seen {
            let mut i = 0;
            while i < self.officers.len() {
                if members.contains(&Some(self.officers[i].car)) {
                    let mut officer = self.officers.remove(i);
                    let role = officer.role();
                    #[cfg(feature = "rapier-physics")]
                    self.r2_people.retired(officer.id());
                    officer
                        .controller
                        .release(&self.assets.role(role).source)
                        .map_err(|_| NetworkError::Invalid("Source block figure retirement"))?;
                    self.controllers[role].push(officer.controller);
                } else {
                    i += 1;
                }
            }
            // Car membership is captured by the same immutable identities;
            // clearing mass consumed their release capabilities above.
            let mut i = 0;
            while i < self.cars.len() {
                if members.contains(&Some(self.cars[i].vehicle.id())) {
                    let c = self.cars.remove(i);
                    self.emit(Event::Retired {
                        car: c.vehicle.id(),
                    })?;
                    if let Some(retirement) = frame.retirement {
                        (retirement.borrow_mut())(c.vehicle, !c.wrecked)?;
                    }
                } else {
                    i += 1;
                }
            }
        }
        Ok(())
    }
    fn cutoff_step<E: Environment, H: HostBodies>(
        &mut self,
        frame: &Frame<'_, E, H>,
        prefix: &mut Prefix,
        random: &mut impl FnMut() -> f64,
    ) -> Result<bool, NetworkError> {
        if prefix.cuts.is_none() {
            let mut order = [None; MAX_CARS];
            let mut len = 0;
            for c in &mut self.cars {
                if c.chasing() && c.crew && !c.halt {
                    // Wanted trimmed the SAME active chase set to response.chasers
                    // before this retained prefix. Calm/old roadblock cars remain
                    // general owners, but never participate in this Source cut set.
                    if len==order.len(){return Err(NetworkError::Invalid("Source bounded active chase cutoff set"));}
                    order[len] = Some(c.vehicle.id());
                    len += 1;
                } else {
                    c.cut = None;
                }
            }
            if !self.wanted.seen() || !frame.target.in_car || len < 2 || frame.target.speed <= 4. {
                for c in &mut self.cars {
                    c.cut = None;
                }
                return Ok(true);
            }
            order[..len].sort_by(|a, b| {
                let a = self.vehicle(a.unwrap()).expect("actual cutoff member");
                let b = self.vehicle(b.unwrap()).expect("actual cutoff member");
                distance([a.car.x, a.car.y], frame.target.point)
                    .total_cmp(&distance([b.car.x, b.car.y], frame.target.point))
            });
            prefix.cuts = Some(CutCursor {
                order,
                len,
                rank: 0,
                taken: [None; MAX_CARS],
                used: 0,
                had: None,
                started: false,
                spot: 0,
                tries: 0,
            });
        }
        if prefix.ahead.is_none() {
            match self.routes.ahead(
                frame.navigation,
                frame.coverage,
                frame.target.point,
                frame.target.velocity,
                true,
                45.,
                320.,
            ) {
                Ok(ahead) => prefix.ahead = Some(ahead),
                Err(e) if unavailable(e) => {
                    self.hold = Some(e);
                    self.response_wait = Some("cutoff_actual_route_metadata");
                    return Ok(false);
                }
                Err(e) => return Err(e),
            }
        }
        let ahead = prefix.ahead.as_ref().unwrap();
        let cursor = prefix.cuts.as_mut().unwrap();
        let slow = frame.target.speed.max(8.);
        while cursor.rank < cursor.len {
            let id = cursor.order[cursor.rank]
                .ok_or(NetworkError::Invalid("Source cutoff ordered full ID"))?;
            let c = self
                .cars
                .iter_mut()
                .find(|c| c.vehicle.id() == id)
                .ok_or(NetworkError::Invalid("Source cutoff retained chassis"))?;
            if !cursor.started {
                cursor.had = c.cut.take();
                cursor.spot = 0;
                cursor.tries = 0;
                cursor.started = true;
            }
            if cursor.rank == 0 || cursor.used >= cursor.len / 2 || c.pit.active() {
                if cursor.had.is_some() {
                    c.follower.replan = 0.;
                }
                cursor.rank += 1;
                cursor.started = false;
                continue;
            }
            let point = [c.vehicle.car.x, c.vehicle.car.y];
            let free = |p: Point| {
                !cursor.taken[..cursor.used]
                    .iter()
                    .flatten()
                    .any(|&old| distance(old, p) < 40.)
            };
            let waiting = cursor.had.is_some_and(|p| {
                distance(point, p) < 14.
                    && (p[0] - frame.target.point[0]) * frame.target.velocity[0]
                        + (p[1] - frame.target.point[1]) * frame.target.velocity[1]
                        > 0.
            });
            let kept = cursor.had.and_then(|p| {
                ahead
                    .spots()
                    .find(|sp| distance(p, sp.point) < 12. && free(sp.point))
            });
            if cursor.spot == 0
                && (waiting
                    || kept.is_some_and(|sp| {
                        c.path.as_ref().is_some_and(|p| {
                            (p.line().length() - c.follower.station) / 13. < sp.distance / slow
                        })
                    }))
            {
                c.cut = cursor.had;
                cursor.taken[cursor.used] = cursor.had;
                cursor.used += 1;
                cursor.rank += 1;
                cursor.started = false;
                continue;
            }
            let mut accepted = false;
            while let Some(sp) = ahead.spots().nth(cursor.spot) {
                let time = sp.distance / slow * 0.8;
                if !free(sp.point) || distance(point, sp.point) / 13. + 1.5 >= time {
                    cursor.spot += 1;
                    continue;
                }
                if cursor.tries >= 6 {
                    break;
                }
                let way = match self.routes.route(
                    frame.navigation,
                    frame.coverage,
                    point,
                    sp.point,
                    [
                        c.vehicle
                            .support
                            .level
                            .ok_or(NetworkError::Invalid("Source cutoff car level"))?,
                        frame.target.level,
                    ],
                ) {
                    Ok(way) => way,
                    Err(e) if unavailable(e) => {
                        self.response_demand = Some(sp.point);
                        self.response_wait = Some("cutoff_actual_route_metadata");
                        self.hold = Some(e);
                        return Ok(false);
                    }
                    Err(e) => return Err(e),
                };
                cursor.tries += 1;
                cursor.spot += 1;
                let Some(way) = way else {
                    continue;
                };
                if way.line().length() / 13. + 1.5 >= time {
                    continue;
                }
                let mut behind = false;
                let mut k = 0.;
                while k < way.line().length() {
                    let p = way.line().at(k);
                    if let Some(on) = ahead.spots().find(|sp| distance(sp.point, [p.x, p.y]) < 7.) {
                        behind = k / 13. + 1.5 >= on.distance / slow * 0.8;
                        break;
                    }
                    k += 6.;
                }
                if behind {
                    continue;
                }
                c.cut = Some(sp.point);
                c.path = Some(way);
                c.follower.station = 0.;
                c.follower.replan = 1.2 + sample(random)? * 0.8;
                cursor.taken[cursor.used] = Some(sp.point);
                cursor.used += 1;
                accepted = true;
                break;
            }
            if !accepted && cursor.had.is_some() {
                c.follower.replan = 0.;
            }
            cursor.rank += 1;
            cursor.started = false;
        }
        Ok(true)
    }
}
