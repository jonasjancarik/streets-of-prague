//! Close-range additions to existing furniture. Reuse the accepted pose of
//! every basket, including its body override if it was knocked over.
use super::{Frame, Status, detail::Writer, paving, rubbish};
use glam::{Mat4, Vec3};
mod basket;
mod bowl;

const LIMIT: usize = 48;
const BOWL_BOUNDS: [[f32; 3]; 2] = [[-0.04, 0.07, -0.12], [0.36, 1.08, 0.12]];
pub(super) const BYTES: usize = (basket::TRIANGLES + bowl::TRIANGLES) as usize * 3 * 44;
pub(super) fn ranges() -> [(u32, u32); 2] {
    let start = ((sop_world::furniture_placement::models::BYTES + rubbish::BYTES) / 44) as u32 + 6;
    [
        (start, basket::TRIANGLES * 3),
        (start + basket::TRIANGLES * 3, bowl::TRIANGLES * 3),
    ]
}
pub(super) fn append(bytes: &mut Vec<u8>) {
    let mut writer = Writer(bytes);
    basket::append(&mut writer);
    bowl::append(&mut writer);
}

impl Frame {
    pub(super) fn prepare_fittings(&mut self, camera: &crate::CameraUniform, status: &mut Status) {
        if !status.street {
            return;
        }
        let eye = Vec3::from_slice(&camera.eye);
        let clip = Mat4::from_cols_array_2d(&camera.view_projection);
        let limit = (self.paving.len() + LIMIT).min(paving::CAPACITY);
        let mut add = |poses: &mut Vec<[f32; 16]>, mut m: [f32; 16], kind: usize| {
            // Use the spare affine row for the two material IDs following
            // the five pavement materials in bins.wgsl.
            m[3] = 49. + kind as f32;
            poses.push(m);
            status.fittings_visible[kind] += 1;
            status.street_visible += 1;
        };
        // The basket is already frustum tested. Never rescan its home tile,
        // since a rolling bin can outlive that tile's GPU page.
        for &pose in &self.next {
            if Vec3::from_slice(&pose[3]).distance_squared(eye) < 24. * 24. {
                if self.paving.len() == limit {
                    return;
                }
                add(&mut self.paving, bytemuck::cast(pose), 0);
            }
        }
        for pin in &self.next_pins {
            for m in pin.receipt.drinking_bowls() {
                if self.paving.len() == limit {
                    return;
                }
                if Vec3::from_slice(&m[12..]).distance_squared(eye) < 34. * 34.
                    && crate::city_cars::visible(BOWL_BOUNDS, clip * Mat4::from_cols_array(m))
                {
                    add(&mut self.paving, *m, 1);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fitting_ranges_join_the_pavement_bank_with_finite_normals_and_conservative_bounds() {
        let mut bytes = Vec::new();
        append(&mut bytes);
        assert_eq!(bytes.len(), BYTES);
        let [(first, n), (second, m)] = ranges();
        let (last, count) = rubbish::ranges().last().unwrap();
        assert_eq!(first, last + count);
        assert_eq!(second, first + n);
        assert_eq!(
            (second + m) as usize * 44,
            super::super::street::BUFFER as usize
        );
        for (i, v) in bytes.chunks_exact(44).enumerate() {
            let p = bytemuck::pod_read_unaligned::<[f32; 11]>(v);
            assert!(p.iter().all(|v| v.is_finite()), "vertex {i} {p:?}");
            assert!((Vec3::from_slice(&p[3..]).length() - 1.).abs() < 1e-5);
            if i < n as usize {
                assert!(p[0].hypot(p[2]) < 0.280 && (0.54..0.82).contains(&p[1]));
            } else {
                for j in 0..3 {
                    assert!((BOWL_BOUNDS[0][j]..=BOWL_BOUNDS[1][j]).contains(&p[j]));
                }
            }
        }
    }
}
