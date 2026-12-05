//! Source placeAt's optional500m refresh on the existing bounded job/Graph owners.
//! No simulation clock, World/GPU pin, geometry publication or persistent schema.
use crate::{Event, assets::dynamic_country::Credit, profiling::TrackedAssets};
use anyhow::{Result, ensure};
use sop_core::network::{GraphBudget, GraphMemory};
use sop_world::{
    MapIndex,
    countryside::{
        memory::WORKING_BYTES,
        places::{Place, place_at},
    },
    streaming::TileId,
};
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, Ordering},
};
pub const OUTPUT_BYTES: usize = sop_world::countryside::places::OUTPUT_BYTES;
const OWNER_BYTES: usize = 32 * 1024;
pub struct Work {
    index: Arc<MapIndex>,
    epoch: u64,
    serial: u64,
    at: [f64; 2],
    cancel: Arc<AtomicBool>,
    _stage: GraphMemory,
    output: GraphMemory,
}

pub struct Finished {
    work: Work,
    result: Result<Vec<Place>, String>,
}
struct Pending {
    epoch: u64,
    serial: u64,
    cancel: Arc<AtomicBool>,
}
struct Ready {
    at: [f64; 2],
    list: Vec<Place>,
    _output: GraphMemory,
}
pub struct Query {
    pub epoch: u64,
    pub at: [f64; 2],
}
#[derive(Default)]
pub struct State {
    epoch: u64,
    map: Weak<MapIndex>,
    serial: u64,
    pending: Option<Pending>,
    ready: Option<Ready>,
    attempt: Option<([f64; 2], usize)>,
    error: Option<String>,
    _owner: Option<GraphMemory>,
}
impl Drop for State {
    fn drop(&mut self) {
        if let Some(p) = &self.pending {
            p.cancel.store(true, Ordering::Release);
        }
    }
}
impl State {
    pub fn pending(&self) -> usize {
        usize::from(self.pending.is_some())
    }
    pub fn at(&self, p: [f64; 2]) -> Option<&str> {
        self.ready.as_ref().and_then(|r| place_at(&r.list, p))
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"pending":self.pending.is_some(),"epoch":self.epoch,"at":self.ready.as_ref().map(|r|r.at),"count":self.ready.as_ref().map_or(0,|r|r.list.len()),"name":self.ready.as_ref().and_then(|r|self.at(r.at)),"error":self.error,"worker_bytes":WORKING_BYTES,"output_limit":OUTPUT_BYTES})
    }
    pub fn start(
        &mut self,
        index: Arc<MapIndex>,
        source: Arc<TrackedAssets>,
        budget: &GraphBudget,
        query: Query,
        runtime: &tokio::runtime::Runtime,
        proxy: &winit::event_loop::EventLoopProxy<Event>,
    ) -> Result<bool> {
        let Query { epoch, at } = query;
        if source.inner.dynamic_country().is_none() {
            return Ok(false);
        }
        ensure!(at.into_iter().all(f64::is_finite), "country place position");
        if self.epoch != epoch || !self.map.ptr_eq(&Arc::downgrade(&index)) {
            if let Some(p) = &self.pending {
                p.cancel.store(true, Ordering::Release);
            }
            self.epoch = epoch;
            self.map = Arc::downgrade(&index);
            self.ready = None;
            self.attempt = None;
            self.error = None;
        }
        if self.pending.is_some()
            || self
                .ready
                .as_ref()
                .is_some_and(|r| (at[0] - r.at[0]).hypot(at[1] - r.at[1]) <= 500.)
        {
            return Ok(false);
        }
        let usage = budget.usage().bytes;
        if self
            .attempt
            .is_some_and(|(p, b)| b == usage && (at[0] - p[0]).hypot(at[1] - p[1]) <= 500.)
        {
            return Ok(false);
        }
        self.attempt = Some((at, usage));
        if self._owner.is_none() {
            self._owner = Some(budget.reserve_memory(OWNER_BYTES)?);
        }
        let output = budget.reserve_memory(OUTPUT_BYTES)?;
        let stage = budget.reserve_memory(WORKING_BYTES)?;
        self.serial = self
            .serial
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("country places serial exhausted"))?;
        let cancel = Arc::new(AtomicBool::new(false));
        self.pending = Some(Pending {
            epoch,
            serial: self.serial,
            cancel: cancel.clone(),
        });
        let work = Work {
            index,
            epoch,
            serial: self.serial,
            at,
            cancel,
            _stage: stage,
            output,
        };
        let proxy = proxy.clone();
        runtime.spawn(async move {
            let result = async {
                let tile = TileId(
                    ((at[0] + work.index.origin[0]) / work.index.tile).floor() as i32,
                    ((at[1] + work.index.origin[1]) / work.index.tile).floor() as i32,
                );
                let scope = source.inner.scoped_country(
                    work.index.clone(),
                    tile,
                    work.cancel.clone(),
                    Credit::Places(&work._stage),
                )?;
                scope.places(at).await
            }
            .await
            .map_err(|e: anyhow::Error| {
                let mut text = e.to_string();
                if text.len() > 4096 {
                    let mut n = 4096;
                    while !text.is_char_boundary(n) {
                        n -= 1;
                    }
                    text.truncate(n);
                }
                text
            });
            let _ = proxy.send_event(Event::CountryPlaces(Box::new(Finished { work, result })));
        });
        Ok(true)
    }
    pub fn complete(&mut self, done: Finished, index: &Arc<MapIndex>) {
        let Finished { work, result } = done;
        if self
            .pending
            .as_ref()
            .is_none_or(|p| p.epoch != work.epoch || p.serial != work.serial)
        {
            return;
        }
        self.pending = None;
        if work.cancel.load(Ordering::Acquire)
            || self.epoch != work.epoch
            || !Arc::ptr_eq(index, &work.index)
            || !self.map.ptr_eq(&Arc::downgrade(index))
        {
            return;
        }
        let Work { at, output, .. } = work;
        match result {
            Ok(list) => {
                self.ready = Some(Ready {
                    at,
                    list,
                    _output: output,
                });
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }
}
