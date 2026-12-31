//! Authored static tram tracks, declared road/pedestrian deck finishes and paint.
//! No tram movement,
//! support rewrite, rigid contact or railway/funicular substitution.
mod decks;
mod border;
pub(crate) mod streets;
mod formed;
mod joints;
mod survey;
mod finish;
mod geometry;
mod paint;
mod railway;
mod rail_profile;
mod rail_runs;
pub use rail_profile::Reach;
#[cfg(not(target_arch="wasm32"))]
mod station;
#[cfg(not(target_arch="wasm32"))]
pub(crate) use station::station_ground;
use crate::{bounded::{Polygon, World}, streaming::TileId};
use anyhow::{Context, Result, ensure};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
#[derive(Debug, serde::Deserialize)]
pub struct Rail {
    pub kind: String,
    pub pts: Vec<[f64; 2]>,
}
pub(crate) fn gravel(roads: &std::collections::BTreeMap<String, Vec<Polygon>>) -> (&[Polygon], &[Polygon]) {
    let bed = roads.get("bed_gravel").or_else(|| roads.get("trambed"));
    (bed.map_or(&[], Vec::as_slice), roads.get("raised_gravel").map_or(&[], Vec::as_slice))
}
const CROSSING_RADIUS: f64 = 1.65;
// Keep a walker's shoulders out of the swept path even where the
// smoothed service route runs slightly off the mapped rail centre.
pub(crate) const WALKING_RADIUS: f64 = CROSSING_RADIUS + 0.25;

// The portion beyond a tile cut is stored in the neighbour. The
// native survey also ships its first ten metres with the owning tile,
// so a walker just inside the boundary need not wait for streaming.
fn tram_lines<'a>(rails: &'a [Rail], nearby: &'a [Vec<[f64; 2]>]) -> impl Iterator<Item = &'a [[f64; 2]]> {
    rails.iter().filter(|r| r.kind == "tram").map(|r| r.pts.as_slice())
        .chain(nearby.iter().map(Vec::as_slice))
}

impl crate::TileMetadata {
    fn tram_lines_at(&self, x: f64, y: f64, level: i32) -> impl Iterator<Item = &[[f64; 2]]> {
        let [a, b, u, v] = self.r#box;
        let edge = (x - a).min(u - x).min(y - b).min(v - y);
        // Some underpasses exist only in the deck survey. Conversely,
        // a bridge can also appear in the plan view. Use its own axis
        // at height, leaving the level check to exclude the street below.
        let rails = if level == 0 { self.rails.as_deref().unwrap_or_default() } else { &[] };
        let nearby = if level == 0 && edge <= WALKING_RADIUS { self.nearby_trams.as_slice() } else { &[] };
        tram_lines(rails, nearby).chain(self.deck_rails.iter().flatten()
            .filter(move |r| r.level == level).map(|r| r.pts.as_slice()))
    }

    pub(crate) fn tram_axis(&self, x: f64, y: f64, level: i32) -> Option<sop_core::play::TramTrack> {
        Rail::track(self.tram_lines_at(x, y, level), x, y)
    }

    pub(crate) fn crosses_tram(&self, x: f64, y: f64, level: i32, along: [f64; 2]) -> bool {
        self.tram_lines_at(x, y, level).any(|line| Rail::crosses(line, x, y, along))
    }
}

/// Cheap rejection for the many points between road crossings. A
/// streamed tile is immutable. Mark the *whole* expanded AABB used
/// by crosses_lane, including both ends and the seam with a neighbour.
/// Collisions in this 128-byte table only cost an extra exact query.
pub(crate) struct LaneCells {
    origin: [f64; 2],
    scale: [f64; 2],
    rows: [u32; 32],
}

