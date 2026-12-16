//! Source getin.ts transition clock and movement. Ownership and actor producers
//! remain with the host; this state never creates a driver or transit movement.
use crate::{
    driving::Car,
    interaction::{Door, Point, distance},
    player::{Clip, Walker},
};
use serde::{Deserialize, Serialize};
const SCALE: f64 = 1.35;
pub const SIT: f64 = 0.5;
pub const RISE: f64 = 0.42;
const LATCH: f64 = 0.15;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InPhase {
    Walk,
    Open,
    Pull,
    Sit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutPhase {
    Open,
    Rise,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Play {
    In {
        door: Door,
        phase: InPhase,
        t: f64,
        driver: bool,
        shared_door: bool,
        from: Point,
        h0: f64,
    },
    Out {
        door: Door,
        phase: OutPhase,
        t: f64,
    },
}
impl Play {
    pub fn door(self) -> Door {
        match self {
            Self::In { door, .. } | Self::Out { door, .. } => door,
        }
    }
}
/// Actual hook calls made by one source update, not a manufactured occupant.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Events {
    pub evicted: Option<bool>,
    pub seated: bool,
    pub left: Option<Point>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Boarding {
    pub play: Option<Play>,
    /// Source Car.open target commands. Hinge animation is presentation's job.
    pub open_doors: Vec<u8>,
    pub entry_driver: bool,
    /// Host-only hold while the real occupant is transferred to the crowd.
    /// No door animation, movement or additional simulation tick is due.
    #[serde(skip)]
    pub(crate) direct_driver: bool,
}
fn ease(u: f64) -> f64 {
    u * u * (3. - 2. * u)
}
pub fn turn(from: f64, to: f64, u: f64) -> f64 {
    from + (to - from).sin().atan2((to - from).cos()) * u
}
impl Boarding {
    pub(crate) fn door_mask(&self) -> u8 {
        self.open_doors
            .iter()
            .filter(|n| (1..=4).contains(*n))
            .fold(0, |m, n| m | 1 << (n - 1))
    }
    pub fn active(&self) -> bool {
        self.play.is_some() || self.direct_driver
    }
    pub fn direct_driver(&self) -> bool {
        self.direct_driver
    }
    pub fn walking(&self) -> bool {
        matches!(
            self.play,
            Some(Play::In {
                phase: InPhase::Walk,
                ..
            })
        )
    }
    fn open(&mut self, n: u8, on: bool) {
        if on {
            if !self.open_doors.contains(&n) {
                self.open_doors.push(n);
            }
        } else {
            self.open_doors.retain(|d| *d != n);
        }
    }
    pub fn enter(&mut self, walker: &Walker, door: Door, driver: bool) {
        self.entry_driver = driver;
        self.play = Some(Play::In {
            door,
            phase: InPhase::Walk,
            t: 0.,
            driver,
            shared_door: false,
            from: [walker.x, walker.y],
            h0: walker.h,
        });
    }
    /// The caller obtains this door through the shared safe exit plan.
    pub fn exit(&mut self, car: &Car, door: Door) -> bool {
        if car.interaction_vehicle().speed > 2.5 {
            return false;
        }
        self.open(door.n, true);
        self.play = Some(Play::Out {
            door,
            phase: OutPhase::Open,
            t: 0.,
        });
        true
    }
    pub fn cancel(&mut self, car: &Car, w: &mut Walker) -> Events {
        if std::mem::take(&mut self.direct_driver) {
            self.entry_driver = false;
            return Events { evicted: Some(false), ..Default::default() };
        }
        let Some(p) = self.play.take() else {
            return Events::default();
        };
        self.entry_driver = false;
        self.open_doors.clear();
        w.base_scale = SCALE;
        let evicted = if matches!(p, Play::In { driver: true, .. }) {
            Some(false)
        } else {
            None
        };
        if matches!(
            p,
            Play::In {
                phase: InPhase::Sit,
                ..
            } | Play::Out {
                phase: OutPhase::Rise,
                ..
            }
        ) {
            [w.x, w.y] = car.interaction_vehicle().beside(p.door(), 0.55);
            w.animation.play(Clip::Idle, false, 0.15);
        } else if matches!(p, Play::In { .. }) {
            w.animation.play(Clip::Idle, false, 0.12);
        }
        w.phase = w.animation.phase;
        Events {
            evicted,
            ..Default::default()
        }
    }
    /// Predict the existing hook so the host can hold unavailable assets before
    /// advancing this phase or consuming the same constructor twice.
    pub fn eviction_due(&self, car: &Car, w: &Walker, dt: f64) -> Option<bool> {
        if self.direct_driver { return Some(false); }
        let Play::In { door, phase, t, driver: true, .. } = self.play? else { return None };
        if w.down > 0. { return Some(false); }
        match phase {
            InPhase::Open if door.n != 1 && t < LATCH && t + dt >= LATCH => Some(false),
            InPhase::Pull if t + dt >= 0.30 => Some(true),
            InPhase::Walk if t + dt > 4. => {
                let [x, y] = car.interaction_vehicle().beside(door, 0.55);
                let speed = car.speed() * (-5. * dt).exp();
                (!(distance(x - w.x, y - w.y) < 0.08 && speed < 0.8)).then_some(false)
            }
            _ => None,
        }
    }
    /// `evict` is the actual actor hook's shared-door answer. The live empty
    /// hatch passes false; future occupied vehicles must supply their real actor.
    pub fn update(
        &mut self,
        car: &mut Car,
        w: &mut Walker,
        dt: f64,
        figure_size: f64,
        mut evict: impl FnMut(bool) -> bool,
    ) -> Events {
        let Some(mut p) = self.play.take() else {
            return Events::default();
        };
        let mut events = Events::default();
        match &mut p {
            Play::In {
                door,
                phase,
                t,
                driver,
                shared_door,
                from,
                h0,
            } => {
                let previous_time = *t;
                *t += dt;
                w.z = 0.;
                w.speed = 0.;
                w.vx = 0.;
                w.vy = 0.;
                if *phase != InPhase::Sit {
                    let k = (-5. * dt).exp();
                    car.vx *= k;
                    car.vy *= k;
                    car.w *= k;
                }
                let vehicle = car.interaction_vehicle();
                let facing = car.h - door.side * std::f64::consts::FRAC_PI_2;
                match phase {
                    InPhase::Walk => {
                        let [tx, ty] = vehicle.goal(*door, [w.x, w.y]);
                        let (dx, dy) = (tx - w.x, ty - w.y);
                        let d = distance(dx, dy);
                        let [bx, by] = vehicle.beside(*door, 0.55);
                        let left = distance(bx - w.x, by - w.y);
                        if left < 0.08 && vehicle.speed < 0.8 {
                            *phase = InPhase::Open;
                            *t = 0.;
                            w.perch = 0.;
                            w.animation.play(
                                if door.side > 0. {
                                    Clip::LatchLeft
                                } else {
                                    Clip::LatchRight
                                },
                                true,
                                0.08,
                            );
                        } else {
                            let step = d.min(4.2 * dt);
                            if d > 1e-3 {
                                w.x += dx / d * step;
                                w.y += dy / d * step;
                                w.h = turn(w.h, dy.atan2(dx), (14. * dt).min(1.));
                            }
                            w.animation.locomote(dt, step / dt, figure_size);
                            if *t > 4. {
                                self.play = Some(p);
                                return self.cancel(car, w);
                            }
                        }
                    }
                    InPhase::Open | InPhase::Pull => {
                        w.h = turn(w.h, facing, (12. * dt).min(1.));
                        let opening = *phase == InPhase::Open;
                        let duration = if opening { 0.36 } else { 0.65 };
                        w.animation.step(dt, w.animation.name.duration() / duration);
                        if opening && *t >= LATCH && previous_time < LATCH {
                            self.open(door.n, true);
                            if *driver && door.n != 1 {
                                *driver = false;
                                self.entry_driver = false;
                                events.evicted = Some(false);
                                *shared_door = evict(false);
                                if !*shared_door {
                                    self.open(1, true);
                                }
                            }
                        } else if !opening && *driver && *t >= 0.30 {
                            *driver = false;
                            self.entry_driver = false;
                            events.evicted = Some(true);
                            evict(true);
                        }
                        if *t >= if *shared_door { LATCH + 0.62 } else { duration } {
                            if opening && *driver {
                                *phase = InPhase::Pull;
                                *t = 0.;
                                w.animation.play(Clip::Pull, true, 0.09);
                            } else {
                                *phase = InPhase::Sit;
                                *t = 0.;
                                *from = [w.x, w.y];
                                *h0 = w.h;
                                w.animation.play(
                                    if door.side > 0. {
                                        Clip::SeatLeft
                                    } else {
                                        Clip::SeatRight
                                    },
                                    true,
                                    0.075,
                                );
                            }
                        }
                    }
                    InPhase::Sit => {
                        let u = (*t / SIT).min(1.);
                        ducking(w, car, *door, *from, *h0, u);
                        w.animation.step(dt, w.animation.name.duration() / SIT);
                        if u >= 1. {
                            w.base_scale = SCALE;
                            self.open_doors.clear();
                            events.seated = true;
                            w.phase = w.animation.phase;
                            return events;
                        }
                    }
                }
            }
            Play::Out { door, phase, t } => {
                *t += dt;
                if *phase == OutPhase::Open {
                    if *t < 0.16 {
                        self.play = Some(p);
                        return events;
                    }
                    *phase = OutPhase::Rise;
                    *t = 0.;
                    events.left = Some(car.interaction_vehicle().seat(*door));
                    w.animation.play(Clip::Getin, true, 0.);
                }
                let u = (*t / RISE).min(1.);
                rising(w, car, *door, u);
                if u >= 1. {
                    w.base_scale = SCALE;
                    w.animation.play(Clip::Idle, false, 0.2);
                    self.open(door.n, false);
                    w.phase = w.animation.phase;
                    return events;
                }
            }
        }
        w.phase = w.animation.phase;
        self.play = Some(p);
        events
    }
}

/// Source getin.ts helper shared with the actual arrest choreography.
pub fn ducking(w: &mut Walker, car: &Car, door: Door, from: Point, h0: f64, u: f64) {
    let vehicle = car.interaction_vehicle();
    let e = ease(u);
    let [sx, sy] = vehicle.seat(door);
    w.x = from[0] + (sx - from[0]) * e;
    w.y = from[1] + (sy - from[1]) * e;
    w.h = turn(h0, car.h, e);
    w.base_scale = SCALE + (1. - SCALE) * ease(((u - 0.25) / 0.75).max(0.));
}
/// Source getin.ts reverse seat pose; no new boarding clock or controller.
pub fn rising(w: &mut Walker, car: &Car, door: Door, u: f64) {
    let e = ease(u);
    let vehicle = car.interaction_vehicle();
    let [sx, sy] = vehicle.seat(door);
    let [bx, by] = vehicle.beside(door, 0.55);
    w.x = sx + (bx - sx) * e;
    w.y = sy + (by - sy) * e;
    w.h = car.h;
    w.z = 0.;
    w.speed = 0.;
    w.vx = 0.;
    w.vy = 0.;
    w.base_scale = 1. + (SCALE - 1.) * ease((u / 0.75).min(1.));
    w.animation.t = w.animation.name.duration() * (1. - u);
}
