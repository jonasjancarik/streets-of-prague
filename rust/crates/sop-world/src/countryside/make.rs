//! Source tile/make/whole: every country group flows into ordinary TileJSON.
use super::{
    generator::{Generator, Inputs},
    geometry::*,
    graph::Edge,
    raw,
    vector::Point,
    water,
};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
type Surfaces = BTreeMap<String, Vec<Polygon>>;
#[derive(Serialize)]
pub struct Made {
    pub i: i32,
    pub j: i32,
    #[serde(rename = "box")]
    pub bounds: Bounds,
    pub areas: Surfaces,
    pub lots: Vec<Value>,
    pub roads: Surfaces,
    pub buildings: Vec<Value>,
    pub walls: Vec<Value>,
    pub fences: Vec<Value>,
    pub rails: Vec<Value>,
    pub passages: Vec<Value>,
    pub weirs: Vec<Value>,
    pub crossings: Vec<Value>,
    pub marks: Vec<Value>,
    pub trees: Vec<Vec<f64>>,
    pub drive: Vec<Value>,
    pub walk: Vec<Value>,
    pub sections: Vec<Value>,
}
impl Made {
    pub fn retained_bytes(&self) -> usize {
        let surfaces = |groups: &Surfaces| {
            groups
                .iter()
                .map(|(key, polys)| {
                    key.capacity()
                        + 128
                        + polys.capacity() * std::mem::size_of::<Polygon>()
                        + polys.iter().map(super::memory::polygon).sum::<usize>()
                })
                .sum::<usize>()
        };
        std::mem::size_of::<Self>()
            + surfaces(&self.areas)
            + surfaces(&self.roads)
            + [
                &self.lots,
                &self.buildings,
                &self.walls,
                &self.fences,
                &self.rails,
                &self.passages,
                &self.weirs,
                &self.crossings,
                &self.marks,
                &self.drive,
                &self.walk,
                &self.sections,
            ]
            .into_iter()
            .map(|v| {
                v.capacity() * std::mem::size_of::<Value>()
                    + v.iter().map(super::memory::value).sum::<usize>()
            })
            .sum::<usize>()
            + self.trees.capacity() * std::mem::size_of::<Vec<f64>>()
            + self.trees.iter().map(|t| t.capacity() * 8).sum::<usize>()
    }
}
fn preparation_bytes(
    chunks: &[std::sync::Arc<super::graph::Chunk>],
    stubs: &[super::joins::Stub],
    bounds: Bounds,
) -> Result<usize> {
    let mut bytes = 16384usize;
    for c in chunks {
        for e in c
            .edges
            .iter()
            .filter(|e| meet(e.bounds, bounds, e.width / 2. + 2.))
        {
            bytes = bytes
                .checked_add(
                    e.line
                        .pts
                        .len()
                        .checked_mul(1536)
                        .context("country road output invoice")?,
                )
                .and_then(|n| {
                    n.checked_add(
                        (e.u.capacity()
                            + e.v.capacity()
                            + e.line.hw.capacity()
                            + e.line.name.as_ref().map_or(0, String::capacity))
                            * 8
                            + 4096,
                    )
                })
                .context("country graph output invoice")?;
        }
        for shape in c
            .raw
            .land
            .iter()
            .chain(&c.raw.water)
            .filter(|s| meet(s.bounds, bounds, 0.))
        {
            let points = shape.rings.iter().map(Vec::len).sum::<usize>();
            bytes = bytes
                .checked_add(points.checked_mul(512).context("country surface invoice")? + 2048)
                .context("country surface total")?;
            if matches!(shape.kind.as_str(), "wood" | "orchard") {
                let step = if shape.kind == "wood" { 9. } else { 6. };
                let b = shape.bounds;
                let nx = ((b[2].min(bounds[2]) / step).ceil()
                    - (b[0].max(bounds[0]) / step).floor())
                .max(0.);
                let ny = ((b[3].min(bounds[3]) / step).ceil()
                    - (b[1].max(bounds[1]) / step).floor())
                .max(0.);
                ensure!(nx * ny <= 2000000., "country tree candidate invoice");
                bytes = bytes
                    .checked_add((nx * ny) as usize * 128)
                    .context("country tree output invoice")?;
            }
        }
        for b in c
            .raw
            .buildings
            .iter()
            .filter(|b| meet(b.bounds, bounds, 0.))
        {
            bytes = bytes
                .checked_add(
                    b.rings.iter().map(Vec::len).sum::<usize>() * 128 + 4096 + b.id.capacity() * 4,
                )
                .context("country building output invoice")?;
        }
        bytes = bytes
            .checked_add(c.raw.trees.len() * 128)
            .context("country mapped tree invoice")?;
    }
    for stub in stubs {
        bytes = bytes
            .checked_add(stub.pts.len() * 1536 + super::memory::stub_heap(stub) * 4 + 4096)
            .context("country stub output invoice")?;
    }
    Ok(bytes)
}
struct Paver {
    roads: Surfaces,
    lanes: Vec<(Point, Point, f64)>,
    bounds: Bounds,
}
impl Paver {
    fn street(&mut self, kind: &str, ring: Vec<Point>) -> Result<()> {
        let cut = clip_ring(&ring, self.bounds);
        if !cut.is_empty() {
            let into = self.roads.entry(kind.to_owned()).or_default();
            ensure!(into.len() < 200000, "country road surface bound");
            into.push(vec![cut.into_iter().map(|p| p.map(r2)).collect()]);
        }
        Ok(())
    }
    fn knob(&mut self, kind: &str, p: Point, half: [f64; 2], normal: Point) -> Result<()> {
        let r = (half[0] + half[1]) / 2.;
        let c = [
            p[0] + normal[0] * (half[0] - half[1]) / 2.,
            p[1] + normal[1] * (half[0] - half[1]) / 2.,
        ];
        self.street(
            kind,
            (0..8)
                .map(|k| {
                    let a = (f64::from(k) + 0.5) * std::f64::consts::PI / 4.;
                    [c[0] + a.cos() * r * 1.082, c[1] + a.sin() * r * 1.082]
                })
                .collect(),
        )
    }
    fn pave(
        &mut self,
        kind: &str,
        pts: &[Point],
        mut half: impl FnMut(usize) -> [f64; 2],
    ) -> Result<()> {
        for (k, pair) in pts.windows(2).enumerate() {
            let a = pair[0];
            let b = pair[1];
            let len = (b[0] - a[0]).hypot(b[1] - a[1]);
            let len = if len == 0. { 1. } else { len };
            let [la, ra] = half(k);
            let [lb, rb] = half(k + 1);
            let reach = la.max(ra).max(lb).max(rb);
            if !meet(box_of(&[a, b]), self.bounds, reach + 1.) {
                continue;
            }
            let nx = -(b[1] - a[1]) / len;
            let ny = (b[0] - a[0]) / len;
            ensure!(
                self.lanes.len() < 200000,
                "country tree clearance lane bound"
            );
            self.lanes.push((a, b, reach + 1.5));
            self.street(
                kind,
                vec![
                    [a[0] + nx * la, a[1] + ny * la],
                    [b[0] + nx * lb, b[1] + ny * lb],
                    [b[0] - nx * rb, b[1] - ny * rb],
                    [a[0] - nx * ra, a[1] - ny * ra],
                ],
            )?;
            if k == 0 {
                self.knob(kind, a, [la, ra], [nx, ny])?;
            }
            if pts.get(k + 2).is_none_or(|c| {
                ((b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0])).abs()
                    > 0.07 * len * (c[0] - b[0]).hypot(c[1] - b[1])
            }) {
                self.knob(kind, b, [lb, rb], [nx, ny])?;
            }
        }
        Ok(())
    }
}
fn edge(e: &Edge, reverse: bool) -> Value {
    let (u, v, pts) = if reverse {
        (
            &e.v,
            &e.u,
            e.line.pts.iter().rev().copied().collect::<Vec<_>>(),
        )
    } else {
        (&e.u, &e.v, e.line.pts.clone())
    };
    let suffix = if reverse && u == v { "b" } else { "" };
    let mut raw = json!({"id":format!("c{u}>{v}>{}{suffix}",e.n),"u":u,"v":v,"hw":e.line.hw,"name":e.line.name,"oneway":e.line.oneway,"lanes":null,"maxspeed":null,"width":e.width,"bridge":e.line.bridge,"pts":pts});
    if e.line.tunnel {
        raw["tunnel"] = json!(true);
    }
    if raw::surface(&e.line.hw) == "road" {
        raw["surface"] = json!("asphalt");
    }
    raw
}
impl<S: Inputs> Generator<S> {
    pub async fn make(&mut self, i: i32, j: i32, bounds: Bounds) -> Result<Made> {
        let [x0, y0, x1, y1] = bounds;
        let chunks = self
            .chunks_over([x0 - 16., y0 - 16., x1 + 16., y1 + 16.])
            .await?;
        let stubs = self.stubs_near(bounds, 16.).await?;
        let _stubs = self.hold(
            stubs.capacity() * std::mem::size_of::<super::joins::Stub>()
                + stubs.iter().map(super::memory::stub_heap).sum::<usize>(),
        )?;
        let output_plan = preparation_bytes(&chunks, &stubs, bounds)?;
        self.check_extra(output_plan)?;
        let mut paver = Paver {
            roads: BTreeMap::new(),
            lanes: Vec::new(),
            bounds,
        };
        let (mut drive, mut walk) = (Vec::new(), Vec::new());
        for c in &chunks {
            for e in &c.edges {
                if !meet(e.bounds, bounds, e.width / 2. + 2.) {
                    continue;
                }
                let kind = raw::surface(&e.line.hw);
                paver.pave(kind, &e.line.pts, |k| {
                    let r = e.widths.as_ref().map_or(e.width, |w| w[k]) / 2.;
                    [r, r]
                })?;
                if e.drive {
                    drive.push(edge(e, false));
                    if !e.line.oneway {
                        drive.push(edge(e, true));
                    }
                }
                if e.walk {
                    walk.push(edge(e, false));
                }
                ensure!(
                    drive.len() + walk.len() <= 200000,
                    "country output graph bound"
                );
            }
        }
        let mut laid = BTreeSet::new();
        for s in stubs {
            let here: Vec<_> = s
                .outside
                .iter()
                .filter(|pts| {
                    !cut_line(pts, [x0 - 16., y0 - 16., x1 + 16., y1 + 16.], true).is_empty()
                })
                .collect();
            if here.is_empty() {
                continue;
            }
            if s.drive {
                drive.push(s.value.clone());
            } else {
                walk.push(s.value.clone());
            }
            let first = s.pts[0];
            let last = *s.pts.last().unwrap();
            let back = s.u > s.v || (s.u == s.v && first[0] > last[0]);
            let second = s.pts[if back { s.pts.len() - 2 } else { 1 }];
            let key = format!(
                "{}|{}|{}|{},{}",
                if back { &s.v } else { &s.u },
                if back { &s.u } else { &s.v },
                s.pts.len(),
                second[0],
                second[1]
            );
            if laid.contains(&key) || (!s.drive && raw::car_road(&s.hw)) {
                continue;
            }
            laid.insert(key);
            for pts in here {
                paver.pave(raw::surface(&s.hw), pts, |_| s.half)?;
            }
        }
        let mut areas: Surfaces = BTreeMap::new();
        areas.insert(
            "field".to_owned(),
            vec![vec![vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]]],
        );
        for c in &chunks {
            for s in &c.raw.land {
                if meet(s.bounds, bounds, 0.)
                    && let Some(rings) = clip_rings(&s.rings, bounds)
                {
                    areas.entry(s.kind.clone()).or_default().push(rings);
                }
            }
        }
        let mut wet = Vec::new();
        for c in &chunks {
            for s in &c.raw.water {
                if meet(s.bounds, bounds, 0.)
                    && let Some(rings) = clip_rings(&s.rings, bounds)
                {
                    wet.push(rings);
                }
            }
        }
        if !wet.is_empty() {
            areas.insert(
                "water".to_owned(),
                water::union_limited(
                    &wet,
                    self.limit
                        .saturating_sub(self.retained_bytes() + output_plan),
                )?,
            );
        }
        let mut buildings = Vec::new();
        let mut building_rings = Vec::new();
        for c in &chunks {
            for b in &c.raw.buildings {
                if !meet(b.bounds, bounds, 0.) || within(b.at, self.rect) {
                    continue;
                }
                let mut value = json!({"id":b.id,"kind":"yes","name":null,"h":b.height,"minh":0,"roof":null,"church":false,"rings":b.rings});
                if within(b.at, bounds) {
                    value["own"] = json!(true);
                }
                buildings.push(value);
                building_rings.push(&b.rings);
            }
        }
        let mut trees = Vec::new();
        for c in &chunks {
            for &p in &c.raw.trees {
                if within(p, bounds) {
                    trees.push(p.to_vec());
                }
            }
        }
        let clear = |p: Point| {
            !paver
                .lanes
                .iter()
                .any(|(a, b, r)| nearest(p, &[*a, *b]).0 < *r)
                && !building_rings.iter().any(|r| in_rings(p, r))
                && !areas
                    .get("water")
                    .into_iter()
                    .flatten()
                    .any(|w| in_rings(p, w))
        };
        let mut work = 0usize;
        for (kind, step, wild) in [("wood", 9., true), ("orchard", 6., false)] {
            for rings in areas.get(kind).into_iter().flatten() {
                let b = box_of(&rings[0]);
                let mut gx = (b[0] / step).floor() as i64;
                while (gx as f64) * step < b[2] {
                    let mut gy = (b[1] / step).floor() as i64;
                    while (gy as f64) * step < b[3] {
                        work += 1;
                        ensure!(work <= 2000000, "country tree placement work");
                        let x = r2((gx as f64
                            + if wild {
                                chance(gx as i32, gy as i32, 1)
                            } else {
                                0.5
                            })
                            * step);
                        let y = r2((gy as f64
                            + if wild {
                                chance(gx as i32, gy as i32, 2)
                            } else {
                                0.5
                            })
                            * step);
                        let p = [x, y];
                        if within(p, bounds) && in_rings(p, rings) && clear(p) {
                            ensure!(trees.len() < 200000, "country tree output bound");
                            let conifers =
                                chance((x / 90.).floor() as i32, (y / 90.).floor() as i32, 3) < 0.6;
                            if !wild {
                                trees.push(vec![x, y, 2.]);
                            } else if conifers != (chance(gx as i32, gy as i32, 4) < 0.15) {
                                trees.push(vec![x, y, 1.]);
                            } else {
                                trees.push(vec![x, y]);
                            }
                        }
                        gy += 1;
                    }
                    gx += 1;
                }
            }
        }
        Ok(Made {
            i,
            j,
            bounds,
            areas,
            lots: Vec::new(),
            roads: paver.roads,
            buildings,
            walls: Vec::new(),
            fences: Vec::new(),
            rails: Vec::new(),
            passages: Vec::new(),
            weirs: Vec::new(),
            crossings: Vec::new(),
            marks: Vec::new(),
            trees,
            drive,
            walk,
            sections: Vec::new(),
        })
    }
    pub async fn tile(&mut self, i: i32, j: i32) -> Result<Made> {
        let s = &self.setup;
        let full = [
            r2(f64::from(i) * s.tile - s.origin[0]),
            r2(f64::from(j) * s.tile - s.origin[1]),
            r2((f64::from(i) + 1.) * s.tile - s.origin[0]),
            r2((f64::from(j) + 1.) * s.tile - s.origin[1]),
        ];
        let [x0, y0, x1, y1] = full;
        let rect = self.rect;
        if x0 >= rect[2] || y0 >= rect[3] || x1 <= rect[0] || y1 <= rect[1] {
            return self.make(i, j, full).await;
        }
        let mut parts = Vec::new();
        if x1 > rect[2] {
            parts.push([rect[2], y0, x1, y1]);
        }
        if y1 > rect[3] {
            parts.push([x0, rect[3], x1.min(rect[2]), y1]);
        }
        let mut out = if let Some(first) = parts.first() {
            self.make(i, j, *first).await?
        } else {
            self.make(i, j, [x0, y0, x0, y0]).await?
        };
        out.bounds = full;
        for part in parts.into_iter().skip(1) {
            let held = self.hold(out.retained_bytes())?;
            let t = self.make(i, j, part).await?;
            self.check_extra((out.retained_bytes() + t.retained_bytes()).saturating_mul(2))?;
            drop(held);
            for (key, polys) in t.areas {
                out.areas.entry(key).or_default().extend(polys);
            }
            for (key, polys) in t.roads {
                out.roads.entry(key).or_default().extend(polys);
            }
            for b in t.buildings {
                if let Some(at) = out.buildings.iter().position(|o| o["id"] == b["id"]) {
                    if b.get("own").and_then(Value::as_bool) == Some(true) {
                        out.buildings[at] = b;
                    }
                } else {
                    out.buildings.push(b);
                }
            }
            out.trees.extend(t.trees);
            append_once(&mut out.drive, t.drive);
            append_once(&mut out.walk, t.walk);
        }
        Ok(out)
    }
    pub async fn whole(&mut self, mut built: Value) -> Result<Value> {
        let i = i32::try_from(built["i"].as_i64().context("country partial tile i")?)?;
        let j = i32::try_from(built["j"].as_i64().context("country partial tile j")?)?;
        ensure!(
            self.partial(i, j),
            "country cannot replace a complete built tile"
        );
        let _built = self.hold(super::memory::value(&built) + std::mem::size_of::<Value>())?;
        let rest = self.tile(i, j).await?;
        self.check_extra(rest.retained_bytes().saturating_mul(8))?;
        built["box"] = json!(rest.bounds);
        for (key, groups) in [("areas", rest.areas), ("roads", rest.roads)] {
            let map = built[key]
                .as_object_mut()
                .context("country original surface groups")?;
            for (kind, polys) in groups {
                let extra = serde_json::to_value(polys)?;
                if let Some(old) = map.get_mut(&kind) {
                    old.as_array_mut()
                        .context("country original polygons")?
                        .extend(extra.as_array().unwrap().iter().cloned());
                } else {
                    map.insert(kind, extra);
                }
            }
        }
        for (key, extra) in [
            ("buildings", rest.buildings),
            ("drive", rest.drive),
            ("walk", rest.walk),
        ] {
            let out = built[key]
                .as_array_mut()
                .context("country original object group")?;
            append_once(out, extra);
        }
        built["trees"]
            .as_array_mut()
            .context("country original trees")?
            .extend(rest.trees.into_iter().map(|t| json!(t)));
        Ok(built)
    }
}
fn append_once(out: &mut Vec<Value>, extra: Vec<Value>) {
    for e in extra {
        if !out.iter().any(|o| o["id"] == e["id"]) {
            out.push(e);
        }
    }
}
