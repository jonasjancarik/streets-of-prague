//! Early Prague 15T desk. Metres from the authored eye, X forward, Z right.
//! A bevelled ABS shell, recessed switch surrounds, panel fittings and two
//! live displays. The controller and its end cap move as a unit.
use glam::{Quat, Vec3, vec3};
use sop_world::models::tram_service::Vertex;

pub const DESK: usize = 80;
pub const LEVER: usize = DESK + 1;
pub const GRIP: usize = DESK + 2;
pub const PIVOT: [f64; 3] = [0.569, -0.450, -0.389];
pub(super) const VERTICES: usize = 36_000;

// Millimetre coordinates on the front plate and its two folded wings.
// Both the pick plane and moulding are derived from this one layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Dim,
    Bright,
    Bell,
    Reset,
    Open,
    First,
    Close,
    Emergency,
    Release,
    Automatic,
    Day,
    Brightness,
    AutoBrightness,
    Test,
    Left,
    Right,
    Up,
    Down,
    West,
    East,
    Ten,
    Fifteen,
    Twenty,
    Thirty,
    Forty,
    Fifty,
    Plus,
    Minus,
}
pub const BUTTONS: [Button; 28] = [
    Button::Dim,
    Button::Bright,
    Button::Bell,
    Button::Reset,
    Button::Open,
    Button::First,
    Button::Close,
    Button::Emergency,
    Button::Release,
    Button::Automatic,
    Button::Day,
    Button::Brightness,
    Button::AutoBrightness,
    Button::Test,
    Button::Left,
    Button::Right,
    Button::Up,
    Button::Down,
    Button::West,
    Button::East,
    Button::Ten,
    Button::Fifteen,
    Button::Twenty,
    Button::Thirty,
    Button::Forty,
    Button::Fifty,
    Button::Plus,
    Button::Minus,
];
const CENTRE: Vec3 = vec3(0.876, -0.304, 0.);
fn plate(side: i32) -> (Vec3, Quat) {
    let s = side as f32;
    (
        CENTRE + Vec3::Z * (s * 0.326),
        Quat::from_rotation_z(-0.31) * Quat::from_rotation_y(-s * 0.39),
    )
}
impl Button {
    fn layout(self) -> (i32, f32, f32, f32) {
        use Button::*;
        let (panel, x, y, r) = match self {
            Dim => (0, -263., -10., 11.),
            Bright => (0, -263., 15., 11.),
            Bell => (1, 23., 75., 12.),
            Reset => (0, 144., 67., 12.),
            Open => (1, 81., 13., 20.),
            First => (1, 81., -57., 20.),
            Close => (1, 148., 13., 20.),
            Release => (1, 148., -57., 20.),
            Emergency => (1, 286., -57., 24.),
            Automatic => (1, 204., 4., 13.),
            Day => (0, -116., 105., 12.),
            Brightness => (0, 58., 105., 12.),
            AutoBrightness => (0, 87., 105., 12.),
            Test => (0, -230., -7., 12.),
            Left => (0, 223., -33., 11.),
            Right => (0, 279., -33., 11.),
            Up => (0, 251., 27., 11.),
            Down => (0, 251., -26., 11.),
            West => (0, 222., 1., 11.),
            East => (0, 280., 1., 11.),
            _ => (
                0,
                -117. + 26. * (self as usize - Ten as usize) as f32,
                -105.,
                12.,
            ),
        };
        (panel, x * 0.001, y * 0.001, r * 0.001)
    }
    fn depth(self) -> f32 {
        match self {
            Self::Emergency => 0.037,
            Self::Open | Self::Close | Self::First | Self::Release => 0.017,
            _ => 0.006,
        }
    }
}
pub struct Panel {
    clip: glam::DMat4,
    size: [f64; 2],
}

