//! One shared two-posture passenger. Form the knees, elbows and wrists in
//! each pose rather than sinking standing people through the wooden seats.
use super::*;

const COAT: f32 = 0.;
const TROUSERS: f32 = 1.;
const BOOT: f32 = 2.;
const HAND: f32 = 3.;
const HEAD: f32 = 4.;
const COLLAR: f32 = 5.;

// x, y, lateral, pitch of cross section in the fore-aft plane
type Section = [f32; 4];
struct Row {
    a: Section,
    b: Section,
    x: f32,
    z: f32,
    slope: f32,
    shade: f32,
}
fn row(a: Section, b: Section, x: f32, z: f32, slope: f32, shade: f32) -> Row {
    Row {
        a,
        b,
        x,
        z,
        slope,
        shade,
    }
}
fn upper(x: f32, y: f32, r: f32, w: f32, slope: f32, shade: f32) -> Row {
    row(
        [x, y, 0., 0.],
        [x + 0.026, y + 0.877, 0., 0.],
        r,
        w,
        slope,
        shade,
    )
}
fn oct(n: Vec3) -> [f32; 2] {
    let q = n / n.abs().element_sum();
    if q.z < 0. {
        [
            (1. - q.y.abs()) * q.x.signum(),
            (1. - q.x.abs()) * q.y.signum(),
        ]
    } else {
        [q.x, q.y]
    }
}
impl Mesh<'_> {
    fn tailor(&mut self, style: f32, count: u16, rings: &[Row]) {
        for (i, r) in rings.iter().enumerate() {
            let base = self.n as u16;
            for k in 0..count {
                let (s, c) = (TAU * k as f32 / count as f32).sin_cos();
                let section = |[x, y, z, phi]: Section| {
                    let q = Quat::from_rotation_z(phi);
                    let a = q * vec3(c * r.x, 0., s * r.z);
                    let n = q * vec3(c * r.z, r.slope * r.z, s * r.x).normalize();
                    (a + vec3(x, y, z), n)
                };
                let (p, n) = section(r.a);
                let (b, m) = section(r.b);
                self.vertex(p, n, [style, r.shade, c], 256, oct(m), b.to_array());
            }
            if i != 0 {
                for k in 0..count {
                    let a = base + k;
                    let b = base + (k + 1) % count;
                    self.emit(&[a - count, a, b, b, b - count, a - count]);
                }
            }
        }
    }

    pub(super) fn traveller(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        self.tailor(
            COAT,
            10,
            &[
                upper(-0.023, 0.024, 0.115, 0.139, -1., 0.48),
                upper(-0.032, 0.114, 0.139, 0.174, -0.14, 0.74),
                upper(-0.042, 0.275, 0.126, 0.159, 0., 0.77),
                upper(-0.057, 0.425, 0.142, 0.182, -0.14, 0.88),
                upper(-0.057, 0.540, 0.124, 0.198, 0.39, 1.),
                upper(-0.055, 0.595, 0.086, 0.129, 1.82, 0.81),
                upper(-0.049, 0.598, 0.034, 0.064, 3., 0.46),
            ],
        );
        self.tailor(
            COLLAR,
            8,
            &[
                upper(-0.048, 0.558, 0.109, 0.127, -0.35, 0.47),
                upper(-0.045, 0.603, 0.107, 0.118, 0.10, 0.9),
                upper(-0.040, 0.637, 0.091, 0.092, 0.8, 0.78),
                upper(-0.036, 0.644, 0.064, 0.06, 2., 0.52),
            ],
        );
        self.tailor(
            HEAD,
            10,
            &[
                upper(-0.031, 0.610, 0.062, 0.058, -0.12, 0.64),
                upper(-0.021, 0.651, 0.073, 0.060, -0.62, 0.76),
                upper(-0.005, 0.676, 0.084, 0.067, -0.64, 0.88),
                upper(-0.012, 0.728, 0.110, 0.085, -0.05, 1.),
                upper(-0.026, 0.793, 0.105, 0.087, 0.19, 1.),
                upper(-0.032, 0.840, 0.082, 0.070, 1., 1.),
                upper(-0.034, 0.866, 0.048, 0.045, 2., 1.),
                upper(-0.033, 0.872, 0.003, 0.003, 8., 1.),
            ],
        );
        for side in [-1., 1.] {
            let z = side * 0.09;
            let f = side * 0.118;
            self.tailor(
                BOOT,
                6,
                &[
                    row(
                        [0.390, -0.422, z, 0.],
                        [0.044, 0., f, 0.],
                        0.134,
                        0.052,
                        -0.3,
                        0.44,
                    ),
                    row(
                        [0.387, -0.396, z, 0.],
                        [0.041, 0.026, f, 0.],
                        0.131,
                        0.056,
                        0.12,
                        0.90,
                    ),
                    row(
                        [0.360, -0.352, z, 0.],
                        [0.014, 0.070, f, 0.],
                        0.085,
                        0.055,
                        0.65,
                        1.,
                    ),
                    row(
                        [0.341, -0.321, z, 0.],
                        [-0.005, 0.101, f, 0.],
                        0.048,
                        0.046,
                        1.,
                        0.62,
                    ),
                ],
            );
            self.tailor(
                TROUSERS,
                6,
                &[
                    row(
                        [0.344, -0.359, z, 0.],
                        [0., 0.063, f, 0.],
                        0.071,
                        0.063,
                        0.,
                        0.39,
                    ),
                    row(
                        [0.365, -0.157, z, 0.],
                        [0.002, 0.300, f, 0.],
                        0.076,
                        0.071,
                        0.,
                        0.72,
                    ),
                    row(
                        [0.389, 0.015, z, 0.27],
                        [0.025, 0.498, side * 0.098, 0.],
                        0.085,
                        0.066,
                        0.,
                        0.76,
                    ),
                    row(
                        [0.352, 0.083, z, 1.20],
                        [0.021, 0.591, z, 0.],
                        0.082,
                        0.071,
                        0.,
                        0.94,
                    ),
                    row(
                        [0.177, 0.075, z, 1.57],
                        [0., 0.771, z, 0.],
                        0.088,
                        0.074,
                        0.,
                        0.69,
                    ),
                    row(
                        [-0.007, 0.087, z, 1.57],
                        [0., 0.951, z, 0.],
                        0.081,
                        0.075,
                        0.,
                        0.46,
                    ),
                ],
            );
            let e = 0.166 * side;
            self.tailor(
                COAT,
                6,
                &[
                    row(
                        [0.199, 0.178, side * 0.089, 1.4],
                        [0.078, 0.872, e, 0.51],
                        0.049,
                        0.046,
                        0.,
                        0.68,
                    ),
                    row(
                        [0.089, 0.181, 0.122 * side, 1.4],
                        [0.054, 0.999, e, 0.18],
                        0.060,
                        0.059,
                        0.,
                        0.94,
                    ),
                    row(
                        [-0.029, 0.21, e, 0.69],
                        [0.022, 1.118, e, 0.04],
                        0.069,
                        0.055,
                        0.,
                        0.79,
                    ),
                    row(
                        [-0.051, 0.373, e, 0.],
                        [-0.013, 1.266, e, 0.],
                        0.070,
                        0.058,
                        0.,
                        1.,
                    ),
                    row(
                        [-0.06, 0.511, e, 0.],
                        [-0.03, 1.393, e, 0.],
                        0.075,
                        0.058,
                        0.24,
                        1.,
                    ),
                    row(
                        [-0.051, 0.552, 0.152 * side, 0.],
                        [-0.029, 1.433, 0.152 * side, 0.],
                        0.042,
                        0.039,
                        1.52,
                        1.,
                    ),
                    row(
                        [-0.045, 0.563, 0.126 * side, 0.],
                        [-0.019, 1.44, 0.126 * side, 0.],
                        0.014,
                        0.017,
                        3.,
                        0.87,
                    ),
                ],
            );
            self.tailor(
                HAND,
                5,
                &[
                    row(
                        [0.288, 0.162, side * 0.052, 1.4],
                        [0.10, 0.786, e, 0.18],
                        0.018,
                        0.027,
                        -1.,
                        0.72,
                    ),
                    row(
                        [0.235, 0.169, side * 0.070, 1.4],
                        [0.09, 0.828, e, 0.18],
                        0.025,
                        0.042,
                        -0.13,
                        0.91,
                    ),
                    row(
                        [0.188, 0.18, side * 0.089, 1.4],
                        [0.074, 0.89, e, 0.18],
                        0.029,
                        0.032,
                        0.,
                        0.46,
                    ),
                ],
            );
        }
    }
}
