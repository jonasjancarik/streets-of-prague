//! The pages of the title poster: home, free roam and missions. Rows keep the
//! semantic indices of sop_app::start, including the keyboard and controller
//! shortcuts at the bottom. This file only decides where they stand.
//!
//! Plates come in from the left edge of the window and end along the dark
//! wedge. The focused one turns to paper with the red offset of the wordmark.
use super::{
    MAX_COLUMNS, MAX_ROWS, Vertex,
    board::{INK, PAPER, Painter, triangle},
    slant::{self, Card, Ends},
    typeface::Font,
};

const RED: [f32; 3] = [0.57758, 0.01764, 0.01229];
const QUIET: [f32; 3] = [0.42, 0.375, 0.32];
const FIRST: usize = 6;
/// Height of one line of settings, in units.
const LINE: f32 = 4.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Page {
    Home,
    Roam,
    Missions,
}
/// One item of a page, in the order of its rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    /// Continue, with the saved place on it.
    Continue,
    Mode,
    /// The button that begins the game.
    Go,
    /// Its three cards stand on the open half of the poster.
    Camera,
    /// A setting whose choices open in so many columns.
    Setting(usize),
    /// Small buttons side by side, by number.
    Tool(usize),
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

#[derive(Clone, Copy, Debug)]
pub struct Menu {
    page: Page,
    saved: bool,
    missions: bool,
    x: f32,
    y: f32,
    unit: f32,
    button: f32,
    extent: [u32; 2],
    /// The camera row's own line, then the choices someone opened.
    camera: Choices,
    choices: Choices,
    chosen: usize,
}

fn roles(page: Page, saved: bool, missions: bool) -> &'static [Role] {
    use Role::*;
    match (page, saved, missions) {
        (Page::Home, true, true) => &[Continue, Mode, Mode, Setting(3), Tool(0), Tool(1), Tool(2)],
        (Page::Home, true, false) => &[Continue, Mode, Setting(3), Tool(0), Tool(1), Tool(2)],
        (Page::Home, false, true) => &[Mode, Mode, Setting(3), Tool(0), Tool(1), Tool(2)],
        (Page::Home, false, false) => &[Mode, Setting(3), Tool(0), Tool(1), Tool(2)],
        // Camera, Place, Time, Season, Weather, Character.
        (Page::Roam, ..) => &[Go, Camera, Setting(1), Setting(2), Setting(2), Setting(3), Setting(1), Tool(0)],
        // Direction, Departure, Season, Weather.
        (Page::Missions, ..) => &[Go, Setting(2), Setting(3), Setting(2), Setting(3), Tool(0)],
    }
}
/// The label column of a row and what stands behind it.
fn split(s: &str) -> (&str, &str) {
    let at = s.char_indices().nth(17).map_or(s.len(), |(i, _)| i);
    let (a, b) = s.split_at(at);
    (a.get(3..).unwrap_or("").trim(), b.trim())
}

