//! One rolled, painted return above all seven facets. Sweep the rounded
//! section around each fold so the skyline and highlights stay continuous.
use super::*;

impl Mesh<'_> {
    pub(super) fn moulding(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        let up = plate(0).1 * Vec3::Y;
        let edge = |side, sign: f32| {
            let (origin, q) = plate(side);
            origin + q * vec3(0., 0.136, width(side) as f32 * sign * 0.0005)
        };
        // Offset from the fold (mm) and outward normal in the depth/up plane.
        let profile: [(f32, f32, f32, f32); 13] = [
            (64., -6., 1., -0.1),
            (65., 1., 1., 0.2),
            (63., 4., 0.5, 0.86),
            (59., 5., 0.07, 1.),
            (1., 8., 0.03, 1.),
            (-8., 8., -0.15, 1.),
            (-13., 6., -0.68, 0.74),
            (-15., 3., -0.94, 0.33),
            (-16., 0., -1., 0.),
            (-15., -4., -0.91, -0.41),
            (-12., -7., -0.48, -0.89),
            (-7., -8., 0., -1.),
            (64., -6., 0., -1.),
        ];
        let ring = |mesh: &mut Mesh<'_>, at: Vec3, tangent: Vec3| {
            let out = up.cross(tangent).normalize();
            profile.map(|(x, y, nx, ny)| {
                let position = at + 0.001 * (x * out + y * up);
                let normal = (nx * out + ny * up).normalize();
                mesh.vertex(position, normal, RED, LACQUER, [x, y], [0.; 3])
            })
        };
        let mut last = ring(self, edge(-3, -1.), plate(-3).1 * Vec3::Z);
        let mut section = |at: Vec3, tangent: Vec3| {
            let next = ring(self, at, tangent);
            for j in 1..profile.len() {
                let [a, b, c, d] = [last[j - 1], last[j], next[j], next[j - 1]];
                self.emit(&[a, b, c, c, d, a]);
            }
            last = next;
        };
        for side in -3..3 {
            let joint = edge(side, 1.);
            let a = plate(side).1 * Vec3::Z;
            let b = plate(side + 1).1 * Vec3::Z;
            let reach = if side == -2 || side == 2 {
                0.078
            } else {
                0.063
            };
            let steps = if side == -2 || side == 2 { 10 } else { 6 };
            for j in 0..=steps {
                let t = j as f32 / steps as f32;
                let at = joint + reach * (b * t * t - a * (1. - t) * (1. - t));
                section(at, a.lerp(b, t));
            }
        }
        section(edge(3, 1.), plate(3).1 * Vec3::Z);
    }
}
