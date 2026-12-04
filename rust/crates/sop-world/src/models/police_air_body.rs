//! Authenticated original GLB body positions, promoted to f64 before any draw
//! bank conversion. Rotor/cockpit display triangles are never cooked here.
//! The Native Scene may build one shared convex hull under its actual staging
//! and shape invoice; this source descriptor itself belongs to the asset cache.
use super::{ModelIdentity, PreparedPoliceAir};
use anyhow::{Context, Result, ensure};
use std::mem::size_of;

pub const PREPARATION_BYTES: usize = 2 * 1024 * 1024;
const MAX_POINTS: usize = 8192;
pub struct BodySource {
    owner: ModelIdentity,
    points: Vec<[f64; 3]>,
    bounds: [[f64; 3]; 2],
}
impl BodySource {
    pub fn points(&self) -> &[[f64; 3]] {
        &self.points
    }
    pub fn bounds(&self) -> [[f64; 3]; 2] {
        self.bounds
    }
    pub fn owned_by(&self, source: &PreparedPoliceAir) -> bool {
        source.owns(&self.owner)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.points.capacity() * size_of::<[f64; 3]>()
    }
}
impl BodySource {
    /// The caller reserves PREPARATION_BYTES before decode and retains the
    /// returned descriptor's actual capacity charge while Scene borrows it.
    pub(super) fn prepare(owner: ModelIdentity, glb_digest: [u8; 32], glb: &[u8]) -> Result<Self> {
        ensure!(
            glb.len() <= 1024 * 1024 && crate::asset_hash::sha256(glb) == glb_digest,
            "same canonical aircraft body GLB"
        );
        let document = gltf::Gltf::from_slice(glb).context("actual aircraft body GLB")?;
        ensure!(
            document.buffers().count() == 1,
            "aircraft body embedded buffer"
        );
        let bin = document
            .blob
            .as_deref()
            .context("aircraft body binary buffer")?;
        let mut bodies = document.nodes().filter(|n| n.name() == Some("heli_body"));
        let node = bodies.next().context("actual heli_body node")?;
        ensure!(
            bodies.next().is_none() && node.children().next().is_none(),
            "one canonical aircraft body node"
        );
        let mesh = node.mesh().context("actual aircraft body mesh")?;
        let mut count = 0usize;
        for primitive in mesh.primitives() {
            ensure!(
                primitive.mode() == gltf::mesh::Mode::Triangles,
                "aircraft body triangle producer"
            );
            let p = primitive
                .get(&gltf::Semantic::Positions)
                .context("aircraft body positions")?;
            ensure!(
                p.data_type() == gltf::accessor::DataType::F32
                    && p.dimensions() == gltf::accessor::Dimensions::Vec3
                    && p.sparse().is_none()
                    && !p.normalized(),
                "canonical aircraft position accessor"
            );
            count = count
                .checked_add(p.count())
                .context("aircraft body point arithmetic")?;
        }
        ensure!(
            (4..=MAX_POINTS).contains(&count),
            "aircraft body source point bound"
        );
        let mut points = Vec::new();
        points.try_reserve_exact(count)?;
        ensure!(
            points.capacity() == count,
            "aircraft body source allocation"
        );
        let matrix =
            glam::DMat4::from_cols_array_2d(&node.transform().matrix().map(|c| c.map(f64::from)));
        let mut bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        for primitive in mesh.primitives() {
            let positions = primitive
                .reader(|buffer| (buffer.index() == 0).then_some(bin))
                .read_positions()
                .context("aircraft body position stream")?;
            for point in positions {
                let point = matrix
                    .transform_point3(glam::DVec3::from_array(point.map(f64::from)))
                    .to_array();
                ensure!(
                    point.into_iter().all(|v| v.is_finite() && v.abs() < 32.),
                    "finite canonical aircraft body"
                );
                for axis in 0..3 {
                    bounds[0][axis] = bounds[0][axis].min(point[axis]);
                    bounds[1][axis] = bounds[1][axis].max(point[axis]);
                }
                points.push(point);
            }
        }
        ensure!(
            points.len() == count && (0..3).all(|a| bounds[0][a] < bounds[1][a]),
            "complete actual aircraft body"
        );
        Ok(BodySource {
            owner,
            points,
            bounds,
        })
    }
}
