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
    height: f64,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct RowKey {
    pad: bool,
    phase: Option<Phase>,
    lang: Lang,
    choice: usize,
    tab: usize,
    sel: usize,
    trip: Option<(usize, i64)>,
    note: Option<&'static str>,
    hold: Option<&'static str>,
    affordable: u8,
    failed_ticket: Option<u8>,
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
    format!("{} {} min - {price}", if selected == index { ">" } else { " " }, fare.minutes)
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
    row_key: Option<RowKey>,
    note: Option<&'static str>,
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
        let stop=&data.network.lines()[self.tab].stops[self.sel];
        let dest=data.network.stations().iter().position(|s|s.name==stop.name).context("Metro canonical selected station")?;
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
        let expired =
            progress.wallet.held().is_some() && !progress.wallet.has_ticket(progress.clock.t);
        if expired {
            progress.ticket_capture = TicketCapture::Expired;
        }
        let valid = progress.wallet.held().is_some();
        let shut = s
            .routes
            .iter()
            .all(|r| p.network.lines()[r.line].schedule.per_hour(&progress.clock) == Some(0.));
        self.from = Some(station);
        self.to = None;
        self.tab = first.line;
        self.sel = first.stop;
        self.choice = 1;
        self.phase = Some(if !valid && !shut {
            Phase::Ticket
        } else {
            Phase::Pick
        });
        self.note = shut.then_some("The metro is not running now");
        self.failed_ticket = None;
        self.watch = Some(Watch {
            xy: here,
            ground: height,
            height: 100. * zoom,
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
                            (self.tab + p.network.lines().len() - 1) % p.network.lines().len();
                        self.sel = self.sel.min(p.network.lines()[self.tab].stops.len() - 1);
                    }
                    Key::Right => {
                        self.tab = (self.tab + 1) % p.network.lines().len();
                        self.sel = self.sel.min(p.network.lines()[self.tab].stops.len() - 1);
                    }
                    Key::Up => {
                        let n = p.network.lines()[self.tab].stops.len();
                        self.sel = (self.sel + n - 1) % n;
                    }
                    Key::Down => {
                        let n = p.network.lines()[self.tab].stops.len();
                        self.sel = (self.sel + 1) % n;
                    }
                    Key::Confirm => self.go(progress, ground, ready, random)?,
                    _ => {}
                }
            }
            Phase::Ride => {
                if matches!(key, Key::Confirm) && !repeat {
                    self.trip.as_mut().unwrap().skip(&mut progress.clock);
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
            self.note = Some("A valid ticket is required for this ride");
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
        let stop = &data.network.lines()[self.tab].stops[self.sel];
        let dest = data
            .network
            .stations()
            .iter()
            .position(|s| s.name == stop.name)
            .unwrap();
        if Some(dest) == self.from || !data.catalogue.stations()[dest].on_map {
            return Ok(());
        }
        let plan = data
            .network
            .plan(self.from.unwrap(), dest)?
            .context("Metro connection unavailable")?;
        if plan
            .legs()
            .any(|l| data.network.lines()[l.line].schedule.per_hour(&p.clock) == Some(0.))
        {
            self.note = Some("The metro is not running now");
            return Ok(());
        }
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
        let trip = Trip::begin(
            data.network.clone(),
            self.from.unwrap(),
            dest,
            &p.clock,
            random,
        )?
        .context("Metro trip unavailable")?;
        self.ground = Some(h);
        self.to = Some(dest);
        self.trip = Some(Box::new(trip));
        self.phase = Some(Phase::Ride);
        self.note = None;
        self.hold = None;
        self.rides_begun += 1;
        Ok(())
    }
    pub fn tick(&mut self, progress: &mut Progress, world: &impl Ground, dt: f64) -> Result<()> {
        if !self.active() {
            return Ok(());
        }
        ensure!(
            dt.is_finite() && (0. ..=0.05).contains(&dt),
            "Metro real dt"
        );
        // Source wallet HUD clock is outside simulate; job/actor/life clocks are not.
        progress.wallet.update(dt);
        let held = progress.wallet.held().is_some();
        if held && !progress.wallet.has_ticket(progress.clock.t) {
            progress.ticket_capture = TicketCapture::Expired;
        }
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
            if u.arrived {
                self.begin_arrival()?;
            }
        }
        Ok(())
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
    pub fn inspector_preparing(&mut self){self.note=Some("Preparing your journey...");self.row_key=None;}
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
    pub fn frame(&self) -> Result<Option<Frame>> {
        let Some(t) = &self.trip else {
            return Ok(None);
        };
        Ok(Some(Frame {
            picture: t.picture()?,
            ground: self.ground.context("Metro genuine ground unavailable")?,
        }))
    }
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
    pub fn rows(&mut self, lang: Lang, wallet: &Wallet, pad: bool) -> Result<&[String]> {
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
        let key = RowKey {
            pad,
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
            "Metro - {}",
            p.catalogue.stations()[self.from.unwrap()].name
        ));
        if let Some(note) = self.note {
            self.rows.push(note.into());
        }
        if let Some(index) = self.failed_ticket {
            self.rows.push(funds_message(lang, usize::from(index)));
        }
        if self.hold.is_some() {
            self.rows.push(
                if self.phase == Some(Phase::Arriving) {
                    if cs {
                        "Pripravujeme vystup..."
                    } else {
                        "Preparing your arrival..."
                    }
                } else if cs {
                    "Nacitame trasu..."
                } else {
                    "Loading the route..."
                }
                .into(),
            );
        }
        match self.phase.unwrap() {
            Phase::Ticket => {
                self.rows.push(
                    if cs {
                        "Jizdenka pred cestou"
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
                    if self.without_option {if cs{"Vstoupit bez jizdenky"}else{"Go in without a ticket"}} else if cs {
                        "Pro tuto cestu je potreba jizdenka"
                    } else {
                        "A valid ticket is required for this ride"
                    }
                ));
                self.rows.push(
                    if pad {
                        if cs { "DPAD/LS výběr - A/X potvrdit - B zpět" }
                        else { "DPAD/LS choose - A/X confirm - B back" }
                    } else if cs {
                        "W/S vyber - E potvrdit - Esc zpet"
                    } else {
                        "W/S choose - E confirm - Esc back"
                    }
                    .into(),
                );
            }
            Phase::Pick => {
                self.rows.push(format!(
                    "{}: {}",
                    if pad { "DPAD/LS < >" } else { "A/D" },
                    p.network
                        .lines()
                        .iter()
                        .enumerate()
                        .map(|(i, l)| if i == self.tab {
                            format!("[{}]", l.reference)
                        } else {
                            l.reference.clone()
                        })
                        .collect::<Vec<_>>()
                        .join("  ")
                ));
                for (i, s) in p.network.lines()[self.tab].stops.iter().enumerate() {
                    let station = p
                        .network
                        .stations()
                        .iter()
                        .position(|t| t.name == s.name)
                        .unwrap();
                    let note = if Some(station) == self.from {
                        if cs { " (zde)" } else { " (here)" }
                    } else if !p.catalogue.stations()[station].on_map {
                        if cs { " (mimo mapu)" } else { " (off map)" }
                    } else {
                        ""
                    };
                    self.rows.push(format!(
                        "{} {}{}",
                        if i == self.sel { ">" } else { " " },
                        s.name,
                        note
                    ));
                }
                self.rows.push(
                    if pad {
                        if cs { "DPAD/LS stanice - A/X jet - B zpět" }
                        else { "DPAD/LS station - A/X go - B back" }
                    } else if cs {
                        "W/S stanice - E jet - Esc zpet"
                    } else {
                        "W/S station - E go - Esc back"
                    }
                    .into(),
                );
            }
            Phase::Ride | Phase::Arriving => {
                let t = self.trip.as_ref().unwrap();
                let step = &t.steps()[t.watched_step().min(t.steps().len() - 1)];
                let line = &p.network.lines()[step.leg.line];
                self.rows.push(format!(
                    "{} -> {}",
                    line.reference,
                    p.network.stations()[self.to.unwrap()].name
                ));
                self.rows.push(match step.kind {
                    Kind::Wait => format!(
                        "{} {} min",
                        if cs {
                            "Pristi vlak za"
                        } else {
                            "Next train in"
                        },
                        ((step.to - t.elapsed()) / 60.).round().max(1.)
                    ),
                    Kind::Change => format!(
                        "{} {} - {}",
                        if cs {
                            "Prestup na linku"
                        } else {
                            "Changing to line"
                        },
                        line.reference,
                        line.stops[step.leg.from].name
                    ),
                    Kind::Ride => format!(
                        "{} {}",
                        if step.b == step.leg.to {
                            if cs { "Prijezd:" } else { "Arriving:" }
                        } else if cs {
                            "Pristi:"
                        } else {
                            "Next:"
                        },
                        line.stops[step.b].name
                    ),
                });
                self.rows.push(
                    if self.phase == Some(Phase::Arriving) {
                        if cs {
                            "Pripravujeme vystup..."
                        } else {
                            "Preparing your arrival..."
                        }
                    } else if pad {
                        if cs { "A/X přeskočit cestu" } else { "A/X skip ride" }
                    } else {
                        if cs {
                            "E preskocit cestu - kolecko priblizeni"
                        } else {
                            "E skip ride - wheel zoom"
                        }
                    }
                    .into(),
                );
            }
        }
        self.rows.push(
            if pad {
                if cs { "MENU nabídka" } else { "MENU pause" }
            } else if cs {
                "P nabidka - F5 ulozit"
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
