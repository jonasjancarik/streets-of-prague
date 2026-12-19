//! Source #taxi. The host keeps the original row/column identities for
//! speech, number keys and press/release witnesses. Reflow only the picture.
use super::{
    DepartureBadges, Vertex,
    board::{INK, PAPER, Painter},
    departures::ACCENT,
    typeface::Font,
};

#[derive(Clone, Copy, Debug)]
pub struct Panel {
    header: u8,
    close: u8,
    half: u8,
    count: u8,
    close_x: f32,
    close_end: f32,
    top: f32,
    split: bool,
    heights: [u8; 3],
}

impl Panel {
    pub(super) fn bottom(self) -> f32 {
        self.top
            + if self.half == 0 {
                self.heights.into_iter().map(f32::from).sum::<f32>()
            } else {
                24. * f32::from(if self.split { self.half } else { self.count })
            }
    }
    fn button(self, i: usize) -> [f64; 4] {
        // Short screens retain number order down the first column, then
        // down the second. Use these same edges for text, outlines and hits.
        let (left, right, i) = if self.split {
            let half = usize::from(self.half);
            let left = 46. + 174. * (i / half) as f64;
            (left, left + 166., i % half)
        } else {
            (46., 314., i)
        };
        let (y, h) = if self.half == 0 {
            (
                self.heights[..i].iter().copied().map(f64::from).sum(),
                f64::from(self.heights[i]),
            )
        } else {
            (24. * i as f64, 24.)
        };
        let y = f64::from(self.top) + y;
        [left, y, right, y + h]
    }
    pub(super) fn rect(self, row: usize) -> Option<[f64; 4]> {
        // An empty ride has no actions. Like the firm menu it has half == 0.
        if self.count == 0 { return None; }
        let i = row.checked_sub(usize::from(self.header))?;
        match (self.half, i) {
            (0, 0) => Some([
                f64::from(self.close_x),
                80.,
                f64::from(self.close_end),
                104.,
            ]),
            (0, 1..=3) => Some(self.button(i - 1)),
            (1.., 2..) if i - 2 < usize::from(self.half) => Some(self.button(i - 2)),
            _ => None,
        }
    }
    // Pointer shortcuts retain the host's two-column identities. Their
    // rectangles follow the same single visual list as hit testing.
    pub(super) fn span(self, row: usize, start: usize, end: usize) -> Option<[f64; 4]> {
        let span = start..end;
        let half = usize::from(self.half);
        if half == 0 {
            let col = if row == usize::from(self.header) { usize::from(self.close) } else { 0 };
            return self.rect(row).filter(|_| span.contains(&col));
        }
        let line = row.checked_sub(usize::from(self.header) + 2)?;
        if line >= half { return None; }
        let i = if span.contains(&0) { line } else if span.contains(&25) {
            line + half
        } else { return None; };
        (i < usize::from(self.count)).then(|| self.button(i))
    }

    pub(super) fn hit(self, x: f64, y: f64) -> Option<(usize, usize)> {
        let row = usize::from(self.header);
        if self.half == 0
            && (f64::from(self.close_x)..f64::from(self.close_end)).contains(&x)
            && (80. ..104.).contains(&y)
        {
            return Some((row, usize::from(self.close)));
        }
        let i = (0..usize::from(self.count)).find(|&i| {
            let [l, t, r, b] = self.button(i);
            (l..r).contains(&x) && (t..b).contains(&y)
        })?;
        let half = usize::from(self.half);
        Some(if half == 0 {
            (row + 1 + i, 0)
        } else {
            (row + 2 + i % half, 25 * (i / half))
        })
    }
}

