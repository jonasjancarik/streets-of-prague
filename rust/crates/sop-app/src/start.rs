//! View-model of the start screen. The home page asks what to play: Continue,
//! Free roam or Missions. Free roam opens the choices of a new game (from
//! src/startscreen.ts) with the camera first, Missions the duties on offer.
//! A host can apply every choice before its first scene publishes. The model
//! holds no storage, clock, world or save authority: the host reports the
//! saved-game card, applies the returned
//! [`Choice`] through its own owners and tells the screen when play begins.
//! Source rows a host cannot apply (a place it cannot move its start to,
//! graphics, or a character it cannot dress) stay visible with an explicit
//! gate, never an editable control without effect. Character opens the Source
//! picker (crate::character); Place offers the link, a random street (place.rs)
//! and the host's map pick (Source startmap.ts pickStart).
#[path = "start/place.rs"]
pub mod place;
use crate::{
    character::{self, Character, Picker},
    persistence::graphics::{Choice as Preset, Tier},
    persistence::preferences::{Lang, SourceView},
};
use sop_core::{season::Name as Season, weather::Kind};
use std::fmt::Write;

pub const ROWS: usize = 22;
pub const WIDTH: usize = 48;
/// Widest Source label shown here: Czech "Roční období" (12).
const LABEL: usize = 13;
/// Free roam has the most: the button, six choices and the way back.
const MAX_ITEMS: usize = 8;
const ITEM_ROW: usize = 6;
mod choices;
mod line9;
use sop_core::trams::line9::Departure;
mod beta;
pub use beta::BetaView;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Activate,
    Back,
}
/// Source startscreen.ts controls, in its order: the button(s), the game rows,
/// then the rows kept for any game, then the quiet sound/language toggles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Item {
    /// Continue on the home page. Start (new) game or Take the cab after it.
    Go,
    /// Home page: Free roam, with the choices of a new game.
    Fresh,
    Place,
    Season,
    Time,
    Weather,
    View,
    Character,
    Graphics,
    Sound,
    Language,
    Quit,
    /// Home page: Missions.
    Tram,
    Direction,
    Departure,
    Back,
}
/// What the start screen shows. Back always leads home.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Page {
    Home,
    FreeRoam,
    Missions,
}
impl Page {
    fn heading(self) -> &'static str {
        match self {
            Self::Home => "How do you want to play?",
            Self::FreeRoam => "Free roam",
            Self::Missions => "Missions",
        }
    }
}
/// Source TIMES (seconds since midnight), after "Now".
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Time {
    Now,
    Morning,
    Midday,
    Evening,
    Night,
}
const TIMES: [Time; 5] = [
    Time::Now,
    Time::Morning,
    Time::Midday,
    Time::Evening,
    Time::Night,
];
impl Time {
    /// Source `{ sec }`; None keeps "the time now".
    pub fn seconds(self) -> Option<f64> {
        match self {
            Self::Now => None,
            Self::Morning => Some(8. * 3600.),
            Self::Midday => Some(13. * 3600.),
            Self::Evening => Some(19. * 3600.),
            Self::Night => Some(1.5 * 3600.),
        }
    }
}
const SEASONS: [Season; 4] = [
    Season::Spring,
    Season::Summer,
    Season::Autumn,
    Season::Winter,
];
const KINDS: [Kind; 6] = sop_core::weather::KINDS;
/// The camera cards, from the farthest to the closest. The usual one is in
/// the middle.
const VIEWS: [SourceView; 3] = [SourceView::Overhead, SourceView::Third, SourceView::First];

/// Source season.ts seasonOfDay.
pub fn season_of_day(day: f64) -> Season {
    if !(60. ..335.).contains(&day) {
        Season::Winter
    } else if day < 152. {
        Season::Spring
    } else if day < 244. {
        Season::Summer
    } else {
        Season::Autumn
    }
}
/// Source season.ts seasonStartDay: today for today's season, else TYPICAL.
pub fn season_start_day(name: Season, today: f64) -> f64 {
    if name == season_of_day(today) {
        return today;
    }
    match name {
        Season::Spring => 110.,
        Season::Summer => 196.,
        Season::Autumn => 293.,
        Season::Winter => 15.,
    }
}

/// Where a new game begins (Source startscreen.ts PlaceChoice). A host that
/// cannot move its start keeps the row as a gate on Link or Default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// Source "Location from link" (native `--at`).
    Link,
    /// Source "Random street": this launch's draw from main.ts STARTS.
    Random,
    /// Source "Pick on the map": the spot the host's map returned (its name
    /// is the chip's label, Screen::spot).
    Map,
    /// The host's own fixed start; no random street or map pick is claimed.
    Default,
}
/// Source Place chip presses the host applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaceAction {
    /// The link's location again (the spot is forgotten, as in Source).
    Link,
    /// This launch's random street again (the spot is forgotten).
    Random,
    /// Open the map over the screen; the place changes only when the host
    /// reports a picked spot (Screen::set_spot).
    OpenMap,
}
/// Host-formatted card for the saved game (Source save.ts describe), per language.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Card {
    pub place: String,
    pub info: String,
    #[serde(skip)]
    pub look: Option<SavedLook>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavedLook {
    time: Time,
    weather: Kind,
    season: Option<Season>,
}

fn part(hour: u8) -> Time {
    match hour {
        5..=10 => Time::Morning,
        11..=16 => Time::Midday,
        17..=20 => Time::Evening,
        _ => Time::Night,
    }
}

