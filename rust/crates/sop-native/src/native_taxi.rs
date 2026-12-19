//! Passenger taxi. The order lives on Traffic's original agent. Only the
//! passenger's choices, meter and real-frame timers belong to this host.
use crate::*;
use native_traffic::NativeTraffic;
use sop_core::{
    city_identity::CityActorId,
    network::DriveEdge,
    routing::{
        SearchLimits,
        taxi::{Pickup, Stop},
    },
    traffic::{Agent, SpawnCursor, SpawnKind, SpawnOutcome, SpawnProgress, SpawnSampler, taxi::Firm},
};

const PLACES: [(&str, f64, f64); 10] = [
    ("Old Town Square", 14.4196, 50.0880),
    ("Wenceslas Square", 14.4282, 50.0802),
    ("Main Station", 14.4350, 50.0835),
    ("Charles Square", 14.4185, 50.0760),
    ("Náměstí Míru", 14.4378, 50.0754),
    ("Anděl", 14.4036, 50.0712),
    ("Újezd", 14.4052, 50.0808),
    ("Prague Castle", 14.3975, 50.0898),
    ("Letná", 14.4250, 50.0975),
    ("Vyšehrad", 14.4200, 50.0650),
];
const PLACE_CS: [&str; 10] = [
    "Staroměstské náměstí",
    "Václavské náměstí",
    "Hlavní nádraží",
    "Karlovo náměstí",
    "Náměstí Míru",
    "Anděl",
    "Újezd",
    "Pražský hrad",
    "Letná",
    "Vyšehrad",
];

fn place_name(index: usize, cs: bool) -> &'static str {
    if cs { PLACE_CS[index] } else { PLACES[index].0 }
}

#[derive(Default, Clone, Copy)]
enum Notice {
    #[default]
    None,
    Need(u32),
    NoStreet,
    Busy,
    NoPassing,
    NoRoute,
    Cancelled,
    Crash,
    Accident,
    Broke,
    Timeout,
    Away,
    Arrived,
}

impl Notice {
    // Keep the cause through cold landing support and language switches.
    fn write(self, row: &mut String, paid: Option<(Firm, f64)>, cs: bool) {
        use std::fmt::Write;
        if let Some((firm, amount)) = paid {
            let name = match firm {
                Firm::Street => {
                    if cs {
                        "Pouliční taxi"
                    } else {
                        "Street taxi"
                    }
                }
                Firm::Zipp => "Zipp",
                Firm::Hopla => "Hopla",
            };
            let _ = write!(row, "{name}   {}",sop_core::money::kc(amount,cs));
            if !matches!(self, Self::None) {
                row.push_str("   ");
            }
        }
        let (en, cz) = match self {
            Self::None => return,
            Self::Need(minimum) => {
                let fare = sop_core::money::kc(f64::from(minimum), cs);
                if cs {
                    let _ = write!(row, "Nemáš dost peněz na taxi (od {fare})");
                } else {
                    let _ = write!(row, "Not enough money for a taxi (from {fare})");
                }
                return;
            }
            Self::NoStreet => (
                "No street here for a taxi to stop in",
                "Tady nemá taxi kde zastavit",
            ),
            Self::Busy => (
                "No taxi free nearby. Try again in a moment",
                "Poblíž není žádné volné taxi. Zkus to za chvíli",
            ),
            Self::NoPassing => (
                "No free taxi passing by. Wait for one, or order one through an app",
                "Žádné volné taxi tudy nejede. Počkej na nějaké, nebo si ho objednej v aplikaci",
            ),
            Self::NoRoute => ("No taxi route available", "Taxi nemůže najít cestu"),
            Self::Cancelled => ("Taxi cancelled", "Taxi zrušeno"),
            Self::Crash => (
                "The taxi crashed. You got out. The ride was free",
                "Taxi havarovalo a musíš vystoupit. Jízda je zdarma",
            ),
            Self::Accident => ("Your taxi had an accident on the way", "Tvoje taxi cestou mělo nehodu"),
            Self::Broke => ("Your money ran out, so the driver let you out", "Došly ti peníze, tak tě řidič vysadil"),
            Self::Timeout => ("The taxi gave up waiting and drove off", "Taxi čekání vzdalo a odjelo"),
            Self::Away => (
                "You walked away from your taxi, so it left",
                "Jsi moc daleko, taxi ti odjelo",
            ),
            Self::Arrived => ("Arrived", "Jsi v cíli"),
        };
        row.push_str(if cs { cz } else { en });
    }
}

const FIRMS: [Firm; 3] = [Firm::Street, Firm::Zipp, Firm::Hopla];
const PLACE_WIDTH: usize = 20;
pub(super) const PLACE_COLUMN: usize = 5 + PLACE_WIDTH;
const DIGITS: [KeyCode; 10] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
    KeyCode::Digit0,
];
#[derive(Default, Debug, Clone, Copy, PartialEq)]
enum Phase {
    #[default]
    Off,
    Menu,
    Coming,
    Waiting,
    Riding,
}
#[derive(Clone, Copy)]
enum Action {
    Call(Firm),
    Cancel,
    Board,
    Leave(Notice),
    Go(usize),
}
struct CabSearch {
    sampler: SpawnSampler,
    cursor: SpawnCursor,
    stop: Stop,
    point: [f64;2],
    centre: [f64;2],
    radius: f64,
}
// Taxis constructs one compact, source-ordered list per map. Digits and
// pointer cells index the displayed list, not the global Prague catalogue.
#[derive(Clone, Copy)]
struct Places(u16);
impl Default for Places {
    fn default() -> Self { Self((1 << PLACES.len()) - 1) }
}
impl Places {
    fn inside(bounds: Option<[f64; 4]>) -> Self {
        let Some([west, south, east, north]) = bounds else { return Self(0); };
        let mut mask = 0;
        for (i, &(_, lon, lat)) in PLACES.iter().enumerate() {
            if west < lon && lon < east && south < lat && lat < north {
                mask |= 1 << i;
            }
        }
        Self(mask)
    }
    fn len(self) -> usize { self.0.count_ones() as usize }
    fn source(self, slot: usize) -> Option<usize> {
        (0..PLACES.len()).filter(|i| self.0 & (1 << i) != 0).nth(slot)
    }
}
#[derive(Default)]
pub(super) struct State {
    places: Places,
    phase: Phase,
    id: Option<CityActorId>,
    pending: Option<Action>,
    // Preserve the actual sampled lane and station across a cold support wait.
    // No identity, constructor draw or physical body until the footprint is ready.
    spawn: Option<Box<CabSearch>>,
    selected: usize,
    cursor_visible: bool,
    dest: Option<usize>,
    wait: f64,
    replan: f64,
    metres: f64,
    scale: f64,
    loading: bool,
    landing_needed: Option<([[f64; 2]; 2], Notice)>,
    note: Notice,
    paid: Option<(Firm, f64)>,
    note_t: f64,
    marker_clock: f64,
    marker: Option<sop_render::navigation_indicators::TaxiMarker>,
    rows: [String; 12],
}
fn edges(stream: &Streaming, at: [f64; 2], radius: f64) -> Result<Vec<Arc<DriveEdge>>> {
    let mut nearby = sop_world::streaming::NearbyTiles::new(128)?;
    let max = stream.navigation.drive.budget().limits().candidates;
    let mut edges = Vec::new();
    stream.navigation.learned_drive_shared(
        &stream.coverage,
        at,
        radius,
        &mut nearby,
        &mut |e| {
            if edges.len() <= max {
                edges.push(e.clone());
            }
        },
    )?;
    anyhow::ensure!(edges.len() <= max, "taxi candidate limit");
    Ok(edges)
}
fn stop(stream: &Streaming, at: [f64; 2], destination: bool) -> Result<Option<Stop>> {
    let radius = if destination { 100. } else { 30. };
    Ok(Stop::nearest(
        &stream.navigation.drive,
        &edges(stream, at, radius + 60.)?,
        at,
        radius,
        destination,
    )?)
}
fn ease(scale: &mut f64, target: f64, dt: f64) {
    *scale += (target - *scale) * (dt * if target > *scale { 1.5 } else { 4. }).min(1.);
    if (*scale - target).abs() < 0.02 {
        *scale = target;
    }
}
impl State {
    pub(super) fn choices_visible(&self) -> bool {
        matches!(self.phase, Phase::Menu | Phase::Riding)
            && self.pending.is_none()
            && self.landing_needed.is_none()
            && !self.preparing()
    }
    // Use published glyph coordinates, including when a long street heading
    // caused the HUD to fall back to the unlabelled rows.
    pub(super) fn pointer_choice(
        &self,
        rows: usize,
        row: usize,
        col: usize,
        cs: bool,
    ) -> Option<(KeyCode, u64)> {
        if !self.choices_visible() {
            return None;
        }
        let (index, witness) = if self.riding() {
            let half = self.places.len().div_ceil(2);
            let line = row.checked_sub(rows.checked_sub(half)?)?;
            let column = col / PLACE_COLUMN;
            if line >= half || column > 1 {
                return None;
            }
            let i = line + half * column;
            if col % PLACE_COLUMN >= 5 + place_name(self.places.source(i)?, cs).chars().count() {
                return None;
            }
            (i, self.id?.encoded())
        } else {
            let first=rows.checked_sub(FIRMS.len())?;
            if row.checked_add(1)==Some(first) {
                // Source's Close taxi menu remains available even when the
                // firm panel owns touch and hides the street controls.
                let label=if cs {"Zavřít"}else{"Close"};
                let before=self.rows[0].strip_suffix(label)?;
                let start=before.chars().count();
                return (start..start+label.chars().count()).contains(&col)
                    .then_some((KeyCode::KeyT,0));
            }
            let index = row.checked_sub(first)?;
            if index >= FIRMS.len() {
                return None;
            }
            (index, 0)
        };
        Some((DIGITS[index], witness))
    }
    // Source leave/cancel is synchronous. Preserve the reason and meter
    // while waiting for the next editable Traffic boundary.
    fn ending(&self) -> bool {
        self.landing_needed.is_some()
            || matches!(self.pending, Some(Action::Cancel | Action::Leave(_)))
    }

