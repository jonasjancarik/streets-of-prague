//! A printed duty slip on the free half of the title poster. Informational
//! only: never extend the menu's hit bounds or cover an interactive row.
use super::{
    MAX_VERTICES, Vertex,
    board::{Painter, triangle},
    typeface::Font,
};
use sop_core::trams::line9::{COUNT, Departure};

type Ink = [f32; 3];
const PAPER: Ink = [0.87, 0.80, 0.67];
const INK: Ink = [0.012, 0.009, 0.012];
const MUTED: Ink = [0.14, 0.114, 0.091];
const RED: Ink = [0.57758, 0.01764, 0.01229];
const BUDGET: usize = 6_000;

fn stroke(p: &mut Painter<'_>, a: [f32; 2], b: [f32; 2], width: f32, ink: Ink) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let r = 0.5 * width / dx.hypot(dy);
    let at = |[x, y]: [f32; 2], side: f32| [x + side * dy * r, y - side * dx * r];
    triangle(p, [at(a, -1.), at(a, 1.), at(b, -1.)], ink);
    triangle(p, [at(b, -1.), at(b, 1.), at(a, 1.)], ink);
}

fn dot(p: &mut Painter<'_>, x: f32, y: f32, radius: f32, color: Ink) {
    let mut at = [x + radius, y];
    for i in 1..=12 {
        let (s, c) = (std::f32::consts::TAU * i as f32 / 12.).sin_cos();
        let next = [x + c * radius, y + s * radius];
        triangle(p, [[x, y], at, next], color);
        at = next;
    }
}

fn label(p: &mut Painter<'_>, text: &str, font: Font, right: f32, baseline: f32, color: Ink) {
    p.text(text, font, right - font.width(text), baseline, color);
}

// Three articulated bodies, four bogies and six pairs of leaves on the
// platform side. Drawn with the same two inks as the route diagram.
fn forcity(p: &mut Painter<'_>) {
    const WINDOW: Ink = [0.057, 0.058, 0.064];
    const WHITE: Ink = [0.98, 0.94, 0.83];
    p.rect([27., 165., 446., 2.], INK, 1.);
    p.rect([36., 167., 422., 3.], INK, 0.15);
    p.rect([26., 101., 448., 1.], MUTED, 0.54);
    for x in [57., 179., 321., 443.] {
        for wheel in [x - 7., x + 7.] {
            dot(p, wheel, 159., 5.8, INK);
            dot(p, wheel, 159., 2.6, MUTED);
        }
    }
    for (a, b) in [
        ([366., 121.], [401., 111.]),
        ([401., 111.], [376., 102.]),
        ([366., 102.], [389., 102.]),
    ] {
        stroke(p, a, b, 2., INK);
    }
    for x in [39., 181., 323.] {
        p.rect([x + 38., 118., 65., 6.], INK, 1.);
        p.rect([x + 42., 116., 38., 3.], MUTED, 1.);
        p.rect([x, 122., 138., 38.], INK, 1.);
        p.rect([x, 123., 138., 4.], RED, 1.);
        p.rect([x, 128., 138., 31.], WHITE, 1.);
        p.rect([x, 128., 138., 19.], INK, 1.);
        p.rect([x, 153., 138., 6.], RED, 1.);
        for dx in [4., 45., 67., 111.] {
            p.rect([x + dx, 130., 19., 14.], WINDOW, 1.);
            triangle(
                p,
                [[x + dx, 144.], [x + dx + 8., 130.], [x + dx + 12., 130.]],
                MUTED,
            );
        }
        for door in [x + 24., x + 88.] {
            p.rect([door, 128., 19., 31.], INK, 1.);
            for leaf in [door + 1., door + 10.] {
                p.rect([leaf, 130., 8., 27.], WHITE, 1.);
                p.rect([leaf + 1., 131., 6., 20.], WINDOW, 1.);
                p.rect([leaf, 153., 8., 4.], RED, 1.);
            }
            p.rect([door + 1., 158., 17., 2.], MUTED, 1.);
        }
    }
    for x in [173., 315.] {
        p.rect([x, 123., 12., 36.], INK, 1.);
        for rib in 0..4 {
            p.rect([x + 1. + rib as f32 * 3., 125., 1., 31.], MUTED, 1.);
        }
    }
    // Rounded snout, swept screen and projecting mirror.
    p.rect([455., 123., 5., 23.], INK, 1.);
    stroke(p, [458., 125.], [466., 145.], 6., INK);
    triangle(p, [[456., 124.], [466., 148.], [456., 148.]], INK);
    p.rect([456., 146., 13., 11.], INK, 1.);
    p.rect([455., 148., 13., 6.], WHITE, 1.);
    p.rect([455., 154., 12., 5.], RED, 1.);
    p.rect([463., 149., 4., 3.], MUTED, 1.);
    stroke(p, [461., 128.], [470., 131.], 1.6, INK);
    p.rect([469., 130., 3., 6.], INK, 1.);
    p.rect([36., 126., 4., 32.], INK, 1.);
    p.rect([36., 148., 4., 5.], RED, 1.);
}

