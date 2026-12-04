//! Borrowed actual small-boat camera volume; no standing-floor or actor mover.
use sop_core::{Camera, boats, play::Ground};
use sop_world::models::boats::Prepared;
pub struct View<'a, G> {
    pub(super) world: &'a G,
    pub(super) owner: &'a boats::State,
    pub(super) model: &'a Prepared,
    pub(super) base: f64,
}
impl<G: Ground> View<'_, G> {
    pub fn blocked(&self, p: [f64; 3]) -> bool {
        if crate::native_ferry_camera::surface_blocked(self.world, p) {
            return true;
        }
        for (i, b) in self.owner.list.iter().enumerate() {
            if !b.live {
                continue;
            }
            let Some(z) = b.z else { continue };
            let bob = b.kind.spec().bob;
            let root = glam::DMat4::from_translation(glam::DVec3::new(
                b.x,
                z + bob * (b.phase * 1.4).sin(),
                -b.y,
            )) * glam::DMat4::from_euler(
                glam::EulerRot::YXZ,
                b.h,
                bob * 0.6 * (b.phase * 1.1 + 1.).sin(),
                bob * 0.4 * (b.phase * 0.9 + 2.).sin(),
            );
            let page = self.model.metadata.boats[i].street;
            if crate::native_ferry_camera::page_blocked(
                &self.model.vertices,
                &self.model.indices,
                &self.model.ranges[page],
                self.model.metadata.models[page].bounds,
                root,
                p,
            ) {
                return true;
            }
        }
        false
    }
    pub fn clamp(&self, mut camera: Camera) -> Option<Camera> {
        if !self.blocked(camera.eye) {
            return Some(camera);
        }
        let b = self.owner.list.get(self.owner.me?.0)?;
        let start = glam::DVec3::new(b.x, self.base + 1.75, -b.y);
        if self.blocked(start.to_array()) {
            return None;
        }
        let end = glam::DVec3::from_array(camera.eye);
        let length = start.distance(end);
        if !length.is_finite() || length > 20. {
            return None;
        }
        let mut clear = start;
        let n = (length / 0.1).ceil().max(1.) as usize;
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
impl<G: Ground> Ground for View<'_, G> {
    fn height(&self, x: f64, y: f64) -> f64 {
        self.world.height(x, y)
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.blocked([x, self.base + 1.75, -y])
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
