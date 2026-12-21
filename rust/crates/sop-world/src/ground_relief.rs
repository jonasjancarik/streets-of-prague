//! Source ground relief and sky view, baked once per tile inside its existing
//! paid TileJob worker and shared by native and browser renderers.
//!
//! - Relief (tiles.ts `relief`/`tinRelief`): the hill shading of the tile's own
//!   terrain, lit from the sun's north-west, times the ground's broad variation
//!   (shading.ts `broad`), one R16F texel per TIN metre (or per lattice point
//!   where the tile has no TIN). The ground's colour is multiplied by it in
//!   place of the shader's own broad term (webgpu.ts groundColor).
//! - Sky view (map/skyView.ts): the share of the sky each 1 m spot sees; the
//!   ground's ambient (hemisphere) light is scaled by skyAmbient of it.
//!
//! Texels are the GPU's exact bytes (f16 bits), so an upload is one copy of an
//! immutable receipt. No renderer, clock, collision or support state is read.
use crate::{AssetSource, MapIndex, bounded::World, building_shell::Shape, sky_view, streaming::TileId};
use anyhow::{Context, Result, ensure};
use std::{mem::size_of, sync::Arc};
pub mod cues;
pub mod weeds;
pub mod math;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Request {
    #[default]
    Unrequested,
    Requested,
}
/// Largest texture side a tile layer may have (a 250 m tile: 251 relief texels).
pub const MAX_EXTENT: u32 = 512;
/// Typical cold preparation target: the sky field's land/height field (<= 2 MiB at a
/// 250 m tile), the texels, the noise lattice and the source heights.
pub const PREPARATION_BYTES: usize = 4 * 1024 * 1024;
/// Rays, field fill and TIN samples; a 250 m tile measures about 16 M.
pub const MAX_WORK: u64 = 48_000_000;
/// shading.ts SKY_LEAST: the least share of the sky light the deepest courtyard gets.
pub const SKY_LEAST: f64 = 0.3;
/// One neighbour's raw heights (n² u16 [+ labels]); the lattice edge read.
const NEIGHBOR_BYTES: usize = 3 * 1024 * 1024;
/// relief's `around`: the edge neighbours (-x, +x, -y, +y).
const AROUND: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];

