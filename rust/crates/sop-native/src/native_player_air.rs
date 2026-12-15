//! Logical Source Choppers and one immutable requested R2 frame. Scene owns
//! their admitted kinematic bodies/queries. Neither pictures nor this list
//! create an independent movement solver or a City-car lease.
use anyhow::{Result, ensure};
use sop_core::{
    helicopter::{self as air, Chopper, Key, Snapshot},
    network::{GraphBudget, GraphMemory},
    play::Ground,
};
use sop_world::MapIndex;
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};

pub(crate) struct Entry {
    pub key: Key,
    pub aircraft: Chopper,
    pub exploded: bool,
    pub detailed: bool,
}
#[derive(Clone, Copy)]
#[cfg(feature = "rapier-physics")]
pub(crate) struct Credit {
    pub epoch: u32,
    pub sequence: u64,
    pub geometry: u64,
    pub dt: f64,
    pub controls: Option<air::Controls>,
}
struct Pad {
    point: [f64; 2],
    roof: bool,
    waiting: Option<Key>,
    served: bool,
}
#[cfg(feature = "rapier-physics")]
struct Requested {
    key: Key,
    step: air::Step,
    selected: bool,
}
#[cfg(feature = "rapier-physics")]
struct Frame {
    epoch: u32,
    sequence: u64,
    geometry: u64,
    dt: f64,
    controls: Option<air::Controls>,
    requested: Vec<Requested>,
    next: usize,
    _memory: GraphMemory,
}
#[cfg(not(feature = "rapier-physics"))]
type Frame = ();
pub(crate) struct State {
    epoch: u32,
    map: Weak<MapIndex>,
    budget: GraphBudget,
    entries: Vec<Entry>,
    storage: Option<GraphMemory>,
    pads: Vec<Pad>,
    next: u32,
    occupied: Option<Key>,
    frame: Option<Frame>,
    finished: Option<u64>,
    needed: Option<[[f64; 2]; 2]>,
    park_needed: Option<[[f64; 2]; 2]>,
    _memory: GraphMemory,
}
impl State {
    pub(crate) fn new(epoch: u32, map: &Arc<MapIndex>, budget: &GraphBudget) -> Result<Self> {
        ensure!(epoch > 0, "player aircraft Source epoch");
        let memory = budget
            .reserve_memory(size_of::<Self>() + 4 * size_of::<usize>() + 18 * size_of::<Pad>())?;
        let projection = map.projection()?;
        let mut pads = Vec::new();
        pads.try_reserve_exact(18)?;
        ensure!(pads.capacity() == 18, "actual helipad storage");
        for pad in air::pads::PADS {
            if projection.contains(pad.longitude, pad.latitude) {
                pads.push(Pad {
                    point: projection.to_local(pad.longitude, pad.latitude)?,
                    roof: pad.roof,
                    waiting: None,
                    served: false,
                });
            }
        }
        Ok(Self {
            epoch,
            map: Arc::downgrade(map),
            budget: budget.clone(),
            entries: Vec::new(),
            storage: None,
            pads,
            next: 0,
            occupied: None,
            frame: None,
            finished: None,
            needed: None,
            park_needed: None,
            _memory: memory,
        })
    }
    pub(crate) fn owns(&self, epoch: u32, map: &Arc<MapIndex>) -> bool {
        self.epoch == epoch && self.map.upgrade().is_some_and(|old| Arc::ptr_eq(&old, map))
    }
    pub(crate) fn entries(&self) -> &[Entry] {
        &self.entries
    }
    pub(crate) fn entries_mut(&mut self) -> &mut [Entry] {
        &mut self.entries
    }
    pub(crate) fn draw_capacity(&self) -> usize {
        self.entries.capacity().max(1)
    }
    /// Source carsNear is queried only within LIFE of the actual player. This
    /// does not stop far aircraft flight or remove any logical aircraft.
    #[cfg(feature = "rapier-physics")]
    pub(crate) fn contact_centres(
        &self,
        me: [f64; 2],
    ) -> impl Iterator<Item = [f64; 2]> + Clone + '_ {
        self.entries.iter().filter_map(move |e| {
            let s = e.aircraft.snapshot();
            (!s.wrecked && (s.point[0] - me[0]).hypot(s.point[1] - me[1]) <= 330.)
                .then_some(s.point)
        })
    }
    pub(crate) fn occupied(&self) -> Option<Key> {
        self.occupied
    }
    pub(crate) fn vehicle(&self, key: Key) -> Option<&Entry> {
        self.entries.iter().find(|e| e.key == key)
    }
    pub(crate) fn demand(&self) -> Option<[[f64; 2]; 2]> {
        self.needed.or(self.park_needed)
    }
    pub(crate) fn pending(&self) -> bool {
        self.frame.is_some()
    }
    pub(crate) fn set_occupied(&mut self, key: Option<Key>) -> Result<()> {
        ensure!(
            self.frame.is_none(),
            "aircraft boarding during a retained fixed credit"
        );
        ensure!(
            key.is_none_or(|key| self
                .vehicle(key)
                .is_some_and(|e| !e.aircraft.snapshot().wrecked)),
            "actual player aircraft boarding owner"
        );
        self.occupied = key;
        Ok(())
    }
    fn reserve_entry(&mut self) -> Result<bool> {
        if self.entries.len() < self.entries.capacity() {
            return Ok(true);
        }
        let capacity = self
            .entries
            .capacity()
            .max(1)
            .checked_mul(2)
            .ok_or_else(|| anyhow::anyhow!("aircraft storage arithmetic"))?;
        let bytes = capacity
            .checked_mul(size_of::<Entry>())
            .and_then(|n| n.checked_add(2 * size_of::<usize>()))
            .ok_or_else(|| anyhow::anyhow!("aircraft retained arithmetic"))?;
        let memory = match self.budget.reserve_memory(bytes) {
            Ok(memory) => memory,
            Err(sop_core::network::NetworkError::Limit(_)) => return Ok(false),
            Err(error) => return Err(error.into()),
        };
        let mut next = Vec::new();
        next.try_reserve_exact(capacity)?;
        ensure!(next.capacity() == capacity, "aircraft storage allocation");
        next.append(&mut self.entries);
        self.entries = next;
        self.storage = Some(memory);
        Ok(true)
    }
    /// Source parkHelicopters, at its existing half-second presentation cadence.
    /// Only actual loaded pads spawn; Source's >4 cleanup removes ONE eligible
    /// offscreen nonwaiting aircraft, never a four-aircraft content cap.
    pub(crate) fn park(
        &mut self,
        world: &impl Ground,
        mut loaded: impl FnMut([f64; 2]) -> bool,
        mut offscreen: impl FnMut([f64; 2]) -> bool,
        mut retire: impl FnMut(Key) -> Result<bool>,
    ) -> Result<bool> {
        if self.frame.is_some() {
            return Ok(false);
        }
        self.park_needed = None;
        for index in 0..self.pads.len() {
            let point = self.pads[index].point;
            if self.pads[index].waiting.is_some_and(|key| {
                Some(key) == self.occupied
                    || self
                        .vehicle(key)
                        .is_some_and(|e| e.aircraft.snapshot().wrecked)
            }) {
                self.pads[index].waiting = None;
            }
            if !loaded(point) {
                if let Some(key) = self.pads[index].waiting.filter(|_| offscreen(point)) {
                    if !retire(key)? {
                        return Ok(false);
                    }
                    self.entries.retain(|e| e.key != key);
                    self.pads[index].waiting = None;
                }
                self.pads[index].served = false;
                continue;
            }
            if self.pads[index].waiting.is_some() || self.pads[index].served && !offscreen(point) {
                continue;
            }
            if !world.ready(point[0], point[1]) {
                continue;
            }
            let bounds = [
                [point[0] - 8., point[1] - 8.],
                [point[0] + 8., point[1] + 8.],
            ];
            if !world.ready_region(bounds) {
                self.park_needed = Some(bounds);
                return Ok(false);
            }
            let z = if self.pads[index].roof {
                world.rooftop_at(point[0], point[1])
            } else {
                world.terrain_height(point[0], point[1])
            };
            if !z.is_finite()
                || !self.pads[index].roof
                    && (world.base_cell(point[0], point[1]) != 0
                        || world.water_at(point[0], point[1]) != Some(false))
            {
                continue;
            }
            let near = |h: Snapshot, radius: f64| {
                (h.point[0] - point[0]).hypot(h.point[1] - point[1]) < radius
                    && (h.z - z).abs() < 4.
            };
            if self.entries.iter().any(|e| {
                let h = e.aircraft.snapshot();
                !h.wrecked && near(h, 30.)
            }) {
                continue;
            }
            if let Some(at) = self.entries.iter().position(|e| {
                Some(e.key) != self.occupied
                    && e.aircraft.snapshot().wrecked
                    && near(e.aircraft.snapshot(), 6.)
            }) {
                let key = self.entries[at].key;
                if !retire(key)? {
                    return Ok(false);
                }
                self.entries.remove(at);
            }
            if !self.reserve_entry()? {
                return Ok(false);
            }
            let serial = self
                .next
                .checked_add(1)
                .ok_or_else(|| anyhow::anyhow!("aircraft Source serial exhausted"))?;
            let key = Key::new(self.epoch, serial).unwrap();
            let aircraft = match Chopper::new(world, point, std::f64::consts::FRAC_PI_2, z) {
                Ok(aircraft) => aircraft,
                Err(air::Error::Waiting(_)) => continue,
                Err(error) => anyhow::bail!("Source pad aircraft: {error:?}"),
            };
            self.next = serial;
            self.entries.push(Entry {
                key,
                aircraft,
                exploded: false,
                detailed: false,
            });
            self.pads[index].waiting = Some(key);
            self.pads[index].served = true;
        }
        let waiting = |key| self.pads.iter().any(|p| p.waiting == Some(key));
        if self.entries.iter().filter(|e| !waiting(e.key)).count() > 4
            && let Some(at) = self.entries.iter().position(|e| {
                Some(e.key) != self.occupied
                    && !waiting(e.key)
                    && offscreen(e.aircraft.snapshot().point)
            })
        {
            if !retire(self.entries[at].key)? {
                return Ok(false);
            }
            self.entries.remove(at);
        }
        Ok(true)
    }
    #[cfg(feature = "rapier-physics")]
    pub(crate) fn prepare(
        &mut self,
        credit: Credit,
        world: &impl Ground,
        mut relevant: impl FnMut(Key, Snapshot) -> Result<bool, air::Error>,
        mut sweep: impl FnMut(
            Key,
            air::BodyPose,
            air::BodyPose,
        ) -> Result<Option<air::Sweep>, air::Error>,
    ) -> Result<bool> {
        let Credit {
            epoch,
            sequence,
            geometry,
            dt,
            controls,
        } = credit;
        ensure!(
            epoch == self.epoch && sequence > 0 && dt > 0. && dt <= 0.05,
            "actual aircraft fixed credit"
        );
        ensure!(
            self.finished != Some(sequence),
            "aircraft Source frame already consumed"
        );
        ensure!(
            !self.entries.iter().any(|e| e.exploded),
            "unconsumed actual aircraft wreck transition"
        );
        if self.frame.is_none() {
            let bytes = size_of::<Frame>()
                + 2 * size_of::<usize>()
                + self.entries.len() * size_of::<Requested>();
            let memory = match self.budget.reserve_memory(bytes) {
                Ok(memory) => memory,
                Err(sop_core::network::NetworkError::Limit(_)) => return Ok(false),
                Err(error) => return Err(error.into()),
            };
            let mut requested = Vec::new();
            requested.try_reserve_exact(self.entries.len())?;
            ensure!(
                requested.capacity() == self.entries.len(),
                "aircraft frame allocation"
            );
            self.frame = Some(Frame {
                epoch,
                sequence,
                geometry,
                dt,
                controls,
                requested,
                next: 0,
                _memory: memory,
            });
        }
        let frame = self.frame.as_mut().unwrap();
        ensure!(
            frame.epoch == epoch
                && frame.sequence == sequence
                && frame.dt == dt
                && same_controls(frame.controls, controls),
            "retained actual aircraft credit"
        );
        if frame.geometry != geometry {
            // Static publication can complete during an IO hold. Re-evaluate
            // pure casts against that real owner with the SAME before/control
            // credit; no Source timer, RNG or actual movement has advanced.
            frame.requested.clear();
            frame.next = 0;
            frame.geometry = geometry;
        }
        while frame.next < self.entries.len() {
            let e = &self.entries[frame.next];
            let before = e.aircraft.snapshot();
            let selected = if before.wrecked {
                false
            } else if Some(e.key) == self.occupied || !before.resting {
                true
            } else {
                match relevant(e.key, before) {
                    Ok(selected) => selected,
                    Err(air::Error::Waiting(point)) => {
                        self.needed = Some([
                            [point[0] - 8., point[1] - 8.],
                            [point[0] + 8., point[1] + 8.],
                        ]);
                        return Ok(false);
                    }
                    Err(error) => anyhow::bail!("actual aircraft query relevance: {error:?}"),
                }
            };
            let blast_damage=frame.requested.iter().filter(|r|r.step.exploded).map(|r|{let h=r.step.snapshot();120.*(1.-(h.point[0]-before.point[0]).hypot(h.point[1]-before.point[1]).hypot(h.z-before.z)/sop_core::fire::BLAST).max(0.)}).sum();
            match e.aircraft.request_after_blasts(
                blast_damage, dt,
                (Some(e.key) == self.occupied).then_some(controls).flatten(),
                world,
                |from, to| {
                    if !selected {
                        return Err(air::Error::Invalid);
                    }
                    sweep(e.key, from, to)
                },
            ) {
                Ok(step) => {
                    frame.requested.push(Requested {
                        key: e.key,
                        step,
                        selected,
                    });
                    frame.next += 1;
                }
                Err(air::Error::Waiting(point)) => {
                    self.needed = Some([
                        [point[0] - 4., point[1] - 4.],
                        [point[0] + 4., point[1] + 4.],
                    ]);
                    return Ok(false);
                }
                Err(error) => anyhow::bail!("Source aircraft request: {error:?}"),
            }
        }
        self.needed = None;
        Ok(true)
    }
    #[cfg(feature = "rapier-physics")]
    pub(crate) fn requests(&self) -> impl Iterator<Item = (Key, Snapshot, Snapshot)> + '_ {
        self.frame.iter().flat_map(|f| {
            f.requested
                .iter()
                .filter(|r| r.selected)
                .map(|r| (r.key, r.step.before(), r.step.snapshot()))
        })
    }
    #[cfg(feature = "rapier-physics")]
    pub(crate) fn geometry_current(&self, revision: u64) -> bool {
        self.frame
            .as_ref()
            .is_some_and(|f| f.geometry == revision && f.next == self.entries.len())
    }
    // Static publication during R2 preparation invalidates the aircraft casts.
    // Re-evaluate the ordinary requests against the new geometry on the same
    // credit. The prepared Scene remains valid only if neither pass supplied
    // an aircraft query. Any actual change of membership needs the full retry.
    #[cfg(feature = "rapier-physics")]
    pub(crate) fn reprepare_unselected(
        &mut self, credit: Credit, revision: u64, world: &impl Ground,
        relevant: impl FnMut(Key, Snapshot) -> Result<bool, air::Error>,
        sweep: impl FnMut(Key, air::BodyPose, air::BodyPose) -> Result<Option<air::Sweep>, air::Error>,
    ) -> Result<bool> {
        if self.occupied.is_some() || self.demand().is_some()
            || !self.geometry_current(credit.geometry)
            || self.requests().next().is_some()
        {
            return Ok(false);
        }
        Ok(self.prepare(Credit { geometry: revision, ..credit }, world, relevant, sweep)?
            && self.requests().next().is_none())
    }
    #[cfg(feature = "rapier-physics")]
    pub(crate) fn commit(
        &mut self,
        epoch: u32,
        sequence: u64,
        mut readback: impl FnMut(Key, Snapshot) -> bool,
    ) -> Result<()> {
        let frame = self
            .frame
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("aircraft actual request absent"))?;
        ensure!(
            frame.epoch == epoch
                && frame.sequence == sequence
                && frame.next == self.entries.len()
                && frame.requested.len() == self.entries.len(),
            "aircraft complete Scene frame"
        );
        for (entry, request) in self.entries.iter().zip(&frame.requested) {
            ensure!(
                entry.key == request.key
                    && entry.aircraft.accepts(&request.step)
                    && if request.selected {
                        readback(entry.key, request.step.snapshot())
                    } else {
                        request.step.before().body_pose() == request.step.snapshot().body_pose()
                    },
                "aircraft same-body Scene readback"
            );
        }
        let frame = self.frame.take().unwrap();
        for (entry, request) in self.entries.iter_mut().zip(frame.requested) {
            entry.exploded = entry
                .aircraft
                .commit(request.step)
                .map_err(|e| anyhow::anyhow!("aircraft Source commit: {e:?}"))?;
        }
        self.finished = Some(sequence);
        self.needed = None;
        Ok(())
    }
    pub(crate) fn finished(&self, sequence:u64)->bool{self.finished==Some(sequence)&&self.frame.is_none()}
    #[cfg(feature = "rapier-physics")]
    pub(crate) fn impact(&mut self, key: Key, speed: f64) -> Result<()> {
        ensure!(
            self.frame.is_none(),
            "aircraft damage before Source pose publication"
        );
        let entry = self
            .entries
            .iter_mut()
            .find(|e| e.key == key)
            .ok_or_else(|| anyhow::anyhow!("aircraft actual contact owner absent"))?;
        entry
            .aircraft
            .impact(speed)
            .map_err(|e| anyhow::anyhow!("aircraft actual impact: {e:?}"))
    }
    pub(crate) fn hit(&mut self, key: Key, points: f64) -> Result<()> {
        ensure!(
            self.frame.is_none(),
            "aircraft health before Source pose publication"
        );
        let entry = self
            .entries
            .iter_mut()
            .find(|e| e.key == key)
            .ok_or_else(|| anyhow::anyhow!("aircraft actual health owner absent"))?;
        entry
            .aircraft
            .hit(points)
            .map_err(|e| anyhow::anyhow!("aircraft actual health: {e:?}"))
    }
    pub(crate) fn consume_explosion(&mut self, key: Key) -> Result<()> {
        let entry = self
            .entries
            .iter_mut()
            .find(|e| e.key == key)
            .ok_or_else(|| anyhow::anyhow!("aircraft actual wreck owner absent"))?;
        ensure!(
            entry.exploded && entry.aircraft.snapshot().wrecked,
            "actual once-only aircraft wreck transition"
        );
        entry.exploded = false;
        Ok(())
    }
}
#[cfg(feature = "rapier-physics")]
fn same_controls(a: Option<air::Controls>, b: Option<air::Controls>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.movement == b.movement && a.turn == b.turn && a.up == b.up && a.down == b.down
        }
        _ => false,
    }
}

