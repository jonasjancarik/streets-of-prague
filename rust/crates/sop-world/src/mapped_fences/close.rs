//! Cold Source streetHedges.ts skin and cluster preparation. Patch insertion and
//! section order, including the patch-local cosmetic seed, remain Source-owned.
use super::{
    Kind, Section,
    geometry::{OUTLINE, noise},
};
use anyhow::{Result, ensure};
use glam::{DQuat, DVec3};
use std::mem::size_of;

const MAX_PATCHES: usize = 256;
// Each hedge section owns 96 skin vertices plus up to two end caps.
// Beta 95_75 exceeds 65,536 vertices. Charge skin and compact sprays
// together against the remaining worker and resident bytes in reserve().
const MAX_SKIN: usize = super::MAX_SECTIONS * (96 + 2 * 24);
const MAX_LEAF_BYTES: usize = super::PREPARATION_BYTES;
const MAX_LEAVES: usize = MAX_LEAF_BYTES / size_of::<Leaf>();
pub const QUAD_INDICES: [u32; 6] = [0, 1, 2, 0, 2, 3];
const _: () = assert!(MAX_LEAVES * QUAD_INDICES.len() <= u32::MAX as usize);
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Skin {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub height: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Leaf {
    pub centre: [f32; 3],
    pub normal: [f32; 3],
    pub leaf: [f32; 4],
    /// Original final-f32 corners: no GPU reconstruction or rounding.
    pub corners: [[f32; 3]; 4],
}
const _: () = assert!(size_of::<Skin>() == 36 && size_of::<Leaf>() == 88);
#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub centre: [f64; 2],
    pub radius: f64,
    pub skin: [u32; 2],
    pub leaves: [u32; 2],
}
/// Source streetHedges.ts ranges relative to each patch's GPU buffers.
#[derive(Clone, Copy, Debug)]
pub struct Sprays {
    pub section: u32,
    pub patch: u32,
    pub skin: [u32; 2],
    pub leaves: [u32; 2],
}
#[derive(Default)]
pub struct Prepared {
    pub skin: Vec<Skin>,
    pub leaves: Vec<Leaf>,
    pub patches: Vec<Patch>,
    pub sprays: Vec<Sprays>,
    pub work: u64,
    pub peak: usize,
}
impl Prepared {
    pub fn heap_bytes(&self) -> usize {
        self.skin.capacity() * 36
            + self.leaves.capacity() * size_of::<Leaf>()
            + self.sprays.capacity() * size_of::<Sprays>()
            + self.patches.capacity() * size_of::<Patch>()
    }
    pub fn gpu_bytes(&self) -> usize {
        self.skin.len() * 36 + self.leaves.len() * size_of::<Leaf>()
    }
}
#[derive(Clone, Copy)]
struct Ref {
    section: usize,
    patch: usize,
    own: [bool; 2],
}
#[derive(Clone, Copy)]
struct Group {
    key: [f64; 2],
    bounds: [f64; 4],
}
struct Meter<'a> {
    work: u64,
    cap: u64,
    cancel: &'a dyn Fn() -> bool,
}
impl Meter<'_> {
    fn tick(&mut self, n: u64) -> Result<()> {
        ensure!(!(self.cancel)(), "close hedge cancelled");
        self.work = self
            .work
            .checked_add(n)
            .ok_or_else(|| anyhow::anyhow!("close hedge work overflow"))?;
        ensure!(self.work <= self.cap, "close hedge work limit");
        Ok(())
    }
}
fn endpoint(s: &Section, end: usize) -> [f64; 2] {
    let k = end * 2;
    [
        (f64::from(s.endpoints[k]) * 10. + 0.5).floor(),
        (f64::from(s.endpoints[k + 1]) * 10. + 0.5).floor(),
    ]
}
fn reserve<T>(v: &mut Vec<T>, n: usize, max: usize, live: usize, cap: usize) -> Result<()> {
    ensure!(n <= max, "close hedge count limit");
    let extra = n
        .checked_mul(size_of::<T>())
        .ok_or_else(|| anyhow::anyhow!("close hedge bytes overflow"))?;
    ensure!(
        live.checked_add(extra).is_some_and(|x| x <= cap),
        "close hedge preparation bytes"
    );
    v.try_reserve_exact(n)?;
    ensure!(
        live + v.capacity() * size_of::<T>() <= cap,
        "close hedge actual allocation"
    );
    Ok(())
}
pub(super) fn build(
    sections: &[Section],
    bytes: usize,
    work: u64,
    cancel: &dyn Fn() -> bool,
) -> Result<Prepared> {
    let mut meter = Meter {
        work: 0,
        cap: work,
        cancel,
    };
    let hedges = sections
        .iter()
        .filter(|s| s.kind == Kind::Hedge as u32)
        .count();
    let mut refs = Vec::new();
    reserve(&mut refs, hedges, super::MAX_SECTIONS, 0, bytes)?;
    let mut groups = Vec::<Group>::new();
    reserve(
        &mut groups,
        hedges.min(MAX_PATCHES),
        MAX_PATCHES,
        refs.capacity() * size_of::<Ref>(),
        bytes,
    )?;
    for (section, s) in sections.iter().enumerate() {
        meter.tick(1)?;
        if s.kind != Kind::Hedge as u32 {
            continue;
        }
        ensure!(s.height > 0., "close hedge positive source height");
        let e = s.endpoints.map(f64::from);
        let key = [((e[0] + e[2]) / 40.).floor(), ((e[1] + e[3]) / 40.).floor()];
        let mut patch = None;
        for (i, g) in groups.iter().enumerate() {
            meter.tick(1)?;
            if g.key == key {
                patch = Some(i);
                break;
            }
        }
        let patch = match patch {
            Some(i) => i,
            None => {
                ensure!(groups.len() < MAX_PATCHES, "close hedge patch limit");
                groups.push(Group {
                    key,
                    bounds: [
                        f64::INFINITY,
                        f64::INFINITY,
                        f64::NEG_INFINITY,
                        f64::NEG_INFINITY,
                    ],
                });
                groups.len() - 1
            }
        };
        let b = &mut groups[patch].bounds;
        for k in [0, 2] {
            b[0] = b[0].min(e[k]);
            b[1] = b[1].min(e[k + 1]);
            b[2] = b[2].max(e[k]);
            b[3] = b[3].max(e[k + 1]);
        }
        let mut own = [false; 2];
        for (end, own) in own.iter_mut().enumerate() {
            let key = endpoint(s, end);
            let mut count = 0;
            for other in sections {
                meter.tick(1)?;
                if other.kind == Kind::Hedge as u32 {
                    for j in 0..2 {
                        if endpoint(other, j) == key {
                            count += 1
                        }
                    }
                }
            }
            *own = count == 1;
        }
        refs.push(Ref {
            section,
            patch,
            own,
        });
    }
    let scratch = refs.capacity() * size_of::<Ref>() + groups.capacity() * size_of::<Group>();
    let (mut skins, mut sprays) = (0usize, 0usize);
    for r in &refs {
        meter.tick(1)?;
        let s = &sections[r.section];
        let g = Grown::new(s);
        skins = skins
            .checked_add(96 + 24 * r.own.into_iter().filter(|x| *x).count())
            .ok_or_else(|| anyhow::anyhow!("close hedge count overflow"))?;
        let n = jsround(g.len * Outline::new(g.at(0.5)[1], g.h).round * 17.)?;
        sprays = sprays
            .checked_add(n)
            .ok_or_else(|| anyhow::anyhow!("close hedge count overflow"))?;
        for (end, own) in r.own.iter().enumerate() {
            if *own {
                sprays = sprays
                    .checked_add(jsround(g.at(end as f64)[1] * 2. * g.h * 17. * 3.)?)
                    .ok_or_else(|| anyhow::anyhow!("close hedge count overflow"))?;
            }
        }
    }
    let mut out = Prepared::default();
    reserve(&mut out.skin, skins, MAX_SKIN, scratch, bytes)?;
    let live = scratch + out.heap_bytes();
    ensure!(
        sprays
            .checked_mul(size_of::<Leaf>())
            .is_some_and(|n| n <= MAX_LEAF_BYTES),
        "close hedge stored leaf byte limit"
    );
    reserve(&mut out.leaves, sprays, MAX_LEAVES, live, bytes)?;
    ensure!(
        out.leaves.capacity() * size_of::<Leaf>() <= MAX_LEAF_BYTES,
        "close hedge actual stored leaf byte limit"
    );
    let live = scratch + out.heap_bytes();
    reserve(&mut out.patches, groups.len(), MAX_PATCHES, live, bytes)?;
    let live = scratch + out.heap_bytes();
    reserve(&mut out.sprays, hedges, super::MAX_SECTIONS, live, bytes)?;
    out.peak = scratch + out.heap_bytes();
    for (patch, group) in groups.iter().enumerate() {
        let skin = out.skin.len() as u32;
        let first = out.leaves.len() as u32;
        let mut ordinal = 0u32;
        for r in &refs {
            meter.tick(1)?;
            if r.patch != patch {
                continue;
            }
            let s = &sections[r.section];
            let g = Grown::new(s);
            let start = out.skin.len() as u32;
            let leaf = out.leaves.len() as u32;
            skin_section(&mut out, &g, ordinal, r.own, &mut meter)?;
            let mut rng = Random::new(s, ordinal);
            let n = jsround(g.len * Outline::new(g.at(0.5)[1], g.h).round * 17.)?;
            for _ in 0..n {
                meter.tick(1)?;
                let past = 0.32 / g.len;
                let f = -past + (1. + 2. * past) * rng.next();
                let [tall, wide] = g.at(f.clamp(0., 1.));
                let o = Outline::new(wide, g.h * tall);
                let (across, up, oa, ou) = o.point(0.03 + 0.94 * rng.next());
                let depth = rng.next();
                let off = -0.03 + 0.14 * depth;
                let normal = DVec3::new(g.nx * oa, ou, -g.ny * oa).normalize_or_zero();
                let x = g.x + g.dx * f + g.nx * across + normal.x * off;
                let y = g.y + g.dy * f + g.ny * across - normal.z * off;
                let z = g.z + up + normal.y * off;
                spray(
                    &mut out,
                    &mut rng,
                    [x, y, z],
                    normal,
                    depth,
                    up / (g.h * tall),
                    &mut meter,
                )?;
            }
            for (end, own) in r.own.iter().enumerate() {
                if !own {
                    continue;
                }
                let f = end as f64;
                let sign = if end == 0 { -1. } else { 1. };
                let [tall, wide] = g.at(f);
                let o = Outline::new(wide, g.h * tall);
                for _ in 0..jsround(wide * 2. * g.h * 17. * 3.)? {
                    meter.tick(1)?;
                    let high = (0.04 + 0.96 * rng.next()) * g.h * tall;
                    let side = rng.next() * 2. - 1.;
                    let across = side * o.reach(high);
                    let depth = rng.next();
                    let off = -0.03 + 0.14 * depth;
                    let rise = (high / (g.h * tall) - 0.5) * 1.1;
                    let normal = DVec3::new(
                        g.ax * sign + g.nx * side * 0.9,
                        0.1 + rise.max(0.),
                        -(g.ay * sign + g.ny * side * 0.9),
                    )
                    .normalize_or_zero();
                    spray(
                        &mut out,
                        &mut rng,
                        [
                            g.x + g.dx * f + g.nx * across + normal.x * off,
                            g.y + g.dy * f + g.ny * across - normal.z * off,
                            g.z + high,
                        ],
                        normal,
                        depth,
                        high / (g.h * tall),
                        &mut meter,
                    )?;
                }
            }
            out.sprays.push(Sprays {
                section: r.section as u32,
                patch: patch as u32,
                skin: [start - skin, out.skin.len() as u32 - start],
                leaves: [leaf - first, out.leaves.len() as u32 - leaf],
            });
            ordinal += 1;
        }
        let b = group.bounds;
        out.patches.push(Patch {
            centre: [(b[0] + b[2]) / 2., (b[1] + b[3]) / 2.],
            radius: (b[2] - b[0]).hypot(b[3] - b[1]) / 2. + 1.,
            skin: [skin, out.skin.len() as u32 - skin],
            leaves: [first, out.leaves.len() as u32 - first],
        });
    }
    ensure!(
        out.skin.len() == skins && out.leaves.len() == sprays,
        "close hedge complete source counts"
    );
    for skin in &out.skin {
        meter.tick(1)?;
        ensure!(
            bytemuck::cast_slice::<Skin, f32>(std::slice::from_ref(skin))
                .iter()
                .all(|v| v.is_finite()),
            "close hedge finite attributes"
        );
    }
    for leaf in &out.leaves {
        meter.tick(1)?;
        ensure!(
            bytemuck::cast_slice::<Leaf, f32>(std::slice::from_ref(leaf))
                .iter()
                .all(|v| v.is_finite()),
            "close hedge finite attributes"
        );
    }
    out.work = meter.work;
    Ok(out)
}
fn jsround(x: f64) -> Result<usize> {
    ensure!(
        x.is_finite() && x >= 0. && x <= MAX_LEAVES as f64,
        "close hedge finite count"
    );
    Ok((x + 0.5).floor() as usize)
}
struct Grown {
    x: f64,
    y: f64,
    z: f64,
    dx: f64,
    dy: f64,
    len: f64,
    ax: f64,
    ay: f64,
    nx: f64,
    ny: f64,
    h: f64,
    grown: [[f64; 2]; 3],
}
impl Grown {
    fn new(s: &Section) -> Self {
        let [x, y, bx, by] = s.endpoints.map(f64::from);
        let dx = bx - x;
        let dy = by - y;
        let len = dx.hypot(dy);
        Self {
            x,
            y,
            z: f64::from(s.ground),
            dx,
            dy,
            len,
            ax: dx / len,
            ay: dy / len,
            nx: dy / len,
            ny: -dx / len,
            h: f64::from(s.height),
            grown: std::array::from_fn(|i| {
                let f = i as f64 * 0.5;
                [
                    1. + (noise(x + dx * f, y + dy * f, 1.) - 0.5) * 0.16,
                    0.4 * (1. + (noise(x + dx * f, y + dy * f, 2.) - 0.5) * 0.3),
                ]
            }),
        }
    }
    fn at(&self, f: f64) -> [f64; 2] {
        let i = usize::from(f >= 0.5);
        let k = (f - i as f64 * 0.5) * 2.;
        std::array::from_fn(|j| self.grown[i][j] + (self.grown[i + 1][j] - self.grown[i][j]) * k)
    }
}
struct Outline {
    p: [[f64; 2]; 9],
    at: [f64; 9],
    round: f64,
}
impl Outline {
    fn new(w: f64, h: f64) -> Self {
        let p = OUTLINE.map(|[a, u]| [a * w, u * h]);
        let mut at = [0.; 9];
        for i in 1..9 {
            at[i] = at[i - 1] + (p[i][0] - p[i - 1][0]).hypot(p[i][1] - p[i - 1][1]);
        }
        Self {
            p,
            at,
            round: at[8],
        }
    }
    fn point(&self, t: f64) -> (f64, f64, f64, f64) {
        let d = t * self.round;
        let mut i = 1;
        while i < 8 && self.at[i] < d {
            i += 1
        }
        let a = self.p[i - 1];
        let b = self.p[i];
        let k = (d - self.at[i - 1]) / (self.at[i] - self.at[i - 1]).max(f64::MIN_POSITIVE);
        let ta = b[0] - a[0];
        let tu = b[1] - a[1];
        let len = ta.hypot(tu);
        (a[0] + ta * k, a[1] + tu * k, tu / len, -ta / len)
    }
    fn reach(&self, h: f64) -> f64 {
        for i in 1..5 {
            if self.p[i][1] >= h {
                let a = self.p[i - 1];
                let b = self.p[i];
                return a[0] + (b[0] - a[0]) * (h - a[1]) / (b[1] - a[1]);
            }
        }
        0.
    }
}
#[derive(Clone, Copy, Default)]
struct Point {
    p: [f64; 3],
    n: [f64; 3],
    uv: [f64; 2],
    across: f64,
    h: f64,
}
fn skin_section(
    out: &mut Prepared,
    g: &Grown,
    ordinal: u32,
    own: [bool; 2],
    meter: &mut Meter<'_>,
) -> Result<()> {
    let rings: [[Point; 9]; 3] = std::array::from_fn(|r| {
        let f = r as f64 * 0.5;
        let [tall, wide] = g.at(f);
        let o = Outline::new(wide + 0.015, g.h * tall + 0.015);
        std::array::from_fn(|k| {
            let [across, high] = o.p[k];
            let a = o.p[k.saturating_sub(1)];
            let b = o.p[(k + 1).min(8)];
            let (ta, tu) = if k == 0 {
                (0., 1.)
            } else if k == 8 {
                (0., -1.)
            } else {
                (b[0] - a[0], b[1] - a[1])
            };
            let len = ta.hypot(tu);
            Point {
                p: [
                    g.x + g.dx * f + g.nx * across,
                    g.z + high - 0.04,
                    -(g.y + g.dy * f + g.ny * across),
                ],
                n: [g.nx * tu / len, -ta / len, -g.ny * tu / len],
                uv: [(f64::from(ordinal) * 3. + f * g.len) / 1.15, o.at[k] / 1.15],
                across,
                h: high / (g.h * tall),
            }
        })
    });
    for r in 0..2 {
        for k in 0..8 {
            let q = [
                rings[r][k],
                rings[r + 1][k],
                rings[r + 1][k + 1],
                rings[r][k + 1],
            ];
            for i in [0, 1, 2, 0, 2, 3] {
                meter.tick(1)?;
                let p = q[i];
                out.skin.push(Skin {
                    position: p.p.map(|x| x as f32),
                    normal: p.n.map(|x| x as f32),
                    uv: p.uv.map(|x| x as f32),
                    height: p.h as f32,
                });
            }
        }
    }
    for (end, own) in own.iter().enumerate() {
        if !own {
            continue;
        }
        let ring = rings[end * 2];
        let centre = Point {
            p: std::array::from_fn(|k| (ring[0].p[k] + ring[8].p[k]) / 2.),
            ..Default::default()
        };
        let sign = if end == 0 { -1. } else { 1. };
        for k in 0..8 {
            let q = if end == 0 {
                [centre, ring[k], ring[k + 1]]
            } else {
                [centre, ring[k + 1], ring[k]]
            };
            for p in q {
                meter.tick(1)?;
                out.skin.push(Skin {
                    position: p.p.map(|x| x as f32),
                    normal: [(g.ax * sign) as f32, 0.25, (-g.ay * sign) as f32],
                    uv: [(p.across / 1.15 + 0.37) as f32, (p.h * g.h / 1.15) as f32],
                    height: p.h as f32,
                });
            }
        }
    }
    Ok(())
}
struct Random(u32);
impl Random {
    fn new(s: &Section, ordinal: u32) -> Self {
        let a = (f64::from(s.endpoints[0]) * 31. + 0.5).floor() as i32;
        let b = (f64::from(s.endpoints[1]) * 17. + 0.5).floor() as i32;
        Self(((a as u32 ^ b as u32).wrapping_mul(2654435761) ^ ordinal.wrapping_mul(97)).max(1))
    }
    fn next(&mut self) -> f64 {
        self.0 = (self.0 ^ (self.0 >> 15))
            .wrapping_mul(2246822519)
            .wrapping_add(0x9e3779b9);
        f64::from(self.0 >> 8) / 16777216.
    }
}
#[allow(clippy::approx_constant)] // Authored Source streetHedges.ts quarter-turn range.
fn spray(
    out: &mut Prepared,
    rng: &mut Random,
    p: [f64; 3],
    normal: DVec3,
    depth: f64,
    height: f64,
    meter: &mut Meter<'_>,
) -> Result<()> {
    meter.tick(4)?;
    let n = (normal
        + DVec3::new(
            (rng.next() - 0.5) * 0.8,
            (rng.next() - 0.5) * 0.8,
            (rng.next() - 0.5) * 0.8,
        ))
    .normalize_or_zero();
    let mut u = DVec3::Y - n * n.y;
    if u.length_squared() < 0.08 {
        u = DVec3::new(rng.next() - 0.5, 0., rng.next() - 0.5)
    }
    u = DQuat::from_axis_angle(n, rng.next() * 6.2832) * u.normalize_or_zero();
    let r = u.cross(n).normalize_or_zero();
    let size = 0.34 + 0.48 * rng.next();
    let tone = rng.next();
    let rank = rng.next();
    let corners = [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]]
        .map(|[x, y]| ((r * x + u * y) * size).to_array().map(|x| x as f32));
    out.leaves.push(Leaf {
        centre: [p[0] as f32, p[2] as f32, -p[1] as f32],
        normal: [normal.x as f32, (normal.y + 0.3) as f32, normal.z as f32],
        leaf: [tone as f32, height as f32, depth as f32, rank as f32],
        corners,
    });
    Ok(())
}

#[cfg(test)]
#[path = "close_tests.rs"]
mod tests;
