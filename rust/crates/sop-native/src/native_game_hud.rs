//! Cached text only. Caller supplies actual state; no clock, storage or effects.
use sop_app::persistence::preferences::Lang;
use sop_core::play::View;
use std::fmt::{self, Write};
use sop_app::{persistence::radio_preferences::Policy, sound::radio::STATIONS};
const STATION_ROWS:usize=(STATIONS.len()+1).div_ceil(2);
const COLUMN:usize=24;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct StationList {
    pub owner:u64,
    pub policy:Policy,
}
impl StationList {
    // Drop the disabled stations from the visible order, preserving each
    // canonical station index used by the live player and car memory.
    fn options(self,cs:bool)->impl Iterator<Item=(i32,&'static str)> {
        std::iter::once((-1,if cs{"Vypnout rádio"}else{"Radio off"}))
            .chain(STATIONS.iter().enumerate().filter(move |(i,_)|self.policy.allowed[*i])
                .map(|(i,s)|(i as i32,s.name)))
    }
    fn append(self,rows:&mut [String],cs:bool)->usize {
        let mut count=0;
        for (i,(_,name)) in self.options(cs).enumerate() {
            let line=&mut rows[i/2];
            if i%2==1 {
                for _ in line.chars().count()..COLUMN {line.push(' ');}
            }
            write!(line,"[{name}]").unwrap();
            count=i/2+1;
        }
        count
    }
    pub fn hit(self,line:&str,row:usize,col:usize,cs:bool)->Option<i32> {
        if row>=STATION_ROWS || col>=COLUMN*2{return None;}
        let (index,name)=self.options(cs).nth(row*2+col/COLUMN)?;
        let mut cells=line.chars().skip(col/COLUMN*COLUMN);
        (col%COLUMN<name.chars().count()+2 && cells.next()==Some('[')
            && name.chars().all(|c|cells.next()==Some(c)) && cells.next()==Some(']')).then_some(index)
    }
}
pub const ROWS: usize = 8;
pub const WIDTH: usize = 64;
/// Source main.ts uses the authored make/model/engine where available.
/// Fixed service bodies and two-wheelers use the localized type instead.
fn vehicle_label<'a>(lang: Lang, kind: &'a str, variant: Option<&'a str>) -> &'a str {
    if let Some(name) = variant.filter(|s| !s.is_empty()) {
        return name;
    }
    let (en, cs) = match kind {
        "van" => ("Van", "Dodávka"),
        "taxi" => ("Taxi", "Taxi"),
        "police" => ("Police car", "Policejní auto"),
        "bike" => ("Bicycle", "Kolo"),
        "moto" => ("Motorbike", "Motorka"),
        "truck" => ("Lorry", "Nákladní auto"),
        "artic" => ("Articulated lorry", "Kamion"),
        "bus" => ("Bus", "Autobus"),
        "minibus" => ("Minibus", "Minibus"),
        "fire" => ("Fire engine", "Hasičské auto"),
        "garbage" => ("Dustcart", "Popelářské auto"),
        _ => return kind,
    };
    if lang == Lang::Cs { cs } else { en }
}

