//! Complete source tree placement on explicit recorded/qualified res1 rasters.
//! Preparing instances does not admit live world land/height/deck providers.
pub use crate::raster::Geo;
use serde::Deserialize;
mod compose;
mod placement;
use placement::{Budget, Tree};
/// The kind of a ginkgo in a list of mapped trees (standing_trees.rs finds them), and its
/// packed calendar number: it sheds like the others, clear yellow and all at once.
pub(crate) const GINKGO: f64 = 5.;
pub const GINKGO_YEAR: f64 = 1.6875;

pub struct Input<'a> {
    pub raster: &'a Raster<'a>,
    pub trees: &'a [Vec<f64>],
    pub shrubs: &'a [[f64; 2]],
    /// None certifies that the source tile has no canopy layer.
    pub canopy: Option<&'a DecodedCanopy>,
}
#[derive(Clone, Copy, Debug)]
pub enum Room {
    NoDeck,
    Clearance(f64),
}
/// Providers must be pure/source-qualified; unavailable data is an error. Source
/// order is room then height once for each final grouped instance, even if room
/// shrinks its scale to zero. No hidden zero ground or infinite-room fallback.
pub trait Environment {
    fn room(&mut self, x: f64, y: f64) -> Result<Room, Error>;
    fn height(&mut self, x: f64, y: f64) -> Result<f64, Error>;
}
#[derive(Clone,Copy,Debug)]
pub struct Plant{
    pub pose:[f32;8],
    pub origin:[f32;3],
}
/// Bounds use the actual visibility origins, including plants whose
/// anchors lie outside the source tile. Rows stay in placement order.
pub struct Perennials {
    rows: Vec<Plant>,
    bounds: [f32; 4],
}
impl Perennials {
    fn new(rows: Vec<Plant>) -> Self {
        let mut b = [f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];
        for p in &rows {
            let [x, y, z] = p.origin;
            if !x.is_finite() || !y.is_finite() || !z.is_finite() {
                b = [f32::NEG_INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::INFINITY];
                break;
            }
            b = [b[0].min(x), b[1].min(z), b[2].max(x), b[3].max(z)];
        }
        Self { rows, bounds: b }
    }
    /// Reject a whole bed only when even the outer retention distance
    /// cannot touch it. Exact 3-D visibility and hysteresis stay per row.
    pub fn candidates(&self, eye: [f64; 3], radius: f64) -> &[Plant] {
        let [x, _, z] = eye;
        let [a, b, c, d] = self.bounds.map(f64::from);
        if a - x > radius || x - c > radius || b - z > radius || z - d > radius {
            return &[];
        }
        &self.rows
    }
}
impl std::ops::Deref for Perennials {
    type Target = [Plant];
    fn deref(&self) -> &Self::Target { &self.rows }
}

pub struct Instances {
    pub perennials: Perennials,
    pub matrices: Vec<[f32; 16]>,
    pub colours: Vec<[f32; 3]>,
    pub yearly: Vec<f32>,
    pub outlines: Vec<[f32; 8]>,
    pub big: usize,
    pub shrubs: usize,
    pub conifers: usize,
    pub work: u64,
}
impl Instances {
    pub fn count(&self) -> usize {
        self.matrices.len()
    }
    pub fn retained_bytes(&self) -> usize {
        self.perennials.rows.capacity()*std::mem::size_of::<Plant>() + self.matrices.capacity() * 64
            + self.colours.capacity() * 12
            + self.yearly.capacity() * 4
            + self.outlines.capacity() * 32
    }
    pub fn trunks(&self) -> crate::tree_trunks::Trees<'_> {
        crate::tree_trunks::Trees {
            matrices: &self.matrices,
            big: self.big,
            shrubs: self.shrubs,
            conifers: self.conifers,
        }
    }
}
#[test]
fn perennial_bounds_keep_both_sides_of_the_retention_band() {
    let bed = Perennials::new(vec![
        Plant { pose: [0.; 8], origin: [-7., 2., 11.] },
        Plant { pose: [0.; 8], origin: [39., 5., -15.] },
    ]);
    for eye in [[-71., 2., 11.], [102.99, 5., -15.], [-7., 2., 71.], [39., 5., -79.]] {
        assert_eq!(bed.candidates(eye, 64.).len(), 2);
    }
    for eye in [[-72., 2., 11.], [104., 5., -15.], [0., 2., 76.], [39., 5., -80.]] {
        assert!(bed.candidates(eye, 64.).is_empty());
    }
}