impl crate::Renderer {
    pub fn tram_panel(&self, camera: sop_core::Camera, size: [u32; 2]) -> Option<Panel> {
        if size.contains(&0) {
            return None;
        }
        let cab = self.tram_service.as_ref()?.cab_view(camera.eye)?;
        let (p, v) = camera.matrices(size[0] as f32 / size[1] as f32);
        Some(Panel {
            clip: p * v * cab,
            size: size.map(f64::from),
        })
    }
}
impl Panel {
    fn plane(&self, key: Button) -> glam::DMat4 {
        let (side, z, y, _) = key.layout();
        let (base, q) = plate(side);
        let point = base + q * vec3(-key.depth(), y, z);
        self.clip * glam::DMat4::from_rotation_translation(q.as_dquat(), point.as_dvec3())
    }
    pub fn centre(&self, key: Button) -> Option<[f64; 2]> {
        let c = self.plane(key).w_axis;
        if c.w <= 0. || c.x.abs() > c.w || c.y.abs() > c.w {
            return None;
        }
        Some([
            (1. + c.x / c.w) * self.size[0] * 0.5,
            (1. - c.y / c.w) * self.size[1] * 0.5,
        ])
    }
    pub fn hit(&self, x: f64, y: f64) -> Option<Button> {
        let u = 2. * x / self.size[0] - 1.;
        let v = 1. - 2. * y / self.size[1];
        BUTTONS.into_iter().find(|&key| {
            let inverse = self.plane(key).inverse();
            let from = inverse.project_point3(glam::dvec3(u, v, 0.));
            let to = inverse.project_point3(glam::dvec3(u, v, 0.9));
            let ray = to - from;
            if ray.x <= 0. || from.x >= 0. {
                return false;
            }
            let point = from - ray * (from.x / ray.x);
            let r = f64::from(key.layout().3);
            point.y.abs() < r && point.z.abs() < r
        })
    }
}

