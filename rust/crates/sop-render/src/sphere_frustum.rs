//! Conservative side planes expanded by an object's bounding radius.
use glam::{Mat4, Vec4};

#[derive(Clone, Copy)]
pub struct SphereFrustum([Vec4; 4]);
impl SphereFrustum {
    pub fn new(matrix: [[f32; 4]; 4], radius: f32) -> Self {
        let m = Mat4::from_cols_array_2d(&matrix);
        let (x, y, w) = (m.row(0), m.row(1), m.row(3));
        // Only reject if wholly outside a side plane. Ignore near/far and
        // keep intersections, including objects straddling the eye plane.
        Self([w + x, w - x, w + y, w - y].map(|mut p| {
            p.w += radius * p.truncate().length();
            p
        }))
    }

    pub(crate) fn intersects(&self, root: Vec4) -> bool {
        !self.0.iter().any(|plane| plane.dot(root) < 0.)
    }

    pub fn intersects_map(&self, point: [f64; 2], height: f64) -> bool {
        let root = Vec4::new(point[0] as f32, height as f32, -point[1] as f32, 1.);
        !root.is_finite() || self.intersects(root)
    }
}