pub fn prepare(
    input: Input<'_>,
    environment: &mut impl Environment,
    limits: Limits,
) -> Result<Instances, Error> {
    prepare_mapped(input,environment,limits,None,&[])
}
pub fn prepare_mapped(input:Input<'_>,environment:&mut impl Environment,limits:Limits,land:Option<&crate::tree_land::Input>,tracks:&[crate::static_tram::Rail])->Result<Instances,Error>{
    valid_limits(limits)?;
    if input.trees.len() > limits.trees || input.shrubs.len() > limits.trees {
        return Err(Error::Limit);
    }
    let mut budget = Budget::new(limits);
    if input.raster.cells.len() > limits.cells
        || input.canopy.is_some_and(|c| c.cells.len() > limits.cells)
    {
        return Err(Error::Limit);
    }
    // Charge the resident explicit input arrays as well as all newly owned
    // placement/output memory. Environment/world ownership remains the host's.
    let mut bytes = input.raster.cells.len();
    if let Young::Cells(v) = input.raster.young {
        bytes = bytes.checked_add(v.len()).ok_or(Error::Limit)?;
    }
    if let Some(c) = input.canopy {
        bytes = bytes.checked_add(c.retained_bytes()).ok_or(Error::Limit)?;
    }
    bytes = bytes
        .checked_add(input.shrubs.len().checked_mul(16).ok_or(Error::Limit)?)
        .ok_or(Error::Limit)?;
    for t in input.trees {
        bytes = bytes
            .checked_add(
                t.capacity()
                    .checked_mul(8)
                    .and_then(|n| n.checked_add(std::mem::size_of::<Vec<f64>>()))
                    .ok_or(Error::Limit)?,
            )
            .ok_or(Error::Limit)?;
    }
    budget.bytes(bytes)?;
    let mut perennials=Vec::new();
    let (mut trees, random) = placement::place(&input, land, environment,&mut perennials,&mut budget)?;
    if !tracks.is_empty(){
        let mut kept=0;
        for i in 0..trees.len(){
            let t=trees[i];
            budget.take(1)?;
            if matches!(environment.room(t.x,t.y)?,Room::NoDeck) &&
                on_track(&t,i<input.trees.len(),tracks,&mut budget)? {continue;}
            trees[kept]=t;
            kept+=1;
        }
        trees.truncate(kept);
    }
    compose::compose(trees, random, environment, &mut budget,perennials)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Limit,
    Allocation,
    Height,
    Room,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Invalid => "invalid tree preparation input",
            Self::Limit => "tree preparation resource limit",
            Self::Allocation => "tree preparation allocation failed",
            Self::Height => "tree ground query unavailable",
            Self::Room => "tree overhead-room query unavailable",
        })
    }
}
impl std::error::Error for Error {}
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub cells: usize,
    pub trees: usize,
    pub work: u64,
    pub bytes: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            cells: 16 * 1024 * 1024,
            trees: 65_536,
            work: 100_000_000,
            bytes: 128 * 1024 * 1024,
        }
    }
}
fn valid_limits(limits: Limits) -> Result<(), Error> {
    let max = Limits::default();
    if limits.cells > max.cells
        || limits.trees > max.trees
        || limits.work > max.work
        || limits.bytes > max.bytes
    {
        Err(Error::Limit)
    } else {
        Ok(())
    }
}
fn coordinate(x: f64, y: f64) -> bool {
    [x, y].into_iter().all(|v| v.is_finite() && v.abs() <= 1e6)
}

