//! Source board.ts. Keep cell ownership independent of translated departure text.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct DepartureBadges {
    board: [Option<Badge>; 9],
    pub(super) stops: [[u8;2];6],
    pub(super) time: Option<[u8;3]>,
    header: Option<(usize, Badge)>,
    rows: usize,
    selected: u32,
    cursor: Option<(usize, usize, usize)>,
    column: Option<(usize, usize)>,
    metro_progress: Option<(usize, usize, usize)>,
}
#[derive(Clone, Copy, Default)]
pub(super) struct Choice {
    pub(super) fill: Option<(usize, usize)>,
    pub(super) cursor: Option<(usize, usize)>,
    past: bool,
    now: Option<Badge>,
    end: bool,
}
impl Choice {
    pub(super) fn ink(self, col: usize, ink: [f32; 3]) -> [f32; 3] {
        if self.fill.is_some_and(|(x, w)| col.wrapping_sub(x) < w) {
            return [0.007, 0.004, 0.00368];
        }
        if col == 0
            && let Some(b) = self.now
        {
            return b.backing();
        }
        if self.end {
            return ACCENT;
        }
        if self.past {
            return std::array::from_fn(|i| ink[i] * 0.4 + [0.012, 0.018, 0.024][i] * 0.6);
        }
        ink
    }
}
pub(super) const ACCENT: [f32; 3] = [0.80695, 0.05127, 0.04231];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Badge {
    pub(super) start: u8,
    pub(super) count: u8,
    rgb: [u8; 3],
    taxi: bool,
    other: bool,
}
const BUS: [u8; 3] = [10, 114, 184];

impl DepartureBadges {
    pub fn timing(&mut self, i:usize, eta:usize, destination:usize) {
        if let (Some(slot),Ok(a),Ok(b))=(self.stops.get_mut(i),u8::try_from(eta),u8::try_from(destination)){
            *slot=[a,b];
        }
    }
    pub fn clock(mut self, day:u8, hour:u8, minute:u8)->Self {
        if day<7 && hour<24 && minute<60 && (self.stops[0][1]>0 || self.header.is_some_and(|(_,b)|b.taxi)) {self.time=Some([day,hour,minute]);}
        self
    }
    pub fn bus(&mut self, i: usize, reference: &str, mine: bool) {
        self.live(i, reference, BUS, mine);
    }
    pub fn tram(&mut self, i: usize, reference: &str, colour: Option<&str>, mine: bool) {
        self.live(i, reference, Self::line_rgb(colour), mine);
    }
    fn line_rgb(colour: Option<&str>) -> [u8; 3] {
        colour
            .and_then(|s| {
                let hex = s.strip_prefix('#').unwrap_or(s);
                if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return None;
                }
                let [_, r, g, b] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
                Some([r, g, b])
            })
            .unwrap_or([196, 22, 28])
    }
    fn live(&mut self, i: usize, reference: &str, rgb: [u8; 3], mine: bool) {
        if let Some(slot) = self.board.get_mut(i)
            && let Ok(count) = u8::try_from(reference.chars().count())
            && count > 0
        {
            *slot = Some(Badge {
                start: 2,
                count,
                rgb,
                taxi: false,
                other: !mine,
            });
        }
    }
    pub fn scheduled(&mut self, lengths: [u8; 9]) {
        for (slot, count) in self.board.iter_mut().zip(lengths) {
            if count != 0 {
                *slot = Some(Badge {
                    start: 0,
                    count,
                    rgb: BUS,
                    taxi: false,
                    other: false,
                });
            }
        }
    }
    fn ride(&mut self, row: usize, col: usize, reference: &str, rgb: [u8; 3], taxi: bool) {
        if let Ok(start) = u8::try_from(col)
            && let Ok(count) = u8::try_from(reference.chars().count())
            && count > 0
        {
            self.header = Some((
                row,
                Badge {
                    start,
                    count,
                    rgb,
                    taxi,
                    other: false,
                },
            ));
        }
    }
    pub fn ride_bus(&mut self, col: usize, reference: &str) {
        self.ride(0, col, reference, BUS, false);
    }
    pub fn ride_tram(&mut self, reference: &str, colour: Option<&str>) {
        self.ride(0, 5, reference, Self::line_rgb(colour), false);
    }
    pub fn metro(&mut self, row: usize, reference: &str, colour: u32) {
        let [_, r, g, b] = colour.to_be_bytes();
        self.ride(row, 0, reference, [r, g, b], false);
    }
    pub fn taxi() -> Self {
        let mut badges = Self::default();
        badges.ride(0, 0, "TAXI", [233, 198, 47], true);
        badges
    }
    // Resolve the header against the published suffix before missions or street titles are prepended.
    pub(crate) fn for_rows(mut self, rows: usize) -> Self {
        self.rows = rows;
        self.header = self
            .header
            .and_then(|(row, b)| Some((rows.checked_sub(row + 1)?, b)));
        self
    }
    pub fn select(&mut self, row: usize) {
        if row < 32 {
            self.selected |= 1 << row;
        }
    }
    pub fn taxi_place(&mut self, row: usize, col: usize, width: usize) {
        self.select(row);
        self.column = Some((col, width));
    }
    pub fn cursor(&mut self, row: usize, col: usize, width: usize) {
        self.cursor = Some((row, col, width));
    }
    pub fn stations(&mut self, first: usize, now: usize, end: usize) {
        self.metro_progress = Some((first, now, end));
    }
    pub(super) fn choice(&self, below: usize, len: usize) -> Choice {
        let Some(row) = self.rows.checked_sub(below + 1) else {
            return Choice::default();
        };
        let mut c = Choice::default();
        if row < 32 && self.selected & (1 << row) != 0 {
            c.fill = self.column.or(Some((0, len)));
        }
        if let Some((at, x, w)) = self.cursor
            && at == row
        {
            c.cursor = Some((x, w));
        }
        if let Some((first, now, end)) = self.metro_progress {
            c.past = (first..now).contains(&row);
            if row == now {
                c.now = self.header.map(|(_, b)| b);
            }
            c.end = row == end;
        }
        c
    }
    pub(super) fn row(&self, below: usize) -> Option<Badge> {
        if let Some((at, b)) = self.header
            && at == below
        {
            return Some(b);
        }
        self.board[8usize.checked_sub(below)?]
    }
}
impl Badge {
    // CSS composites the whole other-platform row at half opacity
    // in display space. Native HUD vertices carry linear colours.
    pub(super) fn board_colour(self, ink: [f32; 3]) -> [f32; 3] {
        if !self.other { return ink; }
        let srgb = |x: f32| if x <= 0.0031308 { 12.92*x } else { 1.055*x.powf(1./2.4)-0.055 };
        std::array::from_fn(|i| {
            let v = 0.5 * (srgb(ink[i]) + srgb(super::board::PAPER[i]));
            if v <= 0.04045 { v/12.92 } else { ((v+0.055)/1.055).powf(2.4) }
        })
    }
    pub(super) fn board_background(mut self) -> [f32; 3] {
        self.other = false;
        self.backing()
    }
    fn shade(self, ink: [f32; 3]) -> [f32; 3] {
        if self.other {
            std::array::from_fn(|i| 0.5 * (ink[i] + [0.012, 0.018, 0.024][i]))
        } else {
            ink
        }
    }
    pub(super) fn backing(self) -> [f32; 3] {
        self.shade(self.rgb.map(|n| {
            let s = f32::from(n) / 255.;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }))
    }
    pub(super) fn ink(self, col: usize, ink: [f32; 3]) -> [f32; 3] {
        let inside = col.wrapping_sub(self.start as usize) < self.count as usize;
        if inside && self.taxi {
            return [0.015996, 0.013702, 0.010960];
        }
        self.shade(if inside { [1.; 3] } else { ink })
    }
}
impl super::State {
    pub(crate) fn stage_departures(&mut self, badges: DepartureBadges) {
        self.next_marks.departures = badges;
    }
}

