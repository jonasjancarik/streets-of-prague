//! Fresh and saved game poster controls. Rows retain the start screen's semantic
//! indices, including the keyboard and controller shortcut footer.
use super::{
    MAX_COLUMNS, MAX_ROWS, Vertex,
    board::{INK, PAPER, Painter},
    typeface::Font,
};

#[derive(Clone, Copy, Debug)]
pub struct Menu {
    x: f32,
    y: f32,
    unit: f32,
    button: f32,
    saved: bool,
}

impl Menu {
    pub(super) fn fit(lines: &[impl AsRef<str>], w: u32, h: u32) -> Option<Self> {
        // Expanded grids and notices retain the per-column layout. A save
        // replaces Place/Season/Time/Weather with the New game action.
        if lines.len() != 22 || lines[0].as_ref().is_empty() {
            return None;
        }
        let saved = matches!(lines[2].as_ref(), "Saved game" | "Uložená hra");
        let end = if saved { 13 } else { 16 };
        if !lines[1].as_ref().is_empty()
            || !lines[5].as_ref().is_empty()
            || (!saved && lines[2..5].iter().any(|l| !l.as_ref().is_empty()))
            || lines[end..17].iter().any(|l| !l.as_ref().is_empty())
            || lines[6..end].iter().any(|l| {
                !(l.as_ref().starts_with(" - ") || l.as_ref().starts_with("   "))
                    || l.as_ref().trim().is_empty()
            })
            || lines[if saved { 8 } else { 7 }..end - 2]
                .iter()
                .any(|l| l.as_ref().chars().count() <= 17)
            || lines[end - 1].as_ref().chars().count() <= 17
        {
            return None;
        }
        let (x, top, em) = super::start::metrics(w, h);
        let portrait = w as f32 <= 0.8 * h as f32;
        let y = if portrait {
            0.08 * h as f32 + 0.31 * w as f32
        } else {
            top + 2. * em
        };
        let unit = if portrait {
            (0.9 * w as f32 / 57.).min((h as f32 - y - 10.) / 58.5)
        } else {
            em / 13.
        };
        if unit < 5.4 {
            return None;
        }
        let button = Font::poster(3.4 * unit, 0.06).width(&lines[6].as_ref()[3..]) + 9.4 * unit;
        (button <= (if saved { 38. } else { 57. }) * unit).then_some(Self {
            x,
            y,
            saved,
            unit,
            button,
        })
    }
    pub(super) fn rect(self, i: usize) -> Option<[f64; 4]> {
        let u = self.unit;
        let (x, y, w, h) = match i {
            2 if self.saved => (2., 0.7, 53., 2.3),
            3 if self.saved => (2., 3., 53., 4.5),
            4 if self.saved => (2., 7.5, 53., 2.7),
            6 if self.saved => (0., 12., self.button / u, 5.9),
            7 if self.saved => (self.button / u + 1.6, 12.6, 17., 4.7),
            8..=10 if self.saved => (0., 20. + 4.25 * (i - 8) as f32, 57., 4.25),
            11 if self.saved => (0., 35., 12., 4.),
            12 if self.saved => (13., 35., 14., 4.),
            // HudLayout walks all ten potential controls before footer spans.
            13..=15 if self.saved => (0., 0., 0., 0.),
            6 => (0., 0., self.button / u, 5.9),
            i if (7..=13).contains(&i) => (0., 8.5 + 4.25 * (i - 7) as f32, 57., 4.25),
            14 => (0., 40.5, 12., 4.),
            15 => (13., 40.5, 14., 4.),
            17..=21 => (0., 45. + (i - 17) as f32 * 2.7, 57., 2.7),
            _ => return None,
        };
        Some(
            [
                self.x + x * u,
                self.y + y * u,
                self.x + (x + w) * u,
                self.y + (y + h) * u,
            ]
            .map(f64::from),
        )
    }
    pub(super) fn bounds(self) -> [f32; 4] {
        [
            self.x,
            self.y,
            self.x + 57. * self.unit,
            self.y + 58.5 * self.unit,
        ]
    }
    pub(super) fn paint(
        self,
        out: &mut Vec<Vertex>,
        extent: (u32, u32),
        lines: &[impl AsRef<str>],
        advances: &mut [[u8; MAX_COLUMNS]; MAX_ROWS],
    ) {
        out.clear();
        advances.fill([0; MAX_COLUMNS]);
        let mut p = Painter { out, extent };
        let u = self.unit;
        let red = [0.57758, 0.01764, 0.01229];
        let quiet = [0.29, 0.25, 0.21];
        if self.saved {
            p.rect(
                [self.x, self.y, 57. * u, 11. * u],
                [0.007, 0.004, 0.00368],
                0.75,
            );
            p.rect([self.x, self.y, 0.6 * u, 11. * u], red, 1.);
        }
        for (i, line) in lines.iter().enumerate() {
            if line.as_ref().is_empty() {
                continue;
            }
            let Some(rect) = self.rect(i) else { continue };
            let [x, t, r, b] = rect.map(|a| a as f32);
            let cy = (t + b) * 0.5;
            let s = line.as_ref();
            let selected = s.starts_with(" - ");
            let split = s.char_indices().nth(17).map_or(s.len(), |(i, _)| i);
            let value = || s[split..].trim();
            let role = if self.saved && (8..=12).contains(&i) {
                i + 3
            } else {
                i
            };
            match role {
                2..=4 if self.saved => {
                    let target = [1.76, 4.18, 2.2][i - 2] * u;
                    let size = target.min((r - x) / Font::poster(1., 0.06).width(s).max(1.));
                    p.text(
                        s,
                        Font::poster(size, 0.06),
                        x,
                        cy + size * 0.35,
                        if i == 3 { INK } else { [0.57, 0.52, 0.46] },
                    );
                }
                7 if self.saved => {
                    p.rect([x, t, r - x, b - t], INK, if selected { 1. } else { 0.55 });
                    p.rect(
                        [x + 1., t + 1., r - x - 2., b - t - 2.],
                        if selected { red } else { PAPER },
                        1.,
                    );
                    let font = Font::poster(2.2 * u, 0.06);
                    let label = &s[3..];
                    p.text(
                        label,
                        font,
                        (x + r - font.width(label)) * 0.5,
                        cy + 0.77 * u,
                        INK,
                    );
                }
                6 => {
                    p.rect([x + 0.6 * u, t + 0.6 * u, r - x, b - t], PAPER, 1.);
                    p.rect(
                        [x, t, r - x, b - t],
                        if selected { [0.76, 0.034, 0.024] } else { red },
                        1.,
                    );
                    triangle(
                        &mut p,
                        [
                            [x + 3. * u, cy - 1.18 * u],
                            [x + 5. * u, cy],
                            [x + 3. * u, cy + 1.18 * u],
                        ],
                        INK,
                    );
                    p.text(
                        &s[3..],
                        Font::poster(3.4 * u, 0.06),
                        x + 6.4 * u,
                        cy + 1.18 * u,
                        INK,
                    );
                }
                7..=13 => {
                    p.rect([x, t, r - x, 1.], INK, 0.14);
                    if selected {
                        p.rect([x, t + 1., r - x, b - t - 1.], INK, 0.1);
                    }
                    let label = s[3..split].trim();
                    let label_font = Font::poster(1.87 * u, 0.10);
                    p.text(
                        label,
                        label_font,
                        x,
                        cy + 0.67 * u,
                        if selected { INK } else { quiet },
                    );
                    let size =
                        (2.53 * u).min(40. * u / Font::poster(1., 0.086).width(value()).max(1.));
                    p.text(
                        value(),
                        Font::poster(size, 0.086),
                        x + 12.88 * u,
                        cy + 0.37 * size,
                        INK,
                    );
                    let cx = r - 1.1 * u;
                    for sign in [-1., 1.] {
                        let a = [cx + sign * 0.94 * u, cy - 0.42 * u];
                        let d = [cx, cy + 0.52 * u];
                        let c = [cx, cy + 0.06 * u];
                        let e = [cx + sign * 0.71 * u, cy - 0.65 * u];
                        let color = if selected { INK } else { quiet };
                        triangle(&mut p, [a, d, c], color);
                        triangle(&mut p, [a, c, e], color);
                    }
                }
                14 | 15 => {
                    if selected {
                        p.rect([x, t, r - x, b - t], red, 1.);
                    }
                    let text = if role == 14 { &s[3..] } else { value() };
                    p.text(
                        text,
                        Font::poster(2. * u, 0.05),
                        x + 0.3 * u,
                        cy + 0.7 * u,
                        INK,
                    );
                }
                _ => {
                    let size = (1.95 * u).min((r - x) / Font::display(1.).width(s).max(1.));
                    let face = Font::display(size);
                    p.text(s, face, x, cy + 0.35 * size, INK);
                    let mut pen = 0_f32;
                    for (j, ch) in s.chars().enumerate() {
                        let next = pen + face.advance(ch);
                        advances[i][j] = (next.round() - pen.round()).max(1.) as u8;
                        pen = next;
                    }
                }
            }
        }
    }
}

