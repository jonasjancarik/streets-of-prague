//! Source countrysideJoin: one graph through the actual built-map boundary.
use super::{geometry::*, graph::Edge, vector::Point};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
#[derive(Clone, Debug)]
pub struct Stub {
    pub drive: bool,
    pub value: Value,
    pub id: String,
    pub u: String,
    pub v: String,
    pub hw: String,
    pub pts: Vec<Point>,
    pub half: [f64; 2],
    pub outside: Vec<Vec<Point>>,
    pub bounds: Bounds,
    pub ends: Vec<(String, Point)>,
}
pub fn stubs_of(value: &Value, rect: Bounds) -> Result<Vec<Stub>> {
    let mut out = Vec::new();
    for graph in ["drive", "walk"] {
        for e in value
            .get(graph)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let pts: Vec<Point> = serde_json::from_value(e["pts"].clone())?;
            ensure!(
                pts.len() >= 2 && pts.len() <= 1000000,
                "country built edge points"
            );
            let outside: Vec<_> = cut_line(&pts, rect, false)
                .into_iter()
                .map(|p| p.pts)
                .collect();
            if outside.is_empty() {
                continue;
            }
            let text = |k: &str| {
                e[k].as_str()
                    .map(str::to_owned)
                    .context("country built edge identity")
            };
            let u = text("u")?;
            let v = text("v")?;
            let width = e["width"].as_f64().context("country built width")?;
            let half = [
                e.get("kerb")
                    .and_then(|v| v.get(1))
                    .and_then(Value::as_f64)
                    .unwrap_or(width / 2.),
                e.get("kerb")
                    .and_then(|v| v.get(0))
                    .and_then(Value::as_f64)
                    .unwrap_or(width / 2.),
            ];
            let ends = [(u.clone(), pts[0]), (v.clone(), *pts.last().unwrap())]
                .into_iter()
                .filter(|(_, p)| {
                    p[0] < rect[0] || p[0] > rect[2] || p[1] < rect[1] || p[1] > rect[3]
                })
                .collect();
            let bounds = box_of(&outside.iter().flatten().copied().collect::<Vec<_>>());
            ensure!(out.len() < 100000, "country leaving stub count");
            out.push(Stub {
                drive: graph == "drive",
                value: e.clone(),
                id: text("id")?,
                u,
                v,
                hw: text("hw")?,
                pts,
                half,
                outside,
                bounds,
                ends,
            });
        }
    }
    out.sort_by(|a, b| (!a.drive).cmp(&(!b.drive)).then(a.id.cmp(&b.id)));
    Ok(out)
}
#[derive(Clone)]
struct Anchor {
    id: String,
    at: Point,
    stubs: Vec<usize>,
}
#[derive(Clone)]
struct Moved {
    anchor: Anchor,
    d: f64,
}
fn split(
    edges: &mut Vec<Edge>,
    others: &[Edge],
    anchor: &Anchor,
    than: f64,
    moved: &mut BTreeMap<String, Moved>,
    done: &mut BTreeSet<String>,
) -> Result<()> {
    let mut best: Option<(usize, f64, usize, f64)> = None;
    for (k, e) in edges.iter().chain(others).enumerate() {
        if !meet(
            e.bounds,
            [anchor.at[0], anchor.at[1], anchor.at[0], anchor.at[1]],
            4.,
        ) {
            continue;
        }
        let (d, i, t) = nearest(anchor.at, &e.line.pts);
        if d <= 4. && d < than && best.is_none_or(|b| d < b.1) {
            best = Some((k, d, i, t));
        }
    }
    let Some((k, d, i, t)) = best else {
        return Ok(());
    };
    if k >= edges.len() {
        let pts = &others[k - edges.len()].line.pts;
        let part = (pts[i + 1][0] - pts[i][0]).hypot(pts[i + 1][1] - pts[i][1]);
        if (i > 0 || t * part >= 0.5) && (i < pts.len() - 2 || (1. - t) * part >= 0.5) {
            done.insert(anchor.id.clone());
        }
        return Ok(());
    }
    let e = &edges[k];
    let on = along(e.line.pts[i], e.line.pts[i + 1], t).map(r2);
    let id = format!("j{}", anchor.id);
    let mut first = e.line.pts[..=i].to_vec();
    first.push(on);
    let mut second = vec![on];
    second.extend_from_slice(&e.line.pts[i + 1..]);
    if length(&first) < 0.5 || length(&second) < 0.5 {
        return Ok(());
    }
    let mut a = e.clone();
    a.v = id.clone();
    a.bounds = box_of(&first);
    a.line.pts = first;
    let mut b = e.clone();
    b.u = id.clone();
    b.bounds = box_of(&second);
    b.line.pts = second;
    ensure!(edges.len() < 100000, "country joined split count");
    edges.splice(k..=k, [a, b]);
    moved.insert(
        id,
        Moved {
            anchor: anchor.clone(),
            d,
        },
    );
    done.insert(anchor.id.clone());
    Ok(())
}
fn covered(
    e: &Edge,
    drive: bool,
    stubs: &[Stub],
    moved: &BTreeMap<String, Moved>,
    work: &mut usize,
) -> Result<bool> {
    let near: Vec<_> = stubs
        .iter()
        .enumerate()
        .filter(|(_, s)| s.drive == drive && meet(s.bounds, e.bounds, 3.))
        .collect();
    if near.is_empty() {
        return Ok(false);
    }
    let ends: Vec<_> = [moved.get(&e.u), moved.get(&e.v)]
        .into_iter()
        .flatten()
        .filter(|m| {
            m.anchor
                .stubs
                .iter()
                .any(|id| near.iter().any(|(i, _)| i == id))
        })
        .collect();
    for (i, pair) in e.line.pts.windows(2).enumerate() {
        let n = ((pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]) / 3.)
            .ceil()
            .max(1.) as usize;
        ensure!(n <= 1000000, "country covered edge work");
        for k in usize::from(i > 0)..=n {
            *work += 1;
            ensure!(*work <= 50000000, "country joined coverage work");
            let p = along(pair[0], pair[1], k as f64 / n as f64);
            if !near.iter().any(|(_, s)| nearest(p, &s.pts).0 <= 3.)
                && !ends
                    .iter()
                    .any(|m| (p[0] - m.anchor.at[0]).hypot(p[1] - m.anchor.at[1]) <= m.d + 3.)
            {
                return Ok(false);
            }
        }
    }
    Ok(true)
}
pub fn preparation_bytes(edges: &[Edge], stubs: &[Stub], others: &[Edge]) -> Result<usize> {
    let edge_heap = edges
        .iter()
        .chain(others)
        .map(|e| std::mem::size_of::<Edge>() + super::memory::edge_heap(e))
        .sum::<usize>();
    let points = edges.iter().map(|e| e.line.pts.len()).sum::<usize>();
    let anchors = stubs.iter().map(|s| s.ends.len()).sum::<usize>();
    let max_text = edges
        .iter()
        .chain(others)
        .map(|e| {
            e.u.len() + e.v.len() + e.line.hw.len() + e.line.name.as_ref().map_or(0, String::len)
        })
        .max()
        .unwrap_or(0)
        + stubs
            .iter()
            .flat_map(|s| &s.ends)
            .map(|(id, _)| id.len())
            .max()
            .unwrap_or(0);
    let mut pairs = 0usize;
    for (id, p) in stubs.iter().flat_map(|s| &s.ends) {
        for e in edges.iter().chain(others) {
            for (j, q) in [(&e.u, e.line.pts[0]), (&e.v, *e.line.pts.last().unwrap())] {
                if (p[0] - q[0]).hypot(p[1] - q[1]) <= 10. {
                    pairs = pairs
                        .checked_add(256 + 4 * (id.len() + j.len()))
                        .context("country join pair invoice")?;
                }
            }
        }
    }
    let rows = edges.len() + others.len() + anchors;
    edge_heap
        .checked_mul(8)
        .and_then(|n| n.checked_add((points + anchors * 2) * 128))
        .and_then(|n| n.checked_add(rows.checked_mul(512 + max_text * 8 + anchors * 16)?))
        .and_then(|n| n.checked_add(pairs))
        .and_then(|n| n.checked_add(8192))
        .context("country join phase invoice")
}
pub fn join(
    edges: Vec<Edge>,
    stubs: &[Stub],
    bounds: Bounds,
    others: &[Edge],
) -> Result<Vec<Edge>> {
    join_limited(edges, stubs, bounds, others, super::memory::WORKING_BYTES)
}
pub fn join_limited(
    mut edges: Vec<Edge>,
    stubs: &[Stub],
    bounds: Bounds,
    others: &[Edge],
    available: usize,
) -> Result<Vec<Edge>> {
    ensure!(
        preparation_bytes(&edges, stubs, others)? <= available,
        "country join phase before allocation"
    );
    if stubs.is_empty() {
        return Ok(edges);
    }
    let mut anchors: Vec<Anchor> = Vec::new();
    for (i, s) in stubs.iter().enumerate() {
        for (id, at) in &s.ends {
            if !meet([at[0], at[1], at[0], at[1]], bounds, 20.) {
                continue;
            }
            if let Some(a) = anchors.iter_mut().find(|a| &a.id == id) {
                a.stubs.push(i);
            } else {
                anchors.push(Anchor {
                    id: id.clone(),
                    at: *at,
                    stubs: vec![i],
                });
            }
        }
    }
    let mut moved = BTreeMap::new();
    let mut done = BTreeSet::new();
    let mut junctions: Vec<(String, Point)> = Vec::new();
    for e in others.iter().chain(&edges) {
        for (id, p) in [(&e.u, e.line.pts[0]), (&e.v, *e.line.pts.last().unwrap())] {
            if id.starts_with('r') {
                continue;
            }
            if let Some((_, at)) = junctions.iter_mut().find(|(j, _)| j == id) {
                *at = p;
            } else {
                junctions.push((id.clone(), p));
            }
        }
    }
    let mut pairs = Vec::new();
    for a in &anchors {
        let least = junctions
            .iter()
            .map(|(_, p)| (p[0] - a.at[0]).hypot(p[1] - a.at[1]))
            .fold(f64::INFINITY, f64::min);
        split(&mut edges, others, a, least - 2., &mut moved, &mut done)?;
        if done.contains(&a.id) {
            continue;
        }
        for (j, p) in &junctions {
            let d = (p[0] - a.at[0]).hypot(p[1] - a.at[1]);
            if d <= 10. {
                ensure!(pairs.len() < 100000, "country join pair bound");
                pairs.push((a.id.clone(), j.clone(), d));
            }
        }
    }
    pairs.sort_by(|p, q| p.2.total_cmp(&q.2).then(p.0.cmp(&q.0)).then(p.1.cmp(&q.1)));
    for (a, j, d) in pairs {
        if done.contains(&a) || moved.contains_key(&j) {
            continue;
        }
        done.insert(a.clone());
        moved.insert(
            j,
            Moved {
                anchor: anchors.iter().find(|v| v.id == a).unwrap().clone(),
                d,
            },
        );
    }
    for a in &anchors {
        if !done.contains(&a.id) {
            split(&mut edges, others, a, f64::INFINITY, &mut moved, &mut done)?;
        }
    }
    for (j, p) in &junctions {
        if moved.contains_key(j) {
            continue;
        }
        for a in &anchors {
            let d = (p[0] - a.at[0]).hypot(p[1] - a.at[1]);
            if d <= 1.5 && done.contains(&a.id) {
                moved.insert(
                    j.clone(),
                    Moved {
                        anchor: a.clone(),
                        d,
                    },
                );
                break;
            }
        }
    }
    let mut out = Vec::new();
    let mut work = 0;
    for mut e in edges {
        e.drive = e.drive && !covered(&e, true, stubs, &moved, &mut work)?;
        e.walk = e.walk && !covered(&e, false, stubs, &moved, &mut work)?;
        if !e.drive && !e.walk {
            continue;
        }
        let from = moved.get(&e.u);
        let to = moved.get(&e.v);
        if from.is_some() || to.is_some() {
            if from
                .zip(to)
                .is_some_and(|(a, b)| a.anchor.id == b.anchor.id)
            {
                continue;
            }
            let mut at = lengths(&e.line.pts);
            let total = *at.last().unwrap();
            let reach = total.min(30.);
            let wide = |m: Option<&Moved>| {
                m.and_then(|m| {
                    m.anchor
                        .stubs
                        .iter()
                        .map(|i| &stubs[*i])
                        .find(|s| s.hw == e.line.hw && s.drive == e.drive)
                })
                .map(|s| s.half[0] + s.half[1])
            };
            let w0 = wide(from);
            let w1 = wide(to);
            let mut pts = e.line.pts.clone();
            let cuts = if reach == total - reach {
                vec![reach]
            } else {
                vec![reach, total - reach]
            };
            for cut in cuts {
                if cut <= 0.5 || cut >= total - 0.5 {
                    continue;
                }
                let Some(i) = at.iter().position(|v| *v >= cut) else {
                    continue;
                };
                if i < 1 || at[i] - cut < 0.5 || cut - at[i - 1] < 0.5 {
                    continue;
                }
                let p = along(pts[i - 1], pts[i], (cut - at[i - 1]) / (at[i] - at[i - 1]));
                pts.insert(i, p);
                at = lengths(&pts);
            }
            let mut widths = Vec::with_capacity(pts.len());
            let first = e.line.pts[0];
            let last = *e.line.pts.last().unwrap();
            for (i, p) in pts.iter_mut().enumerate() {
                let k0 = (1. - at[i] / reach).max(0.);
                let k1 = (1. - (total - at[i]) / reach).max(0.);
                widths.push(r2(e.width
                    + w0.map_or(0., |w| (w - e.width) * k0)
                    + w1.map_or(0., |w| (w - e.width) * k1)));
                for a in 0..2 {
                    p[a] = r2(p[a]
                        + from.map_or(0., |m| (m.anchor.at[a] - first[a]) * k0)
                        + to.map_or(0., |m| (m.anchor.at[a] - last[a]) * k1));
                }
            }
            if let Some(m) = from {
                e.u = m.anchor.id.clone();
            }
            if let Some(m) = to {
                e.v = m.anchor.id.clone();
            }
            e.bounds = box_of(&pts);
            e.line.pts = pts;
            if w0.is_some() || w1.is_some() {
                e.widths = Some(widths);
            }
        }
        out.push(e);
    }
    Ok(out)
}
