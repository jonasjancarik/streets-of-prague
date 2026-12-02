//! Actual source police body/role assets. CPU readiness never stands in for GPU.
use anyhow::{Context, Result, ensure};
use sop_world::{
    AssetSource,
    models::{
        avatar::{MAX_FOREGROUND_AVATAR_CPU_BYTES, PreparedAvatar},
        police::PreparedPolice,
    },
};
use std::sync::Arc;
pub struct Assets {
    pub bodies: PreparedPolice,
    pub officer: PreparedAvatar,
}
impl Assets {
    pub async fn prepare(source: &impl AssetSource) -> Result<Arc<Self>> {
        let mut encoded = 16 * 1024 * 1024;
        let cars = input(source, "cars.glb", &mut encoded).await?;
        ensure!(
            cars.capacity() <= 16 * 1024 * 1024,
            "police encoded car allocation"
        );
        let bodies = PreparedPolice::prepare(&cars)?;
        drop(cars);
        encoded = 16 * 1024 * 1024;
        let glb = input(source, "rocketbox/male-adult-10.glb", &mut encoded).await?;
        let uniform = input(source, "rocketbox/police-male-adult-10.ktx2", &mut encoded).await?;
        let motion = input(source, "rocketbox/clips.bin", &mut encoded).await?;
        let actions = input(source, "rocketbox/actions.bin", &mut encoded).await?;
        ensure!(
            [
                glb.capacity(),
                uniform.capacity(),
                motion.capacity(),
                actions.capacity()
            ]
            .into_iter()
            .try_fold(0usize, usize::checked_add)
            .is_some_and(|n| n <= 16 * 1024 * 1024),
            "police encoded role allocation"
        );
        let officer = PreparedAvatar::prepare_police(&glb, &uniform, &motion, &actions)?;
        Ok(Arc::new(Self { bodies, officer }))
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            - std::mem::size_of::<PreparedPolice>()
            - std::mem::size_of::<PreparedAvatar>()
            + self.bodies.retained_bytes()
            + self.officer.retained_bytes()
    }
    pub fn staging_bound() -> usize {
        PreparedPolice::staging_bound()
            + MAX_FOREGROUND_AVATAR_CPU_BYTES
            + 16 * 1024 * 1024
            + 128 * 1024 * 1024
    }
}

async fn input(source: &impl AssetSource, path: &str, remaining: &mut usize) -> Result<Vec<u8>> {
    let value = source.read(path).await?;
    *remaining = remaining
        .checked_sub(value.capacity())
        .context("police encoded allocation budget")?;
    Ok(value)
}
