//! Worker-owned source graph inputs, separate from collision/render readiness.
use crate::{MapIndex, TileMetadata, streaming::TileId};
use anyhow::{Result, ensure};
use sop_core::network::RawStreetEdge;
pub struct Input {
    pub drive: Vec<RawStreetEdge>,
    pub walk: Vec<RawStreetEdge>,
}
impl Input {
    pub fn prepare(tile: &TileMetadata) -> Result<Self> {
        Self::prepare_streets(&tile.drive, &tile.walk)
    }
    fn prepare_streets(
        drive: &[crate::roads::Street],
        walk: &[crate::roads::Street],
    ) -> Result<Self> {
        let limits = sop_core::network::GraphLimits::default();
        ensure!(
            drive.len() <= limits.batch_edges && walk.len() <= limits.batch_edges,
            "navigation batch exceeds edge budget"
        );
        // Check counts before cloning pointer-rich arrays. Graph owners perform
        // their own complete numeric/text/topology admission before mutation.
        let mut points = 0usize;
        for e in drive.iter().chain(walk) {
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
            drive: drive
                .iter()
                .map(crate::roads::Street::graph_edge)
                .collect::<Result<_>>()?,
            walk: walk
                .iter()
                .map(crate::roads::Street::graph_edge)
                .collect::<Result<_>>()?,
        };
        crate::streaming::checked_bytes([input.retained_bytes()])?;
        Ok(input)
    }
    /// Metadata-only source reader. The actual modern tile must explicitly
    /// contain both graph arrays; omission never certifies an empty graph.
    /// Height, IPR, levels and unrelated JSON geometry are never prepared.
    pub fn prepare_metadata(
        index: &MapIndex,
        id: TileId,
        bytes: &[u8],
        cancel: &impl Fn() -> bool,
    ) -> Result<Self> {
        Self::prepare_metadata_bounded(index, id, bytes, cancel, usize::MAX)
    }
    /// A finite worker charge must cover decoded Street DTOs plus the cloned
    /// graph Input, before either pointer-rich cohort is constructed. The
    /// caller also keeps its encoded Vec and fingerprint scratch charged.
    pub fn prepare_metadata_bounded(
        index: &MapIndex,
        id: TileId,
        bytes: &[u8],
        cancel: &impl Fn() -> bool,
        peak_limit: usize,
    ) -> Result<Self> {
        ensure!(bytes.len() <= 512 * 1024, "navigation metadata read limit");
        ensure!(!cancel(), "navigation metadata cancelled");
        ensure!(
            index.tiles.iter().any(|t| t[0] == id.0 && t[1] == id.1),
            "navigation tile absent from map index"
        );
        #[derive(serde::Deserialize)]
        struct Header<'a> {
            i: u32,
            j: u32,
            r#box: [f64; 4],
            #[serde(borrow)]
            drive: &'a serde_json::value::RawValue,
            #[serde(borrow)]
            walk: &'a serde_json::value::RawValue,
        }
        let h: Header<'_> = serde_json::from_slice(bytes)?;
        ensure!(
            h.i == id.0 && h.j == id.1,
            "navigation tile coordinates disagree"
        );
        let x = f64::from(id.0) * index.tile - index.origin[0];
        let y = f64::from(id.1) * index.tile - index.origin[1];
        for (actual, expected) in h.r#box.into_iter().zip([
            x,
            y,
            (x + index.tile).min(index.size[0] - index.origin[0]),
            (y + index.tile).min(index.size[1] - index.origin[1]),
        ]) {
            ensure!(
                actual.is_finite() && (actual - expected).abs() < 0.02,
                "navigation box disagrees with map origin/scale"
            );
        }
        // Borrow row slices first, bounding the pointer-rich DTO count before
        // decoding it with the same Street implementation used by full tiles.
        let limits = sop_core::network::GraphLimits::default();
        let mut row_count = 0usize;
        for raw in [h.drive, h.walk] {
            let rows: Vec<&serde_json::value::RawValue> = serde_json::from_str(raw.get())?;
            ensure!(
                rows.len() <= limits.batch_edges,
                "navigation metadata edge count"
            );
            row_count = row_count
                .checked_add(rows.len())
                .ok_or_else(|| anyhow::anyhow!("navigation metadata rows overflow"))?;
        }
        // Vec growth <=2n, plus both arrays' small-capacity floor. Per row,
        //256B covers the three numeric Vec minimum capacities (4x16/16/32).
        //16x encoded bytes bounds growing numeric payloads, decoded/clone text,
        //serde scratch and borrowed-row scanning; even shortest [0,0] payloads
        //are covered. Raw Input clones use exact slice/iterator lengths.
        let encoded = 2 * 512 * 1024 + 1024;
        let dto = (row_count * 2 + 8) * std::mem::size_of::<crate::roads::Street>()
            + row_count * (std::mem::size_of::<RawStreetEdge>() + 256)
            + bytes.len() * 16
            + 65536
            + encoded;
        let output = row_count * std::mem::size_of::<RawStreetEdge>() + bytes.len() * 8 + 65536;
        let fingerprint = output + 16 * 1024 * 1024 + encoded;
        ensure!(
            dto.max(fingerprint) <= peak_limit,
            "navigation metadata decoded staging limit"
        );
        ensure!(!cancel(), "navigation metadata cancelled");
        let drive: Vec<crate::roads::Street> = serde_json::from_str(h.drive.get())?;
        let walk: Vec<crate::roads::Street> = serde_json::from_str(h.walk.get())?;
        let input = Self::prepare_streets(&drive, &walk)?;
        ensure!(
            input.retained_bytes() <= output,
            "navigation metadata decoded allocation bound"
        );
        ensure!(!cancel(), "navigation metadata cancelled");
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
    #[test]
    fn actual_praha_fare_metadata_matches_existing_full_tile_graph_parser() {
        let root =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
        let index = MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap();
        for p in [[-4373.75, 2443.97], [-3314.47, 1871.]] {
            let id = TileId(
                ((p[0] + index.origin[0]) / index.tile).floor() as u32,
                ((p[1] + index.origin[1]) / index.tile).floor() as u32,
            );
            let raw = std::fs::read(root.join(format!("tiles/{}_{}.json", id.0, id.1))).unwrap();
            let full =
                Input::prepare(&TileMetadata::decode(&raw, &index, id.0, id.1).unwrap()).unwrap();
            let only = Input::prepare_metadata(&index, id, &raw, &|| false).unwrap();
            assert!(!only.drive.is_empty());
            assert_eq!(
                serde_json::to_value((&only.drive, &only.walk)).unwrap(),
                serde_json::to_value((&full.drive, &full.walk)).unwrap()
            );
        }
    }
    #[test]
    fn metadata_absence_identity_limits_and_cancellation_are_not_empty_receipts() {
        let index=MapIndex::decode(br#"{"format":2,"area":"fixture","built":"test","size":[10,10],"origin":[0,0],"tile":10,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":10}}"#).unwrap();
        for raw in [
            br#"{"i":0,"j":0,"box":[0,0,10,10]}"#.as_slice(),
            br#"{"i":1,"j":0,"box":[0,0,10,10],"drive":[],"walk":[]}"#,
            br#"{"i":0,"j":0,"box":[1,0,10,10],"drive":[],"walk":[]}"#,
        ] {
            assert!(Input::prepare_metadata(&index, TileId(0, 0), raw, &|| false).is_err());
        }
        let raw = br#"{"i":0,"j":0,"box":[0,0,10,10],"drive":[],"walk":[]}"#;
        assert!(Input::prepare_metadata(&index, TileId(0, 0), raw, &|| true).is_err());
        assert!(
            Input::prepare_metadata(&index, TileId(0, 0), &vec![b' '; 512 * 1024 + 1], &|| false)
                .is_err()
        );
        let empty = Input::prepare_metadata(&index, TileId(0, 0), raw, &|| false).unwrap();
        assert!(empty.drive.is_empty() && empty.walk.is_empty());
    }
}