// One button at a time. Never format the live fare into a heap allocation.
#[derive(Clone, Copy, Default)]
struct Label<'a> {
    parts: [&'a str; 8],
    number: Option<char>,
    cursor: bool,
    destination: bool,
}
impl Label<'_> {
    fn draw(&self, mut painter: Option<&mut Painter<'_>>, [l, y, r, _]: [f32; 4]) -> u8 {
        let font = Font::body(13., false);
        let ink = if self.destination { PAPER } else { INK };
        let mut x = l + 6.;
        let mut line = 0_u8;
        if let Some(key) = self.number {
            if let Some(p) = painter.as_deref_mut() {
                font.draw(
                    p.out,
                    p.extent,
                    key,
                    [x, y + 17.],
                    if self.destination {
                        PAPER
                    } else {
                        [0.32, 0.29, 0.25]
                    },
                );
            }
            x += font.advance(key) + font.advance(' ');
        }
        let mut words = self
            .parts
            .iter()
            .flat_map(|s| s.split_whitespace())
            .peekable();
        while let Some(word) = words.next() {
            if word.starts_with(['/', ':']) {
                x -= font.advance(' ');
            }
            // Keep the rate and its unit on the same line.
            let suffix = words
                .peek()
                .filter(|s| s.starts_with(['/', ':']))
                .map_or(0., |s| font.width(s));
            if x + font.width(word) + suffix > r - 6. && x > l + 6. {
                line += 1;
                x = l + 6.;
            }
            if let Some(p) = painter.as_deref_mut() {
                p.text(word, font, x, y + 17. + 18. * f32::from(line), ink);
            }
            x += font.width(word) + font.advance(' ');
        }
        24 + 18 * line
    }
}

// taxi.ts shows a device-specific prompt until a destination is set.
// Empty maps supply their own localized explanation instead of a command.
fn ride_hint<'a>(goal: &str, controls: &'a str, empty: bool, cs: bool) -> &'a str {
    if empty { return controls; }
    if !matches!(goal, "Where to?" | "Kam pojedeme?") { return ""; }
    match (controls, cs) {
        ("D-PAD  A", true) => "Vyber místo · D-PAD  A",
        ("D-PAD  A", false) => "Pick a place · D-PAD  A",
        ("Klepni na cíl", _) => "Vyber místo",
        ("Tap a destination", _) => "Pick a place",
        ("1-0 UP/DOWN SPACE" | "UP/DOWN  SPACE", true) => "Stiskni číslo",
        ("1-0 UP/DOWN SPACE" | "UP/DOWN  SPACE", false) => "Press a number",
        _ => controls,
    }
}

#[derive(Clone, Copy, Default)]
struct RideLine<'a> {
    label: &'a str,
    detail: &'a str,
    x: f32,
    extra: f32,
}

impl<'a> RideLine<'a> {
    fn new(label: &'a str, detail: &'a str) -> Self {
        let x = 34. + Font::body(13., true).width(label) + 8.;
        let wraps = !detail.is_empty() && x + Font::body(13., false).width(detail) > 314.;
        Self {
            label, detail,
            x: if wraps { 34. } else { x },
            extra: if wraps { 20. } else { 0. },
        }
    }

    fn draw(self, p: &mut Painter<'_>, baseline: f32) {
        p.text(self.label, Font::body(13., true), 34., baseline, INK);
        p.text(self.detail, Font::body(13., false), self.x, baseline + self.extra, INK);
    }
}

