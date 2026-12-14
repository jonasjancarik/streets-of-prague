//! Source carOutline.ts restricted to fragments that survived the crown
//! material's discard and the opaque depth test. Intersect the actual
//! camera ray with the roof plane of the published vehicle transform.
use glam::DVec3;
use sop_core::presentation::Transform;

#[derive(Clone, Copy, Debug)]
pub struct CarOutline([[f32; 4]; 4]);
impl CarOutline {
    pub fn from_pose(
        pose: Transform,
        eye: [f64; 3],
        [length, width, height]: [f64; 3],
    ) -> Option<Self> {
        if ![length, width, height]
            .into_iter()
            .all(|n| n.is_finite() && n > 0.)
        {
            return None;
        }
        let m = pose.render_matrix_f64();
        let eye = DVec3::from_array(eye);
        let roof = m.transform_point3(DVec3::Y * height);
        let up = m.y_axis.truncate();
        let delta = roof - eye;
        let h = up.dot(delta);
        // Edge-on has no projected area. A rolled car facing away from the
        // camera is back-culled by the original single-sided ShapeGeometry.
        if !h.is_finite() || h >= -1.0e-6 {
            return None;
        }
        let axis = |v: DVec3| v.extend(-v.dot(delta)).as_vec4().to_array();
        let rows = [
            eye.extend(1.).as_vec4().to_array(),
            (up / h).extend(0.).as_vec4().to_array(),
            axis(m.x_axis.truncate() / length),
            axis(m.z_axis.truncate() / width),
        ];
        rows.iter()
            .flatten()
            .all(|v| v.is_finite())
            .then_some(Self(rows))
    }
    pub(super) fn write(value: Option<Self>, target: &mut [f32]) {
        if let Some(Self(rows)) = value {
            target.copy_from_slice(bytemuck::cast_slice(&rows));
        } else {
            target.fill(0.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    #[test]
    fn actual_roof_projection_distinguishes_heading_depth_and_centre() {
        let pose = Transform {
            origin: [120., -80., 7.],
            axes: [[0., 1., 0.], [-1., 0., 0.], [0., 0., 1.]],
        };
        let eye = [121., 109., 85.];
        let CarOutline(rows) = CarOutline::from_pose(pose, eye, [4., 2., 2.]).unwrap();
        let eye = Vec3::from_array(eye.map(|v| v as f32));
        let intersects = |local: [f64; 3], t: f32| {
            let p = pose
                .render_matrix_f64()
                .transform_point3(DVec3::from_array(local))
                .as_vec3();
            let ray = (p - eye) * t;
            let xyz = |v: [f32; 4]| Vec3::new(v[0], v[1], v[2]);
            let depth = ray.dot(xyz(rows[1]));
            let coord = |row: [f32; 4]| ray.dot(xyz(row)) / depth + row[3];
            let (x, z) = (coord(rows[2]), coord(rows[3]).abs());
            let inside = |x: f32, y: f32| {
                x.abs() <= 0.5
                    && y <= 0.5
                    && 0.14 * (y - 0.5) + 0.23 * (x - 0.36) <= 0.
                    && 0.07 * (y - 0.5) - 0.10 * (x + 0.43) <= 0.
            };
            depth > 0. && depth < 1. && inside(x, z) && !inside(x / 0.91, z / 0.81)
        };
        assert!(intersects([0., 2., 0.9], 0.7));
        assert!(intersects([1.92, 2., 0.], 0.9));
        assert!(!intersects([1.92, 2., 0.8], 0.9));
        assert!(intersects([-1.92, 2., 0.8], 0.9));
        assert!(!intersects([0., 2., 0.9], 1.1));
        assert!(!intersects([0., 2., 0.], 0.5));
        assert!(CarOutline::from_pose(pose, [120., 8., 80.], [4., 2., 2.]).is_none());
    }
}