impl SavedLook {
    /// main.ts savedLook. Read only the validated leaves, preserving opaque
    /// save fields and never advancing the player's weather generator.
    pub fn from_save(save: &crate::persistence::SaveData) -> Option<Self> {
        let kind = Kind::parse(save.field_value(&["weather", "kind"]).ok()??.as_str()?)?;
        let fixed = save.field_value(&["weather", "fixed"]).ok()??.as_bool()?;
        let season = save.field_value(&["season"]).ok()?.and_then(|v| v.as_f64()).map(season_of_day);
        Some(Self {
            time: part(((save.clock() % 86400.) / 3600.) as u8),
            weather: if fixed { kind } else { kind.automatic() },
            season,
        })
    }
}
/// The Source `saved`/`lost` inputs: read once, before the button can start.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Saved {
    /// No save profile for this run: nothing to continue, nothing overwritten.
    Off,
    /// The host is still reading the slot; the button waits for it.
    Reading,
    None,
    /// English and Czech cards.
    Found(Box<[Card; 2]>),
    /// Source `unreadable('auto')`: kept on disk, said so, not dropped.
    Lost,
    /// Host storage or map identity could not be read. No absence inferred.
    Unavailable,
}
/// Why Continue did not start (host's actual read/admission outcome).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Notice {
    None,
    ReadFailed,
    Unsupported,
}
/// What the host can apply before its first scene publishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Supports {
    /// Source clock.setTime / the time now.
    pub time: bool,
    /// Source season.set.
    pub season: bool,
    /// Source weather.begin with a host weather picture for every kind.
    pub weather: bool,
    /// The host can apply and remember the start camera.
    pub view: bool,
    /// The host persists the Source `character` pick and dresses its player
    /// in the chosen body before the game begins.
    pub character: bool,
    /// The host moves its held, unpublished start to a random street or a
    /// picked spot (on actual indexed ground) before the game begins.
    pub place: bool,
}
/// Fixed inputs at the moment the screen opens (Source StartOptions).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Open {
    pub lang: Lang,
    /// Source `now` label, hours and minutes of Prague civil time.
    pub now: [u8; 2],
    /// Source `season`: Prague day of the year (1..=365).
    pub today: f64,
    pub place: Place,
    pub view: SourceView,
    pub sound: bool,
    /// Source savedCharacter() (the main.ts `character` memory).
    pub character: Character,
    pub supports: Supports,
}
/// Source StartChoice for the fields a host applies.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct Choice {
    pub resume: bool,
    #[serde(skip_serializing_if="Option::is_none")]
    pub departure: Option<Departure>,
    /// Seconds since midnight, or None for the time now.
    pub time: Option<f64>,
    /// Day of the year to begin with (new game only; a save keeps its own).
    pub season_day: f64,
    pub weather: Kind,
    pub live: bool,
    pub view: SourceView,
    pub sound: bool,
    /// Where the new game begins (a saved game keeps its own place).
    pub place: Place,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Choosing,
    /// The button was pressed; the host is preparing the chosen game.
    Starting,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    BetaShown,
    Newsletter,
    Graphics(Preset),
    Ignored,
    Consumed,
    /// Begin this game once the host is ready (the button may come first).
    Start(Choice),
    /// Source language toggle: the host switches every panel and stores it.
    Language,
    /// Source `character.pick(c)`: the host stores it (saveCharacter) and
    /// dresses its player at once, as main.ts pickCharacter does.
    Character(Character),
    /// Source Place chip: the host moves its held start or opens its map.
    Place(PlaceAction),
    /// Leave the game from the home page.
    Quit,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct DisplayKey {
    lang: Lang,
    selected: u8,
    ready: bool,
    poster: bool,
    revision: u64,
}

