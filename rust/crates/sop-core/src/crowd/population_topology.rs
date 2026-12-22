//! Frozen real World-backed constructor topology, shared by the Source room.
use super::*;
use crate::network::{GraphMemory, WalkGraphIdentity};
type Adjacent = Vec<(Arc<WalkEdge>, bool)>;
pub struct PopulationTopology {
    owner: WalkGraphIdentity,
    pub(super) indexed: Vec<Arc<WalkEdge>>,
    // Held cursors must sample the original cohort even after a graph refresh.
    pub(super) reach: Vec<f64>,
    pub(super) total_length: f64,
    pub(super) exits: Vec<[Adjacent; 2]>,
    _memory: GraphMemory,
}
impl PopulationTopology {
    pub fn prepare(graph: &WalkGraph, edges: &[Arc<WalkEdge>]) -> Result<Arc<Self>, Error> {
        if edges.is_empty() || edges.len() > Limits::default().edges
            || edges.iter().any(|e| !graph.owns_edge(e) || e.refs() == 0) {
            return Err(Error::Invalid("Source constructor World topology"));
        }
        let _scratch = graph.budget().reserve_memory(edges.len() * 8 + 64)?;
        let mut serials = Vec::new(); serials.try_reserve_exact(edges.len()).map_err(|_| Error::Limit("Source World serials"))?;
        serials.extend(edges.iter().map(|e| e.serial().0)); serials.sort_unstable();
        if serials.windows(2).any(|p| p[0] == p[1]) { return Err(Error::Invalid("duplicate Source World edge")); }
        Self::capture(graph, edges, Some(&serials))
    }
    // Constructor rooms filter exits to their cohort. Live placement must
    // retain every adjacent edge in graph order, including new neighbours
    // of an older index when a streamed graph grows across a support hold.
    pub(super) fn capture(graph: &WalkGraph, edges: &[Arc<WalkEdge>], cohort: Option<&[u64]>) -> Result<Arc<Self>, Error> {
        let links = edges.iter().map(|e| graph.adjacent(&e.raw().u).len() + graph.adjacent(&e.raw().v).len()).sum::<usize>();
        let bytes = std::mem::size_of::<Self>() + 2 * std::mem::size_of::<usize>()
            + edges.len() * (std::mem::size_of::<Arc<WalkEdge>>() + std::mem::size_of::<[Adjacent; 2]>() + std::mem::size_of::<f64>())
            + links * std::mem::size_of::<(Arc<WalkEdge>, bool)>();
        let memory = graph.budget().reserve_memory(bytes)?;
        let mut reach = Vec::new();
        reach.try_reserve_exact(edges.len()).map_err(|_| Error::Limit("Source World lengths"))?;
        if reach.capacity() > edges.len() {
            return Err(Error::Limit("Source World length capacity"));
        }
        let mut running = 0.;
        let mut indexed = Vec::new(); let mut exits = Vec::new();
        indexed.try_reserve_exact(edges.len()).map_err(|_| Error::Limit("Source World edges"))?;
        exits.try_reserve_exact(edges.len()).map_err(|_| Error::Limit("Source World adjacency"))?;
        for edge in edges {
            indexed.push(edge.clone());
            running += edge.path().length();
            reach.push(running);
            let mut rows: [Adjacent; 2] = std::array::from_fn(|_| Vec::new());
            for (row, node) in rows.iter_mut().zip([&edge.raw().u, &edge.raw().v]) {
                row.try_reserve_exact(graph.adjacent(node).len()).map_err(|_| Error::Limit("Source World exits"))?;
                row.extend(graph.adjacent(node).iter().filter(|(e, _)| cohort.is_none_or(|serials| serials.binary_search(&e.serial().0).is_ok())).cloned());
            }
            exits.push(rows);
        }
        // Keep the original cursor's summation order, as in Crowd::sync_graph.
        let total_length = indexed.iter().map(|e| e.path().length()).sum::<f64>();
        Ok(Arc::new(Self { owner: graph.identity(), indexed, reach, total_length, exits, _memory: memory }))
    }
    pub(super) fn owns(&self, graph: &WalkGraph) -> bool { graph.owns_identity(&self.owner) }
}
