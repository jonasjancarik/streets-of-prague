//! Standalone canonical air bank for a player-air profile without Police.
//! With Police enabled the application borrows its already prepared SAME bank
//! and compacted cache credit instead of loading another copy.
use anyhow::{Result, ensure};
use sop_world::{
    AssetSource,
    models::police_air::{BodySource, PreparedPoliceAir},
};
use std::{mem::size_of, sync::Arc};
pub(super) struct Assets {
    pub bank: PreparedPoliceAir,
    pub body: BodySource,
}
impl Assets {
    pub const fn staging_bytes() -> usize {
        // The shared AssetSource reader has a64MiB bound. Reserve its possible
        // allocation plus both declared canonical decoders BEFORE the read.
        2 * sop_world::MAX_ASSET_BYTES
            + sop_world::models::police_air::PREPARATION_BYTES
            + sop_world::models::police_air::BODY_PREPARATION_BYTES
            + size_of::<Self>()
    }
    pub async fn prepare(source: &impl AssetSource) -> Result<Arc<Self>> {
        let glb = source.read("helicopters.glb").await?;
        ensure!(
            glb.len() <= 1024 * 1024 && glb.capacity() <= sop_world::MAX_ASSET_BYTES,
            "actual canonical helicopter encoded input"
        );
        let bank = PreparedPoliceAir::prepare(&glb)?;
        let body = bank.body_source(&glb)?;
        Ok(Arc::new(Self { bank, body }))
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + 2 * size_of::<usize>()
            - size_of::<PreparedPoliceAir>()
            - size_of::<BodySource>()
            + self.bank.retained_bytes()
            + self.body.retained_bytes()
    }
}
