//! Continuous upholstered back, lumbar support and seat pan for the
//! staffed car. See the 9326 view from the door and the 2021 seatback.
use super::*;

const FABRIC: u32 = 87;
const CUSHION: u32 = 89;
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
            (-0.010, -0.330, 0.037, 0.135, 0.033),
            (0.023, -0.319, 0.047, 0.151, 0.043),
            (0.070, -0.304, 0.056, 0.158, 0.049),
            (0.144, -0.292, 0.057, 0.151, 0.048),
            (0.158, -0.290, 0.053, 0.146, 0.045),
            (0.172, -0.289, 0.045, 0.141, 0.040),
            (0.182, -0.288, 0.031, 0.131, 0.027),
            (0.186, -0.286, 0.013, 0.116, 0.010),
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
        self.pad(&back, false);
        self.pad(&pan, true);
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
        // Folded aisle arm. Keep the narrow padded edge below the eye
        // when turning and the hinge to the right of the picked grip.
        self.place(vec3(-0.190, -0.516, 0.253), Quat::from_rotation_z(1.40));
        self.block(vec3(0.168, 0., 0.), vec3(0.377, 0.074, 0.058), BLACK, VINYL);
        self.block(
            vec3(0.168, 0.040, 0.),
            vec3(0.36, 0.03, 0.067),
            GRAPHITE,
            VINYL,
        );
        self.block(
            vec3(0.349, 0.009, 0.),
            vec3(0.026, 0.092, 0.063),
            DARK,
            SEAL,
        );
        self.tube(
            vec3(0., 0., -0.072),
            vec3(0., 0., 0.031),
            0.038,
            DARK,
            VINYL,
            12,
        );
        self.place(Vec3::ZERO, Quat::IDENTITY);
    }

    fn pad(&mut self, section: &[(f32, f32, f32, f32, f32)], pan: bool) {
        let surface = if pan { CUSHION } else { FABRIC };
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
            let bow = z * z;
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
                self.vertex(p, n, DARK, surface, [p.z, p.y], [0.; 3])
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
                    [0., y],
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