pub(super) fn paint(
    out: &mut Vec<Vertex>,
    extent: (u32, u32),
    lines: &[impl AsRef<str>],
    data: DepartureBadges,
) -> Option<Panel> {
    let [day, hour, minute] = data.time?;
    // The 312px card starts at x=16 and its shadow ends at x=332.
    if extent.0 < 332 || lines.len() < 2 {
        return None;
    }
    let header = usize::from(!lines[0].as_ref().starts_with("TAXI   "));
    let title = if header == 1 { lines[0].as_ref() } else { "" };
    let text = lines[header].as_ref().strip_prefix("TAXI   ")?;
    let (money, tail) = text.split_once("   ")?;
    let riding = tail.contains(" KM/H   ");
    let cs = tail.ends_with("Zavřít") || tail.contains("Taxametr");
    let face = Font::display(18.);
    let days = if cs {
        ["Po", "Út", "St", "Čt", "Pá", "So", "Ne"]
    } else {
        ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
    };
    let label = days[usize::from(day)];
    let clock = [
        b' ', b'0' + hour / 10, b'0' + hour % 10,
        b':', b'0' + minute / 10, b'0' + minute % 10,
    ].map(char::from);
    let clock_x = 314. - face.width(label)
        - clock.iter().map(|&c| face.advance(c)).sum::<f32>();
    // Keep an eight-pixel gap. A long street can use the whole first line
    // when the clock fits beside the wallet on the second.
    let room = clock_x - 34. - 8.;
    let shift_clock = Font::display(18.).width(title) > room && face.width(money) <= room;
    let title_room = if shift_clock { 280. } else { room };
    let display = (16..=22).rev()
        .map(|px| Font::display(px as f32))
        .find(|font| font.width(title) <= title_room)?;
    let body = Font::body(13., true);
    let mut panel = Panel {
        header: header as u8,
        close: 0,
        half: 0,
        count: 0,
        close_x: 0.,
        close_end: 0.,
        top: 110.,
        split: false,
        heights: [0; 3],
    };
    let mut items = [Label::default(); 10];
    let subtitle;
    let mut status = [RideLine::default(); 2];
    if riding {
        let half = lines.len().checked_sub(header + 2)?;
        if half > 5 {
            return None;
        }
        panel.half = half as u8;
        let (firm, details) = tail.split_once("   ")?;
        let (_, fare) = details.split_once(" KM/H   ")?;
        let (meter, leave) = fare.split_once("   ").unwrap_or((fare, ""));
        let instruction = lines[header + 1].as_ref();
        let mut parts = instruction.split("   ");
        let goal = parts.next()?;
        let controls = parts.next()?;
        status = [
            RideLine::new(meter, parts.next().unwrap_or("")),
            RideLine::new(goal, ride_hint(goal, controls, half == 0, cs)),
        ];
        subtitle = [
            firm,
            if cs { ": kam pojedeme?" } else { ": where to?" },
            leave,
        ];
        panel.top = 152. + status[0].extra + status[1].extra;
        for (i, item) in items[..2 * half].iter_mut().enumerate() {
            let row = header + 2 + i % half;
            let col = i / half * 25;
            let line = lines[row].as_ref();
            let start = line.char_indices().nth(col).map(|p| p.0);
            let Some(start) = start else { break };
            let part = &line[start..];
            let end = part.char_indices().nth(25).map_or(part.len(), |p| p.0);
            let part = &part[..end];
            let name = part.get(5..)?.trim();
            if name.is_empty() {
                return None;
            }
            item.parts[0] = name;
            item.number = part.chars().nth(2).filter(char::is_ascii_digit);
            let mark = data.choice(lines.len() - 1 - row, line.chars().count());
            item.cursor = mark.cursor.is_some_and(|(x, _)| x == col);
            item.destination = mark.fill.is_some_and(|(x, _)| x == col);
            panel.count += 1;
        }
        if panel.bottom() + 48. > extent.1 as f32 && half > 0 && extent.0 >= 404 {
            panel.split = true;
        }
        for (i, item) in items[..usize::from(panel.count)].iter().enumerate() {
            if item.draw(None, panel.button(i).map(|v| v as f32)) != 24 {
                return None;
            }
        }
    } else {
        if lines.len() != header + 4 {
            return None;
        }
        let close = if cs { "Zavřít" } else { "Close" };
        panel.close = lines[header].as_ref().strip_suffix(close)?.chars().count() as u8;
        let get = if cs { "Zavolat taxi" } else { "Get a taxi" };
        let key = if tail.contains("VIEW ") {
            " · VIEW "
        } else if tail.contains("T ") {
            " · T "
        } else {
            " · "
        };
        subtitle = [get, key, if cs { "zavřít" } else { "close" }];
        panel.close_x = 84. + body.width(subtitle[0]);
        panel.close_end = panel.close_x + body.width(key) + body.width(subtitle[2]);
        panel.count = 3;
        for (i, item) in items[..3].iter_mut().enumerate() {
            let line = lines[header + 1 + i].as_ref();
            item.number = line.chars().nth(2).filter(char::is_ascii_digit);
            item.cursor = line.starts_with('>');
            let (name, rest) = line.get(5..)?.split_once("   ")?;
            let (price, km) = rest.split_once(" + ")?;
            let (rate, _) = km.split_once(" Kč/km")?;
            item.parts = match (i, cs) {
                (0, false) => [
                    "Wave down a passing taxi:",
                    price,
                    "+",
                    rate,
                    "/km",
                    "",
                    "",
                    "",
                ],
                (0, true) => [
                    "Zastavit projíždějící taxi:",
                    price,
                    "+",
                    rate,
                    "Kč/km",
                    "",
                    "",
                    "",
                ],
                (_, true) => [
                    "Aplikace",
                    name,
                    ":",
                    price,
                    "+",
                    rate,
                    "Kč/km, jede rychle",
                    "",
                ],
                _ => [name, "app:", price, "+", rate, "/km,", "drives fast", ""],
            };
            panel.heights[i] = item.draw(None, [46., 0., 314., 0.]);
        }
    }
    if panel.bottom() + 48. > extent.1 as f32 {
        return None;
    }
    let mut p = Painter { out, extent };
    p.out.clear();
    let height = panel.bottom() - 6.;
    let width = if panel.split { 384. } else { 312. };
    p.rect([20., 20., width, height], [0.; 3], 0.3);
    p.rect([16., 16., width, height], PAPER, 0.8);
    p.rect([16., 16., 4., height], [0.57758, 0.01764, 0.01229], 1.);
    p.text(title, display, 34., 43., INK);
    let dim = [0.54, 0.50, 0.43];
    let clock_y = if shift_clock { 68. } else { 43. };
    let mut x = p.text(label, face, clock_x, clock_y, dim);
    for c in clock {
        face.draw(p.out, extent, c, [x, clock_y], dim);
        x += face.advance(c);
    }
    p.text(money, face, 34., 68., dim);
    let top = panel.top - 30.;
    p.rect([34., top, 42., 24.], [0.8148, 0.5647, 0.0284], 1.);
    p.text("TAXI", Font::display(20.), 42., top + 19., PAPER);
    let mut x = 84.;
    for text in subtitle {
        x = p.text(text, body, x, top + 17., INK)
            + if riding && text.starts_with(':') {
                6.
            } else {
                0.
            };
    }
    if riding {
        status[0].draw(&mut p, 89.);
        status[1].draw(&mut p, 109. + status[0].extra);
    }
    if panel.count > 0 {
        p.rect([34., panel.top, 3., panel.bottom() - panel.top], INK, 0.25);
    }
    for (i, item) in items[..usize::from(panel.count)].iter().enumerate() {
        let [l, t, r, b] = panel.button(i).map(|x| x as f32);
        if item.destination {
            p.rect([l, t, r - l, b - t], INK, 1.);
        }
        if item.cursor {
            for y in [t, b - 2.] {
                p.rect([l, y, r - l, 2.], ACCENT, 1.);
            }
            for x in [l, r - 2.] {
                p.rect([x, t + 2., 2., b - t - 4.], ACCENT, 1.);
            }
        }
        item.draw(Some(&mut p), [l, t, r, b]);
    }
    Some(panel)
}
#[test]
fn taxi_buttons_follow_wrapped_and_reflowed_rows() {
    let mut hud = super::State::new();
    let rows = [
        "TAXI   10,000 Kč    UP/DOWN   SPACE    T Close",
        "  1  Street taxi   60 Kč + 36 Kč/km  Hail a passing cab",
        "  2  Zipp   45 Kč + 24 Kč/km  App, drives fast",
        "  3  Hopla   40 Kč + 26 Kč/km  App, drives fast",
    ];
    hud.stage_departures(DepartureBadges::taxi().clock(1, 13, 0).for_rows(4));
    hud.update_gameplay("Václavské náměstí", &rows, 960, 640, true)
        .unwrap();
    let layout = hud.layout().unwrap();
    assert_eq!(
        layout.cell_at(190., 91.),
        Some((1, rows[0].chars().count() - 5))
    );
    let close = rows[0].chars().count() - 5;
    assert_eq!(layout.span_rect(1, close, close + 5), layout.row_rect(1));
    assert_eq!(layout.span_rect(1, 0, close), None);
    assert_eq!(layout.cell_at(210., 121.), Some((2, 0)));
    assert_eq!(layout.cell_at(326., 121.), None);
    let ride = [
        "TAXI   9 955 Kč   Zipp   12 KM/H   Taxametr 45 Kč   X Vystoupit",
        "Cíl: Anděl   D-PAD  A   6× rychlost",
        "     Praha               >  * Anděl               ",
        "     Újezd               ",
    ];
    let mut badge = DepartureBadges::taxi();
    badge.taxi_place(2, 25, 25);
    badge.cursor(2, 25, 25);
    hud.stage_departures(badge.clock(1, 13, 0).for_rows(4));
    hud.update_gameplay("Opletalova", &ride, 960, 640, true)
        .unwrap();
    let layout = hud.layout().unwrap();
    assert_eq!(layout.cell_at(62., 160.), Some((3, 0)));
    assert_eq!(layout.cell_at(62., 184.), Some((4, 0)));
    assert_eq!(layout.cell_at(62., 208.), Some((3, 25)));
    assert_eq!(layout.cell_at(62., 232.), None);
    for (row, col) in [(3, 0), (4, 0), (3, 25)] {
        let [l,t,r,b] = layout.span_rect(row, col, col + 6).unwrap();
        assert_eq!(layout.cell_at((l+r)/2., (t+b)/2.), Some((row, col)));
    }
    assert_eq!(layout.span_rect(4, 25, 30), None);
}