fn triangle(p: &mut Painter<'_>, points: [[f32; 2]; 3], color: [f32; 3]) {
    for [x, y] in points {
        p.out.push(Vertex {
            position: [
                2. * x / p.extent.0 as f32 - 1.,
                1. - 2. * y / p.extent.1 as f32,
                0.,
            ],
            normal: [0., 1., 0.],
            color,
            uv: [0.; 2],
        });
    }
}

#[test]
fn fresh_poster_clicks_track_the_button_rows_and_footer() {
    let mut state = super::State::new();
    let mut rows = vec![String::new(); 22];
    rows[0] = "Ulice Prahy".into();
    rows[6] = " - Začít hru".into();
    rows[7..14].fill("   Počasí        Jasno".into());
    rows[14] = "   Zvuk zapnut".into();
    rows[15] = "   Jazyk         English".into();
    rows[21] = "L ENGLISH  G GITHUB".into();
    for (w, h) in [(960, 640), (1280, 720), (1920, 1080)] {
        state.update_start(&rows, w, h, true, [1.; 3]).unwrap();
        let layout = state.layout().unwrap();
        assert!(matches!(layout.board, Some(super::board::Board::Start(_))));
        for i in 6..16 {
            let [x, y, r, b] = layout.row_rect(i).unwrap();
            assert_eq!(layout.cell_at((x + r) * 0.5, (y + b) * 0.5), Some((i, 3)));
        }
        let [x, y, r, b] = layout.span_rect(21, 11, 12).unwrap();
        assert_eq!(layout.cell_at((x + r) * 0.5, (y + b) * 0.5), Some((21, 11)));
        if w == 960 {
            assert_eq!(layout.cell_at(150., 220.), Some((6, 3)));
            assert_eq!(layout.cell_at(405., 275.), Some((7, 3)));
            assert_eq!(layout.cell_at(115., 231.), Some((6, 3)));
        }
    }
}

