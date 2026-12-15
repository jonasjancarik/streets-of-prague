//! Source main.ts peopleWanted and twice-per-life-second streetShare.
//! Neighbourhood receipts retain their Source order. Only streetShare uses a Set.
use crate::Streaming;
use sop_core::{
    crowd::population::{FEW, LIFE_RADIUS},
    network::{DriveEdge, DriveGraph, NetworkError, road_weight},
};
use sop_world::{ambience_spatial::Beyond, streaming::NearbyTiles};
use std::collections::HashSet;

impl crate::native_onfoot_arrival::District for Streaming {
    fn ready(&self, index: &std::sync::Arc<sop_world::MapIndex>, graph: &sop_core::network::WalkGraph) -> anyhow::Result<bool> {
        anyhow::ensure!(std::sync::Arc::ptr_eq(index, self.index()) && std::ptr::eq(graph, &self.navigation.walk), "foreign destination district");
        Ok(self.built_up_ready())
    }
    fn few(&self, point: [f64; 2], tiles: &NearbyTiles) -> Option<f64> {
        people(self, point, tiles)
    }
    fn busy(&self, x: f64, y: f64) -> Result<f64, NetworkError> {
        self.built_up_busy(x, y)
    }
}

fn outside(origin: [f64; 2], size: [f64; 2], at: [f64; 2]) -> bool {
    (0..2).any(|axis| at[axis] < -origin[axis] || at[axis] > size[axis] - origin[axis])
}

fn village(tiles: impl Iterator<Item = Beyond>) -> Option<f64> {
    let mut total = 0.;
    let mut count = 0usize;
    for tile in tiles {
        match tile {
            Beyond::Missing => return None,
            Beyond::BuiltUp(fraction) => total += fraction,
            Beyond::CheckedSourceAbsent => {}
        }
        count += 1;
    }
    Some(FEW * (total / count.max(1) as f64 / 0.08).clamp(0.1, 1.))
}
pub(super) fn people(stream: &Streaming, at: [f64; 2], tiles: &NearbyTiles) -> Option<f64> {
    let index = stream.index();
    if !outside(index.origin, index.size, at) {
        return Some(FEW);
    }
    village(tiles.entries().iter().map(|(_, id)| {
        let [x, y] = [id.0, id.1].map(f64::from);
        stream.built_up_at(
            (x + 0.5) * index.tile - index.origin[0],
            (y + 0.5) * index.tile - index.origin[1],
        )
    }))
}

fn share<'a>(
    graph: &DriveGraph,
    at: [f64; 2],
    count: usize,
    edges: impl Iterator<Item = &'a DriveEdge>,
) -> Result<f64, NetworkError> {
    let limit = NetworkError::Limit("street share candidate references");
    if count > graph.budget().limits().candidates {
        return Err(limit);
    }
    let buckets = count
        .checked_mul(8)
        .and_then(|v| v.div_ceil(7).max(4).checked_next_power_of_two())
        .ok_or(limit)?;
    let bytes = buckets
        .checked_mul(9)
        .and_then(|v| v.checked_add(128))
        .ok_or(limit)?;
    let _memory = graph.budget().reserve_memory(bytes)?;
    let mut seen = HashSet::new();
    seen.try_reserve(count).map_err(|_| limit)?;
    let mut total = 0.;
    for edge in edges {
        if !seen.insert(edge.serial()) {
            continue;
        }
        let raw = edge.raw();
        let weight = road_weight(&raw.hw);
        for pair in raw.pts.windows(2) {
            let [ax, ay] = pair[0];
            let [bx, by] = pair[1];
            if ((ax + bx) / 2. - at[0]).hypot((ay + by) / 2. - at[1]) <= LIFE_RADIUS {
                total += (bx - ax).hypot(by - ay) * weight;
            }
        }
    }
    Ok((total / 10000.).min(1.))
}

pub(super) fn traffic(stream: &Streaming, at: [f64; 2]) -> Result<Option<f64>, NetworkError> {
    let index = stream.index();
    if !outside(index.origin, index.size, at) {
        return Ok(Some(1.));
    }
    let invalid = NetworkError::Limit("street share nearby tiles");
    let graph = &stream.navigation.drive;
    let attempt = || {
        let bytes = NearbyTiles::retained_bytes_bound(128).map_err(|_| invalid)?;
        let _memory = graph.budget().reserve_memory(bytes)?;
        let mut tiles = NearbyTiles::new(128).map_err(|_| invalid)?;
        stream
            .coverage
            .around(at, LIFE_RADIUS, &mut tiles)
            .map_err(|_| invalid)?;
        let Ok(near) = stream.navigation.near(&tiles) else {
            return Ok(None);
        };
        share(graph, at, near.drive().count(), near.drive()).map(Some)
    };
    match attempt() {
        Err(NetworkError::Limit("retained graph budget")) => Ok(None),
        x => x,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn city_edges_are_inclusive_and_villages_distinguish_absence_from_wait() {
        use Beyond::*;
        for point in [[-20., -40.], [80., 160.], [0., 0.]] {
            assert!(!outside([20., 40.], [100., 200.], point));
        }
        for point in [[-20.001, 0.], [80.001, 0.], [0., -40.001], [0., 160.01]] {
            assert!(outside([20., 40.], [100., 200.], point));
        }
        assert_eq!(village([].into_iter()), Some(4.));
        assert_eq!(
            village([BuiltUp(0.08), CheckedSourceAbsent].into_iter()),
            Some(20.)
        );
        assert_eq!(village([BuiltUp(0.09)].into_iter()), Some(40.));
        assert_eq!(village([BuiltUp(0.1), Missing].into_iter()), None);
    }
    #[test]
    fn twice_listed_roads_keep_source_twins_and_closed_midpoint_radius() {
        let fixture: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/traffic.json")).unwrap();
        let mut graph = DriveGraph::default();
        let batch = graph
            .add_batch(serde_json::from_value(fixture["raws"].clone()).unwrap())
            .unwrap();
        let before = graph.budget().usage().bytes;
        // src/network.ts streetShare(new Set([...raws,...raws]),x,y,330)
        for (at, want) in [
            ([0., 0.], 0.051180339887498955),
            ([380., 0.], 0.051180339887498955),
            ([380.01, 0.], 0.03118033988749895),
            ([1000., 1000.], 0.),
        ] {
            let edges = batch.edges();
            let got = share(
                &graph,
                at,
                edges.len() * 2,
                edges.iter().chain(edges.iter()).map(AsRef::as_ref),
            )
            .unwrap();
            assert!((got - want).abs() < 1e-14, "{at:?} {got}");
            assert_eq!(graph.budget().usage().bytes, before);
        }
    }
}
