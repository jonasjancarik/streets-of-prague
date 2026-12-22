//! Source main.ts peopleWanted/scatter sampler. Logical population is independent
//! of the host's local rigid-contact and special callback reservations.
use super::{Crowd, Error, Spot, State};
use crate::city_identity::CityActorId;
use crate::network::{OwnedAllocation, WalkEdge, WalkGraph, WalkGraphIdentity};
use std::sync::Arc;
pub const PEOPLE: usize = 1200;
pub const FLOOR: f64 = 150.;
pub const FEW: f64 = 40.;
pub const LIFE_RADIUS: f64 = 330.;
pub const EXTRA_PICTURES: usize = 16;
pub const MAX_FACTOR: usize = 10;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    factor: f64,
    room: usize,
}
impl Settings {
    /// Source sizes the constructor room from saved Custom even under a preset.
    pub fn new(factor: f64, saved_custom: Option<f64>) -> Result<Self, Error> {
        if !factor.is_finite()
            || !(0. ..=MAX_FACTOR as f64).contains(&factor)
            || saved_custom.is_some_and(|v| !v.is_finite() || v < 0.)
        {
            return Err(Error::Invalid("Source crowd factor"));
        }
        let room = (saved_custom
            .unwrap_or(1.)
            .ceil()
            .clamp(2., MAX_FACTOR as f64)) as usize;
        Ok(Self { factor, room })
    }
    /// Live Source density changes retain the process-start constructor room.
    pub fn with_factor(self, factor: f64) -> Result<Self, Error> {
        if !factor.is_finite() || !(0. ..=MAX_FACTOR as f64).contains(&factor) { return Err(Error::Invalid("Source crowd factor")); }
        Ok(Self { factor, ..self })
    }
    pub fn factor(self) -> f64 {
        self.factor
    }
    pub fn room(self) -> usize {
        self.room
    }
    pub fn constructor_count(self) -> usize {
        PEOPLE * self.room
    }
    pub fn capacity(self) -> usize {
        self.constructor_count() + EXTRA_PICTURES
    }
    /// Draw retains Source edge occurrence/order; never deduplicate it.
    /// Few is actual inside-map40, or its measured country built-up fraction.
    pub fn wanted(self, draw: f64, few: f64) -> Result<usize, Error> {
        if !draw.is_finite() || draw < 0. || !few.is_finite() || !(0. ..=FEW).contains(&few) {
            return Err(Error::Invalid("Source crowd demand"));
        }
        let usual = (few + draw).min(PEOPLE as f64);
        Ok(
            (usual.min(FLOOR) + (usual - FLOOR).max(0.) * self.factor.min(self.room as f64)).round()
                as usize,
        )
    }
}
impl Default for Settings {
    fn default() -> Self {
        Self { factor: 1., room: 2 }
    }
}
pub enum Action {
    Retire(CityActorId),
    Relocate(CityActorId, Spot),
    Add(Spot),
    Complete,
}
enum Phase {
    Retire { next: usize, done: usize },
    Relocate { next: usize },
    Add { done: usize },
    Complete,
}
/// One frozen Source scatterPeople call. Its owner retains the returned actual
/// action/cursor through support holds, then asks for the following action once.
/// The real host retirement callback preserves contact and mission witnesses.
pub struct Pass {
    sampler: Sampler,
    want: usize,
    only_far: bool,
    centre: [f64; 2],
    phase: Phase,
    _memory: OwnedAllocation,
}
impl Pass {
    pub fn new(
        graph: &WalkGraph,
        crowd: &Crowd,
        sampler: Sampler,
        want: usize,
        only_far: bool,
        centre: [f64; 2],
    ) -> Result<Self, Error> {
        if !sampler.owns_graph(graph) || want > crowd.capacity()
            || !centre.into_iter().all(f64::is_finite) {
            return Err(Error::Invalid("Source scatter frame owner/demand"));
        }
        let memory = graph.budget().reserve_owned(0, std::mem::size_of::<Self>() + 32)?;
        let phase = if sampler.is_empty() { Phase::Complete }
            else { Phase::Retire { next: crowd.people().len(), done: 0 } };
        Ok(Self { sampler, want, only_far, centre, phase, _memory: memory })
    }
    /// Periodic offscreen maintenance can defer an unresolved choice.
    /// Initial population, arrivals and physical callbacks remain strict.
    pub fn ambient(&self) -> bool { self.only_far }

