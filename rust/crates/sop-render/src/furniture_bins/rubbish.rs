//! Small native pavement details. Append their triangles to the furniture
//! vertex bank once and instance them in the spare tail of the same pose buffer.
use super::{Frame, Status, detail::Writer, paving};
use glam::{Mat4, Vec3};
use sop_world::native_bins::rubbish::{Item, Piece};
use std::f32::consts::TAU;

const SIDES: usize = 24;
const CUP_SIDES: usize = 14;
const BOTTLE_SIDES: usize = 10;
const CONTENTS: u32 = 2 * BOTTLE_SIDES as u32 * (2 * 11 + 1) + 12 + 2 * (2 + 3 * 5);
// Triangles per kind. Keep these in Item::ALL order.
const TRIANGLES: [u32; Item::COUNT] = [
    SIDES as u32 * (10 * 2 + 1),
    16 + 2 + 4 * 4 + 2 * 11 + CONTENTS,
    CUP_SIDES as u32 * (10 * 2 + 2),
    6 * 2 + 3 * 2,
    6 * (4 * 2 + 2),
    CAN_SIDES as u32 * (8 * 2 + 2) + 2,
    2 * 18,
    7 * (4 * 2 + 1) + 4,
    2 * 5 * 2 + 2 * 8,
    BOTTLE_SIDES as u32 * (10 * 2 + 2),
    6 * (3 * 2 + 2),
];
const CAN_SIDES: usize = 10;
pub(super) const BYTES: usize = {
    let mut total = 0;
    let mut i = 0;
    while i < TRIANGLES.len() {
        total += TRIANGLES[i] as usize * 3 * 44;
        i += 1;
    }
    total
};
pub(super) fn ranges() -> impl Iterator<Item = (u32, u32)> {
    let mut start = (sop_world::furniture_placement::models::BYTES / 44) as u32 + 6;
    TRIANGLES
        .map(|n| {
            let first = start;
            start += 3 * n;
            (first, 3 * n)
        })
        .into_iter()
}

