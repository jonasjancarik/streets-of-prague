//! Complete scoped transit host. Shared Game/Traffic/Crowd remain actor authorities.
use crate::*;
use sop_core::network::{GraphBudget, GraphMemory};
use sop_world::{
    MapIndex,
    streaming::{Cache, TemporaryCpu},
    tile_job::PreparedTile,
};
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, Ordering},
};
const CAB_ROWS: usize = 9;
const JOB_ROW_BYTES: usize = crate::native_mission_hud::WIDTH * 4;
#[derive(Clone)]
pub struct JobKey {
    scope: Arc<()>,
    serial: u64,
    epoch: u32,
}
impl JobKey {
    fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.scope, &other.scope)
            && self.serial == other.serial
            && self.epoch == other.epoch
    }
}
struct Pending {
    key: JobKey,
    cancel: Arc<AtomicBool>,
}
pub struct Completed {
    key: JobKey,
    result: Result<(crate::native_tram_assets::Prepared, TemporaryCpu), String>,
}
pub struct Work {
    key: JobKey,
    cancel: Arc<AtomicBool>,
    index: Arc<MapIndex>,
    cpu: sop_world::tram_service::Preparation,
}
impl Work {
    pub fn run(
        self,
        data: String,
        assets: String,
        cache: PathBuf,
        handle: tokio::runtime::Handle,
    ) -> Completed {
        let key = self.key.clone();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            handle.block_on(async move {
                let mut cpu=self.cpu;
                let data = assets::Assets::new(&data)?;
                let assets = assets::Assets::new(&assets)?;
                crate::native_tram_assets::prepare(
                    &data,
                    &assets,
                    &cache,
                    self.index,
                    &mut cpu,
                    &self.cancel,
                )
                .await
                .map(|p| (p, cpu.into_remaining()))
            })
        }))
        .map_err(|_| "tram preparation worker panicked".to_owned())
        .and_then(|r| r.map_err(|e| format!("{e:#}")));
        Completed { key, result }
    }
}
struct BoardFrame {
    input: Controls,
    real_dt: f64,
    coming: bool,
    movement: f64,
    held: bool,
    search: Option<native_buses::waiting::Search>,
}
// Transfer the one-shot edge to the admitted Source frame. A later
// key or touch while waiting for roads belongs to the next frame.
fn sample_controls(live: &mut Controls) -> Controls {
    let sampled = *live;
    live.jump = false;
    sampled
}

#[test]
fn waiting_keeps_sampled_controls_and_the_next_jump_separate() {
    let mut live = Controls { jump: true, run: true, throttle: 1., ..Default::default() };
    let mut frame = sample_controls(&mut live);
    assert!(!live.jump && live.run);
    live.run = false;
    live.throttle = -1.;
    live.jump = true;
    assert!(frame.run && frame.jump && frame.throttle == 1.);
    frame.jump = false;
    let next = sample_controls(&mut live);
    assert!(next.jump && !next.run && next.throttle == -1.);
    assert!(!sample_controls(&mut live).jump && !frame.jump);
}

#[test]
fn shared_clock_includes_the_same_partial_frame_without_consuming_it() {
    let mut state = State::default();
    assert!(state.time_status()["pending"].is_null());
    state.completed_frames = 10;
    state.completed_world_steps = 21;
    state.completed_world_time = 0.35;
    state.frame = Some(TransitFrame {
        weather_dt: 0.025,
        steps: sop_core::trams::WorldSteps::new(1. / 30., 1., false).unwrap(),
        next: 1,
        input: Controls::default(),
    });
    let clock = state.time_status();
    assert_eq!(clock["world_steps"], 21);
    assert_eq!(clock["real_frames"], 10);
    assert_eq!(clock["world_time"], 0.35);
    assert_eq!(clock["pending"]["weather_dt"], 0.025);
    assert_eq!(clock["pending"]["completed"], 1);
    assert_eq!(clock, state.status(None)["time"]);
    assert_eq!(clock, state.time_status());
}

