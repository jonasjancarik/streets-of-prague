//! Actual Source standing placement and separately named NativeKnown occupancy.
//! Source breakable-tree pose/occupancy is scoped to this actual prepared map/tile owner.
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
use std::{
    collections::BTreeMap,
    mem::size_of,
    sync::atomic::{AtomicU16, AtomicU32, AtomicU64, Ordering},
};
#[cfg(test)]
mod tests;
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
pub(crate) struct OrderedRoads(pub(crate) Vec<(String, Vec<crate::bounded::Polygon>)>);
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
// Each band occupies 128 rows of 64 wrapping 16 x 8 m cells.
// Leave one metre beyond the certified envelope for query padding.
pub const CONTACT_RADII: [f64; 2] = [6., 16.];
pub const CONTACT_GRID_ROWS: usize = 128;
const ROWS: usize = CONTACT_RADII.len() * CONTACT_GRID_ROWS;
pub type ContactWindows = [u64; ROWS];
pub type ContactMask = [u64; MAX_TREES.div_ceil(64)];
const END: u16 = u16::MAX;
const _: () = assert!(MAX_TREES <= END as usize && ROWS * 64 < END as usize);

// For each occupied row keep only its nonempty columns' list heads.
// The final row is unconditional for trees with no certified envelope.
struct ContactRow {
    columns: u64,
    key: u16,
    base: u16,
}

fn contact_cell(m: &[f32; 16], outline: Option<&[f32; 8]>) -> Option<u16> {
    let outline = outline?;
    if !m.iter().chain(outline).all(|v| v.is_finite())
        || m[5] <= 0. || [m[1], m[4], m[6], m[9]].iter().any(|&v| v != 0.)
    {
        return None;
    }
    let wide = outline.iter().fold(1_f64, |a, v| a.max(f64::from(*v).abs()));
    let span = |i: usize| f64::from(m[i]).abs() + f64::from(m[i + 8]).abs();
    // The maximum row sum also bounds each column length by twice that
    // sum. Thus the Source circle, break reach and 0.086 stem fit too.
    let span = span(0).max(span(2));
    let radius = (wide * span + 0.1).max(0.75 + 0.12 * span);
    let band = CONTACT_RADII.iter().position(|&r| radius <= r - 1.)? as u16;
    let x = (m[12] / 16.).floor() as i64;
    let z = (m[14] / 8.).floor() as i64;
    Some(((band * 128 + (z as u16 & 127)) << 6) | (x as u16 & 63))
}

