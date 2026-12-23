//! The existing uncompressed cars.glb hatch and figures.glb foreground avatar.
//! Static geometry stays resident; only a compact skeleton palette changes per frame.
pub mod boats;
// Deployed beta-1fc762a18d6a. Keep all earlier bank and index pairs intact.
const DEC19_INDEX: [u8;32] = crate::asset_hash::digest(b"0e376a0c2d5b423c4cfd1daa77f8d04eebf9453732e680e4ddde3eda83d445d6");
// The December 23 rebuild. Its river.json is the beta's byte for byte, seasonal ferries included.
const DEC23_INDEX: [u8;32] = crate::asset_hash::digest(b"5ff7fae27f584b4db2baf02e28e9c4b3002436625b2440937950666ee9f15be2");
const DEC19_RIVER: [u8;32] = crate::asset_hash::digest(b"6f16aa5b4bf3c8db4db4978696334ca41963340b35abc6674647640df0135a18");
const BETA_INDEX: [u8;32] = crate::asset_hash::digest(b"7d60dff161b39a136dba0c2b55658bc5074439a69efb1267304ac9752829baa6");
use anyhow::{Context, Result, ensure};
use glam::{Mat4, Quat, Vec3};
use std::sync::Arc;
mod action;
mod appearance;
pub mod mapped_fences;
pub mod avatar;
pub mod cycles;
mod decoder;
#[cfg(target_arch="wasm32")]
pub mod meshopt_browser;
pub mod figure_parts;
pub mod formed_coupe;
pub mod formed_sedan;
pub mod furniture_bins;
pub mod furniture_benches;
pub mod furniture_solids;
pub mod fire_service;
pub mod facade_shop_signs;
pub mod ground_asphalt;
pub mod pavement_stones;
mod hatch;
mod hatch_cabin;
mod hatch_geometry;
pub(crate) mod station_stairwells;
mod hatch_wheels;
pub mod near_traffic;
pub mod police;
pub mod police_air;
pub mod metro_markers;
pub mod metro_ride;
pub mod signal_heads;
pub mod street_lamps;
pub mod standing_trees;
pub mod stop_signs;
pub mod road_signs;
pub mod stop_bank;
pub mod funicular;
pub mod ferry_service;
pub mod traffic;
pub mod headlights;
pub mod landmarks;
pub mod charles_arches;
pub mod traffic_drivers;
pub use hatch::{HatchDraw, HatchFittings, HatchSurface, HatchVertex, PreparedHatch};
mod parachute;
pub use action::{ActionAtlas, ActionSample, BakedSample};
pub use appearance::fallback_hatch_paint;
pub use parachute::Parachute;

