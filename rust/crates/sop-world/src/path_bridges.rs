//! Terminal joins of whole surveyed footbridge ways (map/pathBridges.ts).
use crate::{
    bounded::{World, in_polygon},
    levels::Ramp,
    source_math::hypot2,
};
use anyhow::{Result, ensure};
use serde::Deserialize;
#[derive(Debug, Deserialize)]
pub struct Path {
    id: i64,
    hw: String,
    pub(crate) pts: Vec<[f64; 2]>,
    ends: Vec<usize>,
    pub(crate) level: i32,
}
pub(crate) fn validate(paths: &[Path]) -> Result<()> {
    ensure!(
        paths.len() <= 4096
            && paths.iter().all(|p| p.pts.len() >= 2
                && p.pts
                    .iter()
                    .flatten()
                    .all(|v| v.is_finite() && v.abs() <= 1e6)
                && p.ends.len() <= 2
                && p.ends.iter().all(|&i| i == 0 || i == p.pts.len() - 1)),
        "invalid footbridge terminal data"
    );
    Ok(())
}
pub(crate) fn motol(paths: &[Path], level: i32) -> Option<Ramp> {
    let p = paths
        .iter()
        .find(|p| p.level == level && p.id == 107440106)?;
    let &[a, b] = p.pts.as_slice() else {
        return None;
    };
    let ([x, y], [u, v]) = if a[1] > b[1] { (a, b) } else { (b, a) };
    let (dx, dy) = ((u - x) * 0.04, (v - y) * 0.04);
    Some(Ramp {
        w: 4.,
        fallback: false,
        feather: None,
        bounds: None,
        pts: vec![
            [x - dx, y - dy, 307.73],
            [x, y, 307.73],
            [u, v, 308.76],
            [u + dx, v + dy, 308.76],
        ],
    })
}
#[derive(Debug)]
pub(crate) struct Landing {
    level:i32,
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
    half: f64,
    z: f64,
    inside: f64,
    outside: f64,
    length: f64,
    approach: bool,
    pad: Option<u8>,
}
pub(crate) fn prepare(w: &World) -> Result<Vec<Landing>> {
    let t = &w.tiles[0].metadata;
    let [x0, y0, x1, y1] = t.r#box;
    let terraces = t.terraces.as_deref().unwrap_or_default();
    let reference = w.index.reference();
    let mut out = Vec::new();
    for (s, l) in t.structures.iter().zip(&w.levels) {
        let on = |[x, y]: [f64; 2]| s.polys.iter().any(|p| in_polygon(p, x, y));
        for path in t
            .path_bridges
            .iter()
            .filter(|p| p.level == s.level && p.hw != "steps")
        {
            for &i in &path.ends {
                let [x, y] = path.pts[i];
                let [u, v] = path.pts[if i == 0 { 1 } else { i - 1 }];
                let len = hypot2(u - x, v - y);
                if len < 0.2 || x < x0 || y < y0 || x >= x1 || y >= y1 {
                    continue;
                }
                let (dx, dy) = ((u - x) / len, (v - y) / len);
                let at = |s: f64, d: f64| [x + dx * s - dy * d, y + dy * s + dx * d];
                let inside = 1.5_f64.min(len / 2.);
                if !on(at(inside, 0.)) || on(at(-1., 0.)) {
                    continue;
                }
                let [a, b] = at(0.05, 0.);
                let z = l
                    .ramps
                    .sample(&s.ramps, || l.grid.sample(a, b), a, b, reference)
                    + reference;
                if !z.is_finite() {
                    continue;
                }
                let covered = |p: &crate::terrain::Terrace, d: f64| {
                    let [a, b] = at(d, 0.);
                    p.polys.iter().any(|r| in_polygon(r, a, b))
                };
                let pad = terraces
                    .iter()
                    .find(|p| p.h.is_some_and(|h| (h - z).abs() < 0.75) && covered(p, -0.1));
                let side = |sign: f64| {
                    let mut d = 0.1;
                    while d < 4. && on(at(inside, d * sign)) {
                        d += 0.1
                    }
                    d - 0.05
                };
                let (left, right) = (side(1.), side(-1.));
                let half = left.min(right);
                if !(0.6..=3.6).contains(&half) || (pad.is_none() && left.max(right) > 3.95) {
                    continue;
                }
                let mut outside = 0.;
                if let Some(p) = pad {
                    while outside < 12. && covered(p, -outside - 0.1) {
                        outside += 0.25
                    }
                }
                let length = outside + 3.;
                let [ax, ay] = at(-length, 0.);
                let beyond = w.ground(ax, ay) + reference;
                let within = ax > x0 + half && ax < x1 - half && ay > y0 + half && ay < y1 - half;
                let diff = |s| {
                    let [a, b] = at(s, 0.);
                    w.ground(a, b) + reference - z
                };
                let samples = [0., 0.5, 1., 1.5, 2., 2.5, 3.].map(|d| diff(-outside - d));
                let grade = within
                    && beyond.is_finite()
                    && (beyond - z).abs() <= 0.6
                    && samples.iter().all(|h| h.abs() < 1.4)
                    && !t.path_bridges.iter().any(|p| {
                        p.hw == "steps" && p.pts.iter().any(|[a, b]| hypot2(a - x, b - y) < 4.)
                    })
                    && !terraces
                        .iter()
                        .any(|p| p.h.is_none() && p.label != 1 && covered(p, -1.));
                let needs = diff(-0.1).abs() > 0.08
                    || samples.windows(2).any(|p| (p[1] - p[0]).abs() > 0.2);
                if pad.is_none() && (!grade || diff(0.).abs() > 0.85) {
                    continue;
                }
                let approach = grade || samples[1..4].iter().all(|h| h.abs() < 0.75);
                out.try_reserve(1)?;
                out.push(Landing {
                    level:s.level,
                    x,
                    y,
                    dx,
                    dy,
                    half,
                    z: z - reference,
                    inside,
                    outside,
                    approach,
                    length: if grade && needs { length } else { 0. },
                    pad: pad.map(|p| p.label),
                });
            }
        }
    }
    Ok(out)
}
pub(crate) fn sample(fits: &[Landing], x: f64, y: f64, side: Option<u8>, h: f64) -> f64 {
    if side == Some(1) {
        return h;
    }
    for l in fits {
        if l.length == 0. || (side.unwrap_or(0) != 0 && side != l.pad) {
            continue;
        }
        let (px, py) = (x - l.x, y - l.y);
        let d = -(px * l.dx + py * l.dy);
        if d < 0. || d > l.length {
            continue;
        }
        let across = (px * l.dy - py * l.dx).abs();
        if across > l.half + 0.5 || (h - l.z).abs() > 1.6 {
            continue;
        }
        let mix = 1_f64
            .min((l.length - d) / 3.)
            .min((l.half + 0.5 - across) * 2.);
        return h + (l.z - h) * mix * mix * (3. - 2. * mix);
    }
    h
}
impl Landing {
    pub(crate) fn opening(&self,level:i32)->Option<([[f64;2];2],f64)>{
        (self.level==level).then_some(([[self.x-self.dx,self.y-self.dy],[self.x+2.*self.dx,self.y+2.*self.dy]],2.*self.half+0.5))
    }
    pub(crate) fn opens(&self, owner: u8, e: &mut crate::steps::Edge) -> bool {
        if Some(owner) != self.pad && !e.wet {
            return false;
        }
        let x = (e.a[0] + e.b[0]) / 2. - self.x;
        let y = (e.a[1] + e.b[1]) / 2. - self.y;
        let along = x * self.dx + y * self.dy;
        let across = (x * self.dy - y * self.dx).abs();
        if along < -self.outside - 0.5 || along > 3. || across > self.half + 1.5 {
            return false;
        }
        let dot = e.nx * self.dx + e.ny * self.dy;
        if e.wet {
            return along >= 0.
                && along <= self.inside
                && across < self.half
                && dot < -0.55
                && (e.ha - self.z).abs() < 0.6
                && (e.hb - self.z).abs() < 0.6;
        }
        if dot.abs() < 0.55 || along >= 0. || self.approach {
            e.railing = true;
        }
        dot.abs() >= 0.55 && across < self.half + 0.5 && (along >= 0. || self.approach)
    }
}

