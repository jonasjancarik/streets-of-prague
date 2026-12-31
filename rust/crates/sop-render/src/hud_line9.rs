//! Native end-of-duty sheet. Preserve the ordinary semantic rows, and lay
//! out every visible button and its pointer target in the same coordinates.
use super::{Vertex, board::Painter, typeface::Font};

const WIDTH: f32 = 628.;
const HEIGHT: f32 = 634.;
const INK: [f32; 3] = [0.872, 0.828, 0.745];
const SUB: [f32; 3] = [0.508, 0.485, 0.446];
const PAPER: [f32; 3] = [0.011, 0.008, 0.007];
const RULE: [f32; 3] = [0.086, 0.073, 0.065];
const RED: [f32; 3] = [0.66, 0.019, 0.014];
const LATE: [f32; 3] = [1., 0.527, 0.132];
const MISSED: [f32; 3] = [1., 0.142, 0.097];
const GOOD: [f32; 3] = [0.24, 0.791, 0.465];

#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
pub struct Line9Sheet {
    pub page: u8,
    pub cs: bool,
    pub complete: bool,
    pub served: u64,
    pub late: u64,
    pub missed: u64,
    pub energy_bars: [u8; 2],
}

impl Line9Sheet {
    pub const PER_PAGE: usize = 10;
    pub const TOTALS: usize = 1 + sop_core::trams::line9::COUNT.div_ceil(Self::PER_PAGE);
}

#[derive(Copy, Clone, Debug)]
pub struct Panel {
    pub(super) sheet: Line9Sheet,
    origin: [f32; 2],
    scale: f32,
}

impl Panel {
    pub(super) fn fit(sheet: Line9Sheet, (w, h): (u32, u32)) -> Self {
        let scale = (w as f32 / (WIDTH + 32.))
            .min(h as f32 / (HEIGHT + 32.))
            .min(1.75);
        Self {
            origin: [
                (w as f32 - WIDTH * scale) * 0.5,
                (h as f32 - HEIGHT * scale) * 0.5,
            ]
            .map(f32::floor),
            scale,
            sheet,
        }
    }
    fn bounds_for(self, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
        let [l, t] = self.origin;
        [
            l + x * self.scale,
            t + y * self.scale,
            l + (x + w) * self.scale,
            t + (y + h) * self.scale,
        ]
    }
    pub(super) fn bounds(self) -> [f32; 4] {
        self.bounds_for([0., 0., WIDTH, HEIGHT])
    }
    pub(super) fn rect(self, row: usize) -> Option<[f64; 4]> {
        let area = match row {
            13 => [28., 490., 572., 46.],
            15 => [28., 557., 278., 52.],
            16 => [322., 557., 278., 52.],
            _ => return None,
        };
        Some(self.bounds_for(area).map(f64::from))
    }
    pub(super) fn hit(self, x: f64, y: f64) -> Option<(usize, usize)> {
        for row in [13, 15, 16] {
            let [l, t, r, b] = self.rect(row)?;
            if (l..r).contains(&x) && (t..b).contains(&y) {
                if row != 13 {
                    return Some((row, 0));
                }
                if x < l + 186. * f64::from(self.scale) {
                    return Some((row, 1));
                }
                if x >= r - 186. * f64::from(self.scale) {
                    return Some((row, 23));
                }
            }
        }
        None
    }
    fn tone(self, idx: usize) -> [f32; 3] {
        let bit = 1u64 << idx;
        if self.sheet.missed & bit != 0 {
            MISSED
        } else if self.sheet.served & bit == 0 {
            RULE
        } else if self.sheet.late & bit != 0 {
            LATE
        } else {
            GOOD
        }
    }
}

struct SheetPainter<'a> {
    p: Painter<'a>,
    panel: Panel,
}

impl SheetPainter<'_> {
    fn fill(&mut self, area: [f32; 4], rgb: [f32; 3], alpha: f32) {
        let [l, t, r, b] = self.panel.bounds_for(area);
        self.p.rect([l, t, r - l, b - t], rgb, alpha);
    }
    fn text(&mut self, s: &str, mut font: Font, [x, y, w]: [f32; 3], rgb: [f32; 3], align: f32) {
        if s.is_empty() {
            return;
        }
        let width = font.width(s);
        if width > w {
            font = font.scaled(w / width);
        }
        let start = x + align * (w - width.min(w));
        let [l, t, _, _] = self.panel.bounds_for([start, y, 0., 0.]);
        self.p
            .text(s, font.scaled(self.panel.scale), l.round(), t.round(), rgb);
    }
}

fn split(s: &str, n: usize) -> (&str, &str) {
    s.split_at(s.char_indices().nth(n).map_or(s.len(), |(i, _)| i))
}

