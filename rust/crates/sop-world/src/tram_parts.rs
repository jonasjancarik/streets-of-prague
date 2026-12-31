//! Source ground.ts splitTrams and tramTips. Adjacent runs share endpoints
//! only within their original polyline. Coincident unrelated tracks do not join.
use crate::{
    bounded::{Polygon, World, in_polygon},
    source_math::hypot2,
};
use anyhow::{Result, ensure};
type P = [f64; 2];
type Line = Vec<P>;
mod approach;
mod bed;
#[derive(Default)]
pub(crate) struct Parts {
    pub down: Vec<Line>,
    pub decks: Vec<Vec<Line>>,
    tips: Vec<[f64; 3]>,
    ramps: Vec<approach::Ramp>,
    bed: Option<bed::Bed>,
}
impl Parts {
    pub fn grade(&self, x: f64, y: f64, h: f64) -> f64 {
        self.bed.as_ref().map_or(h, |b| b.sample(x, y, h))
    }
    pub fn near_ramp(&self, points: &[P]) -> bool {
        self.ramps.iter().any(|r| r.overlaps(points))
    }
    pub fn no_tips(&self) -> bool {
        self.tips.is_empty() && self.ramps.is_empty()
    }
    pub fn deck_height(&self, x: f64, y: f64, level: i32, h: f64) -> f64 {
        approach::height(&self.ramps, x, y, level, h)
    }
    pub fn deck_lift(&self, x: f64, y: f64, level: i32) -> f64 {
        self.ramps
            .iter()
            .map(|r| r.lift(x, y, level))
            .fold(1., f64::min)
    }
    pub fn bytes(&self) -> usize {
        let lines = |v: &Vec<Line>| {
            v.capacity() * size_of::<Line>()
                + v.iter()
                    .map(|l| l.capacity() * size_of::<P>())
                    .sum::<usize>()
        };
        lines(&self.down)
            + self.decks.capacity() * size_of::<Vec<Line>>()
            + self.decks.iter().map(lines).sum::<usize>()
            + self.tips.capacity() * size_of::<[f64; 3]>()
            + self.ramps.capacity() * size_of::<approach::Ramp>()
            + self.bed.as_ref().map_or(0, bed::Bed::bytes)
    }
    pub fn sample(&self, x: f64, y: f64, side: Option<u8>, z: f64) -> f64 {
        if side.unwrap_or_default() != 0 {
            return z;
        }
        let z = approach::height(&self.ramps, x, y, 0, z);
        let (mut sum, mut total, mut best) = (0., 0., 0_f64);
        for &[a, b, h] in &self.tips {
            if (x - a).abs() > 4. || (y - b).abs() > 4. {
                continue;
            }
            let w = 1_f64
                .min((4. - hypot2(x - a, y - b)) / 1.5)
                .min(2.5 - (h - z).abs());
            if w <= 0. {
                continue;
            }
            sum += w * h;
            total += w;
            best = best.max(w);
        }
        if total > 0. {
            z + best * (sum / total - z)
        } else {
            z
        }
    }
}
pub(crate) fn hit(a: P, b: P, c: P, d: P) -> Option<P> {
    let (rx, ry, sx, sy) = (b[0] - a[0], b[1] - a[1], d[0] - c[0], d[1] - c[1]);
    let den = rx * sy - ry * sx;
    if den.abs() < 1e-9 {
        return None;
    }
    let t = ((c[0] - a[0]) * sy - (c[1] - a[1]) * sx) / den;
    let u = ((c[0] - a[0]) * ry - (c[1] - a[1]) * rx) / den;
    ((0. ..=1.).contains(&t) && (0. ..=1.).contains(&u)).then_some([a[0] + rx * t, a[1] + ry * t])
}
fn snap(p: P, inside: P, outside: P, bed: &[Polygon]) -> P {
    let (mut best, mut point) = (2.1, p);
    for r in bed.iter().flatten() {
        for (i, &a) in r.iter().enumerate() {
            let b = r[(i + 1) % r.len()];
            if let Some(q) = hit(p, inside, a, b).or_else(|| hit(p, outside, a, b)) {
                let d = hypot2(q[0] - p[0], q[1] - p[1]);
                if d < best {
                    best = d;
                    point = q
                }
            }
        }
    }
    point
}
pub(crate) fn aligned(a: P, b: P, x: f64, y: f64, track: &[P]) -> bool {
    track.windows(2).any(|s| {
        let (dx, dy) = (s[1][0] - s[0][0], s[1][1] - s[0][1]);
        let (u, v) = (b[0] - a[0], b[1] - a[1]);
        sop_core::network::seg_dist(x, y, s[0], s[1]) <= 0.5
            && (dx * u + dy * v).abs() > 0.9 * hypot2(u, v) * hypot2(dx, dy)
    })
}
// The street track is resampled after rounding bends. Its last sample
// can fall up to half a four-metre step from the surveyed deck tip.
// Keep the deck position and bring just the matching street end to it.
fn deck_tip(p: P, inner: P, outer: P, level: usize, decks: &[(usize, &[P])]) -> P {
    let (u, v) = (inner[0] - p[0], inner[1] - p[1]);
    let len = hypot2(u, v);
    let (mut best, mut tip) = (2.1, p);
    for &(i, line) in decks {
        if i != level || line.len() < 2 {
            continue;
        }
        let last = line.len() - 1;
        for (a, b) in [(line[0], line[1]), (line[last], line[last - 1])] {
            let (x, y) = (a[0] - p[0], a[1] - p[1]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let d = hypot2(x, y);
            if d < best
                && (x * v - y * u).abs() < 0.35 * len
                && dx * u + dy * v > 0.9 * len * hypot2(dx, dy)
                && (a[0] - outer[0]) * u + (a[1] - outer[1]) * v > 0.01 * len
            {
                best = d;
                tip = a;
            }
        }
    }
    tip
}
// Mirror src/map/tramCurve.ts. Only the rendered path is refined. Cut at
// most half of either segment and preserve endpoints at switches and seams.
fn smooth_track(line: &[P]) -> Result<Line> {
    if line.len() < 3 {
        return Ok(line.to_vec());
    }
    let mut out = vec![line[0]];
    for triple in line.windows(3) {
        ensure!(out.len() <= 131072 - 9, "tram curve sample bound");
        let (a, b, c) = (triple[0], triple[1], triple[2]);
        let (x, y) = (a[0] - b[0], a[1] - b[1]);
        let (u, v) = (c[0] - b[0], c[1] - b[1]);
        let (d, e) = (hypot2(x, y), hypot2(u, v));
        if d.min(e) < 0.05 || x * u + y * v > -0.8 * d * e {
            out.push(b);
            continue;
        }
        let bend = hypot2(x / d + u / e, y / d + v / e);
        let cut = (d.min(e) / 2.).min(0.16 / bend);
        // Quadratic chord error falls as 1/n². Limit it to 1 mm and
        // skip corners too tight for the inner rail to follow.
        let n = (cut * bend / 0.004).sqrt().ceil() as usize;
        if n <= 1 || cut < bend {
            out.push(b);
            continue;
        }
        for j in 0..=n {
            let t = j as f64 / n as f64;
            let l = cut * (1. - t).powi(2) / d;
            let r = cut * t * t / e;
            let p = [b[0] + x * l + u * r, b[1] + y * l + v * r];
            let last = out.last().unwrap();
            if j != 0 || hypot2(p[0] - last[0], p[1] - last[1]) > 0.001 {
                out.push(p);
            }
        }
    }
    out.push(*line.last().unwrap());
    Ok(out)
}

pub(crate) fn prepare(w: &World) -> Result<Parts> {
    let t = &w.tiles[0].metadata;
    let mut out = Parts {
        decks: vec![Vec::new(); w.levels.len()],
        ..Default::default()
    };
    let decks = t
        .deck_rails
        .iter()
        .flatten()
        .filter_map(|r| {
            Some((
                t.structures.iter().position(|s| s.level == r.level)?,
                r.pts.as_slice(),
            ))
        })
        .collect::<Vec<_>>();
    let bed = |i: usize| {
        t.structures[i]
            .deck_surface
            .as_ref()
            .map_or(&[][..], |s| s.ballast.as_slice())
    };
    let work = decks.iter().map(|(_, l)| l.len()).sum::<usize>();
    ensure!(work <= 32768, "tram approach input");
    let mut count = 0;
    let mut joins = vec![Vec::new(); w.levels.len()];
    for r in t
        .rails
        .iter()
        .flatten()
        .filter(|r| r.kind == "tram" && r.pts.len() >= 2)
    {
        let mut pts = Vec::new();
        let track = smooth_track(&r.pts)?;
        for pair in track.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let n = (hypot2(b[0] - a[0], b[1] - a[1]) / 4.).ceil().max(1.) as usize;
            ensure!(n <= 32768, "tram sample count");
            count += n;
            ensure!(
                count <= 131072 && count.saturating_mul(work) <= 64_000_000,
                "tram deck intersections"
            );
            for k in 0..n {
                pts.push([
                    a[0] + (b[0] - a[0]) * k as f64 / n as f64,
                    a[1] + (b[1] - a[1]) * k as f64 / n as f64,
                ])
            }
        }
        pts.push(*r.pts.last().unwrap());
        let mut runs = Vec::<(Option<usize>, usize, usize)>::new();
        for (i, pair) in pts.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            let (x, y) = ((a[0] + b[0]) / 2., (a[1] + b[1]) / 2.);
            let level = if t.deck_rails.is_some() {
                decks
                    .iter()
                    .find(|(_, l)| aligned(a, b, x, y, l))
                    .map(|r| r.0)
            } else {
                w.levels
                    .iter()
                    .enumerate()
                    .filter(|(i, l)| {
                        t.structures[*i].kind == crate::levels::Kind::Bridge && l.mask.at(x, y)
                    })
                    .min_by_key(|(i, _)| t.structures[*i].level)
                    .map(|p| p.0)
            };
            if let Some(last) = runs.last_mut()
                && last.0 == level
            {
                last.2 = i + 1
            } else {
                runs.push((level, i, i + 1))
            }
        }
        for (k, &(level, start, end)) in runs.iter().enumerate() {
            let Some(i) = level else { continue };
            if t.deck_rails.is_none() {
                continue;
            }
            for (j, inner, other) in [
                (start, start + 1, k.checked_sub(1)),
                (end, end - 1, Some(k + 1)),
            ] {
                if other
                    .and_then(|idx| runs.get(idx))
                    .is_some_and(|r| r.0.is_none())
                {
                    if bed(i).is_empty() {
                        pts[j] = deck_tip(pts[j], pts[inner], pts[2 * j - inner], i, &decks);
                        continue;
                    }
                    pts[j] = snap(pts[j], pts[inner], pts[2 * j - inner], bed(i));
                    joins[i].push((pts[j], out.decks[i].len(), j - start));
                }
            }
            if !bed(i).is_empty() {
                out.decks[i].push(pts[start..=end].to_vec());
            }
        }
        for (level, start, end) in runs {
            match level {
                None => out.down.push(pts[start..=end].to_vec()),
                Some(i) if t.deck_rails.is_none() => out.decks[i].push(pts[start..=end].to_vec()),
                _ => {}
            }
        }
    }
    for (i, line) in decks {
        if bed(i).is_empty() {
            if t.structures[i].level > 0 && line.len() >= 2 {
                let n = line.len();
                if let Some(span) = approach::Ramp::cover(w, i, line, &out.down) {
                    out.ramps.push(span);
                } else {
                    for (p, q) in [(line[0], line[1]), (line[n - 1], line[n - 2])] {
                        if let Some(ramp) = approach::Ramp::fit(w, i, p, q, &out.down) {
                            out.ramps.push(ramp);
                        }
                    }
                }
            }
            out.decks[i].push(smooth_track(line)?)
        }
    }
    for (i, v) in joins.iter().enumerate() {
        for &([x, y], run, j) in v {
            let q = out.decks[i][run][if j == 0 { 1 } else { j - 1 }];
            let h = w.declared_level_sample(i, x, y).unwrap_or(f64::NAN);
            if bed(i)
                .iter()
                .any(|poly| in_polygon(poly, (x + q[0]) / 2., (y + q[1]) / 2.))
                && (w.ground(x, y) - h).abs() < 1.
            {
                out.tips.push([x, y, h + 0.06]);
            }
        }
    }
    out.bed = bed::Bed::prepare(w, &out.down)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn street_meets_the_surveyed_tip_on_its_own_track() {
        let line = [[0.45, 0.01], [3., 0.]];
        let other = [[0., 0.7], [3., 0.7]];
        let reversed = [[0.1, 0.], [-3., 0.]];
        let decks = [(0, line.as_slice()), (0, &other), (0, &reversed)];
        let tip = |level| deck_tip([0., 0.], [2., 0.], [-2., 0.], level, &decks);
        assert_eq!(tip(0), line[0]);
        assert_eq!(tip(1), [0., 0.]);
    }
    #[test]
    fn curves_leave_endpoints_and_straights_intact() {
        let line = [[0., 0.], [4., 0.], [8., 0.]];
        assert_eq!(smooth_track(&line).unwrap(), line);
        let bend = [[0., 0.], [4., 0.], [8., 1.]];
        let pts = smooth_track(&bend).unwrap();
        assert_eq!(pts.first(), bend.first());
        assert_eq!(pts.last(), bend.last());
        assert_eq!(pts.len(), 10);
        assert!(pts.windows(2).all(|p| p[0][0] < p[1][0]));
        assert!(!pts.contains(&bend[1]));
    }

    #[test]
    fn surveyed_join_keeps_the_valley_and_explicit_side() {
        let p = Parts {
            tips: vec![[1., 2., 8.06]],
            ..Default::default()
        };
        assert_eq!(p.sample(1., 2., None, 8.), 8.06);
        assert_eq!(p.sample(1., 2., None, 3.), 3.);
        assert_eq!(p.sample(1., 2., Some(1), 8.), 8.);
        assert_eq!(p.sample(5., 2., None, 8.), 8.);
        let bed = vec![vec![vec![[1., 0.], [8., 0.], [8., 4.], [1., 4.]]]];
        assert_eq!(snap([0., 2.], [3., 2.], [-3., 2.], &bed), [1., 2.]);
    }
}
