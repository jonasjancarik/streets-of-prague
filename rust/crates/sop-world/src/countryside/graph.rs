//! Source makeGraph. West/north vector tiles own shared crossings; graph
//! identity and split order stay independent of requesting game-tile order.
use super::{
    geometry::*,
    raw::{Crossing, Line, Raw, car_road, setting_width, walking},
    vector::Point,
};
use anyhow::{Context, Result, ensure};
use std::{collections::BTreeMap, sync::Arc};
#[derive(Clone, Debug)]
pub struct Edge {
    pub line: Line,
    pub u: String,
    pub v: String,
    pub n: usize,
    pub width: f64,
    pub widths: Option<Vec<f64>>,
    pub bounds: Bounds,
    pub drive: bool,
    pub walk: bool,
}
pub struct Chunk {
    pub raw: Arc<Raw>,
    pub edges: Vec<Edge>,
}
fn key(p: Point) -> [i64; 2] {
    [round(p[0] * 4.) as i64, round(p[1] * 4.) as i64]
}
fn uses(lines: &[Line]) -> BTreeMap<[i64; 2], usize> {
    let mut out = BTreeMap::new();
    for l in lines {
        for &p in &l.pts {
            *out.entry(key(p)).or_insert(0) += 1;
        }
    }
    out
}
fn crossing<'a>(list: Option<&'a [Crossing]>, pos: f64, hw: &str) -> Option<&'a Crossing> {
    let mut best = None;
    let mut at = 8.;
    for c in list.unwrap_or(&[]) {
        let d = (c.pos - pos).abs() + if c.hw == hw { 0. } else { 4. };
        if d < at {
            at = d;
            best = Some(c);
        }
    }
    best
}
pub fn preparation_bytes(raw: &Raw) -> Result<usize> {
    let mut bytes = 8192usize;
    for l in &raw.lines {
        bytes = bytes
            .checked_add(
                l.pts
                    .len()
                    .checked_mul(
                        1024 + l.hw.capacity() * 4
                            + l.name.as_ref().map_or(0, String::capacity) * 4,
                    )
                    .context("country graph point invoice")?,
            )
            .context("country graph invoice")?;
        for q in l.pts.windows(2) {
            let nx = (((q[0][0].max(q[1][0]) + 3.) / 128.).floor()
                - ((q[0][0].min(q[1][0]) - 3.) / 128.).floor()
                + 1.) as usize;
            let ny = (((q[0][1].max(q[1][1]) + 3.) / 128.).floor()
                - ((q[0][1].min(q[1][1]) - 3.) / 128.).floor()
                + 1.) as usize;
            bytes = bytes
                .checked_add(
                    nx.checked_mul(ny)
                        .and_then(|n| n.checked_mul(160))
                        .context("country graph cell invoice")?,
                )
                .context("country graph cell total")?;
        }
    }
    Ok(bytes)
}
pub fn make(raw: Arc<Raw>, west: Option<&Raw>, north: Option<&Raw>, rect: Bounds) -> Result<Chunk> {
    make_limited(raw, west, north, rect, super::memory::WORKING_BYTES)
}
pub fn make_limited(
    raw: Arc<Raw>,
    west: Option<&Raw>,
    north: Option<&Raw>,
    rect: Bounds,
    available: usize,
) -> Result<Chunk> {
    ensure!(
        preparation_bytes(&raw)? <= available,
        "country graph phase before allocation"
    );
    let mut point_count: usize = raw.lines.iter().map(|l| l.pts.len()).sum();
    let point_limit = point_count
        .checked_mul(2)
        .context("country graph insertion invoice")?;
    let mut lines = raw.lines.clone();
    let mut named = BTreeMap::new();
    for l in &mut lines {
        let last = l.pts.len() - 1;
        for at in [0, last] {
            let p = &mut l.pts[at];
            if p[0] == 0. || p[0] == 4096. {
                let theirs = if p[0] == 0. {
                    crossing(
                        west.map(|r| r.east.as_slice()),
                        f64::from(raw.y) * 4096. + p[1],
                        &l.hw,
                    )
                } else {
                    None
                };
                if let Some(c) = theirs {
                    p[1] = c.pos - f64::from(raw.y) * 4096.;
                }
                named.insert(
                    key(*p),
                    format!(
                        "v{}_{}",
                        f64::from(raw.x) * 4096. + p[0],
                        round(f64::from(raw.y) * 4096. + p[1])
                    ),
                );
            } else if p[1] == 0. || p[1] == 4096. {
                let theirs = if p[1] == 0. {
                    crossing(
                        north.map(|r| r.south.as_slice()),
                        f64::from(raw.x) * 4096. + p[0],
                        &l.hw,
                    )
                } else {
                    None
                };
                if let Some(c) = theirs {
                    p[0] = c.pos - f64::from(raw.x) * 4096.;
                }
                named.insert(
                    key(*p),
                    format!(
                        "h{}_{}",
                        f64::from(raw.y) * 4096. + p[1],
                        round(f64::from(raw.x) * 4096. + p[0])
                    ),
                );
            }
        }
    }
    let initial = uses(&lines);
    let mut cells: BTreeMap<i32, Vec<usize>> = BTreeMap::new();
    let cell = |x: f64, y: f64| (x / 128.).floor() as i32 * 64 + (y / 128.).floor() as i32;
    for (k, l) in lines.iter().enumerate() {
        for q in l.pts.windows(2) {
            for x in ((q[0][0].min(q[1][0]) - 3.) / 128.).floor() as i32
                ..=((q[0][0].max(q[1][0]) + 3.) / 128.).floor() as i32
            {
                for y in ((q[0][1].min(q[1][1]) - 3.) / 128.).floor() as i32
                    ..=((q[0][1].max(q[1][1]) + 3.) / 128.).floor() as i32
                {
                    let list = cells.entry(x * 64 + y).or_default();
                    if !list.contains(&k) {
                        ensure!(list.len() < 100000, "country topology cell bound");
                        list.push(k);
                    }
                }
            }
        }
    }
    let mut work = 0usize;
    for l in 0..lines.len() {
        let mut at = 0;
        while at < lines[l].pts.len() {
            let p = lines[l].pts[at];
            let end = at == 0 || at == lines[l].pts.len() - 1;
            let count = initial.get(&key(p)).copied().unwrap_or(0);
            let loose = end && count == 1;
            let reach = if loose { 3. } else { 1.5 };
            if !named.contains_key(&key(p)) && (end || count == 1) {
                let mut best: Option<(usize, usize, f64, f64)> = None;
                for &o in cells
                    .get(&cell(p[0], p[1]))
                    .map(Vec::as_slice)
                    .unwrap_or(&[])
                {
                    if o == l
                        || lines[o].bridge != lines[l].bridge
                        || lines[o].tunnel != lines[l].tunnel
                    {
                        continue;
                    }
                    if !loose && lines[o].pts.contains(&p) {
                        continue;
                    }
                    for i in 0..lines[o].pts.len() - 1 {
                        work += 1;
                        ensure!(work <= 50000000, "country topology work bound");
                        let a = lines[o].pts[i];
                        let b = lines[o].pts[i + 1];
                        let dx = b[0] - a[0];
                        let dy = b[1] - a[1];
                        let div = dx * dx + dy * dy;
                        let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy)
                            / if div == 0. { 1. } else { div })
                        .clamp(0., 1.);
                        let d = (a[0] + dx * t - p[0]).hypot(a[1] + dy * t - p[1]);
                        if d <= reach && best.is_none_or(|b| d < b.3) {
                            best = Some((o, i, t, d));
                        }
                    }
                }
                if let Some((o, i, t, _)) = best {
                    let a = lines[o].pts[i];
                    let b = lines[o].pts[i + 1];
                    if !loose {
                        if t > 0.02 && t < 0.98 {
                            ensure!(
                                lines[o].pts.len() < 1000000,
                                "country topology insertion bound"
                            );
                            ensure!(
                                point_count < point_limit,
                                "country topology paid insertion envelope"
                            );
                            point_count += 1;
                            lines[o].pts.insert(i + 1, p);
                        }
                    } else {
                        let on = if t < 0.02 {
                            a
                        } else if t > 0.98 {
                            b
                        } else {
                            let on = along(a, b, t);
                            ensure!(
                                lines[o].pts.len() < 1000000,
                                "country topology insertion bound"
                            );
                            ensure!(
                                point_count < point_limit,
                                "country topology paid insertion envelope"
                            );
                            point_count += 1;
                            lines[o].pts.insert(i + 1, on);
                            on
                        };
                        lines[l].pts[at] = on;
                    }
                }
            }
            at += 1;
        }
    }
    let used = uses(&lines);
    let mut edges = Vec::new();
    let mut pairs: BTreeMap<(String, String), usize> = BTreeMap::new();
    let id = |p: Point| {
        named.get(&key(p)).cloned().unwrap_or_else(|| {
            format!(
                "n{}_{}",
                round((f64::from(raw.x) * 4096. + p[0]) * 4.),
                round((f64::from(raw.y) * 4096. + p[1]) * 4.)
            )
        })
    };
    let near = meet(raw.bounds, rect, 0.);
    for l in &lines {
        let mut from = 0;
        for i in 1..l.pts.len() {
            if i < l.pts.len() - 1 && used.get(&key(l.pts[i])).copied().unwrap_or(0) < 2 {
                continue;
            }
            let part = &l.pts[from..=i];
            let u = id(part[0]);
            let v = id(*part.last().unwrap());
            from = i;
            let pts: Vec<_> = part.iter().map(|p| raw.project(p[0], p[1])).collect();
            let pieces = if near {
                cut_line(&pts, rect, false)
            } else {
                vec![Piece {
                    pts,
                    cut_start: false,
                    cut_end: false,
                }]
            };
            for piece in pieces {
                let a = piece.pts[0];
                let b = *piece.pts.last().unwrap();
                let u = if piece.cut_start {
                    format!("r{}_{}", round(a[0]), round(a[1]))
                } else {
                    u.clone()
                };
                let v = if piece.cut_end {
                    format!("r{}_{}", round(b[0]), round(b[1]))
                } else {
                    v.clone()
                };
                if length(&piece.pts) < if u == v { 1. } else { 0.01 } {
                    continue;
                }
                let pair = if u < v {
                    (u.clone(), v.clone())
                } else {
                    (v.clone(), u.clone())
                };
                let n = *pairs.get(&pair).unwrap_or(&0);
                pairs.insert(pair, n + 1);
                let width = if l.oneway {
                    match l.hw.as_str() {
                        "motorway" => 11.,
                        "trunk" => 9.,
                        "primary" => 8.,
                        _ => setting_width(&l.hw, &piece.pts, &raw.buildings),
                    }
                } else {
                    setting_width(&l.hw, &piece.pts, &raw.buildings)
                };
                let bounds = box_of(&piece.pts);
                let mut line = l.clone();
                line.pts = piece.pts.iter().map(|p| p.map(r2)).collect();
                ensure!(edges.len() < 100000, "country graph edge bound");
                edges.push(Edge {
                    line,
                    u,
                    v,
                    n,
                    width,
                    widths: None,
                    bounds,
                    drive: car_road(&l.hw),
                    walk: walking(&l.hw),
                });
            }
        }
    }
    Ok(Chunk { raw, edges })
}