pub struct Screen {
    roster: line9::Roster,
    software_graphics: bool,
    web_differs: bool,
    native_links: bool,
    link_result: Option<(crate::credits::Destination, bool)>,
    beta: beta::Beta,
    graphics: Option<(Preset, Tier)>,
    highlighted: Option<Preset>,
    requested: Option<Preset>,
    refused: bool,
    lang: Lang,
    open: bool,
    phase: Phase,
    saved: Saved,
    /// The home page offers Continue.
    resuming: bool,
    /// Free roam is open. An open mission is `roster.departure`.
    free: bool,
    notice: Notice,
    selected: u8,
    now: [u8; 2],
    day: f64,
    use_today: bool,
    place: Place,
    /// Source `opts.linkedStart`: the Link chip exists.
    linked: bool,
    /// Source `spot.name`: the picked spot, the Map chip's label.
    spot: Option<String>,
    time: Time,
    weather: Kind,
    report: Option<(f64,Kind)>,
    using_live: bool,
    condition_choices: [Option<&'static str>; 3],
    view: SourceView,
    sound: bool,
    character: Character,
    picker: Picker,
    expanded: Option<Item>,
    supports: Supports,
    /// Bumped on any state change; rows rebuild only when it or the key moves.
    state: u64,
    cache: Option<DisplayKey>,
    lines: [String; ROWS],
    revision: u64,
}
impl Default for Screen {
    fn default() -> Self {
        Self {
            roster: Default::default(),
            beta: beta::Beta::Off,
            software_graphics: false,
            web_differs: false,
            native_links: false,
            link_result: None,
            graphics: None,
            expanded: None,
            highlighted: None,
            requested: None,
            refused: false,
            lang: Lang::En,
            open: false,
            phase: Phase::Choosing,
            saved: Saved::Off,
            resuming: false,
            free: false,
            notice: Notice::None,
            selected: 0,
            now: [0; 2],
            day: 1.,
            use_today: true,
            place: Place::Default,
            linked: false,
            spot: None,
            time: Time::Now,
            weather: Kind::Clear,
            report: None,
            using_live: false,
            condition_choices: [None; 3],
            view: SourceView::Third,
            sound: true,
            character: None,
            picker: Picker::default(),
            supports: Supports {
                time: false,
                season: false,
                weather: false,
                view: false,
                character: false,
                place: false,
            },
            state: 0,
            cache: None,
            lines: std::array::from_fn(|_| String::with_capacity(WIDTH * 4)),
            revision: 0,
        }
    }
}
impl Screen {
    /// Source startscreen.ts show(). Now uses the same Prague hour printed
    /// in the menu. A resumed save without a date uses the selected day.
    pub fn poster_look(&self) -> (Time, Kind, Season) {
        let season = season_of_day(self.day);
        if self.resuming && let Saved::Found(cards) = &self.saved
            && let Some(look) = cards[0].look
        {
            return (look.time, look.weather, look.season.unwrap_or(season));
        }
        let time = if self.time == Time::Now { part(self.now[0]) } else { self.time };
        (time, self.weather, season)
    }
    /// Device status is independent of the selected quality. Re-evaluate on
    /// device replacement and invalidate the retained rows only on change.
    pub fn software_graphics(&mut self, software: bool) {
        if self.software_graphics != software {
            self.software_graphics = software;
            self.touch();
        }
    }
    pub fn enable_native_links(&mut self, differs: bool) {
        self.native_links = true;
        self.web_differs = differs;
        self.touch();
    }
    pub fn offers_link(&self, destination: crate::credits::Destination) -> bool {
        use crate::credits::Destination::*;
        self.native_links && self.open && self.phase == Phase::Choosing
            && !self.graphics_pending() && self.beta_note().is_none() && !self.picker.is_open()
            && match destination {
                Newsletter | Source => true,
                PublishedGame => self.web_differs,
                _ => false,
            }
    }
    pub fn report_link(&mut self, destination: crate::credits::Destination, opened: bool) {
        if self.offers_link(destination) {
            self.link_result = Some((destination, opened));
            self.touch();
        }
    }
    pub fn published_web_differs(&mut self, differs: bool) {
        if self.web_differs != differs {
            self.web_differs = differs;
            self.touch();
        }
    }
    /// Only the renderer can accept a preset. Never display an uncommitted
    /// choice as active, including after a resize or device loss.
    pub fn graphics_status(&mut self, choice: Preset, tier: Tier, pending: bool) {
        let accepted = Some((choice, tier));
        if self.graphics != accepted || (!pending && self.requested.is_some()) {
            self.graphics = accepted;
            if !pending && let Some(requested) = self.requested.take() {
                self.refused = requested != choice;
            }
            self.touch();
        }
    }
    pub fn graphics_pending(&self) -> bool {
        self.requested.is_some()
    }
    /// Source startScreen(): opens on the loading screen with these inputs.
    pub fn open(&mut self, o: Open, saved: Saved) {
        *self = Self {
            lang: o.lang,
            open: true,
            resuming: matches!(saved, Saved::Found(_)),
            saved,
            now: o.now,
            day: o.today,
            // Source: the link when there is one, else a random street. A
            // host that cannot move its start keeps its own (a gate).
            place: match (o.place, o.supports.place) {
                (Place::Link, _) => Place::Link,
                (_, true) => Place::Random,
                (_, false) => Place::Default,
            },
            linked: o.place == Place::Link,
            view: match o.view {
                SourceView::Vr => SourceView::Third,
                v => v,
            },
            sound: o.sound,
            character: o.character,
            supports: o.supports,
            lines: std::mem::take(&mut self.lines),
            revision: self.revision,
            state: self.state.wrapping_add(1),
            ..Self::default()
        };
    }
    /// Source startScreen keeps the civil Now label even for a linked
    /// clock. A linked date, unlike Today, must survive midnight unchanged.
    pub fn launch_choices(&mut self, date: Option<f64>, weather: Option<Kind>) {
        if self.supports.season && let Some(day) = date.filter(|&d| sop_core::season::Season::at(d).is_some()) {
            self.day = day;
            self.use_today = false;
        }
        if self.supports.weather && let Some(kind) = weather {
            self.weather = kind;
        }
        self.touch();
    }
    /// A report offers a separate choice after Clear. Its arrival never
    /// changes the selected weather or a choice already handed to the host.
    pub fn offer_live(&mut self, kind: Kind, today:f64) {
        if self.open && self.phase==Phase::Choosing && self.supports.weather && self.report.is_none() {
            self.report=Some((today,kind.automatic()));
            self.touch();
        }
    }
    fn live_today(&self,today:f64)->Option<Kind>{
        self.report.filter(|(day,_)|*day==today && self.day==today).map(|(_,kind)|kind)
    }
    /// Weather, month and hour choices in Source order. Reselecting the
    /// same chip is still a player choice. Now preserves a linked clock.
    pub fn condition_sources(&self, mut sources: [&'static str; 3]) -> [&'static str; 3] {
        for (i, choice) in self.condition_choices.iter().enumerate() {
            if let Some(value) = choice {
                if i == 2 && self.time == Time::Now && sources[i] == "link" { continue; }
                sources[i] = value;
            }
        }
        sources
    }
    fn expire_live(&mut self,today:f64) {
        if self.using_live && self.live_today(today).is_none(){
            self.using_live=false;
            self.condition_choices[0]=Some("default");
            self.weather=Kind::Clear;
            self.touch();
        }
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn resuming(&self) -> bool {
        self.resuming
    }
    pub fn saved(&self) -> &Saved {
        &self.saved
    }
    pub fn page(&self) -> Page {
        if self.departure().is_some() {
            Page::Missions
        } else if self.free {
            Page::FreeRoam
        } else {
            Page::Home
        }
    }
    /// The camera of the new game while its three cards are on the screen.
    pub fn camera_cards(&self) -> Option<usize> {
        (self.open && self.phase == Phase::Choosing && self.page() == Page::FreeRoam)
            .then(|| VIEWS.iter().position(|v| *v == self.view).unwrap_or(1))
    }
    fn go_home(&mut self, focus: Item) {
        self.roster.close();
        self.free = false;
        self.resuming = matches!(self.saved, Saved::Found(_));
        self.notice = Notice::None;
        self.expanded = None;
        let (items, n) = self.items_visible();
        self.selected = items[..n].iter().position(|i| *i == focus).unwrap_or(0) as u8;
        self.touch();
    }
    pub fn notice(&self) -> Notice {
        self.notice
    }
    /// Shortcuts are hit only on the exact footer written by this panel.
    pub fn pointer_footer(&self,row:usize)->Option<&str>{
        (self.open&&self.phase==Phase::Choosing&&self.cache.is_some()&&if self.picker.is_open()&&self.cache.is_some_and(|k|k.poster){row==5}else{row==ROWS-2||row==ROWS-1}).then(||self.lines[row].as_str())
    }
    pub fn pointer_identity(&self,item:usize)->Option<u64>{
        if self.beta_note().is_some(){return self.beta_id(item);}
        if let Some(id)=self.chip_identity(item){return Some(id);}
        if self.picker.is_open(){return (item<=character::COUNT+1).then_some(64+item as u64);}
        let (items,n)=self.items_visible();(item<n).then(||items[item] as u64)
    }
    pub fn pointer_item(&self,row:usize)->Option<usize>{
        if !self.open||self.phase!=Phase::Choosing||self.cache.is_none(){return None;}
        if self.beta_note().is_some(){return self.beta_item(row);}
        if self.picker.is_open(){return if self.cache.is_some_and(|k|k.poster){(row==3).then_some(character::COUNT+1)}else{row.checked_sub(3).filter(|i|*i<=character::COUNT+1)};}
        self.choice_row(row)
    }
    pub fn pointer_focus(&mut self,item:usize)->bool{
        if !self.open||self.phase!=Phase::Choosing{return false;}
        if self.beta_note().is_some(){return self.beta_focus(item);}
        if self.picker.is_open(){
            let changed=self.picker.pointer_focus(item);if changed{self.touch();}return changed;
        }
        if item>=self.items_visible().1||usize::from(self.selected)==item{return false;}
        self.selected=item as u8;self.touch();true
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn language(&self) -> Lang {
        self.lang
    }
    pub fn view(&self) -> SourceView {
        self.view
    }
    /// The Character row's pick (Source main.ts `character`).
    pub fn character(&self) -> Character {
        self.character
    }
    pub fn picker_open(&self) -> bool {
        self.picker.is_open()
    }
    /// The Place row's pick (Source `place`).
    pub fn place(&self) -> Place {
        self.place
    }
    /// Source `spot.name` while a picked spot exists.
    pub fn spot(&self) -> Option<&str> {
        self.spot.as_deref()
    }
    /// Source pickStart resolved with a spot: it is the place now, named.
    /// Ignored once the button was pressed or when the host has no places.
    pub fn set_spot(&mut self, name: &str) {
        if !self.open || self.phase != Phase::Choosing || !self.supports.place {
            return;
        }
        self.place = Place::Map;
        self.spot = Some(name.to_owned());
        self.touch();
    }
    /// The host found it cannot move its start after all (no map bounds):
    /// the row becomes the gate on the start it really has.
    pub fn withdraw_place(&mut self) {
        if !self.supports.place {
            return;
        }
        self.supports.place = false;
        self.place = if self.linked {
            Place::Link
        } else {
            Place::Default
        };
        self.spot = None;
        self.touch();
    }
    /// Source Place chips, in order: the link (when there is one), Random
    /// street, then Pick on the map (labelled with the spot once picked).
    fn place_chips(&self) -> ([Place; 3], usize) {
        if self.linked {
            ([Place::Link, Place::Random, Place::Map], 3)
        } else {
            ([Place::Random, Place::Map, Place::Map], 2)
        }
    }
    /// Source pickCharacter's dialog while it is over the screen, for hosts
    /// that draw its pictures.
    pub fn picker(&self) -> Option<&Picker> {
        (self.open && self.phase == Phase::Choosing && self.picker.is_open())
            .then_some(&self.picker)
    }
    pub fn selected(&self) -> Item {
        let (items, n) = self.items_visible();
        items[usize::from(self.selected).min(n - 1)]
    }
    fn touch(&mut self) {
        self.state = self.state.wrapping_add(1);
    }
    pub fn set_language(&mut self, lang: Lang) {
        if self.lang != lang {
            self.lang = lang;
            self.touch();
        }
    }
    /// The host's slot read finished (Source reads it before the screen).
    pub fn saved_read(&mut self, saved: Saved) {
        if self.phase != Phase::Choosing || !matches!(self.saved, Saved::Reading) {
            return;
        }
        self.saved = saved;
        // Continue takes the first place on the home page. Keep the focus on
        // a row that someone already moved to. The other pages only find a
        // Continue on the way back.
        if self.page() == Page::Home && matches!(self.saved, Saved::Found(_)) {
            self.resuming = true;
            self.expanded = None;
            self.selected += u8::from(self.selected > 0);
        }
        self.touch();
    }
    /// Continue could not begin: the saved game stays on disk, the screen
    /// comes back with the new-game choices, as for a save it cannot open.
    pub fn continue_failed(&mut self, notice: Notice) {
        if !self.open {
            return;
        }
        self.phase = Phase::Choosing;
        self.expanded=None;
        self.resuming = false;
        self.free = true;
        self.notice = notice;
        self.selected = 0;
        self.touch();
    }
    /// The chosen game is playing (or a whole scene replaced this one).
    pub fn close(&mut self) {
        if self.open {
            self.open = false;
            self.expanded=None;
            self.touch();
        }
    }
    fn items_visible(&self) -> ([Item; MAX_ITEMS], usize) {
        use Item::*;
        let list: &[Item] = match (self.page(), self.resuming, self.roster.offered) {
            (Page::Home, true, true) => &[Go, Fresh, Tram, Graphics, Sound, Language, Quit],
            (Page::Home, true, false) => &[Go, Fresh, Graphics, Sound, Language, Quit],
            (Page::Home, false, true) => &[Fresh, Tram, Graphics, Sound, Language, Quit],
            (Page::Home, false, false) => &[Fresh, Graphics, Sound, Language, Quit],
            (Page::FreeRoam, ..) => &[Go, View, Place, Time, Season, Weather, Character, Back],
            (Page::Missions, ..) => &[Go, Direction, Departure, Season, Weather, Back],
        };
        let mut out = [Go; MAX_ITEMS];
        out[..list.len()].copy_from_slice(list);
        (out, list.len())
    }
    /// Whether the button can start now (Source: never before the slot is known).
    fn can_go(&self) -> bool {
        !matches!(self.saved, Saved::Reading)
    }
    fn editable(&self, item: Item) -> bool {
        match item {
            Item::Go => self.can_go(),
            Item::Fresh | Item::Sound | Item::Language | Item::Quit | Item::Tram | Item::Direction | Item::Departure | Item::Back => true,
            Item::Season => self.supports.season,
            Item::Time => self.supports.time,
            Item::Weather => self.supports.weather,
            Item::View => self.supports.view,
            Item::Character => self.supports.character,
            Item::Place => self.supports.place,
            Item::Graphics => self.graphics.is_some(),
        }
    }
    /// One key. `today` is Prague's day of the year now (Source pragueToday()).
    pub fn input(&mut self, key: Key, today: f64) -> Action {
        if !self.open {
            return Action::Ignored;
        }
        if self.phase != Phase::Choosing || self.graphics_pending() {
            return Action::Consumed;
        }
        if self.beta_note().is_some(){return self.beta_input(key,today);}
        if self.link_result.take().is_some() { self.touch(); }
        self.expire_live(today);
        if self.expanded.take().is_some(){
            self.touch();
            if key==Key::Back{return Action::Consumed;}
        }
        if self.picker.is_open() {
            return self.picker_input(key);
        }
        let (items, n) = self.items_visible();
        let n = n as u8;
        let step: i8 = match key {
            Key::Up | Key::Down => {
                self.highlighted = None;
                self.refused = false;
                self.selected = if key == Key::Down {
                    (self.selected + 1) % n
                } else {
                    (self.selected.min(n - 1) + n - 1) % n
                };
                self.touch();
                return Action::Consumed;
            }
            Key::Back => {
                if self.highlighted.take().is_some() {
                    self.touch();
                    return Action::Consumed;
                }
                match self.page() {
                    Page::Home => {}
                    Page::FreeRoam => self.go_home(Item::Fresh),
                    Page::Missions => self.go_home(Item::Tram),
                }
                return Action::Consumed;
            }
            Key::Left => -1,
            Key::Right => 1,
            Key::Activate => 0,
        };
        let mut item = items[usize::from(self.selected.min(n - 1))];
        // The focus rests on Start. The cards beside it still turn with the
        // arrows, so the camera is one press away.
        if item == Item::Go && step != 0 && self.page() == Page::FreeRoam {
            item = Item::View;
        }
        if !self.editable(item) {
            return Action::Consumed;
        }
        self.choose(item,step,None,today)
    }
    fn choose(&mut self,item:Item,step:i8,chip:Option<usize>,today:f64)->Action{
        match item {
            Item::Graphics => {
                let choices = &crate::settings::AUTO_CHOICES;
                let current = self.graphics.unwrap().0;
                let at = choices.iter().position(|&p| p == self.highlighted.unwrap_or(current));
                if step != 0 {
                    self.highlighted = Some(choices[cycle(at, step, choices.len())]);
                    self.refused = false;
                    self.touch();
                    return Action::Consumed;
                }
                let highlighted=self.highlighted.take();
                let next = chip.map(|i|choices[i]).or(highlighted).unwrap_or_else(|| crate::settings::next_graphics_choice(current));
                if next == current {
                    self.touch();
                    return Action::Consumed;
                }
                self.requested = Some(next);
                self.refused = false;
                self.touch();
                return Action::Graphics(next);
            }
            Item::Go if step == 0 => return self.go(today),
            Item::Tram if step==0 => self.open_line9(None),
            Item::Back if step==0 => {
                let from = if self.free { Item::Fresh } else { Item::Tram };
                self.go_home(from);
            }
            Item::Quit if step==0 => return Action::Quit,
            Item::Direction | Item::Departure => self.change_service(item,step,chip),
            // Source: pressing the map chip opens the map; Enter on the row
            // does the same (the chip most worth a press). Arrows walk the
            // chips; Link and Random apply at once and forget the spot.
            Item::Place => {
                let (chips, n) = self.place_chips();
                let at = chips[..n].iter().position(|p| *p == self.place);
                let next = chip.map(|i|chips[i]).unwrap_or_else(|| match step {
                    0 => Place::Map,
                    _ => chips[cycle(at, step, n)],
                });
                if next == Place::Map {
                    return Action::Place(PlaceAction::OpenMap);
                }
                if next == self.place {
                    return Action::Consumed;
                }
                self.place = next;
                self.spot = None;
                self.touch();
                return Action::Place(if next == Place::Link {
                    PlaceAction::Link
                } else {
                    PlaceAction::Random
                });
            }
            Item::Fresh if step == 0 => {
                self.free = true;
                self.resuming = false;
                self.notice = Notice::None;
                self.selected = 0;
            }
            Item::Season => {
                let at = SEASONS.iter().position(|s| *s == season_of_day(self.day));
                let next = SEASONS[chip.unwrap_or_else(||cycle(at, step, SEASONS.len()))];
                // Source: the season's start day, today for today's season.
                self.condition_choices[1]=Some("player");
                self.day = season_start_day(next, today);
                self.use_today = next == season_of_day(today);
                self.expire_live(today);
            }
            Item::Time => {
                let at = TIMES.iter().position(|t| *t == self.time);
                self.condition_choices[2]=Some("player");
                self.time = TIMES[chip.unwrap_or_else(||cycle(at, step, TIMES.len()))];
            }
            Item::Weather => {
                let report=self.live_today(today);
                let at=KINDS.iter().position(|k|*k==self.weather)
                    .map(|i|if self.using_live {1} else {i+usize::from(i>0 && report.is_some())});
                let next=chip.unwrap_or_else(||cycle(at,step,KINDS.len()+usize::from(report.is_some())));
                self.condition_choices[0]=Some("player");
                self.using_live=next==1 && report.is_some();
                self.weather=if self.using_live { report.expect("available live choice") }
                    else { KINDS[next-usize::from(next>1 && report.is_some())] };
            }
            Item::View => {
                let at = VIEWS.iter().position(|v| *v == self.view);
                self.view = VIEWS[chip.unwrap_or_else(||cycle(at, step, VIEWS.len()))];
            }
            // Source Random chip: someone new each game, told on at once.
            Item::Character if step < 0 => {
                self.character = None;
                self.touch();
                return Action::Character(None);
            }
            // Source "Choose someone": the picker over the start screen.
            Item::Character => self.picker.open(self.character),
            Item::Sound if step == 0 => self.sound = !self.sound,
            Item::Language if step == 0 => return Action::Language,
            _ => return Action::Consumed,
        }
        self.touch();
        Action::Consumed
    }
    /// The picker is modal: arrows move, Enter clicks, Esc/B closes it.
    fn picker_input(&mut self, key: Key) -> Action {
        let key = match key {
            Key::Up => character::Key::Up,
            Key::Down => character::Key::Down,
            Key::Activate => character::Key::Activate,
            Key::Back => character::Key::Back,
            Key::Left | Key::Right => return Action::Consumed,
        };
        let outcome = self.picker.input(key);
        self.touch();
        match outcome {
            character::Outcome::Chose(c) => {
                self.character = c;
                Action::Character(c)
            }
            character::Outcome::Closed | character::Outcome::Consumed => Action::Consumed,
        }
    }
    fn press(&mut self, today: f64) -> Choice {
        self.expire_live(today);
        self.phase = Phase::Starting;
        self.notice = Notice::None;
        self.touch();
        Choice {
            resume: self.resuming,
            departure: self.departure(),
            time: if let Some(dep)=self.departure() {
                Some(dep.clock_start())
            } else if self.resuming {
                None
            } else {
                self.time.seconds()
            },
            season_day: if self.use_today { today } else { self.day },
            weather: self.weather,
            live: !self.resuming && self.using_live && self.live_today(today).is_some(),
            view: if self.departure().is_some(){SourceView::First}else{self.view},
            sound: self.sound,
            place: self.place,
        }
    }
    fn go_label(&self) -> &'static str {
        if self.departure().is_some() { "Take the cab" } else if self.resuming {
            "Continue"
        } else if matches!(self.saved, Saved::Found(_)) {
            "Start new game"
        } else {
            "Start game"
        }
    }
    /// English label key and value for one item.
    fn cell(&self, item: Item) -> (&'static str, Value) {
        match item {
            Item::Go => ("", Value::Text(self.go_label())),
            Item::Fresh => ("Free roam", Value::Text("Go anywhere, on foot or by car")),
            Item::Tram => ("Missions",Value::Text("Drive tram 9 across the city")),
            Item::Back => ("",Value::Text("Back")),
            Item::Quit => ("",Value::Text("Quit")),
            Item::Direction => ("Direction",Value::Text(self.departure().unwrap().direction.destination())),
            Item::Departure => ("Departure",Value::Minute(self.departure().unwrap().minute)),
            Item::Place => (
                "Place",
                match self.place {
                    Place::Link => Value::Text("Location from link"),
                    Place::Random => Value::Text("Random street"),
                    Place::Map if self.spot.is_some() => Value::Spot,
                    Place::Map => Value::Text("Pick on the map"),
                    Place::Default => Value::Text("Default start"),
                },
            ),
            Item::Season => ("Season", Value::Text(season_label(season_of_day(self.day)))),
            Item::Time => (
                "Time",
                match self.time {
                    Time::Now => Value::Now,
                    Time::Morning => Value::Text("Morning"),
                    Time::Midday => Value::Text("Midday"),
                    Time::Evening => Value::Text("Evening"),
                    Time::Night => Value::Text("Night"),
                },
            ),
            Item::Weather => ("Weather", Value::Weather(self.weather)),
            Item::View => (
                "Camera",
                Value::Text(match self.view {
                    SourceView::Overhead => "From above",
                    SourceView::First => "First person",
                    _ => "Third person",
                }),
            ),
            // Source row summary: Random, or the pick's face and look.
            Item::Character if self.supports.character => (
                "Character",
                match self.character {
                    None => Value::Text("Random"),
                    Some(c) => Value::Text(character::look(Lang::En, c)),
                },
            ),
            Item::Graphics if self.graphics.is_some() => {
                let (choice, tier) = self.graphics.unwrap();
                ("Graphics", Value::Text(crate::settings::text(self.lang, crate::settings::preset_label(self.highlighted.unwrap_or(choice), tier))))
            }
            Item::Character | Item::Graphics => (
                if item == Item::Character {
                    "Character"
                } else {
                    "Graphics"
                },
                Value::Text("-"),
            ),
            Item::Sound => (
                "",
                Value::Text(if self.sound { "Sound on" } else { "Sound off" }),
            ),
            Item::Language => (
                "Language",
                Value::Text(if self.lang == Lang::En {
                    "Čeština"
                } else {
                    "English"
                }),
            ),
        }
    }
    /// Source `.ls-load`: a quiet line while loading, all there is once pressed.
    fn load(&self, ready: bool) -> &'static str {
        if self.phase == Phase::Starting || !ready {
            "Loading…"
        } else {
            ""
        }
    }
    fn message(&self) -> &'static str {
        if self.graphics_pending() { return "PREPARING GRAPHICS - ESC CANCEL"; }
        if self.highlighted.is_some() { return "ENTER APPLY GRAPHICS - ESC CANCEL"; }
        if self.refused && self.selected() == Item::Graphics { return "GRAPHICS UNCHANGED - TRY AGAIN"; }
        if self.phase == Phase::Starting {
            return "";
        }
        match self.notice {
            Notice::ReadFailed => return "COULD NOT READ THE SAVE",
            Notice::Unsupported => return "THIS SAVE IS NOT SUPPORTED YET",
            Notice::None => {}
        }
        let item = self.selected();
        match item {
            Item::Go if !self.can_go() => "GAME IS STILL GETTING READY",
            _ if self.departure().is_some() => "SEPARATE DUTY - YOUR SAVED GAME IS KEPT",
            Item::Place if !self.editable(item) => {
                "RANDOM STREET AND MAP PICK ARE NOT AVAILABLE YET"
            }
            Item::Place => "ENTER PICK ON THE MAP",
            Item::Season
            | Item::Time
            | Item::Weather
            | Item::View
            | Item::Character
            | Item::Graphics
                if !self.editable(item) =>
            {
                "NOT AVAILABLE IN THIS GAME YET"
            }
            Item::Go | Item::Fresh if matches!(self.saved, Saved::Off) => {
                "SAVING IS OFF FOR THIS RUN"
            }
            _ => "",
        }
    }
    /// The card (Source `.ls-saved`): shown for the saved game, and for a new
    /// game once its button was pressed.
    fn card(&self) -> Option<[String; 3]> {
        let t = |en| text(self.lang, en);
        if let Some(d)=self.departure() {return Some(self.line9_card(d))}
        if self.resuming {
            let Saved::Found(cards) = &self.saved else {
                return None;
            };
            let card = &cards[usize::from(self.lang == Lang::Cs)];
            return Some([
                t("Saved game").into(),
                card.place.clone(),
                card.info.clone(),
            ]);
        }
        if self.phase != Phase::Starting {
            return None;
        }
        let (a, b) = self.value_text(self.cell(Item::Place).1);
        let place = format!("{}{b}", t(a));
        let mut info = String::new();
        for (i, item) in [Item::Season, Item::Time, Item::Weather]
            .into_iter()
            .enumerate()
        {
            if i > 0 {
                info.push_str(" · ");
            }
            let (a, b) = self.value_text(self.cell(item).1);
            let _ = write!(info, "{}{}", t(a), b);
        }
        Some([t("New game").into(), place, info])
    }
    /// English key and formatted suffix; a picked spot is its own name.
    fn value_text(&self, value: Value) -> (&'static str, String) {
        match value {
            Value::Spot => ("", self.spot.clone().unwrap_or_default()),
            Value::Weather(k) if self.using_live => ("",format!("{}: {}",if self.lang==Lang::Cs{"Aktuálně"}else{"Live"},text(self.lang,weather_label(k)))),
            v => v.text(self.now),
        }
    }
    /// Localized label and value of one item, Source strings exactly.
    fn shown(&self, item: Item) -> (&'static str, String) {
        let (label, value) = self.cell(item);
        let (a, b) = self.value_text(value);
        let label = if label.is_empty() {
            ""
        } else {
            text(self.lang, label)
        };
        (label, format!("{}{b}", text(self.lang, a)))
    }
    /// Retained HUD text rows (glyph-safe forms of the same strings). Unchanged
    /// state returns the same storage without formatting.
    pub fn rows(&mut self, ready: bool) -> &[String] {self.rows_mode(ready,false)}
    /// Native graphical picker uses its portraits as the complete radio grid.
    /// The original full text roster remains available through rows().
    pub fn portrait_rows(&mut self,ready:bool)->&[String]{self.rows_mode(ready,true)}
    fn rows_mode(&mut self,ready:bool,poster:bool)->&[String]{
        let picker_rows=poster&&self.phase==Phase::Choosing&&self.picker.is_open();
        let count=if picker_rows{6}else{ROWS};
        let key = DisplayKey {
            lang: self.lang,
            selected: self.selected,
            ready,
            poster,
            revision: self.state,
        };
        if self.cache == Some(key) {
            return &self.lines[..count];
        }
        self.cache = Some(key);
        self.revision = self.revision.saturating_add(1);
        let mut lines = std::mem::take(&mut self.lines);
        for line in &mut lines {
            line.clear();
        }
        let t = |en| text(self.lang, en);
        if let Some(view)=self.beta_note(){
            self.beta_rows(&mut lines,view);
            self.lines=lines;
            return &self.lines;
        }
        if self.phase == Phase::Choosing && self.picker.is_open() {
            if picker_rows{self.picker.write_poster_rows(self.lang,&mut lines,WIDTH);}
            else{self.picker.write_rows(self.lang, &mut lines, WIDTH);}
            debug_assert!(lines.iter().all(|l| l.chars().count() <= WIDTH));
            self.lines = lines;
            return &self.lines[..count];
        }
        // Row 5 lies between the three save-card lines and the controls,
        // outside the wordmark, picker, beta note and footer hit regions.
        if let Some((destination, opened)) = self.link_result {
            let line = &mut lines[ITEM_ROW - 1];
            if opened {
                push_hud(line, match (self.lang,destination) {
                    (Lang::En,crate::credits::Destination::Newsletter) => "Choose News by email in your browser",
                    (Lang::Cs,crate::credits::Destination::Newsletter) => "V prohlížeči zvol Novinky e-mailem",
                    (Lang::En,_) => "Opening in your browser",
                    (Lang::Cs,_) => "Otevírám v prohlížeči",
                });
            } else {
                // Keep the address copyable in its original case.
                line.push_str(destination.url().trim_start_matches("https://"));
            }
        } else if self.software_graphics {
            push_hud(&mut lines[ITEM_ROW - 1], match self.lang {
                Lang::En => "Slow CPU rendering - update the graphics driver",
                Lang::Cs => "Pomalé kreslení na CPU - aktualizuj ovladač GPU",
            });
        } else if self.web_differs {
            push_hud(&mut lines[ITEM_ROW - 1], match self.lang {
                Lang::En => "Web version differs - F1 W U in game",
                Lang::Cs => "Webová verze se liší - ve hře F1 W U",
            });
        }
        let title = poster;
        if title {
            push_hud(&mut lines[0], t("Streets of Prague"));
            if self.phase == Phase::Choosing {
                push_hud(&mut lines[1], t(self.page().heading()));
            }
        }
        if let Some(card) = self.card() {
            for (line, text) in lines.iter_mut().skip(if title {2} else {0}).zip(&card) {
                push_hud(line, text);
            }
        }
        if let Some(message) = self.save_warning() {
            let (a, b) = wrap(message, WIDTH);
            push_hud(&mut lines[3], a);
            push_hud(&mut lines[4], b);
        }
        if self.phase == Phase::Choosing {
            let (items, n) = self.items_visible();
            let mut offset=0;
            for (i, item) in items[..n].iter().enumerate() {
                let line = &mut lines[ITEM_ROW + i+offset];
                line.push_str(if i == usize::from(self.selected) {
                    " - "
                } else {
                    "   "
                });
                let (label, value) = self.shown(*item);
                if !label.is_empty() {
                    push_hud(line, label);
                    for _ in label.chars().count()..LABEL {
                        line.push(' ');
                    }
                    line.push(' ');
                }
                push_hud(line, &value);
                if self.spread(*item) {
                    offset+=self.write_choices(*item,&mut lines[ITEM_ROW+i+offset+1..ROWS-2]);
                }
            }
        }
        if self.expanded.is_none(){
            push_hud(&mut lines[ROWS - 5], t(self.load(ready)));
            push_hud(&mut lines[ROWS - 4], t(self.message()));
        }
        if self.phase == Phase::Choosing {
            push_hud(
                &mut lines[ROWS - 3],
                if self.expanded.is_some(){t(self.load(ready))}else{t("UP DOWN SELECT - LEFT RIGHT CHANGE")},
            );
            push_hud(
                &mut lines[ROWS - 2],
                t(if self.expanded.is_some() {
                    "CLICK AN OPTION - ESC CLOSE"
                } else if self.page() != Page::Home {
                    "ENTER CHOOSE - ESC BACK"
                } else {
                    "ENTER CHOOSE"
                }),
            );
            lines[ROWS - 1].push_str(if self.lang == Lang::En {
                "L ČEŠTINA"
            } else {
                "L ENGLISH"
            });
            if self.offers_link(crate::credits::Destination::Newsletter) {
                lines[ROWS-1].push_str(match self.lang {
                    Lang::En => "  N NEWSLETTER  G GITHUB",
                    Lang::Cs => "  N NOVINKY  G GITHUB",
                });
                if self.web_differs { lines[ROWS-1].push_str("  B WEB"); }
            }
        }
        debug_assert!(lines.iter().all(|l| l.chars().count() <= WIDTH));
        self.lines = lines;
        &self.lines
    }
    fn save_warning(&self) -> Option<&'static str> {
        if self.phase != Phase::Choosing || self.page() != Page::Home { return None; }
        match self.saved {
            Saved::Lost => Some(text(self.lang, "The saved game from an earlier version can’t be opened.")),
            Saved::Unavailable => Some(text(self.lang, "COULD NOT READ THE SAVE")),
            _ => None,
        }
    }