impl Menu {
    pub(super) fn fit(lines: &[impl AsRef<str>], w: u32, h: u32) -> Option<Self> {
        if lines.len() != 22 || lines[0].as_ref().is_empty() {
            return None;
        }
        let line = |i: usize| lines[i].as_ref();
        let page = match line(1) {
            "How do you want to play?" | "Jak chcete hrát?" => Page::Home,
            "Free roam" | "Volná hra" => Page::Roam,
            "Missions" | "Mise" => Page::Missions,
            _ => return None,
        };
        let home = page == Page::Home;
        let saved = home && matches!(line(FIRST).get(3..), Some("Continue" | "Pokračovat"));
        let missions = home && matches!(split(line(FIRST + 1 + usize::from(saved))).0, "Missions" | "Mise");
        let mut camera = Choices::default();
        let mut choices = Choices::default();
        let mut chosen = 1;
        let mut row = FIRST;
        for &role in roles(page, saved, missions) {
            let s = line(row);
            if !(s.starts_with(" - ") || s.starts_with("   ")) || s.trim().is_empty() {
                return None;
            }
            row += 1;
            let columns = match role {
                Role::Camera => 3,
                Role::Setting(columns) => columns,
                _ => continue,
            };
            let mut block = Choices { first: row, rows: 0, columns };
            while row < 19 {
                let s = line(row);
                if s.is_empty() || s.starts_with("   ") || s.starts_with(" - ") {
                    break;
                }
                let len = s.chars().count();
                if !(s.starts_with('[') || s.starts_with(' ')) || len > 48 || len % block.cells() != 0 || block.rows == 3 {
                    return None;
                }
                block.rows += 1;
                row += 1;
            }
            if role == Role::Camera {
                if block.rows != 1 {
                    return None;
                }
                let at = line(block.first).find('[')?;
                chosen = line(block.first)[..at].chars().count() / 16;
                camera = block;
            } else if block.rows > 0 {
                if choices.rows > 0 {
                    return None;
                }
                choices = block;
            }
        }
        if lines[row..row.max(17)].iter().any(|l| !l.as_ref().is_empty()) {
            return None;
        }
        let (x, top, em) = super::start::metrics(w, h);
        let upright = slant::wedge(w as f32, h as f32).is_none();
        let y = if upright { 0.08 * h as f32 + 0.31 * w as f32 } else { top + 2. * em };
        let unit = if upright { 0.9 * w as f32 / 57. } else { em / 13. };
        let mut menu = Self {
            page, saved, missions, x, y, unit, button: 0., extent: [w, h], camera, choices, chosen,
        };
        // Keep the plates in place when choices open, and shrink the page
        // only if a short window needs it.
        menu.unit = unit.min((h as f32 - y - 6.) / (FOOTER + 13.5 + menu.extra()));
        if menu.unit < 3.6 {
            return None;
        }
        let label = line(FIRST).get(3..)?;
        menu.button = Font::poster(3.4, 0.06).width(label) + 9.4;
        (home || menu.button <= 57.).then_some(menu)
    }

    /// Where the timetable may begin.
    pub(super) fn timetable_edge(self) -> Option<f32> {
        (self.page == Page::Missions && self.edge(0.).is_some()).then_some(self.x + 57. * self.unit)
    }
    /// A different page comes in with its own entrance.
    pub(super) fn page(self) -> Page {
        self.page
    }
    fn cards(self) -> Option<[Card; 3]> {
        (self.page == Page::Roam).then(|| slant::camera_cards(self.extent, self.chosen)).flatten()
    }
    fn edge(self, y: f32) -> Option<f32> {
        let [w, h] = self.extent.map(|n| n as f32);
        slant::wedge(w, h).map(|(edge, fall)| (edge - fall * y / h) * w)
    }
    fn lean(self) -> f32 {
        let [w, h] = self.extent.map(|n| n as f32);
        slant::wedge(w, h).map_or(0.05, |(_, fall)| fall * w / h)
    }
    /// Rows end a little before the wedge does.
    fn right(self, y: f32) -> f32 {
        self.edge(y).map_or(self.x + 57. * self.unit, |edge| edge - 2.8 * self.unit)
    }
    /// Lines that only some windows or pages have.
    fn extra(self) -> f32 {
        let inline = self.page == Page::Roam && self.cards().is_none();
        LINE * (self.choices.rows + usize::from(inline)) as f32
    }
    fn end(self) -> usize {
        FIRST + roles(self.page, self.saved, self.missions).len() + self.camera.rows + self.choices.rows
    }
    fn role(self, row: usize) -> Option<Role> {
        let mut i = row.checked_sub(FIRST)?;
        for block in [self.camera, self.choices] {
            if block.contains(row) {
                return None;
            }
            if block.rows > 0 && row >= block.first {
                i -= block.rows;
            }
        }
        roles(self.page, self.saved, self.missions).get(i).copied()
    }

