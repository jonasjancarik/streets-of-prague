//! Source road-level spans and tile-local step crossers. Simulation graphs reuse
//! these DTOs later; no renderer or platform dependencies enter the topology.
use crate::bounded::Tile;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct Street {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub hw: String,
    pub pts: Vec<[f64; 2]>,
    pub width: Option<f64>,
    #[serde(default)]
    pub bridge: bool,
    #[serde(default)]
    pub tunnel: bool,
    pub level: Option<i32>,
    pub levels: Option<Vec<(f64, i32)>>,
    /// Optional here so old render-only metadata can still load. Graph admission
    /// separately requires real source topology; it never invents OSM nodes.
    pub u: Option<String>,
    pub v: Option<String>,
    pub lanes: Option<f64>,
    #[serde(default)]
    pub oneway: bool,
    pub maxspeed: Option<f64>,
    pub surface: Option<String>,
    pub park: Option<[Option<sop_core::network::ParkingOrientation>; 2]>,
    pub kerb: Option<[Option<f64>; 2]>,
    pub deck: Option<Vec<[f64; 4]>>,
    #[serde(alias="sourceSplit")]
    pub split:Option<[f64;2]>,
    #[serde(rename="sourceLanes")]
    pub source_lanes:Option<f64>,
    #[serde(rename="sourceLane")]
    pub source_lane:Option<Box<sop_core::network::SurveyLane>>,
}
impl Street {
    pub fn graph_edge(&self) -> anyhow::Result<sop_core::network::RawStreetEdge> {
        use anyhow::Context;
        anyhow::ensure!(
            !self.id.is_empty() && !self.hw.is_empty(),
            "street graph identity is absent"
        );
        Ok(sop_core::network::RawStreetEdge {
            id: self.id.clone(),
            u: self
                .u
                .clone()
                .context("street graph start node is absent")?,
            v: self.v.clone().context("street graph end node is absent")?,
            hw: self.hw.clone(),
            name: self.name.clone(),
            pts: self.pts.clone(),
            width: self.width.context("street graph width is absent")?,
            lanes: self.source_lanes.or(self.lanes),
            oneway: self.oneway,
            maxspeed: self.maxspeed,
            bridge: self.bridge,
            tunnel: self.tunnel,
            level: self.level,
            levels: self.levels.clone(),
            surface: self.surface.clone(),
            park: self.park,
            kerb: self.kerb,
            deck: self.deck.clone(),
            split:self.split,
            source_lane:self.source_lane.clone(),
        })
    }
}
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub pts: Vec<[f64; 2]>,
    pub level: Option<i32>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Crosser {
    pub pts: Vec<[f64; 2]>,
    pub half: Option<f64>,
    pub hw: String,
}
pub struct LevelLine {
    pub source: usize,
    pub level: usize,
    pub pts: Vec<[f64; 2]>,
}
/// ground.ts paintOn: named levels first, then most 3 m samples, preserving
/// candidate insertion order when counts tie. Split multi-level roads first.
pub fn level_lines(
    tile: &crate::TileMetadata,
    levels: &[crate::levels::Level],
) -> anyhow::Result<Vec<LevelLine>> {
    Ok(level_lines_bounded(tile,levels,16_777_216)?.0)
}
pub(crate) fn level_lines_bounded(tile:&crate::TileMetadata,levels:&[crate::levels::Level],limit:usize)->anyhow::Result<(Vec<LevelLine>,usize)>{
    let mut out = Vec::new();
    let mut work = 0_usize;
    for (source, e) in tile.drive.iter().enumerate() {
        for span in by_level(e) {
            if !e.tunnel && !span.level.map_or(e.bridge, |l| l > 0) {
                continue;
            }
            for pts in clip_line(&span.pts, tile.r#box) {
                let selected = span
                    .level
                    .and_then(|number| tile.structures.iter().position(|s| s.level == number));
                let selected = if selected.is_some() {
                    selected
                } else {
                    let mut counts = Vec::<(usize, usize)>::new();
                    for pair in pts.windows(2) {
                        let a = pair[0];
                        let b = pair[1];
                        let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / 3.).ceil().max(1.) as usize;
                        work = work.saturating_add(n.saturating_mul(levels.len().max(1)));
                        anyhow::ensure!(
                            work <= limit.min(16_777_216),
                            "level road selection exceeds preparation budget"
                        );
                        for k in 0..n {
                            let x = a[0] + (b[0] - a[0]) * k as f64 / n as f64;
                            let y = a[1] + (b[1] - a[1]) * k as f64 / n as f64;
                            for (i, (s, l)) in tile.structures.iter().zip(levels).enumerate() {
                                if (s.kind == crate::levels::Kind::Tunnel) == e.tunnel
                                    && l.mask.at(x, y)
                                {
                                    if let Some((_, count)) =
                                        counts.iter_mut().find(|(at, _)| *at == i)
                                    {
                                        *count += 1;
                                    } else {
                                        counts.push((i, 1));
                                    }
                                }
                            }
                        }
                    }
                    let mut best = None;
                    let mut most = 0;
                    for (i, n) in counts {
                        if n > most {
                            most = n;
                            best = Some(i);
                        }
                    }
                    best
                };
                if let Some(level) = selected {
                    out.push(LevelLine { source, level, pts });
                }
            }
        }
    }
    Ok((out,work))
}
pub(crate) fn lower_ground(edge:&Street,level:Option<i32>)->bool{
    !edge.tunnel && !level.map_or(edge.bridge,|l|l>0)
}
pub fn by_level(edge: &Street) -> Vec<Span> {
    let Some(levels) = edge.levels.as_ref().filter(|l| l.len() >= 2) else {
        return vec![Span {
            pts: edge.pts.clone(),
            level: edge
                .levels
                .as_ref()
                .and_then(|l| l.first().map(|l| l.1))
                .or(edge.level),
        }];
    };
    if edge.pts.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut k = 0;
    let mut station = 0.;
    let mut current = vec![edge.pts[0]];
    for pair in edge.pts.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let d = (b[0] - a[0]).hypot(b[1] - a[1]);
        while k + 1 < levels.len() && levels[k + 1].0 <= station + d {
            let f = if d == 0. {
                0.
            } else {
                (levels[k + 1].0 - station) / d
            };
            let at = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
            current.push(at);
            out.push(Span {
                pts: current,
                level: Some(levels[k].1),
            });
            current = vec![at];
            k += 1;
        }
        current.push(b);
        station += d;
    }
    out.push(Span {
        pts: current,
        level: Some(levels[k].1),
    });
    out.retain(|p| p.pts.len() > 1);
    out
}
pub(crate) fn clip_segment(a: [f64; 2], z: [f64; 2], b: [f64; 4]) -> Option<([f64; 2], [f64; 2], bool)> {
    let dx = z[0] - a[0];
    let dy = z[1] - a[1];
    let (mut t0, mut t1) = (0f64, 1f64);
    let mut ok = true;
    for (p, q) in [
        (-dx, a[0] - b[0]),
        (dx, b[2] - a[0]),
        (-dy, a[1] - b[1]),
        (dy, b[3] - a[1]),
    ] {
        if p == 0. {
            if q < 0. {
                ok = false;
            }
            continue;
        }
        let t = q / p;
        if p < 0. {
            t0 = t0.max(t);
        } else {
            t1 = t1.min(t);
        }
    }
    if !ok || t0 > t1 { return None; }
    let p = [a[0] + dx * t0, a[1] + dy * t0];
    let q = [a[0] + dx * t1, a[1] + dy * t1];
    Some((p, q, t1 < 1.))
}
pub fn clip_line(pts: &[[f64; 2]], b: [f64; 4]) -> Vec<Vec<[f64; 2]>> {
    let mut out = Vec::new();
    let mut current: Option<Vec<_>> = None;
    for pair in pts.windows(2) {
        let a = pair[0];
        let z = pair[1];
        let Some((p, q, ends)) = clip_segment(a, z, b) else {
            if let Some(line) = current.take() {
                out.push(line);
            }
            continue;
        };
        let line = current.get_or_insert_with(|| vec![p]);
        line.push(q);
        if ends {
            out.push(current.take().unwrap());
        }
    }
    if let Some(line) = current {
        out.push(line);
    }
    out.retain(|l| l.len() > 1);
    out
}
pub fn shorten_into(pts: &[[f64; 2]], ends: &[[f64; 2]], cut: f64) -> Vec<Vec<[f64; 2]>> {
    if pts.len() < 2 {
        return Vec::new();
    }
    let on = |p: [f64; 2]| ends.iter().any(|q| (p[0] - q[0]).hypot(p[1] - q[1]) < 0.5);
    let trim = |line: &[[f64; 2]]| {
        let mut left = cut;
        for (i, pair) in line.windows(2).enumerate() {
            let a = pair[0];
            let b = pair[1];
            let d = (b[0] - a[0]).hypot(b[1] - a[1]);
            if d >= left {
                let u = if d == 0. { 0. } else { left / d };
                let mut out = vec![[a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u]];
                out.extend_from_slice(&line[i + 1..]);
                return out;
            }
            left -= d;
        }
        Vec::new()
    };
    let mut line = pts.to_vec();
    if on(line[0]) {
        line = trim(&line);
    }
    if line.len() > 1 && on(*line.last().unwrap()) {
        line.reverse();
        line = trim(&line);
        line.reverse();
    }
    if line.len() > 1 {
        vec![line]
    } else {
        Vec::new()
    }
}
pub fn bridge_approaches(edge: &Street) -> Vec<Vec<[f64; 2]>> {
    if !edge.bridge {
        return Vec::new();
    }
    let end = |a: [f64; 2], b: [f64; 2]| {
        let d = (b[0] - a[0]).hypot(b[1] - a[1]);
        let d = if d == 0. { 1. } else { d };
        let ux = (b[0] - a[0]) / d;
        let uy = (b[1] - a[1]) / d;
        let r = d.min(4.);
        vec![
            [a[0] - ux * 4., a[1] - uy * 4.],
            [a[0] + ux * r, a[1] + uy * r],
        ]
    };
    by_level(edge)
        .into_iter()
        .filter(|p| p.level.is_some_and(|l| l != 0) && p.pts.len() >= 2)
        .flat_map(|p| {
            let n = p.pts.len();
            [end(p.pts[0], p.pts[1]), end(p.pts[n - 1], p.pts[n - 2])]
        })
        .collect()
}
pub fn crossers(tile: &Tile) -> Vec<Crosser> {
    let t = &tile.metadata;
    let walks: Vec<_> = t
        .walk
        .iter()
        .filter(|e| {
            !matches!(
                e.hw.as_str(),
                "trunk" | "trunk_link" | "primary" | "primary_link" | "motorway" | "motorway_link"
            )
        })
        .collect();
    let clipped: Vec<_> = t
        .drive
        .iter()
        .flat_map(|e| {
            by_level(e).into_iter().flat_map(move |part| {
                clip_line(&part.pts, t.r#box)
                    .into_iter()
                    .map(move |pts| (e, pts))
            })
        })
        .collect();
    let mut ends = Vec::new();
    for (e, p) in &clipped {
        if e.tunnel && p.len() > 1 {
            ends.push(p[0]);
            ends.push(*p.last().unwrap());
        }
    }
    for e in &walks {
        if e.tunnel && e.pts.len() > 1 {
            ends.push(e.pts[0]);
            ends.push(*e.pts.last().unwrap());
        }
    }
    let short = |p: &[[f64; 2]]| {
        if ends.is_empty() {
            vec![p.to_vec()]
        } else {
            shorten_into(p, &ends, 4.)
        }
    };
    let mut out = Vec::new();
    if crate::rokytka::active(t){out.extend(crate::rokytka::crossers(t.r#box))}
    for (e, p) in clipped {
        if !e.bridge && !e.tunnel {
            for pts in short(&p) {
                out.push(Crosser {
                    pts,
                    half: e.width.map(|w| w / 2. + 2.5),
                    hw: "drive".into(),
                });
            }
        }
    }
    for e in &t.drive {
        for pts in bridge_approaches(e) {
            out.push(Crosser {
                pts,
                half: e.width.map(|w| w / 2. + 2.5),
                hw: "drive".into(),
            });
        }
    }
    for e in walks {
        if !e.bridge && !e.tunnel {
            for p in clip_line(&e.pts, t.r#box) {
                for pts in short(&p) {
                    out.push(Crosser {
                        pts,
                        half: e.width.map(|w| (w / 2. + 0.5).max(1.5)),
                        hw: e.hw.clone(),
                    });
                }
            }
        }
    }
    // Only surface and deck tracks open the parapet. Shorten the approach
    // where it meets a tunnel, keeping the guard above the mouth.
    let tracks=t.bridge_tracks.as_deref().unwrap_or_default();
    let mouths=tracks.iter().filter(|r|r.level<0&&r.pts.len()>1)
        .flat_map(|r|[r.pts[0],r.pts[r.pts.len()-1]]).collect::<Vec<_>>();
    for track in t.rails.iter().flatten().filter(|r|r.kind=="rail").map(|r|&r.pts)
        .chain(tracks.iter().filter(|r|r.level>=0).map(|r|&r.pts)).filter(|p|p.len()>1){
        for pts in shorten_into(track,&mouths,4.){
            out.push(Crosser{pts,half:Some(2.2),hw:"rail".into()});
        }
    }
    out
}