impl LaneCells {
    pub(crate) fn new(
        bounds: [f64; 4], rails: &[Rail], nearby: &[Vec<[f64; 2]>], decks: &[DeckRail],
    ) -> Option<Self> {
        let [x, y, u, v] = bounds;
        if (rails.is_empty() && nearby.is_empty() && decks.is_empty()) || !(x < u && y < v) || !bounds.iter().all(|n| n.is_finite()) {
            return None;
        }
        let mut cells = Self {
            origin: [x, y],
            scale: [32. / (u - x), 32. / (v - y)],
            rows: [0; 32],
        };
        for line in tram_lines(rails, nearby).chain(decks.iter().map(|r| r.pts.as_slice())) {
            for pair in line.windows(2) {
                let ([a, b], [c, d]) = (pair[0], pair[1]);
                if ![a, b, c, d].iter().all(|n| n.is_finite()) {
                    return None;
                }
                let [left, first] = cells.index(a.min(c) - WALKING_RADIUS, b.min(d) - WALKING_RADIUS);
                let [right, last] = cells.index(a.max(c) + WALKING_RADIUS, b.max(d) + WALKING_RADIUS);
                let mask = (u32::MAX << left) & (u32::MAX >> (31 - right));
                for row in &mut cells.rows[first..=last] {
                    *row |= mask;
                }
            }
        }
        Some(cells)
    }

    fn index(&self, x: f64, y: f64) -> [usize; 2] {
        let column = ((x - self.origin[0]) * self.scale[0]) as usize;
        let row = ((y - self.origin[1]) * self.scale[1]) as usize;
        [column.min(31), row.min(31)]
    }

    pub(crate) fn near(&self, x: f64, y: f64) -> bool {
        let [i, j] = self.index(x, y);
        self.rows[j] & (1 << i) != 0
    }
}

impl Rail {
    /// Keep a road junction clear of queues. Cars following a shared
    /// tram lane are ordinary longitudinal traffic, including on bends.
    pub fn crosses_lane(&self, x: f64, y: f64, along: [f64; 2]) -> bool {
        self.kind == "tram" && Self::crosses(&self.pts, x, y, along)
    }

    fn crosses(pts: &[[f64; 2]], x: f64, y: f64, along: [f64; 2]) -> bool {
        pts.windows(2).any(|p| Self::project(p, x, y, Some(along)).is_some())
    }

