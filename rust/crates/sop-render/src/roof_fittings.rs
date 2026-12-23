//! The shared shapes on Prague's roofs, near and far (assets/roof-fittings/build.py), and
//! the instances sop-world's roof_clutter::fittings sends for each tile. The shader is
//! native_roof_fittings.wgsl, with the roof's own materials.
use crate::native_stone::GpuStoneChunk;
use anyhow::{Result, ensure};
use sop_world::facade_route::StoneChunk;
use wgpu::util::DeviceExt;
mod table;
use table::{INDICES, RANGES, VERTICES};

const BANK: &[u8] = include_bytes!("../../../assets/roof-fittings.bin");
const STRIDE: usize = 24;
pub const BYTES: u64 = BANK.len() as u64;
const _: () = assert!(BANK.len() == (VERTICES * STRIDE + INDICES * 2).next_multiple_of(4));

/// Metres to where the plain shape takes over, and to where nothing is drawn over the
/// city model's own block, for chimneys, windows, dormers, dishes, walkways and guards,
/// gutters and aerials, then for flat roofs' coolers, air handlers, shafts, vents, hatches,
/// roof lights, solar modules, ducts and lift houses. The overhead view, some 60 m above the roofs, has the plain shapes.
const REACH: [[f32; 2]; RANGES.len()] =
    [[50., 600.], [50., 400.], [50., 600.], [45., 250.], [50., 300.], [45., 220.], [40., 260.], [40., 350.],
     [60., 500.], [60., 700.], [50., 400.], [45., 280.], [45., 350.], [50., 600.], [40., 600.], [50., 450.], [70., 900.]];

pub struct Shapes {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
}
impl Shapes {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let (vertices, indices) = BANK.split_at(VERTICES * STRIDE);
        let buffer = |label, contents, usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        Self {
            vertices: buffer("roof fitting shapes", vertices, wgpu::BufferUsages::VERTEX),
            indices: buffer("roof fitting indices", indices, wgpu::BufferUsages::INDEX),
        }
    }
    pub(crate) fn bind<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        pass.set_vertex_buffer(2, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
    }
}

/// An instance is one vertex and one attribute record of a facade chunk.
pub(crate) fn layouts() -> [Option<wgpu::VertexBufferLayout<'static>>; 3] {
    const A: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![0=>Float32x3,4=>Float32x3,3=>Float32x3,6=>Float32x2];
    const B: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![1=>Float32x4,2=>Float32x4,5=>Float32];
    const C: [wgpu::VertexAttribute; 4] =
        wgpu::vertex_attr_array![7=>Float16x4,8=>Float16x4,9=>Snorm8x4,10=>Uint8x4];
    let layout = |array_stride, step_mode, attributes| {
        Some(wgpu::VertexBufferLayout {
            array_stride,
            step_mode,
            attributes,
        })
    };
    [
        layout(44, wgpu::VertexStepMode::Instance, &A[..]),
        layout(36, wgpu::VertexStepMode::Instance, &B[..]),
        layout(STRIDE as u64, wgpu::VertexStepMode::Vertex, &C[..]),
    ]
}

/// The level of a shape for a group of places, from the nearest point of its bounds.
pub(crate) fn level(kind: u8, eye: [f32; 4], bounds: [[f32; 3]; 2]) -> Option<[u32; 2]> {
    let away = (0..3)
        .map(|i| (eye[i] - eye[i].clamp(bounds[0][i], bounds[1][i])).powi(2))
        .sum::<f32>()
        .sqrt();
    let [near, far] = *REACH.get(kind as usize)?;
    (away < far).then(|| RANGES[kind as usize][usize::from(away >= near)])
}

/// Returns the triangles drawn. `Shapes::bind` comes first.
pub(crate) fn draw<'a>(
    pass: &mut wgpu::RenderPass<'a>,
    chunk: &'a GpuStoneChunk,
    [first, count]: [u32; 2],
) -> u64 {
    pass.set_vertex_buffer(0, chunk.vertices.slice(..));
    pass.set_vertex_buffer(1, chunk.attributes.slice(..));
    let places = chunk.count / 3;
    pass.draw_indexed(first..first + count, 0, 0..places);
    u64::from(count / 3) * u64::from(places)
}

/// What a chunk of places must be before it is uploaded.
pub(crate) fn check(kind: u8, chunk: &StoneChunk) -> Result<()> {
    ensure!((kind as usize) < RANGES.len(), "unknown roof fitting");
    ensure!(
        chunk.indices.len() == chunk.vertices.len() * 3 && chunk.indices.iter().all(|i| *i == 0),
        "roof fitting places"
    );
    for (v, a) in chunk.vertices.iter().zip(&chunk.attributes) {
        let axis = v.normal.iter().map(|n| n * n).sum::<f32>();
        ensure!(
            (axis - 1.).abs() < 1e-3
                && v.position.iter().chain(&v.color).chain(&a.facade).all(|n| n.is_finite())
                && v.uv.iter().all(|n| (0.05..6.5).contains(n))
                && (0. ..=1.).contains(&a.detail[0])
                && (0. ..16_777_216.).contains(&a.detail[1])
                && a.detail[2] == f32::from(kind)
                && a.sky.is_finite(),
            "roof fitting instance"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_shape_stays_in_the_bank_and_the_far_one_is_lighter() {
        let indices: Vec<usize> = BANK[VERTICES * STRIDE..][..INDICES * 2]
            .chunks_exact(2)
            .map(|b| usize::from(u16::from_le_bytes([b[0], b[1]])))
            .collect();
        assert!(indices.iter().all(|i| *i < VERTICES));
        let mut next = 0;
        for [near, far] in RANGES {
            for [first, count] in [near, far] {
                assert!(first == next && count > 0 && count % 3 == 0);
                next = first + count;
            }
            assert!(far[1] < near[1]);
        }
        assert_eq!(next as usize, INDICES);
    }
    #[test]
    fn distance_picks_the_level() {
        let bounds = [[0., 0., 0.], [128., 30., 128.]];
        let at = |y| level(0, [64., y, 64., 1.], bounds);
        assert_eq!(at(20.), Some(RANGES[0][0]));
        assert_eq!(at(70.), Some(RANGES[0][0]));
        assert_eq!(at(300.), Some(RANGES[0][1]));
        assert_eq!(at(900.), None);
        assert_eq!(level(99, [0.; 4], bounds), None);
    }
}
