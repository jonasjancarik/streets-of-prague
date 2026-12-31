//! Kovoplast 2310/2311 assemblies, 201 × 386 × 119 mm heads. The camera overlay
//! uses the same face and driver datum. No extra models or draw calls.
use super::*;

const HOUSING: u32 = 69;
const SILVER: u32 = 70;
const CORNER: usize = 5;
const RIM: usize = 4 * CORNER;
const X: f32 = 0.0715;
const Y: f32 = 0.164;

impl Mesh<'_> {
    pub(super) fn wings(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        for side in 0..2 {
            let at = |u, v| wing(side, u, v).as_vec3();
            let centre = at(0.5, 0.5);
            let across = (at(1., 0.5) - centre).normalize();
            let up = (at(0.5, 0.) - centre).normalize();
            let face = across.cross(up).normalize();
            let back = centre - face * 0.121;

            // The silvering sits just behind the plane of the live image.
            // Roll the lip out over a gasket, then ease the moulding into
            // the back. Frame depth is also the coordinate of the parting line.
            let edge = |m: &mut Mesh<'_>, i: usize| {
                let quadrant = i / CORNER;
                let sector = (i % CORNER) as f32 / (CORNER - 1) as f32;
                let (s, c) = ((quadrant as f32 + sector) * FRAC_PI_2).sin_cos();
                let x = if quadrant == 0 || quadrant == 3 {
                    X
                } else {
                    -X
                };
                let y = if quadrant < 2 { Y } else { -Y };
                let radial = across * c + up * s;
                let corner = across * x + up * y;
                let offset = corner + radial * 0.023;
                let glass = m.vertex(
                    centre + offset - face * 0.002,
                    face,
                    BLACK,
                    SILVER,
                    [
                        offset.dot(across) / glance::WIDTH as f32 + 0.5,
                        0.5 - offset.dot(up) / glance::HEIGHT as f32,
                    ],
                    [0.; 3],
                );
                let rings = [
                    (0.002, 1., 0.023, 1.94),
                    (0.005, 1., 0.028, 0.66),
                    (0.010, 1., 0.029, 0.04),
                    (0.055, 1., 0.029, -0.04),
                    (0.084, 0.991, 0.026, -0.35),
                    (0.109, 0.855, 0.018, -1.32),
                    (0.118, 0.54, 0.010, -5.),
                ]
                .map(|(depth, scale, radius, slope)| {
                    let p = centre + corner * scale + radial * radius - face * depth;
                    let n = (radial + face * slope).normalize();
                    m.vertex(p, n, RUBBER, HOUSING, [depth, 0.], [0.; 3])
                });
                (glass, rings)
            };
            let rear = self.vertex(back, -face, RUBBER, HOUSING, [0.121, 0.], [0.; 3]);
            let mirror = self.vertex(
                centre - face * 0.002,
                face,
                BLACK,
                SILVER,
                [0.5, 0.5],
                [0.; 3],
            );
            let first = edge(self, 0);
            let (mut t, mut last) = first;
            for i in 1..=RIM {
                let (v, next) = if i == RIM { first } else { edge(self, i) };
                for k in 1..last.len() {
                    let [a, b, c, d] = [last[k - 1], last[k], next[k - 1], next[k]];
                    self.emit(&[a, b, d, d, c, a]);
                }
                let end = last.len() - 1;
                self.emit(&[rear, next[end], last[end], mirror, t, v]);
                (t, last) = (v, next);
            }
            self.mirror_bracket(side, centre + up * 0.17 - face * 0.068);
        }
    }

    /// The casting above the 20 mm stem has a triangular opening. Keep
    /// the pillar spacer, hinge and both walls of that opening in relief.
    fn mirror_bracket(&mut self, side: usize, swivel: Vec3) {
        let sign = if side == 0 { -1. } else { 1. };
        let (s, c) = 32_f32.to_radians().sin_cos();
        let along = vec3(-s, 0., sign * c);
        let width = along.cross(Vec3::Y);
        let pivot = swivel + Vec3::Y * 0.041;
        let base = pivot - along * 0.146;
        self.block(
            vec3(0.671, base.y + 0.069, 0.34 + sign * 1.152),
            vec3(0.05, 0.12, 0.214),
            DARK,
            SEAL,
        );
        self.place(base, Quat::from_rotation_arc(Vec3::Z, along));
        self.block(
            vec3(0., 0.07, -0.011),
            vec3(0.048, 0.128, 0.023),
            BLACK,
            SEAL,
        );
        self.place(Vec3::ZERO, Quat::IDENTITY);
        self.turned(
            swivel,
            Vec3::Y,
            &[
                (0., 0.021, DARK, SEAL),
                (0.028, 0.021, BLACK, SEAL),
                (0.032, 0.011, DARK, SEAL),
                (0.039, 0.010, BLACK, SEAL),
                (0.043, 0.021, BLACK, SEAL),
                (0.048, 0.021, BLACK, SEAL),
            ],
            8,
        );

        // Matched outer and inner contours in side elevation (mm).
        // One closed strip goes round both bevels and through the hole.
        const PROFILE: [[f32; 4]; 12] = [
            [13., 5., 49., 43.],
            [77., 3., 79., 43.],
            [153., 3., 98., 43.],
            [164., 8., 103., 45.],
            [163., 27., 103., 50.],
            [153., 65., 99., 60.],
            [127., 100., 85., 74.],
            [89., 127., 67., 87.],
            [42., 142., 50., 94.],
            [16., 138., 44., 91.],
            [4., 119., 43., 81.],
            [4., 17., 43., 49.],
        ];
        let ring = |mesh: &mut Mesh<'_>, k: usize| {
            let wall = |i: usize, edge: usize| {
                let p = PROFILE[i % PROFILE.len()];
                base + 0.001 * (along * p[edge] + Vec3::Y * p[edge + 1])
            };
            let bevel = |edge: usize| {
                let before = wall(k + PROFILE.len() - 1, edge);
                let pt = wall(k, edge);
                let next = wall(k + 1, edge);
                let tangent = ((pt - before).normalize() + (next - pt).normalize()).normalize();
                let normal = tangent.cross(width) * if edge == 0 { 1. } else { -1. };
                (pt, normal)
            };
            let (outer, n) = bevel(0);
            let (inner, h) = bevel(2);
            let mut point = |pt: Vec3, dir: Vec3, side: f32, face: bool| {
                let z = if face { 0.024 } else { 0.018 };
                let normal = if face {
                    dir * 0.35 + width * side
                } else {
                    dir + 0.29 * width * side
                };
                let edge = if face { pt - dir * 0.005 } else { pt };
                mesh.vertex(
                    edge + width * (side * z),
                    normal.normalize(),
                    BLACK,
                    HOUSING,
                    [-0.001, if face { 1. } else { 0. }],
                    [0.; 3],
                )
            };
            [
                point(outer, n, -1., true),
                point(outer, n, -1., false),
                point(outer, n, 1., false),
                point(outer, n, 1., true),
                point(inner, h, 1., true),
                point(inner, h, 1., false),
                point(inner, h, -1., false),
                point(inner, h, -1., true),
            ]
        };
        let first = ring(self, 0);
        let mut last = first;
        for i in 1..=PROFILE.len() {
            let next = if i == PROFILE.len() {
                first
            } else {
                ring(self, i)
            };
            for j in 0..last.len() {
                let k = (j + 1) % last.len();
                self.emit(&[last[j], next[j], next[k], next[k], last[k], last[j]]);
            }
            last = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrors_keep_the_gasket_outside_the_live_glass() {
        let mut mesh = vec![bytemuck::Zeroable::zeroed(); VERTICES];
        super::super::fill(&mut mesh);
        let mut rims = [0; 2];
        for v in mesh[..UNIQUE].iter().filter(|v| v.glow == SILVER as f32) {
            let pt = Vec3::from(v.position);
            let side = usize::from(pt.z > 0.);
            let [u, w] = v.uv;
            let surface = wing(side, u.into(), w.into()).as_vec3();
            let normal = Vec3::from(v.normal);
            assert!((pt + normal * 0.002).distance(surface) < 1e-6);
            if v.uv == [0.5; 2] {
                continue;
            }
            let dx = ((u - 0.5).abs() * glance::WIDTH as f32 - X).max(0.);
            let dy = ((w - 0.5).abs() * glance::HEIGHT as f32 - Y).max(0.);
            assert!(dx.hypot(dy) > 0.0229);
            rims[side] += 1;
        }
        assert_eq!(rims, [RIM; 2]);
    }
}