    fn track<'a>(
        lines: impl Iterator<Item = &'a [[f64; 2]]>,
        x: f64,
        y: f64,
    ) -> Option<sop_core::play::TramTrack> {
        let (_, [dx, dy], side) = lines.flat_map(|p| p.windows(2))
            .filter_map(|p| Self::project(p, x, y, None))
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        let inv = (dx * dx + dy * dy).sqrt().recip();
        Some(sop_core::play::TramTrack {
            along: [dx * inv, dy * inv],
            side: side * inv,
        })
    }

    // Use the same axis, inclusive endpoints and degenerate segment
    // test for drivers and pedestrians. Normalise only the closest hit.
    #[inline]
    fn project(
        p: &[[f64; 2]], x: f64, y: f64, lane: Option<[f64; 2]>,
    ) -> Option<(f64, [f64; 2], f64)> {
        let radius = if lane.is_some() { CROSSING_RADIUS } else { WALKING_RADIUS };
        let ([a, b], [u, v]) = (p[0], p[1]);
        if x < a.min(u) - radius || x > a.max(u) + radius
            || y < b.min(v) - radius || y > b.max(v) + radius
        {
            return None;
        }
        let (dx, dy) = (u - a, v - b);
        let d2 = dx * dx + dy * dy;
        if d2 < 1e-8 { return None; }
        if let Some([fx, fy]) = lane {
            let cross = fx * dy - fy * dx;
            if cross * cross < 0.25 * d2 { return None; }
        }
        let t = (((x - a) * dx + (y - b) * dy) / d2).clamp(0., 1.);
        let (ex, ey) = (x - a - dx * t, y - b - dy * t);
        let distance = ex * ex + ey * ey;
        (distance <= radius * radius).then_some((distance, [dx, dy], ex * dy - ey * dx))
    }
}
#[derive(Clone, Debug, serde::Deserialize)]
pub struct DeckRail {
    pub level: i32,
    pub pts: Vec<[f64; 2]>,
}
impl DeckRail {
    pub(crate) fn distance(&self, x: f64, y: f64) -> f64 {
        self.pts.windows(2).map(|pair| {
            let [ax,ay] = pair[0];
            let dx = pair[1][0] - ax;
            let dy = pair[1][1] - ay;
            let len2 = dx*dx + dy*dy;
            let k = if len2 == 0. { 0. } else {
                (((x-ax)*dx + (y-ay)*dy) / len2).clamp(0.,1.)
            };
            (x-ax-dx*k).hypot(y-ay-dy*k)
        }).fold(f64::INFINITY, f64::min)
    }
}
#[derive(Clone, Debug, serde::Deserialize)]
pub struct StationDeckTracks {
    #[serde(default)]
    pub rails: Vec<Vec<[f64;2]>>,
    #[serde(default)]
    pub platforms: Vec<crate::bounded::Polygon>,
    #[serde(default, rename="platformEdges")]
    pub platform_edges: Vec<Vec<[f64;2]>>,
    #[serde(default, rename = "bridgeTracks")]
    pub bridge_tracks: Option<Vec<DeckRail>>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Request {
    #[default]
    Unrequested,
    Requested,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub coordinate: f32,
}
const _: () = assert!(size_of::<Vertex>() == 16);
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[repr(u8)]
pub enum Kind {
    Rail,
    Trambed,
    DeckMosaic,
    DeckAsphalt,
    DeckKerb,
    SurveyPavement,
    SurveyRoad,
    Paint,
    DeckBallast,
    DeckSteel,
    StationBed,
    StationSleeper,
    StationSteel,
    SurveyGrass,
    SurveyBallast,
    SurveyBase,
    Tie,
    RailFoot,
    CrossingPanel,
    RailHead,
    SurveyRail,
    LiftDeck, LiftBed, LiftTies, LiftHead,
    GroundBed, GroundTies, GroundHead, ServiceBed, FormationBed, MouthFloor, EndCurtain, PathBorder,
}
impl Kind {
    pub fn railway(self) -> bool {
        matches!(self, Self::DeckBallast | Self::DeckSteel | Self::StationBed | Self::StationSleeper | Self::StationSteel)
    }
}
pub struct Part {
    pub vertices: Vec<Vertex>,
    /// Source held paint offsets (east, minus north, real strip width), measured
    /// after final ground finishing. Other families do not allocate this stream.
    pub hold: Option<Vec<[f32; 3]>>,
    /// Deck vertices may use the full u16 address space. The narrowing
    /// conversion validates every index against its actual part.
    pub indices: Vec<u16>,
    pub bounds: [[f32; 3]; 2],
    pub kind: Kind,
    /// Source finishBridgeStone walk indices precede the unchanged asphalt rest.
    pub charles_setts:usize,
    pub level: i32,
    pub order: i32,
    pub top_only: bool,
}
impl Part {
    fn direct(&self)->bool{self.level!=0||!matches!(self.kind,Kind::Rail|Kind::Trambed)}
    pub fn bytes(&self) -> usize {
        self.vertices.len() * 16
            + (self.indices.len() * 2).div_ceil(4) * 4
            + self.hold.as_ref().map_or(0, |h| h.len() * 12)
    }
    pub fn retained_bytes(&self) -> usize {
        self.vertices.capacity() * 16
            + self.indices.capacity() * 2
            + self.hold.as_ref().map_or(0, |h| h.capacity() * 12)
    }
}
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub struct Stats {
    pub lines: usize,
    pub deck_spans: usize,
    pub decks: usize,
    pub parts: usize,
    pub vertices: usize,
    pub indices: usize,
    pub work: u64,
    pub preparation_peak: usize,
    pub retained_bytes: usize,
    pub mask_bytes: usize,
    pub plain_decks: usize,
    pub road_decks: usize,
    pub paint_dashed: usize,
    pub paint_solid: usize,
    pub held_vertices: usize,
    pub terrain_fallback_samples: usize,
}
pub struct Prepared {
    world: Weak<World>,
    pub tile: TileId,
    pub source_digest: [u8; 32],
    pub parts: Vec<Part>,
    pub stats: Stats,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    world: usize,
    tile: TileId,
    digest: [u8; 32],
}
impl Prepared {
    pub fn identity(&self) -> Identity {
        Identity {
            world: self.world.as_ptr() as usize,
            tile: self.tile,
            digest: self.source_digest,
        }
    }
    pub fn is_live(&self) -> bool {
        self.world.strong_count() > 0
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.parts.capacity() * size_of::<Part>()
            + self.parts.iter().map(Part::retained_bytes).sum::<usize>()
            + 128
            + self.parts.len() * PAGE_PART_ALLOWANCE
    }
    pub fn upload_parts(&self) -> usize {
        self.parts.iter().filter(|p| p.direct()).count()
    }
    pub fn upload_part(&self, at: usize) -> Result<&Part> {
        self.parts
            .iter()
            .filter(|p| p.direct())
            .nth(at)
            .context("static tram deck upload part")
    }
    pub fn upload_part_bytes(&self, at: usize) -> Result<usize> {
        let p = self.upload_part(at)?;
        let mut n = p.bytes();
        if p.level!=0 && !self
            .parts
            .iter()
            .filter(|p| p.direct())
            .take(at)
            .any(|q| q.level == p.level)
        {
            let world = self
                .world
                .upgrade()
                .context("static tram upload World retired")?;
            let mask = self.mask(&world, p)?.context("static tram upload mask")?;
            n += mask.cells.len() + 16;
        }
        Ok(n)
    }
    pub fn gpu_bytes(&self) -> usize {
        self.parts
            .iter()
            .filter(|p| p.direct())
            .map(Part::bytes)
            .sum::<usize>()
            + self.stats.mask_bytes
    }
    pub fn check(&self, world: &Arc<World>, digest: [u8; 32]) -> Result<()> {
        ensure!(
            self.world.ptr_eq(&Arc::downgrade(world)) && self.source_digest == digest,
            "static tram foreign/retired source"
        );
        Ok(())
    }
    /// Upload borrows the actual already-charged mask. No copied CPU raster or
    /// hidden strong World owner is retained by this presentation receipt.
    pub fn mask<'a>(
        &self,
        world: &'a Arc<World>,
        part: &Part,
    ) -> Result<Option<&'a crate::levels::Mask>> {
        self.check(world, self.source_digest)?;
        if part.level == 0 {
            return Ok(None);
        }
        let i = world.tiles[0]
            .metadata
            .structures
            .iter()
            .position(|s| s.level == part.level)
            .context("static tram source mask level")?;
        Ok(Some(
            &world
                .declared_level(i)
                .context("static tram source mask")?
                .0
                .mask,
        ))
    }
}
#[cfg(test)]
mod tests;
pub const PREPARATION_BYTES: usize = 32 * 1024 * 1024;
pub const OUTPUT_BYTES: usize = 2 * 1024 * 1024;
pub const WORK: u64 = 10_000_000;
pub const PAGE_PART_ALLOWANCE: usize = 384;
#[derive(Clone, Copy)]
pub struct Budget {
    pub preparation_bytes: usize,
    pub retained_bytes: usize,
}
pub(super) struct Meter<'a> {
    pub budget: Budget,
    profile: crate::ground_work::Profile,
    pub stats: Stats,
    pub cancel: &'a dyn Fn() -> bool,
    pub external_bytes: usize,
}
impl Meter<'_> {
    fn native(&self) -> bool {
        self.profile != crate::ground_work::Profile::Shared
    }
    fn work_limit(&self) -> u64 {
        if self.native() { crate::facade_shade::SLICE_WORK * crate::facade_shade::MAX_SLICES } else { WORK }
    }
    fn output_limit(&self) -> usize {
        // The extra capacity can only come from the already admitted worker.
        // Its retained result transfers at cost into the same shared tile cache.
        let hard = if self.native() { self.budget.preparation_bytes } else { OUTPUT_BYTES };
        hard.min(self.budget.retained_bytes)
    }
    fn work(&mut self, n: u64) -> Result<()> {
        ensure!(!(self.cancel)(), "static tram cancelled");
        self.stats.work = self
            .stats
            .work
            .checked_add(n)
            .context("static tram work overflow")?;
        ensure!(self.stats.work <= self.work_limit(), "static tram work limit");
        Ok(())
    }
    fn phase(&mut self, n: usize) -> Result<()> {
        let n = n
            .checked_add(self.external_bytes)
            .context("deck preparation overlap overflow")?;
        self.stats.preparation_peak = self.stats.preparation_peak.max(n);
        ensure!(
            n <= self.budget.preparation_bytes,
            "static tram phase limit"
        );
        Ok(())
    }
}
#[cfg(not(target_arch="wasm32"))]
impl Prepared {
    pub(crate) fn drape_paint(&mut self, chunks:&[crate::chunks::Chunk], budget:Budget, cancel:&dyn Fn()->bool,profile:crate::ground_work::Profile)->Result<()> {
        if profile != crate::ground_work::Profile::Shared {
            let work=crate::bounded::physics::deck_paint(self,chunks,budget.preparation_bytes,cancel)?;
            let mut meter=Meter{profile,budget,stats:self.stats,cancel,external_bytes:0};
            meter.work(work as u64)?;
            self.stats=meter.stats;
        }
        Ok(())
    }
}
pub fn prepare(
    world: &Arc<World>,
    digest: [u8; 32],
    budget: Budget,
    cancel: &dyn Fn() -> bool,
) -> Result<Prepared> {
    prepare_with_profile(world, digest, budget, cancel, crate::ground_work::Profile::Shared)
}

