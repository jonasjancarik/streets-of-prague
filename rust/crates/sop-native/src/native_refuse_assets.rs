//! Actual Source dustman pair; the Garbage body remains the shared heavy kit.
use crate::assets::Assets as Source;
use anyhow::{Context, Result, ensure};
use sop_world::models::avatar::{MAX_FOREGROUND_AVATAR_CPU_BYTES, PreparedAvatar};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
pub(crate) struct Assets {
    pub workers: [PreparedAvatar; 2],
    pub bins: sop_world::models::refuse_bins::PreparedRefuseBins,
}
impl Assets {
    pub async fn prepare(source: &Source, cancel: &AtomicBool) -> Result<Arc<Self>> {
        let bins = sop_world::models::refuse_bins::PreparedRefuseBins::prepare()?;
        let mut left = 16 * 1024 * 1024 - bins.retained_bytes();
        let motion = input(source, "rocketbox/clips.bin", &mut left, cancel).await?;
        let actions = input(source, "rocketbox/actions.bin", &mut left, cancel).await?;
        let prepare = async |member, name: &str, left: &mut usize| -> Result<PreparedAvatar> {
            let glb = input(source, &format!("rocketbox/{name}.glb"), left, cancel).await?;
            let uniform = input(
                source,
                &format!("rocketbox/dustman-{name}.ktx2"),
                left,
                cancel,
            )
            .await?;
            let worker =
                PreparedAvatar::prepare_dustman_member(member, &glb, &uniform, &motion, &actions)?;
            ensure!(
                ["hold", "push"]
                    .into_iter()
                    .all(|n| worker.clips.index(n).is_some()),
                "actual Source dustman hold/push clips"
            );
            Ok(worker)
        };
        let first = prepare(0, "male-adult-10", &mut left).await?;
        let second = prepare(1, "male-adult-17", &mut left).await?;
        ensure!(!cancel.load(Ordering::Acquire), "refuse assets cancelled");
        Ok(Arc::new(Self {
            workers: [first, second],
            bins,
        }))
    }
    pub fn worker(&self, member: u8) -> &PreparedAvatar {
        &self.workers[usize::from(member) % 2]
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() - 2 * std::mem::size_of::<PreparedAvatar>()
            + self
                .workers
                .iter()
                .map(PreparedAvatar::retained_bytes)
                .sum::<usize>()
            - std::mem::size_of::<sop_world::models::refuse_bins::PreparedRefuseBins>()
            + self.bins.retained_bytes()
            + 2 * std::mem::size_of::<usize>()
    }
    pub const fn staging_bound() -> usize {
        2 * MAX_FOREGROUND_AVATAR_CPU_BYTES + 16 * 1024 * 1024
    }
}
async fn input(
    source: &Source,
    path: &str,
    left: &mut usize,
    cancel: &AtomicBool,
) -> Result<Vec<u8>> {
    ensure!(!cancel.load(Ordering::Acquire), "refuse assets cancelled");
    let b = source.read_bounded(path, *left).await?;
    *left = left
        .checked_sub(b.capacity())
        .context("actual refuse encoded inputs")?;
    Ok(b)
}