    // Do not announce a completed exit or payment until end_taxi commits.
    fn ending_status(&self, cs: bool) -> Option<&'static str> {
        if !self.ending() { return None; }
        Some(match (self.riding(), cs) {
            (false, false) => "Cancelling taxi",
            (false, true) => "Rušení objednávky taxi",
            (true, false) => "Getting out of the taxi",
            (true, true) => "Vystupování z taxi",
        })
    }

    // Filter the assembled buttons before both drawing and hit publication.
    pub(super) fn filter_pending_touch(&self, buttons: &mut sop_render::street_touch::Buttons) {
        use sop_render::street_touch::Action as Button;
        if !self.ending() && !matches!(self.pending, Some(Action::Board)) { return; }
        if buttons.taxi == Some(Button::CancelTaxi) { buttons.taxi = None; }
        if buttons.action == Some(if self.riding() { Button::Exit } else { Button::Enter }) {
            buttons.action = None;
        }
        if self.riding() && buttons.transport[0] == Some(Button::Fast)
            || self.coming() && buttons.transport[0] == Some(Button::HoldWait)
        {
            buttons.transport[0] = None;
        }
    }

    pub(super) fn interaction_held(&self)->bool {
        // Source takes the seat synchronously. Until the native traffic
        // boundary accepts it, another interaction must not acquire it too.
        self.ending() || self.preparing()
            || matches!(self.pending, Some(Action::Board | Action::Call(_)))
    }
    pub(super) fn landing_pending(&self) -> bool {
        self.landing_needed.is_some()
    }
    pub(super) fn preparing(&self) -> bool {
        self.spawn.is_some()
    }
    pub(super) fn choosing_firm(&self) -> bool {
        self.phase == Phase::Menu
    }
    pub(super) fn riding(&self) -> bool {
        self.phase == Phase::Riding
    }
    #[cfg(feature="rapier-physics")]
    pub(super) fn booked_id(&self) -> Option<CityActorId> {
        self.id
    }
    pub(super) fn busy(&self) -> bool {
        self.phase != Phase::Off
    }
    pub(super) fn coming(&self) -> bool {
        self.phase == Phase::Coming
    }
    pub(super) fn agent<'a>(&self, t: &'a NativeTraffic) -> Option<&'a Agent> {
        let id = self.id?;
        t.agents()
            .iter()
            .find(|a| a.vehicle().id() == id && a.taxi_order().is_some())
    }
    fn pickup_near(&self, distance: f64) -> bool {
        self.phase == Phase::Waiting && !self.ending() && distance < 7.
    }
    pub(super) fn near(&self, traffic: &NativeTraffic, game: &Game) -> bool {
        self.agent(traffic).is_some_and(|agent| {
            let c = &agent.vehicle().car;
            self.pickup_near((c.x - game.walker.x).hypot(c.y - game.walker.y))
        })
    }
    pub(super) fn marker(&self) -> Option<sop_render::navigation_indicators::TaxiMarker> {
        self.marker
    }
    fn sample_marker(
        &self,
        traffic: &NativeTraffic,
        game: &Game,
    ) -> Option<sop_render::navigation_indicators::TaxiMarker> {
        if !matches!(self.phase, Phase::Coming | Phase::Waiting) {
            return None;
        }
        let v = self.agent(traffic)?.vehicle();
        let c = &v.car;
        let h = v
            .support
            .height
            .or(game.walker_support.height)
            .unwrap_or(0.);
        Some(sop_render::navigation_indicators::TaxiMarker {
            position: [c.x as f32, h as f32, -c.y as f32],
            clock: self.marker_clock,
            near: self.pickup_near((c.x - game.walker.x).hypot(c.y - game.walker.y)),
        })
    }
    pub(super) fn interests(
        &self,
        traffic: Option<&NativeTraffic>,
    ) -> impl Iterator<Item = ([f64; 2], [f64; 2])> {
        let agent = traffic.and_then(|t| self.agent(t));
        let landing = self.landing_needed.map(|([min, max], _)| (min, max));
        let birth = self.spawn.as_ref().map(|search| (search.point,search.point));
        landing
            .into_iter()
            .chain(birth)
            .chain((1..=4).filter_map(move |i| {
                let a = agent?;
                let p = a.route().lookahead(f64::from(i) * 60.).p;
                Some(([p.x, p.y], [p.x, p.y]))
            }))
    }
    fn close(&mut self, note: Notice) {
        *self = Self {
            note,
            // The marker animation clock belongs to Taxis across orders.
            marker_clock: self.marker_clock,
            scale: 1.,
            note_t: if matches!(note,Notice::None|Notice::Arrived){0.}else{5.},
            ..Default::default()
        };
    }
    pub(super) fn seat(&self, t: &NativeTraffic, game: &mut Game, world: &impl Ground) {
        if self.riding()
            && let Some(a) = self.agent(t)
        {
            let c = &a.vehicle().car;
            let w = &mut game.walker;
            w.x = c.x;
            w.y = c.y;
            w.h = c.h;
            w.vx = c.vx * self.scale;
            w.vy = c.vy * self.scale;
            game.walker_support.track(world, c.x, c.y);
        }
    }
    fn takes_toggle(&self, on_foot: bool) -> bool {
        on_foot || self.phase == Phase::Menu
    }
    fn choice(&mut self, key: KeyCode) -> bool {
        // main.ts withholds J/K from Missions while picking a firm. A
        // controller's D-pad right sends the same J as the keyboard.
        if self.phase == Phase::Menu && matches!(key, KeyCode::KeyJ | KeyCode::KeyK) {
            return true;
        }
        let n = match self.phase {
            Phase::Menu => 3,
            Phase::Riding => self.places.len(),
            _ => return false,
        };
        if self.ending() || n == 0 {
            return matches!(key, KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::Space)
                || DIGITS.contains(&key);
        }
        let index = match key {
            KeyCode::ArrowUp => {
                self.cursor_visible = true;
                self.selected = (self.selected + n - 1) % n;
                return true;
            }
            KeyCode::ArrowDown => {
                self.cursor_visible = true;
                self.selected = (self.selected + 1) % n;
                return true;
            }
            KeyCode::Space => self.selected,
            _ => match DIGITS.iter().position(|k| *k == key) {
                Some(i) => i,
                None => return false,
            },
        };
        if index < n {
            self.pending = Some(if self.riding() {
                Action::Go(index)
            } else {
                Action::Call(FIRMS[index])
            });
        }
        true
    }
    pub(super) fn status(&self, t: Option<&NativeTraffic>) -> serde_json::Value {
        let agent = t.and_then(|t| self.agent(t));
        let mut note = String::new();
        self.note.write(&mut note, self.paid, false);
        serde_json::json!({"state":format!("{:?}",self.phase),"selected":self.selected,"destination":self.dest,
        "pending_destination":match self.pending {Some(Action::Go(i))=>Some(i), _=>None},
        "metres":self.metres,"scale":self.scale,"loading":self.loading,"wait":self.wait,"note":note,
 "agent":agent.map(|a|{let c=&a.vehicle().car;let order=a.taxi_order().unwrap();let left=order.stop.left(a.route());serde_json::json!({"id":a.vehicle().id(),"external_motion":c.external_motion,"controller":a.source_state(),"intent":a.motion_intent(),"heading":c.h,"route_edge":a.route().head().raw().id,"station":a.route().station(),"stop_edge":order.stop.edge().raw().id,"stop_station":order.stop.station(),"x":c.x,"y":c.y,"speed":c.speed(),"left":left,"final":order.final_stop,"firm":format!("{:?}",order.firm),"fare":order.firm.fare(self.metres).ok()})})})
    }
}
impl App {
    pub(super) fn taxi_key(&mut self, key: KeyCode) -> bool {
        if self.game.paused
            || !self.options.rapier_r2
            || !(self.options.buses
                || self.options.trams
                || self.options.funiculars
                || self.options.ferries)
            || self.city_traffic.is_none()
        {
            return false;
        }
        if key == KeyCode::KeyT {
            let on_foot = !self.game.driving
                && !self.game.boarding.active()
                && !self.player_air.active()
                && !self.tram_service.active()
                && !self.bus_service.active()
                && !self.boats.active()
                && !self.funicular.active()
                && !self.ferries.active();
            if !self.taxi.takes_toggle(on_foot) { return false; }
            if matches!(self.taxi.pending, Some(Action::Board)) {
                return true; // T cannot cancel after E took the seat.
            }
            match self.taxi.phase {
                Phase::Off if !self.police.scripted() && self.recovery.state.frozen <= 0. =>
                {
                    self.taxi = State {
                        phase: Phase::Menu,
                        places: Places::inside(self.streaming.as_ref().and_then(|s| s.index().bbox_wgs84)),
                        marker_clock:self.taxi.marker_clock,
                        scale: 1.,
                        ..Default::default()
                    };
                }
                Phase::Off => return false,
                Phase::Menu => self.taxi.close(Notice::None),
                Phase::Riding => {}
                _ => self.taxi.pending = Some(Action::Cancel),
            }
            return true;
        }
        if self.taxi.landing_needed.is_some() {
            return matches!(
                key,
                KeyCode::KeyE | KeyCode::KeyF | KeyCode::KeyR | KeyCode::Space
            );
        }
        if self.taxi.preparing() {
            return true;
        }
        if self.taxi.choice(key) {
            return true;
        }
        self.taxi.riding() && matches!(key, KeyCode::KeyF | KeyCode::KeyR)
    }
    pub(super) fn taxi_interact(&mut self) -> bool {
        if self.taxi.riding() {
            self.taxi.pending = Some(Action::Leave(Notice::None));
            return true;
        }
        if !self.game.driving
            && !self.game.boarding.active()
            && !self.bus_service.active()
            && !self.tram_service.active()
            && !self.boats.active()
            && !self.ferries.active()
            && !self.funicular.active()
            && !self.player_air.active()
            && crate::native_interaction::street_level(&self.game)
            && self.city_traffic.as_ref().is_some_and(|t| self.taxi.near(t, &self.game))
        {
            self.taxi.pending = Some(Action::Board);
            return true;
        }
        false
    }
    fn call_taxi(&mut self, firm: Firm) -> Result<()> {
        if !self.progress.wallet.has(firm.start().into()) {
            self.taxi.close(Notice::Need(firm.start()));
            return Ok(());
        }
        let stream = self.streaming.as_ref().context("taxi roads")?;
        let g = &stream.navigation.drive;
        let world = GroundView::new(
            &self.mvp.as_ref().context("taxi ground")?.world,
            Some(stream),
        );
        let w = &self.game.walker;
        let at = [w.x, w.y];
        // Hold the original lane, station and camera across a cold probe.
        // An unavailable cell is not evidence that the street is clear.
        if let Some(search)=&self.taxi.spawn
            && native_traffic::birth_allowed(&world,search.point).is_none(){
            self.taxi.pending=Some(Action::Call(firm));
            return Ok(());
        }
        let staged = self.taxi.spawn.take();
        let Some(kerb) = (match &staged {
            Some(search) => Some(search.stop.clone()),
            None => stop(stream, at, false)?,
        }) else {
            self.taxi.close(Notice::NoStreet);
            return Ok(());
        };
        let pickup = Pickup::new(g, kerb.clone(), SearchLimits::default())?;
        let t = self
            .city_traffic
            .as_mut()
            .context("taxi traffic")?
            .taxi_boundary()?;
        let height = Some(self.game.active_ground(&world).height(w.x, w.y));
        let mut booking = if staged.is_none() {
            pickup.nearest_free(t, firm, at, height)?
        } else {
            None
        };
        let mut draw = || self.random.draw();
        if booking.is_none() && firm.app() {
            let mut search = if let Some(search) = staged {
                search
            } else {
                let camera = self.camera.context("taxi camera")?;
                let radius = self.overhead_zoom.offscreen_radius(
                    camera.fov,
                    self.window.as_ref().map_or(1., |w| {
                        let s = w.inner_size();
                        s.width.max(1) as f64 / s.height.max(1) as f64
                    }),
                )?;
                let (centre,radius)=self.street_lamps.city_view(self.scene_epoch,camera,radius);
                let sampler = SpawnSampler::new(
                    g,
                    edges(stream, at, 350.)?,
                    SpawnKind::Explicit("taxi".into()),
                )?;
                let cursor=SpawnCursor::new(g,&sampler);
                Box::new(CabSearch{sampler,cursor,stop:kerb,point:at,centre,radius})
            };
            let centre=search.centre;
            let radius=search.radius;
            let mut allowed = |[x, y]: [f64; 2], edge: &DriveEdge, s: f64| {
                if (x-centre[0]).hypot(y-centre[1])<=radius
                    || (x-w.x).hypot(y-w.y)<=120. || !pickup.accepts_spawn(edge,s){
                    return Ok(Some(false));
                }
                Ok(native_traffic::birth_allowed(&world,[x,y]))
            };
            let candidate=match t.advance_candidate(g,&search.sampler,&mut search.cursor,&mut draw,&mut allowed)?{
                SpawnProgress::Waiting(point)=>{
                    search.point=point;
                    self.taxi.spawn=Some(search);
                    self.taxi.pending=Some(Action::Call(firm));
                    return Ok(());
                }
                SpawnProgress::Empty=>None,
                SpawnProgress::Ready(candidate)=>Some(candidate),
            };
            drop(search);
            if let Some(candidate)=candidate
                && let SpawnOutcome::Spawned(id) = t.admit(
                    g,
                    candidate,
                    &mut |class| class == sop_core::vehicle::FourWheelClass::Taxi,
                    &mut draw,
                )?
            {
                t.track_support_guarded(&world, &mut |a| a.vehicle().id() == id)?;
                booking = pickup.spawned(t, firm, id, at, height)?;
            }
        }
        let Some(booking) = booking else {
            self.taxi.close(if firm.app() {
                Notice::Busy
            } else {
                Notice::NoPassing
            });
            return Ok(());
        };
        let id = booking.id();
        #[cfg(feature = "rapier-physics")]
        let hired =
            self.physics
                .hire_taxi(u64::from(self.scene_epoch), g, t, booking, &mut draw)?;
        #[cfg(not(feature = "rapier-physics"))]
        let hired = t.hire_taxi(g, booking, &mut draw)?;
        if !hired {
            self.taxi.close(Notice::NoRoute);
            return Ok(());
        }
        self.taxi.id = Some(id);
        self.taxi.phase = Phase::Coming;
        self.taxi.replan = 3.;
        Ok(())
    }

