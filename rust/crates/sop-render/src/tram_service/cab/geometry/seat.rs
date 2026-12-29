//! Continuous upholstered back, lumbar support and seat pan for the
//! staffed car. See the 9326 view from the door and the 2021 seatback.
use super::*;

const FABRIC: u32 = 87;
const CUSHION: u32 = 89;
const ARM_REST: u32 = 228;
const N: usize = 24;

impl Mesh<'_> {
    pub(super) fn seat(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        // Height, centre along the car, half depth, half width, radius.
        // The tall head cushion tips forward but clears the driving eye.
        let back = [
            (-0.684, -0.262, 0.043, 0.183, 0.034),
            (-0.568, -0.270, 0.074, 0.218, 0.048),
            (-0.502, -0.275, 0.090, 0.235, 0.052),
            (-0.431, -0.288, 0.085, 0.243, 0.054),
            (-0.333, -0.293, 0.062, 0.243, 0.047),
            (-0.262, -0.298, 0.062, 0.243, 0.051),
            (-0.219, -0.303, 0.061, 0.241, 0.043),
            (-0.165, -0.310, 0.060, 0.239, 0.045),
            (-0.116, -0.310, 0.058, 0.239, 0.045),
            (-0.052, -0.311, 0.059, 0.239, 0.045),
            (0.002, -0.312, 0.060, 0.229, 0.043),
            (0.024, -0.305, 0.060, 0.202, 0.042),
            (0.042, -0.303, 0.059, 0.171, 0.040),
            (0.070, -0.297, 0.055, 0.134, 0.046),
            (0.144, -0.284, 0.056, 0.125, 0.043),
            (0.158, -0.282, 0.053, 0.120, 0.040),
            (0.172, -0.281, 0.045, 0.112, 0.037),
            (0.182, -0.280, 0.032, 0.104, 0.026),
            (0.186, -0.278, 0.012, 0.091, 0.010),
        ];
        // Longitudinal stations run forward. Raise the bolsters and
        // roll the front lip over the spring box above the pedestal.
        let pan = [
            (-0.253, 0.636, 0.038, 0.208, 0.030),
            (-0.193, 0.632, 0.050, 0.241, 0.046),
            (-0.087, 0.627, 0.055, 0.254, 0.052),
            (0.083, 0.612, 0.064, 0.256, 0.060),
            (0.219, 0.599, 0.069, 0.254, 0.065),
            (0.303, 0.601, 0.058, 0.249, 0.055),
            (0.350, 0.610, 0.045, 0.244, 0.042),
            (0.371, 0.613, 0.023, 0.228, 0.020),
        ];
        // Fixed foot, then one telescoping column. Only the top edge of
        // the column follows the box. All dimensions in metres.
        self.block(
            vec3(-0.054, -1.167, 0.),
            vec3(0.394, 0.025, 0.423),
            DARK,
            SEAL,
        );
        let moving = self.n;
        self.block(
            vec3(-0.058, -0.944, 0.),
            vec3(0.282, 0.426, 0.286),
            BLACK,
            VINYL,
        );
        for y in [-0.796, -0.826, -0.856, -0.886, -0.916, -0.946] {
            self.block(vec3(-0.058, y, 0.), vec3(0.319, 0.023, 0.318), RUBBER, SEAL);
        }
        self.pad(&back, FABRIC);
        self.pad(&pan, CUSHION);
        self.block(
            vec3(-0.026, -0.705, 0.),
            vec3(0.435, 0.116, 0.408),
            RUBBER,
            SEAL,
        );
        self.block(
            vec3(0.076, -0.664, 0.225),
            vec3(0.309, 0.066, 0.051),
            BLACK,
            VINYL,
        );
        for (button, c) in [
            (Button::SeatLower, RED),
            (Button::SeatRaise, [0.82, 0.48, 0.016]),
        ] {
            let at = seat_tab(button == Button::SeatRaise);
            self.block(at - Vec3::Z * 0.010, vec3(0.054, 0.030, 0.005), DARK, SEAL);
            let start = self.n;
            self.block(at - Vec3::Z * 0.007, vec3(0.047, 0.019, 0.014), c, SATIN);
            for v in &mut self.out[start..self.n] {
                v.opening[0] = (button as u8 + 1) as f32;
            }
        }
        // A short clevis joins the arm pin to the backrest.
        self.block(
            vec3(-0.231, -0.324, 0.193),
            vec3(0.152, 0.078, 0.034),
            BLACK,
            VINYL,
        );
        self.block(
            vec3(-0.208, -0.324, 0.211),
            vec3(0.132, 0.062, 0.009),
            DARK,
            SEAL,
        );
        self.place(ARM_PIN, Quat::from_rotation_z(ARM_UP));
        self.turned(
            vec3(0., 0., -0.114),
            Vec3::Z,
            &[
                (0., 0., DARK, SEAL),
                (0., 0.036, DARK, SEAL),
                (0.046, 0.036, BLACK, VINYL),
                (0.052, 0.033, GRAPHITE, VINYL),
                (0.134, 0.033, BLACK, VINYL),
                (0.141, 0.027, DARK, SEAL),
                (0.141, 0., DARK, SEAL),
            ],
            16,
        );
        let arm = [
            (-0.051, 0.000, 0.009, 0.011, 0.007),
            (-0.046, 0.000, 0.020, 0.022, 0.008),
            (-0.016, -0.001, 0.030, 0.026, 0.008),
            (0.019, -0.002, 0.035, 0.026, 0.009),
            (0.103, -0.003, 0.036, 0.026, 0.010),
            (0.331, -0.008, 0.036, 0.024, 0.009),
            (0.374, -0.011, 0.034, 0.023, 0.009),
            (0.392, -0.013, 0.022, 0.018, 0.008),
            (0.408, -0.013, 0.018, 0.017, 0.007),
            (0.421, -0.013, 0.018, 0.017, 0.006),
            (0.425, -0.013, 0.016, 0.015, 0.005),
        ];
        self.pad(&arm, ARM_REST);
        for v in &mut self.out[moving..self.n] {
            if v.position[1] > -1.1 {
                v.opening[2] = -9.;
            }
        }
        self.place(Vec3::ZERO, Quat::IDENTITY);
    }

    fn pad(&mut self, section: &[(f32, f32, f32, f32, f32)], surface: u32) {
        let pan = surface != FABRIC;
        let orient = |x: f32, y, z| if pan { vec3(y, -x, z) } else { vec3(x, y, z) };
        // Four samples around each corner, then two across the face.
        // Sharing each ring keeps the nap continuous across the seams.
        let ring = |i: usize, j: usize| {
            let (y, x, depth, width, radius) = section[i];
            let quadrant = j / 6;
            let f = (j % 6) as f32 / 3.;
            let (sn, cs) = ((quadrant as f32 + f.min(1.)) * FRAC_PI_2).sin_cos();
            let side = if quadrant < 2 { 1. } else { -1. };
            let face = if quadrant == 0 || quadrant == 3 {
                1.
            } else {
                -1.
            };
            let shift = 1. - 2. * (f - 1.).max(0.);
            let z =
                (width - radius) * side * if quadrant % 2 == 1 { shift } else { 1. } + radius * sn;
            let arc =
                (depth - radius) * face * if quadrant % 2 == 0 { shift } else { 1. } + radius * cs;
            let bow = if surface == ARM_REST { 0. } else { z * z };
            if pan {
                return orient(x + arc - 0.48 * bow, y - 0.44 * bow, z);
            }
            // The side of the seat on 9326 rises behind the folded arm.
            // Roll the shoulder pads forward outside the centre insert.
            // Leave the head cushion and the driver's eyeline alone.
            let span = ((y + 0.48) / 0.25).min((0.102 - y) / 0.079).clamp(0., 1.);
            let edge = ((z.abs() - 0.087) / 0.108).clamp(0., 1.);
            let wrap = span * edge * edge * (3. - 2. * edge);
            let section = arc + 0.38 * bow;
            let face = ((section + 0.018) / 0.06).clamp(0., 1.);
            vec3(
                x + section + (0.008 + 0.049 * face) * wrap,
                y - 0.44 * bow + 0.013 * wrap,
                z,
            )
        };
        let mut last = [0; N];
        for i in 0..section.len() {
            let next: [u16; N] = std::array::from_fn(|j| {
                let p = ring(i, j);
                let across = (ring(i, (j + 1) % N) - p).normalize()
                    + (p - ring(i, (j + N - 1) % N)).normalize();
                let along = ring((i + 1).min(section.len() - 1), j) - ring(i.saturating_sub(1), j);
                let n = along.cross(across).normalize();
                self.vertex(p, n, DARK, surface, [p.z, p.x], [0.; 3])
            });
            if i > 0 {
                for j in 0..N {
                    let k = (j + 1) % N;
                    self.emit(&[last[j], next[j], next[k], next[k], last[k], last[j]]);
                }
            }
            if i == 0 || i + 1 == section.len() {
                let top = i > 0;
                let (y, x, ..) = section[i];
                let mid = self.vertex(
                    orient(x, y, 0.),
                    orient(0., if top { 1. } else { -1. }, 0.),
                    DARK,
                    surface,
                    [0., if pan { y } else { x }],
                    [0.; 3],
                );
                for j in 0..N {
                    let k = (j + 1) % N;
                    let cap = if top {
                        [mid, next[k], next[j]]
                    } else {
                        [mid, next[j], next[k]]
                    };
                    self.emit(&cap);
                }
            }
            last = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folded_pad_and_height_tabs_in_door_view_of_9326() {
        let mut vertices = vec![bytemuck::Zeroable::zeroed(); VERTICES];
        super::super::fill(&mut vertices);
        let mut camera = sop_core::Camera {
            eye: [0.; 3],
            target: [0.; 3],
            up: [0.; 3],
            fov: 55.,
            near: 0.02,
        };
        view::apply(
            &mut camera,
            DMat4::from_translation(view::SEATED),
            view::SIDE,
            0.,
            0.,
        );
        let (p, v) = camera.matrices(1024. / 682.);
        let pixel = |pos: Vec3| {
            let uv = (p * v).project_point3(pos.as_dvec3());
            (512. * (1. + uv.x), 341. * (1. - uv.y))
        };
        let mut tip = [1024_f64, 0., 682., 0.];
        let mut shoulder = 0_f64;
        for v in &vertices[..UNIQUE] {
            if v.glow == FABRIC as f32 {
                let (x, y) = pixel(v.position.into());
                if (490.0..620.).contains(&y) {
                    shoulder = shoulder.max(x);
                }
            }
            if v.glow == ARM_REST as f32 && v.uv[1] >= 0.421 {
                let (x, y) = pixel(v.position.into());
                tip = [tip[0].min(x), tip[1].max(x), tip[2].min(y), tip[3].max(y)];
            }
        }
        assert!(
            (120.0..200.).contains(&shoulder),
            "bolster behind arm {shoulder}"
        );
        eprintln!("tip of armrest 9326 {tip:?}");
        for (a, b) in tip.into_iter().zip([167., 258., 451., 518.]) {
            assert!((a - b).abs() < 18.);
        }
        for (up, x0, y0) in [(false, 407., 592.), (true, 419., 572.)] {
            let (x, y) = pixel(seat_tab(up));
            assert!((x - x0).hypot(y - y0) < 26.);
        }
    }

    #[test]
    fn headrest_is_behind_the_driver_and_leaves_the_wings_clear_in_the_rear_view() {
        let mut vertices = vec![bytemuck::Zeroable::zeroed(); VERTICES];
        super::super::fill(&mut vertices);
        let mut camera = sop_core::Camera {
            eye: [0.; 3],
            target: [0.; 3],
            up: [0.; 3],
            fov: 55.,
            near: 0.02,
        };
        view::apply(
            &mut camera,
            DMat4::from_translation(view::SEATED),
            view::REAR,
            0.,
            0.,
        );
        let (p, v) = camera.matrices(4. / 3.);
        let mut extent = [1280.0_f64, 0., 960.];
        let mut arm = 0;
        for vert in &vertices[..UNIQUE] {
            let at = Vec3::from(vert.position).as_dvec3();
            if vert.glow == ARM_REST as f32 {
                arm += 1;
                assert_eq!(vert.opening[2], -9.);
                assert!(at.y < view::SEATED.y - 0.068 && at.z > 0.254);
                for i in 0..=24 {
                    let rotation = Quat::from_rotation_z(-ARM_SWING * i as f32 / 24.);
                    let q = ARM_PIN + rotation * (at.as_vec3() - ARM_PIN);
                    assert!(q.x < 0.289 && q.y > -0.393 && q.z > 0.254);
                }
                continue;
            }
            if vert.glow != FABRIC as f32 {
                continue;
            }
            assert!(at.x < view::SEATED.x - 0.03);
            let projected = (p * v).project_point3(at);
            let (x, y) = (640. * (1. + projected.x), 480. * (1. - projected.y));
            if y < 800. {
                extent[0] = extent[0].min(x);
                extent[1] = extent[1].max(x);
                extent[2] = extent[2].min(y);
            }
        }
        eprintln!("headrest above y=800 on 1280 x 960 {extent:?}");
        assert!(arm > 0);
        // U7. About 290..975 across at the top and the crest near y=750.
        assert!((extent[0] - 290.).abs() < 85. && (extent[1] - 975.).abs() < 85.);
        assert!((extent[2] - 750.).abs() < 30.);
    }
}
