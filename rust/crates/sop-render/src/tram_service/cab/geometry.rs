//! Close-detail 15T desk. Material IDs are decoded by instruments.wgsl.
//! Build once per tram bank. No per-frame tessellation or uploaded video.
use super::*;

mod caps;
mod fittings;
mod grab;
mod header;
mod keys;
mod moulding;
mod seat;
mod traveller;
mod wings;
use std::f32::consts::{FRAC_PI_2, TAU};

type Paint = [f32; 3];
const WINDOW_FRAME: Vec3 = vec3(0., view::WINDOW as f32, 0.);
const DARK: Paint = [0.009, 0.011, 0.013];
const RUBBER: Paint = [0.014, 0.017, 0.019];
const BLACK: Paint = [0.024, 0.029, 0.034];
const GRAPHITE: Paint = [0.048, 0.059, 0.072];
const GREY: Paint = [0.115, 0.135, 0.151];
const IVORY: Paint = [0.56, 0.60, 0.58];
const STEEL: Paint = [0.31, 0.35, 0.37];
const RED: Paint = [0.59, 0.009, 0.014];
const PRINT: u32 = 3;
const CHROME: u32 = 4;
const SEAL: u32 = 5;
const LACQUER: u32 = 6;
const VINYL: u32 = 7;
const SATIN: u32 = 8;
const FLOOR: u32 = 9;
const DECK_FINISH: u32 = 98;
const KICK: u32 = 99;
const KEYS: u32 = 95;
const BLIND: u32 = 11;
const SCREW: u32 = 13;
const ARM: u32 = 15;
const BLADE: u32 = 16;
const RAIL: u32 = 17;
const MUSHROOM: u32 = 18;
const GRILLE: u32 = 19;
const PEDAL: u32 = 12;
const TOP: u32 = 14;
const LIGHT: u32 = 20;
const AUX_LIGHT: u32 = 90;
const STALK: u32 = 61;
const PIN: u32 = 62;
const BOOT: u32 = 63;
const COLLAR: u32 = 64;
const FLANGE: u32 = 65;
const STEM: u32 = 66;
const GRIP: u32 = 67;
const SLEEVE: u32 = 68;
const CAP_SKIRT: u32 = 79;
const GRIP_END: u32 = 80;
const TOEBOARD: u32 = 81;
const ENAMEL: u32 = 82;
const CYLINDER: u32 = 83;
const PIVOT_CAP: u32 = 84;
const PEN: u32 = 85;
const KEY: u32 = 100;

