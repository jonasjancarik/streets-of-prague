//! The normal city allowance covers the metadata worker, a concurrent
//! World join, the persistent car/tram pair array and the pinned map.
//! During larger journeys, replenish the space for that next batch from
//! the same CPU ledger as city streaming. Every escaping graph owner
//! keeps its borrowed credit, even after the host or a worker exits.
use sop_core::network::{GraphBudget, GraphLimits};
use sop_world::{MapIndex, streaming::Cache, tile_job::physics_budget::WORKER_BYTES as STREET_WORKER};
use anyhow::{Context, Result};

pub(crate) const LEGACY_BYTES: usize = 128 * 1024 * 1024;
pub(crate) const WORKER_BYTES: usize = 32 * 1024 * 1024;
pub(crate) const FINGERPRINT_BYTES: usize = 16 * 1024 * 1024;
pub(crate) const INPUT_BYTES: usize = 16 * 1024 * 1024;
const BATCH_BYTES: usize = WORKER_BYTES + FINGERPRINT_BYTES + INPUT_BYTES;

pub(crate) fn full_city_bytes(map_pin: usize) -> Option<usize> {
    (LEGACY_BYTES + BATCH_BYTES)
        .checked_add(sop_app::road_motion::trams::RIGID_PAIR_BYTES)?
        .checked_add(map_pin)
}

pub(super) fn full_city_limits(index: &MapIndex) -> Result<GraphLimits> {
    let pin = index.retained_bytes()?.checked_add(2 * std::mem::size_of::<usize>())
        .context("Native graph map pin overflow")?;
    let bytes = full_city_bytes(pin).context("Native graph profile overflow")?;
    Ok(GraphLimits { bytes, ..Default::default() })
}

/// Returns true when more graph storage became available for a retry.
pub(super) fn refresh<T>(graph: &GraphBudget, cache: &Cache<T>, target: usize) -> bool {
    // At most one metadata worker and one concurrent join, including
    // fingerprint and input, can be issued before the next refresh.
    let extra = graph.extra_bytes();
    let base = graph.guaranteed_bytes();
    let used = graph.usage().bytes;
    let needed = used.saturating_add(BATCH_BYTES).saturating_sub(base);
    if extra == 0 && needed == 0 { return false; }
    let spare = target.min(cache.cpu_limit())
        .saturating_sub(cache.counts().cpu_bytes.saturating_sub(extra))
        .saturating_sub(STREET_WORKER);
    let wanted = needed.min(spare);
    if wanted < extra {
        graph.trim_extra(wanted);
    } else if wanted > extra {
        // A refusal leaves the guaranteed graph allowance and all active
        // users intact. Retry with current headroom on the next frame.
        return cache.lend_graph(graph, wanted - extra, STREET_WORKER);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::Budget;

    #[test]
    fn large_routes_borrow_and_refund_without_spending_the_street_worker() {
        let base = LEGACY_BYTES + BATCH_BYTES;
        let cpu = 2 * STREET_WORKER;
        let cache = Cache::<()>::new(Budget { cpu_bytes: cpu, ..Default::default() }).unwrap();
        let graph = cache.elastic_graph(GraphLimits { bytes: base, ..Default::default() });
        let initial = graph.reserve_memory(LEGACY_BYTES).unwrap();
        assert!(!refresh(&graph, &cache, cpu));
        assert_eq!(graph.extra_bytes(), 0);
        let batch = graph.reserve_memory(BATCH_BYTES).unwrap();
        assert!(refresh(&graph, &cache, cpu));
        assert!(!refresh(&graph, &cache, cpu));
        assert_eq!(graph.extra_bytes(), BATCH_BYTES);
        let route = graph.reserve_memory(BATCH_BYTES / 2).unwrap();
        refresh(&graph, &cache, cpu);
        assert_eq!(graph.limits().bytes, base + BATCH_BYTES * 3 / 2);
        // RAM pressure reclaims unused credit only. Releasing the metadata
        // packet then permits a complete refund, even with a route alive.
        refresh(&graph, &cache, 0);
        assert_eq!(graph.extra_bytes(), BATCH_BYTES / 2);
        drop(batch);
        refresh(&graph, &cache, 0);
        assert_eq!(graph.extra_bytes(), 0);
        let worker = cache.reserve_temporary_cpu(STREET_WORKER).unwrap();
        assert!(!refresh(&graph, &cache, cpu));
        assert_eq!(graph.extra_bytes(), 0);
        drop(worker);
        assert!(refresh(&graph, &cache, cpu));
        assert_eq!(graph.extra_bytes(), BATCH_BYTES / 2);
        drop((route, initial));
        refresh(&graph, &cache, cpu);
        assert_eq!(cache.cpu_headroom(), cpu);
    }
}