type Colour = [f32; 3];
const DARK: Colour = [0.009, 0.013, 0.017];
const TRIM: Colour = [0.037, 0.047, 0.055];
const ABS: Colour = [0.129, 0.157, 0.177];
const EDGE: Colour = [0.225, 0.257, 0.28];
const WHITE: Colour = [0.75, 0.79, 0.77];
const YELLOW: Colour = [1., 0.54, 0.026];
const RED: Colour = [0.79, 0.018, 0.012];
const GREEN: Colour = [0.025, 0.47, 0.19];
struct Mesh<'a> {
    out: &'a mut [Vertex],
    n: usize,
    base: Vec3,
    rotation: Quat,
}
impl Mesh<'_> {
    fn tri(&mut self, p: [Vec3; 3], c: Colour, tag: f32, uv: [[f32; 2]; 3]) {
        let normal = self.rotation * ((p[1] - p[0]).cross(p[2] - p[0])).normalize();
        for (pt, uv) in p.into_iter().zip(uv) {
            self.out[self.n] = Vertex {
                position: (self.base + self.rotation * pt).to_array(),
                normal: normal.to_array(),
                colour: c,
                glow: tag,
                opening: [0.; 3],
                uv,
            };
            self.n += 1;
        }
    }
    fn face(&mut self, p: [Vec3; 4], c: Colour, tag: f32) {
        self.tri([p[0], p[1], p[2]], c, tag, [[0., 0.], [1., 0.], [1., 1.]]);
        self.tri([p[2], p[3], p[0]], c, tag, [[1., 1.], [0., 1.], [0., 0.]]);
    }
    fn screen(&mut self, centre: Vec3, h: f32, w: f32, id: f32) {
        let u = Vec3::Z * w * 0.5;
        let v = Vec3::Y * h * 0.5;
        self.tri(
            [centre - u + v, centre - u - v, centre + u - v],
            DARK,
            id,
            [[0., 0.], [0., 1.], [1., 1.]],
        );
        self.tri(
            [centre + u - v, centre + u + v, centre - u + v],
            DARK,
            id,
            [[1., 1.], [1., 0.], [0., 0.]],
        );
    }
    // A clipped rectangle extruded along the panel normal. Size is depth,
    // height, width. A second inset ring catches highlights round the fascia.
    fn piece(&mut self, centre: Vec3, size: Vec3, cut: f32, c: Colour, tag: f32) {
        let b = (size.min_element() * 0.13).min(0.004);
        let ring = |x: f32, inset: f32| {
            let h = size.y / 2. - inset;
            let w = size.z / 2. - inset;
            let k = cut.min(h * 0.94).min(w * 0.94);
            [
                (h, w - k),
                (h - k, w),
                (-h + k, w),
                (-h, w - k),
                (-h, -w + k),
                (-h + k, -w),
                (h - k, -w),
                (h, -w + k),
            ]
            .map(|(y, z)| centre + vec3(x, y, z))
        };
        let a = ring(-size.x / 2., b);
        let m = ring(-size.x / 2. + b, 0.);
        let z = ring(size.x / 2., 0.);
        for i in 0..8 {
            let j = (i + 1) % 8;
            self.tri(
                [centre - Vec3::X * size.x / 2., a[j], a[i]],
                c,
                tag,
                [[0.; 2]; 3],
            );
            self.tri(
                [centre + Vec3::X * size.x / 2., z[i], z[j]],
                c,
                tag,
                [[0.; 2]; 3],
            );
            self.face([a[i], a[j], m[j], m[i]], c.map(|v| v * 1.25), tag);
            self.face([m[i], m[j], z[j], z[i]], c.map(|v| v * 0.76), tag);
        }
    }
    // Lathed caps with a turned lip. Y/Z coordinates on the fascia.
    fn cap(&mut self, z: f32, y: f32, r: f32, x: f32, c: Colour, tag: f32) {
        let centre = vec3(-x, y, z);
        let segments = if r < 0.007 { 8 } else if r < 0.015 { 12 } else { 20 };
        let rim = |i: usize| {
            let a = i as f32 * std::f32::consts::TAU / segments as f32;
            vec3(0., a.sin(), a.cos()) * r
        };
        for i in 0..segments {
            let (a, b) = (rim(i), rim(i + 1));
            let (l, h) = (centre + a * 0.88, centre + b * 0.88);
            let d = Vec3::X * (r * 0.17);
            self.tri([centre, l, h], c, tag, [[0.; 2]; 3]);
            self.face(
                [l, centre + a + d, centre + b + d, h],
                c.map(|v| v * 1.35),
                tag,
            );
            self.face(
                [
                    centre + a + d,
                    a + vec3(0., y, z),
                    b + vec3(0., y, z),
                    centre + b + d,
                ],
                c.map(|v| v * 0.52),
                tag,
            );
        }
    }
    fn plate(&mut self, side: i32) {
        (self.base, self.rotation) = plate(side);
    }
    fn slab(&mut self, z: f32, y: f32, w: f32, h: f32, x: f32, c: Colour) {
        // Vent slots, screw slots and adhesive foils have no visible sides.
        if w < 0.10 {
            let p = vec3(-x,y,z);
            let u = Vec3::Z * w * 0.5;
            let v = Vec3::Y * h * 0.5;
            self.face([p-u+v,p-u-v,p+u-v,p+u+v],c,0.);
        } else {
            self.piece(vec3(-x + 0.002, y, z), vec3(0.004, h, w), 0.004, c, 0.);
        }
    }
    fn legend(&mut self, z: f32, y: f32, label: &str) {
        // Five-row silkscreen capitals. Merge runs within a row.
        let step = 0.00155;
        for (i, ch) in label.bytes().enumerate() {
            let bits = match ch {
                b'A' => 0o25755,
                b'B' => 0o65656,
                b'C' => 0o34443,
                b'D' => 0o65556,
                b'E' => 0o74647,
                b'F' => 0o74644,
                b'G' => 0o34553,
                b'H' => 0o55755,
                b'I' => 0o72227,
                b'J' => 0o11152,
                b'K' => 0o55655,
                b'L' => 0o44447,
                b'M' => 0o57755,
                b'N' => 0o57555,
                b'O' => 0o25552,
                b'P' => 0o65644,
                b'R' => 0o65655,
                b'S' => 0o34216,
                b'T' => 0o72222,
                b'U' => 0o55557,
                b'V' => 0o55552,
                b'Y' => 0o55222,
                b'Z' => 0o71247,
                _ => 0,
            };
            for row in 0..5 {
                let line = (bits >> (12 - 3 * row)) & 7;
                let mut col = 0;
                while col < 3 {
                    if line & (4 >> col) == 0 {
                        col += 1;
                        continue;
                    }
                    let first = col;
                    while col < 3 && line & (4 >> col) != 0 {
                        col += 1;
                    }
                    self.screen(
                        vec3(
                            -0.0037,
                            y + (2 - row) as f32 * step,
                            z + (4. * i as f32 - 2. * label.len() as f32
                                + (first + col) as f32 * 0.5)
                                * step,
                        ),
                        step,
                        step * (col - first) as f32,
                        3.,
                    );
                }
            }
        }
    }
}
pub(super) fn fill(vertices: &mut [Vertex]) -> [(u32, u32); 3] {
    let mut m = Mesh {
        out: vertices,
        n: 0,
        base: Vec3::ZERO,
        rotation: Quat::IDENTITY,
    };
    let shell = [0.27, 0.29, 0.30];
    let fascia = [0.026, 0.028, 0.031];
    let foil = [0.189, 0.195, 0.18];
    // Folded instrument binnacle, continuous scarlet edge, black lower grip.
    for side in [-1, 0, 1] {
        m.plate(side);
        let z = side as f32 * 0.165;
        let w = if side == 0 { 0.652 } else { 0.33 };
        m.piece(vec3(0.082, 0., z), vec3(0.158, 0.27, w), 0.012, TRIM, 0.);
        m.piece(
            vec3(0.006, 0., z),
            vec3(0.012, 0.262, w - 0.002),
            0.008,
            fascia,
            0.,
        );
        m.piece(
            vec3(0.033, 0.135, z),
            vec3(0.105, 0.015, w + 0.006),
            0.005,
            RED,
            6.,
        );
        m.piece(vec3(0., -0.143, z), vec3(0.049, 0.026, w), 0.011, DARK, 0.);
        m.piece(
            vec3(0.046, -0.239, z),
            vec3(0.107, 0.169, w),
            0.008,
            shell,
            if side == 0 { 4. } else { 5. },
        );
        for x in [z - w * 0.5 + 0.012, z + w * 0.5 - 0.012] {
            for y in [-0.115, 0.115] {
                m.cap(x, y, 0.0055, 0.002, WHITE, 0.);
                m.slab(x, y, 0.006, 0.0016, 0.003, DARK);
            }
        }
    }
    m.plate(0);
    m.slab(0., 0., 0.355, 0.251, 0.002, [0.069, 0.085, 0.097]);
    m.slab(-0.011, 0., 0.272, 0.182, 0.003, DARK);
    m.screen(vec3(-0.0036, 0., -0.011), 0.176, 0.264, 1.);
    for i in 0..15 {
        m.slab(-0.154 + i as f32 * 0.022, 0.127, 0.017, 0.003, 0.002, DARK);
    }
    for i in 0..9 {
        let x = (i as f32 - 4.) * 0.029;
        if !matches!(i, 0 | 6 | 7) {
            m.screen(vec3(-0.004, 0.105, x), 0.022, 0.024, 150. + i as f32);
        }
    }
    for i in 1..5 {
        m.screen(
            vec3(-0.004, 0.067 - i as f32 * 0.034, 0.144),
            0.023,
            0.022,
            160. + i as f32,
        );
    }
    for i in 8..10 {
        m.screen(
            vec3(-0.004, -0.105, -0.117 + i as f32 * 0.026),
            0.021,
            0.022,
            170. + i as f32,
        );
    }
    // Left telltales and exterior lighting panel.
    for i in 0..6 {
        let z = -0.289 + 0.018 * i as f32;
        m.slab(z, 0.078, 0.018, 0.053, 0.002, foil);
        for j in 0..2 {
            let c = if j == 0 {
                [GREEN, RED, YELLOW, GREEN, GREEN, GREEN][i]
            } else {
                [RED, YELLOW, YELLOW, [0.025, 0.23, 0.86], GREEN, RED][i]
            };
            m.cap(
                z,
                0.089 - 0.022 * j as f32,
                0.0086,
                0.004,
                c,
                60. + (2 * i + j) as f32,
            );
        }
    }
    for (z, y) in [
        (-0.263, 0.002),
        (-0.230, 0.002),
        (-0.195, 0.002),
        (-0.269, -0.074),
        (-0.228, -0.074),
    ] {
        m.slab(z, y, 0.029, 0.055, 0.002, foil);
        for d in [-0.012, 0.012] {
            m.cap(z, y + d, 0.0105, 0.004, DARK, 0.);
        }
    }
    m.legend(-0.263, -0.035, "JAS");
    m.legend(-0.230, -0.035, "TEST");
    m.legend(-0.239, -0.111, "OSVETLENI");
    m.legend(0.250, 0.115, "MECHANICKA BRZDA");
    for i in 0..2 {
        m.slab(0.25, 0.094 - 0.03 * i as f32, 0.096, 0.026, 0.002, foil);
        for j in 0..4 {
            m.cap(
                0.217 + 0.022 * j as f32,
                0.094 - 0.03 * i as f32,
                0.0095,
                0.005,
                if i == 0 { RED } else { YELLOW },
                72. + i as f32,
            );
        }
    }
    m.legend(0.25, -0.056, "ZRCATKA");
    for x in [0.222, 0.278] {
        m.slab(x, -0.09, 0.032, 0.048, 0.002, foil);
        for y in [-0.101, -0.078] {
            m.cap(x, y, 0.009, 0.004, DARK, 0.);
        }
    }
    m.plate(-1);
    // Electrical and heating controls on the left wing.
    for (i, z) in [-0.052, -0.107, -0.162, -0.217, -0.272].into_iter().enumerate() {
        for y in [-0.061, 0.055] {
            m.slab(z, y, 0.043, 0.078, 0.002, foil);
            m.cap(z, y + 0.017, 0.013, 0.004,
                if i == 2 && y > 0. { RED } else if i == 3 { GREEN } else { YELLOW }, 0.);
            m.cap(z, y - 0.017, 0.013, 0.005, DARK, 0.);
        }
    }
    m.legend(-0.162, 0.105, "TISEN");
    m.legend(-0.243, 0.105, "BATERIE");
    m.legend(-0.08, -0.113, "TOPENI");
    m.plate(1);
    m.slab(0.114, -0.022, 0.129, 0.138, 0.002, WHITE);
    m.slab(0.114, -0.022, 0.125, 0.134, 0.003, foil);
    for (x, y, label) in [
        (0.081, -0.014, "OTEVIRANI"),
        (0.148, -0.014, "ZAVIRANI"),
        (0.081, -0.099, "PRVNI"),
        (0.148, -0.099, "UVOLNENI"),
        (0.204, -0.023, "AUTOMAT"),
        (0.286, -0.094, "STOP"),
        (0.024, 0.049, "ZVONEK"),
    ] {
        m.legend(x, y, label);
    }
    for x in [0.023, 0.078, 0.132, 0.203, 0.257] {
        m.slab(x, 0.079, 0.036, 0.054, 0.002, foil);
        for y in [0.068, 0.09] {
            m.cap(x, y, 0.01, 0.004, if y > 0.08 { YELLOW } else { DARK }, 0.);
        }
    }
    for y in [0.004, -0.066] {
        m.slab(0.023, y, 0.032, 0.052, 0.002, foil);
        m.cap(0.023, y, 0.011, 0.006, DARK, 0.);
    }
    m.cap(0.205, -0.062, 0.022, 0.013, DARK, 0.);
    m.cap(0.205, -0.062, 0.012, 0.046, TRIM, 0.);
    // The angled terminal and left electrical bank wrap around the seat.
    for side in [-1, 1] {
        m.plate(side);
        m.base += m.rotation * vec3(0., 0., 0.33 * side as f32);
        m.rotation = Quat::from_rotation_z(-0.31) * Quat::from_rotation_y(-0.88 * side as f32);
        let z = 0.132 * side as f32;
        m.piece(
            vec3(0.048, 0., z),
            vec3(0.096, 0.261, 0.264),
            0.023,
            fascia,
            0.,
        );
        m.piece(
            vec3(0.03, 0.134, z),
            vec3(0.079, 0.015, 0.27),
            0.006,
            RED,
            0.,
        );
        m.piece(
            vec3(0.052, -0.174, z),
            vec3(0.15, 0.083, 0.27),
            0.009,
            ABS,
            0.,
        );
        if side > 0 {
            m.slab(z, 0., 0.22, 0.163, 0.003, EDGE);
            m.screen(vec3(-0.004, 0., z), 0.151, 0.208, 2.);
        } else {
            for j in 0..5 {
                for y in [-0.059, 0.055] {
                    let x = -0.035 - 0.047 * j as f32;
                    m.slab(x, y, 0.036, 0.067, 0.002, foil);
                    m.cap(
                        x,
                        y + 0.014,
                        0.012,
                        0.004,
                        if j % 2 == 0 { YELLOW } else { GREEN },
                        0.,
                    );
                    m.cap(x, y - 0.014, 0.012, 0.004, DARK, 0.);
                }
            }
        }
    }
    for key in BUTTONS {
        let (side, z, y, r) = key.layout();
        m.plate(side);
        let id = key as usize;
        let x = key.depth();
        let tag = 10. + id as f32;
        if matches!(id, 4..=8) {
            m.cap(z, y, r * 1.14, 0.006, WHITE, 0.);
            m.cap(z, y, r * 1.04, 0.009, DARK, 0.);
            m.cap(
                z,
                y,
                r,
                x,
                match id {
                    6 | 7 => RED,
                    8 => YELLOW,
                    _ => GREEN,
                },
                tag,
            );
        }
        m.screen(vec3(-x - 0.0004, y, z), 1.8 * r, 1.8 * r, tag + 100.);
    }
    m.base = Vec3::from_array(PIVOT.map(|v| v as f32));
    m.rotation = Quat::IDENTITY;
    m.piece(
        vec3(0., -0.036, 0.),
        vec3(0.387, 0.066, 0.245),
        0.017,
        ABS,
        0.,
    );
    m.piece(vec3(0., 0., 0.), vec3(0.335, 0.012, 0.216), 0.014, DARK, 0.);
    m.piece(
        vec3(0., 0.013, 0.057),
        vec3(0.201, 0.032, 0.042),
        0.008,
        TRIM,
        0.,
    );
    let desk = m.n as u32;
    m.base = Vec3::ZERO;
    m.piece(
        vec3(0., 0.079, 0.057),
        vec3(0.031, 0.149, 0.024),
        0.009,
        DARK,
        0.,
    );
    m.piece(
        vec3(0., 0.15, -0.009),
        vec3(0.058, 0.055, 0.144),
        0.023,
        TRIM,
        0.,
    );
    let lever = m.n as u32;
    // The dial is drawn on the LCD. Use the third draw for the grip end.
    m.piece(
        vec3(0., 0.15, 0.068),
        vec3(0.046, 0.046, 0.014),
        0.018,
        DARK,
        0.,
    );
    [(0, desk), (desk, lever - desk), (lever, m.n as u32 - lever)]
}

