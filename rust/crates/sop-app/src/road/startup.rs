//! Pure Source standAtStart recipe shared by actual Native and browser hosts.
//! No issuer, person/car owner, RNG, movement, clock or residency is created.
use anyhow::{Context, Result, ensure};
use sop_core::{
    driving::Car,
    network::{DriveEdge, DriveGraph},
    play::{Ground, native_car},
};
use std::sync::Arc;
pub const MAX_EDGES: usize = 65_536;
const MAX_SAMPLES: usize = 1_000_000;
pub struct Selection {
    pub edge: Arc<DriveEdge>,
    pub revision: u64,
    pub station: f64,
    pub score: f64,
    pub pose: [f64; 3],
    pub foot_target: [f64; 2],
    pub samples: usize,
}
#[derive(Default)]
pub struct Placement {
    pub ready: bool,
    pub foot: Option<[f64; 2]>,
    pub bike: Option<[f64; 3]>,
    pub bike_omitted: Option<&'static str>,
    pub needed: Option<[f64; 2]>,
    pub foot_queries: usize,
    pub hold: Option<&'static str>,
    pub omitted: Option<&'static str>,
}
/// Caller supplies the real accepted cohort, sorted once/edge in graph order,
/// and prepays that borrowed list before allocation. No alternative graph.
pub fn select(
    graph: &DriveGraph,
    edges: &[&Arc<DriveEdge>],
    revision: u64,
    target: [f64; 2],
) -> Result<Selection> {
    ensure!(
        !edges.is_empty() && edges.len() <= MAX_EDGES && target.into_iter().all(f64::is_finite),
        "Source startup edge/target bounds"
    );
    ensure!(
        edges.iter().all(|e| graph.owns_edge(e) && e.refs() > 0),
        "Source startup actual graph cohort"
    );
    Cursor::default().advance(graph, edges, revision, target, MAX_SAMPLES)?
        .context("startup street sample bound")
}

impl Selection {
    fn along(
        edge: &Arc<DriveEdge>,
        revision: u64,
        station: f64,
        q: sop_core::network::PathPoint,
        score: f64,
        samples: usize,
    ) -> Result<Self> {
        let raw = edge.raw();
        let side = raw.kerb.and_then(|k| k[0]).unwrap_or(raw.width / 2.) + 1.2;
        let pose = [
            q.x + q.ang.sin() * (side - 2.3),
            q.y - q.ang.cos() * (side - 2.3),
            q.ang,
        ];
        ensure!(pose.into_iter().all(f64::is_finite), "invalid startup stock pose");
        Ok(Self {
            edge: Arc::clone(edge),
            revision,
            station,
            score,
            pose,
            foot_target: [q.x + q.ang.sin() * side, q.y - q.ang.cos() * side],
            samples,
        })
    }

    fn on_tracks(&self, p: &Placement, world: &impl Ground) -> bool {
        // A fresh start has no vehicle registry yet. Use the same mapped
        // rail envelope as road traffic, on the actual walking deck. Two
        // perpendicular probes cover every track direction, including a
        // parallel rail through the kerb on the outside of a bend.
        let on_rail = |[x, y]: [f64; 2]| {
            let level = sop_core::support::Support::default().track(world, x, y);
            world.crossing_rail(x, y, level, [1., 0.])
                || world.crossing_rail(x, y, level, [0., 1.])
        };
        let overlaps = |car: &Car| {
            on_rail([car.x, car.y]) || car.world_samples().any(on_rail)
        };
        p.foot.is_some_and(on_rail)
            || p.bike.is_some_and(|[x, y, h]| {
                Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, x, y, h)
                    .is_some_and(|bike| overlaps(&bike))
            })
            || overlaps(&Car::new(self.pose[0], self.pose[1], self.pose[2]))
    }
}

#[derive(Default)]
struct Cursor {
    edge: usize,
    station: f64,
    samples: usize,
    best: Option<Selection>,
}
impl Cursor {
    fn advance<E: std::borrow::Borrow<Arc<DriveEdge>>>(
        &mut self, graph: &DriveGraph, edges: &[E], revision: u64,
        target: [f64; 2], quota: usize,
    ) -> Result<Option<Selection>> {
        let until = self.samples.saturating_add(quota);
        while self.edge < edges.len() && self.samples < until {
            let edge = edges[self.edge].borrow();
            if self.station == 0. {
                ensure!(graph.owns_edge(edge) && edge.refs() > 0, "inactive startup edge");
            }
            let d = self.station;
            self.samples += 1;
            let q = edge.path().at(d);
            let raw = edge.raw();
            let score = (q.x - target[0]).hypot(q.y - target[1])
                + if raw.name.as_ref().is_some_and(|s| !s.is_empty()) {
                    0.
                } else {
                    60.
                };
            ensure!(score.is_finite(), "invalid startup street score");
            if self.best.as_ref().is_none_or(|b| score < b.score) {
                self.best = Some(Selection::along(edge, revision, d, q, score, 0)?);
            }
            self.station += 3.;
            if self.station > edge.path().length() {
                self.edge += 1;
                self.station = 0.;
            }
        }
        if self.edge < edges.len() {
            return Ok(None);
        }
        let mut best = self.best.take().context("startup has no genuine street")?;
        best.samples = self.samples;
        Ok(Some(best))
    }
}

