//! Small native pavement details. Append their triangles to the furniture
//! vertex bank once and instance them in the spare tail of the same pose buffer.
use super::{Frame, Status, detail::Writer, paving};
use glam::{Mat4, Vec3};
use sop_world::native_bins::rubbish::{Item, Piece};
use std::f32::consts::TAU;

const SIDES: usize = 16;
const CUP_SIDES: usize = 14;
const BOTTLE_SIDES: usize = 10;
const CONTENTS: u32 = 2 * BOTTLE_SIDES as u32 * (2 * 11 + 1) + 12 + 2 * (2 + 3 * 5);
// Triangles per kind. Keep these in Item::ALL order.
const TRIANGLES: [u32; 5] = [
    SIDES as u32 * (8 * 2 + 1),
    16 + 2 + 4 * 4 + 2 * 11 + CONTENTS,
    CUP_SIDES as u32 * (10 * 2 + 2),
    6 * 2 + 3 * 2,
    6 * (4 * 2 + 2),
];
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
            [0.036, 0.196, 0., 0.86, 0.06],
            [0.15, 0.205, 0.007, 0.91, 0.095],
            [0.256, 0.183, -0.001, 0.87, 0.1],
            [0.33, 0.13, 0.021, 0.84, 0.2],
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
                    1..=4 => 0.018,
                    8 => 0.031,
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
                    0x22272e, 0x272d35, 0x2b323a, 0x30373f, 0x2d333b, 0xd6a960, 0xb88f47, 0x343c45,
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

pub(super) fn append(bytes: &mut Vec<u8>) {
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
}

fn visible(p: &Piece, eye: Vec3, clip: Mat4) -> bool {
    let m = Mat4::from_cols_array(&p.matrix);
    let r = p.item.radius() as f32;
    let reach = match p.item {
        Item::Sack | Item::Carton => 42.,
        Item::Cup | Item::Ticket => 18.,
        Item::Filter => 8.,
    };
    m.w_axis.truncate().distance_squared(eye) < reach * reach
        && crate::city_cars::visible([[-r, 0., -r], [r, r * 2.1, r]], clip * m)
}

impl Frame {
    pub(super) fn prepare_rubbish(&mut self, camera: &crate::CameraUniform, status: &mut Status) {
        let clip = Mat4::from_cols_array_2d(&camera.view_projection);
        let eye = Vec3::from_slice(&camera.eye);
        let limit = (self.paving.len() + 64).min(paving::CAPACITY);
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
                    // Material slots after the shelter lightbox (43).
                    m[3] = 44. + item as usize as f32;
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
