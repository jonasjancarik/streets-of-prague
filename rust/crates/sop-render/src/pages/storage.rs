//! Pack a bounded upload in one native vertex/index buffer. Indices address the
//! start of the packed vertices, so adjacent visible ranges can share a draw.
//! A replacement index list (water trimming) still uses the original vertex slice.
#[cfg(all(test, windows))]
#[path = "run_device.rs"]
mod device;

use super::GpuChunk;
use anyhow::Result;

pub(super) enum Storage {
    Separate(wgpu::Buffer, wgpu::Buffer),
    #[cfg(not(target_arch = "wasm32"))]
    Run(wgpu::Buffer, SlicePair),
}
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SlicePair {
    v0: u32,
    v1: u32,
    i0: u32,
    i1: u32,
    split: u32,
    shared: bool,
}
#[cfg(not(target_arch = "wasm32"))]
const _: () = assert!(size_of::<SlicePair>() <= 3 * size_of::<u64>());

#[cfg(not(target_arch = "wasm32"))]
impl SlicePair {
    fn draw(self) -> std::ops::Range<u32> {
        (self.i0 - self.split) / 4..(self.i1 - self.split) / 4
    }
}

impl GpuChunk {
    pub(crate) fn vertices(&self) -> wgpu::BufferSlice<'_> {
        match &self.storage {
            Storage::Separate(v, _) => v.slice(..),
            #[cfg(not(target_arch = "wasm32"))]
            Storage::Run(b, r) => b.slice(..u64::from(r.v1)),
        }
    }
    // A replacement index list was generated in the original local coordinate
    // system. It cannot be used with the packed vertex origin.
    pub(crate) fn local_vertices(&self) -> wgpu::BufferSlice<'_> {
        match &self.storage {
            Storage::Separate(v, _) => v.slice(..),
            #[cfg(not(target_arch = "wasm32"))]
            Storage::Run(b, r) => b.slice(u64::from(r.v0)..u64::from(r.v1)),
        }
    }
    pub(crate) fn indices(&self) -> wgpu::BufferSlice<'_> {
        match &self.storage {
            Storage::Separate(_, i) => i.slice(..),
            #[cfg(not(target_arch = "wasm32"))]
            Storage::Run(b, r) => b.slice(u64::from(r.i0)..u64::from(r.i1)),
        }
    }
    pub(crate) fn sizes(&self) -> [usize; 2] {
        match &self.storage {
            Storage::Separate(v, i) => [v.size() as usize, i.size() as usize],
            #[cfg(not(target_arch = "wasm32"))]
            Storage::Run(_, r) => [(r.v1 - r.v0) as usize, (r.i1 - r.i0) as usize],
        }
    }
    // The caller resets the binding witness whenever another pass or
    // geometry family can change either stream. A skipped chunk changes none.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn draw_primary<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'_>,
        bound: &mut Option<&'a wgpu::Buffer>,
        first_instance: u32,
    ) -> bool {
        let instance = first_instance..first_instance + 1;
        if let Storage::Run(buffer, range) = &self.storage
            && range.shared
        {
            let reuse = *bound == Some(buffer);
            if !reuse {
                let split = u64::from(range.split);
                pass.set_vertex_buffer(0, buffer.slice(..split));
                pass.set_index_buffer(buffer.slice(split..), wgpu::IndexFormat::Uint32);
                *bound = Some(buffer);
            }
            pass.draw_indexed(range.draw(), 0, instance);
            reuse
        } else {
            *bound = None;
            pass.set_vertex_buffer(0, self.vertices());
            pass.set_index_buffer(self.indices(), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.count, 0, instance);
            false
        }
    }

    pub(super) fn prefix_buffers(&self) -> Result<[&wgpu::Buffer; 2]> {
        match &self.storage {
            Storage::Separate(v, i) => Ok([v, i]),
            #[cfg(not(target_arch = "wasm32"))]
            Storage::Run(..) => anyhow::bail!("prefix cannot overwrite a completed geometry run"),
        }
    }
}

/// Only buffer-contiguous, visible triangle lists with the current material
/// and instance can share a draw. Flush before changing pipeline or bind groups.
/// A gap (culled geometry or a different phase) always starts a new range.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
pub(crate) struct PrimaryBatch<'a> {
    bound: Option<&'a wgpu::Buffer>,
    pending: Option<(std::ops::Range<u32>, u32)>,
}
#[cfg(not(target_arch = "wasm32"))]
impl<'a> PrimaryBatch<'a> {
    pub(crate) fn flush(&mut self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some((indices, first)) = self.pending.take() {
            pass.draw_indexed(indices, 0, first..first + 1);
        }
    }

