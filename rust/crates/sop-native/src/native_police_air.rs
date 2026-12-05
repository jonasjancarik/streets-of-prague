//! Actual police-air Source owner. No City lease, road body or second mover.
//! Leaving aircraft stay present until Source's distance retirement; storage
//! grows under the same Graph budget rather than imposing a departing cap.
use sop_core::{
    network::{GraphBudget, GraphMemory, NetworkError, Point},
    police::air,
};
use std::mem::size_of;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct Key {
    pub epoch: u32,
    pub serial: u32,
}
pub(crate) struct Entry {
    pub key: Key,
    pub aircraft: air::Aircraft,
    pub detailed: bool,
}
enum Stage {
    Select,
    Spawn(air::Spawn),
    Flights(usize),
}
struct Prefix {
    epoch: u32,
    stamp: u64,
    dt: f64,
    target: air::Target,
    want: usize,
    stage: Stage,
}
pub(crate) struct State {
    epoch: u32,
    next: u32,
    budget: GraphBudget,
    entries: Vec<Entry>,
    storage: Option<GraphMemory>,
    _memory: GraphMemory,
    prefix: Option<Prefix>,
    finished: Option<u64>,
    target: Option<air::Target>,
    demand: Option<Point>,
    draw_capacity: usize,
}
impl State {
    pub(crate) fn new(epoch: u32, budget: &GraphBudget) -> Result<Self, NetworkError> {
        if epoch == 0 {
            return Err(NetworkError::Invalid("police air Source epoch"));
        }
        let memory = budget.reserve_memory(size_of::<Self>())?;
        Ok(Self {
            epoch,
            next: 0,
            budget: budget.clone(),
            entries: Vec::new(),
            storage: None,
            _memory: memory,
            prefix: None,
            finished: None,
            target: None,
            demand: None,
            draw_capacity: 1,
        })
    }
    pub(crate) fn can_rebind_epoch(&self,old:u32,next:u32)->bool{self.epoch==old&&old.checked_add(1)==Some(next)&&!self.pending()&&self.entries.iter().all(|e|e.key.epoch==old)}
    pub(crate) fn rebind_epoch(&mut self,old:u32,next:u32)->Result<(),NetworkError>{if !self.can_rebind_epoch(old,next){return Err(NetworkError::Invalid("police air stopped Source epoch"));}self.epoch=next;for e in &mut self.entries{e.key.epoch=next;}Ok(())}
    pub(crate) fn entries(&self) -> &[Entry] {
        &self.entries
    }
    pub(crate) fn entries_mut(&mut self) -> &mut [Entry] {
        &mut self.entries
    }
    pub(crate) fn target(&self) -> Option<air::Target> {
        self.target
    }
    pub(crate) fn demand(&self) -> Option<Point> {
        self.demand
    }
    pub(crate) fn pending(&self) -> bool {
        self.prefix.is_some()
    }
    pub(crate) fn draw_capacity(&self) -> usize {
        self.draw_capacity
    }
    pub(crate) fn sees(&self, point: Point) -> bool {
        self.entries.iter().any(|e| e.aircraft.sees(point))
    }
    fn reserve_spawn(&mut self) -> Result<bool, NetworkError> {
        if self.entries.len() < self.entries.capacity() {
            return Ok(true);
        }
        let capacity = self
            .entries
            .capacity()
            .max(1)
            .checked_mul(2)
            .ok_or(NetworkError::Limit("police air storage arithmetic"))?;
        let bytes = capacity
            .checked_mul(size_of::<Entry>())
            .ok_or(NetworkError::Limit("police air retained arithmetic"))?;
        // The entire old allocation stays charged throughout this real overlap.
        let memory = match self.budget.reserve_memory(bytes) {
            Ok(memory) => memory,
            Err(NetworkError::Limit(_)) => return Ok(false),
            Err(error) => return Err(error),
        };
        let mut next = Vec::new();
        next.try_reserve_exact(capacity)
            .map_err(|_| NetworkError::Limit("police air storage allocation"))?;
        if next.capacity() != capacity {
            return Err(NetworkError::Limit("police air storage layout"));
        }
        next.append(&mut self.entries);
        self.entries = next;
        self.storage = Some(memory);
        Ok(true)
    }
    /// Caller is the retained Police phase BEFORE officer walking. `height`
    /// returns None only for genuine missing CPU/surface data, with that exact
    /// point exposed to Streaming. It must not be a fabricated height fallback.
    #[allow(
        clippy::too_many_arguments,
        reason = "One retained Source frame, two independent IO consumers and its cosmetic RNG"
    )]
    pub(crate) fn advance(
        &mut self,
        epoch: u32,
        stamp: u64,
        dt: f64,
        target: air::Target,
        want: usize,
        random: &mut impl FnMut() -> f64,
        height: &mut impl FnMut(Point) -> Result<Option<f64>, NetworkError>,
        pictures: &mut impl FnMut(usize) -> bool,
    ) -> Result<bool, NetworkError> {
        target.validate()?;
        if epoch == 0 || !dt.is_finite() || dt <= 0. || dt > 0.05 || want > 1 {
            return Err(NetworkError::Invalid("police air actual Source frame"));
        }
        if self.finished == Some(stamp) {
            return Ok(true);
        }
        if let Some(prefix) = &self.prefix {
            if prefix.epoch != epoch
                || prefix.stamp != stamp
                || prefix.dt != dt
                || prefix.want != want
                || prefix.target.point != target.point
                || prefix.target.velocity != target.velocity
            {
                return Err(NetworkError::Invalid("police air retained Source frame"));
            }
        } else {
            if self.finished.is_some_and(|s| stamp <= s) {
                return Err(NetworkError::Invalid("police air Source sequence"));
            }
            self.prefix = Some(Prefix {
                epoch,
                stamp,
                dt,
                target,
                want,
                stage: Stage::Select,
            });
        }
        self.demand = None;
        loop {
            let prefix = self.prefix.as_mut().unwrap();
            match &mut prefix.stage {
                Stage::Select => {
                    let watching = self
                        .entries
                        .iter()
                        .filter(|e| !e.aircraft.snapshot().leaving);
                    let mut count = 0;
                    let mut approaching = false;
                    for e in watching {
                        count += 1;
                        let p = e.aircraft.snapshot().point;
                        approaching |=
                            (p[0] - target.point[0]).hypot(p[1] - target.point[1]) > 200.;
                    }
                    if count < want && !approaching {
                        if self.next == u32::MAX {
                            return Err(NetworkError::Limit("police air full identity"));
                        }
                        self.draw_capacity = self.entries.len() + 1;
                        if !pictures(self.draw_capacity) {
                            return Ok(false);
                        }
                        if !self.reserve_spawn()? {
                            return Ok(false);
                        }
                        self.prefix.as_mut().unwrap().stage =
                            Stage::Spawn(air::Spawn::choose(target, random)?);
                    } else {
                        let mut seen = 0;
                        for entry in &mut self.entries {
                            if !entry.aircraft.snapshot().leaving {
                                if seen >= want {
                                    entry.aircraft.leave();
                                }
                                seen += 1;
                            }
                        }
                        self.prefix.as_mut().unwrap().stage = Stage::Flights(0);
                    }
                }
                Stage::Spawn(spawn) => {
                    let point = spawn.point();
                    let Some(height) = height(point)? else {
                        self.demand = Some(point);
                        return Ok(false);
                    };
                    let Stage::Spawn(spawn) =
                        std::mem::replace(&mut prefix.stage, Stage::Flights(0))
                    else {
                        unreachable!()
                    };
                    let aircraft = spawn.finish(height, random)?;
                    self.next += 1;
                    self.entries.push(Entry {
                        key: Key {
                            epoch: self.epoch,
                            serial: self.next,
                        },
                        aircraft,
                        detailed: false,
                    });
                    // Spawn is followed by the Source watching.slice(want)
                    // phase, including any previously retained departures.
                    let mut seen = 0;
                    for entry in &mut self.entries {
                        if !entry.aircraft.snapshot().leaving {
                            if seen >= want {
                                entry.aircraft.leave();
                            }
                            seen += 1;
                        }
                    }
                }
                Stage::Flights(index) => {
                    if *index == self.entries.len() {
                        self.entries.retain(|e| !e.aircraft.snapshot().gone);
                        self.target = Some(target);
                        self.finished = Some(stamp);
                        self.prefix = None;
                        return Ok(true);
                    }
                    let aircraft = &mut self.entries[*index].aircraft;
                    let point = aircraft.next_surface(dt, target)?;
                    let Some(height) = height(point)? else {
                        self.demand = Some(point);
                        return Ok(false);
                    };
                    aircraft.step(dt, target, &mut |actual| {
                        if actual != point {
                            return Err(NetworkError::Invalid("police air same chosen surface"));
                        }
                        Ok(height)
                    })?;
                    *index += 1;
                }
            }
        }
    }
    pub(crate) fn status(&self) -> serde_json::Value {
        serde_json::json!({"epoch":self.epoch,"stamp":self.finished,"pending":self.pending(),"demand":self.demand,
            "records":size_of::<Self>()+self.entries.capacity()*size_of::<Entry>(),"capacity":self.entries.capacity(),
            "watching":self.entries.iter().filter(|e|!e.aircraft.snapshot().leaving).count(),
            "aircraft":self.entries.iter().map(|e|serde_json::json!({"key":e.key,"state":e.aircraft.snapshot()})).collect::<Vec<_>>()})
    }
}
