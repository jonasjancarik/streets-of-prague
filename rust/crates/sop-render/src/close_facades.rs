//! Cold immutable close-wall page publication under the existing material owners.
use crate::{Renderer, native_stone::GpuStoneChunk};
use anyhow::{Context as _, Result, ensure};
use sop_world::{
    building_close::{Complete, Source, masked_indices},
    facade_route::{FacadeChunk, FacadeFamily},
    streaming::{Cache, TemporaryCpu, Ticket},
};
use std::sync::{Arc, Weak};
/// Complete selected Source Max walls plus the unchanged physical held-flight envelope.
pub const HELD_FLIGHT_GROUPS:usize=sop_world::building_close::MAX_DOORSTEP_FLIGHTS;
pub const MAX_GROUPS:usize=sop_world::building_close::MAX_SOURCE_WALLS+HELD_FLIGHT_GROUPS;
pub struct Group<'a> {
    pub wall: u32,
    owner: Option<&'a Arc<Complete>>,
    chunks: &'a [FacadeChunk],
    plates: &'a [sop_world::building_close::labels::StreetOffer],
    pub plate_mask: u8,
}
impl<'a> Group<'a> {
    pub fn from_wall(wall: &'a Arc<Complete>, plate_mask: u8) -> Self {
        Self {
            wall: wall.primary.key.wall,
            owner: Some(wall),
            chunks: &wall.chunks,
            plates: &wall.labels.streets,
            plate_mask,
        }
    }

    pub fn held_stair(wall: u32, chunk: &'a FacadeChunk) -> Self {
        Self {
            wall,
            owner: None,
            chunks: std::slice::from_ref(chunk),
            plates: &[],
            plate_mask: 0,
        }
    }

