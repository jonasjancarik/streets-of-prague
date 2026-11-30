//! Actual source figures.ts PARTS, bound to the retained figure/VAT vertex order.
use super::{Model, ModelIdentity, Values, decoder};
use anyhow::{Context, Result, ensure};
pub const PARTS: [&str; 6] = ["Skin", "Shirt", "Sleeve", "Trousers", "Shoes", "Hair"];
pub struct PreparedFigureParts {
    parts: Vec<u32>,
    owner: ModelIdentity,
    pub source_sha256: [u8; 32],
}
fn same_model(a: &Model, b: &Model) -> bool {
    bytemuck::cast_slice::<_, u8>(&a.vertices) == bytemuck::cast_slice::<_, u8>(&b.vertices)
        && a.indices == b.indices
        && a.vertex_nodes == b.vertex_nodes
        && a.parents == b.parents
        && a.joints == b.joints
        && a.inverse == b.inverse
        && a.rest.len() == b.rest.len()
        && a.rest.iter().zip(&b.rest).all(|(a, b)| {
            a.translation == b.translation && a.rotation == b.rotation && a.scale == b.scale
        })
        && a.clips.len() == b.clips.len()
        && a.clips.iter().zip(&b.clips).all(|(a, b)| {
            a.name == b.name
                && a.duration == b.duration
                && a.channels.len() == b.channels.len()
                && a.channels.iter().zip(&b.channels).all(|(a, b)| {
                    a.node == b.node
                        && a.step == b.step
                        && a.times == b.times
                        && match (&a.values, &b.values) {
                            (Values::Translation(a), Values::Translation(b))
                            | (Values::Scale(a), Values::Scale(b)) => a == b,
                            (Values::Rotation(a), Values::Rotation(b)) => a == b,
                            _ => false,
                        }
                })
        })
}
impl PreparedFigureParts {
    pub fn prepare(model: &Model, figures_glb: &[u8]) -> Result<Self> {
        ensure!(
            figures_glb.len() <= 16 * 1024 * 1024,
            "figure part source byte budget"
        );
        ensure!(
            model.baked_actions().is_some() && model.vertices.len() <= 65536,
            "figure parts require complete bounded source VAT"
        );
        let reference = Model::decode(figures_glb, true)?;
        ensure!(
            same_model(model, &reference),
            "figure parts source model/vertex/index/rig/clip mismatch"
        );
        let source = decoder::load(figures_glb)?;
        let node = source
            .nodes()
            .find(|n| n.name() == Some("Figure"))
            .context("source Figure missing")?;
        ensure!(
            node.skin().is_some() && source.nodes().filter(|n| n.skin().is_some()).count() == 1,
            "source figure skin layout changed"
        );
        let mesh = node.mesh().context("source Figure mesh missing")?;
        let mut parts = Vec::with_capacity(model.vertices.len());
        for p in mesh.primitives() {
            let role = PARTS
                .iter()
                .position(|name| Some(*name) == p.material().name())
                .context("unknown source figure part role")?;
            let count = p
                .get(&gltf::Semantic::Positions)
                .context("source figure part positions")?
                .count();
            ensure!(
                parts
                    .len()
                    .checked_add(count)
                    .is_some_and(|n| n <= model.vertices.len()),
                "source figure part count"
            );
            parts.extend(std::iter::repeat_n(role as u32, count));
        }
        ensure!(
            parts.len() == model.vertices.len()
                && PARTS
                    .iter()
                    .enumerate()
                    .all(|(i, _)| parts.contains(&(i as u32))),
            "incomplete source figure parts"
        );
        Ok(Self {
            parts,
            owner: model.identity(),
            source_sha256: crate::asset_hash::sha256(figures_glb),
        })
    }
    pub fn parts(&self) -> &[u32] {
        &self.parts
    }
    pub fn owns(&self, model: &Model) -> bool {
        model.owns(&self.owner)
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.parts.capacity() * 4
    }
}
