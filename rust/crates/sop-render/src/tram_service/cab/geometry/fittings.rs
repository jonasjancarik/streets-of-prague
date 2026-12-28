//! Fittings seen when looking down past the grip and door keys.
//! See the shelf, roller and kick panel in the U9, U10 and U12 photographs.
use super::*;

impl Mesh<'_> {
    /// Origin and shadow centre are shared with the left shelf in finish.wgsl.
    pub(super) fn pen(&mut self) {
        self.place(
            vec3(0.651, -0.4198, -0.535),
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
            vec3(0.903, -0.686, 0.),
            vec3(0.019, 0.011, 0.694),
            BLACK,
            SATIN,
            false,
        );
        for z in [-0.334, 0.334] {
            self.block(
                vec3(0.899, -0.949, z),
                vec3(0.029, 0.514, 0.022),
                DARK,
                SEAL,
            );
            self.block(
                vec3(0.902, -0.714, z),
                vec3(0.038, 0.042, 0.034),
                RUBBER,
                VINYL,
            );
            self.face(vec3(0.882, -0.715, z), 0.009, 0.009, STEEL, SCREW);
        }
        for z in [-0.286, 0., 0.286] {
            self.face(vec3(0.914, -0.541, z), 0.014, 0.014, STEEL, SCREW);
            self.face(vec3(0.914, -0.661, z), 0.011, 0.011, BLACK, SCREW);
        }
        // Fixed stainless kick plate with a dark return below it.
        self.block(
            vec3(0.906, -0.793, 0.),
            vec3(0.022, 0.195, 0.63),
            STEEL,
            KICK,
        );
        self.block(
            vec3(0.891, -0.884, 0.),
            vec3(0.01, 0.012, 0.629),
            DARK,
            SEAL,
        );
        for z in [-0.293, -0.198, 0., 0.198, 0.293] {
            self.face(vec3(0.894, -0.731, z), 0.015, 0.015, STEEL, SCREW);
            if z != 0. && z.abs() < 0.26 {
                self.face(vec3(0.894, -0.833, z), 0.012, 0.012, BLACK, SCREW);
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