/// One tile layer: `extent` texels of f16 bits over Source's texture `box_`
/// (map metres; texel centres half a texel inside it).
pub struct Layer {
    pub extent: [u32; 2],
    pub box_: [f64; 4],
    pub texels: Vec<u16>,
}
impl Layer {
    pub fn retained_bytes(&self) -> usize {
        self.texels.capacity() * size_of::<u16>()
    }
    pub fn upload_bytes(&self) -> usize {
        self.texels.len() * size_of::<u16>()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReliefKind {
    /// tinRelief: 1 m texels over the tile's TIN (the actual Prague data).
    Tin,
    /// relief: one texel per lattice point (TIN-less / generated tiles).
    Lattice,
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Stats {
    pub work: u64,
    pub preparation_peak: usize,
    pub retained_bytes: usize,
    pub shadowers: usize,
    pub raster_shadowers: usize,
    /// Lattice edges read from a loaded neighbour (Source `edges()`).
    pub neighbor_edges: u8,
    /// Relief texels with no finite slope (Source's flat `lit = 1`).
    pub unlit_texels: u32,
    pub relief_min: f32,
    pub relief_max: f32,
    pub sky_mean: f32,
    /// Sky texels below half open: courtyards and narrow lanes.
    pub sky_enclosed: u32,
}
pub struct Prepared {
    pub tile: TileId,
    pub kind: ReliefKind,
    pub relief: Layer,
    pub sky: Layer,
    /// Kerbs, walls, lanes and gathering places for the paving shaders.
    pub cues: Option<cues::Cues>,
    pub source_digest: [u8; 32],
    pub stats: Stats,
}
impl Prepared {
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.relief.retained_bytes() + self.sky.retained_bytes()
            + self.cues.as_ref().map_or(0, |c| c.texels.capacity() + c.weeds.capacity() * size_of::<weeds::Weed>())
    }
    pub fn upload_bytes(&self) -> usize {
        self.relief.upload_bytes() + self.sky.upload_bytes() + self.cues.as_ref().map_or(0, |c| c.texels.len())
    }
}
/// Worker inputs fetched beside the tile: the shadowers when no shell input
/// supplies them, and a TIN-less tile's edge neighbours' raw heights.
pub struct Inputs {
    tile: TileId,
    pub(crate) shapes: Option<(Vec<Shape>, [u8; 32])>,
    pub(crate) bare: Option<Vec<u8>>,
    pub(crate) around: [Option<Vec<u8>>; 4],
    pub bytes: usize,
}
impl Inputs {
    pub async fn fetch(source: &impl AssetSource, index: &Arc<MapIndex>, id: TileId, shapes: bool) -> Result<Self> {
        let shapes = if shapes {
            let (shapes, hashes) = crate::building_shell::fetch_shapes(source, index, id).await?;
            Some((shapes, crate::asset_hash::sha256(&hashes)))
        } else {
            None
        };
        // relief's `around` exists only for a lattice relief: a TIN tile's
        // edges() is empty. Only actual map tiles are read; a neighbour that
        // is not on the map stays unloaded, as in Source.
        let lattice = !index.tin.as_ref().is_some_and(|t| t.tiles.contains(&format!("{}_{}", id.0, id.1)));
        let mut around = [None, None, None, None];
        let mut bare = None;
        if lattice {
            let suffix = if index.gzip { ".gz" } else { "" };
            // A neighbour's actual heights are n² u16 plus optional n² labels;
            // its decode reserves exactly that bound, never a growth guess.
            let decoded_bound = index
                .terrain
                .n
                .checked_mul(index.terrain.n)
                .and_then(|s| s.checked_mul(3))
                .filter(|&b| b < NEIGHBOR_BYTES)
                .context("ground relief neighbour lattice bound")?;
            if let Some(keys) = &index.terrain.bare {
                let key = format!("{}_{}", id.0, id.1);
                if keys.contains(&key) {
                    let bytes = source.read(&format!("tiles/{key}.bare.bin{suffix}")).await?;
                    let heights = crate::tile_job::physics_budget::decoded(&bytes, decoded_bound)?;
                    let samples = index.terrain.n * index.terrain.n;
                    ensure!(heights.len() == 2 * samples || heights.len() == 3 * samples,
                        "bare relief grid shape");
                    bare = Some(heights);
                }
            }
            for (slot, (di, dj)) in around.iter_mut().zip(AROUND) {
                let (Some(i), Some(j)) = (id.0.checked_add(di), id.1.checked_add(dj)) else { continue };
                // Include archived and generated neighbours at negative indices too.
                if !index.contains_tile(TileId(i, j)) {
                    continue;
                }
                let raw = source.read(&format!("tiles/{i}_{j}.height.bin{suffix}")).await?;
                ensure!(raw.len() <= NEIGHBOR_BYTES, "ground relief neighbour height bound");
                let mut raw = crate::tile_job::physics_budget::decoded(&raw, decoded_bound)
                    .context("ground relief neighbour decoded bound")?;
                if let Some(p) = &index.bridge_preview {
                    p.patch_relief(index,i,j,&mut raw)?;
                }
                *slot = Some(raw);
            }
        }
        let bytes = size_of::<Self>()
            + shapes.as_ref().map_or(0, |(s, _)| crate::building_shell::shape_bytes(s))
            + bare.as_ref().map_or(0, Vec::capacity)
            + around.iter().flatten().map(Vec::capacity).sum::<usize>();
        Ok(Self { tile: id, shapes, bare, around, bytes })
    }
    pub(crate) fn tile(&self) -> TileId {
        self.tile
    }
}
struct Work<'a> {
    used: u64,
    cancelled: &'a dyn Fn() -> bool,
}
impl Work<'_> {
    fn take(&mut self, n: u64) -> Result<()> {
        let before = self.used;
        self.used = self.used.checked_add(n).context("ground relief work overflow")?;
        ensure!(self.used <= MAX_WORK, "ground relief work envelope");
        if before >> 16 != self.used >> 16 {
            ensure!(!(self.cancelled)(), "tile preparation cancelled");
        }
        Ok(())
    }
}
/// tinRelief(mesh, sample, labelAt, box, res = 1): every texel's slope from the
/// sampler half a texel either side, on the side its middle lies on. Source's
/// `fast` path reads the same triangle planes ("fast false: all of them, for
/// checking"); this is that reference path.
// A scanline shares east/west and north/south half-metre samples. The other
// coordinate is fixed by the row or column. A side label can change the
// answer at exactly the same point on a step. Keep the unrounded height.
#[derive(Clone, Copy)]
struct EdgeSample {
    coordinate: f64,
    side: Option<u8>,
    height: f64,
}
impl EdgeSample {
    fn read(self, coordinate: f64, side: Option<u8>, sample: impl FnOnce() -> f64) -> f64 {
        if self.coordinate.to_bits() == coordinate.to_bits() && self.side == side {
            self.height
        } else {
            sample()
        }
    }
}

