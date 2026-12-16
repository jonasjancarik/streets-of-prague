//! The actual ordered3x3 Source JSON cohort, without loading nine terrain/mesh
//! pages. The caller pays these owned inputs and their single escaping map pin.
use super::{Building, Receipt};
use crate::{MapIndex, navigation, streaming::TileId};
use anyhow::{Result, ensure};
use sop_core::network::{DriveBatch, DriveGraph, RawStreetEdge};
use std::{mem::size_of, sync::Arc};
pub struct Metadata {
    pub receipt: Receipt,
    pub navigation: navigation::Input,
}
impl Metadata {
    /// The actual bounded read/parse permit is held BEFORE calling this method.
    /// Navigation retains its existing schema/fingerprint preparation guard.
    pub fn prepare(
        index: &Arc<MapIndex>,
        tile: TileId,
        bytes: &[u8],
        available: usize,
    ) -> Result<Self> {
        Self::prepare_checked(index, tile, bytes, available, &|| false)
    }
    pub fn prepare_checked(
        index: &Arc<MapIndex>,
        tile: TileId,
        bytes: &[u8],
        available: usize,
        cancel: &impl Fn() -> bool,
    ) -> Result<Self> {
        ensure!(!cancel(), "parking adjacent source preparation cancelled");
        ensure!(
            bytes.len() <= crate::tile_job::physics_budget::METADATA,
            "parking adjacent metadata read limit"
        );
        let peak = (32 * 1024 * 1024usize)
            .checked_add(bytes.len() * 16)
            .ok_or_else(|| anyhow::anyhow!("parking neighbor staging overflow"))?;
        ensure!(peak <= available, "parking prepaid metadata staging");
        let receipt = Receipt::prepare_metadata(index.clone(), tile, bytes)?;
        let navigation = navigation::Input::prepare_metadata_bounded(
            index,
            tile,
            bytes,
            cancel,
            available.checked_sub(receipt.retained_bytes()).ok_or_else(|| anyhow::anyhow!("parking receipt exceeds loan"))?,
        )?;
        ensure!(
            !cancel(),
            "parking completed adjacent preparation cancelled"
        );
        let result = Self {
            receipt,
            navigation,
        };
        ensure!(
            result.retained_bytes() <= available,
            "parking retained adjacent metadata"
        );
        Ok(result)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.receipt.retained_bytes() + self.navigation.retained_bytes()
    }
}
#[derive(Clone, Copy)]
pub struct Neighbor<'a> {
    receipt: &'a Receipt,
    navigation: &'a navigation::Input,
}
impl<'a> Neighbor<'a> {
    pub fn metadata(input: &'a Metadata) -> Self {
        Self {
            receipt: &input.receipt,
            navigation: &input.navigation,
        }
    }
    pub fn prepared(page: super::context::Page<'a>) -> Self {
        Self {
            receipt: page.receipt(),
            navigation: page.navigation(),
        }
    }
}
pub struct Neighborhood<'a> {
    home: TileId,
    pages: [Option<Neighbor<'a>>; 9],
}
impl<'a> Neighborhood<'a> {
    pub fn new(home: TileId) -> Self {
        Self {
            home,
            pages: [None; 9],
        }
    }
    pub fn insert(&mut self, page: Neighbor<'a>) -> Result<()> {
        let tile = page.receipt.tile();
        let di = i64::from(tile.0) - i64::from(self.home.0);
        let dj = i64::from(tile.1) - i64::from(self.home.1);
        ensure!(
            (-1..=1).contains(&di) && (-1..=1).contains(&dj),
            "parking neighbor outside Source3x3"
        );
        let slot = ((di + 1) * 3 + dj + 1) as usize;
        ensure!(self.pages[slot].is_none(), "duplicate parking neighbor");
        self.pages[slot] = Some(page);
        Ok(())
    }
    pub fn complete(&self, index: &Arc<MapIndex>) -> bool {
        let mut slot = 0;
        for di in -1..=1 {
            for dj in -1..=1 {
                let Some(i) = self.home.0.checked_add(di) else {
                    return false;
                };
                let Some(j) = self.home.1.checked_add(dj) else {
                    return false;
                };
                if index.contains_tile(TileId(i, j)) != self.pages[slot].is_some() {
                    return false;
                }
                if self.pages[slot].is_some_and(|p| !p.receipt.owns_index(index)) {
                    return false;
                }
                slot += 1;
            }
        }
        self.pages[4].is_some()
    }
    fn pages(&self) -> impl Iterator<Item = Neighbor<'a>> + Clone + '_ {
        self.pages.iter().flatten().copied()
    }
    pub fn demand_buildings(&self) -> impl Iterator<Item = &'a Building> + Clone + '_ {
        self.pages()
            .flat_map(|p| p.receipt.inputs().demand_buildings())
    }
    /// This short-lived topology is built once, in Source stable ID order. Its
    /// real GraphBudget/batch owner outlives every borrowed edge/clearance query.
    pub fn add_drive(
        &self,
        index: &Arc<MapIndex>,
        graph: &mut DriveGraph,
        available: usize,
    ) -> Result<DriveBatch> {
        ensure!(
            self.complete(index),
            "parking complete same-map adjacent metadata"
        );
        let count = self
            .pages()
            .map(|p| p.navigation.drive.len())
            .sum::<usize>();
        let cloned = self
            .pages()
            .map(|p| p.navigation.retained_bytes())
            .sum::<usize>();
        let bytes = cloned
            .checked_add(count * 2 * size_of::<&RawStreetEdge>())
            .and_then(|n| n.checked_add(3 * size_of::<Vec<RawStreetEdge>>()))
            .ok_or_else(|| anyhow::anyhow!("parking ordered graph input bytes"))?;
        ensure!(bytes <= available, "parking prepaid sorted graph input");
        let mut refs: Vec<&RawStreetEdge> = self
            .pages()
            .flat_map(|p| p.navigation.drive.iter())
            .collect();
        refs.sort_by(|a, b| source_id_order(&a.id, &b.id));
        // Cloning is part of the caller's prepaid input/topology credit, not a
        // retained copy of the live navigation graph or a second movement owner.
        Ok(graph.add_batch(refs.into_iter().cloned().collect())?)
    }
}

