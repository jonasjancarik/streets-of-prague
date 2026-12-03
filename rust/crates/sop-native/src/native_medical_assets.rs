//! Complete actual Source ambulance and male10/female05 medic roles. Preparing assets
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
    pub medics: [PreparedAvatar; 2],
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
        drop(glb);
        drop(uniform);
        let female_glb = input(source, "rocketbox/female-adult-05.glb", &mut left, cancel).await?;
        let female_uniform = input(
            source,
            "rocketbox/medic-female-adult-05.ktx2",
            &mut left,
            cancel,
        )
        .await?;
        let female = PreparedAvatar::prepare_medic_member(
            1,
            &female_glb,
            &female_uniform,
            &motion,
            &actions,
        )?;
        ensure!(
            [&medic, &female]
                .into_iter()
                .all(|m| m.clips.index("attend").is_some()),
            "actual medic attend action missing"
        );
        ensure!(!cancel.load(Ordering::Acquire), "medical assets cancelled");
        Ok(Arc::new(Self {
            body,
            medics: [medic, female],
        }))
    }
    pub fn medic(&self, member: u8) -> &PreparedAvatar {
        &self.medics[usize::from(member) % 2]
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            - std::mem::size_of::<PreparedAmbulance>()
            - 2 * std::mem::size_of::<PreparedAvatar>()
            + self.body.retained_bytes()
            + self
                .medics
                .iter()
                .map(PreparedAvatar::retained_bytes)
                .sum::<usize>()
            + 2 * std::mem::size_of::<usize>()
    }
    pub fn staging_bound() -> usize {
        // The encoded aggregate is checked before each read. Keep the existing
        // complete model and avatar construction bounds; no hidden cold scratch.
        // Model preparation finishes before roles start. The sequential second
        // role holds body<=16MiB +first role<=64MiB +current role64MiB +encoded
        // inputs<=16MiB =160MiB, inside the existing208MiB escaping permit.
        const BOUND: usize =
            PREPARATION_PEAK_BYTES + MAX_FOREGROUND_AVATAR_CPU_BYTES + 16 * 1024 * 1024;
        const _: () = assert!(
            16 * 1024 * 1024 + 2 * MAX_FOREGROUND_AVATAR_CPU_BYTES + 16 * 1024 * 1024 <= BOUND
        );
        BOUND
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
