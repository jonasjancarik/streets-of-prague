//! Source beta note with native browser and shortcut actions.
use super::{
    MAX_COLUMNS, MAX_ROWS, Vertex,
    board::{INK, PAPER, Painter},
    typeface::Font,
};
#[derive(Clone, Copy, Debug)]
pub struct Note {
    scale: f32,
    left: f32,
    top: f32,
    skip: f32,
    news: f32,
}
impl Note {
    pub(super) fn fit(lines: &[impl AsRef<str>], w: u32, h: u32) -> Option<Self> {
        if w < 320
            || h < 400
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
        let scale = ((w - 24) as f32 / 500.).min((h - 24) as f32 / 604.).min(1.);
        Some(Self {
            scale,
            left: (w as f32 - 500. * scale) * 0.5,
            top: (h as f32 - 604. * scale) * 0.5,
            skip: width(16),
            news: width(17),
        })
    }
    pub(super) fn bounds(self) -> [f32; 4] {
        [
            self.left,
            self.top,
            self.left + 500. * self.scale,
            self.top + 604. * self.scale,
        ]
    }
    pub(super) fn rect(self, i: usize) -> Option<[f64; 4]> {
        let (y, width, h) = match i {
            16 => (300., self.skip, 44.),
            17 => (427., self.news, 44.),
            20 => (534., 439., 23.),
            21 => (561., 439., 23.),
            _ => return None,
        };
        let r = self.left + 472. * self.scale;
        let t = self.top + y * self.scale;
        Some([r - width * self.scale, t, r, t + h * self.scale].map(f64::from))
    }
    pub(super) fn close_hit(self, x: f64, y: f64) -> bool {
        let dx = (x - f64::from(self.left)) / f64::from(self.scale);
        let dy = (y - f64::from(self.top)) / f64::from(self.scale);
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

        p.rect([0., 0., extent.0 as f32, extent.1 as f32], [0.; 3], 0.61);
        // Lay out in the same 500 x 604 space on every window. Transform
        // only the dialog, leaving the full-window scrim and title untouched.
        let first = p.out.len();
        let local = Self {
            left: 0.,
            top: 0.,
            scale: 1.,
            ..self
        };
        let (l, t) = (0., 0.);
        let x = 33.;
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
                5..=10 => (155. + (i - 5) as f32 * 19., 15., false, false),
                11 => (283., 22., true, false),
                12 => (371., 14., false, false),
                14 | 15 => (395. + (i - 14) as f32 * 19., 15., false, true),
                16 | 17 => {
                    let selected = text.starts_with(" - ");
                    let [a, b, r, d] = local.rect(i).unwrap().map(|n| n as f32);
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
                    let next = pen + font.advance(ch) * self.scale;
                    advances[i][j] = (next.round() - pen.round()).max(1.) as u8;
                    pen = next;
                }
            }
        }
        for vertex in &mut p.out[first..] {
            let [x, y, _] = vertex.position;
            vertex.position[0] = (x + 1.) * self.scale + 2. * self.left / extent.0 as f32 - 1.;
            vertex.position[1] = 1. - (1. - y) * self.scale - 2. * self.top / extent.1 as f32;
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

#[test]
fn compact_welcome_keeps_actions_in_the_card() {
    let mut state = super::State::new();
    let mut rows = vec![String::new(); 22];
    rows[0] = "Streets of Prague".into();
    rows[2] = "Welcome to the beta".into();
    rows[16] = " - Skip, don't bother me now".into();
    rows[17] = "   News by email - open browser".into();
    for (w, h) in [(360, 640), (800, 450), (1280, 800)] {
        state.update_start(&rows, w, h, false, [1.; 3]).unwrap();
        let layout = state.layout().unwrap();
        let Some(super::board::Board::Beta(note)) = layout.board else {
            panic!()
        };
        let [l, t, r, b] = note.bounds();
        assert!(l >= 0. && t >= 0. && r <= w as f32 && b <= h as f32);
        for row in [16, 17] {
            let [x, y, a, b] = layout.row_rect(row).unwrap();
            assert_eq!(layout.cell_at((x + a) / 2., (y + b) / 2.), Some((row, 3)));
        }
    }
}
