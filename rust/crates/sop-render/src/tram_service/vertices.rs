//! GPU layout for all moving trams. The disk format stays at 60 bytes.
//! Normals use signed-normalized shorts (maximum component error 1/65534).
//! Keep positions, strokes, colours, controls and texture coordinates exact.
//! This pays for the close-range cab without a second pipeline or a larger
//! upload on either the native or portable pose path.
use super::{PreparedTrams, cab, saloon};
use bytemuck::{Pod, Zeroable};
use sop_world::models::tram_service::Vertex;

#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Packed {
    position: [f32; 3],
    normal: [i16; 4],
    colour: [f32; 3],
    opening: [f32; 3],
    glow: f32,
    uv: [f32; 2],
}
pub(super) const STRIDE: usize = size_of::<Packed>();
pub(super) const ATTR: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
    0=>Float32x3, 1=>Snorm16x4, 2=>Float32x3, 3=>Float32x3, 4=>Float32, 5=>Float32x2
];
const _: () = assert!(STRIDE == 56);
const BATCH: usize = 8192;
pub(super) const STAGING: usize = BATCH * STRIDE + cab::VERTICES * size_of::<Vertex>();

impl Packed {
    fn new(v: &Vertex) -> Self {
        let [x, y, z] = v.normal.map(|n| (n * 32767.).round() as i16);
        Self {
            position: v.position,
            normal: [x, y, z, 0],
            colour: v.colour,
            opening: v.opening,
            glow: v.glow,
            uv: v.uv,
        }
    }
}

/// Keep writes linear on write-combined mappings. Reuse one small batch
/// for the source, complete group markings and the local indexed draws.
pub(super) fn write(source: &PreparedTrams, mut copy: impl FnMut(usize, &[u8])) -> [(u32, u32); super::CAB_RANGES] {
    let mut batch = vec![Packed::zeroed(); BATCH];
    let mut pack = |offset: usize, vertices: &[Vertex], mark: Option<f32>| {
        for (i, chunk) in vertices.chunks(BATCH).enumerate() {
            let out = &mut batch[..chunk.len()];
            for (dst, src) in out.iter_mut().zip(chunk) {
                *dst = Packed::new(src);
                if let Some(value) = mark {
                    dst.uv[0] = value;
                }
            }
            copy(offset + i * BATCH * STRIDE, bytemuck::cast_slice(out));
        }
    };
    pack(0, &source.vertices, None);
    // Keep material ownership on all unstaffed cars.
    let removed = cab::replaced_parts(source).map(|r| (r, -777.));
    let moving = cab::collector_parts(source)
        .into_iter()
        .zip([-778., -779., -780.]);
    let surplus = saloon::surplus(source)
        .into_iter()
        .flatten()
        .map(|r| (r, -776.));
    for (range, mark) in removed.into_iter().chain(moving).chain(surplus) {
        pack(range.start * STRIDE, &source.vertices[range], Some(mark));
    }
    let body = source.vertices.len() * STRIDE;
    let mut desk = vec![Vertex::zeroed(); cab::VERTICES];
    let ranges = cab::fill(&mut desk);
    let (vertices, indices) = desk.split_at(cab::UNIQUE);
    pack(body, vertices, None);
    copy(
        body + cab::INDEX_OFFSET as usize,
        bytemuck::cast_slice(indices),
    );
    ranges
}

#[cfg(test)]
pub(super) fn check(source: &PreparedTrams) {
    let mut max_error = 0f32;
    let end = STRIDE * source.vertices.len() + cab::BYTES as usize;
    let mut extent = 0;
    let ranges = write(source, |offset, bytes| {
        assert!(offset <= extent && offset + bytes.len() <= end);
        extent = extent.max(offset + bytes.len());
        if offset >= STRIDE * source.vertices.len() {
            return;
        }
        let first = offset / STRIDE;
        let packed: &[Packed] = bytemuck::cast_slice(bytes);
        for (v, gpu) in source.vertices[first..].iter().zip(packed) {
            for (f, n) in v.normal.into_iter().zip(gpu.normal) {
                max_error = max_error.max((f - f32::from(n) / 32767.).abs());
            }
            assert_eq!(v.position, gpu.position);
            assert_eq!(v.opening, gpu.opening);
            assert_eq!(v.glow, gpu.glow);
            assert_eq!(v.colour, gpu.colour);
            if gpu.uv[0] > -776. {
                assert_eq!(v.uv, gpu.uv);
            }
        }
    });
    assert!(ranges.iter().all(|(_, len)| *len != 0));
    assert_eq!(end, extent);
    assert!(max_error < 0.0000154, "{max_error}");
    eprintln!(
        "tram packed normals, {} vertices, max component error {max_error:.8}",
        source.vertices.len()
    );
}
