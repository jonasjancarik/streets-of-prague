//! Single driver's entrance ahead of the passenger doors, in cab metres.
//! Its step irons and the inside switch stay on the car when the leaf opens.
//! See docs/tram-15t-references.md for the distinction between the openings.
use super::*;

const X: f32 = -0.064;
const LEAF: u32 = 52;
const SWITCH: u32 = 96;
const PANE: u32 = 97;
const AMBER: Paint = [0.82, 0.43, 0.014];

impl Mesh<'_> {
    pub(super) fn entrance(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        // Sheet-metal reveals and a rubber compression seal. Joint at the
        // front leaves the passenger leaves free to slide past the rear post.
        for s in [-1., 1.] {
            let at = X + s * 0.293;
            self.block(
                vec3(at, -0.229, 1.497),
                vec3(0.047, 1.891, 0.136),
                GRAPHITE,
                VINYL,
            );
            self.block(
                vec3(at, -0.226, 1.424),
                vec3(0.058, 1.863, 0.014),
                BLACK,
                SEAL,
            );
            self.tube(
                vec3(at - s * 0.022, -1.15, 1.497),
                vec3(at - s * 0.022, 0.719, 1.497),
                0.007,
                DARK,
                SEAL,
                8,
            );
        }
        // Fixed low landing, ribbed threshold and external treads over the
        // leading bogie. Top at 0.718 m, two step irons at 0.50 and 0.27 m.
        self.block(
            vec3(X, DECK - 0.041, 1.45),
            vec3(0.544, 0.079, 0.236),
            RUBBER,
            VINYL,
        );
        self.block(
            vec3(X, DECK, 1.407),
            vec3(0.532, 0.005, 0.137),
            STEEL,
            CHROME,
        );
        for j in 0..9 {
            self.block(
                vec3(X, DECK + 0.004, 1.354 + j as f32 * 0.0138),
                vec3(0.505, 0.004, 0.006),
                RUBBER,
                SEAL,
            );
        }
        self.block(
            vec3(X, DECK + 0.003, 1.483),
            vec3(0.53, 0.007, 0.015),
            AMBER,
            VINYL,
        );
        self.block(
            vec3(X, DECK - 0.247, 1.43),
            vec3(0.54, 0.426, 0.032),
            DARK,
            VINYL,
        );
        for (i, y) in [-1.378, -1.608].into_iter().enumerate() {
            let z = 1.536 + i as f32 * 0.04;
            self.block(
                vec3(X, y - 0.016, z),
                vec3(0.493, 0.031, 0.149),
                BLACK,
                VINYL,
            );
            self.block(
                vec3(X, y - 0.014, z + 0.073),
                vec3(0.498, 0.021, 0.01),
                STEEL,
                CHROME,
            );
            for j in 0..6 {
                self.block(
                    vec3(X, y, z - 0.059 + j as f32 * 0.022),
                    vec3(0.469, 0.004, 0.012),
                    STEEL,
                    CHROME,
                );
            }
            for s in [-1., 1.] {
                self.block(
                    vec3(X + s * 0.256, y + 0.073, 1.516),
                    vec3(0.027, 0.231, 0.169),
                    RED,
                    LACQUER,
                );
            }
        }
        // Black window surround and inner lining. The white outer skin sits
        // flush with the street car rather than projecting through its glass.
        self.block(
            vec3(X, -0.806, 1.537),
            vec3(0.539, 0.662, 0.058),
            GREY,
            LEAF,
        );
        self.block(
            vec3(X, -0.94, 1.567),
            vec3(0.537, 0.394, 0.006),
            IVORY,
            LEAF,
        );
        self.block(vec3(X, -0.61, 1.567), vec3(0.537, 0.264, 0.006), DARK, LEAF);
        self.block(
            vec3(X, -0.791, 1.506),
            vec3(0.496, 0.536, 0.012),
            GRAPHITE,
            LEAF,
        );
        self.block(
            vec3(X, -1.066, 1.495),
            vec3(0.491, 0.107, 0.013),
            BLACK,
            LEAF,
        );
        self.block(
            vec3(X, -0.504, 1.529),
            vec3(0.541, 0.067, 0.083),
            BLACK,
            LEAF,
        );
        self.block(
            vec3(X, 0.679, 1.538),
            vec3(0.541, 0.059, 0.063),
            BLACK,
            LEAF,
        );
        for s in [-1., 1.] {
            self.block(
                vec3(X + s * 0.248, 0.092, 1.536),
                vec3(0.044, 1.147, 0.064),
                BLACK,
                LEAF,
            );
            self.block(
                vec3(X + s * 0.226, 0.093, 1.531),
                vec3(0.013, 1.13, 0.052),
                DARK,
                LEAF,
            );
            self.block(
                vec3(X, s * 0.558 + 0.09, 1.533),
                vec3(0.453, 0.014, 0.056),
                DARK,
                LEAF,
            );
            for y in [-0.53, -1.06] {
                self.turned(
                    vec3(X + s * 0.223, y, 1.486),
                    -Vec3::Z,
                    &[
                        (0., 0.005, STEEL, LEAF),
                        (0.002, 0.003, STEEL, LEAF),
                        (0.002, 0., STEEL, LEAF),
                    ],
                    8,
                );
            }
        }
        // Lever handle on two pads with a knurled grip. A full-height
        // stanchion on the forward jamb can still be used with the door open.
        for x in [-0.255, -0.07] {
            self.turned(
                vec3(x, -0.64, 1.504),
                -Vec3::Z,
                &[
                    (0., 0.03, DARK, LEAF),
                    (0.015, 0.025, DARK, LEAF),
                    (0.018, 0.014, STEEL, LEAF),
                    (0.064, 0.012, STEEL, LEAF),
                    (0.066, 0., STEEL, LEAF),
                ],
                12,
            );
        }
        self.turned(
            vec3(-0.269, -0.64, 1.441),
            Vec3::X,
            &[
                (0., 0.008, STEEL, LEAF),
                (0.006, 0.013, STEEL, LEAF),
                (0.024, 0.013, BLACK, LEAF),
                (0.031, 0.016, BLACK, LEAF),
                (0.183, 0.016, BLACK, LEAF),
                (0.19, 0.013, STEEL, LEAF),
                (0.207, 0.013, STEEL, LEAF),
                (0.213, 0.008, STEEL, LEAF),
                (0.213, 0., STEEL, LEAF),
            ],
            12,
        );
        for y in [-0.174, 0.348] {
            self.block(
                vec3(0.244, y, 1.412),
                vec3(0.055, 0.058, 0.068),
                BLACK,
                VINYL,
            );
            self.tube(
                vec3(0.244, y, 1.385),
                vec3(0.23, y, 1.351),
                0.014,
                STEEL,
                CHROME,
                10,
            );
        }
        self.turned(
            vec3(0.23, -0.202, 1.351),
            Vec3::Y,
            &[
                (0., 0.004, BLACK, VINYL),
                (0.01, 0.017, BLACK, VINYL),
                (0.059, 0.017, STEEL, CHROME),
                (0.52, 0.017, BLACK, VINYL),
                (0.56, 0.017, BLACK, VINYL),
                (0.573, 0., BLACK, VINYL),
            ],
            12,
        );
        // Separate spring contact on the fixed pillar, see Panel::plane.
        self.block(
            JAMB + Vec3::Z * 0.067,
            vec3(0.089, 0.145, 0.096),
            GRAPHITE,
            VINYL,
        );
        self.turned(
            JAMB + Vec3::Z * 0.024,
            -Vec3::Z,
            &[
                (0., 0.036, DARK, SEAL),
                (0.009, 0.036, STEEL, CHROME),
                (0.013, 0.032, STEEL, CHROME),
                (0.014, 0.025, DARK, SEAL),
                (0.014, 0., DARK, SEAL),
            ],
            20,
        );
        self.turned(
            JAMB + Vec3::Z * 0.012,
            -Vec3::Z,
            &[
                (0., 0.023, AMBER, SWITCH),
                (0.009, 0.023, AMBER, SWITCH),
                (0.012, 0.019, AMBER, SWITCH),
                (0.012, 0., AMBER, SWITCH),
            ],
            24,
        );
    }

    pub(super) fn entrance_glass(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        self.card(
            vec3(X, 0.09, 1.542),
            Vec3::X * 0.455,
            Vec3::Y * 1.126,
            GREY,
            PANE,
            [0., 0., 1., 1.],
        );
    }
}
