//! Newsstand replacements and authored IPR winter seating are chosen before
//! OSM extrusion. One plan feeds the visible geometry, grid and fixed cook.
use super::*;
use crate::{
    TileMetadata,
    bounded::{Building as House, in_polygon},
    furniture_placement::{Kind, Spot},
};
use std::f64::consts::{FRAC_PI_2, PI};
type Point = [f64; 2];
type Rect = [f64; 4];
const SITES: [(f64, f64, f64, usize); 10] = [
    (14.4174461, 50.0871928, 24., 0),
    (14.4176700, 50.0869052, 102., 1),
    (14.4175442, 50.0869141, 57., 2),
    (14.4151771, 50.0902730, 76., 2),
    (14.4151492, 50.0902280, 9., 0),
    (14.4151074, 50.0901471, -24., 1),
    (14.4150937, 50.0899313, 48., 3),
    (14.4167154, 50.0863042, 121., 1),
    (14.4167293, 50.0863491, 165., 2),
    (14.4161843, 50.0864100, 6., 0),
];
const GROUPS: [&[(f64, f64, f64, bool)]; 4] = [
    &[(14., 0.61, -9., true), (193., 0.78, 20., false)],
    &[
        (-12., 0.62, 3., false),
        (106., 0.73, -13., false),
        (216., 0.69, 19., false),
    ],
    &[
        (11., 0.71, -9., false),
        (91., 0.76, 23., false),
        (182., 0.65, 5., false),
        (282., 0.79, -21., false),
    ],
    &[(25., 0.75, 12., false), (153., 0.82, -27., false)],
];
const REACH: f64 = 1.16;
#[derive(Deserialize, Default)]
struct Extras {
    #[serde(default)]
    rails: Vec<furniture::Line>,
    #[serde(default)]
    passages: Vec<furniture::Passage>,
    #[serde(default)]
    lots: Vec<crate::parking_inputs::Lot>,
    #[serde(default)]
    shrubs: Vec<Vec<f64>>,
    #[serde(default)]
    trees: Vec<Vec<f64>>,
    #[serde(default)]
    buildings: Vec<Host>,
}
#[derive(Deserialize)]
struct Host {
    #[serde(default)]
    shelter: u8,
}
pub struct Sites {
    data: Extras,
    catalogue: Arc<Catalogue>,
    tables: Vec<(Point, f64, usize)>,
    rows: Vec<Row>,
}
impl Sites {
    pub(crate) fn request(
        c: &Arc<Catalogue>,
        tile: &TileMetadata,
        json: &[u8],
    ) -> Result<Option<Self>> {
        if c.index.is_source_anywhere() {
            return Ok(None);
        }
        let [x0, y0, x1, y1] = tile.r#box;
        let eligible =
            |p: Point, r: f64| p[0] - r >= x0 && p[1] - r >= y0 && p[0] + r < x1 && p[1] + r < y1;
        let mut tables = Vec::new();
        if c.index.bbox_wgs84.is_some() {
            let projection = c.index.projection()?;
            for (lon, lat, turn, group) in SITES {
                if !projection.contains(lon, lat) {
                    continue;
                }
                let point = projection.to_local(lon, lat)?;
                if eligible(point, REACH) {
                    tables.push((point, turn * PI / 180., group));
                }
            }
        }
        let rows = &c.rows[c.rows.partition_point(|r| f64::from(r.x) < x0)
            ..c.rows.partition_point(|r| f64::from(r.x) < x1)];
        let candidates = rows
            .iter()
            .filter(|r| eligible([r.x as f64, r.y as f64], 0.));
        if tables.is_empty() && !candidates.clone().any(|r| r.kind == Kind::Newsstand) {
            return Ok(None);
        }
        let mut rows: Vec<_> = candidates.copied().collect();
        rows.sort_unstable_by_key(|r| r.index);
        json_preflight(json, MAX_JSON)?;
        let data: Extras = serde_json::from_slice(json)?;
        ensure!(
            data.buildings.len() == tile.buildings.len(),
            "kiosk Source host order"
        );
        Ok(Some(Self {
            data,
            catalogue: c.clone(),
            tables,
            rows,
        }))
    }
}
fn edges(p: &[Point], closed: bool) -> impl Iterator<Item = (Point, Point)> + '_ {
    p.iter()
        .copied()
        .zip(p.iter().copied().cycle().skip(1))
        .take(p.len().saturating_sub(usize::from(!closed)))
}
fn crosses(p: &[Point], room: Rect, closed: bool) -> bool {
    edges(p, closed).any(|(a, b)| crate::roads::clip_segment(a, b, room).is_some())
}
fn barriers<'a>(tile: &'a TileMetadata, d: &'a Extras) -> impl Iterator<Item = &'a [Point]> {
    tile.walls
        .iter()
        .chain(&tile.fences)
        .map(|p| p.pts.as_slice())
        .chain(d.rails.iter().map(|p| p.pts.as_slice()))
}
fn common(tile: &TileMetadata) -> impl Iterator<Item = &Polygon> {
    tile.solid
        .iter()
        .chain(
            ["road", "sett", "dirt", "trambed"]
                .into_iter()
                .flat_map(|k| tile.roads.get(k).into_iter().flatten()),
        )
        .chain(
            ["water", "parking"]
                .into_iter()
                .flat_map(|k| tile.areas.get(k).into_iter().flatten()),
        )
        .chain(
            tile.structures
                .iter()
                .filter(|s| s.kind == crate::levels::Kind::Bridge)
                .flat_map(|s| &s.polys),
        )
}
#[derive(Clone, Copy)]
struct Site {
    x: f64,
    y: f64,
    a: f64,
    w: f64,
    d: f64,
}
impl Site {
    fn corners(self, [u, v, r, t]: Rect) -> [Point; 4] {
        let (s, c) = self.a.sin_cos();
        [[u, v], [r, v], [r, t], [u, t]]
            .map(|[a, b]| [self.x + c * a + s * b, self.y + s * a - c * b])
    }
    fn local(self, [x, y]: Point) -> Point {
        let (s, c) = self.a.sin_cos();
        [
            (x - self.x) * c + (y - self.y) * s,
            (x - self.x) * s - (y - self.y) * c,
        ]
    }
    fn fit(b: &House, facing: f64) -> Option<Self> {
        if !b.own
            || b.part
            || b.rings.len() != 1
            || b.minh > 0.3
            || b.h? > 4.6
            || !matches!(
                b.kind.as_str(),
                "yes" | "kiosk" | "retail" | "commercial" | "shed"
            )
        {
            return None;
        }
        let mut a = 0.;
        let mut longest = 0.;
        let mut area = 0.;
        let ring = &b.rings[0];
        for ([x, y], [u, v]) in edges(ring, true) {
            let len = (u - x).hypot(v - y);
            if len > longest {
                longest = len;
                a = (v - y).atan2(u - x);
            }
            area += x * v - y * u;
        }
        if (a - facing).cos() < 0. {
            a += PI;
        }
        let (s, c) = a.sin_cos();
        let mut lo = [f64::INFINITY; 2];
        let mut hi = [f64::NEG_INFINITY; 2];
        for [x, y] in ring {
            for (i, u) in [x * c + y * s, -x * s + y * c].into_iter().enumerate() {
                lo[i] = lo[i].min(u);
                hi[i] = hi[i].max(u);
            }
        }
        let (w, d) = (hi[0] - lo[0], hi[1] - lo[1]);
        if !(2.4..=6.4).contains(&w) || !(1.6..=4.1).contains(&d) || area.abs() * 0.5 < w * d * 0.89
        {
            return None;
        }
        let (u, v) = (lo[0] + hi[0], lo[1] + hi[1]);
        Some(Self {
            x: (c * u - s * v) * 0.5,
            y: (s * u + c * v) * 0.5,
            a,
            w,
            d,
        })
    }
}
fn shed(p: &[f64], pad: f64) -> Polygon {
    let [x, y, a, w, d, ..] = *p else {
        return Vec::new();
    };
    let (u, v) = (w * 0.5 + pad, d * 0.5 + pad);
    vec![Site { x, y, a, w, d }.corners([-u, -v, u, v]).to_vec()]
}
pub(crate) fn footprint(p: &Spot) -> Polygon {
    let [w, d] = p.size.unwrap_or_else(|| p.kind.size());
    shed(&[p.x, p.y, p.angle, w * 2., d * 2.], 0.)
}
impl Sites {
    pub(crate) fn plan(
        self,
        world: &World,
        sources: &TileSources,
        excluded: &mut Vec<u32>,
    ) -> Result<Vec<Spot>> {
        let t = &world.tiles[0].metadata;
        let [x0, y0, x1, y1] = t.r#box;
        let lamps = &self.catalogue.lamps;
        let lamps = &lamps[lamps.partition_point(|p| f64::from(p[0]) < x0 - 4.)
            ..lamps.partition_point(|p| f64::from(p[0]) < x1 + 4.)];
        let d = &self.data;
        let mut spots: Vec<Spot> = Vec::new();
        ensure!(
            self.rows.len() <= furniture::Limits::default().mapped,
            "site furniture survey capacity"
        );
        let mapped = || self.rows.iter().filter(|r| r.kind != Kind::Newsstand);
        let hides: Vec<_> = sources.shelter_hides(TileId(t.i, t.j))?.collect();
        let mut replaced = Vec::new();
        for row in self.rows.iter().filter(|r| r.kind == Kind::Newsstand) {
            let (px, py, a) = (row.x as f64, row.y as f64, row.angle as f64);
            let mut hosts = t
                .buildings
                .iter()
                .enumerate()
                .filter(|(_, b)| in_polygon(&b.rings, px, py));
            let host = hosts.next();
            let site = if let Some((i, b)) = host {
                if hosts.next().is_some()
                    || d.buildings[i].shelter != 0
                    || (t.ipr.is_some() && !b.no_ipr)
                    || replaced.contains(&b.id.as_str())
                {
                    continue;
                }
                let Some(site) = Site::fit(b, a) else {
                    continue;
                };
                site
            } else {
                Site {
                    x: px,
                    y: py,
                    a,
                    w: 3.2,
                    d: 2.04,
                }
            };
            let Site {
                x,
                y,
                a,
                w,
                d: depth,
            } = site;
            let room = [
                -w * 0.54 - 0.15,
                -depth * 0.56 - 0.15,
                w * 0.54 + 0.15,
                depth * 0.86 + 0.15,
            ];
            let corners = site.corners(room);
            if corners
                .iter()
                .any(|&[u, v]| u < x0 || u >= x1 || v < y0 || v >= y1)
            {
                continue;
            }
            // Positive-area rectangle/polygon intersection. Include holes as
            // boundaries and exclude mere edge contact.
            let overlap = |poly: &Polygon| {
                if poly.first().is_none_or(|r| r.len() < 3) {
                    return false;
                }
                let inner = [
                    room[0] + 1e-10,
                    room[1] + 1e-10,
                    room[2] - 1e-10,
                    room[3] - 1e-10,
                ];
                in_polygon(poly, x, y)
                    || poly.iter().any(|ring| {
                        edges(ring, true).any(|(p, q)| {
                            crate::roads::clip_segment(site.local(p), site.local(q), inner)
                                .is_some()
                        })
                    })
            };
            if t.buildings
                .iter()
                .enumerate()
                .any(|(i, b)| host.is_none_or(|(j, _)| i != j) && overlap(&b.rings))
                || common(t).any(overlap)
                || hides.iter().any(|p| overlap(p))
                || t.sheds.iter().any(|s| overlap(&shed(s, 0.15)))
            {
                continue;
            }
            let cuts = |p: &[Point]| {
                edges(p, false).any(|(p, q)| {
                    crate::roads::clip_segment(site.local(p), site.local(q), room).is_some()
                })
            };
            if barriers(t, d).any(cuts)
                || d.passages.iter().any(|p| cuts(&p.pts))
                || t.crossings.iter().any(|p| cuts(p))
                || t.walk.iter().any(|e| {
                    !e.bridge
                        && !e.tunnel
                        && matches!(e.hw.as_str(), "steps" | "footway" | "cycleway")
                        && cuts(&e.pts)
                })
            {
                continue;
            }
            let near = |p: Point, pad: f64| {
                let [u, v] = site.local(p);
                u >= room[0] - pad && u <= room[2] + pad && v >= room[1] - pad && v <= room[3] + pad
            };
            if d.trees
                .iter()
                .any(|p| p.len() >= 2 && near([p[0], p[1]], 0.2))
                || spots.iter().any(|p| near([p.x, p.y], 2.))
                || lamps.iter().any(|p| near(p.map(f64::from), 0.15))
                || mapped().any(|p| {
                    let [u, v] = p.kind.size();
                    !matches!(p.kind, Kind::Stolperstein | Kind::TreeGrate)
                        && near([p.x as f64, p.y as f64], u.hypot(v))
                })
            {
                continue;
            }
            let z = world.ground(x, y);
            if !z.is_finite()
                || !corners
                    .iter()
                    .all(|&[u, v]| (world.ground(u, v) - z).abs() <= 0.27)
            {
                continue;
            }
            spots.push(Spot {
                kind: Kind::Newsstand,
                x,
                y,
                z,
                angle: a,
                slope: None,
                size: Some([w * 0.5, depth * 0.5]),
            });
            if let Some((i, b)) = host {
                replaced.push(b.id.as_str());
                excluded.push(i as u32);
            }
        }
        let kiosks = spots.len();
        for &([x, y], angle, group) in &self.tables {
            let bounds = |pad: f64| {
                [
                    x - REACH - pad,
                    y - REACH - pad,
                    x + REACH + pad,
                    y + REACH + pad,
                ]
            };
            let obstacle = |poly: &Polygon| {
                in_polygon(poly, x, y) || poly.iter().any(|r| crosses(r, bounds(0.), true))
            };
            if common(t).any(obstacle)
                || t.buildings.iter().any(|b| obstacle(&b.rings))
                || d.lots.iter().any(|l| obstacle(&l.rings))
                || t.sheds.iter().any(|s| obstacle(&shed(s, 0.)))
                || ["pool", "lawn", "ipr_lawn", "dtm_green"]
                    .into_iter()
                    .flat_map(|k| t.areas.get(k).into_iter().flatten())
                    .any(obstacle)
            {
                continue;
            }
            if barriers(t, d).any(|p| crosses(p, bounds(0.25), false))
                || t.crossings.iter().any(|p| crosses(p, bounds(1.), false))
                || d.passages
                    .iter()
                    .any(|p| crosses(&p.pts, bounds(p.w * 0.5 + 0.5), false))
                || t.walk.iter().chain(&t.drive).any(|e| {
                    !e.bridge
                        && !e.tunnel
                        && crosses(
                            &e.pts,
                            bounds((e.width.unwrap_or_default() * 0.5).max(0.75) + 0.35),
                            false,
                        )
                })
            {
                continue;
            }
            let near = |u: f64, v: f64, pad: f64| {
                (u - x).abs() < REACH + pad && (v - y).abs() < REACH + pad
            };
            if d.trees
                .iter()
                .any(|p| p.len() >= 2 && near(p[0], p[1], 0.55))
                || d.shrubs
                    .iter()
                    .any(|p| p.len() >= 2 && near(p[0], p[1], 0.5))
                || spots[..kiosks].iter().any(|p| {
                    let [u, v] = p.size.unwrap_or_else(|| p.kind.size());
                    near(p.x, p.y, u.hypot(v))
                })
                || lamps.iter().any(|p| near(p[0] as f64, p[1] as f64, 0.3))
                || mapped().any(|p| {
                    let [u, v] = p.kind.size();
                    !p.kind.flat() && near(p.x as f64, p.y as f64, u.hypot(v))
                })
            {
                continue;
            }
            let z = world.ground(x, y);
            if !z.is_finite()
                || ![-REACH, REACH].into_iter().all(|dx| {
                    [-REACH, REACH]
                        .into_iter()
                        .all(|dy| (world.ground(x + dx, y + dy) - z).abs() < 0.14)
                })
            {
                continue;
            }
            let start = spots.len();
            spots.push(Spot {
                kind: Kind::PublicTable,
                x,
                y,
                z,
                angle,
                slope: None,
                size: None,
            });
            for &(direction, r, turn, occupied) in GROUPS[group] {
                let a = angle + direction * (PI / 180.);
                let (cx, cy) = (x + r * a.cos(), y + r * a.sin());
                let h = world.ground(cx, cy);
                if !h.is_finite() {
                    spots.truncate(start);
                    break;
                }
                spots.push(Spot {
                    kind: if occupied {
                        Kind::OccupiedPublicChair
                    } else {
                        Kind::PublicChair
                    },
                    x: cx,
                    y: cy,
                    z: h,
                    angle: a + FRAC_PI_2 + turn * (PI / 180.),
                    slope: None,
                    size: None,
                });
            }
        }
        Ok(spots)
    }
}

impl Sites {
    pub(crate) fn bytes(&self) -> usize {
        fn heap<T>(v: &Vec<T>) -> usize {
            v.capacity() * size_of::<T>()
        }
        let d = &self.data;
        heap(&self.tables)
            + heap(&self.rows)
            + heap(&d.buildings)
            + heap(&d.trees)
            + heap(&d.shrubs)
            + heap(&d.rails)
            + heap(&d.passages)
            + heap(&d.lots)
            + d.trees.iter().chain(&d.shrubs).map(heap).sum::<usize>()
            + d.rails.iter().map(|p| heap(&p.pts)).sum::<usize>()
            + d.passages.iter().map(|p| heap(&p.pts)).sum::<usize>()
            + d.lots
                .iter()
                .map(|p| {
                    heap(&p.rings)
                        + p.rings.iter().map(heap).sum::<usize>()
                        + p.o.as_ref().map_or(0, String::capacity)
                })
                .sum::<usize>()
            + self.rows.len() * (size_of::<&str>() + size_of::<u32>())
    }
}
