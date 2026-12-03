//! Actual source tender, two member-selected firefighter roles and equipment.
//! An escaping worker owns its preparation permit until this result is dropped;
//! policy, actor, vacancy and graphical readiness belong to their actual owners.
use crate::assets::Assets as Source;
use anyhow::{Context, Result, ensure};
use sop_world::models::{
    avatar::{MAX_FOREGROUND_AVATAR_CPU_BYTES, PreparedAvatar},
    fire_service::{MAX_CACHE_BYTES, PREPARATION_PEAK_BYTES, PreparedFire},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
pub(crate) struct Assets {
    pub body: PreparedFire,
    pub fighters: [PreparedAvatar; 2],
}
impl Assets {
    pub async fn prepare(source: &Source, cancel: &AtomicBool) -> Result<Arc<Self>> {
        ensure!(!cancel.load(Ordering::Acquire), "fire assets cancelled");
        let body = PreparedFire::prepare()?;
        let mut left = 16 * 1024 * 1024;
        let motion = input(source, "rocketbox/clips.bin", &mut left, cancel).await?;
        let actions = input(source, "rocketbox/actions.bin", &mut left, cancel).await?;
        let prepare = async |member, name: &str, left: &mut usize| -> Result<PreparedAvatar> {
            let glb = input(source, &format!("rocketbox/{name}.glb"), left, cancel).await?;
            let uniform =
                input(source, &format!("rocketbox/fire-{name}.ktx2"), left, cancel).await?;
            let role =
                PreparedAvatar::prepare_fire_member(member, &glb, &uniform, &motion, &actions)?;
            ensure!(
                ["hose", "hosewalk"]
                    .into_iter()
                    .all(|n| role.clips.index(n).is_some()),
                "actual Source firefighter hose actions"
            );
            Ok(role)
        };
        // Sequential: only the previous retained role overlaps current64MiB
        // preparation, not two independent cold construction envelopes.
        let first = prepare(0, "male-adult-10", &mut left).await?;
        let second = prepare(1, "male-adult-17", &mut left).await?;
        ensure!(!cancel.load(Ordering::Acquire), "fire assets cancelled");
        Ok(Arc::new(Self {
            body,
            fighters: [first, second],
        }))
    }
    pub fn fighter(&self, member: u8) -> &PreparedAvatar {
        &self.fighters[usize::from(member) % 2]
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            - std::mem::size_of::<PreparedFire>()
            - 2 * std::mem::size_of::<PreparedAvatar>()
            + self.body.retained_bytes()
            + self
                .fighters
                .iter()
                .map(PreparedAvatar::retained_bytes)
                .sum::<usize>()
            + 2 * std::mem::size_of::<usize>()
    }
    pub fn staging_bound() -> usize {
        const BOUND: usize =
            PREPARATION_PEAK_BYTES + MAX_FOREGROUND_AVATAR_CPU_BYTES + 16 * 1024 * 1024;
        const _: () = assert!(
            MAX_CACHE_BYTES + 2 * MAX_FOREGROUND_AVATAR_CPU_BYTES + 16 * 1024 * 1024 <= BOUND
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
    ensure!(!cancel.load(Ordering::Acquire), "fire assets cancelled");
    let b = source.read_bounded(path, *left).await?;
    *left = left
        .checked_sub(b.capacity())
        .context("actual fire encoded inputs")?;
    Ok(b)
}