impl Writer<'_> {
    fn sack(&mut self) {
        // Uneven folds converge on an off-centre drawstring. The crumpled
        // polythene neck flares out again above it.
        let mut last = [[0.; 3]; SIDES];
        for (row, [y, radius, shift, crush, fold]) in [
            [0., 0.13, 0., 0.84, 0.09],
            [0.02, 0.176, 0., 0.86, 0.05],
            [0.06, 0.202, 0.002, 0.88, 0.05],
            [0.15, 0.207, 0.007, 0.91, 0.06],
            [0.225, 0.197, 0.002, 0.88, 0.08],
            [0.29, 0.165, 0.008, 0.86, 0.13],
            [0.345, 0.112, 0.024, 0.84, 0.22],
            [0.403, 0.032, 0.046, 0.77, 0.35],
            [0.41, 0.033, 0.046, 0.77, 0.06],
            [0.419, 0.033, 0.047, 0.77, 0.06],
            [0.47, 0.086, 0.08, 0.35, 0.37],
        ]
        .into_iter()
        .enumerate()
        {
            let ring = std::array::from_fn(|i| {
                let a = i as f32 * TAU / SIDES as f32;
                let (s, c) = (a + y * 0.74).sin_cos();
                let rad =
                    radius * (1. + fold * ((i % 2) as f32 - 0.5 + (a * 3. + y * 18.).cos() * 0.49));
                let lip = match row {
                    1..=5 => 0.016,
                    10 => 0.031,
                    _ => 0.,
                };
                [
                    shift + rad * c,
                    y + lip * (a * 5. + y * 28.).sin(),
                    rad * crush * s,
                ]
            });
            if row != 0 {
                let colour = [
                    0x1d2228, 0x22272e, 0x272d35, 0x2b323a, 0x2e353d, 0x30373f, 0x2d333b, 0xd6a960, 0xb88f47, 0x343c45,
                ][row - 1];
                self.strip(colour, last, ring);
            }
            last = ring;
        }
        for i in 0..SIDES {
            self.triangle(0x171b20, last[(i + 1) % SIDES], last[i], [0.05, 0.423, 0.]);
        }
    }
    fn carton(&mut self) {
        // The shipping label, barcode, and torn-off strip of parcel tape
        // sit on the front. Each flap folds back through a different angle.
        let a = [-0.175, 0.13, -0.125];
        let b = [0.175, 0.14, -0.125];
        let c = [0.175, 0.126, 0.125];
        let d = [-0.175, 0.136, 0.125];
        let bottom = [a, b, c, d].map(|[x, _, z]| [x, 0., z]);
        self.strip(0xb1875c, bottom, [a, b, c, d]);
        // The bank culls back faces. Line the inside with darker kraft paper.
        self.strip(0x926746, [a, b, c, d], bottom);
        self.quad(0x664831, [bottom[3], bottom[2], bottom[1], bottom[0]]);
        for (colour, [e, f, g, h]) in [
            (
                0xb5895a,
                [b, c, [0.051, 0.114, 0.125], [0.051, 0.11, -0.125]],
            ),
            (
                0xcaa477,
                [d, a, [-0.23, 0.241, -0.125], [-0.227, 0.243, 0.125]],
            ),
            (
                0xd2ab7b,
                [a, b, [0.175, 0.178, -0.24], [-0.175, 0.174, -0.238]],
            ),
            (
                0xc99e6d,
                [c, d, [-0.175, 0.181, 0.24], [0.175, 0.183, 0.233]],
            ),
        ] {
            self.quad(colour, [e, f, g, h]);
            self.quad(colour, [h, g, f, e]);
        }
        let mut label = |x: f32, y: f32, w: f32, h: f32, z, colour| {
            self.quad(
                colour,
                [[x, y, z], [x + w, y, z], [x + w, y + h, z], [x, y + h, z]],
            );
        };
        label(-0.066, 0.025, 0.132, 0.083, 0.126, 0xeee8d7);
        for i in 0..8 {
            label(
                -0.051 + i as f32 * 0.009,
                0.037,
                if i % 3 == 0 { 0.004 } else { 0.002 },
                0.028,
                0.127,
                0x423931,
            );
        }
        label(-0.051, 0.081, 0.085, 0.01, 0.127, 0x716357);
        label(0.102, 0., 0.043, 0.127, 0.126, 0x956436);
        // The right-hand flap folds inward at x = 51 mm. Leave the space
        // beneath it empty. Both bottles stand on the floor of the carton.
        self.bottle(-0.109, 0.042, 1., 0x20533c, 0xeee2ba, 0xb53929);
        self.bottle(-0.008, 0.011, 0.84, 0x743c1c, 0xe9b652, 0x722c1b);
        self.newspaper();
    }

    fn bottle(&mut self, x: f32, z: f32, scale: f32, glass: u32, paper: u32, band: u32) {
        let ring = |y: f32, r: f32| {
            std::array::from_fn::<_, BOTTLE_SIDES, _>(|i| {
                let (s, c) = (TAU * i as f32 / BOTTLE_SIDES as f32).sin_cos();
                [x + r * c, y * scale, z + r * s]
            })
        };
        let mut last = ring(0., 0.032);
        for (height, radius, colour) in [
            (0.012, 0.038, 0x25231b),
            (0.084, 0.038, glass),
            (0.145, 0.038, paper),
            (0.156, 0.038, band),
            (0.173, 0.038, glass),
            (0.205, 0.016, glass),
            (0.256, 0.013, glass),
            (0.258, 0.016, glass),
            (0.266, 0.016, glass),
            (0.266, 0.010, glass),
            (0.248, 0.010, 0x191f17),
        ] {
            let next = ring(height, radius);
            self.strip(colour, last, next);
            last = next;
        }
        for i in 0..BOTTLE_SIDES {
            self.triangle(
                0x10160e,
                last[(i + 1) % BOTTLE_SIDES],
                last[i],
                [x, 0.248 * scale, z],
            );
        }
    }

    fn newspaper(&mut self) {
        // Folded stack leaning against the back wall. Print only the part
        // above the flap, with broken column rules at readable scale.
        let p = |x: f32, y: f32, depth: f32| [x, y, -0.052 - y * 0.19 + depth];
        let face = |d| {
            [
                p(-0.158, 0., d),
                p(0.038, 0., d),
                p(0.038, 0.222, d),
                p(-0.158, 0.222, d),
            ]
        };
        let [a, b, c, d] = face(-0.022);
        self.strip(0xaaa18a, face(0.), [a, b, c, d]);
        self.quad(0xeee6ce, face(0.));
        self.quad(0xc9c0a7, [d, c, b, a]);
        let mut print = |x, y, w: f32, h: f32, colour| {
            self.quad(
                colour,
                [
                    p(x, y, 0.001),
                    p(x + w, y, 0.001),
                    p(x + w, y + h, 0.001),
                    p(x, y + h, 0.001),
                ],
            );
        };
        print(-0.15, 0.202, 0.104, 0.013, 0x982627);
        print(-0.15, 0.195, 0.18, 0.003, 0x4b4945);
        for x in [-0.15, -0.089, -0.028] {
            for i in 0..5 {
                let width = if i == 4 { 0.032 } else { 0.053 };
                print(x, 0.184 - i as f32 * 0.009, width, 0.004, 0x696453);
            }
        }
    }
    fn ticket(&mut self) {
        let mut edge = (-0.069, 0.019);
        for (x, y, colour) in [
            (-0.056, 0.008, 0xd59833),
            (-0.022, 0.002, 0xeee0b0),
            (0.009, 0.008, 0xd5ba82),
            (0.04, 0.002, 0xf2e3bf),
            (0.054, 0.005, 0xc78e3a),
            (0.069, 0.013, 0xe8d7b6),
        ] {
            let (a, b) = edge;
            self.quad(
                colour,
                [[a, b, -0.031], [a, b, 0.031], [x, y, 0.031], [x, y, -0.031]],
            );
            edge = (x, y);
        }
        for z in [-0.018, -0.010, -0.002] {
            self.quad(
                0x5b544b,
                [
                    [-0.021, 0.003, z],
                    [-0.021, 0.003, z + 0.004],
                    [0.007, 0.009, z + 0.004],
                    [0.007, 0.009, z],
                ],
            );
        }
    }
    /// An empty drink can somebody stepped on, with its opened tab end.
    fn can(&mut self) {
        self.tipped::<CAN_SIDES>(
            &[
                (-0.058, 0.021, 0x8d9193),
                (-0.055, 0.026, 0xb9bdbf),
                (-0.05, 0.0325, 0xc9cdce),
                (-0.022, 0.032, 0x1f6b5c),
                (-0.004, 0.0235, 0x1f6b5c),
                (0.012, 0.0245, 0xe9e2cf),
                (0.047, 0.0325, 0x1f6b5c),
                (0.056, 0.027, 0xc9cdce),
                (0.053, 0.0235, 0x777b7d),
            ],
            |x| 0.0332 - x * x * 1.4,
        );
        let x = 0.0536;
        self.quad(0x15181a, [[x, 0.037, -0.008], [x, 0.049, -0.006], [x, 0.049, 0.006], [x, 0.037, 0.008]]);
    }
    /// A delivery box left half open, grease showing through the lid.
    fn pizza_box(&mut self) {
        let w = 0.165;
        let tray = |y: f32| [[-w, y, -w], [w, y, -w], [w, y, w], [-w, y, w]];
        self.strip(0xb99265, tray(0.), tray(0.038));
        // Inside of the tray, seen under the lid.
        self.quad(0x8a6a45, [[-w, 0.012, w], [w, 0.012, w], [w, 0.012, -w], [-w, 0.012, -w]]);
        let (s, c) = 0.36f32.sin_cos();
        // The lid turns on the back edge.
        let lid = |u: f32, v: f32, lift: f32| [u, 0.038 + v * s + lift * c, -w + v * c - lift * s];
        let long = 2. * w - 0.004;
        let mut sheet = |colour, u0, v0, u1, v1, lift| {
            self.quad(colour, [lid(u0, v1, lift), lid(u1, v1, lift), lid(u1, v0, lift), lid(u0, v0, lift)]);
        };
        sheet(0xeae2d2, -w, 0., w, long, 0.);
        sheet(0xb3272b, -0.1, 0.1, 0.1, 0.112, 0.0008);
        sheet(0xb3272b, -0.1, 0.205, 0.1, 0.217, 0.0008);
        sheet(0x2f6a3f, -0.075, 0.125, 0.075, 0.19, 0.0008);
        for i in 0..5 {
            let x = -0.06 + 0.026 * i as f32;
            sheet(0xf2ead8, x, 0.136, x + 0.013, 0.179, 0.0014);
        }
        sheet(0xc9ab7c, 0.03, 0.235, 0.085, 0.29, 0.0008);
        // Underside and the front flap that no longer tucks in.
        self.quad(0xc7a375, [lid(-w, 0., -0.001), lid(w, 0., -0.001), lid(w, long, -0.001), lid(-w, long, -0.001)]);
        let flap = |u: f32, d: f32| {
            let [x, y, z] = lid(u, long, 0.);
            [x, y - d, z + d * 0.25]
        };
        self.quad(0xe2d8c5, [flap(-w, 0.036), flap(w, 0.036), flap(w, 0.), flap(-w, 0.)]);
        self.quad(0xc7a375, [flap(-w, 0.), flap(w, 0.), flap(w, 0.036), flap(-w, 0.036)]);
    }
    /// Tied off by its own handles.
    fn dog_bag(&mut self) {
        let ring = |y: f32, r: f32| {
            std::array::from_fn::<_, 7, _>(|i| {
                let (s, c) = (TAU * i as f32 / 7.).sin_cos();
                let r = r * (1. + 0.13 * ((i * 3 % 7) as f32 / 3. - 1.));
                [r * c * 1.15, y, r * s]
            })
        };
        let mut last = ring(0., 0.024);
        for (y, r, colour) in [(0.012, 0.035, 0x1d2420), (0.028, 0.033, 0x262e29), (0.041, 0.013, 0x1a201d), (0.047, 0.007, 0x2b342e)] {
            let next = ring(y, r);
            self.strip(colour, last, next);
            last = next;
        }
        for i in 0..7 {
            self.triangle(0x2b342e, last[(i + 1) % 7], last[i], [0., 0.05, 0.]);
        }
        for side in [-1f32, 1.] {
            let [a, b, c] = [[0., 0.045, 0.005 * side], [side * 0.034, 0.068, 0.012], [side * 0.03, 0.058, -0.012]];
            self.triangle(0x2f3932, a, b, c);
            self.triangle(0x2f3932, a, c, b);
        }
    }
    /// A leaflet that has curled in the damp: headline, picture, small print.
    fn leaflet(&mut self) {
        let height = |x: f32| 0.003 + 0.9 * (x + 0.02).max(0.).powi(2) + 0.5 * (-x - 0.06).max(0.).powi(2) * 4.;
        let xs = [-0.105f32, -0.065, -0.02, 0.03, 0.07, 0.105];
        for i in 0..5 {
            let (a, b) = (xs[i], xs[i + 1]);
            let face = [[a, height(a), -0.07], [a, height(a), 0.07], [b, height(b), 0.07], [b, height(b), -0.07]];
            self.quad([0xe8b63a, 0xe8b63a, 0xece6d8, 0xece6d8, 0xe4decf][i], face);
            let [p, q, r, s] = face;
            self.quad(0xb9b4a6, [s, r, q, p]);
        }
        let mut print = |x0: f32, x1: f32, z0: f32, z1: f32, colour| {
            let y = |x| height(x) + 0.0008;
            self.quad(colour, [[x0, y(x0), z0], [x0, y(x0), z1], [x1, y(x1), z1], [x1, y(x1), z0]]);
        };
        print(-0.098, -0.07, -0.058, 0.03, 0x8f2430);
        print(-0.06, -0.026, -0.058, 0.058, 0x2f5a7c);
        for i in 0..6 {
            let x = -0.012 + 0.0068 * i as f32;
            print(x, x + 0.0028, -0.058, if i % 3 == 2 { 0.01 } else { 0.05 }, 0x5f5a50);
        }
    }
    /// A paper napkin screwed up and dropped.
    fn napkin(&mut self) {
        let ring = |row: usize, y: f32, r: f32| {
            std::array::from_fn::<_, 6, _>(|i| {
                let k = ((i * 37 + row * 53) % 11) as f32 / 10.;
                let (s, c) = (TAU * (i as f32 + 0.3 * row as f32) / 6.).sin_cos();
                let r = r * (0.72 + 0.5 * k);
                [r * c * 1.2, (y + (k - 0.5) * 0.008).max(0.), r * s]
            })
        };
        let rings = [ring(0, 0.001, 0.016), ring(1, 0.01, 0.027), ring(2, 0.023, 0.024), ring(3, 0.032, 0.01)];
        for (k, colour) in [0xd3cec2, 0xe9e5da, 0xf1eee6].into_iter().enumerate() {
            self.strip(colour, rings[k], rings[k + 1]);
        }
        for i in 0..6 {
            self.triangle(0xdedacd, rings[3][(i + 1) % 6], rings[3][i], [0.002, 0.034, 0.001]);
            self.triangle(0xb8b3a6, rings[0][i], rings[0][(i + 1) % 6], [0., 0., 0.]);
        }
    }
    fn tipped<const N: usize>(&mut self, profile: &[(f32, f32, u32)], height: impl Fn(f32) -> f32) {
        let ring = |x: f32, radius: f32| {
            std::array::from_fn::<_, N, _>(|i| {
                let (s, c) = (i as f32 * TAU / N as f32).sin_cos();
                [x, height(x) + radius * s, radius * c]
            })
        };
        let mut previous = ring(profile[0].0, profile[0].1);
        for &(x, radius, colour) in &profile[1..] {
            let next = ring(x, radius);
            self.strip(colour, previous, next);
            previous = next;
        }
        for k in [0, profile.len() - 1] {
            let (x, radius, colour) = profile[k];
            let mut end = ring(x, radius);
            if k != 0 {
                end.reverse();
            }
            for i in 0..N {
                self.triangle(colour, [x, height(x), 0.], end[i], end[(i + 1) % N]);
            }
        }
    }
}

