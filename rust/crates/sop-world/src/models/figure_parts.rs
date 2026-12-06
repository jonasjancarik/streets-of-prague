//! Actual source figures.ts PARTS, bound to the retained figure/VAT vertex order.
use super::{Model, ModelIdentity, Values, decoder};
use anyhow::{Context, Result, ensure};
pub const PARTS: [&str; 6] = ["Skin", "Shirt", "Sleeve", "Trousers", "Shoes", "Hair"];
/// figures.ts standIn: raw FigureKit bounds, six vertices and eight faces.
/// Skinned Model vertices retain the same untransformed authored coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowShape {
    pub positions: [[f32; 3]; 6],
    pub indices: [u16; 24],
}
const _: () = assert!(std::mem::size_of::<ShadowShape>() == 120);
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
    pub fn shadow_shape(&self, model: &Model) -> Result<ShadowShape> {
        ensure!(self.owns(model), "figure shadow shape/model owner mismatch");
        let mut low = [f64::INFINITY; 3];
        let mut high = [f64::NEG_INFINITY; 3];
        for vertex in &model.vertices {
            for ((low,high),&v) in low.iter_mut().zip(high.iter_mut()).zip(vertex.position.iter()) {
                let v = f64::from(v);
                ensure!(v.is_finite(), "nonfinite source figure shadow bounds");
                *low = low.min(v);
                *high = high.max(v);
            }
        }
        let size: [f64; 3] = std::array::from_fn(|i| high[i] - low[i]);
        ensure!(size.into_iter().all(|v| v.is_finite() && v > 0.), "source figure shadow bounds");
        let mid: [f64; 3] = std::array::from_fn(|i| (low[i] + high[i]) * 0.5);
        let up = if size[1] >= size[2] { 1 } else { 2 };
        let deep = if up == 1 { 2 } else { 1 };
        // Source computes in JS f64, then writes the Float32 geometry once.
        let at = |across: f64, height: f64, back: f64| {
            let mut p = [0.; 3];
            p[0] = mid[0] + across * size[0] * 0.5;
            p[up] = low[up] + height * size[up];
            p[deep] = mid[deep] + back * size[deep] * 0.5;
            p.map(|v| v as f32)
        };
        let positions = [at(0., 0., 0.), at(0., 1., 0.), at(-0.55, 0.78, 0.),
            at(0., 0.78, 0.7), at(0.55, 0.78, 0.), at(0., 0.78, -0.7)];
        let mut indices = [0; 24];
        for i in 0..4u16 {
            indices[usize::from(i) * 6..usize::from(i) * 6 + 6]
                .copy_from_slice(&[0, 2 + i, 2 + (i + 1) % 4, 1, 2 + (i + 1) % 4, 2 + i]);
        }
        Ok(ShadowShape { positions, indices })
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.parts.capacity() * 4
    }
}
