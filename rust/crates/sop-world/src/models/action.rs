//! Source figures.ts loadKit/Anim.rows/write: prepare deformed frame tables once,
//! then send only four row indices and three blend weights for an actor. Blending
//! deformed normals/positions is deliberately not replaced by a TRS crossfade.
use super::{BonePalette, Model, Transform, Values};
use anyhow::{Context, Result, ensure};
use glam::{Mat3, Mat4, Vec3, Vec4};
use std::{
    hash::{Hash, Hasher},
    sync::Arc,
};
pub const FPS: f64 = 24.;
pub const MAX_ATLAS_BYTES: usize = 64 * 1024 * 1024;
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct BakedSample {
    /// Current row pair, then outgoing row pair.
    pub rows: [u32; 4],
    /// Current row lerp, outgoing row lerp, outgoing clip weight, enabled.
    pub mix: [f32; 4],
}
pub struct ActionSample<'a> {
    pub clip: &'a str,
    pub time: f64,
    pub from: Option<&'a str>,
    pub from_time: f64,
    pub weight: f64,
}
struct ClipRows {
    name: String,
    row: u32,
    frames: u32,
    looping: bool,
}
pub struct ActionAtlas {
    pub width: u32,
    pub rows: u32,
    pub positions: Vec<[f32; 4]>,
    pub normals: Vec<[f32; 4]>,
    clips: Vec<ClipRows>,
    owner: Arc<()>,
    geometry: u64,
}
impl ActionAtlas {
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + (self.positions.capacity() + self.normals.capacity()) * 16
            + self.clips.capacity() * std::mem::size_of::<ClipRows>()
            + self.clips.iter().map(|c| c.name.capacity()).sum::<usize>()
    }
    pub fn texture_bytes(&self) -> u64 {
        self.width as u64 * self.rows as u64 * 32
    }
    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }
    fn clip(&self, name: &str) -> Result<&ClipRows> {
        self.clips
            .iter()
            .find(|c| c.name == name)
            .with_context(|| format!("unknown baked action {name}"))
    }
    fn pair(&self, name: &str, time: f64) -> Result<([u32; 2], f32)> {
        let c = self.clip(name)?;
        let mut frame = time * FPS;
        ensure!(frame.is_finite(), "baked action time overflow");
        if c.looping {
            let count = c.frames as f64;
            frame = ((frame % count) + count) % count;
        } else {
            frame = frame.clamp(0., c.frames as f64);
        }
        let i = (frame.floor() as u32).min(c.frames);
        Ok((
            [c.row + i, c.row + (i + 1).min(c.frames)],
            (frame - i as f64) as f32,
        ))
    }
    pub fn sample_vertex(
        &self,
        sample: BakedSample,
        vertex: usize,
    ) -> Result<([f32; 3], [f32; 3])> {
        ensure!(
            vertex < self.width as usize
                && sample.mix[3] == 1.
                && sample.rows.iter().all(|r| *r < self.rows)
                && sample.mix.iter().all(|v| v.is_finite())
                && sample.mix[..3].iter().all(|v| (0.0..=1.).contains(v)),
            "invalid baked vertex sample"
        );
        let at = |table: &[[f32; 4]], row: u32| {
            Vec3::from_slice(&table[row as usize * self.width as usize + vertex][..3])
        };
        let blend = |table: &[[f32; 4]]| {
            let a = at(table, sample.rows[0]).lerp(at(table, sample.rows[1]), sample.mix[0]);
            let b = at(table, sample.rows[2]).lerp(at(table, sample.rows[3]), sample.mix[1]);
            a.lerp(b, sample.mix[2])
        };
        Ok((
            blend(&self.positions).to_array(),
            blend(&self.normals).normalize_or_zero().to_array(),
        ))
    }
}