#[test]
fn picking_follows_view_and_rejects_rearward_camera() {
    for aspect in [1.33, 1.6, 2.1] {
        let p = glam::DMat4::perspective_rh(1.13, aspect, 0.05, 6000.);
        for yaw in [-0.07, 0.12] {
            let view = glam::DMat4::look_to_rh(
                glam::DVec3::ZERO,
                glam::dvec3(1., -0.32, yaw),
                glam::DVec3::Y,
            );
            let mut panel = Panel {
                clip: p * view,
                size: [900. * aspect, 900.],
            };
            for key in BUTTONS {
                let Some([x, y]) = panel.centre(key) else {
                    continue;
                };
                assert_eq!(panel.hit(x, y), Some(key));
            }
            assert_eq!(panel.hit(0., 0.), None);
            panel.clip *= glam::DMat4::from_rotation_y(std::f64::consts::PI);
            assert_eq!(panel.hit(panel.size[0] / 2., 650.), None);
        }
    }
}

#[test]
fn cab_ranges_are_contiguous_and_finite() {
    let mut vertices = vec![bytemuck::Zeroable::zeroed(); VERTICES];
    let ranges = fill(&mut vertices);
    let mut end = 0;
    for (start, count) in ranges {
        assert_eq!(start, end);
        assert!(count > 0 && count % 3 == 0);
        end += count;
    }
    for v in &vertices[..end as usize] {
        assert!(v.position.iter().chain(&v.normal).all(|x| x.is_finite()));
        assert!((Vec3::from_array(v.normal).length() - 1.).abs() < 0.001);
    }
}
