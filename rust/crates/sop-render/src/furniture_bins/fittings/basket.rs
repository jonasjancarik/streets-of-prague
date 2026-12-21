//! Rolled enamel plates follow the timber staves. A stainless snuffer sits
//! across the existing lid, leaving the central opening clear.
use super::super::detail::Writer;
use std::f32::consts::TAU;

const IVORY: u32 = 0xffefd0;
const BRASS: u32 = 0xe9b968;
pub(super) const TRIANGLES: u32 = 2 * (80 + 20 + 20 + 40) + 10 * 14 + 4;

fn plate(w: &mut Writer<'_>, side: f32) {
    // Work in millimetres on an unrolled plate, then bend it over the basket.
    let p = |u: f32, v: f32, r: f32| {
        let (s, c) = (u / 273.).sin_cos();
        let r = side * r * 0.001;
        [r * s, 0.587 + v * 0.001, r * c]
    };
    for i in 0..8 {
        let a = -112. + i as f32 * 28.;
        let b = a + 28.;
        for (lo, ri, hi, ro, colour) in [
            (-36., 256., -36., 273., 0x44332b),
            (-36., 273., -32., 274., IVORY),
            (-32., 274., 32., 274., 0x9d2629),
            (32., 274., 36., 273., IVORY),
            (36., 273., 36., 256., 0x8e7965),
        ] {
            w.quad(
                colour,
                [p(a, lo, ri), p(b, lo, ri), p(b, hi, ro), p(a, hi, ro)],
            );
        }
    }
    for sign in [-1., 1.] {
        let x = sign * 112.;
        let [a, b] = if sign > 0. {
            [273., 256.]
        } else {
            [256., 273.]
        };
        w.quad(
            0x695a4c,
            [p(x, -36., a), p(x, -36., b), p(x, 36., b), p(x, 36., a)],
        );
        let x = sign * 110.;
        w.quad(
            IVORY,
            [
                p(x - 2., -33., 275.),
                p(x + 2., -33., 275.),
                p(x + 2., 33., 275.),
                p(x - 2., 33., 275.),
            ],
        );
        let stud = |i: usize| {
            let (s, c) = (i as f32 * TAU / 6.).sin_cos();
            p(sign * 100. + 4. * c, 4. * s, 276.)
        };
        for i in 0..6 {
            w.triangle(0xd8c6a9, p(sign * 100., 0., 278.), stud(i), stud(i + 1));
        }
    }
    // A small gate with three towers to the left of the hand-drawn type.
    let icon = |x, y| p(x, y, 276.);
    w.quad(
        BRASS,
        [
            icon(-90., -17.),
            icon(-51., -17.),
            icon(-51., -4.),
            icon(-90., -4.),
        ],
    );
    for (x, y) in [(-84., 7.), (-70.5, 13.), (-57., 7.)] {
        w.quad(
            BRASS,
            [
                icon(x - 5., -4.),
                icon(x + 5., -4.),
                icon(x + 5., y),
                icon(x - 5., y),
            ],
        );
        w.triangle(BRASS, icon(x - 6., y), icon(x + 6., y), icon(x, y + 9.));
        w.quad(
            0x652321,
            [
                p(x - 1., 0., 277.),
                p(x + 1., 0., 277.),
                p(x + 1., 5., 277.),
                p(x - 1., 5., 277.),
            ],
        );
    }
    w.quad(
        0x652321,
        [
            p(-74., -17., 277.),
            p(-67., -17., 277.),
            p(-67., -10., 277.),
            p(-74., -10., 277.),
        ],
    );
    w.triangle(
        0x652321,
        p(-74., -10., 277.),
        p(-67., -10., 277.),
        p(-70.5, -7., 277.),
    );
    for (i, glyph) in b"PRAHA".iter().enumerate() {
        let x = -41. + i as f32 * 28.;
        let point = |u: f32, v: f32| p(x + u, v - 17., 276.);
        let mut stroke = |a, b, c, d, lo, hi| {
            if a != b {
                w.triangle(IVORY, point(a, lo), point(b, lo), point(c, hi));
            }
            if c != d {
                w.triangle(IVORY, point(a, lo), point(c, hi), point(d, hi));
            }
        };
        match glyph {
            b'P' | b'R' => {
                stroke(0., 5., 5., 0., 0., 34.);
                stroke(5., 17., 17., 5., 29., 34.);
                stroke(17., 22., 17., 17., 29., 34.);
                stroke(17., 22., 22., 17., 19., 29.);
                stroke(17., 17., 22., 17., 14., 19.);
                stroke(5., 17., 17., 5., 14., 19.);
                if *glyph == b'R' {
                    stroke(17., 23., 13., 7., 0., 14.);
                }
            }
            b'A' => {
                stroke(0., 5., 11., 8., 0., 34.);
                stroke(17., 22., 14., 11., 0., 34.);
                stroke(5., 17., 17., 5., 9., 14.);
            }
            b'H' => {
                stroke(0., 5., 5., 0., 0., 34.);
                stroke(17., 22., 22., 17., 0., 34.);
                stroke(5., 17., 17., 5., 14., 19.);
            }
            _ => unreachable!(),
        }
    }
}

fn snuffer(w: &mut Writer<'_>) {
    let edge = |angle: f32, r: f32, h: f32| {
        let (s, c) = angle.sin_cos();
        [r * c, h, r * s]
    };
    // The recess is darker than the rolled edges of the pressing. Each
    // grate bar has a narrow raised facet that catches the sun.
    for i in 0..10 {
        let a = -0.35 + i as f32 * 0.07;
        let b = a + 0.07;
        for (r, y, d, h, colour) in [
            (0.272, 0.779, 0.272, 0.803, 0x6a6e6c),
            (0.272, 0.803, 0.266, 0.811, 0xadb3ae),
            (0.266, 0.811, 0.258, 0.811, 0xc0c1ba),
            (0.258, 0.811, 0.208, 0.811, 0x252928),
            (0.208, 0.811, 0.197, 0.811, 0xb0b5b2),
            (0.197, 0.811, 0.194, 0.799, 0x646a67),
        ] {
            w.quad(
                colour,
                [edge(a, r, y), edge(a, d, h), edge(b, d, h), edge(b, r, y)],
            );
        }
        w.quad(
            0xa6adaa,
            [
                edge(a + 0.013, 0.259, 0.812),
                edge(a + 0.013, 0.207, 0.812),
                edge(a + 0.048, 0.207, 0.812),
                edge(a + 0.048, 0.259, 0.812),
            ],
        );
    }
    for angle in [-0.35, 0.35] {
        let [a, b] = if angle > 0. {
            [0.197, 0.268]
        } else {
            [0.268, 0.197]
        };
        w.quad(
            0x878d88,
            [
                edge(angle, a, 0.787),
                edge(angle, b, 0.787),
                edge(angle, b, 0.811),
                edge(angle, a, 0.811),
            ],
        );
    }
}

pub(super) fn append(w: &mut Writer<'_>) {
    plate(w, 1.);
    plate(w, -1.);
    snuffer(w);
}
