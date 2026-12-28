//! One painted return over the seven fascia sheets. Each fold and both
//! wing tips use the same section so the reflection follows the pressed lip.
use super::*;

fn crown(z: f32) -> f32 {
    let t = ((z.abs() - 0.13) / 0.59).clamp(0., 1.);
    0.030 * (1. - t * t * (3. - 2. * t))
}

// The APEX end is a deep, rounded housing. The strip stays narrow over
// the keys. Behind the turn, press its outer skin out over the shelf.
// Transform normals as well as positions so a window reflection rolls
// around the bulge instead of stopping at the mitre.
fn fairing(p: Vec3) -> Vec3 {
    let fraction = |t: f32| {
        let a = t.clamp(0., 1.);
        a * a * (3. - 2. * a)
    };
    let width = fraction((p.z - 0.039) / 0.131);
    let far = fraction((p.x + 0.004) / 0.07);
    let down = fraction((0.123 - p.y) / 0.26);
    let arch = (1. - ((p.y + 0.008) / 0.172).powi(2)).max(0.);
    let amp = width * far;
    p + vec3(
        (0.025 + 0.092 * arch) * amp,
        -(0.002 + 0.015 * down) * amp,
        0.013 * amp * arch - 0.012 * width * down,
    )
}

impl Mesh<'_> {
    /// The backing sheet runs up into the lip, even above the centre LCD.
    /// Mitre the backing as well as the rail so there are no open folds.
    pub(super) fn blank(&mut self, side: i32) {
        let start = self.n;
        let width = width(side) as f32 * 0.001;
        self.extrusion(
            vec3(0.031, 0.001, 0.),
            vec3(0.061, 0.266, width),
            DARK,
            SATIN,
            side.abs() == 3,
        );
        self.rail_joint(start, side);
        let up = self.rot * Vec3::Y;
        for v in &mut self.out[start..self.n] {
            let at = Vec3::from_array(v.position);
            if (at - self.base).dot(up) > 0. {
                v.position = (at + up * crown(at.z)).to_array();
            }
        }
    }

    pub(super) fn moulding(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        let up = plate(0).1 * Vec3::Y;
        let edge = |side| {
            let (origin, q) = plate(side);
            origin + q * vec3(0., 0.136, width(side) as f32 * 0.0005)
        };
        // One quarter-circle at the top, then the straight return and
        // a second radius which disappears into the bottom bolster.
        const STEPS: usize = 7;
        const END: usize = STEPS * 2 + 1;
        let end = |side: i32, j: usize| {
            let (o, q) = plate(side);
            let d = q * Vec3::Z * side.signum() as f32;
            let w = width(side) as f32 * 0.0005 + 0.005;
            let bottom = j > STEPS;
            let radius = if bottom { 0.024 } else { 0.022 };
            let (sin, cos) = ((j % (STEPS + 1)) as f32 * FRAC_PI_2 / STEPS as f32).sin_cos();
            let (y, cap) = if bottom {
                (-0.124, d * cos - up * sin)
            } else {
                (0.136 - radius, d * sin + up * cos)
            };
            let at = o + up * y + d * (w - radius) + cap * radius;
            (at, q * Vec3::X, cap)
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
        let ring = |mesh: &mut Mesh<'_>, (at, out, cap): (Vec3, Vec3, Vec3)| {
            profile.map(|(x, y, nx, ny)| {
                let position = at + 0.001 * (x * out + y * cap);
                let normal = (nx * out + ny * cap).normalize();
                mesh.vertex(position, normal, RED, LACQUER, [x, y], [0.; 3])
            })
        };
        let base = self.n;
        let first = ring(self, end(-3, END));
        let mut last = first;
        let mut section = |knot| {
            let next = ring(self, knot);
            for j in 1..profile.len() {
                let [a, b, c, d] = [last[j - 1], last[j], next[j], next[j - 1]];
                self.emit(&[a, b, c, c, d, a]);
            }
            last = next;
        };
        for j in (0..END).rev() {
            section(end(-3, j));
        }
        for side in -3..3 {
            let joint = edge(side);
            let a = plate(side).1 * Vec3::Z;
            let b = plate(side + 1).1 * Vec3::Z;
            let wide = side == -2 || side == 2;
            let reach = if wide { 0.078 } else { 0.061 };
            let steps = if wide { 10 } else { 6 };
            for j in 0..=steps {
                let t = j as f32 / steps as f32;
                let tangent = a.lerp(b, t).normalize();
                let at = joint + reach * (b * t * t - a * (1. - t) * (1. - t));
                // Tip the top surface up with the crown so that even a
                // low sun gives one highlight across both sets of keys.
                let grade = (crown(at.z + 0.001) - crown(at.z - 0.001)) * 500.;
                let cap = (up - tangent * (tangent.z * grade)).normalize();
                section((at + up * crown(at.z), up.cross(tangent), cap));
            }
        }
        for j in 0..=END {
            if j == STEPS + 1 {
                let (start, out, cap) = end(3, STEPS);
                let (finish, _, _) = end(3, STEPS + 1);
                for i in 1..12 {
                    section((start.lerp(finish, i as f32 / 12.), out, cap));
                }
            }
            section(end(3, j));
        }
        let (origin, q) = plate(3);
        for v in &mut self.out[base..self.n] {
            let at = q.conjugate() * (Vec3::from(v.position) - origin);
            if at.z <= 0.039 {
                continue;
            }
            let n = q.conjugate() * Vec3::from(v.normal);
            let dir = |a: Vec3| (fairing(at + a * 0.0001) - fairing(at - a * 0.0001)) * 5000.;
            let [x, y, z] = [Vec3::X, Vec3::Y, Vec3::Z].map(dir);
            let normal = y.cross(z) * n.x + z.cross(x) * n.y + x.cross(y) * n.z;
            v.position = (origin + q * fairing(at)).to_array();
            v.normal = (q * normal.normalize()).to_array();
        }
        for j in 2..profile.len() - 1 {
            self.emit(&[
                first[0],
                first[j],
                first[j - 1],
                last[0],
                last[j - 1],
                last[j],
            ]);
        }
    }
}
