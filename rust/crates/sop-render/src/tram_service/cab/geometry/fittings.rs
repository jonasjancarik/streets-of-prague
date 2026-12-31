//! Fittings seen when looking down past the grip and door keys.
//! See the shelf, roller and kick panel in the U9, U10 and U12 photographs.
use super::*;

impl Mesh<'_> {
    /// The two tensioned guides run outboard of the fabric and return to
    /// small ferrules on the posts. Keep the hem on this incline in cab_motion.
    pub(super) fn blind_guides(&mut self) {
        for s in [-1., 1.] {
            let at = |y| vec3(0.620 + 0.311 * (0.610 - y), y, 0.34 + s * 0.963);
            let stop = at(-0.079);
            let elbow = at(-0.088) + Vec3::Z * s * 0.003;
            let eye = vec3(0.837, -0.135, 0.34 + s * 1.003);
            self.tube(at(0.652), stop, 0.00158, BLACK, SEAL, 8);
            self.tube(stop, elbow, 0.00166, BLACK, SEAL, 8);
            self.tube(elbow, eye, 0.00166, BLACK, SEAL, 8);
            self.turned(
                eye,
                Vec3::Z * s,
                &[
                    (-0.006, 0., BLACK, SEAL),
                    (-0.006, 0.0051, GRAPHITE, VINYL),
                    (-0.003, 0.0078, BLACK, VINYL),
                    (0.006, 0.0078, BLACK, SEAL),
                    (0.009, 0.0038, STEEL, SATIN),
                    (0.017, 0.0038, GREY, SATIN),
                    (0.019, 0.011, BLACK, VINYL),
                    (0.038, 0.011, BLACK, SEAL),
                ],
                10,
            );
            self.card(
                eye - Vec3::Z * s * 0.0062,
                Vec3::X * (0.008 * s),
                Vec3::Y * 0.008,
                STEEL,
                SCREW,
                [0., 0., 1., 1.],
            );
        }
    }

    pub(super) fn sunblind(&mut self) {
        let bar = vec3(0.630885, 0.575, 0.34);
        self.tube(
            vec3(0.647, 0.66, -0.626),
            vec3(0.647, 0.66, 1.306),
            0.043,
            GRAPHITE,
            VINYL,
            16,
        );
        let rise = vec3(-0.311, 1., 0.) * 0.07;
        self.card(
            bar + rise * 0.5,
            Vec3::Z * 1.862,
            rise,
            BLACK,
            BLIND,
            [0., 0., 1., 1.],
        );
        self.tube(
            bar - Vec3::Z * 0.937,
            bar + Vec3::Z * 0.937,
            0.0054,
            DARK,
            RAIL,
            12,
        );
        for s in [-1., 1.] {
            self.turned(
                bar,
                Vec3::Z * s,
                &[
                    (0.928, 0.0058, DARK, RAIL),
                    (0.931, 0.0064, BLACK, RAIL),
                    (0.937, 0.0064, BLACK, RAIL),
                    (0.939, 0.0021, BLACK, RAIL),
                    (0.959, 0.0021, BLACK, RAIL),
                    (0.960, 0.0038, GRAPHITE, RAIL),
                    (0.967, 0.0038, BLACK, RAIL),
                    (0.968, 0., DARK, RAIL),
                ],
                8,
            );
        }
    }

    /// Removable controller cover. Two camera angles show the fasteners,
    /// curved rear edge and thin bright bevel. The back edge is a fit in
    /// metres to U7 and the side view of 9326. The front hides under the desk.
    pub(super) fn controller_cover(&mut self, top: f32) {
        let y = top + 0.0018;
        let edge = |z: f32| 0.326 + 0.15 * (z - 0.36) + 0.704 * (z - 0.36).powi(2);
        let mut last: Option<[u16; 5]> = None;
        for i in 0..=20 {
            let z = 0.319 + i as f32 * (0.726 - 0.319) / 20.;
            let x = edge(z);
            let slope = 0.15 + 1.408 * (z - 0.36);
            let rear = vec3(-1., 0., -slope).normalize();
            let lip = vec3(x, y, -z);
            let station = [
                (
                    vec3(0.872 - 1.09 * (z - 0.412).max(0.), y, -z),
                    Vec3::Y,
                    BLACK,
                    TOP,
                ),
                (lip, Vec3::Y, BLACK, TOP),
                (lip, (rear + Vec3::Y).normalize(), GREY, SATIN),
                (lip + rear * 0.001 - Vec3::Y * 0.0006, rear, GRAPHITE, SATIN),
                (lip + rear * 0.001 - Vec3::Y * 0.002, rear, DARK, SATIN),
            ]
            .map(|(p, n, c, tag)| self.vertex(p, n, c, tag, [0.; 2], [0.; 3]));
            if let Some([a, b, c, d, e]) = last {
                let [f, g, h, j, k] = station;
                self.emit(&[a, f, b, b, f, g, c, h, d, d, h, j, d, j, e, e, j, k]);
            }
            last = Some(station);
        }
        // Three dark countersinks along the arc and the pair of bright
        // screw heads just outside the roller. The wider ring is the
        // underside of the pressed recess, not a second fastener.
        for (x, z, bright) in [
            (edge(0.338) + 0.013, 0.338, false),
            (edge(0.506) + 0.012, 0.506, false),
            (edge(0.692) + 0.019, 0.692, false),
            (0.436, 0.46, true),
            (0.436, 0.422, true),
            (0.62, 0.45, false),
            (0.614, 0.585, false),
        ] {
            let paint = if bright { IVORY } else { GREY };
            self.card(
                vec3(x, y + 0.00052, -z),
                Vec3::Z * 0.016,
                Vec3::X * 0.016,
                paint,
                SCREW,
                [0., 0., 1., 1.],
            );
        }
    }

    /// Origin and shadow centre are shared with the left shelf in finish.wgsl.
    pub(super) fn pen(&mut self) {
        self.place(
            vec3(0.651, -0.418, -0.535),
            Quat::from_rotation_y(facet(-2).1),
        );
        // Clip at the left, gently tapered barrel on the right.
        self.turned(
            Vec3::ZERO,
            -Vec3::Z,
            &[
                (-0.076, 0., STEEL, SATIN),
                (-0.074, 0.001, RED, PEN),
                (-0.061, 0.0037, RED, PEN),
                (-0.043, 0.0046, RED, PEN),
                (0.013, 0.0049, RED, PEN),
                (0.0135, 0.0053, RED, PEN),
                (0.067, 0.00525, RED, PEN),
                (0.069, 0.0043, RED, PEN),
                (0.069, 0., BLACK, 0),
            ],
            10,
        );
        self.block(
            vec3(-0.004, 0.0035, -0.043),
            vec3(0.002, 0.003, 0.047),
            RED,
            PEN,
        );
        self.block(
            vec3(-0.006, 0.0025, -0.023),
            vec3(0.002, 0.002, 0.006),
            RED,
            PEN,
        );
    }

    pub(super) fn fittings(&mut self) {
        // Retaining strip at the front of the moving tread plate. Side
        // tracks and stops remain attached to the fixed toe board.
        self.extrusion(
            vec3(0.987, -0.670, 0.),
            vec3(0.019, 0.011, 0.694),
            BLACK,
            SATIN,
            false,
        );
        for z in [-0.334, 0.334] {
            self.block(
                vec3(0.983, -0.932, z),
                vec3(0.029, 0.514, 0.022),
                DARK,
                SEAL,
            );
            self.block(
                vec3(0.986, -0.698, z),
                vec3(0.038, 0.042, 0.034),
                RUBBER,
                VINYL,
            );
            self.face(vec3(0.966, -0.699, z), 0.009, 0.009, STEEL, SCREW);
        }
        for z in [-0.286, 0., 0.286] {
            self.face(vec3(0.998, -0.541, z), 0.014, 0.014, STEEL, SCREW);
            self.face(vec3(0.998, -0.647, z), 0.011, 0.011, BLACK, SCREW);
        }
        // Fixed stainless kick plate with a dark return below it.
        self.block(
            vec3(0.994, -0.804, 0.),
            vec3(0.014, 0.254, 0.63),
            STEEL,
            KICK,
        );
        self.block(
            vec3(0.988, -0.925, 0.),
            vec3(0.006, 0.012, 0.629),
            DARK,
            SEAL,
        );
        for z in [-0.293, -0.198, 0., 0.198, 0.293] {
            self.face(vec3(0.986, -0.718, z), 0.015, 0.015, STEEL, SCREW);
            if z != 0. && z.abs() < 0.26 {
                self.face(vec3(0.986, -0.788, z), 0.012, 0.012, BLACK, SCREW);
            }
        }
        // Left service hatch, quarter-turn latch and dark socket plate.
        for (x, y, z, depth) in [
            (0.477, -0.598, -0.342, 0.009),
            (0.222, -0.565, -0.352, 0.007),
        ] {
            let at = vec3(x, y, z);
            self.turned(
                at,
                Vec3::Z,
                &[
                    (-0.001, 0.016, DARK, SEAL),
                    (0.002, 0.016, STEEL, CHROME),
                    (0.005, 0.014, STEEL, CHROME),
                    (depth, 0.012, BLACK, 0),
                ],
                12,
            );
            self.card(
                at + Vec3::Z * depth,
                Vec3::X * 0.024,
                Vec3::Y * 0.024,
                STEEL,
                CYLINDER,
                [0., 0., 1., 1.],
            );
        }
        self.block(
            vec3(0.592, -0.61, -0.349),
            vec3(0.087, 0.117, 0.009),
            DARK,
            SEAL,
        );
        for x in [0.563, 0.621] {
            for y in [-0.574, -0.646] {
                self.card(
                    vec3(x, y, -0.3435),
                    Vec3::X * 0.007,
                    Vec3::Y * 0.007,
                    STEEL,
                    SCREW,
                    [0., 0., 1., 1.],
                );
            }
        }
        // Spring catch in a black recess beside the radio equipment.
        self.block(
            vec3(0.63, -0.692, 0.349),
            vec3(0.104, 0.221, 0.01),
            BLACK,
            SEAL,
        );
        self.block(
            vec3(0.622, -0.689, 0.338),
            vec3(0.074, 0.141, 0.024),
            DARK,
            VINYL,
        );
        for y in [-0.639, -0.67, -0.701] {
            self.extrusion(
                vec3(0.622, y, 0.326),
                vec3(0.058, 0.004, 0.006),
                BLACK,
                VINYL,
                false,
            );
        }
        self.turned(
            vec3(0.581, -0.557, 0.352),
            -Vec3::Z,
            &[
                (-0.002, 0.016, STEEL, CHROME),
                (0.007, 0.016, STEEL, SATIN),
                (0.008, 0.013, BLACK, 0),
            ],
            12,
        );
        self.card(
            vec3(0.581, -0.557, 0.343),
            -Vec3::X * 0.026,
            Vec3::Y * 0.026,
            STEEL,
            CYLINDER,
            [0., 0., 1., 1.],
        );
    }
}