    fn end_taxi(&mut self, reason: Notice) -> Result<()> {
        let state = &mut self.taxi;
        let id = state.id.context("taxi owner")?;
        let t = self.city_traffic.as_mut().context("taxi traffic")?;
        let fare = state
            .agent(t)
            .filter(|a| !a.vehicle().car.overturned())
            .map(|a| {
                let firm = a.taxi_order().unwrap().firm;
                firm.fare(state.metres).map(|cost| (firm, cost))
            })
            .transpose()?;
        let mut payment = None;
        let stream = self.streaming.as_ref().context("taxi world")?;
        let world = GroundView::new(&self.mvp.as_ref().unwrap().world, Some(stream));
        let landing = if state.riding() {
            let w = &self.game.walker;
            let (x, y, h) = t
                .vehicle(id)
                .or_else(|| self.city_motion.as_ref().and_then(|(m, _)| m.vehicle(id)))
                .map_or((w.x, w.y, w.h), |v| (v.car.x, v.car.y, v.car.h));
            let search = sop_world::placement::Landing::Surface;
            let at = [x + 2.2 * h.sin(), y - 2.2 * h.cos()];
            let point = search.search(at, |x, y| world.placement_cell(x, y));
            if let Some([x, y]) = point {
                anyhow::ensure!(!world.outside_coverage(x, y), "taxi exit outside indexed map");
            }
            let Some(point) = point.filter(|p| world.ready(p[0], p[1])) else {
                state.landing_needed = Some((search.bounds(at), reason));
                return Ok(());
            };
            Some((point, h))
        } else {
            None
        };
        if state.agent(t).is_some() {
            t.taxi_boundary()?
                .cancel_taxi(&stream.navigation.drive, id, &mut || self.random.draw())?;
        }
        if let Some((point, h)) = landing {
            let w = &mut self.game.walker;
            [w.x, w.y] = point;
            w.h = h;
            w.vx = 0.;
            w.vy = 0.;
            self.game.walker_support.track(&world, w.x, w.y);
            if let Some((firm, cost)) = fare {
                let paid = self.progress.wallet.take(cost.into(), "taxi");
                self.ticket_notice.taxi_fare(firm,paid,self.pause_menu.status().language);
                payment = Some((firm, paid));
            }
            self.eye_camera = Default::default();
            self.native_follow
                .reset()
                .map_err(|e| anyhow::anyhow!("taxi camera: {e:?}"))?;
        }
        state.close(reason);
        state.paid = payment;
        Ok(())
    }
    fn taxi_route(&mut self, dest: Option<usize>) -> Result<()> {
        let stream = self.streaming.as_ref().context("taxi graph")?;
        let goal = if let Some(i) = dest {
            let source = self.taxi.places.source(i).context("taxi destination outside this map")?;
            let (_, lon, lat) = PLACES[source];
            stream.index().projection()?.to_local(lon, lat)?
        } else {
            [self.game.walker.x, self.game.walker.y]
        };
        let target = stop(stream, goal, dest.is_some())?;
        if target.is_none() && dest.is_none() {
            return Ok(());
        }
        let t = self.city_traffic.as_mut().unwrap().taxi_boundary()?;
        if t.route_taxi(
            &stream.navigation.drive,
            self.taxi.id.unwrap(),
            target,
            goal,
            &mut || self.random.draw(),
        )? {
            self.taxi.dest = dest;
            self.taxi.replan = 3.;
        }
        Ok(())
    }
    // Exactly once before a new transit frame, never on a retained physics step.
    pub(super) fn taxi_frame(&mut self, dt: f64, fast: bool, ahead:&mut crate::streaming::PassengerAhead) -> Result<Option<f64>> {
        if dt <= 0. {
            return Ok(None);
        }
        // Resume only the unpaid exit. The held frame already advanced the
        // notice timer and may have metered its last segment or replanned.
        if let Some((_, reason)) = self.taxi.landing_needed {
            self.end_taxi(reason)?;
            return Ok(None);
        }
        self.taxi.marker = None;
        if !self.taxi.preparing() {
            self.taxi.note_t -= dt;
        }
        if !self.taxi.busy() {
            return Ok(None);
        }
        let ready = self
            .city_traffic
            .as_ref()
            .is_some_and(NativeTraffic::population_edit_ready);
        // A Rapier car can overturn on static geometry while retaining its
        // Traffic lease. Treat this like a lost cab before accepting a fare,
        // boarding, or honoring an exit request. Never move or retire the car.
        if self.taxi.id.is_some()
            && self
                .city_traffic
                .as_ref()
                .and_then(|t| self.taxi.agent(t))
                .is_none_or(|a| a.vehicle().car.overturned())
        {
            if ready {
                self.end_taxi(if self.taxi.riding() {
                    Notice::Crash
                } else {
                    Notice::Accident
                })?;
            }
            return Ok(None);
        }
        if !ready && self.taxi.ending() {
            return Ok(None);
        }
        if ready && let Some(action) = self.taxi.pending.take() {
            match action {
                Action::Call(firm) => self.call_taxi(firm)?,
                Action::Cancel => self.end_taxi(Notice::Cancelled)?,
                Action::Board => {
                    if self.taxi.near(self.city_traffic.as_ref().unwrap(), &self.game)
                    {
                        self.taxi.phase = Phase::Riding;
                        self.taxi.selected = 0;
                        self.taxi.cursor_visible = false;
                        self.taxi.wait = 0.;
                        self.input.jump = false;
                        self.eye_camera = Default::default();
                        self.native_follow
                            .reset()
                            .map_err(|e| anyhow::anyhow!("taxi camera: {e:?}"))?;
                    }
                }
                Action::Leave(reason) => self.end_taxi(reason)?,
                Action::Go(i) => {
                    if self
                        .taxi
                        .agent(self.city_traffic.as_ref().unwrap())
                        .is_some()
                    {
                        self.taxi_route(Some(i))?;
                    }
                }
            }
        }
        // Taxi.update marks after the input action, before its arrival check
        // and before the world steps. HUD and boarding still read live distance.
        if matches!(self.taxi.phase, Phase::Coming | Phase::Waiting) {
            self.taxi.marker_clock += dt;
        }
        self.taxi.marker = self.city_traffic.as_ref()
            .and_then(|traffic| self.taxi.sample_marker(traffic, &self.game));
        if self.taxi.landing_needed.is_some() {
            return Ok(None);
        }
        if self.taxi.id.is_none() {
            return Ok(None);
        }
        let t = self.city_traffic.as_ref().context("taxi traffic")?;
        let Some(a) = self.taxi.agent(t) else {
            self.end_taxi(if self.taxi.riding() {
                Notice::Crash
            } else {
                Notice::Accident
            })?;
            return Ok(None);
        };
        let c = &a.vehicle().car;
        let order = a.taxi_order().unwrap();
        let left = order.stop.left(a.route());
        let speed = c.vx.hypot(c.vy);
        let distance = (c.x - self.game.walker.x).hypot(c.y - self.game.walker.y);
        if self.taxi.riding() {
            self.taxi.metres += speed * dt * self.taxi.scale;
            if f64::from(order.firm.fare(self.taxi.metres)?) >= self.progress.wallet.balance {
                if ready {
                    self.end_taxi(Notice::Broke)?;
                } else {
                    self.taxi.pending = Some(Action::Leave(Notice::Broke));
                }
                return Ok(None);
            }
        }
        if !order.final_stop && (self.taxi.coming() || self.taxi.dest.is_some()) {
            self.taxi.replan -= dt * self.taxi.scale;
            if ready && (self.taxi.replan < 0. || left < 40.) {
                self.taxi_route(self.taxi.dest)?;
            }
        }
        let a = self
            .taxi
            .agent(self.city_traffic.as_ref().unwrap())
            .unwrap();
        let order = a.taxi_order().unwrap();
        let (left, there) = a.taxi_approach().context("lost replanned passenger order")?;
        if self.taxi.coming() && there {
            self.taxi.phase = Phase::Waiting;
            self.taxi.wait = 90.;
        }
        if self.taxi.phase == Phase::Waiting {
            self.taxi.wait -= dt;
            if ready && (self.taxi.wait < 0. || distance > 120.) {
                self.end_taxi(if self.taxi.wait < 0. {
                    Notice::Timeout
                } else {
                    Notice::Away
                })?;
            }
            return Ok(None);
        }
        if !self.taxi.riding() {
            return Ok(None);
        }
        if self.taxi.dest.is_some() && there {
            if ready {
                self.end_taxi(Notice::Arrived)?;
            } else {
                self.taxi.pending = Some(Action::Leave(Notice::Arrived));
            }
            return Ok(None);
        }
        let want = fast || self.taxi.dest.is_some() && (!order.final_stop || left > 200.);
        let stream = self.streaming.as_ref().unwrap();
        let world = GroundView::new(&self.mvp.as_ref().unwrap().world, Some(stream));
        self.taxi.loading = false;
        if want {
            let mut d = 0.;
            while d <= 150_f64.max(a.speed() * 24.) {
                let p = a.route().lookahead(d).p;
                if ahead.probe(&stream.coverage,[p.x,p.y],||world.ready(p.x,p.y))==Some(false) {
                    self.taxi.loading = true;
                    break;
                }
                d += 60.;
            }
        }
        ease(
            &mut self.taxi.scale,
            if want && !self.taxi.loading { 6. } else { 1. },
            dt,
        );
        Ok(Some(self.taxi.scale))
    }
}

