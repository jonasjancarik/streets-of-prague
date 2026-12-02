//! Actual Source standing placement and separately named NativeKnown occupancy.
//! No Source tileGrid/loose ownership, falling trees or rigid contacts are claimed.
use crate::{
    bounded::World,
    tree_instances::{self, Environment, Room},
    tree_land,
};
use anyhow::{Context, Result, ensure};
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor},
};
use std::{collections::BTreeMap, mem::size_of};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Request {
    #[default]
    Unrequested,
    Requested,
}
pub const PREPARATION_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_TREES: usize = 16384;
pub const MAX_CELLS: usize = 262144;
pub const MAX_WORK: u64 = 100_000_000;
#[derive(Deserialize)]
struct Source {
    #[serde(rename = "box")]
    bounds: [f64; 4],
    #[serde(default)]
    trees: Vec<Vec<f64>>,
    #[serde(default)]
    shrubs: Vec<[f64; 2]>,
    canopy: Option<tree_instances::Canopy>,
    areas: BTreeMap<String, Vec<crate::bounded::Polygon>>,
    roads: OrderedRoads,
    buildings: Vec<Building>,
    solid: Option<Vec<crate::bounded::Polygon>>,
    #[serde(default)]
    patches: BTreeMap<String, Vec<crate::bounded::Polygon>>,
    #[serde(default)]
    plots: Vec<serde::de::IgnoredAny>,
    walls: Vec<tree_land::Wall>,
}
#[derive(Deserialize)]
struct Building {
    rings: crate::bounded::Polygon,
    #[serde(default)]
    minh: f64,
    #[serde(default, rename = "noIpr")]
    no_ipr: bool,
}
struct OrderedRoads(Vec<(String, Vec<crate::bounded::Polygon>)>);
impl<'de> Deserialize<'de> for OrderedRoads {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Ordered;
        impl<'de> Visitor<'de> for Ordered {
            type Value = OrderedRoads;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("actual ordered Source road object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut out = Vec::new();
                while let Some(v) = map.next_entry()? {
                    if out.len() >= 128 {
                        return Err(serde::de::Error::custom("tree road groups"));
                    }
                    out.push(v);
                }
                Ok(OrderedRoads(out))
            }
        }
        d.deserialize_map(Ordered)
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Stats {
    pub mapped_trees: usize,
    pub explicit_shrubs: usize,
    pub count: usize,
    pub broadleaf: usize,
    pub big: usize,
    pub shrubs: usize,
    pub conifers: usize,
    pub work: u64,
    pub cpu_bytes: usize,
    pub occupancy_cells: usize,
    pub preparation_cap: usize,
}
pub struct Prepared {
    pub instances: tree_instances::Instances,
    pub occupancy: NativeKnownTrunks,
    pub stats: Stats,
}
impl Prepared {
    pub fn heap_bytes(&self) -> usize {
        self.instances.retained_bytes() + self.occupancy.retained_bytes()
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.heap_bytes()
    }
}
/// Sorted real source-stamp cells only; neither an empty base raster nor unique
/// Source Trunk identities are manufactured. Queries allocate nothing.
pub struct NativeKnownTrunks {
    geo: crate::raster::Geo,
    width: usize,
    height: usize,
    cells: Vec<u32>,
}
impl NativeKnownTrunks {
    pub fn blocked(&self, x: f64, y: f64) -> bool {
        self.geo
            .index(self.width, self.height, x, y)
            .is_some_and(|i| self.cells.binary_search(&(i as u32)).is_ok())
    }
    pub fn retained_bytes(&self) -> usize {
        self.cells.capacity() * size_of::<u32>()
    }
    fn prepare(geo: crate::raster::Geo, m: &[[f32; 16]]) -> Result<Self> {
        let [width, height] = geo.dimensions();
        ensure!(
            width * height <= 16 * 1024 * 1024,
            "tree occupancy raster bound"
        );
        let mut cells = Vec::new();
        let mut work = 0;
        for e in m {
            let rad = 0.35
                + 0.06
                    * crate::source_math::hypot3([
                        f64::from(e[0]),
                        f64::from(e[1]),
                        f64::from(e[2]),
                    ]);
            let r = (rad * 2.).ceil() as i64;
            ensure!(r <= 64, "tree occupancy radius");
            let col = ((f64::from(e[12]) + geo.origin[0]) * 2.).floor() as i64;
            let row = ((geo.size[1] - (-f64::from(e[14]) + geo.origin[1])) * 2.).floor() as i64;
            for j in -r..=r {
                for k in -r..=r {
                    work += 1;
                    ensure!(work <= 2_000_000, "tree occupancy work");
                    if crate::source_math::hypot2(j as f64, k as f64) > rad * 2. {
                        continue;
                    }
                    let (u, v) = (col + k, row + j);
                    if u < 0 || v < 0 || u >= width as i64 || v >= height as i64 {
                        continue;
                    }
                    ensure!(cells.len() < MAX_CELLS, "tree occupancy capacity");
                    if cells.len() == cells.capacity() {
                        let n = (cells.capacity().max(64) * 2).min(MAX_CELLS);
                        cells.try_reserve_exact(n - cells.len())?;
                    }
                    cells.push((v as usize * width + u as usize) as u32);
                }
            }
        }
        cells.sort_unstable();
        cells.dedup();
        Ok(Self {
            geo,
            width,
            height,
            cells,
        })
    }
}
struct Ground<'a>(&'a World);
impl Environment for Ground<'_> {
    fn height(&mut self, x: f64, y: f64) -> Result<f64, tree_instances::Error> {
        let h = self.0.ground(x, y);
        if h.is_finite() {
            Ok(h)
        } else {
            Err(tree_instances::Error::Height)
        }
    }
    fn room(&mut self, x: f64, y: f64) -> Result<Room, tree_instances::Error> {
        self.0.standing_tree_room(x, y)
    }
}
pub fn prepare(world: &World, raw: &[u8], bytes: usize) -> Result<Prepared> {
    ensure!(
        bytes <= PREPARATION_BYTES && raw.len() <= 16 * 1024 * 1024,
        "standing source preparation budget"
    );
    let source_bytes = raw
        .len()
        .checked_mul(12)
        .and_then(|n| n.checked_add(65536))
        .context("standing source bound")?;
    let available = bytes
        .checked_sub(source_bytes + MAX_CELLS * 4)
        .context("standing source ownership budget")?;
    let d: Source = serde_json::from_slice(raw).context("standing Source metadata")?;
    ensure!(
        d.bounds == world.bounds && d.trees.len() <= MAX_TREES && d.shrubs.len() <= MAX_TREES,
        "standing source/world identity"
    );
    let geo = crate::raster::Geo {
        size: [d.bounds[2] - d.bounds[0], d.bounds[3] - d.bounds[1]],
        origin: [-d.bounds[0], -d.bounds[1]],
    };
    ensure!(
        d.plots.is_empty(),
        "standing Source plot/patio producer unavailable"
    );
    let mut areas = d.areas;
    if let Some(p) = d.patches.get("paving") {
        areas
            .entry("square".into())
            .or_default()
            .extend(p.iter().cloned());
    }
    if let Some(p) = d.patches.get("bed") {
        areas
            .entry("worn".into())
            .or_default()
            .extend(p.iter().cloned());
    }
    if let Some(p) = d.patches.get("pool") {
        areas.insert("pool".into(), p.clone());
    }
    let solid = d.solid.filter(|_| world.tiles[0].metadata.ipr.is_some());
    let mut buildings = d
        .buildings
        .into_iter()
        .filter(|b| b.minh < 3. && (solid.is_none() || b.no_ipr))
        .map(|b| tree_land::Building { rings: b.rings })
        .collect::<Vec<_>>();
    if let Some(solid) = solid {
        buildings.extend(solid.into_iter().map(|rings| tree_land::Building { rings }));
    }
    let input = tree_land::Input {
        size: geo.size,
        origin: geo.origin,
        areas,
        roads: d.roads.0,
        buildings,
        walls: d.walls,
    };
    // Conservative owned source estimate is admitted before Canvas preparation;
    // all actual source vectors remain live through placement and are included.

    let land = tree_land::prepare_limited(&input, available, MAX_WORK)?;
    let canopy = d
        .canopy
        .as_ref()
        .map(|c| {
            tree_instances::DecodedCanopy::decode(
                geo,
                c,
                tree_instances::Limits {
                    bytes: available,
                    ..Default::default()
                },
            )
        })
        .transpose()?;
    let raster = land.raster()?;
    let prior = land.work
        + canopy
            .as_ref()
            .map_or(0, tree_instances::DecodedCanopy::work);
    let instances = tree_instances::prepare(
        tree_instances::Input {
            raster: &raster,
            trees: &d.trees,
            shrubs: &d.shrubs,
            canopy: canopy.as_ref(),
        },
        &mut Ground(world),
        tree_instances::Limits {
            trees: MAX_TREES,
            bytes: available,
            work: MAX_WORK.checked_sub(prior).context("standing work")?,
            ..Default::default()
        },
    )?;
    let occupancy = NativeKnownTrunks::prepare(geo, &instances.matrices)?;
    let count = instances.count();
    let mut result = Prepared {
        stats: Stats {
            mapped_trees: d.trees.len(),
            explicit_shrubs: d.shrubs.len(),
            count,
            broadleaf: count - instances.big - instances.shrubs - instances.conifers,
            big: instances.big,
            shrubs: instances.shrubs,
            conifers: instances.conifers,
            work: prior + instances.work,
            cpu_bytes: 0,
            occupancy_cells: occupancy.cells.len(),
            preparation_cap: bytes,
        },
        instances,
        occupancy,
    };
    result.stats.cpu_bytes = result.retained_bytes();
    ensure!(
        result.retained_bytes() <= 2 * 1024 * 1024,
        "standing retained tile bound"
    );
    Ok(result)
}
