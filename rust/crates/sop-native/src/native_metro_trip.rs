//! Source Metro modal/trip ownership. Existing Progress owns Clock/Wallet;
//! existing Game/Crowd/Traffic own arrival. No replacement car or actor exists.
use crate::native_metro_network::Prepared;
#[cfg(not(target_arch="wasm32"))]
use crate::native_metro_network;
use anyhow::{Context, Result, ensure};
use sop_app::{
    persistence::{live::TicketCapture, preferences::Lang},
    progress::Progress,
};
use sop_core::{
    metro_trip::{Kind, Trip},
    money::{TICKETS, Wallet},
    network::WalkGraph,
    play::Ground,
};
use sop_render::metro_ride::{Admission, Frame};
use sop_world::{MapIndex, metro_markers::Catalogue};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Ticket,
    Pick,
    Ride,
    Arriving,
}
pub use sop_core::metro_trip::Key;
#[derive(Clone)]
pub struct JobKey {
    owner: Arc<()>,
    serial: u64,
    epoch: u32,
}

struct Pending {
    key: JobKey,
    cancel: Arc<AtomicBool>,
}
pub use crate::native_onfoot_arrival::Arrival;
#[derive(Clone, Copy)]
struct Watch {
    xy: [f64; 2],
    ground: f64,
    #[cfg(target_arch="wasm32")]
    height: f64,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Note {
    Closed(u8),
    TrainClosed(u8),
    Ticket,
    Preparing,
}
impl Note {
    fn closed(line:&sop_core::metro_trip::Line,clock:&sop_core::clock::Clock)->Self{
        let h=line.schedule.metro_opens(clock).unwrap_or(4.) as u8;
        if line.rail.is_some(){ Self::TrainClosed(h) } else {Self::Closed(h)}
    }
    fn label(self,cs:bool)->String{
        match (self,cs) {
            (Self::TrainClosed(h),true)=>format!("Odsud teď vlaky nejezdí. První odjíždějí po {h}:00"),
            (Self::TrainClosed(h),false)=>format!("No trains run from here now. The first leave after {h}:00"),
            (Self::Closed(h),true)=>format!("Metro teď nejezdí. První vlaky vyjíždějí po {h}:00"),
            (Self::Closed(h),false)=>format!("Metro closed. First trains leave after {h}:00"),
            (Self::Ticket,true)=>"Pro tuto cestu je potřeba platná jízdenka".into(),
            (Self::Ticket,false)=>"A valid ticket is required for this ride".into(),
            (Self::Preparing,true)=>"Připravujeme cestu...".into(),
            (Self::Preparing,false)=>"Preparing your journey...".into(),
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct RowKey {
    footer: Option<&'static str>,
    room:usize,
    progress:u8,
    pad: bool,
    phase: Option<Phase>,
    lang: Lang,
    choice: usize,
    tab: usize,
    sel: usize,
    trip: Option<(usize, i64)>,
    note: Option<Note>,
    hold: Option<&'static str>,
    affordable: u8,
    failed_ticket: Option<u8>,
}
impl RowKey {
    // Arriving replaces Skip with the hold notice, leaving the station window intact.
    fn route_notice(self) -> bool {
        self.hold.is_some() && self.phase != Some(Phase::Arriving)
    }
    #[cfg(not(target_arch="wasm32"))]
    fn first(self)->usize{
        1+usize::from(self.note.is_some())+usize::from(self.failed_ticket.is_some())+usize::from(self.route_notice())
    }
}

// Rail stops share services. Praha hlavní nádraží alone can list twenty
// references plus a Metro interchange. Keep every reference, wrapping at
// separators, and publish the station index of each continuation row.
#[derive(Default)]
struct RailPage {
    indices: [usize; 32],
    visible: std::ops::Range<usize>,
}
impl RailPage {
    fn build(
        &mut self, rows: &mut Vec<String>, count: usize, selected: usize,
        room: usize, label: impl Fn(usize) -> String,
    ) -> Result<()> {
        let first = rows.len();
        let capacity = room.saturating_sub(first + 2).max(1);
        let mut start = 0;
        for i in 0..count {
            let text = label(i);
            let mut lines = Vec::new();
            let mut line = String::new();
            // The very shortest windows can leave only two lines for a
            // station. Fit the full note there as well as on desktop.
            let width = 52.max(text.chars().count().div_ceil(capacity) + 10);
            for word in text.split_inclusive(' ') {
                if !line.is_empty() && line.chars().count() + word.chars().count() > width {
                    lines.push(line);
                    line = "  ".into();
                }
                line.push_str(word);
            }
            lines.push(line);
            if rows.len() - first + lines.len() > capacity {
                if i > selected { break; }
                rows.truncate(first);
                start = i;
            }
            for line in lines {
                ensure!(rows.len() < 30, "rail stop window");
                self.indices[rows.len()] = i;
                rows.push(line);
            }
            self.visible = start..i+1;
        }
        Ok(())
    }
}

/// Keep the current row on-screen on short windows, in either direction.
fn station_window(count:usize, selected:usize, room:usize)->std::ops::Range<usize>{
    let n=room.min(count);
    let start=selected.saturating_sub(n/2).min(count-n);
    start..start+n
}

#[cfg(not(target_arch="wasm32"))]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Hit { Back, Fare(usize), Tab(usize), Go(usize), Page(bool), Skip }

#[cfg(not(target_arch="wasm32"))]
fn tab_at(col:usize,pad:bool,selected:usize,labels:impl Iterator<Item=usize>)->Option<usize>{
    let mut left=if pad{"DPAD/LS < >: "}else{"A/D: "}.len();
    for (i,len) in labels.enumerate(){
        let end=left+len+2*usize::from(i==selected);
        if (left..end).contains(&col){return Some(i);}
        left=end+2;
    }
    None
}

#[cfg(not(target_arch="wasm32"))]
impl State {
    pub(super) fn published_trip<'a>(&'a self, visible:&[String])->Option<(Phase,&'a [String],usize)> {
        let k=self.published_key(visible)?;
        Some((k.phase?,&self.rows,k.first()))
    }

    fn published_key(&self, visible:&[String])->Option<RowKey>{
        let k=self.row_key?;
        (self.phase.is_some() && !self.rows.is_empty() && visible.ends_with(&self.rows)
            && k.phase==self.phase && self.tab==k.tab && self.sel==k.sel && self.choice==k.choice
            && self.hold==k.hold && k.note==self.note && k.failed_ticket==self.failed_ticket).then_some(k)
    }

    // Match the exact published rows. On a ride the renderer can prepend
    // the actual street title. A hold, menu or stale frame is not clickable.
    pub(super) fn hit(&self, visible:&[String], row:usize, col:usize)->Option<Hit>{
        let k=self.published_key(visible)?;
        let row=row.checked_sub(visible.len()-self.rows.len())?;
        if row==0 && col<3 && matches!(self.phase,Some(Phase::Pick|Phase::Ticket)){
            return Some(Hit::Back);
        }
        let first=k.first();
        match self.phase? {
            Phase::Ticket=>{
                let i=row.checked_sub(first+1)?;
                // The Source button is disabled on the published fare sheet.
                // Keyboard attempts still check the live wallet in buy().
                let enabled = i < TICKETS.len() && k.affordable & (1 << i) != 0;
                (enabled || (i == TICKETS.len() && self.without_option)).then_some(Hit::Fare(i))
            }
            Phase::Pick=>{
                let p=self.prepared.as_ref()?;
                let lines=p.network.tabs();
                if row==first {
                    return tab_at(col,k.pad,k.tab,(0..lines.len()).map(|i|p.network.tab_label(i,k.lang==Lang::Cs).chars().count())).map(Hit::Tab);
                }
                let stops=&lines.get(k.tab)?.stations;
                let rail=lines[k.tab].line.is_none();
                let range=if rail {self.rail_page.visible.clone()}else{station_window(stops.len(),k.sel,k.room.saturating_sub(first+3))};
                if row+2==self.rows.len() && range.len()<stops.len() {
                    return match col {0..=2=>Some(Hit::Page(false)),4..=6=>Some(Hit::Page(true)),_=>None};
                }
                if row<=first || row+2>=self.rows.len() {return None;}
                let i=if rail {*self.rail_page.indices.get(row)?}else{range.into_iter().nth(row-first-1)?};
                let station=stops[i];
                (Some(station)!=self.from && p.catalogue.stations()[station].on_map).then_some(Hit::Go(i))
            }
            Phase::Ride if row+2==self.rows.len()=>Some(Hit::Skip),
            _=>None,
        }
    }

    /// The tab button resets selection, whereas keyboard line changes clamp it.
    /// Fares, skip and travel still run through the ordinary live admissions.
    pub(super) fn action(&mut self, hit:Hit)->Option<Key>{
        match hit {
            Hit::Back=>Some(Key::Back),
            Hit::Fare(i)=>[Key::Ticket1,Key::Ticket2,Key::Ticket3,Key::Ticket4,Key::Without].get(i).copied(),
            Hit::Tab(i)=>{
                self.prepared.as_ref()?.network.tabs().get(i)?;
                self.tab=i;
                self.sel=0;
                self.row_key=None;
                None
            }
            Hit::Page(next)=>{
                let k=self.row_key?;
                if k.phase!=Some(Phase::Pick) || k.tab!=self.tab || k.sel!=self.sel {return None;}
                let tab=self.prepared.as_ref()?.network.tabs().get(self.tab)?;
                let count=tab.stations.len();
                if tab.line.is_none(){
                    let page=&self.rail_page.visible;
                    let to=if next {page.end}else{page.start.checked_sub(1)?};
                    if to<count { self.sel=to; self.row_key=None; }
                    return None;
                }
                let first=1+usize::from(k.note.is_some())+usize::from(k.failed_ticket.is_some())+usize::from(k.hold.is_some());
                let visible=station_window(count,k.sel,k.room.saturating_sub(first+3));
                // Page by one visible list. Preserve the centred window even at
                // the truncated ends, with no gaps and no trip or random draw.
                let n=visible.len();
                let left=if next {visible.end.min(count-n)} else {visible.start.saturating_sub(n)};
                if n>0 && left!=visible.start {
                    self.sel=left+n/2;
                    self.row_key=None;
                }
                None
            }
            Hit::Go(i)=>{
                self.prepared.as_ref()?.network.tabs().get(self.tab)?.stations.get(i)?;
                self.sel=i;
                self.row_key=None;
                Some(Key::Confirm)
            }
            Hit::Skip=>Some(Key::Confirm),
        }
    }
}

fn affordable_fares(wallet: &Wallet) -> u8 {
    TICKETS.iter().enumerate().fold(0, |mask, (i, fare)| {
        mask | (u8::from(wallet.has(fare.price)) << i)
    })
}
fn funds_message(lang: Lang, index: usize) -> String {
    format!("{} ({} Kč)", if lang == Lang::Cs { "Nemáš dost peněz" } else { "Not enough money" }, TICKETS[index].price)
}
fn fare_row(lang: Lang, index: usize, selected: usize, wallet: &Wallet) -> String {
    let fare = TICKETS[index];
    let price = if wallet.has(fare.price) { format!("{} Kč", fare.price) } else { funds_message(lang, index) };
    let (duration, unit) = sop_app::hud::ticket_label(fare);
    let label = if lang == Lang::Cs { "Jízdenka na" } else { "Ticket for" };
    format!("{} {} {label} {duration} {unit} - {price}", if selected == index { ">" } else { " " }, index + 1)
}
pub struct State {
    pub gpu_owner: Option<sop_render::RendererOwner>,
    pub gpu_error: Option<String>,
    pub fault: Option<String>,
    pub last_arrival: Option<Arrival>,
    owner: Arc<()>,
    epoch: u32,
    serial: u64,
    pending: Option<Pending>,
    attempt: Option<(u32, usize)>,
    pub prepared: Option<Arc<Prepared>>,
    pub error: Option<String>,
    pub hold: Option<&'static str>,
    dodging:bool,without_authorized:bool,without_option:bool,completed_dodging:Option<bool>,
    phase: Option<Phase>,
    from: Option<usize>,
    to: Option<usize>,
    tab: usize,
    sel: usize,
    choice: usize,
    pub trip: Option<Box<Trip>>,
    ground: Option<f64>,
    watch: Option<Watch>,
    pub arrival: Option<Arrival>,
    pub arrived_once: bool,
    rows: Vec<String>,
    rail_page: RailPage,
    row_key: Option<RowKey>,
    note: Option<Note>,
    failed_ticket: Option<u8>,
    pub tickets_bought: u64,
    pub rides_begun: u64,
    pub arrivals: u64,
    pub skips: u64,
}
impl Default for State {
    fn default() -> Self {
        Self {
            gpu_owner: None,
            gpu_error: None,
            fault: None,
            last_arrival: None,
            owner: Arc::new(()),
            epoch: 0,
            serial: 0,
            pending: None,
            attempt: None,
            prepared: None,
            error: None,
            hold: None,
            phase: None,dodging:false,without_authorized:false,without_option:false,completed_dodging:None,
            from: None,
            to: None,
            tab: 0,
            sel: 0,
            choice: 1,
            trip: None,
            ground: None,
            watch: None,
            arrival: None,
            arrived_once: false,
            rows: Vec::with_capacity(32),
            rail_page: RailPage::default(),
            row_key: None,
            note: None,
            failed_ticket: None,
            tickets_bought: 0,
            rides_begun: 0,
            arrivals: 0,
            skips: 0,
        }
    }
}
impl State {
    #[cfg(target_arch="wasm32")]
    pub(crate) fn selected_track_start(&self)->Result<Option<[f64;2]>>{
        if self.phase!=Some(Phase::Pick){return Ok(None);}
        let data=self.prepared.as_ref().context("Metro actual selected book")?;
        let dest=data.network.tabs()[self.tab].stations[self.sel];
        if Some(dest)==self.from||!data.catalogue.stations()[dest].on_map{return Ok(None);}
        let Some(plan)=data.network.plan(self.from.context("Metro actual origin")?,dest)?else{return Ok(None)};
        let first=plan.legs().next().context("Metro actual first leg")?;
        let line=&data.network.lines()[first.line];let p=line.track.point(line.stops[first.from].distance,0.)?;Ok(Some([p.x,p.y]))
    }
    /// Native's same bounded modal rows. The trip and network have their own
    /// actual GraphMemory owners; these are only host/UI strings and headers.
    #[cfg(target_arch="wasm32")]
    pub const fn preparation_bytes()->usize{
        std::mem::size_of::<Self>()+2*std::mem::size_of::<usize>()
            +32*(std::mem::size_of::<String>()+128*4)+4*1024
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn dodging(&self)->bool { self.active() && self.dodging }
    pub fn active(&self) -> bool {
        self.phase.is_some()
    }
    pub fn phase(&self) -> Option<Phase> {
        self.phase
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn request(
        &mut self,
        epoch: u32,
        catalogue: Arc<Catalogue>,
        graph: &WalkGraph,
    ) -> Result<Option<(JobKey, native_metro_network::Work)>> {
        self.request_with_footfall(epoch, catalogue, graph, None)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn request_with_footfall(&mut self, epoch: u32, catalogue: Arc<Catalogue>, graph: &WalkGraph,
        field: Option<Arc<crate::native_footfall::Prepared>>) -> Result<Option<(JobKey, native_metro_network::Work)>> {
        if !self.preparation_available(epoch,graph){return Ok(None);}
        let prepared = if let Some(field) = field {
            native_metro_network::Work::reserve_with_footfall(catalogue, graph, epoch, Some(field))
        } else { native_metro_network::Work::reserve(catalogue, graph, epoch) };
        let work = match prepared {
            Ok(w) => w,
            Err(error) => {
                if error.chain().any(|e| {
                    matches!(
                        e.downcast_ref::<sop_core::network::NetworkError>(),
                        Some(sop_core::network::NetworkError::Limit(
                            "retained graph budget"
                        ))
                    )
                }) {
                    self.hold = Some("Metro data is waiting for memory");
                    return Ok(None);
                }
                self.error = Some(format!("{error:#}"));
                return Err(error);
            }
        };
        ensure!(work.epoch() == epoch, "Metro worker epoch");
        let key=self.begin_preparation(epoch,work.cancel_flag())?;
        Ok(Some((key, work)))
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn complete(
        &mut self,
        key: JobKey,
        result: Result<native_metro_network::Finished>,
        epoch: u32,
        index: &Arc<MapIndex>,
        graph: &WalkGraph,
        catalogue: &Arc<Catalogue>,
    ) -> Result<bool> {
        self.complete_preparation(key,epoch,index,graph,catalogue,||result.and_then(|finished|finished.publish(epoch,index,graph,catalogue)))
    }
    /// Both hosts reserve their real worker credit before asking this common
    /// request state to advance. Refusal consumes no ticket/clock/random draw.
    pub(crate) fn preparation_available(&mut self,epoch:u32,graph:&WalkGraph)->bool{
        if self.epoch!=epoch{self.rebind(epoch);}
        if self.pending.is_some()||self.prepared.is_some()||self.error.is_some(){return false;}
        let stamp=(epoch,graph.budget().usage().bytes);
        if self.attempt==Some(stamp){return false;}
        self.attempt=Some(stamp);true
    }
    pub(crate) fn begin_preparation(&mut self,epoch:u32,cancel:Arc<AtomicBool>)->Result<JobKey>{
        ensure!(epoch==self.epoch&&!self.active()&&self.pending.is_none()&&self.prepared.is_none(),"Metro one actual preparation owner");
        self.serial=self.serial.checked_add(1).context("Metro worker serial")?;
        let key=JobKey{owner:self.owner.clone(),serial:self.serial,epoch};
        self.pending=Some(Pending{key:key.clone(),cancel});self.hold=Some("Metro data is preparing");Ok(key)
    }
    #[cfg(target_arch="wasm32")]
    pub(crate) fn discard_preparation(&mut self,key:&JobKey){
        if Arc::ptr_eq(&key.owner,&self.owner)&&self.pending.as_ref().is_some_and(|p|p.key.serial==key.serial&&p.key.epoch==key.epoch){self.pending=None;self.hold=None;self.attempt=None;}
    }
    /// The authenticated key is checked BEFORE a host constructs/publishes the
    /// prepared wrapper; stale workers cannot allocate or replace live data.
    #[allow(clippy::too_many_arguments,reason="Actual linear work key/epoch/map/Graph/catalogue and deferred publication")]
    pub(crate) fn complete_preparation(&mut self,key:JobKey,epoch:u32,index:&Arc<MapIndex>,graph:&WalkGraph,catalogue:&Arc<Catalogue>,publish:impl FnOnce()->Result<Arc<Prepared>>)->Result<bool>{
        if !Arc::ptr_eq(&key.owner, &self.owner)
            || self
                .pending
                .as_ref()
                .is_none_or(|p| p.key.serial != key.serial || p.key.epoch != key.epoch)
        {
            return Ok(false);
        }
        self.pending = None;
        if key.epoch != epoch || epoch != self.epoch {
            return Ok(false);
        }
        let result = publish()
            .and_then(|prepared|self.install_prepared(epoch,index,graph,catalogue,prepared));
        match result {
            Ok(()) => Ok(true),
            Err(e) => {
                self.error = Some(format!("{e:#}"));
                Err(e)
            }
        }
    }
    /// Called only after the actual host's retained request/key/cancellation
    /// checks. No fare, trip, clock, actor or RNG changes during installation.
    pub fn install_prepared(&mut self,epoch:u32,index:&Arc<MapIndex>,graph:&WalkGraph,catalogue:&Arc<Catalogue>,prepared:Arc<Prepared>)->Result<()>{
        ensure!(epoch==self.epoch&&!self.active()&&prepared.owns(index,graph,catalogue)
            &&prepared.network.budget().same_owner(graph.budget())
            &&Arc::ptr_eq(prepared.geometry.network(),&prepared.network),"Metro prepared actual map/graph/catalogue/epoch");
        ensure!(self.prepared.as_ref().is_none_or(|old|Arc::ptr_eq(old,&prepared)),"Metro live prepared replacement refused");
        ensure!(prepared.catalogue.stations().iter().all(|station|station.name.chars().count()<=100),"Metro HUD station-name profile");
        self.prepared=Some(prepared);self.gpu_owner=None;self.gpu_error=None;self.hold=None;self.error=None;Ok(())
    }
    /// Presentation-only epoch transitions retain this actual trip/book. Cancelled
    /// physical work remains pending until matching completion acknowledgement.
    pub fn rebind(&mut self, epoch: u32) {
        if self.epoch != epoch {
            if let Some(p) = &self.pending {
                p.cancel.store(true, Ordering::Release);
            }
            self.epoch = epoch;
            self.attempt = None;
        }
    }
    /// Call only after a real whole-scene candidate commits; failed loads retain it.
    pub fn reset_scene(&mut self, epoch: u32) {
        self.rebind(epoch);
        self.prepared = None;
        self.error = None;
        self.gpu_error = None;
        self.gpu_owner = None;
        self.fault = None;
        self.last_arrival = None;
        self.hold = None;
        self.close();
        self.arrived_once = false;
    }
    // The genuine camera, wallet and installed-renderer proof stay borrowed.
    #[allow(clippy::too_many_arguments)]
    pub fn open(
        &mut self,
        epoch: u32,
        station: usize,
        here: [f64; 2],
        height: f64,
        zoom: f64,
        progress: &mut Progress,
        ready: &Admission<'_>,
    ) -> Result<()> {
        ensure!(
            !self.active() && epoch == self.epoch,
            "Metro active/stale scene"
        );
        let p = self.prepared.as_ref().context("Metro data unavailable")?;
        ready.check(&p.geometry)?;
        let s = p
            .catalogue
            .stations()
            .get(station)
            .context("Metro entrance station")?;
        let first = s.routes.first().context("Metro station line")?;
        ensure!(
            here.into_iter().chain([height, zoom]).all(f64::is_finite)
                && (0.5..=4.).contains(&zoom),
            "Metro actual initial camera"
        );
        let valid = progress.observe_ticket();
        let shut = s
            .routes
            .iter()
            .all(|r| p.network.lines()[r.line].schedule.per_hour(&progress.clock) == Some(0.));
        self.from = Some(station);
        self.to = None;
        let line = p.network.lines()[first.line].rail.is_none().then_some(first.line);
        self.tab = p.network.tabs().iter().position(|tab|tab.line == line).context("service tab")?;
        self.sel = p.network.tabs()[self.tab].stations.iter().position(|&id|id == station).context("origin station")?;
        self.choice = 1;
        self.phase = Some(if !valid && !shut {
            Phase::Ticket
        } else {
            Phase::Pick
        });
        self.note = shut.then(||Note::closed(&p.network.lines()[first.line],&progress.clock));
        self.failed_ticket = None;
        self.watch = Some(Watch {
            xy: here,
            ground: height,
            #[cfg(target_arch="wasm32")]
            height: sop_core::camera::WALK_CAMERA_HEIGHT * zoom,
        });
        self.ground = None;
        self.trip = None;
        self.arrival = None;
        self.hold = None;
        self.row_key = None;
        Ok(())
    }
    pub fn key(
        &mut self,
        key: Key,
        repeat: bool,
        progress: &mut Progress,
        ground: &impl Ground,
        ready: Option<&Admission<'_>>,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<bool> {
        let Some(phase) = self.phase else {
            return Ok(false);
        };
        match phase {
            Phase::Ticket => match key {
                Key::Back => self.close(),
                Key::Up => {let n=if self.without_option{5}else{4};self.choice=(self.choice+n-1)%n;self.failed_ticket=None;},
                Key::Down => {self.choice=(self.choice+1)%if self.without_option{5}else{4};self.failed_ticket=None;},
                Key::Confirm => self.buy(self.choice, progress)?,
                Key::Ticket1 => self.buy(0, progress)?,
                Key::Ticket2 => self.buy(1, progress)?,
                Key::Ticket3 => self.buy(2, progress)?,
                Key::Ticket4 => self.buy(3, progress)?,
                Key::Without => self.buy(4, progress)?,
                _ => {}
            },
            Phase::Pick => {
                let p = self.prepared.as_ref().unwrap();
                match key {
                    Key::Back => self.close(),
                    Key::Left => {
                        self.tab =
                            (self.tab + p.network.tabs().len() - 1) % p.network.tabs().len();
                        self.sel = self.sel.min(p.network.tabs()[self.tab].stations.len() - 1);
                    }
                    Key::Right => {
                        self.tab = (self.tab + 1) % p.network.tabs().len();
                        self.sel = self.sel.min(p.network.tabs()[self.tab].stations.len() - 1);
                    }
                    Key::Up => {
                        let n = p.network.tabs()[self.tab].stations.len();
                        self.sel = (self.sel + n - 1) % n;
                    }
                    Key::Down => {
                        let n = p.network.tabs()[self.tab].stations.len();
                        self.sel = (self.sel + 1) % n;
                    }
                    Key::Confirm => self.go(progress, ground, ready, random)?,
                    _ => {}
                }
            }
            Phase::Ride => {
                if matches!(key, Key::Confirm) && !repeat {
                    let trip = self.trip.as_mut().unwrap();
                    trip.skip(&mut progress.clock);
                    trip.sample_rail(ground,self.ground.context("Metro terrain")?,0.)?;
                    self.skips += 1;
                    self.begin_arrival()?;
                }
            }
            Phase::Arriving => {}
        }
        self.row_key = None;
        Ok(true)
    }
    fn buy(&mut self, i: usize, p: &mut Progress) -> Result<()> {
        if i>=4&&self.without_authorized{self.without_authorized=false;self.dodging=true;self.failed_ticket=None;self.phase=Some(Phase::Pick);return Ok(())}
        if i >= 4 {
            self.note = Some(Note::Ticket);
            return Ok(());
        }
        if !p.wallet.buy_ticket(p.clock.t, TICKETS[i]) {
            self.failed_ticket = Some(u8::try_from(i).expect("fixed four-fare catalogue"));
            return Ok(());
        }
        self.failed_ticket = None;
        p.ticket_capture = TicketCapture::Purchased;
        self.tickets_bought += 1;
        self.phase = Some(Phase::Pick);
        Ok(())
    }
    fn go(
        &mut self,
        p: &mut Progress,
        world: &impl Ground,
        ready: Option<&Admission<'_>>,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<()> {
        let data = self.prepared.as_ref().unwrap();
        let dest = data.network.tabs()[self.tab].stations[self.sel];
        if Some(dest) == self.from || !data.catalogue.stations()[dest].on_map {
            return Ok(());
        }
        let origin = self.from.context("Metro origin")?;
        let Some(plan) = data.network.plan_at(origin, dest, &p.clock, true)? else {
            if let Some(closed) = data.network.plan_at(origin, dest, &p.clock, false)?
                && let Some(leg) = closed.legs().find(|l| data.network.lines()[l.line].schedule.per_hour(&p.clock) == Some(0.)) {
                self.note = Some(Note::closed(&data.network.lines()[leg.line], &p.clock));
            }
            return Ok(());
        };
        ready
            .context("Metro render resources are preparing")?
            .check(&data.geometry)?;
        let first = plan.legs().next().unwrap();
        let line = &data.network.lines()[first.line];
        let at = line.track.point(line.stops[first.from].distance, 0.)?;
        if !world.ready(at.x, at.y) {
            self.hold = Some("The real track terrain is preparing");
            return Ok(());
        }
        let h = world.terrain_height(at.x, at.y);
        ensure!(h.is_finite(), "Metro actual terrain invalid");
        let mut trip = Trip::begin(
            data.network.clone(),
            self.from.unwrap(),
            dest,
            &p.clock,
            random,
        )?
        .context("Metro trip unavailable")?;
        trip.sample_rail(world,h,0.)?;
        self.ground = Some(h);
        self.to = Some(dest);
        self.trip = Some(Box::new(trip));
        self.phase = Some(Phase::Ride);
        self.note = None;
        self.hold = None;
        self.rides_begun += 1;
        Ok(())
    }
    #[cfg(any(target_arch="wasm32",test))]
    pub fn tick(&mut self, progress: &mut Progress, world: &impl Ground, dt: f64) -> Result<Option<&str>> {
        if !self.active() {return Ok(None);}
        ensure!(dt.is_finite() && (0. ..=0.05).contains(&dt),"Metro real dt");
        progress.wallet.update(dt);
        self.tick_after_wallet(progress,world,dt)
    }
    pub(super) fn tick_after_wallet(&mut self, progress: &mut Progress, world: &impl Ground, dt: f64) -> Result<Option<&str>> {
        if !self.active() {
            return Ok(None);
        }
        ensure!(
            dt.is_finite() && (0. ..=0.05).contains(&dt),
            "Metro real dt"
        );
        progress.observe_ticket();
        if self.phase == Some(Phase::Ride) {
            let trip = self.trip.as_mut().unwrap();
            let u = trip.tick(&mut progress.clock, dt, &mut |p| world.ready(p[0], p[1]))?;
            let picture = trip.picture()?;
            if world.ready(picture.x, picture.y) {
                let h = world.terrain_height(picture.x, picture.y);
                ensure!(h.is_finite(), "Metro terrain invalid");
                let old = self.ground.context("Metro retained ground absent")?;
                self.ground = Some(old + (h - old) * (dt * 3.).min(1.));
            }
            trip.sample_rail(world,self.ground.context("Metro retained terrain")?,dt)?;
            if u.arrived {
                self.begin_arrival()?;
            }
            if let Some(at) = u.announcement {
                let net = &self.prepared.as_ref().context("Metro announcement owner")?.network;
                return Ok(Some(&net.lines()[at.line].stops[at.stop].name));
            }
        }
        Ok(None)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn destination_name(&self) -> Result<&str> {
        let data = self.prepared.as_ref().context("Metro arrival owner")?;
        Ok(&data.network.stations()[self.to.context("Metro destination")?].name)
    }
    fn begin_arrival(&mut self) -> Result<()> {
        let p = self.prepared.as_ref().unwrap();
        let to = self.to.context("Metro destination")?;
        let entries = p.catalogue.stations()[to].entrances.clone();
        let entrance = entries
            .clone()
            .find(|&i| p.catalogue.available(p.catalogue.entrances()[i].point))
            .or_else(|| entries.into_iter().next())
            .context("Metro destination entrance")?;
        self.arrival = Some(Arrival::new(p.catalogue.entrances()[entrance].point));
        self.phase = Some(Phase::Arriving);
        if let Some(w) = &mut self.watch {
            w.xy = self.arrival.as_ref().unwrap().target;
        }
        Ok(())
    }
    pub fn inspector_preparing(&mut self){self.note=Some(Note::Preparing);self.row_key=None;}
    pub fn inspector_option(&mut self,available:bool){if self.without_option!=available{self.without_option=available;self.row_key=None;}}
    pub fn authorize_without(&mut self,permit:crate::native_police::inspector::NoTicketPermit,owner:&crate::native_police::inspector::Inspector)->Result<()>{ensure!(self.phase==Some(Phase::Ticket)&&owner.owns_permit(&permit,u64::from(self.epoch)),"Metro actual inspector admission");self.without_authorized=true;Ok(())}
    pub fn needs_inspector(&self,key:Key)->bool{self.phase==Some(Phase::Ticket)&&(matches!(key,Key::Without)||matches!(key,Key::Confirm)&&self.choice==4)}
    pub fn take_dodging_arrival(&mut self)->Option<bool>{self.completed_dodging.take()}
    pub fn complete_arrival(&mut self) {
        self.completed_dodging=Some(self.dodging);
        self.arrivals += 1;
        self.arrived_once = true;
        self.last_arrival = self.arrival.take();
        self.close();
    }
    fn close(&mut self) {
        self.failed_ticket = None;
        self.dodging=false;self.without_authorized=false;
        self.phase = None;
        self.trip = None;
        self.arrival = None;
        self.ground = None;
        self.watch = None;
        self.hold = None;
        self.note = None;
        self.row_key = None;
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn quiet(&self) -> bool {
        self.active() && self.trip.as_ref().and_then(|t|t.rail_view()).is_none_or(|v|v.deep)
    }
    pub fn frame(&self) -> Result<Option<Frame>> {
        let Some(t) = &self.trip else {
            return Ok(None);
        };
        Ok(Some(Frame {
            picture: t.picture()?,
            rail: t.rail_view(),
            ground: t.rail_view().filter(|v|!v.deep).map(|v|v.height).or(self.ground).context("Metro genuine ground unavailable")?,
        }))
    }
    #[cfg(not(target_arch="wasm32"))]
    pub fn camera(&mut self, dt:f64, zoom:&mut sop_app::overhead_zoom::State, street:bool) -> Result<Option<sop_core::Camera>> {
        use sop_app::overhead_zoom::Subject;
        let Some(frame)=self.frame()? else {return Ok(None)};
        let mut next=*zoom;
        // The platform may no longer be resident. Its real sample is only
        // a bootstrap for a host without an accepted surface camera.
        if next.viewpoint(self.epoch).is_none() {
            let w=self.watch.context("Metro watch owner absent")?;
            next.advance_scene(self.epoch,Subject::Foot,w.xy,[0.;2],0.,|_,_|Some(w.ground))?;
        }
        let arriving=self.phase==Some(Phase::Arriving);
        if arriving && let Some(w)=self.watch {
            next.cut_centre(self.epoch,w.xy,None)?;
        }
        let p=frame.picture;
        next.advance_scene(self.epoch,Subject::Metro(p.view_height()),[p.x,p.y],
            [p.angle.cos()*p.velocity,p.angle.sin()*p.velocity],dt,|_,_|Some(frame.ground))?;
        let mut camera=next.scene_frame()?;
        if street {camera.fov=55.;camera.near=0.2;}
        *zoom=next;
        if arriving {self.watch=None;}
        Ok(Some(camera))
    }
    #[cfg(target_arch="wasm32")]
    pub fn camera(&mut self, dt: f64, zoom: f64, street: bool) -> Result<Option<sop_core::Camera>> {
        let Some(frame) = self.frame()? else {
            return Ok(None);
        };
        let w = self.watch.as_mut().context("Metro watch owner absent")?;
        let p = frame.picture;
        let want = p.view_height() * zoom;
        w.height += (want - w.height) * (dt * if want > w.height { 1.6 } else { 0.9 }).min(1.);
        let xy = [
            p.x + p.angle.cos() * p.velocity * 0.25,
            p.y + p.angle.sin() * p.velocity * 0.25,
        ];
        for (v, to) in w.xy.iter_mut().zip(xy) {
            *v += (to - *v) * (dt * 4.).min(1.);
        }
        w.ground += (frame.ground - w.ground) * (dt * 3.).min(1.);
        Ok(Some(sop_core::Camera {
            eye: [w.xy[0], w.ground + w.height, -w.xy[1] + 0.001],
            target: [w.xy[0], w.ground, -w.xy[1]],
            up: [0., 0., -1.],
            fov: if street { 55. } else { 38. },
            near: if street { 0.2 } else { 1. },
        }))
    }
    #[cfg(target_arch="wasm32")]
    pub fn rows(&mut self,lang:Lang,wallet:&Wallet,pad:bool)->Result<&[String]>{
        self.visible_rows(lang,wallet,pad,32)
    }
    #[cfg(any(target_arch="wasm32",test))]
    pub fn visible_rows(&mut self,lang:Lang,wallet:&Wallet,pad:bool,room:usize)->Result<&[String]>{
        self.rows_with_status(lang,wallet,pad,room,None)
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(super) fn ride_rows(&mut self,lang:Lang,wallet:&Wallet,pad:bool,room:usize,footer:Option<&'static str>)->Result<(&[String],sop_render::DepartureBadges)>{
        self.rows_with_status(lang,wallet,pad,room,footer)?;
        let mut badges=sop_render::DepartureBadges::default();
        if self.phase==Some(Phase::Ride) && let (Some(k),Some(t),Some(p))=(self.row_key,&self.trip,&self.prepared){
            let step=&t.steps()[t.watched_step().min(t.steps().len()-1)];
            let line=&p.network.lines()[step.leg.line];
            badges.metro(k.first(),&line.reference,line.colour);
            let first=k.first()+2;
            let current=step.a.abs_diff(step.leg.from);
            let count=step.leg.to.abs_diff(step.leg.from)+1;
            let range=station_window(count,current,k.room.saturating_sub(first+2));
            if range.contains(&current){
                let end=if range.end==count{first+range.len()-1}else{usize::MAX};
                badges.stations(first,first+current-range.start,end);
            }
        }
        Ok((&self.rows,badges))
    }
    pub(super) fn rows_with_status(&mut self,lang:Lang,wallet:&Wallet,pad:bool,room:usize,footer:Option<&'static str>)->Result<&[String]>{
        let room=room.clamp(8,32);
        if !self.active() {
            self.rows.clear();
            return Ok(&self.rows);
        }
        let cs = lang == Lang::Cs;
        let affordable = if self.phase == Some(Phase::Ticket) { affordable_fares(wallet) } else { 0 };
        if self.failed_ticket.is_some_and(|i| wallet.has(TICKETS[usize::from(i)].price)) {
            self.failed_ticket = None;
        }
        let trip_key = self.trip.as_ref().map(|t| {
            (
                t.watched_step(),
                ((t.steps().get(t.watched_step()).map_or(t.total(), |s| s.to) - t.elapsed()) / 60.)
                    .round() as i64,
            )
        });
        let percent=self.trip.as_ref().map_or(0,|t| (100.*t.elapsed()/t.total()).clamp(0.,100.) as u8);
        let key = RowKey {
            footer,
            room,progress:percent,pad,
            phase: self.phase,
            lang,
            choice: self.choice,
            tab: self.tab,
            sel: self.sel,
            trip: trip_key,
            note: self.note,
            hold: self.hold,
            affordable,
            failed_ticket: self.failed_ticket,
        };
        if self.row_key.as_ref() == Some(&key) {
            return Ok(&self.rows);
        }
        let p = self.prepared.as_ref().unwrap();
        self.rows.clear();
        self.rows.push(format!(
            "{}{} - {}",
            if matches!(self.phase,Some(Phase::Ticket|Phase::Pick)){"[X] "}else{""},
            if p.catalogue.stations()[self.from.unwrap()].train {if cs {"Vlak"}else{"Train"}}else{"Metro"},
            p.catalogue.stations()[self.from.unwrap()].name
        ));
        if let Some(note) = self.note {
            self.rows.push(note.label(cs));
        }
        if let Some(index) = self.failed_ticket {
            self.rows.push(funds_message(lang, usize::from(index)));
        }
        if key.route_notice() {
            self.rows.push(
                if cs {
                    "Načítáme trasu..."
                } else {
                    "Loading the route..."
                }
                .into(),
            );
        }
        match self.phase.unwrap() {
            Phase::Ticket => {
                self.rows.push(
                    if self.without_option {
                        if cs { "Půjdeš bez jízdenky?" } else { "Going in without a ticket?" }
                    } else if cs {
                        "Jízdenka před cestou"
                    } else {
                        "A ticket before the ride"
                    }
                    .into(),
                );
                for i in 0..TICKETS.len() {
                    self.rows.push(fare_row(lang, i, self.choice, wallet));
                }
                self.rows.push(format!(
                    "{} {}",
                    if self.choice == 4 { ">" } else { " " },
                    if self.without_option {if cs{"5 Jít bez jízdenky"}else{"5 Go in without a ticket"}} else if cs {
                        "Pro tuto cestu je potřeba jízdenka"
                    } else {
                        "A valid ticket is required for this ride"
                    }
                ));
                self.rows.push(
                    if pad {
                        if cs { "DPAD/LS výběr - A/X potvrdit - B zpět" }
                        else { "DPAD/LS choose - A/X confirm - B back" }
                    } else if cs {
                        "W/S výběr - E potvrdit - 1-4 koupit - Esc zpět"
                    } else {
                        "W/S choose - E confirm - 1-4 buy - Esc back"
                    }
                    .into(),
                );
            }
            Phase::Pick => {
                self.rows.push(format!(
                    "{}: {}",
                    if pad { "DPAD/LS < >" } else { "A/D" },
                    (0..p.network.tabs().len()).map(|i| {
                        let label = p.network.tab_label(i,cs);
                        if i==self.tab {format!("[{label}]")}else{label.to_owned()}
                    })
                        .collect::<Vec<_>>()
                        .join("  ")
                ));
                let origin=&p.network.stations()[self.from.unwrap()];
                let selected = &p.network.tabs()[self.tab];
                let stops = &selected.stations;
                if let Some(line) = selected.line
                    && !origin.routes.iter().any(|r| r.line == line)
                    && let Some(s) = stops.iter().map(|&id|&p.network.stations()[id]).find(|s|
                        origin.routes.iter().any(|r|s.routes.iter().any(|t|t.line==r.line))) {
                    let tab=self.rows.last_mut().unwrap();
                    tab.push_str(if cs{"   Přestup: "}else{"   Change at "});
                    tab.push_str(&s.name);
                }
                let range=station_window(stops.len(),self.sel,room.saturating_sub(self.rows.len()+2));
                let label=|i:usize| {
                    let station=stops[i];
                    let s=&p.network.stations()[station];
                    let routes=&p.network.stations()[station].routes;
                    let note=if Some(station)==self.from{
                        if cs{" (zde)"}else{" (here)"}.to_owned()
                    }else if !p.catalogue.stations()[station].on_map{
                        if cs{" (mimo mapu)"}else{" (off map)"}.to_owned()
                    }else if selected.line.is_none(){
                        format!("   {}",p.network.train_note(station))
                    }else if routes.len()>1{
                        let others=routes.iter().filter(|r|Some(r.line)!=selected.line)
                            .map(|r|p.network.lines()[r.line].reference.as_str()).collect::<Vec<_>>().join(", ");
                        format!("   {} {others}",if cs{"Přestup na"}else{"Change for"})
                    }else{String::new()};
                    format!(
                        "{} {}{}",
                        if i == self.sel { ">" } else { " " },
                        s.name,
                        note
                    )
                };
                let visible=if selected.line.is_none() {
                    self.rail_page.build(&mut self.rows,stops.len(),self.sel,room,label)?;
                    self.rail_page.visible.len()
                }else{
                    let n=range.len();
                    self.rows.extend(range.map(label));
                    n
                };
                let paged=!cfg!(target_arch="wasm32") && visible<stops.len();
                let prefix=if paged {"[<] [>] "}else{""};
                self.rows.push(format!("{prefix}{}",
                    if pad {
                        if cs { "DPAD/LS stanice - A/X jet - B zpět" }
                        else { "DPAD/LS station - A/X go - B back" }
                    } else if cs {
                        "W/S stanice - E jet - Esc zpět"
                    } else {
                        "W/S station - E go - Esc back"
                    }
                ));
            }
            Phase::Ride | Phase::Arriving => {
                let t = self.trip.as_ref().unwrap();
                let step = &t.steps()[t.watched_step().min(t.steps().len() - 1)];
                let line = &p.network.lines()[step.leg.line];
                let a=step.leg.from;
                let b=step.leg.to;
                let forward=b>a;
                let towards=line.rail.as_ref().map(|r|&r.towards[usize::from(forward)]).unwrap_or_else(|| if forward{&line.stops.last().unwrap().name}else{&line.stops[0].name});
                let arriving=self.phase==Some(Phase::Arriving);
                let dest=&p.network.stations()[self.to.unwrap()].name;
                self.rows.push(format!("{} {} {}   {percent}%",line.reference,if cs{"směr"}else{"to"},towards));
                let status=if arriving {
                    format!("{} {dest}",if cs{"Příjezd:"}else{"Arriving:"})
                }else{match step.kind {
                    Kind::Wait=>format!("{} {} min",if cs{"Příští vlak za"}else{"Next train in"},
                        ((step.to-t.elapsed())/60.).round().max(1.)),
                    Kind::Change if step.leg.then > 0. && step.a==b =>
                        format!("{} {dest}",if cs{"Pěšky do"}else{"Walk to"}),
                    Kind::Change if step.leg.walk > 0. =>
                        format!("{} {}",if cs{"Pěšky do"}else{"Walk to"},line.stops[a].name),
                    Kind::Change=>format!("{} {} - {}",if cs{"Přestup na linku"}else{"Changing to line"},
                        line.reference,line.stops[a].name),
                    Kind::Ride=>format!("{} {}",match (step.b==b,cs){
                        (true,true)=>"Příjezd:",(true,false)=>"Arriving:",(false,true)=>"Příští:",(false,false)=>"Next:",
                    },line.stops[step.b].name),
                }};
                self.rows.push(status);
                let pos=if arriving{b}else{step.a};
                let current=pos.abs_diff(a);
                let count=b.abs_diff(a)+1;
                let window=station_window(count,current,room.saturating_sub(self.rows.len()+2));
                for n in window {
                    let stop=&line.stops[if forward{a+n}else{a-n}];
                    let mark=if n==current{">"}else if n<current{"-"}else{" "};
                    let end=if n+1<count{""}else if stop.name==*dest{
                        if cs{"   Cíl"}else{"   Destination"}
                    }else if cs{"   Přestup"}else{"   Change"};
                    self.rows.push(format!("{mark} {}{end}",stop.name));
                }
                self.rows.push(
                    if self.phase == Some(Phase::Arriving) {
                        if cs {
                            "Připravujeme výstup..."
                        } else {
                            "Preparing your arrival..."
                        }
                    } else if pad {
                        if cs { "A/X přeskočit cestu" } else { "A/X skip ride" }
                    } else {
                        if cs {
                            "E přeskočit cestu - kolečko přiblížení"
                        } else {
                            "E skip ride - wheel zoom"
                        }
                    }
                    .into(),
                );
            }
        }
        self.rows.push(
            if let Some(status)=footer {
                status
            } else if pad {
                if cs { "MENU nabídka" } else { "MENU pause" }
            } else if cs {
                "P nabídka - F5 uložit"
            } else {
                "P menu - F5 save"
            }
            .into(),
        );
        ensure!(
            self.rows.len() <= 32 && self.rows.iter().all(|r| r.chars().count() <= 128),
            "Metro HUD bounds"
        );
        self.row_key = Some(key);
        Ok(&self.rows)
    }
    pub fn status(&self) -> serde_json::Value {
        let missing: &[&str]=if self.without_option{&["full_source_crowd_density","full_source_world_equivalence"]}else{&["no_ticket_inspector","full_source_crowd_density","full_source_world_equivalence"]};
        let names = self.prepared.as_ref().map(|p| &p.network);
        let name = |i: Option<usize>| i.and_then(|i| names.map(|n| n.stations()[i].name.as_str()));
        serde_json::json!({"profile":"native_known_paid_source_metro","active":self.active(),"phase":self.phase,"epoch":self.epoch,"source_ready":self.prepared.is_some(),"pending":self.pending.is_some(),"error":self.error,"fault":self.fault,"gpu_error":self.gpu_error,"hold":self.hold,"from":name(self.from),"destination":name(self.to),"choice":self.choice,"dodging":self.dodging,"tab":self.tab,"selected":self.sel,"ticket_purchases":self.tickets_bought,"rides":self.rides_begun,"arrivals":self.arrivals,"skips":self.skips,"arrived_once":self.arrived_once,"trip":self.trip.as_ref().map(|t|serde_json::json!({"phase":t.phase(),"elapsed":t.elapsed(),"total":t.total(),"k":t.watched_step(),"r":t.watched_seconds(),"pace":t.pace(),"steps":t.steps(),"picture":t.picture().ok()})),"arrival":self.arrival.as_ref().map(|a|serde_json::json!({"target":a.target,"began":a.began,"placed":a.placed,"crowd":a.crowd,"traffic_released":a.traffic_released})),"last_arrival":self.last_arrival.as_ref().map(|a|serde_json::json!({"target":a.target,"began":a.began,"placed":a.placed,"crowd":a.crowd,"traffic_released":a.traffic_released})),"cpu_bytes":self.prepared.as_ref().map(|p|p.retained_bytes()),"footfall_hashes":self.prepared.as_ref().map(|p|p.footfall.hashes()),"inspector_enabled":self.without_option,"missing":missing})
    }
    /// Current Wallet facts, not a second balance or fare transaction owner.
    pub fn fare_status(&self, wallet: &Wallet) -> serde_json::Value {
        serde_json::json!({"choices":TICKETS.map(|fare|serde_json::json!({"minutes":fare.minutes,"price":fare.price,"affordable":wallet.has(fare.price)})),"failed_choice":self.failed_ticket.filter(|i|!wallet.has(TICKETS[usize::from(*i)].price)),"default_choice":1})
    }
}

#[cfg(test)]
mod fare_tests {
    use super::*;
    #[test]
    fn railway_interchange_wrap_keeps_every_service_and_hit_row() {
        let hub = "  Praha hlavní nádraží   S9 · R17 · R49 · S7 · R16 · R26 · S2 · S22 · R10 · S61 · R41 · R18 · R19 · S3 · R21 · R43 · S8 · S88 · R9 · R20 — Metro C";
        assert!(hub.chars().count()>128);
        for room in [8,12,32] {
            for selected in 0..10 {
                let mut page=RailPage::default();
                let mut rows=vec!["Train".to_owned(),"Trains".to_owned()];
                page.build(&mut rows,10,selected,room,|i|if i==4 {hub.to_owned()}else{format!("  stop {i}")}).unwrap();
                assert!(page.visible.contains(&selected));
                assert!(rows.len()+2<=room);
                if page.visible.contains(&4) {
                    let joined=rows.iter().enumerate().skip(2).filter(|(i,_)|page.indices[*i]==4)
                        .map(|(_,r)|r.trim()).collect::<Vec<_>>().join(" ");
                    assert_eq!(joined,hub.trim());
                }
            }
        }
    }

    #[cfg(not(target_arch="wasm32"))]
    #[tokio::test]
    #[ignore="requires actual local Praha map"]
    async fn prague_fares_line_tabs_station_windows_and_both_trip_directions(){
        use sop_core::network::{GraphBudget,GraphLimits};
        let root = std::env::var_os("SOP_TEST_PRAHA_DATA").map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let index=Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
        let catalogue=Arc::new(Catalogue::decode(index.clone(),&std::fs::read(root.join("metro.json")).unwrap()).unwrap());
        let graph=WalkGraph::with_budget(GraphBudget::new(GraphLimits{bytes:128*1024*1024,..Default::default()}));
        let work=native_metro_network::Work::reserve(catalogue.clone(),&graph,11).unwrap();
        let assets=crate::assets::Assets::new(root.to_str().unwrap()).unwrap();
        let (work,m,p,r)=work.fetch(&assets).await.unwrap();
        let data=work.run(m,p,r).publish(11,&index,&graph,&catalogue).unwrap();
        let net=&data.network;
        let night=sop_core::clock::Clock{t:3600.,linked_time:false};
        for line in net.lines(){
            let note=Note::closed(line,&night);
            if line.rail.is_some() {
                assert!(matches!(note, Note::TrainClosed(h) if f64::from(h)==line.schedule.metro_opens(&night).unwrap_or(4.)));
                continue;
            }
            assert!(note.label(true).ends_with("4:00"));
            assert!(note.label(false).ends_with("4:00"));
        }
        let station=|name:&str|net.stations().iter().position(|s|s.name==name).unwrap();
        assert_eq!(net.tabs().last().unwrap().stations.len(),14);
        let noon=sop_core::clock::Clock{t:43200.,linked_time:false};
        let eden=station("Praha-Eden");
        let main=station("Praha hlavní nádraží");
        let direct=net.plan_at(eden,main,&noon,true).unwrap().unwrap();
        assert!(direct.legs().any(|leg|net.lines()[leg.line].rail.is_some()));
        let inter=net.plan_at(eden,station("Muzeum"),&noon,true).unwrap().unwrap();
        assert!(inter.legs().any(|leg|leg.walk>0. || leg.then>0.));
        let from=station("Malostranská");
        let to=station("Staroměstská");
        let mut state=State{prepared:Some(data.clone()),from:Some(from),phase:Some(Phase::Ticket),..Default::default()};
        let mut progress=Progress::new(sop_core::clock::PragueTime{day:0,seconds:43200.},110.).unwrap();
        state.inspector_option(true);
        for (lang, label) in [(Lang::Cs, "Jízdenka na"), (Lang::En, "Ticket for")] {
            for (i, fare) in TICKETS.into_iter().enumerate() {
                let mut wallet = Wallet::new(Some(fare.price - 1.));
                let rows = state.visible_rows(lang, &wallet, false, 8).unwrap().to_vec();
                assert_eq!(state.hit(&rows, i + 2, 1), None);
                assert_eq!(state.hit(&rows, 6, 1), Some(Hit::Fare(4)));
                wallet.give(1., "job");
                let live = state.visible_rows(lang, &wallet, false, 8).unwrap().to_vec();
                assert_eq!(state.hit(&rows, i + 2, 1), None);
                assert_eq!(state.hit(&live, i + 2, 1), Some(Hit::Fare(i)));
                let duration = ["30 min", "90 min", "24 h", "72 h"][i];
                assert!(live[i+2].contains(&format!("{label} {duration} - {} Kč", fare.price)));
                let mut sale = State { phase: Some(Phase::Ticket), ..Default::default() };
                let mut buyer = Progress::new(sop_core::clock::PragueTime { day: 0, seconds: 43200. }, 110.).unwrap();
                buyer.wallet = wallet;
                let key = state.action(Hit::Fare(i)).unwrap();
                sale.key(key, false, &mut buyer, &NoStreetQuery, None, &mut || panic!("fare RNG")).unwrap();
                assert_eq!(buyer.wallet.balance, 0.);
                assert_eq!(buyer.wallet.held().unwrap().minutes, fare.minutes);
                assert_eq!(sale.phase(), Some(Phase::Pick));
            }
        }
        let rows=state.visible_rows(Lang::Cs,&progress.wallet,false,16).unwrap().to_vec();
        let saving=state.rows_with_status(Lang::Cs,&progress.wallet,false,16,Some("Saving")).unwrap().to_vec();
        assert_eq!(saving.last().unwrap(),"Saving");
        assert_eq!(state.hit(&rows,0,1),None);
        assert_eq!(state.hit(&saving,0,1),Some(Hit::Back));
        assert_eq!(state.visible_rows(Lang::Cs,&progress.wallet,false,16).unwrap(),rows);
        assert_eq!(state.hit(&rows,0,1),Some(Hit::Back));
        for i in 0..5 {assert_eq!(state.hit(&rows,i+2,1),Some(Hit::Fare(i)));}
        let key=state.action(Hit::Fare(1)).unwrap();
        let initial=progress.wallet.balance;
        state.key(key,false,&mut progress,&NoStreetQuery,None,&mut||panic!("fare RNG")).unwrap();
        assert_eq!(progress.wallet.balance,initial-46.);
        assert_eq!(state.hit(&rows,3,1),None);
        assert!(state.published_trip(&rows).is_none());
        // Metro lines have individual tabs. Rail services share one station list.
        for (i,line) in net.lines().iter().enumerate() {
            let group=net.tabs().iter().find(|t|t.line==line.rail.is_none().then_some(i)).unwrap();
            for stop in &line.stops {
                assert!(group.stations.contains(&station(&stop.name)), "{}", stop.name);
            }
        }
        for (pad,lang) in [(true,Lang::Cs),(false,Lang::En)] {
            for (tab,group) in net.tabs().iter().enumerate(){
                let count=group.stations.len();
                let rail=group.line.is_none();
                let rows=state.visible_rows(lang,&progress.wallet,pad,12).unwrap().to_vec();
                let hit=(0..rows[1].chars().count()).find_map(|x|state.hit(&rows,1,x).filter(|v|*v==Hit::Tab(tab))).unwrap();
                assert!(state.action(hit).is_none());
                assert_eq!((state.tab,state.sel),(tab,0));
                for next in [true,false] {
                    let mut seen=vec![false;count];
                    for _ in 0..=count {
                        let rows=state.visible_rows(lang,&progress.wallet,pad,8).unwrap().to_vec();
                        let selected=state.sel;
                        let footer=rows.len()-2;
                        let visible=if rail { state.rail_page.visible.clone() } else { station_window(count,selected,4) };
                        assert!(visible.contains(&selected));
                        let mut row=2;
                        for i in visible {
                            let id=group.stations[i];
                            let name=&net.stations()[id].name;
                            assert_eq!(rows[row].starts_with("> "),i==selected);
                            let can=id!=from&&data.catalogue.stations()[id].on_map;
                            let mut text=String::new();
                            loop {
                                assert!(row<footer);
                                if rail { assert_eq!(state.rail_page.indices[row],i); }
                                assert_eq!(state.hit(&rows,row,3),can.then_some(Hit::Go(i)));
                                text.push_str(&rows[row][2..]);
                                row+=1;
                                if !rail || row==footer || state.rail_page.indices[row]!=i { break; }
                                assert!(rows[row].starts_with("  "));
                            }
                            assert!(&text==name || text.strip_prefix(name).is_some_and(|rest|rest.starts_with(' ')));
                            if rail && can { assert!(text.ends_with(&net.train_note(id))); }
                            seen[i]=true;
                        }
                        assert_eq!(row,footer);
                        assert!(rows[footer].starts_with("[<] [>] "));
                        assert_eq!(state.hit(&rows,footer,3),None);
                        let hit=state.hit(&rows,footer,if next{5}else{1}).unwrap();
                        assert_eq!(hit,Hit::Page(next));
                        assert!(state.action(hit).is_none());
                        if selected==state.sel {break;}
                        assert_eq!(state.hit(&rows,footer,1),None);
                    }
                    assert!(seen.into_iter().all(|v|v));
                    assert_eq!(state.phase(),Some(Phase::Pick));
                    assert_eq!(progress.wallet.balance,initial-46.);
                }
                for (i,&id) in group.stations.iter().enumerate(){
                    let s=&net.stations()[id];
                    state.sel=i;
                    let rows=state.visible_rows(lang,&progress.wallet,pad,12).unwrap().to_vec();
                    assert!(rows.len()<=12);
                    let row=rows.iter().position(|r|r.starts_with("> ")).unwrap();
                    let mut label=rows[row][2..].to_owned();
                    if rail {
                        for j in row+1..rows.len()-2 {
                            if state.rail_page.indices[j]!=i {break;}
                            label.push_str(&rows[j][2..]);
                        }
                    }
                    assert!(label.starts_with(&s.name));
                    let can=id!=from&&data.catalogue.stations()[id].on_map;
                    assert_eq!(state.hit(&rows,row,3),can.then_some(Hit::Go(i)));
                    if rail && can {
                        assert!(label.ends_with(&net.train_note(id)));
                    } else if net.stations()[id].routes.len()>1 && can {
                        assert!(rows[row].contains(if pad{"Přestup"}else{"Change"}));
                    }
                }
            }
        }
        for (a,b) in [(from,to),(to,from)] {
            let trip=Trip::begin(net.clone(),a,b,&progress.clock,&mut||0.5).unwrap().unwrap();
            state.phase=Some(Phase::Ride);
            state.from=Some(a);
            state.to=Some(b);
            state.trip=Some(Box::new(trip));
            state.row_key=None;
            let mut rows=state.visible_rows(Lang::En,&progress.wallet,false,11).unwrap().to_vec();
            assert!(rows[3].starts_with(&format!("> {}",net.stations()[a].name)));
            assert!(rows[4].contains(&net.stations()[b].name));
            rows.insert(0,"Street".into());
            {
                let mut reader=crate::native_live_panel::Reader::default();
                let (phase,shown,first)=state.published_trip(&rows).unwrap();
                let spoken=reader.metro(phase,shown,first).unwrap();
                assert!(spoken.contains(&net.stations()[a].name) && spoken.contains("skip ride") && !spoken.contains('%'));
                assert_eq!(reader.metro(phase,shown,first),None);
                assert!(state.published_trip(&rows[..rows.len()-1]).is_none());
            }
            assert_eq!(state.hit(&rows,rows.len()-2,1),Some(Hit::Skip));
            assert_eq!(state.hit(&rows,0,0),None);
            state.ground=Some(0.);
            let mut zoom=sop_app::overhead_zoom::State::default();
            let platform=catalogue.entrances()[catalogue.stations()[a].entrances.start].point;
            state.watch=Some(Watch{xy:platform,ground:12.});
            zoom.advance_scene(state.epoch,sop_app::overhead_zoom::Subject::Foot,platform,[0.;2],0.,|_,_|Some(12.)).unwrap();
            zoom.pad(1.75).unwrap();
            let first=state.camera(0.,&mut zoom,true).unwrap().unwrap();
            assert_eq!((first.eye[1],first.fov,first.near),(102.,55.,0.2));
            let mut notices=Vec::new();
            for _ in 0..4000 {
                if let Some(name)=state.tick(&mut progress,&ReadyTrack,1./60.).unwrap(){
                    notices.push(name.to_owned());
                }
                if state.phase()==Some(Phase::Arriving){break;}
                state.camera(1./60.,&mut zoom,false).unwrap().unwrap();
            }
            assert_eq!(state.phase(),Some(Phase::Arriving));
            for (lang, notice, menu, keys) in [
                (Lang::En, "Preparing your arrival...", "MENU pause", "P menu - F5 save"),
                (Lang::Cs, "Připravujeme výstup...", "MENU nabídka", "P nabídka - F5 uložit"),
            ] {
                state.hold = None;
                let baseline = state.ride_rows(lang, &progress.wallet, false, 8, None).unwrap().0.to_vec();
                assert!(baseline[4].starts_with(&format!("> {}", net.stations()[b].name)));
                state.hold = Some("The arrival pavement is preparing");
                assert_eq!(state.hit(&rows, rows.len() - 2, 1), None);
                let mut reader = crate::native_live_panel::Reader::default();
                for (idx, pad) in [false, true, false].into_iter().enumerate() {
                    let shown = state.ride_rows(lang, &progress.wallet, pad, 8, None).unwrap().0.to_vec();
                    let footer = shown.len() - 2;
                    assert_eq!(&shown[..footer], &baseline[..baseline.len() - 2]);
                    assert_eq!(shown[footer], notice);
                    assert_eq!(shown[footer + 1], if pad { menu } else { keys });
                    assert_eq!(shown.iter().filter(|s| s.as_str() == notice).count(), 1);
                    assert_eq!(state.hit(&shown, footer, 1), None);
                    assert_eq!(state.hit(&rows, rows.len() - 2, 1), None);
                    let (phase, published, first) = state.published_trip(&shown).unwrap();
                    assert_eq!(first, 1);
                    let spoken = reader.metro(phase, published, first).unwrap();
                    assert_eq!(spoken.matches(notice).count(), usize::from(idx == 0));
                    assert!(spoken.contains(if pad { menu } else { keys }));
                    assert!(!spoken.contains('%'));
                    let held = state.ride_rows(lang, &progress.wallet, pad, 8, None).unwrap().0.to_vec();
                    assert_eq!(held, shown);
                    let (phase, published, first) = state.published_trip(&held).unwrap();
                    assert_eq!(reader.metro(phase, published, first), None);
                }
            }
            state.hold = None;
            let height=zoom.height();
            assert!(height>175.);
            let destination=state.arrival.as_ref().unwrap().target;
            assert!(state.camera(f64::NAN,&mut zoom,false).is_err());
            assert!(state.watch.is_some());
            state.camera(0.,&mut zoom,false).unwrap().unwrap();
            assert_eq!(zoom.viewpoint(state.epoch),Some((destination,height)));
            assert!(state.watch.is_none());
            state.camera(0.05,&mut zoom,false).unwrap().unwrap();
            let last=zoom.viewpoint(state.epoch);
            state.camera(0.,&mut zoom,false).unwrap().unwrap();
            assert_eq!(zoom.viewpoint(state.epoch),last);
            assert_eq!(notices,[net.stations()[b].name.clone()]);
            state.complete_arrival();
            assert_eq!(state.destination_name().unwrap(),net.stations()[b].name);
        }
    }
    struct ReadyTrack;
    impl Ground for ReadyTrack {
        fn ready(&self, _: f64, _: f64) -> bool { true }
        fn height(&self, _: f64, _: f64) -> f64 { 0. }
        fn solid(&self, _: f64, _: f64) -> bool { panic!("no collision query underground") }
    }
    struct NoStreetQuery;
    impl Ground for NoStreetQuery {
        fn ready(&self, _: f64, _: f64) -> bool { panic!("ticket input must not query Street readiness") }
        fn height(&self, _: f64, _: f64) -> f64 { panic!("ticket input must not query terrain") }
        fn solid(&self, _: f64, _: f64) -> bool { panic!("ticket input must not query collision") }
    }
    #[test]
    fn actual_source_wallet_fare_refusal_preserves_money_clock_ticket_and_capture() {
        let source: serde_json::Value = serde_json::from_str(include_str!("../../../tests/fixtures/clock-money.json")).unwrap();
        let fixture = source["constructors"].as_array().unwrap().iter().find(|r| r["raw"] == "7.9").unwrap();
        let mut progress = Progress::new(sop_core::clock::PragueTime { day: 0, seconds: 43200. }, 110.).unwrap();
        progress.wallet = Wallet::from_money_param(fixture["raw"].as_str());
        assert_eq!(progress.wallet.balance, fixture["state"]["balance"].as_f64().unwrap());
        let before = progress.snapshot();
        let mut state = State { phase: Some(Phase::Ticket), ..Default::default() };
        for key in [Key::Confirm, Key::Ticket1, Key::Ticket2, Key::Ticket3, Key::Ticket4] {
            state.key(key, false, &mut progress, &NoStreetQuery, None, &mut || panic!("ticket input must not draw RNG")).unwrap();
            assert_eq!(progress.snapshot(), before);
            assert!(matches!(progress.ticket_capture, TicketCapture::Unchanged));
            assert_eq!(state.phase(), Some(Phase::Ticket));
            assert_eq!(state.choice, 1, "numbered purchase does not change Source selection");
            assert_eq!(state.tickets_bought, 0);
        }
        assert_eq!(state.fare_status(&progress.wallet)["failed_choice"], 3);
        assert_eq!(affordable_fares(&progress.wallet), 0);
        // A genuine Wallet income changes affordability without a Metro key or
        // a second balance. The default confirmation still buys90minutes.
        progress.wallet.give(39., "job");
        assert_eq!(affordable_fares(&progress.wallet), 3);
        state.key(Key::Confirm, false, &mut progress, &NoStreetQuery, None, &mut || panic!("purchase must not draw RNG")).unwrap();
        assert_eq!(state.phase(), Some(Phase::Pick));
        assert_eq!(progress.wallet.balance, 0.);
        assert_eq!(progress.wallet.held().unwrap().minutes, 90.);
        assert_eq!(progress.wallet.held().unwrap().from, before["clock"].as_f64().unwrap());
        assert!(matches!(progress.ticket_capture, TicketCapture::Purchased));
        assert_eq!(state.tickets_bought, 1);
        assert_eq!(state.failed_ticket, None);
        state.close();
        assert_eq!(state.fare_status(&progress.wallet)["failed_choice"], serde_json::Value::Null);
    }
    #[test]
    fn actual_source_fare_prices_thresholds_and_localized_rows_stay_bounded() {
        let wallet = Wallet::default();
        assert_eq!(affordable_fares(&wallet), 15);
        for (i, fare) in TICKETS.iter().enumerate() {
            let poor = Wallet::new(Some(fare.price - 1.));
            let exact = Wallet::new(Some(fare.price));
            assert!(!poor.has(fare.price)); assert!(exact.has(fare.price));
            for lang in [Lang::En, Lang::Cs] {
                let denied = fare_row(lang, i, i, &poor);
                assert!(denied.starts_with("> "));
                assert!(denied.contains(&funds_message(lang, i)));
                assert!(denied.chars().count() <= 128);
                assert!(!fare_row(lang, i, i, &exact).contains(&funds_message(lang, i)));
            }
        }
        assert_eq!(funds_message(Lang::Cs, 1), "Nemáš dost peněz (46 Kč)");
        assert_eq!(funds_message(Lang::En, 1), "Not enough money (46 Kč)");
        println!("Metro modal owned header {}B, cached row key {}B; unchanged32x128-scalar envelope", std::mem::size_of::<State>(), std::mem::size_of::<RowKey>());
    }
}
