//! Pinned Source placements and native additions. Geometry and texture bytes
//! travel through the ordinary per-tile asset worker and residency receipts.
use serde::Deserialize;
use std::sync::LazyLock;
pub(crate) const CATALOGUES: [&[u8]; 3] = [
    include_bytes!("../../../assets/landmark-sites-e0af0444.json"),
    include_bytes!("../../../assets/landmark-sites-native.json"),
    include_bytes!("../../../../assets/infrastructure/placements.json"),
];
#[derive(Deserialize)]
pub(crate) struct Model<'a> {
    pub name: &'a str,
    pub file: &'a str,
    pub origin: [f64; 2],
    pub axis: [f64; 2],
    pub elevation: f64,
    pub floor: bool,
    pub glass: Option<Glass>,
    garden: Option<Garden>,
    #[serde(default)]
    grades: Vec<crate::road_surfaces::Patch>,
    #[serde(rename = "cityWall", default)]
    city_wall: Line,
    seed: Option<[f64; 2]>,
}
#[derive(Deserialize)]
struct Models<'a> {
    bbox: [f64; 4],
    origin: [f64; 2],
    tile: f64,
    #[serde(borrow)]
    models: Vec<Model<'a>>,
}
static MODELS: LazyLock<Models<'static>> = LazyLock::new(|| {
    let [mut source, native, infrastructure] = CATALOGUES.map(|data| {
        serde_json::from_slice::<Models>(data).expect("embedded landmark placements")
    });
    assert_eq!(
        (source.bbox, source.origin, source.tile),
        (native.bbox, native.origin, native.tile),
        "landmark catalogues must share the Prague grid"
    );
    assert_eq!(
        (source.bbox, source.origin, source.tile),
        (infrastructure.bbox, infrastructure.origin, infrastructure.tile),
        "infrastructure must share the Prague grid"
    );
    source.models.extend(native.models);
    source.models.extend(infrastructure.models);
    source
});
pub(crate) fn model(name: &str) -> Option<&'static Model<'static>> {
    MODELS.models.iter().find(|p| p.name == name)
}
pub(crate) fn face(lines: &[crate::terrain::StepLine], [x, y, h]: [f64; 3]) -> bool {
    lines.iter().any(|l| {
        l.pts.windows(2).any(|s| {
            let (u, v, Some(a), Some(b)) = s[0] else {
                return false;
            };
            (a - b).abs() >= 5.
                && (a.min(b) - h).abs() <= 0.5
                && sop_core::network::seg_dist(x, y, [u, v], [s[1].0, s[1].1]) < 1.5
        })
    })
}
use crate::bounded::{Polygon, in_polygon};
use crate::landmark_roofs::{Matrix, transform};
type Line = Vec<[f64; 2]>;
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Flight {
    start: f64,
    end: f64,
    half_width: f64,
    base: f64,
    tread: f64,
    rise: f64,
    count: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Floor {
    pub pavement: Vec<Polygon>,
    pub walls: Vec<Polygon>,
    #[serde(default)]
    replaced_walls: Vec<Line>,
    #[serde(skip)]
    tops: Vec<(f64, Polygon)>,
    #[serde(skip)]
    flight: Option<(Flight, Matrix)>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Extras {
    walking_floor: Floor,
    entrance_steps: Option<Flight>,
    #[serde(default)]
    landmark_treads: Vec<(f64, Line)>,
}
impl Floor {
    pub fn decode(
        name: &str,
        node: &serde_json::Value,
        scene: Matrix,
    ) -> anyhow::Result<Option<Box<Self>>> {
        if !model(name).is_some_and(|s| s.floor) {
            return Ok(None);
        }
        let Extras {
            walking_floor: mut floor,
            entrance_steps,
            landmark_treads,
        } = Extras::deserialize(&node["extras"])?;
        let project = |line: &mut Line| {
            for p in line {
                let [x, _, z] = transform(scene, [p[0], 0., -p[1]]);
                *p = [x, -z];
            }
        };
        for line in floor
            .pavement
            .iter_mut()
            .chain(&mut floor.walls)
            .flatten()
            .chain(&mut floor.replaced_walls)
        {
            project(line);
        }
        for (h, mut ring) in landmark_treads {
            project(&mut ring);
            floor.tops.push((scene[13] + h, vec![ring]));
        }
        floor.tops.sort_by(|a, b| b.0.total_cmp(&a.0));
        floor.flight = entrance_steps.map(|s| (s, scene));
        Ok(Some(Box::new(floor)))
    }
    pub fn height(&self, x: f64, y: f64, h: f64) -> f64 {
        if !self.tops.is_empty() {
            if self.pavement.iter().any(|p| in_polygon(p, x, y))
                && let Some((top, _)) = self.tops.iter().find(|(_, p)| in_polygon(p, x, y))
            {
                return h.max(*top);
            }
        } else if let Some((f, m)) = &self.flight {
            let (c, s, dx, dy) = (m[0], -m[2], x - m[12], y + m[14]);
            let u = c * dx + s * dy;
            if u >= f.start && u <= f.end && (c * dy - s * dx).abs() <= f.half_width {
                return h.max(
                    m[13] + f.base + f.count.min(1. + ((u - f.start) / f.tread).floor()) * f.rise,
                );
            }
        }
        h
    }
    pub fn replaces(&self, a: [f64; 2], b: [f64; 2]) -> bool {
        self.replaced_walls.iter().any(|line| {
            line.windows(2).any(|s| {
                [a, b]
                    .iter()
                    .all(|p| sop_core::network::seg_dist(p[0], p[1], s[0], s[1]) < 0.12)
            })
        })
    }
    pub fn bytes(&self) -> usize {
        let lines = |r: &Vec<Line>| {
            r.capacity() * size_of::<Line>() + r.iter().map(|l| l.capacity() * 16).sum::<usize>()
        };
        size_of::<Self>()
            + lines(&self.replaced_walls)
            + (self.pavement.capacity() + self.walls.capacity()) * size_of::<Polygon>()
            + self
                .pavement
                .iter()
                .chain(&self.walls)
                .map(lines)
                .sum::<usize>()
            + self.tops.capacity() * size_of::<(f64, Polygon)>()
            + self.tops.iter().map(|(_, r)| lines(r)).sum::<usize>()
    }
}

#[derive(Deserialize)]
pub(crate) struct Glass {
    panes: Vec<[i32; 4]>,
    street: i16,
    strength: i16,
}
impl Glass {
    pub fn classify(&self, uv: [f64; 2]) -> [i16; 2] {
        let [x, y] = uv.map(|v| (v * 65535. + 0.5).floor() as i32);
        let hit = self
            .panes
            .iter()
            .any(|&[a, b, c, d]| x >= a - 1 && x <= c + 1 && y >= b - 1 && y <= d + 1);
        [if hit { self.strength } else { 0 }, self.street]
    }
}
#[derive(Deserialize)]
struct Garden {
    areas: std::collections::BTreeMap<String, Vec<Polygon>>,
    trees: Vec<Vec<f64>>,
    shrubs: Vec<[f64; 2]>,
}
impl Models<'_> {
    fn matches(&self, index: &crate::MapIndex) -> bool {
        index.bbox_wgs84 == Some(self.bbox)
            && self.tile == index.tile
            && self.origin == index.origin
    }
}
// A standing tree's slot can outlive several versions of its render page.
// Resolve the small, embedded garden recipe from the same placed-site manifest
// used by site_grades, before the GLB and collision geometry are resident.
#[derive(Default)]
pub(crate) struct GardenPlan(Vec<(&'static str, &'static Garden)>);

impl crate::landmarks::Outcome {
    pub(crate) fn garden_plan(
        &self,
        index: &crate::MapIndex,
        sources: Option<&crate::tile_sources::TileSources>,
        tile: &crate::TileMetadata,
    ) -> anyhow::Result<GardenPlan> {
        let mut plan = GardenPlan::default();
        if !MODELS.matches(index) {
            return Ok(plan);
        }
        let id = crate::streaming::TileId(tile.i, tile.j);
        let mut include = |name: &str, home| {
            if (home || name == "libensky-zamek")
                && let Some(m) = model(name)
                && let Some(garden) = &m.garden
            {
                plan.0.push((m.name, garden));
            }
        };
        if let Some(sources) = sources.filter(|s| s.known()) {
            for s in sources.landmark_entries(id)?.filter(|s| s.placed && s.applies(tile)) {
                if let Some(home) = s.home {
                    include(&s.name, home == id);
                }
            }
        } else {
            for s in self.sites() {
                include(&s.model.name, s.tile == s.home);
            }
        }
        Ok(plan)
    }
}

impl GardenPlan {
    pub(crate) fn retained_bytes(&self) -> usize {
        self.0.capacity() * size_of::<(&str, &Garden)>()
    }
    pub(crate) fn landscape(&self, tile: &mut crate::TileMetadata) -> anyhow::Result<usize> {
        let mut added = 0;
        for &(name, g) in &self.0 {
            let before = crate::sound_surface::effective_areas::areas_bytes(&tile.areas)?;
            for (k, v) in &g.areas {
                tile.areas
                    .entry(k.clone())
                    .or_default()
                    .extend(v.iter().cloned());
            }
            if name == "libensky-zamek"
                && let Some(r) = tile
                    .buildings
                    .iter()
                    .find(|b| b.id == "relation/966307")
                    .and_then(|b| b.rings.get(1))
            {
                tile.areas
                    .entry("square_setts".into())
                    .or_default()
                    .push(vec![r.clone()]);
            }
            added += crate::sound_surface::effective_areas::areas_bytes(&tile.areas)?
                .saturating_sub(before);
        }
        Ok(added)
    }
    pub(crate) fn plant(
        &self,
        bounds: [f64; 4],
        trees: &mut Vec<Vec<f64>>,
        shrubs: &mut Vec<[f64; 2]>,
    ) {
        for &(name, g) in &self.0 {
            let [w, s, e, n] = bounds;
            if name != "rangherka" {
                let bed = &g.areas["no_trees"][0];
                let pit = g.areas["no_trees"].get(1).map(|p| {
                    let [a, b] = [p[0][0], p[0][2]];
                    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5]
                });
                trees.retain(|t| match t.as_slice() {
                    [x, y, ..] => {
                        !in_polygon(bed, *x, *y)
                            && pit.is_none_or(|[u, v]| (x - u).hypot(y - v) > 1.)
                    }
                    _ => true,
                });
                shrubs.retain(|&[x, y]| !in_polygon(bed, x, y));
            }
            trees.extend(
                g.trees
                    .iter()
                    .filter(|t| {
                        name != "libensky-zamek" || (t[0] >= w && t[0] < e && t[1] >= s && t[1] < n)
                    })
                    .cloned(),
            );
            shrubs.extend_from_slice(&g.shrubs);
        }
    }
}

