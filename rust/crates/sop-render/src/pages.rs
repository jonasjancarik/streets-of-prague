//! Retained indexed pages enter colour visibility only after complete installation.
use crate::Renderer;
use sop_world::{chunks::Chunk, streaming::Ticket};
use wgpu::util::DeviceExt;
pub(super) struct Page {
    pub chunks: Vec<GpuChunk>,
    pub ready: bool,
}
pub(super) struct GpuChunk {
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub count: u32,
    pub double_sided: bool,
    pub visibility: sop_world::Visibility,
    pub material: sop_world::MaterialFamily,
    bounds: [[f32; 3]; 2],
}
impl GpuChunk {
    pub fn visible(&self, matrix: [[f32; 4]; 4]) -> bool {
        Chunk {
            vertices: Vec::new(),
            indices: Vec::new(),
            bounds: self.bounds,
            double_sided: self.double_sided,
            visibility: self.visibility,
            material: self.material,
        }
        .visible(matrix)
    }
}
impl Page {
    pub fn bytes(&self) -> u64 {
        self.chunks
            .iter()
            .map(|c| c.vertices.size() + c.indices.size())
            .sum()
    }
}
impl Renderer {
    pub fn world_material_chunks(&self) -> [usize; 3] {
        let mut counts = [0; 3];
        for c in self
            .pages
            .values()
            .filter(|p| p.ready)
            .flat_map(|p| &p.chunks)
        {
            counts[c.material as usize] += 1;
        }
        counts
    }
    pub fn world_view(&mut self, street: bool, underground: bool) {
        self.world_view = (street, underground);
    }
    pub fn world_triangles(&self) -> u64 {
        self.vertex_count as u64 / 3
            + self
                .pages
                .values()
                .filter(|p| p.ready)
                .flat_map(|p| &p.chunks)
                .map(|c| c.count as u64 / 3)
                .sum::<u64>()
    }
    pub fn begin_streaming(&mut self) {
        assert!(
            self.double_sided_pipeline.is_some(),
            "prepare streamed pipelines before readiness"
        );
        self.vertices.clear();
        self.vertex_count = 0;
        self.pages.clear();
    }
    pub fn retire_tile(&mut self, ticket: Ticket) {
        self.pages.remove(&ticket);
    }
    /// Caller chooses chunks within a per-frame byte budget. Pipeline/bindings
    /// are shared with the resident baseline and never rebuilt for a tile.
    pub fn upload_chunk(&mut self, ticket: Ticket, chunk: &Chunk) {
        assert!(
            chunk.material == sop_world::MaterialFamily::FlatLit || self.tunnel_materials.is_some(),
            "prepare tunnel texture bindings before accepting textured chunks"
        );
        let vertices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("spatial world vertices"),
                contents: bytemuck::cast_slice(&chunk.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let indices = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("spatial world indices"),
                contents: bytemuck::cast_slice(&chunk.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let page = self.pages.entry(ticket).or_insert(Page {
            chunks: Vec::new(),
            ready: false,
        });
        page.chunks.push(GpuChunk {
            vertices,
            indices,
            count: chunk.indices.len() as u32,
            bounds: chunk.bounds,
            double_sided: chunk.double_sided,
            visibility: chunk.visibility,
            material: chunk.material,
        });
        if self.profiling {
            let mut u = self.uploads.lock().unwrap();
            u.0 += chunk.bytes() as u64;
            u.1 += 2;
        }
    }
    pub fn commit_tile(&mut self, ticket: Ticket) {
        if let Some(page) = self.pages.get_mut(&ticket) {
            page.ready = true;
        }
    }
}