/// Round a kind's gentle bends: where faces meet below the crease angle they share
/// one normal, so a bottle reads as glass and a sack as soft film.
fn soften(vertices: &mut [u8], crease: f32) {
    let mut faces: Vec<(Vec3, Vec3)> = Vec::with_capacity(vertices.len() / 44);
    for triangle in vertices.chunks_exact(3 * 44) {
        let points: [[f32; 11]; 3] = bytemuck::pod_read_unaligned(triangle);
        let [a, b, c] = points.map(|p| Vec3::from_slice(&p));
        // Twice the area, so slivers count for little.
        let face = (b - a).cross(c - a);
        faces.extend([(a, face), (b, face), (c, face)]);
    }
    let least = crease.to_radians().cos();
    for (vertex, &(at, own)) in vertices.chunks_exact_mut(44).zip(&faces) {
        let one = own.normalize();
        let sum: Vec3 = faces
            .iter()
            .filter(|(p, n)| p.distance_squared(at) < 1e-9 && n.dot(one) >= least * n.length())
            .map(|(_, n)| *n)
            .sum();
        vertex[12..24].copy_from_slice(bytemuck::bytes_of(&sum.normalize().to_array()));
    }
}
/// Degrees between faces that still read as one surface, in Item::ALL order.
const CREASE: [f32; Item::COUNT] = [66., 40., 40., 35., 62., 42., 20., 70., 35., 42., 32.];

