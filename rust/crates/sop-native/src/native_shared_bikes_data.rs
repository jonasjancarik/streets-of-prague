//! Complete ordered actual bikes.json inputs. No stocking/RNG/actor admission.
use serde::{
    Deserialize, Deserializer,
    de::{self, SeqAccess, Visitor},
};
use sop_core::{
    money::js_round,
    network::{GraphBudget, GraphMemory, NetworkError},
    pricing::{PricingPlan, Segment, rental_cost},
};
use sop_world::{MapIndex, asset_hash::sha256};
use std::{
    fmt,
    marker::PhantomData,
    mem::size_of,
    sync::{Arc, Weak},
};
pub const MAX_BYTES: usize = 1024 * 1024;
const DECODE_BYTES: usize = 16 * 1024 * 1024;
const CELL: f64 = 200.;
#[derive(Debug)]
pub enum Error {
    Cancelled,
    Limit(&'static str),
    Unsupported(&'static str),
    Graph(NetworkError),
    Json { line: usize, column: usize },
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("shared-bike catalogue cancelled"),
            Self::Limit(s) => write!(f, "shared-bike catalogue limit: {s}"),
            Self::Unsupported(s) => write!(f, "shared-bike catalogue unsupported: {s}"),
            Self::Graph(e) => write!(f, "shared-bike catalogue budget: {e}"),
            Self::Json { line, column } => {
                write!(f, "shared-bike catalogue JSON at {line}:{column}")
            }
        }
    }
}
impl std::error::Error for Error {}
struct Text<const N: usize>(String);
impl<'de, const N: usize> Deserialize<'de> for Text<N> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Read<const N: usize>;
        impl<const N: usize> Visitor<'_> for Read<N> {
            type Value = Text<N>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "bounded source text")
            }
            fn visit_str<E: de::Error>(self, s: &str) -> Result<Self::Value, E> {
                if s.len() > N {
                    return Err(E::custom("bike text limit"));
                }
                let mut out = String::new();
                out.try_reserve_exact(s.len())
                    .map_err(|_| E::custom("bike text allocation"))?;
                if out.capacity() > N * 2 + 8 {
                    return Err(E::custom("bike text capacity"));
                }
                out.push_str(s);
                Ok(Text(out))
            }
        }
        d.deserialize_str(Read::<N>)
    }
}
struct Rows<T, const N: usize>(Vec<T>);
impl<T, const N: usize> Default for Rows<T, N> {
    fn default() -> Self {
        Self(Vec::new())
    }
}
impl<'de, T: Deserialize<'de>, const N: usize> Deserialize<'de> for Rows<T, N> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Read<T, const N: usize>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>, const N: usize> Visitor<'de> for Read<T, N> {
            type Value = Rows<T, N>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "complete bounded source array")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Self::Value, A::Error> {
                let mut out = Vec::new();
                loop {
                    if out.len() == N {
                        if a.next_element::<de::IgnoredAny>()?.is_some() {
                            return Err(de::Error::custom("bike array limit"));
                        }
                        break;
                    }
                    let Some(v) = a.next_element()? else { break };
                    out.try_reserve(1)
                        .map_err(|_| de::Error::custom("bike array allocation"))?;
                    if out.capacity() > N * 2 {
                        return Err(de::Error::custom("bike array capacity"));
                    }
                    out.push(v);
                }
                Ok(Rows(out))
            }
        }
        d.deserialize_seq(Read::<T, N>(PhantomData))
    }
}
#[derive(Deserialize)]
struct RawSegment {
    start: f64,
    interval: f64,
    rate: f64,
    end: Option<f64>,
}
#[derive(Deserialize)]
struct RawPlan {
    price: f64,
    #[serde(default)]
    per_min_pricing: Rows<RawSegment, 64>,
}
#[derive(Deserialize)]
struct RawSystem {
    id: Text<256>,
    name: Text<256>,
    colour: Text<64>,
    plans: Rows<RawPlan, 32>,
}
#[derive(Deserialize)]
struct Raw {
    systems: Rows<RawSystem, 16>,
    stations: Rows<(f64, f64, usize, f64, Text<256>, Text<256>), 4096>,
}
pub struct System {
    pub id: String,
    pub name: String,
    pub colour: String,
    pub plans: Vec<PricingPlan>,
}
impl System {
    pub fn plan(&self) -> Option<&PricingPlan> {
        self.plans
            .iter()
            .find(|p| !p.segments.is_empty())
            .or_else(|| self.plans.first())
    }
}
pub struct Station {
    pub x: f64,
    pub y: f64,
    pub system: usize,
    pub capacity: f64,
    pub id: String,
    pub name: String,
    pub initial_left: f64,
}
#[derive(Clone, Copy)]
struct CellEntry {
    i: i32,
    j: i32,
    row: usize,
}
pub struct Catalogue {
    map: Weak<MapIndex>,
    budget: GraphBudget,
    digest: [u8; 32],
    systems: Vec<System>,
    stations: Vec<Station>,
    cells: Vec<CellEntry>,
    bytes: usize,
    _memory: GraphMemory,
}
fn good_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
}
/// Source Math.imul FNV over JS UTF16 code units, not UTF8 bytes.
pub fn station_hash(id: &str) -> f64 {
    let mut h = 2166136261u32;
    for c in id.encode_utf16() {
        h = (h ^ u32::from(c)).wrapping_mul(16777619);
    }
    f64::from(h) / 4294967296.
}
impl Catalogue {
    pub fn prepare(
        index: &Arc<MapIndex>,
        encoded: &[u8],
        budget: &GraphBudget,
        cancel: &mut impl FnMut() -> bool,
    ) -> Result<Arc<Self>, Error> {
        if cancel() {
            return Err(Error::Cancelled);
        }
        if encoded.len() > MAX_BYTES {
            return Err(Error::Limit("encoded bikes.json"));
        }
        // Streaming schema visitors reject row/text/segment excess BEFORE growth.
        // This reservation overlaps input, serde scratch, old/new Vec capacities
        // and final publication; it is logical accounting, not an RSS claim.
        let stage = budget.reserve_memory(DECODE_BYTES).map_err(Error::Graph)?;
        let raw: Raw = serde_json::from_slice(encoded).map_err(|e| {
            let detail = e.to_string();
            if detail.starts_with("bike text ") || detail.starts_with("bike array ") {
                Error::Limit("bounded bike schema visitor")
            } else {
                Error::Json {
                    line: e.line(),
                    column: e.column(),
                }
            }
        })?;
        if cancel() {
            return Err(Error::Cancelled);
        }
        let mut systems = Vec::new();
        systems
            .try_reserve_exact(raw.systems.0.len())
            .map_err(|_| Error::Limit("systems allocation"))?;
        for s in raw.systems.0 {
            if !good_hex(&s.colour.0) {
                return Err(Error::Unsupported("operator source CSS colour"));
            }
            let mut plans = Vec::new();
            plans
                .try_reserve_exact(s.plans.0.len())
                .map_err(|_| Error::Limit("plans allocation"))?;
            for p in s.plans.0 {
                let mut segments = Vec::new();
                segments
                    .try_reserve_exact(p.per_min_pricing.0.len())
                    .map_err(|_| Error::Limit("segments allocation"))?;
                for s in p.per_min_pricing.0 {
                    segments.push(Segment {
                        start: s.start,
                        interval: s.interval,
                        rate: s.rate,
                        end: s.end,
                    });
                }
                let p = PricingPlan {
                    price: p.price,
                    segments,
                };
                rental_cost(Some(&p), 0.)
                    .map_err(|_| Error::Unsupported("actual operator tariff"))?;
                plans.push(p);
            }
            systems.push(System {
                id: s.id.0,
                name: s.name.0,
                colour: s.colour.0,
                plans,
            });
        }
        let mut stations = Vec::new();
        let mut cells = Vec::new();
        stations
            .try_reserve_exact(raw.stations.0.len())
            .map_err(|_| Error::Limit("stations allocation"))?;
        cells
            .try_reserve_exact(raw.stations.0.len())
            .map_err(|_| Error::Limit("station grid allocation"))?;
        for (row, (x, y, system, capacity, id, name)) in raw.stations.0.into_iter().enumerate() {
            if row % 128 == 0 && cancel() {
                return Err(Error::Cancelled);
            }
            if ![x, y]
                .into_iter()
                .all(|v| v.is_finite() && v.abs() <= 10_000_000.)
                || system >= systems.len()
                || !capacity.is_finite()
                || capacity < 0.
                || id.0.is_empty()
            {
                return Err(Error::Unsupported("source station row"));
            }
            let initial_left = js_round(
                if capacity == 0. { 4. } else { capacity } * (0.33 + 0.47 * station_hash(&id.0)),
            )
            .max(1.);
            cells.push(CellEntry {
                i: (x / CELL).floor() as i32,
                j: (y / CELL).floor() as i32,
                row,
            });
            stations.push(Station {
                x,
                y,
                system,
                capacity,
                id: id.0,
                name: name.0,
                initial_left,
            });
        }
        cells.sort_unstable_by_key(|c| (c.i, c.j, c.row));
        let mut bytes = size_of::<Self>()
            + systems.capacity() * size_of::<System>()
            + stations.capacity() * size_of::<Station>()
            + cells.capacity() * size_of::<CellEntry>();
        for s in &systems {
            bytes += s.id.capacity()
                + s.name.capacity()
                + s.colour.capacity()
                + s.plans.capacity() * size_of::<PricingPlan>();
            for p in &s.plans {
                bytes += p.segments.capacity() * size_of::<Segment>();
            }
        }
        for s in &stations {
            bytes += s.id.capacity() + s.name.capacity();
        }
        if bytes > 8 * 1024 * 1024 {
            return Err(Error::Limit("retained source catalogue"));
        }
        if cancel() {
            return Err(Error::Cancelled);
        }
        let memory = budget.reserve_memory(bytes).map_err(Error::Graph)?;
        let result = Arc::new(Self {
            map: Arc::downgrade(index),
            budget: budget.clone(),
            digest: sha256(encoded),
            systems,
            stations,
            cells,
            bytes,
            _memory: memory,
        });
        drop(stage);
        Ok(result)
    }
    pub fn systems(&self) -> &[System] {
        &self.systems
    }
    pub fn stations(&self) -> &[Station] {
        &self.stations
    }
    pub fn owns_map(&self, index: &Arc<MapIndex>) -> bool {
        self.map.ptr_eq(&Arc::downgrade(index)) && self.map.strong_count() > 0
    }
    pub fn owns_budget(&self, budget: &GraphBudget) -> bool {
        self.budget.same_owner(budget)
    }
    pub fn retained_bytes(&self) -> usize {
        self.bytes
    }
    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }
    /// Actual Source i-major,j-minor cells, each retaining input row insertion
    /// order, and strict radius. No distance sorting or identity deduplication.
    pub fn near(
        &self,
        x: f64,
        y: f64,
        r: f64,
        mut visit: impl FnMut(usize, &Station),
    ) -> Result<(), Error> {
        if ![x, y, r].into_iter().all(f64::is_finite)
            || x.abs() > 1e7
            || y.abs() > 1e7
            || !(0. ..=300.).contains(&r)
        {
            return Err(Error::Unsupported("station query"));
        }
        for i in ((x - r) / CELL).floor() as i32..=((x + r) / CELL).floor() as i32 {
            for j in ((y - r) / CELL).floor() as i32..=((y + r) / CELL).floor() as i32 {
                let at = self.cells.partition_point(|c| (c.i, c.j) < (i, j));
                for c in &self.cells[at..] {
                    if (c.i, c.j) != (i, j) {
                        break;
                    }
                    let s = &self.stations[c.row];
                    if (s.x - x).hypot(s.y - y) < r {
                        visit(c.row, s)
                    }
                }
            }
        }
        Ok(())
    }
    pub fn returned_at(&self, system: usize, point: [f64; 2]) -> Result<Option<usize>, Error> {
        let mut first = None;
        self.near(point[0], point[1], 25., |row, s| {
            if first.is_none() && s.system == system {
                first = Some(row)
            }
        })?;
        Ok(first)
    }
    pub fn abandonment_fee(&self, system: usize, point: [f64; 2]) -> Result<f64, Error> {
        if system >= self.systems.len() || !point.into_iter().all(f64::is_finite) {
            return Err(Error::Unsupported("actual abandoned bike"));
        }
        let mut d = f64::INFINITY;
        for s in &self.stations {
            if s.system == system {
                d = d.min((s.x - point[0]).hypot(s.y - point[1]));
            }
        }
        Ok(if d > 3000. { 1000. } else { 500. })
    }
}
