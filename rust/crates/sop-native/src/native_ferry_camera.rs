//! Ferry camera occupancy, separate from the unchanged walking/water raster.
//! Only the actual live State can supply this borrowed same-epoch owner view.
use sop_core::{Camera, ferries, play::Ground};
use sop_world::models::{
    ferry_service::{Prepared, Vertex},
    funicular::Standing,
};
pub struct View<'a, G> {
    pub(super) world: &'a G,
    pub(super) owner: &'a ferries::State,
    pub(super) model: &'a Prepared,
    pub(super) floor: Standing,
}
const RADIUS: f64 = 0.05;
impl<G: Ground> View<'_, G> {
    pub fn blocked(&self, p: [f64; 3]) -> bool {
        if surface_blocked(self.world, p) {
            return true;
        }
        for (id, pose) in self.owner.poses() {
            if let Some(z) = pose.z {
                let root = glam::DMat4::from_translation(glam::DVec3::new(pose.x, z, -pose.y))
                    * glam::DMat4::from_rotation_y(pose.h);
                if self.page(self.model.metadata.lines[id.0].street, root, p) {
                    return true;
                }
            }
            for (stop, landing) in self.owner.data.ferries()[id.0].stops.iter().enumerate() {
                if !self.world.ready(landing.berth[0], landing.berth[1]) {
                    continue;
                }
                let z = self.world.water_height(landing.berth[0], landing.berth[1]);
                if !z.is_finite() {
                    continue;
                }
                let h =
                    (landing.berth[1] - landing.gate[1]).atan2(landing.berth[0] - landing.gate[0]);
                let root = glam::DMat4::from_translation(glam::DVec3::new(
                    landing.gate[0],
                    z,
                    -landing.gate[1],
                )) * glam::DMat4::from_rotation_y(h);
                if self.page(self.model.metadata.lines[id.0].piers[stop], root, p) {
                    return true;
                }
            }
        }
        false
    }
    fn page(&self, page: usize, root: glam::DMat4, p: [f64; 3]) -> bool {
        page_blocked(
            &self.model.vertices,
            &self.model.indices,
            &self.model.ranges[page],
            self.model.metadata.models[page].bounds,
            root,
            p,
        )
    }

    /// Validate the actual eye too. View changes can interpolate through the
    /// awning even when both endpoint XY footprints are clear.
    pub fn clamp(&self, mut camera: Camera) -> Option<Camera> {
        if !self.blocked(camera.eye) {
            return Some(camera);
        }
        let start = glam::DVec3::new(
            self.floor.point[0],
            self.floor.height + 1.75,
            -self.floor.point[1],
        );
        if self.blocked(start.to_array()) {
            return None;
        }
        let end = glam::DVec3::from_array(camera.eye);
        let length = start.distance(end);
        if !length.is_finite() || length > 20. {
            return None;
        }
        let n = (length / 0.1).ceil().max(1.) as usize;
        let mut clear = start;
        for i in 1..=n {
            let next = start.lerp(end, i as f64 / n as f64);
            if self.blocked(next.to_array()) {
                camera.eye = clear.to_array();
                return Some(camera);
            }
            clear = next;
        }
        None
    }
}
fn position(v: &Vertex) -> glam::DVec3 {
    glam::DVec3::from_array(v.position.map(f64::from))
}
fn segment(p: glam::DVec3, a: glam::DVec3, b: glam::DVec3) -> f64 {
    let d = b - a;
    let n = d.length_squared();
    p.distance_squared(
        a + d * if n > 0. {
            ((p - a).dot(d) / n).clamp(0., 1.)
        } else {
            0.
        },
    )
}
fn distance_triangle(p: glam::DVec3, [a, b, c]: [glam::DVec3; 3]) -> f64 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    if ab.cross(ac).length_squared() < 1e-20 {
        return segment(p, a, b).min(segment(p, b, c)).min(segment(p, c, a));
    }
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0. && d2 <= 0. {
        return ap.length_squared();
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0. && d4 <= d3 {
        return bp.length_squared();
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0. && d1 >= 0. && d3 <= 0. {
        return p.distance_squared(a + ab * (d1 / (d1 - d3)));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0. && d5 <= d6 {
        return cp.length_squared();
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0. && d2 >= 0. && d6 <= 0. {
        return p.distance_squared(a + ac * (d2 / (d2 - d6)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0. && (d4 - d3) >= 0. && (d5 - d6) >= 0. {
        return p.distance_squared(b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6))));
    }
    let den = 1. / (va + vb + vc);
    p.distance_squared(a + ab * (vb * den) + ac * (vc * den))
}
impl<G: Ground> Ground for View<'_, G> {
    fn height(&self, x: f64, y: f64) -> f64 {
        self.world.height(x, y)
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.blocked([x, self.floor.height + 1.75, -y])
    }
    fn ready(&self, x: f64, y: f64) -> bool {
        self.world.ready(x, y)
    }
    fn ready_region(&self, b: [[f64; 2]; 2]) -> bool {
        self.world.ready_region(b)
    }
    fn terrain_height(&self, x: f64, y: f64) -> f64 {
        self.world.terrain_height(x, y)
    }
    fn water_at(&self, x: f64, y: f64) -> Option<bool> {
        self.world.water_at(x, y)
    }
    fn water_height(&self, x: f64, y: f64) -> f64 {
        self.world.water_height(x, y)
    }
    fn rooftop_at(&self, x: f64, y: f64) -> f64 {
        self.world.rooftop_at(x, y)
    }
    fn level_height(&self, x: f64, y: f64, l: i32) -> f64 {
        self.world.level_height(x, y, l)
    }
    fn raw_level_height(&self, x: f64, y: f64, l: i32) -> f64 {
        self.world.raw_level_height(x, y, l)
    }
    fn each_level(&self, x: f64, y: f64, v: &mut dyn FnMut(i32, f64)) {
        self.world.each_level(x, y, v)
    }
    fn has_levels(&self, x: f64, y: f64) -> bool {
        self.world.has_levels(x, y)
    }
    fn road_at(&self, x: f64, y: f64) -> Option<bool> {
        self.world.road_at(x, y)
    }
    fn base_cell(&self, x: f64, y: f64) -> u8 {
        if self.solid(x, y) { 255 } else { 0 }
    }
    fn cell_at(&self, x: f64, y: f64, _l: i32, _z: f64) -> u8 {
        self.base_cell(x, y)
    }
}

/// The unchanged land raster and the actual water/bridge/roof volume.
pub(super) fn surface_blocked(world: &impl Ground, p: [f64; 3]) -> bool {
    if !p.into_iter().all(f64::is_finite) {
        return true;
    }
    let (x, y) = (p[0], -p[2]);
    if !world.ready_region([[x - RADIUS, y - RADIUS], [x + RADIUS, y + RADIUS]]) {
        return true;
    }
    match world.water_at(x, y) {
        None => return true,
        Some(false) => {
            if world.solid(x, y) {
                return true;
            }
        }
        Some(true) => {
            let water = world.water_height(x, y);
            let terrain = world.terrain_height(x, y);
            let roof = world.rooftop_at(x, y);
            if !water.is_finite()
                || !terrain.is_finite()
                || roof.is_nan()
                || p[1] <= water.max(terrain) + RADIUS
                || roof >= p[1] - RADIUS
            {
                return true;
            }
            // ground.ts's authored1.2m bridge fascia/slab: the surface is
            // not an infinite vertical camera wall over the river.
            let mut hit = false;
            world.each_level(x, y, &mut |level, h| {
                if level > 0 {
                    hit |= !h.is_finite() || (p[1] >= h - 1.2 - RADIUS && p[1] <= h + RADIUS);
                }
            });
            if hit {
                return true;
            }
        }
    }
    false
}
pub(super) fn page_blocked(
    vertices: &[Vertex],
    indices: &[u32],
    range: &sop_world::models::ferry_service::Ranges,
    bounds: [[f64; 3]; 2],
    root: glam::DMat4,
    p: [f64; 3],
) -> bool {
    let p = root.inverse().transform_point3(glam::DVec3::from_array(p));
    if (0..3).any(|a| p[a] < bounds[0][a] - RADIUS || p[a] > bounds[1][a] + RADIUS) {
        return false;
    }
    indices[range.indices.start as usize..range.indices.end as usize]
        .as_chunks::<3>()
        .0
        .iter()
        .any(|ids| {
            let tri = ids.map(|i| position(&vertices[range.vertices.start as usize + i as usize]));
            if (0..3).any(|a| {
                tri.iter().map(|q| q[a]).fold(f64::INFINITY, f64::min) > p[a] + RADIUS
                    || tri.iter().map(|q| q[a]).fold(f64::NEG_INFINITY, f64::max) < p[a] - RADIUS
            }) {
                return false;
            }
            distance_triangle(p, tri) <= RADIUS * RADIUS
        })
}
