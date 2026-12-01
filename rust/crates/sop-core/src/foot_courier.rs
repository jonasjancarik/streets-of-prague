//! Source footCourier.courierWalk. This selects contacts on the actual graph;
//! ordinary Walker/Crowd remain the only movement/actor owners.
use crate::{
    interaction::distance,
    network::{GraphMemory, NetworkError, Point, WalkEdge, WalkGraph, project},
    taxi_mission::{Error, Place},
};
use std::{collections::HashSet, mem::size_of, sync::Arc};

pub const MAX_NEAR: usize = 16_384;
pub const MAX_WORK: usize = 100_000;
const SCRATCH_BYTES: usize = 2 * 1024 * 1024;
const MAX_NAME: usize = 4096;
const OUTPUT_BYTES: usize = MAX_NAME * 2 + size_of::<Walk>() + 128;

/// A genuine selected recipe, never a request to choose/reroll contacts later.
/// Retains the shared graph budget charge for both complete contact names.
#[derive(Debug)]
pub struct Walk {
    sender: Place,
    recipient: Place,
    distance: f64,
    _memory: GraphMemory,
}
impl Walk {
    pub fn sender(&self) -> &Place {
        &self.sender
    }
    pub fn recipient(&self) -> &Place {
        &self.recipient
    }
    pub fn distance(&self) -> f64 {
        self.distance
    }
    pub fn retained_bytes(&self) -> usize {
        OUTPUT_BYTES
    }
}

pub trait Host {
    /// Host-only ownership/readiness preflight, before Source access or RNG.
    /// Missing coverage must be Err, never a known-blocked access or null recipe.
    /// Radius covers the Source 200m contact travel +30m start projection and
    /// actual graph side offset/standing room. It authorizes no fake geometry.
    fn preflight(&mut self, me: Point, radius: f64) -> Result<(), Error>;
    fn accessible(&mut self, from: Point, to: Point, level: i32) -> Result<bool, Error>;
    /// Source names.at(x,y,35), including genuine no-name None.
    fn street(&mut self, point: Point) -> Result<Option<&str>, Error>;
    fn random(&mut self) -> Result<f64, Error>;
}

struct Work(usize);
impl Work {
    fn charge(&mut self, amount: usize) -> Result<(), Error> {
        if amount > self.0 {
            return Err(Error::Limit("foot courier work"));
        }
        self.0 -= amount;
        Ok(())
    }
}
fn net(e: NetworkError) -> Error {
    match e {
        NetworkError::Invalid(s) => Error::Invalid(s),
        NetworkError::Limit(s) => Error::Limit(s),
    }
}
fn ground(e: &WalkEdge) -> bool {
    let e = e.raw();
    e.level.is_none_or(|l| l == 0)
        && !e.bridge
        && !e.tunnel
        && e.levels
            .as_ref()
            .is_none_or(|ls| ls.iter().all(|(_, l)| *l == 0))
}
fn offset(e: &WalkEdge) -> f64 {
    if e.side() != 0. {
        e.side()
    } else {
        (e.raw().width / 4.).min(1.)
    }
}
fn random(h: &mut impl Host, work: &mut Work) -> Result<f64, Error> {
    work.charge(1)?;
    let n = h.random()?;
    if !n.is_finite() || !(0. ..1.).contains(&n) {
        return Err(Error::Invalid("foot courier random"));
    }
    Ok(n)
}
fn contact(
    e: &WalkEdge,
    s: f64,
    h: &mut impl Host,
    work: &mut Work,
) -> Result<Option<Place>, Error> {
    work.charge(e.path().pts().len())?;
    let p = e.path().at(s);
    let offset = offset(e);
    for side in [1., -1.] {
        let point = [
            p.x + side * p.ang.sin() * offset,
            p.y - side * p.ang.cos() * offset,
        ];
        work.charge(1)?;
        if !h.accessible([p.x, p.y], point, 0)? {
            continue;
        }
        work.charge(1)?;
        if !h.accessible([point[0] - 0.7, point[1]], [point[0] + 0.7, point[1]], 0)? {
            continue;
        }
        work.charge(1)?;
        if !h.accessible([point[0], point[1] - 0.7], [point[0], point[1] + 0.7], 0)? {
            continue;
        }
        let name = match e.raw().name.as_deref().filter(|n| !n.is_empty()) {
            Some(n) => n,
            None => {
                work.charge(1)?;
                h.street(point)?
                    .filter(|n| !n.is_empty())
                    .unwrap_or("the marked footpath")
            }
        };
        if name.len() > MAX_NAME {
            return Err(Error::Limit("foot courier contact name"));
        }
        return Ok(Some(Place {
            name: name.into(),
            x: point[0],
            y: point[1],
        }));
    }
    Ok(None)
}

