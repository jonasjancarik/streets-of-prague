//! Source beta note with native browser and shortcut actions.
use super::{
    MAX_COLUMNS, MAX_ROWS, Vertex,
    board::{INK, PAPER, Painter},
    typeface::Font,
};
#[derive(Clone, Copy, Debug)]
pub struct Note {
    left: f32,
    top: f32,
    skip: f32,
    news: f32,
}
impl Note {
    pub(super) fn fit(lines: &[impl AsRef<str>], w: u32, h: u32) -> Option<Self> {
        if w < 532
            || h < 636
            || lines.len() != 22
            || !matches!(
                lines[2].as_ref(),
                "Welcome to the beta" | "Vítej v betaverzi"
            )
        {
            return None;
        }
        let width = |i: usize| {
            (Font::poster(20., 0.06)
                .width(lines[i].as_ref().trim_start_matches(" - ").trim_start())
                + 40.)
                .min(439.)
        };
        Some(Self {
            left: (w - 500) as f32 * 0.5,
            top: (h - 604) as f32 * 0.5,
            skip: width(16),
            news: width(17),
        })
    }
    pub(super) fn bounds(self) -> [f32; 4] {
        [self.left, self.top, self.left + 500., self.top + 604.]
    }
    pub(super) fn rect(self, i: usize) -> Option<[f64; 4]> {
        let (y, width, h) = match i {
            16 => (300., self.skip, 44.),
            17 => (427., self.news, 44.),
            20 => (534., 439., 23.),
            21 => (561., 439., 23.),
            _ => return None,
        };
        let r = self.left + 472.;
        Some([r - width, self.top + y, r, self.top + y + h].map(f64::from))
    }
    pub(super) fn close_hit(self, x: f64, y: f64) -> bool {
        let dx = x - f64::from(self.left);
        let dy = y - f64::from(self.top);
        (450. ..476.).contains(&dx) && (27. ..57.).contains(&dy)
    }
    pub(super) fn paint(
        self,
        out: &mut Vec<Vertex>,
        extent: (u32, u32),
        lines: &[impl AsRef<str>],
        advances: &mut [[u8; MAX_COLUMNS]; MAX_ROWS],
    ) {
        advances.fill([0; MAX_COLUMNS]);
        let mut p = Painter { out, extent };
        let red = [0.57758, 0.01764, 0.01229];
        let dim = [0.54, 0.5, 0.43];
        let (l, t) = (self.left, self.top);
        let x = l + 33.;
        p.rect([0., 0., extent.0 as f32, extent.1 as f32], [0.; 3], 0.61);
        p.rect([l + 6., t + 6., 500., 604.], [0.; 3], 0.4);
        p.rect([l, t, 500., 604.], PAPER, 0.98);
        p.rect([l, t, 5., 604.], red, 1.);
        p.rect([x, t + 80., 44., 4.], red, 1.);
        p.text("×", Font::body(26., false), l + 454., t + 51., dim);
        for (i, line) in lines.iter().enumerate().skip(2) {
            let text = line.as_ref();
            if text.is_empty() {
                continue;
            }
            let (y, size, display, bold) = match i {
                2 => (60., 44., true, false),
                3 => (126., 20., false, true),
                5..=10 => (164. + (i - 5) as f32 * 21., 15., false, false),
                11 => (283., 22., true, false),
                12 => (371., 14., false, false),
                14 | 15 => (395. + (i - 14) as f32 * 19., 15., false, true),
                16 | 17 => {
                    let selected = text.starts_with(" - ");
                    let [a, b, r, d] = self.rect(i).unwrap().map(|n| n as f32);
                    p.rect([a + 3., b + 3., r - a, d - b], [0.; 3], 0.55);
                    p.rect(
                        [a, b, r - a, d - b],
                        if selected { red } else { [0.06, 0.045, 0.04] },
                        1.,
                    );
                    let caption = text.trim_start_matches(" - ").trim_start();
                    let size =
                        ((r - a - 32.) / Font::poster(1., 0.06).width(caption).max(1.)).min(20.);
                    let font = Font::poster(size, 0.06);
                    p.text(
                        caption,
                        font,
                        (r + a - font.width(caption)) * 0.5,
                        (b + d) * 0.5 + size * 0.35,
                        INK,
                    );
                    continue;
                }
                18 => (503., 14., false, false),
                20 => (551., 13., false, false),
                21 => (578., 13., false, false),
                _ => continue,
            };
            let face = |em| {
                if display {
                    Font::display(em)
                } else {
                    Font::body(em, bold)
                }
            };
            let font = face(f32::min(size, 439. / face(1.).width(text).max(1.)));
            p.text(
                text,
                font,
                x,
                t + y,
                if display || bold { INK } else { dim },
            );
            if i >= 20 {
                let mut pen = 0_f32;
                for (j, ch) in text.chars().enumerate() {
                    let next = pen + font.advance(ch);
                    advances[i][j] = (next.round() - pen.round()).max(1.) as u8;
                    pen = next;
                }
            }
        }
    }
}

#[test]
fn close_and_skip_do_not_select_news() {
    let mut state = super::State::new();
    let mut rows = vec![String::new(); 22];
    rows[0] = "Ulice Prahy".into();
    rows[2] = "Vítej v betaverzi".into();
    rows[16] = " - Přeskočit, teď mě neruš".into();
    rows[17] = "   Novinky e-mailem - otevřít prohlížeč".into();
    state.update_start(&rows, 960, 640, true, [1.; 3]).unwrap();
    let layout = state.layout().unwrap();
    assert_eq!(layout.cell_at(694., 60.), Some((16, 3)));
    assert_eq!(layout.cell_at(605., 336.), Some((16, 3)));
    assert_eq!(layout.cell_at(605., 465.), Some((17, 3)));
    assert_eq!(layout.cell_at(105., 230.), None);
}
