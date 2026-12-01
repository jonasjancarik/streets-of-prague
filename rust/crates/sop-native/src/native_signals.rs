//! Additive native logical signal readiness, actual map/budget owner and one-use
//! source clock snapshot. Root owns asset IO, errors, lifecycle and live wiring.
use sop_core::{
    network::{DriveGraph, GraphBudget, NetworkError},
    signals::Counts,
};
use sop_world::{MapIndex, signals::Source};
use std::{mem::size_of, sync::Arc};

/// Cold worker helper; never creates a replacement graph or reservation budget.
#[allow(dead_code)] // Integration owner wires actual AssetSource bytes after this checkpoint.
pub fn prepare(
    index: Arc<MapIndex>,
    budget: &GraphBudget,
    bytes: &[u8],
) -> anyhow::Result<Arc<Source>> {
    Ok(Arc::new(Source::decode(index, bytes, budget)?))
}
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize)]
pub struct Queries {
    pub queried: usize,
    pub held: usize,
    pub stopping: usize,
    pub nearest: Option<f64>,
}
impl Queries {
    pub(crate) fn add(&mut self, a: sop_core::traffic::SignalAhead) {
        self.queried += 1;
        self.held += usize::from(a.held);
        if a.distance.is_finite() {
            self.stopping += 1;
            self.nearest = Some(self.nearest.map_or(a.distance, |d| d.min(a.distance)));
        }
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Status {
    pub requested: bool,
    pub ready: bool,
    pub time_ready: bool,
    pub supplied_time: Option<f64>,
    pub last_time: Option<f64>,
    pub source_hash: Option<[u8; 32]>,
    pub counts: Option<Counts>,
    pub source_cpu_bytes: usize,
    pub adapter_bytes: usize,
    pub queries: Queries,
}
pub(crate) struct State {
    budget: GraphBudget,
    requested: bool,
    pub(crate) source: Option<Arc<Source>>,
    time: Option<f64>,
    last_time: Option<f64>,
    pub(crate) queries: Queries,
}
impl State {
    pub(crate) fn new(graph: &DriveGraph) -> Self {
        Self {
            budget: graph.budget().clone(),
            requested: false,
            source: None,
            time: None,
            last_time: None,
            queries: Default::default(),
        }
    }
    pub(crate) fn require(&mut self) {
        self.requested = true;
    }
    pub(crate) fn install(
        &mut self,
        source: Arc<Source>,
        index: &Arc<MapIndex>,
    ) -> Result<(), NetworkError> {
        if !source.owns(index) || !source.uses_budget(&self.budget) {
            return Err(NetworkError::Invalid("native signal map/budget owner"));
        }
        if let Some(old) = &self.source {
            if !Arc::ptr_eq(old, &source) {
                return Err(NetworkError::Invalid(
                    "native signal source replacement requires cold owner",
                ));
            }
            return Ok(());
        }
        self.source = Some(source);
        self.requested = true;
        self.time = None;
        Ok(())
    }
    pub(crate) fn set_time(&mut self, t: f64) -> Result<(), NetworkError> {
        if !t.is_finite() || !(0. ..604800.).contains(&t) {
            return Err(NetworkError::Invalid("native signal clock"));
        }
        if !self.requested || self.source.is_none() {
            return Err(NetworkError::Invalid("native signal source unavailable"));
        }
        self.time = Some(t);
        Ok(())
    }
    pub(crate) fn check(&self, graph: &DriveGraph, t: f64) -> Result<bool, NetworkError> {
        if !self.requested {
            return Ok(true);
        }
        if !t.is_finite() || !(0. ..604800.).contains(&t) {
            return Err(NetworkError::Invalid("native signal/frame clock"));
        }
        if !self.budget.same_owner(graph.budget()) {
            return Err(NetworkError::Invalid("native signal graph budget replaced"));
        }
        let Some(source) = &self.source else {
            return Ok(false);
        };
        if !source.uses_budget(graph.budget()) {
            return Err(NetworkError::Invalid(
                "native signal source budget replaced",
            ));
        }
        let Some(time) = self.time else {
            return Ok(false);
        };
        if time != t {
            return Err(NetworkError::Invalid("native signal/frame clock mismatch"));
        }
        Ok(true)
    }
    /// Consume only once an actual advancing update reaches the controller.
    pub(crate) fn take_time(&mut self) -> Option<f64> {
        let t = self.time.take();
        self.last_time = t;
        self.queries = Default::default();
        t
    }
    pub(crate) fn status(&self) -> Status {
        Status {
            requested: self.requested,
            ready: self.source.is_some(),
            time_ready: self.time.is_some(),
            supplied_time: self.time,
            last_time: self.last_time,
            source_hash: self.source.as_ref().map(|s| s.source_hash()),
            counts: self.source.as_ref().map(|s| s.catalogue().counts()),
            // Shared source allocation once, including its Arc control block.
            source_cpu_bytes: self
                .source
                .as_ref()
                .map_or(0, |s| s.retained_bytes() + 2 * size_of::<usize>()),
            adapter_bytes: size_of::<Self>(),
            queries: self.queries,
        }
    }
}