/// A cold host polls this search while the startup cohort is retained.
/// Shared tile seams are visited once. Serial order breaks exact score ties.
/// No graph mutation or constructor draws occur during a partial scan.
pub struct StreetSearch {
    edges: Vec<Arc<DriveEdge>>,
    cursor: Cursor,
    revision: u64,
    target: [f64; 2],
    _memory: sop_core::network::GraphMemory,
}
impl StreetSearch {
    pub fn new<'a>(
        graph: &DriveGraph,
        cohort: impl Iterator<Item = &'a Arc<DriveEdge>> + Clone,
        revision: u64,
        target: [f64; 2],
    ) -> Result<Self> {
        let count = cohort.clone().count();
        ensure!(count > 0 && count <= graph.budget().limits().references
            && target.into_iter().all(f64::is_finite), "startup cohort bounds");
        let bytes = count.checked_mul(size_of::<Arc<DriveEdge>>()).context("startup edge bytes")?;
        let memory = graph.budget().reserve_memory(bytes)?;
        let mut edges = Vec::new();
        edges.try_reserve_exact(count)?;
        ensure!(edges.capacity() == count, "startup edge allocation");
        for edge in cohort {
            ensure!(edges.len() < count, "startup cohort grew");
            edges.push(edge.clone());
        }
        ensure!(edges.len() == count, "startup cohort shrank");
        edges.sort_unstable_by_key(|e| e.serial().0);
        edges.dedup_by(|a,b| Arc::ptr_eq(a,b));
        ensure!(edges.len() <= graph.budget().limits().edges, "startup graph edge bound");
        Ok(Self { edges, cursor: Cursor::default(), revision, target, _memory: memory })
    }
    pub fn revision(&self) -> u64 { self.revision }
    /// Reconsider a resolved fresh start before constructing any actors.
    /// Keep a full pair, the player's original deck and the same street
    /// whenever no mapped parking bay is offered. Never grow the resident
    /// graph or change the order of the vehicle or paint draws.
    pub fn alternative(
        &self,
        world: &impl Ground,
        original: &Selection,
        placement: &Placement,
        fresh: bool,
    ) -> Result<Option<(Selection, Placement)>> {
        if !placement.ready {
            return Ok(None);
        }
        let missing = placement.omitted.is_some() || placement.bike_omitted.is_some();
        if !(missing || fresh && original.on_tracks(placement, world)) {
            return Ok(None);
        }
        if let Some(pair) = self.nearby_parking(world, fresh)? {
            return Ok(Some(pair));
        }
        if !fresh || missing {
            return Ok(None);
        }
        let Some([x, y]) = placement.foot else { return Ok(None) };
        let deck = sop_core::support::Support::default().track(world, x, y);
        let edge = &original.edge;
        let penalty = if edge.raw().name.as_ref().is_some_and(|n| !n.is_empty()) { 0. } else { 60. };
        // Street selection uses 3 m intervals. Near a crossing those can
        // put every tested bicycle on a bollard, post or dropped kerb.
        for step in 1..=30 {
            let d = step as f64;
            for station in [original.station - d, original.station + d] {
                if station < 3. || station + 3. > edge.path().length() {
                    continue;
                }
                let q = edge.path().at(station);
                let score = (q.x - self.target[0]).hypot(q.y - self.target[1]) + penalty;
                let mut candidate = Selection::along(edge, self.revision, station, q, score, original.samples)?;
                let [cx, cy, h] = candidate.pose;
                if !matches!(native_car::starter(&Car::new(cx, cy, h), world),
                    Ok(native_car::Starter::Clear))
                {
                    continue;
                }
                // A clear bay does not guarantee a clear footway. A post
                // can occupy the space next to the driver's door. Check
                // along the same kerb without changing the car or drawing
                // a new walking location elsewhere in the city.
                let [ax, ay] = candidate.foot_target;
                let (s, c) = h.sin_cos();
                for shift in [0., -1.5, -3., -4.5, -6., 1.5] {
                    let (x, y) = (ax + shift * c, ay + shift * s);
                    if [0., 1.5, 3., 4.].into_iter().any(|d| {
                        let (px, py) = (x + d * c, y + d * s);
                        world.road_at(px, py) != Some(false) || !world.starter_bay_clear(px, py)
                    }) || sop_core::support::Support::default().track(world, x, y) != deck {
                        continue;
                    }
                    candidate.foot_target = [x, y];
                    let Ok(p) = resolve_fresh_foot(&candidate, world) else { continue };
                    if p.ready && p.omitted.is_none() && p.bike_omitted.is_none()
                        && p.foot == Some(candidate.foot_target) && !candidate.on_tracks(&p, world)
                    {
                        return Ok(Some((candidate, p)));
                    }
                }
            }
        }
        Ok(None)
    }

    /// Only after the preferred pair fails. Keep the same resident graph
    /// and never request distant tiles or draw another vehicle profile.
    pub fn nearby_parking(&self, world: &impl Ground, fresh: bool) -> Result<Option<(Selection, Placement)>> {
        let mut best = None;
        let mut distance = 90.;
        for edge in &self.edges {
            sop_world::parking_inputs::offers::starter_bays(edge, &mut |slot, station| {
                let [x, y] = slot.point;
                let score = (x - self.target[0]).hypot(y - self.target[1]);
                if score >= distance || world.road_at(x, y) != Some(true) {
                    return;
                }
                let h = slot.heading;
                if [-2., 0., 2.].into_iter().any(|d| {
                    !world.starter_bay_clear(x + d * h.cos(), y + d * h.sin())
                }) {
                    return;
                }
                for offset in [3.3, 4.3, 2.3, 5.3, 6.3] {
                    // The bike starts 3 m ahead of the foot target. Keep it
                    // beside the hatch, within the length of the checked bay.
                    let foot_target = [x + h.sin() * offset - 3. * h.cos(), y - h.cos() * offset - 3. * h.sin()];
                    // A parallel tag can extend across a curved junction mouth.
                    // Require a continuous kerb beside the car and past the bike.
                    if [0., 2., 3., 5.].into_iter().any(|d| {
                        world.road_at(foot_target[0] + d * h.cos(), foot_target[1] + d * h.sin()) != Some(false)
                    }) {
                        continue;
                    }
                    if sop_core::support::untracked_cell(world, foot_target[0], foot_target[1]) != Some(0) {
                        continue;
                    }
                    let candidate = Selection {
                        edge: edge.clone(), revision: self.revision, station, score,
                        pose: [x, y, h], foot_target, samples: self.cursor.samples,
                    };
                    let Ok(p) = resolve_stock(&candidate, world, None, fresh) else { continue };
                    if p.ready && p.omitted.is_none() && p.bike_omitted.is_none() && p.foot == Some(foot_target) {
                    if fresh && candidate.on_tracks(&p, world) { continue; }
                        let Some([bx, by, _]) = p.bike else { continue };
                        // Keep the parked bike off kerb ramps above a 2% grade.
                        let dx = world.height(bx + 0.75, by) - world.height(bx - 0.75, by);
                        let dy = world.height(bx, by + 0.75) - world.height(bx, by - 0.75);
                        if !(0.0..=0.03).contains(&dx.hypot(dy)) { continue; }
                        best = Some((candidate, p));
                        distance = score;
                        break;
                    }
                }
            })?;
        }
        Ok(best)
    }
    pub fn advance(&mut self, graph: &DriveGraph, revision: u64) -> Result<Option<Selection>> {
        const MAX_TOTAL: usize = 64 * 1024 * 1024;
        ensure!(revision == self.revision && graph.owns_edge(&self.edges[0]), "stale startup graph");
        ensure!(self.cursor.samples < MAX_TOTAL, "pathological startup street length");
        self.cursor.advance(graph, &self.edges, revision, self.target, 16 * 1024)
    }
}
/// A missing query retains this SAME selection. All Ground reads and the
/// Source five-metre owned cleanup precede any constructor/RNG publication.
pub fn resolve(
    s: &Selection,
    world: &impl Ground,
    owned_at: Option<[f64; 2]>,
) -> Result<Placement> {
    resolve_stock(s, world, owned_at, false)
}

