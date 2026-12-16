//! Source missions.ts card() for the actual Taxi/classic/pedestrian Courier scheduler.
use super::native_mission_dialog::{Error, MAX_NAME, empty_rows, place_name, text, wrap};
use sop_app::persistence::preferences::Lang;
use sop_core::{
    interaction::distance,
    money::js_round,
    taxi_mission::{Event, Failure, Family, Plan, Snapshot, State as MissionState},
};
use std::fmt::{self, Write};
pub const ROWS: usize = 8;
pub const WIDTH: usize = 64;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handoff {
    TakeParcel,
    HandOverParcel,
}
impl Handoff {
    pub fn write_action(self, row: &mut String, lang: Lang, pad: bool, touch:bool) {
        row.push_str(if touch { text(lang,"Tap here: ","Klepni sem: ") } else if pad { "X  " } else { "E  " });
        row.push_str(self.label(lang));
    }
    fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::TakeParcel => text(lang, "Take parcel", "Převzít zásilku"),
            Self::HandOverParcel => text(lang, "Hand over parcel", "Předat zásilku"),
        }
    }
    pub fn from_action(line: &str) -> Option<Self> {
        let label = line.strip_prefix("E  ").or_else(|| line.strip_prefix("X  "))
            .or_else(||line.strip_prefix("Tap here: ")).or_else(||line.strip_prefix("Klepni sem: "))?;
        [Self::TakeParcel, Self::HandOverParcel].into_iter()
            .find(|a| label == a.label(Lang::En) || label == a.label(Lang::Cs))
    }
}
#[test]
fn same_parcel_action_on_platform_and_job_card() {
    for (action, lang, label) in [
        (Handoff::TakeParcel, Lang::En, "Take parcel"),
        (Handoff::HandOverParcel, Lang::Cs, "Předat zásilku"),
    ] {
        for pad in [false, true] {
            let mut line = String::new();
            action.write_action(&mut line, lang, pad, false);
            assert_eq!(line, format!("{}  {label}", if pad { "X" } else { "E" }));
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Note {
    NoWork,
    GaveUp,
    Failed(Failure),
    Done { paid: f64 },
}
impl Note {
    /// Retain the latest terminal event at the host; Banner* is not a second note.
    pub fn from_event<K>(event: &Event<K>) -> Option<Self> {
        match *event {
            Event::NoWork => Some(Self::NoWork),
            Event::GaveUp => Some(Self::GaveUp),
            Event::Failed(reason) => Some(Self::Failed(reason)),
            Event::Done { paid, .. }
            | Event::CourierDone { paid, .. }
            | Event::TourDone { paid, .. }
            | Event::FetchDone { paid, .. }
            | Event::WreckDone { paid, .. }
            | Event::GetawayDone { paid, .. }
            | Event::AmbulanceDone { paid }
            | Event::TramDone { paid }
            | Event::FireDone { paid } => Some(Self::Done { paid }),
            _ => None,
        }
    }
}
pub struct Input<'a, K> {
    pub lang: Lang,
    pub snapshot: &'a Snapshot<K>,
    pub plan: Option<&'a Plan>,
    pub me: [f64; 2],
    /// Actual Host step.at(), including a moving passenger. Never inferred here.
    pub target: Option<[f64; 2]>,
    pub busy: bool,
    pub note: Option<Note>,
    /// Only the actual runtime's pure eligibility query may supply this prompt.
    /// The UI neither finds actors nor computes range/availability.
    pub handoff: Option<Handoff>,
    pub fetch_marked: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Name {
    chars: [char; MAX_NAME],
    len: usize,
}
impl Name {
    fn new(name: &str) -> Result<Self, Error> {
        let mut out = Self {
            chars: [' '; MAX_NAME],
            len: 0,
        };
        for ch in name.chars() {
            if out.len == MAX_NAME || ch.is_control() {
                return Err(Error::Limit);
            }
            out.chars[out.len] = ch;
            out.len += 1;
        }
        Ok(out)
    }
}
impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for ch in &self.chars[..self.len] {
            f.write_char(*ch)?;
        }
        Ok(())
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum NoteKey {
    NoWork,
    GaveUp,
    Failed(Failure),
    Done(i64),
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Cache {
    fetch_marked: bool,
    lang: Lang,
    state: MissionState,
    family: Option<Family>,
    pedestrian: bool,
    handoff: Option<Handoff>,
    from: Name,
    to: Name,
    sights: [Name; 3],
    tour_index: Option<usize>,
    tram:Option<(u8,bool)>,
    offer: Option<i64>,
    minutes: Option<u64>,
    step: Option<usize>,
    steps: usize,
    left: Option<u64>,
    away: Option<i64>,
    cargo: bool,
    pay: i64,
    distance: Option<(bool, u64)>,
    sure: bool,
    busy: bool,
    note: Option<NoteKey>,
}
pub struct State {
    touch: bool,
    pad: bool,
    key: Option<Cache>,
    rows: [String; ROWS],
    scratch: [String; ROWS],
    text: String,
    rebuilds: u64,
}
impl Default for State {
    fn default() -> Self {
        Self {
            touch: false,
            pad: false,
            key: None,
            rows: empty_rows(),
            scratch: empty_rows(),
            text: String::with_capacity(2048),
            rebuilds: 0,
        }
    }
}
impl State {
    pub fn set_device(&mut self, touch: bool, pad:bool) {
        if (self.touch,self.pad)!=(touch,pad) { self.touch = touch; self.pad=pad; self.key = None; }
    }
    pub fn rebuilds(&self) -> u64 {
        self.rebuilds
    }
    pub fn occupied_rows(&self) -> [bool; ROWS] {
        std::array::from_fn(|i| !self.rows[i].is_empty())
    }
    pub fn rows<K>(&mut self, input: Input<'_, K>) -> Result<&[String; ROWS], Error> {
        let key = Cache::new(input)?;
        if self.key != Some(key) {
            self.render(key)?;
            std::mem::swap(&mut self.rows, &mut self.scratch);
            self.key = Some(key);
            self.rebuilds = self.rebuilds.saturating_add(1);
        }
        Ok(&self.rows)
    }
    fn render(&mut self, k: Cache) -> Result<(), Error> {
        for row in &mut self.scratch {
            row.clear();
        }
        self.text.clear();
        let cs = k.lang == Lang::Cs;
        match k.state {
            MissionState::Idle => {
                if let Some(note) = k.note {
                    match note {
                        NoteKey::NoWork => self.text.push_str(text(
                            k.lang,
                            "No work around here right now",
                            "Teď tu žádná práce není",
                        )),
                        NoteKey::GaveUp => {
                            self.text
                                .push_str(text(k.lang, "You gave the job up", "Práce zrušena"))
                        }
                        NoteKey::Failed(reason) => {
                            write!(
                                self.text,
                                "{}. {}.",
                                text(k.lang, "Job failed", "Nepovedlo se"),
                                failure(k.lang, reason)
                            )
                            .expect("String write");
                        }
                        NoteKey::Done(paid) => {
                            write!(
                                self.text,
                                "{}: {}",
                                text(k.lang, "Job done", "Hotovo"),
                                sop_core::money::kc(paid as f64,cs)
                            )
                            .expect("String write");
                        }
                    }
                    wrap(&self.text, &mut self.scratch)?;
                } else if !k.busy {
                    self.scratch[0].push_str(if self.touch {
                        text(k.lang,"Tap here: look for work","Klepni sem: hledat práci")
                    } else if self.pad {
                        text(k.lang, "DPAD>  look for work", "DPAD>  hledat práci")
                    } else { text(k.lang, "J  look for work", "J  hledat práci") });
                }
            }
            MissionState::Offer => {
                let family = k.family.ok_or(Error::Invalid)?;
                self.scratch[0].push_str(match family {
                    Family::Tram=>text(k.lang,"Tram control - job offer","Dispečink tramvají - nabídka práce"),
                    Family::Ambulance=>text(k.lang,"Ambulance control - job offer","Dispečink záchranky - nabídka práce"),
                    Family::Fire=>text(k.lang,"Fire control - job offer","Operační středisko hasičů - nabídka práce"),
                    Family::Getaway=>text(k.lang,"Venca from the Regulars - job offer","Venca od štamgastů - nabídka práce"),
                    Family::Wreck => text(k.lang, "Jarka - job offer", "Jarka - nabídka práce"),
                    Family::Fetch => text(
                        k.lang,
                        "Jarka’s cousin Láďa - job offer",
                        "Jarčin bratranec Láďa - nabídka práce",
                    ),
                    Family::Taxi => text(
                        k.lang,
                        "Taxi dispatch - job offer",
                        "Dispečink taxi - nabídka práce",
                    ),
                    Family::Courier => text(
                        k.lang,
                        "Fofr dispatch - job offer",
                        "Dispečink Fofru - nabídka práce",
                    ),
                    Family::Tour => text(
                        k.lang,
                        "Taxi dispatch - job offer",
                        "Dispečink taxi - nabídka práce",
                    ),
                });
                if k.pedestrian {
                    if cs {
                        write!(
                            self.text,
                            "Krátká pochůzka se zásilkou. Místo vyzvednutí: {}.",
                            k.from
                        )
                    } else {
                        write!(
                            self.text,
                            "A parcel for someone a short walk away. Meet the sender at {}.",
                            k.from
                        )
                    }
                } else if family==Family::Tram {
                    if cs{write!(self.text,"Když už jsi v kabině: čeká tě 5 zastávek. Na každé zastav a otevři dveře.")}else{write!(self.text,"Since you’re in the cab anyway: serve the next 5 stops. Stop at each one and open the doors.")}
                } else if family == Family::Courier {
                    let minutes = k.minutes.ok_or(Error::Invalid)?;
                    if cs {
                        write!(
                            self.text,
                            "Balík k vyzvednutí: {}. Doručit do {minutes} min: {}.",
                            k.from, k.to
                        )
                    } else {
                        write!(
                            self.text,
                            "A parcel is waiting at {}. It has to be at {} within {minutes} min.",
                            k.from, k.to
                        )
                    }
                } else if family==Family::Fire {
                    if cs{write!(self.text,"Hoří auto, nejblíž je to sem: {}. Jeď tam a uhas ho, než vybuchne.",k.from)}else{write!(self.text,"A car is on fire near {}. Get there and put it out before it blows up.",k.from)}
                } else if family==Family::Ambulance {
                    if cs{write!(self.text,"Pacient čeká tady: {}. Potřebuje se dostat sem: {}.",k.from,k.to)}else{write!(self.text,"A patient is waiting at {} and has to get to {}.",k.from,k.to)}
                } else if family==Family::Getaway {
                    if cs{write!(self.text,"Vencu je potřeba vyzvednout tady: {}, policie mu je v patách. Setřes ji a pak ho vysaď tady: {}.",k.from,k.to)}else{write!(self.text,"Venca needs picking up at {}, with the police right behind him. Lose them, then drop him at {}.",k.from,k.to)}
                } else if family==Family::Wreck {
                    if cs { write!(self.text,"Jeden, kdo dluží Jarce, parkuje poblíž: {}. Chce, aby to auto hořelo. Ne majitel, jen auto.",k.from) } else { write!(self.text,"Someone who owes Jarka parks near {}. She wants the car on fire. Not the owner: the car.",k.from) }
                } else if family==Family::Fetch {
                    if cs{write!(self.text,"U místa {} stojí auto, které Láďa chce mít u sebe na dvoře: {}. Pokud možno vcelku.",k.from,k.to)}else{write!(self.text,"There’s a car near {} that Láďa wants in his yard at {}. In one piece, if possible.",k.from,k.to)}
                } else if family==Family::Tour {
                    let [a,b,c]=k.sights;
                    if cs {write!(self.text,"Turista čeká tady: {}. Chce z auta vidět {a}, {b} a {c} a pak zpátky.",k.from)}
                    else {write!(self.text,"A tourist at {} wants to see {a}, {b} and {c} from a car, and be brought back.",k.from)}
                } else if cs {
                    write!(
                        self.text,
                        "Zákazník čeká tady: {}. Chce odvézt sem: {}.",
                        k.from, k.to
                    )
                } else {
                    write!(self.text, "Someone at {} wants a ride to {}.", k.from, k.to)
                }
                .expect("String write");
                wrap(&self.text, &mut self.scratch[1..6])?;
                write!(
                    self.scratch[6],
                    "{} {}",
                    text(k.lang, "Pay: about", "Odměna: asi"),
                    sop_core::money::kc(k.pay as f64,cs)
                )
                .expect("String write");
                write!(
                    self.scratch[7],
                    "{} {} - {} {} - {} s",
                    if self.touch {text(k.lang,"Tap here:","Klepni sem:")} else if self.pad {"DPAD>"} else {"J"},
                    text(k.lang, "take the job", "vzít práci"),
                    if self.touch {text(k.lang,"Tap here:","Klepni sem:")} else {"K"},
                    text(k.lang, "another one", "jinou"),
                    k.offer.ok_or(Error::Invalid)?
                )
                .expect("String write");
            }
            MissionState::On => {
                let family = k.family.ok_or(Error::Invalid)?;
                let title = title(k.lang, family);
                self.scratch[0].push_str(title);
                let step = k.step.ok_or(Error::Invalid)?;
                if family == Family::Tour {
                    match k.tour_index {
                        None => self.text.push_str(title),
                        Some(0) => write!(
                            self.text,
                            "{}{}",
                            text(k.lang, "Pick up the tourist at ", "Naber turistu: "),
                            k.from
                        )
                        .expect("String write"),
                        Some(n @ 1..=3) => write!(
                            self.text,
                            "{}{} ({n} {} 3)",
                            text(k.lang, "Drive past ", "Projeď kolem: "),
                            k.sights[n - 1],
                            text(k.lang, "of", "z")
                        )
                        .expect("String write"),
                        Some(4) => write!(
                            self.text,
                            "{}{}",
                            text(
                                k.lang,
                                "Bring the tourist back to ",
                                "Vrať turistu zpátky: "
                            ),
                            k.from
                        )
                        .expect("String write"),
                        _ => return Err(Error::Invalid),
                    }
                } else if step==0 && match family {Family::Tram|Family::Wreck|Family::Fire=>k.steps==2,Family::Getaway=>k.steps==4,Family::Taxi|Family::Ambulance|Family::Courier|Family::Fetch=>k.steps==3,Family::Tour=>false} {
                    self.text.push_str(title);
                } else if family==Family::Tram {
                    let (served,open)=k.tram.ok_or(Error::Invalid)?;
                    if open{write!(self.text,"{} ({served} {} 5)",text(k.lang,"Wait for everyone to get on and off","Počkej, až všichni nastoupí a vystoupí"),text(k.lang,"of","z")).expect("String write");}
                    else if k.from.len>0{if cs{write!(self.text,"Zastav na zastávce {} a otevři dveře ({served} z 5)",k.from)}else{write!(self.text,"Stop at {} and open the doors ({served} of 5)",k.from)}.expect("String write");}
                    else{write!(self.text,"{} ({served} {} 5)",text(k.lang,"Drive on to the next stop","Jeď na další zastávku"),text(k.lang,"of","z")).expect("String write");}
                } else if family==Family::Getaway {
                    let phase=step-usize::from(k.steps==4);
                    match phase {
                        0=>write!(self.text,"{}{}",text(k.lang,"Pick up Venca at ","Vyzvedni Vencu: "),k.from).expect("String write"),
                        1=>self.text.push_str(text(k.lang,"Lose the police","Setřes policii")),
                        2=>write!(self.text,"{}{}",text(k.lang,"Drop Venca at ","Vysaď Vencu: "),k.to).expect("String write"),
                        _=>return Err(Error::Invalid),
                    }
                } else if family==Family::Fire {
                    if k.fetch_marked{self.text.push_str(text(k.lang,"Put the fire out with the water cannon","Uhas požár vodním dělem"));}else{write!(self.text,"{}{}",text(k.lang,"Drive to the fire near ","Jeď k požáru, hoří poblíž: "),k.from).expect("String write");}
                } else if family == Family::Wreck {
                    if k.fetch_marked { self.text.push_str(text(k.lang,"Wreck the marked car: ram it until it catches fire", "Znič označené auto: narážej do něj, dokud nezačne hořet")); } else { write!(self.text,"{}{}",text(k.lang,"Find the debtor’s car near ", "Najdi dlužníkovo auto, stojí poblíž: "),k.from).expect("String write"); }
                } else if family == Family::Fetch {
                    if step == k.steps - 2 {
                        if k.fetch_marked {
                            self.text.push_str(text(
                                k.lang,
                                "Get into the marked car",
                                "Nasedni do označeného auta",
                            ));
                        } else {
                            write!(
                                self.text,
                                "{}{}",
                                text(k.lang, "Find the car near ", "Najdi auto, stojí poblíž: "),
                                k.from
                            )
                            .expect("String write");
                        }
                    } else {
                        write!(
                            self.text,
                            "{}{}",
                            text(
                                k.lang,
                                "Bring the car to the yard at ",
                                "Přivez auto na dvůr: "
                            ),
                            k.to
                        )
                        .expect("String write");
                    }
                } else if k.pedestrian {
                    let pickup = step == k.steps - 2;
                    write!(
                        self.text,
                        "{}{}",
                        match (cs, pickup) {
                            (false, true) => "Meet the sender at ",
                            (false, false) => "Meet the recipient at ",
                            (true, true) => "Vyzvedni zásilku u odesílatele: ",
                            (true, false) => "Předej zásilku příjemci: ",
                        },
                        if pickup { k.from } else { k.to }
                    )
                    .expect("String write");
                } else if step == k.steps - 2 {
                    write!(
                        self.text,
                        "{}{}",
                        match family {
                            Family::Taxi =>
                                text(k.lang, "Pick up your fare at ", "Naber zákazníka: "),
                            Family::Fire=>return Err(Error::Invalid),
                            Family::Ambulance=>text(k.lang,"Pick up the patient at ","Naber pacienta: "),
                            Family::Courier =>
                                text(k.lang, "Pick up the parcel at ", "Vyzvedni balík: "),
                            Family::Tram | Family::Tour | Family::Fetch | Family::Wreck | Family::Getaway => return Err(Error::Invalid),
                        },
                        k.from
                    )
                    .expect("String write");
                } else {
                    write!(
                        self.text,
                        "{}{}",
                        match family {
                            Family::Taxi =>
                                text(k.lang, "Drive your fare to ", "Odvez zákazníka: "),
                            Family::Fire=>return Err(Error::Invalid),
                            Family::Ambulance=>text(k.lang,"Take the patient to ","Odvez pacienta: "),
                            Family::Courier =>
                                text(k.lang, "Bring the parcel to ", "Doruč balík: "),
                            Family::Tram | Family::Tour | Family::Fetch | Family::Wreck | Family::Getaway => return Err(Error::Invalid),
                        },
                        k.to
                    )
                    .expect("String write");
                }
                wrap(&self.text, &mut self.scratch[1..4])?;
                let meta = &mut self.scratch[4];
                if let Some(left) = k.left {
                    write!(meta, "{}:{:02} - ", left / 60, left % 60).expect("String write");
                }
                if let Some((km, d)) = k.distance {
                    if km {
                        write!(meta, "{}.{:01} km - ", d / 10, d % 10)
                    } else {
                        write!(meta, "{d} m - ")
                    }
                    .expect("String write");
                }
                write!(meta, "{}", sop_core::money::kc(k.pay as f64,cs)).expect("String write");
                if let Some(secs) = k.away {
                    write!(
                        self.scratch[5],
                        "{}: {secs} s",
                        match (cs, k.cargo) {
                            (true, true) => "Vrať se do auta",
                            (true, false) => "Vrať se do vozu",
                            (false, true) => "Get back in the car",
                            (false, false) => "Get back in",
                        }
                    )
                    .expect("String write");
                }
                if let Some(handoff) = k.handoff {
                    handoff.write_action(&mut self.scratch[6], k.lang, self.pad, self.touch);
                }
                self.scratch[7].push_str(if self.touch {
                    if k.sure {
                        text(k.lang,"Tap here: again to give the job up","Klepni sem: znovu a je po práci")
                    } else {text(k.lang,"Tap here: give up","Klepni sem: vzdát to")}
                } else if self.pad {
                    if k.sure {text(k.lang,"DPAD>  again to give the job up","DPAD>  znovu a je po práci")}
                    else {text(k.lang,"DPAD>  give up","DPAD>  vzdát to")}
                } else if k.sure {
                    text(
                        k.lang,
                        "J  again to give the job up",
                        "J  znovu a je po práci",
                    )
                } else {
                    text(k.lang, "J  give up", "J  vzdát to")
                });
            }
        }
        if self.scratch.iter().any(|r| r.chars().count() > WIDTH) {
            return Err(Error::Limit);
        }
        Ok(())
    }
}
impl Cache {
    fn new<K>(i: Input<'_, K>) -> Result<Self, Error> {
        let s = i.snapshot;
        if [s.away, s.sure, s.note_left]
            .into_iter()
            .any(|n| !n.is_finite() || n < 0. || n > 1e9)
        {
            return Err(Error::Invalid);
        }
        if i.fetch_marked
            && (i.plan.is_none_or(|p| !matches!(p.family(), Family::Fetch | Family::Wreck | Family::Fire)) || s.state != MissionState::On)
        {
            return Err(Error::Invalid);
        }
        let empty = Name::new("")?;
        let family = if s.state == MissionState::Idle {
            None
        } else {
            Some(i.plan.ok_or(Error::Invalid)?.family())
        };
        let pedestrian =
            s.state != MissionState::Idle && i.plan.ok_or(Error::Invalid)?.pedestrian().is_some();
        if let Some(handoff) = i.handoff {
            let step = s.step.ok_or(Error::Invalid)?;
            if !pedestrian
                || s.state != MissionState::On
                || s.steps < 2
                || !matches!((handoff,step), (Handoff::TakeParcel,n) if n==s.steps-2)
                    && !matches!((handoff,step), (Handoff::HandOverParcel,n) if n==s.steps-1)
            {
                return Err(Error::Invalid);
            }
        }
        let minutes =
            if s.state == MissionState::Offer && family == Some(Family::Courier) && !pedestrian {
                let limit = i.plan.ok_or(Error::Invalid)?.dropoff_limit;
                if !limit.is_finite() || limit < 0. {
                    return Err(Error::Invalid);
                }
                Some(seconds(limit / 60., true)?)
            } else {
                None
            };
        let tram=i.plan.and_then(Plan::tram);
        let (from, to, pay) = if let Some(tram)=tram {
            (Name::new(tram.target().map_or("",|p|place_name(i.lang,&p.name)))?,empty,money(s.pay)?)
        } else if s.state == MissionState::Idle {
            (empty, empty, 0)
        } else {
            let p = i.plan.ok_or(Error::Invalid)?;
            (
                Name::new(place_name(i.lang, &p.from().name))?,
                Name::new(place_name(i.lang, &p.to().name))?,
                money(if s.state == MissionState::Offer {
                    p.pay + p.bonus / 2.
                } else {
                    s.pay
                })?,
            )
        };
        let is_tour = family == Some(Family::Tour);
        let job_steps = if is_tour { 5 } else if matches!(family,Some(Family::Tram|Family::Fire|Family::Wreck)) { 1 } else if family==Some(Family::Getaway){3}else{ 2 };
        if s.state == MissionState::On
            && (s.steps != job_steps && s.steps != job_steps + 1
                || s.step.is_none_or(|step| step >= s.steps))
        {
            return Err(Error::Invalid);
        }
        let sights = if is_tour {
            let [a, b, c] = i
                .plan
                .ok_or(Error::Invalid)?
                .tour()
                .ok_or(Error::Invalid)?
                .sights();
            [
                Name::new(place_name(i.lang, &a.name))?,
                Name::new(place_name(i.lang, &b.name))?,
                Name::new(place_name(i.lang, &c.name))?,
            ]
        } else {
            [empty; 3]
        };
        let tour_index = if is_tour && s.state == MissionState::On {
            s.step
                .and_then(|step| step.checked_sub(usize::from(s.steps == 6)))
        } else {
            None
        };
        let distance = if s.state == MissionState::On {
            if let Some(target) = i.target {
                if i.me
                    .into_iter()
                    .chain(target)
                    .any(|n| !n.is_finite() || n.abs() > 1e7)
                {
                    return Err(Error::Invalid);
                }
                let d = distance(i.me[0] - target[0], i.me[1] - target[1]);
                // missions.ts checks the step's handoff, not whether its
                // action is already reachable. Never show 0 m on approach.
                let parcel = pedestrian && s.step.is_some_and(|step| step >= s.steps - 2);
                Some(if parcel && d < 20. {
                    (false, d.ceil() as u64)
                } else if d < 1000. {
                    (false, (js_round(d / 10.) * 10.) as u64)
                } else {
                    (true, fixed1(d / 1000.))
                })
            } else {
                None
            }
        } else {
            None
        };
        let note = if s.state == MissionState::Idle && s.note_left > 0. {
            Some(match i.note.ok_or(Error::Invalid)? {
                Note::NoWork => NoteKey::NoWork,
                Note::GaveUp => NoteKey::GaveUp,
                Note::Failed(f) => NoteKey::Failed(f),
                Note::Done { paid } => NoteKey::Done(money(paid)?),
            })
        } else {
            None
        };
        let offer = if s.state == MissionState::Offer {
            Some(seconds(s.offer_left.ok_or(Error::Invalid)?, true)? as i64)
        } else {
            None
        };
        let left = if s.state == MissionState::On {
            s.left.map(|n| seconds(n, false)).transpose()?
        } else {
            None
        };
        Ok(Self {
            fetch_marked: i.fetch_marked,
            lang: i.lang,
            state: s.state,
            family,
            pedestrian,
            handoff: i.handoff,
            from,
            to,
            sights,
            tour_index,
            tram:tram.map(|t|(t.served,t.open.is_some())),
            offer,
            minutes,
            step: s.step,
            steps: s.steps,
            left,
            away: (s.state == MissionState::On && s.away > 1.)
                .then(|| (20. - s.away).ceil() as i64),
            cargo: s.cargo.is_some(),
            pay,
            distance,
            sure: s.sure > 0.,
            busy: i.busy,
            note,
        })
    }
}
fn seconds(n: f64, ceil: bool) -> Result<u64, Error> {
    if !n.is_finite() || n.abs() > 1e9 {
        return Err(Error::Invalid);
    }
    Ok(if ceil {
        n.max(0.).ceil()
    } else {
        n.max(0.).floor()
    } as u64)
}
fn money(n: f64) -> Result<i64, Error> {
    if !n.is_finite() || n.abs() >= 1e12 {
        return Err(Error::Invalid);
    }
    Ok(js_round(n) as i64)
}
/// JS toFixed(1), from the actual binary value, without decimal fit/offsets.
fn fixed1(n: f64) -> u64 {
    let b = n.to_bits();
    let e = ((b >> 52) & 2047) as i32 - 1023 - 52;
    let m = u128::from((b & ((1_u64 << 52) - 1)) | (1_u64 << 52)) * 10;
    if e >= 0 {
        return (m << e) as u64;
    }
    let shift = (-e) as u32;
    if shift >= 128 {
        return 0;
    }
    let whole = m >> shift;
    let rem = m & ((1_u128 << shift) - 1);
    (whole + u128::from(rem >= (1_u128 << (shift - 1)))) as u64
}
pub(crate) fn title(lang: Lang, family: Family) -> &'static str {
    match family {
        Family::Tram=>text(lang,"Tram shift","Směna v tramvaji"),
        Family::Taxi => text(lang, "Taxi fare", "Taxikaření"),
        Family::Ambulance=>text(lang,"Patient run","Převoz pacienta"),
        Family::Fire=>text(lang,"Fire call","Výjezd k požáru"),
        Family::Courier => text(lang, "Courier run", "Kurýrní zásilka"),
        Family::Tour => text(lang, "Sightseeing tour", "Vyhlídková jízda"),
        Family::Fetch => text(lang, "Bring a car", "Přivez auto"),
        Family::Wreck => text(lang, "Settle a debt", "Vyrovnat dluh"),
        Family::Getaway=>text(lang,"Getaway","Útěk"),
    }
}

pub(crate) fn failure(lang: Lang, f: Failure) -> &'static str {
    match f {
        Failure::PassengerKnocked => text(
            lang,
            "Your passenger was knocked over",
            "Někdo ti srazil pasažéra",
        ),
        Failure::FireExploded=>text(lang,"The car blew up before the fire was out","Auto vybuchlo dřív, než se ho podařilo uhasit"),
        Failure::CarWreck => text(lang, "The car is a wreck", "Z auta je vrak"),
        Failure::Away => text(
            lang,
            "You were out of the vehicle too long",
            "Moc dlouho mimo vůz",
        ),
        Failure::Timeout => text(lang, "You ran out of time", "Došel ti čas"),
        Failure::Wasted => text(lang, "You ended up in hospital", "Skončilo to v nemocnici"),
        Failure::Busted => text(lang, "You were arrested", "Zatkli tě"),
        Failure::HandoffInterrupted => {
            text(lang, "The handoff was interrupted", "Předání se přerušilo")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer_key() -> Cache {
        let empty = Name::new("").unwrap();
        Cache {
            lang: Lang::Cs,
            state: MissionState::Offer,
            family: Some(Family::Tram),
            tram: Some((0, false)),
            offer: Some(12),
            from: empty,
            to: empty,
            sights: [empty; 3],
            tour_index: None,
            minutes: None,
            step: None,
            steps: 1,
            left: None,
            away: None,
            cargo: false,
            pay: 0,
            distance: None,
            sure: false,
            busy: false,
            note: None,
            handoff: None,
            pedestrian: false,
            fetch_marked: false,
        }
    }

    #[test]
    fn dispatch_and_marked_objectives_follow_the_current_job_in_both_languages() {
        let mut card = State::default();
        for (family, steps, sender, offer) in [
            (Family::Fire, 1, "Operační středisko hasičů", "Hoří auto, nejblíž je to sem: Újezd."),
            (Family::Wreck, 1, "Jarka", "Jeden, kdo dluží Jarce, parkuje poblíž: Újezd."),
            (Family::Getaway, 3, "Venca od štamgastů", "Vencu je potřeba vyzvednout tady: Újezd,"),
        ] {
            let key = Cache { family: Some(family), steps, tram: None,
                from: Name::new("Újezd").unwrap(), to: Name::new("Anděl").unwrap(), ..offer_key() };
            card.render(key).unwrap();
            assert_eq!(card.scratch[0],format!("{sender} - nabídka práce"));
            assert!(card.scratch[1].starts_with(offer));
            let running = Cache {state:MissionState::On, step:Some(0), offer:None, ..key};
            card.render(running).unwrap();
            match family {
                Family::Getaway => {
                    assert_eq!(card.scratch[1],"Vyzvedni Vencu: Újezd");
                    card.render(Cache{step:Some(2),..running}).unwrap();
                    assert_eq!(card.scratch[1],"Vysaď Vencu: Anděl");
                }
                Family::Wreck => {
                    assert_eq!(card.scratch[0],"Vyrovnat dluh");
                    assert_eq!(card.scratch[1],"Najdi dlužníkovo auto, stojí poblíž: Újezd");
                    card.render(Cache{fetch_marked:true,..running}).unwrap();
                    assert_eq!(card.scratch[1],"Znič označené auto: narážej do něj, dokud nezačne hořet");
                    card.render(Cache{lang:Lang::En,..running}).unwrap();
                    assert_eq!(card.scratch[1],"Find the debtor's car near Újezd");
                    card.render(Cache{lang:Lang::En, fetch_marked:true,..running}).unwrap();
                    assert_eq!(card.scratch[1],"Wreck the marked car: ram it until it catches fire");
                }
                Family::Fire => assert_eq!(card.scratch[1],"Jeď k požáru, hoří poblíž: Újezd"),
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn idle_prompt_tracks_device_and_busy_state() {
        let mut card = State::default();
        let idle = Cache { state:MissionState::Idle, family:None, offer:None, ..offer_key() };
        for (touch,pad,label) in [(false,false,"J  hledat práci"),(false,true,"DPAD>  hledat práci"),
            (true,false,"Klepni sem: hledat práci")] {
            card.set_device(touch,pad);
            card.render(idle).unwrap();
            assert_eq!(card.scratch[0],label);
            card.render(Cache{busy:true,..idle}).unwrap();
            assert!(card.scratch.iter().all(String::is_empty));
        }
    }

    #[test]
    fn czech_shift_offer_and_each_door_phase_fit_the_retained_card() {
        let mut card = State::default();
        let mut key = offer_key();
        let body = |s: &State| s.scratch[1..4].join(" ").trim().to_owned();
        card.render(key).unwrap();
        assert!(card.scratch[0].starts_with("Dispečink tramvají"));
        assert_eq!(body(&card), "Když už jsi v kabině: čeká tě 5 zastávek. Na každé zastav a otevři dveře.");
        card.set_device(true,false);
        card.render(key).unwrap();
        assert_eq!(card.scratch[7],"Klepni sem: vzít práci - Klepni sem: jinou - 12 s");
        card.render(Cache{lang:Lang::En,..key}).unwrap();
        assert_eq!(card.scratch[7],"Tap here: take the job - Tap here: another one - 12 s");
        card.set_device(false,true);
        card.render(key).unwrap();
        assert_eq!(card.scratch[7],"DPAD> vzít práci - K jinou - 12 s");
        card.set_device(false,false);
        key.state = MissionState::On;
        key.offer = None;
        key.step = Some(0);
        key.left = Some(240);
        for (open, name, goal) in [
            (false, "Újezd", "Zastav na zastávce Újezd a otevři dveře"),
            (true, "Újezd", "Počkej, až všichni nastoupí a vystoupí"),
            (false, "", "Jeď na další zastávku"),
        ] {
            key.from = Name::new(name).unwrap();
            key.tram = Some((2, open));
            card.render(key).unwrap();
            assert_eq!(card.scratch[0], "Směna v tramvaji");
            assert_eq!(body(&card), format!("{goal} (2 z 5)"));
            card.set_device(true,false);
            card.render(key).unwrap();
            assert_eq!(card.scratch[7],"Klepni sem: vzdát to");
            card.render(Cache{sure:true,lang:Lang::En,..key}).unwrap();
            assert_eq!(card.scratch[7],"Tap here: again to give the job up");
            card.set_device(false,true);
            card.render(key).unwrap();
            assert_eq!(card.scratch[7],"DPAD>  vzdát to");
            card.set_device(false,false);
            assert!(card.scratch.iter().all(|row| row.chars().count() <= WIDTH));
        }
    }
}