#[test]
fn portrait_firm_buttons_keep_close_and_wrapped_row_targets() {
    for (width, height) in [(360, 640), (480, 800), (960, 640)] {
        for (first, close) in [
            ("TAXI   10,000 Kč    UP/DOWN   SPACE    T Close", "Close"),
            ("TAXI   10 000 Kč    D-PAD   A    VIEW Zavřít", "Zavřít"),
            ("TAXI   10 000 Kč    Vyber taxi    Zavřít", "Zavřít"),
        ] {
            let digit = first.contains("SPACE");
            let rows = [
                first,
                if digit { "  1  Street taxi   60 Kč + 36 Kč/km" }
                else { ">    Pouliční taxi   60 Kč + 36 Kč/km" },
                if digit { "  2  Zipp   45 Kč + 24 Kč/km" }
                else { "     Zipp   45 Kč + 24 Kč/km" },
                if digit { "  3  Hopla   40 Kč + 26 Kč/km" }
                else { "     Hopla   40 Kč + 26 Kč/km" },
            ];
            let mut hud = super::State::new();
            hud.stage_departures(DepartureBadges::taxi().clock(2, 13, 45).for_rows(4));
            hud.update_gameplay("Václavské náměstí", &rows, width, height, true).unwrap();
            let layout = hud.layout().unwrap();
            assert!(matches!(layout.board, Some(super::board::Board::Taxi(_))));
            let col = first.strip_suffix(close).unwrap().chars().count();
            let [l,t,r,b] = layout.span_rect(1, col, col + 1).unwrap();
            assert_eq!(layout.cell_at((l+r)/2., (t+b)/2.), Some((1, col)));
            assert_eq!(layout.cell_at(l, t), Some((1, col)));
            assert_eq!(layout.cell_at(r - 0.5, b - 0.5), Some((1, col)));
            for (x, y) in [(l - 0.5, t), (r, t), (l, t - 0.5), (l, b)] {
                assert_eq!(layout.cell_at(x, y), None);
            }
            assert_eq!(layout.span_rect(1, 0, col), None);
            for row in 2..=4 {
                let [l,t,r,b] = layout.span_rect(row, 0, 1).unwrap();
                assert!(r <= f64::from(width) && b <= f64::from(height));
                assert_eq!(layout.cell_at(l, t), Some((row, 0)));
                assert_eq!(layout.cell_at(r-1., b-1.), Some((row, 0)));
                assert_eq!(layout.cell_at(r, t), None);
            }
        }
    }
}