impl State {
    fn menu_rows(&mut self, pad:bool, cs:bool, touch:bool) {
        self.cursor_visible |= pad;
        use std::fmt::Write;
        let close=if cs { "Zavřít" } else { "Close" };
        if touch {
            let choose=if cs {"Vyber taxi"}else{"Pick a taxi"};
            let _=write!(self.rows[0],"    {choose}    {close}");
        } else {
            let (choose,cancel)=if pad {("D-PAD   A","VIEW")}else{("UP/DOWN   SPACE","T")};
            let _=write!(self.rows[0],"    {choose}    {cancel} {close}");
        }
        for (i, name) in [
            if cs { "Pouliční taxi" } else { "Street taxi" },
            "Zipp",
            "Hopla",
        ]
        .iter()
        .enumerate()
        {
            let _ = write!(
                self.rows[i + 1],
                "{} {}  {name}   {} Kč + {} Kč/km{}",
                if self.cursor_visible && self.selected == i { ">" } else { " " },
                if pad || touch {' '} else {char::from(b'1'+i as u8)},
                FIRMS[i].start(),
                [36, 24, 26][i],
                match (FIRMS[i].app(),cs) {
                    (true,true)=>"  Aplikace, jede rychle",(true,false)=>"  App, drives fast",
                    (false,true)=>"  Mávni na taxi",(false,false)=>"  Hail a passing cab",
                }
            );
        }
    }

