//! streetFacade's four occupied storeys. All dimensions in the wall frame.
//! The planter has a private LCG, independent of the city simulation.
use super::{P, color, kit::Face, pick, tables};
use std::f64::consts::{PI, SQRT_2};
const CLAY: u32 = 0xa15e46;
const ZINC: u32 = 0x78837e;
const ENAMEL: u32 = 0x657668;
const WOOD: u32 = 0x9e7456;
const LEAF: u32 = 0x567143;
const SHADE: u32 = 0x3f5b39;
const CRIMSON: u32 = 0xc14454;
const PINK: u32 = 0xdf8692;
const LINEN: u32 = 0xe1dacc;
const BLUE: u32 = 0x7399a0;
const STRIPE: u32 = 0xb3c5bf;
const SAGE: u32 = 0x718757;
const MOSS: u32 = 0x485f35;
const RED: u32 = 0xa3314b;
const SCARLET: u32 = 0xdf5960;
const BLUSH: u32 = 0xe8a4ab;
const INDIGO: u32 = 0x536e80;

struct Kit(Vec<Face>);
#[allow(clippy::approx_constant, reason = "Source multiplies by exactly 6.28")]
impl Kit {
    fn face(&mut self, pts: impl Into<Vec<P>>, paint: u32, seasonal: bool) {
        self.0.push(Face {
            points: pts.into(),
            layer: 0,
            kind: 11,
            ao: 1.,
            paint: Some(color(paint)),
            finish: seasonal.then(|| tables().flowers),
        });
    }
    fn vessel(
        &mut self,
        [x, z]: [f64; 2],
        [y, top]: [f64; 2],
        [rx, rz]: [f64; 2],
        taper: f64,
        n: usize,
        paint: u32,
    ) {
        let ring = |h, scale: f64| {
            (0..n)
                .map(|i| {
                    let a = -(i as f64 + 0.5) * 2. * PI / n as f64;
                    let k = if n == 4 { SQRT_2 } else { 1. };
                    P::new(
                        x + rx * scale * k * a.cos(),
                        h,
                        z + rz * scale * k * a.sin(),
                    )
                })
                .collect::<Vec<_>>()
        };
        let mut low = ring(y, taper);
        let high = ring(top, 1.);
        for i in 0..n {
            let j = (i + 1) % n;
            self.face([low[i], low[j], high[j], high[i]], paint, false);
        }
        self.face(high, paint, false);
        low.reverse();
        self.face(low, paint, false);
    }
    fn crown(
        &mut self,
        [x, y, z]: [f64; 3],
        [rx, ry, rz]: [f64; 3],
        turn: f64,
        paint: u32,
        tips: u32,
    ) {
        let ring = |tilt: f64, height: f64| {
            std::array::from_fn::<_, 5, _>(|i| {
                let a = turn + tilt - i as f64 * PI * 2. / 5.;
                P::new(
                    x + rx * 0.92 * a.cos(),
                    y + height * ry,
                    z + rz * 0.92 * a.sin(),
                )
            })
        };
        let low = ring(0., -0.45);
        let high = ring(-PI / 5., 0.45);
        for i in 0..5 {
            let j = (i + 1) % 5;
            self.face([low[j], low[i], P::new(x, y - ry, z)], paint, true);
            self.face(
                [low[i], low[j], high[i]],
                if i % 3 != 0 { paint } else { tips },
                true,
            );
            self.face(
                [high[i], low[j], high[j]],
                if i % 2 != 0 { tips } else { paint },
                true,
            );
            self.face(
                [high[i], high[j], P::new(x + 0.09 * rx, y + ry, z)],
                tips,
                true,
            );
        }
    }
    fn planter(&mut self, x: f64, y: f64, z: f64, v: f64) {
        self.vessel(
            [x, z],
            [y, y + 0.16],
            [0.39, 0.105],
            0.87,
            4,
            if v < 0.55 { CLAY } else { ENAMEL },
        );
        let mut state = (v * 4294967295.).floor() as u32;
        let mut random = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            state as f64 / 4294967296.
        };
        for i in 0..3 {
            self.crown(
                [
                    x + (i as f64 - 1.) * 0.25 + (random() - 0.5) * 0.045,
                    y + 0.211 + random() * 0.045,
                    z + random() * 0.06,
                ],
                [
                    0.18 + random() * 0.05,
                    0.079 + random() * 0.025,
                    0.14 + random() * 0.04,
                ],
                random() * 6.28,
                SHADE,
                if i % 2 != 0 { MOSS } else { LEAF },
            );
        }
        for i in 0..5 {
            let cx = x - 0.33 + i as f64 * 0.16 + random() * 0.048;
            let cy = y + 0.175 + random() * 0.032;
            let cz = z + 0.1 + random() * 0.04;
            let rad = 0.048 + random() * 0.037;
            let tilt = (random() - 0.5) * 0.8;
            self.face(
                std::array::from_fn::<_, 5, _>(|j| {
                    let a = tilt + j as f64 * PI * 2. / 5.;
                    let dy = rad * a.sin();
                    P::new(
                        cx + rad * a.cos(),
                        cy + dy,
                        cz - dy * 0.91 + if j == 2 { 0.02 } else { 0. },
                    )
                }),
                if i % 3 != 0 { LEAF } else { SAGE },
                true,
            );
        }
        for i in 0..4 {
            let cx = x - 0.29 + i as f64 * 0.19 + (random() - 0.5) * 0.095;
            let cy = y + 0.31 + random() * 0.105;
            let cz = z + (random() - 0.28) * 0.14;
            let r = 0.04 + random() * 0.035;
            self.face(
                [
                    P::new(cx + 0.019, y + 0.22, cz - 0.017),
                    P::new(cx + 0.01, cy, cz),
                    P::new(cx - 0.007, cy, cz),
                ],
                MOSS,
                true,
            );
            self.crown(
                [cx, cy, cz],
                [r, r * 0.79, r * 0.86],
                random() * 6.28,
                if v > 0.63 { PINK } else { RED },
                if v > 0.63 {
                    BLUSH
                } else if i % 3 != 0 {
                    CRIMSON
                } else {
                    SCARLET
                },
            );
        }
    }
    fn airer(&mut self, x: f64, middle: f64, deck: f64, v: f64) {
        let y = deck + 1.24;
        let len = 0.48;
        for end in [x - len, x + len] {
            for side in [-1., 1.] {
                let toe = middle + side * 0.24;
                let shoulder = middle - side * 0.14;
                let p = P::new(end - 0.015, deck, toe);
                let q = P::new(end + 0.015, deck, toe);
                let r = P::new(end + 0.015, y, shoulder);
                let s = P::new(end - 0.015, y, shoulder);
                self.face([p, q, r, s], ZINC, false);
                self.face([q, p, s, r], ZINC, false);
            }
            self.vessel(
                [end, middle],
                [y - 0.022, y + 0.002],
                [0.015, 0.16],
                1.,
                4,
                ZINC,
            );
        }
        for depth in [middle - 0.14, middle, middle + 0.14] {
            self.vessel(
                [x, depth],
                [y - 0.012, y + 0.012],
                [len + 0.025, 0.011],
                1.,
                4,
                ZINC,
            );
        }
        let z = middle + 0.14;
        let l = x - len + 0.11;
        let r = x + len - 0.13;
        let crest = y + 0.017;
        let paint = if v < 0.53 { BLUE } else { LINEN };
        let towel = |portion: f64, left: f64, right: f64, depth: f64| {
            [
                P::new(l, left, depth),
                P::new(
                    l + (r - l) * 0.44,
                    left + (right - left) * 0.44 - 0.012 * portion,
                    depth + 0.025 * portion,
                ),
                P::new(r, right, depth - 0.014 * portion),
            ]
        };
        let top = towel(0., crest, crest, z + 0.008);
        let bands = [
            towel(1., crest - 0.50, crest - 0.55, z + 0.11),
            towel(1., crest - 0.48, crest - 0.53, z + 0.109),
            towel(1., crest - 0.46, crest - 0.51, z + 0.107),
            top,
        ];
        let far = towel(1., crest - 0.39, crest - 0.42, z - 0.13);
        for i in 0..2 {
            for j in 0..3 {
                self.face(
                    [
                        bands[j][i],
                        bands[j][i + 1],
                        bands[j + 1][i + 1],
                        bands[j + 1][i],
                    ],
                    if j == 1 { STRIPE } else { paint },
                    false,
                );
            }
            self.face([far[i + 1], far[i], top[i], top[i + 1]], paint, false);
        }
    }
    fn table(&mut self, x: f64, z: f64, deck: f64, v: f64) {
        self.vessel([x, z], [deck, deck + 0.045], [0.18; 2], 1., 6, ENAMEL);
        self.vessel(
            [x, z],
            [deck + 0.045, deck + 0.71],
            [0.032; 2],
            1.,
            4,
            ENAMEL,
        );
        self.vessel(
            [x, z],
            [deck + 0.71, deck + 0.75],
            [0.26; 2],
            1.,
            8,
            if v < 0.48 { ENAMEL } else { WOOD },
        );
        self.vessel(
            [x + 0.07, z],
            [deck + 0.75, deck + 0.94],
            [0.096; 2],
            0.7,
            6,
            CLAY,
        );
        self.crown(
            [x + 0.07, deck + 1.04, z],
            [0.14, 0.13, 0.11],
            v * 6.28,
            SHADE,
            LEAF,
        );
    }
    fn cloth(&mut self, centre: f64, top: f64, front: f64, v: f64) {
        let wide = 0.64 + 0.18 * v;
        let reach = 0.52 + 0.19 * v;
        let row = |drop: f64, outside: bool| {
            std::array::from_fn::<_, 5, _>(|i| {
                let offset = [0., 0.047, -0.005, 0.028, 0.004][i];
                let length = [0.92, 0.98, 0.94, 1.02, 1.05][i];
                let s = i as f64 / 4. - 0.5;
                P::new(
                    centre + wide * s * (1. - 0.055 * drop) + 0.021 * drop,
                    top - drop * length * reach,
                    front
                        + if outside {
                            0.014 + drop * (0.064 + offset)
                        } else {
                            -0.106 - drop * (0.064 + offset)
                        },
                )
            })
        };
        let (weave, band) = if v < 0.53 {
            (BLUE, LINEN)
        } else {
            (LINEN, INDIGO)
        };
        let mut strip = |a: [P; 5], b: [P; 5], paint| {
            for i in 0..4 {
                self.face([a[i], a[i + 1], b[i + 1], b[i]], paint, false);
            }
        };
        let inner = row(0., false);
        let outer = row(0., true);
        strip(inner, row(0.47, false), weave);
        strip(outer, inner, weave);
        let mut prev = outer;
        for (drop, paint) in [
            (0.72, weave),
            (0.78, band),
            (0.83, weave),
            (0.86, band),
            (1., weave),
        ] {
            let next = row(drop, true);
            strip(next, prev, paint);
            prev = next;
        }
    }
}

