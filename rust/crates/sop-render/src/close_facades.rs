//! Cold immutable close-wall page publication under the existing material owners.
use crate::{Renderer, native_stone::GpuStoneChunk};
use anyhow::{Context as _, Result, ensure};
use sop_world::{
    building_close::{Source, masked_indices},
    facade_route::{FacadeChunk, FacadeFamily},
    streaming::Ticket,
};
use std::sync::{Arc, Weak};
/// Complete selected Source Max walls plus the unchanged physical held-flight envelope.
pub const HELD_FLIGHT_GROUPS:usize=sop_world::building_close::MAX_DOORSTEP_FLIGHTS;
pub const MAX_GROUPS:usize=sop_world::building_close::MAX_SOURCE_WALLS+HELD_FLIGHT_GROUPS;
pub struct Group<'a> {
    pub wall: u32,
    pub replace_wall: bool,
    pub chunks: &'a [FacadeChunk],
    pub plates: &'a [sop_world::building_close::labels::StreetOffer],
    pub plate_mask: u8,
}
impl<'a> Group<'a> {
    fn visible(&self) -> impl Iterator<Item=&'a FacadeChunk> + '_ {
        self.chunks.iter().enumerate().filter_map(|(i, chunk)| {
            let hidden = self.plates.iter().enumerate().any(|(slot, plate)| {
                self.plate_mask & (1 << slot) == 0 && plate.chunks.contains(&i)
            });
            (!hidden).then_some(chunk)
        })
    }
}
pub(crate) struct Page {
    _signs:Option<sop_world::building_close::signs::PagePins>,
    pub parts: Vec<GpuStoneChunk>,
    original_indices: Vec<(usize, wgpu::Buffer)>,
    source: Weak<Source>,
}
impl Page {
    pub(crate) fn bytes(&self) -> u64 {
        self.parts.iter().map(GpuStoneChunk::bytes).sum::<u64>()
            + self
                .original_indices
                .iter()
                .map(|(_, b)| b.size())
                .sum::<u64>()
    }
}
/// Exclusive renderer borrow preserves every preflight until the adjacent
/// synchronous physics/Ground publication. No await/frame/tick in this token.
pub struct Prepared<'a> {
    signs:Option<sop_world::building_close::signs::PagePins>,
    renderer: &'a mut Renderer,
    ticket: Ticket,
    source: Weak<Source>,
    parts: Vec<GpuStoneChunk>,
    indices: Vec<(usize, wgpu::Buffer)>,
    new_bytes: usize,
    old_bytes: usize,
    board_bank:Option<crate::frontage_boards::Prepared>,
}
impl Prepared<'_> {
    pub fn with_signs(mut self,signs:Option<sop_world::building_close::signs::PagePins>)->Self{self.signs=signs;self}
    pub fn with_frontage_boards(mut self,bank:Option<crate::frontage_boards::Prepared>)->Self {self.board_bank=bank;self}
    pub fn bytes(&self) -> usize {
        self.new_bytes
    }
    pub fn replaces_bytes(&self) -> usize {
        self.old_bytes
    }
    pub fn publish(mut self) {
        let page = self
            .renderer
            .pages
            .get_mut(&self.ticket)
            .expect("exclusive close page preflight");
        let mut originals = page
            .close
            .take()
            .map_or_else(Vec::new, |p| p.original_indices);
        for (i, buffer) in self.indices.drain(..) {
            let old = std::mem::replace(&mut page.stone[i].indices, buffer);
            if !originals.iter().any(|(id, _)| *id == i) {
                originals.push((i, old));
            }
        }
        page.close = Some(Page {
            _signs:self.signs,
            parts: self.parts,
            original_indices: originals,
            source: self.source,
        });
        if let Some(bank)=self.board_bank.take(){bank.publish(self.renderer);}
    }
}
impl Renderer {
    pub fn close_materials_ready(&self) -> bool {
        self.native_stone.is_some()
            && self.native_displays_ready()
            && self.native_windows_ready()
            && self.native_masonry_ready()
            && self.native_metals_ready()
            && self.native_finish_ready()
            && self.native_shop_signs_ready()
            && self.native_paint_ready()
    }
    pub fn close_page_bytes(&self, ticket: Ticket) -> usize {
        self.pages
            .get(&ticket)
            .and_then(|p| p.close.as_ref())
            .map_or(0, |p| p.bytes() as usize)
    }
    /// Includes temporary old/new overlap. Reserve this exact charge under the
    /// existing Cache GPU allowance before entering preparation.
    pub fn close_upload_bytes(
        &self,
        ticket: Ticket,
        source: &Arc<Source>,
        base: &[FacadeChunk],
        groups: &[Group<'_>],
    ) -> Result<usize> {
        ensure!(
            self.close_materials_ready(),
            "close complete native material bank unavailable"
        );
        let page = self
            .pages
            .get(&ticket)
            .filter(|p| p.ready)
            .context("close current committed page absent")?;
        ensure!(
            source.tile == ticket.tile && groups.len() <= MAX_GROUPS,
            "close real source/page/group limit"
        );
        if let Some(old) = &page.close {
            ensure!(
                old.source.ptr_eq(&Arc::downgrade(source)),
                "close Source allocation changed"
            );
        }
        let shell = page
            .stone
            .iter()
            .filter(|c| matches!(c.family,FacadeFamily::Shell|FacadeFamily::OsmBuilding))
            .collect::<Vec<_>>();
        let base_shell = base
            .iter()
            .filter(|c| matches!(c.family,FacadeFamily::Shell|FacadeFamily::OsmBuilding))
            .collect::<Vec<_>>();
        ensure!(
            shell.len() == base_shell.len() && !shell.is_empty(),
            "close current Source shell count changed"
        );
        for (a, b) in shell.iter().zip(&base_shell) {
            ensure!(
                a.count as usize == b.geometry.indices.len() && a.bounds == b.geometry.bounds,
                "close current Source shell layout changed"
            );
        }
        let indices = base_shell
            .iter()
            .map(|c| c.geometry.indices.len() * 4)
            .sum::<usize>();
        let fine = groups
            .iter()
            .flat_map(Group::visible)
            .map(|c| c.bytes())
            .sum::<usize>();
        indices.checked_add(fine).context("close GPU byte overflow")
    }
    pub fn prepare_close_page<'a>(
        &'a mut self,
        ticket: Ticket,
        source: &Arc<Source>,
        base: &[FacadeChunk],
        groups: &[Group<'_>],
    ) -> Result<Prepared<'a>> {
        let bytes = self.close_upload_bytes(ticket, source, base, groups)?;
        self.poll_device_loss()?;
        let walls = groups
            .iter()
            .filter(|g| g.replace_wall)
            .map(|g| g.wall)
            .collect::<Vec<_>>();
        let masks = masked_indices(source, base, &walls)?;
        let page = self.pages.get(&ticket).unwrap();
        let shell = page
            .stone
            .iter()
            .enumerate()
            .filter(|(_, c)| matches!(c.family,FacadeFamily::Shell|FacadeFamily::OsmBuilding))
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        let old_bytes = page.close.as_ref().map_or(0, |p| p.bytes() as usize);
        let mut indices = Vec::new();
        indices.try_reserve_exact(masks.len())?;
        for mask in masks {
            let gpu = crate::buffer_upload::create(
                &self.device,
                "static Source close parent mask",
                bytemuck::cast_slice(&mask.indices),
                wgpu::BufferUsages::INDEX,
            )?;
            indices.push((shell[mask.shell], gpu));
        }
        let mut parts = Vec::new();
        parts.try_reserve_exact(groups.iter().map(|g| g.chunks.len()).sum())?;
        for group in groups {
            for c in group.visible() {
                ensure!(
                    !matches!(c.family,FacadeFamily::Shell|FacadeFamily::OsmBuilding),
                    "close primary needs complete typed families"
                );
                let g = &c.geometry;
                let mut part = GpuStoneChunk::upload(
                    &self.device,
                    &g.vertices,
                    &g.attributes,
                    &g.indices,
                    g.bounds,
                    g.visibility,
                )?;
                part.family = c.family;
                parts.push(part);
            }
        }
        self.poll_device_loss()?;
        ensure!(
            parts.iter().map(GpuStoneChunk::bytes).sum::<u64>()
                + indices.iter().map(|(_, b)| b.size()).sum::<u64>()
                == bytes as u64,
            "close GPU exact accounting"
        );
        Ok(Prepared {
            renderer: self,
            ticket,
            source: Arc::downgrade(source),
            parts,
            indices,
            new_bytes: bytes,
            old_bytes,
            signs:None,board_bank:None,
        })
    }
}
