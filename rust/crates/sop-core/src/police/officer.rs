//! Source one-star officer controller. No actor, support or body is created.
//! Native supplies the actual independently owned officer and real scene queries.
use super::{FootRoute, Target, steer};
use crate::{
    arrest::Officer,
    city_identity::CityActorId,
    driving::Car,
    network::{GraphBudget, NetworkError, Point, turn_of},
    player::Clip,
};
#[derive(Clone, Copy)]
pub struct OtherOfficer {
    pub ordinal: u64,
    pub point: Point,
    pub down: f64,
    pub back: bool,
    pub led: bool,
    pub slot: Option<f64>,
    pub at: Option<u8>,
    pub diving: bool,
    pub exiting:bool,
}
pub trait FootScene {
    fn blocked(&mut self, point: Point) -> Result<bool, NetworkError>;
    fn clear(&mut self, from: Point, to: Point) -> Result<bool, NetworkError>;
    fn body_at(
        &mut self,
        point: Point,
        radius: f64,
        skip: Option<CityActorId>,
    ) -> Result<bool, NetworkError>;
    fn officers(&self, visit: &mut dyn FnMut(OtherOfficer));
    fn offscreen(&self, point: Point) -> bool;
}
#[derive(Clone, Copy, Debug)]
struct Dive {
    t: f64,
    direction: Point,
    speed: f64,
    done: bool,
}
#[derive(Debug)]
pub struct FootState {
    ordinal: u64,
    pub out: f64,
    pub down: f64,
    pub back: bool,
    pub door: u8,
    grip: f64,
    slot: Option<f64>,
    at: Option<u8>,
    looked: f64,
    lost_for:f64,lost_best:f64,outrun:f64,
    sprint: f64,
    winded: f64,
    dive: Option<Dive>,
    dive_rest: f64,
    detour: f64,
    reload: Option<f64>,
    post:Option<Point>,
    way: FootRoute,
}
impl FootState {
    pub fn new(ordinal: u64, door: u8) -> Result<Self, NetworkError> {
        if !(1..=2).contains(&door) {
            return Err(NetworkError::Invalid("officer actual door"));
        }
        Ok(Self {
            ordinal,
            out: 0.5,
            down: 0.,
            back: false,
            door,
            grip: 0.,
            slot: None,
            at: None,
            looked: 0.,lost_for:0.,lost_best:f64::INFINITY,outrun:0.,
            sprint: 0.,
            winded: 0.,
            dive: None,
            dive_rest: 0.,
            detour: 0.,
            reload: None,
            post:None,
            way: FootRoute::default(),
        })
    }
    pub fn post(&self)->Option<Point>{self.post}
    pub fn set_post(&mut self,post:Option<Point>)->Result<(),NetworkError>{if post.is_some_and(|p|!p.into_iter().all(f64::is_finite)){return Err(NetworkError::Invalid("Source officer post"));}self.post=post;Ok(())}
    pub fn snapshot(&self, actor: &Officer) -> OtherOfficer {
        OtherOfficer {
            ordinal: self.ordinal,
            point: actor.point,
            down: self.down,
            back: self.back,
            led: actor.led,
            slot: self.slot,
            at: self.at,
            diving: self.dive.is_some(),exiting:self.out>0.,
        }
    }
    pub fn knock(&mut self, actor: &mut Officer, velocity: Point) -> Result<(), NetworkError> {
        if velocity.iter().any(|v| !v.is_finite()) {
            return Err(NetworkError::Invalid("officer knock"));
        }
        self.down = 3.;
        actor.velocity = velocity;
        actor.heading = velocity[1].atan2(velocity[0]) + std::f64::consts::PI;
        self.dive = None;
        actor.animation.play(Clip::Fall, true, 0.08);
        Ok(())
    }
    pub fn grip(&self) -> f64 {
        self.grip
    }
    pub fn diving(&self) -> bool {
        self.dive.is_some()
    }
}
pub struct FootFrame<'a> {
    pub me: Target,
    pub goal: Point,
    pub live: bool,
    pub target_car: Option<&'a Car>,
    pub own_car: &'a Car,
    pub own_key: CityActorId,
    pub own_ride: bool,
    pub height: f64,
    pub heat: f64,
    pub moved: f64,
    pub arresting: bool,
}
#[derive(Default, Clone, Copy, Debug)]
pub struct FootOutcome {
    pub busted: Option<bool>,
    pub returned: bool,
    pub gone: bool,
    /// Synchronous Source onShot callback, before the next officer is stepped.
    pub shot: Option<super::Shot>,
}
fn sample(random: &mut impl FnMut() -> f64) -> Result<f64, NetworkError> {
    let n = random();
    if n.is_finite() && (0. ..1.).contains(&n) {
        Ok(n)
    } else {
        Err(NetworkError::Invalid("officer random"))
    }
}
#[allow(clippy::too_many_arguments)]
fn walk_to(
    state: &mut FootState,
    actor: &mut Officer,
    budget: &GraphBudget,
    to: Point,
    pace: f64,
    top: f64,
    face: f64,
    dt: f64,
    scene: &mut impl FootScene,
    random: &mut impl FnMut() -> f64,
) -> Result<(), NetworkError> {
    let d = (to[0] - actor.point[0]).hypot(to[1] - actor.point[1]);
    let heading = actor.heading;
    if d < 0.12 && pace < 0.2 {
        actor.velocity = [0., 0.];
        state.detour = 0.;
    } else {
        let target = if d > 1.5 {
            state.way.towards(
                budget,
                actor.point,
                to,
                dt,
                &mut |p| scene.blocked(p),
                random,
            )?
        } else {
            to
        };
        let steering = steer(
            actor.point,
            target,
            top.min(pace + 0.5 + d * 3.),
            state.detour,
            &mut |p| scene.body_at(p, 0.4, None).map(|blocked| !blocked),
            random,
        )?;
        state.detour = steering.detour;
        actor.velocity = steering.velocity;
        actor.heading = steering.heading;
    }
    if d < 1.5 {
        actor.heading = heading + turn_of(heading, face) * (10. * dt).min(1.);
    }
    Ok(())
}
#[allow(clippy::too_many_arguments)]
fn stand_round(
    state: &mut FootState,
    actor: &mut Officer,
    budget: &GraphBudget,
    centre: Point,
    radius: f64,
    pace: f64,
    top: f64,
    dt: f64,
    scene: &mut impl FootScene,
    random: &mut impl FnMut() -> f64,
) -> Result<(), NetworkError> {
    let d = (actor.point[0] - centre[0]).hypot(actor.point[1] - centre[1]);
    let here = (actor.point[1] - centre[1]).atan2(actor.point[0] - centre[0]);
    let mut a = state.slot.unwrap_or(here);
    if d > radius + 3. {
        a = here;
    }
    let mut neighbours = [None; 16];
    let mut used = 0;
    let mut overflow = false;
    scene.officers(&mut |q| {
        if q.ordinal != state.ordinal
            && q.down <= 0.
            && !q.back
            && (q.point[0] - centre[0]).hypot(q.point[1] - centre[1]) <= radius + 4.
        {
            if let Some(slot) = neighbours.get_mut(used) {
                *slot = Some(q);
                used += 1;
            } else {
                overflow = true;
            }
        }
    });
    if overflow {
        return Err(NetworkError::Limit("officer stand neighbours"));
    }
    for q in neighbours[..used].iter().flatten() {
        let qa = if q.led {
            Some((q.point[1] - centre[1]).atan2(q.point[0] - centre[0]))
        } else {
            q.slot
        };
        if let Some(qa) = qa {
            let off = turn_of(qa, a);
            if off.abs() < 1.1 {
                a = qa + if off >= 0. { 1.1 } else { -1.1 };
            }
        }
    }
    let base = a;
    for k in 1..=8 {
        let at = [centre[0] + a.cos() * radius, centre[1] + a.sin() * radius];
        if !scene.blocked(at)? && !scene.body_at(at, 0.3, None)? {
            break;
        }
        a = base + if k % 2 != 0 { 1. } else { -1. } * (k as f64 / 2.).ceil() * 0.45;
    }
    state.slot = Some(a);
    let mut to = [centre[0] + a.cos() * radius, centre[1] + a.sin() * radius];
    let round = turn_of(here, a);
    if round.abs() > 0.7 && d < radius + 2. {
        let b = here + round.signum() * 0.7;
        let rr = d.max(radius + 0.3);
        to = [centre[0] + b.cos() * rr, centre[1] + b.sin() * rr];
    }
    let face = (centre[1] - actor.point[1]).atan2(centre[0] - actor.point[0]);
    walk_to(state, actor, budget, to, pace, top, face, dt, scene, random)
}
#[allow(clippy::too_many_arguments)]
pub fn walk_officer(
    state: &mut FootState,
    actor: &mut Officer,
    budget: &GraphBudget,
    frame: FootFrame<'_>,
    dt: f64,
    scene: &mut impl FootScene,
    random: &mut impl FnMut() -> f64,
) -> Result<FootOutcome, NetworkError> {
    walk_officer_armed(state, actor, budget, frame, dt, scene, random, None)
}
/// Same Source walker and reload state; the ordinary unarmed wrapper above
/// remains available to consumers without connected shot callbacks.
#[allow(clippy::too_many_arguments)]
pub fn walk_officer_armed(
    state: &mut FootState,
    actor: &mut Officer,
    budget: &GraphBudget,
    frame: FootFrame<'_>,
    dt: f64,
    scene: &mut impl FootScene,
    random: &mut impl FnMut() -> f64,
    difficulty: Option<super::GunDifficulty>,
) -> Result<FootOutcome, NetworkError> {
    if !dt.is_finite() || !(0. ..=0.05).contains(&dt) || !frame.height.is_finite() {
        return Err(NetworkError::Invalid("officer frame"));
    }
    let mut outcome = FootOutcome::default();
    if actor.led {
        return Ok(outcome);
    }
    if state.out > 0. {
        state.out -= dt;
        actor.velocity = [0., 0.];
        return Ok(outcome);
    }
    state.dive_rest = (state.dive_rest - dt).max(0.);
    state.winded = (state.winded - dt).max(0.);
    let level = (frame.height - frame.me.z).abs() < 3.;
    if let Some(mut dive) = state.dive {
        dive.t += dt;
        let speed = dive.speed * (1. - dive.t / 0.5).max(0.);
        let nx = actor.point[0] + dive.direction[0] * speed * dt;
        let ny = actor.point[1] + dive.direction[1] * speed * dt;
        if !scene.blocked([nx, actor.point[1]])? {
            actor.point[0] = nx
        }
        if !scene.blocked([actor.point[0], ny])? {
            actor.point[1] = ny
        }
        actor.velocity = [0., 0.];
        actor.animation.step(dt, 1.);
        if !dive.done && dive.t >= 0.3 {
            dive.done = true;
            let arms = [
                actor.point[0] + dive.direction[0] * 1.4,
                actor.point[1] + dive.direction[1] * 1.4,
            ];
            if frame.heat > 0.
                && !frame.arresting
                && !frame.me.in_car
                && !frame.me.air
                && level
                && (frame.me.point[0] - arms[0]).hypot(frame.me.point[1] - arms[1]) < 0.95
            {
                outcome.busted = Some(true);
                state.dive = None;
                return Ok(outcome);
            }
        }
        if dive.t > 1.55 {
            state.dive = None;
            state.dive_rest = 3.;
            actor.animation.play(Clip::Idle, true, 0.3);
        } else {
            state.dive = Some(dive)
        }
        return Ok(outcome);
    }
    if state.down > 0. {
        state.down -= dt;
        let k = (-4. * dt).exp();
        actor.velocity[0] *= k;
        actor.velocity[1] *= k;
    } else {
        let to_me = (frame.me.point[0] - actor.point[0]).hypot(frame.me.point[1] - actor.point[1]);
        let lost = !frame.live && state.post.is_none();
        if !lost {
            state.looked=0.;state.lost_for=0.;state.lost_best=f64::INFINITY;
        }else{
            let left=(frame.goal[0]-actor.point[0]).hypot(frame.goal[1]-actor.point[1]);
            if left<4.{state.looked+=dt;}
            if left<state.lost_best-0.5{state.lost_best=left;state.lost_for=0.;}else{state.lost_for+=dt;}
        }
        let outrun=!lost && state.post.is_none() && !frame.me.in_car && frame.own_ride && to_me>14.
            && frame.moved>6.4 && state.sprint==0. && (frame.own_car.x-actor.point[0]).hypot(frame.own_car.y-actor.point[1])<40.;
        if state.outrun<=1.5{state.outrun=if outrun{state.outrun+dt}else{(state.outrun-dt).max(0.)};}
        state.back = frame.heat <= 0.
            || (lost && (state.looked > 6. || state.lost_for>6.))
            || (state.post.is_none() && frame.own_ride && frame.me.in_car && frame.me.speed > 6. && to_me > 12.)
            || state.outrun>1.5;
        let mut to = frame.goal;
        let mut door = f64::INFINITY;
        state.at = None;
        if frame.live
            && let Some(car) = frame.target_car
        {
            for d in &car.interaction_geometry.doors {
                if d.n > 2 {
                    continue;
                }
                let at = car.interaction_vehicle().beside(*d, 0.9);
                let far = (at[0] - actor.point[0]).hypot(at[1] - actor.point[1]);
                if far >= door || scene.blocked([at[0], at[1]])? {
                    continue;
                }
                let mut taken = false;
                scene.officers(&mut |q| {
                    if q.ordinal != state.ordinal && q.at == Some(d.n) && !q.back && q.down <= 0. {
                        taken = true
                    }
                });
                if taken {
                    continue;
                }
                door = far;
                to = [at[0], at[1]];
                state.at = Some(d.n);
            }
        }
        if state.reload.is_none() {
            state.reload = Some(0.5 + sample(random)? * 0.6);
        }
        state.reload = state.reload.map(|t| t - dt);
        let stars = [1., 4., 9., 16., 25.].into_iter().filter(|v| frame.heat >= *v).count() as u8;
        let firing=if frame.me.in_car{stars>=3 && frame.me.speed>2.}else if frame.me.armed && stars>=2{
            // The nearest eligible officer goes for the arrest.
            let mut nearest=None;
            let mut best=f64::INFINITY;
            scene.officers(&mut |q|{
                if q.back || q.down>0. || q.led || q.exiting{return;}
                let d=(q.point[0]-frame.me.point[0]).hypot(q.point[1]-frame.me.point[1]);
                if d<best{nearest=Some(q.ordinal);best=d;}
            });
            nearest!=Some(state.ordinal)
        }else{false};
        let aiming = difficulty.is_some() && !state.back && !frame.arresting
            && firing && !frame.me.air && level && to_me > 5. && to_me < 24.
            && scene.clear(actor.point, frame.me.point)?;
        if frame.arresting && !state.back {
            stand_round(
                state,
                actor,
                budget,
                frame.me.point,
                2.6,
                0.,
                6.4,
                dt,
                scene,
                random,
            )?;
        } else if aiming {
            actor.velocity = [0.; 2];
            actor.heading = (frame.me.point[1]-actor.point[1]).atan2(frame.me.point[0]-actor.point[0]);
            if state.reload.is_some_and(|t| t <= 0.) {
                state.reload = Some(super::shot_pace(stars, random)?);
                outcome.shot = Some(super::shot(super::ShotFrame {
                    from: [actor.point[0],actor.point[1],frame.height+1.3],
                    to: [frame.me.point[0],frame.me.point[1],frame.me.z+frame.target_car.map_or(1.1,|c|c.dimensions().height*0.7)],
                    speed:frame.me.speed, stars, armed_on_foot:frame.me.armed && !frame.me.in_car, difficulty:difficulty.unwrap(),
                },random)?);
            }
        } else if state.back {
            let goal = if frame.own_ride {
                [frame.own_car.x, frame.own_car.y]
            } else {
                [
                    2. * actor.point[0] - frame.me.point[0],
                    2. * actor.point[1] - frame.me.point[1],
                ]
            };
            let d = (goal[0] - actor.point[0]).hypot(goal[1] - actor.point[1]);
            let target = if frame.own_ride {
                state.way.towards(
                    budget,
                    actor.point,
                    goal,
                    dt,
                    &mut |p| scene.blocked(p),
                    random,
                )?
            } else {
                goal
            };
            let steering = steer(
                actor.point,
                target,
                if frame.own_ride { 6.4 } else { 1.4 },
                state.detour,
                &mut |p| {
                    scene
                        .body_at(p, 0.4, Some(frame.own_key))
                        .map(|blocked| !blocked)
                },
                random,
            )?;
            actor.velocity = steering.velocity;
            state.detour = steering.detour;
            actor.heading = steering.heading;
            if frame.own_ride && d < 2.6 {
                outcome.returned = true;
                outcome.gone = true;
                return Ok(outcome);
            }
        } else if let Some(post)=state.post.filter(|_|to_me>30.||(frame.me.in_car&&frame.me.speed>2.)){
            walk_to(state,actor,budget,post,0.,6.4,(frame.me.point[1]-actor.point[1]).atan2(frame.me.point[0]-actor.point[0]),dt,scene,random)?;
            state.grip=0.;
        } else {
            let after = frame.live
                && !frame.me.in_car
                && frame.heat > 0.
                && !frame.me.air
                && level
                && !frame.arresting;
            let running = after && frame.moved > 4.5;
            if running && to_me < 7. && state.winded == 0. {
                state.sprint += dt;
                if state.sprint > 2.2 {
                    state.sprint = 0.;
                    state.winded = 4.;
                }
            } else {
                state.sprint = 0.;
            }
            if running && state.dive_rest == 0. {
                let mut other_dive = false;
                scene.officers(&mut |q| {
                    other_dive |= q.diving;
                });
                if !other_dive {
                    let predicted = [
                        frame.me.point[0] + frame.me.velocity[0] * 0.3,
                        frame.me.point[1] + frame.me.velocity[1] * 0.3,
                    ];
                    let delta = [predicted[0] - actor.point[0], predicted[1] - actor.point[1]];
                    let d = delta[0].hypot(delta[1]);
                    let speed = ((d - 1.4) / (0.3 - 0.3 * 0.3 / (2. * 0.5))).max(1.);
                    if d >= 1. && speed <= 10.5 && scene.clear(actor.point, frame.me.point)? {
                        let u = [delta[0] / d, delta[1] / d];
                        let mut clear = true;
                        for k in [0.8, 1.6, 2.4] {
                            if k < d {
                                let p = [actor.point[0] + u[0] * k, actor.point[1] + u[1] * k];
                                if scene.blocked(p)? || scene.body_at(p, 0.35, None)? {
                                    clear = false;
                                    break;
                                }
                            }
                        }
                        if clear {
                            state.dive = Some(Dive {
                                t: 0.,
                                direction: u,
                                speed,
                                done: false,
                            });
                            actor.heading = u[1].atan2(u[0]);
                            actor.velocity = [0., 0.];
                            state.grip = 0.;
                            actor.animation.play(Clip::Tackle, true, 0.06);
                            return Ok(outcome);
                        }
                    }
                }
            }
            if lost {
                let goal = [
                    frame.goal[0] + (state.ordinal as f64 * 2.4).cos() * 1.5,
                    frame.goal[1] + (state.ordinal as f64 * 2.4).sin() * 1.5,
                ];
                if (goal[0] - actor.point[0]).hypot(goal[1] - actor.point[1]) > 1. {
                    walk_to(
                        state,
                        actor,
                        budget,
                        goal,
                        0.,
                        6.4 * 0.7,
                        actor.heading,
                        dt,
                        scene,
                        random,
                    )?;
                } else {
                    actor.velocity = [0., 0.];
                    actor.heading += (state.looked * 1.1 + state.ordinal as f64).sin() * 1.4 * dt;
                }
            } else if state.at.is_some() {
                let face =
                    (frame.me.point[1] - actor.point[1]).atan2(frame.me.point[0] - actor.point[0]);
                walk_to(state, actor, budget, to, 0., 6.4, face, dt, scene, random)?;
            } else if running && to_me>3. {
                let top=if state.sprint>0.{9.}else{6.4};
                let lead=(to_me/top).min(2.5);
                let goal=std::array::from_fn(|i|frame.me.point[i]+lead*frame.me.velocity[i]);
                let face=(frame.me.point[1]-actor.point[1]).atan2(frame.me.point[0]-actor.point[0]);
                walk_to(state,actor,budget,goal,0.,top,face,dt,scene,random)?;
            } else {
                let radius = frame
                    .target_car
                    .filter(|_| frame.live)
                    .map_or(0.85, |c| c.dimensions().length / 2. + 1.2);
                stand_round(
                    state,
                    actor,
                    budget,
                    frame.goal,
                    radius,
                    if after { frame.moved } else { 0. },
                    if state.sprint > 0. { 9. } else { 6.4 },
                    dt,
                    scene,
                    random,
                )?;
            }
            if frame.heat > 0. && !frame.me.air && level {
                let reach = frame
                    .target_car
                    .map_or(1.1, |c| c.dimensions().length / 2. + 1.);
                let hold = (to_me < reach + 0.4 || door < 0.8)
                    && if frame.me.in_car {
                        frame.me.speed < 2.
                    } else {
                        frame.moved < 4.5
                    };
                state.grip = if hold {
                    state.grip + dt
                } else {
                    (state.grip - 2. * dt).max(0.)
                };
                if state.grip >= if frame.me.in_car { 2.4 } else { 1.4 } {
                    state.grip = 0.;
                    outcome.busted = Some(false);
                }
            } else {
                state.grip = 0.;
            }
        }
    }
    let next = [
        actor.point[0] + actor.velocity[0] * dt,
        actor.point[1] + actor.velocity[1] * dt,
    ];
    if !scene.blocked([next[0], actor.point[1]])? {
        actor.point[0] = next[0]
    }
    if !scene.blocked([actor.point[0], next[1]])? {
        actor.point[1] = next[1]
    }
    if state.down > 0. {
        if state.down < 1.25 {
            actor.animation.play(Clip::Getup, false, 0.1);
        }
        actor.animation.step(dt, 1.);
    } else {
        actor
            .animation
            .locomote(dt, actor.velocity[0].hypot(actor.velocity[1]), 1.35);
    }
    if state.back && !frame.own_ride && scene.offscreen(actor.point) {
        outcome.gone = true
    }
    Ok(outcome)
}