// A tram canopy may be tagged as a roof extending to the ground. Only lift
// one if a ground-level way continues under it from a real bridge terminal.
pub(crate) fn canopies(t: &mut crate::TileMetadata) {
    if t.path_bridges.is_empty() {
        return;
    }
    for b in &mut t.buildings {
        let Some(h) = b.h else { continue };
        if b.kind != "roof" || b.minh != 0. || h < 3.3 || b.shelter.unwrap_or_default() != 0 {
            continue;
        }
        'paths: for path in &t.path_bridges {
            for &i in &path.ends {
                let p = path.pts[i];
                for w in &t.walk {
                    if w.bridge || w.tunnel || w.pts.len() < 2 {
                        continue;
                    }
                    for k in [0, w.pts.len() - 1] {
                        let [x, y] = w.pts[k];
                        if hypot2(x - p[0], y - p[1]) > 0.3 {
                            continue;
                        }
                        let [u, v] = w.pts[if k == 0 { 1 } else { k - 1 }];
                        let len = hypot2(u - x, v - y);
                        if len >= 2.
                            && [1., 2.].into_iter().all(|d| {
                                in_polygon(&b.rings, x + d * (u - x) / len, y + d * (v - y) / len)
                            })
                        {
                            b.canopy_base = Some(p);
                            b.minh = h - 0.3;
                            break 'paths;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approach_leaves_shore_and_lower_walk_intact() {
        let fits = [Landing {
            level:1,
            x: 0.,
            y: 0.,
            dx: 1.,
            dy: 0.,
            half: 1.,
            z: 3.,
            inside: 1.,
            outside: 0.,
            length: 3.,
            approach: true,
            pad: Some(4),
        }];
        assert_eq!(sample(&fits, -1.5, 0., Some(4), 2.), 2.5);
        for (x, side, h) in [
            (0., Some(1), 2.),
            (0., Some(5), 2.),
            (1., None, 2.),
            (-1., None, -2.),
        ] {
            assert_eq!(sample(&fits, x, 0., side, h), h);
        }
    }
}
