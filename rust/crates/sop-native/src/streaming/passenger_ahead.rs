//! Source checks the actual route every 60 metres while requesting fast
//! travel. Feed those very same observations to the optional CPU tile queue.
//! A corner can put the missing tile outside both the eye and velocity rings.
use super::{Coverage, Streaming, TileId, merge_demand_role};
use sop_world::streaming::Demand;

// Leave room for the first unready sample even on pathological long probes.
// This bounds only prefetch. Every point still goes through live readiness.
#[derive(Default)]
pub(crate) struct PassengerAhead {
    seen: [Option<TileId>; 32],
    count: usize,
    missing: Option<TileId>,
    excess: usize,
}
impl PassengerAhead {
    pub(crate) fn probe(
        &mut self,
        coverage: &Coverage,
        point: [f64; 2],
        ready: impl FnOnce() -> bool,
    ) -> Option<bool> {
        let id = coverage.at(point)?;
        let loaded = ready();
        if !loaded {
            self.missing = Some(id);
        } else if !self.seen[..self.count].contains(&Some(id)) {
            if self.count < self.seen.len() {
                self.seen[self.count] = Some(id);
                self.count += 1;
            } else {
                self.excess += 1;
            }
        }
        Some(loaded)
    }
    pub(super) fn request(&self, demand: &mut Vec<Demand>) {
        for tile in self
            .missing
            .into_iter()
            .chain(self.seen[..self.count].iter().flatten().copied())
        {
            let prediction = Demand {
                tile,
                priority: 2500,
                required: false,
                cpu_required: false,
                gpu_requested: false,
            };
            if let Some(old) = demand.iter_mut().find(|r| r.tile == tile) {
                merge_demand_role(old, prediction);
            } else {
                demand.push(prediction);
            }
        }
    }
}
impl Streaming {
    pub(crate) fn passenger_path(&mut self, path: PassengerAhead) {
        // A newly blocked route should enqueue at the next redraw. Do not
        // rebuild demand at simulation frequency while the job is in flight.
        if path.missing.is_some() && self.passenger_ahead.missing != path.missing {
            self.last_demand = None;
        }
        self.passenger_ahead = path;
    }
    pub(crate) fn passenger_path_status(&self) -> serde_json::Value {
        let path = &self.passenger_ahead;
        serde_json::json!({"loaded_tiles":path.count,"missing":path.missing.map(|t|[t.0,t.1]),"excess_prefetch_samples":path.excess})
    }
}