struct TransitFrame {
    weather_dt: f64,
    steps: sop_core::trams::WorldSteps,
    next: usize,
    input: Controls,
}
#[path = "native_tram_candidate.rs"]
mod candidate;
pub use candidate::Candidate;
pub struct State {
    pub(super) exit: Option<native_surface_exit::Pending>,
    driver_record_memory:Option<GraphMemory>,
    driver_record_budget:Option<GraphBudget>,
    pub(crate) takeover:Option<crate::native_tram_driver_main::Takeover>,
    pub(super) takeover_requested:Option<crate::native_tram_driver_main::Target>,
    pub owner: Option<native_tram_service::State>,
    pub(super) debrief: crate::native_line9::Debrief,
    pub(super) obstruction: native_tram_service::blockage::Dispatch,
    hint: crate::native_tram_labels::Hint,
    sampled: Option<BoardFrame>,
    frame: Option<TransitFrame>,
    pub world_step: bool,
    pub(super) permit: Option<native_police::inspector::NoTicketPermit>,
    pub(super) ride_at: Option<bool>,
    ticket_was: bool,
    rows: [String; CAB_ROWS + crate::native_mission_hud::ROWS],
    completed_frames: u64,
    completed_world_steps: u64,
    completed_world_time: f64,
    pub(super) wait_scale: f64,
    pub(super) waiting_for_tram: bool,
    #[cfg(feature="rapier-physics")]
    fixed_clock: crate::native_physics_main::clock::TransitClock,
    prepared: Option<Arc<crate::native_tram_assets::Prepared>>,
    cpu: Option<TemporaryCpu>,
    cpu_compact: bool,
    scope: Arc<()>,
    serial: u64,
    epoch: u32,
    map: Weak<MapIndex>,
    pending: Option<Pending>,
    pub error: Option<String>,
    pub gpu_error: Option<String>,
    gpu_attempt: Option<sop_render::RendererOwner>,
    pub hold: Option<&'static str>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            exit:None,takeover:None,takeover_requested:None,driver_record_memory:None,driver_record_budget:None,
            owner: None,
            debrief:Default::default(),
            obstruction:Default::default(),
            hint:Default::default(),
            sampled: None,
            frame: None,
            world_step: false,
            permit: None,
            ride_at: None,
            ticket_was: false,
            rows: std::array::from_fn(|_| String::new()),
            completed_frames: 0,
            completed_world_steps: 0,
            completed_world_time: 0.,
            wait_scale: 1.,
            waiting_for_tram: false,
            #[cfg(feature="rapier-physics")]
            fixed_clock: Default::default(),
            prepared: None,
            cpu: None,
            cpu_compact: false,
            scope: Arc::new(()),
            serial: 0,
            epoch: 0,
            map: Weak::new(),
            pending: None,
            error: None,
            gpu_error: None,
            gpu_attempt: None,
            hold: None,
        }
    }
}
impl State {
    pub fn driving(&self)->bool{self.owner.as_ref().is_some_and(|o|o.driving())}
    pub fn duty_available(&self) -> bool {
        self.takeover.is_none() && self.takeover_requested.is_none()
            && self.owner.as_ref().is_some_and(|o| o.ride.vehicle.is_some_and(|id| o.service.can_start_duty(id)))
    }
    pub fn mission(&self,epoch:u32)->Result<Option<sop_core::tram_mission::Observation<'_>>>{self.owner.as_ref().map(|o|o.mission(epoch)).transpose().map(Option::flatten)}
    pub(crate) fn frame_pending(&self)->bool{self.frame.is_some() || self.sampled.is_some()}
    pub(crate) fn completed_world_steps(&self) -> u64 { self.completed_world_steps }
    pub(crate) fn completed_frames(&self) -> u64 { self.completed_frames }
    pub fn active(&self) -> bool {
        self.owner.as_ref().is_some_and(|o| o.active())
    }
    pub(super) fn departure_point(&self,departure:sop_core::trams::line9::Departure, clock:&sop_core::clock::Clock) -> Result<[f64;2],sop_core::trams::line9::Unavailable> {
        let p=self.prepared.as_ref().ok_or(sop_core::trams::line9::Unavailable::NoService)?;
        departure.origin(&p.service.lines,clock)
    }
    pub fn requested_ready(&self) -> bool {
        self.owner.is_some() && self.error.is_none()
    }
    pub fn rebind(&mut self, epoch: u32) {
        self.epoch = epoch;
        if let Some(o) = &mut self.owner {
            o.rebind(epoch)
        }
    }
    pub fn publish_candidate(&mut self, candidate: Option<Candidate>) {
        self.obstruction=Default::default();
        self.debrief=Default::default();
        let (owner, staging) = match candidate {
            Some(c) => {
                let (owner, staging) = c.into_parts();
                (Some(owner), staging)
            }
            None => (None, None),
        };
        let old = std::mem::replace(&mut self.owner, owner);
        drop(old);
        drop(staging);
    }
    pub fn replace_scene(&mut self, epoch: u32) {
        self.obstruction=Default::default();
        self.debrief=Default::default();
        self.wait_scale = 1.;
        self.waiting_for_tram = false;
        if let Some(p) = &self.pending {
            p.cancel.store(true, Ordering::Release)
        }
        self.owner = None;self.exit=None;self.takeover_requested=None;self.takeover=None;self.driver_record_memory=None;self.driver_record_budget=None;
        self.permit = None;
        self.ride_at = None;
        self.sampled = None;
        self.frame = None;
        #[cfg(feature="rapier-physics")]
        self.fixed_clock.discard();
        self.world_step = false;
        self.epoch = epoch;
        self.hold = None;
    }
    fn request(
        &mut self,
        cache: &Cache<PreparedTile>,
        budget: &GraphBudget,
        index: &Arc<MapIndex>,
        epoch: u32,
    ) -> Result<Option<Work>> {
        if !self.map.ptr_eq(&Arc::downgrade(index)) {
            self.replace_scene(epoch);
            self.prepared = None;
            self.cpu = None;
            self.cpu_compact = false;
            self.error = None;
            self.gpu_error = None;
            self.gpu_attempt = None;
            self.map = Arc::downgrade(index);
        } else if self.epoch != epoch {
            self.rebind(epoch)
        }
        if self.driver_record_budget.as_ref().is_none_or(|old|!old.same_owner(budget)){self.driver_record_memory=None;self.driver_record_budget=None;}
        if self.driver_record_memory.is_none(){
            let bytes=std::mem::size_of::<Option<crate::native_tram_driver_main::Takeover>>()+std::mem::size_of::<Option<crate::native_tram_driver_main::Target>>()+std::mem::size_of::<Option<GraphMemory>>()+std::mem::size_of::<Option<GraphBudget>>();
            self.driver_record_memory=match budget.reserve_memory(bytes){Ok(credit)=>Some(credit),Err(_)=>{self.hold=Some("tram_driver_record_credit");return Ok(None);}};
            self.driver_record_budget=Some(budget.clone());
        }
        if self.prepared.is_some() || self.pending.is_some() || self.error.is_some() {
            return Ok(None);
        }
        let Some(cpu) =
            cache.reserve_temporary_cpu(sop_world::models::tram_service::PREPARATION_PEAK_BYTES)
        else {
            self.hold = Some("cpu_budget");
            return Ok(None);
        };
        self.serial = self
            .serial
            .checked_add(1)
            .context("tram preparation serial exhausted")?;
        let key = JobKey {
            scope: self.scope.clone(),
            serial: self.serial,
            epoch,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        self.pending = Some(Pending {
            key: key.clone(),
            cancel: cancel.clone(),
        });
        self.hold = Some("source_preparing");
        Ok(Some(Work {
            key,
            cancel,
            index: index.clone(),
            cpu:sop_world::tram_service::Preparation::new(cache,cpu)?,
        }))
    }
    pub fn complete(&mut self, done: Completed, index: Option<&Arc<MapIndex>>, epoch: u32) {
        if !self.pending.as_ref().is_some_and(|p| p.key.same(&done.key)) {
            return;
        }
        self.pending = None;
        if done.key.epoch != epoch {
            return;
        }
        match done.result {
            Ok((prepared, cpu)) => {
                if index.is_none_or(|i| !prepared.service.owns_map(i)) {
                    return;
                }
                self.prepared = Some(Arc::new(prepared));
                self.cpu = Some(cpu);
                self.cpu_compact = false;
                self.hold = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    pub fn interests(&self) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
        let missing = self
            .owner
            .as_ref()
            .and_then(|o| o.pictures.missing())
            .map(|m| (m.at, m.at));
        let ahead = (0..4).filter_map(move |i| {
            let o = self.owner.as_ref().filter(|o| o.active())?;
            let v = o.ride.actual(&o.service).ok()?;
            let p = o.service.path_at(v,v.station + i as f64 * 60.);
            Some(([p.x, p.y], [p.x, p.y]))
        });
        // R2 footprints are mandatory CPU queries in consumer_regions.
        missing.into_iter().chain(ahead).chain(self.exit.and_then(|e|e.interest())).chain(self.takeover.as_ref().and_then(|t|t.pending()).map(|p|([p.x,p.y],[p.x,p.y])))
    }
    pub fn rows(
        &mut self,
        door: Option<&str>,
        platform_duty: bool,
        board: Option<crate::native_touch_timetable::Display>,
        hud: crate::native_passenger_hud::PassengerHud,
        balance: f64,
        mission: Option<&[String; crate::native_mission_hud::ROWS]>,
        at_desk:bool,
        hover:Option<sop_render::tram_service::cab::Button>,
        clock:f64,
    ) -> Option<(&[String],sop_render::DepartureBadges)> {
        let mut badges=sop_render::DepartureBadges::default();
        use std::fmt::Write;
        let cs = hud.lang == sop_app::persistence::preferences::Lang::Cs;
        let o = self.owner.as_ref()?;
        if !o.active() && o.board.selected().is_none() {
            return None;
        }
        for r in &mut self.rows {
            r.clear()
        }
        let route = o
            .ride
            .vehicle
            .and_then(|id| o.service.actor(id))
            .map(|v| v.line)
            .or_else(|| o.board.selected_route())?;
        let line = &o.service.lines()[route];
        let _ = write!(self.rows[0], "TRAM {}", line.reference);
        let _ = write!(self.rows[0], "   {}", sop_core::money::kc(balance,cs));
        if o.active() {
            let v = o.ride.actual(&o.service).ok()?;
            badges.ride_tram(&line.reference,line.colour.as_deref());
            let _ = write!(self.rows[0], "   {:.0} KM/H", (v.speed * 3.6).round());
            if o.driving(){
                self.rows[1].push_str(if hud.touch {hud.text("DRIVING","ŘÍZENÍ")} else if cs{"ŘÍZENÍ   W ZRYCHLIT / S BRZDIT / MEZERNÍK NAPLNO"}else{"DRIVING   W ACCELERATE / S BRAKE / SPACE HARD BRAKE"});
                let d=v.manual.as_ref()?;
                if let Some(c) = d.t15 {
                    let mode = if d.locked { hud.text("DOORS", "DVEŘE") }
                        else if c.emergency { hud.text("EMERGENCY", "NOUZOVÁ BRZDA") }
                        else if c.handle > 0. { hud.text("POWER", "TAH") }
                        else if c.handle < 0. { hud.text("BRAKE", "BRZDA") }
                        else if v.speed > 0. { hud.text("COAST", "VÝBĚH") }
                        else { hud.text("HOLD", "STÁNÍ") };
                    if d.locked {
                        let _ = write!(self.rows[0], "   15T   {mode}   {:+.1}%", c.grade*100.);
                    } else {
                        let _ = write!(self.rows[0], "   15T   {mode} {:.0}%   {:+.1}%", c.handle.abs()*100., c.grade*100.);
                    }
                }
                let junction=crate::native_transit_input::junction(d.junction,d.options.len());
                hud.tram_controls(&mut self.rows[2],junction,o.passengers.at.is_some(),
                    o.passengers.vehicle.is_some()||o.passengers.open_pending());
                if junction{
                    let distance=crate::native_transit_input::distance(d.junction);
                    let _=write!(self.rows[3],"{} {distance:.0} M",if cs{"KŘIŽOVATKA ZA"}else{"JUNCTION IN"});
                    for (i,turn) in [1,0,-1].into_iter().enumerate(){
                        if d.options.iter().any(|o|o.turn==turn){
                            let label=match (turn,cs){(1,true)=>"VLEVO",(0,true)=>"ROVNĚ",(_,true)=>"VPRAVO",(1,false)=>"LEFT",(0,false)=>"STRAIGHT",_=>"RIGHT"};
                            if d.preference==turn{badges.select(4+i);}
                            let _=write!(self.rows[4+i],"{} [{label}]",if d.preference==turn{">"}else{" "});
                        }
                    }
                }else{
                    self.rows[3].push_str(if cs{"ŽÁDNÁ KŘIŽOVATKA V DOHLEDU"}else{"NO JUNCTION IN SIGHT"});
                }
                if let Some(n)=o.passengers.at{
                    self.rows[7].push_str(if cs{"ZASTÁVKA "}else{"AT "});
                    self.rows[7].extend(o.passengers.name(&o.service,n).chars().take(54));
                }else if let Some((n,dist))=o.passengers.next{
                    self.rows[7].push_str(if cs{"PŘÍŠTÍ ZASTÁVKA: "}else{"NEXT STOP: "});
                    self.rows[7].extend(o.passengers.name(&o.service,n).chars().take(36));
                    let _=write!(self.rows[7],", {:.0} M",crate::native_transit_input::distance(dist));
                }
                if cs {
                    let _=write!(self.rows[8],"DVEŘE {}   {} VYSTOUPILO / {} NASTOUPILO",if o.passengers.vehicle.is_some(){"OTEVŘENÉ"}else if o.passengers.open_pending(){"ČEKAJÍ"}else{"ZAVŘENÉ"},o.passengers.off,o.passengers.on);
                } else {
                    let _=write!(self.rows[8],"DOORS {}   {} OFF / {} ON",if o.passengers.vehicle.is_some(){"OPEN"}else if o.passengers.open_pending(){"WAITING"}else{"CLOSED"},o.passengers.off,o.passengers.on);
                }
                if let Some(run) = &d.duty {
                    for row in &mut self.rows[1..9] { row.clear(); }
                    if at_desk {
                        self.rows[0].clear();
                        let _=write!(self.rows[0],"TRAM {}    15T    {:.0} KM/H",line.reference,v.speed*3.6);
                    }
                    let gap = line.stop_gap(v);
                    let _ = write!(self.rows[1], "{}  {}   |   {:.0} km/h", hud.text("DUTY","SLUŽBA"),
                        o.service.headsign(v), line.consist_limit(o.service.front(v))*3.6);
                    if let Some(t)=run.timing {
                        let m=t.departure_minute;
                        let _=write!(self.rows[2],"{:02}:{:02}   ",m/60,m%60);
                    }
                    let _ = write!(self.rows[2], "{}   {gap:.0} m",line.halts[v.halt].name);
                    if d.t15.is_some_and(|c|c.rescue_latched) {
                        self.rows[3].push_str(hud.text("RESCUE   CLICK LEFT STOP AT REST","ZÁCHRANNÁ BRZDA   V KLIDU STISKNI LEVÝ STOP"));
                    } else if d.t15.is_some_and(|c|c.emergency_latched) {
                        self.rows[3].push_str(hud.text("EMERGENCY   CLICK RIGHT STOP AT REST","NOUZOVÁ BRZDA   V KLIDU STISKNI PRAVÝ STOP"));
                    } else if d.t15.is_some_and(|c|c.panel.vigilance.tripped) {
                        self.rows[3].push_str(if v.speed==0. {hud.text("S PARK TO RESET","S ZAPARKOVAT")} else {hud.text("VIGILANCE BRAKE","BRZDA BDĚLOSTI")});
                    } else if d.t15.is_some_and(|c|c.panel.vigilance.warning()) {
                        self.rows[3].push_str(hud.text("VIGILANCE   MOVE HANDLE","BDĚLOST   POHNĚTE ŘADIČEM"));
                    } else if d.t15.is_some_and(|c|c.panel.electrical.low_battery()) {
                        self.rows[3].push_str(hud.text("LOW BATTERY","PODPĚTÍ BATERIE"));
                    } else if let Some(c)=d.t15 && c.panel.starting() {
                        let _=write!(self.rows[3],"{}   {:.0} s",hud.text("STARTING SYSTEMS","SPOUŠTĚNÍ ŘÍZENÍ"),c.panel.startup.boot_s.ceil());
                    } else if let Some(c)=d.t15 && c.panel.startup.pending_off {
                        let _=write!(self.rows[3],"{}   {:.0} s",hud.text("HEATERS COOLING","CHLAZENÍ TOPNIC"),c.panel.equipment.cooling_s.ceil());
                    } else if let Some(c)=d.t15 && c.panel.startup.held_s>0. {
                        let _=write!(self.rows[3],"{}   {:.1} / 5 s",hud.text("BATTERY","BATERIE"),c.panel.startup.held_s);
                    } else if let Some(c)=d.t15 && c.panel.interlocked() {
                        use sop_core::trams::t15::Supply;
                        self.rows[3].push_str(match c.panel.supply {
                            Supply::Disconnected=>hud.text("HOLD BATTERY ON FOR 5 s","BATERIE ZAP   DRŽTE 5 s"),
                            _ if c.panel.rescue_cutout=>hud.text("SELECT STANDBY THEN DRIVE","ZAPNUTO, POTOM TRAKCE"),
                            Supply::Off=>hud.text("SELECT STANDBY THEN DRIVE","ZAPNUTO, POTOM TRAKCE"),
                            _ if c.panel.drives.max_kmh()==0=>hud.text("NO ACTIVE MOTORS","VŠECHNY POHONY VYPNUTY"),
                            _ if c.panel.drives.needs_hp() && !c.panel.drives.hp_enabled()=>hud.text("STANDBY   F   HP1","ZAPNUTO   F   HP1"),
                            _ if !c.panel.equipment.powered()=>hud.text("CHECK COLLECTOR","ZKONTROLUJTE SBĚRAČ"),
                            Supply::Standby=>hud.text("ENABLE TRACTION","ZAPNĚTE TRAKCI"),
                            Supply::Traction if c.panel.point==0 && c.panel.point_left>0.=>hud.text("POINTS I   RELEASE","VÝHYBKA I   UVOLNI"),
                            Supply::Traction if c.panel.point!=0=>hud.text("POINTS","VÝHYBKA"),
                            _=>hud.text("CAB DOOR","DVEŘE KABINY"),
                        });
                    } else if run.held!=0 {
                        let _=write!(self.rows[3],"{} {}    {}",hud.text("DOOR","DVEŘE"),run.held.trailing_zeros()+1,hud.text("X RETRY","X OPAKOVAT"));
                    } else if run.obstructed != 0 {
                        let _ = write!(self.rows[3], "{} {}", hud.text("DOOR BLOCKED", "PŘEKÁŽKA VE DVEŘÍCH"), run.obstructed.trailing_zeros()+1);
                    } else if v.speed <= 0.1 && !d.doors && !d.locked && run.warning <= 0.
                        && run.caution == 0 && run.closing <= 0.
                        && self.obstruction.hint(&mut self.rows[3], v.id, cs) {
                        // Safety warnings above have priority over dispatch.
                    } else { self.rows[3].push_str(if run.warning > 0. || run.caution!=0 {hud.text("STAND CLEAR", "NEVYSTUPUJTE, NENASTUPUJTE")} else if run.closing > 0. {hud.text("CLOSING", "ZAVÍRÁNÍ")} else if d.doors {hud.text("X CLOSE DOORS","X ZAVŘÍT DVEŘE")}
                        else if v.speed == 0. && gap.abs() <= 9. && run.exchanged {hud.text("W DEPART   X REOPEN   E HAND OVER","W ODJET   X OTEVŘÍT   E PŘEDAT")}
                        else if d.t15.is_some_and(|c|c.panel.point_cooldown_s>0.) {hud.text("POINTS I   COOLING","VÝHYBKA I   OCHRANA")}
                        else if v.speed == 0. && gap.abs() <= 9. {hud.text("X OPEN DOORS   E HAND OVER","X OTEVŘÍT DVEŘE   E PŘEDAT")}
                        else {hud.text("W POWER   S BRAKE   Q BELL","W TAH   S BRZDA   Q ZVONEK")}); }
                    if let Some(c)=d.t15 && c.panel.drives.hp_enabled(){
                        let _=write!(self.rows[4],"HP1   {} km/h   {} {}",c.panel.drives.max_kmh(),hud.text("SERVED","ODBAVENO"),run.served);
                    }else{
                        let _=write!(self.rows[4],"{} {}    {} {}",hud.text("SERVED","ODBAVENO"),run.served,hud.text("MISSED","VYNECHÁNO"),run.missed);
                    }
                    if let Some(t)=o.service.trip().filter(|t|t.active_for(v.id)){
                        use sop_core::trams::line9::Phase;
                        let h=&line.halts[v.halt];
                        self.rows[1].clear();
                        self.rows[2].clear();
                        let _=write!(self.rows[1],"{:02}/38   {}   |   {:.0} km/h",t.position(),t.departure.direction.destination(),line.consist_limit(o.service.front(v))*3.6);
                        let m=t.calls[t.position()-1].minute;
                        let _=write!(self.rows[2],"{:02}:{:02}   {}",m/60,m%60,h.name);
                        if let Some(p)=&h.platform {let _=write!(self.rows[2]," {p}");}
                        let _=write!(self.rows[2],"   {gap:.0} m");
                        if t.phase==Phase::Ready {
                            self.rows[3].clear();
                            self.rows[3].push_str(hud.text("TERMINUS    E HAND OVER","KONEČNÁ    E PŘEDAT VŮZ"));
                        }
                        if !d.t15.is_some_and(|c|c.panel.drives.hp_enabled()){
                            self.rows[4].clear();
                            let ahead=t.delta(clock);
                            if t.halt==t.last && let Some(delta)=t.calls[t.position()-1].arrival_s {
                                let _=write!(self.rows[4],"{} {delta:+} s",hud.text("ARRIVAL","PŘÍJEZD"));
                            }else if v.speed==0. && gap.abs()<=9. {
                                if ahead<0 {
                                    let _=write!(self.rows[4],"{} {} s",hud.text("DEPART IN","ODJEZD ZA"),-ahead);
                                }else{
                                    let _=write!(self.rows[4],"{} {ahead:+} s",hud.text("DEPARTURE","ODJEZD"));
                                }
                            }else if let Some(dt)=t.last_delta_s {
                                let _=write!(self.rows[4],"{} {dt:+} s",hud.text("LAST DEP.","POSL. ODJ."));
                            }else{
                                let _=write!(self.rows[4],"{} {ahead:+} s",hud.text("DEPARTURE","ODJEZD"));
                            }
                            let _=write!(self.rows[4],"   {} {}    {} {}",hud.text("SERVED","ODBAVENO"),t.served,hud.text("MISSED","VYNECHÁNO"),t.missed);
                        }
                    }else if o.service.trip().is_some_and(|t|
                        t.tram==v.id && t.phase==sop_core::trams::line9::Phase::Overrun
                    ) {
                        // This is the next safe landing on the loop. Its
                        // timetable belongs to a different working.
                        let h=&line.halts[v.halt];
                        self.rows[1].clear();
                        self.rows[2].clear();
                        let _=write!(self.rows[1],"{}    |    {:.0} km/h",hud.text("MISSED TERMINUS","MINULI JSTE KONEČNOU"),line.consist_limit(o.service.front(v))*3.6);
                        let _=write!(self.rows[2],"{}",h.name);
                        if let Some(p)=&h.platform {let _=write!(self.rows[2]," {p}");}
                        let _=write!(self.rows[2],"   {gap:.0} m");
                        if gap.abs()>9. || v.speed>0. {
                            self.rows[4].clear();
                            self.rows[4].push_str(hud.text("HAND OVER AT THE NEXT STOP","PŘEDEJTE VŮZ V DALŠÍ ZASTÁVCE"));
                        }
                    }
                    // Leaving the pointer on a switch must not hide the
                    // booked departure or the outcome of the last stop.
                    if let Some(key)=self.hint.show(hover,clock) {
                        self.rows[5].push_str(crate::native_tram_labels::caption(key,hud,v.speed*3.6,d.t15.as_ref().map(|c|&c.panel)));
                    }else if d.doors && let Some(c)=d.t15.as_ref() {
                        let _=write!(self.rows[5],"{} {}   +{} / -{}",hud.text("ABOARD","VE VOZE"),c.load.aboard(),o.passengers.on,o.passengers.off);
                    }
                    let n=if self.rows[5].is_empty(){5}else{6};
                    return Some((&self.rows[..n],badges));
                }
                if let Some(mission) = mission {
                    // This is the actual mission runtime's card, including its
                    // once-only award/terminal note and J cancellation prompt.
                    for (row, source) in self.rows[CAB_ROWS..].iter_mut().zip(mission) {
                        row.push_str(source);
                    }
                    return Some((&self.rows,badges));
                }
                return Some((&self.rows[..12],badges));
            }
            let duty = self.duty_available() && hud.decision.is_none();
            self.rows[1].push_str(if duty && hud.touch {
                hud.text("SELECT A STOP OR START DUTY", "VYBERTE ZASTÁVKU NEBO NASTUPTE DO SLUŽBY")
            } else if duty && hud.pad {
                hud.text("DPAD UP/DOWN STOP   LB SPEED UP", "DPAD NAHORU/DOLŮ CÍL   LB ZRYCHLIT")
            } else if duty {
                hud.text("W / S DESTINATION   SHIFT SPEED UP WORLD", "W / S CÍL   SHIFT ZRYCHLIT SVĚT")
            } else if cs {
                "W / S CÍL   SHIFT ZRYCHLIT SVĚT   F PŘEVZÍT"
            } else {
                "W / S DESTINATION   SHIFT SPEED UP WORLD   F TAKE OVER"
            });
            let (next, n) = o.ride.upcoming(&o.service).ok()?;
            crate::native_bus_hud::departure::Journey {
                tram:true,waiting:o.ride.waiting,scale:o.ride.scale,
                at:line.halts.get(v.halt).filter(|_|v.dwell>0.).map(|s|s.name.as_str()),
                can_leave:o.can_leave().ok()?,requested:false,
                next:n>0 && o.ride.destination==Some(next[0]),
                destination:o.ride.destination.and_then(|i|line.halts.get(i)).map(|s|s.name.as_str()),
            }.draw(&mut self.rows,cs,hud.touch);
            self.rows[11].push_str(if cs{"SMĚR "}else{"TO "});
            self.rows[11].extend(o.service.headsign(v).chars().take(56));
            for (i, h) in next[..n].iter().enumerate() {
                self.rows[3 + i].push_str(if o.ride.destination == Some(*h) {
                    badges.select(3+i);
                    "> "
                } else {
                    "  "
                });
                for c in line.halts[*h].name.chars().take(58) {
                    self.rows[3 + i].push(c)
                }
            }
            if self.takeover.is_some()||self.takeover_requested.is_some(){self.rows[11].clear();self.rows[11].push_str(if cs{"ČEKÁNÍ NA ŘIDIČE"}else{"WAITING FOR THE DRIVER"});}
            if duty {
                let row = &mut self.rows[crate::native_transit_input::DUTY_ROW];
                row.clear();
                row.push_str(if hud.touch { "" } else if hud.pad { "DPAD> " } else { "J " });
                row.push_str(hud.text("START DUTY  /  9  ", "NASTOUPIT DO SLUŽBY  /  9  "));
                row.extend(o.service.headsign(v).chars().take(30));
            }
            hud.fare(&mut self.rows[9..11], &o.pid, true);
            if hud.decision.is_some() {
                self.rows[1].clear();
                self.rows[2].clear();
            }
        } else {
            let (_, h) = o.board.selected()?;
            for c in h.name.chars().take(58) {
                self.rows[1].push(c)
            }
            use crate::native_bus_hud::departure;
            if o.board.lettered() && let Some(p) = &h.platform {
                self.rows[1].push_str(" · ");
                self.rows[1].extend(p.chars().take(6));
            }
            if let Some(action) = door {
                self.rows[2].push_str(action);
            } else if !hud.touch || self.wait_scale>1.5 {
                departure::platform(&mut self.rows[2], cs, true, self.wait_scale, None);
            }
            if o.board.rows().is_empty() {
                self.rows[3].push_str(if cs { "DALŠÍ PŮLHODINU NEPŘIJEDE ŽÁDNÁ TRAMVAJ" } else { "NO TRAMS DUE IN THE NEXT HALF HOUR" });
            }
            for (i, r) in o.board.rows().iter().take(6).enumerate() {
                let _ = write!(
                    self.rows[3 + i],
                    "{} {}  ",
                    if r.mine { ">" } else { " " },
                    o.service.lines()[r.route].reference,
                );
                let line = &o.service.lines()[r.route];
                badges.tram(i,&line.reference,line.colour.as_deref(),r.mine);
                let halt = &line.halts[r.halt];
                let row = &mut self.rows[3 + i];
                if r.lettered && let Some(p) = &halt.platform {
                    row.extend(p.chars().take(6));
                    row.push(' ');
                }
                let eta=row.len();
                departure::append(row, cs, r.here, r.eta);
                row.push(' ');
                badges.timing(i,eta,row.len());
                row.extend(line.headsign(halt.station).chars().take(32));
                if let Some(v) = o.service.actor(r.tram) {
                    departure::delay(row, cs, v.late);
                }
            }
            // Only advertise the car whose open doorway currently owns E.
            // A second tram, parcel or nearer bus can have priority here.
            if platform_duty {
                self.rows[9].push_str(if hud.touch {
                    hud.text("15T  /  START DUTY AFTER BOARDING", "15T  /  PO NÁSTUPU LZE ŘÍDIT LINKU 9")
                } else if hud.pad {
                    hud.text("15T  /  DPAD> START DUTY AFTER BOARDING", "15T  /  PO NÁSTUPU DPAD> DO SLUŽBY")
                } else {
                    hud.text("15T  /  J START DUTY AFTER BOARDING", "15T  /  PO NÁSTUPU J DO SLUŽBY")
                });
            }
            if let Some(board)=board {
                let mine=o.board.rows().iter().take(6).position(|r|r.mine);
                let n=board.apply(&mut self.rows[..12],cs,mine);
                return Some((&self.rows[..n],badges));
            }
        }
        Some((&self.rows[..12],badges))
    }
    /// Buses, ferries and funiculars report the same clock. Reading it
    /// does not require serialising the tram fleet or the cab three times.
    pub(super) fn time_status(&self) -> serde_json::Value {
        #[cfg(feature="rapier-physics")] let fixed_remainder=Some(self.fixed_clock.remainder());
        #[cfg(not(feature="rapier-physics"))] let fixed_remainder:Option<f64>=None;
        serde_json::json!({"real_frames":self.completed_frames,"world_steps":self.completed_world_steps,"world_time":self.completed_world_time,"fixed_remainder_s":fixed_remainder,"pending":self.frame.as_ref().map(|f|serde_json::json!({"real_dt":f.steps.real_dt,"weather_dt":f.weather_dt,"scale":f.steps.scale,"steps":f.steps.count,"completed":f.next,"dt":f.steps.dt}))})
    }
    pub fn status(&self, renderer: Option<&sop_render::Renderer>) -> serde_json::Value {
        self.command_status(renderer, false)
    }
    fn command_status(&self, renderer: Option<&sop_render::Renderer>, brief: bool) -> serde_json::Value {
        let mut status = serde_json::json!({"profile":"native_known_all_source_tram_services","epoch":self.epoch,"preparing":self.pending.is_some(),"ready":self.requested_ready(),"hold":self.hold,"error":self.error,"gpu_error":self.gpu_error,"cpu_compact":self.cpu_compact,"cpu_credit_bytes":self.cpu.as_ref().map(TemporaryCpu::bytes),"time":self.time_status(),"assets":self.prepared.as_ref().map(|p|p.models.readiness()),"takeover_pending":self.takeover.is_some()||self.takeover_requested.is_some(),"render":renderer.and_then(|r|r.trams_status()),"required_gaps":["manual_F_device_acceptance","global_circulation_density","rapier_tram_interoperability_acceptance"]});
        status["runtime"] = self.owner.as_ref().map(|owner| {
            let mut runtime = if brief { owner.command_status(true) } else { owner.status() };
            runtime["wait_scale"] = self.wait_scale.into();
            runtime["result_page"] = self.debrief.page().into();
            runtime["obstruction"] = self.obstruction.status();
            runtime
        }).into();
        status
    }
}
impl App {
    /// One actual real-frame credit; partial readiness retains its remaining
    /// world prefix and controls without replaying Wallet/PID/input edges.
    pub(super) fn tick_tram_frame(&mut self, real_dt: f64) -> Result<bool> {
        let _cpu_phase = crate::native_cpu_phase("tram_frame");
        if self.tram_service.takeover.is_some()&&!self.finish_tram_takeover()?{self.tram_service.hold=Some("actual_tram_driver_preparing");return Ok(false);}
        #[cfg(feature="rapier-physics")]
        if self.options.rapier_r2&&self.game.paused{self.tram_service.fixed_clock.discard();}
        if let Some(error) = &self.tram_service.error {
            anyhow::bail!("tram service: {error}")
        }
        if let Some(e)=&self.ferries.error{anyhow::bail!("ferry service: {e}")}
        if let Some(e)=&self.funicular.error{anyhow::bail!("funicular service: {e}")}
        if self.bus_service.error.is_some(){anyhow::bail!("bus service: {:?}",self.bus_service.error);}
        // The schedule needs the actual services. Their renderers validate
        // the model banks on publication and again when drawing the picture.
        if self.options.boats && self.boats.owner.is_none()
            || self.options.ferries && self.ferries.owner.is_none()
            || self.options.funiculars && self.funicular.prepared.is_none()
            || self.options.trams && !self.tram_service.requested_ready()
            || self.options.buses && !self.bus_service.ready()
        {
            self.tram_service.hold = Some("transit_owners");
            return Ok(false);
        }
        if !self.resume_surface_exit()? {
            self.tram_service.hold=Some("surface_landing_preparing");
            return Ok(false);
        }
        if !self.resume_air_seat()? {
            self.tram_service.hold = Some("aircraft_seat_preparing");
            return Ok(false);
        }
        if !self.resume_boat_exit()? {
            self.tram_service.hold = Some("boat_exit_support_preparing");
            return Ok(false);
        }
        if !self.resume_shore_exit()? {
            self.tram_service.hold=Some("shore_exit_support_preparing");
            return Ok(false);
        }
        let (Some(stream), Some(mvp)) = (&self.streaming, &self.mvp) else {
            return Ok(false);
        };
        let at = crate::native_traffic::population_point(&self.game, self.player_air.current().map(|(_,air)|air.point));
        stream.coverage.around(at, 330., &mut self.city_nearby)?;
        if self.traffic_signals.source().is_none()
            || stream.navigation.near(&self.city_nearby).is_err()
        {
            self.tram_service.hold = Some("city_preparing");
            return Ok(false);
        }
        if self.city_continuation.is_none()&&!self.game.paused
            && !self.game.step_ready_with_options(
                &GroundView::new(&mvp.world, Some(stream)),
                real_dt.min(1. / 60.),
                self.play_options(),
            )
        {
            return Ok(false);
        }
        if self.options.trams&&self.contact_record.is_none(){
            if !stream.navigation.city_hold_ready(){self.tram_service.hold=Some("tram_door_continuation_credit");return Ok(false);}
            self.contact_record=match stream.navigation.drive.budget().reserve_memory(native_city_continuation::contact_record_bytes()){Ok(credit)=>Some(credit),Err(_)=>{self.tram_service.hold=Some("tram_door_continuation_credit");return Ok(false);}};
        }
        if self.tram_service.frame.is_none() {
            anyhow::ensure!(
                self.tram_service.completed_frames < u64::MAX,
                "tram real frame counter"
            );
            // Sample once before taxi.update and BusRide.watch. A waiting
            // line can need a road tile outside the player's 330 m query.
            if self.game.paused && self.tram_service.sampled.is_some() {
                return Ok(true);
            }
            let mut sample = if let Some(sample) = self.tram_service.sampled.take() {
                sample
            } else {
                let dt = if self.game.paused { 0. } else { real_dt };
                self.begin_passenger_frame(dt)?;
                let board_at = [self.game.walker.x, self.game.walker.y];
                let eligible = crate::native_transit_input::sample_board(
                    &self.game, self.tram_service.active(), self.player_air.active(),
                );
                if let Some(owner) = self.tram_service.owner.as_mut() {
                    owner.board.update(&owner.service, dt, board_at, eligible)?;
                }
                let tram = self.tram_service.owner.as_ref().is_some_and(|o| o.board.selected().is_some());
                BoardFrame {
                    real_dt,
                    coming: self.taxi.coming(),
                    movement: crate::native_transit_input::wait_movement(
                        &self.game, self.input, self.transit_on_foot(),
                    ),
                    held: crate::native_transit_input::wait_held(
                        self.input.handbrake, self.keys.contains(&KeyCode::Space)||self.street_touch.waiting(), self.game.walker.flight.is_some(),
                    ),
                    search: self.bus_board_frame(dt, board_at, eligible && !tram)?,
                    input: sample_controls(&mut self.input),
                }
            };
            if let Some(search) = &mut sample.search {
                let bus = self.bus_service.owner.as_mut().context("waiting bus owner")?;
                let traffic = self.city_traffic.as_ref().context("waiting bus traffic")?;
                let stream = self.streaming.as_ref().context("waiting bus stream")?;
                let world = GroundView::new(&self.mvp.as_ref().unwrap().world, Some(stream));
                if !bus.poll_waiting(search, traffic, &stream.navigation, &stream.coverage,
                    &world, &mut || self.random.draw())? {
                    self.tram_service.hold = Some("waiting_road_metadata");
                    self.tram_service.sampled = Some(sample);
                    return Ok(false);
                }
                sample.search = None;
            }
            let BoardFrame { real_dt, coming, movement, held, mut input, .. } = sample;
            let dt = if self.game.paused { 0. } else { real_dt };
            let mut ahead=crate::streaming::PassengerAhead::default();
            let taxi_scale=self.taxi_frame(dt,input.run,&mut ahead)?;
            if self.taxi.preparing() || self.taxi.landing_pending(){
                self.tram_service.sampled = Some(sample);
                self.tram_service.hold=Some(if self.taxi.landing_pending() { "taxi_landing_support" } else { "taxi_spawn_support" });
                return Ok(false);
            }
            if self.taxi.riding() { input.jump = false; }
            let stream=self.streaming.as_ref().unwrap();
            let world=GroundView::new(&self.mvp.as_ref().unwrap().world,Some(stream));
            let tram_steps=if let Some(owner)=self.tram_service.owner.as_mut(){
            owner.frame_steps(
                real_dt,
                self.game.paused,
                input.run,
                &mut |p| Ok(ahead.probe(&stream.coverage,p,||world.ready(p[0],p[1])).unwrap_or(false)),
            )?
            }else{sop_core::trams::WorldSteps::new(real_dt,1.,self.game.paused)?};
            let bus_steps=self.bus_begin_frame(real_dt,input.run,&mut ahead)?;
            self.streaming.as_mut().unwrap().passenger_path(ahead);
            let tram_eta = self.tram_service.owner.as_ref()
                .and_then(|o| o.board.selected().map(|_| o.board.mine));
            let board_eta = tram_eta.or_else(|| self.bus_service.owner.as_ref()
                .and_then(crate::native_bus_passenger::board_eta));
            let (scale, waiting) = crate::native_transit_input::wait_frame(
                self.tram_service.wait_scale, dt, board_eta, coming, held, movement,
            );
            // Source freezes this decision across all substeps, including
            // when a held world prefix outlives the original Space press.
            self.tram_service.wait_scale = scale;
            self.tram_service.waiting_for_tram = waiting && tram_eta.is_some();
            let steps = if self.tram_service.active() {
                tram_steps
            } else if let Some(scale) = taxi_scale {
                sop_core::trams::WorldSteps::new(real_dt, scale, self.game.paused)?
            } else if let Some(steps) = bus_steps {
                steps
            } else {
                sop_core::trams::WorldSteps::new(real_dt, self.tram_service.wait_scale, self.game.paused)?
            };
            let steps=self.funicular_frame_steps(real_dt,input.run,steps)?;
            let steps=self.ferry_frame_steps(real_dt,input.run,steps)?;
            // main.ts samples CrashCam after choosing the ride scale. Advance
            // only on admission, once across all retained city continuations.
            let weather_dt = steps.real_dt * steps.scale;
            #[cfg(feature="rapier-physics")]
            let (steps, weather_dt) = if self.options.rapier_r2 && steps.real_dt > 0. {
                self.crash_scale = self.crash_step(steps.real_dt);
                self.tram_service.fixed_clock.admit(steps, self.crash_scale)?
            } else {
                (steps, weather_dt)
            };
            self.tram_service.frame = Some(TransitFrame {
                weather_dt,
                steps,
                next: 0,
                input,
            });
        }
        if self.game.paused
            && self
                .tram_service
                .frame
                .as_ref()
                .is_some_and(|f| f.next < f.steps.count)
        {
            return Ok(true);
        }
        if self.tram_service.exit.is_some_and(|p|p.before_steps()){
            self.tram_service.hold=Some("bus_landing_preparing");
            return Ok(false);
        }
        let mut frame = self.tram_service.frame.take().unwrap();
        while frame.next < frame.steps.count {
            if self.city_continuation.is_none()&&self.boats.active(){let world=GroundView::new(&self.mvp.as_ref().context("boat world")?.world,self.streaming.as_ref());if !self.boats.ride_ready(frame.steps.dt,&world)?{self.tram_service.frame=Some(frame);self.tram_service.hold=Some("boat_support_preparing");return Ok(false);}}
            if self.city_continuation.is_none()&&self.ferries.active(){let world=GroundView::new(&self.mvp.as_ref().context("ferry world")?.world,self.streaming.as_ref());if !self.ferries.ride_ready(self.progress.clock.t,self.progress.season_day,frame.steps.dt,&world)?{self.tram_service.frame=Some(frame);self.tram_service.hold=Some("ferry_support_preparing");return Ok(false);}}
            if self.city_continuation.is_none()&&self.funicular.active(){let world=GroundView::new(&self.mvp.as_ref().context("funicular world")?.world,self.streaming.as_ref());if !self.funicular.ride_ready(self.progress.clock.t,frame.steps.dt,&world){self.tram_service.frame=Some(frame);self.tram_service.hold=Some("funicular_support_preparing");return Ok(false);}}
            anyhow::ensure!(
                self.tram_service.completed_world_steps < u64::MAX,
                "tram world step counter"
            );
            if let Some(owner)=&mut self.tram_service.owner{owner.service.reserve_manual_steps()?;}
            // The rail mover may cross a streamed tile boundary during a scaled
            // frame. Certify the Source acceleration-bound next centre before
            // advancing the common Clock; no invented support or large step.
            if self.city_continuation.is_none()&&let Some(owner) = self.tram_service.owner.as_ref().filter(|o| o.active()) {
                let actor = owner.ride.actual(&owner.service)?;
                let next = owner.service.path_at(actor,actor.station+(actor.speed+1.25*frame.steps.dt)*frame.steps.dt);
                let world = GroundView::new(
                    &self.mvp.as_ref().context("tram world")?.world,
                    self.streaming.as_ref(),
                );
                if !world.ready(next.x, next.y) {
                    self.tram_service.frame = Some(frame);
                    self.tram_service.hold = Some("ride_support_preparing");
                    return Ok(false);
                }
            }
            let input = self.input;
            self.input = frame.input;
            self.tram_service.world_step = true;
            let result = self.tick_world_step(frame.steps.dt);
            self.tram_service.world_step = false;
            self.input = input;
            match result {
                Ok(true) => {
                    frame.next += 1;
                    frame.input.jump = false;
                    self.tram_service.completed_world_steps += 1;
                    self.tram_service.completed_world_time += frame.steps.dt;
                }
                Ok(false) => {
                    self.tram_service.frame = Some(frame);
                    self.tram_service.hold = Some("world_preparing");
                    return Ok(false);
                }
                Err(error) => return Err(error),
            }
        }
        self.update_weather_conditions(frame.weather_dt, frame.steps.real_dt)?;
        self.weather.borrow_mut().advance_ride(frame.steps.real_dt, frame.steps.scale)?;
        // main.ts checks the wallet after the last scaled step, before
        // ride.watch or inspections, including on foot and in a driver's cab.
        if !self.game.paused { self.progress.observe_ticket(); }
        if let Some(owner) = &mut self.tram_service.owner {
            owner.finish_real_frame(frame.steps.real_dt)?;
        }
        self.finish_tram_frame()?;
        if self.tram_service.takeover_requested.is_some(){self.tram_takeover()?;}
        self.finish_bus_frame()?;
        self.finish_funicular_frame()?;self.finish_ferry_frame()?;
        // Use the original unscaled frame, including after a streaming
        // continuation. Never tick spatial refresh once per substep.
        self.finish_spatial_frame(frame.steps.real_dt)?;
        self.finish_water_frame(frame.steps.real_dt * frame.steps.scale);
        self.finish_horn_frame(frame.steps.real_dt)?;
        // main.ts decrements bannerT after the last world event. A retained
        // frame, including a fast ride, consumes its unscaled time once.
        // Source blinkers read the preceding directions. The satnav itself
        // observes the final actor once, after bannerT and the whole ride.
        self.step_navigation_indicators(frame.steps.real_dt);
        self.ticket_notice.advance(frame.steps.real_dt);
        self.step_district(frame.steps.real_dt);
        self.update_satnav(frame.steps.real_dt);
        self.tram_service.completed_frames += 1;
        self.tram_service.hold = None;
        Ok(true)
    }

    pub(super) fn tram_interact(&mut self) -> Result<bool> {
        if !self.options.trams
            || self.game.paused
            || self.game.driving
            || self.game.boarding.active()
            || self.police.active() || self.taxi.riding() || self.bus_service.active() || (self.funicular.active()||self.ferries.active()||self.boats.active())
        {
            return Ok(false);
        }
        if self.tram_service.active() {
            let id=self.tram_service.owner.as_ref().unwrap().ride.vehicle.context("tram passenger identity")?;
            let owner = self.tram_service.owner.as_ref().unwrap();
            let actor = owner.ride.actual(&owner.service)?;
            if actor.on_duty() && !owner.can_leave()? {
                return Ok(true);
            }
            if self.defer_surface_action(native_surface_exit::Action::Tram(id,true)){return Ok(true);}
            if self.tram_service.owner.as_ref().unwrap().can_leave()? {
                self.tram_alight(true)?;
            } else {
                self.tram_service.owner.as_mut().unwrap().request_stop()?;
            }
            return Ok(true);
        }
        if !crate::native_interaction::street_level(&self.game) {
            return Ok(false);
        }
        let Some(id) = self
            .tram_service
            .owner
            .as_ref()
            .and_then(|o| o.boardable(&self.game))
        else {
            return Ok(false);
        };
        let Some(permit) = self.reserve_inspector_trip()? else {
            self.tram_service.hold = Some("inspector_preparing");
            return Ok(true);
        };
        let held_ticket = self.progress.wallet.held().is_some();
        let owner = self.tram_service.owner.as_mut().unwrap();
        if let Err(e) = owner.board(
            &self.gpu.as_ref().context("tram renderer")?.renderer,
            &self.game,
            id,
            &mut self.progress.wallet,
            self.progress.clock.t,
        ) {
            self.police.inspector.as_mut().unwrap().cancel_trip();
            return Err(e);
        }
        self.statistics.did(crate::native_statistics::Event::Tram);
        self.tram_service.permit = Some(permit);
        self.tram_service.ride_at = None;
        self.pointer.invalidate();
        self.tram_service.ticket_was = self.progress.wallet.has_ticket(self.progress.clock.t);
        if held_ticket && self.progress.wallet.held().is_none() {
            self.progress.ticket_capture = sop_app::persistence::live::TicketCapture::Expired;
        }
        self.input.jump = false;
        self.game.walker.vx = 0.;
        self.game.walker.vy = 0.;
        self.native_follow
            .reset()
            .map_err(|e| anyhow::anyhow!("tram camera reset: {e:?}"))?;
        self.eye_camera = Default::default();
        Ok(true)
    }
    pub(super) fn tram_alight(&mut self, manual_exit: bool) -> Result<bool> {
        let Some(owner) = self.tram_service.owner.as_ref().filter(|o| o.active()) else {
            return Ok(false);
        };
        let exit = owner.exit_point()?;
        let mvp = self.mvp.as_ref().context("tram landing world")?;
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        let run = self
            .police
            .inspector
            .as_ref()
            .is_some_and(|i| i.core.phase == sop_core::inspector::Phase::Decide);
        let actor = owner.ride.actual(&owner.service)?;
        let Some(point)=native_surface_exit::landing(&mut self.tram_service.exit,
            native_surface_exit::Action::Tram(actor.id,manual_exit),&world,[exit.x,exit.y],exit.angle,run)?
            else{return Ok(false);};
        let fall = native_tram_exit::Fall::prepare(manual_exit && owner.driving(), actor.speed, exit.angle)?
            .map(|hit| crate::native_foot_injury::preflight(self).map(|admission| (hit, admission))).transpose()?;
        let landing = native_tram_service::Landing {
            tram: actor.id,
            route: actor.line,
            halt: actor.halt,
            exit: [exit.x, exit.y],
            point,
        };
        let owner = self.tram_service.owner.as_mut().unwrap();
        if let Some(crowd)=&mut self.city_crowd{owner.passengers.close(&mut owner.service,crowd)?;}
        owner.leave()?;
        self.horn_gameplay.release();
        owner.last_landing = Some(landing);
        self.game.walker.x = point[0];
        self.game.walker.y = point[1];
        self.game.walker.h = exit.angle;
        self.game.walker.vx = 0.;
        self.game.walker.vy = 0.;
        self.game.walker_support.track(&world, point[0], point[1]);
        self.tram_service.ride_at = None;
        self.tram_service.permit = None;
        if let Some((fall, admission)) = fall {
            fall.apply(self, admission)?;
        }
        if run && !self.progress.health.dead() {
            self.inspector_step_transit(0., false, true)?;
        }
        if let Some(i) = &mut self.police.inspector {
            i.cancel_trip();
        }
        self.native_follow
            .reset()
            .map_err(|e| anyhow::anyhow!("tram camera reset: {e:?}"))?;
        self.eye_camera = Default::default();
        Ok(true)
    }
    pub(super) fn tram_interrupt(&mut self) {
        self.tram_service.exit=None;self.funicular.exit_request=None;
        if self.tram_service.driving(){self.horn_gameplay.release();}
        self.boats.reset_scene(self.scene_epoch);
        if self.ferries.active(){self.ferries.reset_scene(self.scene_epoch);self.game.walker.perch=0.;}
        self.cancel_tram_takeover();
        if let (Some(owner),Some(crowd))=(&mut self.tram_service.owner,&mut self.city_crowd)&&let Err(e)=owner.passengers.close(&mut owner.service,crowd){self.tram_service.error=Some(format!("{e:#}"));}
        self.funicular.owner.leave();self.funicular.pid.leave();self.funicular.permit=None;
        if let Err(error)=self.bus_interrupt(){self.bus_service.error=Some(format!("{error:#}"));}
        if let Some(o) = &mut self.tram_service.owner {
            o.interrupted()
        }
        self.tram_service.permit = None;
        self.tram_service.ride_at = None;
        if let Some(i) = &mut self.police.inspector {
            i.cancel_trip();
        }
    }
    fn finish_tram_frame(&mut self) -> Result<()> {
        let Some(owner) = self.tram_service.owner.as_mut().filter(|o| o.active()) else {
            self.tram_service.ride_at = None;
            return Ok(());
        };
        anyhow::ensure!(owner.epoch()==self.scene_epoch,"actual tram passenger frame epoch");
        let inspector=&mut self.police.inspector;let permit=&self.tram_service.permit;
        let epoch=u64::from(self.scene_epoch);let point=[self.game.walker.x,self.game.walker.y];
        let mut inspect=|roll:Option<f64>|->Result<bool>{
            if let Some(roll)=roll{
                let permit=permit.as_ref().context("actual tram inspector reservation")?;
                inspector.as_mut().context("actual tram inspector owner")?.start_tram(permit,epoch,point,roll)?;
            }
            Ok(inspector.as_ref().is_some_and(|i|i.core.phase==sop_core::inspector::Phase::Decide&&i.core.place==sop_core::inspector::Where::Tram))
        };
        let alight=sop_app::tram_passenger::Frame{service:&mut owner.service,ride:&owner.ride,pid:&mut owner.pid,ticket_was:&mut self.tram_service.ticket_was,ride_at:&mut self.tram_service.ride_at,ticket_capture:&mut self.progress.ticket_capture}
            .finish(&mut self.progress.wallet,self.progress.clock.t,&mut||self.transit_random.check(),Some(&mut inspect))?;
        if alight {
            self.tram_alight(false)?;
        }
        Ok(())
    }
    pub(super) fn tram_command(&mut self, key: sop_app::mvp::TramKey) -> Result<()> {
        anyhow::ensure!(
            self.options.trams
                && !self.game.paused
                && self.city_continuation.is_none()&&self.tram_service.takeover.is_none()
                && !self.menu_loading
                && self.pending_restore.is_none()
                && !self.photo.active()
                && !self.metro_trip.active()
                && !self.navigation_map.active()
                && !self.controls_help.is_open()
                && !self.pause_menu.is_open()
                && !self.audio_settings.is_open()
                && !self.first_person_settings.is_open()
                && !self.saved_games.is_open()
                && !self.transfer.is_open()
                && !self.missions.as_ref().is_some_and(|m| m.dialog_active()),
            "Tram controls are unavailable during another operation"
        );
        use sop_app::mvp::TramKey;
        if matches!(key,TramKey::Left|TramKey::Straight|TramKey::Right) {
            let retained = self.profile_frame_pending();
            let owner = self.tram_service.owner.as_mut().context("actual driven tram")?;
            let id = owner.ride.vehicle.context("actual driven tram rider")?;
            let driver = owner.service.actor_mut(id).and_then(|v|v.manual.as_mut()).context("actual manual track")?;
            let turn = match key { TramKey::Left => 1, TramKey::Right => -1, _ => 0 };
            if retained {
                if let Some(node) = driver.options.iter().find(|o| o.turn == turn).map(|o| o.node) {
                    self.retain_turn(id, turn, node)?;
                }
            } else {
                driver.choose(turn);
            }
            return Ok(());
        }
        let code = match key {
            TramKey::Duty=>KeyCode::KeyJ,TramKey::Takeover=>KeyCode::KeyF,TramKey::Doors=>KeyCode::KeyX,TramKey::Bell=>KeyCode::KeyQ,
            TramKey::Left|TramKey::Straight|TramKey::Right=>unreachable!(),
            TramKey::Interact => KeyCode::KeyE,
            TramKey::Ticket => KeyCode::KeyB,
            TramKey::Next => KeyCode::KeyS,
            TramKey::Previous => KeyCode::KeyW,
            TramKey::Ticket30 => KeyCode::Digit1,
            TramKey::Ticket90 => KeyCode::Digit2,
            TramKey::TicketDay => KeyCode::Digit3,
            TramKey::TicketThreeDays => KeyCode::Digit4,
        };
        let handled = if matches!(key, TramKey::Interact) {
            self.tram_interact()?
        } else {
            self.tram_key(code)?
        };
        // A Bell command is a single ring. Held input uses Horn on/off.
        if handled && matches!(key,TramKey::Bell) {self.frame_edges.release_bells();self.horn_gameplay.release();}
        anyhow::ensure!(handled, "No tram action is available here");
        Ok(())
    }
    pub(super) fn tram_inspection_decision(&self) -> bool {
        self.police.inspector.as_ref().is_some_and(|i| i.core.phase == sop_core::inspector::Phase::Decide)
    }
    pub(super) fn tram_key(&mut self, key: KeyCode) -> Result<bool> {
        if !self.tram_service.active() {
            return Ok(key == KeyCode::Space && self.game.walker.flight.is_none()
                && self
                    .tram_service
                    .owner
                    .as_ref()
                    .is_some_and(|o| o.board.selected().is_some()));
        }
        if self.tram_service.takeover.is_some(){return Ok(true);}
        if key == KeyCode::KeyJ && self.tram_service.duty_available() {
            if self.profile_frame_pending() || self.tram_inspection_decision() { return Ok(false); }
            let stream = self.streaming.as_ref().context("tram relief navigation")?;
            self.tram_service.owner.as_mut().unwrap().start_duty(stream.navigation.drive.budget())?;
            self.tram_service.permit = None;
            self.tram_service.ride_at = None;
            if let Some(i) = &mut self.police.inspector { i.cancel_trip(); }
            self.native_follow.reset().map_err(|e| anyhow::anyhow!("tram relief camera: {e:?}"))?;
            return Ok(true);
        }
        if key==KeyCode::KeyF{return self.tram_takeover();}
        if self.tram_service.owner.as_ref().is_some_and(|o|o.driving()){
            return self.tram_driver_key(key);
        }
        if let Some(step)=crate::native_transit_input::stop_step(key) {
            if self.profile_frame_pending() { return self.retain_stop(crate::native_fares::Seat::Tram, key); }
            self.tram_service.owner.as_mut().unwrap().pick(step)?;
            return Ok(true);
        }
        match key {
            KeyCode::KeyE => {
                self.tram_interact()?;
            }
            KeyCode::KeyB | KeyCode::Digit1 | KeyCode::Digit2 | KeyCode::Digit3 | KeyCode::Digit4 =>
                return self.seat_fare(crate::native_fares::Seat::Tram, key),
            KeyCode::Space | KeyCode::KeyR => {}
            _ => return Ok(false),
        }
        Ok(true)
    }
    pub(super) fn prepare_tram_service(&mut self) -> Result<()> {
        if !self.options.trams {
            return Ok(());
        }
        let startup_pending = self.startup_pending();
        let Some(stream) = &mut self.streaming else {
            return Ok(());
        };
        if let Some(work) = self.tram_service.request(
            &stream.cache,
            stream.navigation.drive.budget(),
            stream.index(),
            self.scene_epoch,
        )? {
            let proxy = self.proxy.clone();
            let handle = self.runtime.handle().clone();
            let data = self.options.data.clone();
            let assets = self.options.assets.clone();
            let cache = self
                .options
                .tram_model_cache
                .clone()
                .context("tram model cache absent")?;
            self.runtime.spawn_blocking(move || {
                let done = work.run(data, assets, cache, handle);
                let _ = proxy.send_event(Event::TramServicePrepared(Box::new(done)));
            });
        }
        let Some(prepared) = &self.tram_service.prepared else {
            return Ok(());
        };
        if !prepared.service.owns_map(stream.index())||!prepared.service.cache_owned_by(&stream.cache) {
            return Ok(());
        }
        let Some(gpu) = &mut self.gpu else {
            return Ok(());
        };
        let ready = gpu.renderer.trams_admission(&prepared.models).is_ok();
        if !ready
            && !self
                .tram_service
                .gpu_attempt
                .as_ref()
                .is_some_and(|s| s.current(&gpu.renderer))
        {
            if gpu.service_candidate_credit[3].is_none(){
                let quote=native_service_gpu::Quote::trams(&gpu.renderer,&prepared.models)?;
                let Some(credit)=native_service_gpu::Credit::reserve(&mut stream.actor_funding(),quote)? else{return Ok(());};
                gpu.service_candidate_credit[3]=Some(credit);
            }
            gpu.service_candidate_credit[3].as_mut().expect("actual funded Tram candidate").begin(&gpu.renderer.device);
            self.tram_service.gpu_attempt = Some(gpu.renderer.owner_stamp());
            let result = self.runtime.block_on(async {
                let _phase = crate::native_cpu_phase("prepare_tram_gpu");
                let bank = gpu.renderer.prepare_trams(&prepared.models).await?;
                gpu.renderer.install_trams(bank, &prepared.models)
            });
            if result.is_ok(){
                self.runtime.block_on(gpu.renderer.wait_source_preparation())?;
                let actual=gpu.renderer.retained_tram_buffer_bytes()+gpu.renderer.retained_tram_texture_bytes();
                gpu.service_candidate_credit[3].as_mut().expect("actual funded Tram candidate").acknowledged(actual)?;
                gpu.service_credit[3]=gpu.service_candidate_credit[3].take();
            }
            self.tram_service.gpu_error = result.err().map(|e| format!("{e:#}"));
        }
        for row in &mut self.tram_service.rows {
            if row.capacity() < 256 {
                row.reserve(256 - row.len());
            }
        }
        if startup_pending
            || self.menu_loading
            || gpu.renderer.trams_admission(&prepared.models).is_err()
        {
            return Ok(());
        }
        if self.city_traffic.is_none() {
            let ids = match &self.city_ids {
                Some(ids) => ids.clone(),
                None => {
                    sop_core::city_identity::CityIds::new(stream.navigation.drive.budget(), 1024)?
                }
            };
            self.city_traffic = Some(native_traffic::NativeTraffic::new(
                &stream.navigation.drive,
                ids.clone(),
                Default::default(),
            )?);
            self.city_ids = Some(ids);
        }
        if self.city_motion.is_none() {
            self.city_motion = Some((
                native_motion::NativeMotion::with_storage(Default::default(), native_motion::MotionStorage::cache(&stream.cache,Default::default()).map_err(|e|anyhow::anyhow!("Motion CPU credit: {e:?}"))?)
                    .map_err(|e| anyhow::anyhow!("tram actual motion owner: {e:?}"))?,
                native_motion_bridge::NativeMotionBridge::new(stream.navigation.drive.budget())
                    .map_err(|e| anyhow::anyhow!("tram actual bridge owner: {e:?}"))?,
            ));
        }
        self.city_traffic
            .as_mut()
            .unwrap()
            .prepare_trams(stream.navigation.drive.budget())?;
        let motion=&mut self.city_motion.as_mut().unwrap().0;
        if self.options.rapier_r2{motion.prepare_rigid_trams(stream.navigation.drive.budget())}else{motion.prepare_trams(stream.navigation.drive.budget())}
            .map_err(|e| anyhow::anyhow!("tram contact reservation: {e:?}"))?;
        if self.tram_service.owner.is_none() {
            let budget = stream.navigation.drive.budget();
            let mut random = self.random;
            let owner = native_tram_service::State::new(
                self.scene_epoch,
                self.scene_epoch.max(1),
                prepared.service.clone(),
                prepared.models.clone(),
                budget,
                &self.progress.clock,
                &mut || random.draw(),
            )?;
            self.random = random;
            self.tram_service.owner = Some(owner);
            self.tram_service.hold = None;
        }
        if !self.tram_service.cpu_compact {
            let retained=prepared.retained_bytes()?.checked_sub(prepared.service.cache_owned_bytes()).context("tram separately paid catalogue invoice")?
                    + self
                        .tram_service
                        .owner
                        .as_ref()
                        .map_or(0, |o| o.retained_bytes())
                    + std::mem::size_of::<State>()
                    + self
                        .tram_service
                        .rows
                        .iter()
                        .map(String::capacity)
                        .sum::<usize>();
            // Prepay the bounded UTF-8 mission card before allocating it. The
            // retained rows reuse these buffers on every cab presentation.
            let old_capacity = self.tram_service.rows[CAB_ROWS..].iter()
                .map(String::capacity).sum::<usize>();
            let growth = self.tram_service.rows[CAB_ROWS..].iter()
                .map(|r| JOB_ROW_BYTES.saturating_sub(r.capacity())).sum::<usize>();
            let cpu = self.tram_service.cpu.as_mut().context("tram actual cold CPU credit absent")?;
            anyhow::ensure!(retained.checked_add(growth).is_some_and(|bytes| bytes <= cpu.bytes()), "tram job HUD exceeds actual cold CPU credit");
            for row in &mut self.tram_service.rows[CAB_ROWS..] {
                if row.capacity() < JOB_ROW_BYTES {
                    row.try_reserve_exact(JOB_ROW_BYTES - row.len())?;
                }
            }
            let retained = retained + self.tram_service.rows[CAB_ROWS..].iter()
                .map(String::capacity).sum::<usize>()
                - old_capacity;
            // GPU preparation and Source construction staging have finished.
            // Keep the SAME cache loan/identity and exact retained owners; a
            // second temporary reservation could block its own compaction.
            cpu.shrink_to(retained)?;
            self.tram_service.cpu_compact = true;
        }
        Ok(())
    }
    /// Cold assets and the actual adapter are ready before the unpublished
    /// Source scene's constructors consume their cloned SessionRandom.
    pub(super) fn tram_cold_ready(&self) -> bool {
        !self.options.trams
            || self
                .streaming
                .as_ref()
                .zip(self.tram_service.prepared.as_ref())
                .zip(self.gpu.as_ref())
                .is_some_and(|((stream, p), gpu)| {
                    p.service.owns_map(stream.index())&&p.service.cache_owned_by(&stream.cache)
                        && self.tram_service.error.is_none()
                        && gpu.renderer.trams_admission(&p.models).is_ok()
                })
    }
    pub(super) fn construct_tram_candidate(
        &self,
        epoch: u32,
        clock: &sop_core::clock::Clock,
        random: &mut sop_core::random::SessionRandom,
    ) -> Result<Option<Candidate>> {
        if !self.options.trams {
            return Ok(None);
        }
        anyhow::ensure!(
            self.tram_cold_ready(),
            "actual tram cold admission unavailable"
        );
        let p = self.tram_service.prepared.as_ref().unwrap();
        let stream = self.streaming.as_ref().unwrap();
        // A menu candidate coexists with the live fleet until exact save publication.
        let staging = if self.tram_service.owner.is_some() {
            Some(
                stream
                    .cache
                    .reserve_temporary_cpu(native_tram_service::RUNTIME_STAGING_BYTES)
                    .context("tram candidate CPU budget unavailable")?,
            )
        } else {
            None
        };
        Ok(Some(Candidate::new(
            staging,
            stream.navigation.drive.budget(),
            || {
                let mut owner=native_tram_service::State::new(
                    epoch,
                    epoch.max(1),
                    p.service.clone(),
                    p.models.clone(),
                    stream.navigation.drive.budget(),
                    clock,
                    &mut || random.draw(),
                )?;
                if self.start.released && self.cold_startup.is_some()
                    && let Some(dep)=self.start.pending.and_then(|c|c.departure) {
                    owner.service.dispatch_line9(dep,&mut owner.ride,&owner.net,stream.navigation.drive.budget())?;
                }
                Ok(owner)
            },
        )?))
    }
    pub(super) fn line9_session(&self)->bool {
        self.start.pending.is_some_and(|c|c.departure.is_some())
            || self.tram_service.owner.as_ref().is_some_and(|o|o.service.trip().is_some())
    }
    pub(super) fn tram_status(&self) -> serde_json::Value {
        self.tram_command_status(false)
    }
    pub(super) fn tram_command_status(&self, brief: bool) -> serde_json::Value {
        let renderer = self.gpu.as_ref().map(|g| &g.renderer);
        let mut status = if brief {
            self.tram_service.command_status(renderer, true)
        } else {
            self.tram_service.status(renderer)
        };
        status["requested"] = self.options.trams.into();
        let q=self.graphics_settings.inputs().street;
        status["source_detail_policy"]=serde_json::json!({"few_reach":q.few_reach,"enter_m":57.*q.few_reach,"keep_m":68.*q.few_reach});
        status["boardable"] = self
            .tram_service
            .owner
            .as_ref()
            .and_then(|o| o.boardable(&self.game))
            .map(|i| i.0)
            .into();
        status
    }
}

pub(super) fn refresh(
    owner: Option<&mut native_tram_service::State>,
    renderer: &mut sop_render::Renderer,
    world: &impl Ground,
    view: ([f64;2],f64),
    detail: bool,
    few_reach:f64,
    dt: f64,
    clock: f64,
) -> Result<()> {
    let Some(owner) = owner else { return Ok(()) };
    if renderer.trams_admission(&owner.models).is_ok() {
        owner.pictures.update(
            renderer,
            &owner.models,
            &mut owner.service,
            world,
            view.0,
            view.1 + 150.,
            detail,
            few_reach,
            dt,
            clock,
        )?;
    }
    Ok(())
}
