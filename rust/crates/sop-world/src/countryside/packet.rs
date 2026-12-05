//! Linear source output bound to the SAME immutable MapIndex/extent. Native
//! lends a paid generation scope; publication still uses ordinary full tickets.
use super::{
    archive::Source,
    generator::{Generator, Inputs},
};
use crate::{MapIndex, asset_hash, streaming::TileId};
use anyhow::{Context, Result, ensure};
use std::sync::Arc;
pub struct GeneratedTile {
    index: Arc<MapIndex>,
    id: TileId,
    metadata: Vec<u8>,
    heights: Option<Vec<u8>>,
    digest: [u8; 32],
}
impl GeneratedTile {
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.metadata.capacity()
            + self.heights.as_ref().map_or(0, Vec::capacity)
    }
    pub(crate) fn take(self, index: &MapIndex, id: TileId) -> Result<(Vec<u8>, Option<Vec<u8>>)> {
        ensure!(
            std::ptr::eq(Arc::as_ptr(&self.index), index)
                && self.id == id
                && asset_hash::sha256(&self.metadata) == self.digest,
            "generated Source tile foreign/stale owner"
        );
        Ok((self.metadata, self.heights))
    }
}
pub struct GeneratedNavigation {
    index: Arc<MapIndex>,
    id: TileId,
    bytes: Vec<u8>,
    digest: [u8; 32],
}
impl GeneratedNavigation {
    pub fn take(self, index: &Arc<MapIndex>, id: TileId) -> Result<Vec<u8>> {
        ensure!(
            Arc::ptr_eq(&self.index, index)
                && self.id == id
                && asset_hash::sha256(&self.bytes) == self.digest,
            "generated Source navigation foreign/stale owner"
        );
        Ok(self.bytes)
    }
}
impl<S: Inputs> Generator<S> {
    fn bind(&self, index: &Arc<MapIndex>, id: TileId) -> Result<()> {
        let extent = index
            .countryside
            .as_ref()
            .context("dynamic Source extent absent")?;
        let d = extent
            .dynamic_source()
            .context("dynamic Source recipe absent")?;
        ensure!(
            d.setup == self.setup
                && d.archive_digest == self.archive.identity.digest
                && index.contains_tile(id)
                && (self.covers(id.0, id.1) || self.partial(id.0, id.1)),
            "generated Source index/domain identity"
        );
        ensure!(!self.source.cancelled(), "country generation cancelled");
        Ok(())
    }
    pub async fn generated_tile(
        &mut self,
        index: Arc<MapIndex>,
        id: TileId,
    ) -> Result<GeneratedTile> {
        self.bind(&index, id)?;
        let partial = self.partial(id.0, id.1);
        let metadata = if partial {
            let built = self
                .source
                .built(id.0, id.1, self.limit.saturating_sub(self.retained_bytes()))
                .await?
                .context("Source partial tile absent")?;
            {
                let whole = self.whole(built).await?;
                super::memory::encode(
                    &whole,
                    self.limit
                        .saturating_sub(self.retained_bytes() + super::memory::value(&whole)),
                    16 * 1024 * 1024,
                )?
            }
        } else {
            {
                let made = self.tile(id.0, id.1).await?;
                super::memory::encode(
                    &made,
                    self.limit
                        .saturating_sub(self.retained_bytes() + made.retained_bytes()),
                    16 * 1024 * 1024,
                )?
            }
        };
        ensure!(
            metadata.len() <= 16 * 1024 * 1024,
            "country metadata output bound"
        );
        let _metadata = self.hold(metadata.capacity())?;
        let heights = if partial {
            None
        } else {
            let raw = self.edge_height(id.0, id.1, index.reference()).await?;
            Some(super::terrain::encode_height(&raw, index.gzip)?)
        };
        self.bind(&index, id)?;
        let digest = asset_hash::sha256(&metadata);
        Ok(GeneratedTile {
            index,
            id,
            metadata,
            heights,
            digest,
        })
    }
    pub async fn generated_navigation(
        &mut self,
        index: Arc<MapIndex>,
        id: TileId,
    ) -> Result<GeneratedNavigation> {
        self.bind(&index, id)?;
        let value = if self.partial(id.0, id.1) {
            let built = self
                .source
                .built(id.0, id.1, self.limit.saturating_sub(self.retained_bytes()))
                .await?
                .context("Source partial navigation absent")?;
            self.whole(built).await?
        } else {
            let t = self.tile(id.0, id.1).await?;
            serde_json::json!({"i":t.i,"j":t.j,"box":t.bounds,"drive":t.drive,"walk":t.walk})
        };
        let raw = serde_json::json!({"i":value["i"],"j":value["j"],"box":value["box"],"drive":value["drive"],"walk":value["walk"]});
        let bytes = super::memory::encode(
            &raw,
            self.limit.saturating_sub(
                self.retained_bytes() + super::memory::value(&raw) + super::memory::value(&value),
            ),
            512 * 1024,
        )?;
        self.bind(&index, id)?;
        let digest = asset_hash::sha256(&bytes);
        Ok(GeneratedNavigation {
            index,
            id,
            bytes,
            digest,
        })
    }
}
