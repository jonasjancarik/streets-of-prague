//! Live destination/retained directions owner. Diagnostic queries remain pure.
use crate::{native_mission_route as drive, native_mission_walk as walk, navigation::Navigation};
use sop_core::{
    network::{DriveEdge, DriveGraphIdentity, GraphMemory, NetworkError, WalkGraphIdentity},
    play::{Game, Ground, View},
    routing::WalkSpot,
    satnav::{self, Contact, Goal, Mode, Request, Way},
};
use sop_world::{
    MapIndex,
    streaming::{Coverage, TileId},
};
use std::sync::Arc;
use std::task::Poll;
// Keep the full goal for routing. Only the bounded HUD copy may need
// shortening, and the district distinguishes otherwise identical streets.
pub(crate) fn write_map_label(row: &mut String, name: &str) {
    const LIMIT: usize = 64;
    row.clear();
    if name.chars().count() <= LIMIT {
        row.push_str(name);
        return;
    }
    let suffix = name.rfind(" · ").map_or("", |i| &name[i..]);
    let suffix = if suffix.chars().count() <= LIMIT / 2 { suffix } else { "" };
    let mut chars = name.chars();
    row.extend(chars.by_ref().take(LIMIT - 3 - suffix.chars().count()));
    // If the cut lands inside a Czech letter, omit the complete letter
    // instead of displaying its unaccented base before the ellipsis.
    let mark = |c: char| matches!(c, '\u{301}' | '\u{30c}' | '\u{30a}');
    if chars.next().is_some_and(mark) {
        while let Some(c) = row.pop() {
            if !mark(c) {
                break;
            }
        }
    }
    row.push_str("...");
    row.push_str(suffix);
}

// The street HUD and its spoken copy share these fields. A prefix alone
// loses numbered exits and street qualifiers that distinguish two turns.
// Keep the map's short district suffix, otherwise keep both ends. Avoid
// splitting Czech combining marks at either edge of the omission.
fn write_guidance_label(row: &mut String, name: &str) {
    const WIDTH: usize = 64;
    const END_CELLS: usize = 24;
    row.clear();
    if name.chars().nth(WIDTH).is_none() {
        row.push_str(name);
        return;
    }
    let mark = |c: char| matches!(c, '\u{301}' | '\u{30c}' | '\u{30a}');
    let tail = name.rfind(" · ").map(|i| &name[i..])
        .filter(|suffix| suffix.chars().count() <= WIDTH / 2)
        .unwrap_or_else(|| &name[name.char_indices().rev().nth(END_CELLS - 1).unwrap().0..])
        .trim_start_matches(mark);
    let mut end = name.char_indices().nth(WIDTH - 3 - tail.chars().count()).unwrap().0;
    while end > 0 && name[end..].starts_with(mark) {
        end = name[..end].char_indices().next_back().unwrap().0;
    }
    row.push_str(&name[..end]);
    row.push_str("...");
    row.push_str(tail);
}

#[test]
fn map_labels_keep_the_district_and_fit_the_existing_row_budget() {
    let mut row = String::with_capacity(256);
    write_map_label(&mut row, &format!("{} · Háje", "Ř".repeat(65)));
    assert_eq!(row.chars().count(), 64);
    assert!(row.ends_with("... · Háje"));
    write_map_label(&mut row, &"🚋".repeat(65));
    assert_eq!(row, format!("{}...", "🚋".repeat(61)));
    write_map_label(&mut row, &"Č".repeat(64));
    assert_eq!(row, "Č".repeat(64));
    assert_eq!(row.capacity(), 256);
}

#[test]
fn map_label_never_splits_a_czech_letter_at_the_prefix_cut() {
    let mut row = String::with_capacity(256);
    let district = " · Háje";
    let prefix = "a".repeat(53);
    for letter in ["r\u{30c}", "a\u{301}", "u\u{30a}"] {
        let name = format!("{prefix}{letter}abcd{district}");
        write_map_label(&mut row, &name);
        assert_eq!(row, format!("{prefix}...{district}"));

        // The entire decomposed letter fits one cell earlier.
        let name = format!("{}{letter}abcd{district}", "a".repeat(52));
        write_map_label(&mut row, &name);
        assert_eq!(row, format!("{}{letter}...{district}", "a".repeat(52)));
        assert_eq!(row.chars().count(), 64);
    }

    // A 33-cell suffix falls back to the ordinary 61-cell prefix.
    // The first mark fits, but the second would be omitted.
    let name = format!("{}r\u{30c}\u{301} · {}", "Ř".repeat(59), "Ž".repeat(30));
    write_map_label(&mut row, &name);
    assert_eq!(row, format!("{}...", "Ř".repeat(59)));
    assert_eq!(row.capacity(), 256);
}

// satnav.ts far(). JS toFixed chooses the larger decimal on an exact
// tie. Keep the low bits of the quotient at e.g. 1.15 km, just below half.
fn far(out: &mut String, distance: f64) {
    use std::fmt::Write;
    if distance < 1000. {
        write!(out, "{} m", ((distance / 10.).round() * 10.).max(10.)).unwrap();
    } else {
        let km = distance / 1000.;
        let base = (km * 10.).floor();
        let n = base as u64 + u64::from(km.mul_add(10., -base) >= 0.5);
        write!(out, "{}.{} km", n / 10, n % 10).unwrap();
    }
}

