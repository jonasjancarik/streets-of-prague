use super::layout::*;
use glam::{Vec3, vec3};
const Z: Vec3 = Vec3::Z;
const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const IVORY: u32 = 0xe6dfc9;
const INK: u32 = 0x202c34;
const GREEN: u32 = 0x008951;
const LIGHT: u32 = 0xfff8db;
const GOLD: u32 = 0xffc640;
const STEEL: u32 = 0x87959e;
#[derive(Default)]
pub struct Mesh(pub Vec<[f32; 7]>);
impl Mesh {
    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: u32, kind: u8) {
        for p in [a, b, c, a, c, d] {
            self.0.push([
                p.x,
                p.y,
                p.z,
                (color >> 16) as f32 / 255.,
                ((color >> 8) & 255) as f32 / 255.,
                (color & 255) as f32 / 255.,
                kind as f32,
            ]);
        }
    }
    fn face(&mut self, o: Vec3, u: Vec3, v: Vec3, color: u32, kind: u8) {
        self.quad(o, o + u, o + u + v, o + v, color, kind);
    }
    fn block(&mut self, o: Vec3, size: Vec3, color: u32) {
        let a = X * size.x;
        let b = Y * size.y;
        let c = Z * size.z;
        self.face(o, a, c, color, 0);
        self.face(o + b, a, c, color, 0);
        self.face(o, b, c, color, 0);
        self.face(o + a, b, c, color, 0);
        self.face(o + c, a, b, color, 0);
        self.face(o, a, b, color, 0);
    }
    fn sign(&mut self, o: Vec3, right: Vec3, text: &str, scale: f32, bg: u32) {
        let w = text.chars().count() as f32 * 6. * scale;
        let p = o - right * w * 0.5;
        self.face(
            p - right * scale * 2.,
            right * (w + scale * 4.),
            Z * scale * 12.,
            bg,
            4,
        );
        let mut q = p + right.cross(Z) * 0.012;
        for c in text.chars() {
            for (i, row) in sop_render::sign_glyph(c).into_iter().enumerate() {
                for j in 0..5 {
                    if row & (16 >> j) != 0 {
                        self.face(
                            q + (right * j as f32 + Z * (10 - i) as f32) * scale,
                            right * scale,
                            Z * scale,
                            LIGHT,
                            4,
                        );
                    }
                }
            }
            q += right * 6. * scale;
        }
    }
    fn vault(&mut self, a: Vec3, len: f32, r: f32, spring: f32) {
        let arc = |i: f32| {
            let t = i * std::f32::consts::PI / 24.;
            a + Y * r * t.cos() + Z * (spring + r * 0.8 * t.sin())
        };
        for i in 0..24 {
            let p = arc(i as f32);
            let q = arc(i as f32 + 1.);
            self.face(
                p,
                X * len,
                q - p,
                if i % 3 == 0 { 0xb8c3c7 } else { 0xd5d9d4 },
                2,
            );
        }
    }
    pub fn station(l: &Layout) -> Self {
        let mut m = Self::default();
        for (i, &r) in l.0.iter().enumerate() {
            let a = r.at(0., -r.half);
            let b = r.at(r.len, -r.half);
            let across = r.side().extend(0.) * r.half * 2.;
            if r.steps > 0 {
                for j in 0..r.steps {
                    let d = (b - a) / r.steps as f32;
                    let p = a + d * j as f32;
                    m.face(p, across, Z * d.z, STEEL, 0);
                    m.face(p + Z * d.z, across, d - Z * d.z, IVORY, 1);
                    if j % 10 == 0 {
                        m.face(
                            p + Z * (d.z + 0.006),
                            across,
                            r.dir.extend(0.) * 0.055,
                            GOLD,
                            4,
                        );
                    }
                }
                let dir = r.side().extend(0.);
                m.sign(
                    r.at(r.len - 0.1, 0.) + Z * 2.35,
                    -dir,
                    &format!("VÝSTUP E{}", i + 1),
                    0.055,
                    INK,
                );
                m.face(b, across, Z * 4., 0xfff4cd, 4);
            } else if r.rise != 0. {
                m.face(a, across, b - a, STEEL, 5);
                for p in [a, a + across] {
                    m.face(p, b - a, Z, STEEL, 0);
                    m.face(p + Z, b - a, Z * 0.09, INK, 0);
                    m.face(p + Z * 0.85, b - a, Z * 0.04, LIGHT, 4);
                }
                continue;
            } else {
                m.face(a, across, b - a, 0xcac0ad, 1);
            }
            if r.z == BOTTOM {
                continue;
            }
            m.face(a + Z * 3.85, across, b - a, IVORY, 2);
            // Only expose the boundary of the union, including oblique junctions.
            for (u, v, out) in [
                (a, b, -r.side()),
                (a + across, b + across, r.side()),
                (a, a + across, -r.dir),
                (b, b + across, r.dir),
            ] {
                if r.start.x == 176. && out == r.dir || r.steps > 0 && out == r.dir {
                    continue;
                }
                let n = (u.distance(v) * 12.).ceil() as usize;
                let d = (v - u) / n as f32;
                for j in 0..n {
                    let p = u + d * j as f32;
                    let mid = p + d * 0.5;
                    if l.floor(mid.truncate() + out * 0.025, mid.z).is_none() {
                        m.face(p - Z * 0.03, d, Z * 3.95, 0xe3ceae, 3);
                        m.face(
                            p - out.extend(0.) * 0.02 + Z * 0.92,
                            d,
                            Z * 0.16,
                            0x964735,
                            0,
                        );
                    }
                }
            }
            for j in 0..(r.len / 4.).ceil() as i32 {
                let p = r.at((j as f32 + 0.5) * r.len / (r.len / 4.).ceil(), 0.) + Z * 3.76;
                m.face(
                    p - across * 0.3,
                    across * 0.6,
                    r.dir.extend(0.) * 0.23,
                    LIGHT,
                    2,
                );
            }
        }
        for (x, y, label) in [
            (128., -2., "E2 E3 E4"),
            (138., 0., "E1"),
            (177., 0., "VÝSTUP"),
        ] {
            m.sign(vec3(x, y, 2.52), Y, label, 0.055, INK);
        }
        for x in [145., 180.] {
            m.sign(vec3(x, 0., 2.52), -Y, "A  NÁMĚSTÍ MÍRU", 0.065, GREEN);
        }
        for y in [-5., 5.] {
            m.block(vec3(151., y - 0.23, 0.), vec3(0.55, 0.46, 1.1), STEEL);
            m.block(vec3(151., y - 0.19, 1.1), vec3(0.32, 0.38, 0.31), GOLD);
        }
        let slope = vec3(75., 0., BOTTOM);
        for s in [-1., 1.] {
            let p = vec3(186., s * 4.5, 0.);
            m.face(p, slope, Z * 4.8, 0xc3aea1, 3);
            for j in 0..16 {
                let t = j as f32 / 16.;
                m.face(
                    p + slope * t + Z * 2.45 - Y * s * 0.05,
                    slope * 0.054,
                    Z * 0.14,
                    LIGHT,
                    2,
                );
            }
        }
        m.face(vec3(186., -4.5, 4.7), Y * 9., slope, IVORY, 2);
        for y in [-1.5, 1.5] {
            m.face(vec3(186., y - 0.25, 1.), Y * 0.5, slope, INK, 0);
        }
        let base = Z * BOTTOM;
        m.vault(base + X * 261., 49., 3.6, 2.1);
        m.face(base + X * 310. - Y * 3.6, Y * 7.2, Z * 5., 0x9b624c, 3);
        m.sign(base + X * 309.96 + Z * 1.6, Y, "NÁMĚSTÍ MÍRU", 0.075, GREEN);
        for s in [-1., 1.] {
            let side = Y * s;
            m.vault(base + X * 213. + side * 9., 115., 5., 1.85);
            let wall = base + X * 213. + side * 14.;
            m.face(wall - Z * 1.3, X * 115., Z * 4., 0x5898ac, 6);
            m.face(
                wall - side * 0.04 + Z * 1.32,
                X * 115.,
                Z * 0.84,
                0x124b61,
                0,
            );
            for x in [213., 328.] {
                m.face(base + X * x + side * 4., side * 10., Z * 6., INK, 0);
            }
            for (x, len) in [(213., 48.), (310., 18.)] {
                m.face(base + X * x + side * 4., X * len, Z * 5., 0x537a8b, 6);
            }
            for j in 0..7 {
                let x = 265. + 7. * j as f32;
                m.block(
                    base + X * x + side * 3.8 - Y * 0.28,
                    vec3(3., 0.56, 4.6),
                    0x92624f,
                );
                for j in 0..4 {
                    m.block(
                        base + X * (x + 0.52) + side * (4.08 + j as f32 * 0.08) - Y * 0.035
                            + Z * 0.43,
                        vec3(1.95, 0.07, 0.065),
                        0xba8250,
                    );
                }
                for dx in [0.7, 2.2] {
                    m.block(
                        base + X * (x + dx) + side * 4.12 - Y * 0.18,
                        vec3(0.1, 0.36, 0.43),
                        INK,
                    );
                }
                for dx in [0., 2.86] {
                    m.block(
                        base + X * (x + dx) + side * 3.8 - Y * 0.31,
                        vec3(0.14, 0.62, 3.8),
                        0x554036,
                    );
                }
                m.block(
                    base + X * x + side * 3.8 - Y * 0.33 + Z * 2.92,
                    vec3(3., 0.66, 0.2),
                    0x694638,
                );
                // Arched portals between the three vaults.
                for k in 0..16 {
                    let angle = |i: f32| {
                        let a = i * std::f32::consts::PI / 16.;
                        base + X * (x - 2. + 2. * a.cos())
                            + side * 3.45
                            + Z * (2.18 + 1.23 * a.sin())
                    };
                    let a = angle(k as f32);
                    let b = angle(k as f32 + 1.);
                    m.face(a, b - a, side * 0.7, 0xd1b7a4, 0);
                    for offset in [Vec3::ZERO, side * 0.7] {
                        m.quad(
                            a + offset,
                            b + offset,
                            b + offset + Z * (BOTTOM + 4.4 - b.z),
                            a + offset + Z * (BOTTOM + 4.4 - a.z),
                            0x92624f,
                            0,
                        );
                    }
                }
            }
            m.face(
                base + X * 213. + side * 9.8 - Z * 1.15,
                X * 115.,
                side * 4.2,
                INK,
                1,
            );
            m.face(base + X * 213. + side * 9.8, X * 115., -Z * 1.15, STEEL, 0);
            for y in [10.78, 12.22] {
                m.block(
                    base + X * 213. + side * y - Z * 1.15,
                    vec3(115., 0.09, 0.19),
                    STEEL,
                );
            }
            for x in [232., 283., 315.] {
                let label = if s > 0. {
                    "A  NEMOCNICE MOTOL"
                } else {
                    "A  DEPO HOSTIVAŘ"
                };
                for d in [-1., 1.] {
                    m.sign(
                        base + X * (x + d * 0.015) + side * 6.8 + Z * 2.65,
                        Y * d,
                        label,
                        0.041,
                        GREEN,
                    );
                }
            }
            m.face(
                base + X * 213. + side * 9.15 + Z * 0.015,
                X * 115.,
                side * 0.15,
                GOLD,
                4,
            );
            for j in 0..6 {
                m.sign(
                    wall + X * (9. + 19. * j as f32) + Z * 1.35 - side * 0.08,
                    X * s,
                    "NÁMĚSTÍ MÍRU",
                    0.064,
                    0x124b61,
                );
            }
            for j in 0..23 {
                m.face(
                    base + X * (213.3 + 5. * j as f32) + Z * 4.9 + side * 7.,
                    X * 4.4,
                    side * 0.36,
                    LIGHT,
                    2,
                );
            }
        }
        for i in 0..7 {
            let x = 263. + 7. * i as f32;
            for y in [-2., 2.] {
                m.face(
                    base + X * (x - 2.) + Y * y + Z * 4.1,
                    X * 4.,
                    Y * 0.21,
                    LIGHT,
                    2,
                );
            }
        }
        m.sign(base + X * 268.98 + Z * 2.65, Y, "VÝSTUP  E1-E4", 0.064, INK);
        m.sign(
            base + X * 268.95 + Z * 2.65,
            -Y,
            "A  NÁMĚSTÍ MÍRU",
            0.064,
            GREEN,
        );
        m
    }
}
