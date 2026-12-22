//! Immutable complete CPU preparation of the actual formed hatch, before a swap.
use super::{
    ActorVertex, Model, decoder,
    hatch_geometry::{Geometry, Piece, rgb},
};
use anyhow::{Context, Result, ensure};
use glam::{DMat4, DQuat, DVec3, Vec3};
use serde_json::Value;
use std::{ops::Range, sync::Arc};
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct HatchVertex {
    pub hinge: [f32; 3],
    pub painted: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HatchSurface {
    Opaque,
    Glazing,
    LampCover,
}
#[derive(Clone, Debug)]
pub struct HatchDraw {
    pub indices: Range<u32>,
    pub surface: HatchSurface,
}
pub struct HatchFittings {
    pub pivots: [[f32; 3]; 4],
    pub wheel_mounts: [f64; 16],
    pub cabin_layout: Vec<f64>,
    pub headlamp: [f64; 3],
}
pub struct PreparedHatch {
    pub model: Model,
    pub markers: Vec<HatchVertex>,
    pub draws: Vec<HatchDraw>,
    pub fittings: HatchFittings,
    pub preparation_decoded_bytes: usize,
}
impl PreparedHatch {
    /// The formed Source Hatch uses the common catalogue body and axle recipe.
    /// Engine/paint variants do not change this immutable geometry.
    pub fn supports_car(&self, car: &sop_core::driving::Car) -> bool {
        car.four_wheel().is_some_and(|c| {
            c.class == sop_core::vehicle::FourWheelClass::Hatch
                && sop_core::vehicle::matches_car(car)
                && car.interaction_geometry.length == 3.9
                && car.interaction_geometry.width == 1.75
        }) && self.model.door_pivots == Some(self.fittings.pivots.map(Vec3::from_array))
    }
    /// Owned payload/capacity, including sidecars/fittings; excludes allocator/GPU overhead.
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.model.vertices.capacity() * std::mem::size_of::<ActorVertex>()
            + self.model.indices.capacity() * 4
            + self.markers.capacity() * std::mem::size_of::<HatchVertex>()
            + self.draws.capacity() * std::mem::size_of::<HatchDraw>()
            + self.fittings.cabin_layout.capacity() * 8
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.retained_bytes() <= crate::MAX_ASSET_BYTES,
            "formed hatch retained storage exceeds budget"
        );
        ensure!(
            self.markers.len() == self.model.vertices.len(),
            "formed hatch marker/vertex mismatch"
        );
        ensure!(
            self.model.door_pivots == Some(self.fittings.pivots.map(Vec3::from_array)),
            "formed hatch canonical pivot mismatch"
        );
        ensure!(
            self.model
                .indices
                .iter()
                .all(|&i| (i as usize) < self.model.vertices.len()),
            "formed hatch index out of bounds"
        );
        ensure!(
            self.model.vertices.iter().all(|v| v
                .position
                .iter()
                .chain(&v.normal)
                .chain(&v.color)
                .all(|v| v.is_finite())),
            "nonfinite formed hatch vertex"
        );
        let mut end = 0;
        for draw in &self.draws {
            ensure!(
                draw.indices.start == end
                    && draw.indices.start < draw.indices.end
                    && draw.indices.end as usize <= self.model.indices.len()
                    && draw.indices.start.is_multiple_of(3)
                    && draw.indices.end.is_multiple_of(3),
                "invalid formed hatch draw ranges"
            );
            end = draw.indices.end;
        }
        ensure!(
            end as usize == self.model.indices.len(),
            "incomplete formed hatch draw ranges"
        );
        for (v, m) in self.model.vertices.iter().zip(&self.markers) {
            ensure!(
                m.hinge.iter().chain([&m.painted]).all(|v| v.is_finite()),
                "nonfinite formed hatch marker"
            );
            ensure!(
                matches!(m.painted.fract(), 0. | 0.0625 | 0.125 | 0.1875 | 0.25 | 0.3125 | 0.4375 | 0.5) && (0.0..16.).contains(&m.painted),
                "invalid formed hatch paint/lamp tag"
            );
            let joint = if (1.0..=4.0).contains(&m.hinge[2]) {
                ensure!(m.hinge[2].fract() == 0., "invalid formed hatch door number");
                m.hinge[2] as u32
            } else {
                0
            };
            ensure!(
                v.joints == [joint, 0, 0, 0] && v.weights == [1., 0., 0., 0.],
                "formed hatch rigid marker mismatch"
            );
            if joint > 0 {
                let p = self.fittings.pivots[joint as usize - 1];
                ensure!(
                    m.hinge[0] == p[0] && m.hinge[1] == p[2],
                    "formed hatch marker pivot mismatch"
                );
            }
        }
        Ok(())
    }
}
fn json_root(bytes: &[u8]) -> Result<Value> {
    let glb = gltf::binary::Glb::from_slice(bytes)?;
    ensure!(glb.json.len() <= 4 * 1024 * 1024, "hatch JSON budget");
    Ok(serde_json::from_slice(&glb.json)?)
}
fn extras<'a>(root: &'a Value, name: &str) -> Result<&'a Value> {
    let nodes = root["nodes"].as_array().context("hatch nodes missing")?;
    let mut matches = nodes.iter().filter(|n| n["name"] == name);
    let node = matches.next().context("hatch fittings node missing")?;
    ensure!(matches.next().is_none(), "duplicate hatch fittings node");
    Ok(&node["extras"])
}
fn array<const N: usize>(v: &Value) -> Result<[f64; N]> {
    let a: Vec<f64> = serde_json::from_value(v.clone())?;
    ensure!(
        a.len() == N && a.iter().all(|v| v.is_finite()),
        "invalid hatch fitting array"
    );
    Ok(a.try_into().ok().unwrap())
}
fn globals(asset: &gltf::Document) -> Result<Vec<DMat4>> {
    let nodes: Vec<_> = asset.nodes().collect();
    ensure!(nodes.len() <= 4096, "hatch node budget");
    let mut parents = vec![None; nodes.len()];
    for n in &nodes {
        for child in n.children() {
            ensure!(
                parents[child.index()].is_none(),
                "hatch node has multiple parents"
            );
            parents[child.index()] = Some(n.index());
        }
    }
    for i in 0..nodes.len() {
        let mut at = Some(i);
        let mut depth = 0;
        while let Some(i) = at {
            depth += 1;
            ensure!(depth <= nodes.len(), "cyclic hatch nodes");
            at = parents[i];
        }
    }
    let mut result = vec![DMat4::IDENTITY; nodes.len()];
    for i in super::hierarchy_order(&parents) {
        let local = match nodes[i].transform() {
            gltf::scene::Transform::Matrix { matrix } => {
                DMat4::from_cols_array_2d(&matrix.map(|c| c.map(f64::from)))
            }
            gltf::scene::Transform::Decomposed {
                translation,
                rotation,
                scale,
            } => DMat4::from_scale_rotation_translation(
                DVec3::from_array(scale.map(f64::from)),
                DQuat::from_array(rotation.map(f64::from)),
                DVec3::from_array(translation.map(f64::from)),
            ),
        };
        ensure!(local.is_finite(), "nonfinite hatch transform");
        result[i] = parents[i].map_or(local, |p| result[p] * local);
    }
    Ok(result)
}
fn unique_node<'a>(asset: &'a gltf::Document, name: &str) -> Result<gltf::Node<'a>> {
    let mut matches = asset.nodes().filter(|n| n.name() == Some(name));
    let n = matches.next().context("formed hatch node missing")?;
    ensure!(matches.next().is_none(), "duplicate formed hatch node");
    Ok(n)
}
fn color(name: &str) -> [f32; 3] {
    rgb(match name {
        "Paint" | "DoorPaint" | "SimpleMirrorPaint" => 0xffffff,
        "DoorTrim" => 0x282d2e,
        "DoorMirror" => 0x273a46,
        "DoorSeam" => 0x303637,
        "DoorBright" => 0xa0a6a5,
        "GlassSeal" => 0x24292b,
        "Window" => 0x263844,
        "WindowInside" => 0x1e2830,
        "SimpleSeat" | "WindowBacking" | "DoorBacking" | "RearBacking" | "Seat" => 0x3a393b,
        "PanelGap" => 0x48505a,
        "Bumper" | "Trim" | "SimpleWiper" | "SimpleMirrorTrim" => 0x1f2022,
        "RubStrip" => 0x313638,
        "LensBed" => 0x697478,
        "Optic" => 0xc2cccf,
        "DarkChrome" => 0x666e71,
        "RedLens" => 0x91232d,
        "Indicator" => 0xdfa154,
        "EUBlue" => 0x24528a,
        "WheelHub" | "Metal" => 0x70757b,
        "Glass" | "SimpleMirrorGlass" => 0x1e2830,
        "Tyre" => 0x161616,
        "Lamp" => 0xfff6d8,
        "Tail" => 0xb3161b,
        "Plate" => 0xe3e5e0,
        _ => 0x777777,
    })
}
fn plate_faces(plate: &Piece) -> Piece {
    let mut g = Geometry::default();
    let mut hinges = Vec::new();
    for end in [-1., 1.] {
        let (mut x, mut bottom, mut top) = (0., f64::INFINITY, f64::NEG_INFINITY);
        for p in &plate.geometry.positions {
            if f64::from(p[0]) * end > 0. {
                x = f64::from(p[0]);
                bottom = bottom.min(f64::from(p[1]));
                top = top.max(f64::from(p[1]));
            }
        }
        if bottom > top {
            continue;
        }
        let mid = (bottom + top) / 2.;
        for digit in 0..7 {
            let first = g.positions.len() as u32;
            let offset = -0.207 + digit as f64 * 0.061 + if digit >= 3 { 0.015 } else { 0. };
            for [u, v] in [[0., 0.], [1., 0.], [1., 1.], [0., 1.]] {
                g.vertex(
                    DVec3::new(
                        x + end * 0.002,
                        mid + (v - 0.5) * 0.093,
                        -end * (offset + u * 0.055),
                    ),
                    DVec3::X * end,
                );
                hinges.push([u as f32, v as f32, (5 + digit) as f32]);
            }
            g.indices
                .extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        }
    }
    let mut p = Piece::new(g, color("Plate"));
    p.hinges = hinges;
    p
}
fn mesh_piece(
    node: gltf::Node<'_>,
    primitive: gltf::Primitive<'_>,
    bin: &[u8],
    world: DMat4,
    name: &str,
    door: usize,
    pivots: &[[f32; 3]; 4],
) -> Result<Piece> {
    ensure!(
        primitive.mode() == gltf::mesh::Mode::Triangles,
        "formed hatch primitive not triangles"
    );
    let count = primitive
        .get(&gltf::Semantic::Positions)
        .context("formed hatch positions")?
        .count();
    ensure!(
        count <= crate::MAX_ASSET_BYTES / 84,
        "formed hatch primitive vertex budget"
    );
    ensure!(node.skin().is_none(), "formed hatch must be rigid");
    let reader = primitive.reader(|_| Some(bin));
    let mut g = Geometry {
        positions: reader
            .read_positions()
            .context("formed hatch positions")?
            .collect(),
        normals: reader
            .read_normals()
            .context("formed hatch normals")?
            .collect(),
        indices: reader
            .read_indices()
            .context("formed hatch indices")?
            .into_u32()
            .collect(),
    };
    ensure!(
        g.positions.len() == g.normals.len()
            && g.indices.len().is_multiple_of(3)
            && g.indices.iter().all(|&i| (i as usize) < count),
        "invalid formed hatch primitive"
    );
    g.transform(world);
    let mut p = Piece::new(g, color(name));
    if door > 0 {
        let pivot = pivots[door - 1];
        p.hinges.fill([pivot[0], pivot[2], door as f32]);
    }
    if matches!(name, "Paint" | "DoorPaint" | "SimpleMirrorPaint") {
        p.painted.fill(1.);
    }
    if matches!(name, "Lamp" | "Tail") {
        for (v, flag) in p.geometry.positions.iter().zip(&mut p.painted) {
            *flag = 2. * (if name == "Lamp" { 1. } else { 3. } + if v[2] > 0. { 1. } else { 0. });
        }
    }
    Ok(p)
}
impl Model {

