//! Split the railway at surveyed decks and tunnel mouths before solving grades.
use super::*;
use crate::{bounded::in_polygon, source_math::hypot2};
use sop_core::network::seg_dist;
type P = [f64; 2];
type Line = Vec<P>;
fn dist(a: P, b: P) -> f64 {
    hypot2(a[0] - b[0], a[1] - b[1])
}
fn mix(a: P, b: P, t: f64) -> P {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
fn by(p: P, pts: &[P], within: f64) -> bool {
    let (mut best, mut at) = (f64::INFINITY, 0);
    for (i, s) in pts.windows(2).enumerate() {
        let d = seg_dist(p[0], p[1], s[0], s[1]);
        if d < best {
            best = d;
            at = i
        }
    }
    best <= within
        || at == 0 && (dist(p, pts[0]) - best).abs() < 1e-6
        || at + 2 == pts.len() && (dist(p, pts[at + 1]) - best).abs() < 1e-6
}
pub(super) fn deck(world: &World, spans: &[DeckRail], p: P, q: P) -> Option<f64> {
    let (dx, dy) = (p[0] - q[0], p[1] - q[1]);
    let len = hypot2(dx, dy);
    for r in spans {
        for pair in r.pts.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            if seg_dist(p[0], p[1], a, b) > 0.5 {
                continue;
            }
            let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
            let dot = dx * ex + dy * ey;
            let l = hypot2(ex, ey);
            if dot.abs() < 0.9 * len * l
                || len > 0.
                    && [3., -3.]
                        .iter()
                        .any(|d| !by([p[0] + dx / len * d, p[1] + dy / len * d], &r.pts, 0.25))
            {
                continue;
            }
            let Some(i) = world.tiles[0]
                .metadata
                .structures
                .iter()
                .position(|s| s.level == r.level)
            else {
                continue;
            };
            let inward = if dot < 0. { -1. } else { 1. };
            for k in [0., 0.5, 1., 2.] {
                let d = k * inward / if l == 0. { 1. } else { l };
                if let Some(h) = world.declared_level_sample(i, p[0] + ex * d, p[1] + ey * d)
                    && h.is_finite()
                {
                    return Some(h);
                }
            }
        }
    }
    None
}
fn along(line: &[P], step: f64, m: &mut Meter<'_>) -> Result<Line> {
    let mut out = Vec::new();
    for s in line.windows(2) {
        let n = (dist(s[0], s[1]) / step).ceil().max(1.) as usize;
        ensure!(
            n <= 131072 && out.len() + n <= 131072,
            "rail stretch length"
        );
        m.work(n as u64)?;
        for k in 0..n {
            out.push(std::array::from_fn(|i| {
                s[0][i] + (s[1][i] - s[0][i]) * k as f64 / n as f64
            }))
        }
    }
    out.push(*line.last().context("missing rail end")?);
    Ok(out)
}
fn split(
    line: &[P],
    m: &mut Meter<'_>,
    mut remove: impl FnMut(P, P, P) -> bool,
) -> Result<Vec<Line>> {
    let pts = along(line, 4., m)?;
    let mut out = Vec::new();
    let mut run = Vec::new();
    for s in pts.windows(2) {
        if remove(mix(s[0], s[1], 0.5), s[0], s[1]) {
            if !run.is_empty() {
                out.push(std::mem::take(&mut run))
            }
        } else {
            if run.is_empty() {
                run.push(s[0])
            }
            run.push(s[1]);
        }
    }
    if !run.is_empty() {
        out.push(run)
    }
    Ok(out)
}
fn extend(w: &World, mut run: Line, tracks: &[DeckRail], extra: &mut Vec<DeckRail>) -> Line {
    let on = |level, p: P| {
        w.tiles[0]
            .metadata
            .structures
            .iter()
            .position(|s| s.level == level)
            .is_some_and(|i| w.levels[i].mask.at(p[0], p[1]))
    };
    for reverse in [false, true] {
        if run.len() < 2 {
            break;
        }
        if reverse {
            run.reverse()
        }
        let Some(link) = tracks.iter().find(|r| {
            r.level > 0
                && [r.pts[0], r.pts[r.pts.len() - 1]]
                    .iter()
                    .any(|p| dist(run[0], *p) < 0.2)
                && on(r.level, mix(run[0], run[1], 0.1))
        }) else {
            if reverse {
                run.reverse()
            }
            continue;
        };
        let level = link.level;
        let i = run
            .iter()
            .skip(1)
            .position(|p| !on(level, *p))
            .map_or(run.len(), |i| i + 1);
        let mut part = run[..i].to_vec();
        if i < run.len() {
            let (mut a, mut b) = (run[i - 1], run[i]);
            for _ in 0..10 {
                let mid = mix(a, b, 0.5);
                if on(level, mid) { a = mid } else { b = mid }
            }
            if a != run[i - 1] {
                part.push(a)
            }
            run.drain(..i - 1);
            run[0] = a;
            if reverse {
                run.reverse()
            }
        } else {
            run.clear()
        }
        if part.len() > 1 {
            extra.push(DeckRail { level, pts: part })
        }
    }
    run
}
fn under_cover(
    w: &World,
    r: &DeckRail,
    i: usize,
    open: &mut Vec<Line>,
    drawn: &mut Vec<DeckRail>,
    m: &mut Meter<'_>,
) -> Result<()> {
    let covered = |[x, y]: P| {
        let over = w.deck_terrain(x, y) - w.declared_level_sample(i, x, y).unwrap_or(f64::NAN);
        !over.is_finite() || over.abs() >= 0.5
    };
    let pts = along(&r.pts, 1., m)?;
    let reach = |p: &[P]| {
        let mut d = 0.;
        for k in 0..p.len() {
            if covered(p[k]) {
                return k;
            }
            if k > 0 {
                d += dist(p[k], p[k - 1]);
                if d > 40. {
                    break;
                }
            }
        }
        0
    };
    let a = reach(&pts);
    let mut rev = pts.clone();
    rev.reverse();
    let b = reach(&rev);
    if a == 0 && b == 0 {
        drawn.push(r.clone());
        return Ok(());
    }
    let mid = if a > 0 && b > 0 {
        (a + pts.len() - 1 - b) / 2
    } else if a > 0 {
        pts.len() - 1
    } else {
        0
    };
    for (line, at) in [(&pts[..=mid], a), (&rev[..pts.len() - mid], b)] {
        if at == 0 {
            continue;
        }
        let mut inside = line[at];
        let mut outside = line[at - 1];
        for _ in 0..5 {
            let q = mix(inside, outside, 0.5);
            if covered(q) { inside = q } else { outside = q }
        }
        let mut mouth = line[..at].to_vec();
        mouth.push(outside);
        open.push(mouth);
        let mut k = 0;
        let polys = &w.tiles[0].metadata.structures[i].polys;
        while k < at
            && !polys
                .iter()
                .any(|poly| in_polygon(poly, line[k][0], line[k][1]))
        {
            k += 1
        }
        let d = line[..=k].windows(2).map(|p| dist(p[0], p[1])).sum::<f64>();
        let mut left = (d / 0.6 - 1e-9).ceil() * 0.6 - d;
        let mut start = outside;
        while k < at {
            let l = dist(line[k], line[k + 1]);
            if left <= l {
                start = mix(line[k], line[k + 1], if l > 0. { left / l } else { left });
                k += 1;
                break;
            }
            left -= l;
            k += 1;
        }
        let mut pts = vec![start];
        pts.extend_from_slice(&line[k..]);
        drawn.push(DeckRail {
            level: r.level,
            pts,
        });
    }
    Ok(())
}

