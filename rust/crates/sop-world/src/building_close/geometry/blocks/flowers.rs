//! Geraniums in boxes on the window sills: single leaves and heads of florets on
//! the lower floors, fewer and larger ones further up. The plants dry out in
//! winter as those on the balconies do.
use super::*;

/// Width of a box with the gap beside it.
const PITCH: f64 = 0.80;
const HALF: f64 = 0.385;
const LEAVES: [u32; 5] = [0x4c6b38, 0x5b7d42, 0x3f5b33, 0x6b8a4b, 0x557343];
const BLOOMS: [[u32; 3]; 4] = [
    [0xb3202e, 0xc93a3c, 0x96182a],
    [0xb3202e, 0xc93a3c, 0x96182a],
    [0xd9718a, 0xe79bab, 0xc4566f],
    [0xe9e4da, 0xdcd3c8, 0xf0d9d9],
];
const BOXES: [u32; 4] = [0x7d4a37, 0x3a4a3a, 0x4a4b4c, 0xb9b4a8];

struct Dice(u32);
impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f64 / 16777216.
    }
    fn swing(&mut self) -> f64 {
        self.roll() * 2. - 1.
    }
}
/// A disc of `sides` corners about `c`, facing `n`, its rim raised into a shallow cup.
fn disc(out: &mut Faces, c: DVec3, n: DVec3, radius: f64, cup: f64, sides: usize, turn: f64, paint: u32, ao: f64) {
    let n = n.normalize();
    let u = DVec3::Y.cross(n).normalize_or(DVec3::X);
    let w = n.cross(u);
    let points = (0..sides)
        .map(|k| {
            let a = turn + k as f64 * std::f64::consts::TAU / sides as f64;
            let r = radius * if k % 2 == 0 { 1. } else { 0.88 };
            let q = c + (u * a.cos() + w * a.sin()) * r + n * cup * if k % 2 == 0 { 1. } else { 0.3 };
            P::new(q.x, q.y, q.z)
        })
        .collect();
    out.0.push(Face { points, layer: 0, kind: PAINT, ao, paint: Some(color(paint)), finish: Some(tables().flowers) });
}
/// Boxes along a sill from `l` to `r` at height `y`, their middle `z` before the wall.
pub fn boxes(out: &mut Faces, [l, r]: V, y: f64, z: f64, v: f64, fine: bool) {
    let n = ((r - l) / PITCH).floor().max(1.) as usize;
    let mut dice = Dice((v * 4294967295.) as u32);
    let paint = BOXES[(v * 4.) as usize % 4];
    let bloom = BLOOMS[(v * 29.) as usize % 4];
    let trails = (v * 13.).fract() < 0.4;
    for i in 0..n {
        let x = (l + r) * 0.5 + (i as f64 - (n - 1) as f64 * 0.5) * PITCH;
        let from = out.0.len();
        let half = HALF.min((r - l) * 0.5 - 0.02);
        out.block([x - half + 0.012, y, x + half - 0.012, y + 0.135], z - 0.085, z + 0.080, PAINT);
        out.block([x - half, y + 0.135, x + half, y + 0.155], z - 0.095, z + 0.092, PAINT);
        out.painted(from, color(paint));
        plants(out, DVec3::new(x, y + 0.15, z), half, trails, bloom, fine, &mut dice);
    }
}
fn plants(out: &mut Faces, at: DVec3, half: f64, trails: bool, bloom: [u32; 3], fine: bool, dice: &mut Dice) {
    let (leaves, size) = if fine { (100, 0.032) } else { (22, 0.056) };
    let lumps = [dice.roll(), dice.roll(), dice.roll()].map(|k| k * 6.28);
    let high = |x: f64| 0.115 + 0.035 * (x * 9. + lumps[0]).sin() + 0.022 * (x * 21. + lumps[1]).sin();
    for i in 0..leaves {
        // Spread evenly along the box, then shaken.
        let k = (i as f64 + dice.roll()) / leaves as f64 * 2. - 1.;
        let x = k * (half + 0.02);
        // The inner leaves first, dark; the outer ones over them.
        let outer = i % 3 != 0;
        let a = (0.12 + 0.76 * (i as f64 * 0.618).fract()) * std::f64::consts::PI;
        let reach = if outer { 1. } else { 0.66 };
        let (mut p, mut n) = (
            DVec3::new(x, high(x) * reach * a.sin(), 0.135 * reach * a.cos() + 0.02),
            DVec3::new(dice.swing() * 0.5, a.sin() + 0.25, a.cos() + 0.45),
        );
        if trails && i % 2 == 0 {
            let fall = dice.roll() * dice.roll().sqrt() * (0.22 + 0.08 * (x * 13. + lumps[2]).sin());
            p = DVec3::new(x, 0.03 - fall, 0.115 + 0.03 * dice.roll());
            n = DVec3::new(dice.swing() * 0.5, 0.25 + dice.roll() * 0.4, 1.);
        }
        let paint = LEAVES[if outer { (dice.roll() * 5.) as usize } else { 2 }];
        let r = size * (0.75 + dice.roll() * 0.5);
        disc(out, at + p, n, r, r * 0.22, if fine { 7 } else { 5 }, dice.roll() * 6.28, paint, if outer { 0.95 } else { 0.55 });
    }
    let heads = if fine { 9 } else { 5 };
    for i in 0..heads {
        let x = ((i as f64 + 0.15 + 0.7 * dice.roll()) / heads as f64 * 2. - 1.) * half * 0.94;
        let hangs = trails && i % 2 == 1;
        let c = at
            + if hangs {
                DVec3::new(x, 0.02 - dice.roll() * 0.17, 0.165 + dice.roll() * 0.02)
            } else {
                DVec3::new(x, high(x) + 0.035 + dice.roll() * 0.055, 0.02 + dice.swing() * 0.085)
            };
        if !hangs {
            let foot = at + DVec3::new(x * 0.96, 0.03, 0.02);
            let from = out.0.len();
            out.bar([foot.x, foot.y, foot.z], [c.x, c.y, c.z], 0.002, PAINT);
            for f in &mut out.0[from..] {
                f.paint = Some(color(LEAVES[4]));
                f.finish = Some(tables().flowers);
            }
        }
        // A head: florets over the upper and outer part of a ball.
        let radius = 0.034 + dice.roll() * 0.014;
        // Dark stalks fill the ball, so that no daylight shows between the florets.
        for n in [DVec3::new(0., 0.3, 1.), DVec3::new(0., 1., 0.35)] {
            disc(out, c, n, radius * 0.92, 0., 8, 0., 0x5a1a20, 0.6);
        }
        let florets = if fine { 15 } else { 5 };
        for k in 0..florets {
            let up = 1. - 1.35 * (k as f64 + 0.5) / florets as f64;
            let side = (1. - up * up).max(0.).sqrt();
            let a = k as f64 * 2.39996 + lumps[1];
            let n = DVec3::new(side * a.cos(), up, side * a.sin());
            if n.z < -0.55 {
                continue;
            }
            let r = radius * if fine { 0.56 } else { 0.95 };
            disc(out, c + n * radius, n, r, r * 0.25, 5, a, bloom[(dice.roll() * 3.) as usize], if up < 0. { 0.75 } else { 1. });
        }
    }
}