impl crate::landmarks::Outcome {
    pub(crate) fn site_grades(&self, index: &crate::MapIndex, sources: Option<&crate::tile_sources::TileSources>, tile: &crate::TileMetadata) -> anyhow::Result<Vec<crate::road_surfaces::Patch>> {
        if !MODELS.matches(index) {
            return Ok(Vec::new());
        }
        let mut patches = Vec::new();
        // Ground workers use the authored site grades even on a collision
        // page before its visual model or the adjacent donor is resident.
        if let Some(sources) = sources.filter(|s| s.known()) {
            let id = crate::streaming::TileId(tile.i, tile.j);
            for site in sources.landmark_entries(id)?.filter(|s| s.placed && s.applies(tile)) {
                if let Some(m) = model(&site.name) {
                    patches.extend(m.grades.iter().cloned());
                }
            }
        } else {
            for s in self.sites() {
                if let Some(m) = model(&s.model.name) {
                    patches.extend(m.grades.iter().cloned());
                }
            }
        }
        patches.sort_by_key(|p| !p.lower_only.unwrap_or(false));
        Ok(patches)
    }
    pub(crate) fn garden_seed(&self, index: &crate::MapIndex) -> Option<[f64; 2]> {
        if !MODELS.matches(index) {
            return None;
        }
        self.sites().find_map(|s| model(&s.model.name)?.seed)
    }
    pub(crate) fn replaces_wall(&self, kind: &str, a: [f64; 2], b: [f64; 2]) -> bool {
        match kind {
            "wall" => self
                .sites()
                .any(|s| s.model.floor.as_ref().is_some_and(|f| f.replaces(a, b))),
            "city_wall" => self.sites().any(|s| {
                model(&s.model.name).is_some_and(|m| {
                    m.city_wall.windows(2).any(|line| {
                        [a, b].iter().all(|p| {
                            sop_core::network::seg_dist(p[0], p[1], line[0], line[1]) < 0.12
                        })
                    })
                })
            }),
            _ => false,
        }
    }
}