pub(super) struct Runs {
    pub spans: Vec<DeckRail>,
    pub ground: Vec<Line>,
    pub mouths: Vec<Line>,
    pub tunnel: Vec<DeckRail>,
}
pub(super) fn runs(w: &World, m: &mut Meter<'_>) -> Result<Runs> {
    let t = &w.tiles[0].metadata;
    let mut spans = Vec::new();
    let mut mouths = Vec::new();
    let mut tunnel = Vec::new();
    for r in t
        .station
        .as_ref()
        .and_then(|s| s.bridge_tracks.as_ref())
        .or(t.bridge_tracks.as_ref())
        .into_iter()
        .flatten()
    {
        let Some(i) = t.structures.iter().position(|s| s.level == r.level) else {
            continue;
        };
        ensure!(
            r.pts.len() >= 2 && r.pts.iter().flatten().all(|v| v.is_finite()),
            "invalid surveyed track"
        );
        spans.push(r.clone());
        if r.level < 0 {
            under_cover(w, r, i, &mut mouths, &mut tunnel, m)?
        }
    }
    let mut ground = Vec::new();
    let mut extra = Vec::new();
    for rail in t
        .rails
        .iter()
        .flatten()
        .filter(|r| r.kind == "rail" && r.pts.len() > 1)
    {
        let lines = split(&rail.pts, m, |[x, y], a, b| {
            spans.iter().any(|r| {
                r.pts.windows(2).any(|s| {
                    if seg_dist(x, y, s[0], s[1]) > 0.25 {
                        return false;
                    }
                    let dot =
                        (b[0] - a[0]) * (s[1][0] - s[0][0]) + (b[1] - a[1]) * (s[1][1] - s[0][1]);
                    dot.abs() > 0.9 * dist(a, b) * dist(s[0], s[1])
                        && by(a, &r.pts, 0.1)
                        && by(b, &r.pts, 0.1)
                })
            })
        })?;
        for line in lines {
            let run = extend(w, line, &spans, &mut extra);
            if run.len() > 1 {
                ground.push(run)
            }
        }
    }
    spans.extend(extra);
    let prior = ground.len();
    for mouth in &mouths {
        let parts = split(mouth, m, |[x, y], _, _| {
            ground[..prior]
                .iter()
                .any(|l| l.windows(2).any(|s| seg_dist(x, y, s[0], s[1]) <= 0.25))
        })?;
        ground.extend(parts)
    }
    Ok(Runs {
        spans,
        ground,
        mouths,
        tunnel,
    })
}
impl Runs {
    pub fn bytes(&self) -> usize {
        let spans = |v: &Vec<DeckRail>| {
            v.capacity() * size_of::<DeckRail>()
                + v.iter().map(|l| l.pts.capacity() * 16).sum::<usize>()
        };
        let lines = |v: &Vec<Line>| {
            v.capacity() * size_of::<Line>() + v.iter().map(|l| l.capacity() * 16).sum::<usize>()
        };
        spans(&self.spans) + spans(&self.tunnel) + lines(&self.mouths) + lines(&self.ground)
    }
}
fn floor_rows(pts: &[P], w: &World, m: &mut Meter<'_>) -> Result<Vec<[P; 2]>> {
    let mut rows = Vec::new();
    let end = pts[pts.len() - 1];
    let mut k = pts.len() - 2;
    while k > 0 && dist(end, pts[k]) < 0.5 {
        k -= 1
    }
    let l = dist(end, pts[k]);
    let d = 1.5 / if l == 0. { 1. } else { l };
    let tail = [
        end[0] + (end[0] - pts[k][0]) * d,
        end[1] + (end[1] - pts[k][1]) * d,
    ];
    let mut line = along(pts, 0.5, m)?;
    let limit = line.len() - 1;
    line.extend(along(&[end, tail], 0.5, m)?.into_iter().skip(1));
    let h = w.deck_terrain(end[0], end[1]);
    for (i, p) in line.windows(2).enumerate() {
        let len = dist(p[0], p[1]);
        if len < 1e-6 {
            continue;
        }
        let [x, y] = mix(p[0], p[1], 0.5);
        let at = |o: f64| {
            [
                x - (p[1][1] - p[0][1]) / len * o,
                y + (p[1][0] - p[0][0]) / len * o,
            ]
        };
        let mut from = None;
        let mut o = -3.;
        m.work(61)?;
        while o <= 3.05 {
            let [u, v] = at(o);
            if o <= 3.000001 && (w.deck_terrain(u, v) - h).abs() < 0.5 {
                from.get_or_insert(o);
            } else if let Some(a) = from.take() {
                let lo = if a <= -2.95 { a.max(-1.6) } else { a };
                let hi = if o - 0.1 >= 2.95 {
                    (o - 0.1).min(1.6)
                } else {
                    o - 0.1
                };
                if hi - lo > 0.05 && (i >= limit || lo <= 0. && hi >= 0.) {
                    rows.push([at(lo), at(hi)])
                }
            }
            o += 0.1;
        }
    }
    Ok(rows)
}
fn clip_floor(p: &mut Part, mouths: &[Line], world: &World) {
    let mut kept = 0;
    for i in (0..p.indices.len()).step_by(3) {
        let mut x = 0.;
        let mut y = 0.;
        for &index in &p.indices[i..i + 3] {
            let v = p.vertices[index as usize].position;
            x += v[0] as f64;
            y -= v[2] as f64
        }
        x /= 3.;
        y /= 3.;
        let mut best = 1.7;
        let mut near = None;
        for s in mouths.iter().flat_map(|l| l.windows(2)) {
            let (dx, dy) = (s[1][0] - s[0][0], s[1][1] - s[0][1]);
            let l = dx * dx + dy * dy;
            let t = (((x - s[0][0]) * dx + (y - s[0][1]) * dy) / if l == 0. { 1. } else { l })
                .clamp(0., 1.);
            let q = mix(s[0], s[1], t);
            let d = dist(q, [x, y]);
            if d < best {
                best = d;
                near = Some(q)
            }
        }
        if let Some([a, b]) = near
            && (world.deck_terrain(x, y) - world.deck_terrain(a, b)).abs() >= 0.5
        {
            continue;
        }
        p.indices.copy_within(i..i + 3, kept);
        kept += 3;
    }
    p.indices.truncate(kept);
}
pub(super) fn prepare(w: &World, r: &Runs, out: &mut Prepared, m: &mut Meter<'_>) -> Result<()> {
    let tile = &w.tiles[0].metadata;
    for (i, s) in tile
        .structures
        .iter()
        .enumerate()
        .filter(|(_, s)| s.level < 0)
    {
        let lines = r
            .tunnel
            .iter()
            .filter(|t| t.level == s.level)
            .map(|t| t.pts.as_slice())
            .collect::<Vec<_>>();
        if lines.is_empty() {
            continue;
        }
        let mut order = -696;
        railway::layers(&lines, true, m, |g, kind, m| {
            finish::append(out, w, g, kind, Some(i), order, m)?;
            order += 1;
            Ok(())
        })?;
    }
    for mouth in &r.mouths {
        let rows = floor_rows(mouth, w, m)?;
        for chunk in rows.chunks(512) {
            let g = paint::strips(chunk, 0.25, false, m)?;
            finish::append(out, w, g, Kind::MouthFloor, None, -932, m)?;
        }
    }
    if tile.station.is_some() || r.ground.is_empty() {
        return Ok(());
    }
    let base = m.external_bytes;
    let (ground, up) = rail_profile::carried(&r.ground, w, &r.spans, m)?;
    m.external_bytes += ground.capacity() * size_of::<Line>()
        + ground.iter().map(|l| l.capacity() * 16).sum::<usize>()
        + up.capacity() * size_of::<rail_profile::Carried>()
        + up.iter()
            .map(|l| l.pts.capacity() * 16 + l.h.capacity() * 8)
            .sum::<usize>();
    m.phase(out.retained_bytes())?;
    if w.deck_fit().is_some_and(|f| f.formation()) && r.mouths.is_empty() {
        for (kind, half, order) in [
            (Kind::ServiceBed, 2.35, -931),
            (Kind::FormationBed, 1.6, -930),
        ] {
            for line in &ground {
                let g = paint::strips(std::slice::from_ref(line), half, false, m)?;
                finish::append(out, w, g, kind, None, order, m)?;
            }
        }
        formed::append(&ground, w, out, m, true, -929)?;
    } else {
        for line in &ground {
            let mut order = -931;
            railway::layers(&[line.as_slice()], true, m, |g, kind, m| {
                let layer = match kind {
                    Kind::StationBed => Kind::GroundBed,
                    Kind::StationSleeper => Kind::GroundTies,
                    _ => Kind::GroundHead,
                };
                let n = out.parts.len();
                finish::append(out, w, g, layer, None, order, m)?;
                if !r.mouths.is_empty() && out.parts.len() > n {
                    let p = &mut out.parts[n];
                    let count = p.indices.len();
                    clip_floor(p, &r.mouths, w);
                    m.stats.indices -= count - p.indices.len();
                    if p.indices.is_empty() {
                        m.stats.vertices -= p.vertices.len();
                        out.parts.pop();
                    }
                }
                order += 1;
                Ok(())
            })?;
        }
    }
    formed::lifted(&up, out, m)?;
    m.external_bytes = base;
    Ok(())
}
