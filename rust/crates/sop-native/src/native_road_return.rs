//! Source main.ts backOnRoad. Only the search chooses a pose. Movement
//! stays on the driver's regular input path and can be stopped by contact.
use crate::navigation::Navigation;
use sop_core::{
    driving::Controls,
    network::{PathPoint, road_hint},
    play::Game,
    support::{Hint, Kind},
};
use sop_world::streaming::{Coverage, NearbyTiles};

pub(super) struct Return {
    body: u64,
    goal: PathPoint,
    best: f64,
    stalled: f64,
    elapsed: f64,
    level: i32,
    braking: bool,
    reverse: bool,
    stopping: bool,
}

fn angle(d: f64) -> f64 {
    d.sin().atan2(d.cos())
}

impl Return {
    pub(super) fn pick(
        nav: &Navigation,
        coverage: &Coverage,
        game: &Game,
        body: u64,
    ) -> Option<Self> {
        let car = &game.car;
        if !game.driving || game.boarding.active() || car.burnt == Some(true) || car.overturned() {
            return None;
        }
        let at = [car.x, car.y];
        coverage.at(at)?;
        let _memory = nav.drive.budget().reserve_memory(4096).ok()?;
        let mut tiles = NearbyTiles::new(49).ok()?;
        if tiles.retained_bytes() > 4096 {
            return None;
        }
        coverage.around(at, 150., &mut tiles).ok()?;
        let near = nav.near(&tiles).ok()?;
        let mut target = None;
        let mut best = f64::INFINITY;
        let mut work = 0;
        for edge in near.drive() {
            let mut s = 0.;
            while s < edge.path().length() {
                work += 1;
                if work > 1_048_576 {
                    return None;
                }
                let p = edge.path().at(s);
                let d = (p.x - car.x).hypot(p.y - car.y);
                if d < best {
                    best = d;
                    target = Some((p, road_hint(edge, s)));
                }
                s += 3.;
            }
        }
        let (goal, hint) = target?;
        // Never drive blindly across a tile or try to change decks by
        // assigning support. Road hints only validate the selected surface.
        let level = game.car_support.level.unwrap_or(0);
        let same = match hint {
            Hint::Number(n) => level == n,
            Hint::Kind(Kind::Bridge) => level > 0,
            Hint::Kind(Kind::Tunnel) => level < 0,
            Hint::Kind(Kind::Ground) => level == 0,
        };
        if !same || best > 150. {
            return None;
        }
        let reverse = angle((goal.y - car.y).atan2(goal.x - car.x) - car.h).abs() > 1.75;
        Some(Self {
            body,
            goal,
            best,
            stalled: 0.,
            elapsed: 0.,
            level,
            braking: car.speed() > 4.,
            reverse,
            stopping: false,
        })
    }