/// A bridge can mask an impassable ground cell for an untracked search.
/// At a new Foot start only, check the exact Walker.sync support and walking
/// radius before creating the player. Never move an existing walker or save.
pub fn resolve_fresh_foot(s: &Selection, world: &impl Ground) -> Result<Placement> {
    resolve_stock(s, world, None, true)
}

fn resolve_stock(
    s: &Selection,
    world: &impl Ground,
    owned_at: Option<[f64; 2]>,
    fresh: bool,
) -> Result<Placement> {
    ensure!(
        owned_at.into_iter().flatten().all(f64::is_finite),
        "Source startup owned target"
    );
    let mut out = Placement::default();
    let car = Car::new(s.pose[0], s.pose[1], s.pose[2]);
    let blocked = match native_car::starter(&car, world).map_err(|e| anyhow::anyhow!("startup car support: {e:?}"))? {
        native_car::Starter::Pending(point) => {
            out.needed = Some(point);
            out.hold = Some("support");
            return Ok(out);
        }
        native_car::Starter::Blocked => true,
        native_car::Starter::Clear => false,
    };
    out.omitted = if blocked {
        Some("source_world_samples_blocked")
    } else if owned_at.is_some_and(|target| (car.x - target[0]).hypot(car.y - target[1]) < 5.) {
        Some("source_owned_overlap")
    } else {
        None
    };
    let queries = std::cell::Cell::new(0usize);
    let charge = |n| -> Result<()> {
        queries.set(queries.get() + n);
        // Eight probes at rings zero and one, then 6*r through 60.
        // Each candidate can require five grid and five tracked probes.
        ensure!(queries.get() <= 10 * (16 + 6 * (60 * 61 / 2 - 1)), "startup foot query bound");
        Ok(())
    };
    let mut needed = None;
    let cell = |x, y| {
        charge(1)?;
        let Some(cell) = sop_core::support::untracked_cell(world, x, y) else {
            needed = Some([x, y]);
            anyhow::bail!("startup foot support unavailable");
        };
        if cell == 0 {
            ensure!(world.height(x, y).is_finite(), "invalid startup foot height");
        }
        Ok(cell)
    };
    let [x, y] = s.foot_target;
    let mut missing_probe = None;
    let foot = if fresh {
        let mut initial_level = None;
        sop_world::placement::fresh_start(cell, x, y, |px, py| {
            charge(5)?;
            let mut support = sop_core::support::Support::default();
            let level = support.track(world, px, py);
            if *initial_level.get_or_insert(level) != level { return Ok(false); }
            ensure!(support.height.is_some_and(f64::is_finite), "invalid start walking surface");
            for (dx, dy) in [(0.3, 0.), (-0.3, 0.), (0., 0.3), (0., -0.3)] {
                if !world.ready(px + dx, py + dy) {
                    if world.outside_coverage(px + dx, py + dy) { return Ok(false); }
                    missing_probe = Some([px + dx, py + dy]);
                    anyhow::bail!("startup walking footprint unavailable");
                }
            }
            Ok(!sop_core::play::foot_blocked(&support.view(world), px, py))
        }).and_then(|p| p.context("no clear fresh Foot placement on selected walking surface"))
    } else {
        sop_world::placement::nearest_walkable(cell, x, y, 60.)
    };
    needed = needed.or(missing_probe);
    out.foot_queries = queries.get();
    let foot = match foot {
        Ok(p) => p,
        Err(_) if needed.is_some() => {
            out.needed = needed;
            out.hold = Some("foot_support");
            return Ok(out);
        }
        Err(e) => return Err(e),
    };
    ensure!(
        sop_core::support::untracked_cell(world,foot[0],foot[1]) == Some(0),
        "Source startup foot search returned blocked fallback"
    );
    out.foot = Some(foot);
    let pose = [
        foot[0] + s.pose[2].cos() * 3.,
        foot[1] + s.pose[2].sin() * 3.,
        s.pose[2],
    ];
    let bike = Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, pose[0], pose[1], pose[2])
        .context("invalid startup Bike pose")?;
    let blocked = match native_car::starter(&bike, world).map_err(|e| anyhow::anyhow!("startup bike support: {e:?}"))? {
        native_car::Starter::Pending(point) => {
            out.needed = Some(point);
            out.hold = Some("bike_support");
            return Ok(out);
        }
        native_car::Starter::Blocked => true,
        native_car::Starter::Clear => false,
    };
    out.bike = Some(pose);
    out.bike_omitted = if blocked {
        Some("source_world_samples_blocked")
    } else if owned_at.is_some_and(|target| (pose[0] - target[0]).hypot(pose[1] - target[1]) < 5.) {
        Some("source_owned_overlap")
    } else {
        None
    };
    out.hold = None;
    out.ready = true;
    Ok(out)
}
#[cfg(test)]
#[path="startup_tests.rs"]
mod tests;