/// Absence certifies that the actual source tile has no young-wood mask. Missing
/// raster data is an error at the host boundary, never Absent or zero-filled.
#[derive(Clone, Copy)]
pub enum Young<'a> {
    Absent,
    Cells(&'a [u8]),
}
/// Borrowed COMPLETE recorded/source-prepared land bytes, at exactly 1px/m.
/// Constructing this view does not certify the land-paint or height producer.
pub struct Raster<'a> {
    geo: Geo,
    width: usize,
    height: usize,
    cells: &'a [u8],
    young: Young<'a>,
}
impl<'a> Raster<'a> {
    pub fn new(geo: Geo, cells: &'a [u8], young: Young<'a>, limits: Limits) -> Result<Self, Error> {
        valid_limits(limits)?;
        if !geo.valid() {
            return Err(Error::Invalid);
        }
        let [width, height] = geo.size.map(|v| v.ceil() as usize);
        let count = width.checked_mul(height).ok_or(Error::Limit)?;
        if count > limits.cells {
            return Err(Error::Limit);
        }
        if cells.len() != count || matches!(young,Young::Cells(v)if v.len()!=count) {
            return Err(Error::Invalid);
        }
        Ok(Self {
            geo,
            width,
            height,
            cells,
            young,
        })
    }
    pub fn geo(&self) -> Geo {
        self.geo
    }
    pub fn dimensions(&self) -> [usize; 2] {
        [self.width, self.height]
    }
    pub fn at(&self, x: f64, y: f64) -> Result<u8, Error> {
        self.lookup(self.cells, x, y)
    }
    fn lookup(&self, cells: &[u8], x: f64, y: f64) -> Result<u8, Error> {
        if !coordinate(x, y) {
            return Err(Error::Invalid);
        }
        let i = (x + self.geo.origin[0]).floor();
        let j = (self.geo.size[1] - (y + self.geo.origin[1])).floor();
        if i < 0. || j < 0. || i >= self.width as f64 || j >= self.height as f64 {
            Ok(255)
        } else {
            Ok(cells[j as usize * self.width + i as usize])
        }
    }
    pub fn is_young(&self, x: f64, y: f64) -> Result<bool, Error> {
        match self.young {
            Young::Absent => {
                if !coordinate(x, y) {
                    return Err(Error::Invalid);
                }
                Ok(false)
            }
            Young::Cells(cells) => Ok(self.lookup(cells, x, y)? > 127),
        }
    }
}

/// Exact geo.ts rng (Mulberry32). Local tree seed42 and spatial seeds are not
/// the host's SessionRandom; source short-circuit draw order remains significant.
#[derive(Clone, Copy, Debug)]
pub struct Random(u32);
impl Random {
    pub fn new(seed: u32) -> Self {
        Self(seed)
    }
    pub fn next_unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        (t ^ (t >> 14)) as f64 / 4294967296.
    }
}
/// Source integer lattice seed. Inputs are integer map-lattice coordinates;
/// imul/xor truncations are preserved even for negative cells.
pub fn lattice_seed(i: i32, j: i32, salt: u32) -> u32 {
    (i as u32).wrapping_mul(73856093) ^ (j as u32).wrapping_mul(19349663) ^ salt
}
pub fn value_noise(x: f64, y: f64, cell: f64, salt: u32) -> Result<f64, Error> {
    if !coordinate(x, y) || !cell.is_finite() || cell <= 0. || cell > 1e6 {
        return Err(Error::Invalid);
    }
    let gx = x / cell;
    let gy = y / cell;
    // Source integer hashing has a precise ToInt32 domain. Refuse ranges where
    // a public arbitrary tiny cell would exceed the qualified integer lattice.
    if gx.abs() > i32::MAX as f64 - 2. || gy.abs() > i32::MAX as f64 - 2. {
        return Err(Error::Limit);
    }
    let i = gx.floor() as i32;
    let j = gy.floor() as i32;
    let fx = gx - i as f64;
    let fy = gy - j as f64;
    let sx = fx * fx * (3. - 2. * fx);
    let sy = fy * fy * (3. - 2. * fy);
    let h = |a: i32, b: i32| {
        let mut n = (a as u32)
            .wrapping_mul(374761393)
            .wrapping_add((b as u32).wrapping_mul(668265263))
            .wrapping_add(salt);
        n = (n ^ (n >> 13)).wrapping_mul(1274126177);
        (n ^ (n >> 16)) as f64 / 4294967296.
    };
    let top = h(i, j) + (h(i + 1, j) - h(i, j)) * sx;
    let bottom = h(i, j + 1) + (h(i + 1, j + 1) - h(i, j + 1)) * sx;
    Ok(top + (bottom - top) * sy)
}
pub fn conifer(x: f64, y: f64, share: f64) -> Result<bool, Error> {
    if !coordinate(x, y) || !share.is_finite() || !(0. ..=1.).contains(&share) {
        return Err(Error::Invalid);
    }
    let seed = ((x * 8.).floor() as i32 as u32).wrapping_mul(19349663)
        ^ ((y * 8.).floor() as i32 as u32).wrapping_mul(83492791);
    Ok(Random::new(seed).next_unit() < share)
}