    pub(crate) fn draw(
        &mut self,
        pass: &mut wgpu::RenderPass<'_>,
        chunk: &'a GpuChunk,
        first: u32,
        stats: &mut crate::diagnostics::DrawStats,
    ) {
        if let Storage::Run(buffer, slice) = &chunk.storage
            && slice.shared && chunk.count.is_multiple_of(3)
        {
            let indices = slice.draw();
            let reuse = self.bound == Some(buffer);
            stats.world_stream_reuses += u64::from(reuse);
            if reuse && let Some((prior, instance)) = &mut self.pending
                && *instance == first && prior.end == indices.start
            {
                prior.end = indices.end;
                stats.world_draws_merged += 1;
                return;
            }
            self.flush(pass);
            if !reuse {
                let split = u64::from(slice.split);
                pass.set_vertex_buffer(0, buffer.slice(..split));
                pass.set_index_buffer(buffer.slice(split..), wgpu::IndexFormat::Uint32);
                self.bound = Some(buffer);
            }
            self.pending = Some((indices, first));
        } else {
            self.flush(pass);
            stats.world_stream_reuses += u64::from(chunk.draw_primary(pass, &mut self.bound, first));
        }
        stats.world_draws += 1;
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::{GpuChunk, Result, SlicePair, Storage};
    use crate::Renderer;
    use anyhow::{Context, ensure};
    use sop_world::{chunks::Chunk, streaming::Ticket};

    struct Span {
        start: u64,
        split: u64,
        end: u64,
    }
    fn span(offset: usize, vertices: usize, indices: usize) -> Result<Span> {
        ensure!(
            vertices > 0 && indices > 0 && (vertices | indices | offset) & 3 == 0,
            "empty or unaligned world stream"
        );
        let split = offset
            .checked_add(vertices)
            .context("geometry run vertex size")?;
        let end = split
            .checked_add(indices)
            .context("geometry run index size")?;
        Ok(Span {
            start: offset as u64,
            split: split as u64,
            end: end as u64,
        })
    }
    fn streams(c: &Chunk) -> [&[u8]; 2] {
        [
            bytemuck::cast_slice(&c.vertices),
            bytemuck::cast_slice(&c.indices),
        ]
    }
    fn prefix(source: &[Chunk], limit: u64) -> Result<(usize, usize)> {
        let mut bytes = 0;
        let mut end = 0;
        for c in source {
            let [v, i] = streams(c);
            if v.is_empty() || i.is_empty() {
                break;
            }
            let r = span(bytes, v.len(), i.len())?;
            debug_assert_eq!(r.split - r.start, v.len() as u64);
            if r.end > limit {
                break;
            }
            bytes = r.end as usize;
            end += 1;
        }
        Ok((end, bytes))
    }
    // The local check in vertex_bytes runs before writing. A 4 MiB run
    // cannot overflow u32 after adding its vertex offset. Use bounded stack
    // scratch instead of allocating another full set of rebased indices.
    fn packed(run: &[Chunk], mut write: impl FnMut(&[u8])) {
        for c in run {
            write(bytemuck::cast_slice(&c.vertices));
        }
        let mut base = 0u32;
        let mut scratch = [0u32; 256];
        for c in run {
            if base == 0 {
                write(bytemuck::cast_slice(&c.indices));
            } else {
                for src in c.indices.chunks(scratch.len()) {
                    let dst = &mut scratch[..src.len()];
                    for (to, &from) in dst.iter_mut().zip(src) {
                        *to = base + from;
                    }
                    write(bytemuck::cast_slice(dst));
                }
            }
            base += c.vertices.len() as u32;
        }
    }

    fn vertex_bytes(run: &[Chunk]) -> Result<u32> {
        // With wider bindings robust buffer access alone would no longer
        // confine malformed local indices to one chunk.
        let mut bytes = 0u32;
        for c in run {
            ensure!(
                c.indices.iter().all(|&i| (i as usize) < c.vertices.len()),
                "geometry run index outside local vertices"
            );
            bytes = bytes
                .checked_add(u32::try_from(streams(c)[0].len())?)
                .context("geometry run vertices")?;
        }
        Ok(bytes)
    }

    fn layout(run: &[Chunk], split: u32, shared: bool) -> impl Iterator<Item = SlicePair> + '_ {
        // prefix has already checked the complete run against 4 MiB.
        let mut v = 0;
        let mut i = split;
        run.iter().map(move |c| {
            let [vertices, indices] = streams(c);
            let (v0, i0) = (v, i);
            v += vertices.len() as u32;
            i += indices.len() as u32;
            SlicePair {
                v0,
                v1: v,
                i0,
                i1: i,
                split,
                shared,
            }
        })
    }

