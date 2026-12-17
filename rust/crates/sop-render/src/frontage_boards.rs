//! Bounded independent actor draws over the existing Paint11/Sign13 materials.
//! Birth-page retirement never hides a live moving/sleeping board collider.
use crate::{Renderer, RendererOwner, native_stone::GpuStoneChunk};
use anyhow::{Context as _, Result, ensure};
use sop_world::{
    building_close::Board,
    facade_route::{FacadeChunk, FacadeFamily},
    streaming::{Cache, TemporaryCpu, TemporaryGpu},
};
use std::sync::{Arc, Weak};
pub const CAPACITY: usize = sop_world::building_close::MAX_FRONTAGE_BOARDS;
pub const PARTS: usize = 2 * CAPACITY;
/// Per-family guard in addition to the actual shared-cache charge.
pub const OWNED_GPU_BYTES: usize = CAPACITY * sop_world::building_close::BOARD_VERTICES * 84;
pub struct Draw<'a> {
    pub source: &'a Arc<Board>,
    pub chunks: &'a [FacadeChunk],
}
pub(crate) struct Part {
    pub chunk: GpuStoneChunk,
    source: Weak<Board>,
}
/// A bank may outlive its source tile and even the cache that admitted
/// it. Its replacement must fit alongside any draws awaiting the queue.
struct Credit {
    _gpu: TemporaryGpu,
    _callback: TemporaryCpu,
}
impl Credit {
    fn reserve<T>(cache: &Cache<T>, bytes: usize) -> Option<Self> {
        let callback =
            std::mem::size_of::<Self>() + 6 * std::mem::size_of::<Box<dyn FnOnce() + Send>>();
        Some(Self {
            _gpu: cache.reserve_temporary_gpu(bytes)?,
            _callback: cache.reserve_temporary_cpu(callback)?,
        })
    }
}
pub enum Admission {
    Ready(Option<Prepared>),
    Wait,
}
pub(crate) struct Bank {
    credit: Credit,
    pub parts: Vec<Part>,
    owner: RendererOwner,
}
pub const METADATA_BYTES: usize =
    2 * (std::mem::size_of::<Bank>() + PARTS * std::mem::size_of::<Part>());