    pub fn plates(&self) -> &'a [sop_world::building_close::labels::StreetOffer] {
        self.plates
    }

    fn visible(&self) -> impl Iterator<Item=&'a FacadeChunk> + '_ {
        self.chunks.iter().enumerate().filter_map(|(i, chunk)| {
            let hidden = self.plates.iter().enumerate().any(|(slot, plate)| {
                self.plate_mask & (1 << slot) == 0 && plate.chunks.contains(&i)
            });
            (!hidden).then_some(chunk)
        })
    }
}
// Page-local ranges include the filtered plates. Keep only a weak identity:
// a new wall on the same street can use different geometry or shop textures.
// A Weak keeps the allocation address unique even after its data has gone.
struct WallRange<T> {
    owner: Weak<T>,
    plate_mask: u8,
    parts: std::ops::Range<usize>,
}
impl<T> WallRange<T> {
    fn matches(&self, owner: &Arc<T>, plate_mask: u8) -> bool {
        self.plate_mask == plate_mask && self.owner.as_ptr() == Arc::as_ptr(owner)
    }
}
struct Ranges {
    walls: Vec<WallRange<Complete>>,
    _charge: TemporaryCpu,
}
impl Ranges {
    fn reserve<T>(cache: &Cache<T>, count: usize) -> Option<Self> {
        if count == 0 { return None; }
        // Cover the Arc header and inline value even if its last strong owner
        // retires before the GPU page. Reuse is optional under pressure.
        let bytes = size_of::<Self>() + count * (size_of::<WallRange<Complete>>()
            + size_of::<Complete>() + 2 * size_of::<usize>());
        let charge = cache.reserve_temporary_cpu(bytes)?;
        let mut walls = Vec::new();
        walls.try_reserve_exact(count).ok()?;
        Some(Self { walls, _charge: charge })
    }
}
pub(crate) struct Page {
    // Immutable until the complete page is replaced.
    bytes: u64,
    ranges: Option<Ranges>,
    _signs:Option<sop_world::building_close::signs::PagePins>,
    pub parts: Vec<GpuStoneChunk>,
    original_indices: Vec<(usize, wgpu::Buffer)>,
    source: Weak<Source>,
}
impl Page {
    pub(crate) fn voxel_walls(&self) -> impl Iterator<Item = Arc<Complete>> + '_ {
        self.ranges.iter().flat_map(|r| &r.walls).filter_map(|w| w.owner.upgrade())
    }
    pub(crate) fn bytes(&self) -> u64 {
        self.bytes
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
    ranges: Option<Ranges>,
    reused: usize,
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
    pub fn reused_bytes(&self) -> usize {
        self.reused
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
        debug_assert_eq!(
            self.parts.iter().map(GpuStoneChunk::bytes).sum::<u64>()
                + originals.iter().map(|(_, buffer)| buffer.size()).sum::<u64>(),
            self.new_bytes as u64
        );
        page.close = Some(Page {
            bytes: self.new_bytes as u64,
            ranges: self.ranges,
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
        let is_shell = |family| matches!(family, FacadeFamily::Shell | FacadeFamily::OsmBuilding);
        let mut shell = page.stone.iter().filter(|c| is_shell(c.family));
        let mut indices = 0;
        for chunk in base.iter().filter(|c| is_shell(c.family)) {
            let gpu = shell.next().context("close current Source shell missing")?;
            ensure!(
                gpu.count as usize == chunk.geometry.indices.len()
                    && gpu.bounds == chunk.geometry.bounds,
                "close current Source shell layout changed"
            );
            indices += chunk.geometry.indices.len() * 4;
        }
        ensure!(indices != 0 && shell.next().is_none(), "close current Source shell count changed");
        let fine = groups
            .iter()
            .flat_map(Group::visible)
            .map(|c| c.bytes())
            .sum::<usize>();
        indices.checked_add(fine).context("close GPU byte overflow")
    }
    pub fn prepare_close_page<'a, T>(
        &'a mut self,
        cache: &Cache<T>,
        ticket: Ticket,
        source: &Arc<Source>,
        base: &[FacadeChunk],
        groups: &[Group<'_>],
    ) -> Result<Prepared<'a>> {
        let bytes = self.close_upload_bytes(ticket, source, base, groups)?;
        self.poll_device_loss()?;
        let walls = groups
            .iter()
            .filter(|g| g.owner.is_some())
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
        let mut ranges = Ranges::reserve(cache, walls.len());
        let mut reused = 0;
        for group in groups {
            if let Some(owner) = group.owner {
                let start = parts.len();
                let previous = page.close.as_ref().and_then(|p| {
                    let range = p.ranges.as_ref()?.walls.iter()
                        .find(|r| r.matches(owner, group.plate_mask))?;
                    p.parts.get(range.parts.clone())
                });
                if let Some(existing) = previous {
                    for chunk in existing {
                        reused += chunk.bytes() as usize;
                        parts.push(chunk.clone());
                    }
                } else {
                    upload_group(&self.device, group, &mut parts)?;
                }
                if let Some(ranges) = ranges.as_mut() {
                    ranges.walls.push(WallRange {
                        owner: Arc::downgrade(owner),
                        plate_mask: group.plate_mask,
                        parts: start..parts.len(),
                    });
                }
            } else {
                upload_group(&self.device, group, &mut parts)?;
            }
        }
        ensure!(reused <= old_bytes, "close retained wall overlap");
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
            ranges,
            reused,
            new_bytes: bytes,
            old_bytes,
            signs:None,board_bank:None,
        })
    }
}

fn upload_group(device: &wgpu::Device, group: &Group<'_>, parts: &mut Vec<GpuStoneChunk>) -> Result<()> {
    for c in group.visible() {
        ensure!(
            !matches!(c.family,FacadeFamily::Shell|FacadeFamily::OsmBuilding),
            "close primary needs complete typed families"
        );
        let g = &c.geometry;
        let mut part = GpuStoneChunk::upload(
            device,
            &g.vertices,
            &g.attributes,
            &g.indices,
            g.bounds,
            g.visibility,
        )?;
        part.family = c.family;
        parts.push(part);
    }
    Ok(())
}

#[test]
fn shared_parts_require_same_live_allocation_and_plate_filter() {
    let wall = Arc::new(73);
    let mut same = wall.clone();
    let range = WallRange {
        owner: Arc::downgrade(&wall),
        plate_mask: 3,
        parts: 2..6,
    };
    assert!(range.matches(&same, 3));
    assert!(!range.matches(&same, 7));
    assert!(!range.matches(&Arc::new(73), 3));
    drop(wall);
    *Arc::make_mut(&mut same) = 73;
    assert!(!range.matches(&same, 3));
    assert!(range.owner.upgrade().is_none());
}