    /// Top and height in units.
    fn slot(self, i: usize) -> Option<(f32, f32)> {
        let extra = self.extra();
        let tools = TOOLS + extra;
        if !(FIRST..self.end()).contains(&i) {
            return Some(match i {
                1 => (0., if self.page == Page::Home { 2.6 } else { 4.4 }),
                2 if self.saved => (4., 0.1),
                3 if self.saved => (9.5, 3.),
                4 if self.saved => (9.5, 3.),
                2 if self.page == Page::Missions => (5.6, 2.4),
                3 if self.page == Page::Missions => (8., 3.9),
                4 if self.page == Page::Missions => (12.1, 2.5),
                2..=4 => (28.4 + 1.9 * (i - 3) as f32, 1.9),
                5 => (tools + 4.2, 2.),
                17..=21 => (FOOTER + extra + (i - 17) as f32 * 2.7, 2.7),
                _ => return None,
            });
        }
        // Rows of settings, with the lines of their choices between them.
        let line = |first: usize, top: f32| {
            let hidden = usize::from(self.cards().is_some() && i > self.camera.first);
            (top + LINE * (i - first - hidden) as f32, LINE)
        };
        let setting = match self.page {
            Page::Home => line(FIRST + 1 + usize::from(self.saved) + usize::from(self.missions), 35.),
            Page::Roam => line(FIRST + 1, 13.),
            Page::Missions => line(FIRST + 1, 23.),
        };
        Some(match self.role(i) {
            None | Some(Role::Camera | Role::Setting(_)) => setting,
            Some(Role::Tool(_)) => (tools, 4.),
            Some(Role::Continue) => (3.8, 9.6),
            Some(Role::Go) => if self.page == Page::Missions { (16.1, 5.5) } else { (5.2, 6.) },
            Some(Role::Mode) => {
                let n = i - FIRST - usize::from(self.saved);
                if self.saved { (14.9 + 9.8 * n as f32, 8.8) } else { (3.8 + 12.4 * n as f32, 11.) }
            }
        })
    }

    pub(super) fn rect(self, i: usize) -> Option<[f64; 4]> {
        let u = self.unit;
        if self.camera.contains(i) && let Some(cards) = self.cards() {
            let [first, _, last] = cards.map(|c| c.rect);
            return Some([first[0], last[1].max(first[1]), last[2], last[3].min(first[3])].map(f64::from));
        }
        let (top, height) = self.slot(i)?;
        let (t, b) = (self.y + top * u, self.y + (top + height) * u);
        let end = self.right((t + b) * 0.5);
        // Plates reach the left edge of the window. Text starts at the margin.
        let (l, r) = match self.role(i) {
            Some(Role::Tool(n)) => {
                let (from, to) = [(0., 15.), (15., 29.), (29., 46.)][n];
                (if n == 0 { 0. } else { self.x + from * u }, (self.x + to * u).min(end))
            }
            Some(Role::Go) => (0., (self.x + self.button * u).min(end)),
            Some(_) => (0., end),
            None if self.camera.contains(i) || self.choices.contains(i) => {
                (if self.edge(0.).is_some() { self.x + 12.88 * u } else { self.x }, end)
            }
            None if i == 4 && self.saved => (self.x + 28. * u, end - 2. * u),
            None if i == 3 && self.saved => (self.x, self.x + 27. * u),
            None if matches!(i, 2..=4) && self.page == Page::Missions => (self.x, end - 2. * u),
            None => (self.x, end.max(self.x + 40. * u)),
        };
        Some([l, t, r, b].map(f64::from))
    }

    fn block(self, i: usize) -> Option<Choices> {
        [self.camera, self.choices].into_iter().find(|c| c.contains(i))
    }
    fn chip(self, i: usize, col: usize) -> Option<[f64; 4]> {
        let block = self.block(i)?;
        if self.camera.contains(i) && let Some(cards) = self.cards() {
            return Some(cards.get(col)?.rect.map(f64::from));
        }
        let [l, t, r, b] = self.rect(i)?;
        let gap = f64::from(self.unit) * 0.65;
        let pitch = (r - l + gap) / block.columns as f64;
        let left = l + pitch * col as f64;
        Some([left, t + gap * 0.4, left + pitch - gap, b - gap * 0.6])
    }

