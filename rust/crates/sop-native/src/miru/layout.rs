//! Local metres east/north, vestibule at z=0. OSM centrum extract around
//! 14.436 E, 50.075 N (north offset 34 m), PID U476, November 2026.
//! The GTFS boarding nodes are schematic. Use the OSM platform and escalator
//! ways instead. DTM DI rail levels ~198.5 m, spacing ~23 m. Widths,
//! vaults and intermediate heights are approximations.
use glam::{Vec2, Vec3, vec2};
pub const EXITS: [(Vec2, Vec2, u32); 4] = [
    (vec2(135.3, 18.3), vec2(136., 10.), 30),
    (vec2(97.9, -22.8), vec2(106., -21.), 28),
    (vec2(119.6, -37.3), vec2(123., -31.), 34),
    (vec2(137.5, -12.9), vec2(133., -18.), 34),
];
pub const BOTTOM: f32 = -43.3;
#[derive(Clone, Copy)]
pub struct Run {
    pub start: Vec2,
    pub dir: Vec2,
    pub len: f32,
    pub half: f32,
    pub z: f32,
    pub rise: f32,
    pub steps: u32,
}
impl Run {
    fn new(a: Vec2, b: Vec2, half: f32, z: f32, rise: f32, steps: u32) -> Self {
        Self {
            start: a,
            dir: (b - a).normalize(),
            len: a.distance(b),
            half,
            z,
            rise,
            steps,
        }
    }
    pub fn side(self) -> Vec2 {
        self.dir.perp()
    }
    pub fn at(self, x: f32, y: f32) -> Vec3 {
        (self.start + self.dir * x + self.side() * y).extend(self.z + self.rise * x / self.len)
    }
    pub fn sample(self, p: Vec2) -> Option<f32> {
        let d = p - self.start;
        let x = d.dot(self.dir);
        (x >= -0.001 && x <= self.len + 0.001 && d.dot(self.side()).abs() <= self.half)
            .then_some(self.z + self.rise * x / self.len)
    }
}
pub struct Layout(pub Vec<Run>);
impl Layout {
    pub fn new() -> Self {
        let mut runs = Vec::new();
        for (a, b, n) in EXITS {
            runs.push(Run::new(b, a, 1.95, 0., 5., n));
        }
        for (a, b, w) in [
            ((136., 10.), (138., 0.), 2.3),
            ((106., -21.), (119., -18.), 2.4),
            ((123., -31.), (133., -18.), 2.4),
            ((118., -18.), (128., -25.), 2.5),
            ((118., -18.), (130., 0.), 2.8),
            ((130., 0.), (147., 0.), 3.1),
            ((140., 0.), (179., 0.), 7.),
            ((176., 0.), (186., 0.), 4.5),
        ] {
            let a = Vec2::from(a);
            let b = Vec2::from(b);
            let d = (b - a).normalize();
            runs.push(Run::new(
                a - d * 0.65,
                b + d * if b.x == 186. { 0. } else { 1. },
                w,
                0.,
                0.,
                0,
            ));
        }
        for y in [-3., 0., 3.] {
            runs.push(Run::new(vec2(186., y), vec2(261., y), 1.25, 0., BOTTOM, 0));
        }
        for y in [-6.9, 6.9] {
            runs.push(Run::new(vec2(213., y), vec2(328., y), 2.9, BOTTOM, 0., 0));
        }
        runs.push(Run::new(vec2(261., 0.), vec2(310., 0.), 3.6, BOTTOM, 0., 0));
        for i in 0..7 {
            let x = 263. + 7. * i as f32;
            runs.push(Run::new(vec2(x, -5.), vec2(x, 5.), 2., BOTTOM, 0., 0));
        }
        Self(runs)
    }
    pub fn floor(&self, p: Vec2, z: f32) -> Option<f32> {
        if (p.x - 151.275).abs() < 0.28 && (p.y.abs() - 5.).abs() < 0.23 {
            return None;
        }
        if z < BOTTOM + 0.5
            && (p.y.abs() - 3.8).abs() < 0.53
            && (265.5..309.5).contains(&p.x)
            && (p.x - 265.5) % 7. < 2.
        {
            return None;
        }
        // Stair treads cover the overlap with the flat landing.
        self.0
            .iter()
            .filter_map(|r| r.sample(p))
            .find(|h| (h - z).abs() < 0.45)
    }
    pub fn walk(&self, p: &mut Vec3, d: Vec2) {
        // Small swept increments keep the narrow escalator dividers impermeable.
        let n = (d.length() / 0.08).ceil().max(1.) as usize;
        let d = d / n as f32;
        for _ in 0..n {
            for delta in [d, vec2(d.x, 0.), vec2(0., d.y)] {
                let q = p.truncate() + delta;
                if delta == Vec2::ZERO {
                    continue;
                }
                if let Some(h) = self.floor(q, p.z)
                    && [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y]
                        .iter()
                        .all(|v| self.floor(q + *v * 0.24, h).is_some())
                {
                    *p = q.extend(h);
                    break;
                }
            }
        }
    }
}
