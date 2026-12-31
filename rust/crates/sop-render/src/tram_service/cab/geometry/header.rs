//! Red valance over the windscreen. The glass rectangles are also used by
//! the secondary views. A strip between them continues up to the lamp rail.
//! See the close view of AUTO4 in docs/tram-15t-references.md.
use super::*;

const HOOD: u32 = 74;
const LIGHT_BAR: u32 = 75;
const BEZEL: u32 = 76;
const REFLECTOR: u32 = 77;
const FIN: u32 = 78;

impl Mesh<'_> {
    /// Moulded cover with a rounded plan and rolled front edge. The first
    /// and last rings have axial normals so the two faces remain flat.
    /// UVs are in metres about the centre, used for the contact shadows.
    fn moulded_cover<const N: usize>(
        &mut self,
        centre: Vec3,
        size: Vec3,
        radii: [f32; 2],
        bevel: f32,
        tag: u32,
    ) {
        let c = if tag == BEZEL { DARK } else { RED };
        let profile = [
            (0., bevel, -1., 0.),
            (
                0.293 * bevel,
                0.293 * bevel,
                -std::f32::consts::FRAC_1_SQRT_2,
                std::f32::consts::FRAC_1_SQRT_2,
            ),
            (bevel, 0., 0., 1.),
            (size.x, 0., 0., 1.),
            (size.x, 0., 1., 0.),
        ];
        let front = self.vertex(centre, -Vec3::X, c, tag, [0.; 2], [0.; 3]);
        let back = self.vertex(centre + Vec3::X * size.x, Vec3::X, c, tag, [0.; 2], [0.; 3]);
        let point = |m: &mut Mesh<'_>, j: usize| {
            let corner = j / (N + 1);
            let theta = (corner as f32 + (j % (N + 1)) as f32 / N as f32) * FRAC_PI_2;
            let (sine, cosine) = theta.sin_cos();
            let side = vec3(0., sine, cosine);
            let r = radii[corner / 2];
            let dy = if corner < 2 { 1. } else { -1. };
            let dz = if corner == 0 || corner == 3 { 1. } else { -1. };
            let o = vec3(0., dy * (size.y * 0.5 - r), dz * (size.z * 0.5 - r));
            profile.map(|(x, inset, nx, ny)| {
                let p = o + side * (r - inset) + Vec3::X * x;
                m.vertex(
                    centre + p,
                    Vec3::X * nx + side * ny,
                    c,
                    tag,
                    [p.z, p.y],
                    [0.; 3],
                )
            })
        };
        let first = point(self, 0);
        let mut last = first;
        let count = (N + 1) * 4;
        for i in 1..=count {
            let next = if i == count { first } else { point(self, i) };
            self.emit(&[front, last[0], next[0], back, next[4], last[4]]);
            for k in 0..3 {
                let [a, b, c, d] = [last[k], last[k + 1], next[k + 1], next[k]];
                self.emit(&[a, b, c, c, d, a]);
            }
            last = next;
        }
    }

    pub(super) fn overhead(&mut self) {
        self.place(HEADER, header_angle());
        self.moulded_cover::<7>(
            vec3(-0.013, 0.026, 0.),
            vec3(0.108, 0.314, 0.626),
            [0.009, 0.035],
            0.005,
            HOOD,
        );
        self.block(
            vec3(0.017, 0.185, 0.),
            vec3(0.096, 0.006, 0.617),
            DARK,
            SEAL,
        );
        self.moulded_cover::<4>(
            vec3(-0.036, 0.233, 0.),
            vec3(0.13, 0.092, 0.628),
            [0.011, 0.008],
            0.004,
            LIGHT_BAR,
        );
        // Three short ribs fill the recess between the LCDs and light bar.
        for z in [-0.291, 0., 0.291] {
            self.moulded_cover::<2>(
                vec3(-0.031, 0.14, z),
                vec3(0.020, 0.088, 0.031),
                [0.004, 0.004],
                0.003,
                FIN,
            );
        }
        for z in [-0.226, -0.093, 0.093, 0.226] {
            let lens = vec3(-0.037, 0.237, z);
            let start = self.n;
            self.turned(
                lens,
                Vec3::X,
                &[
                    (0.0004, 0.022, BLACK, SEAL),
                    (-0.0026, 0.022, STEEL, REFLECTOR),
                    (-0.0035, 0.023, STEEL, REFLECTOR),
                    (-0.003, 0.030, STEEL, REFLECTOR),
                    (-0.002, 0.032, STEEL, REFLECTOR),
                    (0.002, 0.0325, DARK, SEAL),
                ],
                28,
            );
            // The ring UVs give the azimuth. Preserve the radial distance
            // as well, so each lip picks up its own narrow reflection.
            for v in &mut self.out[start..self.n] {
                let d = self.rot.inverse() * (Vec3::from(v.position) - self.base) - lens;
                v.opening[0] = d.y.hypot(d.z);
            }
            self.face(lens, 0.044, 0.044, STEEL, 55);
        }
        for side in 0..2 {
            let (origin, q, [w, h]) = screen(side);
            self.place(origin, q);
            self.moulded_cover::<3>(
                vec3(0.0009, 0., 0.),
                vec3(0.011, 0.209, 0.258),
                [0.005, 0.005],
                0.002,
                BEZEL,
            );
            self.face(Vec3::ZERO, w, h, BLACK, 56);
        }
        self.place(Vec3::ZERO, Quat::IDENTITY);
    }
}
