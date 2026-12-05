//! Exact three.js r187 CylinderGeometry/PlaneGeometry constructor order used by
//! Source LightFx. Pure cold geometry, dropped after acknowledged upload.
use anyhow::{Result, ensure};
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}
pub(super) struct Geometry {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub ranges: [std::ops::Range<u32>; 3],
}
pub const GEOMETRY_BYTES: usize = 9784;
impl Geometry {
    pub fn new() -> Result<Self> {
        let mut out = Self {
            vertices: Vec::new(),
            indices: Vec::new(),
            ranges: std::array::from_fn(|_| 0..0),
        };
        out.vertices.try_reserve_exact(242)?;
        out.indices.try_reserve_exact(510)?;
        for (kind, n, closed) in [(0, 20, false), (1, 32, true)] {
            let first = out.indices.len() as u32;
            let base = out.vertices.len() as u32;
            for y in 0..=1 {
                let v = f64::from(y);
                let radius = 1. - v * 0.9;
                for x in 0..=n {
                    let u = f64::from(x) / f64::from(n);
                    let a = u * std::f64::consts::TAU;
                    let (s, c) = (a.sin(), a.cos());
                    let d = (1f64 + 0.9 * 0.9).sqrt();
                    out.vertices.push(Vertex {
                        position: [(1. - v) as f32, (-radius * s) as f32, (radius * c) as f32],
                        normal: [(-0.9 / d) as f32, (-s / d) as f32, (c / d) as f32],
                        uv: [u as f32, (1. - v) as f32],
                    });
                }
            }
            for x in 0..n {
                let a = base + x;
                let b = base + (n + 1) + x;
                let c = b + 1;
                let d = a + 1;
                out.indices.extend_from_slice(&[a, b, d, b, c, d]);
            }
            if closed {
                for top in [true, false] {
                    let sign = if top { 1. } else { -1. };
                    let radius = if top { 1. } else { 0.1 };
                    let centre = out.vertices.len() as u32;
                    for _ in 0..n {
                        out.vertices.push(Vertex {
                            position: [if top { 1. } else { 0. }, 0., 0.],
                            normal: [sign, 0., 0.],
                            uv: [0.5, 0.5],
                        });
                    }
                    let ring = out.vertices.len() as u32;
                    for x in 0..=n {
                        let a = f64::from(x) / f64::from(n) * std::f64::consts::TAU;
                        let (s, c) = (a.sin(), a.cos());
                        out.vertices.push(Vertex {
                            position: [
                                if top { 1. } else { 0. },
                                (-radius * s) as f32,
                                (radius * c) as f32,
                            ],
                            normal: [sign, 0., 0.],
                            uv: [
                                (c * 0.5 + 0.5) as f32,
                                (s * f64::from(sign) * 0.5 + 0.5) as f32,
                            ],
                        });
                    }
                    for x in 0..n {
                        let i = ring + x;
                        let c = centre + x;
                        if top {
                            out.indices.extend_from_slice(&[i, i + 1, c]);
                        } else {
                            out.indices.extend_from_slice(&[i + 1, i, c]);
                        }
                    }
                }
            }
            out.ranges[kind] = first..out.indices.len() as u32;
        }
        let first = out.indices.len() as u32;
        let base = out.vertices.len() as u32;
        for (y, z) in [-1., 1.].into_iter().enumerate() {
            for (x, p) in [-1., 1.].into_iter().enumerate() {
                out.vertices.push(Vertex {
                    position: [p, 0., z],
                    normal: [0., 1., 0.],
                    uv: [x as f32, 1. - y as f32],
                });
            }
        }
        out.indices
            .extend_from_slice(&[base, base + 2, base + 1, base + 2, base + 3, base + 1]);
        out.ranges[2] = first..out.indices.len() as u32;
        ensure!(
            out.vertices.len() == 242
                && out.indices.len() == 510
                && out.vertices.capacity() == 242
                && out.indices.capacity() == 510
                && out.vertices.len() * 32 + out.indices.len() * 4 == GEOMETRY_BYTES,
            "Source LightFx constructor counts/bytes"
        );
        Ok(out)
    }
}
