//! A native upload owns a contiguous run of complete chunks in a single
//! mapped allocation. Every draw still receives its original local vertex
//! and index slices. No index rebasing, shared lifetime across tickets or
//! change in the order of culling, water replacement or drawing.
use super::GpuChunk;
use anyhow::Result;

pub(super) enum Storage {
    Separate(wgpu::Buffer, wgpu::Buffer),
    #[cfg(not(target_arch = "wasm32"))]
    Run(wgpu::Buffer, Span),
}
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Span {
    start: u64,
    split: u64,
    end: u64,
}

impl GpuChunk {
    pub(crate) fn vertices(&self) -> wgpu::BufferSlice<'_> {
        match &self.storage {
            Storage::Separate(v, _) => v.slice(..),
            #[cfg(not(target_arch = "wasm32"))]
            Storage::Run(b, r) => b.slice(r.start..r.split),
        }
    }
    pub(crate) fn indices(&self) -> wgpu::BufferSlice<'_> {
        match &self.storage {
            Storage::Separate(_, i) => i.slice(..),
            #[cfg(not(target_arch = "wasm32"))]
            Storage::Run(b, r) => b.slice(r.split..r.end),
        }
    }
    pub(crate) fn sizes(&self) -> [usize; 2] {
        match &self.storage {
            Storage::Separate(v, i) => [v.size() as usize, i.size() as usize],
            #[cfg(not(target_arch = "wasm32"))]
            Storage::Run(_, r) => [(r.split - r.start) as usize, (r.end - r.split) as usize],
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

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::{GpuChunk, Result, Span, Storage};
    use crate::Renderer;
    use anyhow::{Context, ensure};
    use sop_world::{chunks::Chunk, streaming::Ticket};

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
            if r.end > limit {
                break;
            }
            bytes = r.end as usize;
            end += 1;
        }
        Ok((end, bytes))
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
                let b = crate::buffer_upload::create_filled(
                    &self.device,
                    "primary tile geometry",
                    bytes,
                    wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::INDEX,
                    |dst| {
                        let mut start = 0;
                        for data in run.iter().flat_map(streams) {
                            let end = start + data.len();
                            dst.slice(start..end).copy_from_slice(data);
                            start = end;
                        }
                        Ok(())
                    },
                )?;
                self.device_loss.check_owner(&self.lighting_owner)?;
                let page = self.pages.entry(ticket).or_default();
                let mut start = 0;
                for c in run {
                    let [v, i] = streams(c);
                    let r = span(start, v.len(), i.len())?;
                    page.chunks.push(GpuChunk {
                        storage: Storage::Run(b.clone(), r),
                        count: c.indices.len() as u32,
                        bounds: c.bounds,
                        double_sided: c.double_sided,
                        visibility: c.visibility,
                        written: c.bytes(),
                        material: c.material,
                        role: c.role,
                    });
                    start = r.end as usize;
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
    fn exact_bound_preserves_local_indices_and_signed_zero() {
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
        let chunks = [c(-0., false), c(0., true), c(3., false)];
        let n = chunks[0].bytes();
        assert_eq!(prefix(&chunks, n as u64 - 1).unwrap(), (0, 0));
        assert_eq!(prefix(&chunks, (2 * n - 1) as u64).unwrap(), (1, n));
        assert_eq!(prefix(&chunks, (2 * n) as u64).unwrap(), (2, 2 * n));
        let data = chunks
            .iter()
            .flat_map(streams)
            .flatten()
            .copied()
            .collect::<Vec<_>>();
        let mut offset = 0;
        for chunk in chunks {
            let [v, i] = streams(&chunk);
            let r = span(offset, v.len(), i.len()).unwrap();
            assert_eq!(&data[r.start as usize..r.split as usize], v);
            assert_eq!(&data[r.split as usize..r.end as usize], i);
            offset = r.end as usize;
        }
        assert_eq!(offset, data.len());
        assert_ne!(&data[..4], &data[n..n + 4]);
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
