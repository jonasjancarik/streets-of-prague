//! Cached scheduled-only stop HUD input. Main owns worker generation, ground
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
pub struct State {
    pub prepared: Option<Prepared>,
    pub availability: Availability,
    pub error: Option<String>,
    selected: Option<usize>,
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
            availability: Availability::Pending,
            error: None,
            selected: None,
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
        let stop = &p.stops.stops[id];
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
    /// Full UTF-8 data stays in rows/status. The existing native bitmap font's
    /// Czech coverage and a procedural StopSign renderer are host release gates.
    pub fn lines(&self) -> &[String] {
        &self.lines
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
}
