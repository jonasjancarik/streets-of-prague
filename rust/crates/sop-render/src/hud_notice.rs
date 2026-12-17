//! Source main.ts showBanner and index.html #banner, in the existing HUD bank.
//! A narrow screen wraps notes at words. A long unbroken name still advances.
use super::{MAX_VERTICES, Vertex, typeface::Font};
use crate::car_environment::frame::titles::{Banner, Title};

struct Layout<'a> {
    headline: &'a str,
    lines: [&'a str; 8],
    top: f32,
    big: f32,
    small: f32,
    bottom: f32,
}

fn layout(title: &Title, width: u32, height: u32, rows: usize) -> Option<Layout<'_>> {
    let style = title.banner?;
    let alert = style == Banner::Alert;
    let (w, h) = (width as f32, height as f32);
    if width < 120 || title.alpha <= 0. {
        return None;
    }
    let mobile = width <= 640;
    let text = title.text();
    let (head, rest) = text.split_once(" · ").unwrap_or((text, ""));
    let (headline, mut note) = if style != Banner::Card && head.encode_utf16().count() <= 22 && !head.contains(':') {
        (head, rest)
    } else {
        ("", text)
    };
    let top = (h * if mobile { 0.30 } else { 0.14 }).max(24. + rows as f32 * 20.);
    let size: f32 = match (mobile, alert) {
        (true, false) => 40.,
        (true, true) => 56.,
        (false, false) => 64.,
        (false, true) => 88.,
    };
    let big = if headline.is_empty() {
        0.
    } else {
        size.min((w - 40.) / Font::display(1.).width(headline)) / 12.
    };
    let small = if mobile { 1.6 } else { 2. };
    let columns = ((w - 32.).min(520.) - 36.) / (6. * small);
    let mut lines = [""; 8];
    let mut count = 0;
    while !note.is_empty() {
        let mut end = note
            .char_indices()
            .nth(columns as usize)
            .map_or(note.len(), |(i, _)| i);
        if end < note.len()
            && let Some(i) = note[..end].rfind(' ')
            && i > 0
        {
            end = i;
        }
        *lines.get_mut(count)? = note[..end].trim_end();
        count += 1;
        note = note[end..].trim_start();
    }
    let bottom = top
        + big * 12.
        + if count == 0 {
            0.
        } else {
            30. + count as f32 * small * 12.
        };
    (bottom + 8. <= h && (big == 0. || big >= 1.)).then_some(Layout {
        headline,
        lines,
        top,
        big,
        small,
        bottom,
    })
}

pub(super) fn fits(title: &Title, width: u32, height: u32, rows: usize) -> bool {
    layout(title, width, height, rows).is_some()
}

