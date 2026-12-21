//! Placing vertices from the eye, for families drawn far from the city's origin.
//! Surfaces that lie on one another must both be placed this way, or neither.

/// `eye_offset` and `eye_clip`; put it in front of the shader that calls them.
pub const WGSL: &str = include_str!("../../../shaders/eye_relative.wgsl");

#[cfg(test)]
mod tests {
    use glam::{DMat4, DVec3, DVec4, Mat4, Vec3, Vec4};

    /// Spread of the depth error over a poster column, in metres at its distance.
    fn spread(model: Mat4, eye: DVec3, clip: impl Fn(Mat4, Vec3) -> Vec4) -> f64 {
        let target = model.w_axis.truncate().as_dvec3() + DVec3::Y * 1.7;
        let view = (DMat4::perspective_rh(0.96, 1.6, 0.2, 6000.) * DMat4::look_at_rh(eye, target, DVec3::Y)).as_mat4();
        let distance = eye.distance(target);
        let errors = (0..240).map(|i| {
            let a = f64::from(i) * 0.7;
            let p = DVec3::new(0.6 * a.cos(), 0.3 + f64::from(i % 27) * 0.1, 0.6 * a.sin()).as_vec3();
            let exact: DVec4 = view.as_dmat4() * (model.as_dmat4() * p.as_dvec3().extend(1.));
            let got = clip(view, p);
            (f64::from(got.z / got.w) - exact.z / exact.w) * distance * distance / 0.2
        });
        let (low, high) = errors.fold((f64::MAX, f64::MIN), |(l, h), e| (l.min(e), h.max(e)));
        high - low
    }

    #[test]
    fn depth_holds_across_the_city() {
        let (mut plain, mut relative) = (0f64, 0f64);
        for turn in 0..12 {
            let a = f64::from(turn) * 0.53;
            let model = Mat4::from_rotation_translation(glam::Quat::from_rotation_y(a as f32), Vec3::new(-4154.6, 9.09, -2505.7));
            let eye = model.w_axis.truncate().as_dvec3() + DVec3::new(8. * a.cos(), 1.65, 8. * a.sin());
            let e = eye.as_vec3();
            plain = plain.max(spread(model, eye, |view, p| view * (model * p.extend(1.))));
            relative = relative.max(spread(model, eye, |view, p| {
                let near = (model * p.extend(0.)).truncate() + (model.w_axis.truncate() - e);
                view * near.extend(0.) + view * e.extend(1.)
            }));
        }
        assert!(relative < 0.008, "{relative} m");
        assert!(plain > 0.012, "the plain product is good enough now: {plain} m");
    }
}