pub(crate) fn prepare_with_profile(
    world: &Arc<World>,
    digest: [u8; 32],
    budget: Budget,
    cancel: &dyn Fn() -> bool,
    profile: crate::ground_work::Profile,
) -> Result<Prepared> {
    ensure!(
        budget.preparation_bytes <= PREPARATION_BYTES,
        "static tram preparation bound"
    );
    ensure!(world.tiles.len() == 1, "static tram single actual tile");
    let t = &world.tiles[0].metadata;
    let mut m = Meter {
        profile,
        budget,
        stats: Stats::default(),
        cancel,
        external_bytes: 0,
    };
    let rails = t
        .rails
        .as_deref()
        .context("static tram source rails field absent")?;
    ensure!(
        t.drive.len() <= 4096
            && t.drive
                .iter()
                .map(|e| e.pts.len() + e.levels.as_ref().map_or(0, Vec::len) * 2)
                .sum::<usize>()
                <= 32768,
        "static tram bounded deck road input"
    );
    let points = rails.iter().map(|r| r.pts.len()).sum::<usize>()
        + t.deck_rails
            .as_ref()
            .map_or(0, |v| v.iter().map(|r| r.pts.len()).sum());
    ensure!(
        rails.len() <= 4096
            && t.deck_rails.as_ref().is_none_or(|r| r.len() <= 4096)
            && points <= 32768,
        "static tram source count limit"
    );
    ensure!(
        rails
            .iter()
            .flat_map(|r| &r.pts)
            .chain(t.deck_rails.iter().flatten().flat_map(|r| &r.pts))
            .flatten()
            .all(|v| v.is_finite() && v.abs() <= 1e6),
        "static tram finite source"
    );
    m.work(points as u64)?;
    let lines = rails
        .iter()
        .filter(|r| r.kind == "tram")
        .map(|r| r.pts.as_slice())
        .collect::<Vec<_>>();
    m.stats.lines = lines.len();
    let mut out = Prepared {
        world: Arc::downgrade(world),
        tile: TileId(t.i, t.j),
        source_digest: digest,
        parts: Vec::new(),
        stats: Stats::default(),
    };
    let (gravel, raised) = gravel(&t.roads);
    let [ballasted,inset]=formed::split(&world.tram_parts.down,gravel,raised,&mut m)?;
    m.external_bytes=[&ballasted,&inset].iter().map(|lines|lines.capacity()*size_of::<Vec<[f64;2]>>()+lines.iter().map(|l|l.capacity()*16).sum::<usize>()).sum();
    m.phase(out.retained_bytes())?;
    let joints = joints::Joints::new(&ballasted, &inset, &t.nearby_trams, &world.tram_parts.decks, &mut m)?;
    if !inset.is_empty() {
        let ground=inset.iter().map(Vec::as_slice).collect::<Vec<_>>();
        let g = geometry::joined_ribbons(&ground, &[[-0.648, -0.792], [0.648, 0.792]], true, Some(&joints), &mut m)?;
        finish::append(&mut out, world, g, Kind::Rail, None, -919, &mut m)?;
    }
    formed::append(&ballasted,world,&mut out,&mut m,Some(&joints),-917)?;
    drop((ballasted,inset));
    m.external_bytes=joints.bytes();
    // The classified street layers already emit bed_gravel in the
    // ordered road mesh, clipped against the same cuts as the R1 face.
    // Reprojecting it on top would add a second, uncut ballast surface.
    // Older maps still supply their dedicated trambed projection.
    if !t.roads.contains_key("bed_gravel") && !gravel.is_empty() {
        let polys=gravel;
        let g = geometry::polygons(polys, &mut m)?;
        finish::append(&mut out, world, g, Kind::Trambed, None, -927, &mut m)?;
    }
    let green=t.roads.get("bed_grass").map_or(&[][..],Vec::as_slice);
    formed::kerbs(gravel,green,world,&mut out,&mut m)?;
    border::append(world,&mut out,&mut m)?;
    let runs=rail_runs::runs(world,&mut m)?;
    m.external_bytes+=runs.bytes();
    m.phase(out.retained_bytes())?;
    rail_runs::prepare(world,&runs,&mut out,&mut m)?;
    decks::prepare(&mut out, world, &runs.spans,&joints,&mut m)?;
    drop(joints);
    m.external_bytes=runs.bytes();
    out.parts.sort_by_key(|p| p.order);
    let mut mask_levels = Vec::new();
    for p in &out.parts {
        let mut upload = p.bytes();
        if p.level != 0 && !mask_levels.contains(&p.level) {
            let mask = out.mask(world, p)?.context("static tram deck mask")?;
            ensure!(
                mask.width <= 2048 && mask.height <= 2048,
                "static tram deck mask dimensions"
            );
            m.stats.mask_bytes += mask.cells.len() + 16;
            upload += mask.cells.len() + 16;
            mask_levels.push(p.level);
        }
        if p.direct() && m.native() {
            ensure!(upload <= crate::models::landmarks::upload_budget::FRAME_BYTES,
                "static tram deck part exceeds a complete upload frame");
        }
    }
    out.stats = m.stats;
    out.stats.parts = out.parts.len();
    out.stats.retained_bytes = out.retained_bytes();
    ensure!(
        out.stats.retained_bytes <= m.output_limit(),
        "static tram remaining packet: actual={} limit={} budget={}", out.stats.retained_bytes, m.output_limit(), budget.retained_bytes
    );
    ensure!(!cancel(), "static tram cancelled");
    Ok(out)
}
