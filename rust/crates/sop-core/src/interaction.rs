//! Shared source vehicle interaction geometry, independent of ownership, transit
//! or render instances. Timed GetIn transitions consume this same plan later.
use serde::{Deserialize, Serialize};
pub type Point = [f64; 2];
// Match the source's scaled two-component distance. Native libm hypot can round
// equidistant door approaches differently and change a stable source tie choice.
pub(crate) fn distance(x: f64, y: f64) -> f64 {
    let x = x.abs();
    let y = y.abs();
    if x.is_infinite() || y.is_infinite() {
        return f64::INFINITY;
    }
    if x.is_nan() || y.is_nan() {
        return f64::NAN;
    }
    let max = x.max(y);
    if max == 0. {
        return 0.;
    }
    let a = x / max;
    let b = y / max;
    (a * a + b * b).sqrt() * max
}
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub struct Door {
    pub n: u8,
    pub side: f64,
    pub front: f64,
    pub back: f64,
    pub real: bool,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct VehicleGeometry {
    pub length: f64,
    pub width: f64,
    pub doors: Vec<Door>,
}
impl Default for VehicleGeometry {
    fn default() -> Self {
        // Exact source loadCars/bodyGeometry records from the existing cars.glb.
        // Tests pin them to the actual asset; these are not length-based guesses.
        Self {
            length: 3.9,
            width: 1.75,
            doors: vec![
                Door {
                    n: 1,
                    side: 1.,
                    front: 0.6700000166893005,
                    back: -0.7249999642372131,
                    real: true,
                },
                Door {
                    n: 2,
                    side: -1.,
                    front: 0.6700000166893005,
                    back: -0.7249999642372131,
                    real: true,
                },
                Door {
                    n: 3,
                    side: 1.,
                    front: -0.4300000071525574,
                    back: -1.2799999713897705,
                    real: true,
                },
                Door {
                    n: 4,
                    side: -1.,
                    front: -0.4300000071525574,
                    back: -1.2799999713897705,
                    real: true,
                },
            ],
        }
    }
}
impl VehicleGeometry {
    pub fn valid(&self) -> bool {
        self.length.is_finite()
            && self.length > 0.
            && self.width.is_finite()
            && self.width > 0.
            && self.doors.len() <= 256
            && self.doors.windows(2).all(|d| d[0].n < d[1].n)
            && self.doors.iter().all(|d| {
                d.n > 0
                    && (d.side == 1. || d.side == -1.)
                    && d.front.is_finite()
                    && d.back.is_finite()
                    && d.front >= d.back
            })
    }
}
#[derive(Clone, Copy)]
pub struct Vehicle<'a> {
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub speed: f64,
    pub geometry: &'a VehicleGeometry,
}
impl Vehicle<'_> {
    pub fn local(self, along: f64, left: f64) -> Point {
        let c = self.h.cos();
        let s = self.h.sin();
        [self.x + c * along - s * left, self.y + s * along + c * left]
    }
    pub fn beside(self, door: Door, out: f64) -> Point {
        self.local(
            (door.front + door.back) / 2. - 0.25,
            door.side * (self.geometry.width / 2. + out),
        )
    }
    pub fn seat(self, door: Door) -> Point {
        self.local(
            (door.front + door.back) / 2. - 0.1,
            door.side * self.geometry.width * 0.24,
        )
    }
    pub fn gap(self, p: Point) -> f64 {
        let c = self.h.cos();
        let s = self.h.sin();
        let dx = p[0] - self.x;
        let dy = p[1] - self.y;
        let half = (self.geometry.length / 2.).min(2.3);
        let run = self.geometry.length / 2. - half;
        let along = (dx * c + dy * s).clamp(-run, run);
        distance(dx - c * along, dy - s * along) - half
    }
    /// GetIn.goal: from an end of the vehicle, go around its side first.
    pub fn goal(self, door: Door, walker: Point) -> Point {
        let lane = self.geometry.width / 2. + 0.55;
        let dx = walker[0] - self.x;
        let dy = walker[1] - self.y;
        let c = self.h.cos();
        let s = self.h.sin();
        let along = dx * c + dy * s;
        let left = (dy * c - dx * s) * door.side;
        if left < lane - 0.25 {
            self.local(along, door.side * lane)
        } else {
            self.beside(door, 0.55)
        }
    }
    pub fn approach(self, door: Door, walker: Point) -> DoorApproach {
        DoorApproach {
            door,
            goal: self.goal(door, walker),
            seat: self.seat(door),
            beside: self.beside(door, 0.55),
        }
    }
    /// The nearer front door with a clear body-sized approach. Stable ties keep
    /// the source door order; the strict 7 m reach is the source helper's rule.
    pub fn entry_door(self, walker: Point, blocked: impl Fn(Point) -> bool) -> Option<Door> {
        let mut best = None;
        let mut best_distance = f64::INFINITY;
        for &door in &self.geometry.doors {
            let p = self.beside(door, 0.55);
            if door.n > 2 || blocked(p) {
                continue;
            }
            let d = distance(p[0] - walker[0], p[1] - walker[1]);
            if d < best_distance {
                best_distance = d;
                best = Some(door);
            }
        }
        if best_distance < 7. { best } else { None }
    }
    /// GetIn.exit's safe door branch. Moving bail-out and no-door fallback are
    /// deliberately separate source behaviors, not synthesized here.
    pub fn exit_door(self, blocked: impl Fn(Point) -> bool) -> Option<Door> {
        if self.speed > 2.5 {
            return None;
        }
        self.geometry
            .doors
            .iter()
            .copied()
            .find(|d| d.n <= 2 && !blocked(self.beside(*d, 0.55)))
    }
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct DoorApproach {
    pub door: Door,
    pub goal: Point,
    pub seat: Point,
    pub beside: Point,
}
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Plan {
    // Source main falls back to quick takeSeat when no usable door is returned.
    Enter {
        approach: Option<DoorApproach>,
        support_level: Option<i32>,
    },
    Exit {
        approach: DoorApproach,
        support_level: Option<i32>,
    },
}
pub fn apart(a: Option<f64>, b: Option<f64>) -> bool {
    a.zip(b).is_some_and(|(a, b)| (a - b).abs() > 3.)
}
pub fn reachable(
    vehicle: Vehicle<'_>,
    walker: Point,
    walker_height: Option<f64>,
    vehicle_height: Option<f64>,
) -> bool {
    vehicle.geometry.valid() && !apart(walker_height, vehicle_height) && vehicle.gap(walker) <= 1.8
}
