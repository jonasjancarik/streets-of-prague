//! Source birds.ts outline and streetBirds.ts rigid, vertex-coloured GLB parts.
use super::umbrellas::Vertex;
use anyhow::{Context, Result, ensure};
use std::ops::Range;
pub const FILE: &str = "street-pigeon.glb";
pub const FILE_BYTES: usize = 85544;
const HASH: [u8; 32] = [
    0xc8, 0xf0, 0x21, 0x4b, 0xf0, 0xed, 0x98, 0xde, 0x46, 0x27, 0x7e, 0x08, 0x42, 0xc3, 0x6b, 0xd7,
    0xbe, 0x7d, 0xfc, 0xf8, 0x8d, 0x80, 0x4b, 0xc6, 0xc1, 0x7b, 0x35, 0x62, 0x0c, 0xa8, 0xdb, 0x01,
];
const NAMES: [&str; 5] = ["Perched", "Head", "Flying", "WingLeft", "WingRight"];
pub const COUNTS: [usize; 6] = [48, 2424, 1260, 2748, 468, 468];
pub const TOTAL: usize = 7416;
pub const VERTEX_BYTES: usize = TOTAL * size_of::<Vertex>();
pub struct Geometry {
    pub vertices: Vec<Vertex>,
    pub parts: [Range<u32>; 6],
}
fn polygon(out: &mut Vec<Vertex>, points: &[[f32; 3]]) {
    let a = points[0];
    for pair in points[1..].windows(2) {
        let (b, c) = (pair[0], pair[1]);
        let up = (b[1] - a[1]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[1] - a[1]) > 0.;
        for [x, z, shade] in if up { [a, b, c] } else { [a, c, b] } {
            out.push(Vertex {
                position: [x, 0., z],
                normal: [0., 1., 0.],
                colour: [shade; 3],
            });
        }
    }
}
pub fn decode(bytes: &[u8]) -> Result<Geometry> {
    ensure!(
        bytes.len() == FILE_BYTES && crate::asset_hash::sha256(bytes) == HASH,
        "unexpected Source pigeon asset"
    );
    let mut vertices = Vec::new();
    vertices.try_reserve_exact(TOTAL)?;
    polygon(
        &mut vertices,
        &[
            [0.2, 0., 0.8],
            [0.15, 0.035, 0.85],
            [0.06, 0.05, 1.],
            [-0.12, 0.04, 0.95],
            [-0.12, -0.04, 0.95],
            [0.06, -0.05, 1.],
            [0.15, -0.035, 0.85],
        ],
    );
    polygon(
        &mut vertices,
        &[
            [-0.1, 0.035, 0.9],
            [-0.27, 0.075, 0.5],
            [-0.29, 0., 0.45],
            [-0.27, -0.075, 0.5],
            [-0.1, -0.035, 0.9],
        ],
    );
    for s in [1., -1.] {
        polygon(
            &mut vertices,
            &[
                [0.09, s * 0.04, 1.],
                [0.12, s * 0.17, 0.95],
                [0.04, s * 0.3, 0.6],
                [-0.06, s * 0.34, 0.4],
                [-0.09, s * 0.2, 0.7],
                [-0.07, s * 0.04, 0.9],
            ],
        );
    }
    ensure!(vertices.len() == COUNTS[0], "bird silhouette topology");
    let mut parts = std::array::from_fn(|_| 0..0);
    parts[0] = 0..vertices.len() as u32;
    let glb = gltf::Gltf::from_slice(bytes)?;
    let blob = glb.blob.as_deref().context("missing pigeon buffer")?;
    for (i, name) in NAMES.into_iter().enumerate() {
        let mesh = glb
            .nodes()
            .find(|n| n.name() == Some(name))
            .and_then(|n| n.mesh())
            .context("pigeon part")?;
        let mut primitives = mesh.primitives();
        let p = primitives.next().context("pigeon triangles")?;
        ensure!(
            primitives.next().is_none() && p.mode() == gltf::mesh::Mode::Triangles,
            "pigeon part layout"
        );
        let reader = p.reader(|buf| (buf.index() == 0).then_some(blob));
        let positions = reader.read_positions().context("pigeon positions")?;
        let normals = reader.read_normals().context("pigeon normals")?;
        let colours = reader
            .read_colors(0)
            .context("pigeon colours")?
            .into_rgb_f32();
        let indices = reader.read_indices().context("pigeon indices")?.into_u32();
        ensure!(
            indices.len() == COUNTS[i + 1]
                && positions.len() <= 752
                && normals.len() == positions.len()
                && colours.len() == positions.len(),
            "pigeon vertex domain"
        );
        let source: Vec<_> = positions
            .zip(normals)
            .zip(colours)
            .map(|((position, normal), colour)| Vertex {
                position,
                normal,
                colour,
            })
            .collect();
        let first = vertices.len() as u32;
        for index in indices {
            let v = source
                .get(index as usize)
                .context("pigeon index outside part")?;
            ensure!(
                v.position
                    .into_iter()
                    .chain(v.normal)
                    .chain(v.colour)
                    .all(f32::is_finite),
                "nonfinite pigeon"
            );
            vertices.push(*v);
        }
        parts[i + 1] = first..vertices.len() as u32;
    }
    ensure!(
        vertices.len() == TOTAL && vertices.capacity() == TOTAL,
        "pigeon complete bounded geometry"
    );
    Ok(Geometry { vertices, parts })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_pigeon_all_parts_and_upward_outline() {
        let mut bytes = include_bytes!("../../../../../public/street-pigeon.glb").to_vec();
        let geo = decode(&bytes).unwrap();
        assert_eq!(geo.parts.map(|r| r.len()), COUNTS);
        for triangle in geo.vertices[..48].chunks_exact(3) {
            let p = |i: usize| glam::Vec3::from_array(triangle[i].position);
            assert!((p(1) - p(0)).cross(p(2) - p(0)).y > 0.);
        }
        bytes[100] ^= 1;
        assert!(decode(&bytes).is_err());
    }
}
