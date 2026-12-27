//! Live Source close-wall producer over the exact retained native shell context.
//! No geometry cache, new RNG, renderer-derived physics or frame clock.
use crate::{MapIndex, Vertex, streaming::Ticket};
use anyhow::{Context as _, Result, ensure};
use std::{
    collections::BTreeMap,
    mem::size_of,
    sync::{Arc, OnceLock, Weak},
};
/// streetQuality.ts Max: logical close walls, independent of physical stairs.
pub const MAX_SOURCE_WALLS:usize=54;
/// One shared flight pool, not a per-wall quota. Allow four entrances
/// per full-detail wall on average plus the former bank for held support.
/// Every actual collider and retained draw still needs its own credit.
pub const MAX_DOORSTEP_FLIGHTS: usize = 4 * MAX_SOURCE_WALLS + 16;
/// Budget for close shop signs and retained, detached boards together.
/// Admission is still limited by the actual shared physical prop pool.
pub const MAX_FRONTAGE_BOARDS: usize = 64;
mod cell;
pub mod signs;
mod complete;
mod flight;
mod board;
pub use board::{BOARD_TRIANGLES, BOARD_VERTICES, Board};
pub use complete::{prepare_signed,Complete, prepare_complete, prepare_complete_bounded, prepare_complete_reserved};
mod mask;
pub use mask::{Mask, masked_indices};
mod geometry;
pub mod label_art;
pub mod labels;
pub mod captions;
pub use flight::{FLIGHT_TRIANGLES, FLIGHT_VERTICES, Flight};
#[derive(serde::Deserialize)]
pub struct Tables {
    pub f_ground: [f64; 5],
    pub f_storey: [f64; 5],
    pub f_bay: [f64; 5],
    pub f_up: Vec<usize>,
    pub f_door: Vec<usize>,
    pub f_wall: Vec<usize>,
    pub f_mod: Vec<f64>,
    pub f_elevation: Vec<usize>,
    pub f_panel: Vec<usize>,
    pub f_street_width: Vec<f64>,
    pub door_plates: [f64; 3],
    pub plaque: [f64; 2],
    pub flowers: f64,
    pub shopfronts: Vec<usize>,
    pub gates: Vec<usize>,
    pub openings: Vec<Vec<Vec<f64>>>,
    pub caps: Vec<Vec<[f64; 2]>>,
    pub words: Vec<String>,
    pub stock_signs:[i32;20],
    pub trades: BTreeMap<String, [i32; 2]>,
}
pub fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let mut tables: Tables =
            serde_json::from_slice(include_bytes!("../../../assets/close-facade-data-v1.json"))
                .expect("generated Source facade tables");
        // Width and vertical envelope when one pier has to take both plates.
        tables.door_plates = [0.32, 2.03, 2.495];
        // Two cellar windows as they stand in their pictures; the first took in all the
        // brickwork round it, which was then drawn as glass.
        tables.openings[46] = vec![vec![78., 318., 179., 390., 0.]];
        tables.openings[142][0][2] = 176.;
        tables
    })
}
pub const WORK: usize = 20_000_000;
pub const PREPARATION_BYTES: usize = crate::building_stone::DEFAULT_PEAK_BYTES;
pub const VERTICES: usize = crate::building_stone::MAX_PRIMARY_VERTICES;
#[derive(Clone, Copy)]
pub struct InputVertex {
    pub vertex: Vertex,
    pub facade: [f32; 4],
    pub sky: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub chunk: usize,
    pub first: usize,
    pub count: usize,
}
pub struct GroupSpec {
    pub id: u32,
    pub parents: Vec<u32>,
    pub normal: [f32; 3],
    pub foot: Vec<f32>,
}
/// A mapped shop at its wall; see `Wall::frontages`.
#[derive(Clone, Copy, Debug)]
pub struct Frontage {
    pub at: [f64; 2],
    pub normal: [f64; 2],
    pub word: u8,
    /// When the window goes dark, as the shopfront itself has it; past midnight counts on.
    pub closes: u8,
}
pub struct Wall {
    pub id: u32,
    pub parents: Vec<u32>,
    pub input: Vec<InputVertex>,
    pub links: Vec<Link>,
    pub bounds: [[f32; 3]; 2],
    pub normal: [f32; 3],
    pub shops: Vec<[f32; 3]>,
    pub plaques: Vec<f32>,
    /// How high the pavement lies along the wall, at even steps from its start to its end.
    pub foot: Vec<f32>,
}
fn height_along(foot: &[f32], u: f64, width: f64) -> f64 {
    if foot.len() < 2 || width <= 0. {
        return 0.;
    }
    let k = (u / width).clamp(0., 1.) * (foot.len() - 1) as f64;
    let i = (k as usize).min(foot.len() - 2);
    let [a, b] = [i, i + 1].map(|i| f64::from(foot[i]));
    a + (b - a) * (k - i as f64)
}
fn bay_count(width: f64, style: usize, interwar: bool) -> usize {
    let pitch = if interwar { tables().f_mod[13] } else { tables().f_bay[style] };
    (width / pitch + 0.5).floor() as usize
}
impl Wall {
    /// Pavement outside the first residential door in the façade layout.
    pub fn entrance(&self) -> Option<[f64; 2]> {
        let v = self.input.first()?;
        let [u, _, packed, w] = v.facade.map(f64::from);
        let width = packed % 1024.;
        let style = w.floor() as usize;
        if style > 4 { return None; }
        let interwar = ((w.fract() * 32768.).floor() as usize) % 16 == 13;
        let bays = bay_count(width, style, interwar);
        if !(1..=320).contains(&bays) { return None; }
        let j = (0..bays).find(|&j| cell::house_door(module(w, j, 0, bays)))?;
        let along = (j as f64 + 0.5) * width / bays as f64 - u;
        let other = self.input.iter().find(|b| (f64::from(b.facade[0]) - u).abs() > 0.5)?;
        let t = along / (f64::from(other.facade[0]) - u);
        let pos = |i: usize| {
            let a = f64::from(v.vertex.position[i]);
            a + (f64::from(other.vertex.position[i]) - a) * t + f64::from(self.normal[i])
        };
        Some([pos(0), -pos(2)])
    }
    /// The pavement's height at `u` metres along a wall `width` long, in façade metres.
    pub fn pavement(&self, u: f64, width: f64) -> f64 {
        height_along(&self.foot, u, width)
    }
    /// Where the mapped shops of this front are: the place on the wall in map axes, the way
    /// out and the trade's word, as `Tables::words` numbers them.
    pub fn frontages(&self) -> impl Iterator<Item = Frontage> + '_ {
        let place = |v: &InputVertex| [f64::from(v.vertex.position[0]), -f64::from(v.vertex.position[2])];
        let first = self.input.first().map(|v| (place(v), f64::from(v.facade[0])));
        // Metres on the map for a metre along the wall.
        let run = first.and_then(|(a, u)| {
            self.input.iter().find_map(|v| {
                let (b, du) = (place(v), f64::from(v.facade[0]) - u);
                (du.abs() > 0.5).then(|| [(b[0] - a[0]) / du, (b[1] - a[1]) / du])
            })
        });
        let length = f64::from(self.normal[0]).hypot(f64::from(self.normal[2])).max(1e-6);
        let normal = [f64::from(self.normal[0]) / length, -f64::from(self.normal[2]) / length];
        self.shops.iter().filter_map(move |&[u, _, code]| {
            let ((a, from), run) = (first?, run?);
            let (code, along) = (code as i32, f64::from(u) - from);
            let word = if code < 64 { code } else { code % 64 };
            (0..63).contains(&word).then(|| Frontage { at: [a[0] + run[0] * along, a[1] + run[1] * along], normal, word: word as u8, closes: geometry::closing(word, code as u32 / 64) as u8 })
        })
    }
    pub fn bytes(&self) -> usize {
        size_of::<Self>()
            + self.parents.capacity() * 4
            + self.input.capacity() * size_of::<InputVertex>()
            + self.links.capacity() * size_of::<Link>()
            + self.shops.capacity() * 12
            + self.plaques.capacity() * 4
            + self.foot.capacity() * 4
    }
    /// How far off this front may still be shown in detail. The authored blocks have
    /// no middle level yet, so they stop where High does on every setting.
    pub fn detail_reach(&self) -> f64 {
        const AUTHORED: f64 = 42.;
        match self.input.first() {
            Some(v) if geometry::authored(f64::from(v.facade[3])) => AUTHORED,
            _ => f64::INFINITY,
        }
    }
    pub fn distance(&self, eye: [f64; 3]) -> Option<f64> {
        let b = self.bounds;
        let facing = (eye[0] - (f64::from(b[0][0]) + f64::from(b[1][0])) * 0.5)
            * f64::from(self.normal[0])
            + (eye[2] - (f64::from(b[0][2]) + f64::from(b[1][2])) * 0.5)
                * f64::from(self.normal[2]);
        if facing < -0.3 {
            return None;
        }
        let d = |i: usize| {
            (f64::from(b[0][i]) - eye[i])
                .max(0.)
                .max(eye[i] - f64::from(b[1][i]))
        };
        Some(d(0).hypot(d(2)).max(facing).hypot(d(1)))
    }
}
pub const SOURCE_BYTES: usize = 8 * 1024 * 1024;
pub struct Source {
    empty: Vec<std::sync::atomic::AtomicU8>,
    pub context_work: usize,
    /// Original groups, split triangles, rays, and saturated former full-scan quote.
    pub context_inputs: [usize; 4],
    pub walls: Vec<Wall>,
    pub digest: [u8; 32],
    pub tile: crate::streaming::TileId,
    pub bytes: usize,
    owner: Weak<MapIndex>,
}
impl Source {
    pub fn new(
        index: &Arc<MapIndex>,
        tile: crate::streaming::TileId,
        digest: [u8; 32],
        walls: Vec<Wall>,
    ) -> Result<Self> {
        Self::new_funded(index, tile, digest, walls, 0, SOURCE_BYTES)
    }
    pub(crate) fn inventory_bytes_for(walls: usize) -> Result<usize> {
        Ok(walls
            .checked_add(7)
            .context("close inventory size overflow")?
            / 8)
    }
    pub(crate) fn new_funded(
        index: &Arc<MapIndex>,
        tile: crate::streaming::TileId,
        digest: [u8; 32],
        walls: Vec<Wall>,
        prior_work: usize,
        inventory_available: usize,
    ) -> Result<Self> {
        let count = Self::inventory_bytes_for(walls.len())?;
        let work = prior_work
            .checked_add(count)
            .context("close inventory work overflow")?;
        ensure!(work <= WORK, "close context actual work admission");
        let base = crate::streaming::checked_bytes([
            size_of::<Self>(),
            walls
                .capacity()
                .checked_mul(size_of::<Wall>())
                .context("close wall capacity overflow")?,
            walls.iter().map(Wall::bytes).sum(),
        ])?;
        ensure!(
            base.checked_add(count).is_some_and(|b| b <= SOURCE_BYTES)
                && count <= inventory_available,
            "close inventory before allocation"
        );
        let mut empty = Vec::new();
        empty.try_reserve_exact(count)?;
        ensure!(empty.capacity() == count, "close exact inventory capacity");
        empty.extend((0..count).map(|_| std::sync::atomic::AtomicU8::new(0)));
        let source = Self {
            empty,
            context_work: work,
            context_inputs: [0; 4],
            walls,
            digest,
            tile,
            bytes: base+count,
            owner: Arc::downgrade(index),
        };
        ensure!(
            source.bytes <= SOURCE_BYTES,
            "close Source input retained bound"
        );
        Ok(source)
    }
    pub fn owned_bytes(&self) -> Result<usize> {
        crate::streaming::checked_bytes([
            size_of::<Self>(),
            self.walls
                .capacity()
                .checked_mul(size_of::<Wall>())
                .context("close wall capacity overflow")?,
            self.walls.iter().map(Wall::bytes).sum(),
            self.empty.capacity(),
        ])
    }
    pub fn inventory_bytes(&self) -> usize {
        self.empty.capacity()
    }
    pub fn is_empty_ordinal(&self, ordinal: usize) -> Result<bool> {
        ensure!(ordinal < self.walls.len(), "close inventory wall ordinal");
        Ok(self
            .empty
            .get(ordinal / 8)
            .context("close inventory backing")?
            .load(std::sync::atomic::Ordering::Acquire)
            & (1 << (ordinal % 8))
            != 0)
    }
    pub fn empty_count(&self) -> usize {
        self.empty
            .iter()
            .map(|b| b.load(std::sync::atomic::Ordering::Acquire).count_ones() as usize)
            .sum()
    }
    pub fn owns(&self, index: &Arc<MapIndex>) -> bool {
        self.owner.ptr_eq(&Arc::downgrade(index)) && self.owner.strong_count() > 0
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub ticket: Ticket,
    pub wall: u32,
    pub generation: u64,
    pub digest: [u8; 32],
}
/// Authenticated `buildStreetWall` None: the complete actual producer found no
/// modeled opening. The original shell stays drawn; this is not a replacement.
/// Private fields prevent an arbitrary error/string from forging this outcome.
#[derive(Debug)]
pub struct SourceNone {
    source: Weak<Source>,
    key: Key,
    ordinal:usize,
    pub work: usize,
}
impl SourceNone {
    pub fn publish_empty(&self,source:&Arc<Source>,key:&Key,index:&Arc<MapIndex>)->Result<bool>{
        ensure!(self.matches(&Arc::downgrade(source),key)&&source.owns(index),"close empty publication source/key/map");
        ensure!(source.walls.get(self.ordinal).is_some_and(|w|w.id==key.wall),"close empty publication ordinal");
        let byte=source.empty.get(self.ordinal/8).context("close empty publication backing")?;
        let mask=1<<(self.ordinal%8);
        Ok(byte.fetch_or(mask,std::sync::atomic::Ordering::AcqRel)&mask==0)
    }
    pub fn matches(&self, source: &Weak<Source>, key: &Key) -> bool {
        self.source.strong_count() > 0 && self.source.ptr_eq(source) && self.key == *key
    }
}
impl std::fmt::Display for SourceNone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Source modeled wall absent")
    }
}
impl std::error::Error for SourceNone {}
pub fn pick(seed: f64, column: f64, salt: f64) -> f64 {
    let n = (seed * 97. + column * 53. + salt * 181.) % 997.;
    ((n * (n + 71.) + 241.) % 997.) / 997.
}
/// Whether a bay of the ground floor is a shop.
pub fn shop(w: f64, bay: usize, bays: usize) -> bool {
    tables().shopfronts.contains(&module(w, bay, 0, bays))
}
pub fn module(w: f64, bay: usize, floor: usize, bays: usize) -> usize {
    let t = tables();
    let packed = ((w - w.floor()) * 32768.).floor();
    let look = (packed as usize % 16).min(t.f_mod.len() - 1);
    let seed = packed % 997.;
    let c = (w * 262144.).floor() as usize % 8;
    if look == 3 || look == 10 {
        let r = look == 10;
        if bays < 3 {
            return if r {
                if floor > 0 { 120 } else { 127 }
            } else if floor > 0 {
                27
            } else {
                33
            };
        }
        let p = t.f_panel[if r { 24 } else { 0 }
            + if packed >= 16384. { 12 } else { 0 }
            + if floor > 0 { 6 } else { 0 }
            + bay % 6];
        return if [122, 123].contains(&p) && pick(seed, (bay + floor * 23) as f64, 11.) < 0.38 {
            125
        } else {
            p
        };
    }
    if floor == 0 {
        let run = bays.min(8);
        let entrance = (pick(seed, 0., 1.) * run as f64).floor() as usize;
        let residential = w.floor() < 3. && c >= 5;
        if bay % run == entrance {
            if residential {
                return t.f_door[look * 3];
            }
            let d = t.f_door[look * 3 + (pick(seed, (bay / run) as f64, 2.) * 3.).floor() as usize];
            return if d == 19 { 18 } else { d };
        }
        if residential {
            return t.f_elevation[look * 10
                + if bay % run == (entrance + 1) % run {
                    9
                } else {
                    8
                }];
        }
        // Three layouts keep to one kind of bay all along, the others change every three.
        let group = bay / if c < 3 { 8 } else { 3 };
        return t.f_wall[look * 4 + (pick(seed, group as f64, 3.) * 4.).floor() as usize];
    }
    if look == 13 {
        return if bays >= 4 && (bay == 0 || bay == bays - 1) {
            113
        } else {
            77
        };
    }
    if look == 4 {
        return t.f_up[look * 6 + (pick(seed, (floor) as f64, 4.) * 6.).floor() as usize];
    }
    let edge = bay.min(bays - 1 - bay);
    let accent = bays >= 3
        && match c % 3 {
            0 => edge == 0,
            1 => edge == (bays - 1) / 2,
            _ => edge % 2 == 1,
        };
    let role = if floor == 1 || look == 8 {
        usize::from(accent)
    } else if floor == 2 {
        2
    } else {
        3
    };
    t.f_elevation[look * 10 + c % 2 * 4 + role]
}
pub struct Meter {
    pub limit: usize,
    pub work: usize,
    pub output_bytes: usize,
    pub scratch: usize,
}
impl Meter {
    pub fn tick(&mut self, n: usize) -> Result<()> {
        self.work = self.work.checked_add(n).context("close work overflow")?;
        ensure!(self.work <= WORK, "close Source work cap");
        Ok(())
    }
    pub fn bytes(&mut self, n: usize) -> Result<()> {
        self.output_bytes = self
            .output_bytes
            .checked_add(n)
            .context("close output overflow")?;
        ensure!(
            self.output_bytes * 2 + self.scratch <= self.limit,
            "close actual same64MiB phase"
        );
        Ok(())
    }
}
pub(crate) use geometry::prepare_limited;
pub use geometry::{Cut, Prepared, Step, prepare};
pub use geometry::blocks::relief::ENTRIES as RELIEF_ENTRIES;
/// The boxes native_relief.wgsl follows sunlight through.
pub fn relief_table() -> &'static [[u32; 4]] {
    &geometry::blocks::relief::bank().values
}
// Logical work includes validation comparisons, every binary-search probe,
// selected triangle/vertex visits and each actually reached ray/along stage.
// This replaces repeated full-stream scans; it does not waive their work.
mod rays;
pub(crate) use rays::scratch_bytes as context_ray_scratch_bytes;
fn context_charge(work: &mut usize, n: usize) -> Result<()> {
    *work = work.checked_add(n).context("close context work overflow")?;
    ensure!(*work <= WORK, "close context actual work admission");
    Ok(())
}
fn validate_parent_order(parents: &[u32], work: &mut usize) -> Result<()> {
    for pair in parents.windows(2) {
        context_charge(work, 1)?;
        ensure!(
            pair[0] <= pair[1],
            "close context nonmonotone original parents"
        );
    }
    Ok(())
}
fn parent_bound(
    parents: &[u32],
    parent: u32,
    upper: bool,
    from: usize,
    work: &mut usize,
) -> Result<usize> {
    let (mut lo, mut hi) = (from, parents.len());
    while lo < hi {
        context_charge(work, 1)?;
        let mid = lo + (hi - lo) / 2;
        let value = parents[mid];
        if value < parent || (upper && value == parent) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    Ok(lo)
}
fn parent_range(parents: &[u32], parent: u32, work: &mut usize) -> Result<std::ops::Range<usize>> {
    let first = parent_bound(parents, parent, false, 0, work)?;
    Ok(first..parent_bound(parents, parent, true, first, work)?)
}
#[allow(
    clippy::too_many_arguments,
    reason = "Source authored wall-space contract and explicit ownership inputs"
)]
#[cfg(test)]
pub(crate) fn gather(
    index: &Arc<MapIndex>,
    tile: crate::streaming::TileId,
    digest: [u8; 32],
    specs: Vec<GroupSpec>,
    v: &[Vertex],
    a: &[[f32; 4]],
    p: &[u32],
    sky: &[f32],
    excluded: &[u32],
    rays: &[[f64; 7]],
) -> Result<(Source, BTreeMap<u32, usize>)> {
    gather_funded(index,tile,digest,specs,v,a,p,sky,excluded,rays,SOURCE_BYTES)
}
#[allow(clippy::too_many_arguments,reason="same complete source streams plus prepaid inventory allowance")]
pub(crate) fn gather_funded(
    index: &Arc<MapIndex>,
    tile: crate::streaming::TileId,
    digest: [u8; 32],
    specs: Vec<GroupSpec>,
    v: &[Vertex],
    a: &[[f32; 4]],
    p: &[u32],
    sky: &[f32],
    excluded: &[u32],
    rays: &[[f64; 7]],
    inventory_available:usize,
) -> Result<(Source, BTreeMap<u32, usize>)> {
    let context_inputs = [
        specs.len(),
        p.len(),
        rays.len(),
        specs.len().saturating_mul(
            p.len()
                .saturating_mul(2)
                .saturating_add(rays.len().saturating_mul(2)),
        ),
    ];
    let mut context_work = 0;
    let result = (|| -> Result<_> {
        context_charge(&mut context_work, 4)?;
        ensure!(
            p.len().checked_mul(3) == Some(v.len()) && a.len() == v.len() && sky.len() == v.len(),
            "close context complete original streams"
        );
        // Both actual producers append split children in original parent order.
        // Refuse a different producer before any wall allocation/publication;
        // sorting here would change Source triangle and first-along selection.
        validate_parent_order(p, &mut context_work)?;
        validate_parent_order(excluded, &mut context_work)?;
        for spec in &specs {
            context_charge(&mut context_work, 1)?;
            validate_parent_order(&spec.parents, &mut context_work)?;
        }
        let mut walls = Vec::new();
        let mut owners = BTreeMap::new();
        let mut ray_ordinals=None;
        for spec in specs {
            context_charge(&mut context_work, 1)?;
            let mut hidden = false;
            for id in &spec.parents {
                context_charge(&mut context_work, 1)?;
                let at = parent_bound(excluded, *id, false, 0, &mut context_work)?;
                if at < excluded.len() {
                    context_charge(&mut context_work, 1)?;
                    if excluded[at] == *id {
                        hidden = true;
                        break;
                    }
                }
            }
            if hidden {
                continue;
            }
            let mut count = 0usize;
            let mut previous = None;
            for id in &spec.parents {
                context_charge(&mut context_work, 1)?;
                if previous == Some(*id) {
                    continue;
                }
                previous = Some(*id);
                count = count
                    .checked_add(parent_range(p, *id, &mut context_work)?.len())
                    .context("close context selected triangle count")?;
            }
            if count == 0 {
                continue;
            }
            let mut input = Vec::new();
            input.try_reserve_exact(
                count
                    .checked_mul(3)
                    .context("close context selected vertices")?,
            )?;
            let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
            let mut valid = true;
            let mut previous = None;
            'parents: for id in &spec.parents {
                context_charge(&mut context_work, 1)?;
                if previous == Some(*id) {
                    continue;
                }
                previous = Some(*id);
                for t in parent_range(p, *id, &mut context_work)? {
                    context_charge(&mut context_work, 3)?;
                    if a[t * 3][2] <= 0. || !(0.0..5.0).contains(&a[t * 3][3]) {
                        valid = false;
                        break 'parents;
                    }
                    for i in t * 3..t * 3 + 3 {
                        context_charge(&mut context_work, 9)?;
                        for k in 0..3 {
                            bounds[0][k] = bounds[0][k].min(v[i].position[k]);
                            bounds[1][k] = bounds[1][k].max(v[i].position[k]);
                        }
                        input.push(InputVertex {
                            vertex: v[i],
                            facade: a[i],
                            sky: sky[i],
                        });
                    }
                }
            }
            if !valid || bounds[1][1] - bounds[0][1] < 2. {
                continue;
            }
            let mut shops = Vec::new();
            let mut plaques = Vec::new();
            let [nx, _, nz] = spec.normal.map(f64::from);
            let mx = (f64::from(bounds[0][0]) + f64::from(bounds[1][0])) * 0.5;
            let mz = (f64::from(bounds[0][2]) + f64::from(bounds[1][2])) * 0.5;
            // Prepare once, lazily: hidden/invalid walls do not create a query
            // owner. The outer Shell quote already prepays its complete scratch.
            if ray_ordinals.is_none(){ray_ordinals=Some(rays::candidates(v,rays,&mut context_work)?);}
            for &ordinal in ray_ordinals.as_ref().unwrap() {
                let r=&rays[ordinal];
                context_charge(&mut context_work, 5)?;
                let [x, z] = [r[0], -r[1]];
                if x < f64::from(bounds[0][0]) - 20.
                    || x > f64::from(bounds[1][0]) + 20.
                    || z < f64::from(bounds[0][2]) - 20.
                    || z > f64::from(bounds[1][2]) + 20.
                {
                    continue;
                }
                context_charge(&mut context_work, 4)?;
                let dx = r[2] - x;
                let dz = -r[3] - z;
                let length = dx.hypot(dz);
                if length <= 0. {
                    continue;
                }
                context_charge(&mut context_work, 4)?;
                let dx = dx / length;
                let dz = dz / length;
                let facing = dx * nx + dz * nz;
                if facing > -0.65 {
                    continue;
                }
                context_charge(&mut context_work, 4)?;
                let reach = ((mx - x) * nx + (mz - z) * nz) / facing;
                if reach < 2. || reach > length + 3. || length - reach > r[4] {
                    continue;
                }
                context_charge(&mut context_work, 6)?;
                let x = x + dx * reach;
                let z = z + dz * reach;
                if x < f64::from(bounds[0][0]) - 0.15
                    || x > f64::from(bounds[1][0]) + 0.15
                    || z < f64::from(bounds[0][2]) - 0.15
                    || z > f64::from(bounds[1][2]) + 0.15
                {
                    continue;
                }
                context_charge(&mut context_work, 1)?;
                let first = input[0];
                let mut along = None;
                for q in input.iter().skip(1) {
                    context_charge(&mut context_work, 1)?;
                    let dx = f64::from(q.vertex.position[0]) - f64::from(first.vertex.position[0]);
                    let dz = f64::from(q.vertex.position[2]) - f64::from(first.vertex.position[2]);
                    let d = dx * dx + dz * dz;
                    if d >= 0.25 {
                        along = Some(
                            f64::from(first.facade[0])
                                + (f64::from(q.facade[0]) - f64::from(first.facade[0]))
                                    * ((x - f64::from(first.vertex.position[0])) * dx
                                        + (z - f64::from(first.vertex.position[2])) * dz)
                                    / d,
                        );
                        break;
                    }
                }
                if let Some(u) = along.filter(|u| u.is_finite()) {
                    if r[4] == 12. {
                        plaques.push(u as f32);
                    } else {
                        shops.push([u as f32, r[5] as f32, r[6] as f32]);
                    }
                }
            }
            for id in &spec.parents {
                context_charge(&mut context_work, 1)?;
                ensure!(
                    owners.insert(*id, walls.len()).is_none(),
                    "close parent belongs to two groups"
                );
            }
            walls.push(Wall {
                id: spec.id,
                parents: spec.parents,
                input,
                links: Vec::new(),
                bounds,
                normal: spec.normal,
                shops,
                plaques,
                foot: spec.foot,
            });
        }
        drop(ray_ordinals); // transient query indices never pin a published Source
        let mut source = Source::new_funded(index,tile,digest,walls,context_work,inventory_available)?;
        source.context_inputs = context_inputs;
        Ok((source, owners))
    })();
    result.with_context(|| format!("close context tile {}_{} groups={} split_triangles={} rays={} old_scan_quote_saturated={} actual_work={}",
        tile.0, tile.1, context_inputs[0], context_inputs[1], context_inputs[2], context_inputs[3], context_work))
}

#[cfg(test)]
mod context_tests;
#[cfg(test)]
mod size_tests;