    pub(super) fn choice_span(self, i: usize, start: usize, end: usize) -> Option<[f64; 4]> {
        let block = self.block(i)?;
        if start >= end {
            return None;
        }
        let cells = block.cells();
        let [l, t, _, b] = self.chip(i, start / cells)?;
        let [_, _, r, _] = self.chip(i, (end - 1) / cells)?;
        Some([l, t, r, b])
    }

    pub(super) fn hit(self, x: f64, y: f64, lengths: &[u8; MAX_ROWS]) -> Option<(usize, usize)> {
        let inside = |[l, t, r, b]: [f64; 4]| (l..r).contains(&x) && (t..b).contains(&y);
        if let Some(cards) = self.cards()
            && let Some(col) = cards.iter().position(|c| c.contains(x, y)) {
            return Some((self.camera.first, col * 16));
        }
        for (i, &len) in lengths.iter().enumerate().take(self.end()).skip(FIRST) {
            if let Some(block) = self.block(i) {
                if self.camera.contains(i) && self.cards().is_some() {
                    continue;
                }
                for col in 0..usize::from(len) / block.cells() {
                    if self.chip(i, col).is_some_and(inside) {
                        return Some((i, col * block.cells()));
                    }
                }
            } else if self.rect(i).is_some_and(inside) {
                return Some((i, 3));
            }
        }
        None
    }

    pub(super) fn bounds(self) -> [f32; 4] {
        [0., self.y, self.x + 57. * self.unit, self.y + (FOOTER + 13.5 + self.extra()) * self.unit]
    }

    /// `entrance` runs from 0 to 1 while the page comes in.
    pub(super) fn paint(
        self,
        out: &mut Vec<Vertex>,
        extent: (u32, u32),
        lines: &[impl AsRef<str>],
        advances: &mut [[u8; MAX_COLUMNS]; MAX_ROWS],
        entrance: f32,
    ) {
        out.clear();
        advances.fill([0; MAX_COLUMNS]);
        let mut p = Painter { out, extent };
        let mut order = 0.;
        if self.page == Page::Missions {
            self.mission(&mut p);
            self.slide(&mut p, 0, order, entrance);
        }
        for (i, line) in lines.iter().enumerate() {
            let s = line.as_ref();
            if s.is_empty() || i == 0 {
                continue;
            }
            let Some(rect) = self.rect(i) else { continue };
            let before = p.out.len();
            let rect = rect.map(|a| a as f32);
            if self.camera.contains(i) && let Some(cards) = self.cards() {
                let focused = lines[self.camera.first - 1].as_ref().starts_with(" - ");
                self.camera_cards(&mut p, cards, s, focused);
                self.slide(&mut p, before, -3. - order, entrance);
                continue;
            }
            if let Some(block) = self.block(i) {
                self.chips(&mut p, i, block, s);
            } else if let Some(role) = self.role(i) {
                self.item(&mut p, i, role, rect, s, lines);
            } else {
                self.label(&mut p, i, rect, s, &mut advances[i]);
            }
            order += if i >= 17 { 0. } else { 0.8 };
            self.slide(&mut p, before, order, entrance);
        }
    }
    /// Move what was painted since `from` towards its place. The left half
    /// comes from the left and a negative order from the right.
    fn slide(self, p: &mut Painter<'_>, from: usize, order: f32, entrance: f32) {
        if entrance >= 1. {
            return;
        }
        let t = slant::settle(entrance * 1.9 - 0.11 * order.abs().min(8.));
        let offset = (1. - t) * if order < 0. { 1.1 } else { -1.1 };
        for v in &mut p.out[from..] {
            v.position[0] += offset;
        }
    }

