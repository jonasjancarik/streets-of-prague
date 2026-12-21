//! Shared static bodies for ordinary source traffic. The source variants share
//! geometry; paint is an instance input. Close foreground cars remain separate.
use super::{Transform, decoder, global_matrices, hatch_geometry::rgb, hierarchy_order};
#[cfg(not(target_arch = "wasm32"))]
mod far;
/// The classes that have a second, older body, in the order of its packets.
pub(super) const OLDER: [FourWheelClass; 2] = [FourWheelClass::Hatch, FourWheelClass::Estate];
use anyhow::{Context, Result, ensure};
use glam::{Mat3, Quat, Vec3};
use sop_core::vehicle::FourWheelClass;

#[derive(serde::Deserialize)]
struct Metadata {
    nodes: Vec<MetaNode>,
}
#[derive(serde::Deserialize)]
struct MetaNode {
    name: Option<String>,
    extras: Option<MetaExtras>,
}
#[derive(serde::Deserialize)]
struct MetaExtras {
    #[serde(rename = "cabinLayout")]
    cabin_layout: Option<Vec<f64>>,
    headlamp: Option<[f64; 3]>,
}

const HEADLIGHT_KEYS: [&str; 14] = [
    "hatch",
    "sedan",
    "suv",
    "van",
    "coupe",
    "estate",
    "taxi",
    "pickup",
    "police",
    "police_city",
    "mini",
    "mpv",
    "smallvan",
    "classic",
];
pub const CLASSES: [FourWheelClass; 12] = [
    FourWheelClass::Hatch,
    FourWheelClass::Sedan,
    FourWheelClass::Suv,
    FourWheelClass::Van,
    FourWheelClass::Coupe,
    FourWheelClass::Estate,
    FourWheelClass::Taxi,
    FourWheelClass::Pickup,
    FourWheelClass::Mini,
    FourWheelClass::Mpv,
    FourWheelClass::Smallvan,
    FourWheelClass::Classic,
];
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct TrafficVertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    /// car.ts markLamp after the world transform. 1 tint, 2/4 head, 6/8 tail.
    pub painted: f32,
}
pub struct Body {
    pub class: FourWheelClass,
    pub vertices: Vec<TrafficVertex>,
    pub indices: Vec<u32>,
    pub bounds: [[f32; 3]; 2],
    /// The end of `indices`: a second, older body some cars of the class wear. May be empty.
    pub old: std::ops::Range<u32>,
}
impl Body {
    /// The indices of the ordinary body.
    pub fn main(&self) -> std::ops::Range<u32> {
        0..if self.old.is_empty() { self.indices.len() as u32 } else { self.old.start }
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.vertices.capacity() * 40 + self.indices.capacity() * 4
    }
}
pub struct PreparedTrafficBodies {
    bodies: Vec<Body>,
    headlights: [Option<super::headlights::Mount>; HEADLIGHT_KEYS.len()],
}
impl PreparedTrafficBodies {
    pub fn headlamp(&self, class: FourWheelClass) -> Option<super::headlights::Mount> {
        self.headlamp_body(class.body_key())
    }
    pub fn headlamp_body(&self, key: &str) -> Option<super::headlights::Mount> {
        let at = HEADLIGHT_KEYS.iter().position(|k| *k == key)?;
        self.headlights[at]
    }
    pub fn bodies(&self) -> &[Body] {
        &self.bodies
    }
    pub fn get(&self, class: FourWheelClass) -> Option<&Body> {
        self.bodies.iter().find(|b| b.class == class)
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.bodies.capacity() * std::mem::size_of::<Body>()
            + self
                .bodies
                .iter()
                .map(|b| b.vertices.capacity() * 40 + b.indices.capacity() * 4)
                .sum::<usize>()
    }
    /// Source car.ts bodyGeometry(type, undefined, false): original body only,
    /// ordinary door/backing selection, source PART colors and closed underside.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(
            bytes.len() <= crate::MAX_ASSET_BYTES,
            "traffic GLB byte budget"
        );
        let model = decoder::load(bytes)?;
        let glb = gltf::binary::Glb::from_slice(bytes)?;
        ensure!(glb.json.len() <= 4 * 1024 * 1024, "traffic metadata budget");
        let metadata: Metadata = serde_json::from_slice(&glb.json)?;
        ensure!(
            model
                .buffers()
                .all(|b| matches!(b.source(), gltf::buffer::Source::Bin)),
            "traffic buffers must be embedded"
        );
        let bin = model.bin();
        let nodes: Vec<_> = model.nodes().collect();
        ensure!(nodes.len() <= 4096, "traffic node budget");
        let mut parents = vec![None; nodes.len()];
        for node in &nodes {
            for child in node.children() {
                ensure!(
                    parents[child.index()].replace(node.index()).is_none(),
                    "traffic hierarchy has multiple parents"
                );
            }
        }
        for i in 0..nodes.len() {
            let mut at = Some(i);
            let mut depth = 0;
            while let Some(i) = at {
                depth += 1;
                ensure!(depth <= nodes.len(), "cyclic traffic hierarchy");
                at = parents[i];
            }
        }
        let rest: Vec<_> = nodes
            .iter()
            .map(|n| {
                let (t, r, s) = n.transform().decomposed();
                Transform {
                    translation: t.into(),
                    rotation: Quat::from_array(r),
                    scale: s.into(),
                }
            })
            .collect();
        let world = global_matrices(&rest, &parents, &hierarchy_order(&parents));
        let mut bodies = Vec::with_capacity(CLASSES.len());
        let mut planned = 0usize;
        for class in CLASSES {
            let root = nodes
                .iter()
                .find(|n| n.name() == Some(class.body_key()))
                .context("missing ordinary traffic body")?;
            let selected = |mut i: usize| loop {
                if i == root.index() {
                    return true;
                }
                match parents[i] {
                    Some(p) => i = p,
                    None => return false,
                }
            };
            let mut body = Body {
                class,
                vertices: Vec::new(),
                indices: Vec::new(),
                bounds: [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]],
                old: 0..0,
            };
            let mut vertex_count = 0usize;
            let mut index_count = 0usize;
            for node in nodes.iter().filter(|n| selected(n.index())) {
                ensure!(node.skin().is_none(), "ordinary traffic body must be rigid");
                if let Some(mesh) = node.mesh() {
                    for p in mesh.primitives().filter(|p| admitted(p.material().name())) {
                        let n = p
                            .get(&gltf::Semantic::Positions)
                            .context("traffic positions")?
                            .count();
                        vertex_count = vertex_count
                            .checked_add(n)
                            .context("traffic vertex overflow")?;
                        let indices = p.indices().map_or(n, |a| a.count());
                        ensure!(indices.is_multiple_of(3), "incomplete traffic primitive");
                        index_count = index_count
                            .checked_add(indices)
                            .context("traffic index overflow")?;
                    }
                }
            }
            // All classes except the authored coupe receive source BoxGeometry.
            if class != FourWheelClass::Coupe {
                vertex_count += 24;
                index_count += 36;
            }
            planned = planned
                .checked_add(
                    vertex_count
                        .checked_mul(40)
                        .and_then(|n| index_count.checked_mul(4).and_then(|i| n.checked_add(i)))
                        .context("traffic geometry overflow")?,
                )
                .context("traffic total overflow")?;
            ensure!(
                planned <= crate::MAX_ASSET_BYTES,
                "expanded traffic geometry budget"
            );
            body.vertices.try_reserve_exact(vertex_count)?;
            body.indices.try_reserve_exact(index_count)?;
            for node in nodes.iter().filter(|n| selected(n.index())) {
                let Some(mesh) = node.mesh() else { continue };
                let matrix = world[node.index()];
                let normal = Mat3::from_mat4(matrix).inverse().transpose();
                ensure!(
                    matrix.is_finite() && normal.is_finite(),
                    "nonfinite traffic transform"
                );
                for p in mesh.primitives().filter(|p| admitted(p.material().name())) {
                    ensure!(
                        p.mode() == gltf::mesh::Mode::Triangles,
                        "traffic primitive must be triangles"
                    );
                    let reader = p.reader(|_| Some(bin));
                    let positions = reader.read_positions().context("traffic positions")?;
                    let normals = reader.read_normals().context("traffic normals")?;
                    ensure!(
                        positions.len() == normals.len(),
                        "traffic attribute lengths"
                    );
                    let name = p.material().name().unwrap_or("");
                    let painted = matches!(name, "Paint" | "DoorPaint" | "SimpleMirrorPaint");
                    let color = if painted { [1.; 3] } else { part(name) };
                    let base = body.vertices.len() as u32;
                    let count = positions.len();
                    for (position, n) in positions.zip(normals) {
                        let position = matrix.transform_point3(Vec3::from(position));
                        let normal = (normal * Vec3::from(n)).normalize_or_zero();
                        ensure!(
                            position.is_finite() && normal.is_finite(),
                            "nonfinite traffic vertex"
                        );
                        body.vertices.push(TrafficVertex {
                            position: position.to_array(),
                            normal: normal.to_array(),
                            color,
                            painted: match name {
                                "Lamp" => if position.z > 0. { 4. } else { 2. },
                                "Tail" => if position.z > 0. { 8. } else { 6. },
                                _ => f32::from(painted),
                            },
                        });
                    }
                    if let Some(indices) = reader.read_indices() {
                        for i in indices.into_u32() {
                            ensure!((i as usize) < count, "traffic index bounds");
                            body.indices.push(base + i);
                        }
                    } else {
                        body.indices.extend((0..count as u32).map(|i| base + i));
                    }
                }
            }
            if class != FourWheelClass::Coupe {
                let profile =
                    sop_core::vehicle::profile(class, None).context("traffic base dimensions")?;
                let floor = metadata
                    .nodes
                    .get(root.index())
                    .and_then(|n| n.extras.as_ref())
                    .and_then(|e| e.cabin_layout.as_ref())
                    .and_then(|v| v.get(3))
                    .copied()
                    .unwrap_or(0.36);
                ensure!(
                    floor.is_finite() && floor.abs() < 10.,
                    "traffic cabin floor"
                );
                underside(
                    &mut body,
                    profile.geometry.length as f32 - 0.32,
                    profile.geometry.width as f32 - 0.30,
                    floor as f32 - 0.06,
                );
            }
            ensure!(
                !body.indices.is_empty() && body.indices.len().is_multiple_of(3),
                "empty or incomplete traffic body"
            );
            for v in &body.vertices {
                for a in 0..3 {
                    body.bounds[0][a] = body.bounds[0][a].min(v.position[a]);
                    body.bounds[1][a] = body.bounds[1][a].max(v.position[a]);
                }
            }
            bodies.push(body);
        }
        #[cfg(not(target_arch = "wasm32"))]
        far::install(&mut bodies)?;
        let mut headlights = [None; HEADLIGHT_KEYS.len()];
        // TYPES.coupe is the one ordinary explicit Spec mount not overwritten
        // by loadCars (there is no coupe_street_trim in cars.glb).
        headlights[4] = Some(super::headlights::Mount {
            forward: 1.937,
            across: 0.557,
            height: 0.583,
            glow: 0.30,
            street_reach: None,
        });
        for (i, key) in HEADLIGHT_KEYS.iter().enumerate() {
            let name = format!("{key}_street_trim");
            let mut matching = metadata
                .nodes
                .iter()
                .filter(|n| n.name.as_deref() == Some(&name));
            if let Some(node) = matching.next() {
                ensure!(
                    matching.next().is_none(),
                    "duplicate actual headlamp fitting node"
                );
                if let Some(p) = node.extras.as_ref().and_then(|e| e.headlamp) {
                    headlights[i] = Some(super::headlights::Mount::fitted(p)?);
                }
            }
        }
        let prepared = Self { bodies, headlights };
        ensure!(
            prepared.retained_bytes() <= crate::MAX_ASSET_BYTES,
            "retained traffic body budget"
        );
        Ok(prepared)
    }
}
fn admitted(name: Option<&str>) -> bool {
    !name.is_some_and(|n| n.starts_with("Door") && n != "DoorBacking")
}
fn part(name: &str) -> [f32; 3] {
    rgb(match name {
        "SimpleMirrorTrim" | "SimpleWiper" | "Bumper" | "Trim" => 0x1f2022,
        "SimpleMirrorGlass" | "Window" | "Glass" => 0x1e2830,
        "WindowInside" => 0x1e2830,
        "SimpleSeat" | "WindowBacking" | "DoorBacking" | "RearBacking" | "Seat" => 0x3a393b,
        "PanelGap" => 0x48505a,
        "RubStrip" => 0x313638,
        "LensBed" => 0x697478,
        "Optic" => 0xc2cccf,
        "DarkChrome" => 0x666e71,
        "RedLens" => 0x91232d,
        "Indicator" => 0xdfa154,
        "EUBlue" => 0x24528a,
        "WheelHub" | "Metal" => 0x70757b,
        "Tyre" => 0x161616,
        "Lamp" => 0xfff6d8,
        "Tail" => 0xb3161b,
        "Plate" => 0xe3e5e0,
        "Sign" => 0xfff4c2,
        "Blue" => 0x1d4fa3,
        "Yellow" => 0xd4e02b,
        "Bar" => 0x1b1f2a,
        _ => 0x777777,
    })
}
fn underside(body: &mut Body, length: f32, width: f32, y: f32) {
    for axis in 0..3 {
        for side in [-1f32, 1.] {
            let u = (axis + 1) % 3;
            let v = (axis + 2) % 3;
            let half = [length / 2., 0.04, width / 2.];
            let base = body.vertices.len() as u32;
            for (a, b) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
                let mut p = [0.; 3];
                p[axis] = side * half[axis];
                p[u] = a * half[u];
                p[v] = b * half[v];
                p[1] += y;
                let mut n = [0.; 3];
                n[axis] = side;
                body.vertices.push(TrafficVertex {
                    position: p,
                    normal: n,
                    color: [0.012; 3],
                    painted: 0.,
                });
            }
            let order = if side > 0. {
                [0, 1, 2, 0, 2, 3]
            } else {
                [0, 2, 1, 0, 3, 2]
            };
            body.indices.extend(order.map(|i| base + i));
        }
    }
}
