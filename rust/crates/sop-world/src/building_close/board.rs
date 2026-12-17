//! Actual clipped Source pavement board, independent of close-wall visual LOD.
use super::*;
use crate::{
    bounded::World,
    building_stone::FacadeVertex,
    facade_route::{FacadeChunk, FacadeFamily, StoneChunk},
};
use glam::DVec3;
pub const BOARD_VERTICES: usize = 384;
pub const BOARD_TRIANGLES: usize = 128;
pub struct Board {
    key: Key,
    ordinal: u32,
    vertices: Vec<[f64; 3]>,
    draw: Vec<Vertex>,
    attributes: Vec<FacadeVertex>,
    centre: [f64; 3],
    half: [f64; 3],
    outward: [f64; 3],
    map: Weak<MapIndex>,
    world: Weak<World>,
}
impl Board {
    /// signFalls.addBoards receives the pivot through a Float32Array.
    pub const POST_RADIUS: f64 = 0.32;
    pub fn post(&self) -> [f64; 3] {
        let [x, y, z] = self.centre;
        [x, y - self.half[1], z].map(|v| f64::from(v as f32))
    }
    pub fn key(&self) -> &Key {
        &self.key
    }
    pub fn ordinal(&self) -> u32 {
        self.ordinal
    }
    pub fn centre(&self) -> [f64; 3] {
        self.centre
    }
    pub fn half(&self) -> [f64; 3] {
        self.half
    }
    pub fn outward(&self) -> [f64; 3] {
        self.outward
    }
    pub fn vertices(&self) -> &[[f64; 3]] {
        &self.vertices
    }
    pub fn draw(&self) -> &[Vertex] {
        &self.draw
    }
    pub fn attributes(&self) -> &[FacadeVertex] {
        &self.attributes
    }
    pub fn owns_map(&self, index: &Arc<MapIndex>) -> bool {
        self.map.strong_count() > 0 && self.map.ptr_eq(&Arc::downgrade(index))
    }
    pub fn owns_world(&self, world: &Arc<World>) -> bool {
        self.owns_map(&world.index)
            && self.world.strong_count() > 0
            && self.world.ptr_eq(&Arc::downgrade(world))
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + 2 * size_of::<usize>()
            + self.vertices.capacity() * 24
            + self.draw.capacity() * size_of::<Vertex>()
            + self.attributes.capacity() * size_of::<FacadeVertex>()
    }
    pub fn draw_chunks(&self) -> Vec<FacadeChunk> {
        [FacadeFamily::Paint, FacadeFamily::ShopSign]
            .into_iter()
            .map(|family| {
                let kind = if family == FacadeFamily::Paint {
                    11.
                } else {
                    13.
                };
                let mut geometry = StoneChunk {
                    vertices: Vec::new(),
                    attributes: Vec::new(),
                    indices: Vec::new(),
                    bounds: [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]],
                    visibility: Default::default(),
                };
                for i in 0..self.draw.len() {
                    if self.attributes[i].detail[2] != kind {
                        continue;
                    }
                    let v = self.draw[i];
                    for k in 0..3 {
                        geometry.bounds[0][k] = geometry.bounds[0][k].min(v.position[k]);
                        geometry.bounds[1][k] = geometry.bounds[1][k].max(v.position[k]);
                    }
                    geometry.indices.push(geometry.vertices.len() as u32);
                    geometry.vertices.push(v);
                    geometry.attributes.push(self.attributes[i]);
                }
                FacadeChunk { family, geometry }
            })
            .filter(|c| !c.geometry.indices.is_empty())
            .collect()
    }
    pub(super) fn new(
        world: &Arc<World>,
        source: &Source,
        key: Key,
        ordinal: u32,
        vertices: Vec<[f64; 3]>,
        draw: Vec<Vertex>,
        attributes: Vec<FacadeVertex>,
    ) -> Result<Arc<Self>> {
        ensure!(
            source.owns(&world.index)
                && source.digest == key.digest
                && source.tile == key.ticket.tile,
            "board actual Source/world/map identity"
        );
        ensure!(
            !vertices.is_empty()
                && vertices.len() <= BOARD_VERTICES
                && vertices.len().is_multiple_of(3)
                && vertices.len() / 3 <= BOARD_TRIANGLES
                && draw.len() == vertices.len()
                && attributes.len() == vertices.len(),
            "complete Source board geometry bound"
        );
        let mut lo = DVec3::splat(f64::INFINITY);
        let mut hi = DVec3::splat(f64::NEG_INFINITY);
        for p in &vertices {
            let p = DVec3::from_array(*p);
            ensure!(p.is_finite(), "board authored coordinates");
            lo = lo.min(p);
            hi = hi.max(p);
        }
        ensure!(
            attributes.iter().all(|a| matches!(a.detail[2], 11. | 13.)),
            "actual board Sign13/Paint11 families"
        );
        // Source signFalls uses the real world-space AABB, clamping each half to5cm.
        let centre = ((lo + hi) * 0.5).to_array();
        let half = ((hi - lo) * 0.5).max(DVec3::splat(0.05)).to_array();
        ensure!(half.into_iter().all(|h| h <= 1.), "authored board size");
        let outward = source
            .walls
            .iter()
            .find(|w| w.id == key.wall)
            .context("board actual parent wall")?
            .normal
            .map(f64::from);
        Ok(Arc::new(Self {
            key,
            ordinal,
            vertices,
            draw,
            attributes,
            centre,
            half,
            outward,
            map: Arc::downgrade(&world.index),
            world: Arc::downgrade(world),
        }))
    }
}
