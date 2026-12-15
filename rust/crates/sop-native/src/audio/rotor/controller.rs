use super::{OPS, Op, Plan, VOICES};
use sop_app::sound::{EarRight, source_pan};
use sop_core::interaction::distance;
pub const LIMIT: usize = 1024;
const KEYS: usize = 2048;
const PROBES: usize = 16384;
#[derive(Clone, Copy, Debug)]
pub struct Input {
    /// Full Source epoch/serial plus an independent aircraft domain. No high
    /// identity bit is discarded when Police and Player serials coincide.
    pub key: u128,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vy: f64,
    pub spin: f64,
    pub mine: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Listener {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Actual s.car velocity. A flying listener does not invent a Car here.
    pub occupied_car_velocity: Option<[f64; 2]>,
    pub right: Option<EarRight>,
}
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub listener: Listener,
    pub sources: &'a [Input],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    TooMany,
    Invalid,
    DuplicateKey,
    KeyBudget,
    Full,
    Clock,
}
#[derive(Clone, Copy, Default)]
pub(super) struct Model {
    pub keys: [Option<u128>; VOICES],
}
/// Three-component source Math.hypot selection, distinct from 2D Doppler.
pub(super) fn distance3(x: f64, y: f64, z: f64) -> f64 {
    let a = [x.abs(), y.abs(), z.abs()];
    let max = a.into_iter().fold(0., f64::max);
    if max == 0. {
        return 0.;
    }
    if max.is_infinite() {
        return f64::INFINITY;
    }
    let mut sum = 0.;
    let mut compensation = 0.;
    for v in a {
        let v = v / max;
        let summand = v * v - compensation;
        let next = sum + summand;
        compensation = (next - sum) - summand;
        sum = next;
    }
    sum.sqrt() * max
}
impl Input {
    pub(crate) fn audible_distance(self,ear:[f64;3])->Option<f64> {
        if self.spin<=0.01 {return None;}
        let d=if self.mine {0.}else{distance3(self.x-ear[0],self.y-ear[1],self.z-ear[2])};
        (d<450.).then_some(d)
    }
}
impl Model {
    pub fn plan(&mut self, f: Frame<'_>) -> Result<Plan, Error> {
        let l = f.listener;
        if f.sources.len() > LIMIT {
            return Err(Error::TooMany);
        }
        if ![l.x, l.y, l.z].into_iter().all(f64::is_finite)
            || l.right
                .is_some_and(|r| !r.x.is_finite() || !r.z.is_finite())
            || l.occupied_car_velocity
                .is_some_and(|v| !v.into_iter().all(f64::is_finite))
        {
            return Err(Error::Invalid);
        }
        // Fixed bounded proof of real lifetime uniqueness; never truncate actors.
        let mut keys = [None; KEYS];
        let mut probes = 0;
        let mut near: [Option<(usize, f64)>; VOICES] = [None; VOICES];
        for (i, r) in f.sources.iter().enumerate() {
            if ![r.x, r.y, r.z, r.vx, r.vy, r.spin]
                .into_iter()
                .all(f64::is_finite)
                || !(0. ..=1.).contains(&r.spin)
            {
                return Err(Error::Invalid);
            }
            let mut k = (r.key.wrapping_mul(0x9e3779b97f4a7c15) >> 32) as usize & (KEYS - 1);
            loop {
                probes += 1;
                if probes > PROBES {
                    return Err(Error::KeyBudget);
                }
                if keys[k] == Some(r.key) {
                    return Err(Error::DuplicateKey);
                }
                if keys[k].is_none() {
                    keys[k] = Some(r.key);
                    break;
                }
                k = (k + 1) & (KEYS - 1);
            }
            let Some(d) = r.audible_distance([l.x,l.y,l.z]) else { continue; };
            let mut c = (i, d);
            for slot in &mut near {
                if slot.is_none_or(|old| c.1 < old.1 || (c.1 == old.1 && c.0 < old.0)) {
                    if let Some(old) = slot.replace(c) {
                        c = old;
                    } else {
                        break;
                    }
                }
            }
        }
        let mut p = Plan {
            heard: near.iter().flatten().count() as u8,
            ..Plan::default()
        };
        for (slot, key) in self.keys.iter_mut().enumerate() {
            if key.is_some_and(|key| !near.iter().flatten().any(|(n, _)| f.sources[*n].key == key))
            {
                *key = None;
                p.ops[p.count] = Op {
                    slot,
                    release: true,
                    ..Op::default()
                };
                p.count += 1;
            }
        }
        for (n, d) in near.into_iter().flatten() {
            let r = f.sources[n];
            let slot = self
                .keys
                .iter()
                .position(|k| *k == Some(r.key))
                .or_else(|| self.keys.iter().position(Option::is_none))
                .expect("two selected source voices");
            let fresh = self.keys[slot] != Some(r.key);
            self.keys[slot] = Some(r.key);
            let dx = l.x - r.x;
            let dy = l.y - r.y;
            let [vx, vy] = l.occupied_car_velocity.unwrap_or([0.; 2]);
            let toward = if r.mine {
                0.
            } else {
                ((r.vx - vx) * dx + (r.vy - vy) * dy) / distance(dx, dy).max(1.)
            };
            let doppler = 343. / (343. - toward.clamp(-60., 60.));
            let dull = if r.mine {
                1.
            } else {
                (1. - d / 500.).clamp(0.3, 1.)
            };
            let values = [
                (19. * r.spin).max(0.5) * doppler,
                (250. + 350. * r.spin) * dull,
                4200. * (0.4 + 0.6 * r.spin) * doppler,
                (if r.mine { 0.025 } else { 0.012 * dull * dull }) * r.spin,
                0.24 * r.spin.powi(2)
                    * (if r.mine {
                        1.
                    } else {
                        2. * (30. / (30. + d)) * (1. - d / 450.).clamp(0., 1.)
                    }),
                if r.mine {
                    0.
                } else {
                    source_pan(-dx, -dy, d, 60., l.right, 0.8)
                },
                if r.mine { 1. } else { 0. },
                if r.mine { 0. } else { 1. },
            ];
            if !values.into_iter().all(f64::is_finite) {
                return Err(Error::Invalid);
            }
            p.ops[p.count] = Op {
                slot,
                fresh,
                values,
                ..Op::default()
            };
            p.count += 1;
        }
        debug_assert!(p.count <= OPS);
        Ok(p)
    }
}
