//! Immutable Source-authored doorway geometry, independent of visual wall LOD.
use super::*;
use crate::bounded::World;
pub const FLIGHT_VERTICES: usize = 1536;
pub const FLIGHT_TRIANGLES: usize = 512;
pub struct Flight {
    key: Key,
    ordinal: u32,
    authored: [f64; 8],
    vertices: Vec<[f64; 3]>,
    triangles: Vec<[u32; 3]>,
    draw_vertices: Vec<crate::Vertex>,
    draw_attributes: Vec<crate::building_stone::FacadeVertex>,
    map: Weak<MapIndex>,
    world: Weak<World>,
}
impl Flight {
    pub fn key(&self) -> &Key {
        &self.key
    }
    pub fn ordinal(&self) -> u32 {
        self.ordinal
    }
    pub fn authored(&self) -> [f64; 8] {
        self.authored
    }
    pub fn vertices(&self) -> &[[f64; 3]] {
        &self.vertices
    }
    pub fn triangles(&self) -> &[[u32; 3]] {
        &self.triangles
    }
    pub fn draw_chunk(&self) -> crate::facade_route::FacadeChunk {
        let mut bounds = [[f32::INFINITY; 3], [f32::NEG_INFINITY; 3]];
        for v in &self.draw_vertices {
            for k in 0..3 {
                bounds[0][k] = bounds[0][k].min(v.position[k]);
                bounds[1][k] = bounds[1][k].max(v.position[k]);
            }
        }
        crate::facade_route::FacadeChunk {
            family: crate::facade_route::FacadeFamily::Stone,
            geometry: crate::facade_route::StoneChunk {
                vertices: self.draw_vertices.clone(),
                attributes: self.draw_attributes.clone(),
                indices: self.triangles.iter().flatten().copied().collect(),
                bounds,
                visibility: Default::default(),
            },
        }
    }
    pub fn owns_map(&self, index: &Arc<MapIndex>) -> bool {
        self.map.strong_count() > 0 && self.map.ptr_eq(&Arc::downgrade(index))
    }
    pub fn owns_world(&self, world: &Arc<World>) -> bool {
        self.world.strong_count() > 0
            && self.world.ptr_eq(&Arc::downgrade(world))
            && self.owns_map(&world.index)
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + 2 * size_of::<usize>()
            + self.vertices.capacity() * 24
            + self.triangles.capacity() * 12
            + self.draw_vertices.capacity() * size_of::<crate::Vertex>()
            + self.draw_attributes.capacity() * size_of::<crate::building_stone::FacadeVertex>()
    }
    pub fn contains(&self, x: f64, map_y: f64) -> bool {
        let [a, b, c, d, ox, oz, _, _] = self.authored;
        let p = [x - a, -map_y - b];
        let u = [c - a, d - b];
        let det = u[0] * oz - u[1] * ox;
        if det.abs() < 1e-10 {
            return false;
        }
        let s = (p[0] * oz - p[1] * ox) / det;
        let t = (u[0] * p[1] - u[1] * p[0]) / det;
        (0. ..=1.).contains(&s) && (0. ..=1.).contains(&t)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Source authored wall-space contract and explicit ownership inputs"
    )]
    pub(super) fn new(
        world: &Arc<World>,
        source: &Source,
        key: Key,
        ordinal: u32,
        authored: [f64; 8],
        vertices: Vec<[f64; 3]>,
        triangles: Vec<[u32; 3]>,
        draw_vertices: Vec<crate::Vertex>,
        draw_attributes: Vec<crate::building_stone::FacadeVertex>,
    ) -> Result<Arc<Self>> {
        ensure!(
            source.owns(&world.index)
                && source.digest == key.digest
                && source.tile == key.ticket.tile,
            "flight actual source/world/map identity"
        );
        ensure!(
            !vertices.is_empty()
                && vertices.len() <= FLIGHT_VERTICES
                && !triangles.is_empty()
                && triangles.len() <= FLIGHT_TRIANGLES,
            "complete Source flight geometry cap"
        );
        ensure!(
            vertices.len() == draw_vertices.len() && vertices.len() == draw_attributes.len(),
            "Source flight draw/shape vertex identity"
        );
        ensure!(
            vertices
                .iter()
                .flatten()
                .chain(&authored)
                .all(|p| p.is_finite())
                && triangles
                    .iter()
                    .flatten()
                    .all(|i| (*i as usize) < vertices.len())
                && authored[7] > authored[6]
                && authored[7] - authored[6] < 0.66,
            "Source flight numeric/index validity"
        );
        Ok(Arc::new(Self {
            key,
            ordinal,
            authored,
            vertices,
            triangles,
            draw_vertices,
            draw_attributes,
            map: Arc::downgrade(&world.index),
            world: Arc::downgrade(world),
        }))
    }
}