#[derive(Clone, Copy)]
struct Start<'a> {
    edge: &'a Arc<WalkEdge>,
    s: f64,
    d: f64,
}

/// `near` MUST be the actual complete ordered near(me,30) query. Duplicates are
/// removed by actual edge identity before stable projection sorting. The caller
/// pins the same graph/revision through this synchronous operation. No graph,
/// actor, clock or seed mutation occurs apart from the Host's actual RNG calls.
/// Complete deterministic Source candidate/access preparation, stopping exactly
/// before its first RNG draw. The same borrowed graph and charged buffers stay
/// pinned until one plan consumption or drop; no actor or clock is adopted.
pub fn prepare<'a, 'n>(
    graph: &'a WalkGraph,
    near: impl IntoIterator<Item = &'n Arc<WalkEdge>>,
    me: Point,
    host: &mut impl Host,
) -> Result<Option<Prepared<'a>>, Error> {
    if !me.into_iter().all(|v| v.is_finite() && v.abs() < 1e8) {
        return Err(Error::Invalid("foot courier origin"));
    }
    let _scratch = graph.budget().reserve_memory(SCRATCH_BYTES).map_err(net)?;
    let output = graph.budget().reserve_memory(OUTPUT_BYTES).map_err(net)?;
    let mut work = Work(MAX_WORK);
    let mut reach = 230_f64;
    for e in graph.edges() {
        work.charge(1 + e.raw().levels.as_ref().map_or(0, Vec::len))?;
        if ground(e) && e.path().length() > 1. {
            reach = reach.max(230. + offset(e).abs() + 0.7);
        }
    }
    let mut distinct = HashSet::new();
    distinct
        .try_reserve(MAX_NEAR)
        .map_err(|_| Error::Limit("foot courier identity allocation"))?;
    let mut starts = Vec::new();
    starts
        .try_reserve_exact(MAX_NEAR)
        .map_err(|_| Error::Limit("foot courier start allocation"))?;
    let mut inputs = 0;
    for e in near {
        inputs += 1;
        work.charge(1)?;
        if inputs > MAX_NEAR {
            return Err(Error::Limit("complete foot courier near query"));
        }
        if !graph.owns_edge(e)
            || graph
                .get(&e.raw().id)
                .is_none_or(|current| !Arc::ptr_eq(current, e))
        {
            return Err(Error::Invalid("foreign foot courier edge"));
        }
        if !distinct.insert(e.serial().0) {
            continue;
        }
        work.charge(e.raw().levels.as_ref().map_or(0, Vec::len))?;
        if !ground(e) || e.path().length() <= 1. {
            continue;
        }
        work.charge(e.path().pts().len())?;
        let p = project(e.path(), me[0], me[1], 0., e.path().length());
        if p.d < 30. {
            starts.push(Start {
                edge: e,
                s: p.s,
                d: p.d,
            });
        }
    }
    // Conservative comparison allowance, charged before the stable sort.
    work.charge(starts.len().saturating_mul(starts.len()))?;
    starts.sort_by(|a, b| a.d.total_cmp(&b.d));
    if starts.is_empty() {
        return Ok(None);
    }
    let mut choices = Vec::new();
    choices
        .try_reserve_exact(MAX_NEAR)
        .map_err(|_| Error::Limit("foot courier choice allocation"))?;
    let mut seen = Vec::new();
    seen.try_reserve_exact(64)
        .map_err(|_| Error::Limit("foot courier seen allocation"))?;
    host.preflight(me, reach)?;
    let mut start = None;
    for p in &starts {
        work.charge(p.edge.path().pts().len() + 1)?;
        let q = p.edge.path().at(p.s);
        if host.accessible(me, [q.x, q.y], 0)? {
            start = Some(p);
            break;
        }
    }
    let Some(start) = start.copied() else {
        return Ok(None);
    };
    Ok(Some(Prepared {
        graph,
        start: start.edge.clone(),
        start_s: start.s,
        _scratch,
        output,
        work,
        choices,
        seen,
    }))
}

