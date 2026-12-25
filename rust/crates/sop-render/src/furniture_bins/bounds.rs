/// Bound the entire immutable receipt, including tilted and sheared models.
/// Leave unproven transforms on the ordinary path.
pub(super) type Bounds = [[f32; 3]; 2];
pub(super) fn group(rows: impl Iterator<Item = ([f32; 16], Bounds)>) -> Option<Bounds> {
    use glam::{Mat4, Vec3};
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = -lo;
    for (m, [a, b]) in rows {
        if [m[3], m[7], m[11], m[15]] != [0., 0., 0., 1.] {
            return None;
        }
        let transform = Mat4::from_cols_array(&m);
        for x in [a[0], b[0]] {
            for y in [a[1], b[1]] {
                for z in [a[2], b[2]] {
                    let p = transform.transform_point3(Vec3::new(x, y, z));
                    if !p.is_finite() {
                        return None;
                    }
                    lo = lo.min(p);
                    hi = hi.max(p);
                }
            }
        }
    }
    let pad = Vec3::splat(1.);
    lo.is_finite()
        .then(|| [(lo - pad).to_array(), (hi + pad).to_array()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_sheared_and_translated_models() {
        let cube = [[-1.; 3], [1.; 3]];
        let mut shear = glam::Mat4::IDENTITY;
        shear.y_axis.x = -3.;
        let moved = glam::Mat4::from_translation(glam::vec3(9., 2., -5.));
        let [lo, hi] = group(
            [shear, moved]
                .into_iter()
                .map(|m| (m.to_cols_array(), cube)),
        )
        .unwrap();
        assert!(lo[0] <= -4. && hi[0] >= 10.);
        assert!(lo[2] <= -6. && hi[1] >= 3.);
    }

    #[test]
    fn uncertain_groups_fall_back_to_individual_checks() {
        assert_eq!(group(std::iter::empty()), None);
        for index in [3, 12] {
            let mut m = glam::Mat4::IDENTITY.to_cols_array();
            m[index] = if index == 3 { 1. } else { f32::NAN };
            assert_eq!(group(std::iter::once((m, [[0.; 3], [1.; 3]]))), None);
        }
    }
}
