//! Source minimap.ts cadence and retained road picture, shared by the Rust
//! hosts. The host supplies the streets it has learnt and draws the returned
//! picture with its renderer; nothing here leases a graph, reads files, gates
//! gameplay or allocates per frame. Same rules as the native minimap owner:
//! a look 12 times a second; the streets again when the player has gone far
//! into the picture, the pixel ratio changed, or more streets were learnt (at
//! most every 2 s). A failed or empty query keeps the previous picture.
use anyhow::{Result, ensure};
use sop_core::network::{DriveEdge, RawStreetEdge};
use std::mem::size_of;

/// Source R: metres from the middle to the edge.
pub const RADIUS: f64 = 560.;
/// Same cap as the renderer's retained segment buffer.
pub const MAX_SEGMENTS: usize = 65_536;
const MAX_ROADS: usize = 16_384;
const MAX_INPUTS: usize = 131_072;
const MAX_WORK: usize = 2_000_000;
const TABLE: usize = 65_536;
/// Source TICK: s between looks.
const TICK: f64 = 1. / 12.;
/// Source LAYER: the streets' picture is this many times the map across.
const LAYER: f64 = 3.;

#[derive(Clone, Copy, Debug)]
pub struct Actor {
    pub x: f64,
    pub y: f64,
    pub h: f64,
}
/// A minimap shows only streets already learnt. Missing receipts are counted,
/// never asserted to contain no road.
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct KnownRoads {
    pub known_tiles: usize,
    pub missing_tiles: usize,
}
#[derive(Clone, Copy, Default, Debug, serde::Serialize)]
pub struct Status {
    pub ready: bool,
    pub visible: bool,
    pub revision: u64,
    pub looks: u64,
    pub rebuilds: u64,
    pub refusals: u64,
    pub known_tiles: usize,
    pub missing_tiles: usize,
    pub roads: usize,
    pub segments: usize,
    pub learnt: u64,
    pub target: Option<[f64; 2]>,
}
/// Where the player is on the retained picture this look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub dpr: f32,
    /// Actual actor position relative to the retained picture's centre, metres.
    pub offset: [f32; 2],
    pub heading: f32,
    /// Actual target minus the sampled actor, world metres.
    pub goal: Option<[f32; 2]>,
}
/// The host renderer's segment layout: Source raw street points in metres
/// relative to the retained picture's centre.
pub type MakeSegment<S> = fn([f32; 2], [f32; 2]) -> S;
#[derive(Clone, Copy)]
struct Tagged<S> {
    segment: S,
    group: usize,
}
pub struct Builder<'a, S> {
    centre: [f64; 2],
    staging: &'a mut Vec<Tagged<S>>,
    seen: &'a mut [u64],
    make: MakeSegment<S>,
    inputs: usize,
    work: usize,
    roads: usize,
}
/// Source minimap.ts WIDE/MID: 2 main roads, 1 middle, 0 the rest.
fn group(hw: &str) -> usize {
    match hw {
        "motorway" | "trunk" | "primary" | "motorway_link" | "trunk_link" | "primary_link" => 2,
        "secondary" | "tertiary" | "secondary_link" | "tertiary_link" => 1,
        _ => 0,
    }
}
/// Nonzero FNV-1a over a tag and two strings, for edges without a graph serial.
fn key(tag: u8, a: &str, b: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for byte in [tag]
        .iter()
        .chain(a.as_bytes())
        .chain(&[0xff])
        .chain(b.as_bytes())
    {
        h = (h ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
    }
    h.max(1)
}
impl<S: Copy> Builder<'_, S> {
    fn charge(&mut self, n: usize) -> Result<()> {
        self.work = self
            .work
            .checked_add(n)
            .filter(|n| *n <= MAX_WORK)
            .ok_or_else(|| anyhow::anyhow!("minimap work budget"))?;
        Ok(())
    }
    /// The slot holding `key`, or the empty one it would take. The fixed table
    /// cannot grow or retain a lease; at most half of it is ever filled.
    fn slot(&mut self, key: u64) -> Result<usize> {
        ensure!(key != 0, "invalid minimap street key");
        let mut i = (key.wrapping_mul(11400714819323198485) >> 48) as usize;
        loop {
            self.charge(1)?;
            if self.seen[i] == 0 || self.seen[i] == key {
                return Ok(i);
            }
            i = (i + 1) & (TABLE - 1);
        }
    }
    fn seen(&mut self, key: u64) -> Result<bool> {
        let i = self.slot(key)?;
        Ok(self.seen[i] == key)
    }
    fn mark(&mut self, key: u64) -> Result<()> {
        let i = self.slot(key)?;
        self.seen[i] = key;
        Ok(())
    }
    /// A learnt graph edge: drawn once, and not again as its twin.
    pub fn add(&mut self, edge: &DriveEdge) -> Result<()> {
        self.inputs += 1;
        ensure!(self.inputs <= MAX_INPUTS, "minimap receipt input budget");
        let serial = edge.serial().0;
        if self.seen(serial)? || edge.twin().map_or(Ok(false), |t| self.seen(t.0))? {
            return Ok(());
        }
        self.push(edge.raw())?;
        self.mark(serial)
    }
    /// A tile's prepared drive street, for hosts that learn streets per tile
    /// without a drive graph. The graph keeps one edge per id and twins an edge
    /// with the edge back from its end to its start; the same picture follows
    /// from drawing an id once and never the way back along a drawn street.
    pub fn add_raw(&mut self, raw: &RawStreetEdge) -> Result<()> {
        self.inputs += 1;
        ensure!(self.inputs <= MAX_INPUTS, "minimap receipt input budget");
        let id = key(b'i', &raw.id, "");
        if self.seen(id)? || self.seen(key(b'e', &raw.v, &raw.u))? {
            return Ok(());
        }
        self.push(raw)?;
        self.mark(id)?;
        self.mark(key(b'e', &raw.u, &raw.v))
    }
    fn push(&mut self, raw: &RawStreetEdge) -> Result<()> {
        ensure!(self.roads < MAX_ROADS, "minimap unique road budget");
        let group = group(raw.hw.as_str());
        let segments = raw.pts.len().saturating_sub(1);
        self.charge(raw.pts.len() + segments)?;
        ensure!(
            segments <= MAX_SEGMENTS - self.staging.len(),
            "minimap segment budget"
        );
        let centre = self.centre;
        let local = |p: [f64; 2]| -> Result<[f32; 2]> {
            let v = [(p[0] - centre[0]) as f32, (p[1] - centre[1]) as f32];
            ensure!(
                v.iter().all(|x| x.is_finite() && x.abs() <= 16_777_216.),
                "minimap street coordinate budget"
            );
            Ok(v)
        };
        // Exact Source raw pts, never the offset driving lane path.
        for pair in raw.pts.windows(2) {
            self.staging.push(Tagged {
                segment: (self.make)(local(pair[0])?, local(pair[1])?),
                group,
            });
        }
        self.roads += 1;
        Ok(())
    }
}
pub struct State<S> {
    segments: Vec<S>,
    staging: Vec<Tagged<S>>,
    seen: Vec<u64>,
    make: MakeSegment<S>,
    ends: [u32; 3],
    centre: Option<[f64; 2]>,
    actor: Option<Actor>,
    goal: Option<[f32; 2]>,
    clock: f64,
    wait: f64,
    built_at: f64,
    dpr: f32,
    status: Status,
}
impl<S: Copy> State<S> {
    /// Exactly what `new` retains for this segment type, so an owner can pay
    /// before anything is allocated: the struct, the current picture
    /// (`MAX_SEGMENTS` segments), the candidate picture being built
    /// (`MAX_SEGMENTS` tagged segments; a failed or empty query keeps the
    /// current one) and the fixed street-key table. Nothing grows later.
    pub fn retained_bytes_bound() -> Result<usize> {
        let part = |n: usize, each: usize| {
            n.checked_mul(each)
                .ok_or_else(|| anyhow::anyhow!("minimap invoice overflow"))
        };
        [
            part(MAX_SEGMENTS, size_of::<S>())?,
            part(MAX_SEGMENTS, size_of::<Tagged<S>>())?,
            part(TABLE, size_of::<u64>())?,
        ]
        .into_iter()
        .try_fold(size_of::<Self>(), usize::checked_add)
        .ok_or_else(|| anyhow::anyhow!("minimap invoice overflow"))
    }
    /// All picture storage is reserved once here, within `retained_bytes_bound`.
    pub fn new(make: MakeSegment<S>) -> Result<Self> {
        fn reserved<T>(n: usize) -> Result<Vec<T>> {
            let mut v = Vec::new();
            v.try_reserve_exact(n)?;
            Ok(v)
        }
        let mut seen = reserved(TABLE)?;
        seen.resize(TABLE, 0);
        let state = Self {
            segments: reserved(MAX_SEGMENTS)?,
            staging: reserved(MAX_SEGMENTS)?,
            seen,
            make,
            ends: [0; 3],
            centre: None,
            actor: None,
            goal: None,
            clock: 0.,
            wait: 0.,
            built_at: f64::NEG_INFINITY,
            dpr: 1.,
            status: Status::default(),
        };
        ensure!(
            state.retained_bytes() <= Self::retained_bytes_bound()?,
            "minimap storage exceeds its invoice"
        );
        Ok(state)
    }
    /// A whole scene replacement: the next look starts a new picture.
    pub fn reset_scene(&mut self) {
        self.centre = None;
        self.actor = None;
        self.goal = None;
        self.segments.clear();
        self.ends = [0; 3];
        self.wait = 0.;
        self.clock = 0.;
        self.built_at = f64::NEG_INFINITY;
        self.status.ready = false;
        self.status.visible = false;
        self.status.target = None;
        self.status.revision = self
            .status
            .revision
            .checked_add(1)
            .expect("minimap revision exhausted");
    }
    /// Source minimap.update(dt, show, me, ...). `count` is how many streets
    /// the host has learnt (Source g.count); `query` runs only for a new
    /// picture, with the picture's centre and Source's R*LAYER*0.75 radius.
    /// Returns whether this call was a look.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f64,
        show: bool,
        actor: Actor,
        count: u64,
        dpr: f32,
        target: Option<[f64; 2]>,
        query: impl FnOnce([f64; 2], f64, &mut Builder<'_, S>) -> Result<KnownRoads>,
    ) -> Result<bool> {
        self.status.visible = show;
        if !show {
            return Ok(false);
        }
        ensure!(
            dt.is_finite()
                && dt >= 0.
                && dpr.is_finite()
                && dpr >= 0.5
                && [actor.x, actor.y, actor.h].iter().all(|x| x.is_finite()),
            "invalid minimap frame"
        );
        let goal = target.map(|p| [p[0] - actor.x, p[1] - actor.y]);
        ensure!(
            goal.is_none_or(|p| p
                .into_iter()
                .all(|v| v.is_finite() && v.abs() <= 16_777_216.)),
            "invalid minimap target"
        );
        self.clock += dt;
        self.wait -= dt;
        if self.wait > 0. {
            return Ok(false);
        }
        self.wait = TICK;
        let dpr = dpr.min(2.);
        let resized = self.dpr != dpr;
        self.dpr = dpr;
        self.actor = Some(actor);
        self.goal = goal.map(|p| [p[0] as f32, p[1] as f32]);
        self.status.target = target;
        self.status.looks += 1;
        let far = self.centre.is_none_or(|c| {
            !((actor.x - c[0]).abs() < RADIUS * 0.45 && (actor.y - c[1]).abs() < RADIUS * 0.45)
        });
        if far || resized || (count != self.status.learnt && self.clock - self.built_at > 2.) {
            self.staging.clear();
            self.seen.fill(0);
            let mut builder = Builder {
                centre: [actor.x, actor.y],
                staging: &mut self.staging,
                seen: &mut self.seen,
                make: self.make,
                inputs: 0,
                work: TABLE,
                roads: 0,
            };
            let result = query([actor.x, actor.y], RADIUS * LAYER * 0.75, &mut builder).and_then(
                |coverage| {
                    builder.charge(builder.staging.len() * 3)?;
                    Ok(coverage)
                },
            );
            let roads = builder.roads;
            match result {
                Ok(coverage) if coverage.known_tiles > 0 => {
                    // The thin ones first, so main roads run over the side
                    // streets; stable order inside each, no sorting scratch.
                    self.segments.clear();
                    for group in 0..3 {
                        for item in &self.staging {
                            if item.group == group {
                                self.segments.push(item.segment);
                            }
                        }
                        self.ends[group] = self.segments.len() as u32;
                    }
                    self.centre = Some([actor.x, actor.y]);
                    self.built_at = self.clock;
                    self.status.learnt = count;
                    self.status.ready = true;
                    self.status.known_tiles = coverage.known_tiles;
                    self.status.missing_tiles = coverage.missing_tiles;
                    self.status.roads = roads;
                    self.status.segments = self.segments.len();
                    self.status.rebuilds += 1;
                    self.status.revision = self
                        .status
                        .revision
                        .checked_add(1)
                        .expect("minimap revision exhausted");
                }
                Ok(coverage) => {
                    self.status.known_tiles = coverage.known_tiles;
                    self.status.missing_tiles = coverage.missing_tiles;
                }
                Err(error) => {
                    self.status.refusals += 1;
                    return Err(error);
                }
            }
        }
        Ok(true)
    }
    /// The retained streets: revision, segments, cumulative group ends.
    pub fn layer(&self) -> Option<(u64, &[S], [u32; 3])> {
        self.status
            .ready
            .then_some((self.status.revision, &self.segments[..], self.ends))
    }
    pub fn placement(&self) -> Option<Placement> {
        if !self.status.visible || !self.status.ready {
            return None;
        }
        let c = self.centre?;
        let a = self.actor?;
        Some(Placement {
            dpr: self.dpr,
            offset: [(a.x - c[0]) as f32, (a.y - c[1]) as f32],
            heading: a.h as f32,
            goal: self.goal,
        })
    }
    pub fn sampled_actor(&self) -> Option<Actor> {
        self.actor
    }
    pub fn status(&self) -> Status {
        self.status
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.segments.capacity() * size_of::<S>()
            + self.staging.capacity() * size_of::<Tagged<S>>()
            + self.seen.capacity() * size_of::<u64>()
    }
}

#[cfg(test)]
#[path = "minimap/tests.rs"]
mod tests;
