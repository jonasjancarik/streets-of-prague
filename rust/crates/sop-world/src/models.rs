//! The existing uncompressed cars.glb hatch and figures.glb foreground avatar.
//! Static geometry stays resident; only a compact skeleton palette changes per frame.
use anyhow::{Context, Result, ensure};
use glam::{Mat4, Quat, Vec3};
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ActorVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub joints: [u32; 4],
    pub weights: [f32; 4],
}
#[derive(Clone, Copy)]
struct Transform {
    translation: Vec3,
    rotation: Quat,
    scale: Vec3,
}
impl Transform {
    fn matrix(self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }
}
struct Channel {
    node: usize,
    times: Vec<f32>,
    values: Values,
    step: bool,
}
enum Values {
    Translation(Vec<Vec3>),
    Rotation(Vec<Quat>),
    Scale(Vec<Vec3>),
}
struct Clip {
    name: String,
    duration: f32,
    channels: Vec<Channel>,
}
pub struct Model {
    pub vertices: Vec<ActorVertex>,
    pub indices: Vec<u32>,
    rest: Vec<Transform>,
    parents: Vec<Option<usize>>,
    joints: Vec<usize>,
    inverse: Vec<Mat4>,
    clips: Vec<Clip>,
}
impl Model {
    pub fn decode(bytes: &[u8], avatar: bool) -> Result<Self> {
        ensure!(
            bytes.len() <= crate::MAX_ASSET_BYTES,
            "model exceeds byte budget"
        );
        let model = gltf::Gltf::from_slice(bytes).context("foreground GLB")?;
        ensure!(
            model
                .buffers()
                .all(|b| matches!(b.source(), gltf::buffer::Source::Bin)),
            "foreground models must embed their buffers"
        );
        let bin = model.blob.as_ref().context("GLB BIN chunk")?;
        let nodes: Vec<_> = model.nodes().collect();
        ensure!(nodes.len() <= 4096, "foreground node budget exceeded");
        let mut parents = vec![None; nodes.len()];
        for node in &nodes {
            for child in node.children() {
                ensure!(
                    parents[child.index()].is_none(),
                    "foreground node has multiple parents"
                );
                parents[child.index()] = Some(node.index());
            }
        }
        for i in 0..nodes.len() {
            let mut at = Some(i);
            let mut depth = 0;
            while let Some(i) = at {
                depth += 1;
                ensure!(depth <= nodes.len(), "cyclic foreground hierarchy");
                at = parents[i];
            }
        }
        let rest: Vec<_> = nodes
            .iter()
            .map(|node| {
                let (t, r, s) = node.transform().decomposed();
                Transform {
                    translation: t.into(),
                    rotation: Quat::from_array(r),
                    scale: s.into(),
                }
            })
            .collect();
        let world = global_matrices(&rest, &parents);
        let selected = |i: usize| {
            let mut node = Some(i);
            while let Some(i) = node {
                if nodes[i].name().is_some_and(|n| {
                    if avatar {
                        n == "Figure"
                    } else {
                        n == "hatch" || n == "hatch_street_trim"
                    }
                }) {
                    return true;
                }
                node = parents[i];
            }
            false
        };
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut joints = Vec::new();
        let mut inverse = Vec::new();
        for node in &nodes {
            if !selected(node.index()) {
                continue;
            }
            let Some(mesh) = node.mesh() else {
                continue;
            };
            if let Some(skin) = node.skin() {
                joints = skin.joints().map(|n| n.index()).collect();
                inverse = skin
                    .reader(|_| Some(bin.as_slice()))
                    .read_inverse_bind_matrices()
                    .context("skin inverse matrices")?
                    .map(|m| Mat4::from_cols_array_2d(&m))
                    .collect();
            }
            for p in mesh.primitives() {
                ensure!(
                    p.mode() == gltf::mesh::Mode::Triangles,
                    "foreground primitive must be triangles"
                );
                let reader = p.reader(|_| Some(bin.as_slice()));
                let position: Vec<_> = reader
                    .read_positions()
                    .context("model positions")?
                    .collect();
                let count = position.len();
                let normal: Vec<_> = reader
                    .read_normals()
                    .map(|r| r.collect())
                    .unwrap_or_else(|| vec![[0., 1., 0.]; count]);
                let joint: Vec<_> = reader
                    .read_joints(0)
                    .map(|r| r.into_u16().map(|j| j.map(u32::from)).collect())
                    .unwrap_or_else(|| vec![[0; 4]; count]);
                let weight: Vec<_> = reader
                    .read_weights(0)
                    .map(|r| r.into_f32().collect())
                    .unwrap_or_else(|| vec![[1., 0., 0., 0.]; count]);
                ensure!(
                    position.len() == normal.len() && count == joint.len() && count == weight.len(),
                    "attribute lengths disagree"
                );
                let color = p.material().pbr_metallic_roughness().base_color_factor();
                let base = vertices.len() as u32;
                for i in 0..count {
                    let (mut pos, mut n) = (Vec3::from(position[i]), Vec3::from(normal[i]));
                    if node.skin().is_none() {
                        pos = world[node.index()].transform_point3(pos);
                        n = world[node.index()].transform_vector3(n).normalize_or_zero();
                    }
                    ensure!(pos.is_finite() && n.is_finite(), "nonfinite actor vertex");
                    ensure!(
                        joint[i].iter().all(|&j| j < 64)
                            && weight[i].iter().all(|w| w.is_finite() && *w >= 0.),
                        "invalid skin attributes"
                    );
                    vertices.push(ActorVertex {
                        position: pos.to_array(),
                        normal: n.to_array(),
                        color: [color[0], color[1], color[2]],
                        joints: joint[i],
                        weights: weight[i],
                    });
                }
                let local: Vec<_> = reader
                    .read_indices()
                    .map(|r| r.into_u32().collect())
                    .unwrap_or_else(|| (0..count as u32).collect());
                ensure!(
                    local.iter().all(|i| *i < count as u32),
                    "actor index out of bounds"
                );
                ensure!(local.len().is_multiple_of(3), "incomplete actor triangle");
                indices.extend(local.into_iter().map(|i| base + i));
            }
        }
        ensure!(
            !vertices.is_empty() && !indices.is_empty(),
            "foreground mesh missing"
        );
        ensure!(joints.len() <= 64, "too many foreground joints");
        let mut clips = Vec::new();
        if avatar {
            for anim in model
                .animations()
                .filter(|a| matches!(a.name(), Some("idle" | "walk")))
            {
                let mut channels = Vec::new();
                let mut duration = 0_f32;
                for channel in anim.channels() {
                    let reader = channel.reader(|_| Some(bin.as_slice()));
                    let times: Vec<_> = reader.read_inputs().context("animation times")?.collect();
                    ensure!(!times.is_empty(), "empty animation");
                    ensure!(
                        times.iter().all(|t| t.is_finite() && *t >= 0.)
                            && times.windows(2).all(|t| t[1] > t[0]),
                        "invalid animation times"
                    );
                    duration = duration.max(*times.last().unwrap());
                    let output = reader.read_outputs().context("animation values")?;
                    let values = match output {
                        gltf::animation::util::ReadOutputs::Translations(v) => {
                            Values::Translation(v.map(Vec3::from).collect())
                        }
                        gltf::animation::util::ReadOutputs::Scales(v) => {
                            Values::Scale(v.map(Vec3::from).collect())
                        }
                        gltf::animation::util::ReadOutputs::Rotations(v) => {
                            Values::Rotation(v.into_f32().map(Quat::from_array).collect())
                        }
                        _ => continue,
                    };
                    let count = match &values {
                        Values::Translation(v) | Values::Scale(v) => v.len(),
                        Values::Rotation(v) => v.len(),
                    };
                    ensure!(
                        count == times.len(),
                        "animation output count disagrees with key times"
                    );
                    ensure!(
                        channel.sampler().interpolation()
                            != gltf::animation::Interpolation::CubicSpline,
                        "cubic animation not in MVP assets"
                    );
                    channels.push(Channel {
                        node: channel.target().node().index(),
                        times,
                        values,
                        step: channel.sampler().interpolation()
                            == gltf::animation::Interpolation::Step,
                    });
                }
                clips.push(Clip {
                    name: anim.name().unwrap_or("").into(),
                    duration,
                    channels,
                });
            }
        }
        Ok(Self {
            vertices,
            indices,
            rest,
            parents,
            joints,
            inverse,
            clips,
        })
    }
    pub fn bones(&self, idle_time: f64, walk_phase: f64, blend: f32) -> [[[f32; 4]; 4]; 64] {
        let mut output = [Mat4::IDENTITY.to_cols_array_2d(); 64];
        if self.joints.is_empty() {
            return output;
        }
        let mut idle = self.rest.clone();
        let mut walk = self.rest.clone();
        for clip in &self.clips {
            let locals = if clip.name == "walk" {
                &mut walk
            } else {
                &mut idle
            };
            let t = if clip.name == "walk" {
                walk_phase as f32 * clip.duration
            } else {
                idle_time as f32
            };
            let t = t.rem_euclid(clip.duration.max(0.001));
            for channel in &clip.channels {
                let upper = channel
                    .times
                    .partition_point(|v| *v <= t)
                    .min(channel.times.len() - 1);
                let lower = upper.saturating_sub(1);
                let d = channel.times[upper] - channel.times[lower];
                let k = if channel.step || d <= 0. {
                    0.
                } else {
                    ((t - channel.times[lower]) / d).clamp(0., 1.)
                };
                let tr = &mut locals[channel.node];
                match &channel.values {
                    Values::Translation(v) => tr.translation = v[lower].lerp(v[upper], k),
                    Values::Scale(v) => tr.scale = v[lower].lerp(v[upper], k),
                    Values::Rotation(v) => tr.rotation = v[lower].slerp(v[upper], k),
                }
            }
        }
        let locals: Vec<_> = idle
            .iter()
            .zip(&walk)
            .map(|(a, b)| Transform {
                translation: a.translation.lerp(b.translation, blend),
                rotation: a.rotation.slerp(b.rotation, blend),
                scale: a.scale.lerp(b.scale, blend),
            })
            .collect();
        let globals = global_matrices(&locals, &self.parents);
        for (i, &joint) in self.joints.iter().enumerate() {
            output[i] = (globals[joint] * self.inverse[i]).to_cols_array_2d();
        }
        output
    }
}
fn global_matrices(locals: &[Transform], parents: &[Option<usize>]) -> Vec<Mat4> {
    fn at(
        i: usize,
        locals: &[Transform],
        parents: &[Option<usize>],
        cache: &mut [Option<Mat4>],
    ) -> Mat4 {
        if let Some(m) = cache[i] {
            return m;
        }
        let local = locals[i].matrix();
        let m = if let Some(p) = parents[i] {
            at(p, locals, parents, cache) * local
        } else {
            local
        };
        cache[i] = Some(m);
        m
    }
    let mut cache = vec![None; locals.len()];
    (0..locals.len())
        .map(|i| at(i, locals, parents, &mut cache))
        .collect()
}
