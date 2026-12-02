//! Source treeInstances' complete 1px/m land/young-wood paint recipes.
//! Effective worker inputs remain caller-owned; this is not live world readiness.
use crate::{
    bounded::Polygon,
    canvas_lines::{self, Cap, Draw, Image, Limits, Paint},
    raster::Geo,
    tree_instances::{self, Raster, Young},
};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{collections::BTreeMap, mem::size_of};

const MAX_BYTES: usize = 128 * 1024 * 1024;
const MAX_WORK: u64 = 100_000_000;
// Exact vegetation.ts order. PITCH_KINDS order is deliberately expanded here.
const AREAS: &[(&str, u8)] = &[
    ("field", 40),
    ("dtm_yard", 5),
    ("dtm_green", 120),
    ("dtm_garden", 90),
    ("dtm_wood", 200),
    ("dtm_pitch", 0),
    ("cover_grass", 90),
    ("garden", 90),
    ("lawn", 90),
    ("park", 120),
    ("meadow", 120),
    ("verge", 140),
    ("ipr_lawn", 150),
    ("ipr_meadow", 150),
    ("ipr_bed", 150),
    ("ipr_shrubs", 170),
    ("ipr_grove", 180),
    ("orchard", 60),
    ("wood", 200),
    ("wood_clearing", 100),
    ("worn", 0),
    ("square", 0),
    ("square_setts", 0),
    ("square_asphalt", 0),
    ("square_loose", 0),
    ("pitch", 0),
    ("pitch_site", 0),
    ("pitch_tartan", 0),
    ("pitch_sand", 0),
    ("pitch_play", 0),
    ("pitch_clay", 0),
    ("pitch_grey", 0),
    ("pitch_blue", 0),
    ("pitch_green", 0),
    ("pitch_red", 0),
    ("pitch_turf", 0),
    ("parking", 0),
    ("no_trees", 0),
    ("water", 0),
    ("pool", 0),
    ("bridge", 0),
];
#[derive(Deserialize)]
pub struct Building {
    pub rings: Polygon,
}
#[derive(Deserialize)]
pub struct Wall {
    pub pts: Vec<[f64; 2]>,
}
#[derive(Deserialize)]
pub struct Input {
    pub size: [f64; 2],
    pub origin: [f64; 2],
    pub areas: BTreeMap<String, Vec<Polygon>>,
    /// Actual Object.keys(source roads) order, including every road group.
    /// Sorting/reconstructing these groups is not an admitted producer.
    pub roads: Vec<(String, Vec<Polygon>)>,
    pub buildings: Vec<Building>,
    pub walls: Vec<Wall>,
}
pub struct Prepared {
    geo: Geo,
    pub land: Image,
    pub young: Option<Image>,
    /// Includes bounded input validation and both Canvas operations.
    pub work: u64,
}
impl Prepared {
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.land.red.capacity()
            + self.young.as_ref().map_or(0, |v| v.red.capacity())
    }
    pub fn raster(&self) -> Result<Raster<'_>, tree_instances::Error> {
        Raster::new(
            self.geo,
            &self.land.red,
            self.young
                .as_ref()
                .map_or(Young::Absent, |v| Young::Cells(&v.red)),
            tree_instances::Limits::default(),
        )
    }
}
struct Count {
    polygons: usize,
    rings: usize,
    points: usize,
    work: u64,
}
impl Count {
    fn ring(&mut self, ring: &[[f64; 2]], geo: Geo) -> Result<()> {
        self.rings = self
            .rings
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("tree ring overflow"))?;
        self.points = self
            .points
            .checked_add(ring.len())
            .ok_or_else(|| anyhow::anyhow!("tree point overflow"))?;
        ensure!(
            self.rings <= 16384 && self.points <= 131072,
            "tree land geometry budget"
        );
        self.work += 1 + ring.len() as u64;
        for &[x, y] in ring {
            ensure!(
                [x, y].into_iter().all(|v| v.is_finite() && v.abs() <= 1e6),
                "invalid tree land coordinate"
            );
            ensure!(
                px(geo, [x, y])
                    .into_iter()
                    .all(|v| v.is_finite() && v.abs() <= 8182.),
                "tree land device coordinate budget"
            );
        }
        Ok(())
    }
    fn polys(&mut self, polys: &[Polygon], geo: Geo) -> Result<()> {
        self.polygons = self
            .polygons
            .checked_add(polys.len())
            .ok_or_else(|| anyhow::anyhow!("tree polygon overflow"))?;
        ensure!(self.polygons <= 4096, "tree land polygon budget");
        self.work += polys.len() as u64;
        for poly in polys {
            for ring in poly {
                self.ring(ring, geo)?;
            }
        }
        Ok(())
    }
}
fn px(geo: Geo, [x, y]: [f64; 2]) -> [f64; 2] {
    // Exactly res=1; do not divide a previously rounded res=2 transform.
    [x + geo.origin[0], geo.size[1] - (y + geo.origin[1])]
}
fn ring(r: &[[f64; 2]], geo: Geo) -> canvas_lines::Ring {
    r.iter().map(|p| px(geo, *p).map(|v| v as f32)).collect()
}
fn polys(p: &[Polygon], geo: Geo) -> Vec<canvas_lines::Polygon> {
    p.iter()
        .map(|p| p.iter().map(|r| ring(r, geo)).collect())
        .collect()
}
fn poly_bytes(polys: &Vec<canvas_lines::Polygon>) -> usize {
    polys.capacity() * size_of::<canvas_lines::Polygon>()
        + polys
            .iter()
            .map(|p| {
                p.capacity() * size_of::<canvas_lines::Ring>()
                    + p.iter()
                        .map(|r| r.capacity() * size_of::<canvas_lines::Point>())
                        .sum::<usize>()
            })
            .sum::<usize>()
}
/// Fresh transactional outputs. No polygon, wall, young cell or AA red label is
/// dropped/thresholded to meet a cap. Source OPEN=2 covers the whole Canvas.
pub fn prepare(input: &Input) -> Result<Prepared> {
    prepare_limited(input, MAX_BYTES, MAX_WORK)
}
/// Same source paint recipe within the caller's actual admitted worker envelope.
pub fn prepare_limited(input: &Input, max_bytes:usize, max_work:u64) -> Result<Prepared> {
    ensure!(max_bytes<=MAX_BYTES && max_work<=MAX_WORK, "tree land caller limit");
    let geo = Geo {
        size: input.size,
        origin: input.origin,
    };
    ensure!(geo.valid(), "invalid tree land geo");
    ensure!(
        input.areas.len() <= 128 && input.roads.len() <= 128 && input.walls.len() <= 16384,
        "tree land collection budget"
    );
    let [width, height] = geo.size.map(|v| v.ceil() as usize);
    let mut count = Count {
        polygons: 0,
        rings: 0,
        points: 0,
        work: 0,
    };
    // Complete source inputs are checked before any Float32 geometry copy.
    for &(kind, _) in AREAS {
        if let Some(p) = input.areas.get(kind) {
            count.polys(p, geo)?;
        }
    }
    for (_, p) in &input.roads {
        count.polys(p, geo)?;
    }
    for b in &input.buildings {
        count.polys(std::slice::from_ref(&b.rings), geo)?;
    }
    for w in &input.walls {
        count.ring(&w.pts, geo)?;
    }
    let young = input.areas.get("young_wood").filter(|p| !p.is_empty());
    if let Some(p) = young {
        count.polys(p, geo)?;
    }
    // Bound allocation before copying; actual capacities are charged below too.
    ensure!(
        count.work <= max_work
            && count.points * 32 + count.rings * 96 + count.polygons * 48 < max_bytes,
        "tree land staging budget"
    );
    let background = vec![vec![vec![
        [0., 0.],
        [width as f32, 0.],
        [width as f32, height as f32],
        [0., height as f32],
    ]]];
    let layers = AREAS
        .iter()
        .filter_map(|&(kind, red)| input.areas.get(kind).map(|p| (polys(p, geo), red)))
        .chain(input.roads.iter().map(|(_, p)| (polys(p, geo), 0)))
        .collect::<Vec<_>>();
    let buildings = input
        .buildings
        .iter()
        .map(|b| b.rings.iter().map(|r| ring(r, geo)).collect())
        .collect::<Vec<canvas_lines::Polygon>>();
    let outlines = buildings.iter().flatten().cloned().collect::<Vec<_>>();
    let walls = input
        .walls
        .iter()
        .map(|w| ring(&w.pts, geo))
        .collect::<Vec<_>>();
    let mut draws = Vec::with_capacity(layers.len() + 4);
    draws.push(Draw::Fill {
        polygons: &background,
        paint: Paint::Red(2),
    });
    for (p, red) in &layers {
        draws.push(Draw::Fill {
            polygons: p,
            paint: Paint::Red(*red),
        });
    }
    draws.push(Draw::Fill {
        polygons: &buildings,
        paint: Paint::Black,
    });
    draws.push(Draw::ClosedStroke {
        rings: &outlines,
        width: 2.,
        paint: Paint::Black,
    });
    draws.push(Draw::Stroke {
        lines: &walls,
        width: 2.,
        cap: Cap::Butt,
        paint: Paint::Red(1),
    });
    let staging = poly_bytes(&background)
        + poly_bytes(&buildings)
        + layers.capacity() * size_of::<(Vec<canvas_lines::Polygon>, u8)>()
        + layers.iter().map(|(p, _)| poly_bytes(p)).sum::<usize>()
        + (outlines.capacity() + walls.capacity()) * size_of::<canvas_lines::Ring>()
        + outlines
            .iter()
            .chain(&walls)
            .map(|r| r.capacity() * size_of::<canvas_lines::Point>())
            .sum::<usize>()
        + draws.capacity() * size_of::<Draw<'_>>()
        + size_of::<Prepared>();
    let mut limits = Limits {
        scratch_bytes: MAX_BYTES
            .checked_sub(staging)
            .ok_or_else(|| anyhow::anyhow!("tree land scratch budget"))?,
        work: max_work - count.work,
        ..Limits::default()
    };
    let land = canvas_lines::render_opaque(width, height, &draws, limits)?;
    let mut work = count.work + land.work;
    // Release staging before preparing young; land remains charged throughout.
    drop(draws);
    drop(layers);
    drop(buildings);
    drop(outlines);
    drop(walls);
    drop(background);
    let young = if let Some(p) = young {
        let p = polys(p, geo);
        limits.scratch_bytes = MAX_BYTES
            .checked_sub(poly_bytes(&p) + land.red.capacity() + size_of::<Prepared>())
            .ok_or_else(|| anyhow::anyhow!("tree young scratch budget"))?;
        limits.work = max_work - work;
        let image = canvas_lines::render_opaque(
            width,
            height,
            &[Draw::Fill {
                polygons: &p,
                paint: Paint::Red(255),
            }],
            limits,
        )?;
        work += image.work;
        Some(image)
    } else {
        None
    };
    let prepared = Prepared {
        geo,
        land,
        young,
        work,
    };
    ensure!(
        prepared.retained_bytes() <= max_bytes,
        "tree land retained budget"
    );
    Ok(prepared)
}
