//! src/pistol.ts. The host offers live vehicle owners, never people or the
//! player's current car. Source array positions survive physical handoffs.
use crate::driving::Car;

pub const DAMAGE: f64 = 7.;
pub const PACE: f64 = 0.26;
const RANGE: f64 = 55.;
type Point = [f64; 2];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Order {
    Loose(u64),
    Traffic(usize),
    Police(usize),
    Fire(usize),
    Medical(usize),
}

pub struct Assist {
    at: Point,
    facing: f64,
    near: f64,
    selected: Option<(Order, f64)>,
}
impl Assist {
    pub fn new(at: Point, facing: f64) -> Self {
        Self {
            at,
            facing,
            near: RANGE * 0.8,
            selected: None,
        }
    }
    pub fn offer(&mut self, c: &Car, order: Order) {
        if c.burnt == Some(true) {
            return;
        }
        let (x, y) = (c.x - self.at[0], c.y - self.at[1]);
        let d = x.hypot(y);
        if d > self.near
            || d < 0.5
            || d == self.near && self.selected.is_some_and(|(o, _)| order < o)
        {
            return;
        }
        let h = y.atan2(x);
        let (s, k) = (h - self.facing).sin_cos();
        if s.atan2(k).abs() > 0.3 {
            return;
        }
        self.near = d;
        self.selected = Some((order, h));
    }
    pub fn heading(&self) -> f64 {
        self.selected.map_or(self.facing, |(_, h)| h)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target<K, H> {
    Car(K, Order, f64),
    Tram,
    Helicopter(H),
}
pub struct Trace<K, H> {
    pub from: [f64; 3],
    direction: Point,
    d: f64,
    target: Option<Target<K, H>>,
}
impl<K: Copy, H: Copy> Trace<K, H> {
    pub fn new(from: [f64; 3], direction: Point, mut wall: impl FnMut(Point) -> bool) -> Self {
        let mut ray = Self {
            from,
            direction,
            d: RANGE,
            target: None,
        };
        let mut s = 0.3;
        while s < RANGE {
            if wall(ray.point(s)) {
                ray.d = s;
                break;
            }
            s += 0.3;
        }
        ray
    }
    fn point(&self, s: f64) -> Point {
        [
            self.from[0] + s * self.direction[0],
            self.from[1] + s * self.direction[1],
        ]
    }
    pub fn end(&self) -> Point {
        self.point(self.d)
    }
    pub fn target(&self) -> Option<Target<K, H>> {
        self.target
    }
    pub fn car(&mut self, key: K, c: &Car, order: Order) {
        if c.burnt == Some(true) {
            return;
        }
        let (sn, cs) = c.h.sin_cos();
        let (x, y) = (self.from[0] - c.x, self.from[1] - c.y);
        let [dx, dy] = self.direction;
        let size = c.dimensions();
        let (mut lo, mut hi) = (0_f64, f64::INFINITY);
        for (p, v, e) in [
            (x * cs + y * sn, dx * cs + dy * sn, size.length / 2.),
            (y * cs - x * sn, dy * cs - dx * sn, size.width / 2.),
        ] {
            if v.abs() < 1e-9 {
                if p.abs() > e {
                    return;
                }
                continue;
            }
            let (a, b) = ((-e - p) / v, (e - p) / v);
            lo = lo.max(a.min(b));
            hi = hi.min(a.max(b));
            if lo > hi {
                return;
            }
        }
        if lo < self.d
            || lo == self.d && matches!(self.target,Some(Target::Car(_,old,_)) if order<old)
        {
            self.d = lo;
            self.target = Some(Target::Car(key, order, size.height));
        }
    }
    fn circle(&mut self, at: Point, r: f64, target: Target<K, H>) {
        let (x, y) = (self.from[0] - at[0], self.from[1] - at[1]);
        let b = x * self.direction[0] + y * self.direction[1];
        let c = x * x + y * y - r * r;
        let disc = b * b - c;
        if disc < 0. {
            return;
        }
        let d = -b - disc.sqrt();
        if d < 0. && c >= 0. {
            return;
        }
        if d.max(0.) < self.d {
            self.d = d.max(0.);
            self.target = Some(target)
        }
    }
    pub fn tram(&mut self, at: Point) {
        self.circle(at, 1.25, Target::Tram)
    }
    pub fn helicopter(&mut self, key: H, at: Point, z: f64) {
        if z <= self.from[2] && self.from[2] <= z + 3. {
            self.circle(at, 2., Target::Helicopter(key))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_ties_and_lamp_strike() {
        let mut a = Car::new(10., 1., 0.);
        let b = Car::new(10., -1., 0.);
        let mut assist = Assist::new([0.; 2], 0.);
        assist.offer(&b, Order::Traffic(0));
        assist.offer(&a, Order::Loose(5));
        assert!(assist.heading() < 0.);
        let size = a.dimensions();
        let mut t = Trace::<u8, u8>::new([0., 1., 2.], [1., 0.], |_| false);
        t.car(2, &a, Order::Traffic(0));
        t.car(1, &a, Order::Loose(5));
        assert!(matches!(t.target(), Some(Target::Car(1, _, _))));
        let [x, y] = t.end();
        a.shot_at([x, y + size.width / 2. - 0.3]);
        assert_eq!(a.damage, DAMAGE);
        assert_eq!(a.damage_state().unwrap().broken(), 4);
        t.tram([5., 1.]);
        t.helicopter(1, [2., 1.], 3.);
        assert_eq!(t.target(), Some(Target::Tram));
        t.helicopter(1, [2., 1.], 2.);
        assert_eq!(t.end(), [0., 1.]);
    }
}