#[test]
fn ride_targets_follow_compact_slots_with_or_without_a_heading() {
    for extent in [(360, 640), (480, 800), (960, 640), (640, 320)] {
        for cs in [false, true] {
            for n in [0usize, 1, 3, 9, 10] {
                for title in ["", "Náměstí Jiřího z Poděbrad", "Náměstí Františka Palackého v Praze"] {
                    let mut rows = Vec::new();
                    if !title.is_empty() { rows.push(title.to_owned()); }
                    let header = rows.len();
                    rows.push(if cs {
                        "TAXI   9 955 Kč   Zipp   12 KM/H   Taxametr 45 Kč   X Vystoupit"
                    } else {
                        "TAXI   9,955 Kč   Zipp   12 KM/H   Meter 45 Kč   E Get out"
                    }.to_owned());
                    rows.push(match (cs, n) {
                        (true, 0) => "Kam pojedeme?   Žádné cíle na mapě",
                        (false, 0) => "Where to?   No destinations on this map",
                        (true, _) => "Kam pojedeme?   D-PAD  A",
                        (false, _) => "Where to?   UP/DOWN  SPACE",
                    }.to_owned());

                    let half = n.div_ceil(2);
                    for row in 0..half {
                        let mut line = String::new();
                        for i in [row, row + half] {
                            if i >= n { break; }
                            let name = if cs { "Staroměstské náměstí" } else { "Old Town Square" };
                            let key = if cs { ' ' } else { char::from(b'0' + ((i+1)%10) as u8) };
                            line.push_str(&format!("  {key}  {name:<20}"));
                        }
                        rows.push(line);
                    }
                    let mut marks = DepartureBadges::taxi();
                    if n > 0 {
                        marks.cursor(2, 0, 25);
                        marks.taxi_place(2 + (n-1)%half, 25*((n-1)/half), 25);
                    }
                    let panel = paint(&mut Vec::new(), extent, &rows,
                        marks.clock(2, 13, 45).for_rows(2 + half)).unwrap();
                    assert_eq!(usize::from(panel.count), n);
                    assert_eq!(panel.split, extent.1 == 320 && n > 5);
                    if panel.split {
                        assert_eq!(panel.hit(215., 160.), None);
                        assert_eq!(panel.hit(221., 160.), Some((header + 2, 25)));
                    }
                    assert!(panel.bottom() + 48. <= extent.1 as f32);
                    assert_eq!(panel.rect(header), None);
                    assert_eq!(panel.span(header, 0, 1), None);
                    assert_eq!(panel.hit(190., 91.), None);
                    for i in 0..n {
                        let row = header + 2 + i%half;
                        let col = 25*(i/half);
                        let [l,t,r,b] = panel.span(row, col, col+1).unwrap();
                        assert_eq!(panel.hit(l, t), Some((row,col)));
                        assert_eq!(panel.hit(r-1., b-1.), Some((row,col)));
                        assert!(r <= extent.0 as f64 && b <= extent.1 as f64);
                    }
                    if n%2 == 1 {
                        assert_eq!(panel.span(header + 1 + half, 25, 26), None);
                    }
                    assert_eq!(panel.hit(62., panel.bottom() as f64), None);
                }
            }
        }
    }
}