    fn destination_rows(&mut self, pad:bool, cs:bool, jam:f64, touch:bool) -> &[String] {
        self.cursor_visible |= pad;
        use std::fmt::Write;
        // A pending Go still accepts controller and keyboard changes, but
        // choices_visible withholds pointer ownership until the route commits.
        let requested = match self.pending {
            Some(Action::Go(i)) if touch => self.places.source(i),
            _ => None,
        };
        if let Some(i) = requested {
            self.rows[1].push_str(if cs { "Vybraný cíl: " } else { "Requested: " });
            self.rows[1].push_str(place_name(i, cs));
        } else if let Some(i) = self.dest.and_then(|i| self.places.source(i)) {
            self.rows[1].push_str(if cs { "Cíl: " } else { "To " });
            self.rows[1].push_str(place_name(i, cs));
        } else {
            self.rows[1].push_str(if cs { "Kam pojedeme?" } else { "Where to?" });
        }
        let choose=if self.places.len()==0 {if cs {"Žádné cíle na mapě"}else{"No destinations on this map"}}else if pad {"D-PAD  A"}else if touch {if cs {"Klepni na cíl"}else{"Tap a destination"}}else if self.places.len()<10 {"UP/DOWN  SPACE"}else{"1-0 UP/DOWN SPACE"};
        let choose = if requested.is_some() {
            if cs { "Hledání trasy" } else { "Routing" }
        } else { choose };
        let _=write!(self.rows[1],"   {choose}");
        if self.loading {
            self.rows[1].push_str(if cs {"   Načítání ulic"}else{"   Loading streets"});
        }else if jam>15. {
            self.rows[1].push_str(if cs {"   Uvízl v koloně"}else{"   Stuck in traffic"});
        }else if self.scale>1.5 {
            let _=write!(self.rows[1],"   {:.0}× {}",self.scale.round(),if cs {"rychlost"}else{"speed"});
        }else if !touch {
            let _=write!(self.rows[1],"   {} {}",if pad {"LB"}else{"SHIFT"},if cs {"Zrychlit"}else{"Speed up"});
        }
        if requested.is_some() { return &self.rows[..2]; }
        // Keep the whole list selectable without hiding the street ahead.
        // Up/down follows number order, first down the left column.
        let half = self.places.len().div_ceil(2);
        for row in 0..half {
            for i in [row, row + half] {
                let Some(source) = self.places.source(i) else { continue };
                let name = place_name(source, cs);
                let cursor = if self.cursor_visible && i == self.selected { ">" } else { " " };
                let chosen = if self.dest == Some(i) { "*" } else { " " };
                let _ = write!(
                    self.rows[2 + row],
                    "{cursor} {}{chosen} {name:<PLACE_WIDTH$}",
                    if pad || touch {' '}else{char::from(b'0'+((i+1)%10) as u8)}
                );
            }
        }
        &self.rows[..2 + half]
    }

