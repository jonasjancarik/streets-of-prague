//! Early Prague 15T desk. Metres from the authored eye, X forward, Z right.
//! A bevelled ABS shell, recessed switch surrounds, panel fittings and two
//! live displays. Only the handle and speed pointer need moving transforms.
use glam::{Quat, Vec3, vec3};
use sop_world::models::tram_service::Vertex;

pub const DESK: usize = 80;
pub const LEVER: usize = DESK + 1;
pub const NEEDLE: usize = DESK + 2;
pub const DIAL: [f64; 3] = [0.813, -0.308, -0.029];
pub const PIVOT: [f64; 3] = [0.542, -0.443, -0.319];
pub(super) const VERTICES: usize = 36_000;
// The pick planes and keycaps share the same transform in eye space.
const DECK: Vec3 = vec3(0.657, -0.412, 0.047);
const MUSHROOM: Vec3 = vec3(0.61, -0.414, 0.378);
const TILT: f32 = -1.26;
fn key_z(index: usize) -> f32 { -0.185 + index as f32 * 0.061 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button { Dim, Bright, Bell, Reset, Open, Cancel, Close, Emergency }
pub const BUTTONS: [Button; 8] = [Button::Dim, Button::Bright, Button::Bell,
    Button::Reset, Button::Open, Button::Cancel, Button::Close, Button::Emergency];

pub struct Panel {
    clip: glam::DMat4,
    size: [f64;2],
}

impl crate::Renderer {
    pub fn tram_panel(&self, camera: sop_core::Camera, size: [u32;2]) -> Option<Panel> {
        if size.contains(&0) {return None;}
        let cab = self.tram_service.as_ref()?.cab_view(camera.eye)?;
        let (p,v) = camera.matrices(size[0] as f32 / size[1] as f32);
        Some(Panel { clip: p*v*cab, size: size.map(f64::from) })
    }
}
impl Panel {
    fn plane(&self, key: Button) -> glam::DMat4 {
        let q = Quat::from_rotation_z(TILT);
        let point = if key == Button::Emergency {
            MUSHROOM + q*vec3(-0.0895,0.,0.)
        } else {
            DECK + q*vec3(-0.027,0.025,key_z(key as usize))
        };
        self.clip * glam::DMat4::from_rotation_translation(q.as_dquat(), point.as_dvec3())
    }
    pub fn centre(&self, key: Button) -> Option<[f64;2]> {
        let c = self.plane(key).w_axis;
        if c.w <= 0. || c.x.abs() > c.w || c.y.abs() > c.w {return None;}
        Some([(1.+c.x/c.w)*self.size[0]*0.5,(1.-c.y/c.w)*self.size[1]*0.5])
    }
    pub fn hit(&self,x:f64,y:f64) -> Option<Button> {
        let u = 2.*x/self.size[0]-1.;
        let v = 1.-2.*y/self.size[1];
        BUTTONS.into_iter().find(|&key| {
            let inverse = self.plane(key).inverse();
            let from = inverse.project_point3(glam::dvec3(u,v,0.));
            let to = inverse.project_point3(glam::dvec3(u,v,0.9));
            let ray = to-from;
            if ray.x <= 0. || from.x >= 0. {return false;}
            let point = from - ray*(from.x/ray.x);
            if key == Button::Emergency { point.y.hypot(point.z) < 0.038 }
            else {point.y.abs()<0.023 && point.z.abs()<0.024}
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
    fn key(&mut self, y: f32, z: f32, c: Colour, tag: f32) {
        self.piece(vec3(0., y, z), vec3(0.012, 0.035, 0.035), 0.009, DARK, 0.);
        self.piece(vec3(-0.009, y, z), vec3(0.012, 0.026, 0.026), 0.009, c, tag);
    }
}
pub(super) fn fill(vertices: &mut [Vertex]) -> [(u32, u32); 3] {
    let mut m = Mesh {
        out: vertices,
        n: 0,
        base: Vec3::ZERO,
        rotation: Quat::IDENTITY,
    };
    m.piece(
        vec3(0.79, -0.627, 0.16),
        vec3(0.59, 0.36, 1.56),
        0.055,
        ABS,
        0.,
    );
    m.piece(
        vec3(0.771, -0.469, 0.154),
        vec3(0.647, 0.073, 1.596),
        0.019,
        DARK,
        0.,
    );
    m.piece(
        vec3(0.767, -0.447, 0.154),
        vec3(0.64, 0.044, 1.582),
        0.012,
        ABS,
        0.,
    );
    // Main display with sun hood, membrane keys and corner fasteners.
    m.base = vec3(0.83, -0.318, 0.);
    m.piece(
        vec3(0.075, 0., 0.),
        vec3(0.16, 0.269, 0.402),
        0.029,
        TRIM,
        0.,
    );
    m.piece(vec3(0., 0., 0.), vec3(0.026, 0.253, 0.388), 0.018, DARK, 0.);
    m.piece(
        vec3(0.014, 0.137, 0.),
        vec3(0.199, 0.014, 0.413),
        0.006,
        TRIM,
        0.,
    );
    m.screen(vec3(-0.014, 0., 0.), 0.192, 0.319, 1.);
    for i in 0..9 {
        let z = (i as f32 - 4.) * 0.035;
        for y in [-0.11, 0.11] {
            m.piece(
                vec3(-0.014, y, z),
                vec3(0.006, 0.017, 0.029),
                0.003,
                ABS,
                0.,
            );
            m.screen(vec3(-0.0172, y, z), 0.002, 0.009, 3.);
        }
    }
    for i in 0..5 {
        m.piece(
            vec3(-0.015, (i as f32 - 2.) * 0.037, 0.177),
            vec3(0.008, 0.029, 0.018),
            0.003,
            TRIM,
            0.,
        );
    }
    for y in [-0.113, 0.113] {
        for z in [-0.18, 0.18] {
            m.piece(vec3(-0.014, y, z), Vec3::splat(0.007), 0.003, EDGE, 0.);
        }
    }
    // Left auxiliary switch bank and louvred demister.
    m.base = vec3(0.79, -0.355, -0.316);
    m.rotation = Quat::from_rotation_y(-0.31);
    m.piece(
        vec3(0.064, 0., 0.),
        vec3(0.125, 0.183, 0.217),
        0.014,
        TRIM,
        0.,
    );
    for i in 0..8 {
        m.piece(
            vec3(-0.002, 0.015 + i as f32 * 0.008, 0.),
            vec3(0.01, 0.0045, 0.17),
            0.002,
            DARK,
            0.,
        );
    }
    for i in 0..4 {
        m.key(
            -0.038,
            -0.069 + i as f32 * 0.046,
            if i == 0 { YELLOW } else { ABS },
            0.,
        );
    }
    // Right: line terminal, keypad and a separate emergency mushroom.
    m.base = vec3(0.79, -0.335, 0.367);
    m.rotation = Quat::from_rotation_y(0.29);
    m.piece(
        vec3(0.069, 0., 0.),
        vec3(0.14, 0.214, 0.296),
        0.02,
        TRIM,
        0.,
    );
    m.piece(vec3(0., 0., 0.), vec3(0.018, 0.19, 0.278), 0.012, DARK, 0.);
    m.screen(vec3(-0.01, 0.005, -0.037), 0.139, 0.165, 2.);
    for row in 0..4 {
        for col in 0..3 {
            let colr = match (row, col) {
                (3, 0) => RED,
                (3, 2) => GREEN,
                _ => ABS,
            };
            m.piece(
                vec3(
                    -0.012,
                    0.054 - row as f32 * 0.036,
                    0.065 + col as f32 * 0.025,
                ),
                vec3(0.012, 0.029, 0.021),
                0.003,
                colr,
                0.,
            );
        }
    }
    // Inclined command deck. Negative X faces the driver's eyes.
    m.base = DECK;
    m.rotation = Quat::from_rotation_z(TILT);
    m.piece(
        vec3(0.013, 0., 0.),
        vec3(0.052, 0.197, 0.48),
        0.022,
        TRIM,
        0.,
    );
    for (i, c) in [ABS, ABS, YELLOW, ABS, GREEN, WHITE, RED]
        .into_iter()
        .enumerate()
    {
        let z = key_z(i);
        m.piece(
            vec3(-0.012, 0.025, z),
            vec3(0.016, 0.046, 0.048),
            0.006,
            DARK,
            0.,
        );
        m.piece(
            vec3(-0.02, 0.025, z),
            vec3(0.014, 0.035, 0.038),
            0.004,
            c,
            10. + i as f32,
        );
        m.screen(vec3(-0.0272, 0.025, z), 0.029, 0.031, 20. + i as f32);
        m.screen(vec3(-0.015, 0.061, z), 0.003, 0.02, 3.);
        m.key(-0.041, z, if i == 2 { YELLOW } else { ABS }, 0.);
    }
    m.base = MUSHROOM;
    m.piece(Vec3::ZERO, vec3(0.05, 0.162, 0.154), 0.024, TRIM, 0.);
    m.piece(
        vec3(-0.029, 0., 0.),
        vec3(0.018, 0.096, 0.096),
        0.031,
        YELLOW,
        0.,
    );
    m.piece(
        vec3(-0.05, 0., 0.),
        vec3(0.031, 0.038, 0.038),
        0.015,
        DARK,
        0.,
    );
    m.piece(
        vec3(-0.073, 0., 0.),
        vec3(0.033, 0.071, 0.071),
        0.023,
        RED,
        17.,
    );
    // Gate and corrugated gaiter.
    m.base = Vec3::from_array(PIVOT.map(|v| v as f32));
    m.rotation = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
    m.piece(Vec3::ZERO, vec3(0.07, 0.231, 0.162), 0.018, TRIM, 0.);
    for i in 0..5 {
        let w = 0.124 - i as f32 * 0.014;
        m.piece(
            vec3(-0.036 - i as f32 * 0.008, 0., 0.),
            vec3(0.012, w + 0.022, w),
            0.015,
            DARK,
            0.,
        );
    }
    let desk = m.n as u32;
    m.base = Vec3::ZERO;
    m.rotation = Quat::IDENTITY;
    m.piece(
        vec3(0., 0.101, 0.),
        vec3(0.027, 0.17, 0.026),
        0.008,
        EDGE,
        0.,
    );
    m.piece(
        vec3(0., 0.176, 0.),
        vec3(0.069, 0.063, 0.143),
        0.018,
        DARK,
        0.,
    );
    m.piece(
        vec3(-0.006, 0.191, 0.),
        vec3(0.067, 0.044, 0.131),
        0.014,
        TRIM,
        0.,
    );
    m.piece(
        vec3(0., 0.179, 0.073),
        vec3(0.029, 0.027, 0.012),
        0.009,
        YELLOW,
        0.,
    );
    for i in 0..5 {
        m.piece(
            vec3(-0.04, 0.187, (i as f32 - 2.) * 0.017),
            vec3(0.003, 0.024, 0.004),
            0.001,
            DARK,
            0.,
        );
    }
    let lever = m.n as u32;
    m.piece(
        vec3(0., 0.043, 0.),
        vec3(0.001, 0.044, 0.003),
        0.0004,
        YELLOW,
        7.,
    );
    [(0, desk), (desk, lever - desk), (lever, m.n as u32 - lever)]
}

#[test]
fn picking_follows_view_and_rejects_rearward_camera() {
    for aspect in [1.33,1.6,2.1] {
        let p = glam::DMat4::perspective_rh(1.13, aspect, 0.05, 6000.);
        for yaw in [-0.07,0.12] {
            let view = glam::DMat4::look_to_rh(glam::DVec3::ZERO,glam::dvec3(1.,-0.32,yaw),glam::DVec3::Y);
            let mut panel = Panel {clip:p*view,size:[900.*aspect,900.]};
            for key in BUTTONS {
                let [x,y]=panel.centre(key).unwrap();
                assert_eq!(panel.hit(x,y),Some(key));
            }
            assert_eq!(panel.hit(0.,0.),None);
            panel.clip *= glam::DMat4::from_rotation_y(std::f64::consts::PI);
            assert_eq!(panel.hit(panel.size[0]/2.,650.),None);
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