pub(super) fn paint(
    out: &mut Vec<Vertex>,
    extent: (u32, u32),
    panel: Panel,
    lines: &[impl AsRef<str>],
) {
    let sheet = panel.sheet;
    let cs = sheet.cs;
    let text = |row: usize| lines[row].as_ref();
    let t = |en: &'static str, cz: &'static str| if cs { cz } else { en };
    out.clear();
    let mut painter = Painter { out, extent };
    painter.rect([0., 0., extent.0 as f32, extent.1 as f32], [0.001; 3], 0.44);
    let mut p = SheetPainter { p: painter, panel };
    p.fill([6., 8., WIDTH, HEIGHT], [0.001; 3], 0.58);
    p.fill([0., 0., WIDTH, HEIGHT], PAPER, 0.985);
    p.fill([0., 0., WIDTH, 5.], RED, 1.);
    p.fill([28., 27., 60., 60.], RED, 1.);
    p.text("9", Font::display(41.), [28., 73., 60.], [1.; 3], 0.5);
    // The accessible title still spells out the line number and the type.
    let time = text(0).split_whitespace().next_back().unwrap_or("");
    p.text(
        t(
            "TRAM DUTY     /     ŠKODA 15T",
            "SLUŽBA     /     ŠKODA 15T",
        ),
        Font::chip(17.),
        [106., 46., 340.],
        SUB,
        0.,
    );
    p.text(time, Font::mono(18.), [478., 46., 122.], INK, 1.);
    p.text(text(1), Font::body(24., true), [106., 79., 494.], INK, 0.);
    // One segment per position. The two Žižkov platforms have separate marks.
    for i in 0..38 {
        let x = 28. + i as f32 * 575. / 38.;
        p.fill([x, 109., 575. / 38. - 3., 6.], panel.tone(i), 1.);
    }
    if sheet.page == 0 {
        let accent = if sheet.complete { GOOD } else { LATE };
        p.text(text(3), Font::display(34.), [28., 166., 572.], accent, 0.);
        p.text(text(4), Font::body(18., false), [28., 194., 572.], SUB, 0.);
        let spacing = if text(12).is_empty() { 43. } else { 39. };
        for row in 6..=11 {
            let y = 215. + spacing * (row - 6) as f32;
            let (label, value) = split(text(row), 22);
            p.fill([28., y, 572., 1.], RULE, 1.);
            p.text(
                label.trim(),
                Font::body(18., false),
                [28., y + 28., 292.],
                INK,
                0.,
            );
            p.text(
                value.trim(),
                Font::mono(19.),
                [316., y + 28., 284.],
                INK,
                1.,
            );
        }
        if !text(12).is_empty() {
            p.fill([28., 449., 572., 1.], RULE, 1.);
            p.text(text(12), Font::body(16., true), [28., 475., 572.], SUB, 0.);
        }
    } else if usize::from(sheet.page) == Line9Sheet::TOTALS {
        // Operating totals. The bars share one scale even on a downhill
        // trip where the car feeds more energy back than it draws.
        p.text(text(2), Font::display(31.), [28., 160., 572.], INK, 0.);
        for (i, row) in (3..=7).enumerate() {
            let (x, y, width) = if i < 2 {
                (28. + i as f32 * 296., 180., 276.)
            } else {
                (28. + (i - 2) as f32 * 196., 255., 180.)
            };
            let (key, value) = split(text(row), 22);
            p.fill([x, y, width, 1.], RULE, 1.);
            p.text(
                key.trim(),
                Font::body(16., false),
                [x, y + 21., width],
                SUB,
                0.,
            );
            p.text(value.trim(), Font::mono(23.), [x, y + 52., width], INK, 0.);
        }
        p.text(text(8), Font::chip(16.), [28., 346., 572.], SUB, 0.);
        for (i, row) in (9..=11).enumerate() {
            let (key, value) = split(text(row), 22);
            let y = 376. + 42. * i as f32;
            p.text(key.trim(), Font::body(18., i == 2), [28., y, 375.], INK, 0.);
            let accent = if i == 1 { GOOD } else { INK };
            p.text(value.trim(), Font::mono(19.), [398., y, 202.], accent, 1.);
            if i < 2 {
                let fraction = f32::from(sheet.energy_bars[i]) / 255.;
                p.fill([28., y + 9., 572., 3.], RULE, 1.);
                if fraction > 0. {
                    p.fill(
                        [28., y + 9., 572. * fraction, 3.],
                        if i == 0 { LATE } else { GOOD },
                        1.,
                    );
                }
            }
        }
    } else {
        let chip = Font::chip(15.);
        for (s, x, w) in [
            (t("PLAN", "PLÁN"), 68., 70.),
            (t("STOP", "ZASTÁVKA"), 154., 235.),
            (t("PLATFORM", "SLOUPEK"), 392., 93.),
            (t("DELTA", "ODCHYLKA"), 494., 106.),
        ] {
            p.text(
                s,
                chip,
                [x, 144., w],
                SUB,
                if x == 494. {
                    1.
                } else if x == 392. {
                    0.5
                } else {
                    0.
                },
            );
        }
        for row in 3..13 {
            let s = text(row);
            if s.is_empty() {
                continue;
            }
            let i = (usize::from(sheet.page) - 1) * Line9Sheet::PER_PAGE + row - 3;
            let known = (sheet.served | sheet.missed) & (1u64 << i) != 0;
            let y = 153. + (row - 3) as f32 * 32.;
            let (n, s) = split(s, 3);
            let (plan, s) = split(s, 7);
            let (name, s) = split(s, 25);
            let (side, delta) = split(s, 4);
            p.fill([28., y, 572., 1.], RULE, 1.);
            p.text(n.trim(), Font::mono(14.), [28., y + 22., 30.], SUB, 0.);
            p.text(plan.trim(), Font::mono(16.), [68., y + 22., 74.], INK, 0.);
            p.text(
                name.trim(),
                Font::body(16., false),
                [154., y + 22., 239.],
                INK,
                0.,
            );
            p.text(
                side.trim(),
                Font::body(16., true),
                [412., y + 22., 52.],
                INK,
                0.5,
            );
            p.text(
                delta.trim(),
                Font::mono(16.),
                [490., y + 22., 110.],
                if known { panel.tone(i) } else { SUB },
                1.,
            );
        }
    }
    let nav = text(13);
    let (prev, tail) = split(nav, 14);
    let (number, next) = split(tail, 8);
    for (x, label) in [(28., prev), (414., next)] {
        p.fill([x, 490., 186., 46.], RULE, 1.);
        p.text(
            label.trim(),
            Font::chip(16.),
            [x + 14., 519., 158.],
            INK,
            0.5,
        );
    }
    p.text(number.trim(), Font::mono(17.), [226., 519., 176.], SUB, 0.5);
    for (x, row) in [(28., 15), (322., 16)] {
        let (key, label) = split(text(row), 8);
        p.fill([x, 557., 278., 52.], if row == 15 { INK } else { RED }, 1.);
        p.text(
            key.trim(),
            Font::mono(14.),
            [x + 12., 589., 51.],
            if row == 15 { PAPER } else { [1.; 3] },
            0.5,
        );
        p.text(
            label.trim(),
            Font::body(17., true),
            [x + 77., 589., 186.],
            if row == 15 { PAPER } else { [1.; 3] },
            0.,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::{MAX_VERTICES, State};
    #[test]
    fn report_hits_and_pressure_are_bounded_across_resize_and_language() {
        let mut state = State::new();
        let mut rows = vec![String::new(); 17];
        rows[0] = "SLUŽBA    9    ŠKODA 15T    22:30".into();
        rows[1] = "Sídliště Řepy C   -   Spojovací B".into();
        rows[3] = "PŘEDČASNÉ PŘEDÁNÍ".into();
        rows[4] = "Předání  Sídliště Řepy C".into();
        rows[6] = "Odbaveno               1 / 38".into();
        rows[13] = "VLEVO  ZPĚT    1 / 6   VPRAVO  ZÁZNAM".into();
        rows[15] = "ENTER   Pokračovat pěšky".into();
        rows[16] = "M       Vybrat další službu".into();
        let before = state.retained_bytes();
        for (w, h) in [(1280, 800), (400, 640), (720, 384), (1920, 1080)] {
            for page in [0, 1, 4, Line9Sheet::TOTALS as u8] {
                let sheet = Line9Sheet {
                    page,
                    cs: page != 1,
                    complete: false,
                    served: 9,
                    missed: 4,
                    late: 8,
                    energy_bars: [255, 118],
                };
                assert!(state.update_line9(&rows, w, h, sheet).unwrap());
                assert!(!state.update_line9(&rows, w, h, sheet).unwrap());
                if page == 0 {
                    let before = state.vertices().len();
                    rows[12] = "* Hlášení 1   Odtahy 1   Omluveno 106 s".into();
                    assert!(state.update_line9(&rows, w, h, sheet).unwrap());
                    assert!(state.vertices().len() > before);
                    rows[12].clear();
                }
                let layout = state.layout().unwrap();
                for (i, u, col) in [(13, 0.12, 1), (13, 0.86, 23), (15, 0.3, 0), (16, 0.98, 0)] {
                    let [l, t, r, b] = layout.row_rect(i).unwrap();
                    assert!(l >= 0. && r <= f64::from(w) && b <= f64::from(h));
                    assert_eq!(
                        layout.cell_at(l + (r - l) * u, (t + b) * 0.5),
                        Some((i, col))
                    );
                }
                let [l, t, r, b] = layout.row_rect(13).unwrap();
                assert_eq!(layout.cell_at((l + r) * 0.5, (t + b) * 0.5), None);
                assert!(state.vertices().len() < MAX_VERTICES);
                assert!(
                    state
                        .vertices()
                        .iter()
                        .all(|v| v.position.iter().all(|x| x.is_finite() && x.abs() <= 1.001))
                );
                assert!(
                    state
                        .update_line9(&rows, w, h, Line9Sheet { missed: 0, ..sheet })
                        .unwrap()
                );
            }
        }
        assert_eq!(state.retained_bytes(), before);
        // The same strings in ordinary gameplay must not inherit sheet hits.
        state.update_at(&rows, 1280, 800, None).unwrap();
        assert!(state.layout().unwrap().board.is_none());
    }
}