    // The host can redraw after X/E but before the next editable traffic
    // step. During that gap View/T and repeated boarding are both consumed.
    fn pickup_hints(&mut self, distance: f64, pad: bool, cs: bool, touch: bool) {
        use std::fmt::Write;
        if matches!(self.pending, Some(Action::Board)) {
            self.rows[1].push_str(if cs { "Nastupování do taxi" } else { "Boarding taxi" });
            return;
        }
        if !touch {
            let cancel = if pad { "VIEW" } else { "T" };
            let _ = write!(self.rows[0], "    {cancel} {}", if cs { "Zrušit" } else { "Cancel" });
        }
        // Coming already has its ETA and wait key.
        if self.coming() { return; }
        let enter = if pad { "X" } else { "E" };
        if self.pickup_near(distance) {
            let _ = write!(
                self.rows[1],
                "{}",if cs { "Taxi čeká u chodníku" } else { "Waiting at the kerb" }
            );
            if !touch {let _=write!(self.rows[1],"   {enter} {}",if cs {"Nastoupit"}else{"Get in"});}
        } else {
            self.rows[1].push_str(if cs {
                "Taxi čeká u chodníku. Dojdi ke žluté značce"
            } else {
                "Waiting at the kerb. Walk to the yellow marker"
            });
        }
    }