pub(super) fn append(bytes: &mut Vec<u8>) {
    let start = bytes.len();
    write(bytes);
    let mut rest = &mut bytes[start..];
    for (triangles, crease) in TRIANGLES.into_iter().zip(CREASE) {
        let (own, after) = rest.split_at_mut(triangles as usize * 3 * 44);
        soften(own, crease);
        rest = after;
    }
}
fn write(bytes: &mut Vec<u8>) {
    let mut w = Writer(bytes);
    w.sack();
    w.carton();
    // Thin, rolled lip and shaded paper interior. The wider end rests
    // a little higher than the foot of the cup.
    w.tipped::<CUP_SIDES>(
        &[
            (-0.057, 0.031, 0xede6d9),
            (-0.037, 0.033, 0xefe7d6),
            (-0.031, 0.034, 0x8e3231),
            (0.023, 0.041, 0xb84439),
            (0.029, 0.042, 0x8e3231),
            (0.053, 0.045, 0xeee5d3),
            (0.055, 0.048, 0xd4cdbd),
            (0.059, 0.048, 0xfffaea),
            (0.059, 0.043, 0xeee9dc),
            (0.026, 0.039, 0xc4b8a4),
            (-0.054, 0.029, 0x8a7563),
        ],
        |x| 0.039 + x * 0.145,
    );
    w.ticket();
    w.tipped::<6>(
        &[
            (-0.017, 0.004, 0xd69446),
            (0.004, 0.004, 0xd69446),
            (0.011, 0.004, 0xe5dfcd),
            (0.015, 0.0038, 0x5e5147),
            (0.017, 0.0033, 0x343130),
        ],
        |_| 0.004,
    );
    w.can();
    w.pizza_box();
    w.dog_bag();
    w.leaflet();
    // An empty beer bottle on its side.
    w.tipped::<BOTTLE_SIDES>(
        &[
            (-0.118, 0.026, 0x3b2412),
            (-0.114, 0.0325, 0x4a2c14),
            (-0.075, 0.033, 0x4a2c14),
            (-0.02, 0.0332, 0xe7dfc6),
            (-0.012, 0.0332, 0x2d5b3a),
            (0.028, 0.0325, 0x4a2c14),
            (0.068, 0.0165, 0x4a2c14),
            (0.106, 0.0135, 0x4a2c14),
            (0.114, 0.0145, 0x5a3617),
            (0.119, 0.0125, 0x5a3617),
            (0.112, 0.0095, 0x140c07),
        ],
        |x| if x < 0.028 { 0.0335 } else { 0.0335 - (x - 0.028) * 0.19 },
    );
    w.napkin();
}
/// Material slots after the shelter lightbox (43). The fittings took 49 and 50.
fn slot(item: Item) -> f32 {
    let i = item as usize as f32;
    if i < 5. { 44. + i } else { 46. + i }
}