struct Mesh<'a> {
    out: &'a mut [Vertex],
    n: usize,
    indices: &'a mut [u16],
    count: usize,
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
    ) -> u16 {
        self.out[self.n] = Vertex {
            position: (self.base + self.rot * pt).to_array(),
            normal: (self.rot * normal).to_array(),
            colour: c,
            glow: tag as f32,
            opening: param,
            uv,
        };
        self.n += 1;
        (self.n - 1) as u16
    }
    fn emit(&mut self, indices: &[u16]) {
        self.indices[self.count..self.count + indices.len()].copy_from_slice(indices);
        self.count += indices.len();
    }
    fn place(&mut self, base: Vec3, rot: Quat) {
        self.base = base;
        self.rot = rot;
    }
    fn card(&mut self, p: Vec3, u: Vec3, v: Vec3, c: Paint, tag: u32, rect: [f32; 4]) {
        let norm = u.cross(v).normalize();
        let [a, b, c0, d] = [[0., 0.], [0., 1.], [1., 1.], [1., 0.]].map(|[x, y]| {
            let uv = [rect[0] + x * rect[2], rect[1] + y * rect[3]];
            self.vertex(
                p + u * (x - 0.5) + v * (0.5 - y),
                norm,
                c,
                tag,
                uv,
                [x, y, 0.],
            )
        });
        self.emit(&[a, b, c0, c0, d, a]);
    }
    fn face(&mut self, p: Vec3, w: f32, h: f32, c: Paint, tag: u32) {
        self.card(p, Vec3::Z * w, Vec3::Y * h, c, tag, [0., 0., 1., 1.]);
    }
    fn block(&mut self, p: Vec3, size: Vec3, c: Paint, tag: u32) {
        // Unprinted sheets do not use face UVs. Share the eight corners
        // and mark them for flat shading in cab_finish. The interpolated
        // *unit cube* corner has good precision even for a 2 mm plate or a
        // car several kilometres from the scene origin.
        if matches!(
            tag,
            SEAL | VINYL
                | SATIN
                | TOP
                | FLOOR
                | TOEBOARD
                | ENAMEL
                | DECK_FINISH
                | KICK
                | KEYS
                | 52
                | 60
        ) {
            let start = self.n as u16;
            for k in 0u16..8 {
                let coord = |bit| if k & bit == 0 { -1. } else { 1. };
                let d = vec3(coord(1u16), coord(2u16), coord(4u16));
                self.vertex(
                    p + size * d * 0.5,
                    d.normalize(),
                    c,
                    tag,
                    [0.; 2],
                    [0., -8., 0.],
                );
            }
            for i in 0..3 {
                let u = 1 << ((i + 1) % 3);
                let v = 1 << ((i + 2) % 3);
                let a = start + (1 << i);
                self.emit(&[a, a + u, a + u + v, a + u + v, a + v, a]);
                self.emit(&[
                    start,
                    start + v,
                    start + v + u,
                    start + v + u,
                    start + u,
                    start,
                ]);
            }
        } else {
            self.extrusion(p, size, c, tag, true);
        }
    }
    fn extrusion(&mut self, p: Vec3, size: Vec3, c: Paint, tag: u32, ends: bool) {
        let xyz = [Vec3::X * size.x, Vec3::Y * size.y, Vec3::Z * size.z];
        for i in 0..(if ends { 3 } else { 2 }) {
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
        self.arc(origin, axis, profile, segments, segments);
    }
    fn arc(
        &mut self,
        origin: Vec3,
        axis: Vec3,
        profile: &[(f32, f32, Paint, u32)],
        segments: usize,
        steps: usize,
    ) {
        let q = Quat::from_rotation_arc(Vec3::X, axis.normalize());
        let points = (steps + 1).min(segments);
        let mut last_rim = None;
        for ring in profile.windows(2) {
            let (a, r, c, id) = ring[0];
            let (b, s, _, _) = ring[1];
            let slope = vec3(r - s, b - a, 0.).normalize();
            // Keep the hard creases and paint boundaries. The shallow
            // transitions on the grip, push-buttons and lamp collars share
            // one ring with bisected normals. A flat cap has just one pole.
            let rim = |m: &mut Self,
                       axial: f32,
                       radius: f32,
                       previous: Option<(u16, Vec3, Paint, u32)>| {
                let shared = previous.filter(|&(_, normal, colour, tag)| {
                    tag == id
                        && colour == c
                        && normal.dot(slope) > 0.62
                        && normal.y != 0.
                        && slope.y != 0.
                });
                let first = shared.map_or(m.n as u16, |v| v.0);
                if radius == 0. && slope.y == 0. {
                    let p = origin + q * (Vec3::X * axial);
                    return (m.vertex(p, q * slope, c, id, [0.5; 2], [0.; 3]), 0u16);
                }
                for j in 0..points {
                    let (sn, cs) = (j as f32 * TAU / segments as f32).sin_cos();
                    let d = vec3(0., sn, cs);
                    let n = q * (Vec3::X * slope.x + d * slope.y);
                    if shared.is_some() {
                        let v = &mut m.out[usize::from(first) + j];
                        v.normal = (Vec3::from(v.normal) + m.rot * n).normalize().to_array();
                    } else {
                        let uv = [cs * 0.5 + 0.5, 0.5 - sn * 0.5];
                        let p = origin + q * (Vec3::X * axial + d * radius);
                        m.vertex(p, n, c, id, uv, [0.; 3]);
                    }
                }
                (first, 1)
            };
            let (lo, l) = rim(self, a, r, last_rim);
            let (hi, h) = rim(self, b, s, None);
            last_rim = Some((hi, slope, c, id));
            for j in 0..steps as u16 {
                let k = (j + 1) % segments as u16;
                if s != 0. {
                    self.emit(&[lo + j * l, hi + j * h, hi + k * h]);
                }
                if r != 0. {
                    self.emit(&[hi + k * h, lo + k * l, lo + j * l]);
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
        let (u, v, tw, th) = TILES[(side + 3) as usize];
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
                print_top(side) - y * 0.001,
                (x - width(side) as f32 * 0.5) * 0.001,
            ),
            Vec3::Z * w * 0.001,
            Vec3::Y * h * 0.001,
            BLACK,
            tag,
            rect,
        );
    }
    // Mitre the lower padded rail at the true bend of the steel sheet.
    fn rail_joint(&mut self, first: usize, side: i32) {
        let half = width(side) as f32 * 0.0005;
        let undo = self.rot.conjugate();
        for v in &mut self.out[first..self.n] {
            let mut px = undo * (Vec3::from_array(v.position) - self.base);
            let dir = if px.z < 0. { -1 } else { 1 };
            if (side + dir).abs() > 3 {
                continue;
            }
            let neighbour = plate(side + dir).1;
            let turn = self.rot.angle_between(neighbour);
            px.z = dir as f32 * (half + px.x * (0.5 * turn).tan());
            v.position = (self.base + self.rot * px).to_array();
        }
    }

    fn plates(&mut self) {
        self.moulding();
        for side in -3..=3 {
            (self.base, self.rot) = plate(side);
            let w = width(side) as f32 * 0.001;
            self.blank(side);
            // The rescue button and battery keys share one unbroken wing.
            let (left, right) = match side {
                -3 => (0.8, 0.),
                -2 => (0., 0.8),
                _ => (0.8, 0.8),
            };
            let ink = width(side) as f32 - left - right;
            self.panel_ink(side, left + ink * 0.5, 130., ink, 259., 0., PRINT);
            // Seamed black bolster under the continuous top moulding.
            let rails = self.n;
            let begin = if side == -3 { 0.015 } else { 0. };
            let end = if side == 3 { 0.015 } else { 0. };
            self.tube(
                vec3(-0.006, -0.146, -w * 0.5 + begin),
                vec3(-0.006, -0.146, w * 0.5 - end),
                0.0165,
                DARK,
                if side == 2 { 71 } else { VINYL },
                24,
            );
            self.rail_joint(rails, side);
            // Four black retainers at the sides of the control monitor.
            // One fastener at each outer corner of the wing sheets.
            let cap = if side == 0 { 0.0058 } else { 0.011 };
            for d in [-1, 1] {
                if side == -3 && d == 1 || side == -2 && d == -1 {
                    continue;
                }
                let margin = match side {
                    0 => 0.008,
                    -3 | 3 if d == side.signum() => 0.032,
                    1 => 0.009,
                    -1 | 2 if d == 1 => 0.0105,
                    _ => 0.015,
                };
                let z = d as f32 * (w * 0.5 - margin);
                let top = match side {
                    0 => 0.103,
                    1 => 0.136,
                    -1 => 0.128,
                    2 if d == -1 => 0.125,
                    _ => 0.108,
                };
                let bottom = if side == 0 { -0.066 } else { -0.112 };
                for y in [bottom, top] {
                    self.face(
                        vec3(-0.0012, y, z),
                        cap,
                        cap,
                        if side == 0 { BLACK } else { STEEL },
                        SCREW,
                    );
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
                        local(side, x - 155, y, 0.002),
                        vec3(0.006, h as f32 * 0.001, w as f32 * 0.001),
                        DARK,
                        SEAL,
                    );
                }
                self.face(local(0, 162, 130, 0.0015), 0.228, 0.171, BLACK, 1);
            }
        }
        self.grab_handle();
        // Separate lens faces carry the mask from the real printed sheet.
        for &(side, x, y, w, id) in LIGHTS {
            (self.base, self.rot) = plate(side);
            self.panel_ink(
                side,
                x as f32,
                y as f32,
                w as f32,
                w as f32,
                if (22..=24).contains(&id) {
                    0.0122
                } else {
                    0.0014
                },
                if id < 32 {
                    LIGHT + id
                } else {
                    AUX_LIGHT + id - 32
                },
            );
        }
        for &button in BUTTONS {
            use Button::*;
            if matches!(
                button,
                Bell | Grip
                    | RailAnnounce
                    | Flash
                    | TurnLeft
                    | TurnRight
                    | SandPedal
                    | BellPedal
                    | ApexDispatch
                    | ApexMenu
                    | ApexAnnounce
                    | ApexStop
                    | ApexDestination
                    | ApexTraffic
                    | ApexVehicle
                    | ApexOperations
            ) {
                continue;
            }
            let (side, x, y, w, h) = button.key();
            if side == 5 {
                continue;
            }
            (self.base, self.rot) = plate(side);
            let p = local(side, x, y, 0.);
            let id = button as u32;
            match button {
                Emergency | Rescue => {
                    // Black socket, sleeved shaft, radiused cap. The face is
                    // printed in UV space so it stays on the moving mushroom.
                    let skirt = self.n;
                    self.turned(
                        p,
                        Vec3::X,
                        &[
                            (-0.034, 0.021, RED, CAP_SKIRT),
                            (-0.032, 0.023, RED, CAP_SKIRT),
                            (-0.019, 0.023, RED, CAP_SKIRT),
                            (-0.017, 0.015, STEEL, CHROME),
                            (-0.006, 0.015, DARK, SEAL),
                            (-0.005, 0.023, BLACK, SEAL),
                            (0., 0.024, BLACK, 0),
                        ],
                        28,
                    );
                    // The shaft disappears into the socket. The red lip
                    // and cap travel as a unit along the wing normal.
                    let motion = (self.rot * Vec3::X * LATCH_TRAVEL).to_array();
                    for v in &mut self.out[skirt..self.n] {
                        if v.glow == CAP_SKIRT as f32 {
                            v.opening = motion;
                        }
                    }
                    self.face(
                        p - Vec3::X * 0.0341,
                        0.042,
                        0.042,
                        RED,
                        MUSHROOM + (button == Rescue) as u32 * 70,
                    );
                }
                Open | First | Close | Release => {
                    self.turned(
                        p,
                        Vec3::X,
                        &[
                            (-0.0105, 0.0126, STEEL, FLANGE),
                            (-0.011, 0.01435, DARK, COLLAR),
                            (-0.009, 0.0168, STEEL, FLANGE),
                            (-0.008, 0.0178, BLACK, SEAL),
                            (0., 0.0178, DARK, 0),
                        ],
                        28,
                    );
                    self.cap(button);
                }
                _ if button.domed() => self.cap(button),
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
        (self.base, self.rot) = plate(2);
        let (_, left, row, _, _) = Button::TurnLeft.key();
        let (_, right, _, _, _) = Button::TurnRight.key();
        let pivot = local(2, (left + right) / 2, row, 0.);
        let first = self.n;
        self.turned(
            pivot,
            Vec3::X,
            &[
                (-0.051, 0., BLACK, STALK),
                (-0.049, 0.0075, BLACK, STALK),
                (-0.033, 0.009, STEEL, PIN),
                (-0.032, 0.004, STEEL, PIN),
                (-0.023, 0.004, DARK, BOOT),
                (-0.021, 0.011, BLACK, BOOT),
                (-0.017, 0.009, BLACK, BOOT),
                (-0.014, 0.014, BLACK, BOOT),
                (-0.010, 0.012, BLACK, BOOT),
                (-0.006, 0.017, BLACK, BOOT),
                (0., 0.018, BLACK, BOOT),
            ],
            22,
        );
        // Preserve the actual panel axis and pivot through both folds.
        // The shader flexes the bellows less than the rigid portion.
        let origin = self.base + self.rot * pivot;
        let normal = self.rot * Vec3::X;
        for v in &mut self.out[first..self.n] {
            let arm = Vec3::from_array(v.position) - origin;
            let flex = (-arm.dot(normal) / 0.023).clamp(0., 1.);
            v.opening = (arm * flex).to_array();
        }
    }

    fn shell(&mut self) {
        self.place(WINDOW_FRAME, Quat::IDENTITY);
        // Reveals meet the existing 2.46 m shell. The desk is offset 34 cm
        // toward the left side, so the offside sill is substantially wider.
        for s in [-1., 1.] {
            let z = 0.34 + s * 1.178;
            let pillar = vec3(0.879, -0.356, 0.34 + s * 1.072);
            let lintel = vec3(0.642, 0.707, 0.34 + s * 1.044);
            self.tube(pillar, lintel, 0.052, BLACK, VINYL, 16);
            self.tube(
                pillar - vec3(0.029, 0., s * 0.044),
                lintel - vec3(0.029, 0., s * 0.044),
                0.012,
                DARK,
                SEAL,
                10,
            );
            self.tube(
                pillar + vec3(0.02, 0., s * 0.05),
                lintel + vec3(0.02, 0., s * 0.05),
                0.022,
                GRAPHITE,
                SATIN,
                10,
            );
            let rear = if s > 0. { 0.215 } else { -0.49 };
            let centre = (rear + 0.805) * 0.5;
            self.block(
                vec3(centre, -0.782, z),
                vec3(0.805 - rear, 0.953, 0.08),
                GRAPHITE,
                SATIN,
            );
            self.block(
                vec3(centre, -0.305, z),
                vec3(0.805 - rear, 0.056, 0.124),
                BLACK,
                VINYL,
            );
            self.tube(
                vec3(rear, -0.265, z),
                vec3(0.809, -0.265, z),
                0.013,
                DARK,
                SEAL,
                10,
            );
            self.tube(
                vec3(-0.423, -0.3, z),
                vec3(-0.423, 0.743, z),
                0.037,
                BLACK,
                VINYL,
                12,
            );
            self.block(
                vec3(0.071, 0.697, z),
                vec3(1.235, 0.17, 0.095),
                BLACK,
                VINYL,
            );
            // Lower window return and the two demister outlets.
            let ledge = vec3(0.942, -0.304, 0.34 + s * 0.916);
            self.block(ledge, vec3(0.081, 0.072, 0.335), GRAPHITE, SATIN);
            self.card(
                ledge + Vec3::Y * 0.037,
                Vec3::Z * 0.257,
                Vec3::X * 0.041,
                BLACK,
                GRILLE,
                [0., 0., 1., 1.],
            );
        }
        // Separate right-hand door, hinged at the front. X/Z rotate together in
        // cab_motion, independently of the six passenger thresholds.
        for x in [-0.321, 0.194] {
            self.block(vec3(x, 0.155, 1.525), vec3(0.029, 0.927, 0.048), RUBBER, 52);
        }
        self.block(
            vec3(-0.064, -0.824, 1.525),
            vec3(0.543, 1.08, 0.052),
            GREY,
            52,
        );
        self.block(
            vec3(-0.064, -0.306, 1.525),
            vec3(0.543, 0.066, 0.089),
            BLACK,
            52,
        );
        self.block(
            vec3(-0.064, 0.598, 1.525),
            vec3(0.543, 0.041, 0.048),
            BLACK,
            52,
        );
        self.block(
            vec3(-0.236, -0.415, 1.484),
            vec3(0.072, 0.101, 0.036),
            BLACK,
            52,
        );
        self.tube(
            vec3(-0.269, -0.414, 1.456),
            vec3(-0.129, -0.414, 1.456),
            0.011,
            STEEL,
            52,
            10,
        );
        self.block(
            vec3(-0.064, -1.318, 1.441),
            vec3(0.543, 0.036, 0.21),
            DARK,
            VINYL,
        );
        self.block(
            vec3(-0.064, -1.295, 1.401),
            vec3(0.505, 0.006, 0.099),
            STEEL,
            SATIN,
        );
        self.place(Vec3::ZERO, Quat::IDENTITY);
        // Rounded scuttle. The upper face disappears behind the desk when seated.
        self.block(
            vec3(1.01, -0.414, 0.34),
            vec3(0.18, 0.27, 1.606),
            BLACK,
            VINYL,
        );
        self.block(
            vec3(0.704, -0.598, 1.098),
            vec3(0.483, 0.27, 0.631),
            GREY,
            SATIN,
        );
        self.block(
            vec3(0.35, -0.896, 1.104),
            vec3(0.26, 0.87, 0.68),
            IVORY,
            SATIN,
        );
        self.block(
            vec3(0.343, -0.474, 1.122),
            vec3(0.292, 0.034, 0.691),
            BLACK,
            VINYL,
        );
        self.block(
            vec3(0.708, -0.468, 1.12),
            vec3(0.467, 0.022, 0.645),
            GRAPHITE,
            SATIN,
        );
        self.block(
            vec3(0.41, -0.766, 0.889),
            vec3(0.52, 0.586, 0.218),
            BLACK,
            VINYL,
        );
        self.block(
            vec3(0.874, -0.483, -0.657),
            vec3(0.123, 0.19, 0.29),
            BLACK,
            VINYL,
        );
        self.block(
            vec3(0.705, -0.443, -0.714),
            vec3(0.32, 0.031, 0.211),
            GRAPHITE,
            SATIN,
        );
        // One folded apron below the glazing. Keep the end grain out
        // of the driver's knee space and follow the mitres on the rail.
        for side in -3i32..=3 {
            (self.base, self.rot) = plate(side);
            let start = self.n;
            self.extrusion(
                vec3(0.036, -0.160, 0.),
                vec3(0.063, 0.072, width(side) as f32 * 0.001),
                DARK,
                VINYL,
                side.abs() == 3,
            );
            self.rail_joint(start, side);
        }
        // Nonslip pad and thermoplastic return below the side window.
        self.place(Vec3::ZERO, Quat::IDENTITY);
        self.block(
            vec3(0.35, -0.451, 1.116),
            vec3(0.224, 0.012, 0.474),
            DARK,
            5,
        );
        self.card(
            vec3(0.35, -0.444, 1.116),
            Vec3::Z * 0.452,
            Vec3::X * 0.209,
            BLACK,
            73,
            [0., 0., 1., 1.],
        );
        // The inner header, gasket and blind guide cables.
        self.place(WINDOW_FRAME, Quat::IDENTITY);
        self.block(
            vec3(0.56, 0.745, 0.34),
            vec3(0.19, 0.18, 2.257),
            BLACK,
            VINYL,
        );
        self.block(
            vec3(0.025, 0.775, 0.34),
            vec3(1.31, 0.09, 2.29),
            GREY,
            VINYL,
        );
        for z in [-0.661, 1.343] {
            self.tube(
                vec3(0.655, -0.046, z),
                vec3(0.655, 0.61, z),
                0.0025,
                BLACK,
                SEAL,
                6,
            );
        }
    }

    fn cabinet(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        // The donor cab plinth reaches 0.70 m over the rail. Lay fixed
        // grey flooring on it and a separate, raised chequer plate between
        // the guides. The five adjustment stops also move the pedal cups.
        self.block(
            vec3(0.203, DECK - 0.024, 0.317),
            vec3(1.493, 0.048, 2.048),
            GREY,
            DECK_FINISH,
        );
        self.block(
            vec3(0.621, TREAD - PLATE_HALF, 0.),
            vec3(0.554, 2. * PLATE_HALF, 0.650),
            GRAPHITE,
            FLOOR,
        );
        self.tube(
            vec3(0.346, TREAD - 0.004, -0.325),
            vec3(0.346, TREAD - 0.004, 0.325),
            0.0042,
            STEEL,
            FLOOR,
            12,
        );
        // Heel scuff rail and two supports under the moving tread.
        for z in [-0.27, 0.27] {
            self.block(
                vec3(0.642, -1.092, z),
                vec3(0.363, 0.141, 0.029),
                BLACK,
                SEAL,
            );
        }
        self.block(
            vec3(0.994, -0.83, 0.),
            vec3(0.156, 0.8, 0.884),
            GRAPHITE,
            TOEBOARD,
        );
        self.block(
            vec3(0.953, -0.488, 0.),
            vec3(0.109, 0.042, 0.772),
            BLACK,
            VINYL,
        );
        self.fittings();
        self.keys();
        for s in [-1., 1.] {
            let at = |x, y, z| vec3(x, y, z * s);
            // The right cabinet terminates against the diagonal rack.
            let (start, end) = if s > 0. { (0.574, 0.91) } else { (0.168, 0.91) };
            let mid = (start + end) * 0.5;
            let len = end - start;
            let top = if s > 0. { -0.468 } else { -0.425 };
            let floor = -1.232;
            let ceiling = top - 0.047;
            self.block(
                at(mid, (ceiling + floor) * 0.5, 0.58),
                vec3(len, ceiling - floor, 0.455),
                IVORY,
                ENAMEL,
            );
            self.block(
                at(mid, top - 0.032, 0.585),
                vec3(len, 0.041, 0.485),
                BLACK,
                VINYL,
            );
            self.tube(
                at(start, top - 0.022, 0.342),
                at(0.894, top - 0.022, 0.342),
                0.016,
                GRAPHITE,
                VINYL,
                16,
            );
            self.block(
                at(mid, top - 0.008, 0.578),
                vec3(len - 0.007, 0.016, 0.456),
                GRAPHITE,
                TOP,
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
                24,
            );
            for j in -3..=3 {
                let y = j as f32 * 0.011;
                // Seven inclined vanes, with no hidden box backs.
                self.card(
                    at(0.774, -0.57 + y, 0.341),
                    -s * Vec3::X * (0.092 - y.abs() * 0.84),
                    vec3(0., 0.005, s * 0.0055),
                    BLACK,
                    SATIN,
                    [0., 0., 1., 1.],
                );
            }
            if s < 0. {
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
                    ENAMEL,
                );
            }
            for z in [0.382, 0.728] {
                for x in [0.225, 0.702] {
                    if x < start {
                        continue;
                    }
                    self.card(
                        at(x, top + 0.001, z),
                        Vec3::Z * 0.014,
                        Vec3::X * 0.014,
                        STEEL,
                        SCREW,
                        [0., 0., 1., 1.],
                    );
                }
            }
            // Short metal plungers in sockets on the moving chequer plate.
            // Only the inner cap moves vertically when pressed.
            (self.base, self.rot) = super::pedal(s > 0.);
            self.turned(
                Vec3::ZERO,
                Vec3::Y,
                &[
                    (-0.002, 0.027, DARK, 53),
                    (0.003, 0.027, STEEL, 53),
                    (0.006, 0.023, STEEL, 53),
                    (0.006, 0.018, DARK, 53),
                    (0.002, 0.016, DARK, 53),
                    (0.002, 0., BLACK, 53),
                ],
                24,
            );
            self.turned(
                Vec3::ZERO,
                Vec3::Y,
                &[
                    (0.002, 0.014, STEEL, 72),
                    (0.021, 0.014, STEEL, 72),
                    (0.023, 0.012, BLACK, 72),
                ],
                24,
            );
            self.card(
                Vec3::Y * PEDAL_TOP,
                Vec3::Z * 0.024,
                Vec3::X * 0.024,
                BLACK,
                PEDAL,
                [0., 0., 1., 1.],
            );
            self.place(Vec3::ZERO, Quat::IDENTITY);
        }

        // Hidden end of the rolling blind and the hand rail on its hem.
        self.place(WINDOW_FRAME, Quat::IDENTITY);
        self.tube(
            vec3(0.67, 0.66, -0.665),
            vec3(0.67, 0.66, 1.345),
            0.043,
            GRAPHITE,
            VINYL,
            16,
        );
        self.face(vec3(0.655, 0.61, 0.34), 2.00, 0.07, GRAPHITE, BLIND);
        self.tube(
            vec3(0.655, 0.575, -0.663),
            vec3(0.655, 0.575, 1.343),
            0.009,
            BLACK,
            RAIL,
            12,
        );
        self.pen();
        // Quadrant and fixed escutcheon of the master controller.
        self.place(PIVOT, Quat::IDENTITY);
        self.block(vec3(0., 0.029, 0.), vec3(0.178, 0.006, 0.081), DARK, SEAL);
        self.arc(
            Vec3::ZERO,
            Vec3::Z,
            &[
                (-0.035, 0., BLACK, SATIN),
                (-0.035, 0.069, GRAPHITE, VINYL),
                (-0.032, 0.072, BLACK, VINYL),
                (-0.016, 0.072, DARK, SEAL),
                (-0.014, 0.069, DARK, SEAL),
                (0.014, 0.069, BLACK, VINYL),
                (0.016, 0.072, BLACK, VINYL),
                (0.032, 0.072, GRAPHITE, VINYL),
                (0.035, 0.071, BLACK, SATIN),
                (0.035, 0., BLACK, 0),
            ],
            44,
            22,
        );
        // Recessed brass head and soft bevel in the quadrant.
        self.card(
            vec3(0., 0.046, 0.0356),
            Vec3::X * 0.021,
            Vec3::Y * 0.021,
            STEEL,
            PIVOT_CAP,
            [0., 0., 1., 1.],
        );
    }

    fn controller(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        // The narrow polished shaft pivots inside the arc of the fixed
        // quadrant. Its pivot and both end switches are shared with Panel.
        self.turned(
            Vec3::ZERO,
            Vec3::Y,
            &[
                (0.051, 0.022, BLACK, VINYL),
                (0.069, 0.022, BLACK, VINYL),
                (0.071, 0.019, DARK, GRIP),
                (0.072, 0.014, STEEL, STEM),
                (0.165, 0.014, STEEL, CHROME),
                (0.168, 0.016, BLACK, GRIP),
                (0.179, 0.017, BLACK, GRIP),
            ],
            28,
        );
        // From the outboard flash plunger through the flared metal sleeve
        // and tapered black grip to the bell on the driver's end.
        let grip = self.n;
        self.turned(
            vec3(0., BELL.y, 0.),
            Vec3::Z,
            &[
                (-0.128, 0., DARK, GRIP_END),
                (-0.128, 0.011, BLACK, GRIP_END),
                (-0.127, 0.013, GRAPHITE, GRIP_END),
                (-0.121, 0.013, BLACK, SEAL),
                (-0.120, 0.016, BLACK, GRIP),
                (-0.117, 0.018, BLACK, GRIP),
                (-0.082, 0.020, BLACK, GRIP),
                (-0.079, 0.022, STEEL, SLEEVE),
                (-0.078, 0.023, STEEL, SLEEVE),
                (-0.042, 0.027, STEEL, SLEEVE),
                (-0.040, 0.027, BLACK, GRIP),
                (-0.038, 0.0275, BLACK, GRIP),
                (-0.035, 0.0275, BLACK, GRIP),
                (0.016, 0.023, BLACK, GRIP),
                (0.020, 0.022, BLACK, GRIP),
                (0.023, 0.019, GRAPHITE, GRIP),
                (0.023, 0.018, DARK, SEAL),
                (0.025, 0.017, BLACK, GRIP),
                (0.028, 0.017, BLACK, GRIP),
                (0.030, 0.015, DARK, SEAL),
                (0.030, 0.012, BLACK, GRIP_END),
                (0.034, 0.012, BLACK, GRIP_END),
                (BELL.z, 0.011, BLACK, 0),
            ],
            32,
        );
        // Keep the plunger-to-collar seam closed. Slot zero is idle.
        for v in &mut self.out[grip..self.n] {
            if v.glow != GRIP_END as f32 {
                continue;
            }
            let z = v.position[2];
            let (button, travel) = if z < 0. {
                (
                    Button::Flash,
                    FLASH_TRAVEL * ((-0.121 - z) / 0.006).clamp(0., 1.),
                )
            } else {
                (
                    Button::Bell,
                    -BELL_TRAVEL * ((z - 0.030) / 0.004).clamp(0., 1.),
                )
            };
            v.opening = [0., travel, (button as u32 + 1) as f32];
        }
        self.place(BELL, Quat::from_rotation_y(FRAC_PI_2));
        self.face(Vec3::ZERO, 0.022, 0.022, BLACK, KEY + Button::Bell as u32);
    }

    fn equipment(&mut self) {
        // Close the diagonal under the APEX with a triangular lid
        // between the rack lip and the two longitudinal shelf edges.
        let (origin, q) = plate(5);
        let point = |depth, z| {
            let at = origin + q * vec3(depth, 0.315, z);
            vec3(at.x, -0.4681, at.z)
        };
        let a = point(-0.003, -0.258);
        let b = point(-0.003, 0.258);
        self.place(Vec3::ZERO, Quat::IDENTITY);
        let [a, b, c, d, e] = [
            a,
            b,
            vec3(b.x, b.y, 0.80),
            vec3(0.644, b.y, 0.80),
            vec3(0.644, a.y, a.z),
        ]
        .map(|p| self.vertex(p, Vec3::Y, BLACK, TOP, [p.z, p.x], [0.; 3]));
        self.emit(&[a, b, c, c, d, a, d, e, a]);
        self.place(origin, q);
        // Sheet, folded top rail and mounting surround. The two printed
        // areas live on the same plane used for physical pointer tests.
        self.block(vec3(0.077, 0., 0.), vec3(0.154, 0.60, 0.518), BLACK, VINYL);
        self.block(
            vec3(0.042, 0.307, 0.),
            vec3(0.126, 0.031, 0.524),
            GRAPHITE,
            VINYL,
        );
        self.tube(
            vec3(-0.012, 0.299, -0.26),
            vec3(-0.012, 0.299, 0.26),
            0.0145,
            BLACK,
            VINYL,
            10,
        );
        self.block(
            local(5, 327, 113, 0.001),
            vec3(0.006, 0.127, 0.321),
            DARK,
            SEAL,
        );
        self.card(
            local(5, 327, 113, 0.0045),
            Vec3::Z * 0.306,
            Vec3::Y * 0.114,
            IVORY,
            54,
            [228., 328., 204., 76.],
        );
        self.card(
            local(5, 326, 336, 0.0045),
            Vec3::Z * 0.320,
            Vec3::Y * 0.284,
            BLACK,
            57,
            [1293., 82., 160., 142.],
        );
        for x in [18, 502] {
            for y in [22, 571] {
                self.face(local(5, x, y, 0.002), 0.016, 0.016, STEEL, SCREW);
            }
        }
        // Recessed safety covers stay closed. They have no input targets.
        for x in [222, 323, 424] {
            self.block(
                local(5, x, 534, 0.007),
                vec3(0.013, 0.073, 0.065),
                DARK,
                SEAL,
            );
            self.face(local(5, x, 534, 0.014), 0.053, 0.06, RED, 58);
        }
        // Receiver and a second, ivory palm microphone on its spring clip.
        self.block(
            local(5, 55, 188, 0.019),
            vec3(0.034, 0.238, 0.068),
            RUBBER,
            SEAL,
        );
        self.block(
            local(5, 55, 188, 0.048),
            vec3(0.035, 0.204, 0.044),
            DARK,
            VINYL,
        );
        for y in [96, 280] {
            self.block(
                local(5, 55, y, 0.067),
                vec3(0.056, 0.062, 0.068),
                BLACK,
                VINYL,
            );
            self.face(local(5, 55, y, 0.096), 0.043, 0.031, DARK, GRILLE);
        }
        let mic = local(5, 138, 293, 0.004);
        self.turned(
            mic,
            -Vec3::X,
            &[
                (0., 0.034, BLACK, SEAL),
                (0.023, 0.047, IVORY, SATIN),
                (0.053, 0.047, IVORY, SATIN),
                (0.071, 0.036, IVORY, SATIN),
                (0.073, 0., IVORY, SATIN),
            ],
            10,
        );
        self.face(mic - Vec3::X * 0.074, 0.066, 0.051, DARK, 59);
        for (x, y) in [(55, 298), (139, 336)] {
            self.tube(
                local(5, x, y, 0.051),
                local(5, x + 6, 599, 0.037),
                0.006,
                BLACK,
                60,
                6,
            );
        }
    }

    fn wiper(&mut self) {
        self.place(Vec3::ZERO, Quat::IDENTITY);
        // The shader fits both parallel arms and the segmented rubber edge
        // to the curved screen. Arm Y interpolates from spindle to carrier.
        for z in [-0.015, 0.014] {
            self.block(vec3(-0.009, 0.5, z), vec3(0.008, 1., 0.007), RUBBER, ARM);
        }
        for j in -4..=4 {
            let y = j as f32 * 0.116;
            self.block(vec3(0., y, 0.), vec3(0.009, 0.116, 0.011), DARK, BLADE);
        }
        self.block(
            vec3(-0.011, 0., 0.),
            vec3(0.011, 0.368, 0.010),
            BLACK,
            BLADE,
        );
        self.block(
            vec3(-0.017, 0., 0.),
            vec3(0.016, 0.036, 0.04),
            GRAPHITE,
            BLADE,
        );
    }
}
pub(super) fn fill(vertices: &mut [Vertex]) -> [(u32, u32); 4] {
    let (out, tail) = vertices.split_at_mut(UNIQUE);
    let mut m = Mesh {
        out,
        indices: bytemuck::cast_slice_mut(tail),
        count: 0,
        n: 0,
        base: Vec3::ZERO,
        rot: Quat::IDENTITY,
    };
    m.plates();
    m.shell();
    m.wings();
    m.overhead();
    m.cabinet();
    m.seat();
    let lever = m.count as u32;
    m.controller();
    let blade = m.count as u32;
    m.wiper();
    m.equipment();
    (m.base, m.rot) = plate(3);
    m.block(
        local(3, 145, 124, 0.001),
        vec3(0.005, 0.151, 0.205),
        DARK,
        SEAL,
    );
    m.face(local(3, 145, 124, 0.0045), 0.180, 0.132, BLACK, 2);
    let traveller = m.count as u32;
    m.traveller();
    [
        (0, lever),
        (lever, blade - lever),
        (blade, traveller - blade),
        (traveller, m.count as u32 - traveller),
    ]
}