    // The slip of paper the duty is written on.
    fn mission(self, p: &mut Painter<'_>) {
        let u = self.unit;
        let (t, b) = (self.y + 5.2 * u, self.y + 15.2 * u);
        let r = self.right((t + b) * 0.5);
        slant::plate(p, [0., t, r, b], self.lean(), Ends::Right, INK, 0.09);
        slant::plate(p, [r - 0.7 * u, t, r, b], self.lean(), Ends::Both, RED, 1.);
    }
    fn label(self, p: &mut Painter<'_>, i: usize, [x, t, r, b]: [f32; 4], s: &str, advances: &mut [u8; MAX_COLUMNS]) {
        let u = self.unit;
        let cy = (t + b) * 0.5;
        let mut line = |target: f32, spacing: f32, ink: [f32; 3]| {
            let size = (target * u).min((r - x) / Font::poster(1., spacing).width(s).max(1.));
            p.text(s, Font::poster(size, spacing), x, cy + size * 0.36, ink);
        };
        match i {
            1 if self.page == Page::Home => line(1.95, 0.09, QUIET),
            1 => line(3.7, 0.06, INK),
            // Written on the Continue plate.
            2..=4 if self.saved => {}
            2 => line(1.9, 0.07, QUIET),
            3 => line(if self.page == Page::Missions { 3.5 } else { 1.9 }, 0.05, INK),
            4 => line(1.9, 0.06, if self.page == Page::Missions { [0.57, 0.52, 0.46] } else { INK }),
            5 => line(1.75, 0.04, INK),
            _ => {
                let size = (1.95 * u).min((r - x) / Font::display(1.).width(s).max(1.));
                let face = Font::display(size);
                p.text(s, face, x, cy + 0.35 * size, if i == 18 { INK } else { [0.57, 0.52, 0.46] });
                let mut pen = 0_f32;
                for (j, ch) in s.chars().enumerate() {
                    let next = pen + face.advance(ch);
                    advances[j] = (next.round() - pen.round()).max(1.) as u8;
                    pen = next;
                }
            }
        }
    }
    /// The plate behind an item. Paper with a red offset has the focus.
    fn plate(self, p: &mut Painter<'_>, [l, t, r, b]: [f32; 4], focused: bool, rest: Option<([f32; 3], f32)>) {
        let ends = if l > 0. { Ends::Both } else { Ends::Right };
        let lean = self.lean();
        if focused {
            let offset = (0.6 * self.unit).round();
            slant::plate(p, [l + offset, t + offset, r + offset, b + offset], lean, ends, RED, 1.);
            slant::plate(p, [l, t, r, b], lean, ends, INK, 1.);
        } else if let Some((color, alpha)) = rest {
            slant::plate(p, [l, t, r, b], lean, ends, color, alpha);
        }
    }

