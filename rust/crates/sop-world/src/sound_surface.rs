//! Source sound geometry, prepared off-thread. No graph, support, weather or roof
//! authority is invented here. Readiness and source overrides are explicit.
use crate::bounded::Polygon;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
mod footing;
mod sound_patio;
mod tyre;
pub use tyre::{TyreLatch, tyre_surface_streets};
pub(crate) mod effective_areas;
const CELL: f64 = 16.0;
const MAX_POINTS: usize = 1_048_576;
const MAX_REFERENCES: usize = 1_048_576;
const QUERY_WORK: usize = 65_536;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Footing {
    Hard,
    Grass,
    Gravel,
    Snow,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TyreSurface {
    Asphalt,
    Setts,
    Pavers,
    Pavement,
}
pub fn surface_of(tag: Option<&str>) -> TyreSurface {
    match tag {
        Some("sett" | "cobblestone" | "unhewn_cobblestone") => TyreSurface::Setts,
        Some("paving_stones") => TyreSurface::Pavers,
        _ => TyreSurface::Asphalt,
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    Preparation,
    Tile,
    Support,
    GraphCoverage,
    RoofCoverage,
    Weather,
    Exposure,
    SourceOverrides,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Limit,
    Missing(Missing),
    Outside,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
type Result<T> = std::result::Result<T, Error>;
/// Caller has actually checked the relevant source preview/landmark inputs.
/// Neither status is inferred from raw tile JSON alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Override {
    Pending,
    CheckedNotAffected,
    Applied,
}
#[derive(Clone, Copy, Debug)]
pub struct EffectiveSource {
    pub bridge_preview: Override,
    pub hus_memorial: Override,
}
#[derive(Debug, Deserialize)]
struct ParkingSurface {
    rings: Polygon,
}
#[derive(Debug, Deserialize)]
pub struct SoundTile {
    #[serde(rename = "technicalLots")]
    technical_lots: Option<Vec<ParkingSurface>>,
    #[serde(skip)]
    pub(crate) solid: Vec<Polygon>,
    pub r#box: [f64; 4],
    pub areas: BTreeMap<String, Vec<Polygon>>,
    pub roads: BTreeMap<String, Vec<Polygon>>,
    #[serde(default)]
    pub patches: Patches,
    #[serde(default)]
    pub plots: Vec<Plot>,
    pub buildings: Vec<Building>,
    #[serde(default)]
    pub passages: Vec<Passage>,
}
#[derive(Debug, Default, Deserialize)]
pub struct Patches {
    pub paving: Option<Vec<Polygon>>,
    pub bed: Option<Vec<Polygon>>,
    pub pool: Option<Vec<Polygon>>,
}
#[derive(Debug, Deserialize)]
pub struct Plot {
    pub b: String,
    pub ring: Vec<[f64; 2]>,
    pub gate: Option<Vec<f64>>,
}
#[derive(Debug, Deserialize)]
pub struct Building {
    pub id: Option<String>,
    pub rings: Polygon,
    #[serde(default)]
    pub minh: f64,
}
#[derive(Debug, Deserialize)]
pub struct Passage {
    pub w: f64,
    pub pts: Vec<[f64; 2]>,
}
impl SoundTile {
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let raw = crate::unpack(bytes).map_err(|_| Error::Invalid)?;
        if raw.len() > 16 * 1024 * 1024 {
            return Err(Error::Limit);
        }
        // Preflight pointer-rich container counts before serde allocates DTOs.
        // serde still owns grammar validation; braces inside strings don't count.
        let (mut string, mut escape, mut depth, mut containers) = (false, false, 0usize, 0usize);
        for &b in &raw {
            if string {
                if escape {
                    escape = false
                } else if b == b'\\' {
                    escape = true
                } else if b == b'"' {
                    string = false
                }
            } else if b == b'"' {
                string = true
            } else if b == b'[' || b == b'{' {
                depth += 1;
                containers += 1;
                if depth > 64 || containers > 262_144 {
                    return Err(Error::Limit);
                }
            } else if b == b']' || b == b'}' {
                depth = depth.saturating_sub(1);
            }
        }
        let mut tile: Self = serde_json::from_slice(&raw).map_err(|_| Error::Invalid)?;
        // tiles.ts calls technicalParking before evaluating footSurfaces.
        // An explicitly empty lot list removes the old parking footprint.
        if let Some(lots) = tile.technical_lots.take() {
            tile.areas.insert("parking".into(), lots.into_iter().map(|lot| lot.rings).collect());
        }
        Ok(tile)
    }
    fn apply_patches(&mut self) -> Result<[bool;5]> {
        self.validate()?;
        let mut dry=Vec::new();let mut lush=Vec::new();
        for p in &self.plots {
            let h=sound_patio::hash(&format!("{}/lawn",p.b));
            if h<0.3 {dry.push(vec![p.ring.clone()]);}
            else if h>0.75 {lush.push(vec![p.ring.clone()]);}
        }
        let mut changed=[false,self.patches.bed.is_some(),self.patches.pool.is_some(),!dry.is_empty(),!lush.is_empty()];
        let mut patios = sound_patio::patios(self)?;
        if let Some(mut p) = self.patches.paving.take() {
            p.append(&mut patios);
            patios = p;
        }
        changed[0] = !patios.is_empty();
        if !patios.is_empty() {
            self.areas
                .entry("square".into())
                .or_default()
                .append(&mut patios);
        }
        if let Some(mut bed) = self.patches.bed.take() {
            self.areas
                .entry("worn".into())
                .or_default()
                .append(&mut bed);
        }
        if let Some(pool) = self.patches.pool.take() {
            self.areas.insert("pool".into(), pool);
        }
        if !dry.is_empty(){self.areas.insert("plot_dry".into(),dry);}
        if !lush.is_empty(){self.areas.insert("plot_lush".into(),lush);}
        // Both existing consumers may call this cold helper. Consumed Source
        // offers cannot append the same patio or patch a second time.
        self.plots.clear();
        Ok(changed)
    }
    fn validate(&self) -> Result<()> {
        if self.areas.len() + self.roads.len() > 1024
            || self.plots.len() > 65536
            || self.buildings.len() > 65536
            || self.passages.len() > 65536
        {
            return Err(Error::Limit);
        }
        if self
            .areas
            .keys()
            .chain(self.roads.keys())
            .any(|s| s.len() > 4096)
            || self.plots.iter().any(|p| p.b.len() > 4096)
            || self
                .buildings
                .iter()
                .any(|b| b.id.as_ref().is_some_and(|s| s.len() > 4096))
        {
            return Err(Error::Limit);
        }
        if !self.r#box.iter().all(|v| v.is_finite() && v.abs() <= 1e9)
            || self.r#box[0] >= self.r#box[2]
            || self.r#box[1] >= self.r#box[3]
        {
            return Err(Error::Invalid);
        }
        let mut points = 0usize;
        let mut rings = 0usize;
        let mut ring = |r: &[[f64; 2]]| -> Result<()> {
            points = points.saturating_add(r.len());
            rings += 1;
            if points > MAX_POINTS || rings > 262144 {
                return Err(Error::Limit);
            }
            if r.iter().flatten().any(|v| !v.is_finite() || v.abs() > 1e9) {
                return Err(Error::Invalid);
            }
            Ok(())
        };
        for polygon in self
            .areas
            .values()
            .chain(self.roads.values())
            .flatten()
            .chain(self.solid.iter())
            .chain(self.patches.paving.iter().flatten())
            .chain(self.patches.bed.iter().flatten())
            .chain(self.patches.pool.iter().flatten())
            .chain(self.buildings.iter().map(|b| &b.rings))
        {
            if polygon.is_empty() {
                return Err(Error::Invalid);
            }
            for r in polygon {
                ring(r)?;
            }
        }
        for plot in &self.plots {
            ring(&plot.ring)?;
            if plot.gate.as_ref().is_some_and(|g| {
                g.len() < 2 || g.len() > 8 || g.iter().any(|v| !v.is_finite() || v.abs() > 1e9)
            }) {
                return Err(Error::Invalid);
            }
        }
        for passage in &self.passages {
            ring(&passage.pts)?;
            if !passage.w.is_finite() || !(0.0..=1000.0).contains(&passage.w) {
                return Err(Error::Invalid);
            }
        }
        if self.buildings.iter().any(|b| !b.minh.is_finite()) {
            return Err(Error::Invalid);
        }
        Ok(())
    }
}
fn distance(x: f64, y: f64) -> f64 {
    let x = x.abs();
    let y = y.abs();
    let m = x.max(y);
    if m == 0.0 {
        0.0
    } else {
        let a = x / m;
        let b = y / m;
        (a * a + b * b).sqrt() * m
    }
}
fn valid_point(x: f64, y: f64) -> bool {
    x.is_finite() && y.is_finite() && x.abs() <= 1e9 && y.abs() <= 1e9
}
// The last point in the previous block is the first edge's other end.
// Crossing is possible only for min_y <= y < max_y, even on a vertex.
const EDGE_BLOCK: usize = 16;
const LONG_RING: usize = 64;
fn y_ranges(ring: &[[f64; 2]], ranges: &mut Vec<[f64; 2]>) -> Result<()> {
    if ring.len() < LONG_RING {
        return Ok(());
    }
    ranges.try_reserve(ring.len().div_ceil(EDGE_BLOCK)).map_err(|_| Error::Limit)?;
    let mut last = ring[ring.len() - 1][1];
    for points in ring.chunks(EDGE_BLOCK) {
        let (mut lo, mut hi) = (last, last);
        for &[_, y] in points {
            lo = lo.min(y);
            hi = hi.max(y);
            last = y;
        }
        ranges.push([lo, hi]);
    }
    Ok(())
}

#[inline]
fn crossings(x: f64, y: f64, mut last: [f64; 2], points: &[[f64; 2]]) -> bool {
    let mut inside = false;
    for &[xi, yi] in points {
        let [xj, yj] = last;
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        last = [xi, yi];
    }
    inside
}

fn in_ring(x: f64, y: f64, ring: &[[f64; 2]]) -> bool {
    ring.last().is_some_and(|&last| crossings(x, y, last, ring))
}

fn in_outer(x: f64, y: f64, ring: &[[f64; 2]], ranges: &[[f64; 2]]) -> bool {
    if ranges.is_empty() {
        return in_ring(x, y, ring);
    }
    debug_assert_eq!(ranges.len(), ring.len().div_ceil(EDGE_BLOCK));
    let mut inside = false;
    let mut last = ring[ring.len() - 1];
    for (points, &[lo, hi]) in ring.chunks(EDGE_BLOCK).zip(ranges) {
        if y >= lo && y < hi {
            inside ^= crossings(x, y, last, points);
        }
        last = points[points.len() - 1];
    }
    inside
}
fn spend(work: &mut usize, n: usize) -> Result<()> {
    *work = work.saturating_add(n);
    if *work > QUERY_WORK {
        Err(Error::Limit)
    } else {
        Ok(())
    }
}
fn on_polygon(x: f64, y: f64, p: &Polygon, work: &mut usize) -> Result<bool> {
    on_indexed_polygon(x, y, p, &[], work)
}
fn on_indexed_polygon(
    x: f64, y: f64, p: &Polygon, ranges: &[[f64; 2]], work: &mut usize,
) -> Result<bool> {
    // Preserve the same input guard and original hole order.
    spend(work, p[0].len())?;
    if !in_outer(x, y, &p[0], ranges) {
        return Ok(false);
    }
    for r in &p[1..] {
        spend(work, r.len())?;
        if in_ring(x, y, r) {
            return Ok(false);
        }
    }
    Ok(true)
}
fn box_of(points: impl Iterator<Item = [f64; 2]>) -> [f64; 4] {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for [x, y] in points {
        b[0] = b[0].min(x);
        b[1] = b[1].min(y);
        b[2] = b[2].max(x);
        b[3] = b[3].max(y);
    }
    b
}
fn cell(v: f64) -> i64 {
    (v / CELL).floor() as i64
}
#[derive(Default)]
struct Bins {
    bins: BTreeMap<(i64, i64), Vec<usize>>,
    references: usize,
}
impl Bins {
    fn add(&mut self, b: [f64; 4], id: usize) -> Result<()> {
        if b[0] > b[2] || b[1] > b[3] {
            return Ok(());
        }
        let lo = [cell(b[0]), cell(b[1])];
        let hi = [cell(b[2]), cell(b[3])];
        let n = ((hi[0] - lo[0] + 1) as usize)
            .checked_mul((hi[1] - lo[1] + 1) as usize)
            .ok_or(Error::Limit)?;
        self.references = self.references.saturating_add(n);
        if self.references > MAX_REFERENCES {
            return Err(Error::Limit);
        }
        for i in lo[0]..=hi[0] {
            for j in lo[1]..=hi[1] {
                self.bins.entry((i, j)).or_default().push(id);
            }
        }
        Ok(())
    }
    fn at(&self, x: f64, y: f64) -> &[usize] {
        self.bins
            .get(&(cell(x), cell(y)))
            .map_or(&[], Vec::as_slice)
    }
    fn retained_bytes(&self) -> usize {
        self.bins
            .values()
            .map(|v| v.capacity() * std::mem::size_of::<usize>() + 96)
            .sum()
    }
}
struct Region {
    y_start: u32,
    polygon: Polygon,
    bounds: [f64; 4],
    sound: Footing,
    /// Trees stand close: little grass grows under them.
    wood: bool,
}
#[derive(Default)]
struct Regions {
    regions: Vec<Region>,
    ranges: Vec<[f64; 2]>,
    bins: Bins,
}
impl Regions {
    fn add(&mut self, polygon: Polygon, sound: Footing) -> Result<()> {
        self.add_wood(polygon, sound, false)
    }
    fn add_wood(&mut self, polygon: Polygon, sound: Footing, wood: bool) -> Result<()> {
        let bounds = box_of(polygon[0].iter().copied());
        self.bins.add(bounds, self.regions.len())?;
        let y_start = u32::try_from(self.ranges.len()).map_err(|_| Error::Limit)?;
        y_ranges(&polygon[0], &mut self.ranges)?;
        self.regions.push(Region {
            y_start,
            polygon,
            bounds,
            sound,
            wood,
        });
        Ok(())
    }
    fn at(&self, x: f64, y: f64, work: &mut usize) -> Result<Option<Footing>> {
        Ok(self.region(x, y, work)?.map(|r| r.sound))
    }
    fn region(&self, x: f64, y: f64, work: &mut usize) -> Result<Option<&Region>> {
        for &i in self.bins.at(x, y) {
            spend(work, 1)?;
            let r = &self.regions[i];
            let b = r.bounds;
            if x >= b[0]
                && x <= b[2]
                && y >= b[1]
                && y <= b[3]
            {
                let n = r.polygon[0].len();
                let ranges = if n < LONG_RING {
                    &[][..]
                } else {
                    let start = r.y_start as usize;
                    &self.ranges[start..start + n.div_ceil(EDGE_BLOCK)]
                };
                if on_indexed_polygon(x, y, &r.polygon, ranges, work)? {
                    return Ok(Some(r));
                }
            }
        }
        Ok(None)
    }
    fn retained_bytes(&self) -> usize {
        self.regions.capacity() * std::mem::size_of::<Region>()
            + self.ranges.capacity() * std::mem::size_of::<[f64; 2]>()
            + self.bins.retained_bytes()
            + self
                .regions
                .iter()
                .map(|r| {
                    r.polygon.capacity() * std::mem::size_of::<Vec<[f64; 2]>>()
                        + r.polygon.iter().map(|r| r.capacity() * 16).sum::<usize>()
                })
                .sum::<usize>()
    }
}
#[derive(Clone, Copy)]
struct Segment {
    a: [f64; 2],
    b: [f64; 2],
    radius: f64,
}
pub struct PreparedTile {
    bounds: [f64; 4],
    foot: Regions,
    caps: footing::Caps,
    raised: Regions,
    passages: Vec<Segment>,
    passage_bins: Bins,
}
impl PreparedTile {
    pub fn prepare(mut tile: SoundTile, source: EffectiveSource) -> Result<Self> {
        if source.bridge_preview == Override::Pending || source.hus_memorial == Override::Pending {
            return Err(Error::Missing(Missing::SourceOverrides));
        }
        tile.validate()?;
        tile.apply_patches()?;
        let caps = footing::Caps::prepare(&tile)?;
        let mut foot = Regions::default();
        for p in tile.solid { foot.add(p, Footing::Hard)?; }
        fn add(
            out: &mut Regions,
            map: &mut BTreeMap<String, Vec<Polygon>>,
            keys: &str,
            sound: Footing,
        ) -> Result<()> {
            for key in keys.split(' ') {
                if let Some(polys) = map.remove(key) {
                    for p in polys {
                        out.add_wood(p, sound, matches!(key, "wood" | "dtm_wood" | "cover_wood"))?;
                    }
                }
            }
            Ok(())
        }
        for (keys, sound) in [
            ("trambed", Footing::Gravel),
            ("road sett pavement pavement_asphalt path", Footing::Hard),
            ("dirt", Footing::Gravel),
        ] {
            add(&mut foot, &mut tile.roads, keys, sound)?;
        }
        for (keys, sound) in [
            ("parking", Footing::Hard),
            ("square_loose", Footing::Gravel),
            ("square square_setts square_asphalt pool", Footing::Hard),
            ("pitch", Footing::Grass),
            ("pitch_turf", Footing::Grass),
            ("pitch_red pitch_green pitch_blue pitch_grey", Footing::Hard),
            ("pitch_clay", Footing::Gravel),
            ("pitch_play", Footing::Hard),
            ("pitch_sand", Footing::Gravel),
            ("pitch_tartan", Footing::Hard),
            ("pitch_site", Footing::Grass),
            ("orchard wood wood_clearing", Footing::Grass),
            ("worn_edge worn ipr_bed", Footing::Gravel),
            (
                "meadow park lawn garden ipr_lawn ipr_grove ipr_meadow ipr_shrubs",
                Footing::Grass,
            ),
            ("cover_asphalt cover_paving cover_concrete", Footing::Hard),
            ("cover_gravel cover_dirt", Footing::Gravel),
            (
                "cover_grass cover_wood verge dtm_green dtm_garden dtm_wood dtm_pitch field",
                Footing::Grass,
            ),
            ("ballast bare", Footing::Gravel),
        ] {
            add(&mut foot, &mut tile.areas, keys, sound)?;
        }
        let mut this = Self {
            bounds: tile.r#box,
            foot,
            caps,
            raised: Regions::default(),
            passages: Vec::new(),
            passage_bins: Bins::default(),
        };
        for b in tile.buildings {
            if b.minh >= 3.0 {
                this.raised.add(b.rings, Footing::Hard)?;
            }
        }
        for passage in tile.passages {
            for p in passage.pts.windows(2) {
                let r = passage.w / 2.0 + 0.5;
                let b = box_of(p.iter().copied());
                this.passage_bins.add(
                    [b[0] - r, b[1] - r, b[2] + r, b[3] + r],
                    this.passages.len(),
                )?;
                this.passages.push(Segment {
                    a: p[0],
                    b: p[1],
                    radius: r,
                });
            }
        }
        if this.retained_bytes() > crate::MAX_ASSET_BYTES {
            return Err(Error::Limit);
        }
        Ok(this)
    }
    fn check(&self, x: f64, y: f64) -> Result<()> {
        if !valid_point(x, y) {
            return Err(Error::Invalid);
        }
        if x < self.bounds[0] || y < self.bounds[1] || x >= self.bounds[2] || y >= self.bounds[3] {
            return Err(Error::Outside);
        }
        Ok(())
    }
    fn passage(&self, x: f64, y: f64, work: &mut usize) -> Result<bool> {
        for &id in self.passage_bins.at(x, y) {
            spend(work, 1)?;
            let s = self.passages[id];
            let dx = s.b[0] - s.a[0];
            let dy = s.b[1] - s.a[1];
            let den = dx * dx + dy * dy;
            let u = (((x - s.a[0]) * dx + (y - s.a[1]) * dy) / if den == 0.0 { 1.0 } else { den })
                .clamp(0.0, 1.0);
            if distance(s.a[0] + dx * u - x, s.a[1] + dy * u - y) < s.radius {
                return Ok(true);
            }
        }
        Ok(self.raised.at(x, y, work)?.is_some())
    }
    pub fn passage_at(&self, x: f64, y: f64) -> Result<bool> {
        self.check(x, y)?;
        self.passage(x, y, &mut 0)
    }
    /// A grass card must start in a grass region. Paths, hard surfaces
    /// and caps can only remove candidates. Inspect at most four bins,
    /// keeping the full sampler at tile edges or for an uncertain query.
    pub fn may_have_grass(&self, [x, y]: [f64; 2], half_width: f64) -> bool {
        let [x0, y0, x1, y1] = [x - half_width, y - half_width, x + half_width, y + half_width];
        if !(0.0..=CELL * 0.5).contains(&half_width)
            || self.check(x0, y0).is_err() || self.check(x1, y1).is_err()
        {
            return true;
        }
        for i in cell(x0)..=cell(x1) {
            for j in cell(y0)..=cell(y1) {
                if let Some(bin) = self.foot.bins.bins.get(&(i, j)) {
                    for &index in bin {
                        let r = &self.foot.regions[index];
                        let [a, b, c, d] = r.bounds;
                        if r.sound == Footing::Grass && a <= x1 && b <= y1 && c >= x0 && d >= y0 {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    /// Caller owns actual layer/support admission; this does not select a level.
    pub fn foot_surface(&self, x: f64, y: f64, level: i32, support_ready: bool) -> Result<Footing> {
        self.check(x, y)?;
        if !support_ready {
            return Err(Error::Missing(Missing::Support));
        }
        let mut work = 0;
        if level != 0 || self.passage(x, y, &mut work)? {
            return Ok(Footing::Hard);
        }
        let surface = self.foot.at(x, y, &mut work)?.unwrap_or(Footing::Hard);
        if surface == Footing::Grass && self.caps.covers(x, y, &mut work)? {
            return Ok(Footing::Hard);
        }
        Ok(surface)
    }
    /// Whether this is mapped as a wood.
    pub fn wood_at(&self, x: f64, y: f64) -> Result<bool> {
        self.check(x, y)?;
        Ok(self.foot.region(x, y, &mut 0)?.is_some_and(|r| r.wood))
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.foot.retained_bytes()
            + self.caps.bytes()
            + self.raised.retained_bytes()
            + self.passage_bins.retained_bytes()
            + self.passages.capacity() * std::mem::size_of::<Segment>()
    }
}
/// Source candidates, already directed/offset/admitted by the owning DriveGraph,
/// in source edgesNear tile/receipt order. Complete 20m coverage is caller-owned.
pub fn tyre_surface<'a>(
    x: f64,
    y: f64,
    coverage_ready: bool,
    edges: impl IntoIterator<Item = &'a sop_core::network::DriveEdge>,
) -> Result<TyreSurface> {
    if !valid_point(x, y) {
        return Err(Error::Invalid);
    }
    if !coverage_ready {
        return Err(Error::Missing(Missing::GraphCoverage));
    }
    let mut best = None;
    let mut best_d = f64::INFINITY;
    let mut work = 0;
    for edge in edges {
        spend(&mut work, edge.path().pts().len())?;
        let path = edge.path();
        let d = sop_core::network::project(path, x, y, 0.0, path.length()).d
            - edge.raw().width / 2.0
            - (edge.lane_offset()-edge.middle()).abs();
        if d < best_d {
            best_d = d;
            best = Some(edge);
        }
    }
    Ok(best
        .filter(|_| best_d < 1.0)
        .map_or(TyreSurface::Pavement, |e| {
            surface_of(e.raw().surface.as_deref())
        }))
}
pub fn snow_footing(surface: Footing, cover: f64, cleared: f64) -> Result<Footing> {
    if !cover.is_finite() || !cleared.is_finite() {
        return Err(Error::Invalid);
    }
    Ok(
        if cover
            * if surface == Footing::Hard {
                1.0 - 0.9 * cleared
            } else {
                1.0
            }
            > 0.48
        {
            Footing::Snow
        } else {
            surface
        },
    )
}
/// Main contact override after an admitted support sample. Missing weather or
/// exposure is never a fabricated dry/unsheltered value. Perch comes from actor.
pub fn contact_footing(
    base: Footing,
    perch: f64,
    mesh_y: f64,
    weather: Option<(f64, f64)>,
    rain_surface: Option<f64>,
) -> Result<Footing> {
    if !perch.is_finite() || !mesh_y.is_finite() {
        return Err(Error::Invalid);
    }
    let (cover, cleared) = weather.ok_or(Error::Missing(Missing::Weather))?;
    if !cover.is_finite() || !cleared.is_finite() {
        return Err(Error::Invalid);
    }
    let base = if perch > 0.25 { Footing::Hard } else { base };
    if cover > 0.48 {
        let ceiling = rain_surface.ok_or(Error::Missing(Missing::Exposure))?;
        if ceiling.is_nan() {
            return Err(Error::Invalid);
        }
        if ceiling < mesh_y + 1.0 {
            return snow_footing(base, cover, cleared);
        }
    }
    Ok(base)
}
/// One member of the Source 3x3 home-tile roof cohort, as its host classified
/// it. Absence outside the actual Source map is not missing data.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RoofMember {
    /// The cell is outside the Source map: no roof contributor exists there.
    OutOfDomain,
    /// Every contributor of this map tile is authenticated and ready: its own
    /// top at the point (-Infinity = it has none there).
    Ready(f64),
    /// In the map but not a current, authenticated, ready owner.
    Missing,
}
/// Native precipitation_roof over the home cell's 3x3 neighbourhood, in its
/// order: the highest owned top of the in-domain members. Known empty
/// (-Infinity) only when every in-domain member is ready; any missing member
/// or an invalid top (NaN or +Infinity; a ready top is finite or -Infinity)
/// is Missing(RoofCoverage), never a guessed open sky.
pub fn roof_cohort(home: [i32; 2], mut member: impl FnMut([i32; 2]) -> RoofMember) -> Result<f64> {
    let mut top = f64::NEG_INFINITY;
    for i in home[0].saturating_sub(1)..=home[0].saturating_add(1) {
        for j in home[1].saturating_sub(1)..=home[1].saturating_add(1) {
            match member([i, j]) {
                RoofMember::OutOfDomain => {}
                RoofMember::Ready(h) if h.is_finite() || h == f64::NEG_INFINITY => {
                    top = top.max(h);
                }
                RoofMember::Ready(_) | RoofMember::Missing => {
                    return Err(Error::Missing(Missing::RoofCoverage));
                }
            }
        }
    }
    Ok(top)
}
/// Order-independent revision of the resident roof owners (tile, generation,
/// ready): the browser's `PassageSample::joined`. A bounded 64-bit cache
/// key, not a unique proof: admission, retirement, regeneration or readiness
/// changes alter it except on a hash collision. Epoch transitions reset the
/// PassageCache independently of this key.
pub fn cohort_revision(owners: impl IntoIterator<Item = ([i32; 2], u64, bool)>) -> u64 {
    owners.into_iter().fold(0u64, |sum, ([i, j], generation, ready)| {
        let id = ((u64::from(i as u32) << 32) | u64::from(j as u32))
            ^ generation.wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ u64::from(ready).wrapping_mul(0xd6e8_feb8_6659_fd93);
        sum.wrapping_add(id.wrapping_mul(0xbf58_476d_1ce4_e5b9) | 1)
    })
}
#[derive(Clone, Copy, Debug)]
pub struct PassageSample {
    pub x: f64,
    pub y: f64,
    pub mesh_y: f64,
    pub joined: u64,
}
pub struct PassageCache {
    sample: Option<PassageSample>,
    altitude: f64,
    amount: f64,
}
impl Default for PassageCache {
    fn default() -> Self {
        Self {
            sample: None,
            altitude: f64::INFINITY,
            amount: 0.0,
        }
    }
}
impl PassageCache {
    /// Roof callback must qualify source tileAt + 3x3 ownership + every source
    /// roof/landmark representation. Known -Infinity differs from unavailable.
    pub fn sample(
        &mut self,
        input: PassageSample,
        mut passage: impl FnMut(f64, f64) -> Result<bool>,
        mut roof: impl FnMut(f64, f64) -> Result<f64>,
    ) -> Result<f64> {
        if !valid_point(input.x, input.y) || !input.mesh_y.is_finite() {
            return Err(Error::Invalid);
        }
        let head = input.mesh_y + 1.75;
        if self.sample.is_some_and(|s| {
            s.joined == input.joined
                && (head - self.altitude).abs() < 0.6
                && distance(input.x - s.x, input.y - s.y) < 0.65
        }) {
            return Ok(self.amount);
        }
        let mut amount = 0.0;
        if passage(input.x, input.y)? {
            let central = roof(input.x, input.y)?;
            if central.is_nan() {
                return Err(Error::Invalid);
            }
            if central > head + 0.25 {
                let mut enclosed = 0;
                for (dx, dy) in [(3.0, 0.0), (-3.0, 0.0), (0.0, 3.0), (0.0, -3.0)] {
                    let h = roof(input.x + dx, input.y + dy)?;
                    if h.is_nan() {
                        return Err(Error::Invalid);
                    }
                    if h > head + 0.25 {
                        enclosed += 1;
                    }
                }
                amount = 0.5 + f64::from(enclosed) * 0.125;
            }
        }
        self.sample = Some(input);
        self.altitude = head;
        self.amount = amount;
        Ok(amount)
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grass_patch_rejection_preserves_edges_and_ambiguous_tiles() {
        let raw = br#"{"box":[-48,-48,48,48],"areas":{"lawn":[[[[-17,-17],[-16,-17],[-16,-16],[-17,-16]]]]},"roads":{},"buildings":[]}"#;
        let tile = PreparedTile::prepare(SoundTile::decode(raw).unwrap(), EffectiveSource {
            bridge_preview: Override::CheckedNotAffected,
            hus_memorial: Override::CheckedNotAffected,
        }).unwrap();
        assert_eq!(tile.foot_surface(-16.5, -16.5, 0, true).unwrap(), Footing::Grass);
        // Straddles both 16 m grid boundaries. Inclusive contact must
        // still run the sampler even if there is no interior overlap.
        assert!(tile.may_have_grass([-14., -14.], 3.));
        assert!(tile.may_have_grass([-13., -13.], 3.));
        assert!(!tile.may_have_grass([-12.9, -13.], 3.));
        assert!(!tile.may_have_grass([6., 6.], 3.));
        assert!(tile.may_have_grass([45., 6.], 3.));
        assert!(tile.may_have_grass([f64::NAN, 6.], 3.));
        assert!(tile.may_have_grass([6., 6.], CELL));
    }
    #[test]
    fn large_footing_keeps_closing_edges_vertices_holes_and_query_budget() {
        let mut layer = Regions::default();
        for n in [63, 64, 65, 143] {
            let outer = (0..n).map(|i| {
                let t = (i as f64) * std::f64::consts::TAU / (n as f64);
                [10. * t.sin(), (10. * t.cos()).round()]
            }).collect::<Vec<_>>();
            let hole = vec![[-2., -2.], [2., -2.], [0., 2.]];
            let offset = f64::from(n) * 32.;
            let mut poly = vec![outer, hole];
            for v in poly.iter_mut().flatten() { v[0] += offset; }
            layer.add(poly.clone(), Footing::Grass).unwrap();
            for [x, y] in poly.iter().flatten().copied().chain(
                (-22..=22).flat_map(|x| (-22..=22).map(move |y| [offset + x as f64 * 0.5, y as f64 * 0.5])),
            ) {
                let want = on_polygon(x, y, &poly, &mut 0).unwrap();
                assert_eq!(layer.at(x, y, &mut 0).unwrap(), want.then_some(Footing::Grass));
            }
            assert_eq!(layer.at(offset, 0., &mut (QUERY_WORK - n as usize)), Err(Error::Limit));
        }
    }

    #[test]
    fn actual_source_generated_patio_vertices_are_exact() {
        let f: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/sound-surface.json"))
                .unwrap();
        let mut count = 0;
        for c in f["captures"].as_array().unwrap() {
            let tile = SoundTile::decode(&serde_json::to_vec(&c["tile"]).unwrap()).unwrap();
            let actual = sound_patio::patios(&tile).unwrap();
            count += actual.len();
            assert_eq!(
                serde_json::to_value(actual).unwrap(),
                c["patios"],
                "{}",
                c["name"]
            );
        }
        assert_eq!(count, 26);
    }
}