#[test]
fn ride_prompts_follow_device_destination_and_available_places() {
    for (goal, controls, cs, expected) in [
        ("Where to?", "D-PAD  A", false, "Pick a place · D-PAD  A"),
        ("Kam pojedeme?", "D-PAD  A", true, "Vyber místo · D-PAD  A"),
        ("Where to?", "Tap a destination", false, "Pick a place"),
        ("Kam pojedeme?", "Klepni na cíl", true, "Vyber místo"),
        ("Where to?", "UP/DOWN  SPACE", false, "Press a number"),
        ("Kam pojedeme?", "1-0 UP/DOWN SPACE", true, "Stiskni číslo"),
        ("To Main Station", "D-PAD  A", false, ""),
        ("Cíl: Anděl", "Klepni na cíl", true, ""),
    ] {
        let hint = ride_hint(goal, controls, false, cs);
        assert_eq!(hint, expected);
        assert_eq!(RideLine::new(goal, hint).extra, 0.);
    }
    for (goal, empty, cs) in [
        ("Where to?", "No destinations on this map", false),
        ("Kam pojedeme?", "Žádné cíle na mapě", true),
    ] {
        let line = RideLine::new(goal, ride_hint(goal, empty, true, cs));
        assert_eq!((line.label, line.detail), (goal, empty));
        assert_eq!(line.extra, 0.);
    }
}

#[test]
fn loading_and_meter_share_space_without_moving_the_destination_targets() {
    for (meter, detail) in [
        ("Taxametr 10 000 Kč", "Načítání ulic"),
        ("Meter 1,000,000 Kč", "Loading streets"),
        ("Taxametr 4 000 000 000 Kč", "SHIFT Zrychlit"),
        ("Meter 4,000,000,000 Kč", "SHIFT Speed up"),
    ] {
        let line = RideLine::new(meter, detail);
        assert_eq!(line.extra, 0.);
        assert!(line.x >= 34. + Font::body(13., true).width(meter) + 8.);
        assert!(line.x + Font::body(13., false).width(detail) <= 314.);
    }
    let extent = (360, 640);
    let mut rows = [
        "TAXI   150 Kč   Hopla   20 KM/H   Meter 25 Kč   X Get out",
        "Where to?   D-PAD  A   Loading streets",
        ">    Anděl                    Main Station        ",
    ];
    let mut out = Vec::new();
    let mut marks = DepartureBadges::taxi();
    marks.cursor(2, 0, 25);
    let panel = paint(&mut out, extent, &rows, marks.clock(2, 13, 45).for_rows(3)).unwrap();
    let first = panel.span(2, 0, 5).unwrap();
    let second = panel.span(2, 25, 30).unwrap();
    assert_eq!(panel.hit(62., 160.), Some((2, 0)));
    assert_eq!(panel.hit(62., 184.), Some((2, 25)));
    let before = out.len();
    rows[1] = "Where to?   D-PAD  A";
    paint(&mut out, extent, &rows, marks.clock(2, 13, 45).for_rows(3)).unwrap();
    assert_eq!(before - out.len(), "Loadingstreets".len() * 6);

    rows[1] = "To Main Station   D-PAD  A   Loading streets";
    rows[2] = ">    Anděl                  * Main Station        ";
    marks.taxi_place(2, 25, 25);
    let active = paint(&mut out, extent, &rows, marks.clock(2, 13, 45).for_rows(3)).unwrap();
    assert_eq!(active.span(2, 0, 5), Some(first));
    assert_eq!(active.span(2, 25, 30), Some(second));
    for (rect, color) in [(first, ACCENT), (second, INK)] {
        let x = 2. * rect[0] as f32 / extent.0 as f32 - 1.;
        let y = 1. - 2. * rect[1] as f32 / extent.1 as f32;
        assert!(out.iter().any(|v| v.position == [x, y, 0.] && v.color == color));
    }
}

