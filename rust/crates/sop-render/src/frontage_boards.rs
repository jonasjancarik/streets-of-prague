//! Bounded independent actor draws over the existing Paint11/Sign13 materials.
//! Birth-page retirement never hides a live moving/sleeping board collider.
use crate::{Renderer, RendererOwner, native_stone::GpuStoneChunk};
use anyhow::{Context as _, Result, ensure};
use sop_world::{
    building_close::Board,
    facade_route::{FacadeChunk, FacadeFamily},
};
use std::sync::{Arc, Weak};
pub const CAPACITY: usize = 16;
pub const PARTS: usize = 2 * CAPACITY;
/// Fixed family bound, analogous to bin actors; not an extra tile-cache lease.
pub const OWNED_GPU_BYTES: usize = CAPACITY * sop_world::building_close::BOARD_VERTICES * 84;
pub struct Draw<'a> {
    pub source: &'a Arc<Board>,
    pub chunks: &'a [FacadeChunk],
}
pub(crate) struct Part {
    pub chunk: GpuStoneChunk,
    source: Weak<Board>,
}
pub(crate) struct Bank {
    pub parts: Vec<Part>,
    owner: RendererOwner,
}
pub const METADATA_BYTES: usize =
    2 * (std::mem::size_of::<Bank>() + PARTS * std::mem::size_of::<Part>());
pub struct Prepared {
    parts: Vec<Part>,
    owner: RendererOwner,
}
impl Prepared {
    pub(crate) fn publish(self, renderer: &mut Renderer) {
        assert!(
            self.owner.current(renderer),
            "exclusive prepared board owner"
        );
        renderer.frontage_boards = Some(Bank {
            parts: self.parts,
            owner: self.owner,
        });
    }
}
impl Renderer {
    pub fn clear_frontage_boards(&mut self) {
        self.frontage_boards = None;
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
    pub fn prepare_frontage_boards(&mut self, draws: &[Draw<'_>]) -> Result<Option<Prepared>> {
        if self.frontage_boards_match(draws) {
            return Ok(None);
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
        Ok(Some(Prepared {
            parts,
            owner: self.owner_stamp(),
        }))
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
