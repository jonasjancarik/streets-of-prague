//! Fresh and saved game poster controls. Rows retain the start screen's semantic
//! indices, including the keyboard and controller shortcut footer.
use super::{
    MAX_COLUMNS, MAX_ROWS, Vertex,
    board::{INK, PAPER, Painter, triangle},
    typeface::Font,
};

#[derive(Clone, Copy, Debug)]
pub struct Menu {
    x: f32,
    y: f32,
    unit: f32,
    button: f32,
    saved: bool,
    tram: bool,
    roster: bool,
    portrait: bool,
    choices: Choices,
}

// sop_app::start::choices keeps each button in a padded 48 / columns
// character slot for pointer identity and screen readers. Use those slots
// only for indexing, never for text spacing or drawing selection brackets.
#[derive(Clone, Copy, Debug, Default)]
struct Choices {
    first: usize,
    rows: usize,
    columns: usize,
}

impl Choices {
    fn contains(self, row: usize) -> bool {
        (self.first..self.first + self.rows).contains(&row)
    }

    fn cells(self) -> usize {
        48 / self.columns
    }
}

// Each entry maps a selectable row to the corresponding existing poster
// control. Expanded options occupy their own rows without shifting roles.
const TRAM: usize = 24;
const BACK: usize = 25;
fn roles(saved: bool, tram: bool, roster: bool) -> &'static [usize] {
    match (saved, tram, roster) {
        (_, _, true) => &[6, 8, 10, 8, 10, 14, 15, BACK],
        (true, true, _) => &[6, 7, TRAM, 11, 12, 13, 14, 15],
        (true, false, _) => &[6, 7, 11, 12, 13, 14, 15],
        (false, true, _) => &[6, TRAM, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        (false, false, _) => &[6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    }
}

impl Menu {
    pub(super) fn fit(lines: &[impl AsRef<str>], w: u32, h: u32) -> Option<Self> {
        if lines.len() != 22 || lines[0].as_ref().is_empty() {
            return None;
        }
        let saved = matches!(lines[2].as_ref(), "Saved game" | "Uložená hra");
        let roster = matches!(
            lines[6].as_ref().get(3..),
            Some("Take the cab" | "Převzít řízení")
        ) && lines[2].as_ref().contains("15T");
        let tram = !roster
            && matches!(
                lines[if saved { 8 } else { 7 }].as_ref().get(3..),
                Some("Drive a tram   -   Line 9" | "Řídit tramvaj   -   Linka 9")
            );
        if !lines[1].as_ref().is_empty()
            || (!saved && !roster && lines[2..5].iter().any(|l| !l.as_ref().is_empty()))
        {
            return None;
        }
        let mut choices = Choices::default();
        let mut row = 6;
        for &role in roles(saved, tram, roster) {
            let s = lines[row].as_ref();
            if !(s.starts_with(" - ") || s.starts_with("   "))
                || s.trim().is_empty()
                || (!matches!(role, 6 | 14 | TRAM | BACK)
                    && !(saved && role == 7)
                    && s.chars().count() <= 17)
            {
                return None;
            }
            row += 1;
            if !(7..=13).contains(&role) || (saved && role == 7) {
                continue;
            }
            let columns = match role {
                7 | 12 => 1,     // Place, Character
                8 | 9 | 11 => 2, // Season, Time, View
                _ => 3,          // Weather, Graphics
            };
            while row < 19 {
                let s = lines[row].as_ref();
                if s.is_empty() || s.starts_with("   ") || s.starts_with(" - ") {
                    break;
                }
                let len = s.chars().count();
                if !(s.starts_with('[') || s.starts_with(' '))
                    || len > 48
                    || !len.is_multiple_of(48 / columns)
                    || choices.rows == 3
                    || (choices.rows != 0 && row != choices.first + choices.rows)
                {
                    return None;
                }
                if choices.rows == 0 {
                    choices = Choices {
                        first: row,
                        rows: 0,
                        columns,
                    };
                }
                choices.rows += 1;
                row += 1;
            }
        }
        let end = if choices.rows == 0 { 17 } else { 19 };
        if row > 20
            || lines[row..end.max(row)]
                .iter()
                .any(|l| !l.as_ref().is_empty())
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
        // Keep the action button anchored when the choices open. Three
        // extra rows fit under the wordmark even in a short desktop window.
        let taller = tram && !saved;
        let unit = unit
            .min((h as f32 - y - 6.) / (58.5 + 4.25 * (choices.rows + usize::from(taller)) as f32));
        if unit < 3.8 {
            return None;
        }
        let button = Font::poster(3.4 * unit, 0.06).width(&lines[6].as_ref()[3..]) + 9.4 * unit;
        (button <= (if saved { 38. } else { 57. }) * unit).then_some(Self {
            x,
            y,
            saved,
            tram,
            roster,
            portrait,
            choices,
            unit,
            button,
        })
    }
    pub(super) fn timetable_edge(self) -> Option<f32> {
        (self.roster && !self.portrait).then_some(self.x + 57. * self.unit)
    }

    fn role(self, row: usize) -> usize {
        let shifted = if row >= self.choices.first + self.choices.rows {
            self.choices.rows
        } else {
            0
        };
        let i = row - shifted;
        if (6..self.end()).contains(&row) {
            roles(self.saved, self.tram, self.roster)[i - 6]
        } else {
            row
        }
    }

    pub(super) fn rect(self, i: usize) -> Option<[f64; 4]> {
        let u = self.unit;
        let c = self.choices;
        let extra = 4.25 * c.rows as f32;
        let card = self.saved || self.roster;
        let (x, y, w, h) = match i {
            2 if card => (2., 0.7, 53., 2.3),
            3 if card => (2., 3., 53., 4.5),
            4 if card => (2., 7.5, 53., 2.7),
            5 => (0., if card { 17.9 } else { 5.95 }, 57., 2.1),
            6 if card => (0., 12., self.button / u, 5.9),
            7 if self.saved => (self.button / u + 1.6, 12.6, 17., 4.7),
            6 => (0., 0., self.button / u, 5.9),
            _ if i < self.end() => {
                let (first, top, tools) = if self.roster {
                    (7, 20., 39.25)
                } else if self.saved {
                    (8, 20., if self.tram { 39.25 } else { 35. })
                } else {
                    (7, 8.5, if self.tram { 44.75 } else { 40.5 })
                };
                if i < first {
                    return None;
                }
                let y = top + 4.25 * (i - first) as f32;
                if c.contains(i) {
                    let inset = if self.portrait { 0. } else { 12.88 };
                    (inset, y, 57. - inset, 4.25)
                } else {
                    match self.role(i) {
                        14 => (0., tools + extra, 12., 4.),
                        15 => (13., tools + extra, 14., 4.),
                        BACK => (28., tools + extra, 29., 4.),
                        _ => (0., y, 57., 4.25),
                    }
                }
            }
            17..=21 => (0., self.footer() + extra + (i - 17) as f32 * 2.7, 57., 2.7),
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
    fn footer(self) -> f32 {
        if self.tram && !self.saved { 49.25 } else { 45. }
    }
    fn end(self) -> usize {
        6 + roles(self.saved, self.tram, self.roster).len() + self.choices.rows
    }

    fn chip(self, i: usize, col: usize) -> [f64; 4] {
        let [l, t, r, b] = self.rect(i).unwrap();
        let gap = f64::from(self.unit) * 0.65;
        let pitch = (r - l + gap) / self.choices.columns as f64;
        let left = l + pitch * col as f64;
        [left, t + gap * 0.4, left + pitch - gap, b - gap * 0.6]
    }

    pub(super) fn choice_span(self, i: usize, start: usize, end: usize) -> Option<[f64; 4]> {
        if !self.choices.contains(i) || start >= end {
            return None;
        }
        let cells = self.choices.cells();
        let [l, t, _, b] = self.chip(i, start / cells);
        let [_, _, r, _] = self.chip(i, (end - 1) / cells);
        Some([l, t, r, b])
    }

    pub(super) fn hit(self, x: f64, y: f64, lengths: &[u8; MAX_ROWS]) -> Option<(usize, usize)> {
        let inside = |[l, t, r, b]: [f64; 4]| (l..r).contains(&x) && (t..b).contains(&y);
        for (i, &len) in lengths.iter().enumerate().take(self.end()).skip(6) {
            if self.choices.contains(i) {
                let cells = self.choices.cells();
                for col in 0..usize::from(len) / cells {
                    if inside(self.chip(i, col)) {
                        return Some((i, col * cells));
                    }
                }
            } else if inside(self.rect(i)?) {
                return Some((i, 3));
            }
        }
        None
    }

    pub(super) fn bounds(self) -> [f32; 4] {
        [
            self.x,
            self.y,
            self.x + 57. * self.unit,
            self.y + (self.footer() + 13.5 + 4.25 * self.choices.rows as f32) * self.unit,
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
        if self.saved || self.roster {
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
            if self.choices.contains(i) {
                let cells = self.choices.cells();
                let mut rest = s;
                for col in 0..s.chars().count() / cells {
                    let end = rest
                        .char_indices()
                        .nth(cells)
                        .map_or(rest.len(), |(j, _)| j);
                    let (slot, tail) = rest.split_at(end);
                    rest = tail;
                    let chosen = slot.starts_with('[');
                    let label = slot.trim().trim_start_matches('[').trim_end_matches(']');
                    let [a, top, right, bottom] = self.chip(i, col).map(|v| v as f32);
                    let w = right - a;
                    let h = bottom - top;
                    let border = (0.22 * u).max(1.);
                    p.rect([a, top, w, h], INK, if chosen { 1. } else { 0.5 });
                    if !chosen {
                        p.rect(
                            [a + border, top + border, w - 2. * border, h - 2. * border],
                            PAPER,
                            1.,
                        );
                    }
                    let size = (2.12 * u).min((w - 1.6 * u) / Font::chip(1.).width(label).max(1.));
                    let face = Font::chip(size);
                    p.text(
                        label,
                        face,
                        a + (w - face.width(label)) * 0.5,
                        (top + bottom) * 0.5 + 0.36 * size,
                        if chosen { PAPER } else { INK },
                    );
                }
                continue;
            }
            let role = self.role(i);
            match role {
                5 => {
                    let size = (1.75 * u).min((r - x) / Font::display(1.).width(s).max(1.));
                    p.text(s, Font::display(size), x, cy + size * 0.35, INK);
                }
                2..=4 if self.saved || self.roster => {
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
                TRAM => {
                    let h = b - t;
                    p.rect([x, t, r - x, h], if selected { red } else { PAPER }, 0.98);
                    p.rect([x, t, h, h], if selected { INK } else { red }, 1.);
                    let font = Font::display(2.84 * u);
                    p.text(
                        "9",
                        font,
                        x + (h - font.width("9")) / 2.,
                        cy + 1.02 * u,
                        if selected { red } else { INK },
                    );
                    let label = &s[3..];
                    let size = (2.38 * u)
                        .min((r - x - h - 3. * u) / Font::poster(1., 0.07).width(label).max(1.));
                    p.text(
                        label,
                        Font::poster(size, 0.07),
                        x + h + 1.25 * u,
                        cy + 0.36 * size,
                        INK,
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
                    let open = self.choices.first == i + 1;
                    if selected || open {
                        p.rect([x, t + 1., r - x, b - t - 1.], INK, 0.1);
                    }
                    let label = s[3..split].trim();
                    let label_size =
                        (1.87 * u).min(12. * u / Font::poster(1., 0.10).width(label).max(1.));
                    let label_font = Font::poster(label_size, 0.10);
                    p.text(
                        label,
                        label_font,
                        x,
                        cy + 0.36 * label_size,
                        if selected || open { INK } else { quiet },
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
                    let vertical = if open { -u } else { u };
                    for sign in [-1., 1.] {
                        let a = [cx + sign * 0.94 * u, cy - 0.42 * vertical];
                        let d = [cx, cy + 0.52 * vertical];
                        let c = [cx, cy + 0.06 * vertical];
                        let e = [cx + sign * 0.71 * u, cy - 0.65 * vertical];
                        let color = if selected || open { INK } else { quiet };
                        triangle(&mut p, [a, d, c], color);
                        triangle(&mut p, [a, c, e], color);
                    }
                }
                14 | 15 | BACK => {
                    if selected {
                        p.rect([x, t, r - x, b - t], red, 1.);
                    }
                    let text = if role == 15 { value() } else { &s[3..] };
                    let size = (2. * u).min((r - x - 0.6 * u) / Font::chip(1.).width(text).max(1.));
                    p.text(text, Font::chip(size), x + 0.3 * u, cy + 0.35 * size, INK);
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

#[test]
fn roster_does_not_displace_settings_or_the_last_choice_on_native_posters() {
    let mut state = super::State::new();
    for variant in ["fresh", "saved", "roster"] {
        let mut lines = vec![String::new(); 22];
        let saved = variant == "saved";
        let roster = variant == "roster";
        lines[0] = "Ulice Prahy".into();
        if saved {
            lines[2] = "Uložená hra".into();
        }
        if roster {
            lines[2] = "Linka 9   15T    38 zastavení    55 min".into();
        }
        let roles = roles(saved, !roster, roster);
        for (i, &role) in roles.iter().enumerate() {
            lines[6 + i] = match role {
                6 if roster => "   Převzít řízení",
                6 => "   Hrát",
                7 if saved => "   Nová hra",
                TRAM => " - Řídit tramvaj   -   Linka 9",
                14 => "   Zvuk zapnutý",
                BACK => "   Zpět do hlavní nabídky",
                _ => "   Roční období  Léto",
            }
            .to_owned();
        }
        let parent = if roster { 8 } else { 11 };
        for extra in [0, 3] {
            let mut rows = lines.clone();
            rows[parent + 1..20].rotate_right(extra);
            for s in &mut rows[parent + 1..parent + extra + 1] {
                *s = format!("{:<16}{:<16}{:<16}", "[08:05]", "10:30", "13:05");
            }
            rows[20] = "ENTER VYBRAT".into();
            rows[21] = "L ČEŠTINA  /  G GITHUB".into();
            for (w, h) in [(1280, 800), (400, 820), (960, 600)] {
                state.update_start(&rows, w, h, true, [1.; 3]).unwrap();
                let layout = state.layout().unwrap();
                let Some(super::board::Board::Start(m)) = layout.board else {
                    panic!("poster {variant} at {w}x{h} with {extra} choice rows")
                };
                assert_eq!(m.roster, roster);
                assert_eq!(m.tram, !roster);
                if roster {
                    use sop_core::trams::line9::{Departure, Direction};
                    let old = state.vertices().len();
                    state.start_duty(Some(Departure {
                        direction: Direction::ToSpojovaci,
                        minute: 485,
                    }));
                    assert!(state.update_start(&rows, w, h, true, [1.; 3]).unwrap());
                    let count = state.vertices().len();
                    if m.portrait {
                        assert_eq!(count, old);
                    } else {
                        assert!(count > old + 2_000);
                    }
                    assert_eq!(state.layout().unwrap().row_rect(6), layout.row_rect(6));
                    assert!(!state.update_start(&rows, w, h, true, [1.; 3]).unwrap());
                    state.start_duty(None);
                    assert!(state.update_start(&rows, w, h, true, [1.; 3]).unwrap());
                    assert_eq!(state.vertices().len(), old);
                }
                for i in 6..6 + roles.len() + extra {
                    let [l, t, r, b] = layout.row_rect(i).unwrap();
                    assert!(
                        l >= 0. && r <= w as f64 && b <= h as f64,
                        "{variant} {w}x{h} row {i}"
                    );
                    if m.choices.contains(i) {
                        for col in [0, 16, 32] {
                            let [a, _, c, _] = layout.span_rect(i, col, col + 16).unwrap();
                            assert_eq!(
                                layout.cell_at((a + c) * 0.5, (t + b) * 0.5),
                                Some((i, col))
                            );
                        }
                    } else {
                        assert_eq!(
                            layout.cell_at((l + r) * 0.5, (t + b) * 0.5),
                            Some((i, 3)),
                            "{variant} {i}"
                        );
                    }
                }
            }
        }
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

#[test]
fn expanded_chips_keep_the_poster_and_pointer_slots() {
    let mut state = super::State::new();
    for (saved, parent, cols, count) in [
        (false, 7, 1, 3),
        (false, 8, 2, 4),
        (false, 9, 2, 5),
        (false, 10, 3, 7),
        (false, 11, 2, 3),
        (false, 12, 1, 2),
        (false, 13, 3, 7),
        (true, 8, 2, 3),
        (true, 9, 1, 2),
        (true, 10, 3, 7),
    ] {
        let mut rows = vec![String::new(); 22];
        let last = if saved { 12 } else { 15 };
        rows[0] = "Streets of Prague".into();
        rows[6] = "   Start game".into();
        rows[7..last - 1].fill("   Place         Location from link".into());
        if saved {
            rows[2] = "Saved game".into();
            rows[6] = "   Continue".into();
            rows[7] = "   New game".into();
        }
        rows[parent].replace_range(..3, " - ");
        rows[last - 1] = "   Sound on".into();
        rows[last] = "   Language      Čeština".into();
        let cells = 48 / cols;
        let extra = usize::div_ceil(count, cols);
        rows[parent + 1..19].rotate_right(extra);
        for n in 0..count {
            let label = if n == 0 { "[Aktuálně]" } else { " Rain " };
            rows[parent + 1 + n / cols].push_str(&format!("{label:<cells$}"));
        }
        rows[20] = "CLICK AN OPTION - ESC CLOSE".into();
        rows[21] = "L ČEŠTINA  N NEWSLETTER  G GITHUB".into();
        for (w, h) in [
            (360, 640),
            (800, 450),
            (960, 640),
            (1280, 800),
            (1920, 1080),
        ] {
            state.update_start(&rows, w, h, false, [1.; 3]).unwrap();
            let layout = state.layout().unwrap();
            let Some(super::board::Board::Start(menu)) = layout.board else {
                panic!("grid fallback at {w}x{h}")
            };
            assert!(menu.bounds()[3] <= h as f32);
            for n in 0..count {
                let row = parent + 1 + n / cols;
                let start = n % cols * cells;
                let [l, t, r, b] = layout.span_rect(row, start, start + cells).unwrap();
                assert_eq!(
                    layout.cell_at((l + r) / 2., (t + b) / 2.),
                    Some((row, start))
                );
                assert_eq!(layout.cell_at(r + 0.1, (t + b) / 2.), None);
            }
            for row in [6, parent, last - 1 + extra, last + extra] {
                let [l, t, r, b] = layout.row_rect(row).unwrap();
                assert_eq!(layout.cell_at((l + r) / 2., (t + b) / 2.), Some((row, 3)));
            }
            let [l, t, r, b] = layout.span_rect(21, 11, 12).unwrap();
            assert_eq!(layout.cell_at((l + r) / 2., (t + b) / 2.), Some((21, 11)));
        }
    }
}
