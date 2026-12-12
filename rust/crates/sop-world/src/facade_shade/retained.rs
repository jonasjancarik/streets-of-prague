//! Lossless cold projection storage. Uploads decode directly into their paid
//! mapped GPU buffers; renderer reset needs no World query or regenerated mesh.
use super::{Error, Limits, Meter, Prepared, Result};
use std::{mem::size_of, ops::Range};

const CHUNK: usize = 32 * 1024;
const STACK: usize = 64 * 1024;
pub const INDEX_PAGE: usize = 131072 / 3 * 3;

#[derive(Clone, Copy, Debug)]
pub struct ProjectionMetrics {
    pub source_triangles: usize,
    pub ground_triangles: usize,
    pub work: u64,
    pub preparation_bytes: usize,
    pub max_candidates: usize,
    pub subfaces: usize,
    pub source_area: f64,
    pub covered_area: f64,
    pub quantized_cells: usize,
    pub quantized_area: f64,
    pub collapsed_cells: usize,
    pub collapsed_area: f64,
    pub max_quantized_width: f64,
    pub max_quantized_ulp: f64,
    pub plane_crossings: usize,
    pub streamed_faces: usize,
    pub streamed_candidates: usize,
    pub max_streamed_candidates: usize,
    pub source_seam_cells: usize,
    pub source_seam_area: f64,
}
impl From<&Prepared> for ProjectionMetrics {
    fn from(p: &Prepared) -> Self {
        Self {
            source_triangles: p.source_triangles,
            ground_triangles: p.ground_triangles,
            work: p.work,
            preparation_bytes: p.preparation_bytes,
            max_candidates: p.max_candidates,
            subfaces: p.subfaces,
            source_area: p.source_area,
            covered_area: p.covered_area,
            quantized_cells: p.quantized_cells,
            quantized_area: p.quantized_area,
            collapsed_cells: p.collapsed_cells,
            collapsed_area: p.collapsed_area,
            max_quantized_width: p.max_quantized_width,
            max_quantized_ulp: p.max_quantized_ulp,
            plane_crossings: p.plane_crossings,
            streamed_faces: p.streamed_faces,
            streamed_candidates: p.streamed_candidates,
            max_streamed_candidates: p.max_streamed_candidates,
            source_seam_cells: p.source_seam_cells,
            source_seam_area: p.source_seam_area,
        }
    }
}

/// A private, checked encoding of every original position/alpha/index word.
/// Only used capacity is retained, plus at most one bounded tail chunk.
pub struct Retained {
    chunks: Vec<Vec<u8>>,
    length: usize,
    capacity: usize,
    vertex_count: usize,
    index_count: usize,
    vertex_end: usize,
    index_ends: [usize; 4],
    bounds: Option<[[f32; 3]; 2]>,
    pub metrics: ProjectionMetrics,
}
impl Retained {
    pub const INDEX_PAGE: usize = INDEX_PAGE;

