//! Only the reference Physical mode is exposed by this MVP.
use crate::{physical::Physics, play::Ground};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Controls {
    pub throttle: f64,
    pub steer: f64,
    pub handbrake: bool,
    pub run: bool,
    /// One simulation-step request, not a held keyboard state.
    pub jump: bool,
    pub strafe: bool,
    pub aim: Option<Aim>,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct Aim {
    pub h: f64,
    pub mag: f64,
}
pub const LENGTH: f64 = 3.9;
pub const WIDTH: f64 = 1.75;
pub const HEIGHT: f64 = 1.45;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Car {
    /// Source Float32Array: four current angles, then four target angles.
    #[serde(default)]
    pub door: Option<[f32; 8]>,
    #[serde(default)]
    pub interaction_geometry: crate::interaction::VehicleGeometry,
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub vx: f64,
    pub vy: f64,
    pub w: f64,
    pub braking: bool,
    pub skid_front: f64,
    pub skid_back: f64,
    pub damage: f64,
    pub steer: f64,
    pub roll: f64,
    pub pitch: f64,
    pub origin: [f64; 3],
    pub axes: [[f64; 3]; 3],
    pub travel: [f64; 4],
    #[serde(skip)]
    pub physical: Option<Box<Physics>>,
}
impl Car {
    pub fn new(x: f64, y: f64, h: f64) -> Self {
        Self {
            interaction_geometry: Default::default(),
            door: None,
            x,
            y,
            h,
            vx: 0.,
            vy: 0.,
            w: 0.,
            braking: false,
            skid_front: 0.,
            skid_back: 0.,
            damage: 0.,
            steer: 0.,
            roll: 0.,
            pitch: 0.,
            origin: [x, y, 0.],
            axes: [
                [h.cos(), h.sin(), 0.],
                [-h.sin(), h.cos(), 0.],
                [0., 0., 1.],
            ],
            travel: [0.; 4],
            physical: None,
        }
    }
    pub fn open_door(&mut self, n: u8, on: bool) {
        if !(1..=4).contains(&n) || (!on && self.door.is_none()) {
            return;
        }
        self.door.get_or_insert([0.; 8])[3 + n as usize] = if on { 1.1 } else { 0. };
    }
    /// Source Car.swing, called once per rendered frame rather than physics step.
    /// Returns the real number of ordinary hatch door-shut events this frame.
    pub fn swing_doors(&mut self, dt: f64) -> u8 {
        let speed = self.interaction_vehicle().speed;
        let Some(d) = &mut self.door else {
            return 0;
        };
        let mut open = 0.;
        let mut shut = 0;
        for i in 0..4 {
            if speed > 1.5 {
                d[4 + i] = 0.;
            }
            let was = d[i];
            d[i] =
                (d[i] as f64 + (d[4 + i] as f64 - d[i] as f64).clamp(-5.5 * dt, 5.5 * dt)) as f32;
            if was > 0. && d[i] <= 0. {
                shut += 1;
            }
            open += d[i] as f64 + d[4 + i] as f64;
        }
        if open == 0. {
            self.door = None;
        }
        shut
    }
    pub fn speed(&self) -> f64 {
        self.vx.hypot(self.vy)
    }
    pub fn interaction_vehicle(&self) -> crate::interaction::Vehicle<'_> {
        crate::interaction::Vehicle {
            x: self.x,
            y: self.y,
            h: self.h,
            speed: crate::interaction::distance(self.vx, self.vy),
            geometry: &self.interaction_geometry,
        }
    }
    pub fn forward(&self) -> f64 {
        self.vx * self.h.cos() + self.vy * self.h.sin()
    }
    pub fn velocity(&mut self, ctl: Controls, ground: &impl Ground, dt: f64) -> f64 {
        let mut ph = self
            .physical
            .take()
            .unwrap_or_else(|| Box::new(Physics::new(self, ground)));
        let landing = ph.advance(self, ctl, dt, ground);
        self.physical = Some(ph);
        landing
    }
    pub fn outline(&self) -> impl Iterator<Item = [f64; 2]> {
        let (c, s) = (self.h.cos(), self.h.sin());
        let nl = (LENGTH / 0.4).ceil() as usize;
        let nw = (WIDTH / 0.4).ceil() as usize;
        let ends = (0..=nl).flat_map(move |i| {
            let a = (i as f64 / nl as f64 - 0.5) * LENGTH;
            [[a, WIDTH / 2.], [a, -WIDTH / 2.]]
        });
        let sides = (1..nw).flat_map(move |i| {
            let b = (i as f64 / nw as f64 - 0.5) * WIDTH;
            [[LENGTH / 2., b], [-LENGTH / 2., b]]
        });
        let (x, y) = (self.x, self.y);
        ends.chain(sides)
            .map(move |[a, b]| [x + c * a - s * b, y + s * a + c * b])
    }
}