    impl Renderer {
        pub(in crate::pages) fn stage_run(
            &mut self,
            ticket: Ticket,
            source: &[Chunk],
        ) -> Result<()> {
            if source.is_empty() {
                return Ok(());
            }
            ensure!(source.len() <= 128, "primary run count");
            for c in source {
                self.check_chunk_material(c)?;
            }
            let limit = self.device.limits().max_buffer_size.min(4 * 1024 * 1024);
            let shared = self
                .adapter
                .get_downlevel_capabilities()
                .flags
                .contains(wgpu::DownlevelFlags::BASE_VERTEX);
            let mut at = 0;
            while at < source.len() {
                let (count, bytes) = prefix(&source[at..], limit)?;
                let end = at + count;
                // Keep the existing per-stream checks for independent large buffers.
                if at == end {
                    self.stage_chunk(ticket, &source[at], false)?;
                    at += 1;
                    continue;
                }
                self.device_loss.check_owner(&self.lighting_owner)?;
                let run = &source[at..end];
                let split = vertex_bytes(run)?;
                let b = crate::buffer_upload::create_filled(
                    &self.device,
                    "primary tile geometry",
                    bytes,
                    wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::INDEX,
                    |dst| {
                        let mut start = 0;
                        packed(run, |data| {
                            let end = start + data.len();
                            dst.slice(start..end).copy_from_slice(data);
                            start = end;
                        });
                        Ok(())
                    },
                )?;
                self.device_loss.check_owner(&self.lighting_owner)?;
                let page = self.pages.entry(ticket).or_default();
                let mut start = 0;
                for (c, r) in run.iter().zip(layout(run, split, shared)) {
                    page.chunks.push(GpuChunk {#[cfg(windows)] land_next:0,primary_next:0,
                        storage: Storage::Run(b.clone(), r),
                        count: c.indices.len() as u32,
                        bounds: c.bounds,
                        double_sided: c.double_sided,
                        visibility: c.visibility,
                        written: c.bytes(),
                        material: c.material,
                        role: c.role,
                    });
                    start = r.i1 as usize;
                }
                ensure!(start == bytes, "geometry run byte conservation");
                if self.profiling {
                    let mut u = self.uploads.lock().unwrap();
                    u.0 += bytes as u64;
                    u.1 += 1;
                }
                at = end;
            }
            Ok(())
        }
    }
    #[test]
    fn exact_bound_rebases_to_identical_vertices_and_preserves_signed_zero() {
        let c = |x: f32, reversed: bool| Chunk {
            vertices: [x, 1., 2.]
                .map(|x| sop_world::Vertex {
                    position: [x, 0., 0.],
                    normal: [0., 1., 0.],
                    color: [0.5; 3],
                    uv: [1., 0.],
                })
                .to_vec(),
            indices: if reversed {
                vec![2, 1, 0]
            } else {
                vec![0, 1, 2]
            },
            bounds: [[0.; 3]; 2],
            double_sided: false,
            visibility: Default::default(),
            material: sop_world::MaterialFamily::Setts,
            role: Default::default(),
        };
        let mut chunks = [c(-0., false), c(0., true), c(3., false)];
        let n = chunks[0].bytes();
        assert_eq!(prefix(&chunks, n as u64 - 1).unwrap(), (0, 0));
        assert_eq!(prefix(&chunks, (2 * n - 1) as u64).unwrap(), (1, n));
        assert_eq!(prefix(&chunks, (2 * n) as u64).unwrap(), (2, 2 * n));
        let extra = chunks[0].vertices[0];
        chunks[2].vertices.push(extra);
        chunks[2].indices[1] = 3;
        let split = vertex_bytes(&chunks).unwrap();
        let mut data = Vec::new();
        packed(&chunks, |bytes| data.extend_from_slice(bytes));
        let mut indices = 0;
        for (c, r) in chunks.iter().zip(layout(&chunks, split, true)) {
            let [v, _] = streams(c);
            assert_eq!(&data[r.v0 as usize..r.v1 as usize], v);
            let range = r.draw();
            assert_eq!(range.start, indices);
            for (j, k) in range.enumerate() {
                let offset = split as usize + k as usize * 4;
                let index = u32::from_ne_bytes(data[offset..offset + 4].try_into().unwrap());
                let stride = size_of::<sop_world::Vertex>();
                let start = index as usize * stride;
                assert_eq!(start, r.v0 as usize + c.indices[j] as usize * stride);
                assert_eq!(
                    &data[start..start + stride],
                    bytemuck::bytes_of(&c.vertices[c.indices[j] as usize])
                );
            }
            indices += c.indices.len() as u32;
        }
        assert_eq!(split + indices * 4, data.len() as u32);
        assert_ne!(&data[..4], &data[132..136]);
        chunks[0].indices[1] = 3;
        assert!(vertex_bytes(&chunks).is_err());
    }
    #[test]
    fn ranges_preserve_distinct_streams_and_refuse_invalid_offsets() {
        let a = span(0, 132, 12).unwrap();
        let b = span(a.end as usize, 176, 24).unwrap();
        assert_eq!(
            [a.start, a.split, a.end, b.start, b.split, b.end],
            [0, 132, 144, 144, 320, 344]
        );
        for args in [
            (0, 1, 4),
            (2, 132, 12),
            (0, 132, 0),
            (usize::MAX - 3, 132, 12),
            (0, usize::MAX - 3, 12),
        ] {
            assert!(span(args.0, args.1, args.2).is_err());
        }
    }
}
