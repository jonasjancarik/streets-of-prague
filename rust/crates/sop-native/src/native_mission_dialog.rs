//! Source portraits.ts Dialog/talk ownership; text only, not portrait readiness.
use sop_app::persistence::preferences::Lang;
use sop_core::taxi_mission::{Family, Plan};
use std::sync::Arc;

pub const ROWS: usize = 14;
pub const WIDTH: usize = 64;
pub const MAX_NAME: usize = 128;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Busy,
    Invalid,
    Limit,
    Stale,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Busy => "conversation is already active",
            Self::Invalid => "mission presentation input is invalid",
            Self::Limit => "mission presentation exceeds the native text limit",
            Self::Stale => "conversation lease is stale or belongs to another context",
        })
    }
}
impl std::error::Error for Error {}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Completion {
    Pending,
    Finished,
    Cancelled,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    E,
    Enter,
    Space,
    Pointer,
    Other,
}
/// Read-only identity of one actual displayed line; no runtime/actor authority.
#[derive(Clone,Debug)]
pub struct PictureKey {owner:Arc<()>,pub generation:u64,pub run:u64,pub line:usize,pub who:&'static str}
impl PartialEq for PictureKey {fn eq(&self,b:&Self)->bool{Arc::ptr_eq(&self.owner,&b.owner)&&self.generation==b.generation&&self.run==b.run&&self.line==b.line&&self.who==b.who}}
impl Eq for PictureKey{}
/// A linear, context-bound conversation token. Run numbers alone are not unique.
#[derive(Debug)]
pub struct Lease {
    owner: Arc<()>,
    generation: u64,
    run: u64,
}
impl Lease {
    pub fn run(&self) -> u64 {
        self.run
    }
}
#[derive(Debug)]
pub struct Line {
    pub who: &'static str,
    pub name: &'static str,
    /// Full prepared source text, including original punctuation.
    pub text: String,
    pub objective: Option<&'static str>,
}
/// Prepare before the mission accepts the run. No gameplay or lease mutation.
pub struct Prepared {
    run: u64,
    lang: Lang,
    lines: Vec<Line>,
    rows: Vec<[String; ROWS]>,
}
impl Prepared {
    pub fn taxi(run: u64, plan: &Plan, lang: Lang) -> Result<Self, Error> {
        if plan.family() != Family::Taxi {
            return Err(Error::Invalid);
        }
        Self::job(run, plan, lang)
    }
    pub fn job(run: u64, plan: &Plan, lang: Lang) -> Result<Self, Error> {
        if run == 0 {
            return Err(Error::Invalid);
        }
        Self::job_text(plan, lang)?.bind_run(run)
    }
    /// Core's preflight_accept has no run yet. Retain all prepared text here,
    /// then bind the actual run passed to Host::begin_dialog without rebuilding.
    pub fn taxi_text(plan: &Plan, lang: Lang) -> Result<Self, Error> {
        if plan.family() != Family::Taxi {
            return Err(Error::Invalid);
        }
        Self::job_text(plan, lang)
    }
    /// Actual family/recipe supplied by the scheduler, never inferred from
    /// pictures or used to select/accept a job here. One or two Source lines.
    pub fn job_text(plan: &Plan, lang: Lang) -> Result<Self, Error> {
        for name in [&plan.from().name, &plan.to().name] {
            if name.chars().count() > MAX_NAME || name.chars().any(char::is_control) {
                return Err(Error::Limit);
            }
        }
        let from = place_name(lang, &plan.from().name);
        let to = place_name(lang, &plan.to().name);
        let foot = plan.pedestrian().is_some();
        if let Some(tour) = plan.tour() {
            for at in tour.sights() {
                if at.name.chars().count() > MAX_NAME || at.name.chars().any(char::is_control) {
                    return Err(Error::Limit);
                }
            }
        }
        if plan.briefing().len() != if foot { 1 } else { 2 } {
            return Err(Error::Invalid);
        }
        let (who, name, lines) = if foot {
            if plan.family() != Family::Courier {
                return Err(Error::Invalid);
            }
            (
                "courier",
                text(lang, "Fofr dispatch", "Dispečink Fofru"),
                vec![text(lang, plan.briefing()[0], "Odesílatele poznáš podle zelené šipky. Až si zásilku vyzvedneš, šipka ti ukáže příjemce.").to_owned()],
            )
        } else {
            match (plan.family(), lang) {
                (Family::Taxi, Lang::En) => (
                    "driver",
                    "Taxi dispatch",
                    vec![
                        plan.briefing()[0].to_owned(),
                        format!(
                            "Pick the fare up at {from} and take them to {to}. What the meter says is yours. Most of it."
                        ),
                    ],
                ),
                (Family::Taxi, Lang::Cs) => (
                    "driver",
                    "Dispečink taxi",
                    vec![
                        "Tak ty máš jedno z našich aut. Dobře. Tak budeš jezdit pro nás.".into(),
                        format!(
                            "Zákazník čeká tady: {from}. Chce sem: {to}. Co ukáže taxametr, je tvoje. Většina."
                        ),
                    ],
                ),
                (Family::Tram,Lang::En)=>("conductor","Tram control",plan.briefing().iter().map(|line|(*line).to_owned()).collect()),
                (Family::Tram, Lang::Cs) => (
                    "conductor",
                    "Dispečink tramvají",
                    vec![
                        "Ta tramvaj má cestující a jízdní řád, ať ji řídí kdokoli.".into(),
                        "Na každé zastávce zastav, otevři dveře a počkej, až lidi nastoupí a vystoupí. Zastávek: 5. Pak tomu budeme říkat směna.".into(),
                    ],
                ),
                (Family::Fire,Lang::En)=>("foreman","Fire control",plan.briefing().iter().map(|line|line.replace("{at}",from)).collect()),
                (Family::Fire,Lang::Cs)=>("foreman","Operační středisko hasičů",vec!["Máš naši cisternu a všechny ostatní jsou na výjezdu. Takže je to na tobě.".into(),format!("Hoří auto, nejblíž je to sem: {from}. Dojeď tam a uhas ho vodním dělem, než bouchne.")]),
                (Family::Ambulance,Lang::En)=>("paramedic-f","Ambulance control",vec![plan.briefing()[0].into(),format!("Pick them up at {from} and get them to {to}. Gently, if you can.")]),
                (Family::Ambulance,Lang::Cs)=>("paramedic-f","Dispečink záchranky",vec!["Nebudu se ptát, kde se u tebe ta sanitka vzala. Mám pacienta a žádnou posádku.".into(),format!("Pacient čeká tady: {from}. Odvez ho sem: {to}. Šetrně, jestli to půjde.")]),
                (Family::Courier, Lang::En) => (
                    "courier",
                    "Fofr dispatch",
                    vec![
                        plan.briefing()[0].to_owned(),
                        format!(
                            "Pick the parcel up at {from} and get it to {to}. On foot, by bike, by car: your business. Late is ours."
                        ),
                    ],
                ),
                (Family::Courier, Lang::Cs) => (
                    "courier",
                    "Dispečink Fofru",
                    vec![
                        "Nová tvář? To nevadí. Fofr doveze cokoli kamkoli a nikdo se neptá jak."
                            .into(),
                        format!(
                            "Balík čeká tady: {from}. Patří sem: {to}. Pěšky, na kole, autem, to je tvoje věc. Zpoždění je naše."
                        ),
                    ],
                ),
                (Family::Getaway, Lang::En)=>("bouncer","Venca from the Regulars",vec![plan.briefing()[0].into(),format!("Pick me up at {from}. They’ll be on us straight away: lose them, then drop me at {to}. Not before.")]),
                (Family::Getaway, Lang::Cs)=>("bouncer","Venca od štamgastů",vec!["Menší nedorozumění u baru. Policii to vtipný nepřišlo.".into(),format!("Vyzvedni mě tady: {from}. Hned se na nás pověsí: setřes je a pak mě vysaď tady: {to}. Ne dřív.")]),
                (Family::Wreck, Lang::En) => ("barmaid", "Jarka", plan.briefing().iter().map(|line| line.replace("{at}", from)).collect()),
                (Family::Wreck, Lang::Cs) => ("barmaid", "Jarka", vec!["Útratu mi dluží od jara. Domlouvání nepomohlo.".into(), format!("Jeho auto stojí poblíž: {from}. Narážej do něj, dokud nechytne, ať to stojí, co to stojí: chci slyšet, že hoří. A nikomu se nic nestane, jasný?")]),
                (Family::Fetch,Lang::En)=>("mechanic","Jarka’s cousin Láďa",vec![plan.briefing()[0].into(),format!("It’s parked near {from}. Bring it to my yard at {to}. Every dent comes off your pay.")]),
                (Family::Fetch,Lang::Cs)=>("mechanic","Jarčin bratranec Láďa",vec!["Jarka říká, že umíš řídit. Fajn. Potřebuju auto a majitel to zatím vědět nemusí.".into(),format!("Stojí u místa {from}. Přivez mi ho na dvůr: {to}. Každá promáčklina jde z tvý odměny.")]),
                (Family::Tour, lang) => {
                    let [a, b, c] = plan
                        .tour()
                        .ok_or(Error::Invalid)?
                        .sights()
                        .map(|p| place_name(lang, &p.name));
                    if lang == Lang::Cs {
                        ("driver","Dispečink taxi",vec![
                        "Turisti. Platí v eurech a chtějí vidět všechno, aniž by vystoupili.".into(),
                        format!("Naber je tady: {from}, projeď kolem: {a}, {b} a {c} a vrať je zpátky. Kolem památek pomalu, jestli to půjde."),
                    ])
                    } else {
                        (
                            "driver",
                            "Taxi dispatch",
                            vec![
                                plan.briefing()[0].into(),
                                format!(
                                    "Pick them up at {from}, drive past {a}, {b} and {c}, and bring them back. Slowly past the sights, if you can."
                                ),
                            ],
                        )
                    }
                }
            }
        };
        let lines: Vec<_> = lines
            .into_iter()
            .map(|text| Line { who, name, text, objective: None })
            .collect();
        Self::from_lines(lang, lines)
    }
    fn from_lines(lang: Lang, lines: Vec<Line>) -> Result<Self, Error> {
        let mut rows: Vec<_> = (0..lines.len()).map(|_| empty_rows()).collect();
        for (i, line) in lines.iter().enumerate() {
            rows[i][0].push_str(line.name);
            wrap(&line.text, &mut rows[i][2..12])?;
            if let Some(objective) = line.objective {
                wrap(objective, &mut rows[i][10..13])?;
            }
            rows[i][13].push_str(footer(lang, i + 1 < lines.len()));
        }
        Ok(Self {
            run: 0,
            lang,
            lines,
            rows,
        })
    }
    pub fn bind_run(mut self, run: u64) -> Result<Self, Error> {
        if run == 0 || (self.run != 0 && self.run != run) {
            return Err(Error::Invalid);
        }
        self.run = run;
        Ok(self)
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Status {
    pub active: bool,
    pub run: Option<u64>,
    /// One-based currently displayed source line; None after completion.
    pub line: Option<usize>,
    pub portrait_ready: bool,
}
pub struct State {
    owner: Arc<()>,
    generation: u64,
    prepared: Option<Prepared>,
    line: usize,
    completion: Completion,
    lang: Lang,
    empty: [String; ROWS],
}
impl Default for State {
    fn default() -> Self {
        Self {
            owner: Arc::new(()),
            generation: 0,
            prepared: None,
            line: 0,
            completion: Completion::Cancelled,
            lang: Lang::En,
            empty: empty_rows(),
        }
    }
}
impl State {
    /// Validate cold publication capacity before a host reserves actor resources.
    /// This does not consume Prepared, a lease, generation or active dialog.
    pub fn preflight_play(&self) -> Result<(), Error> {
        if self.active() {
            return Err(Error::Busy);
        }
        self.generation.checked_add(1).ok_or(Error::Limit)?;
        Ok(())
    }
    pub fn play(&mut self, prepared: Prepared) -> Result<Lease, Error> {
        self.preflight_play()?;
        if prepared.run == 0 {
            return Err(Error::Invalid);
        }
        let run = prepared.run;
        self.activate(prepared);
        Ok(Lease { owner: Arc::clone(&self.owner), generation: self.generation, run })
    }
    /// A preview owns a generation and portraits, never a job or its lease.
    #[cfg(not(target_arch="wasm32"))]
    pub fn preview(&mut self, lang: Lang) -> Result<(), Error> {
        self.preflight_play()?;
        let prepared=Prepared::from_lines(lang,vec![
            Line {
                who: "marek", name: "Marek",
                text: "Come around the back. Don\u{2019}t use the main entrance. I\u{2019}ll be waiting by the tram stop.".into(),
                objective: Some(if lang==Lang::Cs {"Nov\u{fd} \u{fa}kol  Meet Marek behind the block"} else {"New objective  Meet Marek behind the block"}),
            },
            Line {
                who: "policewoman", name: "Officer Nov\u{e1}kov\u{e1}",
                text: "You there. Seen a man in a green jacket come this way?".into(),
                objective: None,
            },
        ])?;
        self.activate(prepared);
        Ok(())
    }
    fn activate(&mut self,prepared:Prepared) {
        self.lang = prepared.lang;
        self.prepared = Some(prepared);
        self.generation += 1;
        self.line = 0;
        self.completion = Completion::Pending;
    }
    /// Like source i18n: prepared line text stays fixed; next() gets the new footer.
    pub fn set_language(&mut self, lang: Lang) {
        self.lang = lang;
    }
    pub fn active(&self) -> bool {
        self.completion == Completion::Pending && self.prepared.is_some()
    }
    pub fn handle(&mut self, key: Key) -> bool {
        if !self.active() {
            return false;
        }
        if key != Key::Other {
            self.line += 1;
            if self.line == self.prepared.as_ref().expect("active prepared").lines.len() {
                self.completion = Completion::Finished;
            } else {
                self.refresh_footer();
            }
        }
        // Main must consume all keys while talking, including non-advancing keys.
        true
    }
    fn refresh_footer(&mut self) {
        if let Some(p) = &mut self.prepared {
            let row = &mut p.rows[self.line][13];
            row.clear();
            row.push_str(footer(self.lang, self.line + 1 < p.lines.len()));
        }
    }
    fn check(&self, lease: &Lease) -> Result<(), Error> {
        if !Arc::ptr_eq(&self.owner, &lease.owner)
            || self.generation != lease.generation
            || self.prepared.as_ref().map(|p| p.run) != Some(lease.run)
        {
            Err(Error::Stale)
        } else {
            Ok(())
        }
    }
    pub fn completion(&self, lease: &Lease) -> Result<Completion, Error> {
        self.check(lease)?;
        Ok(self.completion)
    }
    pub fn end(&mut self, lease: Lease) -> Result<Completion, Error> {
        self.check(&lease)?;
        if self.completion == Completion::Pending {
            self.completion = Completion::Cancelled;
        }
        Ok(self.completion)
    }
    pub fn picture_matches(&self,key:&PictureKey)->bool{
        self.active()&&Arc::ptr_eq(&self.owner,&key.owner)&&self.generation==key.generation&&self.prepared.as_ref().is_some_and(|p|p.run==key.run)&&self.line==key.line&&self.current_line().is_some_and(|l|l.who==key.who)
    }
    pub fn picture_key(&self)->Option<PictureKey>{let line=self.current_line()?;Some(PictureKey{owner:self.owner.clone(),generation:self.generation,run:self.prepared.as_ref()?.run,line:self.line,who:line.who})}
    pub fn current_line(&self) -> Option<&Line> {
        self.active()
            .then(|| &self.prepared.as_ref().expect("active prepared").lines[self.line])
    }
    pub fn rows(&self) -> &[String; ROWS] {
        if self.active() {
            &self.prepared.as_ref().expect("active prepared").rows[self.line]
        } else {
            &self.empty
        }
    }
    pub fn status(&self) -> Status {
        Status {
            active: self.active(),
            run: self.prepared.as_ref().map(|p| p.run).filter(|r|*r!=0),
            line: self.active().then_some(self.line + 1),
            portrait_ready: false,
        }
    }
}
fn footer(lang: Lang, more: bool) -> &'static str {
    match (lang, more) {
        (Lang::En, true) => "E  Next",
        (Lang::En, false) => "E  Continue",
        (Lang::Cs, true) => "E  Dál",
        (Lang::Cs, false) => "E  Pokračovat",
    }
}
pub(crate) fn text<'a>(lang: Lang, en: &'a str, cs: &'a str) -> &'a str {
    if lang == Lang::Cs { cs } else { en }
}
/// Source cs.ts taxi destination names; actual map names otherwise pass through.
pub(crate) fn place_name(lang: Lang, name: &str) -> &str {
    if lang == Lang::En {
        return name;
    }
    match name {
        "Old Town Square" => "Staroměstské náměstí",
        "Wenceslas Square" => "Václavské náměstí",
        "Main Station" => "Hlavní nádraží",
        "Charles Square" => "Karlovo náměstí",
        "Prague Castle" => "Pražský hrad",
        "the marked footpath" => "vyznačená pěší cesta",
        _ => name,
    }
}
pub(crate) fn empty_rows<const N: usize>() -> [String; N] {
    std::array::from_fn(|_| String::with_capacity(WIDTH * 4))
}
/// Native bitmap display adaptation only; Line.text and source data stay intact.
pub(crate) fn display_char(c: char) -> char {
    match c {
        '‘' | '’' => '\'',
        '“' | '”' => '"',
        '–' | '—' => '-',
        c if c.is_control() => ' ',
        c => c,
    }
}
/// Bounded, allocation-free word wrapping into already retained rows. No accepted
/// text is silently truncated; oversized content refuses preparation.
pub(crate) fn wrap(value: &str, rows: &mut [String]) -> Result<(), Error> {
    let mut row = 0;
    let mut width = 0;
    for word in value.split_whitespace() {
        let n = word.chars().count();
        if width > 0 && width + 1 + n > WIDTH {
            row += 1;
            width = 0;
        }
        if row >= rows.len() {
            return Err(Error::Limit);
        }
        if width > 0 {
            rows[row].push(' ');
            width += 1;
        }
        for c in word.chars() {
            if width == WIDTH {
                row += 1;
                width = 0;
            }
            if row >= rows.len() {
                return Err(Error::Limit);
            }
            rows[row].push(display_char(c));
            width += 1;
        }
    }
    Ok(())
}
#[cfg(test)]
mod preflight_tests {
    use super::*;
    #[test]
    fn exhausted_dialog_context_refuses_before_publication() {
        let s = State {
            generation: u64::MAX,
            ..Default::default()
        };
        assert_eq!(s.preflight_play(), Err(Error::Limit));
        assert_eq!(s.generation, u64::MAX);
        assert!(!s.active());
    }
    #[cfg(not(target_arch="wasm32"))]
    #[test]
    fn preview_switches_speaker_without_a_job_or_stale_objective() {
        let mut state=State::default();
        state.preview(Lang::En).unwrap();
        assert_eq!(state.status().run,None);
        assert!(state.rows()[10].contains("Meet Marek"));
        let first=state.picture_key().unwrap();
        assert_eq!(first.who,"marek");
        assert_eq!(state.preview(Lang::En),Err(Error::Busy));
        assert!(state.handle(Key::Other) && state.picture_matches(&first));
        assert!(state.handle(Key::Enter));
        assert!(!state.picture_matches(&first));
        assert_eq!(state.current_line().unwrap().who,"policewoman");
        assert!(state.rows()[10].is_empty());
        assert!(state.handle(Key::Space) && !state.active());
        state.preflight_play().unwrap();
    }
    #[test]
    fn portrait_line_identity_never_survives_advance_cancel_or_foreign_owner(){
        let prepared=||Prepared{run:1,lang:Lang::En,lines:vec![Line{objective:None,who:"courier",name:"Fofr",text:"First".into()},Line{objective:None,who:"courier",name:"Fofr",text:"Second".into()}],rows:vec![empty_rows(),empty_rows()]};
        let mut state=State::default();let lease=state.play(prepared()).unwrap();let old=state.picture_key().unwrap();
        let mut other=State::default();let _foreign=other.play(prepared()).unwrap();assert!(!other.picture_matches(&old));
        assert!(state.picture_matches(&old));state.handle(Key::E);assert!(!state.picture_matches(&old));
        let next=state.picture_key().unwrap();assert_eq!(next.who,old.who);assert_ne!(next,old);
        state.end(lease).unwrap();assert!(!state.picture_matches(&next));
        let _new=state.play(prepared()).unwrap();assert!(!state.picture_matches(&old));assert!(!state.picture_matches(&next));
    }

}