fn slip(p: &mut Painter<'_>, dep: Departure, cs: bool) {
    for offset in [18., 12., 6.] {
        p.rect([offset * 0.56, offset, 500., 620.], INK, 0.28);
    }
    p.rect([0., 0., 500., 620.], PAPER, 1.);
    p.rect([0., 0., 500., 7.], RED, 1.);
    p.rect([25., 22., 64., 63.], RED, 1.);
    let nine = Font::poster(66., 0.);
    p.text("9", nine, 57. - nine.width("9") * 0.5, 77., PAPER);
    let small = Font::poster(16., 0.105);
    p.text(
        if cs { "SMĚR" } else { "DESTINATION" },
        small,
        108.,
        39.,
        RED,
    );
    p.text(
        &dep.direction.destination().to_uppercase(),
        Font::display(41.),
        107.,
        79.,
        INK,
    );
    label(p, "ŠKODA 15T", small, 474., 39., INK);
    forcity(p);

    p.text(
        if cs {
            "VÝBĚR ZASTÁVEK"
        } else {
            "SELECTED STOPS"
        },
        small,
        27.,
        198.,
        MUTED,
    );
    label(p, if cs { "ČAS" } else { "TIME" }, small, 474., 198., MUTED);
    p.rect([26., 207., 448., 2.], INK, 1.);
    let calls = dep.preview();
    let y = |i: usize| 230. + 31. * i as f32;
    p.rect([66., y(0), 3., y(calls.len() - 1) - y(0)], RED, 1.);
    for (i, c) in calls.iter().enumerate() {
        let end = i == 0 || i == calls.len() - 1;
        let base = y(i) + 7.;
        label(
            p,
            &format!("{:02}", c.number),
            Font::display(18.),
            49.,
            base - 1.,
            MUTED,
        );
        dot(p, 67.5, y(i), if end { 8. } else { 5.7 }, RED);
        if !end {
            dot(p, 67.5, y(i), 3., PAPER);
        }
        if i > 0 {
            p.rect([86., y(i) - 15.5, 388., 1.], MUTED, 0.21);
        }
        let font = Font::body(19., end);
        let x = p.text(c.name, font, 88., base, INK);
        if let Some(letter) = c.platform {
            p.rect([x + 9., y(i) - 10., 21., 21.], INK, 1.);
            let f = Font::body(15., true);
            p.text(
                letter,
                f,
                x + 19.5 - f.width(letter) * 0.5,
                base - 1.6,
                PAPER,
            );
        }
        label(
            p,
            &format!("{:02}:{:02}", c.minute / 60, c.minute % 60),
            Font::body(19., true),
            474.,
            base,
            if end { RED } else { INK },
        );
    }
    for i in 0..50 {
        p.rect([26. + 9. * i as f32, 557., 5., 1.4], MUTED, 0.83);
    }
    p.text(
        if cs { "JÍZDNÍ ŘÁD" } else { "TIMETABLE" },
        Font::poster(23., 0.07),
        26.,
        597.,
        RED,
    );
    let what = if cs { "ZASTÁVEK" } else { "STOPS" };
    label(
        p,
        &format!("{COUNT} {what}  /  {} MIN", dep.direction.minutes()),
        Font::poster(21., 0.055),
        474.,
        597.,
        INK,
    );
}

pub(super) fn paint(
    out: &mut Vec<Vertex>,
    extent: (u32, u32),
    edge: f32,
    dep: Departure,
    cs: bool,
    opacity: f32,
) {
    let (w, h) = (extent.0 as f32, extent.1 as f32);
    let room = w - edge;
    let scale = (0.84 * room / 500.).min(0.80 * h / 620.);
    if scale < 0.62 || out.len() + BUDGET > MAX_VERTICES || opacity <= 0. {
        return;
    }
    let start = out.len();
    slip(
        &mut Painter {
            out,
            extent: (500, 620),
        },
        dep,
        cs,
    );
    debug_assert!(out.len() - start <= BUDGET);
    // Keep an identical local grid for type, fine rules and the tram silhouette.
    let (s, c) = (-0.027_f32).sin_cos();
    for v in &mut out[start..] {
        let (x, y) = (v.position[0] * 250., -v.position[1] * 310.);
        v.position[0] = (edge + room * 0.49 + scale * (x * c - y * s)) * 2. / w - 1.;
        v.position[1] = 1. - (h * 0.49 + scale * (x * s + y * c)) * 2. / h;
        v.normal[1] *= opacity;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::trams::line9::Direction;

    #[test]
    fn both_printed_diagrams_clear_the_controls_and_fit_the_vertex_budget() {
        for direction in [Direction::ToRepy, Direction::ToSpojovaci] {
            for cs in [true, false] {
                for (w, h, edge) in [(960, 600, 403.), (1280, 800, 495.), (3440, 1440, 940.)] {
                    let mut out = Vec::new();
                    let dep = Departure {
                        direction,
                        minute: 1430,
                    };
                    paint(&mut out, (w, h), edge, dep, cs, 0.8);
                    assert!((2000..=BUDGET).contains(&out.len()), "{}", out.len());
                    for v in out {
                        let x = (v.position[0] + 1.) * w as f32 * 0.5;
                        assert!((edge..=w as f32).contains(&x));
                        assert!((-1.0..=1.0).contains(&v.position[1]));
                        assert!((0.0..=0.8).contains(&v.normal[1]));
                    }
                    for row in dep.preview() {
                        let end = 88.
                            + Font::body(19., true).width(row.name)
                            + if row.platform.is_some() { 30. } else { 0. };
                        assert!(
                            end < 474. - Font::body(19., true).width("00:00") - 12.,
                            "{}",
                            row.name
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn omit_the_sheet_if_the_viewport_has_no_room() {
        let mut out = Vec::new();
        let dep = Departure {
            direction: Direction::ToRepy,
            minute: 490,
        };
        paint(&mut out, (600, 800), 410., dep, false, 1.);
        assert!(out.is_empty());
    }
}
