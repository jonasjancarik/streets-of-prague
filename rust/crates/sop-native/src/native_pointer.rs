//! Pointer input for the actual published Native HUD and Source poster.
//! Panels keep their own row/selection ownership. Clicks use native_key, hence
//! the same commands, validation, confirmations and storage/restore ownership.
use crate::*;
mod battery;
mod doors;
mod grip;
mod mirrors;
use crate::native_mission_hud::Handoff;
use sop_app::mvp::PointerInput;
use sop_app::persistence::preferences::SettingsTab;
use sop_render::street_touch::corners::{Command as Corner, Corners};

const TABS: [SettingsTab; 5] = [
    SettingsTab::Game, SettingsTab::Display, SettingsTab::Controls, SettingsTab::Sound, SettingsTab::More,
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Panel {
    #[default]
    None,
    Busy,
    Start,
    StartMap,
    Line9,
    Pause,
    Audio,
    Camera,
    Settings,
    Saves,
    Transfer,
    Help,
    MapSearch,
    Taxi,
    Weather,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Target {
    panel: Panel,
    item: Option<usize>,
    key: KeyCode,
    witness: u64,
}
impl Target {
    // The tab strip and its close button share the published dialog revision.
    // None distinguishes the header close from a tab index and from Esc in
    // the footer, which navigates back one level in the native panels.
    fn closes_settings(self) -> bool {
        self.key == KeyCode::Tab && self.item.is_none()
            && matches!(self.panel,Panel::Pause|Panel::Audio|Panel::Settings|Panel::Help|Panel::Camera|Panel::Weather|Panel::Saves)
    }
    fn tab(self) -> Option<SettingsTab> {
        if self.key != KeyCode::Tab || !matches!(self.panel,Panel::Pause|Panel::Audio|Panel::Settings|Panel::Help|Panel::Camera|Panel::Weather|Panel::Saves) {
            return None;
        }
        TABS.get(self.item?).copied()
    }
    // taxi.ts binds [data-pick] to pointerdown. The separate Close
    // affordance and other panels retain their validated release.
    fn taxi_pick(self) -> bool {
        self.panel == Panel::Taxi && matches!(self.key,
            KeyCode::Digit0 | KeyCode::Digit1 | KeyCode::Digit2 | KeyCode::Digit3 |
            KeyCode::Digit4 | KeyCode::Digit5 | KeyCode::Digit6 | KeyCode::Digit7 |
            KeyCode::Digit8 | KeyCode::Digit9)
    }
    fn corner(button: Corner, epoch: u32) -> Self {
        let key = match button {
            Corner::Settings => KeyCode::KeyP,
            Corner::Sound => KeyCode::KeyM,
            Corner::Fullscreen => KeyCode::NumpadEnter,
            Corner::Map => KeyCode::KeyN,
            Corner::Feedback => KeyCode::F1,
            Corner::Credits => KeyCode::KeyC,
            Corner::Controls => KeyCode::KeyH,
        };
        Self {panel:Panel::None, item:None, key, witness:u64::from(epoch)}
    }
    fn parcel(self) -> Option<Handoff> {
        match (self.panel, self.key, self.item) {
            (Panel::None, KeyCode::KeyE, Some(3)) => Some(Handoff::TakeParcel),
            (Panel::None, KeyCode::KeyE, Some(4)) => Some(Handoff::HandOverParcel),
            _ => None,
        }
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct JobCard {
    count: usize,
    id:(u64,bool),
    first:usize,
    revision:u64,
}
impl JobCard {
    pub fn work_prompt(self, visible:&[String], revision:u64)->Option<&str> {
        if self.revision != revision {return None;}
        job_label(visible.get(self.first)?)
    }
    pub fn spoken(self, visible: &[String], revision: u64) -> Option<(u64, &[String])> {
        // A one-line street shortcut is not a running job or an offer.
        if self.revision != revision || !(2..=native_mission_hud::ROWS).contains(&self.count) {
            return None;
        }
        Some((self.id.0, visible.get(self.first..self.first.checked_add(self.count)?)?))
    }
    // Source keeps missions.card() alive independently of ride.render().
    // Keep the entire transit suffix intact so each existing fare, timetable
    // and destination witness is still relative to its published first row.
    pub fn alongside(
        renderer:&mut sop_render::Renderer, heading:&str, rows:&[String], [width,height]:[u32;2],
        mission:Option<&mut native_mission_runtime::NativeMissionRuntime>, door:Option<usize>, board:Option<sop_render::DepartureBadges>,
    )->Result<Option<Self>>{
        let stage_door=|renderer:&mut sop_render::Renderer|{
            if let Some(badges)=board && rows.len()==12 {renderer.stage_departures(badges,rows.len());}
            if let Some(i)=door && let Some(line)=rows.get(i){
                renderer.stage_row_action(rows.len()-1-i,line);
            }
        };
        if let Some(runtime)=mission {
            let tone=runtime.job_tone();
            let id=runtime.pointer_card();
            let card=runtime.rows()?;
            let count=card.iter().filter(|line|!line.is_empty()).count();
            // Never push a visible fare or stop off the bottom of the window.
            if count!=0 && height>=16+20*(count+rows.len()) as u32{
                if let Some(tone)=tone{renderer.stage_job_tone(tone,card,true,rows.len());}
                stage_door(renderer);
                if let Some(shown)=renderer.gameplay_cards(heading,card,rows,width,height){
                    return Ok(Self::above_street(renderer,shown,rows,id));
                }
            }
        }
        stage_door(renderer);
        // Vehicle rows reserve space for changing door and fare prompts,
        // even on rides without a stop board. Keep those slots transparent.
        renderer.transit_hud(heading,rows,width,height);
        Ok(None)
    }

    pub fn offer_meter(self, remaining: Option<f64>) -> Option<(usize, f64)> {
        let row = self.first + self.count.checked_sub(1)?;
        Some((row, remaining? / 20.)) // missions.ts OFFER in simulation seconds
    }
    pub fn published(renderer:&sop_render::Renderer,rows:&[String],offset:usize,id:Option<(u64,bool)>)->Option<Self>{
        let id=id?;
        let visible=renderer.hud_lines()?;
        if !visible.ends_with(rows) || offset+native_mission_hud::ROWS>rows.len(){return None;}
        Some(Self {id,first:visible.len()-rows.len()+offset,count:native_mission_hud::ROWS,revision:renderer.hud_layout()?.revision})
    }
    pub fn above_street(renderer:&sop_render::Renderer, count:usize, street:&[String], id:Option<(u64,bool)>)->Option<Self>{
        Self::from_rows(renderer.hud_lines()?,count,street,id,renderer.hud_layout()?.revision)
    }
    fn from_rows(visible:&[String],count:usize,suffix:&[String],id:Option<(u64,bool)>,revision:u64)->Option<Self>{
        let before=visible.strip_suffix(suffix)?;
        Some(Self {id:id?, first:before.len().checked_sub(count)?, count, revision})
    }
    // The street reminder shares its row with save status and map hints.
    // Only the actual job suffix is a control.
    pub fn shortcut(renderer:&sop_render::Renderer,street:&[String],id:Option<(u64,bool)>)->Option<Self>{
        let before=renderer.hud_lines()?.strip_suffix(street)?;
        job_suffix(street.get(2)?)?;
        Some(Self{id:id?,first:before.len()+2,count:1,revision:renderer.hud_layout()?.revision})
    }
    fn hit(self,row:usize,column:usize,line:&str)->Option<Target>{
        let i=row.checked_sub(self.first)?;
        if i>=self.count || line.is_empty(){return None;}
        if self.count==1 {
            let start=job_suffix(line)?;
            return (column>=start && column<line.chars().count()).then_some(Target{
                panel:Panel::None,item:Some(2),key:KeyCode::KeyJ,witness:self.id.0
            });
        }
        // Native stages Source's separate #action immediately above the
        // give-up footer. The compact card strips empty rows before it.
        if i+2==self.count && let Some(step)=Handoff::from_action(line) {
            return (column<line.chars().count()).then_some(Target{
                panel:Panel::None,item:Some(if step==Handoff::TakeParcel {3} else {4}),
                key:KeyCode::KeyE,witness:self.id.0
            });
        }
        // main.ts routes the whole card to J except the explicit job-no
        // span. Count glyphs after localization and the controller labels.
        let another=i+1==self.count && line.split_once(" - ").is_some_and(|(take,tail)|{
            let span=tail.split(" - ").next().unwrap_or_default();
            let start=take.chars().count()+3;
            matches!(span,"K another one"|"K jinou"|"Tap here: another one"|"Klepni sem: jinou")
                && (start..start+span.chars().count()).contains(&column)
        });
        Some(Target {panel:Panel::None,item:Some(usize::from(self.id.1)),key:if another{KeyCode::KeyK}else{KeyCode::KeyJ},witness:self.id.0})
    }
}
fn job_suffix(line:&str)->Option<usize>{
    job_label(line).map(|label| line[..line.len()-label.len()].chars().count())
}
fn job_label(line:&str)->Option<&str>{
    ["Tap here: look for work","Klepni sem: hledat práci","Tap: jobs","Klepni: práce",
        "J  look for work","J  hledat práci","DPAD>  look for work","DPAD>  hledat práci",
        "J JOBS","J ZAKÁZKY","DPAD> JOBS","DPAD> ZAKÁZKY"].into_iter()
        .find_map(|s|line.strip_suffix(s).filter(|p|p.is_empty()||p.ends_with("  ")).map(|_|s))
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct Street {
    revision:u64,
    nav:u32,
    hints:Option<(u8,bool)>,
    radio:Option<(usize,u64,Option<i32>)>,
}
// Four controls plus Off and all station indices, bound to the exact
// station at press time so a delayed release cannot toggle a replacement.
const RADIO_ACTIONS:usize=5+sop_app::sound::radio::STATIONS.len();
impl Street {
    pub fn published_directions(self, rows:&[String], turn:Option<(u64,u64)>)
        ->Option<crate::native_live_status::Directions<'_>>
    {
        if self.nav == 0 {return None;}
        let first = self.nav.trailing_zeros() as usize;
        let field = |i:usize| {
            if self.nav & 1u32.checked_shl(i as u32)? == 0 {Some("")}
            else {Some(rows.get(i)?.as_str())}
        };
        Some(crate::native_live_status::Directions {
            head:field(first)?, onto:field(first+1)?, destination:field(first+2)?, turn,
        })
    }
    pub fn published_radio(self,rows:&[String])->Option<(u64,&str)> {
        let (row,owner,_)=self.radio?;
        Some((owner,rows.get(row)?.as_str()))
    }
    pub fn radio_visible(self)->bool{self.radio.is_some()}
    pub fn published(renderer:&sop_render::Renderer,rows:&[String],nav:u32,folded:Option<bool>,radio:Option<(usize,u64,Option<i32>)>)->Option<Self>{
        if folded.is_none() && nav==0 && radio.is_none(){return None;}
        let visible=renderer.hud_lines()?;
        if !visible.ends_with(rows){return None;}
        let shift=visible.len()-rows.len();
        Some(Self {revision:renderer.hud_layout()?.revision,nav:nav.checked_shl(shift as u32)?,
            hints:folded.zip(u8::try_from(shift).ok()).map(|(flag,row)|(row,flag)),
            radio:radio.map(|(i,id,station)|(i+shift,id,station))})
    }
    fn save_hit(self, cell: (usize, usize), line: &str, epoch: u32, folded: bool,
        status: native_game_hud::Save, cs: bool) -> Option<Target> {
        let (first, published_fold) = self.hints?;
        let (row, col) = cell;
        if row != usize::from(first) + 2 || folded != published_fold
            || folded && status == native_game_hud::Save::Ready {
            return None;
        }
        let label = status.label(cs);
        let suffix = line.strip_prefix(label)?;
        if !suffix.is_empty() && !suffix.starts_with("   ") { return None; }
        let (prefix, _) = label.split_once("F5 ")?;
        if !(prefix.chars().count()..label.chars().count()).contains(&col) { return None; }
        Some(Target {
            panel: Panel::None, item: Some(row), key: KeyCode::F5,
            witness: (u64::from(epoch) << 16) | ((status as u64) << 2)
                | (u64::from(cs) << 1) | u64::from(folded),
        })
    }
    // Only the two authored keyboard rows are controls. A notice, place
    // name or station with the same words must never become a command.
    fn shortcut(self,row:usize,col:usize,line:&str,epoch:u32,folded:bool)->Option<Target>{
        let (first,shown_folded)=self.hints?;
        if folded!=shown_folded {return None;}
        let key=match row.checked_sub(usize::from(first))? {
            1=>{
                let mark=if folded {"   H "} else {"   P "};
                let (prefix,tail)=line.split_at(line.rfind(mark)?+3);
                let mut offset=prefix.chars().count();
                tail.split("   ").find_map(|part|{
                    let start=offset;
                    let len=part.chars().count();
                    offset+=len+3;
                    if !(start..start+len).contains(&col){return None;}
                    match part {
                        "P PAUSE"|"P PAUZA" if !folded=>Some(KeyCode::KeyP),
                        "F1 HELP"|"F1 NÁPOVĚDA" if !folded=>Some(KeyCode::F1),
                        "H HIDE"|"H SKRÝT" if !folded=>Some(KeyCode::KeyH),
                        "H CONTROLS"|"H OVLÁDÁNÍ" if folded=>Some(KeyCode::KeyH),
                        _=>None,
                    }
                })?
            }
            2 if !folded=>{
                let (prefix,suffix)=line.split_once("   N ")?;
                let width=match suffix.split("   ").next()? {"MAP"=>5,"MAPA"=>6,_=>return None};
                let start=prefix.chars().count()+3;
                if !(start..start+width).contains(&col){return None;}
                KeyCode::KeyN
            }
            _=>return None,
        };
        Some(Target{panel:Panel::None,item:Some(row),key,witness:(u64::from(epoch)<<1)|u64::from(folded)})
    }
    fn radio_hit(self,row:usize,col:usize,id:u64,station:Option<i32>,line:&str,list:Option<native_game_hud::StationList>)->Option<Target>{
        let (first,car,playing)=self.radio?;
        if (car,playing)!=(id,station){return None;}
        let button=if row==first {
            match col {
                0..=2=>0,3..=5=>1,6..=12=>2,
                14.. if line.chars().skip(14).position(|c|c==']').is_some_and(|end|col<=14+end)=>3,
                _=>return None
            }
        } else {
            let selected=list.filter(|s|s.owner==id)?.hit(line,row.checked_sub(first+1)?,col,line.starts_with("[Vypnout rádio]"))?;
            (5+selected) as usize
        };
        let index=station.map_or(0,|i|i as usize+1);
        Some(Target {panel:Panel::None,item:Some(RADIO_ACTIONS*index+button),key:KeyCode::KeyR,witness:id})
    }
}
/// Include only rows actually filled by satnav. Weather and police can
/// subsequently fill a blank row without making it a navigation link.
pub fn nav_rows(first:usize,rows:&[String])->u32{
    rows.iter().enumerate().skip(first).take(4).filter(|(_,r)|!r.is_empty())
        .fold(0,|mask,(i,_)|mask|1u32.checked_shl(i as u32).unwrap_or_default())
}
// A street machine adds its prices above the street rows. Both inputs
// belong to the same renderer revision. Passenger cards own their rows.
#[derive(Clone, Copy)]
pub(super) enum Controls {
    Street(Street, Option<u8>),
    Fare(native_fares::Card),
    Timetable(crate::native_touch_timetable::Button),
}
impl Controls {
    pub fn published(street:Option<Street>, fare:Option<native_fares::Card>)->Option<Self>{
        if let Some(street)=street {
            let machine=fare.filter(|c|c.seat==native_fares::Seat::Street && !c.fine
                && c.revision==street.revision).and_then(|c|u8::try_from(c.first).ok());
            return Some(Self::Street(street,machine));
        }
        fare.map(Self::Fare)
    }
    fn fare(self)->Option<native_fares::Card> {
        match self {
            Self::Street(street,Some(row))=>Some(native_fares::Card{
                revision:street.revision,seat:native_fares::Seat::Street,fine:false,first:usize::from(row)
            }),
            Self::Fare(card)=>Some(card),
            _=>None,
        }
    }
}
// The poster owns its own multi-touch gesture. A map drag, the 15T
// master controller and a pressed HUD target have exclusive capture.
#[derive(Default)]
enum Capture {
    #[default]
    None,
    Map(native_navigation_map::Drag),
    Grip(grip::Grip),
    Touch(u64,Target),
}
// Keep only the publication witness here. Glyph advances belong to the
// renderer and are read back only after revision and extent validation.
#[derive(Clone,Copy)]
struct CardWitness {
    width:u32, height:u32, revision:u64, rows:u8, columns:[u8;32], start_card:bool,
}
impl From<sop_render::HudLayout> for CardWitness {
    fn from(l:sop_render::HudLayout)->Self {
        Self{width:l.width,height:l.height,revision:l.revision,rows:l.rows,columns:l.columns,start_card:l.start_card}
    }
}
// A modal text panel and the street corner buttons are mutually exclusive.
#[derive(Default,Clone,Copy)]
enum Published {
    #[default]
    Empty,
    Card(CardWitness),
    // Only the street view can hold a cab mirror. Keep its easing state
    // across frames even when the corner HUD is disabled.
    Street(Option<Corners>, Option<mirrors::Glance>),
}
#[derive(Default)]
pub(super) struct State {
    published: Published,
    pub controls:Option<Controls>,
    pub job:Option<JobCard>,
    panel: Panel,
    position: Option<[f64; 2]>,
    pressed: Option<Target>,
    capture: Capture,
}
impl State {
    fn layout(&self)->Option<CardWitness>{
        if let Published::Card(l)=self.published {Some(l)} else {None}
    }
    pub(super) fn board_help(&self) -> bool {
        self.corners().is_some_and(|c| c.fit == sop_render::street_touch::corners::Fit::Board)
    }
    fn corners(&self)->Option<Corners>{
        if let Published::Street(c,_)=self.published {c} else {None}
    }
    pub(super) fn map_position(&self)->Option<[f64;2]>{self.position}
    fn release(&mut self, target: Option<Target>) -> Option<Target> {
        let pressed = self.pressed.take();
        pressed.filter(|p| !p.taxi_pick() && p.mirror_key().is_none() && pressed == target)
    }
    // Touch ownership is separate from the mouse cursor. A release must
    // still pass the ordinary live panel, row, command and witness checks.
    fn finish_touch(&mut self,id:u64,cancel:bool) -> Option<Target> {
        let Capture::Touch(finger,target)=self.capture else{return None;};
        if finger!=id {return None;}
        self.capture=Capture::None;
        (!cancel).then_some(target)
    }
    pub fn invalidate(&mut self) {
        self.published = Published::Empty;
        self.job = None;
        self.controls=None;
        self.pressed = None;
        self.capture = Capture::None;
    }
    pub fn cancel(&mut self) {
        self.invalidate();
        self.position = None;
    }
    pub fn publish_corners(&mut self, corners: Option<Corners>) {
        if self.panel!=Panel::None {return;}
        if self.corners() != corners && self.corners().is_some() {
            let corner = |t:Target| t.panel==Panel::None && t.item.is_none()
                && matches!(t.key,KeyCode::KeyP|KeyCode::KeyM|KeyCode::NumpadEnter|KeyCode::F1|KeyCode::KeyC);
            if self.pressed.is_some_and(corner) { self.pressed=None; }
            if matches!(self.capture,Capture::Touch(_,t) if corner(t)) { self.capture=Capture::None; }
        }
        self.published=Published::Street(corners,self.glance());
    }
    pub fn publish(&mut self, panel: Panel, layout: Option<sop_render::HudLayout>) {
        let layout = layout.filter(|_| !matches!(panel, Panel::None | Panel::Busy));
        // The corner map has its own rendered frame, independent of HUD text.
        if panel != self.panel || (layout.is_none() && panel != Panel::None) {
            self.pressed = None;
            self.capture = Capture::None;
        }
        self.panel = panel;
        self.job=None;
        self.controls=None;
        if panel!=Panel::None || !matches!(self.published,Published::Street(..)) {
            self.published=layout.map_or(Published::Empty,|l| Published::Card(l.into()));
        }
    }
}
// Match only actual key tokens on panel-owned footer rows, in glyph columns,
// never labels elsewhere. Localized words and key descriptions share the
// preceding token's visible span. No text is converted into arbitrary commands.
fn help_shortcut(line: &str, column: usize) -> Option<KeyCode> {
    // Only the leading token of each authored group is a command.
    // In Czech "A" in the middle of a label is a conjunction.
    let mut at = 0;
    for group in line.split("    ") {
        let end = at + group.chars().count();
        if column < end {
            if column < at { return None; }
            if group.starts_with("ALT ENTER ") { return Some(KeyCode::NumpadEnter); }
            return shortcut(group, 0);
        }
        at = end + 4;
    }
    None
}

fn shortcut(line: &str, column: usize) -> Option<KeyCode> {
    let key = |s: &str| {
        Some(match s {
            "ENTER" => KeyCode::Enter,
            "ESC" => KeyCode::Escape,
            "F1" => KeyCode::F1,
            "F10" => KeyCode::F10,
            "F11" => KeyCode::F11,
            "UP" | "NAHORU" => KeyCode::ArrowUp,
            "DOWN" => KeyCode::ArrowDown,
            "LEFT" | "VLEVO" => KeyCode::ArrowLeft,
            "RIGHT" | "VPRAVO" => KeyCode::ArrowRight,
            "L" => KeyCode::KeyL,
            "G" if line.contains("  G GITHUB") => KeyCode::KeyG,
            "D" => KeyCode::KeyD,
            "R" => KeyCode::KeyR,
            "E" => KeyCode::KeyE,
            "I" if line.contains(" - I import") || line.contains(" - I IMPORT") => KeyCode::KeyI,
            "C" => KeyCode::KeyC,
            "W" => KeyCode::KeyW,
            "U" => KeyCode::KeyU,
            "N" => KeyCode::KeyN,
            "F" => KeyCode::KeyF,
            "B" => KeyCode::KeyB,
            "S" => KeyCode::KeyS,
            "A" => KeyCode::KeyA,
            "P" => KeyCode::KeyP,
            _ => return None,
        })
    };
    let mut at = 0;
    let mut result = None;
    for token in line.split_inclusive(char::is_whitespace) {
        let word = token.trim();
        if at <= column && word == "DOLŮ" { result = Some(KeyCode::ArrowDown); }
        if at <= column && word.len() <= 6 && word.is_ascii() {
            let mut upper = [0u8; 6];
            for (o, i) in upper.iter_mut().zip(word.bytes()) {
                *o = i.to_ascii_uppercase();
            }
            if let Some(k) = key(std::str::from_utf8(&upper[..word.len()]).ok()?) {
                result = Some(k);
            }
        }
        at += token.chars().count();
    }
    result
}
// Buttons share the exact bilingual footer labels. Never treat the 'A'
// in FIND A PLACE as a controller input or a destination.
fn map_footer(row:usize,line:&str,col:usize)->Option<KeyCode>{
    if col>=line.chars().count(){return None;}
    match row {
        4 => {
            let at=|token|line.find(token).map(|pos|line[..pos].chars().count());
            if col>=at("ESC ")? {Some(KeyCode::Escape)}
            else if col>=at("K ")? {Some(KeyCode::KeyK)}
            else {line.starts_with("ENTER ").then_some(KeyCode::Enter)}
        }
        5 => {
            let (before,_)=line.split_once(" F ")?;
            (col>before.chars().count()).then_some(KeyCode::KeyF)
        }
        _=>None,
    }
}
#[path = "native_panel_keys.rs"]
mod panel_keys;

impl App {
    fn active_settings_tab(&self) -> Option<SettingsTab> {
        if self.transfer.is_open() || self.transfer.busy()
            || self.menu_loading || self.startup_pending() || self.exit_requested
        { return None; }
        match self.pointer_panel() {
            Panel::Pause | Panel::Weather | Panel::Saves => Some(SettingsTab::Game),
            Panel::Settings | Panel::Camera => Some(SettingsTab::Display),
            Panel::Audio => Some(SettingsTab::Sound),
            Panel::Help if self.controls_help.chart_open() => Some(SettingsTab::Controls),
            Panel::Help => Some(SettingsTab::More),
            _ => None,
        }
    }

    fn leave_settings_tab(&mut self) -> Result<()> {
        if self.controls_help.is_open() {
            self.controls_help_action(sop_app::mvp::ControlsHelpAction::Close)?;
        }
        if self.audio_settings.is_open() { self.settings_action(AudioSettingsAction::Close)?; }
        if self.first_person_settings.is_open() { self.first_person_settings_action(FirstPersonSettingsAction::Close)?; }
        if self.weather.borrow().open { self.weather_action(native_weather::Action::Close)?; }
        if self.saved_games.is_open() { self.saved_games.dismiss(); }
        if self.settings_panel.is_open() {
            self.graphics_settings.cancel_ground();
            self.settings_panel.close();
            self.graphics_settings.closed();
        }
        Ok(())
    }

    fn select_settings_tab(&mut self, tab:SettingsTab, event_loop:&ActiveEventLoop) -> Result<()> {
        use sop_app::mvp::ControlsHelpAction as Help;
        let Some(current) = self.active_settings_tab() else { return Ok(()) };
        // The held picture can only carry this page and the game page.
        if self.manual_quality_pending() || self.auto_quality_pending() { return Ok(()); }
        let below = matches!(self.pointer_panel(), Panel::Weather | Panel::Saves | Panel::Camera)
            || self.controls_help.below_more()
            || self.settings_panel.is_open() && self.settings_panel.page() != sop_app::settings::Page::Main;
        if current != tab || below {
            // F1 and F10 can also open directly in the street. Return the
            // previous pause ownership before establishing a common parent.
            self.leave_settings_tab()?;
            if !self.pause_menu.is_open() { self.pause_action(PauseMenuAction::Toggle,event_loop)?; }
            if !self.pause_menu.is_open() { return Ok(()); }
            self.pause_menu.pointer_focus(0);
            self.clear_play_input();
            self.pointer.invalidate();
            match tab {
                SettingsTab::Game => {}
                SettingsTab::Display => self.settings_panel.open(),
                SettingsTab::Sound => self.settings_action(AudioSettingsAction::Toggle)?,
                SettingsTab::Controls => self.controls_help_action(Help::Toggle)?,
                SettingsTab::More => {
                    self.controls_help_action(Help::Toggle)?;
                    self.controls_help_action(Help::More)?;
                }
            }
            if let Some(window)=&self.window { window.request_redraw(); }
        }
        if self.active_settings_tab()==Some(tab) && self.audio_preferences.settings_tab()!=tab {
            self.audio_preferences.remember_settings_tab(tab);
        }
        Ok(())
    }

    pub(super) fn cycle_settings_tab(&mut self,event_loop:&ActiveEventLoop) -> bool {
        let backwards=self.keyboard_keys.contains(&KeyCode::ShiftLeft)||self.keyboard_keys.contains(&KeyCode::ShiftRight);
        self.step_settings_tab(backwards,event_loop)
    }
    pub(super) fn step_settings_tab(&mut self,backwards:bool,event_loop:&ActiveEventLoop) -> bool {
        let Some(current)=self.active_settings_tab() else { return false };
        let Some(index)=TABS.iter().position(|&t|t==current) else {return false};
        let next=(index+if backwards {TABS.len()-1}else{1})%TABS.len();
        if let Err(error)=self.select_settings_tab(TABS[next],event_loop){
            tracing::warn!(%error,"settings tab unavailable");
        }
        true
    }

    // The host records physical keys before translating modal navigation.
    pub(super) fn panel_key(&mut self, key: KeyCode, repeat: bool) -> (KeyCode, bool) {
        use KeyCode::*;
        if !matches!(key, Tab | Space | NumpadEnter | Home | End | PageUp | PageDown | ArrowLeft | ArrowRight) {
            return (key, repeat);
        }
        let panel = self.pointer_panel();
        let shift = self.keyboard_keys.contains(&ShiftLeft) || self.keyboard_keys.contains(&ShiftRight);
        let range = match panel {
            Panel::Audio => self.audio_settings.volume_item(self.audio_settings.selection()).is_some(),
            Panel::Camera => self.first_person_settings.selection() < 2,
            _ => false,
        };
        if range && !self.transfer.busy() && let Some(step) = panel_keys::jump(key) {
            let result = if panel == Panel::Audio {
                if let Some(edit) = self.audio_settings.adjust(step, self.audio_preferences.audio()) {
                    self.audio_preference(edit)
                } else { Ok(()) }
            } else if let Some(edit) = self.first_person_settings.adjust(step, self.audio_preferences.first_person()) {
                self.audio_preferences.apply_first_person(edit)
                    .map(|receipt| self.first_person_receipt = Some(receipt))
                    .map_err(|error| anyhow::anyhow!("camera preferences: {error:?}"))
            } else { Ok(()) };
            if let Err(error) = result { tracing::warn!(%error, "range adjustment failed"); }
            if let Some(window) = &self.window { window.request_redraw(); }
            return (key, true);
        }
        panel_keys::translate(panel, key, shift, range, repeat)
    }

    /// Footer key at a glyph column.
    fn footer_shortcut(
        &self,
        panel: Panel,
        row: usize,
        line: &str,
        column: usize,
    ) -> Option<KeyCode> {
        if panel == Panel::Help && self.controls_help.chart_open() {
            return help_shortcut(line, column);
        }
        if panel == Panel::Taxi {
            return self.taxi.pointer_choice(
                usize::from(self.pointer.layout()?.rows),
                row,
                column,
                self.pause_menu.status().language == sop_app::persistence::preferences::Lang::Cs,
            ).map(|(key, _)| key);
        }
        if panel == Panel::Start && column >= line.chars().count() {
            return None;
        }
        shortcut(line, column)
    }
    pub(super) fn pointer_panel(&self) -> Panel {
        // A scripted run may lose the focus to other work on the machine.
        self.visible_panel(self.input_focused||self.options.scripted)
    }
    pub(super) fn visible_panel(&self, focused: bool) -> Panel {
        if self.exit_requested || !focused {
            return Panel::Busy;
        }
        if self.start.screen.is_open() {
            return if self.start.screen.phase() != sop_app::start::Phase::Choosing {
                Panel::Busy
            } else if self.start_map_up() {
                Panel::StartMap
            } else {
                Panel::Start
            };
        }
        if self.menu_loading || self.startup_pending() {
            return Panel::Busy;
        }
        if self.tram_service.debrief.visible(){return Panel::Line9;}
        if self.navigation_map.search_active() {
            return Panel::MapSearch;
        }
        if self.controls_help.is_open() {
            Panel::Help
        }
        // These already own their ordinary pointer/camera handlers and precede
        // pause/settings in the actual HUD writer; do not activate hidden rows.
        else if self.navigation_map.active() || self.photo.active() {
            Panel::None
        } else if self.transfer.is_open() {
            Panel::Transfer
        } else if self.first_person_settings.is_open() {
            Panel::Camera
        } else if self.audio_settings.is_open() {
            Panel::Audio
        } else if self.settings_panel.is_open() {
            Panel::Settings
        } else if self.saved_games.is_open() {
            Panel::Saves
        } else if self.weather.borrow().open {
            Panel::Weather
        } else if self.pause_menu.is_open() {
            Panel::Pause
        } else if !self.game.paused && self.taxi.choices_visible() {
            Panel::Taxi
        } else {
            Panel::None
        }
    }
    fn pointer_witness(&self, panel: Panel, item: Option<usize>) -> u64 {
        match panel {
            Panel::Saves => self.saved_games.status().revision,
            Panel::Start => item
                .and_then(|i| self.start.screen.pointer_identity(i))
                .unwrap_or_else(||self.start.screen.revision()),
            Panel::Settings => self.settings_panel.page() as u64,
            Panel::Help => self.controls_help.page_number(),
            Panel::MapSearch => self.navigation_map.search().map_or(0, |s| s.revision()),
            _ => 0,
        }
    }
    fn metro_pointer_ready(&self)->bool{
        self.metro_trip.active() && self.pointer_panel()==Panel::None && self.pointer.panel==Panel::None
            && !self.game.paused && !self.navigation_map.active() && !self.photo.active()
            && !self.occluded && !self.suspended && self.pending_restore.is_none()
    }
    fn metro_hit(&self,x:f64,y:f64)->Option<native_metro_trip::Hit>{
        if !self.metro_pointer_ready(){return None;}
        let gpu=self.gpu.as_ref()?;
        let layout=gpu.renderer.hud_layout()?;
        let size=self.window.as_ref()?.inner_size();
        if (layout.width,layout.height)!=(size.width,size.height)
            || (gpu.config.width,gpu.config.height)!=(size.width,size.height){return None;}
        let (row,col)=layout.cell_at(x,y)?;
        self.metro_trip.hit(gpu.renderer.hud_lines()?,row,col)
    }
    fn current_transit_pick(&self,x:f64,y:f64)->Option<native_transit_input::Choice>{
        self.transit_target(x,y,None)
    }
    pub(super) fn scroll_board(&mut self,forward:bool)->bool{
        use crate::native_departures::Page;
        let Some([x,y])=self.pointer.position else{return false;};
        let page=if forward { Page::Next } else { Page::Previous };
        if let Some(native_transit_input::Choice::Page(action))=self.transit_target(x,y,Some(page)) {
            self.page_board(action);
            if let Some(w)=&self.window{w.request_redraw();}
            return true;
        }
        false
    }
    fn transit_target(&self,x:f64,y:f64,wheel:Option<crate::native_departures::Page>)->Option<native_transit_input::Choice>{
        if self.pointer_panel()!=Panel::None || self.pointer.panel!=Panel::None
            || self.desktop.drag.is_some() || self.game.paused || self.navigation_map.active()
            || self.metro_trip.active() || self.occluded || self.suspended || self.photo.active()
            || self.missions.as_ref().is_some_and(|m|m.dialog_active()){return None;}
        self.transit_pick(x,y,wheel)
    }
    pub(super) fn street_touch_background(&self,[x,y]:[f64;2])->bool{
        self.pointer_target(x,y).is_none() && self.current_transit_pick(x,y).is_none()
    }
    pub(super) fn cursor_over_game(&self)->bool {
        self.pointer.pressed.is_none() && self.pointer.position.is_some_and(|[x,y]|
            self.pointer_target(x,y).is_none() && self.current_transit_pick(x,y).is_none())
    }
    fn phone_visible(&self, panel: Panel) -> bool {
        panel == Panel::None && !self.game.paused && !self.suspended && !self.occluded
            && !self.navigation_map.active() && !self.metro_trip.active() && !self.photo.active()
            && self.mission_portraits.dialogue.is_some()
            && self.missions.as_ref().is_some_and(|m| m.dialog_active())
    }
    pub(super) fn street_corners(&self, panel: Panel) -> Option<Corners> {
        if panel!=Panel::None || self.game.paused || self.suspended || self.occluded
            || self.streaming.is_none() || self.pending_restore.is_some() || self.transfer.busy()
            || self.navigation_map.active() || self.photo.active() || self.metro_trip.active()
            || self.exit_after_source.is_some() { return None; }
        let w=self.window.as_ref()?;
        let size=w.inner_size();
        let g=&self.gpu.as_ref()?.config;
        if (g.width,g.height)!=(size.width,size.height) {return None;}
        Some(Corners {size:[size.width,size.height],scale:w.scale_factor(),touch:self.street_touch.enabled(),
            cs:self.pause_menu.status().language==sop_app::persistence::preferences::Lang::Cs,attribution:Default::default(),fit:Default::default(),
            fullscreen:w.fullscreen().is_some(),sound:self.audio_clock.on()})
    }
    pub(super) fn tram_hover(&self)->Option<sop_render::tram_service::cab::Button>{
        let (panel,_)=self.driver_panel()?;
        if matches!(self.pointer.capture,Capture::Grip(_)){
            return Some(sop_render::tram_service::cab::Button::Grip);
        }
        let [x,y]=self.pointer.position?;
        panel.hit(x,y)
    }
    fn driver_panel(&self) -> Option<(sop_render::tram_service::cab::Panel,u64)> {
        if self.game.view!=View::Eye || self.game.paused || self.photo.active()
            || self.desktop.drag.is_some() || self.occluded || self.suspended
            || self.navigation_map.active() || self.pointer_panel()!=Panel::None
            || self.menu_loading || self.pending_restore.is_some() || self.exit_requested
            || self.missions.as_ref().is_some_and(|m|m.dialog_active()) {return None;}
        let owner=self.tram_service.owner.as_ref()?;
        let actor=owner.ride.actual(&owner.service).ok()?;
        actor.manual.as_ref()?.t15.as_ref()?;
        let gpu=self.gpu.as_ref()?;
        let size=self.window.as_ref()?.inner_size();
        if (gpu.config.width,gpu.config.height)!=(size.width,size.height) {return None;}
        let panel=gpu.renderer.tram_panel(self.camera?,[size.width,size.height])?;
        Some((panel,(u64::from(self.scene_epoch)<<32)|actor.id.0))
    }
    fn pointer_target(&self, x: f64, y: f64) -> Option<Target> {
        let panel = self.pointer_panel();
        let state = &self.pointer;
        if panel==Panel::None && self.metro_trip.active(){return None;}
        if panel==Panel::None && self.navigation_map.active() {
            if state.panel!=panel || self.start_map_up() || self.occluded || self.suspended {return None;}
            let frame=self.navigation_map.picture()?.frame;
            let size=self.window.as_ref()?.inner_size();
            if (size.width,size.height)!=(frame.width,frame.height) {return None;}
            use sop_render::navigation_map::{MapHit,map_hit};
            let renderer=&self.gpu.as_ref()?.renderer;
            let layout=renderer.hud_layout()?;
            if (layout.width,layout.height)!=(frame.width,frame.height){return None;}
            let key=match map_hit(renderer.hud_lines()?,frame.width,frame.height,[x,y])? {
                MapHit::Street=>{frame.point([x,y]).ok()??;KeyCode::Space}
                MapHit::Confirm=>KeyCode::Enter,
                MapHit::Close=>KeyCode::Escape,
                MapHit::Stop=>KeyCode::KeyK,
                MapHit::Blocked=>return None,
                MapHit::Footer(row,col)=>{
                    if self.pad.using_pad(){return None;}
                    map_footer(row,self.navigation_map.footer(row)?,col)?
                }
            };
            return Some(Target{panel,item:None,key,witness:frame.owner});
        }
        if panel==Panel::None && state.panel==panel && self.desktop.drag.is_none()
            && let Some(corners)=state.corners()
            && let Some(button)=corners.hit([x,y])
            && self.street_corners(panel).is_some_and(|request| corners.matches_request(request)) {
            if self.phone_visible(panel) && !matches!(button, Corner::Sound | Corner::Fullscreen | Corner::Settings) {
                // Source openMap returns immediately while the dialogue is active.
                return None;
            }
            return Some(Target::corner(button,self.scene_epoch));
        }
        if self.phone_visible(panel) { return None; }
        if panel==Panel::None && state.panel==panel
            && let Some((desk,witness))=self.driver_panel() {
            if let Some(side)=desk.mirror_at(x,y) {
                return Some(Target::mirror(side,witness));
            }
            if let Some(button)=desk.hit(x,y) {
                // Unique internal target marker. Never synthesize a keyboard event.
                return Some(Target{panel,item:Some(button as usize),key:KeyCode::F24,witness});
            }
        }
        if panel == Panel::None && state.panel == panel && self.desktop.drag.is_none()
            && self.audio_preferences.minimap() && self.map_available()
        {
            let size = self.window.as_ref()?.inner_size();
            let gpu = self.gpu.as_ref()?;
            let extent = [size.width, size.height];
            if extent == [gpu.config.width,gpu.config.height]
                && gpu.renderer.minimap_hit(extent,x,y)
            {
                return Some(Target {panel,item:None,key:KeyCode::KeyN,witness:u64::from(self.scene_epoch)});
            }
        }
        if panel==Panel::None && state.panel==panel && !self.game.paused && !self.photo.active()
            && self.desktop.drag.is_none() && !self.occluded && !self.suspended
            && (state.job.is_some() || state.controls.is_some())
        {
            let gpu=self.gpu.as_ref()?;
            let layout=gpu.renderer.hud_layout()?;
            let size=self.window.as_ref()?.inner_size();
            if (layout.width,layout.height)!=(size.width,size.height)
                || (gpu.config.width,gpu.config.height)!=(size.width,size.height){return None;}
            let (row,col)=layout.job_cell_at(x,y)?;
            if let Some(Controls::Timetable(button))=state.controls
                && self.platform_eligible() && self.touch_overlay().is_some() && !self.pad.using_pad()
                && self.timetable.live(crate::native_touch_timetable::Stop::current(self))
                && let Some(witness)=button.hit(layout.revision,row,col,layout.width,layout.height) {
                return Some(Target{panel,item:None,key:KeyCode::Enter,witness});
            }
            if let Some(card)=state.controls.and_then(Controls::fare) && card.revision==layout.revision
                && self.fare_visible(card.seat,card.fine)
                && !self.missions.as_ref().is_some_and(|m|m.dialog_active())
                && layout.height >= 32 + 20*row as u32
            {
                let width = (layout.width.saturating_sub(16)/12) as usize;
                if let Some(key)=card.hit(row,col,gpu.renderer.hud_lines()?.get(row)?,width) {
                    return Some(Target{panel,item:Some(card.seat as usize),key,
                        witness:(u64::from(self.scene_epoch)<<1)|u64::from(card.fine)});
                }
            }
            if let Some(Controls::Street(street,_))=state.controls && street.revision==layout.revision {
                if street.nav & 1u32.checked_shl(row as u32)? != 0 && self.map_available(){
                    return Some(Target{panel,item:Some(row),key:KeyCode::KeyN,witness:u64::from(self.scene_epoch)});
                }
                if self.saves.enabled() && !self.saves.busy() && self.manual_after_source.is_none()
                    && !self.exit_requested && self.exit_after_source.is_none()
                    && let Some(target) = street.save_hit((row,col), gpu.renderer.hud_lines()?.get(row)?,
                        self.scene_epoch, self.audio_preferences.help_folded(),
                        native_game_hud::Save::from_message(&self.saves.message),
                        self.pause_menu.status().language == sop_app::persistence::preferences::Lang::Cs) {
                    return Some(target);
                }
                if let Some(target)=street.shortcut(row,col,gpu.renderer.hud_lines()?.get(row)?,
                    self.scene_epoch,self.audio_preferences.help_folded())
                    && (target.key!=KeyCode::KeyN || self.map_available()) {
                    return Some(target);
                }
                if street.radio.is_some() && self.game.driving && self.game.car.two_wheel().is_none()
                    && let Some(live)=self.radio.as_ref(){
                    let list=self.game_hud.stations().filter(|s|s.policy==live.station_policy());
                    if let Some(target)=street.radio_hit(row,col,self.car_key(),live.station_index(),gpu.renderer.hud_lines()?.get(row)?,list){
                        return Some(target);
                    }
                }
            }
            if let Some(card)=state.job && layout.revision==card.revision && self.missions.as_ref()?.pointer_card()==Some(card.id){
                let target=card.hit(row,col,gpu.renderer.hud_lines()?.get(row)?)?;
                if let Some(step)=target.parcel() && self.missions.as_ref()?.handoff_prompt()!=Some(step) {
                    return None;
                }
                return Some(target);
            }
            return None;
        }
        let layout = state.layout()?;
        if panel != state.panel || matches!(panel, Panel::None | Panel::Busy) {
            return None;
        }
        let extent = self
            .gpu
            .as_ref()
            .map(|g| (g.config.width, g.config.height))?;
        let actual_window = self.window.as_ref()?.inner_size();
        if extent != (actual_window.width, actual_window.height)
            || extent != (layout.width, layout.height)
            || !x.is_finite()
            || !y.is_finite()
            || x < 0.
            || y < 0.
            || x >= f64::from(layout.width)
            || y >= f64::from(layout.height)
        {
            return None;
        }
        let actual = self.gpu.as_ref()?.renderer.hud_layout()?;
        if actual.revision != layout.revision
            || actual.start_card != layout.start_card
            || actual.columns != layout.columns
            || actual.rows != layout.rows
        {
            return None;
        }
        let layout=actual;
        if let Some(index)=layout.settings_tab_at(x,y) && self.active_settings_tab().is_some() {
            return Some(Target {panel,item:Some(index),key:KeyCode::Tab,witness:layout.revision});
        }
        if layout.settings_close_hit(x,y) && self.active_settings_tab().is_some() {
            return Some(Target {panel,item:None,key:KeyCode::Tab,witness:layout.revision});
        }
        if panel==Panel::Line9 {
            let (row,col)=layout.cell_at(x,y)?;
            let key=self.tram_service.debrief.hit(row,col)?;
            return Some(Target{panel,item:None,key,witness:layout.revision});
        }
        if layout.menu_back_hit(x,y) {
            return Some(Target {panel,item:None,key:KeyCode::Escape,witness:layout.revision});
        }
        if panel == Panel::StartMap {
            let frame=self.navigation_map.picture().map(|p|p.frame);
            let key=if let Some((row,col))=layout.cell_at(x,y) {
                let line=self.start.place.map_footer();
                if row!=5 || col>=line.chars().count(){return None;}
                if col>=line[..line.find("ESC ")?].chars().count(){KeyCode::Escape}else{KeyCode::Enter}
            } else {
                frame?.point([x,y]).ok()??;
                KeyCode::Space
            };
            return Some(Target {panel,item:None,key,witness:layout.revision});
        }
        if panel == Panel::Start
            && self.start.screen.picker_open()
            && let Some(item) = self.start.portraits.pointer_tile(x, y)
        {
            return Some(Target {
                panel,
                item: Some(item),
                key: KeyCode::Enter,
                witness: self.pointer_witness(panel, Some(item)),
            });
        }
        let (row, col) = layout.cell_at(x, y)?;
        if panel == Panel::Taxi {
            let (key, witness) = self.taxi.pointer_choice(
                usize::from(layout.rows),
                row,
                col,
                self.pause_menu.status().language == sop_app::persistence::preferences::Lang::Cs,
            )?;
            return Some(Target {
                panel,
                item: None,
                key,
                witness,
            });
        }
        let (item, footer) = match panel {
            Panel::Pause => (
                self.pause_menu.pointer_item(row),
                self.pause_menu.pointer_footer(row),
            ),
            Panel::Audio => (
                self.audio_settings.pointer_item(row),
                self.audio_settings.pointer_footer(row),
            ),
            Panel::Camera => (
                self.first_person_settings.pointer_item(row),
                self.first_person_settings.pointer_footer(row),
            ),
            Panel::Settings => (
                self.settings_panel.pointer_item(row),
                self.settings_panel.pointer_footer(row),
            ),
            Panel::Saves => (
                self.saved_games.pointer_item(row),
                self.saved_games.pointer_footer(row),
            ),
            Panel::Start => (
                self.start.screen.pointer_chip(row,col).or_else(||self.start.screen.pointer_item(row)),
                self.start.screen.pointer_footer(row),
            ),
            Panel::Transfer => (None, self.transfer.pointer_footer(row)),
            Panel::Help => (self.controls_help.pointer_item(row), self.controls_help.pointer_footer(row)),
            Panel::MapSearch => (
                self.navigation_map
                    .search()
                    .and_then(|s| s.pointer_item(row)),
                None,
            ),
            Panel::Weather => {
                let w = self.weather.borrow();
                return w
                    .pointer_item(row)
                    .map(|item| Target {
                        panel,
                        item: Some(item),
                        key: KeyCode::Enter,
                        witness: self.pointer_witness(panel, Some(item)),
                    })
                    .or_else(|| {
                        w.pointer_footer(row)
                            .and_then(|s| shortcut(s, col))
                            .map(|key| Target {
                                panel,
                                item: None,
                                key,
                                witness: self.pointer_witness(panel, None),
                            })
                    });
            }
            _ => return None,
        };
        if let Some(item) = item {
            let text=self.gpu.as_ref()?.renderer.hud_lines()?.get(row)?;
            let key = match layout.menu_step(row,text,x,y) {
                Some(step) if step<0 => KeyCode::ArrowLeft,
                Some(_) => KeyCode::ArrowRight,
                None => KeyCode::Enter,
            };
            // Keep track presses distinct from label presses. Release may
            // move along the same track, but never onto another control.
            let slider = key==KeyCode::Enter && layout.mixer_track(row,self.slider_item(panel,item))
                .is_some_and(|[left,_,right,_]| (left..=right).contains(&x));
            Some(Target {
                panel,
                item: Some(item),
                key,
                witness: if slider { 1 } else { self.pointer_witness(panel, Some(item)) },
            })
        } else {
            footer
                .and_then(|s| self.footer_shortcut(panel, row, s, col))
                .map(|key| Target {
                    panel,
                    item: None,
                    key,
                    witness: self.pointer_witness(panel, None),
                })
        }
    }
    fn slider_item(&self,panel:Panel,item:usize)->bool {
        match panel {
            Panel::Audio => self.audio_settings.volume_item(item).is_some(),
            Panel::Camera => item<2,
            _ => false,
        }
    }
    /// A press on a slider's track moves the knob, and dragging follows.
    fn slide(&mut self,target:Target,x:f64)->Result<()> {
        let panel=target.panel;
        let Some(item)=target.item.filter(|&i|self.slider_item(panel,i)) else {return Ok(())};
        let track=self.gpu.as_ref().and_then(|g|g.renderer.hud_layout()).and_then(|layout|{
            let row=(0..usize::from(layout.rows)).find(|&row|match panel {
                Panel::Audio => self.audio_settings.pointer_item(row),
                _ => self.first_person_settings.pointer_item(row),
            }==Some(item))?;
            layout.mixer_track(row,true)
        });
        let Some([left,_,right,_])=track else {return Ok(())};
        let position=(x-left)/(right-left);
        if panel==Panel::Audio && item==self.audio_settings.selection() {
            if let Some(edit)=self.audio_settings.set_position(position,self.audio_preferences.audio()) {self.audio_preference(edit)?;}
        } else if panel==Panel::Camera && item==self.first_person_settings.selection()
            && let Some(edit)=self.first_person_settings.set_position(position,self.audio_preferences.first_person()) {
            self.first_person_receipt=Some(self.audio_preferences.apply_first_person(edit)
                .map_err(|error|anyhow::anyhow!("camera preferences: {error:?}"))?);
        }
        if let Some(window)=&self.window {window.request_redraw();}
        Ok(())
    }
    fn pointer_focus(&mut self, target: Target) -> bool {
        if target.tab().is_some() { return false; }
        let Some(item) = target.item else {
            return false;
        };
        match target.panel {
            Panel::Pause => self.pause_menu.pointer_focus(item),
            Panel::Audio => self.audio_settings.pointer_focus(item),
            Panel::Camera => self.first_person_settings.pointer_focus(item),
            Panel::Settings => self.settings_panel.pointer_focus(item),
            Panel::Help => self.controls_help.focus(item),
            Panel::Saves => self.saved_games.pointer_focus(item),
            Panel::Start => self.start.screen.pointer_focus(item),
            Panel::Weather => self.weather.borrow_mut().pointer_focus(item),
            Panel::MapSearch => self
                .navigation_map
                .search_mut()
                .is_some_and(|s| s.focus(item)),
            _ => false,
        }
    }
    fn pointer_key(&mut self, key: KeyCode, event_loop: &ActiveEventLoop) {
        self.native_key(event_loop, key, ElementState::Pressed, false, false);
        self.native_key(event_loop, key, ElementState::Released, false, false);
        if !matches!(key,KeyCode::KeyJ|KeyCode::KeyK|KeyCode::KeyH){self.clear_play_input();}
    }
    fn move_grip(&mut self,point:[f64;2])->Result<()> {
        let witness=self.driver_panel().map(|(_,w)|w).filter(|_|!self.profile_frame_pending());
        let Capture::Grip(g)=&mut self.pointer.capture else{return Ok(())};
        if Some(g.witness)!=witness {
            self.pointer.cancel_lever();
            return Ok(());
        }
        if g.update(point) {
            let closing=self.tram_tip_right()?;
            if let Capture::Grip(g)=&mut self.pointer.capture {g.closing=closing;}
        }
        if let Some(window)=&self.window {window.request_redraw();}
        Ok(())
    }

    /// Raw touch is not guaranteed to be translated to a mouse by the OS.
    /// Map pan/pinch, camera, pedals and dialogue keep their own contacts.
    pub(super) fn hud_touch(&mut self, id:u64, phase:sop_app::mvp::TouchPhase,
        [x,y]:[f64;2], event_loop:&ActiveEventLoop) -> Result<bool> {
        use sop_app::mvp::TouchPhase as Phase;
        if let Capture::Grip(g)=&self.pointer.capture {
            if g.finger==Some(id){
                match phase {
                    Phase::Move => self.move_grip([x,y])?,
                    Phase::End | Phase::Cancel => self.pointer.cancel_lever(),
                    Phase::Start => {}
                }
            }
            return Ok(true);
        }
        let input=if matches!(self.pointer.capture,Capture::Touch(finger,_) if finger==id) {
            if matches!(phase,Phase::Move)
                && let Capture::Touch(_,held)=self.pointer.capture
                && held.momentary() && self.pointer_target(x,y)!=Some(held) {
                self.pointer.capture=Capture::None;
            }
            if !matches!(phase,Phase::End|Phase::Cancel) {return Ok(true);}
            let Some(target)=self.pointer.finish_touch(id,matches!(phase,Phase::Cancel)) else{return Ok(true);};
            if self.pointer.pressed.is_some() || self.pointer_target(x,y)!=Some(target){return Ok(true);}
            self.pointer.pressed=Some(target);
            PointerInput::Release
        } else {
            if !matches!(phase,Phase::Start) || self.suspended || self.occluded
                || self.pointer.pressed.is_some() || self.navigation_map.touching() {return Ok(false);}
            let panel=self.pointer_panel();
            if !matches!(panel,Panel::None|Panel::Busy|Panel::Taxi) {
                let saves_changed=panel==Panel::Saves && self.saved_games.pointer_takeover();
                if self.pad.using_pad() || saves_changed {
                    // Pad-only cards have different actions and glyph positions.
                    // Paint the pointer controls before accepting any selection.
                    self.pad.keyboard_used();
                    self.pointer.invalidate();
                    self.audio_gesture();
                    if let Some(window)=&self.window {window.request_redraw();}
                    return Ok(true);
                }
            }
            let target=self.pointer_target(x,y);
            if self.navigation_map.active() && !self.navigation_map.search_active()
                && target.is_none_or(|t|t.key==KeyCode::Space) {return Ok(false);}
            if target.is_none() && self.metro_hit(x,y).is_none() && self.current_transit_pick(x,y).is_none() {
                return Ok(false);
            }
            if matches!(self.pointer.capture,Capture::Touch(..)){return Ok(true);}
            self.profiler.input("touch");
            PointerInput::Press
        };
        let cursor=self.pointer.position.replace([x,y]);
        // Metro, taxi and departure choices act immediately on press. Other HUD
        // controls keep their normal release semantics, including purchases.
        let result=self.pointer_input(input,event_loop);
        self.pointer.position=cursor;
        if matches!(input,PointerInput::Press) && let Capture::Grip(g)=&mut self.pointer.capture {
            g.finger=Some(id);
        } else if matches!(input,PointerInput::Press) {
            self.pointer.capture=self.pointer.pressed.take().map_or(Capture::None,|target|Capture::Touch(id,target));
            if let Capture::Touch(_,target)=self.pointer.capture
                && target.item.is_some() && target.panel!=Panel::None && self.pointer.layout().is_none() {
                // A tap can end before the next redraw. Republish the focused
                // row now so release still validates the current target.
                self.refresh(0.);
            }
        }
        if let Some(window)=&self.window {window.request_redraw();}
        result.map(|_|true)
    }
    pub(super) fn pointer_input(
        &mut self,
        input: PointerInput,
        event_loop: &ActiveEventLoop,
    ) -> Result<bool> {
        let panel = self.pointer_panel();
        let modal = !matches!(panel, Panel::None | Panel::Taxi);
        if matches!(self.pointer.capture,Capture::Grip(_)) {
            if matches!(input,PointerInput::Cancel | PointerInput::Leave) || modal {
                self.pointer.cancel_lever();
            } else if let Capture::Grip(g)=&self.pointer.capture {
                if g.finger.is_some(){return Ok(true);}
                match input {
                    PointerInput::Move{x,y} => {
                        anyhow::ensure!(x.is_finite() && y.is_finite(),"invalid driver pointer");
                        self.pointer.position=Some([x,y]);
                        self.move_grip([x,y])?;
                        if let Some(window)=&self.window {window.set_cursor(winit::window::CursorIcon::Grabbing);}
                    }
                    PointerInput::Release => {
                        self.pointer.cancel_lever();
                        if let Some(window)=&self.window {window.set_cursor(winit::window::CursorIcon::Default);}
                    }
                    _=>{}
                }
                return Ok(true);
            }
        }
        if self.photo.active() && panel==Panel::None && !self.navigation_map.active() {
            self.photo_pointer(input,false);
            return Ok(true);
        }
        // portraits.ts uses pointerup on the visible conversation. Use the
        // physical cursor shared by Winit and PointerInput, not camera drag
        // coordinates (which are cleared on leaving mouse look).
        let phone = self.phone_visible(panel);
        if phone && matches!(input, PointerInput::Press | PointerInput::Release)
            && !self.pointer.position.is_some_and(|[x,y]| self.pointer_target(x,y).is_some()) {
            self.pointer.pressed = None;
            self.pointer.capture = Capture::None;
            let hit = self.pointer.position.is_some_and(|at| self.dialogue_hit(at).is_some());
            if hit {
                self.pad.keyboard_used();
                if matches!(input, PointerInput::Press) {
                    self.audio_gesture();
                } else {
                    self.mission_dialog_key(native_mission_dialog::Key::Pointer)?;
                }
                if let Some(window) = &self.window { window.request_redraw(); }
            }
            return Ok(hit);
        }
        let mut overlay_hit = false;
        match input {
            PointerInput::Leave if !modal=>{
                self.transit_card=None;
                self.pointer.cancel();
                self.release_look();
                self.photo_drag=None;
            }
            PointerInput::Cancel | PointerInput::Leave => {
                self.pointer.cancel();
                self.clear_play_input();
            }
            PointerInput::Move { x, y } => {
                anyhow::ensure!(
                    x.is_finite() && y.is_finite(),
                    "pointer coordinates must be finite physical pixels"
                );
                let saved_changed = panel == Panel::Saves && self.saved_games.pointer_takeover();
                if modal && (self.pad.using_pad() || saved_changed) {
                    self.pad.keyboard_used();
                    self.pointer.invalidate();
                }
                self.pointer.position = Some([x, y]);
                if let Some(held)=self.pointer.pressed && held.panel==panel
                    && matches!(panel,Panel::Audio|Panel::Camera) && held.item.is_some() && held.witness==1 {
                    self.slide(held,x)?;
                    return Ok(false);
                }
                if let Capture::Map(drag)=&mut self.pointer.capture
                    && self.navigation_map.pan(drag,[x,y]) && let Some(w)=&self.window {
                    // Redraw publishes the latest centre once for the whole mouse batch.
                    w.request_redraw();
                }
                let target = self.pointer_target(x, y);
                if self.pointer.pressed.is_some_and(|t| t.momentary() && target!=Some(t)) {
                    self.pointer.pressed=None;
                }
                if let Some(window) = &self.window
                {
                    window.set_cursor(if target.is_some() || self.current_transit_pick(x,y).is_some() || self.metro_hit(x,y).is_some() || phone && self.dialogue_hit([x,y]).is_some() {
                        winit::window::CursorIcon::Pointer
                    } else {
                        winit::window::CursorIcon::Default
                    });
                }
                if let Some(target) = target
                    && self.pointer_focus(target)
                {
                    self.pointer.published = Published::Empty;
                }
            }
            PointerInput::Press => {
                self.pointer.pressed = None;
                self.pointer.capture = Capture::None;
                if modal {
                    self.clear_play_input();
                    self.pad.keyboard_used();
                    if panel == Panel::Saves && self.saved_games.pointer_takeover() {
                        self.pointer.invalidate();
                    }
                    self.audio_gesture();
                }
                if let Some([x, y]) = self.pointer.position
                    && let Some(target) = self.pointer_target(x, y)
                {
                    if self.pointer_focus(target) {
                        self.pointer.published = Published::Empty;
                    }
                    if !modal {
                        overlay_hit = true;
                        self.pad.keyboard_used();
                        self.audio_gesture();
                    }
                    if matches!(panel,Panel::None|Panel::StartMap) && target.key==KeyCode::Space {
                        self.pointer.capture=self.navigation_map.picture()
                            .and_then(|p|native_navigation_map::Drag::begin(p.frame,[x,y])).map_or(Capture::None,Capture::Map);
                    }
                    if target.taxi_pick() {
                        self.pointer_key(target.key, event_loop);
                    }
                    if target.panel==Panel::None && target.key==KeyCode::F24 &&
                        target.item==Some(sop_render::tram_service::cab::Button::Grip as usize) &&
                        !self.profile_frame_pending() && let Some(w)=&self.window {
                        self.pointer.capture=Capture::Grip(grip::Grip::begin(target,[x,y],w.inner_size().height));
                        self.tram_panel_action(sop_render::tram_service::cab::Button::Grip)?;
                    }
                    if let Some(button)=target.on_press() {
                        if self.profile_frame_pending() {return Ok(true);}
                        self.tram_panel_action(button)?;
                    }
                    // Retain capture to consume the matching mouse or touch
                    // release even when the selection changed the panel.
                    self.pointer.pressed = Some(target);
                } else if self.metro_pointer_ready(){
                    overlay_hit=true;
                    if let Some([x,y])=self.pointer.position && let Some(hit)=self.metro_hit(x,y){
                        self.pad.keyboard_used();
                        self.audio_gesture();
                        if let Some(key)=self.metro_trip.action(hit){self.metro_action(key,false)?;}
                        if let Some(w)=&self.window{w.request_redraw();}
                    }
                } else if let Some([x,y])=self.pointer.position && let Some(choice)=self.current_transit_pick(x,y){
                    self.pad.keyboard_used();
                    self.audio_gesture();
                    self.transit_press(choice)?;
                    overlay_hit=true;
                } else if self.game_hud.stations().is_some(){
                    self.game_hud.show_stations(None);
                    overlay_hit=true;
                }
            }
            PointerInput::Release => {
                overlay_hit = !modal && self.pointer.pressed.is_some();
                let target = self
                    .pointer
                    .position
                    .and_then(|[x, y]| self.pointer_target(x, y));
                let moved=if let Capture::Map(drag)=self.pointer.capture {
                    self.pointer.capture=Capture::None;
                    drag.moved()
                }else{false};
                if let Some(target) = self.pointer.release(target) && !moved {
                    if panel==Panel::None && target.key==KeyCode::F24
                        && let Some(button)=target.item.and_then(|i|sop_render::tram_service::cab::BUTTONS.get(i)) {
                        if target.on_press().is_none() {self.tram_panel_action(*button)?;}
                    } else if target.closes_settings() {
                        self.keep_level_without_menu();
                        self.leave_settings_tab()?;
                        if self.pause_menu.is_open() {
                            self.pause_action(PauseMenuAction::Close,event_loop)?;
                        }
                    } else if let Some(tab)=target.tab() {
                        self.select_settings_tab(tab,event_loop)?;
                    } else if let Some(button)=self.pointer.corners().zip(self.pointer.position)
                        .and_then(|(c,point)|c.hit(point))
                        .filter(|&button|target==Target::corner(button,self.scene_epoch)) {
                        match button {
                            Corner::Controls=>self.controls_help_action(sop_app::mvp::ControlsHelpAction::Toggle)?,
                            Corner::Settings=>{
                                self.pause_action(PauseMenuAction::Toggle,event_loop)?;
                                if self.pause_menu.is_open() {
                                    self.select_settings_tab(self.audio_preferences.settings_tab(),event_loop)?;
                                }
                            }
                            Corner::Sound=>self.toggle_street_sound(),
                            Corner::Map=>if self.map_available(){ self.pointer_key(KeyCode::KeyN,event_loop); },
                            Corner::Fullscreen=>self.toggle_fullscreen(),
                            Corner::Feedback | Corner::Credits=>{
                                use sop_app::mvp::ControlsHelpAction;
                                self.controls_help_action(ControlsHelpAction::Toggle)?;
                                self.controls_help_action(if button == Corner::Credits { ControlsHelpAction::Credits } else { ControlsHelpAction::Services })?;
                            }
                        }
                    } else if matches!(panel,Panel::None|Panel::StartMap) && target.key==KeyCode::Space {
                        if let Some([x, y]) = self.pointer.position {
                            self.map_pointer(x, y)?;
                        }
                    } else if panel==Panel::None && target.key==KeyCode::Enter
                        && matches!(self.pointer.controls,Some(Controls::Timetable(_))) {
                        if self.timetable.toggle(target.witness) {
                            self.pointer.controls=None;
                            self.transit_card=None;
                            if let Some(window)=&self.window {window.request_redraw();}
                        }
                    } else if panel==Panel::None && let Some(card)=self.pointer.controls.and_then(Controls::fare)
                        && target.item==Some(card.seat as usize)
                        && matches!(target.key,KeyCode::KeyE|KeyCode::KeyB|KeyCode::Digit1|KeyCode::Digit2|KeyCode::Digit3|KeyCode::Digit4)
                    {
                        // Consume both inspection choices here. A fare seat index
                        // can also be a parcel shortcut. Only the normal ride
                        // interaction may validate the stop and landing or flee.
                        if target.key == KeyCode::KeyE {
                            if card.fine && self.fare_visible(card.seat,true) {
                                self.interact_native()?;
                            }
                        } else {
                            self.seat_fare(card.seat,target.key)?;
                        }
                    } else if let Some(step)=target.parcel() {
                        self.parcel_button(step)?;
                    } else if panel==Panel::None && target.key==KeyCode::F5 {
                        // Same writer and retained-frame gate as F5. Do not drop a held
                        // steering or walking input just because a second finger saves.
                        self.manual_save_key();
                    } else if panel==Panel::None && target.key==KeyCode::KeyP {
                        // A held sprint must not convert a pause tap to Shift+P weather.
                        self.game_hud.show_stations(None);
                        self.pause_action(PauseMenuAction::Toggle,event_loop)?;
                    } else if panel==Panel::None && target.key==KeyCode::KeyR && let Some(item)=target.item {
                        let was_open=self.game_hud.stations().is_some();
                        self.game_hud.show_stations(None);
                        let outcome=match item%RADIO_ACTIONS {
                            0=>self.radio_tune(true),
                            1=>self.radio_tune(false),
                            2=>self.radio_command(audio::RadioCommand::Set(item/RADIO_ACTIONS==0)),
                            3=>{
                                if !was_open && let Some(live)=&self.radio {
                                    self.game_hud.show_stations(Some(native_game_hud::StationList{
                                        owner:target.witness,policy:live.station_policy(),
                                    }));
                                }
                                Ok(())
                            },
                            code=>self.radio_command(audio::RadioCommand::Pick(code as i32-5)),
                        };
                        if let Err(error)=outcome {tracing::warn!(%error,"radio button refused");}
                    } else if matches!(panel,Panel::Audio|Panel::Camera) && target.item.is_some() && target.witness == 1 {
                        if let Some([x,_]) = self.pointer.position { self.slide(target,x)?; }
                    } else if panel == Panel::Help && target.key == KeyCode::NumpadEnter {
                        self.toggle_fullscreen();
                    } else if panel==Panel::Start && target.key==KeyCode::Enter
                        && let Some(item)=target.item && self.pointer_start_choice(item)? {
                        if let Some(window)=&self.window {window.request_redraw();}
                    } else {
                        self.pointer_key(target.key, event_loop);
                    }
                }
                if modal {
                    self.clear_play_input();
                }
            }
            PointerInput::Wheel { delta_y } => {
                anyhow::ensure!(delta_y.is_finite(), "pointer wheel must be finite");
                if delta_y!=0. && self.driver_panel().is_some() {
                    let owner=self.tram_service.owner.as_mut().unwrap();
                    owner.cab_zoom=sop_render::tram_service::cab::view::wheel(owner.cab_zoom,delta_y);
                    self.pointer.clear_glance();
                    self.pointer.pressed=None;
                    self.pointer.capture=Capture::None;
                    overlay_hit=true;
                    if let Some(window)=&self.window {window.request_redraw();}
                }else if delta_y!=0. && self.metro_pointer_ready() && self.metro_trip.phase()==Some(native_metro_trip::Phase::Pick){
                    self.pad.keyboard_used();
                    self.metro_action(if delta_y>0.{native_metro_trip::Key::Down}else{native_metro_trip::Key::Up},false)?;
                    overlay_hit=true;
                } else if delta_y != 0.
                    && self.pointer.layout().is_some()
                    && self.pointer.panel == panel
                    && !matches!(
                        panel,
                        Panel::None
                            | Panel::Busy
                            | Panel::Transfer
                            | Panel::StartMap
                            | Panel::MapSearch
                            | Panel::Taxi
                    )
                {
                    self.pointer_key(
                        if delta_y > 0. {
                            KeyCode::ArrowDown
                        } else {
                            KeyCode::ArrowUp
                        },
                        event_loop,
                    );
                }
            }
        }
        if let Some(window) = &self.window {
            if self.pointer_panel() == Panel::None && !matches!(input, PointerInput::Move {..}) {
                window.set_cursor(winit::window::CursorIcon::Default);
            }
            if modal {
                window.request_redraw();
            }
        }
        Ok(modal || overlay_hit)
    }
    /// Called before every gameplay/camera mouse branch. Winit supplies physical
    /// CursorMoved pixels already; there is no second DPI multiplication.
    pub(super) fn pointer_window(
        &mut self,
        event: &WindowEvent,
        event_loop: &ActiveEventLoop,
    ) -> bool {
        use sop_app::mvp::PointerInput as P;
        let panel = self.pointer_panel();
        let modal = !matches!(panel, Panel::None | Panel::Taxi);
        let poster=self.navigation_map.active() && matches!(panel,Panel::None|Panel::StartMap)
            && !self.navigation_map.search_active() && !self.suspended && !self.occluded;
        if !poster || matches!(event,WindowEvent::Resized(_)|WindowEvent::ScaleFactorChanged{..}
            |WindowEvent::Focused(false)|WindowEvent::Occluded(true)|WindowEvent::KeyboardInput{..}){
            self.navigation_map.cancel_touch();
        }
        if poster{
            match event {
                WindowEvent::Touch(t)=>{
                    let Some(frame)=self.navigation_map.picture().map(|p|p.frame) else{return true};
                    if !self.window.as_ref().is_some_and(|w|{
                        let size=w.inner_size(); (size.width,size.height)==(frame.width,frame.height)
                    }){ self.navigation_map.cancel_touch(); return true; }
                    let pos=[t.location.x,t.location.y];
                    if !self.navigation_map.touching() && self.pointer_target(pos[0],pos[1]).is_none_or(|t|t.key!=KeyCode::Space){
                        // Keep platform pointer translation for controls over the map.
                        return true;
                    }
                    if t.phase==winit::event::TouchPhase::Started{
                        self.pointer.invalidate();
                        self.pad.keyboard_used();
                        self.audio_gesture();
                    }
                    if let Some([x,y])=self.navigation_map.touch(t.phase,t.id,pos)
                        && let Err(error)=self.map_pointer(x,y){
                        tracing::debug!(%error,"map touch refused");
                    }
                    if let Some(w)=&self.window{w.request_redraw();}
                    return true;
                }
                WindowEvent::PinchGesture{delta,phase,..}=>{
                    if *phase!=winit::event::TouchPhase::Cancelled && !self.navigation_map.touching()
                        && let Some(p)=self.pointer.position && self.navigation_map.gesture(p,p,1.+delta)
                        && let Some(w)=&self.window{
                        self.pointer.invalidate();
                        w.request_redraw();
                    }
                    return true;
                }
                WindowEvent::CursorMoved{..}|WindowEvent::MouseInput{..}|WindowEvent::MouseWheel{..}
                    if self.navigation_map.touching()=>return true,
                _=>{}
            }
        }
        // A live geographic link leaves the ordinary HUD in charge of
        // clicks. Only unclaimed mouse presses may start a canvas drag.
        let linked = self.photo.free() && !self.photo.active()
            && panel == Panel::None && self.overhead_input_available()
            && !self.navigation_map.active() && !self.metro_trip.active()
            && !self.game.paused && !self.phone_visible(panel);
        if !linked && !self.photo.active() {
            self.photo_drag = None;
        }
        if linked {
            match event {
                WindowEvent::MouseInput { state, button: MouseButton::Right, .. } => {
                    if self.pointer.pressed.is_some() { return true; }
                    self.mouse_position = self.pointer.position.map(|[x, y]| (x, y));
                    self.photo_pointer(if *state == ElementState::Pressed { P::Press } else { P::Release }, true);
                    return true;
                }
                WindowEvent::CursorMoved { position, .. } if self.photo_drag.is_some() => {
                    self.pointer.position = Some([position.x, position.y]);
                    self.photo_pointer(P::Move { x: position.x, y: position.y }, false);
                    return true;
                }
                WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. }
                    if self.photo_drag.is_some() => return true,
                WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. }
                    if self.photo_drag.is_some() => {
                    self.photo_pointer(P::Release, false);
                    return true;
                }
                _ => {}
            }
        }
        let input = match event {
            WindowEvent::CursorMoved { position, .. } => Some(P::Move {
                x: position.x,
                y: position.y,
            }),
            WindowEvent::CursorLeft { .. } => Some(P::Leave),
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } => Some(if *state == ElementState::Pressed {
                P::Press
            } else {
                P::Release
            }),
            WindowEvent::MouseInput {
                state: ElementState::Released,
                ..
            } if modal => Some(P::Cancel),
            WindowEvent::MouseInput { .. } if modal => return true,
            WindowEvent::MouseWheel { .. } if poster => {
                self.pointer.invalidate();
                return false;
            }
            WindowEvent::MouseWheel { delta, .. } if modal || self.driver_panel().is_some() || (self.metro_pointer_ready() && self.metro_trip.phase()==Some(native_metro_trip::Phase::Pick)) => {
                let dpr = self.window.as_ref().map_or(1., |w| w.scale_factor());
                native_overhead_zoom::wheel_delta(*delta, dpr)
                    .ok()
                    .map(|delta_y| P::Wheel { delta_y })
            }
            WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged { .. }
            | WindowEvent::Focused(false)
            | WindowEvent::Occluded(true) => {
                self.pointer.cancel();
                self.photo_drag=None;
                self.clear_play_input();
                return false;
            }
            WindowEvent::KeyboardInput { .. } => {
                self.pointer.invalidate();
                return false;
            }
            _ => None,
        };
        if let Some(input) = input {
            match self.pointer_input(input, event_loop) {
                Ok(true) if !modal => return true,
                Ok(false) if linked && matches!(input, P::Press) => {
                    self.mouse_position = self.pointer.position.map(|[x, y]| (x, y));
                    self.photo_pointer(input, false);
                    return true;
                }
                Err(error) => tracing::debug!(%error,"pointer input refused"),
                _ => {}
            }
        }
        modal
            && matches!(
                event,
                WindowEvent::CursorMoved { .. }
                    | WindowEvent::CursorLeft { .. }
                    | WindowEvent::MouseInput { .. }
                    | WindowEvent::MouseWheel { .. }
                    | WindowEvent::Touch(_)
            )
    }
    // Expose the actual on-screen command only if the ordinary pointer
    // resolver would accept its centre in this frame.
    fn street_save_rect(&self) -> Option<[f64;4]> {
        let Controls::Street(street,_) = self.pointer.controls? else { return None };
        let row = usize::from(street.hints?.0) + 2;
        let renderer = &self.gpu.as_ref()?.renderer;
        let line = renderer.hud_lines()?.get(row)?;
        let label = native_game_hud::Save::from_message(&self.saves.message)
            .label(self.pause_menu.status().language == sop_app::persistence::preferences::Lang::Cs);
        let (prefix, _) = label.split_once("F5 ")?;
        if !line.starts_with(label) { return None; }
        let rect = renderer.hud_layout()?.span_rect(row, prefix.chars().count(), label.chars().count())?;
        let target = self.pointer_target((rect[0]+rect[2])/2., (rect[1]+rect[3])/2.)?;
        (target.key == KeyCode::F5 && target.item == Some(row)).then_some(rect)
    }
    fn tram_duty_rect(&self) -> Option<[f64;4]> {
        let rect=self.transit_card?.duty_rect(&self.gpu.as_ref()?.renderer)?;
        let hit=self.current_transit_pick((rect[0]+rect[2])*0.5,(rect[1]+rect[3])*0.5)?;
        (hit==native_transit_input::Choice::Duty).then_some(rect)
    }
    pub(super) fn pointer_status(&self) -> serde_json::Value {
        let current = self.pointer_panel();
        let layout = self.pointer.layout().filter(|l| {
            self.pointer.panel == current
                && !matches!(current, Panel::None | Panel::Busy)
                && self
                    .gpu
                    .as_ref()
                    .and_then(|g| g.renderer.hud_layout())
                    .is_some_and(|a| {
                        a.revision == l.revision
                            && a.start_card == l.start_card
                            && a.rows == l.rows
                            && a.columns == l.columns
                            && a.width == l.width
                            && a.height == l.height
                    })
        }).and_then(|_|self.gpu.as_ref()?.renderer.hud_layout());
        let rows:Vec<_>=layout.into_iter().flat_map(|l|(0..usize::from(l.rows)).filter_map(move|row|l.row_rect(row).map(|rect|(row,rect)))).map(|(row,rect)|{
            let target=self.pointer_target((rect[0]+rect[2])/2.,(rect[1]+rect[3])/2.);
            let text=self.gpu.as_ref().and_then(|g|g.renderer.hud_lines()).and_then(|lines|lines.get(row)).map(String::as_str).unwrap_or("");
            let item=target.and_then(|t|t.item);
            let n=text.chars().count();
            let span=|a,b|layout.and_then(|l|l.span_rect(row,a,b));
            let mut shortcuts=Vec::new();
            // A line of keys is shorter than its row, whose middle can be empty.
            let keys=target.or_else(||span(0,1).and_then(|r|self.pointer_target((r[0]+r[2])/2.,(r[1]+r[3])/2.)));
            if current==Panel::Taxi||keys.is_some_and(|t|t.item.is_none()){
                let mut start=0;let mut previous=self.footer_shortcut(current,row,text,0);
                for col in 1..=n{
                    let next=if col==n{None}else{self.footer_shortcut(current,row,text,col)};
                    if next!=previous{
                        if let Some(key)=previous{shortcuts.push(serde_json::json!({"key":format!("{key:?}"),"rect":span(start,col)}));}
                        start=col;previous=next;
                    }
                }
            }
            let (decrease,increase)=layout.and_then(|l|l.menu_arrows(row,text)).map_or((None,None),|[a,b]|(Some(a),Some(b)));
            serde_json::json!({"row":row,"rect":rect,"text":text,"item":item,"track":item.and_then(|i|layout?.mixer_track(row,self.slider_item(current,i))),"key":target.map(|t|format!("{:?}",t.key)),"decrease":decrease,"increase":increase,"shortcuts":shortcuts})
        }).collect();
        let driver=self.driver_panel();
        let mirrors=driver.as_ref().and_then(|(panel,_)|panel.mirror_centres());
        let desk=driver.map(|(panel,_)|sop_render::tram_service::cab::BUTTONS.iter().map(|&key|panel.centre(key)).collect::<Vec<_>>());
        let keys=desk.as_ref().map(|_|sop_render::tram_service::cab::BUTTONS.iter().map(|key|key.name()).collect::<Vec<_>>());
        let stroke=keys.as_ref().and_then(|_|self.window.as_ref()).map(|w|grip::Grip::stroke(w.inner_size().height));
        serde_json::json!({"tram_duty":self.tram_duty_rect(),"tram_keys":keys,"tram_stroke_px":stroke,"tram_panel":desk,"tram_mirrors":mirrors,"panel":current,"focused":self.input_focused,"loading":self.menu_loading,
            "startup":self.startup_pending(),"exiting":self.exit_requested,"layout":layout,"menu":layout.and_then(|l|l.menu_header()).map(|(tabs,back,close)|serde_json::json!({"tabs":tabs,"back":back,"close":close})),"street_save":self.street_save_rect(),"rows":rows,"position":self.pointer.position,"pressed":self.pointer.pressed.is_some(),"portraits":self.start.portraits.pointer_rects(),"cpu_bytes":std::mem::size_of::<State>()})
    }
}

// Fixed host metadata only; no GPU resource, retained strings or target Vec.
const _: () = assert!(std::mem::size_of::<State>() <= 256);
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dialog_close_is_distinct_from_back_and_cannot_cross_panels() {
        for panel in [Panel::Pause,Panel::Settings,Panel::Audio,Panel::Help,Panel::Camera,Panel::Weather,Panel::Saves] {
            let close=Target {panel,item:None,key:KeyCode::Tab,witness:43};
            assert!(close.closes_settings());
            assert_eq!(close.tab(),None);
            for other in [Target {key:KeyCode::Escape,..close}, Target {item:Some(0),..close},
                Target {panel:Panel::Transfer,..close}, Target {witness:44,..close}] {
                let mut state=State {pressed:Some(close),..Default::default()};
                assert_eq!(state.release(Some(other)),None);
                assert_eq!(other.closes_settings(),other.witness==44);
            }
            let mut state=State {pressed:Some(close),..Default::default()};
            assert_eq!(state.release(Some(close)),Some(close));
            assert_eq!(state.release(Some(close)),None);
        }
    }
    #[test]
    fn tab_release_requires_the_original_tab_panel_and_layout() {
        let target=Target { panel:Panel::Audio, item:Some(1), key:KeyCode::Tab, witness:43 };
        assert_eq!(target.tab(),Some(SettingsTab::Display));
        for changed in [
            Target {item:Some(0),..target},
            Target {panel:Panel::Pause,..target},
            Target {witness:44,..target},
            Target {key:KeyCode::Enter,..target},
        ] {
            let mut state=State {pressed:Some(target),..Default::default()};
            assert_eq!(state.release(Some(changed)),None);
            assert_eq!(state.release(Some(target)),None);
        }
        assert_eq!(Target {panel:Panel::Saves,..target}.tab(),Some(SettingsTab::Display));
        assert_eq!(Target {panel:Panel::Transfer,..target}.tab(),None);
        assert_eq!(Target {item:None,..target}.tab(),None);
    }
    #[test]
    fn help_taps_ignore_czech_conjunctions_and_empty_margins() {
        let row = "ALT ENTER CELÁ OBRAZOVKA    ESC ZPĚT";
        assert_eq!(help_shortcut(row, 9), Some(KeyCode::NumpadEnter));
        let width = row.chars().count();
        assert_eq!(help_shortcut(row, width - 1), Some(KeyCode::Escape));
        assert_eq!(help_shortcut(row, width), None);
    }
    #[test]
    fn corner_commits_only_the_same_icon_owner_and_layout() {
        let c=Corners{size:[960,640],scale:1.,touch:false,fullscreen:false,sound:true,cs:false,attribution:Default::default(),fit:Default::default()};
        let mut p=State::default();
        p.publish_corners(Some(c));
        for action in [Corner::Settings,Corner::Fullscreen,Corner::Feedback,Corner::Sound,Corner::Credits] {
            let t=Target::corner(action,42);
            p.pressed=Some(t);
            assert_eq!(p.release(Some(Target::corner(action,43))),None);
            p.pressed=Some(t);
            p.publish_corners(Some(c));
            assert_eq!(p.release(Some(t)),Some(t));
            for changed in [Corners{cs:true,..c}, Corners{fit:sop_render::street_touch::corners::Fit::Compact,..c}] {
                p.pressed=Some(t);
                p.publish_corners(Some(changed));
                assert_eq!(p.release(Some(t)),None);
                p.publish_corners(Some(c));
            }
            p.capture=Capture::Touch(7,t);
            p.publish_corners(Some(Corners{touch:true,..c}));
            assert_eq!(p.finish_touch(7,false),None);
            p.publish_corners(Some(c));
            p.pressed=Some(t);
            p.publish_corners(None);
            assert_eq!(p.release(Some(t)),None);
            p.publish_corners(Some(c));
        }
        p.pressed=Some(Target::corner(Corner::Sound,42));
        assert_eq!(p.release(Some(Target::corner(Corner::Settings,42))),None);
    }
    #[test]
    fn map_clicks_follow_the_printed_bilingual_labels_only() {
        for line in ["ENTER CONFIRM  K STOP NAVIGATING  ESC BACK","ENTER POTVRDIT  K UKONČIT NAVIGACI  ESC ZPĚT"] {
            assert_eq!(map_footer(4,line,5),Some(KeyCode::Enter));
            assert_eq!(map_footer(4,line,20),Some(KeyCode::KeyK));
            assert_eq!(map_footer(4,line,line.chars().count()-1),Some(KeyCode::Escape));
            assert_eq!(map_footer(4,line,line.chars().count()),None);
        }
        let line="ARROWS PAN  +/- ZOOM    F FIND A PLACE";
        assert_eq!(map_footer(5,line,31),Some(KeyCode::KeyF));
        assert_eq!(map_footer(5,line,10),None);
    }
    #[test]
    fn street_save_requires_visible_live_action_and_same_release() {
        use native_game_hud::Save::*;
        for first in [0u8, 3, 8] {
            for cs in [false, true] {
                for folded in [false, true] {
                    let street = Street { revision: 3, nav: 0, hints: Some((first,folded)), radio: None };
                    let row = usize::from(first)+2;
                    for save in [Ready, Resumed, Saved, Failed, StorageFull, ExitCancelled,
                        Disabled, Queued, FinishingExit, Saving, Unavailable] {
                        let label = save.label(cs);
                        let line = format!("{label}   N MAP   J JOBS");
                        let hit = |r,c,epoch,status| street.save_hit((r,c), &line, epoch, folded, status, cs);
                        for col in 0..line.chars().count() {
                            let action = matches!(save, Ready|Resumed|Saved|Failed|StorageFull|ExitCancelled)
                                && !(folded && save==Ready)
                                && col >= label.split("F5 ").next().unwrap().chars().count()
                                && col < label.chars().count();
                            let target = hit(row,col,7,save);
                            assert_eq!(target.map(|t|t.key), action.then_some(KeyCode::F5));
                            assert!(hit(row+1,col,7,save).is_none());
                            if let Some(target) = target {
                                assert_ne!(Some(target),hit(row,col,8,save));
                                assert!(hit(row,col,7,Saving).is_none());
                                assert!(street.save_hit((row,col), &line,7,folded,save,!cs).is_none());
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn resumed_save_press_cannot_follow_the_first_job_card_to_a_new_row() {
        use native_game_hud::Save::Resumed;
        // cityplacement: frame 48 has a heading and three street rows.
        // The idle job adds one row without changing the scene or save status.
        let publish = |state: &mut State, revision, first| {
            state.publish(Panel::None, None);
            let street = Street { revision, hints: Some((first, false)), nav: 0, radio: None };
            state.controls = Controls::published(Some(street), None);
        };
        for cs in [false, true] {
            let label = Resumed.label(cs);
            let col = label.split_once("F5 ").unwrap().0.chars().count();
            let hit = |state: &State, row| {
                let Controls::Street(street, _) = state.controls? else { return None };
                street.save_hit((row, col), label, 2, false, Resumed, cs)
            };
            for release_row in [3, 4] {
                let mut state = State::default();
                publish(&mut state, 10, 1);
                let old = hit(&state, 3).unwrap();
                state.pressed = Some(old);
                publish(&mut state, 11, 2);
                // Even with the identical F5 label, row 3 no longer owns Save.
                assert_eq!(hit(&state, 3), None);
                let new = hit(&state, 4).unwrap();
                assert_eq!((old.key, new.key), (KeyCode::F5, KeyCode::F5));
                assert_eq!(old.witness, new.witness);
                let released = hit(&state, release_row);
                assert_eq!(state.release(released), None);
                assert_eq!(state.release(Some(new)), None);

                // Repainting the same row must still allow one fresh save.
                state.pressed = Some(new);
                publish(&mut state, 12, 2);
                let current = hit(&state, 4);
                assert_eq!(state.release(current), Some(new));
                assert_eq!(state.release(current), None);
            }
        }
    }

    #[test]
    fn street_shortcuts_follow_actual_glyphs_under_job_cards() {
        for first in [0u8,3,8] {
            let street=Street{revision:2,nav:0,hints:Some((first,false)),radio:None};
            let row=usize::from(first)+1;
            for (labels,save,map,show) in [
                (["P PAUSE","F1 HELP","H HIDE"],"F5 SAVE","N MAP","H CONTROLS"),
                (["P PAUZA","F1 NÁPOVĚDA","H SKRÝT"],"F5 ULOŽIT","N MAPA","H OVLÁDÁNÍ")
            ]{
                let line=format!("E METRO ÚJEZD   {}",labels.join("   "));
                for (part,key) in labels.into_iter().zip([KeyCode::KeyP,KeyCode::F1,KeyCode::KeyH]){
                    let start=line.split_once(part).unwrap().0.chars().count();
                    for col in start..start+part.chars().count(){
                        assert_eq!(street.shortcut(row,col,&line,17,false).unwrap().key,key);
                    }
                    assert!(street.shortcut(row,start-1,&line,17,false).is_none());
                    assert!(street.shortcut(row,start,&line,17,true).is_none());
                    assert!(street.shortcut(row+2,start,&line,17,false).is_none());
                }
                let line=format!("{save}   {map}   J JOBS");
                let col=save.chars().count()+3;
                let pressed=street.shortcut(row+1,col,&line,17,false);
                assert_eq!(pressed.unwrap().key,KeyCode::KeyN);
                assert!(street.shortcut(row+1,col+map.len(),&line,17,false).is_none());
                let mut state=State{pressed,..Default::default()};
                assert!(state.release(street.shortcut(row+1,col,&line,18,false)).is_none());
                let folded=Street{hints:Some((first,true)),..street};
                assert!(folded.shortcut(row+1,col,&line,17,true).is_none());
                assert_eq!(folded.shortcut(row,4,&format!("E   {show}"),17,true).unwrap().key,KeyCode::KeyH);
            }
        }
    }
    #[test]
    fn spoken_directions_respect_card_offset_and_reused_weather_row() {
        let lines=["Job","Wallet","◎ Destination ahead  50 m","WEATHER LOADING","Praha","Other"].map(str::to_owned);
        let s=Street {revision:1,nav:0b10100,hints:None,radio:None};
        let d=s.published_directions(&lines,None).unwrap();
        assert_eq!((d.head,d.onto,d.destination),("◎ Destination ahead  50 m","","Praha"));
        assert!(s.published_directions(&lines[..4],None).is_none());
        assert!(Street{nav:0,..s}.published_directions(&lines,None).is_none());
    }
    #[test]
    fn street_clicks_ignore_other_notices_and_car_or_station_changes(){
        let lines=["base","turn","","next","distance","weather"].map(String::from);
        assert_eq!(nav_rows(1,&lines),0b11010);
        let s=Street {revision:1,nav:0,hints:None,radio:Some((3,52,Some(0)))};
        let line="[<][>][RADIO] [Kiss]   SHIFT R PREV";
        for (col,button) in [(0,0),(2,0),(3,1),(5,1),(6,2),(12,2),(14,3),(19,3)] {
            let press=s.radio_hit(3,col,52,Some(0),line,None).unwrap();
            assert_eq!(press.item,Some(RADIO_ACTIONS+button));
            assert!(s.radio_hit(3,col,51,Some(0),line,None).is_none());
            assert!(s.radio_hit(3,col,52,None,line,None).is_none());
        }
        assert!(s.radio_hit(3,13,52,Some(0),line,None).is_none());
        let list=native_game_hud::StationList{owner:52,policy:Default::default()};
        let choices="[Radio off]             [ČRo Wave]";
        assert_eq!(s.radio_hit(4,1,52,Some(0),choices,Some(list)).unwrap().item,Some(RADIO_ACTIONS+4));
        assert_eq!(s.radio_hit(4,24,52,Some(0),choices,Some(list)).unwrap().item,Some(RADIO_ACTIONS+5));
        assert!(s.radio_hit(4,24,52,Some(0),choices,None).is_none());
    }
    #[test]
    fn parcel_action_never_gives_up_or_changes_exchange_on_release() {
        use sop_app::persistence::preferences::Lang;
        for count in [3,5,8] {
            let card=JobCard{id:(14,false),first:3,count,revision:6};
            let row=card.first+count-2;
            for step in [Handoff::TakeParcel,Handoff::HandOverParcel] {
                for (lang,pad,touch) in [(Lang::Cs,true,false),(Lang::En,false,false),(Lang::En,true,false),(Lang::Cs,false,false),(Lang::En,false,true),(Lang::Cs,false,true)] {
                    let mut line=String::new();
                    step.write_action(&mut line,lang,pad,touch);
                    let pressed=card.hit(row,0,&line);
                    assert_eq!(pressed.unwrap().parcel(),Some(step));
                    let end=line.chars().count();
                    assert!(card.hit(row,end,&line).is_none());
                    let mut state=State {pressed,..Default::default()};
                    assert_eq!(state.release(card.hit(row,end-1,&line)),pressed);
                    for changed in [card.hit(row+1,0,"J Give up"),
                        JobCard{id:(16,false),..card}.hit(row,0,&line),
                        card.hit(row,0,if step==Handoff::TakeParcel {"E  Hand over parcel"} else {"X  Take parcel"})] {
                        state.pressed=pressed;
                        assert!(state.release(changed).is_none());
                    }
                }
            }
        }
    }
    #[test]
    fn concurrent_transit_and_job_targets_follow_compaction_and_heading() {
        use native_fares::{Card,Seat};
        use sop_core::money::{PidRide,PidState};
        use sop_app::persistence::preferences::Lang;
        for (seat,offset) in [(Seat::Bus,10),(Seat::Tram,9),(Seat::Funicular,4),(Seat::Ferry,4)] {
            for lang in [Lang::Cs,Lang::En] {
                for (touch,pad) in [(true,false),(false,true),(false,false)] {
                    let mut rows=vec![String::new();offset+2];
                    let ride=PidRide{state:Some(PidState::Grace),left:3.1};
                    native_passenger_hud::PassengerHud{touch,pad,lang,decision:None}.fare(&mut rows[offset..],&ride,true);
                    for heading in [0,1] {
                        for count in 3..=8 {
                            let mut visible=vec!["J  give up".to_string();heading+count];
                            visible.extend_from_slice(&rows);
                            let job=JobCard::from_rows(&visible,count,&rows,Some((5,false)),7).unwrap();
                            {
                                assert_eq!(job.spoken(&visible,7),Some((5,&visible[heading..heading+count])));
                                assert!(job.spoken(&visible,8).is_none());
                                assert!(job.spoken(&visible[..heading+count-1],7).is_none());
                            }
                            let fare=Card::from_rows(&visible,&rows,seat,false,7).unwrap();
                            let last=heading+count-1;
                            assert_eq!(job.hit(last,0,&visible[last]).unwrap().key,KeyCode::KeyJ);
                            assert_eq!(fare.hit(last,0,&visible[last],80),None);
                            let first=last+1+offset;
                            assert!(job.hit(first,0,&visible[first]).is_none());
                            assert_eq!(fare.hit(first,0,&visible[first],80),Some(if pad{KeyCode::KeyB}else{KeyCode::Digit1}));
                            visible.pop();
                            assert!(JobCard::from_rows(&visible,count,&rows,Some((5,false)),7).is_none());
                            assert!(Card::from_rows(&visible,&rows,seat,false,7).is_none());
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn localized_job_targets_do_not_consume_adjacent_controls() {
        let card=JobCard{id:(13,false),first:5,count:3,revision:6};
        let reminder=JobCard{count:1,..card};
        for line in ["Tap here: take the job - Tap here: another one - 12 s","Klepni sem: vzít práci - Klepni sem: jinou - 12 s"] {
            let mut parts=line.split(" - ");
            let start=parts.next().unwrap().chars().count()+3;
            let end=start+parts.next().unwrap().chars().count();
            for col in 0..line.chars().count(){
                let key=if (start..end).contains(&col){KeyCode::KeyK}else{KeyCode::KeyJ};
                assert_eq!(card.hit(7,col,line).unwrap().key,key);
            }
        }
        for suffix in ["J  look for work","DPAD>  hledat práci","Tap here: look for work","Klepni sem: hledat práci","Klepni: práce","J JOBS","DPAD> ZAKÁZKY"]{
            let line=format!("N MAPA   {suffix}");
            let shown=std::array::from_fn::<_,6,_>(|i|if i==5{line.clone()}else{String::new()});
            assert_eq!(reminder.work_prompt(&shown,6),Some(suffix));
            assert_eq!(reminder.work_prompt(&shown,7),None);
            assert!(reminder.hit(5,8,&line).is_none());
            assert_eq!(reminder.hit(5,9,&line).unwrap().key,KeyCode::KeyJ);
            assert!(reminder.hit(5,line.chars().count(),&line).is_none());
        }
        assert!(reminder.hit(5,0,"TRANSFER").is_none());
    }
    #[test]
    fn mission_clicks_follow_the_visible_offer_and_never_switch_jobs_or_confirmations() {
        for first in [0,1,4,5,9,10] {
            let card=JobCard{id:(13,false),first,count:8,revision:6};
            let compact=JobCard{count:3,..card};
            assert!(compact.hit(first+3,0,"E EXIT").is_none());
            assert_eq!(compact.offer_meter(Some(10.)), Some((first+2, 0.5)));
            assert_eq!(card.offer_meter(Some(20.)), Some((first+7, 1.)));
            assert_eq!(card.offer_meter(None), None);
            assert_eq!(compact.hit(first+2,18,"J take the job - K another one").unwrap().key,KeyCode::KeyK);
            for line in ["J take the job - K another one - 9 s","DPAD> vzít práci - K jinou - 15 s"] {
                let k=line.split_once(" - K ").unwrap().0.chars().count()+3;
                for (column,key) in [(0,KeyCode::KeyJ),(k-1,KeyCode::KeyJ),(k,KeyCode::KeyK),(k+4,KeyCode::KeyK),(line.chars().count()-1,KeyCode::KeyJ)]{
                    assert_eq!(card.hit(first+7,column,line).unwrap().key,key);
                }
                assert!(card.hit(first+8,0,line).is_none());
                let pressed=card.hit(first,0,"Taxi");
                let mut state=State {pressed,..Default::default()};
                assert_eq!(state.release(card.hit(first+7,0,line)),pressed);
                for id in [(14,false),(13,true)] {
                    state.pressed=pressed;
                    assert!(state.release(JobCard{id,..card}.hit(first,0,"Taxi")).is_none());
                }
            }
        }
    }
    #[test]
    fn corner_map_press_survives_redraw_but_not_modal_or_focus_changes() {
        let map=Target{panel:Panel::None,item:None,key:KeyCode::KeyN,witness:2};
        let mut state=State {pressed:Some(map),..Default::default()};
        state.publish(Panel::None,None);
        assert_eq!(state.release(Some(map)),Some(map));
        state.pressed=Some(map);
        state.publish(Panel::Pause,None);
        assert_eq!(state.release(Some(map)),None);
        state.pressed=Some(map);
        state.cancel();
        assert_eq!(state.release(Some(map)),None);
    }
    #[test]
    fn start_map_return_requires_a_fresh_go_but_readiness_redraw_keeps_it() {
        use crate::native_start_place::{Map, Note, State as PlaceState};
        use sop_app::persistence::preferences::{Lang, SourceView};
        use sop_app::start::{Action, Item, Key, Open, Phase, Place, Saved, Screen, Supports};

        // State retains only the publication metadata. No GPU or pixel hit is simulated.
        fn layout(rows: &[String], revision: u64, start_card: bool) -> sop_render::HudLayout {
            let mut columns = [0; 32];
            for (slot, line) in columns.iter_mut().zip(rows) {
                *slot = line.chars().count() as u8;
            }
            sop_render::HudLayout {
                width: 960, height: 640, revision, rows: rows.len() as u8, columns,
                start_card, offer_dock: None, board: None, pause: None,
                advances: [[0; 128]; 32],
            }
        }
        fn go(screen: &Screen) -> Target {
            let item = screen.pointer_item(6).unwrap();
            let witness = screen.pointer_identity(item).unwrap();
            assert_eq!(witness, Item::Go as u64);
            Target { panel: Panel::Start, item: Some(item), key: KeyCode::Enter, witness }
        }

        let mut screen = Screen::default();
        screen.open(Open {
            lang: Lang::En, now: [14, 5], today: 200., place: Place::Random,
            view: SourceView::Third, sound: true, character: None,
            supports: Supports {
                time: true, season: true, weather: true, view: true, character: true, place: true,
            },
        }, Saved::None);
        assert_eq!(screen.selected(), Item::Fresh);
        screen.input(Key::Activate, 200.);
        let mut state = State::default();
        state.publish(Panel::Start, Some(layout(screen.portrait_rows(false), 10, true)));
        let old = go(&screen);
        state.pressed = Some(old);

        let mut place = PlaceState::default();
        place.set_map(Map::Open);
        let rows = place.rows(Lang::En, false, Note::Picked, Some("Anděl"));
        state.publish(Panel::StartMap, Some(layout(rows, 11, false)));
        assert!(state.pressed.is_none());
        assert!(place.map_footer().starts_with("ENTER "));
        let confirm = Target {
            panel: Panel::StartMap, item: None, key: KeyCode::Enter,
            witness: state.layout().unwrap().revision,
        };
        // A new map footer revision rejects the old confirmation.
        state.pressed = Some(confirm);
        let rows = place.rows(Lang::En, false, Note::Picked, Some("Vyšehrad"));
        state.publish(Panel::StartMap, Some(layout(rows, 12, false)));
        let current = Target { witness: state.layout().unwrap().revision, ..confirm };
        assert_eq!(state.release(Some(current)), None);

        // A separate confirmation returns to the poster while a finger is down.
        state.capture = Capture::Touch(7, current);
        screen.set_spot("Vyšehrad");
        place.set_map(Map::Closed);
        state.publish(Panel::Start, Some(layout(screen.portrait_rows(false), 13, true)));
        assert_eq!(state.finish_touch(7, false), None);
        let returned = go(&screen);
        assert_eq!(old, returned);
        assert_eq!(state.release(Some(returned)), None);
        assert_eq!(screen.phase(), Phase::Choosing);

        state.pressed = Some(returned);
        state.invalidate();
        state.publish(Panel::Start, Some(layout(screen.portrait_rows(false), 14, true)));
        assert_eq!(state.release(Some(go(&screen))), None);

        // Go identifies the same action across a readiness-only redraw.
        state.pressed = Some(go(&screen));
        let before = screen.revision();
        state.publish(Panel::Start, Some(layout(screen.portrait_rows(true), 15, true)));
        assert_ne!(before, screen.revision());
        let accepted = state.release(Some(go(&screen))).unwrap();
        assert_eq!(state.release(Some(accepted)), None);
        assert_eq!(screen.selected(), Item::Go);
        assert!(screen.pointer_choice(accepted.item.unwrap(), 200.).is_none());
        let Action::Start(choice) = screen.input(Key::Activate, 200.) else {
            panic!("fresh Go should request the selected place");
        };
        assert_eq!(choice.place, Place::Map);
        assert_eq!(screen.spot(), Some("Vyšehrad"));
        assert_eq!(screen.phase(), Phase::Starting);
    }

    #[test]
    fn taxi_choice_is_consumed_on_press_and_never_repeated_on_release() {
        let pick = Target { panel: Panel::Taxi, item: None, key: KeyCode::Digit6, witness: 12 };
        assert!(pick.taxi_pick());
        let mut state = State { pressed: Some(pick), ..Default::default() };
        assert_eq!(state.release(Some(pick)), None);
        state.capture = Capture::Touch(8, pick);
        state.pressed = state.finish_touch(8, false);
        assert_eq!(state.release(Some(pick)), None);
        let close = Target { key: KeyCode::KeyT, ..pick };
        assert!(!close.taxi_pick());
        state.pressed = Some(close);
        assert_eq!(state.release(Some(close)), Some(close));
    }

    #[test]
    fn taxi_late_end_and_reused_finger_cannot_repeat_a_destination() {
        let digit = Target { panel: Panel::Taxi, item: None, key: KeyCode::Digit0, witness: 12 };
        let mut state = State { panel: Panel::Taxi, ..Default::default() };
        // A pending Go hides the choices before a delayed lift arrives.
        state.capture = Capture::Touch(8, digit);
        state.publish(Panel::None, None);
        assert_eq!(state.finish_touch(8, false), None);

        // The same OS contact ID can start a new gesture on another cab.
        let next = Target { witness: 13, ..digit };
        state.panel = Panel::Taxi;
        state.capture = Capture::Touch(8, next);
        assert_eq!(state.finish_touch(7, true), None);
        let ended = state.finish_touch(8, false);
        assert_eq!(ended, Some(next));
        assert_ne!(ended, Some(digit));
        state.pressed = ended;
        assert_eq!(state.release(Some(next)), None);
        assert_eq!(state.finish_touch(8, false), None);
        assert_eq!(state.release(Some(next)), None);
    }

    #[test]
    fn taxi_close_does_not_survive_withdrawal_and_republication() {
        // Only publication metadata is used by State. Close has witness zero
        // in every menu, so matching the new target alone cannot reject it.
        let layout = |revision| sop_render::HudLayout {
            width: 360, height: 640, revision, rows: 4, columns: [0; 32],
            start_card: false, offer_dock: None, board: None, pause: None,
            advances: [[0; 128]; 32],
        };
        let close = Target { panel: Panel::Taxi, item: None, key: KeyCode::KeyT, witness: 0 };
        for touch in [false, true] {
            let mut state = State::default();
            state.publish(Panel::Taxi, Some(layout(41)));
            if touch {
                state.capture = Capture::Touch(8, close);
            } else {
                state.pressed = Some(close);
            }
            state.publish(Panel::Taxi, None);
            state.publish(Panel::Taxi, Some(layout(42)));
            assert_eq!(state.layout().unwrap().revision, 42);
            assert_eq!(state.finish_touch(8, false), None);
            assert_eq!(state.release(Some(close)), None);

            // A fresh tap using the recycled ID still closes exactly once.
            state.capture = Capture::Touch(8, close);
            state.pressed = state.finish_touch(8, false);
            assert_eq!(state.release(Some(close)), Some(close));
            assert_eq!(state.release(Some(close)), None);
        }
    }

    #[test]
    fn finger_release_cannot_confirm_a_replaced_or_cancelled_panel() {
        let a=Target{panel:Panel::Saves,item:Some(3),key:KeyCode::Enter,witness:4};
        let mut state=State {capture:Capture::Touch(8,a),..Default::default()};
        assert_eq!(state.finish_touch(1,false),None);
        assert_eq!(state.release(Some(a)),None);
        assert_eq!(state.finish_touch(8,false),Some(a));
        assert_eq!(state.finish_touch(8,false),None);
        state.capture=Capture::Touch(8,a);
        assert_eq!(state.finish_touch(8,true),None);
        assert_eq!(state.finish_touch(8,false),None);
        state.capture=Capture::Touch(8,a);
        state.invalidate();
        assert_eq!(state.finish_touch(8,false),None);
        state.capture=Capture::Touch(8,a);
        state.publish(Panel::Busy,None);
        assert_eq!(state.finish_touch(8,false),None);
        state.capture=Capture::Touch(8,a);
        state.pressed=state.finish_touch(8,false);
        assert_eq!(state.release(Some(Target{witness:5,..a})),None);
    }
    #[test]
    fn published_pointer_requires_same_control_and_rejects_stale_capture() {
        let a = Target {
            panel: Panel::Saves,
            item: Some(3),
            key: KeyCode::Enter,
            witness: 0,
        };
        let b = Target { item: Some(4), ..a };
        let mut state = State {
            pressed: Some(a),
            ..Default::default()
        };
        assert_eq!(state.release(Some(b)), None);
        state.pressed = Some(a);
        assert_eq!(state.release(Some(Target { witness: 1, ..a })), None);
        state.pressed = Some(a);
        assert_eq!(state.release(Some(a)), Some(a));
        assert_eq!(state.release(Some(a)), None);
        state.pressed = Some(a);
        state.invalidate();
        assert_eq!(state.release(Some(a)), None);
        state.pressed = Some(a);
        state.publish(Panel::Busy, None);
        assert_eq!(state.release(Some(a)), None);
        assert_eq!(
            shortcut("S SOURCE CODE    A AUTOŘI ZVUKOVÝCH NAHRÁVEK", 18),
            Some(KeyCode::KeyA)
        );
        assert_eq!(
            shortcut("Enter importovat - Esc zrušit", 22),
            Some(KeyCode::Escape)
        );
        assert_eq!(shortcut("VLEVO VPRAVO ZMĚNA", 8), Some(KeyCode::ArrowRight));
        assert_eq!(shortcut("NAHORU DOLŮ VÝBĚR", 2), Some(KeyCode::ArrowUp));
        assert_eq!(
            shortcut("F PREPARE NATIVE FEEDBACK", 0),
            Some(KeyCode::KeyF)
        );
        assert_eq!(
            shortcut("U BUILD IDENTITY AND PUBLISHED VERSION", 0),
            Some(KeyCode::KeyU)
        );
        assert_eq!(shortcut("B ZKONTROLOVAT A ODESLAT", 0), Some(KeyCode::KeyB));
        assert_eq!(shortcut("NOT A FOOTER", 0), None);
        let line = "L ČEŠTINA  N NEWSLETTER  G GITHUB  B WEB";
        for (word, key) in [("NEWSLETTER",KeyCode::KeyN),("GITHUB",KeyCode::KeyG),("WEB",KeyCode::KeyB)] {
            let at = line[..line.find(word).unwrap()].chars().count();
            assert_eq!(shortcut(line, at), Some(key));
        }
        for line in ["R REFRESH - E EXPORT - I IMPORT OR DROP JSON", "R obnovit - E export - I import nebo vlož JSON"] {
            assert_eq!(shortcut(line, line.chars().count()-1), Some(KeyCode::KeyI));
            assert_eq!(shortcut(line, 16), Some(KeyCode::KeyE));
        }
    }
}