/// Non-Clone, single-consumption Source planning state. It contains only genuine
/// borrowed graph data and bounded charged scratch/output, never selected actors.
pub struct Prepared<'a> {
    graph: &'a WalkGraph,
    start: Arc<WalkEdge>,
    start_s: f64,
    _scratch: GraphMemory,
    output: GraphMemory,
    work: Work,
    choices: Vec<(&'a WalkEdge, bool)>,
    seen: Vec<u64>,
}
impl Prepared<'_> {
    pub fn plan(self, host: &mut impl Host) -> Result<Option<Walk>, Error> {
        let Self {
            graph,
            start,
            start_s,
            _scratch,
            output,
            mut work,
            mut choices,
            mut seen,
        } = self;
        let delivery_distance = 85. + random(host, &mut work)? * 55.;
        let first_direction = random(host, &mut work)? < 0.5;
        for attempt in 0..4 {
            let mut edge = start.as_ref();
            let mut s = start_s;
            let mut forward = if attempt % 2 == 0 {
                first_direction
            } else {
                !first_direction
            };
            let mut travelled = 0.;
            let mut sender: Option<Place> = None;
            let mut collected_at = 0.;
            seen.clear();
            while !seen.contains(&edge.serial().0) && travelled < 210. && seen.len() < 64 {
                work.charge(seen.len() + 1)?;
                seen.push(edge.serial().0);
                let length = if forward { edge.path().length() - s } else { s };
                let mut d = 2.;
                while d < length - 1. {
                    work.charge(1)?;
                    let total = travelled + d;
                    if total < 12. || (sender.is_some() && total - collected_at < delivery_distance)
                    {
                        d += 7.;
                        continue;
                    }
                    if total > 200. || (sender.is_none() && total > 50.) {
                        break;
                    }
                    if let Some(person) =
                        contact(edge, s + if forward { d } else { -d }, host, &mut work)?
                    {
                        if let Some(from) = &sender {
                            if distance(person.x - from.x, person.y - from.y) > 58. {
                                return Ok(Some(Walk {
                                    sender: sender.take().expect("selected sender"),
                                    recipient: person,
                                    distance: total - collected_at,
                                    _memory: output,
                                }));
                            }
                        } else {
                            sender = Some(person);
                            collected_at = total;
                        }
                    }
                    d += 7.;
                }
                travelled += length;
                choices.clear();
                for (next, fwd) in graph.adjacent(if forward {
                    &edge.raw().v
                } else {
                    &edge.raw().u
                }) {
                    work.charge(1 + seen.len() + next.raw().levels.as_ref().map_or(0, Vec::len))?;
                    if !seen.contains(&next.serial().0) && ground(next) && next.path().length() > 1.
                    {
                        if choices.len() == MAX_NEAR {
                            return Err(Error::Limit("foot courier adjacency"));
                        }
                        choices.push((next.as_ref(), *fwd));
                    }
                }
                if choices.is_empty() || (sender.is_none() && travelled > 50.) {
                    break;
                }
                work.charge(choices.len().saturating_mul(2))?;
                if choices.iter().any(|(e, _)| e.side() == 0.) {
                    choices.retain(|(e, _)| e.side() == 0.);
                }
                let pick = (random(host, &mut work)? * choices.len() as f64).floor() as usize;
                (edge, forward) = choices[pick];
                s = if forward { 0. } else { edge.path().length() };
            }
        }
        Ok(None)
    }
}

