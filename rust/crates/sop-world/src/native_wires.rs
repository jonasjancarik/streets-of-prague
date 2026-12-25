//! Standing wires on the real prepared native geometry/support sampler. This
//! NativeKnown profile is not a certificate for the complete TS hAt pipeline.
use crate::{
    asset_hash,
    bounded::World,
    streaming::{Ticket, TileId},
    tile_sources::TileSources,
    tram_wires::{self, Decks},
};
use std::{cell::Cell, sync::Arc};
const MAX_WORK: u64 = crate::tile_grid::MAX_WORK as u64;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    UnreadySolids,
    UnreadyCoverage([f64; 2]),
    Invalid(&'static str),
    Limit,
    Cancelled,
    Source(tram_wires::Error),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "native standing wires: {self:?}")
    }
}
impl std::error::Error for Error {}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Provenance {
    pub ticket: Ticket,
    pub source_digest: [u8; 32],
}
/// Temporary CPU-job pin created only from the actual prepared tile payload.
pub struct Coverage {
    world: Arc<World>,
    provenance: Provenance,
    bytes: usize,
}
/// Keep a receipt for a later phase without extending the World's
/// lifetime across decoding, terrain construction and collision capture.
pub(crate) struct DeferredGround {
    world: std::sync::Weak<World>,
    provenance: Provenance,
    bytes: usize,
}
impl DeferredGround {
    pub(crate) fn pin(&self, available: usize) -> Option<Coverage> {
        if self.bytes > available { return None; }
        Some(Coverage {
            world: self.world.upgrade()?,
            provenance: self.provenance,
            bytes: self.bytes,
        })
    }
}
impl Coverage {
    pub(crate) fn defer(self) -> DeferredGround {
        DeferredGround {
            world: Arc::downgrade(&self.world),
            provenance: self.provenance,
            bytes: self.bytes,
        }
    }
    /// Same actual world/ticket owner, with the existing precise ground-world
    /// pin charge. No normal chunks or sealed IR are retained by this Arc.
    pub fn from_prepared_ground(
        ticket: Ticket,
        tile: &crate::tile_job::PreparedTile,
    ) -> Result<Self, Error> {
        let mut result = Self::from_prepared(ticket, tile)?;
        result.bytes = tile.ground_world_pin_bytes();
        Ok(result)
    }
    pub fn from_prepared(
        ticket: Ticket,
        tile: &crate::tile_job::PreparedTile,
    ) -> Result<Self, Error> {
        let meta = &tile
            .world
            .tiles
            .first()
            .ok_or(Error::Invalid("coverage tile"))?
            .metadata;
        if ticket.tile != TileId(meta.i, meta.j) || tile.source_digest == [0; 32] {
            return Err(Error::Invalid("coverage source identity"));
        }
        Ok(Self {
            world: Arc::clone(&tile.world),
            provenance: Provenance {
                ticket,
                source_digest: tile.source_digest,
            },
            bytes: tile
                .cpu_budget_bytes
                .checked_add(
                    tile.world
                        .index
                        .retained_bytes()
                        .map_err(|_| Error::Limit)?
                        + 2 * std::mem::size_of::<usize>(),
                )
                .ok_or(Error::Limit)?,
        })
    }
    pub(crate) fn world(&self) -> &Arc<World> {
        &self.world
    }
    pub fn owns_world(&self, world: &Arc<World>) -> bool {
        Arc::ptr_eq(&self.world, world)
    }
    pub fn temporary_bytes(&self) -> usize {
        self.bytes
    }
    pub fn provenance(&self) -> Provenance {
        self.provenance
    }
    pub(crate) fn duplicate_pin(&self) -> Self {
        Self {
            world: self.world.clone(),
            provenance: self.provenance,
            bytes: self.bytes,
        }
    }
}
pub struct Receipt {
    pub geometry: tram_wires::PreparedWires,
    pub tile: TileId,
    pub json_sha256: [u8; 32],
    pub work: u64,
    pub source_digest: [u8; 32],
    neighbors: Vec<Provenance>,
    world: Arc<World>,
    staging_bytes: usize,
}
impl Receipt {
    pub fn neighbors(&self) -> &[Provenance] {
        &self.neighbors
    }
    pub fn owns_world(&self, world: &Arc<World>) -> bool {
        Arc::ptr_eq(&self.world, world)
    }
    pub fn profile(&self) -> &'static str {
        "NativeKnown"
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.geometry.retained_bytes()
            + self.neighbors.capacity() * std::mem::size_of::<Provenance>()
            + 2 * std::mem::size_of::<usize>()
    }
    pub fn staging_bytes(&self) -> usize {
        self.staging_bytes
    }
}
struct Heights<'a> {
    world: &'a World,
    neighbors: &'a [Coverage],
    decks: Vec<usize>,
    error: Cell<Option<Error>>,
    work: Cell<u64>,
    limit: u64,
}
impl Heights<'_> {
    fn charge(&self, n: u64) -> bool {
        let w = self.work.get().saturating_add(n);
        self.work.set(w);
        if w > self.limit {
            self.fail(Error::Limit);
            false
        } else {
            true
        }
    }
    fn fail(&self, e: Error) {
        if self.error.get().is_none() {
            self.error.set(Some(e));
        }
    }
    fn coverage(&self, x: f64, y: f64) -> bool {
        if !self.charge(
            2 * (self.world.tiles.len()
                + self
                    .neighbors
                    .iter()
                    .map(|n| n.world.tiles.len())
                    .sum::<usize>()) as u64
                + 1,
        ) {
            return false;
        }
        if !x.is_finite() || !y.is_finite() {
            self.fail(Error::Invalid("height point"));
            return false;
        }
        // Geometry samples its owned original tile edges too. No widening,
        // outside-World ground(0), missing neighbor or clamped sample is allowed.
        let ready = self.owner(x, y).is_some();
        if !ready {
            self.fail(Error::UnreadyCoverage([x, y]));
        }
        ready
    }
    fn owner(&self, x: f64, y: f64) -> Option<&World> {
        let contains = |w: &World| {
            w.tiles.iter().any(|t| {
                let b = t.metadata.r#box;
                x >= b[0] && y >= b[1] && x <= b[2] && y <= b[3]
            })
        };
        if contains(self.world) {
            Some(self.world)
        } else {
            self.neighbors
                .iter()
                .map(|n| &*n.world)
                .find(|w| contains(w))
        }
    }
    fn terrain(&self, x: f64, y: f64) -> f64 {
        if !self.coverage(x, y) {
            return f64::NAN;
        }
        let h = self
            .owner(x, y)
            .expect("owned geometry coverage")
            .ground(x, y);
        if !h.is_finite() {
            self.fail(Error::Invalid("native ground"));
        }
        h
    }
}
impl Decks for Heights<'_> {
    fn len(&self) -> usize {
        self.decks.len()
    }
    fn level(&self, d: usize) -> i32 {
        self.charge(1);
        self.world
            .declared_level(self.decks[d])
            .expect("prepared declared deck")
            .1
            .level
    }
    fn covers(&self, d: usize, x: f64, y: f64) -> bool {
        self.coverage(x, y)
            && self
                .world
                .declared_level(self.decks[d])
                .expect("prepared declared deck")
                .0
                .mask
                .at(x, y)
    }
    fn sample(&self, d: usize, x: f64, y: f64) -> f64 {
        if !self.coverage(x, y) {
            return f64::NAN;
        }
        let h = self
            .world
            .declared_level_sample(self.decks[d], x, y)
            .expect("prepared declared deck");
        // Source trackAt tries the next deck on NaN. Infinity is invalid.
        if h.is_infinite() {
            self.fail(Error::Invalid("native declared deck"));
        }
        h
    }
}
fn source_bytes(s: &tram_wires::Source) -> usize {
    std::mem::size_of_val(s)
        + s.tram.capacity() * 24
        + s.tram.iter().map(|r| r.capacity() * 16).sum::<usize>()
        + s.outlines.capacity() * 24
        + s.outlines.iter().map(|r| r.capacity() * 16).sum::<usize>()
        + s.roads.capacity() * 24
        + s.roads
            .iter()
            .map(|p| p.capacity() * 24 + p.iter().map(|r| r.capacity() * 16).sum::<usize>())
            .sum::<usize>()
        + s.deck_rails.as_ref().map_or(0, |v| {
            v.capacity() * std::mem::size_of::<tram_wires::DeckRail>()
                + v.iter().map(|r| r.pts.capacity() * 16).sum::<usize>()
        })
}
// The original maps predate nativeNearbyTrams. Their exact tile digest
// selects the independently clipped Source survey. New maps carry it inline.
fn pinned_nearby(digest: &[u8;32]) -> Option<&'static [u8]> {
    let bank = include_bytes!("../../../assets/tram-neighbours-e0af0444.bin");
    let n=u32::from_le_bytes(bank[..4].try_into().ok()?) as usize;
    let (keys,rest)=bank.get(4..4+40*n)?.as_chunks::<40>();
    debug_assert!(rest.is_empty());
    let row=&keys[keys.binary_search_by(|row| row[..32].cmp(digest)).ok()?];
    let begin=u32::from_le_bytes(row[32..36].try_into().ok()?) as usize;
    let bytes=u32::from_le_bytes(row[36..].try_into().ok()?) as usize;
    bank.get(begin..begin+bytes)
}
fn scratch_bound(s: &tram_wires::Source) -> Result<usize, Error> {
    // One segment per footprint point covers the implicit closing edge.
    let segments = s.tram.iter().chain(&s.outlines).map(Vec::len).sum::<usize>();
    let mut contacts = 0usize;
    let mut spans = 0usize;
    for r in &s.tram {
        for p in r.windows(2) {
            let len = (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]);
            contacts = contacts.saturating_add((len / 10.).ceil().max(1.) as usize + 1);
            spans = spans.saturating_add((len / tram_wires::SPAN).ceil() as usize + 1);
        }
    }
    let wires = contacts
        .saturating_mul(12)
        .saturating_add(spans.saturating_mul(tram_wires::MAX_SPAN_VERTICES))
        .min(tram_wires::MAX_WIRE_VERTICES);
    // At most ten contacts in a span strictly narrower than five metres.
    let poles = spans.saturating_mul(tram_wires::POLE_VERTICES + 12 * tram_wires::BRACE_VERTICES).min(tram_wires::MAX_POLE_VERTICES);
    // Vec growth allowance, source segment/placed scratch and cold prototypes.
    segments
        .checked_mul(64)
        // Placed span points and at most one suspended lamp per span, including Vec growth.
        .and_then(|n| n.checked_add(spans.min(tram_wires::MAX_WIRE_VERTICES) * (32 + 2 * size_of::<[f64; 3]>())))
        .and_then(|n| {
            n.checked_add(
                wires * 24
                    + poles * 56
                    + spans.min(tram_wires::MAX_WIRE_VERTICES)
                        * 2
                        * std::mem::size_of::<tram_wires::StandingPole>()
                        * 2
                    + 16 * 1024,
            )
        })
        .ok_or(Error::Limit)
}
pub(crate) fn prepare(
    world: Arc<World>,
    json: &[u8],
    solids: Option<&TileSources>,
    old_staging: usize,
    neighbors: &[Coverage],
    source_digest: [u8; 32],
    cancelled: impl Fn() -> bool,
) -> Result<Receipt, Error> {
    prepare_with_limit(
        world,
        json,
        solids,
        old_staging,
        neighbors,
        source_digest,
        cancelled,
        usize::MAX,
    )
}
#[allow(
    clippy::too_many_arguments,
    reason = "same source wire recipe within an inherited remaining worker loan"
)]
pub(crate) fn prepare_with_limit(
    world: Arc<World>,
    json: &[u8],
    solids: Option<&TileSources>,
    old_staging: usize,
    neighbors: &[Coverage],
    source_digest: [u8; 32],
    cancelled: impl Fn() -> bool,
    limit: usize,
) -> Result<Receipt, Error> {
    let checked = |parts: &[usize]| -> Result<usize, Error> {
        let n = crate::streaming::checked_bytes(parts.iter().copied()).map_err(|_| Error::Limit)?;
        if n > limit { Err(Error::Limit) } else { Ok(n) }
    };
    if cancelled() {
        return Err(Error::Cancelled);
    }
    let meta = &world
        .tiles
        .first()
        .ok_or(Error::Invalid("missing native tile"))?
        .metadata;
    let tile = TileId(meta.i, meta.j);
    if neighbors.len() > 8 {
        return Err(Error::Limit);
    }
    for (i, n) in neighbors.iter().enumerate() {
        let m = &n
            .world
            .tiles
            .first()
            .ok_or(Error::Invalid("neighbor tile"))?
            .metadata;
        let id = TileId(m.i, m.j);
        if id == tile
            || m.i.abs_diff(tile.0) > 1
            || m.j.abs_diff(tile.1) > 1
            || !Arc::ptr_eq(&world.index, &n.world.index)
            || neighbors[..i]
                .iter()
                .any(|p| p.provenance.ticket.tile == id)
        {
            return Err(Error::Invalid("foreign/nonadjacent neighbor"));
        }
    }
    let pinned_bytes = neighbors
        .iter()
        .try_fold(0usize, |a, n| a.checked_add(n.bytes))
        .ok_or(Error::Limit)?;
    checked(&[old_staging, pinned_bytes])?;
    let context = solids.ok_or(Error::UnreadySolids)?;
    let solid_bound = context
        .wire_solids(tile)
        .map_err(|_| Error::UnreadySolids)?
        .map(|p| 24 + p.len() * 48 + p.iter().map(|r| r.len() * 32).sum::<usize>())
        .sum::<usize>();
    checked(&[
        old_staging,
        pinned_bytes,
        json.len().checked_mul(16).ok_or(Error::Limit)?,
        solid_bound,
    ])?;
    let solids = context
        .wire_solids(tile)
        .map_err(|_| Error::UnreadySolids)?;
    let solids: Vec<_> = solids.cloned().collect();
    let solid_bytes = solids.capacity() * 24
        + solids
            .iter()
            .map(|p| p.capacity() * 24 + p.iter().map(|r| r.capacity() * 16).sum::<usize>())
            .sum::<usize>();
    #[derive(serde::Deserialize)]
    struct Required<'a> {
        #[serde(borrow)]
        rails: &'a serde_json::value::RawValue,
        #[serde(default,borrow,rename="nativeNearbyTrams")]
        nearby: Option<&'a serde_json::value::RawValue>,
        #[serde(borrow)]
        buildings: &'a serde_json::value::RawValue,
        #[serde(borrow)]
        roads: &'a serde_json::value::RawValue,
    }
    let required: Required<'_> =
        serde_json::from_slice(json).map_err(|_| Error::Invalid("native tile wire fields"))?;
    if !required.rails.get().starts_with('[')
        || !required.buildings.get().starts_with('[')
        || !required.roads.get().starts_with('{')
    {
        return Err(Error::Invalid("native tile wire fields"));
    }
    let source =
        tram_wires::Source::decode(json, meta.ipr.is_some(), &solids).map_err(Error::Source)?;
    if source.bounds != meta.r#box {
        return Err(Error::Invalid("source/native bounds"));
    }
    let mut decks = Vec::new();
    if meta.structures.len() > 16384 {
        return Err(Error::Limit);
    }
    decks
        .try_reserve_exact(meta.structures.len())
        .map_err(|_| Error::Limit)?;
    for i in 0..meta.structures.len() {
        let (_, s) = world
            .declared_level(i)
            .ok_or(Error::Invalid("missing native deck"))?;
        if s.level > 0 {
            decks.push(i);
        }
    }
    decks.sort_by_key(|&i| meta.structures[i].level);
    let json_sha256=asset_hash::sha256(json);
    let halo=required.nearby.map(|r|r.get().as_bytes()).or_else(||pinned_nearby(&json_sha256));
    let nearby:Vec<Vec<[f64;2]>>=if let Some(bytes)=halo.filter(|_|!source.tram.is_empty()) {
        checked(&[old_staging,pinned_bytes,source_bytes(&source),solid_bytes,bytes.len().saturating_mul(32)])?;
        serde_json::from_slice(bytes).map_err(|_|Error::Invalid("wire track halo"))?
    } else {Vec::new()};
    let halo_bytes=nearby.capacity()*std::mem::size_of::<Vec<[f64;2]>>()
        + nearby.iter().map(|l|l.capacity()*16+l.len()*128).sum::<usize>();
    let scratch = scratch_bound(&source)?.checked_add(halo_bytes).ok_or(Error::Limit)?;
    let staging_bytes = source_bytes(&source)
        + solid_bytes
        + 2 * decks.capacity() * std::mem::size_of::<usize>()
        + neighbors.len() * std::mem::size_of::<Provenance>()
        + scratch;
    checked(&[old_staging, pinned_bytes, staging_bytes])?;
    let initial = 6 * json.len() as u64 + (source_bytes(&source) as u64 / 8) + decks.len() as u64;
    let remaining = MAX_WORK.checked_sub(initial).ok_or(Error::Limit)?;
    // Partition a single existing host budget; neither independent side may
    // spend100M. Conservative unused credit is never a density/geometry cut.
    let heights = Heights {
        world: &world,
        neighbors,
        decks,
        error: Cell::new(None),
        work: Cell::new(0),
        limit: remaining / 2,
    };
    let result = tram_wires::prepare_surveyed(
        &source,
        |x, y| {
            tram_wires::track_height(
                source.deck_rails.as_deref(),
                &heights,
                |x, y| heights.terrain(x, y),
                x,
                y,
            )
        },
        |x, y| heights.terrain(x, y),
        &cancelled,
        remaining / 2,
        &nearby, &heights, true,
    );
    if cancelled() {
        return Err(Error::Cancelled);
    }
    if let Some(e) = heights.error.get() {
        return Err(e);
    }
    let (mut geometry, work) = result.map_err(|e| {
        if e == tram_wires::Error::Cancelled {
            Error::Cancelled
        } else {
            Error::Source(e)
        }
    })?;
    let mut work = initial + work.work + heights.work.get();
    drop(heights);
    // Source tiles.ts uses the tile-local shade sampler, including off-edge
    // endpoints. Borrow the already decoded streets and outer rings.
    let used = checked(&[old_staging, staging_bytes, geometry.retained_bytes()])?;
    let extra = crate::christmas_lights::prepare(
        &source, meta.drive.iter().chain(&meta.walk), |x,y|world.ground(x,y),
        &cancelled, &mut work, limit-used, &mut geometry,
    )?;
    let staging_bytes = staging_bytes + extra;
    checked(&[
        old_staging,
        staging_bytes,
        geometry.retained_bytes()
            + neighbors.len() * std::mem::size_of::<Provenance>()
            + std::mem::size_of::<Receipt>()
            + 2 * std::mem::size_of::<usize>(),
    ])?;
    Ok(Receipt {
        geometry,
        tile,
        json_sha256,
        work,
        source_digest,
        neighbors: neighbors.iter().map(|n| n.provenance).collect(),
        world,
        staging_bytes,
    })
}
