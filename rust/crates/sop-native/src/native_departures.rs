//! Cached scheduled departures for the live board and timetable-only HUD. Main owns worker generation, ground
//! placement, actual on-foot eligibility and drawing. No live transit claims.
use sop_core::clock::Clock;
use sop_world::timetables::{
    DecodeError,
    buses::{self, Book, Routes, Stops},
};

pub struct Prepared {
    pub routes: Routes,
    pub stops: Stops,
    pub book: Book,
}
impl Prepared {
    /// Dedicated CPU worker; source bytes must belong to this same map's CRS.
    #[allow(
        dead_code,
        reason = "Slice codec retained for probes; directory loader inserts bounded shards sequentially"
    )]
    pub fn decode<'a>(
        routes: &[u8],
        shards: impl IntoIterator<Item = (usize, &'a [u8])>,
    ) -> Result<Self, DecodeError> {
        let routes = Routes::decode(routes)?;
        let mut book = Book::default();
        for (i, bytes) in shards {
            if !routes.shards.get(i).copied().unwrap_or(false) {
                return Err(DecodeError::SourceShape("undeclared bus shard"));
            }
            book.insert(i, bytes)?;
        }
        if routes
            .shards
            .iter()
            .enumerate()
            .any(|(i, expected)| *expected && !book.loaded(i))
        {
            return Err(DecodeError::SourceShape("missing declared bus shard"));
        }
        let stops = Stops::prepare(&routes);
        Ok(Self {
            routes,
            stops,
            book,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Availability {
    Pending,
    Absent,
    Failed,
    Unplaced,
    Away,
    ScheduleAbsent,
    Ready,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Row {
    pub reference: String,
    pub headsign: String,
    pub trip: String,
    pub departure: f64,
    pub hour: u8,
    pub minute: u8,
    pub day: Option<u8>,
}
/// Exactly the six displayed live rows can suppress a duplicate timetable
/// prediction, and only on the boarding side with the same trip and time.
#[derive(Clone, Copy)]
pub struct LiveRows<'a> {
    pub count: usize,
    pub mine: [Option<(&'a str, f64)>; 6],
}
impl LiveRows<'_> {
    fn shown(&self, call: &Row) -> bool {
        self.mine.iter().take(self.count).flatten().any(|&(trip, departure)|
            !trip.is_empty() && trip == call.trip && departure == call.departure)
    }
}
#[cfg(test)]
impl From<usize> for LiveRows<'_> {
    fn from(count: usize) -> Self { Self { count, mine: [None; 6] } }
}
pub struct State {
    pub prepared: Option<Prepared>,
    pub(crate) catalogue_credit: Option<sop_world::streaming::TemporaryCpu>,
    pub availability: Availability,
    pub error: Option<String>,
    selected: Option<usize>,
    page: usize,
    timer: f64,
    pub name: Option<String>,
    pub platform: Option<String>,
    pub rows: Vec<Row>,
    lines: Vec<String>,
    revision: u64,
}
impl Default for State {
    fn default() -> Self {
        Self {
            prepared: None,
            catalogue_credit: None,
            availability: Availability::Pending,
            error: None,
            selected: None,
            page: 0,
            timer: 0.,
            name: None,
            platform: None,
            rows: Vec::new(),
            lines: Vec::new(),
            revision: 0,
        }
    }
}
impl State {
    // The local worker decodes before the streaming Cache exists. Transfer
    // the retained catalogue charge to that Cache before publishing it.
    pub(crate) fn retained_catalogue_bytes(&self) -> usize {
        self.prepared.as_ref().map_or(0, |p| {
            p.routes.retained_bytes() + p.stops.retained_bytes()
                + p.book.stats().retained_payload + std::mem::size_of::<Prepared>()
        })
    }
    pub fn install(&mut self, prepared: Prepared) {
        *self = Self {
            availability: if prepared.stops.stops.is_empty() {
                Availability::Absent
            } else {
                Availability::Unplaced
            },
            prepared: Some(prepared),
            ..Self::default()
        };
    }
    pub fn failed(&mut self, message: String) {
        self.prepared = None;
        self.error = Some(message);
        self.availability = Availability::Failed;
        self.clear();
    }
    /// Source page-equivalent load resets board selection/cadence, while native
    /// immutable map data and already qualified sign placements can be retained.
    pub fn reset_scene(&mut self) {
        self.timer = 0.;
        self.clear();
        if let Some(p) = &self.prepared {
            self.availability = if p.stops.stops.is_empty() {
                Availability::Absent
            } else if p.stops.stops.iter().any(|s| s.placed) {
                Availability::Away
            } else {
                Availability::Unplaced
            };
        }
    }
    fn clear(&mut self) {
        self.selected = None;
        self.page = 0;
        self.name = None;
        self.platform = None;
        self.rows.clear();
        if !self.lines.is_empty() {
            self.lines.clear();
            self.revision += 1;
        }
    }
    /// Actual StopBoard.update cadence: subtract dt, return only for t>0, then
    /// assign .25. Paused zero-dt frames retain the last successful sample.
    pub fn update(
        &mut self,
        dt: f64,
        clock: &Clock,
        x: f64,
        y: f64,
        here: bool,
    ) -> Result<bool, DecodeError> {
        if !dt.is_finite() || dt < 0. || !x.is_finite() || !y.is_finite() {
            return Err(DecodeError::SourceShape("stop board frame"));
        }
        self.timer -= dt;
        if self.timer > 0. {
            return Ok(false);
        }
        self.timer = 0.25;
        let Some(p) = &self.prepared else {
            return Ok(false);
        };
        let at = if here {
            p.stops.at(x, y, self.selected)
        } else {
            None
        };
        self.for_sign(clock, at)
    }

    /// main.ts board.buses uses the same BusStops.at verdict and pre-step
    /// clock for live and scheduled rows. Only the timetable-only host
    /// performs its own proximity and cadence checks above.
    pub fn for_sign(&mut self, clock:&Clock, at:Option<usize>) -> Result<bool,DecodeError> {
        let Some(p) = &self.prepared else { return Ok(false); };
        let Some(id) = at else {
            self.availability = if p.stops.stops.is_empty() {
                Availability::Absent
            } else if p.stops.stops.iter().all(|s| !s.placed) {
                Availability::Unplaced
            } else {
                Availability::Away
            };
            self.clear();
            return Ok(true);
        };
        let stop = p.stops.stops.get(id).filter(|s|s.placed)
            .ok_or(DecodeError::SourceShape("live bus platform"))?;
        let available = stop
            .platform
            .as_ref()
            .is_some_and(|platform| p.routes.shards[buses::shard(platform)]);
        let mut scratch = [None; buses::MAX_REFS];
        let count = if let Some(platform) = &stop.platform {
            p.book.departures(platform, clock, &mut scratch)?
        } else {
            0
        };
        // ETA changes every frame. Reuse the board when the actual next calls
        // and their displayed calendar days are unchanged.
        if self.selected == Some(id)
            && self.rows.len() == count
            && self.rows.iter().zip(&scratch[..count]).all(|(old, item)| {
                item.is_some_and(|r| {
                    old.reference == r.reference
                        && old.headsign == r.headsign
                        && old.trip == r.trip
                        && old.departure == r.departure
                        && old.day == r.day
                        && old.hour == r.hour
                        && old.minute == r.minute
                })
            })
        {
            return Ok(true);
        }
        self.page = 0;
        let rows: Vec<_> = scratch[..count]
            .iter()
            .flatten()
            .map(|r| Row {
                reference: r.reference.into(),
                headsign: r.headsign.into(),
                trip: r.trip.into(),
                departure: r.departure,
                hour: r.hour,
                minute: r.minute,
                day: r.day,
            })
            .collect();
        let mut lines = Vec::with_capacity(rows.len().min(6) + 2);
        lines.push(format!("Buses from {}", stop.name));
        for r in rows.iter().take(6) {
            let day = r
                .day
                .map(|d| ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][usize::from(d)])
                .unwrap_or("");
            lines.push(format!(
                "{} {} {} {:02}:{:02} Scheduled",
                r.reference, r.headsign, day, r.hour, r.minute
            ));
        }
        if rows.is_empty() {
            lines.push(
                if available {
                    "No scheduled departure listed"
                } else {
                    "Scheduled departures unavailable"
                }
                .into(),
            );
        }
        if rows.len() > 6 {
            lines.push(format!("{} more scheduled departures", rows.len() - 6));
        }
        self.selected = Some(id);
        self.name = Some(stop.name.clone());
        self.platform = stop.platform.clone();
        self.rows = rows;
        if lines != self.lines {
            self.lines = lines;
            self.revision += 1;
        }
        self.availability = if available {
            Availability::Ready
        } else {
            Availability::ScheduleAbsent
        };
        Ok(true)
    }
    // A nearby sign across the street can have the same name. Never attach
    // calls unless both readers selected this exact placed sign.
    fn calls(&self, sign: usize) -> &[Row] {
        if self.selected == Some(sign) && self.availability == Availability::Ready {
            &self.rows
        } else {
            &[]
        }
    }

    pub fn turn_page<'a>(&mut self, sign: usize, live: impl Into<LiveRows<'a>>, forward: bool) -> bool {
        self.page_input(sign, live, if forward { Page::Next } else { Page::Previous })
    }

    pub fn page_input<'a>(&mut self, sign: usize, live: impl Into<LiveRows<'a>>, action: Page) -> bool {
        let live = live.into();
        let pages = self.calls(sign).iter().filter(|c| !live.shown(c)).count().div_ceil(9 - live.count.min(6));
        if pages < 2 {
            return false;
        }
        let current = self.page.min(pages - 1);
        self.page = match action {
            Page::Next => (current + 1).min(pages - 1),
            Page::Previous => current.saturating_sub(1),
            Page::Cycle => (current + 1) % pages,
        };
        true
    }

    /// Keep all six Source live slots. An ambient run has no timetable trip
    /// identity, so a matching route number alone must never hide a call.
    pub fn fill_board<'a>(&self, sign: usize, live: impl Into<LiveRows<'a>>, cs: bool, rows: &mut [String; 12]) -> [u8;9] {
        self.fill_page(sign,live.into(),cs,rows,false)
    }

    pub fn fill_page(&self,sign:usize,live:LiveRows<'_>,cs:bool,rows:&mut [String;12],compact:bool) -> [u8;9] {
        let mut lengths=[0;9];
        use std::fmt::Write;
        let Some(stop) = self.prepared.as_ref().and_then(|p| p.stops.stops.get(sign)) else {
            return lengths;
        };
        let calls = self.calls(sign).iter().filter(|c| !live.shown(c));
        let start = 3 + live.count.min(6);
        let size = rows.len() - start;
        let pages = calls.clone().count().div_ceil(size);
        let page = if compact {0} else {self.page.min(pages.saturating_sub(1))};
        if !compact && pages > 1 {
            let _ = write!(rows[2], "PGUP/PGDN {}/{pages}  ", page + 1);
        }
        rows[2].push_str(if cs {
            "AUTOBUSY ZE ZASTÁVKY "
        } else {
            "BUSES FROM "
        });
        rows[2].extend(stop.name.chars().take(40));
        if pages == 0 && live.count == 0 {
            rows[3].push_str(if cs {
                "ZATÍM NEJEDE ŽÁDNÝ AUTOBUS"
            } else {
                "NO BUS DUE YET"
            });
        }
        let days = if cs {
            ["PO", "ÚT", "ST", "ČT", "PÁ", "SO", "NE"]
        } else {
            ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"]
        };
        for (i,(row, call)) in rows[start..].iter_mut().zip(calls.skip(page * size)).enumerate() {
            lengths[start-3+i]=call.reference.chars().take(8).count() as u8;
            row.extend(call.reference.chars().take(8));
            row.push(' ');
            if let Some(day) = call.day {
                row.push_str(days[usize::from(day)]);
                row.push(' ');
            }
            let _ = write!(row, "{:02}:{:02} ", call.hour, call.minute);
            row.extend(call.headsign.chars().take(32));
            row.push_str(if cs {
                " · DLE JÍZDNÍHO ŘÁDU"
            } else {
                " · SCHEDULED"
            });
        }
        lengths
    }

    /// Full UTF-8 data stays in rows/status. The existing native bitmap font's
    /// Czech coverage and a procedural StopSign renderer are host release gates.
    pub fn lines(&self) -> &[String] {
        &self.lines
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page { Previous, Next, Cycle }

#[cfg(test)]
mod tests {
    use super::*;

    fn station() -> State {
        let routes = serde_json::json!({"lines":[{"ref":"176","to":"Centrum","pts":[[0,0],[500,0]],
            "stops":[[100,"Švandovo divadlo","A"],[200,"Švandovo divadlo","B"]]}],"timetables":[buses::shard("A")]});
        let mut data = serde_json::json!({"A":{}});
        for id in 176..183 {
            data["A"][id.to_string()] =
                serde_json::json!({"weekday":[[300,"Centrum",format!("run-{id}")]]});
        }
        let mut p = Prepared::decode(
            &serde_json::to_vec(&routes).unwrap(),
            [(
                buses::shard("A"),
                serde_json::to_vec(&data).unwrap().as_slice(),
            )],
        )
        .unwrap();
        for stop in &mut p.stops.stops {
            stop.placed = true;
        }
        let mut state = State::default();
        state.install(p);
        state
    }

    fn sample(state: &mut State, sign: usize, t: f64) {
        let stop = &state.prepared.as_ref().unwrap().stops.stops[sign];
        let (x, y) = (stop.x, stop.y);
        assert!(
            state
                .update(
                    0.25,
                    &Clock {
                        t,
                        linked_time: false
                    },
                    x,
                    y,
                    true
                )
                .unwrap()
        );
        assert_eq!(state.selected, Some(sign));
    }

    #[test]
    fn live_platform_survives_tram_priority_without_a_second_stop_lookup() {
        let mut state=station();
        let clock=Clock{t:604799.,linked_time:false};
        let stops=&state.prepared.as_ref().unwrap().stops;
        let s=&stops.stops[0];
        let (x,y)=(s.x,s.y);
        let kept=stops.at(x,y,None);
        assert_eq!(kept,Some(0));
        // The bus sign remains in the keep radius after the tram board
        // yields, but a fresh timetable-only query cannot find it.
        let retained=stops.at(x,y+12.,kept);
        assert_eq!(retained,kept);
        assert_eq!(stops.at(x,y+12.,None),None);
        state.for_sign(&clock,kept).unwrap();
        let before=state.rows.clone();
        assert_eq!(before.len(),7);
        state.for_sign(&clock,None).unwrap();
        assert!(state.calls(0).is_empty());
        state.for_sign(&clock,retained).unwrap();
        assert_eq!(state.calls(0),before);
        assert!(state.calls(1).is_empty());
        assert!(state.for_sign(&clock,Some(usize::MAX)).is_err());
        assert_eq!(state.calls(0),before);
        state.for_sign(&clock,Some(1)).unwrap();
        assert!(state.calls(0).is_empty());
    }

    #[test]
    fn only_a_displayed_same_side_trip_at_the_same_instant_hides_a_call() {
        let mut state = station();
        sample(&mut state, 0, 604799.);
        let at = state.rows[0].departure;
        let mut live = LiveRows::from(6);
        live.mine[0] = Some(("run-176", at + 86400.));
        live.mine[1] = Some(("run-175", at));
        let mut rows: [String; 12] = std::array::from_fn(|_| String::new());
        state.fill_board(0, live, false, &mut rows);
        assert!(rows[9].starts_with("176 ") && rows[2].starts_with("PGUP/PGDN 1/3  BUSES FROM "));
        for row in &mut rows { row.clear(); }
        live.mine[5] = Some(("run-176", at));
        state.fill_board(0, live, false, &mut rows);
        assert!(rows[9].starts_with("177 ") && rows[2].starts_with("PGUP/PGDN 1/2  BUSES FROM "));
        assert!(state.turn_page(0, live, true));
        for row in &mut rows { row.clear(); }
        state.fill_board(0, live, false, &mut rows);
        assert!(rows[11].starts_with("182 ") && rows[2].starts_with("PGUP/PGDN 2/2  BUSES FROM "));
        live.count = 5;
        assert!(!live.shown(&state.rows[0]));
    }

    #[test]
    fn actual_book_keeps_live_rows_and_pages_all_distinct_calls() {
        let mut state = station();
        sample(&mut state, 0, 604799.);
        let mut rows: [String; 12] = std::array::from_fn(|_| String::with_capacity(256));
        for row in &mut rows[3..9] {
            row.push_str("176 NOW");
        }
        let address = state.rows[0].headsign.as_ptr();
        let revision = state.revision();
        for (page, first) in [(1, 176), (2, 179), (3, 182)] {
            for row in &mut rows[9..] {
                row.clear();
            }
            rows[2].clear();
            state.fill_board(0, 8, true, &mut rows);
            assert!(rows[2].starts_with(&format!("PGUP/PGDN {page}/3  ")));
            assert!(rows[3..9].iter().all(|r| r == "176 NOW"));
            assert_eq!(
                rows[9],
                format!("{first} PO 00:05 Centrum · DLE JÍZDNÍHO ŘÁDU")
            );
            assert!(state.turn_page(0, 8, true));
            sample(&mut state, 0, 604799.5);
            assert_eq!(state.rows[0].headsign.as_ptr(), address);
            assert_eq!(state.revision(), revision);
        }
        assert!(rows[10].is_empty() && rows[11].is_empty());
        // The folded summary always uses the first scheduled candidate,
        // even after the player read another page of the expanded list.
        let mut compact:[String;12]=std::array::from_fn(|_|String::with_capacity(256));
        state.fill_page(0,8usize.into(),true,&mut compact,true);
        assert!(compact[9].starts_with("176 PO 00:05"));
        assert!(!compact[2].starts_with("PGUP"));
        assert_eq!(state.page,2);
        assert!(state.turn_page(0, 8, false));
        assert_eq!(state.page, 1);
        for expected in [2,0,1] {
            assert!(state.page_input(0,8,Page::Cycle));
            assert_eq!(state.page,expected);
        }
        sample(&mut state, 0, 0.);
        assert_eq!(state.page, 0);
        for r in &mut rows {
            r.clear();
        }
        state.fill_board(0, 0, false, &mut rows);
        assert_eq!(rows[3], "176 00:05 Centrum · SCHEDULED");
        assert_eq!(rows[9], "182 00:05 Centrum · SCHEDULED");
        assert!(!state.turn_page(0, 0, true));
    }

    #[test]
    fn same_name_across_the_street_cannot_inherit_departures() {
        let mut state = station();
        sample(&mut state, 0, 0.);
        let mut rows = std::array::from_fn(|_| String::new());
        state.fill_board(1, 0, true, &mut rows);
        assert_eq!(rows[2], "AUTOBUSY ZE ZASTÁVKY Švandovo divadlo");
        assert_eq!(rows[3], "ZATÍM NEJEDE ŽÁDNÝ AUTOBUS");
        assert!(!state.turn_page(1, 6, true));
        sample(&mut state, 1, 1.);
        assert!(state.rows.is_empty());
        assert_eq!(state.availability, Availability::ScheduleAbsent);
        state.reset_scene();
        assert!(state.selected.is_none() && state.rows.is_empty());
    }
}