#[test]
fn saved_game_actions_and_language_keep_their_semantic_rows() {
    let mut state = super::State::new();
    let mut rows = vec![String::new(); 22];
    rows[0] = "Ulice Prahy".into();
    rows[2] = "Uložená hra".into();
    rows[3] = "Ve Smečkách".into();
    rows[4] = "10 167 Kč".into();
    rows[6] = " - Pokračovat".into();
    rows[7] = "   Nová hra".into();
    rows[8..11].fill("   Grafika       Vysoká".into());
    rows[11] = "   Zvuk zapnut".into();
    rows[12] = "   Jazyk         English".into();
    rows[21] = "L ENGLISH".into();
    for (w, h) in [(960, 640), (480, 800), (360, 640)] {
        state.update_start(&rows, w, h, true, [1.; 3]).unwrap();
        let layout = state.layout().unwrap();
        assert!(matches!(layout.board, Some(super::board::Board::Start(_))));
        for i in 6..13 {
            let [x, y, r, b] = layout.row_rect(i).unwrap();
            assert!(x >= 0. && y >= 0. && r <= f64::from(w) && b <= f64::from(h));
            assert_eq!(layout.cell_at((x + r) / 2., (y + b) / 2.), Some((i, 3)));
        }
        let [x, y, r, b] = layout.span_rect(21, 0, 1).unwrap();
        assert_eq!(layout.cell_at((x + r) / 2., (y + b) / 2.), Some((21, 0)));
        rows[13] = "[Auto]".into();
        assert!(Menu::fit(&rows, w, h).is_none());
        rows[13].clear();
    }
}
