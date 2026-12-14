//! Source #district title with the native bilingual HUD's glyphs. Reuse
//! the retained text buffer. Adjacent lit cells share a single quad.
use super::{MAX_VERTICES, Vertex, glyph};
use crate::car_environment::frame::titles::Title;

pub(super) fn append(out: &mut Vec<Vertex>, title: Title, width: u32, height: u32, rows: usize) {
    let count = title.text().chars().count();
    let (w, h) = (width as f32, height as f32);
    if title.alpha <= 0. || count == 0 || w < 96. || h < 96. {
        return;
    }
    let units = (6 * count - 1) as f32;
    let size: f32 = if width <= 640 { 52. } else { 88. };
    let dx = (size / 12.).min((w - 48.) / units);
    let dy = (size / 9.).min(dx * 1.65);
    let sw = units * dx;
    let x = (w - sw) / 2.;
    let y = (h * 0.22 + size * 0.2).max(28. + rows as f32 * 20.) + title.dy;
    if dx < 1. || y + dy * 12. > h {
        return;
    }
    let start = out.len();
    let mut full = false;
    let mut quad = |x: f32, y: f32, sx: f32, sy: f32, rise: f32, rgb: [f32; 3], alpha: f32| {
        if out.len() + 6 > MAX_VERTICES {
            full = true;
            return;
        }
        for (u, v) in [(0., 0.), (0., 1.), (1., 0.), (1., 0.), (0., 1.), (1., 1.)] {
            out.push(Vertex {
                position: [
                    (x + u * sx) * 2. / w - 1.,
                    1. - (y + v * sy - u * rise) * 2. / h,
                    0.,
                ],
                color: rgb,
                normal: if alpha < 1. {
                    [2. + u, alpha * title.alpha, v]
                } else {
                    [0., title.alpha, 0.]
                },
                uv: [0.; 2],
            });
        }
    };
    let edge = [0.578, 0.018, 0.012];
    let ink = [0.97, 0.905, 0.778];
    let pad = dx * 10.;
    quad(
        x - pad,
        y - dy * 2.,
        sw + 2. * pad,
        14. * dy,
        0.,
        [0.007, 0.005, 0.004],
        0.5,
    );
    for (offset, colour) in [(dx * 0.55, edge), (0., ink)] {
        for (col, ch) in title.text().chars().enumerate() {
            for (row, bits) in glyph(ch).rows().into_iter().enumerate() {
                let mut i = 0;
                while i < 5 {
                    if bits & (16 >> i) == 0 {
                        i += 1;
                        continue;
                    }
                    let first = i;
                    while i < 5 && bits & (16 >> i) != 0 {
                        i += 1;
                    }
                    quad(
                        x + (col * 6 + first) as f32 * dx + offset,
                        y + row as f32 * dy + offset,
                        (i - first) as f32 * dx,
                        dy,
                        0.,
                        colour,
                        1.,
                    );
                }
            }
        }
        let line = (dx * 16.).min(sw);
        quad(
            (w - line) / 2. + offset,
            y + dy * 10.8 + offset,
            line,
            dy * 0.55,
            line * 0.069927,
            colour,
            1.,
        );
    }
    if full {
        out.truncate(start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car_environment::frame::{Districts, titles::Titles};
    #[test]
    fn czech_title_fades_below_the_card_and_never_steals_text_budget() {
        let mut d = Districts::default();
        let mut state = Titles::default();
        state.reserve().unwrap();
        for dt in [1.5, 0.54] {
            state.update(&mut d, dt, [0.; 2], false, false, || Some("Nové Město"));
        }
        let title = state.picture().unwrap();
        let mut out = Vec::new();
        append(&mut out, title, 640, 360, 5);
        assert!(out.len() > 120);
        assert!(
            out.iter()
                .all(|v| v.normal[1] > 0. && v.normal[1] < 0.51 && v.position[1] < 0.55)
        );
        let v = out[0];
        out.resize(MAX_VERTICES - 12, v);
        append(&mut out, title, 1280, 720, 5);
        assert_eq!(out.len(), MAX_VERTICES - 12);
    }
}
