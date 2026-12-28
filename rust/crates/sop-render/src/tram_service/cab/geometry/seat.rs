//! The stock driver's chair ends at shoulder height. Continue the padded
//! back into a narrower, raised head support. One continuous sewn cover
//! instead of overlapping the glazing with a second copy of the chair.
use super::*;

const FABRIC: u32 = 87;
const STEPS: usize = 6;
const N: usize = 4 * (STEPS + 1);

impl Mesh<'_> {
    pub(super) fn seat(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        // Height, centre along the car, half depth, half width, radius.
        // Match the existing back at rail height 1.64 m. The head cushion
        // bends slightly forward. Its front stays behind the seated eye.
        let section = [
            (-0.25, -0.319, 0.026, 0.168, 0.020),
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
        let ring = |i: usize, j: usize| {
            let (y, x, depth, width, radius) = section[i];
            let quadrant = j / (STEPS + 1);
            let f = (j % (STEPS + 1)) as f32 / STEPS as f32;
            let (sn, cs) = ((quadrant as f32 + f) * FRAC_PI_2).sin_cos();
            let side = if quadrant < 2 { 1. } else { -1. };
            let face = if quadrant == 0 || quadrant == 3 {
                1.
            } else {
                -1.
            };
            let z = (width - radius) * side + radius * sn;
            let bow = z * z;
            vec3(
                x + (depth - radius) * face + radius * cs + 0.38 * bow,
                y - 0.44 * bow,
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
                self.vertex(p, n, DARK, FABRIC, [p.z, p.y], [0.; 3])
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
                    vec3(x, y, 0.),
                    if top { Vec3::Y } else { -Vec3::Y },
                    DARK,
                    FABRIC,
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