pub type BonePalette = [[[f32; 4]; 4]; 64];
/// Opaque immutable asset ownership, distinct from gameplay actor identity.
#[derive(Clone)]
pub struct ModelIdentity(Arc<()>);
impl ModelIdentity {
    /// Opaque immutable owner equality; no actor identity or GPU lifetime implied.
    pub fn same_asset(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
/// One foreground instance's reusable evaluation storage. Construct at asset
/// readiness; share the resulting palette across all passes of that instance.
pub struct PoseEvaluator {
    identity: Arc<()>,
    idle: Vec<Transform>,
    walk: Vec<Transform>,
    globals: Vec<Mat4>,
    palette: BonePalette,
}
impl PoseEvaluator {
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + (self.idle.capacity() + self.walk.capacity()) * std::mem::size_of::<Transform>()
            + self.globals.capacity() * std::mem::size_of::<Mat4>()
    }
}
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
    order: Vec<usize>,
    joints: Vec<usize>,
    inverse: Vec<Mat4>,
    clips: Vec<Clip>,
    animation_identity: Arc<()>,
    vertex_nodes: Vec<Option<usize>>,
    atlas: Option<ActionAtlas>,
    door_pivots: Option<[Vec3; 4]>,
}
impl Model {
    /// Retained foreground allocations; action atlas inline storage is already
    /// contained in Self, while its owned vectors/strings are charged once.
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.vertices.capacity()*std::mem::size_of::<ActorVertex>()
            + self.indices.capacity()*4
            + self.rest.capacity()*std::mem::size_of::<Transform>()
            + (self.parents.capacity()+self.vertex_nodes.capacity())*std::mem::size_of::<Option<usize>>()
            + (self.order.capacity()+self.joints.capacity())*std::mem::size_of::<usize>()
            + self.inverse.capacity()*std::mem::size_of::<Mat4>()
            + self.clips.capacity()*std::mem::size_of::<Clip>()
            + self.clips.iter().map(|c|c.name.capacity()+c.channels.capacity()*std::mem::size_of::<Channel>()+c.channels.iter().map(|v|v.times.capacity()*4+match &v.values {Values::Translation(v)|Values::Scale(v)=>v.capacity()*std::mem::size_of::<Vec3>(),Values::Rotation(v)=>v.capacity()*std::mem::size_of::<Quat>()}).sum::<usize>()).sum::<usize>()
            + self.atlas.as_ref().map_or(0,|a|a.retained_bytes()-std::mem::size_of::<ActionAtlas>())
            + 2*std::mem::size_of::<usize>()
    }
    pub fn identity(&self) -> ModelIdentity {
        ModelIdentity(self.animation_identity.clone())
    }
    pub fn owns(&self, identity: &ModelIdentity) -> bool {
        Arc::ptr_eq(&self.animation_identity, &identity.0)
    }
    pub fn decode(bytes: &[u8], avatar: bool) -> Result<Self> {
        ensure!(
            bytes.len() <= crate::MAX_ASSET_BYTES,
            "model exceeds byte budget"
        );
        let model = decoder::load(bytes)?;
        ensure!(
            model
                .buffers()
                .all(|b| matches!(b.source(), gltf::buffer::Source::Bin)),
            "foreground models must embed their buffers"
        );
        let bin = model.bin();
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
        let order = hierarchy_order(&parents);
        let world = global_matrices(&rest, &parents, &order);
        // Source bodyGeometry tags each rigid door by its authored hinge in XZ.
        // Slot zero remains the static body; slots 1..4 carry the four doors.
        let door_pivots = if avatar {
            None
        } else {
            let mut pivots = [Vec3::ZERO; 4];
            for (i, pivot) in pivots.iter_mut().enumerate() {
                let name = format!("hatch_door{}", i + 1);
                let node = nodes
                    .iter()
                    .find(|n| n.name() == Some(name.as_str()))
                    .context("hatch door hinge missing")?;
                let at = world[node.index()].transform_point3(Vec3::ZERO);
                ensure!(at.is_finite(), "nonfinite door hinge");
                *pivot = Vec3::new(at.x, 0., at.z);
            }
            Some(pivots)
        };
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
        // A single accessor can be instanced by many nodes: bound expanded
        // retained geometry before allocating any actor vertex/index arrays.
        let mut geometry_bytes = 0_usize;
        for node in nodes.iter().filter(|n| selected(n.index())) {
            if let Some(mesh) = node.mesh() {
                for p in mesh.primitives() {
                    let count = p
                        .get(&gltf::Semantic::Positions)
                        .context("model positions")?
                        .count();
                    let index_count = p.indices().map_or(count, |a| a.count());
                    geometry_bytes = count
                        .checked_mul(std::mem::size_of::<ActorVertex>())
                        .and_then(|v| index_count.checked_mul(4).and_then(|i| v.checked_add(i)))
                        .and_then(|n| geometry_bytes.checked_add(n))
                        .context("actor geometry size overflow")?;
                    ensure!(
                        geometry_bytes <= crate::MAX_ASSET_BYTES,
                        "expanded actor geometry exceeds budget"
                    );
                }
            }
        }
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut joints = Vec::new();
        let mut inverse = Vec::new();
        let mut vertex_nodes = Vec::new();
        for node in &nodes {
            if !selected(node.index()) {
                continue;
            }
            let Some(mesh) = node.mesh() else {
                continue;
            };
            if let Some(skin) = node.skin() {
                let next_joints: Vec<_> = skin.joints().map(|n| n.index()).collect();
                let next_inverse: Vec<_> = skin
                    .reader(|_| Some(bin))
                    .read_inverse_bind_matrices()
                    .context("skin inverse matrices")?
                    .map(|m| Mat4::from_cols_array_2d(&m))
                    .collect();
                ensure!(
                    joints.is_empty() || (joints == next_joints && inverse == next_inverse),
                    "foreground model needs separate skin palettes"
                );
                joints = next_joints;
                inverse = next_inverse;
            }
            for p in mesh.primitives() {
                // closeCar omits the old body-mounted mirrors: the authored
                // DoorMirror primitives below the front-door nodes replace them.
                if !avatar
                    && p.material()
                        .name()
                        .is_some_and(|n| n.starts_with("SimpleMirror"))
                {
                    continue;
                }
                ensure!(
                    p.mode() == gltf::mesh::Mode::Triangles,
                    "foreground primitive must be triangles"
                );
                let reader = p.reader(|_| Some(bin));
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
                    let mut rigid_joint = 0;
                    if !avatar && node.skin().is_none() {
                        let mut at = Some(node.index());
                        while let Some(i) = at {
                            if let Some(n) = nodes[i]
                                .name()
                                .and_then(|n| n.strip_prefix("hatch_door"))
                                .and_then(|n| n.parse::<u32>().ok())
                                .filter(|n| (1..=4).contains(n))
                            {
                                rigid_joint = n;
                                break;
                            }
                            at = parents[i];
                        }
                    }
                    vertices.push(ActorVertex {
                        position: pos.to_array(),
                        normal: n.to_array(),
                        color: [color[0], color[1], color[2]],
                        joints: if rigid_joint > 0 {
                            [rigid_joint, 0, 0, 0]
                        } else {
                            joint[i]
                        },
                        weights: weight[i],
                    });
                    if avatar {
                        vertex_nodes.push(node.skin().is_some().then_some(node.index()));
                    }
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
        ensure!(
            joints.len() == inverse.len(),
            "skin joint/inverse counts disagree"
        );
        let mut clips = Vec::new();
        if avatar {
            for anim in model.animations() {
                let mut channels = Vec::new();
                let mut duration = 0_f32;
                for channel in anim.channels() {
                    let reader = channel.reader(|_| Some(bin));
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
                        _ => anyhow::bail!("unsupported foreground morph animation"),
                    };
                    let count = match &values {
                        Values::Translation(v) | Values::Scale(v) => v.len(),
                        Values::Rotation(v) => v.len(),
                    };
                    ensure!(
                        match &values {
                            Values::Translation(v) | Values::Scale(v) =>
                                v.iter().all(|v| v.is_finite()),
                            Values::Rotation(v) => v
                                .iter()
                                .all(|q| q.is_finite() && (q.length_squared() - 1.).abs() < 1e-3),
                        },
                        "invalid animation values"
                    );
                    ensure!(
                        count == times.len(),
                        "animation output count disagrees with key times"
                    );
                    ensure!(
                        channel.sampler().interpolation()
                            != gltf::animation::Interpolation::CubicSpline,
                        "unsupported cubic animation channel"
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
            order,
            joints,
            inverse,
            clips,
            animation_identity: Arc::new(()),
            vertex_nodes,
            atlas: None,
            door_pivots,
        })
    }
    pub fn evaluator(&self) -> PoseEvaluator {
        let animated = !self.joints.is_empty();
        PoseEvaluator {
            identity: self.animation_identity.clone(),
            idle: if animated {
                self.rest.clone()
            } else {
                Vec::new()
            },
            walk: if animated {
                self.rest.clone()
            } else {
                Vec::new()
            },
            globals: if animated {
                vec![Mat4::IDENTITY; self.rest.len()]
            } else {
                Vec::new()
            },
            palette: [Mat4::IDENTITY.to_cols_array_2d(); 64],
        }
    }
    /// No allocation on the valid path. Reset local poses each sample, so time
    /// jumps, reverse/reordered inspection and transitions cannot retain old keys.
    pub fn evaluate<'a>(
        &self,
        evaluator: &'a mut PoseEvaluator,
        idle_time: f64,
        walk_phase: f64,
        blend: f32,
    ) -> Result<&'a BonePalette> {
        ensure!(
            Arc::ptr_eq(&self.animation_identity, &evaluator.identity),
            "pose evaluator belongs to another model"
        );
        ensure!(
            idle_time.is_finite()
                && walk_phase.is_finite()
                && blend.is_finite()
                && (0.0..=1.).contains(&blend),
            "invalid animation inputs"
        );
        if self.joints.is_empty() {
            evaluator.palette.fill(Mat4::IDENTITY.to_cols_array_2d());
            return Ok(&evaluator.palette);
        }
        evaluator.idle.copy_from_slice(&self.rest);
        evaluator.walk.copy_from_slice(&self.rest);
        for clip in self
            .clips
            .iter()
            .filter(|c| matches!(c.name.as_str(), "idle" | "walk"))
        {
            let locals = if clip.name == "walk" {
                &mut evaluator.walk
            } else {
                &mut evaluator.idle
            };
            let t = if clip.name == "walk" {
                walk_phase * clip.duration as f64
            } else {
                idle_time
            };
            ensure!(t.is_finite(), "animation time overflow");
            let t = if clip.duration > 0. {
                t.rem_euclid(clip.duration as f64)
            } else {
                0.
            };
            for channel in &clip.channels {
                let next = channel.times.partition_point(|v| (*v as f64) <= t);
                let lower = next.saturating_sub(1);
                let upper = next.min(channel.times.len() - 1);
                let d = channel.times[upper] as f64 - channel.times[lower] as f64;
                let k = if channel.step || d <= 0. {
                    0.
                } else {
                    ((t - channel.times[lower] as f64) / d).clamp(0., 1.) as f32
                };
                let tr = &mut locals[channel.node];
                match &channel.values {
                    Values::Translation(v) => tr.translation = v[lower].lerp(v[upper], k),
                    Values::Scale(v) => tr.scale = v[lower].lerp(v[upper], k),
                    Values::Rotation(v) => tr.rotation = v[lower].slerp(v[upper], k),
                }
            }
        }
        for &i in &self.order {
            let a = evaluator.idle[i];
            let b = evaluator.walk[i];
            let local = Transform {
                translation: a.translation.lerp(b.translation, blend),
                rotation: a.rotation.slerp(b.rotation, blend),
                scale: a.scale.lerp(b.scale, blend),
            }
            .matrix();
            evaluator.globals[i] = self.parents[i].map_or(local, |p| evaluator.globals[p] * local);
        }
        for (i, &joint) in self.joints.iter().enumerate() {
            evaluator.palette[i] = (evaluator.globals[joint] * self.inverse[i]).to_cols_array_2d();
        }
        Ok(&evaluator.palette)
    }
    /// Source car shader swing about authored XZ hinges. Current angles (not
    /// targets) belong to simulation; sampling never advances time or allocates.
    pub fn evaluate_doors<'a>(
        &self,
        evaluator: &'a mut PoseEvaluator,
        angles: [f32; 4],
    ) -> Result<&'a BonePalette> {
        ensure!(
            Arc::ptr_eq(&self.animation_identity, &evaluator.identity),
            "pose evaluator belongs to another model"
        );
        ensure!(angles.iter().all(|a| a.is_finite()), "nonfinite door angle");
        let pivots = self.door_pivots.context("model has no rigid doors")?;
        evaluator.palette.fill(Mat4::IDENTITY.to_cols_array_2d());
        for (i, (&angle, pivot)) in angles.iter().zip(pivots).enumerate() {
            let angle = if i % 2 == 0 { -angle } else { angle };
            evaluator.palette[i + 1] = (Mat4::from_translation(pivot)
                * Mat4::from_rotation_y(angle)
                * Mat4::from_translation(-pivot))
            .to_cols_array_2d();
        }
        Ok(&evaluator.palette)
    }
    /// Compatibility helper for one-off queries. Live actors retain an evaluator.
    pub fn bones(&self, idle_time: f64, walk_phase: f64, blend: f32) -> BonePalette {
        *self
            .evaluate(&mut self.evaluator(), idle_time, walk_phase, blend)
            .expect("finite animation inputs and matching evaluator")
    }
}
fn hierarchy_order(parents: &[Option<usize>]) -> Vec<usize> {
    fn visit(i: usize, parents: &[Option<usize>], seen: &mut [bool], order: &mut Vec<usize>) {
        if seen[i] {
            return;
        }
        if let Some(p) = parents[i] {
            visit(p, parents, seen, order);
        }
        seen[i] = true;
        order.push(i);
    }
    let mut order = Vec::with_capacity(parents.len());
    let mut seen = vec![false; parents.len()];
    for i in 0..parents.len() {
        visit(i, parents, &mut seen, &mut order);
    }
    order
}
fn global_matrices(locals: &[Transform], parents: &[Option<usize>], order: &[usize]) -> Vec<Mat4> {
    let mut globals = vec![Mat4::IDENTITY; locals.len()];
    for &i in order {
        let local = locals[i].matrix();
        globals[i] = parents[i].map_or(local, |p| globals[p] * local);
    }
    globals
}

pub mod tram_service;
pub mod bus_service;
pub mod heavy_road;
pub mod ambulance_service;

pub mod lamp_banners;

pub mod umbrellas;
#[cfg(not(target_arch="wasm32"))]
pub mod birds;

pub mod refuse_bins;

pub mod charles_statues;