#[test]
fn resize_republishes_digit_zero_and_clears_the_missing_tenth_slot() {
    let mut hud = super::State::new();
    let mut rows = vec![
        "TAXI   150 Kč   Zipp   0 KM/H   Meter 45 Kč   E Get out".to_owned(),
        "Where to?   1-0 UP/DOWN SPACE   Loading streets".to_owned(),
    ];
    for i in 1..=5 {
        rows.push(format!("  {i}  {:<20}  {}  {:<20}", "Anděl", (i + 5) % 10, "Vyšehrad"));
    }
    // Same text, different viewport. A tenth choice moves from the bottom
    // of the list to the last row on the right, retaining its host column.
    let mut previous = None;
    for (width, height, split) in [
        (360, 440, false), (404, 440, false), (404, 439, true),
        (404, 320, true), (360, 640, false),
    ] {
        hud.stage_departures(DepartureBadges::taxi().clock(1, 13, 0).for_rows(7));
        hud.update_gameplay("Opletalova", &rows, width, height, true).unwrap();
        let layout = hud.layout().unwrap();
        assert_ne!(previous, Some(layout.revision));
        previous = Some(layout.revision);
        let rect = layout.span_rect(7, 25, 30).unwrap();
        assert_eq!(rect, if split { [220., 248., 386., 272.] } else { [46., 368., 314., 392.] });
        let [l, t, r, b] = rect;
        assert_eq!(layout.cell_at(l, t), Some((7, 25)));
        assert_eq!(layout.cell_at(r - 0.5, b - 0.5), Some((7, 25)));
        assert_eq!(layout.cell_at(r, t), None);
        assert_eq!(layout.cell_at(l, b), None);
        assert_eq!(layout.cell_at(221., 249.), Some((7, if split { 25 } else { 0 })));
        if split {
            assert_eq!(layout.cell_at(211.5, t), Some((7, 0)));
            assert_eq!(layout.cell_at(212., t), None);
            assert_eq!(layout.cell_at(219.5, t), None);
            assert_eq!(layout.cell_at(47., 369.), None);
        }
    }

    rows[1] = "Where to?   UP/DOWN  SPACE   Loading streets".to_owned();
    rows[6] = format!("  5  {:<20}", "Anděl");
    hud.stage_departures(DepartureBadges::taxi().clock(1, 13, 0).for_rows(7));
    hud.update_gameplay("Opletalova", &rows, 404, 320, true).unwrap();
    let layout = hud.layout().unwrap();
    assert_eq!(layout.span_rect(7, 25, 30), None);
    assert_eq!(layout.cell_at(220., 247.5), Some((6, 25)));
    assert_eq!(layout.cell_at(220., 248.), None);
    assert_eq!(layout.cell_at(385.5, 271.5), None);
    assert_eq!(layout.cell_at(46., 248.), Some((7, 0)));

    // Below either fit threshold the renderer must drop the old taxi board.
    for (w, h) in [(403, 320), (404, 319)] {
        hud.stage_departures(DepartureBadges::taxi().clock(1, 13, 0).for_rows(7));
        hud.update_gameplay("Opletalova", &rows, w, h, true).unwrap();
        assert!(!matches!(hud.layout().unwrap().board, Some(super::board::Board::Taxi(_))));
    }
}