    // The pinned street model carries per-vertex cavity and finish channels.
    // Reuse the exact Source bodyGeometry output installed for street traffic.
    // Only the authenticated hatch prefix is expanded during foreground loading.
    fn pinned_hatch(base: &[u8], formed: &[u8]) -> Result<PreparedHatch> {
        use crate::asset_hash::{digest, sha256};
        use super::near_traffic::NearTrafficVertex;
        use std::io::Read;
        ensure!(sha256(base) == digest(b"5d39b730f7bb7c61008d1d69f02ad2c9d9c32a43e915c1891e43a8827a8f9461"),
            "pinned hatch requires matching chassis");
        const START: usize = 5829;
        const INDEX: usize = START + 1815476;
        const END: usize = INDEX + 134994 * 4;
        let mut bytes = vec![0; END];
        flate2::read::GzDecoder::new(&include_bytes!("../../../../assets/street-road-v1.bin.gz")[..])
            .read_exact(&mut bytes)?;
        ensure!(sha256(&bytes) == digest(b"768259660531001c2c2708449bae79579e68e4b9d00de79f70f7fc944dffdb4f"),
            "formed hatch Source bank identity");
        let base_json = json_root(base)?;
        let chassis = extras(&base_json, "hatch")?;
        let mut pivots = [[0.; 3]; 4];
        for (i, pivot) in pivots.iter_mut().enumerate() {
            let name = format!("hatch_door{}", i + 1);
            let door = base_json["nodes"].as_array().context("car nodes")?.iter()
                .find(|n| n["name"] == name).context("hatch door")?;
            *pivot = serde_json::from_value(door["translation"].clone())?;
        }
        let mut vertices = Vec::with_capacity(34913);
        let mut markers = Vec::with_capacity(34913);
        for raw in bytes[START..INDEX].as_chunks::<52>().0 {
            let v: NearTrafficVertex = bytemuck::pod_read_unaligned(raw);
            let joint = if (1.0..=4.0).contains(&v.hinge[2]) { v.hinge[2] as u32 } else { 0 };
            vertices.push(ActorVertex {
                position: v.position, normal: v.normal, color: v.color,
                joints: [joint, 0, 0, 0], weights: [1., 0., 0., 0.],
            });
            markers.push(HatchVertex { hinge: v.hinge, painted: v.painted });
        }
        #[cfg(not(target_arch="wasm32"))]
        super::near_traffic::shade_hatch(&mut vertices, &markers)?;
        let indices = bytes[INDEX..].as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect();
        let result = PreparedHatch {
            model: Model {
                vertices, indices, rest: Vec::new(), parents: Vec::new(), order: Vec::new(),
                joints: Vec::new(), inverse: Vec::new(), clips: Vec::new(),
                animation_identity: Arc::new(()), vertex_nodes: Vec::new(), atlas: None,
                door_pivots: Some(pivots.map(Vec3::from_array)),
            },
            markers,
            draws: vec![
                HatchDraw { indices: 0..131022, surface: HatchSurface::Opaque },
                HatchDraw { indices: 131022..134994, surface: HatchSurface::Glazing },
            ],
            fittings: HatchFittings {
                pivots,
                wheel_mounts: array(&chassis["wheelMounts"])?,
                cabin_layout: serde_json::from_value(chassis["cabinLayout"].clone())?,
                headlamp: array(&extras(&json_root(formed)?, "hatch_street_trim")?["headlamp"])?,
            },
            preparation_decoded_bytes: END,
        };
        result.validate()?;
        Ok(result)
    }
    pub fn prepare_formed_hatch(base_glb: &[u8], formed_glb: &[u8]) -> Result<PreparedHatch> {
        if formed_glb.len() == 383_024 && crate::asset_hash::sha256(formed_glb)
            == crate::asset_hash::digest(b"afaff709c384e73d312018f92b6aee9272ff7cd39f4fa41e65f35921f685ca1f") {
            return Self::pinned_hatch(base_glb, formed_glb);
        }
        let base = decoder::load(base_glb)?;
        let formed = decoder::load(formed_glb)?;
        let decoded_bytes = base
            .bin()
            .len()
            .checked_add(formed.bin().len())
            .context("hatch decoded size overflow")?;
        ensure!(
            decoded_bytes <= crate::MAX_ASSET_BYTES,
            "combined hatch decoded budget exceeded"
        );
        let base_world = globals(&base)?;
        let formed_world = globals(&formed)?;
        let base_json = json_root(base_glb)?;
        let formed_json = json_root(formed_glb)?;
        let base_extras = extras(&base_json, "hatch")?;
        let wheel_mounts = array(&base_extras["wheelMounts"])?;
        let cabin_layout: Vec<f64> = serde_json::from_value(base_extras["cabinLayout"].clone())?;
        let mut pivots = [[0.; 3]; 4];
        for (i, p) in pivots.iter_mut().enumerate() {
            let n = unique_node(&base, &format!("hatch_door{}", i + 1))?;
            *p = base_world[n.index()]
                .transform_point3(DVec3::ZERO)
                .as_vec3()
                .to_array();
        }
        let headlamp = array(&extras(&formed_json, "hatch_street_trim")?["headlamp"])?;
        let mut solids = Vec::new();
        let mut glazing = Vec::new();
        let covers: Vec<Piece> = Vec::new();
        let mut source_bytes = 0_usize;
        for (root_name, is_trim) in [("hatch", false), ("hatch_street_trim", true)] {
            let mut stack = vec![(unique_node(&formed, root_name)?, 0_usize)];
            while let Some((node, door)) = stack.pop() {
                let door = node
                    .name()
                    .and_then(|n| n.strip_prefix("hatch_door"))
                    .and_then(|n| n.parse::<usize>().ok())
                    .filter(|n| (1..=4).contains(n))
                    .unwrap_or(door);
                let children: Vec<_> = node.children().collect();
                stack.extend(children.into_iter().rev().map(|n| (n, door)));
                if let Some(mesh) = node.mesh() {
                    for primitive in mesh.primitives() {
                        let name = primitive.material().name().unwrap_or("");
                        if matches!(
                            name,
                            "Tyre"
                                | "WheelHub"
                                | "SimpleSeat"
                                | "WindowInside"
                                | "WindowBacking"
                                | "DoorBacking"
                                | "RearBacking"
                                | "SimpleWiper"
                        ) || name.starts_with("SimpleMirror")
                            || (!is_trim && matches!(name, "Lamp" | "Tail" | "Plate" | "Bumper"))
                        {
                            continue;
                        }
                        // Current hatch has no lens-cover finish attribute. Don't
                        // silently discard a future material's source semantic tag.
                        ensure!(
                            name != "LensCover",
                            "hatch lens-cover finish requires its source material preparation"
                        );
                        let n = primitive
                            .get(&gltf::Semantic::Positions)
                            .context("formed hatch positions")?
                            .count();
                        let indices = primitive.indices().context("formed hatch indices")?.count();
                        source_bytes = source_bytes
                            .checked_add(n.checked_mul(84).context("hatch vertex size overflow")?)
                            .and_then(|v| indices.checked_mul(4).and_then(|i| v.checked_add(i)))
                            .context("hatch geometry overflow")?;
                        ensure!(
                            source_bytes <= crate::MAX_ASSET_BYTES,
                            "expanded formed hatch source exceeds budget"
                        );
                        let p = mesh_piece(
                            node.clone(),
                            primitive,
                            formed.bin(),
                            formed_world[node.index()],
                            name,
                            door,
                            &pivots,
                        )?;
                        if matches!(name, "Window" | "RearWindow") {
                            glazing.push(p);
                        } else {
                            if is_trim && name == "Plate" {
                                let letters = plate_faces(&p);
                                solids.push(p);
                                solids.push(letters);
                            } else {
                                solids.push(p);
                            }
                        }
                    }
                }
            }
        }
        solids.extend(super::hatch_wheels::wheels(&wheel_mounts)?);
        solids.extend(super::hatch_cabin::cabin(&cabin_layout)?);
        let mut underside = super::hatch_geometry::box_geometry(3.9 - 0.32, 0.08, 1.75 - 0.30, 1);
        underside.transform(DMat4::from_translation(DVec3::new(
            0.,
            cabin_layout[3] - 0.06,
            0.,
        )));
        solids.push(Piece::new(underside, [0.012; 3]));
        let vertices = solids
            .iter()
            .chain(&glazing)
            .chain(&covers)
            .map(|p| p.geometry.positions.len())
            .sum::<usize>();
        let indices = solids
            .iter()
            .chain(&glazing)
            .chain(&covers)
            .map(|p| p.geometry.indices.len())
            .sum::<usize>();
        ensure!(
            vertices
                .checked_mul(84)
                .and_then(|v| indices.checked_mul(4).and_then(|i| v.checked_add(i)))
                .is_some_and(|n| n <= crate::MAX_ASSET_BYTES),
            "complete formed hatch exceeds geometry budget"
        );
        let mut model_vertices = Vec::with_capacity(vertices);
        let mut model_indices = Vec::with_capacity(indices);
        let mut markers = Vec::with_capacity(vertices);
        let mut draws = Vec::new();
        for (surface, pieces) in [
            (HatchSurface::Opaque, solids),
            (HatchSurface::Glazing, glazing),
            (HatchSurface::LampCover, covers),
        ] {
            let start = model_indices.len() as u32;
            for p in pieces {
                let base = model_vertices.len() as u32;
                for i in 0..p.geometry.positions.len() {
                    let h = p.hinges[i];
                    let joint = if (1.0..=4.0).contains(&h[2]) {
                        h[2] as u32
                    } else {
                        0
                    };
                    model_vertices.push(ActorVertex {
                        position: p.geometry.positions[i],
                        normal: p.geometry.normals[i],
                        color: p.colors[i],
                        joints: [joint, 0, 0, 0],
                        weights: [1., 0., 0., 0.],
                    });
                    markers.push(HatchVertex {
                        hinge: h,
                        painted: p.painted[i],
                    });
                }
                model_indices.extend(p.geometry.indices.into_iter().map(|i| i + base));
            }
            let end = model_indices.len() as u32;
            if start < end {
                draws.push(HatchDraw {
                    indices: start..end,
                    surface,
                });
            }
        }
        let result = PreparedHatch {
            model: Model {
                vertices: model_vertices,
                indices: model_indices,
                rest: Vec::new(),
                parents: Vec::new(),
                order: Vec::new(),
                joints: Vec::new(),
                inverse: Vec::new(),
                clips: Vec::new(),
                animation_identity: Arc::new(()),
                vertex_nodes: Vec::new(),
                atlas: None,
                door_pivots: Some(pivots.map(Vec3::from_array)),
            },
            markers,
            draws,
            fittings: HatchFittings {
                pivots,
                wheel_mounts,
                cabin_layout,
                headlamp,
            },
            preparation_decoded_bytes: decoded_bytes,
        };
        result.validate()?;
        Ok(result)
    }
}