    fn item(self, p: &mut Painter<'_>, i: usize, role: Role, rect: [f32; 4], s: &str, lines: &[impl AsRef<str>]) {
        let u = self.unit;
        let [_, t, r, b] = rect;
        let cy = (t + b) * 0.5;
        let focused = s.starts_with(" - ");
        let ink = if focused { PAPER } else { INK };
        let soft = if focused { [0.13, 0.10, 0.08] } else { [0.60, 0.545, 0.47] };
        let fitted = |text: &str, size: f32, spacing: f32, room: f32| {
            Font::poster(size.min(room / Font::poster(1., spacing).width(text).max(0.01)), spacing)
        };
        let arrow = |p: &mut Painter<'_>, x: f32, size: f32, color: [f32; 3]| {
            triangle(p, [[x, cy - size], [x + 1.7 * size, cy], [x, cy + size]], color);
        };
        match role {
            Role::Continue | Role::Mode => {
                let first = i == FIRST;
                self.plate(p, rect, focused, Some(if first { (RED, 1.) } else { (INK, 0.11) }));
                let (title, below) = split(s);
                // Continue has no column of its own. Its two lines come from
                // the card of the saved game.
                let (title, below, right) = if role == Role::Continue {
                    (&s[3..], lines[3].as_ref(), lines[4].as_ref())
                } else {
                    (title, below, "")
                };
                let size = (b - t) / u * if first { 0.40 } else { 0.42 };
                // Both lines together stand in the middle of the plate.
                let top = t + (b - t - (0.7 * size + 3.2) * u) * 0.5;
                let base = top + (0.7 * size + 3.2) * u;
                let room = r - self.x - 6. * u;
                let face = fitted(title, size * u, 0.05, room);
                p.text(title, face, self.x, top + 0.7 * size * u, ink);
                let small = fitted(below, 2.1 * u, 0.05, room * if right.is_empty() { 1. } else { 0.5 });
                let soft = if first && !focused { INK } else { soft };
                let end = p.text(below, small, self.x, base, if right.is_empty() { soft } else { ink });
                if !right.is_empty() {
                    let from = end + 1.6 * u;
                    p.text(right, fitted(right, 1.8 * u, 0.04, r - 3. * u - from), from, base, soft);
                }
                arrow(p, r - 4.6 * u, 1.15 * u, if focused { RED } else { ink });
            }
            Role::Go => {
                self.plate(p, rect, focused, Some((RED, 1.)));
                arrow(p, self.x, 1.18 * u, if focused { RED } else { INK });
                p.text(&s[3..], Font::poster(3.4 * u, 0.06), self.x + 3.6 * u, cy + 1.2 * u, ink);
            }
            Role::Camera | Role::Setting(_) => {
                let open = self.choices.first == i + 1 && self.choices.rows > 0;
                slant::plate(p, [self.x, t, r, t + 1.], 0., Ends::Right, INK, 0.12);
                let [l, t, r, b] = rect;
                self.plate(p, [l, t + 0.2 * u, r, b - 0.2 * u], focused, open.then_some((INK, 0.1)));
                let (label, value) = split(s);
                let quiet = if focused { soft } else if open { INK } else { QUIET };
                p.text(label, fitted(label, 1.87 * u, 0.10, 12. * u), self.x, cy + 0.67 * u, quiet);
                let from = self.x + 12.88 * u;
                p.text(value, fitted(value, 2.53 * u, 0.07, r - from - 4.5 * u), from, cy + 0.93 * u, ink);
                let cx = r - 3.2 * u;
                let mark = if focused { RED } else { quiet };
                if role == Role::Camera {
                    // Left and right turn through the cards.
                    let (a, c) = (0.62 * u, 0.55 * u);
                    triangle(p, [[cx - c, cy - a], [cx - c - 1.7 * a, cy], [cx - c, cy + a]], mark);
                    triangle(p, [[cx + c, cy - a], [cx + c + 1.7 * a, cy], [cx + c, cy + a]], mark);
                } else {
                    let vertical = if open { -u } else { u };
                    for sign in [-1., 1.] {
                        let a = [cx + sign * 0.94 * u, cy - 0.42 * vertical];
                        let d = [cx, cy + 0.52 * vertical];
                        let c = [cx, cy + 0.06 * vertical];
                        let e = [cx + sign * 0.71 * u, cy - 0.65 * vertical];
                        triangle(p, [a, d, c], mark);
                        triangle(p, [a, c, e], mark);
                    }
                }
            }
            Role::Tool(n) => {
                let [l, t, r, b] = rect;
                self.plate(p, [l, t + 0.4 * u, r - 0.8 * u, b - 0.2 * u], focused, None);
                let text = if self.page == Page::Home && n == 1 { split(s).1 } else { s[3..].trim() };
                let from = if n == 0 { self.x } else { l + 1.3 * u };
                let mut start = from;
                if self.page != Page::Home {
                    let size = 0.7 * u;
                    triangle(p, [[from + 1.4 * size, cy - size], [from, cy], [from + 1.4 * size, cy + size]],
                        if focused { RED } else { INK });
                    start += 2. * u;
                }
                let size = (2. * u).min((r - start - 1.6 * u) / Font::chip(1.).width(text).max(1.));
                p.text(text, Font::chip(size), start, cy + 0.1 * u + 0.35 * size, ink);
            }
        }
    }
    fn chips(self, p: &mut Painter<'_>, i: usize, block: Choices, s: &str) {
        let u = self.unit;
        for (col, (label, chosen)) in slots(s, block.cells()).enumerate() {
            let Some(rect) = self.chip(i, col) else { return };
            let [l, t, r, b] = rect.map(|v| v as f32);
            // Neighbours stand on one line, so every end leans the same way.
            let lean = self.lean();
            let border = (0.2 * u).max(1.);
            slant::plate(p, [l, t, r, b], lean, Ends::Both, INK, if chosen { 1. } else { 0.45 });
            if !chosen {
                slant::plate(p, [l + border, t + border, r - border, b - border], lean, Ends::Both, PAPER, 1.);
            }
            let size = (2.12 * u).min((r - l - 1.6 * u) / Font::chip(1.).width(label).max(1.));
            let face = Font::chip(size);
            p.text(label, face, (l + r - face.width(label)) * 0.5, (t + b) * 0.5 + 0.36 * size,
                if chosen { PAPER } else { INK });
        }
    }
    /// Frames and names. The pictures under them belong to the poster.
    fn camera_cards(self, p: &mut Painter<'_>, cards: [Card; 3], s: &str, focused: bool) {
        let u = self.unit;
        for (card, (label, chosen)) in cards.into_iter().zip(slots(s, 16)) {
            let [_, t, _, b] = card.rect;
            let line = if chosen { (0.42 * u).round().max(2.) } else { 1. };
            let mut strip = |rect: [f32; 4], color: [f32; 3], alpha: f32| {
                slant::plate(p, rect, card.lean, Ends::Both, color, alpha);
            };
            if chosen {
                // The red offset of the wordmark shows at the right and below.
                let o = (0.75 * u).round();
                let [_, _, r, _] = card.band(t + o, b + o);
                strip([r, t + o, r + o, b + o], RED, 1.);
                let [l, _, r, _] = card.band(b, b + o);
                strip([l + o, b, r + o, b + o], RED, 1.);
            }
            let alpha = if chosen { 1. } else { 0.4 };
            let [l, _, r, _] = card.rect;
            strip([l, t, l + line, b], INK, alpha);
            strip([r - line, t, r, b], INK, alpha);
            strip(card.band(t, t + line), INK, alpha);
            let name = card.band(b - 5.6 * u, b);
            strip(name, if chosen { INK } else { PAPER }, if chosen { 1. } else { 0.82 });
            if !chosen {
                strip(card.band(b - line, b), INK, alpha);
            }
            let [l, t, r, b] = name;
            let wide = Font::poster(1., 0.05).width(label).max(0.01);
            let size = (2.75 * u).min((r - l - 2.2 * u) / wide);
            let face = Font::poster(size, 0.05);
            p.text(label, face, (l + r - face.width(label)) * 0.5, (t + b) * 0.5 + 0.36 * size,
                match (chosen, focused) { (true, true) => RED, (true, false) => PAPER, _ => INK });
        }
    }
}
/// The labels of one line of buttons, and which one is chosen.
fn slots(s: &str, cells: usize) -> impl Iterator<Item = (&str, bool)> {
    let mut rest = s;
    (0..s.chars().count() / cells).map(move |_| {
        let end = rest.char_indices().nth(cells).map_or(rest.len(), |(j, _)| j);
        let (slot, tail) = rest.split_at(end);
        rest = tail;
        (slot.trim().trim_start_matches('[').trim_end_matches(']'), slot.starts_with('['))
    })
}
/// The small buttons and the shortcuts below them, in units.
const TOOLS: f32 = 40.2;
const FOOTER: f32 = 47.;

#[cfg(test)]
#[path = "hud_poster_menu_tests.rs"]
mod tests;
