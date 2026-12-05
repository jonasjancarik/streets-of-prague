//! Source readRaw: projection, clipping, feature classification and building choice.
use super::{
    geometry::*,
    vector::{Point, Tile},
};
use crate::geo::LocalProjection;
use anyhow::{Result, ensure};
use serde_json::Value;
#[derive(Clone, Debug)]
pub struct Line {
    pub pts: Vec<Point>,
    pub hw: String,
    pub name: Option<String>,
    pub oneway: bool,
    pub bridge: bool,
    pub tunnel: bool,
}
#[derive(Clone, Debug)]
pub struct Crossing {
    pub pos: f64,
    pub hw: String,
}
#[derive(Clone, Debug)]
pub struct Shape {
    pub kind: String,
    pub rings: Polygon,
    pub bounds: Bounds,
}
#[derive(Clone, Debug)]
pub struct Building {
    pub id: String,
    pub height: f64,
    pub rings: Polygon,
    pub bounds: Bounds,
    pub at: Point,
}
pub struct Raw {
    pub x: u32,
    pub y: u32,
    pub corners: [Point; 4],
    pub bounds: Bounds,
    pub lines: Vec<Line>,
    pub east: Vec<Crossing>,
    pub south: Vec<Crossing>,
    pub land: Vec<Shape>,
    pub water: Vec<Shape>,
    pub buildings: Vec<Building>,
    pub trees: Vec<Point>,
}
pub fn road_width(hw: &str) -> Option<f64> {
    Some(match hw {
        "motorway" => 22.,
        "trunk" => 16.,
        "primary" => 14.,
        "secondary" => 12.,
        "tertiary" => 10.,
        "residential" => 8.,
        "motorway_link" | "trunk_link" | "primary_link" | "secondary_link" => 7.,
        "tertiary_link" => 6.5,
        "unclassified" => 7.,
        "living_street" | "pedestrian" => 6.,
        "service" => 5.,
        "footway" | "steps" | "track" => 3.,
        "path" | "bridleway" => 2.,
        "cycleway" => 2.5,
        _ => return None,
    })
}
pub fn car_road(hw: &str) -> bool {
    matches!(
        hw,
        "motorway"
            | "motorway_link"
            | "trunk"
            | "trunk_link"
            | "primary"
            | "primary_link"
            | "secondary"
            | "secondary_link"
            | "tertiary"
            | "tertiary_link"
            | "residential"
            | "unclassified"
            | "living_street"
            | "service"
    )
}
pub fn walking(hw: &str) -> bool {
    !matches!(hw, "motorway" | "motorway_link" | "trunk" | "trunk_link")
}
pub fn surface(hw: &str) -> &'static str {
    if car_road(hw) {
        "road"
    } else if matches!(hw, "track" | "path" | "bridleway") {
        "dirt"
    } else {
        "path"
    }
}
pub fn land_kind(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "forest" | "wood" => "wood",
        "grass" => "lawn",
        "meadow" | "scrub" => "meadow",
        "park" | "village_green" | "recreation_ground" | "playground" | "cemetery"
        | "golf_course" | "garden" | "allotments" | "dog_park" => "park",
        "orchard" | "vineyard" => "orchard",
        "pitch" => "pitch",
        "residential" => "garden",
        "industrial" | "commercial" | "retail" | "farmyard" => "yard",
        "pedestrian" => "square",
        _ => return None,
    })
}
impl Raw {
    pub fn project(&self, x: f64, y: f64) -> Point {
        let (u, v) = (x / 4096., y / 4096.);
        let [a, b, c, d] = [(1. - u) * (1. - v), u * (1. - v), (1. - u) * v, u * v];
        std::array::from_fn(|k| {
            r2(self.corners[0][k] * a
                + self.corners[1][k] * b
                + self.corners[2][k] * c
                + self.corners[3][k] * d)
        })
    }
    pub fn decode(bytes: &[u8], x: u32, y: u32, z: u8, proj: &LocalProjection) -> Result<Self> {
        Self::decode_limited(bytes, x, y, z, proj, super::memory::WORKING_BYTES)
    }
    pub fn decode_limited(
        bytes: &[u8],
        x: u32,
        y: u32,
        z: u8,
        proj: &LocalProjection,
        available: usize,
    ) -> Result<Self> {
        let n = 2f64.powi(i32::from(z));
        let corner = |cx: f64, cy: f64| {
            proj.to_local(
                (f64::from(x) + cx) / n * 360. - 180.,
                (std::f64::consts::PI * (1. - 2. * (f64::from(y) + cy) / n))
                    .sinh()
                    .atan()
                    .to_degrees(),
            )
        };
        let corners = [
            corner(0., 0.)?,
            corner(1., 0.)?,
            corner(0., 1.)?,
            corner(1., 1.)?,
        ];
        let bounds = box_of(&corners);
        let mut out = Self {
            x,
            y,
            corners,
            bounds,
            lines: Vec::new(),
            east: Vec::new(),
            south: Vec::new(),
            land: Vec::new(),
            water: Vec::new(),
            buildings: Vec::new(),
            trees: Vec::new(),
        };
        let tile = Tile::decode_limited(bytes, available)?;
        let own = [0., 0., 4096., 4096.];
        if let Some(roads) = tile.layers.get("roads") {
            for f in roads.features() {
                let f = f?;
                if f.kind != 2 {
                    continue;
                }
                let mut hw = f
                    .props
                    .get("kind_detail")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if matches!(hw, "sidewalk" | "crossing") {
                    hw = "footway";
                }
                if road_width(hw).is_none() {
                    continue;
                }
                for ring in f.geometry {
                    let mut pts = Vec::new();
                    for q in ring {
                        if pts.last() != Some(&q) {
                            pts.push(q);
                        }
                    }
                    for piece in cut_line(&pts, own, true) {
                        if piece.pts.len() < 2 {
                            continue;
                        }
                        ensure!(out.lines.len() < 100000, "country road line bound");
                        for p in [piece.pts[0], *piece.pts.last().unwrap()] {
                            if p[0] == 4096. {
                                out.east.push(Crossing {
                                    pos: f64::from(y) * 4096. + p[1],
                                    hw: hw.to_owned(),
                                });
                            } else if p[1] == 4096. {
                                out.south.push(Crossing {
                                    pos: f64::from(x) * 4096. + p[0],
                                    hw: hw.to_owned(),
                                });
                            }
                        }
                        out.lines.push(Line {
                            pts: piece.pts,
                            hw: hw.to_owned(),
                            name: f
                                .props
                                .get("name")
                                .and_then(Value::as_str)
                                .map(str::to_owned),
                            oneway: f.props.get("oneway").and_then(Value::as_str) == Some("yes"),
                            bridge: truthy(f.props.get("is_bridge")),
                            tunnel: truthy(f.props.get("is_tunnel")),
                        });
                    }
                }
            }
        }
        for (layer, water) in [("landuse", false), ("water", true)] {
            if let Some(layer) = tile.layers.get(layer) {
                for f in layer.features() {
                    let f = f?;
                    if f.kind != 3 {
                        continue;
                    }
                    let kind = if water {
                        Some("water")
                    } else {
                        f.props
                            .get("kind")
                            .and_then(Value::as_str)
                            .and_then(land_kind)
                    };
                    let Some(kind) = kind else {
                        continue;
                    };
                    let lap = if water { 4. } else { 0. };
                    for polygon in polygons(f.geometry) {
                        if let Some(clipped) =
                            clip_rings(&polygon, [-lap, -lap, 4096. + lap, 4096. + lap])
                        {
                            let rings: Polygon = clipped
                                .iter()
                                .map(|r| r.iter().map(|p| out.project(p[0], p[1])).collect())
                                .collect();
                            let bounds = box_of(&rings[0]);
                            let into = if water { &mut out.water } else { &mut out.land };
                            ensure!(into.len() < 100000, "country polygon count bound");
                            into.push(Shape {
                                kind: kind.to_owned(),
                                rings,
                                bounds,
                            });
                        }
                    }
                }
            }
        }
        if let Some(layer) = tile.layers.get("buildings") {
            for f in layer.features() {
                let f = f?;
                if f.kind != 3 || f.props.get("kind").and_then(Value::as_str) != Some("building") {
                    continue;
                }
                for polygon in polygons(f.geometry) {
                    let outer = &polygon[0];
                    let centre = [
                        outer.iter().map(|q| q[0]).sum::<f64>() / outer.len() as f64,
                        outer.iter().map(|q| q[1]).sum::<f64>() / outer.len() as f64,
                    ];
                    if !within(centre, own) {
                        continue;
                    }
                    let rings: Polygon = polygon
                        .iter()
                        .map(|r| {
                            r.iter()
                                .map(|p| out.project(p[0], p[1]))
                                .collect::<Vec<_>>()
                        })
                        .filter(|r| r.len() >= 3)
                        .collect();
                    if rings.is_empty() || rings[0].len() < 3 {
                        continue;
                    }
                    let m2 = area(&rings[0]).abs();
                    if m2 < 4. {
                        continue;
                    }
                    let gx = round(f64::from(x) * 4096. + centre[0]);
                    let gy = round(f64::from(y) * 4096. + centre[1]);
                    let h = f
                        .props
                        .get("height")
                        .and_then(Value::as_f64)
                        .filter(|h| *h > 2.)
                        .unwrap_or_else(|| guess_height(m2, (gx * 31. + gy) as i64 as i32));
                    let bounds = box_of(&rings[0]);
                    let at = out.project(centre[0], centre[1]);
                    ensure!(out.buildings.len() < 100000, "country building count bound");
                    out.buildings.push(Building {
                        id: format!("c{gx}_{gy}"),
                        height: r2(h),
                        rings,
                        bounds,
                        at,
                    });
                }
            }
        }
        if let Some(layer) = tile.layers.get("pois") {
            for f in layer.features() {
                let f = f?;
                if f.kind != 1 || f.props.get("kind").and_then(Value::as_str) != Some("tree") {
                    continue;
                }
                if let Some(q) = f
                    .geometry
                    .first()
                    .and_then(|r| r.first())
                    .copied()
                    .filter(|q| within(*q, own))
                {
                    ensure!(out.trees.len() < 100000, "country mapped tree count bound");
                    out.trees.push(out.project(q[0], q[1]));
                }
            }
        }
        Ok(out)
    }
}
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null | Value::Bool(false)) => false,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.),
        _ => true,
    }
}
fn polygons(list: Vec<Vec<Point>>) -> Vec<Polygon> {
    let mut out: Vec<Polygon> = Vec::new();
    let mut outer = 0.;
    for mut ring in list {
        if ring.len() > 1 && ring.first() == ring.last() {
            ring.pop();
        }
        let a = area(&ring);
        if a == 0. {
            continue;
        }
        if outer == 0. || a.signum() == outer {
            outer = a.signum();
            out.push(vec![ring]);
        } else if let Some(poly) = out.last_mut() {
            poly.push(ring);
        }
    }
    out
}
pub fn guess_height(m2: f64, seed: i32) -> f64 {
    let mut n = 0;
    let mut rnd = || {
        let r = chance(seed, n, 7);
        n += 1;
        r
    };
    let uniform = |r: f64, a: f64, b: f64| a + (b - a) * r;
    if m2 < 25. {
        return 2.5 + uniform(rnd(), 0., 0.8);
    }
    let k = if m2 < 60. {
        1.
    } else if m2 < 250. {
        [1., 2., 2.][(rnd() * 3.).floor() as usize]
    } else if m2 < 600. {
        [2., 3.][(rnd() * 2.).floor() as usize]
    } else if m2 < 1500. {
        [2., 3., 4.][(rnd() * 3.).floor() as usize]
    } else {
        return (6. + m2.sqrt() / 15. + uniform(rnd(), 0., 2.)).min(14.);
    };
    k * 3.4 + 1. + uniform(rnd(), -0.4, 0.4) - if m2 < 60. { 0.8 } else { 0. }
}
pub fn setting_width(hw: &str, pts: &[Point], buildings: &[Building]) -> f64 {
    let table = match hw {
        "residential" => Some([5.5, 7.]),
        "unclassified" => Some([5.5, 6.]),
        "living_street" => Some([5., 5.]),
        "tertiary" => Some([7.5, 8.]),
        "service" => Some([3.5, 4.]),
        _ => None,
    };
    let Some(table) = table else {
        return road_width(hw).unwrap();
    };
    let mut near = 0;
    for b in buildings {
        if nearest(b.at, pts).0 <= 35. {
            near += 1;
        }
        if near >= 3 {
            return table[0];
        }
    }
    table[1]
}
