//! Qualification driver only. Gameplay still advances through the ordinary Game tick.
use sop_core::{
    driving::{Car, Controls},
    play::{Game, View},
};
const ROUTE: [[f64; 2]; 4] = [[-1., 47.], [-62., 40.], [-62., -96.], [-1., -96.]];
pub const DRIVER_VERSION: u32 = 2;
pub struct Benchmark {
    pub name: String,
    pub phase: &'static str,
    segment: usize,
    laps: usize,
    initialized: bool,
    transition: i32,
    pub distance: f64,
    last: Option<[f64; 2]>,
}
impl Benchmark {
    pub fn new(name: String) -> Self {
        Self {
            name,
            phase: "initial",
            segment: 0,
            laps: 0,
            initialized: false,
            transition: -1,
            distance: 0.,
            last: None,
        }
    }
    pub fn update(&mut self, g: &mut Game, t: f64, dt: f64) -> (Controls, Option<[u32; 2]>, bool) {
        if !self.initialized {
            g.reset();
            if self.name == "drive" {
                g.driving = true;
                g.car = Car::new(-1., -179., std::f64::consts::FRAC_PI_2);
            } else if self.name == "walk" {
                g.walker.x = -1.;
                g.walker.y = -170.;
            }
            self.initialized = true;
        }
        let mut resize = None;
        let mut enter = false;
        let input = if self.name == "transitions" {
            let phase = (t / 2.).floor() as i32;
            if phase != self.transition {
                self.transition = phase;
                match phase {
                    1 => {
                        g.reset();
                        g.walker.x = 7.;
                        g.walker.y = -184.;
                    }
                    2 => resize = Some([1280, 720]),
                    3 => {
                        resize = Some([1920, 1080]);
                        g.reset();
                        g.walker.y = -181.5;
                        enter = true;
                    }
                    5 => enter = true,
                    6 => g.view = View::Overhead,
                    7 => g.view = View::Eye,
                    8 => g.view = View::Third,
                    _ => {}
                }
            }
            self.phase = match phase {
                0 => "first_walk",
                1 => "wall_orbit",
                2 => "resize_small",
                3 => "first_car",
                4 => "handbrake",
                5 => "exit",
                6 => "overhead",
                7 => "eye",
                _ => "tpv_return",
            };
            match phase {
                0 => Controls {
                    throttle: if t < 0.65 { 1. } else { 0. },
                    ..Default::default()
                },
                1 | 2 => {
                    let heading = std::f64::consts::PI + (t * 3.).sin() * 1.4;
                    g.orbit(
                        (heading - g.walker.h)
                            .sin()
                            .atan2((heading - g.walker.h).cos()),
                        0.15 * (t * 2.).sin(),
                    );
                    Controls::default()
                }
                3 => Controls {
                    throttle: 0.5,
                    ..Default::default()
                },
                4 => Controls {
                    handbrake: true,
                    ..Default::default()
                },
                _ => Controls::default(),
            }
        } else {
            self.phase = if t < 5. {
                "first_use"
            } else if self.laps == 0 {
                "cold_route"
            } else {
                "warm_route"
            };
            let (x, y, h, speed) = if g.driving {
                (g.car.x, g.car.y, g.car.h, g.car.speed())
            } else {
                (g.walker.x, g.walker.y, g.walker.h, g.walker.speed.abs())
            };
            let target = self.target(x, y);
            let dx = target[0] - x;
            let dy = target[1] - y;
            let err = (dy.atan2(dx) - h).sin().atan2((dy.atan2(dx) - h).cos());
            if g.driving {
                let curve = 2. * err.sin() / dx.hypot(dy).max(3.);
                let range = (2.42_f64 / 5.28)
                    .atan()
                    .min(0.065 + (2.42 * 12. / (speed * speed + 1.)).atan());
                Controls {
                    throttle: ((if err.abs() > 0.3 { 2. } else { 3.5 }) - speed)
                        .mul_add(0.8, 0.)
                        .clamp(-1., 1.),
                    steer: ((2.42 * curve).atan() + 0.0027 * speed * speed * curve) / range,
                    ..Default::default()
                }
            } else {
                // Street-view walking steers sideways. Turn the look heading via
                // the same orbit input that the ordinary source controller uses.
                g.orbit(err * 2. * dt.min(0.05), g.orbit_pitch);
                Controls {
                    throttle: if err.abs() < 0.9 { 1. } else { 0. },
                    ..Default::default()
                }
            }
        };
        let p = if g.driving {
            [g.car.x, g.car.y]
        } else {
            [g.walker.x, g.walker.y]
        };
        if let Some(last) = self.last {
            let d = (p[0] - last[0]).hypot(p[1] - last[1]);
            if d < 20. && dt > 0. {
                self.distance += d;
            }
        }
        self.last = Some(p);
        (
            Controls {
                steer: input.steer.clamp(-1., 1.),
                ..input
            },
            resize,
            enter,
        )
    }
    fn target(&mut self, x: f64, y: f64) -> [f64; 2] {
        let a = ROUTE[(self.segment + 3) % 4];
        let b = ROUTE[self.segment];
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let len = dx.hypot(dy);
        let t = (((x - a[0]) * dx + (y - a[1]) * dy) / (len * len)).clamp(0., 1.);
        if t > 0.98 && (x - b[0]).hypot(y - b[1]) < 7. {
            self.segment = (self.segment + 1) % 4;
            if self.segment == 0 {
                self.laps += 1;
            }
            return self.target(x, y);
        }
        let mut at = [a[0] + dx * t, a[1] + dy * t];
        let mut left = 6.;
        let mut i = self.segment;
        for _ in 0..4 {
            let end = ROUTE[i];
            let d = (end[0] - at[0]).hypot(end[1] - at[1]);
            if d >= left {
                return [
                    at[0] + (end[0] - at[0]) * left / d,
                    at[1] + (end[1] - at[1]) * left / d,
                ];
            }
            left -= d;
            at = end;
            i = (i + 1) % 4;
        }
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Flat;
    impl sop_core::play::Ground for Flat {
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    #[test]
    fn tpv_walk_driver_completes_a_route_using_source_look_controls() {
        let mut game = Game::default();
        let mut driver = Benchmark::new("walk".into());
        for step in 0..36_000 {
            let (input, _, _) = driver.update(&mut game, step as f64 / 60., 1. / 60.);
            game.tick(&Flat, input, 1. / 60.);
        }
        assert!(
            driver.laps >= 1,
            "street walk driver did not finish a circuit"
        );
        assert!(driver.distance > 800.);
        assert_eq!(game.collisions, 0);
    }
}
