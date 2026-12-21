//! Paired optional ground draw. Original Page buffers are never edited.
use super::*;
use crate::pages::{GpuChunk, Page};
pub(super) struct Kept {
    chunk: usize,
    indices: Option<wgpu::Buffer>,
    index_format: wgpu::IndexFormat,
    count: u32,
}
pub(super) struct Boundary {
    chunk: usize,
    vertices: wgpu::Buffer,
    indices: Option<wgpu::Buffer>,
    index_format: wgpu::IndexFormat,
    count: u32,
}
pub(crate) struct GpuPair {
    source: Weak<Vec<sop_world::chunks::Chunk>>,
    kept: Vec<Kept>,
    boundary: Vec<Boundary>,
    base: GpuPart,
    front: bool,
}
impl GpuPair {
    pub(super) fn cpu_requirement(p: &sop_world::mapped_water::weir::Pair) -> usize {
        std::mem::size_of::<Self>()
            + p.kept.len() * std::mem::size_of::<Kept>()
            + p.boundary.len() * std::mem::size_of::<Boundary>()
    }
    pub(super) fn cpu_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.kept.capacity() * std::mem::size_of::<Kept>()
            + self.boundary.capacity() * std::mem::size_of::<Boundary>()
    }
    pub(super) fn bytes(&self) -> u64 {
        self.base.bytes()
            + self
                .kept
                .iter()
                .map(|p| p.indices.as_ref().map_or(0, wgpu::Buffer::size))
                .sum::<u64>()
            + self
                .boundary
                .iter()
                .map(|p| p.vertices.size() + p.indices.as_ref().map_or(0, wgpu::Buffer::size))
                .sum::<u64>()
    }
    pub(super) fn upload(
        r: &crate::Renderer,
        kit: &Ready,
        p: &sop_world::mapped_water::weir::Pair,
    ) -> Result<Self> {
        let mut kept = Vec::new();
        kept.try_reserve_exact(p.kept.len())?;
        for k in &p.kept {
            kept.push(Kept {
                chunk: k.chunk,
                indices: if k.original_count.is_some() {
                    None
                } else {
                    Some(crate::buffer_upload::create(
                        &r.device,
                        "weir kept ORIGINAL Page indices",
                        k.indices.bytes(),
                        wgpu::BufferUsages::INDEX,
                    )?)
                },
                index_format: if k.indices.is_u16(){wgpu::IndexFormat::Uint16}else{wgpu::IndexFormat::Uint32},
                count: k
                    .original_count
                    .map_or_else(|| k.indices.len().try_into(), Ok)?,
            });
        }
        let mut boundary = Vec::new();
        boundary.try_reserve_exact(p.boundary.len())?;
        for b in &p.boundary {
            boundary.push(Boundary {
                chunk: b.chunk,
                vertices: crate::buffer_upload::create(
                    &r.device,
                    "weir boundary actual original attrs",
                    bytemuck::cast_slice(&b.vertices),
                    wgpu::BufferUsages::VERTEX,
                )?,
                indices: if b.indices.is_empty() {
                    None
                } else {
                    Some(crate::buffer_upload::create(
                        &r.device,
                        "weir boundary lossless original triangle indices",
                        b.indices.bytes(),
                        wgpu::BufferUsages::INDEX,
                    )?)
                },
                index_format: if b.indices.is_u16(){wgpu::IndexFormat::Uint16}else{wgpu::IndexFormat::Uint32},
                count: if b.indices.is_empty() {
                    b.vertices.len()
                } else {
                    b.indices.len()
                }
                .try_into()?,
            });
        }
        let vertices = crate::buffer_upload::create(
            &r.device,
            "Source labelled Base picture/depth vertices",
            bytemuck::cast_slice(&p.base.vertices),
            wgpu::BufferUsages::VERTEX,
        )?;
        let indices = crate::buffer_upload::create(
            &r.device,
            "Source Base actual water outline indices",
            p.base.indices.bytes(),
            wgpu::BufferUsages::INDEX,
        )?;
        let uniform = crate::buffer_upload::create(
            &r.device,
            "Source Base depth layer",
            bytemuck::cast_slice(&[0f32; 4]),
            wgpu::BufferUsages::UNIFORM,
        )?;
        let river = crate::source_river_mirror::sink_entries(&kit.river);
        let relief = r.ground_relief_atlas()?.entries();
        let bind = r.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("same actual water frame/cut"),
            layout: &kit.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: kit.frame.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&kit.view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&kit.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: uniform.as_entire_binding(),
                },
                river[0].clone(),
                river[1].clone(),
                relief[0].clone(),
                relief[1].clone(),
                relief[2].clone(),
            ],
        });
        let base = GpuPart {
            vertices,
            indices,
            index_format: if p.base.indices.is_u16(){wgpu::IndexFormat::Uint16}else{wgpu::IndexFormat::Uint32},
            uniform,
            bind,
            count: p.base.indices.len().try_into()?,
            bounds: p.base.bounds,
            kind: Kind::Open,
        };
        let result = Self {
            source: p.chunk_owner(),
            kept,
            boundary,
            base,
            front: p.depth_front,
        };
        ensure!(
            result.cpu_bytes() <= Self::cpu_requirement(p),
            "water GPU CPU metadata capacity"
        );
        Ok(result)
    }
    pub(crate) fn draw_outside<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        chunk: usize,
        original: &'a GpuChunk,
        stats: &mut crate::diagnostics::DrawStats,
    ) {
        if let Ok(i) = self.kept.binary_search_by_key(&chunk, |k| k.chunk) {
            let p = &self.kept[i];
            pass.set_vertex_buffer(0, if p.indices.is_some() {
                original.local_vertices()
            } else {
                original.vertices()
            });
            pass.set_index_buffer(
                p.indices.as_ref().map_or_else(|| original.indices(), |i| i.slice(..)),
                p.index_format,
            );
            pass.draw_indexed(0..p.count, 0, 0..1);
            stats.land_use_base_draws += 1;
            stats.world_draws += 1;
            stats.triangles += u64::from(p.count) / 3;
            stats.water_ground_kept_draws += 1;
        }
        if let Ok(i) = self.boundary.binary_search_by_key(&chunk, |k| k.chunk) {
            let p = &self.boundary[i];
            pass.set_vertex_buffer(0, p.vertices.slice(..));
            if let Some(indices) = &p.indices {
                pass.set_index_buffer(indices.slice(..), p.index_format);
                pass.draw_indexed(0..p.count, 0, 0..1);
            } else {
                pass.draw(0..p.count, 0..1);
            }
            stats.land_use_base_draws += 1;
            stats.world_draws += 1;
            stats.triangles += u64::from(p.count) / 3;
            stats.water_ground_boundary_draws += 1;
        }
    }
}
impl Ready {
    pub(crate) fn active_pair(
        &self,
        ticket: Ticket,
        page: &Page,
        input: Input,
    ) -> Option<&GpuPair> {
        if !page.renderable() || !page.land_source {
            return None;
        }
        let o = self.overlays.iter().find(|o| o.ticket == ticket)?;
        let bank = o.bank.upgrade()?;
        if bank.map_id() != Some(input.map) {
            return None;
        }
        let p = o.pair.as_deref()?;
        let owner = page.water_chunks.as_ref()?;
        (p.source.strong_count() > 0 && p.source.ptr_eq(owner) && bank.pair()?.matches(owner))
            .then_some(p)
    }
    pub(crate) fn draw_ground_depth<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        pages: &'a std::collections::BTreeMap<Ticket, Page>,
        camera: [[f32; 4]; 4],
        input: Input,
        enabled: bool,
        stats: &mut crate::diagnostics::DrawStats,
    ) {
        if !enabled || input.values[0][2] < 0.5 {
            return;
        }
        for (ticket, page) in pages {
            let Some(p) = self.active_pair(*ticket, page, input) else {
                continue;
            };
            if !p.base.visible(camera) {
                continue;
            }
            pass.set_pipeline(&self.depth[usize::from(p.front)]);
            pass.set_bind_group(1, &self.asphalt, &[]);
            pass.set_bind_group(2, &p.base.bind, &[]);
            pass.set_vertex_buffer(0, p.base.vertices.slice(..));
            pass.set_index_buffer(p.base.indices.slice(..), p.base.index_format);
            pass.draw_indexed(0..p.base.count, 0, 0..1);
            stats.water_source_depth_draws += 1;
            stats.triangles += u64::from(p.base.count) / 3;
        }
    }
    pub(crate) fn draw_ground_colour<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        pages: &'a std::collections::BTreeMap<Ticket, Page>,
        camera: [[f32; 4]; 4],
        input: Input,
        land: &'a crate::land_use::Ready,
        stats: &mut crate::diagnostics::DrawStats,
    ) {
        land.bind_picture_base(pass);
        for (ticket, page) in pages {
            let Some(p) = self.active_pair(*ticket, page, input) else {
                continue;
            };
            if !p.base.visible(camera) {
                continue;
            }
            pass.set_vertex_buffer(0, p.base.vertices.slice(..));
            pass.set_index_buffer(p.base.indices.slice(..), p.base.index_format);
            pass.draw_indexed(0..p.base.count, 0, 0..1);
            stats.land_use_base_draws += 1;
            stats.world_draws += 1;
            stats.water_source_base_draws += 1;
            stats.triangles += u64::from(p.base.count) / 3;
        }
    }
}
impl crate::Renderer {
    pub fn mapped_water_upload_cpu_bytes(&self, bank: &Prepared) -> usize {
        Self::mapped_water_upload_cpu_requirement(bank)
    }
    /// Pure complete uploader metadata quote, available while the real worker
    /// loan is still held. Device initialization changes no row layout.
    pub fn mapped_water_upload_cpu_requirement(bank: &Prepared) -> usize {
        std::mem::size_of::<Overlay>()
            + bank.parts.len() * std::mem::size_of::<GpuPart>()
            + bank.pair().map_or(0, GpuPair::cpu_requirement)
    }
    pub fn mapped_water_weir_ready(&self) -> bool {
        self.mapped_water.is_some() && self.land_use.is_some()
    }
}
