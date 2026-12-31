//! The scuttle closes both corners under the demister slots. The right
//! shelf rolls around the auxiliary panel and over the well by the step.
//! Angles and fittings follow U7 and the door view in car 9326.
use super::*;

const COAMING: u32 = 229;
const TRAY: u32 = 230;
const TRAY_TOP: f32 = -0.455;

impl Mesh<'_> {
    pub(super) fn scuttle(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        // Each section runs from the shelf up to the lower glass seal.
        // Leave the central sight line behind the red crest unchanged.
        let mut last = None;
        for (z, rear, front, y) in [
            (-1.145, 0.759, 0.869, -0.167),
            (-1.086, 0.769, 0.953, -0.162),
            (-1.051, 0.803, 0.985, -0.16),
            (-0.77, 0.86, 0.985, -0.16),
            (-0.70, 0.905, 1.036, -0.185),
            (-0.50, 0.926, 1.083, -0.216),
            (0.50, 0.926, 1.083, -0.216),
            (0.70, 0.879, 1.036, -0.185),
            (0.77, 0.84, 0.985, -0.16),
            (1.051, 0.803, 0.985, -0.16),
            (1.086, 0.769, 0.953, -0.162),
            (1.145, 0.759, 0.869, -0.167),
        ] {
            let at = |x, h| vec3(x, h, 0.34 + z);
            let strip = [
                (at(rear - 0.011, -0.503), -Vec3::X),
                (at(rear - 0.018, y - 0.033), vec3(-1., 0.216, 0.)),
                (at(rear - 0.013, y - 0.014), vec3(-1., 0.44, 0.)),
                (at(rear - 0.006, y - 0.005), vec3(-0.72, 0.87, 0.)),
                (at(rear + 0.006, y), Vec3::Y),
                (at(front - 0.019, y), Vec3::Y),
                (at(front - 0.011, y + 0.005), vec3(-0.36, 1., 0.)),
                (at(front, y + 0.005), Vec3::Y),
                (at(front, -0.506), Vec3::X),
            ]
            .map(|(p, n)| self.vertex(p, n.normalize(), BLACK, COAMING, [p.x, p.z], [0.; 3]));
            if let Some(old) = last {
                let old: [u16; 9] = old;
                for k in 1..strip.len() {
                    let [a, b, c, d] = [old[k - 1], old[k], strip[k], strip[k - 1]];
                    self.emit(&[a, d, c, c, b, a]);
                }
            }
            last = Some(strip);
        }
        // Cut the moving light into the slits on both sides. No horizontal
        // face floats between the glass post and the sill return.
        for side in [-1., 1.] {
            let z = 0.34 + side * 0.916;
            self.card(
                vec3(0.908, -0.159, z),
                Vec3::Z * 0.257,
                Vec3::X * 0.049,
                BLACK,
                GRILLE,
                [0., 0., 1., 1.],
            );
            self.tube(
                vec3(0.789, -0.178, 0.34 + side * 1.188),
                vec3(0.875, -0.171, 0.34 + side * 1.066),
                0.025,
                RUBBER,
                VINYL,
                12,
            );
        }
    }

    // The terminal sits on a rounded foot under the red return. Cut
    // the inboard end at the same mitre as the door group and finish
    // the lower edge just inside the horizontal top of the cabinet.
    pub(super) fn terminal_foot(&mut self) {
        let half = width(3) as f32 * 0.0005;
        let mitre = (0.5 * self.rot.angle_between(plate(2).1)).tan();
        let up = (self.rot * Vec3::Y).y;
        let mut last: Option<[u16; 2]> = None;
        let mut column = |x, z, normal| {
            let at = vec3(x, 0., z);
            let low = (TRAY_TOP - 0.002 - self.base.y - (self.rot * at).y) / up;
            let [c, d] = [low, -0.125]
                .map(|y| self.vertex(vec3(x, y, z), normal, DARK, VINYL, [0.; 2], [0.; 3]));
            if let Some([a, b]) = last {
                self.emit(&[a, c, d, d, b, a]);
            }
            last = Some([c, d]);
        };
        column(0.0045, -half - 0.0045 * mitre, -Vec3::X);
        for j in 0..=8 {
            let (s, c) = (j as f32 * FRAC_PI_2 / 4.).sin_cos();
            let n = vec3(-c, 0., s);
            column(0.036 + 0.0315 * n.x, half - 0.065 + 0.0315 * n.z, n);
        }
        column(0.0675, -half - 0.0675 * mitre, Vec3::X);
    }

    pub(super) fn rack_shell(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        let (origin, q) = plate(5);
        let out = q * Vec3::X;
        let edge = |z: f32, y: f32| {
            let up = q * Vec3::Y;
            origin + out * 0.005 + up * ((y - origin.y - 0.005 * out.y) / up.y) + q * Vec3::Z * z
        };
        // Trace the folded face from the toe box to the cab door pillar.
        // The middle pair follows the rake of the real switch plate.
        let profile = |y| {
            [
                vec3(0.575, y, 0.346),
                vec3(0.575, y, 0.425),
                edge(-0.195, y),
                edge(-0.172, y),
                edge(0.172, y),
                edge(0.211, y),
                vec3(0.329, y, 0.807),
                vec3(0.316, y, 0.822),
                vec3(0.307, y, 0.841),
                vec3(0.303, y, 0.866),
                vec3(0.303, y, 0.906),
                vec3(0.303, y, 1.393),
                vec3(0.303, y, 1.478),
            ]
        };
        // White enamel below and around the equipment, interrupted by
        // the recessed foot of the cabinet on the entrance side.
        let cap = profile(-0.481);
        let sill = profile(-0.629);
        let floor = profile(DECK - 0.012);
        for i in 1..cap.len() {
            for (row, top) in [(&sill, &cap), (&floor, &sill)] {
                if i == 11 && row[0].y < -1. {
                    continue;
                }
                let a = row[i - 1];
                let b = row[i];
                let c = top[i];
                let d = top[i - 1];
                let n = (b - a).cross(d - a).normalize();
                let [a, b, c, d] =
                    [a, b, c, d].map(|p| self.vertex(p, n, IVORY, ENAMEL, [0.; 2], [0.; 3]));
                self.emit(&[a, b, c, c, d, a]);
            }
        }
        self.block(
            vec3(0.425, -0.885, 1.15),
            vec3(0.039, 0.56, 0.52),
            DARK,
            SEAL,
        );
        for z in [0.915, 1.384] {
            self.block(
                vec3(0.365, -0.9, z),
                vec3(0.124, 0.548, 0.026),
                BLACK,
                VINYL,
            );
        }
        self.block(
            vec3(0.37, -0.641, 1.15),
            vec3(0.14, 0.026, 0.495),
            BLACK,
            VINYL,
        );

        // Form one top skin across the shoulder, not overlapping lids
        // from the longitudinal and diagonal cabinets.
        // The break at the footwell is concave. Use parallel strips
        // all the way to the glazing, including the return at the rack.
        let mut last = None;
        for (j, p) in cap.into_iter().enumerate() {
            let across = cap[(j + 1).min(cap.len() - 1)] - cap[j.saturating_sub(1)];
            let n = across.cross(Vec3::Y).normalize();
            let strip = [
                (-0.493, 0.001, 1., 0.),
                (-0.49, 0.008, 1., 0.06),
                (-0.476, 0.009, 1., 0.1),
                (-0.464, 0.007, 0.94, 0.33),
                (-0.458, 0.002, 0.68, 0.77),
                (TRAY_TOP, -0.009, 0.12, 1.),
            ]
            .map(|(y, d, a, b)| {
                let pos = vec3(p.x, y, p.z) + n * d;
                self.vertex(
                    pos,
                    (n * a + Vec3::Y * b).normalize(),
                    GREY,
                    TRAY,
                    [d, y],
                    [0.; 3],
                )
            });
            let lip = Vec3::from(self.out[usize::from(strip[5])].position);
            let back = self.vertex(
                vec3(0.963, lip.y, lip.z),
                Vec3::Y,
                GREY,
                TRAY,
                [0.; 2],
                [0.; 3],
            );
            if let Some((prev, rear)) = last {
                let prev: [u16; 6] = prev;
                for k in 1..strip.len() {
                    self.emit(&[
                        prev[k - 1],
                        strip[k - 1],
                        strip[k],
                        strip[k],
                        prev[k],
                        prev[k - 1],
                    ]);
                }
                self.emit(&[rear, prev[5], strip[5], strip[5], back, rear]);
            }
            last = Some((strip, back));
        }
        // Nickel latch and recessed black plug above the step.
        for (z, c) in [(0.861, STEEL), (0.934, DARK)] {
            self.turned(
                vec3(0.307, -0.557, z),
                -Vec3::X,
                &[
                    (0.001, 0.019, DARK, SEAL),
                    (0.005, 0.019, STEEL, CHROME),
                    (0.008, 0.016, STEEL, CHROME),
                    (0.008, 0.013, c, SATIN),
                    (0.007, 0., c, SATIN),
                ],
                12,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rounded_terminal_foot_meets_the_shelf_inside_the_return() {
        let mut out = vec![bytemuck::Zeroable::zeroed(); 64];
        let mut indices = [0u16; 96];
        let (base, rot) = plate(3);
        let mut mesh = Mesh {
            out: &mut out,
            indices: &mut indices,
            n: 0,
            count: 0,
            base,
            rot,
        };
        mesh.terminal_foot();
        assert!(mesh.count > 0);
        let mut before = f32::NEG_INFINITY;
        for pair in mesh.out[..mesh.n].chunks_exact(2) {
            let at = Vec3::from(pair[0].position);
            let stop = Vec3::from(pair[1].position);
            assert!((at.y - TRAY_TOP + 0.002).abs() < 0.0001);
            assert!(stop.y > TRAY_TOP + 0.03);
            let local = rot.conjugate() * (at - base);
            assert!(local.z < width(3) as f32 * 0.0005 - 0.032);
            before = before.max(local.z);
        }
        assert!(before > 0.15);
    }
    #[test]
    fn scuttle_clears_the_entire_desk_from_the_driver_and_inspection_views() {
        let mut vertices = vec![bytemuck::Zeroable::zeroed(); VERTICES];
        let (first, n) = super::super::fill(&mut vertices)[0];
        let (points, tail) = vertices.split_at(UNIQUE);
        let all: &[u16] = bytemuck::cast_slice(tail);
        let cover: Vec<_> = all[first as usize..(first + n) as usize]
            .chunks_exact(3)
            .filter(|t| matches!(points[t[0] as usize].glow as u32, COAMING | TRAY))
            .map(|t| {
                let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(points[t[i] as usize].position));
                (a, b - a, c - a)
            })
            .collect();
        for zoom in [1., 0.64, view::REAR, view::SIDE] {
            let mut camera = sop_core::Camera {
                eye: [0.; 3],
                target: [0.; 3],
                up: [0.; 3],
                fov: 55.,
                near: 0.02,
            };
            view::apply(
                &mut camera,
                DMat4::from_translation(view::SEATED),
                zoom,
                0.,
                0.,
            );
            let eye = DVec3::from(camera.eye).as_vec3();
            for side in -3..=3 {
                let (base, q) = plate(side);
                for i in 0..=12 {
                    for j in 0..=10 {
                        // Include the film edges and the lower row of keys.
                        let target = base + q * local(side, width(side) * i / 12, 26 * j, 0.);
                        let ray = target - eye;
                        for &(a, b, c) in &cover {
                            let h = ray.cross(c);
                            let det = b.dot(h);
                            if det.abs() < 1e-8 {
                                continue;
                            }
                            let from = eye - a;
                            let u = from.dot(h) / det;
                            let v = ray.dot(from.cross(b)) / det;
                            let t = c.dot(from.cross(b)) / det;
                            assert!(
                                u < 0. || v < 0. || u + v > 1. || !(0. ..=1.).contains(&t),
                                "covered panel {side} at {target:?}, eye {zoom}, hit {:?}",
                                eye + t * ray
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn both_demister_outlets_and_windscreen_posts_land_on_the_scuttle() {
        let mut vertices = vec![bytemuck::Zeroable::zeroed(); VERTICES];
        let (first, n) = super::super::fill(&mut vertices)[0];
        let (points, tail) = vertices.split_at(UNIQUE);
        let all: &[u16] = bytemuck::cast_slice(tail);
        let covered = |x: f32, z: f32, y: f32| {
            all[first as usize..(first + n) as usize]
                .chunks_exact(3)
                .any(|t| {
                    let get = |j: usize| &points[t[j] as usize];
                    if get(0).glow != COAMING as f32 {
                        return false;
                    }
                    let [a, b, c] = [0, 1, 2].map(|j| Vec3::from(get(j).position));
                    let flat = |p: Vec3| glam::Vec2::new(p.x, p.z);
                    let u = flat(b - a);
                    let v = flat(c - a);
                    let d = glam::Vec2::new(x, z) - flat(a);
                    let det = u.perp_dot(v);
                    if det.abs() < 1e-8 {
                        return false;
                    }
                    let i = d.perp_dot(v) / det;
                    let j = u.perp_dot(d) / det;
                    let top = (a + i * (b - a) + j * (c - a)).y;
                    i >= -1e-5 && j >= -1e-5 && i + j <= 1.00001 && (top - y).abs() < 0.009
                })
        };
        let mut outlets = 0;
        for v in &points[..UNIQUE] {
            if v.glow == GRILLE as f32 {
                let [x, y, z] = v.position;
                assert!(covered(x, z, y), "unsupported demister {:?}", v.position);
                outlets += 1;
            }
        }
        assert_eq!(outlets, 8);
        for side in [-1., 1.] {
            for i in 0..=10 {
                let t = i as f32 * 0.1;
                // Centre of the pillar where it meets the sill and
                // the continuous return towards the inner vent edge.
                assert!(covered(
                    0.86 + 0.047 * t,
                    0.34 + side * (1.07 - 0.3 * t),
                    -0.161
                ));
            }
        }
    }
}