/// main.ts px/py and streetEyes. A passenger may look through a
/// first-person camera without becoming a pedestrian route origin.
pub struct Actor<'a> {
    pub point: [f64;2],
    pub heading:f64,
    mode:Mode,
    game:&'a Game,
}
impl<'a> From<&'a Game> for Actor<'a> {
    fn from(game:&'a Game)->Self { Self::sample(game,None,false) }
}
impl<'a> Actor<'a> {
    pub fn sample(game:&'a Game, aircraft:Option<([f64;2],f64)>, passenger:bool)->Self {
        if let Some((point,heading))=aircraft.filter(|_|!game.driving) {
            return Self {point,heading,mode:Mode::Other,game};
        }
        let mode = if game.driving {
            Mode::Driving(sop_core::routing::Driver {
                x: game.car.x,
                y: game.car.y,
                h: game.car.h,
            })
        } else if !passenger
            && walk::Origin::Guidance(game).eligible()
            && game.view == View::Eye
            && game.walker_support.level != Some(sop_core::support::ROOFTOP)
        {
            Mode::Walking(WalkSpot {
                x: game.walker.x,
                y: game.walker.y,
                level: game.walker_support.level,
            })
        } else {
            Mode::Other
        };
        let me = if game.driving {
            [game.car.x, game.car.y]
        } else {
            [game.walker.x, game.walker.y]
        };
        Self {point:me,heading:if game.driving {game.car.h}else{game.walker.h},mode,game}
    }
}
const HEADER_BYTES: usize = 8192;
// Source main.ts showBanner's ordinary2.6s, measured on the existing consumed
// gameplay timeline. Pause/render/recovery cannot spend or replay this notice.
const ARRIVAL_SECONDS: f64 = 2.6;
#[derive(Clone, Copy, serde::Serialize)]
struct ArrivalNotice {
    arrival: satnav::Arrival,
    until: f64,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Hold {
    Missing { tile: TileId },
    Unready { reason: &'static str },
    Outside,
    Invalid { reason: &'static str },
    Limit { reason: &'static str },
}
impl From<NetworkError> for Hold {
    fn from(e: NetworkError) -> Self {
        match e {
            NetworkError::Invalid(reason) => Self::Invalid { reason },
            NetworkError::Limit(reason) => Self::Limit { reason },
        }
    }
}
struct Binding {
    index: Arc<MapIndex>,
    drive: DriveGraphIdentity,
    walk: WalkGraphIdentity,
    _memory: GraphMemory,
}
#[derive(Default)]
pub struct State {
    core: satnav::State,
    search: Option<walk::Pending>,
    domain: Option<Arc<MapIndex>>,
    binding: Option<Binding>,
    revision: Option<u64>,
    hold: Option<Hold>,
    arrivals: u64,
    last_arrival: Option<satnav::Arrival>,
    plans: u64,
    walk_contact: bool,
    pin_distance: Option<f64>,
    arrival_notice: Option<ArrivalNotice>,
    spoken_turn: Option<(u64,u64)>,
    hud: [String; 18],
}
/// Same actual immutable coordinate domain, not merely a matching area label.
/// Route/graph owners are ALWAYS replaced; only selected point/name values survive.
pub fn same_map(a: &MapIndex, b: &MapIndex) -> bool {
    a.format == b.format
        && a.area == b.area
        && a.built == b.built
        && a.origin == b.origin
        && a.size == b.size
        && a.bbox_wgs84 == b.bbox_wgs84
        && a.tile == b.tile
        && a.cols == b.cols
        && a.rows == b.rows
        && a.tiles == b.tiles
}
impl State {
    fn bind(&mut self, index: &Arc<MapIndex>, nav: &Navigation) -> Result<(), Hold> {
        if self.binding.as_ref().is_some_and(|b| {
            Arc::ptr_eq(&b.index, index)
                && nav.drive.owns_identity(&b.drive)
                && nav.walk.owns_identity(&b.walk)
        }) {
            return Ok(());
        }
        self.search = None;
        self.core.drop_way();
        self.revision = None;
        if self.domain.as_ref().is_some_and(|b| !same_map(b, index)) {
            self.core = Default::default();
            self.arrival_notice = None;
            self.pin_distance = None;
        }
        self.domain = Some(index.clone());
        // The shared immutable index already has its cache-wide charge. This
        // additional header accounts for its pin and opaque graph identities.
        let memory = nav.drive.budget().reserve_memory(HEADER_BYTES)?;
        // A failed map confirmation hasn't published a replacement.
        // Retire the last card's identity only after binding succeeds.
        self.spoken_turn = None;
        self.binding = Some(Binding {
            index: index.clone(),
            drive: nav.drive.identity(),
            walk: nav.walk.identity(),
            _memory: memory,
        });
        Ok(())
    }
    pub fn target(&self) -> Option<[f64; 2]> {
        self.core.target().map(|t| t.point)
    }
    pub fn goal(&self) -> Option<&Goal> {
        self.core.goal()
    }
    pub fn prepare(&mut self, index: &Arc<MapIndex>, nav: &Navigation) -> Result<(), Hold> {
        self.bind(index, nav)
    }
    pub fn clear(&mut self) {
        self.search = None;
        self.core.pick(None);
        self.spoken_turn = None;
        self.pin_distance = None;
        self.hold = None;
        self.revision = None;
    }
    /// Caller is the actual map confirmation path, after source city/coverage
    /// validation. No diagnostic command calls this method.
    pub fn pick(
        &mut self,
        index: &Arc<MapIndex>,
        nav: &Navigation,
        goal: Goal,
    ) -> Result<(), Hold> {
        self.bind(index, nav)?;
        self.search = None;
        self.core.pick(Some(goal));
        self.spoken_turn = None;
        self.pin_distance = None;
        self.hold = None;
        self.revision = None;
        Ok(())
    }
    pub fn rebind(&mut self, index: &Arc<MapIndex>) {
        self.spoken_turn = None;
        self.search = None;
        self.core.drop_way();
        self.revision = None;
        self.hold = None;
        self.arrival_notice = None;
        self.pin_distance = None;
        if self.domain.as_ref().is_some_and(|b| !same_map(b, index)) {
            self.core = Default::default();
        }
        self.domain = Some(index.clone());
        // Keep the small charged header until the next actual graph binding replaces it.
        // revision=None forbids use of its old graph identities in the meantime.
    }
    fn validate(&mut self, nav: &Navigation) {
        if self.revision == Some(nav.revision()) {
            return;
        }
        self.search = None;
        let valid = match self.core.way() {
            Some(Way::Drive(w)) => {
                w.edges().len() <= 1024
                    && w.edges().iter().all(|e| {
                        nav.drive.owns_edge(e)
                            && nav
                                .drive
                                .get(&e.raw().id)
                                .is_some_and(|live| Arc::ptr_eq(live, e))
                    })
            }
            // The completed walking line owns its points and turn labels,
            // not graph edges or permission to move. Keep its progress and
            // let satnav.ts walkTo's distance, goal and unfinished-path rules
            // decide when to replan. bind/rebind still revoke the entire
            // route on graph replacement and active searches restart above.
            Some(Way::Walk(_)) | None => true,
        };
        if !valid {
            self.spoken_turn = None;
            self.core.drop_way();
        }
        self.revision = Some(nav.revision());
    }
    /// Borrowed lane preference only while THIS graph/revision is authenticated.
    pub fn next<'a>(&'a self, nav: &Navigation, edge: &DriveEdge) -> Option<&'a Arc<DriveEdge>> {
        if self.revision != Some(nav.revision())
            || !self
                .binding
                .as_ref()
                .is_some_and(|b| nav.drive.owns_identity(&b.drive))
            || !self.core.driving()
        {
            return None;
        }
        let Way::Drive(w) = self.core.drawn()? else {
            return None;
        };
        let i = w
            .edges()
            .iter()
            .position(|e| std::ptr::eq(e.as_ref(), edge))?;
        w.edges().get(i + 1)
    }
    pub fn preference_ready(&self, nav: &Navigation) -> bool {
        self.revision == Some(nav.revision())
            && self
                .binding
                .as_ref()
                .is_some_and(|b| nav.drive.owns_identity(&b.drive))
            && self.core.driving()
            && matches!(self.core.drawn(), Some(Way::Drive(_)))
    }
    pub fn drawn(&self) -> Option<&Way> {
        self.core.drawn()
    }
    /// Source satnav.ts signal() over the same retained driving line that
    /// feeds the world ribbon; no graph query, plan or HUD state.
    pub fn signal(&self, speed: f64) -> Option<sop_core::indicators::Side> {
        self.core.signal(speed)
    }
    pub fn station(&self) -> f64 {
        self.core.station()
    }
    pub fn spoken_turn(&self) -> Option<(u64,u64)> {
        self.spoken_turn
    }
    pub fn plan_serial(&self) -> u64 {
        self.plans
    }
    pub fn arrow_offset(&self) -> f64 {
        self.core.arrow_offset()
    }
    pub fn job(&self) -> bool {
        self.core.target().is_some_and(|t| t.job)
    }
    /// The ordinary HUD borrows a genuine Core arrival only. Historical status
    /// counters survive for diagnostics; they cannot mint another notification.
    pub fn notice(&self, lang: sop_app::persistence::preferences::Lang, elapsed: f64) -> Option<&'static str> {
        let notice = self.arrival_notice.filter(|n| elapsed.is_finite() && elapsed < n.until)?;
        let cs = lang == sop_app::persistence::preferences::Lang::Cs;
        Some(match (notice.arrival, cs) {
            (satnav::Arrival::Picked,false) => "You have arrived",
            (satnav::Arrival::Picked,true) => "Jsi v cíli",
            (satnav::Arrival::NearestFootpath,false) => "You reached the nearest footpath",
            (satnav::Arrival::NearestFootpath,true) => "Jsi na nejbližší pěší cestě k cíli",
        })
    }
    /// The native banner owns expiry after this handoff. Other consumers
    /// retain the original elapsed-time query.
    #[cfg(not(target_arch="wasm32"))]
    pub fn take_arrival(&mut self, lang: sop_app::persistence::preferences::Lang, elapsed: f64)
        -> Option<(&'static str, satnav::Arrival, f64)> {
        let text = self.notice(lang,elapsed)?;
        let event = self.arrival_notice.take()?;
        Some((text,event.arrival,event.until))
    }
    fn arrived(&mut self, arrival: satnav::Arrival, elapsed: f64) {
        self.arrivals = self.arrivals.saturating_add(1);
        self.last_arrival = Some(arrival);
        self.arrival_notice = Some(ArrivalNotice { arrival, until: elapsed+ARRIVAL_SECONDS });
    }
    pub fn status(&self) -> serde_json::Value {
        let way = self.core.way();
        let line = way.map(|w| w.line());
        serde_json::json!({"profile":"native_known_source_satnav","walking_search":self.search.is_some(),"goal":self.core.goal(),"target":self.core.target().map(|t|serde_json::json!({"point":t.point,"name":t.name,"job":t.job})),"quiet":self.core.quiet(),"here":self.core.here(),"walking":self.core.walking(),"driving":self.core.driving(),"shown":self.core.drawn().is_some(),"revision":self.revision,"hold":self.hold,"plans":self.plans,"arrivals":self.arrivals,"last_arrival":self.last_arrival,"arrival_notice":self.arrival_notice,"pin_distance":self.pin_distance,"station":self.core.station(),"wait":self.core.wait(),"reached":way.map(|w|w.reached()),"nearest_path":way.map(|w|w.nearest_path()),"length":line.map(|l|l.length()),"points":line.map(|l|l.pts().len()),"turns":way.map(|w|w.turns()),"retained_header_bytes":if self.binding.is_some(){HEADER_BYTES}else{0}})
    }
    pub fn rows<'a>(
        &'a mut self,
        base: &'a [String],
        lang: sop_app::persistence::preferences::Lang,
    ) -> &'a [String] {
        use sop_core::routing::TurnKind;
        use std::fmt::Write;
        self.spoken_turn = None;
        let Some(target) = self.core.target() else {
            return base;
        };
        // street_picture supplies at most 8 ordinary and 6 station rows.
        // Preserve the base verbatim, even for wider action prompts. If a
        // caller exceeds the retained byte budget, leave its slice intact.
        if base.len() >= self.hud.len() || base.iter().any(|line| line.len() > 256)
            || target.job
                && (self.core.here()
                    || !self.core.driving() && !(self.core.walking() && self.walk_contact))
        {
            return base;
        }
        let cs = lang == sop_app::persistence::preferences::Lang::Cs;
        for r in &mut self.hud {
            if r.capacity() < 256 {
                r.reserve_exact(256 - r.len());
            }
            r.clear();
        }
        let i = base.len();
        for (row, line) in self.hud.iter_mut().zip(base) {
            row.push_str(line);
        }
        // published_directions and nav_rows require fixed offsets. Keep
        // the Source priority (head, onto, goal, total) in the available
        // prefix. Never slide a destination into the spoken street slot.
        let end = (i + 4).min(self.hud.len());
        let card = &mut self.hud[i..end];
        let w = self.core.way().filter(|_| self.hold.is_none() && (self.core.walking() || self.core.driving()));
        let next = w.and_then(|w| w.turns().iter().find(|t| t.at > self.core.station() - 2.));
        { self.spoken_turn=next.map(|turn|(self.plans,turn.at.to_bits())); }
        let final_approach = self.hold.is_none() && self.core.walking() && next.is_none()
            && w.is_some_and(|w| w.reached() && w.line().length()-self.core.station()<4.)
            && self.pin_distance.is_some_and(|d| d>7.);
        let instruction = if !self.core.driving() && !self.core.walking() {
            if cs {
                "Nasedni do auta a ukáže se cesta"
            } else {
                "Get in a car to see the way"
            }
        } else if self.hold.is_some() {
            if cs {
                "Příprava navigace…"
            } else {
                "Preparing directions…"
            }
        } else if w.is_none() {
            if self.core.walking() {
                if cs {
                    "Jdi směrem ke značce"
                } else {
                    "Walk toward the marker"
                }
            } else if cs {
                "Vjeď na ulici a ukáže se cesta"
            } else {
                "Drive onto a street to see the way"
            }
        } else if let Some(t) = next {
            match (t.kind, cs) {
                (TurnKind::Left, false) => "Turn left",
                (TurnKind::Left, true) => "Odboč vlevo",
                (TurnKind::Right, false) => "Turn right",
                (TurnKind::Right, true) => "Odboč vpravo",
                (TurnKind::KeepLeft, false) => "Keep left",
                (TurnKind::KeepLeft, true) => "Drž se vlevo",
                (TurnKind::KeepRight, false) => "Keep right",
                (TurnKind::KeepRight, true) => "Drž se vpravo",
                (TurnKind::Back, false) => "Turn round",
                (TurnKind::Back, true) => "Otoč se",
                (TurnKind::Stairs, false) => "Take the stairs",
                (TurnKind::Stairs, true) => "Po schodech",
            }
        } else if final_approach {
            if cs { "Jdi směrem ke značce" } else { "Walk toward the marker" }
        } else if w.is_some_and(|w| w.reached()) {
            if cs {
                "Cíl je před tebou"
            } else {
                "Destination ahead"
            }
        } else if cs {
            "Jeď dál"
        } else {
            "Keep going"
        };
        let remaining = w.filter(|way| way.reached())
            .map(|way| (way.line().length() - self.core.station()).max(0.));
        let arrow = match next.map(|turn| turn.kind) {
            Some(TurnKind::Left) => '↰',
            Some(TurnKind::Right) => '↱',
            Some(TurnKind::KeepLeft) => '↖',
            Some(TurnKind::KeepRight) => '↗',
            Some(TurnKind::Back) => '↶',
            Some(TurnKind::Stairs) => '↥',
            None if w.is_some() && remaining.is_none() => '↑',
            None => '◎',
        };
        write!(card[0], "{arrow} {instruction}").unwrap();
        let distance = if let Some(t) = next {
            if let (Some(row), Some(name)) = (card.get_mut(1), &t.onto) {
                write_guidance_label(row, name);
            }
            if let (Some(row), Some(rest)) = (card.get_mut(3), remaining) {
                if cs { row.push_str("zbývá "); }
                far(row, rest);
                if !cs { row.push_str(" to go"); }
            }
            Some(t.at - self.core.station())
        } else if final_approach {
            self.pin_distance
        } else {
            remaining
        };
        if let Some(d) = distance {
            card[0].push_str("  ");
            far(&mut card[0], d);
        }
        if let Some(row) = card.get_mut(2) {
            write_guidance_label(row, target.name);
        }
        &self.hud[..end]
    }
    #[allow(clippy::too_many_arguments)]
    pub fn update<'a>(
        &mut self,
        dt: f64,
        index: &Arc<MapIndex>,
        nav: &Navigation,
        coverage: &Coverage,
        ground: &impl Ground,
        actor: impl Into<Actor<'a>>,
        job: Option<[f64; 2]>,
        contact: Contact,
    ) {
        self.hold = None;
        let Actor{point:me,mode,game,..}=actor.into();
        let elapsed=game.elapsed;
        if self.arrival_notice.is_some_and(|n| elapsed>=n.until) {self.arrival_notice=None;}
        self.walk_contact = !matches!(contact, Contact::None);
        if let Err(e) = self.bind(index, nav) {
            self.hold = Some(e);
            return;
        }
        self.validate(nav);
        let count = if matches!(mode, Mode::Walking(_)) {
            nav.walk.count()
        } else {
            nav.drive.count()
        };
        let mut plans = 0;
        // Taking the cursor cancels it on arrival, a mode change, or a
        // missing target. Only a genuine generator yield retains it.
        let mut previous = self.search.take();
        let result = self.core.update_sliced(
            dt,
            mode,
            me,
            job,
            contact,
            count as usize,
            previous.is_some(),
            &mut |request| -> Result<Poll<Option<Way>>, Hold> {
                if !nav.metadata_ready() {
                    return Err(Hold::Unready {
                        reason: "route metadata preparing",
                    });
                }
                match request {
                    Request::Drive { from, goal } => {
                        drop(previous.take());
                        plans += 1;
                        match drive::directions(nav, coverage, from, goal) {
                            drive::Reply::Ready { way, .. } => {
                                Ok(Poll::Ready(Some(Way::Drive(way.into_actual()))))
                            }
                            drive::Reply::NoRoute { .. } => Ok(Poll::Ready(None)),
                            drive::Reply::Missing { tile, .. } => Err(Hold::Missing { tile }),
                            drive::Reply::Outside { .. } => Err(Hold::Outside),
                            drive::Reply::Error { kind, reason, .. } => Err(if kind == "limit" {
                                Hold::Limit { reason }
                            } else {
                                Hold::Invalid { reason }
                            }),
                        }
                    }
                    Request::Walk { goal, .. } => {
                        let spot = WalkSpot { x: goal[0], y: goal[1], level: None };
                        self.search = previous.take();
                        let Some(reply) = walk::advance_from(&mut self.search, nav, coverage, ground, walk::Origin::Guidance(game),
                            spot, &mut walk::slice_clock()) else { return Ok(Poll::Pending) };
                        plans += 1;
                        match reply {
                            walk::Reply::Ready { way, .. } => Ok(Poll::Ready(Some(Way::Walk(way.into_actual())))),
                            walk::Reply::NoRoute { .. } => Ok(Poll::Ready(None)),
                            walk::Reply::Missing { tile, .. } => Err(Hold::Missing { tile }),
                            walk::Reply::Outside { .. } => Err(Hold::Outside),
                            walk::Reply::Unready { reason, .. } => Err(Hold::Unready { reason }),
                            walk::Reply::Error { kind, reason, .. } => Err(if kind == "limit" {
                                Hold::Limit { reason }
                            } else {
                                Hold::Invalid { reason }
                            }),
                        }
                    }
                }
            },
        );
        self.finish_update(result,plans,me,elapsed);
    }
    fn finish_update(&mut self, result: Result<Option<satnav::Arrival>,Hold>, plans: u64, me: [f64;2], elapsed: f64) {
        // A completed replacement or a dropped way invalidates the
        // previous card. A pending walk can still retain its old turn.
        if result.is_ok() && (plans != 0 || self.core.way().is_none()) {
            self.spoken_turn = None;
        }
        self.plans = self.plans.saturating_add(plans);
        // Same immutable update input as the plan/progress, never a later UI
        // lookup, new ground query or guessed endpoint-to-pin connector.
        self.pin_distance = self.core.target().map(|t|(t.point[0]-me[0]).hypot(t.point[1]-me[1])).filter(|d|d.is_finite());
        match result {
            Ok(Some(a)) => {
                self.arrived(a,elapsed);
            }
            Ok(None) => {}
            Err(e) => self.hold = Some(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_app::persistence::preferences::Lang;
    use sop_core::{network::{RawStreetEdge,WalkGraph},routing::{SearchLimits,WalkingSearch,WalkingStep}};
    #[test]
    fn crowded_card_keeps_the_goal_and_clears_unpublished_speech() {
        let mut state = State::default();
        let name = format!("{} · Háje", "Ř".repeat(70));
        state.core.pick(Some(Goal::new([400., 0.], name.clone()).unwrap()));
        let mut base = vec!["radio".to_owned(); 14];
        let rows = state.rows(&base, Lang::Cs);
        assert_eq!(&rows[..14], &base[..]);
        assert!(rows[16].ends_with("... · Háje"));
        assert_eq!(state.goal().unwrap().name(), name);
        base[1] = format!("{}   H OVLÁDÁNÍ", "Ř".repeat(65));
        base.push("extra".into());
        let rows = state.rows(&base, Lang::Cs);
        assert_eq!(&rows[..15], &base[..]);
        assert_eq!(rows[15], "◎ Nasedni do auta a ukáže se cesta");
        assert!(rows[16].is_empty());
        assert!(rows[17].ends_with("... · Háje"));
        base.resize(17, "radio".into());
        let rows = state.rows(&base, Lang::En);
        assert_eq!(&rows[..17], &base[..]);
        assert_eq!(rows[17], "◎ Get in a car to see the way");
        state.spoken_turn = Some((1, 2));
        base.push("last".into());
        assert_eq!(state.rows(&base, Lang::Cs), &base[..]);
        assert_eq!(state.spoken_turn(), None);
        base.truncate(14);
        base[1] = "🚋".repeat(65);
        assert_eq!(state.rows(&base, Lang::En), &base[..]);
        assert!(state.hud.iter().all(|row| row.capacity() <= 256));
    }

    #[test]
    fn hidden_job_never_claims_crowded_street_rows_or_speech() {
        let mut state = State::default();
        let base = vec!["radio".to_owned(); 15];
        let job = [400., 0.];
        state.core.update(0., Mode::Other, [0., 0.], Some(job), Contact::None, 1,
            &mut |_| Ok::<_, Hold>(None)).unwrap();
        assert!(state.job());
        state.spoken_turn = Some((1, 2));
        assert_eq!(state.rows(&base, Lang::Cs), &base[..]);
        assert_eq!(state.spoken_turn(), None);
        state.core.pick(Some(Goal::new(job, "Anděl".into()).unwrap()));
        assert_eq!(state.rows(&base, Lang::Cs)[17], "Anděl");
        state.clear();
        assert!(state.core.quiet());
        assert_eq!(state.rows(&base, Lang::En), &base[..]);
    }

    #[test]
    fn guidance_preserves_long_street_endings_and_czech_marks() {
        let mut row = String::with_capacity(256);
        for n in [63, 64, 65] {
            let name = "🚋".repeat(n);
            write_guidance_label(&mut row, &name);
            assert_eq!(row.chars().count(), n.min(64));
            if n <= 64 { assert_eq!(row, name); }
            else { assert!(row.contains("...")); }
        }
        let name = format!("{}r\u{30c}{}u\u{30a}{}", "a".repeat(36), "b".repeat(10), "c".repeat(23));
        write_guidance_label(&mut row, &name);
        assert_eq!(row, format!("{}r\u{30c}...{}", "a".repeat(36), "c".repeat(23)));
        let name = format!("{}r\u{30c}{}", "a".repeat(36), "b".repeat(30));
        write_guidance_label(&mut row, &name);
        assert_eq!(row, format!("{}...{}", "a".repeat(36), "b".repeat(24)));
        let stem = format!("{} · {}", "Ž".repeat(65), "Ř".repeat(40));
        for end in [" východ 1", " východ 2"] {
            write_guidance_label(&mut row, &format!("{stem}{end}"));
            assert!(row.ends_with(end));
            assert_eq!(row.chars().count(), 64);
        }
        assert_eq!(row.capacity(), 256);
    }

    struct Street;
    impl Ground for Street {
        fn height(&self, _: f64, _: f64) -> f64 { 0. }
        fn solid(&self, _: f64, _: f64) -> bool { false }
    }

    fn street_fixture(edges: serde_json::Value) -> (Arc<MapIndex>, Coverage, Navigation) {
        let index = Arc::new(MapIndex::decode(br#"{"format":2,"area":"fixture","built":"job","size":[400,400],"origin":[0,0],"tile":400,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":400}}"#).unwrap());
        let coverage = Coverage::new(&index);
        let data = serde_json::to_vec(&serde_json::json!({
            "i":0,"j":0,"box":[0,0,400,400],"drive":edges,"walk":edges
        })).unwrap();
        let mut nav = Navigation::default();
        nav.reconcile_metadata(index.clone(), 1, &[TileId(0, 0)]).unwrap();
        let work = nav.next_metadata_work().unwrap().unwrap();
        assert_eq!(nav.complete_metadata(work.prepare(data)).unwrap(),
            crate::navigation::MetadataCompletion::Installed);
        assert!(nav.metadata_ready());
        (index, coverage, nav)
    }

    #[test]
    fn driving_card_advances_before_indicator_on_the_same_retained_line() {
        use sop_core::indicators::Side::{Left, Right};
        // Both junctions offer a straight alternative. Single lanes keep
        // the first approach axis-aligned for exact lead-distance checks.
        let (index, coverage, nav) = street_fixture(serde_json::json!([
            {"id":"a","u":"0","v":"1","pts":[[50,50],[200,50]],"hw":"residential","width":6,"oneway":true},
            {"id":"b","u":"1","v":"2","pts":[[200,50],[200,120]],"hw":"residential","width":6,"oneway":true,"name":"Říční"},
            {"id":"c","u":"1","v":"3","pts":[[200,50],[350,50]],"hw":"residential","width":6,"oneway":true},
            {"id":"d","u":"2","v":"4","pts":[[200,120],[350,120]],"hw":"residential","width":6,"oneway":true,"name":"Dlouhá"},
            {"id":"e","u":"2","v":"5","pts":[[200,120],[200,220]],"hw":"residential","width":6,"oneway":true}
        ]));
        let mut game = Game::default();
        game.driving = true;
        game.car.x = 50.;
        game.car.y = 50.;
        game.car.h = 0.;
        let mut state = State::default();
        state.pick(&index, &nav, Goal::new([340., 120.], "Cíl".into()).unwrap()).unwrap();
        state.update(0., &index, &nav, &coverage, &Street, &game, None, Contact::None);
        let turns = state.drawn().unwrap().turns();
        assert_eq!(turns.len(), 2);
        let (left, right) = (turns[0].at, turns[1].at);
        let plan = state.plan_serial();
        let mut sample = |state: &mut State, at: f64| {
            let p = state.drawn().unwrap().line().at(at);
            game.car.x = p.x;
            game.car.y = p.y;
            game.car.h = p.ang;
            state.update(0., &index, &nav, &coverage, &Street, &game, None, Contact::None);
            assert_eq!(state.plan_serial(), plan);
            assert!((state.station() - at).abs() < 1e-8);
        };
        // Remain inside the driver's forward projection window.
        sample(&mut state, 50.);
        sample(&mut state, left - 40.);
        assert_eq!(state.signal(9.99), None);
        assert_eq!(state.signal(10.), Some(Left));
        sample(&mut state, left - 35.01);
        assert_eq!(state.signal(0.), None);
        sample(&mut state, left - 35.);
        assert_eq!(state.signal(0.), Some(Left));

        // Source card() and signal() deliberately use different cutoffs.
        // At 20 m/s the second turn is already within four seconds.
        for (past, street, turn, side) in [
            (1.99, "Říční", left, Left),
            (2., "Dlouhá", right, Left),
            (11.99, "Dlouhá", right, Left),
            (12., "Dlouhá", right, Right),
        ] {
            sample(&mut state, left + past);
            assert_eq!(state.signal(20.), Some(side));
            for (lang, arrow) in [(Lang::En, "↱ Turn right"), (Lang::Cs, "↱ Odboč vpravo")] {
                let rows = state.rows(&[], lang);
                assert_eq!(rows[1], street);
                assert_eq!(rows[2], "Cíl");
                if turn == right { assert!(rows[0].starts_with(arrow)); }
                else { assert!(rows[0].starts_with('↰')); }
                assert_eq!(state.spoken_turn(), Some((plan, turn.to_bits())));
                assert_eq!(state.signal(20.), Some(side));
            }
        }
        assert_eq!(state.signal(0.), None);
        state.pick(&index, &nav, Goal::new([320., 50.], "Nový cíl".into()).unwrap()).unwrap();
        assert!(state.drawn().is_none());
        assert_eq!(state.signal(20.), None);
        assert_eq!(state.spoken_turn(), None);
        assert_eq!(state.rows(&[], Lang::En),
            ["◎ Drive onto a street to see the way", "", "Nový cíl", ""]);
    }

    #[test]
    fn taxi_job_pin_override_quiet_radius_and_walking_exchange_share_one_card() {
        // Source satnav.ts pick/update/card. Feed native update both graphs
        // through a real metadata receipt, including the contact flag used
        // by the HUD independently of core's current target.
        let (index, coverage, nav) = street_fixture(serde_json::json!([
            {"id":"a","u":"0","v":"1","pts":[[50,50],[200,50]],"hw":"residential","width":6,"lanes":2},
            {"id":"b","u":"1","v":"2","pts":[[200,50],[200,200]],"hw":"residential","width":6,"lanes":2,"name":"Říční"},
            {"id":"c","u":"1","v":"3","pts":[[200,50],[350,50]],"hw":"residential","width":6,"lanes":2}
        ]));

        let mut game = Game::default();
        game.driving = true;
        game.car.x = 50.;
        game.car.y = 50.;
        game.car.h = 0.;
        let mut state = State::default();
        let update = |s: &mut State, game: &Game, y: f64, contact: Contact| {
            for _ in 0..8 {
                s.update(0., &index, &nav, &coverage, &Street, game, Some([200., y]), contact);
                assert!(s.hold.is_none(), "unexpected hold: {:?}", s.hold);
                if s.search.is_none() { break; }
            }
            assert!(s.search.is_none());
            assert_eq!(s.arrivals, 0);
            assert!(s.arrival_notice.is_none());
        };
        let base = ["TAXI".to_owned()];
        let hidden = |s: &mut State| {
            for lang in [Lang::En, Lang::Cs] {
                assert_eq!(s.rows(&base, lang), &base[..]);
                assert_eq!(s.spoken_turn(), None);
            }
        };
        let turn = |s: &mut State, destination: &str| {
            for (lang, instruction) in [(Lang::En, "↰ Turn left  "), (Lang::Cs, "↰ Odboč vlevo  ")] {
                let rows = s.rows(&base, lang);
                assert!(rows[1].starts_with(instruction));
                assert_eq!(rows[2], "Říční");
                assert_eq!(rows[3], destination);
                assert_eq!(s.spoken_turn().unwrap().0, s.plan_serial());
            }
        };

        update(&mut state, &game, 184., Contact::None);
        assert!(state.job());
        turn(&mut state, "");
        state.pick(&index, &nav, Goal::new([200., 164.], "Anděl".into()).unwrap()).unwrap();
        update(&mut state, &game, 184., Contact::None);
        assert!(!state.job());
        assert_eq!(state.target(), Some([200., 164.]));
        turn(&mut state, "Anděl");
        state.clear();
        assert_eq!(state.spoken_turn(), None);
        for y in [184., 189.] {
            update(&mut state, &game, y, Contact::None);
            assert!(state.core.quiet() && state.target().is_none());
            hidden(&mut state);
        }
        // Compare with the last accepted job, not the ignored 5 m sample.
        update(&mut state, &game, 190., Contact::None);
        assert!(state.job() && !state.core.quiet());
        assert_eq!(state.target(), Some([200., 190.]));
        turn(&mut state, "");

        game.driving = false;
        game.view = View::Eye;
        game.walker.x = 50.;
        game.walker.y = 50.;
        game.walker_support.level = Some(0);
        game.walker_support.height = Some(0.);
        update(&mut state, &game, 190., Contact::None);
        hidden(&mut state);
        update(&mut state, &game, 190., Contact::Approach);
        turn(&mut state, "");
        game.walker.x = 200.;
        game.walker.y = 190.;
        update(&mut state, &game, 190., Contact::Exchange);
        assert!(state.core.here());
        hidden(&mut state);
        // Inside the usual 7 m arrival radius, actual approach still wins.
        game.walker.y = 186.;
        update(&mut state, &game, 190., Contact::Approach);
        assert!(!state.core.here() && state.job());
        for (lang, head) in [(Lang::En, "◎ Destination ahead  10 m"), (Lang::Cs, "◎ Cíl je před tebou  10 m")] {
            assert_eq!(&state.rows(&base, lang)[1..], [head, "", "", ""]);
            assert_eq!(state.spoken_turn(), None);
        }
    }

    fn walking_turn(onto: &str) -> Way {
        let mut graph = WalkGraph::default();
        let edges: Vec<RawStreetEdge> = serde_json::from_value(serde_json::json!([
            {"id":"ab","u":"a","v":"b","pts":[[0.,0.],[100.,0.]],"hw":"footway","width":2},
            {"id":"bc","u":"b","v":"c","pts":[[100.,0.],[100.,100.]],"hw":"footway","width":2,"name":onto}
        ])).unwrap();
        let _batch = graph.add_batch(edges).unwrap();
        let spot = |x,y| WalkSpot { x, y, level:None };
        let mut search = WalkingSearch::new(spot(0.,0.), spot(100.,100.), SearchLimits::default()).unwrap();
        let WalkingStep::Complete(Some(way)) = search.resume(&graph,
            &mut |_,_| graph.edges().to_vec(), &mut |_,_,_| true, &mut || 0.).unwrap()
            else { panic!("expected connected walking path") };
        Way::Walk(way)
    }

    #[test]
    fn spoken_turn_follows_route_lifetime_between_card_publications() {
        let index = Arc::new(MapIndex::decode(br#"{"format":2,"area":"fixture","built":"walk","size":[250,250],"origin":[0,0],"tile":250,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":250}}"#).unwrap());
        let nav = Navigation::default();
        let walking = || Mode::Walking(WalkSpot { x: 0., y: 0., level: None });
        let old = Some((1, 100f64.to_bits()));
        let published = || {
            let mut state = State::default();
            state.pick(&index, &nav, Goal::new([100., 100.], "Anděl".into()).unwrap()).unwrap();
            let result = state.core.update(0., walking(), [0., 0.], None, Contact::None, 2,
                &mut |_| Ok::<_, Hold>(Some(walking_turn("Říční"))));
            assert!(matches!(result, Ok(None)));
            state.finish_update(result, 1, [0., 0.], 0.);
            assert_eq!(state.rows(&[], Lang::Cs)[1], "Říční");
            assert_eq!(state.spoken_turn(), old);
            state
        };

        let mut state = published();
        state.prepare(&index, &nav).unwrap();
        state.validate(&nav);
        assert!(state.core.way().is_some());
        assert_eq!(state.spoken_turn(), old);
        state.clear();
        assert_eq!(state.spoken_turn(), None);

        let new_goal = || Goal::new([150., 50.], "Háje".into()).unwrap();
        let mut state = published();
        state.pick(&index, &nav, new_goal()).unwrap();
        assert_eq!(state.spoken_turn(), None);
        let mut state = published();
        state.rebind(&index);
        assert_eq!(state.spoken_turn(), None);
        assert_eq!(state.goal().unwrap().name(), "Anděl");

        let mut state = published();
        let replacement = Navigation::default();
        let budget = replacement.drive.budget();
        let full = budget.reserve_memory(budget.limits().bytes - budget.usage().bytes).unwrap();
        assert!(matches!(state.pick(&index, &replacement, new_goal()), Err(Hold::Limit { .. })));
        assert_eq!(state.goal().unwrap().name(), "Anděl");
        assert_eq!(state.spoken_turn(), old);
        drop(full);
        state.prepare(&index, &replacement).unwrap();
        assert_eq!(state.spoken_turn(), None);

        // A pending continuation retains the published turn. A new line
        // can have the same station, but needs a fresh publication and ID.
        let mut state = published();
        let pending = state.core.update_sliced(0., walking(), [0., 0.], None, Contact::None, 2,
            true, &mut |_| Ok::<_, Hold>(Poll::Pending));
        assert!(matches!(pending, Ok(None)));
        state.finish_update(pending, 0, [0., 0.], 0.);
        assert_eq!(state.spoken_turn(), old);
        let ready = state.core.update_sliced(0., walking(), [0., 0.], None, Contact::None, 2,
            true, &mut |_| Ok::<_, Hold>(Poll::Ready(Some(walking_turn("Lidická")))));
        assert!(matches!(ready, Ok(None)));
        state.finish_update(ready, 1, [0., 0.], 0.);
        assert_eq!(state.spoken_turn(), None);
        assert_eq!(state.rows(&[], Lang::Cs)[1], "Lidická");
        assert_eq!(state.spoken_turn(), Some((2, 100f64.to_bits())));

        let stopped = state.core.update(0., Mode::Other, [0., 0.], None, Contact::None, 2,
            &mut |_| -> Result<Option<Way>, Hold> { panic!("unexpected plan") });
        assert!(matches!(stopped, Ok(None)));
        state.finish_update(stopped, 0, [0., 0.], 0.);
        assert!(state.core.way().is_none());
        assert_eq!(state.spoken_turn(), None);
    }

    #[test]
    fn crowded_turn_keeps_onto_goal_and_speech_in_both_languages() {
        let onto = format!("{} nábřeží 17", "Ř".repeat(65));
        let name = format!("{} vchod 2", "Ž".repeat(66));
        let mut state = State::default();
        state.core.pick(Some(Goal::new([100.,100.], name.clone()).unwrap()));
        let mut pending = Some(walking_turn(&onto));
        let start = WalkSpot { x: 0., y: 0., level: None };
        state.core.update(0., Mode::Walking(start), [0.,0.], None, Contact::None, 2,
            &mut |_| Ok::<_, Hold>(pending.take())).unwrap();
        let base = vec!["radio".to_owned(); 18];
        for (lang, head, total) in [
            (Lang::Cs, "↰ Odboč vlevo  100 m", "zbývá 200 m"),
            (Lang::En, "↰ Turn left  100 m", "200 m to go"),
        ] {
            for n in [14, 15, 16, 17, 18, 14] {
                let rows = state.rows(&base[..n], lang);
                assert_eq!(&rows[..n], &base[..n]);
                let card = &rows[n..];
                assert_eq!(card.len(), 18 - n);
                if n < 18 { assert_eq!(card[0], head); }
                if n < 17 { assert!(card[1].ends_with(" nábřeží 17")); }
                if n < 16 { assert!(card[2].ends_with(" vchod 2")); }
                if n == 14 { assert_eq!(card[3], total); }
                assert_eq!(state.spoken_turn(), (n < 18).then_some((0, 100f64.to_bits())));
            }
        }
        assert_eq!(state.goal().unwrap().name(), name);
        assert_eq!(state.core.way().unwrap().turns()[0].onto.as_deref(), Some(onto.as_str()));
    }

    #[test]
    fn distances_match_source_far_at_metric_boundaries_and_binary_ties() {
        let mut line = String::with_capacity(32);
        for (d, expected) in [(-1., "10 m"), (14.99, "10 m"), (15., "20 m"),
            (995., "1000 m"), (999., "1000 m"), (1000., "1.0 km"), (1050., "1.1 km"),
            (1150., "1.1 km"), (1250., "1.3 km"), (1350., "1.4 km"), (2250., "2.3 km"),
            (9750., "9.8 km")] {
            line.clear();
            far(&mut line, d);
            assert_eq!(line, expected);
        }
    }

    #[test]
    fn guidance_follows_the_walker_from_driver_release_until_seating() {
        for (n, side) in [(1, 1.), (2, -1.)] {
            let mut game = Game::default();
            game.view = View::Eye;
            game.driving = true;
            let door = sop_core::interaction::Door { n, side, front: 0.85, back: -0.29, real: true };
            assert!(game.boarding.exit(&game.car, door));
            for tick in 1..=36 {
                let events = game.boarding.update(&mut game.car, &mut game.walker,
                    1. / 60., 1., |_| false);
                assert_eq!(events.left.is_some(), tick == 10);
                if events.left.is_some() {
                    assert!(matches!(Actor::from(&game).mode, Mode::Driving(_)));
                    game.driving = false;
                }
                assert_eq!(game.boarding.active(), tick < 36);
                assert_eq!(matches!(Actor::from(&game).mode, Mode::Walking(_)), tick >= 10);
                assert!(!matches!(Actor::sample(&game, None, true).mode, Mode::Walking(_)));
                game.view = View::Overhead;
                assert!(!matches!(Actor::from(&game).mode, Mode::Walking(_)));
                game.view = View::Eye;
            }
            game.boarding.enter(&game.walker, door, false);
            assert!(matches!(Actor::from(&game).mode, Mode::Walking(_)));
            assert!(!walk::Origin::Query(&game).eligible());
        }
    }

    #[test]
    fn yielded_foot_guidance_survives_entry_but_not_stop_or_mode_loss() {
        use sop_core::boarding::{OutPhase, Play};
        let (index, coverage, nav) = street_fixture(serde_json::json!([
            {"id":"a","u":"0","v":"1","pts":[[30,50],[200,50]],"hw":"residential","width":6,"lanes":2}
        ]));
        let door = sop_core::interaction::Door { n: 1, side: 1., front: 0.85, back: -0.29, real: true };
        for action in ["enter", "overhead", "stop", "replace"] {
            let mut game = Game::default();
            game.view = View::Eye;
            game.driving = false;
            game.walker.x = 50.;
            game.walker.y = 50.;
            game.walker_support.level = Some(0);
            game.walker_support.height = Some(0.);
            game.boarding.play = Some(Play::Out { door, phase: OutPhase::Rise, t: 0.4 });
            let mut s = State::default();
            // The 17 m pin must not be credited at entry by the 25 m non-walk
            // predicate. Use a farther pin to isolate overhead cancellation.
            let x = if action == "enter" { 67. } else { 100. };
            s.pick(&index, &nav, Goal::new([x,50.], "Pin".into()).unwrap()).unwrap();
            s.validate(&nav);
            let mut clock = 0.;
            let mut cursor = None;
            let actor = Actor::from(&game);
            s.core.update_sliced(0., actor.mode, actor.point, None, Contact::None,
                nav.walk.count() as usize, false, &mut |request| {
                    let Request::Walk { goal, .. } = request else { panic!("expected walk") };
                    let pin = WalkSpot { x: goal[0], y: goal[1], level: None };
                    assert!(walk::advance_from(&mut cursor, &nav, &coverage, &Street,
                        walk::Origin::Guidance(&game), pin, &mut || { clock += 2.; clock }).is_none());
                    Ok::<_, Hold>(Poll::Pending)
                }).unwrap();
            assert!(cursor.is_some());
            s.search = cursor;
            // Exit completes before a normal interaction can begin entry.
            game.boarding.play = None;
            match action {
                "enter" => game.boarding.enter(&game.walker, door, false),
                "overhead" => game.view = View::Overhead,
                "stop" => s.clear(),
                _ => s.pick(&index, &nav, Goal::new([150.,50.], "New".into()).unwrap()).unwrap(),
            }
            if matches!(action, "replace" | "stop") { assert!(s.search.is_none()); }
            for _ in 0..8 {
                s.update(0., &index, &nav, &coverage, &Street, &game, None, Contact::None);
                assert!(s.hold.is_none());
                if s.search.is_none() { break; }
            }
            assert!(s.search.is_none());
            assert_eq!(s.arrivals, 0);
            match action {
                "enter" | "replace" => {
                    let end = if action == "enter" { x } else { 150. };
                    assert_eq!(s.core.way().unwrap().line().pts().last(), Some(&[end,50.]));
                }
                _ => {
                    assert!(s.core.way().is_none());
                    assert_eq!(s.core.target().is_none(), action == "stop");
                }
            }
        }
    }

    #[test]
    fn aircraft_and_passenger_eyes_never_plan_a_walk_from_the_stored_walker() {
        let mut game=Game::default();
        game.view=View::Eye;
        game.driving=false;
        assert!(matches!(Actor::from(&game).mode,Mode::Walking(_)));
        assert!(matches!(Actor::sample(&game,None,true).mode,Mode::Other));
        let air=Actor::sample(&game,Some(([200.,-50.],0.7)),false);
        assert!(matches!(air.mode,Mode::Other));
        assert_eq!((air.point,air.heading),([200.,-50.],0.7));
        game.walker_support.level=Some(sop_core::support::ROOFTOP);
        assert!(matches!(Actor::from(&game).mode,Mode::Other));
        game.driving=true;
        assert!(matches!(Actor::from(&game).mode,Mode::Driving(_)));
    }
    #[test]
    fn reached_walk_survives_metadata_growth_but_not_graph_replacement() {
        let mut nav = Navigation::default();
        let raw = |id: &str, y: f64| -> RawStreetEdge {
            serde_json::from_value(serde_json::json!({
                "id":id,"u":format!("{id}a"),"v":format!("{id}b"),
                "pts":[[0.,y],[100.,y]],"hw":"footway","width":2
            })).unwrap()
        };
        let _first = nav.walk.add_batch(vec![raw("route",0.)]).unwrap();
        let index = Arc::new(MapIndex::decode(br#"{"format":2,"area":"fixture","built":"walk","size":[250,250],"origin":[0,0],"tile":250,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":250}}"#).unwrap());
        let mut state = State::default();
        state.pick(&index,&nav,Goal::new([100.,0.],"End".into()).unwrap()).unwrap();
        let spot = |x| WalkSpot { x, y:0., level:None };
        let mut search = WalkingSearch::new(spot(0.),spot(100.),SearchLimits::default()).unwrap();
        let WalkingStep::Complete(Some(way)) = search.resume(&nav.walk,
            &mut |_,_| nav.walk.edges().to_vec(), &mut |_,_,_| true, &mut || 0.).unwrap()
            else { panic!("expected direct walking route") };
        assert!(way.reached());
        let mut pending = Some(Way::Walk(way));
        state.core.update(0.,Mode::Walking(spot(0.)),[0.,0.],None,Contact::None,
            nav.walk.count() as usize,&mut |_| Ok::<_,Hold>(pending.take())).unwrap();
        let _second = nav.walk.add_batch(vec![raw("unrelated",100.)]).unwrap();
        // Force the host's revision check on the same live graph.
        assert_ne!(state.revision,Some(nav.revision()));
        state.validate(&nav);
        for i in 1..=120 {
            let x = i as f64 / 10.;
            state.core.update(1./60.,Mode::Walking(spot(x)),[x,0.],None,Contact::None,
                nav.walk.count() as usize,&mut |_| -> Result<Option<Way>,Hold> {
                    panic!("reached walk replanned despite unchanged target and on-route actor")
                }).unwrap();
        }
        assert!((state.core.station()-12.).abs()<1e-8);
        assert_eq!(state.status()["nearest_path"], false);
        state.bind(&index,&Navigation::default()).unwrap();
        assert_eq!(state.status().get("nearest_path"), Some(&serde_json::Value::Null));
        assert!(state.core.way().is_none());
    }

    #[test]
    fn blocked_walk_card_retires_turn_and_switches_distance_at_source_boundaries() {
        // satnav.ts card(): the final street ends short of the selected pin.
        // Keep the same reached line, including its named turn, throughout.
        let mut graph = WalkGraph::default();
        let edges: Vec<RawStreetEdge> = serde_json::from_value(serde_json::json!([
            {"id":"ab","u":"a","v":"b","pts":[[0.,0.],[32.,0.]],"hw":"footway","width":2},
            {"id":"bc","u":"b","v":"c","pts":[[32.,0.],[32.,8.]],"hw":"footway","width":2,"name":"Říční"}
        ])).unwrap();
        let _batch = graph.add_batch(edges).unwrap();
        let spot = |[x, y]: [f64; 2]| WalkSpot { x, y, level: None };
        let start = [0., 0.];
        let pin = [45.5, 8.];
        let mut search = WalkingSearch::new(spot(start), spot(pin), SearchLimits::default()).unwrap();
        let WalkingStep::Complete(Some(way)) = search.resume(&graph,
            &mut |_, _| graph.edges().to_vec(), &mut |_, b, _| b != pin, &mut || 0.).unwrap()
            else { panic!("expected nearest footpath") };
        assert!(way.reached() && way.nearest_path());
        assert_eq!(way.line().length(), 40.);
        let mut state = State::default();
        state.core.pick(Some(Goal::new(pin, "Nádraží".into()).unwrap()));
        let mut pending = Some(Way::Walk(way));
        let mut advance = |state: &mut State, me, station| {
            let result = state.core.update(0., Mode::Walking(spot(me)), me, None, Contact::None, 2,
                &mut |_| Ok::<_, Hold>(Some(pending.take().expect("unexpected replan"))));
            assert!(matches!(result, Ok(None)));
            state.finish_update(result, u64::from(me == start), me, 0.);
            assert_eq!(state.core.station(), station);
        };
        advance(&mut state, start, 0.);
        advance(&mut state, [32., 1.75], 33.75);
        for (lang, head, total) in [
            (Lang::En, "↰ Turn left  10 m", "10 m to go"),
            (Lang::Cs, "↰ Odboč vlevo  10 m", "zbývá 10 m"),
        ] {
            let rows = state.rows(&[], lang);
            assert_eq!(rows, [head, "Říční", "Nádraží", total]);
            assert_eq!(state.spoken_turn(), Some((1, 32f64.to_bits())));
        }

        // At exactly two metres past the turn its street, total and
        // spoken ID must disappear. At four metres left still use rest.
        let ahead = ["◎ Destination ahead  10 m", "◎ Cíl je před tebou  10 m"];
        for (me, station, heads) in [
            ([32., 2.], 34., ahead),
            ([30., 4.], 36., ahead),
            ([30., 4.25], 36.25, ["◎ Walk toward the marker  20 m", "◎ Jdi směrem ke značce  20 m"]),
            // Stay beyond the nearest-path arrival radius while moving
            // from 7.25 m to exactly 7 m from the actual pin.
            ([38.25, 8.], 40., ["◎ Walk toward the marker  10 m", "◎ Jdi směrem ke značce  10 m"]),
            ([38.5, 8.], 40., ahead),
        ] {
            advance(&mut state, me, station);
            for (lang, head) in [(Lang::En, heads[0]), (Lang::Cs, heads[1])] {
                assert_eq!(state.rows(&[], lang), [head, "", "Nádraží", ""]);
                assert_eq!(state.spoken_turn(), None);
            }
        }
        assert_eq!(state.pin_distance, Some(7.));
        assert_eq!(state.arrivals, 0);
    }

    #[test]
    fn final_foot_card_uses_actual_pin_distance_and_core_arrival_notifies_once() {
        const { assert!(std::mem::size_of::<State>()+18*256+256 <= HEADER_BYTES); }
        let mut graph=WalkGraph::default();
        let raw:RawStreetEdge=serde_json::from_value(serde_json::json!({"id":"foot","u":"a","v":"b","pts":[[0.,0.],[100.,0.]],"hw":"footway","width":2})).unwrap();
        let _batch=graph.add_batch(vec![raw]).unwrap();
        let spot=|x,y|WalkSpot{x,y,level:None};
        let goal=[100.,19.];
        let mut search=WalkingSearch::new(spot(0.,0.),spot(goal[0],goal[1]),SearchLimits::default()).unwrap();
        let WalkingStep::Complete(Some(way))=search.resume(&graph,&mut|_,_|graph.edges().to_vec(),&mut|_,b,_|b[1]==0.,&mut||0.).unwrap() else {panic!("actual existing nearest-path search");};
        assert!(way.reached()&&way.nearest_path());
        assert_eq!(way.line().pts().last(),Some(&[100.,0.]));
        let mut state=State {walk_contact:true,..Default::default()};
        let mut pending=Some(Way::Walk(way));
        for x in [0.,20.,40.,60.,80.,98.] {
            let result=state.core.update(0.,Mode::Walking(spot(x,0.)),[x,0.],Some(goal),Contact::Approach,1,&mut|_|Ok::<_,Hold>(pending.take()));
            state.finish_update(result,0,[x,0.],10.);
            if x == 60. {
                let rows = state.rows(&[], Lang::En);
                assert_eq!(rows[0], "◎ Destination ahead  40 m");
                assert!(rows[3].is_empty());
                assert_eq!(state.rows(&[], Lang::Cs)[0], "◎ Cíl je před tebou  40 m");
                state.hold = Some(Hold::Outside);
                assert_eq!(state.rows(&[], Lang::En)[0], "◎ Preparing directions…");
                state.hold = None;
            }
        }
        assert!((state.core.station()-98.).abs()<1e-8);
        assert_eq!(state.status()["nearest_path"], true);
        assert!(state.pin_distance.unwrap()>19.);
        let before=state.status();
        let en=state.rows(&[],Lang::En);assert_eq!(en[0],"◎ Walk toward the marker  20 m");assert!(en[3].is_empty());
        let cs=state.rows(&[],Lang::Cs);assert_eq!(cs[0],"◎ Jdi směrem ke značce  20 m");
        assert_eq!(state.status(),before,"drawing cannot advance progress or the actual handoff");
        assert!(state.core.target().unwrap().job&&!state.core.here());
        assert_eq!(state.arrivals,0,"final approach is not a fabricated arrival");
        state.core.pick(Some(Goal::new([98.,0.],"Actual picked place".into()).unwrap()));
        let result=state.core.update(0.,Mode::Walking(spot(98.,0.)),[98.,0.],Some(goal),Contact::None,1,&mut|_|Ok::<_,Hold>(None));
        assert_eq!(result.as_ref().unwrap(),&Some(satnav::Arrival::Picked));
        state.finish_update(result,0,[98.,0.],10.);
        assert_eq!(state.notice(Lang::En,10.),Some("You have arrived"));
        assert_eq!(state.notice(Lang::Cs,10.),Some("Jsi v cíli"));
        assert_eq!(state.notice(Lang::En,12.6),None);
        let until=state.arrival_notice.unwrap().until;
        let result=state.core.update(0.,Mode::Other,[98.,0.],Some(goal),Contact::None,1,&mut|_|Ok::<_,Hold>(None));
        state.finish_update(result,0,[98.,0.],10.);
        assert_eq!(state.arrivals,1);assert_eq!(state.arrival_notice.unwrap().until,until,"paused/refresh cannot replay or extend the event");
        #[cfg(not(target_arch="wasm32"))]
        {
            assert_eq!(state.take_arrival(Lang::Cs,10.), Some(("Jsi v cíli",satnav::Arrival::Picked,12.6)));
            assert_eq!(state.take_arrival(Lang::En,10.), None);
        }
        state.core.pick(Some(Goal::new(goal,"Actual blocked picked place".into()).unwrap()));
        let mut search=WalkingSearch::new(spot(98.,0.),spot(goal[0],goal[1]),SearchLimits::default()).unwrap();
        let WalkingStep::Complete(Some(way))=search.resume(&graph,&mut|_,_|graph.edges().to_vec(),&mut|_,b,_|b[1]==0.,&mut||0.).unwrap() else {panic!("actual nearest-path output");};
        let mut next=Some(Way::Walk(way));
        let result=state.core.update(0.,Mode::Walking(spot(98.,0.)),[98.,0.],None,Contact::None,1,&mut|_|Ok::<_,Hold>(next.take()));
        state.finish_update(result,0,[98.,0.],20.);
        let result=state.core.update(0.,Mode::Walking(spot(100.,0.)),[100.,0.],None,Contact::None,1,&mut|_|Ok::<_,Hold>(None));
        assert_eq!(result.as_ref().unwrap(),&Some(satnav::Arrival::NearestFootpath));
        state.finish_update(result,0,[100.,0.],20.);
        assert_eq!(state.notice(Lang::En,20.),Some("You reached the nearest footpath"));
        assert_eq!(state.notice(Lang::Cs,20.),Some("Jsi na nejbližší pěší cestě k cíli"));
        let index=Arc::new(MapIndex::decode(br#"{"format":2,"area":"fixture","built":"walk","size":[250,250],"origin":[0,0],"tile":250,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":250}}"#).unwrap());
        state.rebind(&index);
        assert!(state.notice(Lang::En,20.).is_none()&&state.pin_distance.is_none(),"new scene must not replay old arrival/pose data");
    }
}