    pub fn pack(
        prepared: Prepared,
        limits: Limits,
        external_bytes: usize,
        retained_limit: usize,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Self> {
        limits.validate()?;
        let vertices = prepared.vertices();
        let indices = prepared.indices();
        if vertices.len() > limits.output_vertices
            || indices.len() > limits.output_vertices.checked_mul(3).ok_or(Error::Limit)?
            || !indices.len().is_multiple_of(3)
            || retained_limit > limits.bytes
        {
            return Err(Error::Limit);
        }
        let base = STACK
            .checked_add(external_bytes)
            .and_then(|b| b.checked_add(prepared.retained_bytes()))
            .and_then(|b| b.checked_add(size_of::<Self>()))
            .ok_or(Error::Limit)?;
        let mut meter = Meter {
            limits,
            work: prepared.work,
            bytes: base,
            cancelled: &cancelled,
        };
        meter.tick(0)?;
        if base > limits.bytes {
            return Err(Error::Limit);
        }
        let result = (|| -> Result<Self> {
            let mut packed = Self {
                chunks: Vec::new(),
                length: 0,
                capacity: 0,
                vertex_count: vertices.len(),
                index_count: indices.len(),
                vertex_end: 0,
                index_ends: [0; 4],
                bounds: prepared.bounds(),
                metrics: ProjectionMetrics::from(&prepared),
            };
            // Fixed descriptor capacity; every actual chunk remains prepaid while
            // both original raw buffers are still owned by this same worker.
            let descriptors = retained_limit.div_ceil(CHUNK);
            meter.reserve(&mut packed.chunks, descriptors)?;
            let descriptor_bytes = packed.chunks.capacity() * size_of::<Vec<u8>>();
            let payload_limit = retained_limit
                .checked_sub(size_of::<Self>())
                .and_then(|b| b.checked_sub(descriptor_bytes))
                .ok_or(Error::Limit)?;
            let mut previous = [0; 4];
            for v in vertices {
                let words = [
                    v.position[0].to_bits(),
                    v.position[1].to_bits(),
                    v.position[2].to_bits(),
                    v.alpha.to_bits(),
                ];
                for k in 0..4 {
                    meter.tick(1)?;
                    packed.word(words[k] ^ previous[k], payload_limit, &mut meter)?;
                    previous[k] = words[k];
                }
            }
            packed.vertex_end = packed.length;
            for (page, input) in indices.chunks(INDEX_PAGE).enumerate() {
                let mut previous = 0i32;
                for &index in input {
                    meter.tick(1)?;
                    if index as usize >= vertices.len() {
                        return Err(Error::Invalid);
                    }
                    let delta = index as i32 - previous;
                    packed.word(
                        ((delta << 1) ^ (delta >> 31)) as u32,
                        payload_limit,
                        &mut meter,
                    )?;
                    previous = index as i32;
                }
                packed.index_ends[page] = packed.length;
            }
            meter.tick(0)?;
            packed.metrics.work = meter.work;
            packed.metrics.preparation_bytes = packed.metrics.preparation_bytes.max(meter.bytes);
            debug_assert!(packed.retained_bytes() <= retained_limit);
            Ok(packed)
        })();
        result.map_err(|error| {
            if error == Error::Limit {
                Error::ProjectionLimit {
                    stage: "lossless retained projection",
                    work: meter.work,
                    bytes: meter.bytes,
                    face: prepared.source_triangles,
                }
            } else {
                error
            }
        })
    }
    fn word(&mut self, mut word: u32, limit: usize, meter: &mut Meter<'_>) -> Result<()> {
        loop {
            // Each encoded byte is a bounded packing step and cancellation
            // point; no compression library performs hidden unmetered loops.
            meter.tick(1)?;
            if self.chunks.last().is_none_or(|c| c.len() == c.capacity()) {
                let available = limit.checked_sub(self.capacity).ok_or(Error::Limit)?;
                if available == 0 {
                    return Err(Error::Limit);
                }
                let mut chunk = Vec::new();
                let requested = available.min(CHUNK);
                meter.reserve(&mut chunk, requested)?;
                // Reader addresses fixed chunk boundaries. An allocator that
                // exposes a different capacity must refuse, never change them.
                if chunk.capacity() != requested {
                    return Err(Error::Allocation);
                }
                self.capacity += chunk.capacity();
                self.chunks.push(chunk);
            }
            let more = word >= 128;
            self.chunks
                .last_mut()
                .unwrap()
                .push((word as u8 & 127) | if more { 128 } else { 0 });
            self.length += 1;
            if !more {
                return Ok(());
            }
            word >>= 7;
        }
    }
    pub fn vertex_count(&self) -> usize {
        self.vertex_count
    }
    pub fn index_count(&self) -> usize {
        self.index_count
    }
    pub fn bounds(&self) -> Option<[[f32; 3]; 2]> {
        self.bounds
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.chunks.capacity() * size_of::<Vec<u8>>()
            + self.chunks.iter().map(|c| c.capacity()).sum::<usize>()
    }
    pub fn index_pages(&self) -> usize {
        self.index_count.div_ceil(INDEX_PAGE)
    }
    pub fn index_range(&self, page: usize) -> Result<Range<usize>> {
        if page >= self.index_pages() {
            return Err(Error::Invalid);
        }
        let start = page * INDEX_PAGE;
        Ok(start..self.index_count.min(start + INDEX_PAGE))
    }
    fn reader(&self, range: Range<usize>) -> Result<Reader<'_>> {
        if range.start > range.end || range.end > self.length {
            return Err(Error::Invalid);
        }
        Ok(Reader {
            data: self,
            next: range.start,
            end: range.end,
        })
    }
    pub fn vertex_words(&self, mut write: impl FnMut(usize, u32)) -> Result<()> {
        let mut input = self.reader(0..self.vertex_end)?;
        let mut previous = [0; 4];
        for i in 0..self.vertex_count * 4 {
            let k = i % 4;
            previous[k] ^= input.word()?;
            write(i, previous[k]);
        }
        input.finish()
    }
    pub fn index_words(&self, page: usize, mut write: impl FnMut(usize, u32)) -> Result<()> {
        let range = self.index_range(page)?;
        let start = if page == 0 {
            self.vertex_end
        } else {
            self.index_ends[page - 1]
        };
        let mut input = self.reader(start..self.index_ends[page])?;
        let mut previous = 0i32;
        for i in 0..range.len() {
            let value = input.word()?;
            let delta = (value >> 1) as i32 ^ -((value & 1) as i32);
            let index = previous.checked_add(delta).ok_or(Error::Invalid)?;
            if index < 0 || index as usize >= self.vertex_count {
                return Err(Error::Invalid);
            }
            write(i, index as u32);
            previous = index;
        }
        input.finish()
    }
    pub fn validate(&self) -> Result<()> {
        let cap = Limits::default().output_vertices;
        if self.vertex_count > cap
            || self.index_count > cap * 3
            || !self.index_count.is_multiple_of(3)
            || self.index_pages() > self.index_ends.len()
            || self
                .index_pages()
                .checked_sub(1)
                .map_or(self.vertex_end, |p| self.index_ends[p])
                != self.length
        {
            return Err(Error::Invalid);
        }
        self.vertex_words(|_, _| {})?;
        for page in 0..self.index_pages() {
            self.index_words(page, |_, _| {})?;
        }
        Ok(())
    }
    pub fn write_vertices(&self, target: &mut [u8]) -> Result<()> {
        if target.len() != self.vertex_count * 16 {
            return Err(Error::Invalid);
        }
        self.vertex_words(|i, word| target[i * 4..i * 4 + 4].copy_from_slice(&word.to_ne_bytes()))
    }
    pub fn write_index_page(&self, page: usize, target: &mut [u8]) -> Result<()> {
        if target.len() != self.index_range(page)?.len() * 4 {
            return Err(Error::Invalid);
        }
        self.index_words(page, |i, word| {
            target[i * 4..i * 4 + 4].copy_from_slice(&word.to_ne_bytes())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facade_shade::{Vertex, geometry::retention_fixture};
    fn pack(vertices: Vec<Vertex>, indices: Vec<u32>) -> Retained {
        Retained::pack(
            retention_fixture(vertices, indices),
            Limits::default(),
            0,
            1024 * 1024,
            &|| false,
        )
        .unwrap()
    }
    #[test]
    fn exact_word_stream_survives_repeat_upload_with_signed_zero_and_float_extremes() {
        let words = [
            [0x80000000, 1, 0x7f7fffff, 0x3eaaaaab],
            [0, 0x80800000, 0xff7fffff, 0x3f800000],
            [0x457a1234, 0x3f800001, 0xc57a2345, 0],
        ];
        let vertices = words
            .map(|w| Vertex {
                position: [
                    f32::from_bits(w[0]),
                    f32::from_bits(w[1]),
                    f32::from_bits(w[2]),
                ],
                alpha: f32::from_bits(w[3]),
            })
            .to_vec();
        let indices = vec![2u32, 0, 1, 1, 0, 2];
        let expected_v = bytemuck::cast_slice::<_, u8>(&vertices).to_vec();
        let expected_i = bytemuck::cast_slice::<_, u8>(&indices).to_vec();
        let retained = pack(vertices, indices);
        retained.validate().unwrap();
        assert!(retained.retained_bytes() <= 1024 * 1024);
        for _ in 0..2 {
            let mut v = vec![0; expected_v.len()];
            let mut i = vec![0; expected_i.len()];
            retained.write_vertices(&mut v).unwrap();
            retained.write_index_page(0, &mut i).unwrap();
            assert_eq!(v, expected_v);
            assert_eq!(i, expected_i);
        }
    }
    #[test]
    fn full_index_bound_keeps_every_word_across_chunks_and_four_gpu_pages() {
        let indices = (0..Limits::default().output_vertices * 3)
            .map(|i| (2 - i % 3) as u32)
            .collect::<Vec<_>>();
        let retained = pack(
            vec![
                Vertex {
                    position: [0.; 3],
                    alpha: 0.
                };
                3
            ],
            indices.clone(),
        );
        assert_eq!(retained.index_pages(), 4);
        retained.validate().unwrap();
        let mut next = 0;
        for page in 0..retained.index_pages() {
            let range = retained.index_range(page).unwrap();
            assert_eq!(range.start, next);
            assert!(range.len() <= INDEX_PAGE && range.len().is_multiple_of(3));
            let mut output = vec![0; range.len() * 4];
            retained.write_index_page(page, &mut output).unwrap();
            assert_eq!(
                output,
                bytemuck::cast_slice::<_, u8>(&indices[range.clone()])
            );
            next = range.end;
        }
        assert_eq!(next, indices.len());
    }
    #[test]
    fn packing_refuses_invalid_domain_real_capacity_work_cancellation_and_bad_streams() {
        let v = Vertex {
            position: [0.; 3],
            alpha: 0.,
        };
        assert!(matches!(
            Retained::pack(
                retention_fixture(vec![v], vec![0, 1, 0]),
                Limits::default(),
                0,
                1024 * 1024,
                &|| false
            ),
            Err(Error::Invalid)
        ));
        assert!(matches!(
            Retained::pack(
                retention_fixture(vec![v; 512], vec![0, 0, 0]),
                Limits::default(),
                0,
                1024,
                &|| false
            ),
            Err(Error::ProjectionLimit { .. })
        ));
        let limits = Limits {
            work: 37,
            ..Limits::default()
        };
        assert!(matches!(
            Retained::pack(
                retention_fixture(vec![v], vec![0; 3]),
                limits,
                0,
                1024 * 1024,
                &|| false
            ),
            Err(Error::ProjectionLimit { .. })
        ));
        let calls = std::cell::Cell::new(0);
        assert!(matches!(
            Retained::pack(
                retention_fixture(vec![v; 512], vec![0; 3]),
                Limits::default(),
                0,
                1024 * 1024,
                &|| {
                    calls.set(calls.get() + 1);
                    calls.get() > 50
                }
            ),
            Err(Error::Cancelled)
        ));
        let mut retained = pack(vec![v], vec![0; 3]);
        assert!(retained.write_vertices(&mut [0; 15]).is_err());
        assert!(retained.write_index_page(1, &mut [0; 12]).is_err());
        retained.chunks[0][0] = 0x80; // Force a malformed five-byte u32.
        for i in 1..5 {
            retained.chunks[0][i] = 0xff;
        }
        assert!(retained.validate().is_err());
    }
}
struct Reader<'a> {
    data: &'a Retained,
    next: usize,
    end: usize,
}
impl Reader<'_> {
    fn word(&mut self) -> Result<u32> {
        let mut value = 0u32;
        for shift in (0..35).step_by(7) {
            if self.next >= self.end {
                return Err(Error::Invalid);
            }
            let byte = *self
                .data
                .chunks
                .get(self.next / CHUNK)
                .and_then(|c| c.get(self.next % CHUNK))
                .ok_or(Error::Invalid)?;
            self.next += 1;
            if shift == 28 && byte > 15 {
                return Err(Error::Invalid);
            }
            value |= u32::from(byte & 127) << shift;
            if byte & 128 == 0 {
                return Ok(value);
            }
        }
        Err(Error::Invalid)
    }
    fn finish(self) -> Result<()> {
        if self.next == self.end {
            Ok(())
        } else {
            Err(Error::Invalid)
        }
    }
}