pub struct Heading(String);
impl Default for Heading {
    fn default() -> Self {
        Self(String::with_capacity(WIDTH * 4))
    }
}
impl Heading {
    pub fn published<'a>(&self, lines: &'a [String]) -> Option<&'a str> {
        lines.first().filter(|s| !s.is_empty() && **s == self.0).map(String::as_str)
    }
    pub fn format(&mut self, width: u32, street: &str, vehicle: Option<(&str, Option<&str>)>, lang: Lang) -> &str {
        // Leave the right side for the minimap. Shorten on Unicode cell
        // boundaries and never let a map label create another control row.
        let cols = (width.saturating_sub(32) as usize / 18).min(WIDTH);
        self.0.clear();
        if cols < 4 { return ""; }
        let car = vehicle.map(|(kind, name)| vehicle_label(lang, kind, name));
        let car_cols = car.filter(|_| cols >= 16).map_or(0, |name| {
            name.chars().flat_map(char::to_uppercase).take(cols - 11).count()
                .min((cols / 2).max(cols.saturating_sub(3 + street.chars().take(cols).count())))
        });
        let street_cols = if car_cols == 0 { cols } else { cols - car_cols - 3 };
        let mut append = |text: &str, limit: usize, variant: bool| {
            let mut chars = text.chars().flat_map(char::to_uppercase);
            for c in chars.by_ref().take(limit) {
                self.0.push(if c.is_control() || (variant && c == '|') { ' ' } else { c });
            }
            if chars.next().is_some() {
                self.0.pop();
                self.0.push('.');
            }
        };
        append(street, street_cols, false);
        if let Some(name) = car.filter(|_| car_cols > 0) {
            append(" - ", 3, false);
            // Catalogue identity stores make|model|engine. Keep the saved key intact.
            append(name, car_cols, true);
        }
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Active,
    Loading,
    Hospital,
    Paused,
    Wasted,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actor {
    Foot,
    Car,
    Bike,
    Moto,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audio {
    Ready,
    Muted,
    Loading,
    AwaitingGesture,
    Unavailable,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Save {
    Ready,
    Disabled,
    Resumed,
    Queued,
    FinishingExit,
    ExitCancelled,
    Saving,
    Saved,
    Failed,
    StorageFull,
    Unavailable,
}
impl Save {
    pub(crate) fn label(self, cs: bool) -> &'static str {
        let t = |en, cz| if cs { cz } else { en };
        match self {
            Save::Ready => t("F5 SAVE", "F5 ULOŽIT"),
            Save::Disabled => t("SAVING OFF", "UKLÁDÁNÍ VYPNUTÉ"),
            Save::Resumed => t("RESUMED   F5 SAVE", "HRA NAČTENA   F5 ULOŽIT"),
            Save::Queued => t("SAVE QUEUED", "ULOŽENÍ ČEKÁ"),
            Save::FinishingExit => t("FINISHING SAVE   ESC CANCEL", "UKLÁDÁM   ESC ZRUŠIT ODCHOD"),
            Save::ExitCancelled => t("EXIT CANCELLED   F5 SAVE", "ODCHOD ZRUŠEN   F5 ULOŽIT"),
            Save::Saving => t("SAVING...", "UKLÁDÁNÍ..."),
            Save::Saved => t("SAVED   F5 SAVE AGAIN", "ULOŽENO   F5 ZNOVU ULOŽIT"),
            Save::Failed => t(
                "SAVE FAILED   F5 RETRY",
                "ULOŽENÍ SELHALO   F5 ZKUSIT ZNOVU",
            ),
            Save::StorageFull => t("STORAGE FULL   F5 RETRY", "PLNÉ ÚLOŽIŠTĚ   F5 ZKUSIT ZNOVU"),
            Save::Unavailable => t("SAVE STATUS UNAVAILABLE", "STAV ULOŽENÍ NEDOSTUPNÝ"),
        }
    }
    pub fn from_message(message: &str) -> Self {
        match message {
            "F5 SAVE" => Self::Ready,
            "SAVING OFF" => Self::Disabled,
            "RESUMED   F5 SAVE" => Self::Resumed,
            "FINISHING SAVE   ESC CANCEL" => Self::FinishingExit,
            "EXIT CANCELLED" => Self::ExitCancelled,
            "SAVING..." => Self::Saving,
            "SAVED   F5 SAVE AGAIN" => Self::Saved,
            "SAVE FAILED   F5 RETRY" | "EXIT NOT SAVED   F5 RETRY" => Self::Failed,
            "STORAGE FULL   F5 RETRY" => Self::StorageFull,
            _ => Self::Unavailable,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Radio<'a> {
    Unavailable { can_tune: bool },
    Failed,
    Off,
    Station { name: &'a str, loading: bool },
}
#[derive(Clone, Copy, Debug)]
pub struct Rental<'a> {
    pub name: &'a str,
    pub seconds: f64,
    pub paid: f64,
    pub parked: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FootPrompt {
    Car,
    Cycle,
    Helicopter,
    TakeBag,
    PutBag,
    Overturned(bool),
    Metro(Text<22>),
    Train(Text<22>),
}

impl FootPrompt {
    pub fn train(station:&str)->Self { Self::Train(Text::new(station)) }
    pub fn metro(station: &str) -> Self {
        Self::Metro(Text::new(station))
    }

    fn label(self, lang: Lang) -> &'static str {
        let cs = lang == Lang::Cs;
        let t = |en, cz| if cs { cz } else { en };
        match self {
            Self::Overturned(true) => "",
            Self::Overturned(false) => t("E GET OUT - OVERTURNED", "E VYSTOUPIT - PŘEVRÁCENO"),
            Self::Car => t("E GET IN", "E NASTOUPIT"),
            Self::Cycle => t("E GET ON", "E NASEDNOUT"),
            Self::Helicopter => t("E BOARD HELICOPTER", "E DO VRTULNÍKU"),
            Self::TakeBag => t("E PICK UP BAG", "E ZVEDNOUT TAŠKU"),
            Self::PutBag => t("E PUT DOWN BAG", "E POLOŽIT TAŠKU"),
            Self::Metro(_) => "E METRO ",
            Self::Train(_) => t("E TRAIN ", "E VLAK "),
        }
    }

    pub(crate) fn write(self, row: &mut String, lang: Lang) {
        row.push_str(self.label(lang));
        if let Self::Metro(station) | Self::Train(station) = self {
            write!(row, "{station}").unwrap();
        }
    }

    /// The controller swaps one key cell. Station names are content, so
    /// derive the range from the offer itself, never a translated separator.
    pub fn action_cells(self, lang: Lang) -> usize {
        self.label(lang).chars().count() + match self {
            Self::Metro(station) | Self::Train(station) => station.len,
            _ => 0,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Input<'a> {
    pub lang: Lang,
    pub area: &'a str,
    pub phase: Phase,
    pub actor: Actor,
    /// Actual walker flight.open; None means no actual flight.
    pub flight: Option<bool>,
    pub speed_kmh: f64,
    /// Actual last controller output: source speed limit and latched turn.
    pub lane_assist: Option<(f64, i8)>,
    pub beacon:Option<sop_core::driving::Beacon>,
    pub fire_engine: bool,
    pub enter_vehicle: bool,
    pub offer: Option<FootPrompt>,
    /// Actual host readiness for ordinary J jobs. False preserves the base HUD.
    pub jobs_available: bool,
    pub map_available: bool,
    pub streaming: bool,
    pub view: View,
    pub audio: Audio,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub rounded_money: f64,
    pub hp: Option<f64>,
    pub save: Save,
    pub radio: Radio<'a>,
    pub rental: Option<Rental<'a>>,
    pub notice: Option<&'a str>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Text<const N: usize> {
    chars: [char; N],
    len: usize,
}
impl<const N: usize> Text<N> {
    fn new(s: &str) -> Self {
        let mut result = Self {
            chars: [' '; N],
            len: 0,
        };
        let mut chars = s.chars().flat_map(char::to_uppercase);
        for ch in chars.by_ref().take(N) {
            result.chars[result.len] = if ch.is_control() { ' ' } else { ch };
            result.len += 1;
        }
        if chars.next().is_some() && N > 0 {
            result.chars[N - 1] = '.';
        }
        result
    }
}
impl<const N: usize> fmt::Display for Text<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for ch in &self.chars[..self.len] {
            f.write_char(*ch)?;
        }
        Ok(())
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Number(u64);
impl Number {
    fn new(n: f64) -> Self {
        Self(
            if n.is_finite() {
                let n = n.round_ties_even();
                if n == 0. { 0. } else { n }
            } else {
                f64::NAN
            }
            .to_bits(),
        )
    }
}
impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let n = f64::from_bits(self.0);
        if !n.is_finite() {
            f.write_str("--")
        } else if n.abs() >= 1e12 {
            write!(f, "{n:.1e}")
        } else {
            write!(f, "{n:.0}")
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum RadioKey {
    Unavailable(bool),
    Failed,
    Off,
    Station(Text<24>, bool),
}
#[derive(Clone, Copy, PartialEq)]
struct Key {
    lang: Lang,
    area: Text<32>,
    phase: Phase,
    actor: Actor,
    flight: Option<bool>,
    speed: Number,
    lane_assist: Option<(Number, i8)>,
    beacon:Option<sop_core::driving::Beacon>,
    fire_engine: bool,
    enter_vehicle: bool,
    offer: Option<FootPrompt>,
    jobs_available: bool,
    map_available: bool,
    streaming: bool,
    view: View,
    audio: Audio,
    day: u8,
    hour: u8,
    minute: u8,
    money: Number,
    hp: Option<Number>,
    save: Save,
    radio: RadioKey,
    rental: Option<(Text<16>, Number, Number, bool)>,
    notice: Option<Text<64>>,
}
pub struct State {
    key: Option<Key>,
    lines: [String; ROWS],
    revision: u64,
    picture: [String; ROWS+STATION_ROWS],
    stations: Option<StationList>,
    picture_revision: u64,
    picture_pad: bool,
    picture_folded: bool,
    touch: bool,
    touch_jobs: bool,
    picture_count: usize,
    radio_row: Option<usize>,
    search_started: Option<std::time::Duration>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            key: None,
            lines: std::array::from_fn(|_| String::with_capacity(WIDTH * 4)),
            revision: 0,
            picture: std::array::from_fn(|_| String::with_capacity(WIDTH * 4)),
            picture_revision: u64::MAX,
            stations:None,
            picture_pad: false,
            picture_folded: false,
            touch: false,
            touch_jobs: false,
            picture_count: 0,
            radio_row: None,
            search_started: None,
        }
    }
}
fn replace_hint(line: &mut String, key: &str, button: &str) {
    if let Some(at) = line.find(key) {
        line.replace_range(at..at + key.len(), button);
    }
}
impl State {
    pub fn street_picture(&mut self, input: Input<'_>, pad: bool, folded: bool) -> (&[String], Option<usize>) {
        self.picture_rows(input, pad, folded);
        (&self.picture[..self.picture_count], self.radio_row)
    }
    pub fn stations(&self)->Option<StationList>{self.stations}
    pub fn touch_hints(&mut self, touch:bool, idle_work:bool) {
        let jobs=touch && idle_work;
        if (self.touch,self.touch_jobs)!=(touch,jobs) {
            self.touch=touch;
            self.touch_jobs=jobs;
            self.picture_revision=u64::MAX;
        }
    }
    pub fn show_stations(&mut self,stations:Option<StationList>){
        if self.stations!=stations {
            self.stations=stations;
            self.picture_revision=u64::MAX;
        }
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn wanted(&mut self, stars: u8, seen: bool, now: std::time::Duration) -> bool {
        if stars == 0 || seen {
            self.search_started = None;
            return false;
        }
        let start = *self.search_started.get_or_insert(now);
        now.saturating_sub(start).as_millis() % 800 >= 400
    }
    pub fn visible_rows(&self) -> usize {
        self.picture_count
    }
    /// Keep essential state and contextual notices in the ordinary picture.
    /// Detailed keyboard instructions are available through the installed F1 card.
    pub fn picture_rows(&mut self, input: Input<'_>, pad: bool, help_folded: bool) -> &[String] {
        self.rows(input);
        let folded = help_folded && !pad;
        if self.picture_revision == self.revision && self.picture_pad == pad && self.picture_folded == folded {
            return &self.picture[..self.picture_count];
        }
        self.picture_revision = self.revision;
        self.picture_pad = pad;
        self.picture_folded = folded;
        let k = self.key.unwrap();
        let cs = k.lang == Lang::Cs;
        let t = |en, cz| if cs { cz } else { en };
        for line in &mut self.picture {
            line.clear();
        }
        self.picture[0].push_str(&self.lines[5]);
        if k.actor != Actor::Foot {
            write!(self.picture[0], "   {} KM/H", k.speed).unwrap();
        }
        let touch=self.touch && !pad;
        if touch {
            // The street controls own actions. Keep the station, hazards,
            // live status and the independently clickable shortcut spans.
            match (k.flight,k.offer) {
                (Some(false),_)=>self.picture[1].push_str(t("TAP JUMP TO OPEN YOUR PARACHUTE","KLEPNUTÍM NA SKOK OTEVŘEŠ PADÁK")),
                (_,Some(FootPrompt::Overturned(false)))=>self.picture[1].push_str(t("OVERTURNED","PŘEVRÁCENO")),
                (_,Some(FootPrompt::Train(station)))=>write!(self.picture[1],"{} {station}",t("TRAIN","VLAK")).unwrap(),
                (_,Some(FootPrompt::Metro(station)))=>write!(self.picture[1],"METRO {station}").unwrap(),
                _=>{}
            }
        } else if k.flight.is_some() {
            self.picture[1].push_str(&self.lines[1]);
        } else if let Some(offer)=k.offer {
            offer.write(&mut self.picture[1], k.lang);
        } else {
            self.picture[1].push_str(match k.actor {
                Actor::Foot => t("E INTERACT", "E AKCE"),
                Actor::Car => t("E EXIT CAR", "E VYSTOUPIT"),
                Actor::Bike | Actor::Moto => t("E DISMOUNT", "E SESEDNOUT"),
            });
        }
        let assist_prompt=if pad {t("   LB ASSIST","   LB ASISTENT")}else{t("   SHIFT ASSIST","   SHIFT ASISTENT")};
        let suggest_assist=!touch && k.streaming && k.actor!=Actor::Foot && k.offer.is_none() && k.lane_assist.is_none()
            && !folded && k.phase==Phase::Active;
        if suggest_assist && k.beacon.is_none(){self.picture[1].push_str(assist_prompt);}
        if touch && let Some(beacon)=k.beacon && k.offer.is_none() {
            self.picture[1].push_str(match beacon {
                sop_core::driving::Beacon::Lights=>t("BLUE LIGHTS","MAJÁKY"),
                sop_core::driving::Beacon::Siren=>t("SIREN","SIRÉNA"),
                sop_core::driving::Beacon::Off=>t("BLUE LIGHTS OFF","MAJÁKY VYPNUTY"),
            });
        }
        self.picture[1].push_str(match (pad,cs) {
            (false,_) if folded=>t("   H CONTROLS","   H OVLÁDÁNÍ"),
            (false,false)=>"   P PAUSE   F1 HELP   H HIDE",
            (false,true)=>"   P PAUZA   F1 NÁPOVĚDA   H SKRÝT",
            (true,false)=>"   MENU PAUSE   THEN X HELP",
            (true,true)=>"   MENU PAUZA   PAK X NÁPOVĚDA",
        });
        if !touch && let Some(beacon)=k.beacon && !matches!(k.offer,Some(FootPrompt::Overturned(_))) {
            self.picture[1].clear();
            self.picture[1].push_str(t("E EXIT","E VYSTOUPIT"));
            if k.fire_engine && k.lane_assist.is_none() && k.phase==Phase::Active {
                self.picture[1].push_str(if pad { "  RB " } else { "  F " });
                self.picture[1].push_str(t("WATER CANNON","VODNÍ DĚLO"));
            }
            self.picture[1].push_str(t("  X BLUE LIGHTS: ","  X MAJÁKY: "));
            self.picture[1].push_str(match beacon{sop_core::driving::Beacon::Lights=>t("LIGHTS","SVĚTLA"),sop_core::driving::Beacon::Siren=>t("SIREN","SIRÉNA"),sop_core::driving::Beacon::Off=>t("OFF","VYPNUTO")});
        }
        if suggest_assist && k.beacon.is_some(){self.picture[1].push_str(assist_prompt);}
        // Only these authored portions are keys. Never tokenize a notice,
        // station or other content as controller input.
        if pad {
            let action = &mut self.picture[1];
            if action.starts_with("E ") {
                action.replace_range(..1, "X");
            }
            if k.beacon.is_some() {
                replace_hint(action, "  X ", "  R3 ");
            } else {
                if k.flight.is_some() {
                    replace_hint(action, "WASD ", "LS ");
                    replace_hint(action, "W/S ", "RT/LT ");
                    replace_hint(action, "A/D ", "LS ");
                    replace_hint(action, " SPACE ", " A ");
                }
            }
        }
        self.picture[2].push_str(&self.lines[6]);
        if self.touch_jobs && k.jobs_available && !pad && k.save != Save::FinishingExit {
            let line=&mut self.picture[2];
            if folded && k.save==Save::Ready {line.clear();}
            else if let Some(at)=line.rfind("   J ") {line.truncate(at);}
            let prompt=t("Tap here: look for work","Klepni sem: hledat práci");
            if !line.is_empty(){line.push_str("   ");}
            let room=WIDTH.saturating_sub(line.chars().count());
            line.push_str(if prompt.chars().count()<=room {prompt} else {t("Tap: jobs","Klepni: práce")});
        }
        if pad {
            // Save is the second pause row. L3 opens the map only after
            // Menu (during gameplay L3 tunes the radio).
            let shortcuts = &mut self.picture[2];
            if k.save == Save::FinishingExit { replace_hint(shortcuts, "ESC ", "B "); }
            replace_hint(shortcuts, "F5 ", "MENU ");
            if k.map_available {
                replace_hint(shortcuts, "   N ", " MENU>L3 ");
            }
            if k.jobs_available {
                replace_hint(shortcuts, "   J ", "  DPAD> ");
            }
        }
        // Fold only stationary shortcuts. Always retain save outcomes,
        // contextual actions, live assistance and urgent notices.
        let mut count = if folded && k.save == Save::Ready && !(self.touch_jobs && k.jobs_available) {
            self.picture[2].clear();
            2
        } else {
            3
        };
        if k.phase != Phase::Active {
            self.picture[count].push_str(match k.phase {
                Phase::Loading => t("LOADING", "NAČÍTÁNÍ"),
                Phase::Hospital => t("HOSPITAL", "NEMOCNICE"),
                Phase::Paused => t("PAUSED", "POZASTAVENO"),
                Phase::Wasted => t("WASTED", "ZABIT"),
                Phase::Active => unreachable!(),
            });
            count += 1;
        }
        if k.lane_assist.is_some() && k.actor != Actor::Foot && k.streaming {
            if touch && let Some((limit,intent))=k.lane_assist {
                let turn=match intent.cmp(&0) {
                    std::cmp::Ordering::Greater=>t("   LEFT","   VLEVO"),
                    std::cmp::Ordering::Less=>t("   RIGHT","   VPRAVO"),
                    std::cmp::Ordering::Equal=>"",
                };
                write!(self.picture[count],"{} {limit} KM/H{turn}",t("LANE ASSIST","ASISTENT")).unwrap();
            } else {
                self.picture[count].push_str(&self.lines[1]);
            }
            if pad {
                replace_hint(&mut self.picture[count], "  W/S ", "  RT/LT ");
                replace_hint(&mut self.picture[count], "  A/D ", "  LS ");
            }
            count += 1;
        }
        // A banner (including the permanent fire tank readout) never owns
        // the radio controls or the current bike's rental clock.
        if k.notice.is_some() {
            self.picture[count].push_str(&self.lines[7]);
            count += 1;
        }
        self.radio_row = (k.actor == Actor::Car && k.rental.is_none()
            && !matches!(k.radio, RadioKey::Unavailable(_))).then_some(count);
        if k.rental.is_some() || k.actor == Actor::Car {
            let line = &mut self.picture[count];
            if k.notice.is_some() {
                Self::write_rental_or_radio(line, &k);
            } else {
                line.push_str(&self.lines[7]);
            }
            if (pad || touch) && k.rental.is_none() && k.actor == Actor::Car {
                let shortcut = match k.radio {
                    RadioKey::Station(..) => Some((t("   SHIFT R PREV", "   SHIFT R PŘEDCHOZÍ"),
                                                   t("   LB L3 PREV", "   LB L3 PŘEDCHOZÍ"))),
                    RadioKey::Failed | RadioKey::Off => Some((t("   R NEXT", "   R DALŠÍ"),
                                                              t("   L3 NEXT", "   L3 DALŠÍ"))),
                    RadioKey::Unavailable(_) => None,
                };
                if let Some((key, button)) = shortcut && line.ends_with(key) {
                    line.truncate(line.len() - key.len());
                    if pad { line.push_str(button); }
                }
            }
            count += 1;
            if self.radio_row.is_some() && let Some(list)=self.stations {
                count+=list.append(&mut self.picture[count..],cs);
            }
        }
        if k.streaming && k.audio != Audio::Ready {
            self.picture[count].push_str(match k.audio {
                Audio::Muted if pad => t("SOUND MUTED   MENU THEN LB", "ZVUK VYPNUTÝ   MENU PAK LB"),
                Audio::AwaitingGesture if pad => t("PRESS MENU TO START SOUND", "MENU SPUSTÍ ZVUK"),
                Audio::Unavailable if pad => t("SOUND UNAVAILABLE   MENU THEN LB", "ZVUK NEDOSTUPNÝ   MENU PAK LB"),
                Audio::Muted => t("M SOUND MUTED", "M ZVUK VYPNUTÝ"),
                Audio::Loading => t("SOUND LOADING", "ZVUK SE NAČÍTÁ"),
                Audio::AwaitingGesture => t("CLICK TO START SOUND", "KLIKNI PRO ZVUK"),
                Audio::Unavailable => t(
                    "SOUND UNAVAILABLE   F10 AUDIO",
                    "ZVUK NEDOSTUPNÝ   F10 ZVUK",
                ),
                Audio::Ready => unreachable!(),
            });
            count += 1;
        }
        for line in &mut self.picture[..count] {
            if let Some((byte, _)) = line.char_indices().nth(WIDTH) {
                let byte = line[..byte].char_indices().last().unwrap().0;
                line.truncate(byte);
                line.push('.');
            }
        }
        self.picture_count = count;
        &self.picture[..count]
    }
    fn write_rental_or_radio(line: &mut String, k: &Key) {
        let cs = k.lang == Lang::Cs;
        let t = |en, cz| if cs { cz } else { en };
        if let Some((name, minutes, paid, parked)) = k.rental {
            let paid=sop_core::money::kc(f64::from_bits(paid.0),cs);
            if parked {
                if cs {
                    write!(
                        line,
                        "KOLO {name} MÁŠ STÁLE PŮJČENÉ: {minutes} MIN, ZATÍM {paid}"
                    )
                    .unwrap()
                } else {
                    write!(
                        line,
                        "YOUR {name} BIKE IS STILL RENTED: {minutes} MIN, {paid} SO FAR"
                    )
                    .unwrap()
                }
            } else if cs {
                write!(line, "KOLO {name}: {minutes} MIN, ZATÍM {paid}").unwrap()
            } else {
                write!(
                    line,
                    "{name} BIKE: {minutes} MIN, {paid} SO FAR"
                )
                .unwrap()
            }
        } else if k.actor == Actor::Car {
            match k.radio {
                RadioKey::Unavailable(_) => {
                    line.push_str(t("RADIO UNAVAILABLE", "RÁDIO NEDOSTUPNÉ"))
                }
                RadioKey::Failed => {
                    line.push_str(t("[<][>][RADIO] [FAILED]   R NEXT", "[<][>][RÁDIO] [SELHALO]   R DALŠÍ"))
                }
                RadioKey::Off => {
                    line.push_str(t("[<][>][RADIO] [OFF]   R NEXT", "[<][>][RÁDIO] [VYPNUTÉ]   R DALŠÍ"))
                }
                RadioKey::Station(name, loading) => write!(
                    line,
                    "[<][>][{}] [{name}{}]   SHIFT R {}",
                    t("RADIO", "RÁDIO"),
                    if loading {
                        t(" LOADING", " NAČÍTÁNÍ")
                    } else {
                        ""
                    },
                    t("PREV", "PŘEDCHOZÍ")
                )
                .unwrap(),
            }
        }
    }
    pub fn rows(&mut self, input: Input<'_>) -> &[String] {
        let k = Key {
            lang: input.lang,
            area: Text::new(input.area),
            phase: input.phase,
            actor: input.actor,
            flight: input.flight,
            speed: Number::new(if input.actor == Actor::Foot {
                0.
            } else {
                input.speed_kmh
            }),
            lane_assist: input
                .lane_assist
                .map(|(limit, intent)| (Number::new(limit), intent)),
            beacon:input.beacon,
            fire_engine:input.actor == Actor::Car && input.fire_engine,
            enter_vehicle: input.enter_vehicle,
            offer: input.offer.filter(|offer| input.phase==Phase::Active && input.flight.is_none()
                && match offer {
                    FootPrompt::Overturned(_) => input.actor==Actor::Car,
                    _ => input.actor==Actor::Foot,
                }),
            jobs_available: input.jobs_available,
            map_available: input.map_available,
            streaming: input.streaming,
            view: input.view,
            audio: input.audio,
            day: input.day,
            hour: input.hour,
            minute: input.minute,
            money: Number::new(input.rounded_money),
            hp: input.hp.map(Number::new),
            save: input.save,
            radio: match input.radio {
                Radio::Unavailable { can_tune } => RadioKey::Unavailable(can_tune),
                Radio::Failed => RadioKey::Failed,
                Radio::Off => RadioKey::Off,
                Radio::Station { name, loading } => RadioKey::Station(Text::new(name), loading),
            },
            rental: input.rental.filter(|r|r.parked || input.lane_assist.is_none()).map(|r| {
                (
                    Text::new(r.name),
                    Number::new(sop_core::money::js_round(r.seconds / 60.).max(1.)),
                    Number::new(r.paid),
                    r.parked,
                )
            }),
            notice: input.notice.map(Text::new),
        };
        if self.key == Some(k) {
            return &self.lines;
        }
        self.key = Some(k);
        self.revision = self.revision.saturating_add(1);
        for line in &mut self.lines {
            line.clear();
        }
        let cs = k.lang == Lang::Cs;
        let t = |en, cz| if cs { cz } else { en };
        let phase = match k.phase {
            Phase::Loading => t("LOADING", "NAČÍTÁNÍ"),
            Phase::Hospital => t("HOSPITAL", "NEMOCNICE"),
            Phase::Paused => t("PAUSED", "POZASTAVENO"),
            Phase::Wasted => t("WASTED", "ZABIT"),
            Phase::Active if k.actor != Actor::Foot => t("PHYSICAL", "FYZIKÁLNÍ"),
            Phase::Active if k.flight.is_some() => t("FLY", "LET"),
            Phase::Active => t("WALK", "CHŮZE"),
        };
        write!(self.lines[0], "{} - {phase}", k.area).unwrap();
        if k.actor != Actor::Foot {
            write!(self.lines[0], "  {} KM/H", k.speed).unwrap();
        }
        self.lines[0].push_str(t("  F1 HELP", "  F1 NÁPOVĚDA"));
        self.lines[1].push_str(match k.flight {
            Some(true) => t(
                "W/S DIVE/FLARE   A/D TURN",
                "W/S KLESAT/BRZDIT   A/D ZATÁČET",
            ),
            Some(false) => t(
                "WASD AIR CONTROL   SPACE OPEN PARACHUTE",
                "WASD ŘÍZENÍ VE VZDUCHU   SPACE OTEVŘÍT PADÁK",
            ),
            None => match k.actor {
                Actor::Foot => t(
                    "WASD MOVE   SHIFT RUN   SPACE JUMP",
                    "WASD CHŮZE   SHIFT BĚH   SPACE SKOK",
                ),
                Actor::Bike => t(
                    "W/S PEDAL   A/D STEER   SPACE BRAKE",
                    "W/S ŠLAPAT   A/D ZATÁČET   SPACE BRZDA",
                ),
                Actor::Moto => t(
                    "W/S THROTTLE   A/D STEER   SPACE BRAKE",
                    "W/S PLYN   A/D ZATÁČET   SPACE BRZDA",
                ),
                Actor::Car => t(
                    "W/S THROTTLE/BRAKE   A/D STEER   SPACE HANDBRAKE",
                    "W/S PLYN/BRZDA   A/D ZATÁČET   SPACE RUČNÍ BRZDA",
                ),
            },
        });
        if k.streaming && k.actor != Actor::Foot && (k.actor == Actor::Car || k.lane_assist.is_some()) {
            self.lines[1].clear();
            if let Some((limit, intent)) = k.lane_assist {
                write!(
                    self.lines[1],
                    "{} {limit} KM/H  W/S {}  A/D {}{}",
                    t("LANE ASSIST", "ASISTENT"),
                    t("SPEED", "RYCHLOST"),
                    t("TURN", "ODBOCIT"),
                    if intent > 0 {
                        if cs { " VLEVO" } else { " LEFT" }
                    } else if intent < 0 {
                        if cs { " VPRAVO" } else { " RIGHT" }
                    } else {
                        ""
                    }
                )
                .unwrap();
            } else {
                self.lines[1].push_str(t(
                    "W/S DRIVE  A/D STEER  SPACE BRAKE  SHIFT ASSIST",
                    "W/S JÍZDA A/D ŘÍZENÍ MEZERNÍK RUČNÍ BRZDA SHIFT ASISTENT",
                ));
            }
        }
        if k.flight.is_some() {
            self.lines[2].push_str(t("P PAUSE   R RESET", "P PAUZA   R OBNOVIT"));
        } else if matches!(k.actor, Actor::Bike | Actor::Moto) {
            self.lines[2].push_str(t("E DISMOUNT   P PAUSE", "E SESEDNOUT   P PAUZA"));
        } else {
            let enter = if k.actor == Actor::Car {
                t("EXIT CAR", "VYSTOUPIT")
            } else if k.enter_vehicle {
                t("ENTER VEHICLE", "NASTOUPIT")
            } else {
                t("ENTER CAR", "NASTOUPIT DO AUTA")
            };
            let tune = k.actor == Actor::Car && !matches!(k.radio, RadioKey::Unavailable(false));
            write!(
                self.lines[2],
                "E {enter}   P {}   R {}",
                t("PAUSE", "PAUZA"),
                if tune {
                    t("RADIO", "RÁDIO")
                } else {
                    t("RESET", "OBNOVIT")
                }
            )
            .unwrap();
        }
        if k.streaming {
            if k.actor != Actor::Foot {
                self.lines[3].push_str(if k.actor == Actor::Bike {
                    t("Q BELL   ", "Q ZVONEK   ")
                } else {
                    t("Q HORN   ", "Q KLAKSON   ")
                });
            }
            self.lines[3].push_str(t("M SOUND   F10 AUDIO", "M ZVUK   F10 ZVUK"));
            self.lines[3].push_str(match k.audio {
                Audio::Ready => "",
                Audio::Muted => t(" - MUTED", " - VYPNUTO"),
                Audio::Loading => t(" - LOADING", " - NAČÍTÁNÍ"),
                Audio::AwaitingGesture => t(" - CLICK TO START", " - KLIKNI PRO ZVUK"),
                Audio::Unavailable => t(" - UNAVAILABLE", " - NEDOSTUPNÝ"),
            });
        } else {
            self.lines[3].push_str(t(
                "RIGHT MOUSE ORBIT   C CENTRE",
                "PRAVÉ TLAČÍTKO MYŠI OTÁČET   C VYSTŘEDIT",
            ));
        }
        for (i, (view, en, cz)) in [
            (View::Third, "THIRD PERSON", "Z TŘETÍ OSOBY"),
            (View::Overhead, "OVERHEAD", "SHORA"),
            (View::Eye, "FIRST PERSON", "Z PRVNÍ OSOBY"),
        ]
        .into_iter()
        .enumerate()
        {
            if i > 0 {
                self.lines[4].push_str("  ");
            }
            write!(
                self.lines[4],
                "{} {}{}{}",
                i + 1,
                if k.view == view { "[" } else { "" },
                t(en, cz),
                if k.view == view { "]" } else { "" }
            )
            .unwrap();
        }
        let days = if cs {
            ["PO", "ÚT", "ST", "ČT", "PÁ", "SO", "NE"]
        } else {
            ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"]
        };
        if let Some(day) = days
            .get(k.day as usize)
            .filter(|_| k.hour < 24 && k.minute < 60)
        {
            write!(self.lines[5], "{day} {:02}:{:02}", k.hour, k.minute).unwrap();
        } else {
            self.lines[5].push_str("-- --:--");
        }
        write!(self.lines[5], "   {}", sop_core::money::kc(f64::from_bits(k.money.0),cs)).unwrap();
        if let Some(hp) = k.hp {
            write!(self.lines[5], "   {} {hp}%", t("HP", "ZDRAVÍ")).unwrap();
        }
        self.lines[6].push_str(k.save.label(cs));
        if k.map_available && k.save != Save::FinishingExit {
            self.lines[6].push_str(t("   N MAP", "   N MAPA"));
        }
        if k.jobs_available && k.save != Save::FinishingExit {
            self.lines[6].push_str(t("   J JOBS", "   J ZAKÁZKY"));
        }
        if let Some(notice) = k.notice {
            write!(self.lines[7], "{notice}").unwrap();
        } else {
            Self::write_rental_or_radio(&mut self.lines[7], &k);
        }
        for line in &mut self.lines {
            if let Some((byte, _)) = line.char_indices().nth(WIDTH) {
                let byte = line[..byte].char_indices().last().unwrap().0;
                line.truncate(byte);
                line.push('.');
            }
        }
        &self.lines
    }
}

/// main.ts reads the longitudinal component even when skidding or reversing.
pub fn road_speed(car: &sop_core::driving::Car) -> f64 {
    (car.forward().abs() * 3.6).round()
}
pub fn feedback(h:sop_app::hud::HudSnapshot,tank:Option<f64>,lang:Lang)->sop_render::HudFeedback {
    sop_render::HudFeedback {
        hp:h.health_visible.then_some(h.hp as u8),
        tank:tank.map(|v|(v*100.).ceil() as u8).filter(|&n|n<100),
        hurt:h.hurt_opacity as f32,
        earned:if h.got_visible {h.got} else {0.},
        paid:if h.paid_visible {h.paid} else {0.},
        ticket:h.ticket.map(|v|(v.amount as u32,v.unit==sop_app::hud::TicketUnit::Hours)),
        czech:lang==Lang::Cs,
        ..Default::default()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wanted_blink_uses_wall_time_and_restarts_after_detection() {
        use std::time::Duration;
        let mut hud = State::default();
        for (ms,stars,seen,dim) in [
            (100,2,false,false), (499,2,false,false), (500,2,false,true),
            (899,2,false,true), (900,2,false,false), (1320,2,true,false),
            (1350,3,false,false), (1750,3,false,true), (1800,0,false,false),
            (1850,1,false,false),
        ] { assert_eq!(hud.wanted(stars,seen,Duration::from_millis(ms)),dim); }
    }
    #[test]
    fn feedback_tracks_live_wallet_expiry_and_physical_speed() {
        use sop_core::{clock::Clock, money::{Wallet,TICKET}, health::Health};
        let mut wallet=Wallet::new(Some(1000.));
        let clock=Clock{t:0.,linked_time:false};
        assert!(wallet.buy_ticket(0.,TICKET));
        wallet.give(528.,"tram");
        let health=Health{value:29.2,flash:0.512,quiet:0.};
        let reading=feedback(sop_app::hud::sample_hud(&mut wallet,&health,&clock),Some(0.201),Lang::Cs);
        assert_eq!((reading.earned,reading.paid),(528.,TICKET.price));
        assert_eq!(reading.ticket,Some((2,true)));
        assert_eq!((reading.hp,reading.tank,reading.hurt),(Some(30),Some(21),0.52));
        wallet.update(3.1);
        let reading=feedback(sop_app::hud::sample_hud(&mut wallet,&health,&Clock{t:60.,..clock}),Some(1.),Lang::En);
        assert_eq!((reading.earned,reading.paid,reading.tank),(528.,0.,None));
        assert_eq!(reading.ticket,Some((89,false)));
        let mut car=sop_core::play::Game::default().car;
        car.h=0.;car.vx= -6.25;car.vy=30.;
        assert_eq!(road_speed(&car),23.);
    }
    #[test]
    fn station_options_use_source_ids_after_filtering_and_never_tune_from_blank_cells(){
        for allowed in [[true;10],[false;10],[false,true,false,true,false,false,true,false,true,true]]{
            let list=StationList{owner:15,policy:Policy{allowed,..Default::default()}};
            for cs in [false,true]{
                let mut lines:[String;STATION_ROWS]=Default::default();
                let count=list.append(&mut lines,cs);
                let mut indices=Vec::new();
                for (i,line) in lines[..count].iter().enumerate(){
                    assert!(line.chars().count()<=2*COLUMN);
                    for col in [0,COLUMN] {
                        if let Some(id)=list.hit(line,i,col,cs){
                            indices.push(id);
                            assert_eq!(list.hit(line,i,col+2,cs),Some(id));
                        }
                        assert_eq!(list.hit(line,i,col+COLUMN-1,cs),None);
                    }
                }
                assert_eq!(indices,std::iter::once(-1).chain((0..10).filter(|i|list.policy.allows(*i))).collect::<Vec<_>>());
                assert_eq!(list.hit("[foreign]",0,1,cs),None);
            }
        }
    }
    #[test]
    fn action_extent_preserves_localized_names_and_controller_key() {
        for lang in [Lang::En, Lang::Cs] {
            for offer in [FootPrompt::Car, FootPrompt::Cycle, FootPrompt::Helicopter,
                FootPrompt::TakeBag, FootPrompt::PutBag, FootPrompt::metro("Želivského   E  F1")] {
                let mut row = String::new();
                offer.write(&mut row, lang);
                assert!(row.starts_with("E "));
                row.replace_range(..1, "X");
                assert_eq!(offer.action_cells(lang), row.chars().count());
            }
        }
    }

    #[test]
    fn folding_keeps_context_status_and_controller_shortcuts() {
        let mut state = State::default();
        let mut input = Input {
            lang: Lang::En, area: "Praha", phase: Phase::Active, actor: Actor::Foot,
            flight: None, speed_kmh: 0., lane_assist: None, beacon: None, fire_engine: false,
            enter_vehicle: true, offer: Some(FootPrompt::Cycle), jobs_available: true,
            map_available: true, streaming: true, view: View::Third, audio: Audio::Ready,
            day: 1, hour: 10, minute: 3, rounded_money: 123., hp: None, save: Save::Ready,
            radio: Radio::Off, rental: None, notice: Some("TRANSFER"),
        };
        for lang in [Lang::En, Lang::Cs] {
            let fire = Input { actor: Actor::Car, fire_engine: true, lang,
                notice: Some("[<][>][RADIO] WATER"), phase: Phase::Paused, audio: Audio::Muted,
                lane_assist: Some((50., 1)), radio: Radio::Station { name: "Radio Beat", loading: true }, ..input };
            state.show_stations(Some(StationList { owner: 7, policy: Policy { allowed: [true;10], ..Default::default() } }));
            for (touch,pad) in [(true,false),(false,true),(false,false)] {
                state.touch_hints(touch,false);
                let rows = state.picture_rows(fire,pad,false);
                assert_eq!(rows.len(), ROWS + STATION_ROWS);
                assert_eq!(rows[5], "[<][>][RADIO] WATER");
                assert!(rows[6].contains("RADIO BEAT"));
                assert_eq!(rows[6].contains("SHIFT R"), !touch && !pad);
                assert_eq!(rows[6].contains("LB L3"), pad);
                assert!(rows[7].starts_with('['));
                assert_eq!(state.radio_row, Some(6));
            }
            let bike = Input { actor: Actor::Bike, lang,
                rental: Some(Rental { name: "Rekola", seconds: 75., paid: 30., parked: false }), ..input };
            let rows = state.picture_rows(bike,false,false);
            assert_eq!(rows[3], "TRANSFER");
            assert!(rows[4].contains("REKOLA"));
            assert_eq!(state.radio_row, None);
            state.show_stations(None);
        }
        state.touch_hints(true,true);
        let touch=state.picture_rows(input,false,true);
        assert_eq!(touch[2],"Tap here: look for work");
        assert_eq!(touch[3],"TRANSFER");
        let cs=Input{lang:Lang::Cs,..input};
        assert!(state.picture_rows(cs,false,false)[2].ends_with("Klepni sem: hledat práci"));
        let failed=&state.picture_rows(Input{save:Save::Failed,..cs},false,false)[2];
        assert!(failed.contains("F5") && failed.ends_with("Klepni: práce") && failed.chars().count()<=WIDTH,"{failed}");
        assert!(state.picture_rows(input,true,false)[2].contains("DPAD>"));
        state.touch_hints(true,false);
        let car=Input{actor:Actor::Car,offer:None,..input};
        assert_eq!(state.picture_rows(car,false,false)[1],"   P PAUSE   F1 HELP   H HIDE");
        let assist=Input{lane_assist:Some((50.,1)),..car};
        assert!(state.picture_rows(assist,false,false).iter().any(|r|r=="LANE ASSIST 50 KM/H   LEFT"));
        for lang in [Lang::En, Lang::Cs] {
            let falling=Input{lang,flight:Some(false),offer:None,..input};
            assert!(state.picture_rows(falling,false,false)[1].contains(if lang==Lang::En{"TAP JUMP"}else{"NA SKOK"}));
            assert!(!state.picture_rows(Input{flight:Some(true),..falling},false,false)[1].contains("W/S"));
        }
        assert!(state.picture_rows(car,true,false)[1].contains("LB ASSIST"));
        state.touch_hints(false,false);
        assert!(state.picture_rows(car,false,false)[1].contains("SHIFT ASSIST"));
        for lang in [Lang::En, Lang::Cs] {
            let finishing = Input { lang, save:Save::FinishingExit, ..input };
            for pad in [false,true] {
                let row = &state.picture_rows(finishing,pad,true)[2];
                assert_eq!(row, &Save::FinishingExit.label(lang==Lang::Cs)
                    .replace("ESC ", if pad {"B "} else {"ESC "}));
            }
        }
        let expanded = state.picture_rows(input, false, false).to_vec();
        assert!(expanded[1].contains("H HIDE"));
        let folded = state.picture_rows(input, false, true);
        assert_eq!(folded.len()+1, expanded.len());
        assert!(folded[1].contains("E GET ON   H CONTROLS"));
        assert_eq!(folded[2], "TRANSFER");
        assert_eq!(state.picture_rows(input, false, false), expanded);
        let pad = state.picture_rows(input, true, true);
        assert!(pad[1].contains("X GET ON"));
        assert!(pad[2].contains("MENU"));
        input.lang = Lang::Cs;
        input.save = Save::StorageFull;
        let rows = state.picture_rows(input, false, true);
        assert!(rows[1].contains("H OVLÁDÁNÍ"));
        assert!(rows[2].contains("PLNÉ ÚLOŽIŠTĚ"));
        assert_eq!(rows[3], "TRANSFER");
        input.actor=Actor::Car;
        input.notice=None;
        for (lang,head) in [(Lang::En,"[<][>][RADIO]"),(Lang::Cs,"[<][>][RÁDIO]")]{
            input.lang=lang;
            for radio in [Radio::Off,Radio::Failed,Radio::Station{name:"fm",loading:true}]{
                input.radio=radio;
                for pad in [false,true]{
                    let shown=state.picture_rows(input,pad,false);
                    assert!(shown.iter().any(|r|r.starts_with(head)));
                }
            }
        }
        input.offer=None;
        input.radio=Radio::Off;
        for actor in [Actor::Car,Actor::Bike,Actor::Moto] {
            input.actor=actor;
            for pad in [false,true] {
                let rows=state.picture_rows(input,pad,false);
                assert!(rows[1].contains(if pad {"LB ASISTENT"}else{"SHIFT ASISTENT"}));
                assert!(rows[1].chars().count()<=WIDTH);
            }
        }
        input.actor=Actor::Bike;
        input.rental=Some(Rental{name:"Rekola",seconds:75.,paid:30.,parked:false});
        assert!(state.picture_rows(input,false,false).iter().any(|r|r.contains("REKOLA")));
        input.lane_assist=Some((18.,1));
        let assisted=state.picture_rows(input,false,false);
        assert!(assisted.iter().any(|r|r.contains("18 KM/H")));
        assert!(!assisted.iter().any(|r|r.contains("REKOLA")));
        input.lane_assist=None;
        assert!(state.picture_rows(input,false,false).iter().any(|r|r.contains("REKOLA")));
        input.rental=None;
        input.actor=Actor::Car;
        input.beacon=Some(sop_core::driving::Beacon::Siren);
        assert!(state.picture_rows(input,true,false)[1].contains("LB ASISTENT"));
        for lang in [Lang::En, Lang::Cs] {
            for mode in [sop_core::driving::Beacon::Off,sop_core::driving::Beacon::Lights,sop_core::driving::Beacon::Siren] {
                let fire = Input{fire_engine:true,beacon:Some(mode),lang,..input};
                for pad in [false,true] {
                    let line = &state.picture_rows(fire,pad,false)[1];
                    assert!(line.contains(if pad {"  RB "} else {"  F "}));
                    assert!(line.contains(if pad {"  R3 "} else {"  X "}));
                    assert!(line.ends_with(if lang==Lang::Cs {"ASISTENT"} else {"ASSIST"}),"{line}");
                    assert!(line.chars().count()<=WIDTH);
                    let other = Input{fire_engine:false,..fire};
                    assert!(!state.picture_rows(other,pad,false)[1].contains(if pad {"  RB "} else {"  F "}));
                }
                state.touch_hints(true,false);
                assert!(!state.picture_rows(fire,false,false)[1].contains("  F "));
                for moving in [true,false] {
                    let car = Input{offer:Some(FootPrompt::Overturned(moving)),..fire};
                    let line=&state.picture_rows(car,false,false)[1];
                    assert_eq!(line.contains(if lang==Lang::Cs {"PŘEVRÁCENO"} else {"OVERTURNED"}),!moving);
                }
                state.touch_hints(false,false);
            }
        }
        input.offer=Some(FootPrompt::Overturned(true));
        assert!(!state.picture_rows(input,false,false)[1].contains("PŘEVRÁCENO"));
        input.offer=Some(FootPrompt::Overturned(false));
        assert!(state.picture_rows(input,true,false)[1].starts_with("X VYSTOUPIT - PŘEVRÁCENO"));
    }
}