/// Source generator IDs contain lowercase ASCII node labels, signed integer
/// coordinates, '_' and '>'. Their localeCompare order is portable with this
/// cold, allocation-free key. Unrecognized legacy label bytes use a stable
/// internal order; no host locale changes placement between Native/browser.
pub fn source_id_order(a: &str, b: &str) -> std::cmp::Ordering {
    fn weight(b: u8) -> u16 {
        match b {
            b'_' => 0,
            b'-' => 1,
            b'>' => 2,
            b'0'..=b'9' => 10 + u16::from(b - b'0'),
            b'a'..=b'z' => 32 + u16::from(b - b'a'),
            other => 128 + u16::from(other),
        }
    }
    a.bytes().map(weight).cmp(b.bytes().map(weight))
}
#[cfg(test)]
mod tests {
    #[test]
    fn source_generator_signed_coordinates_keep_portable_neighbor_order() {
        // Existing make.rs/raw.rs/graph.rs generator grammar, localeCompare's
        // punctuation-before-digits semantics; no numeric collation or RNG.
        let mut ids = [
            "c-10_2>r1_2>0",
            "c-1_2>r1_2>0",
            "c1_2>r1_2>0",
            "c10_2>r1_2>0",
        ];
        ids.sort_by(|a, b| super::source_id_order(a, b));
        assert_eq!(
            ids,
            [
                "c-1_2>r1_2>0",
                "c-10_2>r1_2>0",
                "c1_2>r1_2>0",
                "c10_2>r1_2>0"
            ]
        );
        assert_eq!(
            super::source_id_order("1>2>0", "1>2>0"),
            std::cmp::Ordering::Equal
        );
    }
}