fn loops(name: &str) -> bool {
    matches!(
        name,
        "idle"
            | "walk"
            | "jog"
            | "run"
            | "bike"
            | "moto"
            | "cuffedwalk"
            | "escort"
            | "cuff"
            | "pin"
            | "push"
            | "hold"
            | "attend"
            | "hose"
            | "hosewalk"
    )
}
fn geometry(model: &Model) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    model.vertices.len().hash(&mut h);
    model.indices.hash(&mut h);
    model.vertex_nodes.hash(&mut h);
    for v in &model.vertices {
        for value in v.position.iter().chain(&v.normal).chain(&v.weights) {
            value.to_bits().hash(&mut h);
        }
        v.joints.hash(&mut h);
    }
    h.finish()
}
fn sample_clip(
    model: &Model,
    index: usize,
    time: f64,
    locals: &mut [Transform],
    globals: &mut [Mat4],
    palette: &mut BonePalette,
) {
    locals.copy_from_slice(&model.rest);
    for channel in &model.clips[index].channels {
        let next = channel.times.partition_point(|v| *v as f64 <= time);
        let lower = next.saturating_sub(1);
        let upper = next.min(channel.times.len() - 1);
        let d = channel.times[upper] as f64 - channel.times[lower] as f64;
        let k = if channel.step || d <= 0. {
            0.
        } else {
            ((time - channel.times[lower] as f64) / d).clamp(0., 1.) as f32
        };
        let tr = &mut locals[channel.node];
        match &channel.values {
            Values::Translation(v) => tr.translation = v[lower].lerp(v[upper], k),
            Values::Scale(v) => tr.scale = v[lower].lerp(v[upper], k),
            Values::Rotation(v) => tr.rotation = v[lower].slerp(v[upper], k),
        }
    }
    for &i in &model.order {
        let local = locals[i].matrix();
        globals[i] = model.parents[i].map_or(local, |p| globals[p] * local);
    }
    for (i, &joint) in model.joints.iter().enumerate() {
        palette[i] = (globals[joint] * model.inverse[i]).to_cols_array_2d();
    }
}
impl Model {
    pub fn baked_actions(&self) -> Option<&ActionAtlas> {
        self.atlas.as_ref()
    }
    pub fn retained_atlas_bytes(&self) -> usize {
        self.atlas.as_ref().map_or(0, ActionAtlas::retained_bytes)
    }
    /// Explicit readiness preparation. Unsupported/malformed/over-budget banks
    /// fail; required clips are never silently dropped to fit a renderer.
    pub fn prepare_actions(&mut self) -> Result<()> {
        if self.atlas.is_some() {
            return self.validate_action_atlas(u32::MAX);
        }
        ensure!(
            !self.joints.is_empty() && !self.clips.is_empty() && self.clips.len() <= 256,
            "model has no bounded skinned action bank"
        );
        ensure!(
            self.vertices.len() == self.vertex_nodes.len()
                && self.vertex_nodes.iter().all(Option::is_some),
            "baked actions require one ordered skinned vertex stream"
        );
        ensure!(
            self.vertices.iter().all(|v| v
                .joints
                .iter()
                .zip(v.weights)
                .all(|(&j, w)| w == 0. || (j as usize) < self.joints.len())),
            "baked vertex joint outside skeleton"
        );
        let width = u32::try_from(self.vertices.len()).context("baked vertex width overflow")?;
        let mut rows = 0_u32;
        let mut clips = Vec::<ClipRows>::new();
        for clip in &self.clips {
            let frames = (clip.duration as f64 * FPS).round();
            ensure!(
                frames.is_finite()
                    && frames >= 1.
                    && frames <= u32::MAX as f64
                    && !clip.name.is_empty()
                    && !clips.iter().any(|c| c.name == clip.name),
                "invalid, duplicate or sub-frame baked clip"
            );
            let frames = frames as u32;
            let row = rows;
            rows = rows
                .checked_add(frames)
                .and_then(|n| n.checked_add(1))
                .context("baked row count overflow")?;
            clips.push(ClipRows {
                name: clip.name.clone(),
                row,
                frames,
                looping: loops(&clip.name),
            });
        }
        let count = (width as usize)
            .checked_mul(rows as usize)
            .context("baked atlas dimensions overflow")?;
        let bytes = count
            .checked_mul(32)
            .context("baked atlas byte count overflow")?;
        let metadata = std::mem::size_of::<ActionAtlas>()
            + clips.capacity() * std::mem::size_of::<ClipRows>()
            + clips.iter().map(|c| c.name.capacity()).sum::<usize>();
        ensure!(
            bytes
                .checked_add(metadata)
                .is_some_and(|n| n <= MAX_ATLAS_BYTES),
            "baked actions exceed 64 MiB atlas budget"
        );
        let mut atlas = ActionAtlas {
            width,
            rows,
            positions: vec![[0.; 4]; count],
            normals: vec![[0.; 4]; count],
            clips,
            owner: self.animation_identity.clone(),
            geometry: geometry(self),
        };
        let mut evaluator = self.evaluator();
        let mut bind_inverse = vec![Mat4::IDENTITY; self.rest.len()];
        let nodes = self
            .vertex_nodes
            .iter()
            .flatten()
            .copied()
            .collect::<std::collections::BTreeSet<_>>();
        for (index, c) in atlas.clips.iter().enumerate() {
            for frame in 0..=c.frames {
                let time = (frame as f64 / FPS).min(self.clips[index].duration as f64);
                sample_clip(
                    self,
                    index,
                    time,
                    &mut evaluator.idle,
                    &mut evaluator.globals,
                    &mut evaluator.palette,
                );
                ensure!(
                    evaluator
                        .palette
                        .iter()
                        .flatten()
                        .flatten()
                        .all(|v| v.is_finite()),
                    "nonfinite baked skeleton"
                );
                for &node in &nodes {
                    bind_inverse[node] = evaluator.globals[node].inverse();
                    ensure!(
                        bind_inverse[node].is_finite(),
                        "noninvertible baked mesh bind transform"
                    );
                }
                for (i, v) in self.vertices.iter().enumerate() {
                    let mut skin = Mat4::ZERO;
                    for (&joint, weight) in v.joints.iter().zip(v.weights) {
                        if weight != 0. {
                            skin += Mat4::from_cols_array_2d(&evaluator.palette[joint as usize])
                                * weight;
                        }
                    }
                    skin = bind_inverse[self.vertex_nodes[i].unwrap()] * skin;
                    let p = skin.project_point3(Vec3::from_array(v.position));
                    let linear = Mat3::from_mat4(skin);
                    let n = if linear.determinant() == 0. {
                        Vec3::ZERO
                    } else {
                        (linear.inverse().transpose() * Vec3::from_array(v.normal))
                            .normalize_or_zero()
                    };
                    ensure!(
                        p.is_finite() && n.is_finite(),
                        "nonfinite baked position/normal"
                    );
                    let out = (c.row + frame) as usize * width as usize + i;
                    atlas.positions[out] = Vec4::from((p, 1.)).to_array();
                    atlas.normals[out] = Vec4::from((n, 0.)).to_array();
                }
            }
        }
        self.atlas = Some(atlas);
        self.validate_action_atlas(u32::MAX)
    }
    pub fn validate_action_atlas(&self, max_dimension: u32) -> Result<()> {
        let atlas = self
            .atlas
            .as_ref()
            .context("required baked actions are not prepared")?;
        ensure!(
            Arc::ptr_eq(&self.animation_identity, &atlas.owner) && atlas.geometry == geometry(self),
            "baked model/vertex/index identity changed"
        );
        let count = (atlas.width as usize)
            .checked_mul(atlas.rows as usize)
            .context("baked atlas size overflow")?;
        ensure!(
            atlas.width > 0
                && atlas.rows > 0
                && atlas.width <= max_dimension
                && atlas.rows <= max_dimension
                && atlas.width as usize == self.vertices.len(),
            "baked atlas exceeds renderer texture dimensions"
        );
        ensure!(
            atlas.positions.len() == count
                && atlas.normals.len() == count
                && count.checked_mul(32).is_some_and(|b| b <= MAX_ATLAS_BYTES),
            "invalid baked atlas count/budget"
        );
        ensure!(
            self.indices.iter().all(|i| *i < atlas.width)
                && atlas
                    .clips
                    .iter()
                    .all(|c| c.frames > 0
                        && c.row.checked_add(c.frames).is_some_and(|r| r < atlas.rows)),
            "baked model indices/clip rows outside atlas"
        );
        ensure!(
            atlas
                .positions
                .iter()
                .flatten()
                .chain(atlas.normals.iter().flatten())
                .all(|v| v.is_finite()),
            "nonfinite baked atlas upload"
        );
        Ok(())
    }
    pub fn action_sample(&self, input: ActionSample<'_>) -> Result<BakedSample> {
        let atlas = self
            .atlas
            .as_ref()
            .context("required baked actions are not prepared")?;
        ensure!(
            Arc::ptr_eq(&self.animation_identity, &atlas.owner),
            "baked action model mismatch"
        );
        ensure!(
            input.time.is_finite()
                && input.from_time.is_finite()
                && input.weight.is_finite()
                && (0.0..=1.).contains(&input.weight),
            "invalid baked action input"
        );
        let (a, af) = atlas.pair(input.clip, input.time)?;
        let (b, bf) = if input.weight > 0. {
            atlas.pair(input.from.unwrap_or(input.clip), input.from_time)?
        } else {
            (a, af)
        };
        Ok(BakedSample {
            rows: [a[0], a[1], b[0], b[1]],
            mix: [af, bf, input.weight as f32, 1.],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn required_atlas_budget_is_rejected_before_allocating_frame_tables() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/figures.glb");
        let mut model = Model::decode(&std::fs::read(path).unwrap(), true).unwrap();
        model.clips[0].duration = 1_000_000.;
        assert!(
            model
                .prepare_actions()
                .unwrap_err()
                .to_string()
                .contains("64 MiB")
        );
        assert!(model.baked_actions().is_none());
        model.clips[0].duration = 0.;
        assert!(model.prepare_actions().is_err());
    }
}