#[test]
fn crash_notice_replaces_ride_hits_and_expires_back_to_the_street() {
    // R1215A Letná: the agent disappeared while the seat still said Riding.
    // The host can publish a street picture before the two-row Off notice.
    for (cs, w, h, title) in [
        (false, 960, 640, "MILADY HORÁKOVÉ"),
        (true, 640, 320, "Náměstí Františka Palackého v Praze"),
    ] {
        let (header, goal, places, notice, street) = if cs {
            ("TAXI   10 000 Kč   Zipp   6 KM/H   Taxametr 45 Kč   X Vystoupit",
             "Cíl: Staroměstské náměstí   D-PAD  A   3× rychlost",
             ["Staroměstské náměstí", "Václavské náměstí", "Hlavní nádraží", "Karlovo náměstí", "Náměstí Míru",
              "Anděl", "Újezd", "Pražský hrad", "Letná", "Vyšehrad"],
             ["TAXI   10 000 Kč", "Taxi havarovalo a musíš vystoupit. Jízda je zdarma"],
             ["DPAD>  hledat práci", "ÚT 13:01   10 000 Kč", "X AKCE   MENU PAUZA   PAK X NÁPOVĚDA",
              "MENU ULOŽIT MENU>L3 MAPA", "ZVUK VYPNUTÝ   MENU PAK LB"])
        } else {
            ("TAXI   10,000 Kč   Zipp   6 KM/H   Meter 45 Kč   X Get out",
             "To Old Town Square   D-PAD  A   3× speed",
             ["Old Town Square", "Wenceslas Square", "Main Station", "Charles Square", "Náměstí Míru",
              "Anděl", "Újezd", "Prague Castle", "Letná", "Vyšehrad"],
             ["TAXI   10,000 Kč", "The taxi crashed. You got out. The ride was free"],
             ["DPAD>  look for work", "TUE 13:01   10,000 Kč", "X INTERACT   MENU PAUSE   THEN X HELP",
              "MENU SAVE MENU>L3 MAP", "SOUND MUTED   MENU THEN LB"])
        };
        let mut ride = vec![header.to_owned(), goal.to_owned()];
        for i in 0..5 {
            let mark = if i == 0 { ">  * " } else { "     " };
            ride.push(format!("{mark}{:<20}     {:<20}", places[i], places[i + 5]));
        }
        let mut hud = super::State::new();
        let mut marks = DepartureBadges::taxi();
        marks.cursor(2, 0, 25);
        marks.taxi_place(2, 0, 25);
        hud.stage_departures(marks.clock(1, 13, 1).for_rows(ride.len()));
        hud.update_gameplay(title, &ride, w, h, false).unwrap();
        let occupied = hud.layout().unwrap();
        assert!(matches!(occupied.board, Some(super::board::Board::Taxi(_))));
        let targets = (0..10).map(|i| {
            let (row, col) = (3 + i % 5, 25 * (i / 5));
            let [l,t,r,b] = occupied.span_rect(row, col, col + 1).unwrap();
            let point = ((l + r) / 2., (t + b) / 2.);
            assert_eq!(occupied.cell_at(point.0, point.1), Some((row, col)));
            point
        }).collect::<Vec<_>>();

        let show_street = |hud: &mut super::State| {
            hud.stage_street(street.len() - 1, 0);
            hud.stage_pad_guide(false, true, false, cs);
            assert!(hud.update_gameplay(title, &street, w, h, true).unwrap());
            let layout = hud.layout().unwrap();
            assert!(!matches!(layout.board, Some(super::board::Board::Taxi(_))));
            assert!(targets.iter().all(|&(x,y)| layout.cell_at(x,y).is_none()));
            assert_eq!(layout.row_rect(3).is_some(), w == 640);
            layout.revision
        };
        let before = show_street(&mut hud);
        hud.stage_departures(DepartureBadges::default().clock(1, 13, 1).for_rows(2));
        assert!(hud.update_gameplay(title, &notice, w, h, false).unwrap());
        let off = hud.layout().unwrap();
        assert_ne!(before, off.revision);
        assert!(off.board.is_none());
        assert_eq!(off.rows, 3);
        assert_eq!(hud.lines().unwrap()[2], notice[1]);
        assert!(targets.iter().all(|&(x,y)| off.cell_at(x,y).is_none()));
        // The notice owns only the top rows. No ride list or controller
        // sheet should still be painted beneath it.
        assert!(hud.vertices().iter().all(|v| (1. - v.position[1]) * h as f32 * 0.5 < 152.));
        let end = notice[1].chars().count();
        let [l,t,r,b] = off.span_rect(2, end - 1, end).unwrap();
        assert!(r <= f64::from(w) && b <= f64::from(h));
        assert_eq!(off.cell_at((l+r)/2., (t+b)/2.), Some((2, end-1)));
        assert_ne!(off.revision, show_street(&mut hud));
    }
}
