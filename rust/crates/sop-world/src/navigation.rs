//! Worker-owned source graph inputs, separate from collision/render readiness.
use crate::TileMetadata;
use anyhow::{Result, ensure};
use sop_core::network::RawStreetEdge;
pub struct Input {
    pub drive: Vec<RawStreetEdge>,
    pub walk: Vec<RawStreetEdge>,
}
impl Input {
    pub fn prepare(tile: &TileMetadata) -> Result<Self> {
        let limits = sop_core::network::GraphLimits::default();
        ensure!(
            tile.drive.len() <= limits.batch_edges && tile.walk.len() <= limits.batch_edges,
            "navigation batch exceeds edge budget"
        );
        // Check counts before cloning pointer-rich arrays. Graph owners perform
        // their own complete numeric/text/topology admission before mutation.
        let mut points = 0usize;
        for e in tile.drive.iter().chain(&tile.walk) {
            for text in [&e.id, &e.hw]
                .into_iter()
                .chain(e.u.iter())
                .chain(e.v.iter())
                .chain(e.name.iter())
                .chain(e.surface.iter())
            {
                ensure!(
                    text.len() <= limits.text_bytes,
                    "navigation text exceeds budget"
                );
            }
            ensure!(
                e.pts.len() <= limits.edge_points
                    && e.levels
                        .as_ref()
                        .is_none_or(|p| p.len() <= limits.edge_points)
                    && e.deck
                        .as_ref()
                        .is_none_or(|p| p.len() <= limits.edge_points),
                "navigation edge exceeds point budget"
            );
            points = points.saturating_add(e.pts.len());
            ensure!(
                points <= limits.points,
                "navigation inputs exceed point budget"
            );
        }
        let input = Self {
            drive: tile
                .drive
                .iter()
                .map(crate::roads::Street::graph_edge)
                .collect::<Result<_>>()?,
            walk: tile
                .walk
                .iter()
                .map(crate::roads::Street::graph_edge)
                .collect::<Result<_>>()?,
        };
        crate::streaming::checked_bytes([input.retained_bytes()])?;
        Ok(input)
    }
    pub fn retained_bytes(&self) -> usize {
        let storage =
            (self.drive.capacity() + self.walk.capacity()) * std::mem::size_of::<RawStreetEdge>();
        storage
            + self
                .drive
                .iter()
                .chain(&self.walk)
                .map(|e| {
                    e.id.capacity()
                        + e.u.capacity()
                        + e.v.capacity()
                        + e.hw.capacity()
                        + e.name.as_ref().map_or(0, String::capacity)
                        + e.surface.as_ref().map_or(0, String::capacity)
                        + e.pts.capacity() * std::mem::size_of::<[f64; 2]>()
                        + e.levels
                            .as_ref()
                            .map_or(0, |v| v.capacity() * std::mem::size_of::<(f64, i32)>())
                        + e.deck
                            .as_ref()
                            .map_or(0, |v| v.capacity() * std::mem::size_of::<[f64; 4]>())
                })
                .sum::<usize>()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_shipped_streets_keep_every_source_graph_field() {
        // Reuse the self-contained actual 8_4/8_5/8_6 street captures; do not make
        // the test depend on locally generated/uncommitted city map files.
        let fixture: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../tests/fixtures/network.json")).unwrap();
        let events = fixture["scenarios"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["name"] == "actual-centrum-tile-stream")
            .unwrap()["events"]
            .as_array()
            .unwrap();
        for event in events.iter().take(3) {
            let source = serde_json::json!({"i":0,"j":0,"box":[0,0,250,250],"drive":event["drive"],"walk":event["walk"]});
            let tile: TileMetadata = serde_json::from_value(source.clone()).unwrap();
            let input = Input::prepare(&tile).unwrap();
            for (name, edges) in [("drive", input.drive), ("walk", input.walk)] {
                let expected: Vec<RawStreetEdge> =
                    serde_json::from_value(source[name].clone()).unwrap();
                assert_eq!(
                    serde_json::to_value(edges).unwrap(),
                    serde_json::to_value(expected).unwrap()
                );
            }
        }
    }
    #[test]
    fn legacy_render_streets_do_not_invent_graph_topology() {
        let edge: crate::roads::Street =
            serde_json::from_str(r#"{"pts":[[0,0],[1,1]],"width":2}"#).unwrap();
        assert_eq!(edge.pts.len(), 2);
        assert!(edge.graph_edge().is_err());
    }
}