#[derive(Deserialize)]
pub struct Canopy {
    pub w: usize,
    pub h: usize,
    pub runs: String,
}
pub struct DecodedCanopy {
    geo: Geo,
    w: usize,
    h: usize,
    cells: Vec<u8>,
    work: u64,
}
impl DecodedCanopy {
    /// Canonical source runs: a band0..4 and two base36 length digits. Partial
    /// coverage remains zero-filled and an overrun is clamped exactly as source.
    /// Invalid/truncated encodings are refused, not silently repaired.
    pub fn decode(geo: Geo, input: &Canopy, limits: Limits) -> Result<Self, Error> {
        valid_limits(limits)?;
        if !geo.valid() || input.w == 0 || input.h == 0 {
            return Err(Error::Invalid);
        }
        let count = input.w.checked_mul(input.h).ok_or(Error::Limit)?;
        if input.w > 4096
            || input.h > 4096
            || count > limits.cells
            || count > limits.bytes
            || input.runs.len() > limits.cells.checked_mul(3).ok_or(Error::Limit)?
        {
            return Err(Error::Limit);
        }
        let runs = input.runs.as_bytes();
        if !runs.len().is_multiple_of(3) {
            return Err(Error::Invalid);
        }
        let digit = |b: u8| -> Result<usize, Error> {
            match b {
                b'0'..=b'9' => Ok((b - b'0') as usize),
                b'a'..=b'z' => Ok((b - b'a' + 10) as usize),
                b'A'..=b'Z' => Ok((b - b'A' + 10) as usize),
                _ => Err(Error::Invalid),
            }
        };
        let mut work = count as u64;
        // Validate all runs before allocating, even ones after a filled array.
        for run in runs.as_chunks::<3>().0 {
            if !(b'0'..=b'4').contains(&run[0]) {
                return Err(Error::Invalid);
            }
            digit(run[1])?;
            digit(run[2])?;
            work = work.checked_add(1).ok_or(Error::Limit)?;
        }
        if work > limits.work {
            return Err(Error::Limit);
        }
        let mut cells = Vec::new();
        cells
            .try_reserve_exact(count)
            .map_err(|_| Error::Allocation)?;
        cells.resize(count, 0);
        let mut at = 0usize;
        for run in runs.as_chunks::<3>().0 {
            if at >= count {
                break;
            }
            let n = digit(run[1])? * 36 + digit(run[2])?;
            let end = at.saturating_add(n).min(count);
            work = work.checked_add((end - at) as u64).ok_or(Error::Limit)?;
            if work > limits.work {
                return Err(Error::Limit);
            }
            cells[at..end].fill(run[0] - b'0');
            at = at.checked_add(n).ok_or(Error::Limit)?;
        }
        Ok(Self {
            geo,
            w: input.w,
            h: input.h,
            cells,
            work,
        })
    }
    pub fn cells(&self) -> &[u8] {
        &self.cells
    }
    pub fn work(&self) -> u64 {
        self.work
    }
    pub fn retained_bytes(&self) -> usize {
        self.cells.capacity()
    }
    pub fn standing(&self, x: f64, y: f64) -> Result<i8, Error> {
        if !coordinate(x, y) {
            return Err(Error::Invalid);
        }
        let i =
            (((x - (-self.geo.origin[0])) / 2.).floor().max(0.)).min((self.w - 1) as f64) as usize;
        let j =
            (((y - (-self.geo.origin[1])) / 2.).floor().max(0.)).min((self.h - 1) as f64) as usize;
        Ok(match self.cells[j * self.w + i] {
            0 => 0,
            1 => -1,
            v => v as i8 - 1,
        })
    }
}

fn on_track(t:&Tree,listed:bool,tracks:&[crate::static_tram::Rail],budget:&mut Budget)->Result<bool,Error>{
    for track in tracks {
        budget.take(1)?;
        let (clear,on)=match track.kind.as_str(){
            "rail"=>(3.5,2.2),"tram"=>(2.2,1.4),"funicular"=>(1.8,1.2),_=>continue,
        };
        let limit=if listed||t.radius<=0.{on}else{clear+0.5*t.radius};
        for pair in track.pts.windows(2){
            budget.take(1)?;
            if sop_core::network::seg_dist(t.x,t.y,pair[0],pair[1])<limit{return Ok(true);}
        }
    }
    Ok(false)
}