fn slope(world: &World, x: f64, y: f64) -> u32 {
    let rise = |a: [f64; 2], b: [f64; 2]| {
        let d = world.ground(a[0], a[1]) - world.ground(b[0], b[1]);
        // More than that is a wall or a step beside the tree.
        if d.is_finite() && d.abs() < 1. { (d * 32767.) as i16 } else { 0 }
    };
    let [along, across] = [rise([x + 0.5, y], [x - 0.5, y]), rise([x, y - 0.5], [x, y + 0.5])];
    u32::from(along as u16) | u32::from(across as u16) << 16
}
struct Fall {
    next_contact: u16,
    direction: AtomicU64,
    angle: AtomicU64,
    ground: AtomicU64,
    base_height: AtomicU32,
    slope: u32,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Breakable {
    pub tough: f64,
    pub give: f64,
    pub reach: f64,
    pub flat: bool,
}
pub struct Prepared {
    pub post_bounds: crate::parking_inputs::producer::PostBounds,
    pub instances: tree_instances::Instances,
    pub occupancy: NativeKnownTrunks,
    pub stats: Stats,
    falls: Vec<Fall>,
    contact_rows: Vec<ContactRow>,
    heads: Vec<u16>,
    revision: AtomicU64,
    occupancy_revision: AtomicU64,
    recipe: [u8; 32],
}
fn same_placement(a: &[f32; 16], b: &[f32; 16]) -> bool {
    a.iter().zip(b).enumerate().all(|(i, (a, b))| i == 13 || a == b)
}

impl Prepared {
    pub(crate) const PRISTINE_PARKING_BYTES:usize=MAX_CELLS*(3*size_of::<u32>()+size_of::<AtomicU16>())+size_of::<NativeKnownTrunks>();
    pub(crate) fn pristine_parking_occupancy(&self,available:usize)->Result<NativeKnownTrunks>{
        ensure!(available>=Self::PRISTINE_PARKING_BYTES,"parking prepaid pristine trunk reconstruction");
        let occupancy=NativeKnownTrunks::prepare(self.occupancy.geo,&self.instances.matrices)?;
        ensure!(occupancy.retained_bytes()+size_of::<NativeKnownTrunks>()<=available,"parking pristine trunk allocation");
        Ok(occupancy)
    }
    /// Immutable Source identity remains separate from the current visual pose.
    pub fn runtime_bytes(&self) -> usize {
        self.falls.capacity() * size_of::<Fall>()
            + self.occupancy.remaining.capacity() * size_of::<AtomicU16>()
            + size_of::<Vec<Fall>>()
            + 2 * size_of::<AtomicU64>()
            + size_of::<Vec<AtomicU16>>()
    }
    /// Grid consumers depend on released trunks, independent of crown animation.
    pub fn occupancy_revision(&self) -> u64 {
        self.occupancy_revision.load(Ordering::Acquire)
    }
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }
    pub fn breakable_broadleaf(&self, i: usize) -> Option<Breakable> {
        if self.source_kind(i)? != 0 {return None;}
        self.breakable(i)
    }
    /// Actual Source order: ordinary broadleaf, big broadleaf, shrubs, conifers.
    pub fn source_kind(&self, i: usize) -> Option<u8> {
        let t = &self.instances;
        let broad = t.count().checked_sub(t.big + t.shrubs + t.conifers)?;
        (i < t.count()).then_some(if i < broad {0} else if i < broad+t.big {3} else if i < t.count()-t.conifers {1} else {2})
    }
    /// tileWorker.ts SNAP, including small shrubs under decks.
    pub fn breakable(&self, i: usize) -> Option<Breakable> {
        let t = &self.instances;
        let m = t.matrices.get(i)?;
        let crown = crate::source_math::hypot3([f64::from(m[0]), f64::from(m[1]), f64::from(m[2])]);
        if !crown.is_finite() || crown < 0.01 || (crown < 0.5 && self.source_kind(i)? != 1) {return None;}
        let (tough,give,flat)=match self.source_kind(i)? {
            0 if crown<=3.2 => if crown<2.2 {(5.5,0.25,false)} else {(9.,0.45,false)},
            1 => (2.5,0.15,true),
            2 if crown<=2. => (6.,0.3,false),
            _ => return None,
        };
        Some(Breakable {
            tough,
            give,
            reach: 0.35 + 0.06 * crown + 0.4,
            flat,
        })
    }
    pub fn unit_wood_contact_cell(&self, i: usize) -> Option<u16> {
        contact_cell(self.instances.matrices.get(i)?, self.instances.outlines.get(i))
    }
    /// Gather a conservative superset, then emit the original Source order.
    /// The caller still checks current fall state and exact swept contacts.
    pub fn contact_candidates<'a>(
        &self, cover: Option<&ContactWindows>, scratch: &'a mut ContactMask,
        work: &mut usize, limit: usize,
    ) -> Option<impl Iterator<Item = usize> + use<'a>> {
        let count = self.falls.len();
        let words = &mut scratch[..count.div_ceil(64)];
        *work += 2 * words.len();
        if *work > limit { return None; }
        if let Some(cover) = cover {
            words.fill(0);
            for row in &self.contact_rows {
                *work += 2;
                if *work > limit { return None; }
                let mut hits = row.columns & cover.get(usize::from(row.key)).copied().unwrap_or(!0);
                while hits != 0 {
                    *work += 3;
                    if *work > limit { return None; }
                    let below = (1_u64 << hits.trailing_zeros()) - 1;
                    let offset = (row.columns & below).count_ones() as usize;
                    let mut at = self.heads[usize::from(row.base) + offset];
                    while at != END {
                        *work += 3;
                        if *work > limit { return None; }
                        let i = usize::from(at);
                        words[i / 64] |= 1_u64 << (i % 64);
                        at = self.falls[i].next_contact;
                    }
                    hits &= hits - 1;
                }
            }
        } else {
            words.fill(!0);
            if count % 64 != 0 { words[count / 64] = (1_u64 << (count % 64)) - 1; }
        }
        Some(words.iter().enumerate().flat_map(|(word, &bits)| {
            let mut bits = bits;
            std::iter::from_fn(move || {
                if bits == 0 { return None; }
                let bit = bits.trailing_zeros();
                bits &= bits - 1;
                Some(64 * word + bit as usize)
            })
        }))
    }
    pub fn down(&self, i: usize) -> bool {
        self.falls
            .get(i)
            .is_some_and(|f| f64::from_bits(f.direction.load(Ordering::Acquire)).is_finite())
    }
    /// How the ground lies at the foot, for `unpack2x16snorm`: its rise a metre along the
    /// drawn x and z, 0 for a felled tree.
    pub fn slope(&self, i: usize) -> u32 {
        if self.down(i) { 0 } else { self.falls.get(i).map_or(0, |f| f.slope) }
    }
    pub fn ground(&self, i: usize) -> Option<f64> {
        self.falls
            .get(i)
            .map(|f| f64::from_bits(f.ground.load(Ordering::Acquire)))
    }
    /// One actual tree contributes once to every Source stamp cell. Removing
    /// that contribution cannot erase a second trunk or the World's base255.
    pub fn snap_broadleaf(&self, i: usize, direction: f64) -> bool {
        self.breakable_broadleaf(i).is_some() && self.snap(i,direction)
    }
    pub fn snap(&self, i: usize, direction: f64) -> bool {
        if !direction.is_finite() || self.breakable(i).is_none() {
            return false;
        }
        let Some(f) = self.falls.get(i) else {
            return false;
        };
        if f.direction
            .compare_exchange(
                f64::NAN.to_bits(),
                direction.to_bits(),
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_err()
        {
            return false;
        }
        self.occupancy.release(&self.instances.matrices[i]);
        self.occupancy_revision.fetch_add(1, Ordering::Release);
        self.revision.fetch_add(1, Ordering::Release);
        true
    }
    pub fn set_fall_angle(&self, i: usize, angle: f64) -> bool {
        if !self.down(i)
            || !angle.is_finite()
            || !(0. ..=std::f64::consts::FRAC_PI_2 - 0.06).contains(&angle)
        {
            return false;
        }
        let bits = angle.to_bits();
        if self.falls[i].angle.swap(bits, Ordering::AcqRel) != bits {
            self.revision.fetch_add(1, Ordering::Release);
        }
        true
    }
    pub fn matrix(&self, i: usize) -> Option<[f32; 16]> {
        let original = self.rest_matrix(i)?;
        let f = self.falls.get(i)?;
        let direction = f64::from_bits(f.direction.load(Ordering::Acquire));
        if !direction.is_finite() {
            return Some(original);
        }
        let angle = f64::from_bits(f.angle.load(Ordering::Acquire));
        let pivot = glam::DVec3::new(
            f64::from(original[12]),
            f64::from_bits(f.ground.load(Ordering::Acquire)),
            f64::from(original[14]),
        );
        let deform = if self.breakable(i).is_some_and(|r|r.flat) {
            let k=angle/(std::f64::consts::FRAC_PI_2-0.06);
            glam::DMat4::from_scale(glam::DVec3::new(1.+0.2*k,1.-0.75*k,1.+0.2*k))
        } else {
            let axis = glam::DVec3::new(-direction.sin(), 0., -direction.cos());
            glam::DMat4::from_axis_angle(axis,angle)
        };
        let turn = glam::DMat4::from_translation(pivot)
            * deform
            * glam::DMat4::from_translation(-pivot);
        Some(
            (turn * glam::DMat4::from_cols_array(&original.map(f64::from)))
                .to_cols_array()
                .map(|v| v as f32),
        )
    }
    /// A snapped tree retains the exact base height at its real snap. Ordinary
    /// standing roots may refine with Source ground when coarse pages upgrade.
    pub fn rest_matrix(&self, i: usize) -> Option<[f32; 16]> {
        let mut matrix = *self.instances.matrices.get(i)?;
        if self.down(i) {
            matrix[13] = f32::from_bits(self.falls[i].base_height.load(Ordering::Acquire));
        }
        Some(matrix)
    }
    /// Synchronous same-source replacement, before any Scene/cache/GPU publish.
    /// The immutable placement recipe and all non-height geometry must match.
    /// Source kerbs refine ground elevation on a captured page; they do not
    /// change a tree's identity or authorize remapping a fall to another tree.
    pub fn runtime_compatible(&self, old: &Self) -> bool {
        self.recipe == old.recipe
            && self.instances.big == old.instances.big
            && self.instances.shrubs == old.instances.shrubs
            && self.instances.conifers == old.instances.conifers
            && self.instances.matrices.len() == old.instances.matrices.len()
            && self
                .instances
                .matrices
                .iter()
                .zip(&old.instances.matrices)
                .all(|(a, b)| same_placement(a, b))
            && self.instances.yearly == old.instances.yearly
            && self.instances.outlines == old.instances.outlines
            && self.instances.colours == old.instances.colours
    }
    pub fn inherit_runtime(&self, old: &Self) -> Result<()> {
        if !self.runtime_compatible(old) {
            // Report the first changed slot even if an insertion also changed
            // the count. Keep the successful publication path allocation free.
            let (before, after) = (&old.instances, &self.instances);
            let first = before.matrices.iter().zip(&after.matrices)
                .position(|(a, b)| !same_placement(a, b))
                .unwrap_or(before.matrices.len().min(after.matrices.len()));
            let counts = |p: &tree_instances::Instances| (p.count(), p.big, p.shrubs, p.conifers);
            let root = |p: &tree_instances::Instances| p.matrices.get(first).map(|m| (m[12], -m[14]));
            anyhow::bail!(
                "changed standing Source identity (recipe_equal={}, counts {:?} -> {:?}, first placement {first} {:?} -> {:?}, yearly_equal={}, outlines_equal={}, colours_equal={})",
                self.recipe == old.recipe, counts(before), counts(after), root(before), root(after),
                before.yearly == after.yearly, before.outlines == after.outlines, before.colours == after.colours
            );
        }
        for (i, f) in old.falls.iter().enumerate() {
            if old.down(i) {
                self.falls[i]
                    .base_height
                    .store(f.base_height.load(Ordering::Acquire), Ordering::Release);
                self.falls[i]
                    .ground
                    .store(f.ground.load(Ordering::Acquire), Ordering::Release);
                let direction = f64::from_bits(f.direction.load(Ordering::Acquire));
                if !self.down(i) {
                    ensure!(self.snap(i, direction), "tree fall replacement");
                }
                ensure!(
                    self.set_fall_angle(i, f64::from_bits(f.angle.load(Ordering::Acquire))),
                    "tree fall pose replacement"
                );
            }
        }
        Ok(())
    }

    pub fn heap_bytes(&self) -> usize {
        self.instances.retained_bytes()
            + self.occupancy.retained_bytes()
            + self.falls.capacity() * size_of::<Fall>()
            + self.contact_rows.capacity() * size_of::<ContactRow>()
            + self.heads.capacity() * size_of::<u16>()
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
    remaining: Vec<AtomicU16>,
}
impl NativeKnownTrunks {
    pub fn contributions(&self, x: f64, y: f64) -> u16 {
        self.geo
            .index(self.width, self.height, x, y)
            .and_then(|i| self.cells.binary_search(&(i as u32)).ok())
            .map_or(0, |i| self.remaining[i].load(Ordering::Acquire))
    }

    pub fn blocked(&self, x: f64, y: f64) -> bool {
        self.geo
            .index(self.width, self.height, x, y)
            .is_some_and(|i| {
                self.cells
                    .binary_search(&(i as u32))
                    .is_ok_and(|at| self.remaining[at].load(Ordering::Acquire) > 0)
            })
    }
    pub fn retained_bytes(&self) -> usize {
        self.cells.capacity() * size_of::<u32>()
            + self.remaining.capacity() * size_of::<AtomicU16>()
    }
    fn release(&self, e: &[f32; 16]) {
        let rad = 0.35
            + 0.06
                * crate::source_math::hypot3([f64::from(e[0]), f64::from(e[1]), f64::from(e[2])]);
        let r = (rad * 2.).ceil() as i64;
        let col = ((f64::from(e[12]) + self.geo.origin[0]) * 2.).floor() as i64;
        let row =
            ((self.geo.size[1] - (-f64::from(e[14]) + self.geo.origin[1])) * 2.).floor() as i64;
        for j in -r..=r {
            for k in -r..=r {
                if crate::source_math::hypot2(j as f64, k as f64) > rad * 2. {
                    continue;
                }
                let (u, v) = (col + k, row + j);
                if u < 0 || v < 0 || u >= self.width as i64 || v >= self.height as i64 {
                    continue;
                }
                if let Ok(at) = self
                    .cells
                    .binary_search(&((v as usize * self.width + u as usize) as u32))
                {
                    let prior = self.remaining[at].fetch_sub(1, Ordering::AcqRel);
                    assert!(prior > 0, "one Source tree release");
                }
            }
        }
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
        let mut remaining = Vec::new();
        remaining.try_reserve_exact(
            usize::from(!cells.is_empty()) + cells.windows(2).filter(|v| v[0] != v[1]).count(),
        )?;
        let mut at = 0;
        while at < cells.len() {
            let cell = cells[at];
            let start = at;
            while at < cells.len() && cells[at] == cell {
                at += 1;
            }
            remaining.push(AtomicU16::new(u16::try_from(at - start)?));
        }
        cells.dedup();
        Ok(Self {
            geo,
            width,
            height,
            cells,
            remaining,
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
    let planting = world.landmarks.garden_plan(&world.index, None, &world.tiles[0].metadata)?;
    prepare_source(world, raw, bytes, None, &planting)
}
pub(crate) fn prepare_source(
    world: &World,
    raw: &[u8],
    bytes: usize,
    patches: Option<&crate::sound_surface::effective_areas::Receipt>,
    planting: &crate::landmark_sites::GardenPlan,
) -> Result<Prepared> {
    if let Some(receipt) = patches {
        receipt.check(world, raw)?;
    }
    ensure!(
        bytes <= PREPARATION_BYTES && raw.len() <= 16 * 1024 * 1024,
        "standing source preparation budget"
    );
    let source_bytes = raw
        .len()
        .checked_mul(12)
        .and_then(|n| n.checked_add(65536))
        .context("standing source bound")?;
    let source_bytes=crate::streaming::checked_bytes([source_bytes,if patches.is_some(){crate::sound_surface::effective_areas::areas_bytes(&world.tiles[0].metadata.areas)?}else{0}])?;
    // The existing16MiB phase now also escrows ALL source cell counters and
    // per-instance fall state before Canvas/placement or runtime allocation.
    // This is a staging bound; only real capacities enter cache retained bytes.
    let available = bytes
        .checked_sub(
            source_bytes
                + MAX_CELLS * (size_of::<u32>() + size_of::<AtomicU16>())
                + MAX_TREES * size_of::<Fall>()
                + (ROWS + 1) * (size_of::<u64>() + size_of::<ContactRow>())
                + (ROWS * 64 + 1 + MAX_TREES) * size_of::<u16>()
                + size_of::<Vec<ContactRow>>() + size_of::<Vec<u16>>()
                + size_of::<Vec<Fall>>()
                + size_of::<Vec<AtomicU16>>()
                + 2 * size_of::<AtomicU64>(),
        )
        .context("standing source ownership budget")?;
    let mut d: Source = serde_json::from_slice(raw).context("standing Source metadata")?;
    ensure!(
        d.bounds == world.bounds && d.trees.len() <= MAX_TREES && d.shrubs.len() <= MAX_TREES,
        "standing source/world identity"
    );
    // Nobody plants spruces in a pavement. What the city lists there as a conifer is a ginkgo,
    // which botany puts beside them (as along Nádražní at Anděl).
    let (ginkgos,sorting)=crate::furniture_placement::paved_conifers(&d.trees,&d.areas,&d.roads.0,Default::default())
        .map_err(|e|anyhow::anyhow!("standing trees in paving: {e}"))?;
    for i in ginkgos {d.trees[i][2]=tree_instances::GINKGO;}
    planting.plant(d.bounds, &mut d.trees, &mut d.shrubs);
    ensure!(d.trees.len()<=MAX_TREES && d.shrubs.len()<=MAX_TREES,"landmark planting credit");
    world.fit_trees(&mut d.trees)?;
    if crate::rokytka::active(&world.tiles[0].metadata){crate::rokytka::trim(&mut d.trees)}
    // vegetation.ts trims only merged, low, over-wide survey crowns.
    // Keep the measured height, outline and the mapped trunk unchanged.
    let mut trimming=sorting;
    for tree in &mut d.trees {
        let [x,y,k,top,radius,..]=tree.as_mut_slice() else {continue};
        if matches!(*k,1. | 2. | 3. | tree_instances::GINKGO) || *top>40. || *radius<=0. {continue;}
        let mut r=radius.clamp(1.5,9.);
        if r<=*top || r<=3. {continue;}
        for edge in &world.tiles[0].metadata.drive {
            if edge.tunnel {continue;}
            trimming+=edge.pts.len() as u64+1;
            ensure!(trimming<=MAX_WORK,"standing crown road work");
            for span in crate::roads::by_level(edge){
                if span.level.is_some_and(|l|l<0){continue;}
                for pair in span.pts.windows(2){
                    let Some((a,b,_))=crate::roads::clip_segment(pair[0],pair[1],d.bounds) else{continue};
                    let gap=sop_core::network::seg_dist(*x,*y,a,b)-edge.width.context("survey crown road width")?*0.5;
                    r=r.min(1.5f64.max(0.6 * *top).max(0.85*gap));
                }
            }
        }
        *radius=r;
    }
    let geo = crate::raster::Geo {
        size: [d.bounds[2] - d.bounds[0], d.bounds[3] - d.bounds[1]],
        origin: [-d.bounds[0], -d.bounds[1]],
    };
    let areas=if patches.is_some(){
        world.tiles[0].metadata.areas.clone()
    }else{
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
        areas
    };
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
    buildings.extend(world.planned_furniture.iter().filter(|p|p.kind==crate::furniture_placement::Kind::Newsstand)
        .map(|p|tree_land::Building{rings:crate::native_bins::sites::footprint(p)}));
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
    let prior = land.work + trimming
        + canopy
            .as_ref()
            .map_or(0, tree_instances::DecodedCanopy::work);
    let instances = tree_instances::prepare_mapped(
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
        Some(&input),world.tiles[0].metadata.rails.as_deref().unwrap_or_default(),
    )?;
    let occupancy = NativeKnownTrunks::prepare(geo, &instances.matrices)?;
    let count = instances.count();
    ensure!(
        instances.retained_bytes() + occupancy.retained_bytes() + count * size_of::<Fall>()
            <= 2 * 1024 * 1024,
        "standing fall retained tile bound"
    );
    let mut falls = Vec::new();
    falls.try_reserve_exact(count)?;
    let mut columns = [0_u64; ROWS + 1];
    let mut first = [END; ROWS * 64 + 1];
    let mut occupied = 0;
    let mut post_bounds = crate::parking_inputs::producer::PostBounds::empty();
    for (i, m) in instances.matrices.iter().enumerate() {
        post_bounds.include([m[12], -m[14]])?;
        let ground = world.ground(f64::from(m[12]), -f64::from(m[14]));
        ensure!(ground.is_finite(), "tree pivot support");
        let cell = usize::from(contact_cell(m, instances.outlines.get(i)).unwrap_or((ROWS * 64) as u16));
        columns[cell / 64] |= 1_u64 << (cell % 64);
        let next_contact = std::mem::replace(&mut first[cell], i as u16);
        occupied += usize::from(next_contact == END);
        falls.push(Fall {
            next_contact,
            direction: AtomicU64::new(f64::NAN.to_bits()),
            angle: AtomicU64::new(0f64.to_bits()),
            ground: AtomicU64::new(ground.to_bits()),
            base_height: AtomicU32::new(m[13].to_bits()),
            slope: slope(world, f64::from(m[12]), -f64::from(m[14])),
        });
    }
    let mut contact_rows = Vec::new();
    let mut heads = Vec::new();
    contact_rows.try_reserve_exact(columns.iter().filter(|&&m| m != 0).count())?;
    heads.try_reserve_exact(occupied)?;
    for (key, &mask) in columns.iter().enumerate().filter(|&(_, &m)| m != 0) {
        contact_rows.push(ContactRow { columns: mask, key: key as u16, base: heads.len() as u16 });
        let mut bits = mask;
        while bits != 0 {
            heads.push(first[key * 64 + bits.trailing_zeros() as usize]);
            bits &= bits - 1;
        }
    }
    let work = prior + instances.work + count as u64 * 36
        + (first.len() + 3 * columns.len() + 3 * occupied) as u64;
    ensure!(work <= MAX_WORK, "standing contact index work");
    let mut result = Prepared {
        post_bounds,
        stats: Stats {
            mapped_trees: d.trees.len(),
            explicit_shrubs: d.shrubs.len(),
            count,
            broadleaf: count - instances.big - instances.shrubs - instances.conifers,
            big: instances.big,
            shrubs: instances.shrubs,
            conifers: instances.conifers,
            work,
            cpu_bytes: 0,
            occupancy_cells: occupancy.cells.len(),
            preparation_cap: bytes,
        },
        instances,
        occupancy,
        falls,
        contact_rows,
        heads,
        revision: AtomicU64::new(0),
        occupancy_revision: AtomicU64::new(0),
        recipe: crate::asset_hash::sha256(raw),
    };
    result.stats.cpu_bytes = result.retained_bytes();
    ensure!(
        result.retained_bytes() <= 2 * 1024 * 1024,
        "standing retained tile bound"
    );
    Ok(result)
}