#[test]
fn badges_follow_board_suffix_and_expire_even_when_text_is_unchanged() {
    let mut state = super::State::new();
    let mut rows = [""; 12];
    rows[3] = "  17  2 MIN";
    rows[4] = "119 08:32";
    state
        .update_gameplay("STOP", &rows, 960, 640, true)
        .unwrap();
    let plain = state.vertices.len();
    let mut badges = DepartureBadges::default();
    badges.tram(0, "17", Some("#12ab56"), false);
    badges.scheduled([0, 3, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(badges.row(8).unwrap().rgb, [18, 171, 86]);
    assert_eq!(badges.row(7).unwrap().start, 0);
    state.stage_departures(badges);
    assert!(
        state
            .update_gameplay("STOP", &rows, 960, 640, true)
            .unwrap()
    );
    assert_eq!(state.vertices.len(), plain + 12);
    badges.tram(0, "17", None, true);
    state.stage_departures(badges);
    assert!(
        state
            .update_gameplay("STOP", &rows, 960, 640, true)
            .unwrap()
    );
    assert!(
        state
            .update_gameplay("STOP", &rows, 960, 640, true)
            .unwrap()
    );
    assert_eq!(state.vertices.len(), plain);
}

#[test]
fn ride_header_stays_on_route_when_mission_or_heading_precedes_it() {
    let mut b = DepartureBadges::default();
    b.metro(2, "A", 0x00a650);
    let b = b.for_rows(13);
    assert!(b.row(11).is_none());
    assert_eq!(b.row(10).unwrap().rgb, [0, 166, 80]);
    let t = DepartureBadges::taxi().for_rows(4).row(3).unwrap();
    assert!(t.ink(0, [1.; 3])[0] < 0.02);
    assert_eq!(t.ink(4, [1.; 3]), [1.; 3]);
}

#[test]
fn destination_and_cursor_are_independent_across_columns() {
    let mut b = DepartureBadges::taxi();
    b.taxi_place(3, 25, 25);
    b.cursor(3, 0, 25);
    let b = b.for_rows(7);
    let c = b.choice(3, 50);
    assert_eq!(c.cursor, Some((0, 25)));
    assert_eq!(c.fill, Some((25, 25)));
    assert_eq!(c.ink(24, [1.; 3]), [1.; 3]);
    assert!(c.ink(25, [1.; 3])[0] < 0.01);
    assert!(b.choice(7, 50).fill.is_none());
}
