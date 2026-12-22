//! Source furniture zone painting, placement and arrays. Complete source inputs
//! and native world/readiness admission remain explicit caller responsibilities.
pub use crate::{bounded::Polygon, raster::Geo};
mod placement;
pub(crate) use placement::{paved_conifers, prepare_grates};
mod zones;
pub use placement::{
    Height, Input, Line, Passage, Source, Walk, Zones, prepare_enabled, prepare_mapped_only,
};
pub(crate) use zones::prepare_complete_indexed;
pub use zones::{CompleteInput, PreparedZones, ZoneError, prepare_complete_enabled, prepare_zones};
pub mod models;
pub const KINDS: usize = 44;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Bench,
    Bin,
    Planter,
    BikeStand,
    ParkingMachine,
    Bollard,
    PostBox,
    Glass,
    ClearGlass,
    Paper,
    Plastic,
    Cartons,
    Metal,
    WallPostBox,
    Stolperstein,
    Cabinet,
    AdvertisingColumn,
    PosterCase,
    DrinkingFountain,
    TreeGrate,
    Billboard,
    DoubleBillboard,
    DogBags,
    BookBooth,
    LitBillboard,
    LitDoubleBillboard,
    ClockTwo,
    ClockThree,
    ClockFour,
    TicketMachine,
    TouchTicketMachine,
    Newsstand,
    ZBox,
    AlzaBox,
    TextileContainer,
    PublicTable,
    PublicChair,
    OccupiedPublicChair,
    Swing,
    SpringRider,
    Slide,
    Sandpit,
    BoatRider,
    /// A solid from native_bins::street_props, drawn from its own mesh bank.
    StreetProp,
}
impl TryFrom<u8> for Kind {
    type Error = Error;
    fn try_from(v: u8) -> Result<Self, Error> {
        Ok(match v {
            0 => Self::Bench,
            1 => Self::Bin,
            2 => Self::Planter,
            3 => Self::BikeStand,
            4 => Self::ParkingMachine,
            5 => Self::Bollard,
            6 => Self::PostBox,
            7 => Self::Glass,
            8 => Self::ClearGlass,
            9 => Self::Paper,
            10 => Self::Plastic,
            11 => Self::Cartons,
            12 => Self::Metal,
            13 => Self::WallPostBox,
            14 => Self::Stolperstein,
            15 => Self::Cabinet,
            16 => Self::AdvertisingColumn,
            17 => Self::PosterCase,
            18 => Self::DrinkingFountain,
            19 => Self::TreeGrate,
            20 => Self::Billboard,
            21 => Self::DoubleBillboard,
            22 => Self::DogBags,
            23 => Self::BookBooth,
            24 => Self::LitBillboard,
            25 => Self::LitDoubleBillboard,
            26 => Self::ClockTwo,
            27 => Self::ClockThree,
            28 => Self::ClockFour,
            29 => Self::TicketMachine,
            30 => Self::TouchTicketMachine,
            31 => Self::Newsstand,
            32 => Self::ZBox,
            33 => Self::AlzaBox,
            34 => Self::TextileContainer,
            35 => Self::PublicTable,
            36 => Self::PublicChair,
            37 => Self::OccupiedPublicChair,
            38 => Self::Swing,
            39 => Self::SpringRider,
            40 => Self::Slide,
            41 => Self::Sandpit,
            42 => Self::BoatRider,
            43 => Self::StreetProp,
            _ => return Err(Error::Invalid),
        })
    }
}
/// Actual source local-x/local-z half footprints, without collision padding.
pub const SIZE: [[f64; 2]; KINDS] = [
    [0.95, 0.42],
    [0.32, 0.32],
    [0.65, 0.65],
    [0.05, 0.40],
    [0.24, 0.18],
    [0.12, 0.12],
    [0.2, 0.16],
    [0.66, 0.66],
    [0.66, 0.66],
    [0.70, 0.56],
    [0.70, 0.56],
    [0.70, 0.56],
    [0.70, 0.56],
    [0.18, 0.12],
    [0.05, 0.05],
    [0.42, 0.2],
    [0.62, 0.62],
    [0.62, 0.1],
    [0.2, 0.2],
    [0.6, 0.6],
    [0.46,0.40],[0.46,0.40],[0.17,0.10],[0.47,0.44],[0.46,0.40],[0.46,0.40],
    [0.15,0.15],[0.15,0.15],[0.15,0.15],[0.32,0.23],[0.34,0.25],[1.60,1.02],
    [1.50,0.34],[1.84,0.39],[0.57,0.55],[0.31,0.31],[0.23,0.26],[0.26,0.43],
    [1.47,0.92],[0.65,0.22],[1.65,0.38],[1.475,1.205],[0.70,0.26],[0.69,0.11],
];
impl Kind {
    pub fn size(self) -> [f64; 2] {
        SIZE[self as usize]
    }
    pub fn flat(self) -> bool {
        matches!(self, Self::Stolperstein | Self::TreeGrate | Self::Sandpit)
    }
    pub fn knockable(self) -> bool {
        matches!(
            self,
            Self::Bench
                | Self::Bin
                | Self::Paper
                | Self::Plastic
                | Self::Cartons
                | Self::Metal
                | Self::PosterCase
                | Self::Glass
                | Self::ClearGlass
                | Self::BikeStand
                | Self::ParkingMachine
                | Self::Cabinet
                | Self::Bollard
                | Self::PostBox
                | Self::Planter
        )
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub kind: Kind,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub angle: f64,
    pub size: Option<[f64;2]>,
    pub slope: Option<[f64; 2]>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Limit,
    Allocation,
    Unready,
    NonfiniteOutput,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Invalid => "invalid source furniture input",
            Self::Limit => "furniture preparation resource limit",
            Self::Allocation => "furniture preparation allocation failed",
            Self::Unready => "furniture source data unavailable",
            Self::NonfiniteOutput => "source furniture contains nonfinite native data",
        })
    }
}
impl std::error::Error for Error {}
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub cells: usize,
    pub vertices: usize,
    pub contours: usize,
    pub polygons: usize,
    pub segments: usize,
    pub reserved: usize,
    pub mapped: usize,
    pub spots: usize,
    pub bytes: usize,
    pub work: u64,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            cells: 16 * 1024 * 1024,
            vertices: 131072,
            contours: 16384,
            polygons: 4096,
            segments: 65536,
            reserved: 65536,
            mapped: 65536,
            spots: 65536,
            bytes: 128 * 1024 * 1024,
            work: 100_000_000,
        }
    }
}
fn valid_limits(l: Limits) -> Result<(), Error> {
    let m = Limits::default();
    if l.cells > m.cells
        || l.vertices > m.vertices
        || l.contours > m.contours
        || l.polygons > m.polygons
        || l.segments > m.segments
        || l.reserved > m.reserved
        || l.mapped > m.mapped
        || l.spots > m.spots
        || l.bytes > m.bytes
        || l.work > m.work
    {
        Err(Error::Limit)
    } else {
        Ok(())
    }
}
pub struct Output {
    pub spots: Vec<Spot>,
    pub matrices: [Vec<[f32; 16]>; KINDS],
    pub work: u64,
}
/// Explicit mapped-only stage: never proof that inferred furniture/tree zones exist.
pub struct MappedOutput(Output, usize, Vec<u32>);
impl MappedOutput {
    pub(crate) fn into_indexed(self)->(Output,Vec<u32>){(self.0,self.2)}
    pub fn spots(&self) -> &[Spot] {
        &self.0.spots
    }
    pub fn matrices(&self) -> &[Vec<[f32; 16]>; KINDS] {
        &self.0.matrices
    }
    /// Accepted input ordinals remain meaningful even when a post box
    /// moves to the wall or two mapped rows have identical coordinates.
    pub fn source_indices(&self) -> &[u32] {
        &self.2
    }
    pub fn retained_bytes(&self) -> usize {
        self.0.retained_bytes() + std::mem::size_of::<Vec<u32>>() + self.2.capacity()*4
    }
    pub fn validate_native_data(&self) -> Result<(), Error> {
        self.0.validate_native_data()
    }
    pub fn work(&self) -> u64 {
        self.0.work
    }
    pub fn preparation_bytes(&self) -> usize {
        self.1
    }
}
impl Output {
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.spots.capacity() * std::mem::size_of::<Spot>()
            + self
                .matrices
                .iter()
                .map(|v| v.capacity() * 64)
                .sum::<usize>()
    }
    /// Data-only admission. Success does not certify assets, world/raster readiness
    /// or publication. Source CPU NaN/Inf values are retained until this check.
    pub fn validate_native_data(&self) -> Result<(), Error> {
        let hard = Limits::default();
        if self.spots.len() > hard.spots
            || self.matrices.iter().any(|v| v.len() > hard.spots)
            || self.retained_bytes() > hard.bytes
        {
            return Err(Error::Limit);
        }
        let mut counts = [0usize; KINDS];
        for p in &self.spots {
            counts[p.kind as usize] += 1;
            if [p.x, p.y, p.z, p.angle]
                .into_iter()
                .chain(p.slope.into_iter().flatten())
                .any(|v| !v.is_finite())
            {
                return Err(Error::NonfiniteOutput);
            }
        }
        for (v, count) in self.matrices.iter().zip(counts) {
            if v.len() != count {
                return Err(Error::Invalid);
            }
            if v.iter().flatten().any(|v| !v.is_finite()) {
                return Err(Error::NonfiniteOutput);
            }
        }
        Ok(())
    }
}
pub(super) struct Budget {
    limits: Limits,
    work: u64,
    bytes: usize,
}
impl Budget {
    fn new(limits: Limits) -> Result<Self, Error> {
        valid_limits(limits)?;
        Ok(Self {
            limits,
            work: 0,
            bytes: 0,
        })
    }
    fn take(&mut self, n: usize) -> Result<(), Error> {
        self.work = self
            .work
            .checked_add(n as u64)
            .filter(|n| *n <= self.limits.work)
            .ok_or(Error::Limit)?;
        Ok(())
    }
    fn bytes(&mut self, n: usize) -> Result<(), Error> {
        self.bytes = self
            .bytes
            .checked_add(n)
            .filter(|n| *n <= self.limits.bytes)
            .ok_or(Error::Limit)?;
        Ok(())
    }
    fn vector<T>(&mut self, n: usize) -> Result<Vec<T>, Error> {
        self.bytes(
            n.checked_mul(std::mem::size_of::<T>())
                .ok_or(Error::Limit)?,
        )?;
        let mut v = Vec::new();
        v.try_reserve_exact(n).map_err(|_| Error::Allocation)?;
        Ok(v)
    }
    fn push<T>(&mut self, v: &mut Vec<T>, value: T, maximum: usize) -> Result<(), Error> {
        self.take(1)?;
        if v.len() >= maximum {
            return Err(Error::Limit);
        }
        if v.len() == v.capacity() {
            let next = v.capacity().saturating_mul(2).max(16).min(maximum);
            self.bytes(
                (next - v.capacity())
                    .checked_mul(std::mem::size_of::<T>())
                    .ok_or(Error::Limit)?,
            )?;
            v.try_reserve_exact(next - v.len())
                .map_err(|_| Error::Allocation)?;
        }
        v.push(value);
        Ok(())
    }
}
fn spot_input(p: &Spot) -> bool {
    [p.x, p.y, p.angle]
        .into_iter()
        .all(|v| v.is_finite() && v.abs() <= 1e6)
}
/// Actual furnitureMatrices. Source z/slope NaN/Inf are preserved; callers must
/// use Output::validate_native_data before any native consumer can admit them.
pub fn furniture_matrices(
    spots: &[Spot],
    limits: Limits,
) -> Result<[Vec<[f32; 16]>; KINDS], Error> {
    let mut b = Budget::new(limits)?;
    if spots.len() > limits.spots {
        return Err(Error::Limit);
    }
    b.bytes(
        spots
            .len()
            .checked_mul(std::mem::size_of::<Spot>())
            .ok_or(Error::Limit)?,
    )?;
    pack(spots, &mut b)
}
fn pack(spots: &[Spot], b: &mut Budget) -> Result<[Vec<[f32; 16]>; KINDS], Error> {
    if spots.len() > b.limits.spots {
        return Err(Error::Limit);
    }
    b.bytes(std::mem::size_of::<[Vec<[f32; 16]>; KINDS]>())?;
    let mut counts = [0usize; KINDS];
    for p in spots {
        b.take(1)?;
        if !spot_input(p) {
            return Err(Error::Invalid);
        }
        counts[p.kind as usize] += 1;
    }
    let mut out = std::array::from_fn(|_| Vec::new());
    for (kind, count) in counts.into_iter().enumerate() {
        out[kind] = b.vector(count)?;
    }
    // Same pure makeRotationY/setPosition/shear arithmetic as Three r187. MIT
    // notice/source hashes are retained under rust/third_party/three.
    for p in spots {
        b.take(16)?;
        let c = p.angle.cos();
        let s = p.angle.sin();
        let mut m = [
            c,
            0.,
            -s,
            0.,
            0.,
            1.,
            0.,
            0.,
            s,
            0.,
            c,
            0.,
            p.x,
            p.z - 0.04,
            -p.y,
            1.,
        ];
        if let Some([w,d]) = p.size {
            let [hx,hz] = p.kind.size();
            m[0] *= w/hx;
            m[2] *= w/hx;
            m[8] *= d/hz;
            m[10] *= d/hz;
        }
        if let Some([east, north]) = p.slope {
            m[1] = east * m[0] - north * m[2];
            m[9] = east * m[8] - north * m[10];
        }
        out[p.kind as usize].push(m.map(|v| v as f32));
    }
    Ok(out)
}
/// Explicit actual source-disabled branch, never a fallback for missing inputs.
pub fn source_disabled(limits: Limits) -> Result<Output, Error> {
    let mut b = Budget::new(limits)?;
    b.bytes(std::mem::size_of::<Output>())?;
    let matrices = pack(&[], &mut b)?;
    Ok(Output {
        spots: Vec::new(),
        matrices,
        work: b.work,
    })
}

pub fn street_vertices()->anyhow::Result<Vec<u8>> {
    use std::io::Read;
    let mut bytes=Vec::with_capacity(models::BYTES+1);
    flate2::read::GzDecoder::new(&include_bytes!("../../../assets/street-furniture-v1.bin.gz")[..])
        .take(models::BYTES as u64+1).read_to_end(&mut bytes)?;
    anyhow::ensure!(bytes.len()==models::BYTES && crate::asset_hash::sha256(&bytes)==models::HASH,"street furniture source identity");
    Ok(bytes)
}