pub(super) fn append(out: &mut Vec<Vertex>, title: Title, width: u32, height: u32, rows: usize) {
    let Some(l) = layout(&title, width, height, rows) else {
        return;
    };
    let (w, h) = (width as f32, height as f32);
    let alert = title.banner == Some(Banner::Alert);
    let start = out.len();
    let mut full = false;
    let mut rect = |x: f32, y: f32, dx: f32, dy: f32, color: [f32; 3], a: f32| {
        if out.len() + 6 > MAX_VERTICES {
            full = true;
            return;
        }
        for (u, v) in [(0., 0.), (0., 1.), (1., 0.), (1., 0.), (0., 1.), (1., 1.)] {
            out.push(Vertex {
                position: [(x + u * dx) * 2. / w - 1., 1. - (y + v * dy) * 2. / h, 0.],
                color,
                normal: [0., a * title.alpha, 0.],
                uv: [0.; 2],
            });
        }
    };
    let ink = [0.97, 0.905, 0.778];
    let edge = [0.578, 0.018, 0.012];
    let dark = [0.007, 0.005, 0.004];
    let note_y = l.top + l.big * 12. + 12.;
    let note_font=Font::body(8.*l.small,true);
    let longest=l.lines.iter().map(|line|note_font.width(line)).fold(0.,f32::max);
    if longest>0. {
        let size=longest.min((w-68.).min(484.))+36.;
        let left = (w - size) / 2.;
        rect(
            left + 4.,
            note_y + 4.,
            size,
            l.bottom - note_y,
            [0.; 3],
            0.3,
        );
        rect(
            left,
            note_y,
            size,
            l.bottom - note_y,
            if alert { [0.402, 0.01, 0.008] } else { dark },
            0.94,
        );
        rect(
            left,
            note_y,
            4.,
            l.bottom - note_y,
            if alert { dark } else { edge },
            1.,
        );
    }
    let mut draw = |text:&str, y:f32, font:Font, offset:f32, color| {
        let mut x=(w-font.width(text))*0.5+offset;
        for c in text.chars() {
            if !c.is_whitespace(){
                if out.len()+6>MAX_VERTICES {full=true;return;}
                let first=out.len();
                font.draw(out,(width,height),c,[x,y+offset],color);
                for v in &mut out[first..]{v.normal[1]=title.alpha;}
            }
            x+=font.advance(c);
        }
    };
    if !l.headline.is_empty(){
        let font=Font::display(12.*l.big);
        let y=l.top+10.*l.big;
        draw(l.headline,y,font,l.big*0.6,if alert{dark}else{edge});
        draw(l.headline,y,font,0.,ink);
    }
    for (i,line) in l.lines.iter().enumerate(){
        if line.is_empty(){continue;}
        let size=(8.*l.small).min((w-68.).min(484.)/Font::body(1.,true).width(line));
        draw(line,note_y+9.+(i as f32*12.+9.)*l.small,Font::body(size,true),0.,ink);
    }
    if full {
        out.truncate(start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_alerts_long_bilingual_cards_and_busy_panels() {
        let mut v = Vec::with_capacity(MAX_VERTICES);
        for (text, big, alert) in [
            ("Lights and siren on", true, false),
            ("Auto hoří!", true, true),
            ("Počasí: Sníh", false, false),
            (
                "Dveře otevřeš, až zastavíš u označníku zastávky",
                false,
                false,
            ),
            ("Radiožurnál · Zpátky na souši", true, false),
        ] {
            let t = Title::notice(text, if alert { Banner::Alert } else { Banner::Normal }, 0.5).unwrap();
            for (w, h) in [(320, 480), (640, 360), (960, 640), (1920, 1080)] {
                let l = layout(&t, w, h, 4).unwrap();
                assert_eq!(!l.headline.is_empty(), big);
                assert!(l.top >= 104. && l.bottom < h as f32);
                v.clear();
                append(&mut v, t, w, h, 4);
                assert!(v.iter().any(|p|p.normal[0]<0.));
                assert!(
                    v.iter().all(|p| p.normal[1] > 0.
                        && p.normal[1] <= 0.5
                        && p.position[..2].iter().all(|x| x.abs() <= 1.)),
                    "{text} {w}"
                );
            }
        }
        let t = Title::notice("Schade Vima 1.2", Banner::Card, 2.6).unwrap();
        let card = layout(&t, 960, 640, 4).unwrap();
        assert_eq!((card.headline, card.lines[0]), ("", "Schade Vima 1.2"));
        let t = Title::notice("Újezd", Banner::Normal, 2.6).unwrap();
        let mut state = super::super::State::new();
        state.title(Some(t));
        let rows = ["E".to_owned(), "F".to_owned()];
        state
            .update_gameplay("Praha", &rows, 960, 640, false)
            .unwrap();
        assert_eq!(state.lines().unwrap()[0], "Praha");
        state
            .update_gameplay("Praha", &rows, 320, 80, false)
            .unwrap();
        assert_eq!(state.lines().unwrap(), ["Újezd", "E", "F"]);
        let fare = super::super::Feedback {
            paid: 46., ticket: Some((90, false)), czech: true, ..Default::default()
        };
        assert_eq!((fare.rows(320), fare.rows(960)), (1, 2));
        state.feedback(fare);
        let banner = Title::notice("TRAMVAJ JE TVOJE", Banner::Normal, 2.6).unwrap();
        state.title(Some(banner));
        let cab = ["X"; 18];
        state.update_gameplay("Praha", &cab, 960, 640, false).unwrap();
        let top = layout(&banner, 960, 640, 21).unwrap().top;
        assert!(top > 18. + 19. * 20. + 24.);
        let mut expected = Vec::new();
        append(&mut expected, banner, 960, 640, 21);
        assert!(!expected.is_empty());
        let actual = &state.vertices[state.vertices.len() - expected.len()..];
        assert!(actual.iter().zip(expected).all(|(a, b)| a.position == b.position));
        assert!(fits(&banner, 320, 140, 3));
        assert!(!fits(&banner, 320, 140, 4));
        state.update_gameplay("Praha", &rows, 320, 140, false).unwrap();
        assert_eq!(state.lines().unwrap()[0], banner.text());
        assert!(Title::notice("A", Banner::Alert, 0.).is_none());
        assert!(Title::notice(&"Č".repeat(81), Banner::Normal, 1.).is_none());
    }
}
