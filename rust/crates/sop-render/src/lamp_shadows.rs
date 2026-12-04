//! Bounded Source lamplight GPU upload; portable block math stays separate.
use anyhow::{Result, ensure};
use std::mem::size_of;
mod blocks;
pub use blocks::*;
pub mod close;
pub(crate) use crate::source_scene::lamp_posed as posed;
pub const GPU_BUFFER_BYTES: u64 = (BLOCKS * size_of::<Block>() + POOLS * size_of::<Pick>()) as u64;
pub const GPU_UPLOAD_BYTES: u64 = GPU_BUFFER_BYTES;
/// Full explicit shadow-map kit, including the formerly separate low/high maps.
/// The same World-tile admission prepays retained resources and one rendered
/// frame's maximal Queue staging. Source geometry stays in its original kit.
pub const GPU_ALLOWANCE_BYTES: u64 = close::ATLAS_BYTES+480+48+crate::street_lamps::MAP_BYTES
    + crate::street_lamps::UNIFORM_BYTES * 2
    + GPU_BUFFER_BYTES
    + GPU_UPLOAD_BYTES;
pub const COLD_SHADER_BYTES: usize = 64 * 1024;
pub const CPU_BYTES: usize = size_of::<posed::Maps>() + size_of::<Upload>()
    + BLOCKS * size_of::<Block>()
    + POOLS * size_of::<Pick>()
    + COLD_SHADER_BYTES;

/// Latest fixed CPU packet, overwritten during accelerated fixed-step batches.
/// Queue writes occur only once immediately before an actual pool render pass.
pub(crate) struct Upload {
    blocks: Vec<Block>,
    picks: Vec<Pick>,
    frames: [u64; 3],
    sequence: u64,
    flushed: std::sync::atomic::AtomicU64,
}
impl Upload {
    pub fn new() -> Result<Self> {
        let mut blocks = Vec::new();
        blocks.try_reserve_exact(BLOCKS)?;
        let mut picks = Vec::new();
        picks.try_reserve_exact(POOLS)?;
        ensure!(
            blocks.capacity() == BLOCKS && picks.capacity() == POOLS,
            "Source shadow upload exact capacities"
        );
        Ok(Self {
            blocks,
            picks,
            frames: [0; 3],
            sequence: 0,
            flushed: std::sync::atomic::AtomicU64::new(0),
        })
    }
    pub fn stage(&mut self, blocks: &[Block], picks: &[Pick], frames: [u64; 3]) -> Result<()> {
        ensure!(
            blocks.len() <= BLOCKS && picks.len() <= POOLS && frames[0] > 0,
            "Source shadow current frame bounds"
        );
        ensure!(
            blocks
                .iter()
                .flat_map(|b| b.at.into_iter().chain(b.shape))
                .all(f32::is_finite)
                && picks
                    .iter()
                    .flat_map(|p| p.ids)
                    .all(|id| id == -1 || id >= 0 && (id as usize) < blocks.len()),
            "Source shadow finite blocks/real ordinals"
        );
        let sequence = self
            .sequence
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("Source shadow upload sequence"))?;
        self.blocks.clear();
        self.blocks.extend_from_slice(blocks);
        self.picks.clear();
        self.picks.extend_from_slice(picks);
        self.frames = frames;
        self.sequence = sequence;
        Ok(())
    }
    pub fn current(&self, frames: [u64; 3], pools: usize) -> bool {
        self.sequence > 0 && self.frames == frames && self.picks.len() == pools
    }
    pub fn flush(&self, queue: &wgpu::Queue, maps: &crate::street_lamps::Maps) -> (u64, u64) {
        use std::sync::atomic::Ordering;
        if self.flushed.load(Ordering::Relaxed) == self.sequence {
            return (0, 0);
        }
        let mut calls = 0;
        let mut bytes = 0;
        for (buffer, data) in [
            (&maps.blocks, bytemuck::cast_slice(&self.blocks)),
            (&maps.picks, bytemuck::cast_slice(&self.picks)),
        ] {
            if !data.is_empty() {
                queue.write_buffer(buffer, 0, data);
                calls += 1;
                bytes += data.len() as u64;
            }
        }
        self.flushed.store(self.sequence, Ordering::Relaxed);
        (bytes, calls)
    }
    pub fn count(&self) -> usize {
        self.blocks.len()
    }
    pub fn flushed(&self) -> u64 {
        self.flushed.load(std::sync::atomic::Ordering::Relaxed)
    }
}