fn tin_relief(world: &World, broad: &math::Broad, work: &mut Work, flat: &mut u32) -> Result<Layer> {
    let [x0, y0, x1, _] = world.tiles[0].metadata.r#box;
    let res = 1.;
    let m = ((x1 - x0) / res).round() as usize + 1;
    ensure!(m >= 2 && m as u32 <= MAX_EXTENT, "TIN relief actual tile extent");
    let d = res / 2.;
    let l = math::light();
    let mut texels = Vec::new();
    texels.try_reserve_exact(m * m)?;
    let mut north = Vec::<EdgeSample>::new();
    north.try_reserve_exact(m)?;
    ensure!(north.capacity() <= m, "TIN relief scanline capacity");
    for j in 0..m {
        // Continue charging the full five queries even on a cache hit.
        work.take(5 * m as u64)?;
        let mut east: Option<EdgeSample> = None;
        for i in 0..m {
            let x = x0 + i as f64 * res;
            let y = y0 + j as f64 * res;
            let side = world.relief_label(x, y);
            let right = world.relief_sample(x + d, y, side);
            let left = || world.relief_sample(x - d, y, side);
            let dx = (right - east.map_or_else(left, |s| s.read(x - d, side, left))) / (2. * d);
            east = Some(EdgeSample { coordinate: x + d, side, height: right });
            let up = world.relief_sample(x, y + d, side);
            let down = || world.relief_sample(x, y - d, side);
            let dy = (up - north.get(i).map_or_else(down, |s| s.read(y - d, side, down))) / (2. * d);
            let next = EdgeSample { coordinate: y + d, side, height: up };
            if j == 0 { north.push(next); } else { north[i] = next; }
            let ok = dx.is_finite() && dy.is_finite();
            if !ok {
                *flat += 1;
            }
            let s = if ok { math::shade(dx, dy, l) } else { math::shade(0., 0., l) };
            texels.push(math::three_half(s * broad.at(x, y)));
        }
    }
    Ok(Layer {
        extent: [m as u32; 2],
        box_: [x0 - res / 2., y0 - res / 2., x0 + (m - 1) as f64 * res + res / 2., y0 + (m - 1) as f64 * res + res / 2.],
        texels,
    })
}
/// relief(buffer, bare, box, n, step, ref, around, ...): one texel per lattice
/// point, a bank or retaining wall a step (labels), the edge slopes read from
/// a loaded edge neighbour sharing the edge points (its hm, Float32), else
/// one-sided as Source draws before that neighbour arrives.
fn lattice_relief(
    world: &World,
    heights: &[u8],
    around: &[Option<Vec<u8>>; 4],
    broad: &math::Broad,
    work: &mut Work,
    neighbor_edges: &mut u8,
) -> Result<Layer> {
    let grid = &world.tiles[0].grid;
    let index = &world.index;
    let unit = index.terrain.unit;
    let reference = index.reference();
    let n = grid.n;
    let step = grid.step;
    ensure!(n >= 2 && n as u32 <= MAX_EXTENT && heights.len() >= 2 * n * n, "lattice relief actual heights");
    let [x0, y0, x1, _] = world.tiles[0].metadata.r#box;
    let raw = |bytes: &[u8], k: usize| f64::from(u16::from_le_bytes([bytes[2 * k], bytes[2 * k + 1]]));
    // tiles.ts `shared`: the outer points lie on the tile's edges.
    let shared = ((n - 1) as f64 * step - (x1 - x0)).abs() < 0.01;
    let mut near: [Option<&[u8]>; 4] = [None; 4];
    if shared {
        for (slot, bytes) in near.iter_mut().zip(around) {
            if let Some(b) = bytes.as_deref().filter(|b| b.len() == 2 * n * n || b.len() == 3 * n * n) {
                *slot = Some(b);
                *neighbor_edges += 1;
            }
        }
    }
    // The neighbour's hm (decodeHeights: Float32 of h*unit + 100 - ref) + ref - 100.
    let hm = |b: &[u8], k: usize| f64::from((raw(b, k) * unit + 100. - reference) as f32) + reference - 100.;
    let at = |i: isize, j: isize| -> f64 {
        let inside = |v: isize| v >= 0 && (v as usize) < n;
        if inside(i) && inside(j) {
            return raw(heights, j as usize * n + i as usize) * unit;
        }
        let di = if i < 0 { -1 } else if i as usize >= n { 1 } else { 0 };
        let dj = if j < 0 { -1 } else if j as usize >= n { 1 } else { 0 };
        let Some(slot) = AROUND.iter().position(|&a| a == (di, dj)) else { return f64::NAN };
        let Some(b) = near[slot] else { return f64::NAN };
        let ii = if i < 0 { n - 2 } else if i as usize >= n { 1 } else { i as usize };
        let jj = if j < 0 { n - 2 } else if j as usize >= n { 1 } else { j as usize };
        hm(b, jj * n + ii)
    };
    let labels = grid.labels.as_deref();
    let side = |i: isize, j: isize| -> i32 {
        match labels {
            Some(l) if i >= 0 && (i as usize) < n && j >= 0 && (j as usize) < n => i32::from(l[j as usize * n + i as usize]),
            _ => -1,
        }
    };
    let beside = |i: isize, j: isize, s: i32| {
        let o = side(i, j);
        if o >= 0 && s >= 0 && o != s { f64::NAN } else { at(i, j) }
    };
    let l = math::light();
    let mut texels = Vec::new();
    texels.try_reserve_exact(n * n)?;
    for j in 0..n as isize {
        work.take(n as u64)?;
        for i in 0..n as isize {
            let c = at(i, j);
            let s = side(i, j);
            let dx = math::slope(beside(i - 1, j, s), c, beside(i + 1, j, s), step);
            let dy = math::slope(beside(i, j - 1, s), c, beside(i, j + 1, s), step);
            let b = broad.at(x0 + i as f64 * step, y0 + j as f64 * step);
            texels.push(math::three_half(math::shade(dx, dy, l) * b));
        }
    }
    let half = step / 2.;
    Ok(Layer {
        extent: [n as u32; 2],
        box_: [x0 - half, y0 - half, x0 + (n - 1) as f64 * step + half, y0 + (n - 1) as f64 * step + half],
        texels,
    })
}
/// The bake. `heights` are the tile's unpacked Source height bytes (n² u16 +
/// optional labels); `shapes` the grounded shadowers of it and its neighbours.
/// Returns the receipt and the sky field, which the shell's walls may reuse.
#[allow(clippy::too_many_arguments, reason = "one bounded cold bake over explicit Source inputs")]
pub(crate) fn prepare(
    world: &World,
    heights: &[u8],
    around: &[Option<Vec<u8>>; 4],
    shapes: &[Shape],
    shapes_digest: [u8; 32],
    source_digest: [u8; 32],
    available: usize,
    cancelled: &dyn Fn() -> bool,
) -> Result<(Prepared, sky_view::Field)> {
    ensure!(world.tiles.len() == 1, "ground relief single source tile");
    let metadata = &world.tiles[0].metadata;
    let tile = TileId(metadata.i, metadata.j);
    let b = metadata.r#box;
    // Charge the whole cold phase before allocating: sky scratch, both layers
    // at their largest, the noise lattice and the digest buffer.
    let sky_n = sky_view::extent(b)?;
    let relief_side = if world.relief_has_tin() { (b[2] - b[0]).round() as usize + 1 } else { world.tiles[0].grid.n };
    ensure!((2..=MAX_EXTENT as usize).contains(&relief_side), "ground relief tile extent");
    let layers = relief_side * relief_side * 2 + sky_n * sky_n * 2;
    // The sample row is dropped before sky_view allocates its field.
    let row = if world.relief_has_tin() { relief_side * size_of::<EdgeSample>() } else { 0 };
    let peak = sky_view::scratch_for(b, shapes)?
        .max(row)
        .checked_add(2 * layers + 256 * 256 + 4096 + if cfg!(target_arch = "wasm32") { 0 } else { 2 * cues::bytes(b) })
        .context("ground relief preparation overflow")?;
    ensure!(peak <= available, "ground relief preparation exceeds the remaining actual worker");
    let mut work = Work { used: 0, cancelled };
    let broad = math::Broad(math::lattice());
    let mut flat = 0;
    let mut neighbor_edges = 0;
    let (kind, relief) = if world.relief_has_tin() {
        (ReliefKind::Tin, tin_relief(world, &broad, &mut work, &mut flat)?)
    } else {
        (ReliefKind::Lattice, lattice_relief(world, heights, around, &broad, &mut work, &mut neighbor_edges)?)
    };
    drop(broad);
    let field = sky_view::field(world, shapes, &mut |n| work.take(n))?;
    ensure!(sky_n == field.n, "sky view extent");
    let table: [u16; 256] = std::array::from_fn(|t| math::unorm_half(t as u8));
    let mut sky = Vec::new();
    sky.try_reserve_exact(field.texels.len())?;
    sky.extend(field.texels.iter().map(|&t| table[usize::from(t)]));
    let sky = Layer {
        extent: [sky_n as u32; 2],
        box_: [b[0], b[1], b[0] + sky_n as f64 * sky_view::STEP, b[1] + sky_n as f64 * sky_view::STEP],
        texels: sky,
    };
    let marks = cues::prepare(world, &mut work)?;
    let cue_bytes = marks.as_ref().map_or(0, |c| c.texels.len());
    let mut stats = Stats {
        work: work.used,
        preparation_peak: peak,
        shadowers: shapes.len(),
        raster_shadowers: shapes.iter().filter(|s|s.casts_into(b)).count(),
        neighbor_edges,
        unlit_texels: flat,
        relief_min: f32::INFINITY,
        relief_max: f32::NEG_INFINITY,
        ..Default::default()
    };
    for &h in &relief.texels {
        let v = math::half_value(h);
        stats.relief_min = stats.relief_min.min(v);
        stats.relief_max = stats.relief_max.max(v);
    }
    let total: u64 = field.texels.iter().map(|&t| u64::from(t)).sum();
    stats.sky_mean = (total as f64 / field.texels.len() as f64 / 255.) as f32;
    stats.sky_enclosed = field.texels.iter().filter(|&&t| t < 128).count() as u32;
    let mut digest = Vec::new();
    digest.try_reserve_exact(96 + relief.upload_bytes() + sky.upload_bytes() + cue_bytes)?;
    digest.extend_from_slice(b"sop-ground-relief-v1");
    digest.extend_from_slice(&source_digest);
    digest.extend_from_slice(&shapes_digest);
    for t in relief.texels.iter().chain(&sky.texels) {
        digest.extend_from_slice(&t.to_le_bytes());
    }
    if let Some(c) = &marks {
        digest.extend_from_slice(&c.texels);
    }
    let source_digest = crate::asset_hash::sha256(&digest);
    drop(digest);
    let mut prepared = Prepared { tile, kind, relief, sky, cues: marks, source_digest, stats };
    prepared.stats.retained_bytes = prepared.retained_bytes();
    Ok((prepared, field))
}
