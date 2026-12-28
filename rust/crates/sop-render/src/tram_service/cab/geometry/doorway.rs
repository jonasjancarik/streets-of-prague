//! Reuse one bay at each pair of leaves. Section widths and the nearest
//! pair of seats vary. The opening, bends and validator case stay rigid.
use super::*;

const LINING: u32 = 257;
const RAILING: u32 = 258;
const VALIDATOR: u32 = 259;
const FACE: u32 = 260;
const YELLOW: Paint = [0.96, 0.355, 0.009];

impl Mesh<'_> {
    /// Sweep along the unrolled YZ profile. Shared rings preserve the
    /// highlight through each bend, including the return at knee level.
    fn rail_yz(&mut self, x: f32, path: &[[f32; 2]]) {
        const N: u16 = 8;
        let point = |i: usize| vec3(x, path[i][0], path[i][1]);
        for i in 0..path.len() {
            let from = point(i.saturating_sub(1));
            let to = point((i + 1).min(path.len() - 1));
            let t = ((to - point(i)).normalize_or_zero() + (point(i) - from).normalize_or_zero())
                .normalize();
            let z = t.cross(Vec3::X);
            let start = self.n as u16;
            for k in 0..N {
                let (s, c) = (TAU * k as f32 / N as f32).sin_cos();
                let n = c * Vec3::X + s * z;
                self.vertex(point(i) + n * 0.018, n, STEEL, RAILING, [0.; 2], [0.; 3]);
            }
            if i > 0 {
                for k in 0..N {
                    let a = start + k;
                    let b = start + (k + 1) % N;
                    self.emit(&[a - N, b - N, b, b, a, a - N]);
                }
            }
        }
    }

    fn yellow_box(&mut self) {
        // An ABS shell with chamfered edges and a retaining strap behind
        // it. The ticket slot, black instruction field and status light
        // face into the aisle. Keep the case above the seat shoulders.
        let base = vec3(0., 1.649, -0.467);
        self.place(base, Quat::from_rotation_x(-0.105));
        self.block(
            vec3(0., 0., -0.073),
            vec3(0.11, 0.205, 0.048),
            BLACK,
            LINING,
        );
        let ring = |r: f32, h: f32| {
            [
                vec3(-0.72 * r, h, -0.073),
                vec3(0.72 * r, h, -0.073),
                vec3(r, h, -0.052),
                vec3(r, h, 0.053),
                vec3(0.74 * r, h, 0.078),
                vec3(-0.74 * r, h, 0.078),
                vec3(-r, h, 0.053),
                vec3(-r, h, -0.052),
            ]
        };
        let rings = [
            ring(0.077, -0.16),
            ring(0.091, -0.14),
            ring(0.091, 0.141),
            ring(0.074, 0.158),
        ];
        for j in 0..8 {
            let k = (j + 1) % 8;
            let mut last = None;
            for (i, r) in rings.iter().enumerate() {
                let d = r[k] - r[j];
                let t = rings[(i + 1).min(3)][j] - rings[i.saturating_sub(1)][j];
                let n = t.cross(d).normalize();
                let a = self.vertex(r[j], n, YELLOW, VALIDATOR, [0.; 2], [0.; 3]);
                let b = self.vertex(r[k], n, YELLOW, VALIDATOR, [0.; 2], [0.; 3]);
                if let Some((u, v)) = last {
                    self.emit(&[u, a, b, b, v, u]);
                }
                last = Some((a, b));
            }
        }
        for (r, sign) in [(rings[0], -1.), (rings[3], 1.)] {
            let start = self.n as u16;
            for v in r {
                self.vertex(v, Vec3::Y * sign, YELLOW, VALIDATOR, [0.; 2], [0.; 3]);
            }
            for k in 1..7 {
                let b = start + k;
                if sign > 0. {
                    self.emit(&[start, b + 1, b]);
                } else {
                    self.emit(&[start, b, b + 1]);
                }
            }
        }
        self.card(
            vec3(0., 0., 0.079),
            Vec3::X * 0.13,
            Vec3::Y * 0.27,
            YELLOW,
            FACE,
            [0., 0., 1., 1.],
        );
    }

    pub(super) fn doorway(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        let span = self.n;
        // The end coordinates on these strips stretch only along the tram.
        // Leave the door and the moving outer leaves completely clear.
        for side in [-1., 1.] {
            let z = side * 1.178;
            self.block(vec3(0., 2.856, z), vec3(2., 0.314, 0.066), IVORY, LINING);
            self.block(
                vec3(0., 2.767, z * 0.795),
                vec3(2., 0.061, 0.448),
                IVORY,
                LINING,
            );
            self.block(
                vec3(0., 2.931, side * 0.555),
                vec3(2., 0.065, 0.044),
                RED,
                LINING,
            );
            self.block(vec3(0., 2.706, z), vec3(2., 0.062, 0.087), DARK, LINING);
            self.block(vec3(0., 2.313, z), vec3(2., 0.072, 0.075), BLACK, LINING);
            if side < 0. {
                self.block(vec3(0., 1.127, z), vec3(2., 0.069, 0.074), BLACK, LINING);
                self.block(vec3(0., 0.743, z), vec3(2., 0.701, 0.057), IVORY, LINING);
            }
        }
        for v in &mut self.out[span..self.n] {
            v.opening = if v.position[0] < 0. {
                [1., 0., 0.]
            } else {
                [0., 1., 0.]
            };
        }
        for x in [-0.679, 0.679] {
            self.block(
                vec3(x, 1.535, 1.163),
                vec3(0.059, 2.296, 0.096),
                RED,
                LINING,
            );
            self.block(
                vec3(x, 1.916, -1.177),
                vec3(0.097, 1.594, 0.079),
                DARK,
                LINING,
            );
            self.rail_yz(
                x,
                &[
                    [0.674, 1.146],
                    [0.674, 0.865],
                    [0.688, 0.812],
                    [0.721, 0.773],
                    [0.771, 0.758],
                    [1.235, 0.758],
                    [1.44, 0.733],
                    [2.312, 0.563],
                    [2.838, 0.451],
                ],
            );
            self.tube(
                vec3(x, 2.31, 0.565),
                vec3(x, 2.31, 1.184),
                0.016,
                STEEL,
                RAILING,
                8,
            );
            for (q, z) in [(1.224, 0.758), (2.31, 0.563)] {
                self.tube(
                    vec3(x, q - 0.026, z),
                    vec3(x, q + 0.026, z),
                    0.029,
                    GREY,
                    RAILING,
                    8,
                );
            }
        }
        self.block(
            vec3(0., 2.341, 1.15),
            vec3(1.379, 0.079, 0.089),
            RED,
            LINING,
        );
        // The marking machine sits beside the inboard seat on the other
        // side of the aisle, not in the door leaf's path.
        let start = self.n;
        self.rail_yz(
            0.,
            &[
                [1.27, -1.17],
                [1.27, -0.619],
                [1.281, -0.584],
                [1.317, -0.556],
                [1.368, -0.55],
                [1.87, -0.545],
                [2.84, -0.451],
            ],
        );
        self.tube(
            vec3(0., 1.345, -0.55),
            vec3(0., 1.412, -0.55),
            0.028,
            GREY,
            RAILING,
            8,
        );
        self.yellow_box();
        for v in &mut self.out[start..self.n] {
            v.opening = [0., 0., 1.];
        }
    }
}
