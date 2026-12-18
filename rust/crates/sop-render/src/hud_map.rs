//! Source startmap.ts pickSpot overlay. Draw and hit-test in physical pixels.
use super::{
    Vertex,
    board::{INK, PAPER, Painter},
    typeface::Font,
};
const RED: [f32; 3] = [0.57758, 0.01764, 0.01229];

#[derive(Clone, Copy)]
struct Layout {
    title: f32,
    bar: [f32; 4],
    close: [f32; 4],
    go: [f32; 4],
    stop: [f32; 4],
    hint: [f32; 4],
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MapHit {
    Close,
    Confirm,
    Stop,
    Footer(usize, usize),
    Blocked,
    Street,
}

fn inside([x, y, w, h]: [f32; 4], [a, b]: [f64; 2]) -> bool {
    a >= x as f64 && a < (x + w) as f64 && b >= y as f64 && b < (y + h) as f64
}

fn layout(lines: &[impl AsRef<str>], w: u32, h: u32) -> Option<Layout> {
    if lines.len() != 8
        || !matches!(lines[0].as_ref(), "MAP AND DIRECTIONS" | "MAPA A NAVIGACE")
        || lines[6].as_ref().is_empty()
        || w < 320
        || h < 240
    {
        return None;
    }
    let (w, h) = (w as f32, h as f32);
    let title = (0.05 * h)
        .min(0.075 * w)
        .clamp(22., 46.)
        .min((w - 128.) / Font::display(1.).width(lines[1].as_ref()).max(1.));
    let width = (w - 32.).min(720.);
    let left = (w - width) * 0.5;
    let go = (Font::display(24.).width(lines[6].as_ref()) + 36.).min(width * 0.46);
    let stop = if lines[7].as_ref().is_empty() {
        0.
    } else {
        (Font::display(20.).width(lines[7].as_ref()) + 28.).min(width - go - 56.)
    };
    let wrap = w <= 520. || width - go - stop < 320.;
    let y = h - 112.;
    let top = y - if wrap { 38. } else { 0. };
    let gx = left + width - go - 12.;
    Some(Layout {
        title,
        bar: [left, top, width, h - 44. - top],
        close: [w - 64., 16., 48., 48.],
        go: [gx, y + 12., go, 44.],
        stop: [gx - stop - 16., y + 14., stop, 40.],
        hint: [
            left + 23.,
            top + 12.,
            if wrap {
                width - 35.
            } else {
                width - go - 51. - if stop > 0. { stop + 16. } else { 0. }
            },
            if wrap { 26. } else { 44. },
        ],
    })
}

fn footer(l: Layout, row: usize, text: &str) -> ([f32; 4], Font) {
    let [x, y, w, h] = l.bar;
    let split = w < 600.;
    let width = if split { w } else { w * 0.5 };
    let left = x + if split { 0. } else { (row - 4) as f32 * width };
    let top = y + h + 6. + if split { (row - 4) as f32 * 18. } else { 0. };
    let font = Font::body(
        12_f32.min((width - 12.) / Font::body(1., false).width(text).max(1.)),
        false,
    );
    ([left, top, width, if split { 18. } else { 22. }], font)
}

pub fn map_hit(lines: &[String], w: u32, h: u32, at: [f64; 2]) -> Option<MapHit> {
    let l = layout(lines, w, h)?;
    if inside(l.close, at) {
        return Some(MapHit::Close);
    }
    if inside(l.go, at) {
        return Some(if lines[2].is_empty() {
            MapHit::Blocked
        } else {
            MapHit::Confirm
        });
    }
    if inside(l.stop, at) {
        return Some(MapHit::Stop);
    }
    if inside(l.bar, at) {
        return Some(MapHit::Blocked);
    }
    for (row, line) in lines.iter().enumerate().take(6).skip(4) {
        let (r, font) = footer(l, row, line);
        if inside(r, at) {
            let mut pen = r[0] + (r[2] - font.width(line)) * 0.5;
            if at[0] >= pen as f64 {
                for (col, c) in line.chars().enumerate() {
                    pen += font.advance(c);
                    if at[0] < pen as f64 {
                        return Some(MapHit::Footer(row, col));
                    }
                }
            }
            return Some(MapHit::Blocked);
        }
    }
    Some(MapHit::Street)
}

pub(super) fn paint(out: &mut Vec<Vertex>, extent: (u32, u32), lines: &[impl AsRef<str>]) -> bool {
    let Some(l) = layout(lines, extent.0, extent.1) else {
        return false;
    };
    out.clear();
    let mut p = Painter { out, extent };
    let title = lines[1].as_ref();
    let font = Font::display(l.title);
    let tw = font.width(title) + 36.;
    let th = l.title + 16.;
    p.rect([22., 22., tw, th], RED, 1.);
    p.rect([16., 16., tw, th], PAPER, 1.);
    p.text(title, font, 34., 26. + l.title * 0.8, INK);
    let (sin, cos) = (-2_f32).to_radians().sin_cos();
    let (w, h) = (extent.0 as f32, extent.1 as f32);
    for v in p.out.iter_mut() {
        let x = (1. + v.position[0]) * w * 0.5 - 16.;
        let y = (1. - v.position[1]) * h * 0.5 - 16. - th * 0.5;
        v.position[0] = 2. * (16. + x * cos - y * sin) / w - 1.;
        v.position[1] = 1. - 2. * (16. + th * 0.5 + x * sin + y * cos) / h;
    }
    let shadow = |p: &mut Painter<'_>, [x, y, w, h]: [f32; 4], d| {
        p.rect([x + d, y + d, w, h], [0.; 3], 0.35)
    };
    shadow(&mut p, l.close, 4.);
    p.rect(l.close, PAPER, 1.);
    let close = Font::body(32., false);
    p.text(
        "×",
        close,
        l.close[0] + 24. - close.width("×") * 0.5,
        50.,
        INK,
    );
    shadow(&mut p, l.bar, 6.);
    p.rect(l.bar, PAPER, 0.92);
    p.rect([l.bar[0], l.bar[1], 5., l.bar[3]], RED, 1.);
    let selected = !lines[2].as_ref().is_empty();
    let note = lines[if selected { 2 } else { 3 }].as_ref();
    let [x, y, width, height] = l.hint;
    let face = |size| {
        if selected {
            Font::display(size)
        } else {
            Font::body(size, false)
        }
    };
    let size = if selected {
        (h * 0.036).clamp(22., 34.).min(height)
    } else {
        15.
    };
    let size = size.min(width / face(1.).width(note).max(1.)).max(12.);
    let font = face(size);
    let mut pen = x;
    let trunc = font.width(note) > width;
    for c in note.chars() {
        if trunc && pen + font.advance(c) + font.width("...") > x + width {
            p.text("...", font, pen, y + height * 0.5 + size * 0.33, INK);
            break;
        }
        font.draw(p.out, extent, c, [pen, y + height * 0.5 + size * 0.33], INK);
        pen += font.advance(c);
    }
    for (i, r) in [(6, l.go), (7, l.stop)] {
        let [x, y, w, h] = r;
        if w == 0. {
            continue;
        }
        let text = lines[i].as_ref();
        let size = (if i == 6 { 24_f32 } else { 20. })
            .min((w - 12.) / Font::display(1.).width(text).max(1.));
        let font = Font::display(size);
        if i == 6 && selected {
            shadow(&mut p, r, 4.);
        }
        p.rect(
            r,
            if i == 7 {
                INK
            } else if selected {
                RED
            } else {
                [0.068, 0.05, 0.045]
            },
            if i == 7 { 0.5 } else { 1. },
        );
        if i == 7 {
            p.rect([x + 2., y + 2., w - 4., h - 4.], PAPER, 1.);
        }
        p.text(
            text,
            font,
            x + (w - font.width(text)) * 0.5,
            y + h * 0.5 + size * 0.35,
            if i == 7 || selected {
                INK
            } else {
                [0.38, 0.34, 0.29]
            },
        );
    }
    for (row, text) in lines.iter().enumerate().take(6).skip(4) {
        let text = text.as_ref();
        let (r, font) = footer(l, row, text);
        p.rect(r, PAPER, 0.90);
        p.text(
            text,
            font,
            r[0] + (r[2] - font.width(text)) * 0.5,
            r[1] + r[3] * 0.5 + 4.,
            INK,
        );
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn destination_and_close_keep_hits_at_small_extents() {
        for (w, h) in [(320, 240), (960, 640), (1920, 1080)] {
            let mut lines = [
                "MAPA A NAVIGACE",
                "Kam chceš dojít?",
                "",
                "Klikni",
                "ENTER",
                "ZOOM",
                "Dojít sem",
                "Ukončit navigaci",
            ]
            .map(String::from);
            let l = layout(&lines, w, h).unwrap();
            let center = |[x, y, w, h]: [f32; 4]| [(x + w * 0.5) as f64, (y + h * 0.5) as f64];
            assert_eq!(map_hit(&lines, w, h, center(l.go)), Some(MapHit::Blocked));
            lines[2] = "Smíchov".into();
            for (r, target) in [
                (l.go, MapHit::Confirm),
                (l.close, MapHit::Close),
                (l.stop, MapHit::Stop),
            ] {
                assert_eq!(map_hit(&lines, w, h, center(r)), Some(target));
            }
            assert_eq!(map_hit(&lines, w, h, [100., 80.]), Some(MapHit::Street));
        }
    }
}
