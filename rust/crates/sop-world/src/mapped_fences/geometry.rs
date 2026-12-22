//! Source map/fences.ts finite immutable geometry; no live actor/loose owner.
use anyhow::{Result, ensure};
use std::mem::size_of;
#[path = "railings.rs"]
mod railings;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[repr(usize)]
pub enum Kind {
    Fence,
    Hedge,
    GuardRail,
    Railing,
    Chain,
}
impl Kind {
    pub(crate) fn sections_for_length(self,len:f64)->usize {
        if len < 0.05 {return 0;}
        let span=match self { Self::Railing=>2.,Self::Chain=>2.8,_=>3. };
        (len/span).ceil() as usize
    }
    pub fn from_source(s: &str) -> Self {
        match s {
            "hedge" => Self::Hedge,
            "guard_rail" => Self::GuardRail,
            "railing" => Self::Railing,
            "chain" => Self::Chain,
            _ => Self::Fence,
        }
    }
}
pub const KINDS: [Kind; 5] = [
    Kind::Fence,
    Kind::Hedge,
    Kind::GuardRail,
    Kind::Railing,
    Kind::Chain,
];
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}
const _: () = assert!(size_of::<Vertex>() == 32);
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Section {
    pub endpoints: [f32; 4],
    pub ground: f32,
    pub height: f32,
    pub kind: u32,
    pub first: u32,
}
pub(super) type Row = crate::bounded::Barrier;
#[derive(Clone, Copy)]
pub(super) struct Limits {
    pub bytes: usize,
    pub vertices: usize,
    pub sections: usize,
    pub work: u64,
}
#[derive(Default, Clone, Copy, Debug, serde::Serialize)]
pub struct Stats {
    pub work: u64,
    pub height_queries: u64,
    pub sections: usize,
    pub vertices: usize,
    pub peak_bytes: usize,
}
pub(super) struct Geometry {
    pub parts: [Vec<Vertex>; 5],
    pub sections: Vec<Section>,
    pub stats: Stats,
    limit: Limits,
    // Preserve each section's original per-material vertex offset even when
    // the consumer wants only standing sections.
    offsets: Option<[usize; 5]>,
}
impl Geometry {
    pub fn heap_bytes(&self) -> usize {
        self.parts.iter().map(|p| p.capacity() * 32).sum::<usize>() + self.sections.capacity() * 32
    }
    fn tick(&mut self, n: u64, cancel: &dyn Fn() -> bool) -> Result<()> {
        ensure!(!cancel(), "mapped fences cancelled");
        self.stats.work = self
            .stats
            .work
            .checked_add(n)
            .ok_or_else(|| anyhow::anyhow!("mapped fences work overflow"))?;
        ensure!(
            self.stats.work <= self.limit.work,
            "mapped fences work limit"
        );
        Ok(())
    }
    fn reserve<T>(
        v: &mut Vec<T>,
        needed: usize,
        max: usize,
        live: usize,
        limit: usize,
    ) -> Result<usize> {
        ensure!(needed <= max, "mapped fences count limit");
        if needed > v.capacity() {
            let target = needed.max(v.capacity().max(64).saturating_mul(2)).min(max);
            let overlap = target
                .checked_mul(size_of::<T>())
                .and_then(|n| live.checked_add(n))
                .ok_or_else(|| anyhow::anyhow!("mapped fences bytes overflow"))?;
            ensure!(overlap <= limit, "mapped fences staging limit");
            v.try_reserve_exact(target - v.len())?;
            Ok(overlap)
        } else {
            Ok(live)
        }
    }
    fn emit(
        &mut self,
        kind: Kind,
        p: [f64; 3],
        n: [f64; 3],
        uv: [f64; 2],
        cancel: &dyn Fn() -> bool,
    ) -> Result<()> {
        self.tick(1, cancel)?;
        ensure!(
            p.into_iter()
                .chain(n)
                .chain(uv)
                .all(|x| x.is_finite() && (x as f32).is_finite()),
            "mapped fence finite vertex"
        );
        ensure!(
            self.stats.vertices < self.limit.vertices,
            "mapped fences vertex limit"
        );
        let live = self.heap_bytes();
        if let Some(offsets) = &mut self.offsets {
            offsets[kind as usize] += 1;
            self.stats.vertices += 1;
            return Ok(());
        }
        let dest = &mut self.parts[kind as usize];
        let peak = Self::reserve(
            dest,
            dest.len() + 1,
            self.limit.vertices,
            live,
            self.limit.bytes,
        )?;
        self.stats.peak_bytes = self.stats.peak_bytes.max(peak);
        dest.push(Vertex {
            position: p.map(|v| v as f32),
            normal: n.map(|v| v as f32),
            uv: uv.map(|v| v as f32),
        });
        self.stats.vertices += 1;
        Ok(())
    }
    fn section(
        &mut self,
        kind: Kind,
        a: [f64; 2],
        b: [f64; 2],
        za: f64,
        zb: f64,
        h: f64,
    ) -> Result<()> {
        ensure!(
            [a[0], a[1], b[0], b[1], za, zb, h]
                .into_iter()
                .all(|v| v.is_finite() && (v as f32).is_finite()),
            "mapped fence section finite"
        );
        let live = self.heap_bytes();
        let peak = Self::reserve(
            &mut self.sections,
            self.stats.sections + 1,
            self.limit.sections,
            live,
            self.limit.bytes,
        )?;
        self.stats.peak_bytes = self.stats.peak_bytes.max(peak);
        self.sections.push(Section {
            endpoints: [a[0] as f32, a[1] as f32, b[0] as f32, b[1] as f32],
            ground: ((za + zb) / 2.) as f32,
            height: h as f32,
            kind: kind as u32,
            first: self.offsets.as_ref().map_or_else(
                || self.parts[kind as usize].len(), |offsets| offsets[kind as usize],
            ).try_into()?,
        });
        self.stats.sections += 1;
        Ok(())
    }
    fn height(
        &mut self,
        p: [f64; 2],
        height: &mut dyn FnMut(f64, f64) -> Result<f64>,
        cancel: &dyn Fn() -> bool,
    ) -> Result<f64> {
        self.tick(1, cancel)?;
        self.stats.height_queries += 1;
        let h = height(p[0], p[1])?;
        ensure!(h.is_finite(), "mapped fences Source height unavailable");
        Ok(h)
    }
}
pub(super) const OUTLINE: [[f64; 2]; 9] = [
    [0.8, 0.],
    [1., 0.3],
    [0.97, 0.72],
    [0.62, 0.96],
    [0., 1.04],
    [-0.62, 0.96],
    [-0.97, 0.72],
    [-1., 0.3],
    [-0.8, 0.],
];
pub(super) fn noise(x: f64, y: f64, salt: f64) -> f64 {
    let s =
        (((x * 4. + 0.5).floor()) * 12.9898 + ((y * 4. + 0.5).floor()) * 78.233 + salt * 37.719)
            .sin()
            * 43758.5453;
    s - s.floor()
}
fn look(x: f64, y: f64) -> f64 {
    let i = (x / 20.).floor() as i32;
    let j = (y / 20.).floor() as i32;
    let h = i.wrapping_mul(73856093) ^ j.wrapping_mul(19349663);
    let h = (i64::from(h).abs() % 1000) as f64 / 1000.;
    if h < 0.55 {
        0.
    } else if h < 0.8 {
        1.
    } else {
        2.
    }
}
fn unit(points: &[[f64; 2]], i: usize) -> Option<[f64; 2]> {
    let a = points[i];
    let b = points[i + 1];
    let d = crate::source_math::hypot2(b[0] - a[0], b[1] - a[1]);
    (d >= 0.05).then(|| [(b[0] - a[0]) / d, (b[1] - a[1]) / d])
}
fn mitre(points: &[[f64; 2]], i: usize, own: [f64; 2]) -> [f64; 2] {
    let a = if i > 0 {
        unit(points, i - 1).unwrap_or(own)
    } else {
        own
    };
    let b = if i + 1 < points.len() {
        unit(points, i).unwrap_or(own)
    } else {
        own
    };
    let d = 1. + a[0] * b[0] + a[1] * b[1];
    if d < 0.5 {
        [own[1], -own[0]]
    } else {
        [(a[1] + b[1]) / d, (-a[0] - b[0]) / d]
    }
}
#[derive(Clone, Copy, Default)]
struct HPoint {
    p: [f64; 3],
    n: [f64; 3],
    v: f64,
    across: f64,
}
pub(super) fn build(
    rows: &[Row],
    world:&crate::bounded::World,
    limit: Limits,
    sections_only: bool,
    cancel: &dyn Fn() -> bool,
) -> Result<Geometry> {
    let mut out = Geometry {
        parts: std::array::from_fn(|_| Vec::new()),
        sections: Vec::new(),
        stats: Stats::default(),
        offsets: sections_only.then_some([0; 5]),
        limit,
    };
    let round: [f64; 9] = std::array::from_fn(|k| {
        (1..=k)
            .map(|i| {
                ((OUTLINE[i][0] - OUTLINE[i - 1][0]) * 0.4 / 1.5)
                    .hypot(OUTLINE[i][1] - OUTLINE[i - 1][1])
            })
            .sum()
    });
    for row in rows {
        out.tick(1, cancel)?;
        ensure!(
            row.pts.iter().flatten().all(|v| v.is_finite()),
            "mapped fence coordinates"
        );
        let kind = Kind::from_source(&row.kind);
        let h = super::source_height(&row.kind, row.h);
        ensure!(h.is_finite() && h >= 0., "mapped fence height");
        let repeat = match kind {
            Kind::Hedge => 2.,
            Kind::GuardRail => 4.,
            _ => 2.4,
        };
        let picked = if row.kind == "slatted_gate" {
            3.
        } else if kind == Kind::Fence {
            row.look
                .unwrap_or_else(|| row.pts.first().map_or(0., |p| look(p[0], p[1])))
        } else if kind == Kind::Railing {
            row.look.unwrap_or(0.)
        } else {
            0.
        };
        ensure!(picked.is_finite(), "mapped fence look");
        let mut along = 0.;
        let profile=super::Profile::new(world,row)?;
        let mut cursor=0;
        let height=&mut |x,y|Ok(profile.height(world,[x,y]));
        for (i, pair) in profile.points.windows(2).enumerate() {
            out.tick(1, cancel)?;
            let a = pair[0];
            let b = pair[1];
            let len = crate::source_math::hypot2(b[0] - a[0], b[1] - a[1]);
            if len < 0.05 {
                continue;
            }
            let dir = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
            let normal = [dir[1], -dir[0]];
            let n = kind.sections_for_length(len);
            ensure!(
                n <= limit.sections.saturating_sub(out.stats.sections),
                "mapped fence sections limit"
            );
            let start = mitre(&profile.points, i, dir);
            let end = mitre(&profile.points, i + 1, dir);
            for s in 0..n {
                let a = super::boundary(pair[0], pair[1], s, n);
                let b = super::boundary(pair[0], pair[1], s + 1, n);
                out.tick(2,cancel)?;
                out.stats.height_queries+=2;
                let Some([za,zb])=profile.span(world,a,b,&mut cursor) else{continue};
                ensure!(za.is_finite()&&zb.is_finite(),"mapped fence Source survey height");
                out.section(kind, a, b, za, zb, h)?;
                if matches!(kind, Kind::Railing | Kind::Chain) {
                    railings::build(
                        &mut out,
                        kind,
                        a,
                        b,
                        za,
                        zb,
                        h,
                        picked,
                        along + len * s as f64 / n as f64,
                        cancel,
                    )?;
                    continue;
                }
                let u0 = (along + len * s as f64 / n as f64) / repeat;
                let u1 = (along + len * (s + 1) as f64 / n as f64) / repeat;
                if kind != Kind::Hedge {
                    let vs = if kind == Kind::GuardRail {
                        [0., 1.]
                    } else {
                        [(picked + 0.03) / 4., (picked + 0.97) / 4.]
                    };
                    let p = [
                        [a[0], za - 0.05, -a[1]],
                        [b[0], zb - 0.05, -b[1]],
                        [b[0], zb + h, -b[1]],
                        [a[0], za + h, -a[1]],
                    ];
                    let uv = [[u0, vs[0]], [u1, vs[0]], [u1, vs[1]], [u0, vs[1]]];
                    for (back, ids) in [(false, [0, 1, 2, 0, 2, 3]), (true, [0, 2, 1, 0, 3, 2])] {
                        let sign = if back { -1. } else { 1. };
                        let normal = [normal[0] * 0.45 * sign, 1., -normal[1] * 0.45 * sign];
                        for id in ids {
                            out.emit(kind, p[id], normal, uv[id], cancel)?;
                        }
                    }
                } else {
                    let offsets = [
                        if s == 0 { start } else { normal },
                        normal,
                        if s == n - 1 { end } else { normal },
                    ];
                    let mut rings = [[HPoint::default(); 9]; 3];
                    for (r, f) in [0., 0.5, 1.].into_iter().enumerate() {
                        let cx = a[0] + (b[0] - a[0]) * f;
                        let cy = a[1] + (b[1] - a[1]) * f;
                        let cz = if r == 0 {
                            za
                        } else if r == 2 {
                            zb
                        } else {
                            out.height([cx, cy], height, cancel)?
                        };
                        let o = offsets[r];
                        let grown = 1. + (noise(cx, cy, 1.) - 0.5) * 0.16;
                        let wide = 0.4 * (1. + (noise(cx, cy, 2.) - 0.5) * 0.3);
                        let top = cz + h * grown;
                        let right = out
                            .height([cx + o[0] * wide, cy + o[1] * wide], height, cancel)?
                            .min(cz)
                            - 0.05;
                        let left = out
                            .height([cx - o[0] * wide, cy - o[1] * wide], height, cancel)?
                            .min(cz)
                            - 0.05;
                        for (k, [across, up]) in OUTLINE.into_iter().enumerate() {
                            let base = if across > 0. {
                                right
                            } else if across < 0. {
                                left
                            } else {
                                cz - 0.05
                            };
                            let ap = OUTLINE[k.saturating_sub(1)];
                            let bp = OUTLINE[(k + 1).min(8)];
                            let (mut ta, mut tu) = ((bp[0] - ap[0]) * wide, (bp[1] - ap[1]) * h);
                            if k == 0 || k == 8 {
                                ta = 0.;
                                tu = if k == 0 { 1. } else { -1. };
                            }
                            let l = ta.hypot(tu);
                            let l = if l == 0. { 1. } else { l };
                            rings[r][k] = HPoint {
                                p: [
                                    cx + o[0] * wide * across,
                                    base + (top - base) * up,
                                    -(cy + o[1] * wide * across),
                                ],
                                n: [normal[0] * tu / l, -ta / l, -normal[1] * tu / l],
                                v: round[k.min(8 - k)],
                                across: across * wide,
                            };
                        }
                    }
                    let us = [u0, (u0 + u1) / 2., u1];
                    for r in 0..2 {
                        for k in 0..8 {
                            let q = [
                                rings[r][k],
                                rings[r + 1][k],
                                rings[r + 1][k + 1],
                                rings[r][k + 1],
                            ];
                            let u = [us[r], us[r + 1], us[r + 1], us[r]];
                            for i in [0, 1, 2, 0, 2, 3] {
                                out.emit(kind, q[i].p, q[i].n, [u[i], q[i].v], cancel)?;
                            }
                        }
                    }
                    for (r, sign) in [(0, -1.), (2, 1.)] {
                        let ring = rings[r];
                        let center = std::array::from_fn(|k| (ring[0].p[k] + ring[8].p[k]) / 2.);
                        for k in 0..8 {
                            let ids = if sign < 0. {
                                [None, Some(k), Some(k + 1)]
                            } else {
                                [None, Some(k + 1), Some(k)]
                            };
                            for id in ids {
                                let p = id.map_or(center, |i| ring[i].p);
                                let v = id.map_or(0., |i| ring[i].v);
                                let across = id.map_or(0., |i| ring[i].across);
                                out.emit(
                                    kind,
                                    p,
                                    [dir[0] * sign, 0.25, -dir[1] * sign],
                                    [us[r] + across / 2., v],
                                    cancel,
                                )?;
                            }
                        }
                    }
                }
            }
            along += len;
        }
    }
    // Permanent rails reuse metalwork only. The step owns contact.
    for &[[x,y,z],[u,v,h]] in &world.landing_rails {
        out.tick(1,cancel)?;
        railings::build(&mut out,Kind::Railing,[x,y],[u,v],z,h,1.05,1.,0.,cancel)?;
    }
    Ok(out)
}

