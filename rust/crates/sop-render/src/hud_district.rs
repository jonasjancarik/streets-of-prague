//! Source #district title, using the live transition's opacity and offset.
use super::{MAX_VERTICES, Vertex, typeface::Font};
use crate::car_environment::frame::titles::Title;

pub(super) fn append(out: &mut Vec<Vertex>, title: Title, width: u32, height: u32, _rows: usize) {
    let count = title.text().chars().count();
    let (w, h) = (width as f32, height as f32);
    if title.alpha <= 0. || count == 0 || w < 96. || h < 96. {
        return;
    }
    let em = Font::display(1.);
    let units: f32 = title.text().chars().map(|ch|em.advance(ch)).sum();
    // The later short-screen media rule also applies on wide landscapes.
    let (anchor,em_max,top,bottom,pad) = if height<=460 {
        (0.56,52.,14.,18.,40.)
    } else if width<=640 {
        (0.22,52.,16.,20.,40.)
    } else {
        (0.22,88.,20.,26.,100.)
    };
    let size = ((w - 48.) / units).min(em_max);
    let font = Font::display(size);
    let dy = size / 9.;
    let sw = units * size;
    let x = (w - sw) / 2.;
    // CSS anchors the announcement independently of the departure count.
    let y = h * anchor + top + title.dy;
    if size < 12. || out.len() + (3 + 2 * count) * 6 > MAX_VERTICES || y + dy * 12. > h {
        return;
    }
    let start = out.len();
    let mut quad = |x: f32, y: f32, sx: f32, sy: f32, rise: f32, rgb: [f32; 3], alpha: f32| {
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
    let ink = super::board::INK;
    quad(
        x - pad,
        y - top,
        sw + 2. * pad,
        size + top + bottom + 17.,
        0.,
        [0.007, 0.005, 0.004],
        0.5,
    );
    let line = 120_f32.min(sw);
    for (offset, colour) in [(3., edge), (0., ink)] {
        quad((w-line)*0.5+offset, y+size+12.+line*0.069927*0.5+offset, line, 5., line*0.069927, colour, 1.);
    }
    for (offset, colour) in [(size * 0.05, edge), (0., ink)] {
        let mut pen = x + offset;
        for c in title.text().chars() {
            if !c.is_whitespace() {
                font.draw(out,(width,height),c,[pen,y+size*0.8+offset],colour);
            }
            pen += font.advance(c);
        }
    }
    for v in &mut out[start+18..] { v.normal[1]=title.alpha; }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car_environment::frame::{Districts, titles::Titles};
    #[test]
    fn czech_title_fades_at_source_anchor_and_never_steals_text_budget() {
        let mut d = Districts::default();
        let mut state = Titles::default();
        state.reserve().unwrap();
        for dt in [1.5, 0.54] {
            state.update(&mut d, dt, [0.; 2], false, false, || Some("Nové Město"));
        }
        let title = state.picture().unwrap();
        let mut out = Vec::new();
        append(&mut out, title, 640, 360, 5);
        assert_eq!(out.iter().filter(|v|v.normal[0]<0.).count(), 9*12);
        assert!(
            out.iter()
                .all(|v| v.normal[1] > 0. && v.normal[1] < 0.51)
        );
        let v = out[0];
        let anchor = 1. - 2. * (360. * 0.56 + title.dy) / 360.;
        assert!((v.position[1] - anchor).abs() < 1e-6);
        for (width,height,anchor) in [(960,420,0.56),(640,640,0.22),(960,640,0.22)] {
            out.clear();
            append(&mut out,title,width,height,5);
            let expected=1.-2.*(anchor+title.dy/height as f32);
            assert!((out[0].position[1]-expected).abs()<1e-6);
        }
        out.resize(MAX_VERTICES - 12, v);
        append(&mut out, title, 1280, 720, 5);
        assert_eq!(out.len(), MAX_VERTICES - 12);
    }
}
