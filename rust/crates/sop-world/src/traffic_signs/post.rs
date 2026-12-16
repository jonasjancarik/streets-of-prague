//! One authenticated Source mesh/part group, retained without a World/GPU pin.
//! Both board legs share this one authority. Gantries remain fixed/non-knockable.
use super::{Prepared, Source};
use crate::{MapIndex, Vertex, asset_hash::sha256, bounded::World, streaming::Ticket};
use anyhow::{Context, Result, ensure};
use std::{
    mem::size_of,
    ops::Range,
    sync::{Arc, Weak},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Stop(u32),
    Signal(u32),
    Knock(u32),
    FixedGantry(u32),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Key {
    pub ticket: Ticket,
    pub part: Part,
    pub source: [u8; 32],
    pub metadata: [u8; 32],
    pub geometry: [u8; 32],
}
pub struct Post {
    key: Key,
    map: Weak<MapIndex>,
    world: Weak<World>,
    receipt: Weak<Prepared>,
    source: Weak<Source>,
    world_digest: [u8; 32],
    mesh: u8,
    part: u32,
    range: Range<usize>,
    vertices: Vec<Vertex>,
    legs: Vec<[f64; 3]>,
    direction_ids: Vec<u32>,
    bounds: [[f64; 3]; 2],
}
struct Spec<'a> {
    mesh: u8,
    part: u32,
    range: Range<usize>,
    vertices: &'a crate::sign_placement::geometry::MeshArrays,
    legs: [[f64; 3]; 2],
    leg_count: usize,
}
fn spec(receipt: &Prepared, part: Part) -> Result<Spec<'_>> {
    let worker = receipt.worker();
    let (mesh, part, legs, leg_count) = match part {
        Part::Signal(_) => anyhow::bail!("signal post needs the Source signal catalogue"),
        Part::Stop(_) => anyhow::bail!("stop sign needs the Source StopSign template"),
        Part::Knock(i) => {
            let g = worker
                .groups
                .get(i as usize)
                .context("actual Source post group missing")?;
            ensure!(
                g.part >= 0 && g.mesh <= 1 && !g.posts.is_empty() && g.posts.len() <= 2,
                "Source post group arity/domain"
            );
            let mut legs = [[0.; 3]; 2];
            for (i, k) in g.posts.iter().enumerate() {
                let p = worker
                    .sign_post_list
                    .get(*k as usize)
                    .context("Source quantized post row")?;
                legs[i] = [f64::from(p[0]), f64::from(p[2]), -f64::from(p[1])];
            }
            (g.mesh, g.part as u32, legs, g.posts.len())
        }
        Part::FixedGantry(i) => {
            let body = worker
                .directions
                .bodies
                .get(i as usize)
                .context("actual Source gantry body missing")?;
            let g = body
                .gantry
                .as_ref()
                .context("actual fixed gantry recipe missing")?;
            ensure!(
                !g.legs.is_empty() && g.legs.len() <= 2 && !body.wall,
                "Source fixed gantry leg arity"
            );
            let mut legs = [[0.; 3]; 2];
            for (i, d) in g.legs.iter().enumerate() {
                let x = (body.x + body.angle.cos() * d) as f32;
                let y = (body.y + body.angle.sin() * d) as f32;
                let p = worker
                    .sign_post_list
                    .iter()
                    .find(|p| p[3] == 1. && p[4] < 0. && p[0] == x && p[1] == y)
                    .context("actual quantized fixed gantry leg missing")?;
                legs[i] = [f64::from(p[0]), f64::from(p[2]), -f64::from(p[1])];
            }
            (1, body.part as u32, legs, g.legs.len())
        }
    };
    let vertices = match mesh {
        0 => receipt.traffic(),
        1 => receipt.directions(),
        _ => None,
    }
    .context("actual Source sign mesh missing")?;
    let [start, count] = vertices
        .range(part as usize)
        .context("Source sign part range missing")?;
    let end = start
        .checked_add(count)
        .context("Source sign part range overflow")?;
    ensure!(
        end <= vertices.position().len() && count > 0,
        "Source sign part range invalid"
    );
    Ok(Spec {
        mesh,
        part,
        range: start..end,
        vertices,
        legs,
        leg_count,
    })
}
#[path="stop_post.rs"]
mod stop;
#[path = "signal_post.rs"]
mod signal;
pub use signal::{SignalPole, signal_height};
impl Post {
    pub fn selected_legs(receipt: &Prepared, part: Part) -> Result<([[f64; 3]; 2], usize)> {
        let s = spec(receipt, part)?;
        Ok((s.legs, s.leg_count))
    }
    /// Exact authenticated source part census without preparing/allocating a Post.
    pub fn selected_geometry(receipt: &Prepared, part: Part) -> Result<([[f64; 3]; 2], usize, usize)> {
        let s=spec(receipt,part)?;
        Ok((s.legs,s.leg_count,s.range.len()))
    }
    pub fn reservation_bytes(receipt: &Prepared, part: Part) -> Result<usize> {
        let s = spec(receipt, part)?;
        Ok(size_of::<Self>()
            + 2 * size_of::<usize>()
            + s.range.len() * size_of::<Vertex>()
            + 2 * size_of::<[f64; 3]>()
            + receipt.direction_ids().len() * 4
            + size_of::<World>()
            + size_of::<MapIndex>()
            + size_of::<Prepared>()
            + size_of::<Source>()
            + size_of::<[usize; 8]>())
    }
    pub fn prepare(
        ticket: Ticket,
        world: &Arc<World>,
        receipt: &Arc<Prepared>,
        world_digest: [u8; 32],
        part: Part,
        available: usize,
    ) -> Result<Arc<Self>> {
        ensure!(
            ticket.generation > 0
                && ticket.tile == receipt.tile
                && receipt.owns_world(world)
                && world_digest != [0; 32],
            "actual Source sign post owner/ticket"
        );
        ensure!(
            Self::reservation_bytes(receipt, part)? <= available,
            "sign actual retained part prepayment"
        );
        let s = spec(receipt, part)?;
        let mut bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
        let mut vertices = Vec::new();
        vertices.try_reserve_exact(s.range.len())?;
        for i in s.range.clone() {
            let p = s.vertices.position()[i];
            let n = s.vertices.normal()[i];
            let c = s.vertices.color()[i];
            let uv = s.vertices.uv()[i];
            ensure!(
                p.iter()
                    .chain(n.iter())
                    .chain(c.iter())
                    .chain(uv.iter())
                    .all(|v| v.is_finite()),
                "sign retained actual finite part"
            );
            for k in 0..3 {
                bounds[0][k] = bounds[0][k].min(f64::from(p[k]));
                bounds[1][k] = bounds[1][k].max(f64::from(p[k]));
            }
            vertices.push(Vertex {
                position: p,
                normal: n,
                color: c,
                uv,
            });
        }
        let mut direction_ids = Vec::new();
        direction_ids.try_reserve_exact(receipt.direction_ids().len())?;
        direction_ids.extend_from_slice(receipt.direction_ids());
        let key = Key {
            ticket,
            part,
            source: receipt.source_digest,
            metadata: receipt.metadata_digest,
            geometry: sha256(bytemuck::cast_slice(&vertices)),
        };
        let source = receipt
            .source()
            .context("sign current source owner retired")?;
        let mut legs = Vec::new();
        legs.try_reserve_exact(s.leg_count)?;
        legs.extend_from_slice(&s.legs[..s.leg_count]);
        let out = Arc::new(Self {
            key,
            map: Arc::downgrade(&world.index),
            world: Arc::downgrade(world),
            receipt: Arc::downgrade(receipt),
            source: Arc::downgrade(&source),
            world_digest,
            mesh: s.mesh,
            part: s.part,
            range: s.range,
            vertices,
            legs,
            direction_ids,
            bounds,
        });
        ensure!(
            out.retained_bytes() <= available,
            "sign actual retained descriptor charge"
        );
        Ok(out)
    }
    pub fn key(&self) -> Key {
        self.key
    }
    pub fn world_digest(&self) -> [u8; 32] {
        self.world_digest
    }
    pub fn mesh(&self) -> u8 {
        self.mesh
    }
    pub fn part(&self) -> u32 {
        self.part
    }
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }
    pub fn legs(&self) -> &[[f64; 3]] {
        &self.legs
    }
    pub fn direction_ids(&self) -> &[u32] {
        &self.direction_ids
    }
    pub fn source(&self) -> Option<Arc<Source>> {
        self.source.upgrade()
    }
    pub fn owns_map(&self, map: &Arc<MapIndex>) -> bool {
        self.map.strong_count() > 0 && self.map.ptr_eq(&Arc::downgrade(map))
    }
    pub fn owns_world(&self, world: &Arc<World>) -> bool {
        self.owns_map(&world.index)
            && self.world.strong_count() > 0
            && self.world.ptr_eq(&Arc::downgrade(world))
    }
    pub fn owns_receipt(&self, receipt: &Arc<Prepared>) -> bool {
        self.receipt.strong_count() > 0 && self.receipt.ptr_eq(&Arc::downgrade(receipt))
    }
    pub fn root(&self) -> [f64; 3] {
        self.legs[0]
    }
    pub fn ground(&self) -> f64 {
        self.legs[0][1]
    }
    pub fn same_body(&self, other: &Self) -> bool {
        self.same_actor(other)
    }
    pub fn rest(&self) -> [[f32; 4]; 4] {
        glam::Mat4::IDENTITY.to_cols_array_2d()
    }
    pub fn matrix(&self, centre: [f64; 3], rotation: [f64; 4]) -> Result<[[f32; 4]; 4]> {
        Ok(
            glam::DMat4::from_cols_array_2d(&self.pose(centre, rotation)?)
                .as_mat4()
                .to_cols_array_2d(),
        )
    }
    pub fn mark_detached(&self) -> Result<()> {
        ensure!(!self.fixed(), "fixed Source gantry cannot detach");
        if let Some(receipt) = self.receipt.upgrade() {
            receipt.occupancy.detach(match self.key.part {
                Part::Knock(g) => g as usize,
                Part::FixedGantry(_) | Part::Stop(_) | Part::Signal(_) => unreachable!(),
            })?;
        }
        Ok(())
    }
    pub fn fixed(&self) -> bool {
        matches!(self.key.part, Part::FixedGantry(_))
    }
    pub fn mass(&self) -> f64 {
        if self.signal_id().is_some() { 80. } else if self.is_stop() { 50. } else if self.mesh == 0 { 25. } else { 60. }
    }
    pub fn tough(&self) -> f64 {
        if self.fixed() {
            f64::MAX
        } else if self.is_stop() || self.signal_id().is_some() {
            4.
        } else if self.mesh == 0 {
            3.5
        } else {
            4.5
        }
    }
    pub fn give(&self) -> f64 {
        if self.fixed() {
            0.
        } else if self.is_stop() {
            0.1
        } else if self.mesh == 0 {
            0.06
        } else {
            0.12
        }
    }
    pub fn centre(&self) -> [f64; 3] {
        std::array::from_fn(|i| (self.bounds[0][i] + self.bounds[1][i]) / 2.)
    }
    pub fn half(&self) -> [f64; 3] {
        let min=if self.is_stop(){0.1}else{0.05};
        std::array::from_fn(|i| ((self.bounds[1][i] - self.bounds[0][i]) / 2.).max(min))
    }
    pub fn bounds(&self) -> [[f64; 3]; 2] {
        self.bounds
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + 2 * size_of::<usize>()
            + self.vertices.capacity() * size_of::<Vertex>()
            + self.legs.capacity() * size_of::<[f64; 3]>()
            + self.direction_ids.capacity() * 4
            + size_of::<World>()
            + size_of::<MapIndex>()
            + if self.is_stop() || self.signal_id().is_some() { size_of::<[usize;4]>() } else {
                size_of::<Prepared>() + size_of::<Source>() + size_of::<[usize; 8]>()
            }
    }
    pub fn same_actor(&self, other: &Self) -> bool {
        self.map.ptr_eq(&other.map)
            && self.key.ticket.tile == other.key.ticket.tile
            && self.key.part == other.key.part
            && self.key.source == other.key.source
            && self.key.metadata == other.key.metadata
            && self.key.geometry == other.key.geometry
            && self.mesh == other.mesh
            && self.part == other.part
            && self.range == other.range
            && self.legs == other.legs
            && self.direction_ids == other.direction_ids
    }
    pub fn pose(&self, centre: [f64; 3], rotation: [f64; 4]) -> Result<[[f64; 4]; 4]> {
        let q = glam::DQuat::from_array(rotation);
        ensure!(
            centre.into_iter().all(f64::is_finite)
                && q.is_finite()
                && (q.length_squared() - 1.).abs() < 1e-8,
            "sign actual rigid pose"
        );
        Ok(
            (glam::DMat4::from_rotation_translation(q, glam::DVec3::from_array(centre))
                * glam::DMat4::from_translation(-glam::DVec3::from_array(self.centre())))
            .to_cols_array_2d(),
        )
    }
}