#[cfg(test)]
#[test]
fn actual_praha_pad_retries_support_and_requires_retirement_acknowledgement() {
    struct GroundAtPad(bool);
    impl Ground for GroundAtPad {
        fn height(&self, _: f64, _: f64) -> f64 { 200. }
        fn rooftop_at(&self, _: f64, _: f64) -> f64 { 200. }
        fn water_at(&self, _: f64, _: f64) -> Option<bool> { Some(false) }
        fn solid(&self, _: f64, _: f64) -> bool { false }
        fn ready_region(&self, _: [[f64;2];2]) -> bool { self.0 }
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../public/data/praha_now/index.json");
    let map = Arc::new(MapIndex::decode(&std::fs::read(path).unwrap()).unwrap());
    let mut city = State::new(1, &map, &GraphBudget::new(Default::default())).unwrap();
    let at = city.pads[0].point;
    assert!(!city.park(&GroundAtPad(false), |p| p == at, |_| false, |_| unreachable!()).unwrap());
    assert!(city.entries.is_empty() && city.park_needed.is_some());
    let ground = GroundAtPad(true);
    assert!(city.park(&ground, |p| p == at, |_| false, |_| unreachable!()).unwrap());
    let key = city.entries[0].key;
    assert_eq!(city.pads[0].waiting, Some(key));
    assert!(city.park(&ground, |_| false, |_| false, |_| unreachable!()).unwrap());
    assert!(!city.park(&ground, |_| false, |_| true, |k| { assert_eq!(k,key); Ok(false) }).unwrap());
    assert_eq!(city.entries[0].key, key);
    assert_eq!(city.pads[0].waiting, Some(key));
    assert!(city.park(&ground, |_| false, |_| true, |k| { assert_eq!(k,key); Ok(true) }).unwrap());
    assert!(city.entries.is_empty() && city.pads[0].waiting.is_none());
}

#[cfg(all(test, feature = "rapier-physics"))]
#[test]
fn air_revision_rechecks_relevance_and_rejects_changed_scene_inputs() {
    struct Flat;
    impl Ground for Flat {
        fn height(&self, _: f64, _: f64) -> f64 { 0. }
        fn water_at(&self, _: f64, _: f64) -> Option<bool> { Some(false) }
        fn solid(&self, _: f64, _: f64) -> bool { false }
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../public/data/praha_now/index.json");
    let map = Arc::new(MapIndex::decode(&std::fs::read(path).unwrap()).unwrap());
    let mut state = State::new(1, &map, &GraphBudget::new(Default::default())).unwrap();
    let credit = Credit { epoch: 1, sequence: 7, geometry: 3, dt: 1. / 60., controls: None };
    assert!(!state.reprepare_unselected(credit, 4, &Flat, |_, _| unreachable!(), |_, _, _| unreachable!()).unwrap());
    assert!(state.prepare(credit, &Flat, |_, _| unreachable!(), |_, _, _| unreachable!()).unwrap());
    for bad in [
        Credit { sequence: 8, ..credit }, Credit { epoch: 2, ..credit },
        Credit { dt: 1. / 30., ..credit },
        Credit { controls: Some(air::Controls { movement: 0., turn: 0., up: true, down: false }), ..credit },
    ] {
        assert!(state.reprepare_unselected(bad, 4, &Flat, |_, _| unreachable!(), |_, _, _| unreachable!()).is_err());
        assert!(state.geometry_current(3));
    }
    state.park_needed = Some([[0.; 2]; 2]);
    assert!(!state.reprepare_unselected(credit, 4, &Flat, |_, _| unreachable!(), |_, _, _| unreachable!()).unwrap());
    state.park_needed = None;
    assert!(state.reprepare_unselected(credit, 4, &Flat, |_, _| unreachable!(), |_, _, _| unreachable!()).unwrap());
    assert!(state.geometry_current(4));
    assert!(!state.reprepare_unselected(credit, 5, &Flat, |_, _| unreachable!(), |_, _, _| unreachable!()).unwrap());
    assert_eq!(state.requests().count(), 0);
    state.commit(1, 7, |_, _| unreachable!()).unwrap();
    assert!(state.finished(7));
    assert!(state.commit(1, 7, |_, _| unreachable!()).is_err());
    assert!(state.reserve_entry().unwrap());
    state.entries.push(Entry { key: Key::new(1, 1).unwrap(),
        aircraft: Chopper::new(&Flat, [0., 0.], 0., 0.).unwrap(), exploded: false, detailed: false });
    let next = Credit { sequence: 8, geometry: 4, ..credit };
    assert!(state.prepare(next, &Flat, |_, _| Ok(false), |_, _, _| unreachable!()).unwrap());
    let mut scans = 0;
    assert!(state.reprepare_unselected(next, 5, &Flat, |_, _| {
        scans += 1;
        Ok(false)
    }, |_, _, _| unreachable!()).unwrap());
    assert_eq!(scans, 1);
    assert!(state.geometry_current(5));
    assert!(!state.finished(8));
    let now = Credit { geometry: 5, ..next };
    assert!(!state.reprepare_unselected(now, 6, &Flat, |_, _| Ok(true), |_, _, _| Ok(None)).unwrap());
    assert!(state.geometry_current(6));
    assert_eq!(state.requests().count(), 1);
    assert!(!state.reprepare_unselected(Credit { geometry: 6, ..next }, 7, &Flat,
        |_, _| unreachable!(), |_, _, _| unreachable!()).unwrap());
    assert!(state.geometry_current(6));
    assert!(!state.finished(8));
}