    /// Number of original positions already visited by this pass. A
    /// returned relocation can still be waiting for its chosen ground.
    pub fn relocation_prefix(&self) -> Option<usize> {
        if self.only_far { return None; }
        match self.phase {
            Phase::Retire { .. } => Some(0),
            Phase::Relocate { next } => Some(next),
            Phase::Add { .. } | Phase::Complete => None,
        }
    }
    pub fn next(
        &mut self,
        crowd: &Crowd,
        random: &mut dyn FnMut() -> f64,
        offscreen: &mut dyn FnMut([f64; 2]) -> bool,
        kept: &dyn Fn(CityActorId) -> bool,
    ) -> Result<Action, Error> {
        let most = if self.only_far { 20 } else { usize::MAX };
        loop {
            match &mut self.phase {
                Phase::Retire { next, done } => {
                    if *next == 0 || crowd.people().len() <= self.want || *done == most {
                        self.phase = Phase::Relocate { next: 0 };
                        continue;
                    }
                    *next -= 1;
                    let Some(a) = crowd.people().get(*next) else {
                        return Err(Error::Invalid("Source scatter retirement cursor"));
                    };
                    let p = a.person();
                    if p.state == State::Walk && !p.kept && !kept(a.id())
                        && (!self.only_far || offscreen([p.x, p.y])) {
                        *done += 1;
                        return Ok(Action::Retire(a.id()));
                    }
                }
                Phase::Relocate { next } => {
                    let Some(a) = crowd.people().get(*next) else {
                        self.phase = Phase::Add { done: 0 };
                        continue;
                    };
                    *next += 1;
                    let p = a.person();
                    // Relocation puts a person back on their feet. A casualty
                    // is still awaiting care between a wreck and the next
                    // ambulance scan, even if neither a call nor a rig owns it.
                    if p.kept
                        || (self.only_far || p.state == State::Hold)
                            && (p.x - self.centre[0]).hypot(p.y - self.centre[1]) < LIFE_RADIUS
                        || self.only_far && crate::ambulance::PatientTarget::needs_call(p, self.centre)
                        || kept(a.id()) {
                        continue;
                    }
                    let at = if self.only_far {
                        self.sampler.pick(random, Some(offscreen))?
                    } else { self.sampler.pick(random, None)? };
                    if let Some(at) = at { return Ok(Action::Relocate(a.id(), at)); }
                }
                Phase::Add { done } => {
                    if crowd.people().len() >= self.want || *done == most {
                        self.phase = Phase::Complete;
                        continue;
                    }
                    *done += 1;
                    let at = if self.only_far {
                        self.sampler.pick(random, Some(offscreen))?
                    } else { self.sampler.pick(random, None)? };
                    if let Some(at) = at { return Ok(Action::Add(at)); }
                    self.phase = Phase::Complete;
                }
                Phase::Complete => return Ok(Action::Complete),
            }
        }
    }
}
/// One Source replenishment pass: actual duplicate occurrences and cumulative
/// f64 boundaries, charged before vectors allocate. Geometry is shared via Arc.
pub struct Sampler {
    owner: WalkGraphIdentity,
    edges: Vec<Arc<WalkEdge>>,
    up_to: Vec<f64>,
    total: f64,
    _allocation: OwnedAllocation,
}
impl Sampler {
    pub fn new(
        graph: &WalkGraph,
        edges: &[Arc<WalkEdge>],
        weight: impl FnMut(&WalkEdge) -> Result<f64, Error>,
    ) -> Result<Self, Error> {
        Self::from_ordered(graph, edges.len(), edges.iter(), weight)
    }

