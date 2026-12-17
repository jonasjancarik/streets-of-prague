//! Immutable e0af0444 placement tables. Geometry and texture bytes still
//! travel through the ordinary per-tile asset worker and residency receipts.
use serde::Deserialize;
use std::sync::LazyLock;
pub(crate) const DATA: &[u8] = include_bytes!("../../../assets/landmark-sites-e0af0444.json");
#[derive(Deserialize)]
pub(crate) struct Model<'a> {
    pub name: &'a str,
    pub file: &'a str,
    pub origin: [f64; 2],
    pub axis: [f64; 2],
    pub elevation: f64,
    pub floor: bool,
    pub glass: Option<Glass>,
}
#[derive(Deserialize)]
struct Models<'a> {
    #[serde(borrow)]
    models: Vec<Model<'a>>,
}
static MODELS: LazyLock<Models<'static>> =
    LazyLock::new(|| serde_json::from_slice(DATA).expect("embedded Source landmark placements"));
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
