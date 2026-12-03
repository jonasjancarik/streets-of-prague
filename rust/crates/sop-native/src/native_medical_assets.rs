//! Complete actual Source ambulance and male10 medic role. Preparing assets
//! acquires no patient, city identity, driver, solver or graphical readiness.
use crate::assets::Assets as Source;
use anyhow::{Context, Result, ensure};
use sop_world::models::{
    ambulance_service::{PREPARATION_PEAK_BYTES, PreparedAmbulance},
    avatar::{MAX_FOREGROUND_AVATAR_CPU_BYTES, PreparedAvatar},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub struct Assets {
    pub body: PreparedAmbulance,
    pub medic: PreparedAvatar,
}
impl Assets {
    pub async fn prepare(source: &Source, cancel: &AtomicBool) -> Result<Arc<Self>> {
        ensure!(!cancel.load(Ordering::Acquire), "medical assets cancelled");
        let body = PreparedAmbulance::prepare()?;
        let mut left = 16 * 1024 * 1024;
        let glb = input(source, "rocketbox/male-adult-10.glb", &mut left, cancel).await?;
        let uniform = input(
            source,
            "rocketbox/medic-male-adult-10.ktx2",
            &mut left,
            cancel,
        )
        .await?;
        let motion = input(source, "rocketbox/clips.bin", &mut left, cancel).await?;
        let actions = input(source, "rocketbox/actions.bin", &mut left, cancel).await?;
        let medic = PreparedAvatar::prepare_medic(&glb, &uniform, &motion, &actions)?;
        ensure!(
            medic.clips.index("attend").is_some(),
            "actual medic attend action missing"
        );
        ensure!(!cancel.load(Ordering::Acquire), "medical assets cancelled");
        Ok(Arc::new(Self { body, medic }))
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            - std::mem::size_of::<PreparedAmbulance>()
            - std::mem::size_of::<PreparedAvatar>()
            + self.body.retained_bytes()
            + self.medic.retained_bytes()
            + 2 * std::mem::size_of::<usize>()
    }
    pub fn staging_bound() -> usize {
        // The encoded aggregate is checked before each read. Keep the existing
        // complete model and avatar construction bounds; no hidden cold scratch.
        PREPARATION_PEAK_BYTES + MAX_FOREGROUND_AVATAR_CPU_BYTES + 16 * 1024 * 1024
    }
}
async fn input(
    source: &Source,
    path: &str,
    left: &mut usize,
    cancel: &AtomicBool,
) -> Result<Vec<u8>> {
    ensure!(!cancel.load(Ordering::Acquire), "medical assets cancelled");
    let bytes = source.read_bounded(path, *left).await?;
    *left = left
        .checked_sub(bytes.capacity())
        .context("medical encoded role allocation")?;
    Ok(bytes)
}
