//! Close-detail 15T desk. Material IDs are decoded by instruments.wgsl.
//! Build once per tram bank. No per-frame tessellation or uploaded video.
use super::*;
use std::f32::consts::{FRAC_PI_2, TAU};

type Paint = [f32; 3];
const DARK: Paint = [0.009, 0.011, 0.013];
const RUBBER: Paint = [0.014, 0.017, 0.019];
const BLACK: Paint = [0.024, 0.029, 0.034];
const GRAPHITE: Paint = [0.048, 0.059, 0.072];
const GREY: Paint = [0.115, 0.135, 0.151];
const IVORY: Paint = [0.56, 0.60, 0.58];
const STEEL: Paint = [0.31, 0.35, 0.37];
const RED: Paint = [0.64, 0.014, 0.011];
const PRINT: u32 = 3;
const CHROME: u32 = 4;
const SEAL: u32 = 5;
const LACQUER: u32 = 6;
const VINYL: u32 = 7;
const SATIN: u32 = 8;
const FLOOR: u32 = 9;
const BLIND: u32 = 11;
const SCREW: u32 = 13;
const ARM: u32 = 15;
const BLADE: u32 = 16;
const RAIL: u32 = 17;
const MUSHROOM: u32 = 18;
const LIGHT: u32 = 20;
const KEY: u32 = 100;

