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
            (-0.333, -0.309, 0.065, 0.222, 0.051),
            (-0.262, -0.317, 0.054, 0.212, 0.048),
            (-0.219, -0.324, 0.044, 0.188, 0.035),
            (-0.165, -0.329, 0.048, 0.184, 0.041),
            (-0.125, -0.332, 0.043, 0.168, 0.036),
            (-0.066, -0.335, 0.034, 0.135, 0.029),
            (-0.036, -0.336, 0.034, 0.127, 0.030),
            (-0.010, -0.330, 0.037, 0.122, 0.033),
            (0.023, -0.316, 0.047, 0.130, 0.043),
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
            (-0.253, 0.667, 0.038, 0.208, 0.030),
            (-0.193, 0.663, 0.050, 0.241, 0.046),
            (-0.087, 0.658, 0.055, 0.254, 0.052),
            (0.056, 0.643, 0.064, 0.256, 0.060),
            (0.168, 0.630, 0.069, 0.254, 0.065),
            (0.232, 0.632, 0.058, 0.249, 0.055),
            (0.266, 0.641, 0.045, 0.244, 0.042),
            (0.282, 0.644, 0.023, 0.228, 0.020),
        ];
        self.pad(&back, FABRIC);
        self.pad(&pan, CUSHION);
        // Base plate, bellows and seat height controls on the aisle side.
        self.block(
            vec3(-0.054, -1.167, 0.),
            vec3(0.394, 0.025, 0.423),
            DARK,
            SEAL,
        );
        self.block(
            vec3(-0.058, -0.96, 0.),
            vec3(0.282, 0.389, 0.286),
            BLACK,
            VINYL,
        );
        self.block(
            vec3(-0.053, -0.736, 0.),
            vec3(0.411, 0.085, 0.408),
            RUBBER,
            SEAL,
        );
        self.block(
            vec3(0.054, -0.696, 0.214),
            vec3(0.306, 0.042, 0.044),
            BLACK,
            VINYL,
        );
        for (x, c) in [(0.085, RED), (0.143, [0.82, 0.48, 0.016])] {
            self.block(vec3(x, -0.693, 0.238), vec3(0.047, 0.017, 0.007), c, SATIN);
        }
        // Folded aisle arm. The moulded cover is wider by the hinge.
        // Both pivot and stowed tip clear the driver and the desk.
        self.place(vec3(-0.188, -0.369, 0.265), Quat::from_rotation_z(1.448));
        self.turned(
            vec3(0., 0., -0.096),
            Vec3::Z,
            &[
                (0., 0.042, DARK, SEAL),
                (0.040, 0.042, BLACK, VINYL),
                (0.054, 0.035, GRAPHITE, VINYL),
                (0.124, 0.035, BLACK, VINYL),
                (0.128, 0.028, DARK, SEAL),
                (0.128, 0., DARK, SEAL),
            ],
            16,
        );
        let arm = [
            (-0.055, 0.0, 0.011, 0.015, 0.008),
            (-0.048, 0.0, 0.029, 0.026, 0.008),
            (-0.016, -0.001, 0.043, 0.031, 0.011),
            (0.019, -0.002, 0.048, 0.034, 0.012),
            (0.103, -0.006, 0.052, 0.034, 0.012),
            (0.325, -0.009, 0.053, 0.033, 0.012),
            (0.374, -0.011, 0.052, 0.033, 0.015),
            (0.403, -0.013, 0.044, 0.032, 0.013),
            (0.417, -0.014, 0.042, 0.032, 0.011),
            (0.427, -0.015, 0.040, 0.030, 0.009),
            (0.431, -0.015, 0.035, 0.026, 0.007),
        ];
        self.pad(&arm, ARM_REST);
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
            let curve = if pan { -0.48 } else { 0.38 };
            orient(x + arc + curve * bow, y - 0.44 * bow, z)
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
                assert!(at.y < view::SEATED.y - 0.09 && at.z > 0.224);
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