/// Flower boxes standing on a sill, as many as its width takes.
pub(super) fn window_box(l: f64, r: f64, y: f64, z: f64, v: f64) -> Vec<Face> {
    let mut kit = Kit(Vec::new());
    let n = ((r - l) / 0.80).floor().max(1.) as usize;
    for i in 0..n {
        let x = (l + r) * 0.5 + (i as f64 - (n - 1) as f64 * 0.5) * 0.80;
        kit.planter(x, y, z, (v + i as f64 * 0.013) % 1.);
    }
    kit.0
}
pub(super) fn furniture(
    layer: usize,
    j: usize,
    row: usize,
    bay: f64,
    h: f64,
    seed: f64,
) -> Vec<Face> {
    let Some(r) = tables().openings[layer].first() else {
        return Vec::new();
    };
    let mw = bay.min(tables().f_street_width[layer]);
    let start = (bay - mw) / 2.;
    let l = start + r[0] / 256. * mw;
    let rgt = start + r[2] / 256. * mw;
    let (left, right, deck, guard, front, back, door) = if layer == 113 {
        (
            bay / 2. - mw * 0.47,
            bay / 2. + mw * 0.47,
            h * 28. / 512.,
            h * 176. / 512.,
            0.82,
            0.,
            rgt,
        )
    } else {
        (
            l,
            rgt,
            (1. - r[3] / 512.) * h,
            h * (1. - 319. / 512.),
            0.012,
            -0.92,
            l + (rgt - l) * 0.38,
        )
    };
    let choice = pick(seed, (j + row * 41) as f64, 46.);
    let v = pick(seed, (j + row * 37) as f64, 47.);
    let side = right - door;
    let span = right - left;
    let mut kit = Kit(Vec::new());
    if choice < 0.20 && layer != 125 && span > 1.65 {
        kit.planter(
            left + span * (0.35 + 0.30 * v),
            guard + if layer == 113 { 0. } else { 0.022 },
            front - 0.045,
            v,
        );
    } else if (0.20..0.35).contains(&choice) && layer != 125 && side > 1.22 {
        kit.airer(right - 0.66, (front + back) / 2., deck, v);
    } else if (0.35..0.49).contains(&choice) && side > 0.69 {
        kit.table(right - 0.38, (front + back) / 2., deck, v);
    } else if (0.49..0.64).contains(&choice) && layer != 125 && span > 1.65 {
        kit.cloth(
            left + span * (0.37 + 0.26 * v),
            guard + if layer == 113 { 0.009 } else { 0.031 },
            front,
            v,
        );
    }
    kit.0
}
#[test]
fn planter_keeps_the_container_through_winter() {
    let mut kit = Kit(Vec::new());
    kit.planter(1., 1., 0., 0.72);
    assert_eq!(kit.0.len(), 155);
    assert_eq!(kit.0.iter().filter(|f| f.finish.is_none()).count(), 6);
}