#[cfg(test)]
mod support_tests {
    use super::*;

    fn geometry(support: bool, bytes: usize) -> Geometry {
        Geometry {
            parts: std::array::from_fn(|_| Vec::new()),
            offsets: support.then_some([0; 5]),
            sections: Vec::new(),
            stats: Stats::default(),
            limit: Limits { bytes, vertices: 10, sections: 10, work: 20 },
        }
    }

    #[test]
    fn support_keeps_offsets_and_limits_without_allocating_draw_parts() -> Result<()> {
        let mut full = geometry(false, 4096);
        let mut support = geometry(true, 10 * size_of::<Section>());
        for g in [&mut full, &mut support] {
            for kind in KINDS.into_iter().chain(KINDS) {
                g.section(kind, [0., 0.], [1., 1.], 2., 3., 1.)?;
                g.emit(kind, [0.; 3], [0.; 3], [0.; 2], &|| false)?;
            }
            assert!(g.emit(Kind::Fence, [0.; 3], [0.; 3], [0.; 2], &|| false).is_err());
        }
        assert_eq!(bytemuck::cast_slice::<Section, u8>(&full.sections),
            bytemuck::cast_slice::<Section, u8>(&support.sections));
        assert_eq!(support.sections[5].first, 1);
        assert!(support.parts.iter().all(|part| part.capacity() == 0));
        assert_eq!(support.stats.work, full.stats.work);
        let mut short = geometry(true, 10 * size_of::<Section>() - 1);
        assert!(short.section(Kind::Fence, [0., 0.], [1., 1.], 2., 3., 1.).is_err());
        assert!(short.emit(Kind::Fence, [0.; 3], [0.; 3], [0.; 2], &|| true).is_err());
        assert_eq!(short.stats.vertices, 0);
        Ok(())
    }
}