    pub(super) fn hud(
        &mut self,
        traffic: &NativeTraffic,
        game: &Game,
        balance: f64,
        pad: bool,
        cs: bool,
        touch: bool,
    ) -> Option<(&[String],sop_render::DepartureBadges)> {
        use std::fmt::Write;
        if !self.busy() && self.note_t <= 0. {
            return None;
        }
        for row in &mut self.rows {
            row.clear();
        }
        let _ = write!(self.rows[0], "TAXI   {}",sop_core::money::kc(balance,cs));
        let enter = if pad { "X" } else { "E" };
        match self.phase {
            Phase::Off => {
                self.note.write(&mut self.rows[1], None, cs);
                return Some((&self.rows[..2],Default::default()));
            }
            Phase::Menu => {
                self.menu_rows(pad,cs,touch);
                let mut marks=sop_render::DepartureBadges::taxi();
                if self.cursor_visible && self.selected<3 {
                    let row=self.selected+1;
                    marks.cursor(row,0,self.rows[row].chars().count());
                }
                return Some((&self.rows[..4],marks));
            }
            _ => {}
        }
        if let Some(status) = self.ending_status(cs) {
            self.rows[1].push_str(status);
            return Some((&self.rows[..2], Default::default()));
        }
        let a = self.agent(traffic)?;
        let order = a.taxi_order().unwrap();
        let c = &a.vehicle().car;
        let _ = write!(
            self.rows[0],
            "   {}",
            match order.firm {Firm::Street=>if cs{"Pouliční"}else{"Street"},Firm::Zipp=>"Zipp",Firm::Hopla=>"Hopla"},
        );
        if self.riding() {
            let _ = write!(
                self.rows[0],
                "   {:.0} KM/H   {} {}",
                (a.speed() * 3.6).round(),
                if cs {"Taxametr"} else {"Meter"},
                sop_core::money::kc(f64::from(order.firm.fare(self.metres).ok()?),cs),
            );
            if !touch {let _=write!(self.rows[0],"   {enter} {}",if cs {"Vystoupit"}else{"Get out"});}
            let mut marks=sop_render::DepartureBadges::taxi();
            let half=self.places.len().div_ceil(2);
            for i in 0..self.places.len(){
                let (row,col)=(2+i%half,i/half*PLACE_COLUMN);
                if self.dest==Some(i){marks.taxi_place(row,col,PLACE_COLUMN);}
                if (self.cursor_visible||pad) && self.selected==i {marks.cursor(row,col,PLACE_COLUMN);}
            }
            Some((self.destination_rows(pad,cs,a.source_state().jam,touch),marks))
        } else {
            let dx = c.x - game.walker.x;
            let dy = c.y - game.walker.y;
            let distance = dx.hypot(dy);
            let bearing = ((dx.atan2(dy) / std::f64::consts::FRAC_PI_4).round() as i32)
                .rem_euclid(8) as usize;
            let direction = if cs {
                ["S", "SV", "V", "JV", "J", "JZ", "Z", "SZ"]
            } else {
                ["N", "NE", "E", "SE", "S", "SW", "W", "NW"]
            }[bearing];
            let _ = write!(
                self.rows[0],
                "   {distance:.0} m {direction}"
            );
            if self.coming() {
                let left = order.stop.left(a.route());
                let far = if order.final_stop && left.is_finite() {
                    left
                } else {
                    distance * 1.4
                };
                let eta = (far / if order.firm.app() { 90. } else { 70. })
                    .round()
                    .max(1.)
                    * 10.;
                let _ = write!(
                    self.rows[1],
                    "{}  {eta:.0} s",if cs { "Na cestě" } else { "On the way" }
                );
                if !touch {let _=write!(self.rows[1],"   {} {}",if pad {"A"}else{"Space"},if cs {"Čekat"}else{"Wait"});}
            }
            self.pickup_hints(distance, pad, cs, touch);
            Some((&self.rows[..2],Default::default()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn firm_panel_can_close_without_street_controls_and_only_on_its_label() {
        for cs in [false,true] {
            for (touch,pad) in [(true,false),(false,true),(false,false)] {
                let mut s=State{phase:Phase::Menu,..Default::default()};
                s.rows[0].push_str("TAXI   10 000 Kč");
                s.menu_rows(pad,cs,touch);
                let label=if cs {"Zavřít"}else{"Close"};
                let end=s.rows[0].chars().count();
                let start=end-label.chars().count();
                assert!(s.rows[0].ends_with(label));
                for heading in 0..=1 {
                    for col in 0..=end {
                        assert_eq!(s.pointer_choice(heading+4,heading,col,cs),
                            (start..end).contains(&col).then_some((KeyCode::KeyT,0)));
                    }
                    for (i,key) in DIGITS[..3].iter().enumerate() {
                        assert_eq!(s.pointer_choice(heading+4,heading+1+i,5,cs),Some((*key,0)));
                    }
                }
                if touch {
                    assert!(!s.rows[0].contains("SPACE")&&!s.rows[0].contains("VIEW"));
                    for row in &s.rows[1..4] {assert!(!row.chars().nth(2).unwrap().is_ascii_digit());}
                }
                s.phase=Phase::Riding;
                assert_eq!(s.pointer_choice(7,0,start,cs),None);
            }
        }
    }
    #[test]
    fn clipped_city_uses_compact_destination_slots_and_empty_city_never_routes() {
        let budget = sop_core::network::GraphBudget::new(Default::default());
        let pool = sop_core::city_identity::CityIds::new(&budget, 7).unwrap();
        let lease = pool.allocate().unwrap();
        let places = Places::inside(Some([14.4196, 50.0754, 14.436, 50.10]));
        assert_eq!(places.len(), 3);
        assert_eq!([0, 1, 2].map(|i| places.source(i)), [Some(1), Some(2), Some(8)]);
        let mut ride = State { phase: Phase::Riding, places, id: Some(lease.id()), ..Default::default() };
        assert!(ride.choice(KeyCode::ArrowUp));
        assert_eq!(ride.selected, 2);
        let rows = ride.destination_rows(false, false, 0., false);
        assert_eq!(rows.len(), 4);
        assert!(rows[2].contains(place_name(8, false)));
        assert_eq!(ride.pointer_choice(4, 2, PLACE_COLUMN + 5, false), Some((KeyCode::Digit3, lease.id().encoded())));
        assert!(ride.pointer_choice(4, 3, PLACE_COLUMN + 5, false).is_none());
        assert!(ride.choice(KeyCode::Space));
        assert!(matches!(ride.pending, Some(Action::Go(2))));
        ride.pending = None;
        ride.places = Places::inside(Some([4., 50., 5., 51.]));
        for key in [KeyCode::ArrowDown, KeyCode::ArrowUp, KeyCode::Space, KeyCode::Digit1] {
            assert!(ride.choice(key));
            assert!(ride.pending.is_none());
        }
    }
    #[test]
    fn both_languages_and_devices_keep_all_taxi_choices_at_their_published_cells() {
        let budget=sop_core::network::GraphBudget::new(Default::default());
        let pool=sop_core::city_identity::CityIds::new(&budget,7).unwrap();
        let lease=pool.allocate().unwrap();
        for cs in [false,true] {
            for pad in [false,true] {
                let mut s=State{phase:Phase::Menu,scale:1.,..Default::default()};
                s.menu_rows(pad,cs,false);
                assert_eq!(s.rows[1].starts_with('>'),pad);
                assert!(s.rows[0].contains(if pad {"VIEW"} else {" T "}));
                for (i,key) in DIGITS[..3].iter().enumerate() {
                    assert_eq!(s.rows[i+1].chars().nth(2).unwrap().is_ascii_digit(),!pad);
                    assert_eq!(s.pointer_choice(5,2+i,4,cs),Some((*key,0)));
                }
                s.phase=Phase::Riding;
                s.id=Some(lease.id());
                s.dest=Some(0);
                s.cursor_visible = false;
                assert!(s.choice(KeyCode::ArrowUp));
                assert_eq!(s.selected,9);
                for (loading,jam,scale,expected) in [
                    (true,20.,6.,if cs {"Načítání ulic"}else{"Loading streets"}),
                    (false,15.1,6.,if cs {"Uvízl v koloně"}else{"Stuck in traffic"}),
                    (false,15.,5.6,"6×"),
                    (false,0.,1.5,if pad {"LB"}else{"SHIFT"}),
                ] {
                    s.loading=loading;
                    s.scale=scale;
                    for row in &mut s.rows {row.clear();}
                    let rows=s.destination_rows(pad,cs,jam,false);
                    assert_eq!(rows.len(),7);
                    assert!(rows[1].contains(expected));
                    assert!(rows[1].starts_with(if cs {"Cíl: Staroměstské náměstí"}else{"To Old Town Square"}));
                    let mut touch=State{phase:Phase::Menu,scale,loading,..Default::default()};
                    let tapped=touch.destination_rows(false,cs,jam,true);
                    assert!(tapped[1].starts_with(if cs {"Kam pojedeme?"}else{"Where to?"}));
                    assert!(tapped[1].contains(if cs {"Klepni"}else{"Tap"}));
                    assert!(!tapped[1].contains("SHIFT") && !tapped[1].contains("SPACE"));
                    if loading || jam>15. || scale>1.5 {assert!(tapped[1].contains(expected));}
                    assert_eq!(tapped[2].chars().count(),rows[2].chars().count());
                    assert_eq!(rows[1].contains('×'),expected=="6×");
                    assert!(rows[1].chars().count()<=64);
                    for (i,key) in DIGITS.iter().enumerate() {
                        let row=2+i%5;
                        let col=PLACE_COLUMN*(i/5);
                        let text=&s.rows[row];
                        assert_eq!(text.chars().nth(col+2).unwrap().is_ascii_digit(),!pad);
                        assert_eq!(text.chars().nth(col+3)==Some('*'),i==0);
                        assert_eq!(text.chars().nth(col)==Some('>'),i==9);
                        let name=place_name(i,cs);
                        assert_eq!(text.chars().skip(col+5).take(name.chars().count()).collect::<String>(),name);
                        assert_eq!(s.pointer_choice(8,row+1,col+5,cs),Some((*key,lease.id().encoded())));
                    }
                }
            }
        }
    }

    #[test]
    fn booking_keys_do_not_accept_jobs_or_cancel_from_another_vehicle() {
        for phase in [Phase::Off, Phase::Menu, Phase::Coming, Phase::Waiting, Phase::Riding] {
            let mut s = State {phase, ..Default::default()};
            assert!(s.takes_toggle(true));
            assert_eq!(s.takes_toggle(false), phase == Phase::Menu);
            for key in [KeyCode::KeyJ, KeyCode::KeyK] {
                assert_eq!(s.choice(key), phase == Phase::Menu);
            }
            assert!(s.pending.is_none());
            assert!(!s.cursor_visible);
        }
        let mut s = State { phase: Phase::Menu, ..Default::default() };
        assert!(s.choice(KeyCode::Space));
        assert!(matches!(s.pending, Some(Action::Call(_))));
        assert!(s.interaction_held());
        s.phase = Phase::Waiting;
        s.pending = Some(Action::Board);
        assert!(s.interaction_held());
        s.pending = None;
        assert!(!s.interaction_held());
        s.phase = Phase::Riding;
        let bounds = sop_world::placement::Landing::Surface.bounds([17., 43.]);
        s.landing_needed = Some((bounds, Notice::Broke));
        assert!(s.interaction_held() && s.landing_pending());
        assert_eq!(s.interests(None).collect::<Vec<_>>(), [(bounds[0], bounds[1])]);
        s.close(Notice::Broke);
        assert!(!s.landing_pending() && s.interests(None).next().is_none());
    }
    #[test]
    fn pending_board_replaces_both_pickup_actions_across_device_changes() {
        for cs in [false, true] {
            let mut s = State { phase: Phase::Waiting, ..Default::default() };
            // Same row reset as hud(), keeping the actual pending action.
            let redraw = |s: &mut State, distance, pad, touch| {
                s.rows[0].clear();
                s.rows[1].clear();
                s.rows[0].push_str("TAXI   150 Kč   Zipp   7 m S");
                s.pickup_hints(distance, pad, cs, touch);
            };
            redraw(&mut s, 6.999, true, false);
            assert!(s.rows[0].ends_with(if cs { "VIEW Zrušit" } else { "VIEW Cancel" }));
            assert!(s.rows[1].ends_with(if cs { "X Nastoupit" } else { "X Get in" }));
            s.pending = Some(Action::Board);
            for (pad, touch) in [(true, false), (false, false), (false, true)] {
                redraw(&mut s, 6.999, pad, touch);
                assert_eq!(s.rows[0], "TAXI   150 Kč   Zipp   7 m S");
                assert_eq!(s.rows[1], if cs { "Nastupování do taxi" } else { "Boarding taxi" });
                assert!(s.interaction_held());
            }
            // The traffic step takes Board and rechecks the unrounded range.
            assert!(matches!(s.pending.take(), Some(Action::Board)));
            assert!(!s.pickup_near(7.));
            redraw(&mut s, 7., false, false);
            assert!(s.rows[0].ends_with(if cs { "    T Zrušit" } else { "    T Cancel" }));
            assert!(s.rows[1].ends_with(if cs { "žluté značce" } else { "yellow marker" }));
            redraw(&mut s, 6.999, false, false);
            assert!(s.rows[1].ends_with(if cs { "E Nastoupit" } else { "E Get in" }));
        }
    }

    #[test]
    fn pickup_requires_waiting_inside_seven_metres_and_respects_cancellation() {
        let mut s = State { phase: Phase::Coming, ..Default::default() };
        assert!(!s.pickup_near(0.));
        s.phase = Phase::Waiting;
        assert!(!s.pickup_near(7.));
        assert!(s.pickup_near(6.999));
        s.pending = Some(Action::Cancel);
        assert!(s.interaction_held());
        assert!(!s.pickup_near(0.));
    }

    #[test]
    fn held_taxi_actions_retire_only_their_own_prompts() {
        use sop_render::street_touch::{Action as Button, Buttons};
        for (phase, pending, action, transport, en, cs) in [
            (Phase::Coming, Action::Cancel, None, Some(Button::HoldWait), "Cancelling taxi", "Rušení objednávky taxi"),
            (Phase::Waiting, Action::Cancel, Some(Button::Enter), None, "Cancelling taxi", "Rušení objednávky taxi"),
            (Phase::Riding, Action::Leave(Notice::None), Some(Button::Exit), Some(Button::Fast),
                "Getting out of the taxi", "Vystupování z taxi"),
        ] {
            let mut s = State { phase, pending: Some(pending), ..Default::default() };
            assert_eq!(s.ending_status(false), Some(en));
            assert_eq!(s.ending_status(true), Some(cs));
            let mut buttons = Buttons {
                action, taxi: (!s.riding()).then_some(Button::CancelTaxi),
                transport: [transport, None, Some(Button::Ticket)], ..Default::default()
            };
            s.filter_pending_touch(&mut buttons);
            assert_eq!((buttons.action, buttons.taxi), (None, None));
            assert_eq!(buttons.transport, [None, None, Some(Button::Ticket)]);
            s.close(Notice::None);
            assert_eq!(s.ending_status(false), None);
        }
        let mut s = State { phase: Phase::Waiting, pending: Some(Action::Board), ..Default::default() };
        let mut b = Buttons { action: Some(Button::Enter), taxi: Some(Button::CancelTaxi), ..Default::default() };
        s.filter_pending_touch(&mut b);
        assert_eq!((b.action, b.taxi), (None, None));
        s.phase = Phase::Riding;
        s.pending = None;
        s.landing_needed = Some(([[0.; 2]; 2], Notice::Arrived));
        assert_eq!(s.ending_status(false), Some("Getting out of the taxi"));
    }

    #[test]
    fn pending_route_preserves_old_destination_and_live_controller_choices() {
        use sop_render::street_touch::{Action as Button, Buttons};
        for cs in [false, true] {
            let mut s = State { phase: Phase::Riding, dest: Some(0), loading: true, ..Default::default() };
            assert!(s.choice(KeyCode::Digit6));
            assert!(!s.choices_visible());
            let rows = s.destination_rows(false, cs, 0., true);
            assert_eq!(rows.len(), 2);
            assert_eq!(rows[1], if cs { "Vybraný cíl: Anděl   Hledání trasy   Načítání ulic" }
                else { "Requested: Anděl   Routing   Loading streets" });
            assert_eq!(s.dest, Some(0));
            let mut b = Buttons { action: Some(Button::Exit), ..Default::default() };
            s.filter_pending_touch(&mut b);
            assert_eq!(b.action, Some(Button::Exit));
            for row in &mut s.rows { row.clear(); }
            assert_eq!(s.destination_rows(true, cs, 0., false).len(), 7);
            assert!(s.choice(KeyCode::ArrowDown) && s.choice(KeyCode::Space));
            assert!(matches!(s.pending, Some(Action::Go(1))));
        }
    }

    #[test]
    fn queued_exit_survives_destination_input_until_traffic_accepts_it() {
        for reason in [Notice::None, Notice::Arrived, Notice::Broke] {
            let mut s = State {
                phase: Phase::Riding,
                pending: Some(Action::Leave(reason)),
                ..Default::default()
            };
            assert!(s.ending() && s.interaction_held());
            for key in [KeyCode::Digit2, KeyCode::ArrowDown, KeyCode::Space] {
                assert!(s.choice(key));
                assert!(matches!(s.pending, Some(Action::Leave(cause))
                    if std::mem::discriminant(&cause) == std::mem::discriminant(&reason)));
                assert_eq!(s.selected, 0);
            }
            s.close(reason);
            assert!(!s.ending() && !s.interaction_held());
        }
    }

    #[test]
    fn list_navigation_wraps_without_booking_or_walking() {
        for (phase, count) in [(Phase::Menu, 3), (Phase::Riding, 10)] {
            let mut state = State { phase, ..Default::default() };
            for i in 1..=count * 2 {
                assert!(state.choice(KeyCode::ArrowDown));
                assert_eq!(state.selected, i % count);
                assert!(state.pending.is_none());
            }
            assert!(state.choice(KeyCode::ArrowUp));
            assert_eq!(state.selected, count - 1);
            assert!(!state.choice(KeyCode::KeyW));
            assert!(state.choice(KeyCode::Space));
            assert!(state.pending.is_some());
        }
    }

    #[test]
    fn terminal_notices_fit_one_status_row_and_keep_the_recovery_action() {
        for cs in [false, true] {
            for note in [Notice::Need(45), Notice::NoStreet, Notice::Busy, Notice::NoPassing,
                Notice::NoRoute, Notice::Cancelled, Notice::Crash, Notice::Accident,
                Notice::Broke, Notice::Timeout, Notice::Away] {
                let mut row = String::new();
                note.write(&mut row, None, cs);
                assert!(!row.is_empty() && row.chars().count() <= 128);
                assert!(!row.contains("  "), "reader treats double spaces as ETA boundaries");
                if matches!(note, Notice::NoPassing) {
                    assert!(row.contains(if cs { "v aplikaci" } else { "through an app" }));
                }
            }
        }
    }
    #[test]
    fn closing_a_booking_keeps_the_beacon_phase_and_separates_notes_from_fares() {
        let mut state=State { phase:Phase::Riding,marker_clock:4.25,scale:6.,metres:250.,..Default::default() };
        for note in [Notice::Arrived,Notice::None,Notice::Crash,Notice::Broke,Notice::Cancelled] {
            state.marker = Some(sop_render::navigation_indicators::TaxiMarker {
                position: [1., 2., 3.], clock: state.marker_clock, near: true,
            });
            state.close(note);
            assert!(state.marker().is_none());
            assert!(!state.busy());
            assert_eq!(state.scale,1.);
            assert_eq!(state.metres,0.);
            assert_eq!(state.marker_clock,4.25);
            assert_eq!(state.note_t,if matches!(note,Notice::Arrived|Notice::None){0.}else{5.});
        }
    }
}