    /// Borrow the ordered tile receipts directly. Each occurrence, including
    /// duplicates, owns exactly one retained edge and cumulative weight.
    pub fn from_ordered<'a>(
        graph: &WalkGraph,
        count: usize,
        edges: impl Iterator<Item = &'a Arc<WalkEdge>>,
        mut weight: impl FnMut(&WalkEdge) -> Result<f64, Error>,
    ) -> Result<Self, Error> {
        let bytes = count
            .checked_mul(std::mem::size_of::<Arc<WalkEdge>>() + std::mem::size_of::<f64>())
            .and_then(|n| n.checked_add(std::mem::size_of::<Self>() + 64))
            .ok_or(Error::Limit("Source crowd sampler bytes"))?;
        let allocation = graph.budget().reserve_owned(0, bytes)?;
        let mut selected = Vec::new();
        let mut up_to = Vec::new();
        selected
            .try_reserve_exact(count)
            .map_err(|_| Error::Limit("Source crowd sampler edges"))?;
        up_to
            .try_reserve_exact(count)
            .map_err(|_| Error::Limit("Source crowd sampler weights"))?;
        let mut total = 0.;
        for e in edges {
            if selected.len() == count {
                return Err(Error::Invalid("Source crowd sampler count"));
            }
            if !graph.owns_edge(e) {
                return Err(Error::Invalid("Source crowd sampler owner"));
            }
            let n = weight(e)?;
            if !n.is_finite() || n < 0. {
                return Err(Error::Invalid("Source crowd sampler weight"));
            }
            total += n;
            if !total.is_finite() {
                return Err(Error::Limit("Source crowd sampler total"));
            }
            selected.push(e.clone());
            up_to.push(total);
        }
        if selected.len() != count {
            return Err(Error::Invalid("Source crowd sampler count"));
        }
        Ok(Self {
            owner: graph.identity(),
            edges: selected,
            up_to,
            total,
            _allocation: allocation,
        })
    }
    pub fn owns_graph(&self, graph: &WalkGraph) -> bool {
        graph.owns_identity(&self.owner)
    }
    pub fn len(&self) -> usize {
        self.edges.len()
    }
    pub fn is_empty(&self) -> bool {
        self.edges.is_empty()
    }
    pub fn total(&self) -> f64 {
        self.total
    }
    /// Exact Source pickPerson's at-most8 attempts and two draws per attempt.
    /// The predicate is the same frozen-frame offscreen test; missing support
    /// is never substituted as clear. Placement uses the retained Crowd cursor.
    pub fn pick(
        &self,
        random: &mut dyn FnMut() -> f64,
        mut ok: Option<&mut dyn FnMut([f64; 2]) -> bool>,
    ) -> Result<Option<Spot>, Error> {
        if self.edges.is_empty() {
            return Ok(None);
        }
        let sample = |r: &mut dyn FnMut() -> f64| {
            let v = r();
            if v.is_finite() && (0. ..1.).contains(&v) {
                Ok(v)
            } else {
                Err(Error::Invalid("Source crowd sampler random"))
            }
        };
        for _ in 0..8 {
            let x = sample(random)? * self.total;
            let mut lo = 0;
            let mut hi = self.up_to.len() - 1;
            while lo < hi {
                let mid = (lo + hi) >> 1;
                if self.up_to[mid] < x {
                    lo = mid + 1;
                } else {
                    hi = mid;
                }
            }
            let edge = self.edges[lo].clone();
            let station = sample(random)? * edge.path().length();
            let p = edge.path().at(station);
            if ok.as_mut().is_none_or(|f| f([p.x, p.y])) {
                return Ok(Some(Spot { edge, station }));
            }
        }
        Ok(None)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordered_sampler_keeps_duplicates_and_releases_incomplete_receipts() {
        let mut graph = WalkGraph::default();
        let _batch = graph.add_batch(serde_json::from_value(serde_json::json!([
            {"id":"a","u":"a","v":"b","hw":"footway","width":4,"pts":[[0,0],[100,0]]},
            {"id":"b","u":"b","v":"c","hw":"footway","width":4,"pts":[[100,0],[130,0]]}
        ])).unwrap()).unwrap();
        let before = graph.budget().usage().bytes;
        let edges = || [1,0,1].into_iter().map(|i| &graph.edges()[i]);
        for count in [2,4] {
            assert!(Sampler::from_ordered(&graph, count, edges(), |_| Ok(1.)).is_err());
            assert_eq!(graph.budget().usage().bytes, before);
        }
        let sampler = Sampler::from_ordered(&graph, 3, edges(), |e| Ok(e.path().length())).unwrap();
        assert_eq!(sampler.up_to, [30.,130.,160.]);
        assert!(sampler.edges.iter().zip(edges()).all(|(a,b)| Arc::ptr_eq(a,b)));
        drop(sampler);
        assert_eq!(graph.budget().usage().bytes, before);
    }

    #[test]
    fn source_room_and_footfall_targets_keep_floor_and_custom_math() {
        let default = Settings::new(1., None).unwrap();
        assert_eq!(
            (default.constructor_count(), default.capacity()),
            (2400, 2416)
        );
        assert_eq!(default.wanted(1954.397668, 40.).unwrap(), 1200);
        assert_eq!(default.wanted(325.356817, 40.).unwrap(), 365);
        assert_eq!(
            Settings::new(0.25, None)
                .unwrap()
                .wanted(1954.397668, 40.)
                .unwrap(),
            413
        );
        let custom = Settings::new(10., Some(10.)).unwrap();
        assert_eq!(
            (custom.constructor_count(), custom.capacity()),
            (12000, 12016)
        );
        assert_eq!(custom.wanted(1954.397668, 40.).unwrap(), 10650);
        assert_eq!(default.wanted(0., 4.).unwrap(), 4);
        assert!(default.wanted(f64::NAN, 40.).is_err());
        let zero=default.with_factor(0.).unwrap();assert_eq!(zero.room(),default.room());assert_eq!(zero.wanted(1954.397668,40.).unwrap(),150);assert_eq!(zero.wanted(0.,40.).unwrap(),40);
        assert_eq!(zero.with_factor(10.).unwrap().wanted(1954.397668,40.).unwrap(),2250);
        for saved in 0..=10{let s=Settings::new(1.,Some(f64::from(saved))).unwrap();let room=(saved as usize).clamp(2,10);assert_eq!((s.room(),s.constructor_count(),s.capacity()),(room,1200*room,1200*room+16));assert_eq!(s.with_factor(0.).unwrap().capacity(),s.capacity());}
        for factor in [f64::NAN,f64::INFINITY,-0.1,10.1]{assert!(default.with_factor(factor).is_err());}

    }
}
