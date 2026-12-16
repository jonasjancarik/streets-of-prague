//! Source skids.ts. Geometry persists independently of the wheel owner.
use anyhow::{Result, ensure};
use sop_render::skids::{Piece, SLOTS};
use std::mem::size_of;

#[derive(Clone, Copy, Default)]
struct Wheel {
    on: bool,
    run: f64,
    point: [f64; 2],
    edges: [[f64; 3]; 2],
    strength: f64,
}

pub(super) struct Tracks<K> {
    pub pieces: Vec<Piece>,
    pub laid: u64,
    pub missing: u64,
    wheels: Vec<(K, [Wheel; 4])>,
}

pub(super) struct Car<K> {
    pub key: K,
    pub point: [f64; 2],
    pub heading: f64,
    pub dimensions: [f64; 2],
    pub speed: f64,
    pub back: f64,
    pub front: f64,
    pub two: bool,
    pub bike: bool,
    pub traffic: bool,
}

impl<K: Copy + Ord> Tracks<K> {
    pub fn wheel_bytes(n: usize) -> usize {
        n * size_of::<(K, [Wheel; 4])>()
    }
    pub fn bytes(&self) -> usize {
        Self::wheel_bytes(self.wheels.capacity()) + SLOTS * size_of::<Piece>()
    }
    pub fn new(count: usize) -> Result<Self> {
        let mut pieces = Vec::new();
        pieces.try_reserve_exact(SLOTS)?;
        ensure!(pieces.capacity() == SLOTS, "skid ring allocation");
        let mut s = Self {
            pieces,
            laid: 0,
            missing: 0,
            wheels: Vec::new(),
        };
        s.grow(count)?;
        Ok(s)
    }
    // Allocate before replacing either retained census. A failed spray growth
    // drops this candidate without changing the charged wheel bank.
    pub fn prepare_growth(&mut self, n: usize) -> Result<impl FnOnce() + '_> {
        ensure!(n > self.wheels.capacity(), "skid growth order");
        let mut next = Vec::new();
        next.try_reserve_exact(n)?;
        ensure!(next.capacity() == n, "skid wheel growth");
        next.extend_from_slice(&self.wheels);
        Ok(move || self.wheels = next)
    }
    fn grow(&mut self, n: usize) -> Result<()> {
        if n <= self.wheels.capacity() {
            return Ok(());
        }
        self.wheels.try_reserve_exact(n - self.wheels.len())?;
        ensure!(self.wheels.capacity() == n, "skid wheel allocation");
        Ok(())
    }
    pub fn reset(&mut self) {
        self.wheels.clear();
        self.pieces.clear();
        self.laid = 0;
        self.missing = 0;
    }
    pub fn retain(&mut self, mut alive: impl FnMut(K) -> bool) {
        self.wheels.retain(|(k, _)| alive(*k));
    }
    pub fn update(
        &mut self,
        now: f64,
        snow: f64,
        c: Car<K>,
        mut height: impl FnMut(f64, f64) -> Option<f64>,
    ) -> Result<()> {
        if c.traffic || c.bike {
            return Ok(());
        }
        ensure!(
            [
                now,
                snow,
                c.heading,
                c.speed,
                c.back,
                c.front,
                c.point[0],
                c.point[1],
                c.dimensions[0],
                c.dimensions[1]
            ]
            .into_iter()
            .all(|n| (n as f32).is_finite())
                && (0. ..=1.).contains(&snow),
            "nonfinite Source skid input"
        );
        let back = if c.speed > 1. {
            c.back.max(if snow > 0.25 { 0.45 * snow } else { 0. })
        } else {
            0.
        };
        let front = if c.speed > 1. { c.front } else { 0. };
        // Parked rows query previous wheel runs too. Keep this sparse
        // bank ordered independently of the visible draw order.
        let idx = match self.wheels.binary_search_by_key(&c.key, |p| p.0) {
            Ok(i) => i,
            Err(_) if back <= 0. && front <= 0. => return Ok(()),
            Err(i) => {
                ensure!(
                    self.wheels.len() < self.wheels.capacity(),
                    "Source skid owner capacity"
                );
                self.wheels.insert(i, (c.key, [Wheel::default(); 4]));
                i
            }
        };
        let (fy, fx) = c.heading.sin_cos();
        let length = c.dimensions[0] * 0.5 - if c.two { 0.3 } else { 0.75 };
        let width = if c.two {
            0.
        } else {
            c.dimensions[1] * 0.5 - 0.25
        };
        let step = if c.back > 0.05 || c.front > 0.05 {
            0.35
        } else {
            1.2
        };
        for (i, w) in self.wheels[idx]
            .1
            .iter_mut()
            .take(if c.two { 1 } else { 4 })
            .enumerate()
        {
            let s = if i < 2 { back } else { front };
            if s <= 0.02 {
                w.on = false;
                continue;
            }
            let a = if i < 2 { -length } else { length };
            let b = if i % 2 == 0 { width } else { -width };
            let x = c.point[0] + fx * a - fy * b;
            let y = c.point[1] + fy * a + fx * b;
            let dx = x - w.point[0];
            let dy = y - w.point[1];
            let d = dx.hypot(dy);
            let start = !w.on || d > 4.;
            if !start && d < step {
                continue;
            }
            let Some(z) = height(x, y).filter(|v| (*v as f32).is_finite()) else {
                // A missing streamed surface must not join two unrelated decks.
                w.on = false;
                self.missing = self.missing.saturating_add(1);
                continue;
            };
            let (ux, uy) = if d > 0.05 && d < 4. {
                (dx / d, dy / d)
            } else {
                (fx, fy)
            };
            let old = w.edges;
            w.point = [x, y];
            w.edges = [
                [x - uy * 0.13, z + 0.04, -(y + ux * 0.13)],
                [x + uy * 0.13, z + 0.04, -(y - ux * 0.13)],
            ];
            if start {
                w.strength = 0.;
                w.run = 0.;
                w.on = true;
                continue;
            }
            let prior = w.strength;
            w.run += d;
            w.strength = s * (0.2 + w.run).min(1.);
            let piece = Piece {
                corners: [old[0], old[1], w.edges[0], w.edges[1]].map(|p| p.map(|v| v as f32)),
                mark: [now as f32, (prior * 0.6) as f32, (w.strength * 0.6) as f32],
            };
            if self.pieces.len() < SLOTS {
                self.pieces.push(piece);
            } else {
                self.pieces[self.laid as usize % SLOTS] = piece;
            }
            self.laid = self
                .laid
                .checked_add(1)
                .ok_or_else(|| anyhow::anyhow!("skid sequence"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn car(x: f64) -> Car<u32> {
        Car {
            key: 7,
            point: [x, 2.],
            heading: 0.,
            dimensions: [4.7, 1.82],
            speed: 6.,
            back: 0.8,
            front: 0.3,
            two: false,
            bike: false,
            traffic: false,
        }
    }
    fn deck(x: f64, y: f64) -> Option<f64> {
        Some(10. + x * 0.1 + y * 0.02)
    }
    #[test]
    fn sliding_front_and_rear_use_wheel_ground_and_restart_after_gaps() {
        let mut t = Tracks::new(1).unwrap();
        for (i, x) in [0., 0.34, 0.4, 1.].into_iter().enumerate() {
            t.update(i as f64 / 60., 0., car(x), deck).unwrap();
        }
        assert_eq!(t.laid, 8);
        // Original skids.ts uses a new wheel's zero point for the across
        // direction when its first position is within four metres of origin.
        let p = t.pieces[0];
        assert_eq!(p.corners[0], [-1.7114002, 9.9332, -2.5929923]);
        assert_eq!(p.corners[1], [-1.4885999, 9.9332, -2.7270076]);
        assert_eq!(p.mark, [2. / 60., 0., 0.288]);
        assert_eq!(t.pieces[2].mark[2], 0.108);
        assert_eq!(t.pieces[4].mark[1], p.mark[2]);
        t.update(1., 0., car(7.), deck).unwrap();
        t.update(2., 0., car(8.), |_, _| None).unwrap();
        t.update(3., 0., car(9.), deck).unwrap();
        assert_eq!((t.laid, t.missing), (8, 4));
        t.retain(|_| false);
        t.update(4., 0., car(10.), deck).unwrap();
        assert_eq!(t.laid, 8);
        t.reset();
        assert_eq!((t.laid, t.pieces.len()), (0, 0));
    }
    #[test]
    fn snow_threshold_and_two_wheel_exclusions() {
        let mut t = Tracks::new(1).unwrap();
        for x in [0., 1.5, 3.] {
            t.update(
                x,
                1.,
                Car {
                    traffic: true,
                    ..car(x)
                },
                deck,
            )
            .unwrap();
            t.update(
                x,
                1.,
                Car {
                    bike: true,
                    two: true,
                    ..car(x)
                },
                deck,
            )
            .unwrap();
            t.update(
                x,
                0.25,
                Car {
                    back: 0.,
                    front: 0.,
                    ..car(x)
                },
                deck,
            )
            .unwrap();
        }
        assert_eq!(t.laid, 0);
        for x in [3., 4., 4.25] {
            t.update(
                x,
                1.,
                Car {
                    back: 0.,
                    front: 0.,
                    ..car(x)
                },
                deck,
            )
            .unwrap();
        }
        assert_eq!(t.laid, 2);
        assert_eq!(t.pieces[0].mark, [4.25, 0., 0.27]);
        t.prepare_growth(2).unwrap()();
        for x in [5., 5.4] {
            t.update(
                x,
                0.,
                Car {
                    key: 9,
                    two: true,
                    ..car(x)
                },
                deck,
            )
            .unwrap();
        }
        assert_eq!(t.laid, 3);
        assert_eq!(t.pieces[2].corners[0][2], -2.1076021);
    }
    #[test]
    fn wrapping_keeps_paid_storage_and_refuses_unpaid_owner() {
        let mut t = Tracks::new(1).unwrap();
        let storage = t.pieces.as_ptr();
        for i in 0..=1025 {
            t.update(i as f64 / 60., 0., car(i as f64), deck).unwrap();
        }
        assert_eq!(t.laid, 4100);
        assert_eq!(t.pieces.len(), 4096);
        assert_eq!(t.pieces.as_ptr(), storage);
        assert_eq!(t.pieces[0].mark[0], 1025. / 60.);
        assert!(
            t.update(
                20.,
                0.,
                Car {
                    key: 2,
                    ..car(1026.)
                },
                deck
            )
            .is_err()
        );
    }
}