struct Mesh<'a> {
    out: &'a mut [Vertex],
    n: usize,
    base: Vec3,
    rot: Quat,
}
impl Mesh<'_> {
    fn vertex(
        &mut self,
        pt: Vec3,
        normal: Vec3,
        c: Paint,
        tag: u32,
        uv: [f32; 2],
        param: [f32; 3],
    ) {
        self.out[self.n] = Vertex {
            position: (self.base + self.rot * pt).to_array(),
            normal: (self.rot * normal).to_array(),
            colour: c,
            glow: tag as f32,
            opening: param,
            uv,
        };
        self.n += 1;
    }
    fn place(&mut self, base: Vec3, rot: Quat) {
        self.base = base;
        self.rot = rot;
    }
    fn card(&mut self, p: Vec3, u: Vec3, v: Vec3, c: Paint, tag: u32, rect: [f32; 4]) {
        let norm = u.cross(v).normalize();
        for [x, y] in [[0., 0.], [0., 1.], [1., 1.], [1., 1.], [1., 0.], [0., 0.]] {
            let uv = [rect[0] + x * rect[2], rect[1] + y * rect[3]];
            self.vertex(
                p + u * (x - 0.5) + v * (0.5 - y),
                norm,
                c,
                tag,
                uv,
                [x, y, 0.],
            );
        }
    }
    fn face(&mut self, p: Vec3, w: f32, h: f32, c: Paint, tag: u32) {
        self.card(p, Vec3::Z * w, Vec3::Y * h, c, tag, [0., 0., 1., 1.]);
    }
    fn block(&mut self, p: Vec3, size: Vec3, c: Paint, tag: u32) {
        let xyz = [Vec3::X * size.x, Vec3::Y * size.y, Vec3::Z * size.z];
        for i in 0..3 {
            let d = xyz[i] * 0.5;
            let u = xyz[(i + 1) % 3];
            let v = xyz[(i + 2) % 3];
            self.card(p + d, u, v, c, tag, [0., 0., 1., 1.]);
            self.card(p - d, -u, v, c, tag, [0., 0., 1., 1.]);
        }
    }
    /// Revolve a section (axial distance, radius, finish, material) about
    /// the axis. Keep the specular lobe continuous around each ring.
    fn turned(
        &mut self,
        origin: Vec3,
        axis: Vec3,
        profile: &[(f32, f32, Paint, u32)],
        segments: usize,
    ) {
        let q = Quat::from_rotation_arc(Vec3::X, axis.normalize());
        for ring in profile.windows(2) {
            let (a, r, c, id) = ring[0];
            let (b, s, _, _) = ring[1];
            let slope = vec3(r - s, b - a, 0.).normalize();
            for i in 0..segments {
                let radial = |j: usize| {
                    let (sn, cs) = (j as f32 * TAU / segments as f32).sin_cos();
                    vec3(0., sn, cs)
                };
                let l = radial(i);
                let h = radial(i + 1);
                for (ax, radius, d) in [
                    (a, r, l),
                    (b, s, l),
                    (b, s, h),
                    (b, s, h),
                    (a, r, h),
                    (a, r, l),
                ] {
                    let v = vec3(ax, 0., 0.) + d * radius;
                    let n = vec3(slope.x, 0., 0.) + d * slope.y;
                    self.vertex(
                        origin + q * v,
                        q * n,
                        c,
                        id,
                        [d.z * 0.5 + 0.5, 0.5 - d.y * 0.5],
                        [0.; 3],
                    );
                }
            }
        }
    }
    fn tube(&mut self, a: Vec3, b: Vec3, r: f32, c: Paint, id: u32, sides: usize) {
        self.turned(
            a,
            b - a,
            &[(0., r, c, id), (a.distance(b), r, c, id)],
            sides,
        );
    }
    fn panel_ink(&mut self, side: i32, x: f32, y: f32, w: f32, h: f32, depth: f32, tag: u32) {
        let (u, v, tw, th) = TILES[(side + 2) as usize];
        let sx = tw as f32 / width(side) as f32;
        let sy = th as f32 / 260.;
        let rect = [
            u as f32 + (x - w * 0.5) * sx,
            v as f32 + (y - h * 0.5) * sy,
            w * sx,
            h * sy,
        ];
        self.card(
            vec3(
                -depth,
                (130. - y) * 0.001,
                (x - width(side) as f32 * 0.5) * 0.001,
            ),
            Vec3::Z * w * 0.001,
            Vec3::Y * h * 0.001,
            BLACK,
            tag,
            rect,
        );
    }
    fn plates(&mut self) {
        for side in -2..=2 {
            (self.base, self.rot) = plate(side);
            let w = width(side) as f32 * 0.001;
            // Each wing is a separate sheet seated in the same return.
            self.block(vec3(0.037, 0., 0.), vec3(0.072, 0.266, w + 0.001), DARK, 0);
            if side != -2 {
                self.panel_ink(
                    side,
                    width(side) as f32 * 0.5,
                    130.,
                    width(side) as f32 - 1.6,
                    259.,
                    0.,
                    PRINT,
                );
            }
            // Continuous rolled red edge over black gasket and padded lower rail.
            self.block(
                vec3(0.021, 0.137, 0.),
                vec3(0.064, 0.011, w + 0.003),
                RED,
                LACQUER,
            );
            self.tube(
                vec3(-0.011, 0.136, -w * 0.5 - 0.002),
                vec3(-0.011, 0.136, w * 0.5 + 0.002),
                0.0077,
                RED,
                LACQUER,
                14,
            );
            self.tube(
                vec3(-0.006, -0.146, -w * 0.5),
                vec3(-0.006, -0.146, w * 0.5),
                0.017,
                BLACK,
                VINYL,
                16,
            );
            for z in [-w * 0.5 + 0.009, w * 0.5 - 0.009] {
                for y in [-0.119, 0.119] {
                    self.face(vec3(-0.0012, y, z), 0.012, 0.012, STEEL, SCREW);
                }
            }
            if side == 0 {
                // Recessed monitor surround with a 3 mm shadow line.
                for (x, y, w, h) in [
                    (199, 130, 5, 183),
                    (435, 130, 5, 183),
                    (317, 41, 237, 5),
                    (317, 219, 237, 5),
                ] {
                    self.block(
                        local(side, x, y, 0.002),
                        vec3(0.006, h as f32 * 0.001, w as f32 * 0.001),
                        DARK,
                        SEAL,
                    );
                }
                self.face(local(0, 317, 130, 0.0015), 0.228, 0.171, BLACK, 1);
            }
            if side == 2 {
                self.face(local(side, 105, 119, 0.0015), 0.176, 0.132, BLACK, 2);
            }
            if side.abs() == 2 {
                let z = side.signum() as f32 * (w * 0.5 - 0.003);
                self.tube(
                    vec3(-0.004, -0.131, z),
                    vec3(-0.004, 0.137, z),
                    0.01,
                    RED,
                    LACQUER,
                    12,
                );
            }
        }
        // Separate lens faces carry the mask from the real printed sheet.
        for &(side, x, y, w, id) in LIGHTS {
            (self.base, self.rot) = plate(side);
            self.panel_ink(
                side,
                x as f32,
                y as f32,
                w as f32,
                w as f32,
                0.0019,
                LIGHT + id,
            );
        }
        for &button in BUTTONS {
            use Button::*;
            if matches!(button, Bell | TurnLeft | TurnRight) {
                continue;
            }
            let (side, x, y, w, h) = button.key();
            (self.base, self.rot) = plate(side);
            let p = local(side, x, y, 0.);
            let id = button as u32;
            match button {
                Emergency | Rescue => {
                    // Black socket, sleeved shaft, radiused cap. The face is
                    // printed in UV space so it stays on the moving mushroom.
                    self.turned(
                        p,
                        Vec3::X,
                        &[
                            (-0.034, 0.021, RED, LACQUER),
                            (-0.032, 0.023, RED, LACQUER),
                            (-0.019, 0.023, RED, LACQUER),
                            (-0.017, 0.015, STEEL, CHROME),
                            (-0.006, 0.015, DARK, SEAL),
                            (-0.005, 0.023, BLACK, SEAL),
                            (0., 0.024, BLACK, 0),
                        ],
                        20,
                    );
                    self.face(
                        p - Vec3::X * 0.0341,
                        0.042,
                        0.042,
                        RED,
                        MUSHROOM + (button == Rescue) as u32 * 30,
                    );
                }
                Open | First | Close | Release => {
                    self.turned(
                        p,
                        Vec3::X,
                        &[
                            (-0.0105, 0.013, STEEL, CHROME),
                            (-0.009, 0.015, BLACK, SEAL),
                            (-0.004, 0.015, STEEL, CHROME),
                            (-0.003, 0.018, BLACK, 0),
                            (0., 0.018, DARK, 0),
                        ],
                        18,
                    );
                    self.panel_ink(side, x as f32, y as f32, 27., 27., button.depth(), KEY + id);
                }
                _ => self.panel_ink(
                    side,
                    x as f32,
                    y as f32,
                    w as f32,
                    h as f32,
                    button.depth(),
                    KEY + id,
                ),
            }
        }
        // Two directions of the sprung stalk share one boot.
        (self.base, self.rot) = plate(1);
        self.turned(
            local(1, 218, 208, 0.),
            Vec3::X,
            &[
                (-0.044, 0.0001, BLACK, VINYL),
                (-0.042, 0.008, BLACK, VINYL),
                (-0.029, 0.008, STEEL, CHROME),
                (-0.028, 0.004, STEEL, CHROME),
                (-0.021, 0.004, DARK, SEAL),
                (-0.019, 0.011, BLACK, SEAL),
                (-0.016, 0.009, BLACK, SEAL),
                (-0.013, 0.014, BLACK, SEAL),
                (-0.010, 0.012, BLACK, SEAL),
                (-0.006, 0.017, BLACK, SEAL),
                (0., 0.018, BLACK, SEAL),
            ],
            12,
        );
    }

    fn cabinet(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        // Knurled footwell plate, rear bulkhead and pale returns under the
        // controls. Do not fill the space the driver's knees have to occupy.
        self.block(
            vec3(0.55, -1.27, 0.),
            vec3(1.04, 0.12, 0.94),
            GRAPHITE,
            FLOOR,
        );
        self.block(
            vec3(0.994, -0.83, 0.),
            vec3(0.156, 0.8, 0.884),
            GRAPHITE,
            SATIN,
        );
        self.block(
            vec3(0.929, -0.459, 0.),
            vec3(0.158, 0.045, 0.772),
            BLACK,
            VINYL,
        );
        for s in [-1., 1.] {
            let at = |x, y, z| vec3(x, y, z * s);
            self.block(
                at(0.556, -0.841, 0.58),
                vec3(0.722, 0.782, 0.455),
                IVORY,
                SATIN,
            );
            self.block(
                at(0.538, -0.435, 0.585),
                vec3(0.752, 0.041, 0.485),
                BLACK,
                VINYL,
            );
            self.tube(
                at(0.165, -0.425, 0.342),
                at(0.894, -0.425, 0.342),
                0.016,
                GRAPHITE,
                VINYL,
                16,
            );
            self.block(
                at(0.54, -0.411, 0.578),
                vec3(0.73, 0.016, 0.456),
                GRAPHITE,
                SATIN,
            );
            self.turned(
                at(0.774, -0.57, 0.352),
                -s * Vec3::Z,
                &[
                    (0., 0.055, BLACK, VINYL),
                    (0.006, 0.055, BLACK, VINYL),
                    (0.008, 0.047, DARK, SEAL),
                    (0.008, 0., DARK, 0),
                ],
                16,
            );
            for j in -3..=3 {
                let y = j as f32 * 0.011;
                self.block(
                    at(0.774, -0.57 + y, 0.342),
                    vec3(0.092 - y.abs() * 0.8, 0.004, 0.006),
                    BLACK,
                    SATIN,
                );
            }
            self.block(
                at(0.408, -0.641, 0.35),
                vec3(0.22, 0.283, 0.008),
                BLACK,
                SEAL,
            );
            self.block(
                at(0.408, -0.641, 0.345),
                vec3(0.21, 0.273, 0.005),
                IVORY,
                SATIN,
            );
            for z in [0.382, 0.728] {
                for x in [0.225, 0.702] {
                    self.card(
                        at(x, -0.402, z),
                        Vec3::Z * 0.014,
                        Vec3::X * 0.014,
                        STEEL,
                        SCREW,
                        [0., 0., 1., 1.],
                    );
                }
            }
            // Pedal, hinge rod and fluted cover.
            self.place(at(0.735, -1.154, 0.205), Quat::from_rotation_z(0.235));
            self.block(Vec3::ZERO, vec3(0.155, 0.014, 0.101), BLACK, SEAL);
            self.tube(
                vec3(-0.066, -0.016, -0.064),
                vec3(-0.066, -0.016, 0.064),
                0.009,
                STEEL,
                CHROME,
                10,
            );
            for j in -4..=4 {
                self.block(
                    vec3(j as f32 * 0.015, 0.008, 0.),
                    vec3(0.006, 0.003, 0.09),
                    GREY,
                    VINYL,
                );
            }
            self.place(Vec3::ZERO, Quat::IDENTITY);
        }
        // Radio cradle, front edge of the right-hand equipment rack.
        self.place(vec3(0.32, -0.611, 0.628), Quat::from_rotation_y(-0.23));
        self.block(Vec3::ZERO, vec3(0.094, 0.31, 0.309), BLACK, VINYL);
        self.block(
            vec3(-0.053, 0.08, 0.),
            vec3(0.014, 0.081, 0.225),
            GREY,
            SATIN,
        );
        self.face(vec3(-0.061, 0.084, -0.032), 0.106, 0.045, DARK, SEAL);
        for z in [0.044, 0.081] {
            self.turned(
                vec3(-0.062, 0.085, z),
                -Vec3::X,
                &[
                    (0., 0.014, GREY, VINYL),
                    (0.018, 0.014, BLACK, SEAL),
                    (0.019, 0., BLACK, 0),
                ],
                10,
            );
        }
        for y in [0., -0.049, -0.098] {
            self.block(
                vec3(-0.05, y, 0.),
                vec3(0.012, 0.035, 0.255),
                GRAPHITE,
                SATIN,
            );
        }
        // Hidden end of the rolling blind and the hand rail on its hem.
        self.place(Vec3::ZERO, Quat::IDENTITY);
        self.tube(
            vec3(0.884, 0.603, -0.675),
            vec3(0.884, 0.603, 1.235),
            0.043,
            GRAPHITE,
            VINYL,
            16,
        );
        self.face(vec3(0.877, 0.562, 0.28), 1.898, 0.07, GRAPHITE, BLIND);
        self.tube(
            vec3(0.878, 0.526, -0.675),
            vec3(0.878, 0.526, 1.235),
            0.009,
            BLACK,
            RAIL,
            12,
        );
        // The small red pen sits in a shallow recess under the switch sheet.
        self.place(vec3(0.616, -0.397, -0.58), Quat::from_rotation_y(0.39));
        self.turned(
            Vec3::ZERO,
            Vec3::Z,
            &[
                (-0.075, 0.0002, BLACK, VINYL),
                (-0.057, 0.0048, RED, LACQUER),
                (0.038, 0.0052, STEEL, CHROME),
                (0.04, 0.005, RED, LACQUER),
                (0.068, 0.0053, BLACK, SATIN),
                (0.069, 0., BLACK, 0),
            ],
            10,
        );
        self.block(
            vec3(-0.004, 0.004, 0.041),
            vec3(0.003, 0.002, 0.047),
            RED,
            LACQUER,
        );
        // Quadrant and fixed escutcheon of the master controller.
        self.place(PIVOT, Quat::IDENTITY);
        self.block(vec3(0., 0.019, 0.), vec3(0.201, 0.006, 0.079), DARK, SEAL);
        self.turned(
            Vec3::ZERO,
            Vec3::Z,
            &[
                (-0.035, 0.0001, BLACK, SATIN),
                (-0.035, 0.078, GRAPHITE, VINYL),
                (-0.032, 0.082, BLACK, VINYL),
                (-0.016, 0.082, DARK, SEAL),
                (-0.014, 0.078, DARK, SEAL),
                (0.014, 0.078, BLACK, VINYL),
                (0.016, 0.082, BLACK, VINYL),
                (0.032, 0.082, GRAPHITE, VINYL),
                (0.035, 0.079, BLACK, SATIN),
                (0.035, 0.0001, BLACK, 0),
            ],
            24,
        );
        self.card(
            vec3(0., 0.052, 0.0351),
            -Vec3::X * 0.014,
            Vec3::Y * 0.014,
            STEEL,
            SCREW,
            [0., 0., 1., 1.],
        );
    }

    fn controller(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        self.turned(
            Vec3::ZERO,
            Vec3::Y,
            &[
                (0.075, 0.022, BLACK, VINYL),
                (0.086, 0.022, BLACK, VINYL),
                (0.089, 0.017, STEEL, CHROME),
                (0.092, 0.014, STEEL, CHROME),
                (0.139, 0.014, BLACK, SEAL),
                (0.147, 0.016, BLACK, 0),
            ],
            20,
        );
        // Traverse the grip from the headlight end to the horn button.
        self.turned(
            vec3(0., BELL.y, 0.),
            Vec3::Z,
            &[
                (-0.092, 0., DARK, VINYL),
                (-0.092, 0.016, BLACK, VINYL),
                (-0.087, 0.02, BLACK, VINYL),
                (-0.032, 0.025, STEEL, CHROME),
                (-0.028, 0.029, STEEL, CHROME),
                (0.024, 0.029, STEEL, CHROME),
                (0.028, 0.027, BLACK, VINYL),
                (0.029, 0.026, BLACK, VINYL),
                (0.061, 0.025, BLACK, VINYL),
                (0.067, 0.023, BLACK, VINYL),
                (0.068, 0.02, GRAPHITE, VINYL),
                (0.072, 0.019, DARK, SEAL),
                (0.072, 0.014, BLACK, VINYL),
                (0.075, 0.014, BLACK, VINYL),
                (0.077, 0.012, BLACK, 0),
            ],
            22,
        );
        self.place(BELL, Quat::from_rotation_y(FRAC_PI_2));
        self.face(Vec3::ZERO, 0.024, 0.024, BLACK, KEY + Button::Bell as u32);
    }

    fn wiper(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        // The shader fits both parallel arms and the segmented rubber edge
        // to the curved screen. Arm Y interpolates from spindle to carrier.
        for z in [-0.015, 0.014] {
            self.block(vec3(-0.009, 0.5, z), vec3(0.013, 1., 0.012), RUBBER, ARM);
        }
        for j in -4..=4 {
            let y = j as f32 * 0.116;
            self.block(vec3(0., y, 0.), vec3(0.012, 0.116, 0.012), DARK, BLADE);
        }
        self.block(
            vec3(-0.011, 0., 0.),
            vec3(0.018, 0.488, 0.014),
            BLACK,
            BLADE,
        );
        self.block(
            vec3(-0.017, 0., 0.),
            vec3(0.022, 0.065, 0.054),
            GRAPHITE,
            BLADE,
        );
    }
}
pub(super) fn fill(vertices: &mut [Vertex]) -> [(u32, u32); 3] {
    let mut m = Mesh {
        out: vertices,
        n: 0,
        base: Vec3::ZERO,
        rot: Quat::IDENTITY,
    };
    m.plates();
    m.cabinet();
    let lever = m.n as u32;
    m.controller();
    let blade = m.n as u32;
    m.wiper();
    [
        (0, lever),
        (lever, blade - lever),
        (blade, m.n as u32 - blade),
    ]
}