    /// The same screen, localized and structured with Source's exact strings,
    /// for hosts that present it as widgets (browser) and for status.
    pub fn items(&self, ready: bool) -> Items {
        let t = |en| text(self.lang, en);
        let (visible, n) = self.items_visible();
        let beta=self.beta_note();
        let n=if beta.is_some(){0}else{n};
        Items {
            beta,
            page: self.page(),
            open: self.open,
            phase: self.phase,
            resuming: self.resuming,
            card: if beta.is_some(){None}else{self.card()},
            lost: self.save_warning(),
            items: visible[..n]
                .iter()
                .enumerate()
                .map(|(i, item)| {
                    let (label, value) = self.shown(*item);
                    ItemView {
                        item: *item,
                        label,
                        value,
                        selected: i == usize::from(self.selected),
                        editable: self.editable(*item),
                    }
                })
                .collect(),
            load: t(self.load(ready)),
            message: if beta.is_some(){""}else{t(self.message())},
            picker: self.picker.is_open().then(|| self.picker.view(self.lang)),
            place: self.place_view(),
        }
    }
    /// Source Place chips (labels in the screen's language), for widget hosts.
    fn place_view(&self) -> PlaceView {
        let (chips, n) = if self.supports.place {
            self.place_chips()
        } else {
            ([self.place; 3], 1)
        };
        PlaceView {
            place: self.place,
            spot: self.spot.clone(),
            editable: self.supports.place,
            chips: chips[..n]
                .iter()
                .map(|&p| ChipView {
                    place: p,
                    label: match p {
                        Place::Map => self
                            .spot
                            .clone()
                            .unwrap_or_else(|| text(self.lang, "Pick on the map").into()),
                        Place::Link => text(self.lang, "Location from link").into(),
                        Place::Random => text(self.lang, "Random street").into(),
                        Place::Default => text(self.lang, "Default start").into(),
                    },
                    pressed: p == self.place,
                })
                .collect(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct ChipView {
    pub place: Place,
    pub label: String,
    pub pressed: bool,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct PlaceView {
    pub place: Place,
    pub spot: Option<String>,
    pub editable: bool,
    pub chips: Vec<ChipView>,
}
#[derive(Clone, Copy, Debug)]
enum Value {
    Text(&'static str),
    Minute(u16),
    /// Source "Now {time}".
    Now,
    Weather(Kind),
    /// Source `spot.name` (Screen::value_text).
    Spot,
}
impl Value {
    /// English key to translate, then an already formatted suffix.
    fn text(self, now: [u8; 2]) -> (&'static str, String) {
        match self {
            Self::Text(s) => (s, String::new()),
            Self::Minute(m) => ("",line9::clock(m)),
            Self::Spot => ("", String::new()),
            Self::Now => ("Now", format!(" {:02}:{:02}", now[0], now[1])),
            Self::Weather(k) => (
                weather_label(k),
                // Source: `${t('Mist')} (beta)`.
                if k == Kind::Mist {
                    " (beta)".into()
                } else {
                    String::new()
                },
            ),
        }
    }
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct ItemView {
    pub item: Item,
    pub label: &'static str,
    pub value: String,
    pub selected: bool,
    /// False for a gate: the value is shown, never changed by this host.
    pub editable: bool,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Items {
    pub beta: Option<BetaView>,
    pub page: Page,
    pub open: bool,
    pub phase: Phase,
    pub resuming: bool,
    pub card: Option<[String; 3]>,
    pub lost: Option<&'static str>,
    pub items: Vec<ItemView>,
    pub load: &'static str,
    pub message: &'static str,
    /// Source pickCharacter's dialog, while open.
    pub picker: Option<character::PickerView>,
    /// Source Place chips and the picked spot.
    pub place: PlaceView,
}
fn cycle(at: Option<usize>, step: i8, len: usize) -> usize {
    match (at, step) {
        // Enter cycles like the next chip; arrows stop at the ends.
        (Some(i), 0) => (i + 1) % len,
        (Some(i), -1) => i.saturating_sub(1),
        (Some(i), _) => (i + 1).min(len - 1),
        (None, _) => 0,
    }
}
fn season_label(s: Season) -> &'static str {
    match s {
        Season::Spring => "Spring",
        Season::Summer => "Summer",
        Season::Autumn => "Autumn",
        Season::Winter => "Winter",
    }
}
fn weather_label(k: Kind) -> &'static str {
    match k {
        Kind::Clear => "Clear",
        Kind::Cloudy => "Cloudy",
        Kind::Rain => "Rain",
        Kind::Storm => "Thunderstorm",
        Kind::Mist => "Mist",
        Kind::Snow => "Snow",
    }
}
/// HUD glyphs are uppercase ASCII with Czech marks: write the glyph-safe
/// equivalents of Source punctuation the font has no shape for.
fn push_hud(line: &mut String, s: &str) {
    for c in s.chars() {
        match c {
            '…' => line.push_str("..."),
            '·' | '|' => line.push('-'),
            '’' => line.push('\''),
            '(' | ')' => {}
            c => line.push(c),
        }
    }
    let n = line.chars().count();
    if n > WIDTH {
        *line = line.chars().take(WIDTH).collect();
    }
}
/// Split at the last space that keeps the first part within `width`.
fn wrap(s: &str, width: usize) -> (&str, &str) {
    if s.chars().count() <= width {
        return (s, "");
    }
    let cut = s
        .char_indices()
        .take_while(|(i, _)| s[..*i].chars().count() <= width)
        .filter(|(_, c)| *c == ' ')
        .last()
        .map_or(s.len(), |(i, _)| i);
    (&s[..cut], s[cut..].trim_start())
}
/// Source cs.ts strings for Source labels; native status/hints beside them.
pub fn text(lang: Lang, en: &'static str) -> &'static str {
    if lang == Lang::En || en.is_empty() {
        return en;
    }
    match en {
        // Source startscreen.ts/startmap.ts Place strings, as cs.ts has them.
        "How do you want to play?" => "Jak chcete hrát?",
        "Free roam" => "Volná hra",
        "Go anywhere, on foot or by car" => "Kamkoli, pěšky i autem",
        "Missions" => "Mise",
        "Drive tram 9 across the city" => "Projeďte Prahu s tramvají 9",
        "Quit" => "Ukončit hru",
        "Take the cab" => "Převzít řízení",
        "Direction" => "Směr",
        "Departure" => "Odjezd",
        "Back" => "Zpět",
        "SEPARATE DUTY - YOUR SAVED GAME IS KEPT" => "SAMOSTATNÁ SLUŽBA - ULOŽENÁ HRA ZŮSTANE",
        "Random street" => "Náhodná ulice",
        "Random" => "Náhodná",
        "Choose someone" => "Vybrat postavu",
        "Pick on the map" => "Vybrat na mapě",
        "Where do you want to start?" => "Kde chcete začít?",
        "Close the map" => "Zavřít mapu",
        "Start here" => "Začít tady",
        "Tap a street anywhere in Prague." => "Ťukněte na kteroukoli ulici v Praze.",
        "The game is set in Prague. Pick a spot inside the red line." => {
            "Hra se odehrává v Praze. Vyberte místo uvnitř červené čáry."
        }
        "A spot in Prague" => "Místo v Praze",
        "Loading the map…" => "Načítání mapy…",
        // Native map hints (the satnav map's existing wording where it has one).
        "ENTER PICK ON THE MAP" => "ENTER VYBRAT NA MAPĚ",
        "Loading streets…" => "Načítání ulic…",
        "ENTER START HERE - ESC CLOSE THE MAP" => "ENTER ZAČÍT TADY - ESC ZAVŘÍT MAPU",
        "ENTER PICK THE MIDDLE - ESC CLOSE THE MAP" => "ENTER VYBRAT STŘED - ESC ZAVŘÍT MAPU",
        "ARROWS PAN  +/- OR WHEEL ZOOM" => "ŠIPKY POSUN  +/- NEBO KOLEČKO PŘIBLÍŽENÍ",
        "DPAD/LS PAN  LB/RB ZOOM" => "DPAD/LS POSUN  LB/RB PŘIBLÍŽENÍ",
        "THE MAP CANNOT OPEN YET" => "Mapa se zatím nemůže otevřít",
        // Source startscreen.ts labels, exactly as cs.ts translates them.
        "Continue" => "Pokračovat",
        "Start game" => "Začít hru",
        "Saved game" => "Uložená hra",
        "Start new game" => "Začít novou hru",
        "New game" => "Nová hra",
        "Place" => "Místo",
        "Season" => "Roční období",
        "Time" => "Čas",
        "Weather" => "Počasí",
        "Camera" => "Kamera",
        "Character" => "Postava",
        "Graphics" => "Grafika",
        "Streets of Prague" => "Ulice Prahy",
        "PREPARING GRAPHICS - ESC CANCEL" => "PŘÍPRAVA GRAFIKY - ESC ZRUŠIT",
        "ENTER APPLY GRAPHICS - ESC CANCEL" => "ENTER POUŽÍT GRAFIKU - ESC ZRUŠIT",
        "GRAPHICS UNCHANGED - TRY AGAIN" => "GRAFIKA BEZE ZMĚNY - ZKUSTE TO ZNOVU",
        "Language" => "Jazyk",
        "Location from link" => "Místo z odkazu",
        "Spring" => "Jaro",
        "Summer" => "Léto",
        "Autumn" => "Podzim",
        "Winter" => "Zima",
        // Source 'Now {time}': 'Teď {time}'.
        "Now" => "Teď",
        "Morning" => "Ráno",
        "Midday" => "Poledne",
        "Evening" => "Večer",
        "Night" => "Noc",
        "Clear" => "Jasno",
        "Cloudy" => "Oblačno",
        "Rain" => "Déšť",
        "Thunderstorm" => "Bouřka",
        "Mist" => "Mlha",
        "Snow" => "Sníh",
        "From above" => "Shora",
        "First person" => "Z první osoby",
        "Third person" => "Z třetí osoby",
        "Sound on" => "Zvuk zapnutý",
        "Sound off" => "Zvuk vypnutý",
        "Loading…" => "Načítání…",
        "The saved game from an earlier version can’t be opened." => {
            "Uloženou hru z dřívější verze nejde otevřít."
        }
        // Native status and hints (existing native pause/settings wording).
        "Default start" => "Výchozí místo",
        "RANDOM STREET AND MAP PICK ARE NOT AVAILABLE YET" => {
            "Náhodná ulice ani mapa zatím nejsou k dispozici"
        }
        "COULD NOT READ THE SAVE" => "Uloženou hru se nepodařilo přečíst",
        "THIS SAVE IS NOT SUPPORTED YET" => "Tato uložená hra zatím není podporována",
        "SAVING IS OFF FOR THIS RUN" => "Ukládání je pro tuto hru vypnuté",
        "GAME IS STILL GETTING READY" => "Hra se ještě připravuje",
        "NOT AVAILABLE IN THIS GAME YET" => "V této hře zatím nedostupné",
        "UP DOWN SELECT - LEFT RIGHT CHANGE" => "NAHORU DOLŮ VÝBĚR - VLEVO VPRAVO ZMĚNA",
        "CLICK AN OPTION - ESC CLOSE" => "VYBERTE MOŽNOST KLIKNUTÍM - ESC ZAVŘÍT",
        "ENTER CHOOSE - ESC BACK" => "ENTER POTVRDIT - ESC ZPĚT",
        "ENTER CHOOSE" => "ENTER POTVRDIT",
        // Source characters.ts/cs.ts: the Character row and its looks.
        _ => character::text(lang, en),
    }
}

#[cfg(test)]
#[path = "start/tests.rs"]
mod tests;
