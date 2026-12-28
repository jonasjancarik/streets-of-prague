//! Close mirror housings and their bent tubular brackets. The camera overlay
//! uses the same face and driver datum. No extra models or draw calls.
use super::*;

const HOUSING: u32 = 69;
const SILVER: u32 = 70;

impl Mesh<'_> {
    pub(super) fn wings(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        for side in 0..2 {
            let sign = if side == 0 { -1. } else { 1. };
            let at = |u, v| wing(side, u, v).as_vec3();
            let centre = at(0.5, 0.5);
            let across = (at(1., 0.5) - centre).normalize();
            let up = (at(0.5, 0.) - centre).normalize();
            let face = across.cross(up).normalize();
            let back = centre - face * 0.071;

            // Sweep a slim tapered housing between two round-corner rims.
            // Twelve points give four straight edges and eight corner arcs.
            let rim = |i: usize| {
                let quadrant = (i % 12) / 3;
                let sector = (i % 3) as f32 * 0.5;
                let (s, c) = ((quadrant as f32 + sector) * FRAC_PI_2).sin_cos();
                let x = if quadrant == 0 || quadrant == 3 {
                    0.06
                } else {
                    -0.06
                };
                let y = if quadrant < 2 { 0.129 } else { -0.129 };
                let normal = across * c + up * s;
                let offset = across * x + up * y + normal * 0.023;
                (centre + offset - face * 0.002, back + offset * 0.85, normal)
            };
            for i in 0..12 {
                let (a, b, n) = rim(i);
                let (c, d, m) = rim(i + 1);
                for (p, q) in [(a, n), (b, n), (d, m), (d, m), (c, m), (a, n)] {
                    let axial = (centre - p).dot(face);
                    self.vertex(
                        p,
                        (q - face * axial * 5.).normalize(),
                        RUBBER,
                        HOUSING,
                        [axial, 0.],
                        [0.; 3],
                    );
                }
                for p in [back, d, b] {
                    self.vertex(p, -face, RUBBER, HOUSING, [0.071, 0.], [0.; 3]);
                }
                for p in [centre - face * 0.002, a, c] {
                    let r = p - centre;
                    self.vertex(
                        p,
                        face,
                        BLACK,
                        SILVER,
                        [r.dot(across) / 0.158 + 0.5, 0.5 - r.dot(up) / 0.294],
                        [0.; 3],
                    );
                }
            }

            // Upper hinge, elbow and tapered neck. Sweep one continuous
            // profile so the inside of the elbow is never a pair of open ends.
            let z = 0.34 + sign * 1.39;
            let swivel = centre + up * 0.124 - face * 0.037;
            let rings = [
                (vec3(0.661, 0.565, 0.34 + sign * 1.04), 0., 0.026),
                (vec3(0.636, 0.565, z - sign * 0.053), 0.18, 0.018),
                (vec3(swivel.x, 0.536, swivel.z), 1.25, 0.021),
                (swivel, FRAC_PI_2, 0.026),
            ];
            let spoke = |ring: usize, j: usize| {
                let (at, bend, r) = rings[ring];
                let (s, c) = (j as f32 * TAU / 8.).sin_cos();
                let n = vec3(c, s * bend.cos(), sign * s * bend.sin());
                (at + n * r, n)
            };
            for k in 0..3 {
                for j in 0..8 {
                    let x = spoke(k, j);
                    let y = spoke(k, j + 1);
                    let u = spoke(k + 1, j);
                    let v = spoke(k + 1, j + 1);
                    let mut strip = [x, y, v, v, u, x];
                    if sign < 0. {
                        strip.reverse();
                    }
                    for (p, n) in strip {
                        self.vertex(p, n, BLACK, HOUSING, [0., 0.], [0.; 3]);
                    }
                }
            }
        }
    }
}
