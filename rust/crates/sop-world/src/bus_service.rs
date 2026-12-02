//! Cold actual-feed bus metadata and same-map/graph owner. No vehicle, movement,
//! selection RNG or timetable is manufactured by preparation.
use crate::{MapIndex, asset_hash::sha256, timetables::buses::Routes};
use anyhow::{Result, ensure};
use sop_core::{
    buses::{Halt, Line},
    network::{DriveGraph, DriveGraphIdentity, GraphBudget, GraphMemory},
};
use std::{mem::size_of, sync::Arc};
pub const READ_LIMIT: usize = 2 * 1024 * 1024;
pub const SOURCE_SHA: &str = "9ee9e288a6cfdfa9f3c326fc1c8177a21c48646af1f34b23179684ed70f422a9";
pub struct Prepared {
    pub index: Arc<MapIndex>,
    pub routes: Arc<Routes>,
    pub lines: Vec<Arc<Line>>,
    pub source_sha256: [u8; 32],
    graph: DriveGraphIdentity,
    budget: GraphBudget,
    _memory: GraphMemory,
}
impl Prepared {
    /// This initial live profile authenticates the actual complete Praha feed.
    /// Its genuine source document has neither timetable shards nor pilot227;
    /// a changed/other feed needs its real provider, never an invented absence.
    pub fn prepare(
        index: Arc<MapIndex>,
        graph: &DriveGraph,
        bytes: &[u8],
        cancel: &impl Fn() -> bool,
    ) -> Result<Arc<Self>> {
        Self::prepare_with_owner(index, graph.identity(), graph.budget(), bytes, cancel)
    }
    pub fn prepare_with_owner(
        index: Arc<MapIndex>,
        graph: DriveGraphIdentity,
        budget: &GraphBudget,
        bytes: &[u8],
        cancel: &impl Fn() -> bool,
    ) -> Result<Arc<Self>> {
        ensure!(
            bytes.len() <= READ_LIMIT && !cancel(),
            "bus metadata preparation canceled/input bound"
        );
        let source_sha256 = sha256(bytes);
        let source = source_sha256
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        ensure!(
            source == SOURCE_SHA && index.area == "praha",
            "The live bus profile requires its qualified actual Praha route feed"
        );
        let _staging = budget.reserve_memory(
            bytes
                .len()
                .checked_mul(32)
                .and_then(|n| n.checked_add(65536))
                .ok_or_else(|| anyhow::anyhow!("bus DOM work bound"))?,
        )?;
        let routes = Arc::new(Routes::decode(bytes)?);
        ensure!(
            routes.lines.len() == 602 && routes.shards.iter().all(|v| !*v),
            "actual bus route feed/declared timetable profile"
        );
        let memory = budget.reserve_memory(
            size_of::<Self>()
                + index.retained_bytes()?
                + routes.retained_bytes()
                + routes.lines.len() * size_of::<Arc<Line>>()
                + 4 * size_of::<usize>(),
        )?;
        let mut lines = Vec::with_capacity(routes.lines.len());
        for line in &routes.lines {
            ensure!(!cancel(), "bus metadata preparation canceled");
            let stops = line
                .stops
                .iter()
                .map(|h| Halt {
                    along: h.along,
                    name: h.name.clone(),
                    platform: h.platform.clone(),
                })
                .collect();
            lines.push(Line::prepare(
                line.reference.clone(),
                line.destination.clone(),
                line.path.clone(),
                stops,
                budget,
            )?);
        }
        Ok(Arc::new(Self {
            index,
            routes,
            lines,
            source_sha256,
            graph,
            budget: budget.clone(),
            _memory: memory,
        }))
    }
    pub fn owns(&self, index: &Arc<MapIndex>, graph: &DriveGraph) -> bool {
        Arc::ptr_eq(&self.index, index)
            && graph.owns_identity(&self.graph)
            && self.budget.same_owner(graph.budget())
    }
    pub fn retained_bytes(&self) -> Result<usize> {
        Ok(size_of::<Self>()
            + self.index.retained_bytes()?
            + self.routes.retained_bytes()
            + self.lines.capacity() * size_of::<Arc<Line>>()
            + self.lines.iter().map(|l| l.retained_bytes()).sum::<usize>()
            + 4 * size_of::<usize>())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::network::{DriveGraph, GraphBudget, GraphLimits};
    #[test]
    fn complete_actual_praha_feed_is_bounded_owned_and_cancellable() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
        let index =
            Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
        let bytes = std::fs::read(root.join("buses.json")).unwrap();
        let budget = GraphBudget::new(GraphLimits::default());
        let graph = DriveGraph::with_budget(budget.clone());
        let baseline = budget.usage().bytes;
        let prepared = Prepared::prepare(index.clone(), &graph, &bytes, &|| false).unwrap();
        assert_eq!(prepared.lines.len(), 602);
        assert_eq!(
            prepared
                .routes
                .lines
                .iter()
                .map(|l| l.stops.len())
                .sum::<usize>(),
            7205
        );
        assert_eq!(
            prepared
                .routes
                .lines
                .iter()
                .map(|l| l.path.pts().len())
                .sum::<usize>(),
            78402
        );
        assert_eq!(prepared.lines[152].reference, "176");
        assert_eq!(prepared.lines[152].destination, "Stadion Strahov");
        assert!(prepared.owns(&index, &graph));
        let other = DriveGraph::with_budget(budget.clone());
        assert!(!prepared.owns(&index, &other));
        let copied =
            Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
        assert!(!prepared.owns(&copied, &graph));
        assert!(prepared.retained_bytes().unwrap() < 16 * 1024 * 1024);
        drop(prepared);
        assert_eq!(budget.usage().bytes, baseline);
        let n = std::cell::Cell::new(0);
        assert!(
            Prepared::prepare(index.clone(), &graph, &bytes, &|| {
                let v = n.get();
                n.set(v + 1);
                v > 3
            })
            .is_err()
        );
        assert_eq!(budget.usage().bytes, baseline);
        let tiny = DriveGraph::with_budget(GraphBudget::new(GraphLimits {
            bytes: 1024,
            ..Default::default()
        }));
        assert!(Prepared::prepare(index, &tiny, &bytes, &|| false).is_err());
        assert_eq!(tiny.budget().usage().bytes, 0);
    }
}