    pub(super) fn step(
        &mut self,
        game: &Game,
        body: u64,
        input: Controls,
        dt: f64,
    ) -> Option<Controls> {
        let c = &game.car;
        if self.body != body
            || !game.driving
            || game.boarding.active()
            || c.burnt == Some(true)
            || c.overturned()
            || self.level != game.car_support.level.unwrap_or(0)
            || input.handbrake
            || input.steer != 0.
            || input.throttle != 0.
            || input.aim.is_some()
            || input.run
        {
            return None;
        }
        let dx = self.goal.x - c.x;
        let dy = self.goal.y - c.y;
        let distance = dx.hypot(dy);
        self.elapsed += dt;
        // Source zeros velocity at the chosen point. The physical driver
        // must first shed speed at its current position. Opposite pedal
        // engages the service brakes in both R2 chassis and cycle controls.
        // Leave the steering neutral until the actual readback has settled.
        if self.braking {
            if self.elapsed > 15. {
                return None;
            }
            if c.speed() > 0.4 {
                let along = c.vx * c.h.cos() + c.vy * c.h.sin();
                let sliding = along.abs() <= 0.35;
                return Some(Controls {
                    throttle: if sliding { 0. } else { -along.signum() },
                    handbrake: sliding,
                    ..Default::default()
                });
            }
            if distance > 150. {
                return None;
            }
            self.reverse = angle(dy.atan2(dx) - c.h).abs() > 1.75;
            self.best = distance;
            self.elapsed = 0.;
            self.braking = false;
        }
        if distance < self.best - 0.15 {
            self.best = distance;
            self.stalled = 0.;
        } else {
            self.stalled += dt;
        }
        self.stopping |= distance < 0.7 || self.stalled > 2. || self.elapsed > 55.;
        let speed = c.speed();
        if self.stopping {
            if speed < 0.12 || self.elapsed > 60. {
                return None;
            }
            return Some(Controls {
                handbrake: true,
                ..Default::default()
            });
        }
        let sign = if self.reverse { -1. } else { 1. };
        let aim = angle((sign * dy).atan2(sign * dx) - c.h);
        let along = angle(self.goal.ang - c.h);
        // Only blend in the final tangent when reachable without a U-turn.
        let blend = if along.abs() < 1.2 {
            (1. - distance / 5.).max(0.) * 0.65
        } else {
            0.
        };
        let steer = (sign * (aim + angle(along - aim) * blend) * 1.6).clamp(-1., 1.);
        let limit = (distance * 1.1).clamp(0.85, if self.reverse { 2. } else { 4. });
        let forward = (c.vx * c.h.cos() + c.vy * c.h.sin()) * sign;
        let brake = speed > limit + 0.35 || forward < -0.3;
        Some(Controls {
            steer,
            throttle: if brake {
                0.
            } else {
                sign * ((limit - forward) * 0.45).clamp(0., 0.6)
            },
            handbrake: brake,
            ..Default::default()
        })
    }
}
#[test]
fn road_return_yields_to_driver_and_stops_on_stall() {
    let mut game = Game::default();
    game.driving = true;
    let c = &game.car;
    let mut owner = Return {
        body: 7,
        goal: PathPoint {
            x: c.x,
            y: c.y + 5.,
            ang: c.h,
        },
        best: 5.,
        stalled: 0.,
        elapsed: 0.,
        level: game.car_support.level.unwrap_or(0),
        braking: false,
        reverse: false,
        stopping: false,
    };
    let input = Controls::default();
    let ctl = owner.step(&game, 7, input, 0.02).unwrap();
    assert!(ctl.throttle > 0. && ctl.steer.abs() < 1e-8);
    assert!(owner.step(&game, 8, input, 0.02).is_none());
    assert!(
        owner
            .step(
                &game,
                7,
                Controls {
                    steer: 0.1,
                    ..input
                },
                0.02
            )
            .is_none()
    );
    assert!(owner.step(&game, 7, input, 2.).is_none());
    game.car.vy = 1.;
    assert!(owner.step(&game, 7, input, 0.02).unwrap().handbrake);
}

#[test]
fn moving_return_brakes_before_reassessing_the_original_goal() {
    let mut game = Game::default();
    game.driving = true;
    game.car.h = 0.;
    let mut owner = Return {
        body: 11,
        goal: PathPoint {
            x: game.car.x + 5.,
            y: game.car.y,
            ang: 0.,
        },
        best: 5.,
        stalled: 0.,
        elapsed: 0.,
        level: game.car_support.level.unwrap_or(0),
        braking: true,
        reverse: false,
        stopping: false,
    };
    for speed in [13., -7.] {
        game.car.vx = speed;
        let command = owner.step(&game, 11, Controls::default(), 0.02).unwrap();
        assert_eq!(command.throttle, -speed.signum());
        assert_eq!(command.steer, 0.);
        assert!(!command.handbrake);
    }
    game.car.vx = 0.;
    game.car.x += 8.;
    let command = owner.step(&game, 11, Controls::default(), 0.02).unwrap();
    assert!(command.throttle < 0. && owner.reverse && !owner.braking);
    game.car_support.level = Some(owner.level + 1);
    assert!(owner.step(&game, 11, Controls::default(), 0.02).is_none());
}
