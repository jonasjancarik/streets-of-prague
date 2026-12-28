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
            let edge = |m: &mut Mesh<'_>, i| {
                let (a, b, n) = rim(i);
                let r = a - centre;
                [
                    m.vertex(a, n, RUBBER, HOUSING, [0.002, 0.], [0.; 3]),
                    m.vertex(
                        b,
                        (n - face * 0.355).normalize(),
                        RUBBER,
                        HOUSING,
                        [0.071, 0.],
                        [0.; 3],
                    ),
                    m.vertex(b, -face, RUBBER, HOUSING, [0.071, 0.], [0.; 3]),
                    m.vertex(
                        a,
                        face,
                        BLACK,
                        SILVER,
                        [r.dot(across) / 0.158 + 0.5, 0.5 - r.dot(up) / 0.294],
                        [0.; 3],
                    ),
                ]
            };
            let rear = self.vertex(back, -face, RUBBER, HOUSING, [0.071, 0.], [0.; 3]);
            let mirror = self.vertex(
                centre - face * 0.002,
                face,
                BLACK,
                SILVER,
                [0.5, 0.5],
                [0.; 3],
            );
            let first = edge(self, 0);
            let mut last = first;
            for i in 1..=12 {
                let next = if i == 12 { first } else { edge(self, i) };
                let [a, b, r, t] = last;
                let [c, d, u, v] = next;
                self.emit(&[a, b, d, d, c, a, rear, u, r, mirror, t, v]);
                last = next;
            }

            // Upper hinge, elbow and tapered neck. Sweep one continuous
            // profile so the inside of the elbow is never a pair of open ends.
            let z = 0.34 + sign * 1.39;
            let swivel = centre + up * 0.124 - face * 0.037;
            let rings = [
                (
                    WINDOW_FRAME + vec3(0.661, 0.565, 0.34 + sign * 1.04),
                    0.,
                    0.026,
                ),
                (
                    WINDOW_FRAME + vec3(0.636, 0.565, z - sign * 0.053),
                    0.18,
                    0.018,
                ),
                (WINDOW_FRAME + vec3(swivel.x, 0.536, swivel.z), 1.25, 0.021),
                (swivel, FRAC_PI_2, 0.026),
            ];
            let spoke = |ring: usize, j: usize| {
                let (at, bend, r) = rings[ring];
                let (s, c) = (j as f32 * TAU / 8.).sin_cos();
                let n = vec3(c, s * bend.cos(), sign * s * bend.sin());
                (at + n * r, n)
            };
            let mut last = [0; 8];
            for k in 0..rings.len() {
                let next = std::array::from_fn(|j| {
                    let (p, n) = spoke(k, j);
                    self.vertex(p, n, BLACK, HOUSING, [0., 0.], [0.; 3])
                });
                if k > 0 {
                    for j in 0..8 {
                        let j1 = (j + 1) % 8;
                        let mut strip = [last[j], last[j1], next[j1], next[j1], next[j], last[j]];
                        if sign < 0. {
                            strip.reverse();
                        }
                        self.emit(&strip);
                    }
                }
                last = next;
            }
        }
    }
}