fn visible(p: &Piece, eye: Vec3, clip: Mat4) -> bool {
    let m = Mat4::from_cols_array(&p.matrix);
    let r = p.item.radius() as f32;
    let reach = match p.item {
        Item::Sack | Item::Carton => 42.,
        Item::PizzaBox => 34.,
        Item::Cup | Item::Ticket | Item::Can | Item::Leaflet | Item::Bottle | Item::DogBag => 18.,
        Item::Napkin => 14.,
        Item::Filter => 8.,
    };
    m.w_axis.truncate().distance_squared(eye) < reach * reach
        && crate::city_cars::visible([[-r, 0., -r], [r, r * 2.1, r]], clip * m)
}

impl Frame {
    pub(super) fn prepare_rubbish(&mut self, camera: &crate::CameraUniform, status: &mut Status) {
        let clip = Mat4::from_cols_array_2d(&camera.view_projection);
        let eye = Vec3::from_slice(&camera.eye);
        let limit = (self.paving.len() + 112).min(paving::CAPACITY);
        for item in Item::ALL {
            for pin in &self.next_pins {
                for p in pin.receipt.rubbish() {
                    if self.paving.len() >= limit {
                        return;
                    }
                    if p.item != item || !visible(p, eye, clip) {
                        continue;
                    }
                    let mut m = p.matrix;
                    m[3] = slot(item);
                    self.paving.push(m);
                    status.rubbish_visible[item as usize] += 1;
                    status.street_visible += 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recycling_fits_between_carton_walls_and_folded_flap() {
        let mut bytes = Vec::new();
        Writer(&mut bytes).carton();
        let contents = &bytes[bytes.len() - CONTENTS as usize * 3 * 44..];
        let mut top = 0f32;
        for v in contents.chunks_exact(44) {
            let [x, y, z, ..] = bytemuck::pod_read_unaligned::<[f32; 11]>(v);
            assert!((-0.175..0.051).contains(&x) && z.abs() < 0.125);
            top = top.max(y);
        }
        assert_eq!(top, 0.266);
    }

    #[test]
    fn tmp_dump_litter() {
        let mut bytes = Vec::new();
        append(&mut bytes);
        std::fs::write(std::env::var("SOP_TMP_DUMP").unwrap(), bytes).unwrap();
    }
    #[test]
    fn actual_ranges_normals_footprints_and_culling() {
        let mut bytes = Vec::new();
        append(&mut bytes);
        assert_eq!(bytes.len(), BYTES);
        let first = ranges().next().unwrap().0;
        for (item, (start, count)) in Item::ALL.into_iter().zip(ranges()) {
            let offset = (start - first) as usize * 44;
            for v in bytes[offset..offset + count as usize * 44].chunks_exact(44) {
                let point = bytemuck::pod_read_unaligned::<[f32; 11]>(v);
                assert!(point.iter().all(|n| n.is_finite()));
                assert!((Vec3::from_slice(&point[3..]).length() - 1.).abs() < 1e-5);
                assert!(point[0].hypot(point[2]) < item.radius() as f32);
                assert!(point[1] > -0.003 && point[1] < item.radius() as f32 * 2.1);
            }
            let p = Piece {
                item,
                matrix: Mat4::IDENTITY.to_cols_array(),
            };
            assert!(visible(&p, Vec3::Y, Mat4::IDENTITY));
            assert!(!visible(&p, Vec3::Y * 100., Mat4::IDENTITY));
            assert!(!visible(&p, Vec3::Y, Mat4::from_translation(Vec3::X * 2.)));
        }
    }
}