pub struct Prepared {
    credit: Option<Credit>,
    parts: Vec<Part>,
    owner: RendererOwner,
}
impl Prepared {
    pub(crate) fn publish(self, renderer: &mut Renderer) {
        assert!(
            self.owner.current(renderer),
            "exclusive prepared board owner"
        );
        renderer.clear_frontage_boards();
        renderer.frontage_boards = self.credit.map(|credit| Bank {
            credit,
            parts: self.parts,
            owner: self.owner,
        });
    }
}
impl Renderer {
    pub fn clear_frontage_boards(&mut self) {
        if let Some(bank) = self.frontage_boards.take() {
            let credit = bank.credit;
            drop(bank.parts);
            self.queue.submit([]);
            self.queue.on_submitted_work_done(move || drop(credit));
        }
    }
    pub fn frontage_board_buffer_bytes(&self) -> usize {
        self.frontage_boards
            .iter()
            .flat_map(|b| &b.parts)
            .map(|p| p.chunk.bytes() as usize)
            .sum()
    }
    pub fn frontage_board_part_count(&self, family: FacadeFamily) -> usize {
        self.frontage_boards
            .iter()
            .flat_map(|b| &b.parts)
            .filter(|p| p.chunk.family == family)
            .count()
    }
    pub fn frontage_boards_match(&self, draws: &[Draw<'_>]) -> bool {
        let Some(bank) = &self.frontage_boards else {
            return draws.is_empty();
        };
        bank.owner.current(self)
            && bank.parts.len() == draws.iter().map(|d| d.chunks.len()).sum::<usize>()
            && draws.iter().all(|d| {
                bank.parts
                    .iter()
                    .filter(|p| p.source.ptr_eq(&Arc::downgrade(d.source)))
                    .count()
                    == d.chunks.len()
            })
    }
    pub fn prepare_frontage_boards<T>(
        &mut self,
        cache: &Cache<T>,
        draws: &[Draw<'_>],
    ) -> Result<Admission> {
        if self.frontage_boards_match(draws) {
            return Ok(Admission::Ready(None));
        }
        ensure!(
            draws.len() <= CAPACITY && draws.iter().map(|d| d.chunks.len()).sum::<usize>() <= PARTS,
            "independent board family capacity"
        );
        ensure!(
            draws.is_empty() || self.close_materials_ready(),
            "complete board materials unavailable"
        );
        let bytes = draws
            .iter()
            .flat_map(|d| d.chunks)
            .map(|c| c.bytes())
            .sum::<usize>();
        ensure!(
            bytes <= OWNED_GPU_BYTES
                && bytes + self.frontage_board_buffer_bytes() <= 2 * OWNED_GPU_BYTES,
            "board retained/cold-overlap GPU bound"
        );
        for (i, d) in draws.iter().enumerate() {
            ensure!(
                !draws[..i].iter().any(|o| Arc::ptr_eq(o.source, d.source)),
                "duplicate actual board draw"
            );
            ensure!(
                d.chunks.len() <= 2
                    && d.chunks
                        .iter()
                        .map(|c| c.geometry.vertices.len())
                        .sum::<usize>()
                        == d.source.draw().len(),
                "complete board draw vertex layout"
            );
            ensure!(
                d.chunks
                    .iter()
                    .all(|c| matches!(c.family, FacadeFamily::Paint | FacadeFamily::ShopSign)),
                "authentic board material families"
            );
        }
        self.poll_device_loss()?;
        let credit = if bytes == 0 {
            ensure!(draws.is_empty(), "empty board geometry");
            None
        } else {
            let Some(claim) = Credit::reserve(cache, bytes) else {
                return Ok(Admission::Wait);
            };
            Some(claim)
        };
        let mut parts = Vec::new();
        parts.try_reserve_exact(draws.iter().map(|d| d.chunks.len()).sum())?;
        for d in draws {
            for c in d.chunks {
                let g = &c.geometry;
                let mut chunk = GpuStoneChunk::upload_mutable(
                    &self.device,
                    &g.vertices,
                    &g.attributes,
                    &g.indices,
                    g.bounds,
                    g.visibility,
                )?;
                chunk.family = c.family;
                parts.push(Part {
                    chunk,
                    source: Arc::downgrade(d.source),
                });
            }
        }
        self.poll_device_loss()?;
        ensure!(
            parts.iter().map(|p| p.chunk.bytes()).sum::<u64>() == bytes as u64,
            "board GPU buffer reservation differs from upload"
        );
        Ok(Admission::Ready(Some(Prepared {
            credit,
            parts,
            owner: self.owner_stamp(),
        })))
    }
    pub fn publish_frontage_boards(&mut self, prepared: Prepared) {
        prepared.publish(self);
    }
    pub fn update_frontage_board(
        &mut self,
        source: &Arc<Board>,
        chunks: &[FacadeChunk],
    ) -> Result<usize> {
        if self
            .frontage_boards
            .as_ref()
            .is_some_and(|b| !b.owner.current(self))
        {
            return Ok(0); // rebuild from current CPU poses before the next draw
        }
        let Some(bank) = &mut self.frontage_boards else {
            return Ok(0);
        };
        let weak = Arc::downgrade(source);
        let mut uploaded = 0;
        for part in bank.parts.iter_mut().filter(|p| p.source.ptr_eq(&weak)) {
            ensure!(
                part.source.strong_count() > 0,
                "actual board draw owner lost"
            );
            let c = chunks
                .iter()
                .find(|c| c.family == part.chunk.family)
                .context("board fixed family missing")?;
            ensure!(
                c.geometry.vertices.len() * 44 == part.chunk.vertices.size() as usize
                    && c.geometry.indices.len() == part.chunk.count as usize,
                "board fixed buffer layout"
            );
            ensure!(
                c.geometry.vertices.iter().all(|v| v
                    .position
                    .iter()
                    .chain(&v.normal)
                    .all(|n| n.is_finite())),
                "board pose positions/normals finite"
            );
            self.queue.write_buffer(
                &part.chunk.vertices,
                0,
                bytemuck::cast_slice(&c.geometry.vertices),
            );
            part.chunk.bounds = c.geometry.bounds;
            uploaded += c.geometry.vertices.len() * 44;
        }
        Ok(uploaded)
    }
}

#[cfg(test)]
#[test]
fn board_credit_prices_old_candidate_and_callback_and_rolls_back_refusal() {
    use sop_world::streaming::Budget;
    let cache = |cpu_bytes| {
        Cache::<()>::new(Budget {
            tiles: 1,
            jobs: 1,
            cpu_bytes,
            gpu_bytes: 128,
        })
        .unwrap()
    };
    let starved = cache(1);
    assert!(Credit::reserve(&starved, 64).is_none());
    assert_eq!(starved.counts().external_gpu_bytes, 0);
    let funded = cache(4096);
    let old = Credit::reserve(&funded, 64).unwrap();
    let candidate = Credit::reserve(&funded, 64).unwrap();
    assert!(Credit::reserve(&funded, 1).is_none());
    assert_eq!(funded.counts().external_gpu_bytes, 128);
    drop(old);
    assert_eq!(funded.counts().external_gpu_bytes, 64);
    drop(candidate);
    assert_eq!(funded.counts().cpu_bytes, 0);
    assert_eq!(funded.counts().external_gpu_bytes, 0);
}