/// Existing complete Source call, preserving deterministic/access/RNG ordering.
pub fn plan<'a>(
    graph: &'a WalkGraph,
    near: impl IntoIterator<Item = &'a Arc<WalkEdge>>,
    me: Point,
    host: &mut impl Host,
) -> Result<Option<Walk>, Error> {
    match prepare(graph, near, me, host)? {
        Some(prepared) => prepared.plan(host),
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::RawStreetEdge;

    fn edge(id: &str, u: &str, v: &str, pts: &[Point], road: bool) -> RawStreetEdge {
        serde_json::from_value(serde_json::json!({"id":id,"u":u,"v":v,
            "pts":pts,"hw":if road {"residential"} else {"footway"},"width":if road {8.}else{1.},"name":id})).unwrap()
    }
    struct World {
        preflight: bool,
        checks: Vec<(Point, Point, i32)>,
        draws: Vec<f64>,
        used: usize,
    }
    impl World {
        fn clear(draws: Vec<f64>) -> Self {
            Self {
                preflight: false,
                checks: Vec::new(),
                draws,
                used: 0,
            }
        }
    }
    impl Host for World {
        fn preflight(&mut self, _: Point, radius: f64) -> Result<(), Error> {
            assert!((230. ..300.).contains(&radius));
            self.preflight = true;
            Ok(())
        }
        fn accessible(&mut self, a: Point, b: Point, level: i32) -> Result<bool, Error> {
            assert!(self.preflight);
            self.checks.push((a, b, level));
            Ok(true)
        }
        fn street(&mut self, _: Point) -> Result<Option<&str>, Error> {
            panic!("named Source path must not query names")
        }
        fn random(&mut self) -> Result<f64, Error> {
            let n = self.draws[self.used];
            self.used += 1;
            Ok(n)
        }
    }
    #[test]
    fn source_straight_contacts_preserve_offsets_query_order_rng_and_budget_owner() {
        let mut graph = WalkGraph::default();
        let batch = graph
            .add_batch(vec![edge("walk", "a", "b", &[[0., 0.], [400., 0.]], false)])
            .unwrap();
        let e = &batch.edges()[0];
        let before = graph.budget().usage().bytes;
        let mut w = World::clear(vec![0., 0.]);
        let prepared = prepare(&graph, [e, e], [100., 0.], &mut w)
            .unwrap()
            .unwrap();
        assert_eq!(w.used, 0, "pre-Core preparation cannot spend source RNG");
        assert_eq!(w.checks.len(), 1, "actual start access is prepared once");
        let walk = prepared.plan(&mut w).unwrap().unwrap();
        assert!(distance(walk.sender.x - 116., walk.sender.y + 0.25) < 1e-10);
        assert!(distance(walk.recipient.x - 207., walk.recipient.y + 0.25) < 1e-10);
        assert_eq!(walk.distance, 91.);
        assert_eq!(w.used, 2);
        let expected = [
            ([100., 0.], [100., 0.], 0),
            ([116., 0.], [116., -0.25], 0),
            ([115.3, -0.25], [116.7, -0.25], 0),
            ([116., -0.95], [116., 0.44999999999999996], 0),
            ([207., 0.], [207., -0.25], 0),
            ([206.3, -0.25], [207.7, -0.25], 0),
            ([207., -0.95], [207., 0.44999999999999996], 0),
        ];
        assert_eq!(w.checks.len(), expected.len());
        for ((a, b, level), (x, y, l)) in w.checks.iter().zip(expected) {
            assert_eq!(*level, l);
            assert!(distance(a[0] - x[0], a[1] - x[1]) < 1e-10);
            assert!(distance(b[0] - y[0], b[1] - y[1]) < 1e-10);
        }
        assert_eq!(graph.budget().usage().bytes, before + OUTPUT_BYTES);
        drop(walk);
        assert_eq!(graph.budget().usage().bytes, before);
        drop(graph.release(batch).unwrap());
    }
    #[test]
    fn source_prefers_actual_foot_adjacency_before_spending_branch_random() {
        let mut graph = WalkGraph::default();
        let batch = graph
            .add_batch(vec![
                edge("start", "a", "b", &[[0., 0.], [40., 0.]], false),
                edge("road", "b", "r", &[[40., 0.], [40., 200.]], true),
                edge("foot", "b", "f", &[[40., 0.], [200., 0.]], false),
            ])
            .unwrap();
        let mut w = World::clear(vec![0., 0., 0.99]);
        let walk = plan(&graph, [&batch.edges()[0]], [0., 0.], &mut w)
            .unwrap()
            .unwrap();
        assert_eq!(walk.sender.name, "start");
        assert_eq!(walk.recipient.name, "foot");
        assert_eq!(walk.distance, 89.);
        assert_eq!(w.used, 3);
        drop(walk);
        drop(graph.release(batch).unwrap());
    }
    #[test]
    fn missing_preflight_and_foreign_edges_are_not_null_or_rng_rerolls() {
        struct Missing;
        impl Host for Missing {
            fn preflight(&mut self, _: Point, _: f64) -> Result<(), Error> {
                Err(Error::Unready("real local coverage"))
            }
            fn accessible(&mut self, _: Point, _: Point, _: i32) -> Result<bool, Error> {
                panic!("missing coverage")
            }
            fn street(&mut self, _: Point) -> Result<Option<&str>, Error> {
                panic!("missing coverage")
            }
            fn random(&mut self) -> Result<f64, Error> {
                panic!("missing coverage must precede RNG")
            }
        }
        let mut graph = WalkGraph::default();
        let batch = graph
            .add_batch(vec![edge("walk", "a", "b", &[[0., 0.], [400., 0.]], false)])
            .unwrap();
        let before = graph.budget().usage().bytes;
        assert!(matches!(
            plan(&graph, batch.edges(), [0., 0.], &mut Missing),
            Err(Error::Unready("real local coverage"))
        ));
        assert_eq!(graph.budget().usage().bytes, before);
        assert!(matches!(
            plan(&WalkGraph::default(), batch.edges(), [0., 0.], &mut Missing),
            Err(Error::Invalid("foreign foot courier edge"))
        ));
        let retired = graph.release(batch).unwrap();
        assert!(matches!(
            plan(&graph, &retired, [0., 0.], &mut Missing),
            Err(Error::Invalid("foreign foot courier edge"))
        ));
    }
    #[test]
    fn genuine_no_ground_start_returns_null_without_spending_rng() {
        let mut graph = WalkGraph::default();
        let mut raw = edge("tunnel", "a", "b", &[[0., 0.], [400., 0.]], false);
        raw.tunnel = true;
        let batch = graph.add_batch(vec![raw]).unwrap();
        let mut w = World::clear(vec![]);
        assert!(
            plan(&graph, batch.edges(), [0., 0.], &mut w)
                .unwrap()
                .is_none()
        );
        assert!(w.checks.is_empty());
        assert_eq!(w.used, 0);
        drop(graph.release(batch).unwrap());
    }
}
