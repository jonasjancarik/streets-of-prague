//! Browser playback consumes shared Source recipes and actual presentation
//! events. One owner for the browser's Source sound: door shuts and
//! footfalls/landings are shared Source recipes the page plays as recorded
//! one-shots; engine/drivetrain/tyres, crashes and the weather (rain, snow
//! wind, thunder) are the shared native Source graphs (`foreground_audio`)
//! rendered here into bounded PCM blocks; the city ambience is the shared
//! Source rules and inputs (`world_audio`) whose recorded loops the page
//! plays. All events carry one epoch/sequence stamp; status reads never
//! advance anything.
use crate::foreground_audio::{self as fg, Synth};
use crate::world_audio::{self as world, World};
use anyhow::{Context, Result, ensure};
use sop_app::sound::{
    Contact, DoorSpatial, EventStamp, FootfallInput, FootfallPicker, Footing, Gate, Listener,
    door_recipe,
};
use sop_core::{Camera, network::RawStreetEdge, play::Game, random::SessionRandom};
use sop_world::{
    sound_surface::{
        self as surface, Missing, PassageCache, PassageSample, RoofMember, TyreLatch, TyreSurface,
    },
    streaming::{Cache, NearbyTiles, TemporaryCpu, TileId},
    tile_job::PreparedTile,
};

/// Recent typed records per domain (Copy, preallocated, overwritten).
const HISTORY: usize = 16;
/// Page batch bound (`audio.mjs` refuses more); extra recipes are counted.
const BATCH: usize = 8;
/// Source `surfaceUnder` reads `edgesNear(x, y, 20)`.
const TYRE_RADIUS: f64 = 20.;
/// Tiles a 20 m Source `around` can name. Coverage refuses a query that would
/// need more (tiles narrower than about 14 m); nothing is truncated.
const TYRE_TILES: usize = 16;

#[derive(Clone, Copy)]
struct FootRecord {
    stamp: EventStamp,
    kind: Contact,
    strength: f64,
    footing: Option<Footing>,
    world_error: Option<surface::Error>,
    shelter: Option<f64>,
    delivery: Result<(), sop_app::sound::NotPlayed>,
}
#[derive(Clone, Copy)]
struct CrashRecord {
    stamp: EventStamp,
    input: fg::CrashInput,
    occupied: Option<u64>,
    delivery: Option<fg::crash::Submit>,
}
/// A fixed ring of Copy records (no allocation after construction).
struct Ring<T: Copy, const N: usize> {
    items: [Option<T>; N],
    next: usize,
    total: u64,
}
impl<T: Copy, const N: usize> Default for Ring<T, N> {
    fn default() -> Self {
        Self {
            items: [None; N],
            next: 0,
            total: 0,
        }
    }
}
impl<T: Copy, const N: usize> Ring<T, N> {
    fn push(&mut self, item: T) {
        self.items[self.next] = Some(item);
        self.next = (self.next + 1) % N;
        self.total += 1;
    }
    fn clear(&mut self) {
        self.items = [None; N];
        self.next = 0;
    }
    fn recent(&self) -> impl Iterator<Item = &T> {
        (0..N).filter_map(move |i| self.items[(self.next + i) % N].as_ref())
    }
}

/// The synth, the Source tyre and ambience query scratch and the one
/// Source-cache loan that paid for all three (dropped after them).
///
/// The Synth struct itself (52,288 B on wasm32) is heap-owned. That box is
/// the `size_of::<Synth>()` term of `Synth::retained_bytes_bound`, so the
/// existing invoice pays for it before it is allocated. Inline, it would
/// make `Option<Paid>`, and with it `Audio` and `WebGame`, 52 KB larger even
/// while it is `None`. Every `WebGame` temporary in the async startup poll
/// frames would then carry those bytes, and with them the R78 Bus startup
/// overran the 1 MiB Wasm stack. Only the pointer, the two scratch headers
/// and the loan stay inline.
struct Paid {
    synth: Box<Synth>,
    tyre_tiles: NearbyTiles,
    world_tiles: NearbyTiles,
    charge: TemporaryCpu,
}
impl Paid {
    /// The whole permanent audio invoice: the shared synth (engine, crash and
    /// weather graphs) plus the fixed `around` scratch of the Source tyre
    /// (20 m) and ambience (150 m) queries.
    fn invoice() -> Result<usize> {
        Synth::retained_bytes_bound()?
            .checked_add(NearbyTiles::retained_bytes_bound(TYRE_TILES)?)
            .and_then(|n| n.checked_add(NearbyTiles::retained_bytes_bound(world::TILES).ok()?))
            .context("audio invoice overflow")
    }
    fn retained_bytes(&self) -> usize {
        self.synth.retained_bytes()
            + self.tyre_tiles.retained_bytes()
            + self.world_tiles.retained_bytes()
    }
}

pub struct Audio {
    running: bool,
    on: bool,
    playing: bool,
    seconds: Option<f64>,
    feet_seconds: Option<f64>,
    random: SessionRandom,
    epoch: u64,
    sequence: u64,
    played: u64,
    dropped: u64,
    pending: Vec<serde_json::Value>,
    picker: FootfallPicker,
    feet: Ring<FootRecord, HISTORY>,
    shelter: Option<f64>,
    shelter_error: Option<surface::Error>,
    passage: PassageCache,
    synth: Option<Paid>,
    synth_error: Option<String>,
    crashes: Ring<CrashRecord, HISTORY>,
    door_total: u64,
    /// Source surfaceT latch (shared with native); its query scratch is paid
    /// with the synth.
    tyre: TyreLatch,
    tyre_queries: u64,
    /// Source city Ambience rules and inputs (loops played by the page).
    world: World,
    weather_calls: u64,
    weather_error: Option<&'static str>,
    /// The page's output readiness (sop_app::sound_settings::Output).
    output: sop_app::sound_settings::Output,
}
impl Default for Audio {
    fn default() -> Self {
        Self {
            running: false,
            on: true,
            playing: false,
            seconds: None,
            feet_seconds: None,
            random: SessionRandom::default(),
            epoch: 1,
            sequence: 0,
            played: 0,
            dropped: 0,
            pending: Vec::with_capacity(BATCH),
            picker: FootfallPicker::default(),
            feet: Ring::default(),
            shelter: Some(0.),
            shelter_error: None,
            passage: PassageCache::default(),
            synth: None,
            synth_error: None,
            crashes: Ring::default(),
            door_total: 0,
            tyre: TyreLatch::default(),
            tyre_queries: 0,
            world: World::default(),
            weather_calls: 0,
            weather_error: None,
            output: sop_app::sound_settings::Output::AwaitingGesture,
        }
    }
}
impl Audio {
    /// Page context state. `running` is the actual running context with play
    /// not held (pause, hidden page, graphics/restore holds); `on` the Source
    /// sound preference; `paused` the Game pause; the two recording lengths are
    /// 0 until their decode is ready; `output` the page's output readiness
    /// (0 ready, 1 awaiting a gesture, 2 loading, 3 failed).
    pub fn state(
        &mut self,
        running: bool,
        on: bool,
        door: f64,
        feet: f64,
        paused: bool,
        output: u8,
    ) -> Result<()> {
        use sop_app::sound_settings::Output;
        self.output = match output {
            0 => Output::Ready,
            1 => Output::AwaitingGesture,
            2 => Output::Loading,
            3 => Output::Error,
            _ => anyhow::bail!("unknown audio output readiness"),
        };
        for s in [door, feet] {
            ensure!(
                s.is_finite() && (0. ..=8.).contains(&s),
                "invalid recording duration"
            );
        }
        self.running = running;
        self.on = on;
        self.playing = !paused;
        self.seconds = (door > 0.).then_some(door);
        self.feet_seconds = (feet > 0.).then_some(feet);
        if !running || !on {
            self.clear();
        }
        let gate = self.gate();
        if let Some(p) = self.synth.as_mut() {
            p.synth.set_state(gate, !running);
        }
        Ok(())
    }
    /// Source sound preference as last reported by the page.
    pub fn on(&self) -> bool {
        self.on
    }
    pub fn output(&self) -> sop_app::sound_settings::Output {
        self.output
    }
    fn gate(&self) -> Gate {
        Gate {
            running: self.running,
            on: self.on,
            playing: self.playing,
        }
    }
    pub fn clear(&mut self) {
        self.pending.clear();
    }
    /// Build the shared Source engine/crash graph once, paid from the Source
    /// cache before any table exists. The page calls this only with a running
    /// 44.1 kHz context; a refusal keeps doors/footfalls and is reported.
    pub fn prepare(&mut self, cache: Option<&Cache<PreparedTile>>, rate: f64) -> Result<()> {
        if self.synth.is_some() {
            return Ok(());
        }
        // Independent audio stream seed (never gameplay randomness).
        let seed = (self.random.draw() * 2_147_483_646.) as u64 + 1;
        let (gate, held, epoch) = (self.gate(), !self.running, self.epoch);
        let random = &mut self.random;
        let result = (|| {
            ensure!(
                rate == fg::RATE,
                "Source foreground graph requires a {} Hz context (got {rate})",
                fg::RATE
            );
            let cache =
                cache.context("foreground synthesis requires the Source tile cache admission")?;
            let bound = Paid::invoice()?;
            let charge = cache
                .reserve_temporary_cpu(bound)
                .with_context(|| format!("Source foreground audio CPU admission ({bound} B)"))?;
            ensure!(
                cache.owns_temporary_cpu(&charge),
                "foreground audio loan owner"
            );
            // Same construction and random-draw order; only the finished
            // struct moves into its prepaid box. Activation runs from the
            // page frame path at the stack base, never inside a startup poll.
            let mut paid = Paid {
                synth: Box::new(Synth::new(seed, || random.draw())?),
                tyre_tiles: NearbyTiles::new(TYRE_TILES)?,
                world_tiles: NearbyTiles::new(world::TILES)?,
                charge,
            };
            ensure!(
                paid.retained_bytes() <= paid.charge.bytes(),
                "foreground audio storage exceeds its paid invoice"
            );
            paid.synth.set_state(gate, held);
            paid.synth.begin_epoch(epoch);
            Ok(paid)
        })();
        match result {
            Ok(p) => {
                self.synth = Some(p);
                self.synth_error = None;
                Ok(())
            }
            Err(e) => {
                self.synth_error = Some(format!("{e:#}"));
                Err(e)
            }
        }
    }
    /// One decoded Source crash recording into its prepaid slot.
    pub fn attach(&mut self, tag: &str, pcm: &[f32]) -> Result<()> {
        let name = fg::crash::recordings::NAMES
            .into_iter()
            .find(|n| n.tag() == tag)
            .context("unknown Source crash recording")?;
        self.synth
            .as_mut()
            .context("foreground synthesis not prepared")?
            .synth
            .attach(name, pcm)
    }
    pub fn render(&mut self, frames: usize) -> Result<&[f32]> {
        self.synth
            .as_mut()
            .context("foreground synthesis not prepared")?
            .synth
            .render(frames)
    }
    /// A Source save load / scene replacement: new event epoch and car keys.
    pub fn begin_epoch(&mut self) {
        self.epoch += 1;
        self.sequence = 0;
        self.pending.clear();
        self.feet.clear();
        self.crashes.clear();
        self.shelter = Some(0.);
        self.shelter_error = None;
        self.passage.reset();
        self.tyre = TyreLatch::default();
        if let Some(p) = self.synth.as_mut() {
            p.synth.begin_epoch(self.epoch);
        }
    }
    /// The Original Hatch lifetime key (native hatch_key: epoch << 32 | 2).
    pub fn hatch_key(&self) -> u64 {
        (self.epoch << 32) | 2
    }
    /// The walker's lifetime key (native person-crash `b`: epoch << 32 | 1).
    pub fn walker_key(&self) -> u64 {
        (self.epoch << 32) | 1
    }
    fn stamp(&mut self) -> Result<EventStamp> {
        self.sequence = self
            .sequence
            .checked_add(1)
            .context("audio sequence exhausted")?;
        Ok(EventStamp {
            epoch: self.epoch,
            sequence: self.sequence,
        })
    }
    fn push(&mut self, recipe: serde_json::Value) {
        if self.pending.len() < BATCH {
            self.pending.push(recipe);
            self.played += 1;
        } else {
            self.dropped += 1;
        }
    }
    pub fn doors(&mut self, count: u8, game: &Game, camera: Camera) -> Result<()> {
        self.doors_at(&[([game.car.x, game.car.y], count)], game, camera)
    }
    pub fn doors_at(
        &mut self,
        events: &[([f64; 2], u8)],
        game: &Game,
        camera: Camera,
    ) -> Result<()> {
        ensure!(
            events.len() <= 3
                && events
                    .iter()
                    .all(|(p, n)| *n <= 8 && p.iter().all(|v| v.is_finite())),
            "actual bounded body door events"
        );
        let count: usize = events.iter().map(|(_, n)| usize::from(*n)).sum();
        // Actual Car.swing returns a count, never a mask or inferred animation edge.
        ensure!(
            count <= 16,
            "door event count exceeds bounded browser voices"
        );
        let listener = if game.driving {
            [game.car.x, game.car.y]
        } else {
            [game.walker.x, game.walker.y]
        };
        let right = fg::ear_right(&camera);
        for (position, count) in events {
            let spatial = DoorSpatial::from_positions(
                Listener {
                    east: listener[0],
                    north: listener[1],
                    right,
                },
                *position,
            );
            for _ in 0..*count {
                let stamp = self.stamp()?;
                self.door_total += 1;
                if let Ok(recipe) = door_recipe(
                    Gate {
                        running: self.running,
                        on: self.on,
                        playing: !game.paused,
                    },
                    self.seconds,
                    spatial,
                    || self.random.draw(),
                ) {
                    self.push(serde_json::json!({"sample":"door","sequence":stamp.sequence,"offset":recipe.offset,"duration":recipe.duration,"rate":recipe.rate,"gain":recipe.gain,"pan":recipe.pan,"lowpass":recipe.lowpass,"q_db":recipe.q_db}));
                }
            }
        }
        Ok(())
    }
    /// Native refresh_shelter on the render clock: an eye-view gait sample,
    /// passage from the actual Source sound receipt, roofs from the Source
    /// 3x3 roof cohort (`roof`). No sample means open air (0), as native.
    pub fn refresh_shelter(
        &mut self,
        sample: Option<PassageSample>,
        passage: impl FnMut(f64, f64) -> Result<bool, surface::Error>,
        roof: impl FnMut(f64, f64) -> Result<f64, surface::Error>,
    ) {
        let Some(sample) = sample else {
            self.shelter = Some(0.);
            self.shelter_error = None;
            return;
        };
        match self.passage.sample(sample, passage, roof) {
            Ok(v) => {
                self.shelter = Some(v);
                self.shelter_error = None;
            }
            Err(e) => {
                self.shelter = None;
                self.shelter_error = Some(e);
            }
        }
    }
    /// One actual gait contact (native order: after the step's crashes). Uses
    /// the previous shelter latch; missing footing/shelter never becomes dry
    /// hard ground. Called only while sound is on (native audio_clock.on()).
    pub fn footfall(
        &mut self,
        kind: Contact,
        strength: f64,
        footing: Result<surface::Footing, surface::Error>,
    ) -> Result<()> {
        let footing_shared = footing.ok().map(|f| match f {
            surface::Footing::Hard => Footing::Hard,
            surface::Footing::Grass => Footing::Grass,
            surface::Footing::Gravel => Footing::Gravel,
            surface::Footing::Snow => Footing::Snow,
        });
        let input = FootfallInput {
            kind,
            strength,
            footing: footing_shared,
            shelter: self.shelter,
            reflections_ready: false,
        };
        let stamp = self.stamp()?;
        let (gate, seconds) = (self.gate(), self.feet_seconds);
        let random = &mut self.random;
        let delivery = self.picker.recipe(gate, seconds, input, || random.draw());
        if let Ok(r) = delivery {
            self.push(serde_json::json!({"sample":"feet","sequence":stamp.sequence,"offset":r.offset,"duration":r.duration,"rate":r.rate,"gain":r.gain}));
        }
        self.feet.push(FootRecord {
            stamp,
            kind,
            strength,
            footing: footing_shared,
            world_error: footing.err(),
            shelter: self.shelter,
            delivery: delivery.map(|_| ()),
        });
        Ok(())
    }
    /// Source tyre material on the render clock (native update_audio_frame
    /// order: just before the one Sound.update). The shared Source surfaceT
    /// latch queries the occupied car's own position every 0.2 s while
    /// driving. The streets come from the resident Source tiles' own street
    /// receipts, in Source around order. A tile that is not resident or has no
    /// receipt, a legacy (non-Source) world, or a refused batch is a missing
    /// surface: the squeal stays silent, never asphalt. Before the synth (and
    /// its paid query scratch) exists nothing consumes the material, so the
    /// latch waits and queries on the first driving frame after activation.
    pub(crate) fn tyre_material(&mut self, view: &crate::source::View<'_>, game: &Game, dt: f64) {
        let Some(paid) = self.synth.as_mut() else {
            return;
        };
        let revision = match view {
            crate::source::View::Source(g) => Some(street_revision(g.cache)),
            crate::source::View::Legacy(_) => None,
        };
        let (nearby, queries) = (&mut paid.tyre_tiles, &mut self.tyre_queries);
        self.tyre.material(game.driving, dt, revision, || {
            *queries += 1;
            tyre_surface(view, nearby, game.car.x, game.car.y)
        });
    }
    /// Once per render frame: the actual occupied car (or none) for the
    /// shared Source Sound.update, with the latched tyre material and the
    /// current Weather wetness (native update_audio_frame).
    pub fn foreground(&mut self, mut frame: fg::Frame, wet: f64) -> Option<fg::Submission> {
        frame.surface = self.tyre.surface().map(|s| match s {
            TyreSurface::Asphalt => fg::Surface::Asphalt,
            TyreSurface::Setts => fg::Surface::Setts,
            TyreSurface::Pavers => fg::Surface::Pavers,
            TyreSurface::Pavement => fg::Surface::Pavement,
        });
        frame.wet = Some(wet);
        self.synth.as_mut().map(|p| p.synth.foreground(frame))
    }
    /// Source WeatherSound.update (native Events::weather): the owned Weather
    /// conditions with the latched shelter, once per render frame on the
    /// Source world. An unavailable shelter is reported, never a dry frame.
    pub fn weather(&mut self, conditions: sop_core::weather::Conditions) {
        match fg::WeatherFrame::from_conditions(conditions, self.shelter) {
            Ok(frame) => {
                self.weather_error = None;
                let random = &mut self.random;
                if let Some(p) = self.synth.as_mut() {
                    self.weather_calls += 1;
                    p.synth.weather(frame, || random.draw());
                }
            }
            Err(e) => self.weather_error = Some(e),
        }
    }
    /// Source city Ambience update (native order: after weather). Its 150 m
    /// query scratch is paid with the synth, so nothing runs before that.
    pub(crate) fn ambience(
        &mut self,
        dt: f64,
        game: &Game,
        progress: &sop_app::progress::Progress,
        view: &crate::source::View<'_>,
    ) {
        let gate = self.gate();
        let shelter = self.shelter;
        if let Some(p) = self.synth.as_mut() {
            self.world
                .update(dt, game, progress, view, shelter, &mut p.world_tiles, gate);
        }
    }
    /// Source footfall density (footfall.json, the encoded footfall.png and
    /// the page's decoded pixels), paid from the Source cache first.
    pub fn density(
        &mut self,
        cache: Option<&Cache<PreparedTile>>,
        meta: &[u8],
        png: &[u8],
        rgba: &[u8],
    ) -> Result<()> {
        self.world.admit_density(cache, meta, png, rgba)
    }
    /// The page decoded the seven Source ambience loops for one context:
    /// exact admission, then the Source start offsets from the audio stream.
    pub fn ambience_attach(
        &mut self,
        generation: u32,
        frames: &[u32],
    ) -> Result<[f64; world::LOOPS]> {
        let random = &mut self.random;
        self.world.attach(generation, frames, || random.draw())
    }
    pub fn ambience_detach(&mut self) {
        self.world.detach();
    }
    pub fn ambience_targets(&self, out: &mut [f64; world::TARGET_WORDS]) {
        self.world.write_targets(out);
    }
    /// One actual ordered crash notification at the listener of that moment.
    pub fn crash(&mut self, input: fg::CrashInput, listener: fg::Listener) -> Result<()> {
        let stamp = self.stamp()?;
        let random = &mut self.random;
        let delivery = self
            .synth
            .as_mut()
            .map(|p| p.synth.crash(input, listener, || random.draw()));
        self.crashes.push(CrashRecord {
            stamp,
            input,
            occupied: listener.occupied,
            delivery,
        });
        Ok(())
    }
    /// The listener at the event: the active actor, its occupied lifetime and
    /// the cached camera's ear right (native crash listener).
    pub fn listener(game: &Game, key: u64, camera: Option<Camera>) -> fg::Listener {
        let (x, y) = if game.driving {
            (game.car.x, game.car.y)
        } else {
            (game.walker.x, game.walker.y)
        };
        fg::Listener {
            x,
            y,
            occupied: game.driving.then_some(key),
            right: camera.as_ref().and_then(fg::ear_right),
        }
    }
    /// Drain of the actual successful occupied step (native Events::crashes):
    /// copied notifications in order, never Game.last_impact.
    pub fn impacts(
        &mut self,
        impacts: sop_core::play::native_car::Impacts,
        key: u64,
        listener: fg::Listener,
    ) -> Result<()> {
        use sop_core::driving::motion::ImpactKind;
        for impact in impacts.iter() {
            let kind = match impact.kind {
                ImpactKind::Car => fg::CrashKind::Car,
                ImpactKind::Wall => fg::CrashKind::Wall,
                ImpactKind::Post => fg::CrashKind::Post,
                ImpactKind::Fence => fg::CrashKind::Fence,
                ImpactKind::Hedge => fg::CrashKind::Hedge,
                ImpactKind::Rail => fg::CrashKind::Rail,
            };
            self.crash(
                fg::CrashInput {
                    a: key,
                    b: None,
                    speed: impact.speed,
                    kind,
                    x: impact.x,
                    y: impact.y,
                    mass: impact.mass,
                },
                listener,
            )?;
        }
        Ok(())
    }
    /// Source person knock by the occupied car (native person contacts):
    /// the car lifetime and the walker lifetime, Kind::Person.
    pub fn person(
        &mut self,
        car: u64,
        point: [f64; 2],
        speed: f64,
        mass: f64,
        listener: fg::Listener,
    ) -> Result<()> {
        let b = Some(self.walker_key());
        self.crash(
            fg::CrashInput {
                a: car,
                b,
                speed,
                kind: fg::CrashKind::Person,
                x: point[0],
                y: point[1],
                mass,
            },
            listener,
        )
    }
    pub fn take(&mut self) -> Result<String> {
        let json = serde_json::to_string(&self.pending)?;
        self.clear();
        Ok(json)
    }
    pub fn snapshot(&self) -> serde_json::Value {
        let feet: Vec<_> = self.feet.recent().map(|r| serde_json::json!({"epoch":r.stamp.epoch,"sequence":r.stamp.sequence,
            "kind":match r.kind{Contact::Step=>"step",Contact::Land=>"land"},"strength":r.strength,"footing":r.footing,
            "world_error":r.world_error.map(|e|format!("{e:?}")),"shelter":r.shelter,
            "delivery":match r.delivery{Ok(())=>"recipe".to_owned(),Err(e)=>format!("{e:?}")}})).collect();
        let crashes: Vec<_> = self.crashes.recent().map(|r| serde_json::json!({"epoch":r.stamp.epoch,"sequence":r.stamp.sequence,
            "a":r.input.a,"b":r.input.b,"kind":r.input.kind,"speed":r.input.speed,"mass":r.input.mass,"point":[r.input.x,r.input.y],
            "occupied":r.occupied,"delivery":r.delivery.map_or_else(||"no_synth".to_owned(),|d|format!("{d:?}"))})).collect();
        serde_json::json!({"door_events":self.door_total,"recipes":self.played,"dropped":self.dropped,"pending":self.pending.len(),
            "running":self.running,"on":self.on,"playing":self.playing,"sample_ready":self.seconds.is_some(),"feet_ready":self.feet_seconds.is_some(),
            "epoch":self.epoch,"sequence":self.sequence,
            "feet":{"calls":self.feet.total,"shelter":self.shelter,"shelter_error":self.shelter_error.map(|e|format!("{e:?}")),"shelter_source":"sound_receipt_passage+source_roof_cohort","recent":feet},
            "crashes":{"observed":self.crashes.total,"recent":crashes},
            "synth":self.synth.as_ref().map(|p|{let mut s=p.synth.status();
                s["synth_retained_bytes"]=s["retained_bytes"].take();s["retained_bytes"]=p.retained_bytes().into();
                s["tyre_query_bytes"]=p.tyre_tiles.retained_bytes().into();s["world_query_bytes"]=p.world_tiles.retained_bytes().into();
                s["cpu_charge"]=p.charge.bytes().into();s["invoice"]=Paid::invoice().ok().into();s}),
            "weather":{"calls":self.weather_calls,"input_error":self.weather_error,"source":"progress.weather+shelter"},
            "world":self.world.status(),
            "ledger":{"synth":self.synth.as_ref().map(|p|p.charge.bytes()),"density":self.world.density_bytes(),
                "total":self.synth.as_ref().map_or(0,|p|p.charge.bytes())+self.world.density_bytes()},
            "output":format!("{:?}",self.output),
            "synth_error":self.synth_error,
            "tyre":{"surface":self.tyre.last().and_then(Result::ok),"error":self.tyre.last().and_then(Result::err).map(|e|format!("{e:?}")),
                "refresh_in":self.tyre.refresh_in(),"revision":self.tyre.revision(),"queries":self.tyre_queries,
                "tiles":self.synth.as_ref().map(|p|p.tyre_tiles.entries().len()),"source":"tile_street_receipts"},
            "scope":"shared_source_doors_footfalls_engine_tyres_crashes_weather_city_ambience"})
    }
}

/// One Source roof cohort member (native precipitation_roof membership): a
/// cell whose centre is not in the actual Source coverage is out of the map.
/// An in-map cell counts only as the CURRENT resident whose CPU payload is
/// admitted (Collision or later, so GPU recovery keeps it), whose World owns
/// this cell of this very source map, whose requested Shell receipt (the
/// no-IPR buildings) exists for that map, AND whose World certifies its
/// canonical raw roof contributor set (OSM, IPR, requested landmark and
/// shelter contributors) through `source_roof_readiness()`. A coarse or
/// historical World without that certificate stays Missing even when it
/// requested no Shell. Its top is the World's own `rooftop_owned` (prepared
/// roofs, actual shelters, landmark replacement roofs); nothing here builds
/// roofs. Allocation free.
///
/// PENDING (Root/World batch): `World::source_roof_readiness()` returning a
/// Copy readiness value with `is_ready()` is the agreed World-owned API and
/// does not exist on base 1989da4c; this call type-checks only once that
/// implementation is merged. No stub or fallback is provided here.
fn roof_member(
    g: &sop_world::cache_ground::CacheGround<'_>,
    id: TileId,
    x: f64,
    y: f64,
) -> RoofMember {
    use sop_world::streaming::Readiness;
    let index = g.index;
    let centre = [
        (f64::from(id.0) + 0.5) * index.tile - index.origin[0],
        (f64::from(id.1) + 0.5) * index.tile - index.origin[1],
    ];
    if g.coverage.at(centre) != Some(id) {
        return RoofMember::OutOfDomain;
    }
    let Some(r) = g.cache.resident(id) else {
        return RoofMember::Missing;
    };
    let Some(tile) = r.payload.as_ref().filter(|_| {
        matches!(
            r.readiness,
            Readiness::Collision | Readiness::Coarse | Readiness::Fine
        )
    }) else {
        return RoofMember::Missing;
    };
    let world = &tile.world;
    let owned = std::sync::Arc::ptr_eq(&world.index, index)
        && world
            .tiles
            .iter()
            .any(|t| t.metadata.i == id.0 && t.metadata.j == id.1)
        && (!tile.shell_requested
            || matches!(&tile.shell, Ok(Some(shell)) if shell.owns(index)))
        && world.source_roof_readiness().is_ready();
    if !owned {
        return RoofMember::Missing;
    }
    RoofMember::Ready(world.rooftop_owned(x, y))
}
/// The browser's precipitation roof (native `precipitation_roof`): the
/// highest owned roof over the point in the Source 3x3 home-tile cohort.
/// Known -Infinity only when every in-map member is ready; a point outside
/// the Source map uses the grid cell it lies in, whose out-of-map members are
/// absent by definition. Missing/stale/cancelled members, a legacy world or a
/// countryside map (no browser owner) are Missing(RoofCoverage).
pub(crate) fn roof(
    view: &crate::source::View<'_>,
    x: f64,
    y: f64,
) -> Result<f64, surface::Error> {
    let crate::source::View::Source(g) = view else {
        return Err(surface::Error::Missing(Missing::RoofCoverage));
    };
    if !x.is_finite() || !y.is_finite() || x.abs() > 1e9 || y.abs() > 1e9 {
        return Err(surface::Error::Invalid);
    }
    let home = match g.coverage.at([x, y]) {
        Some(id) => id,
        None if g.index.countryside.is_none() => {
            let cell = |v: f64, origin: f64| ((v + origin) / g.index.tile).floor();
            let c = [cell(x, g.index.origin[0]), cell(y, g.index.origin[1])];
            if !c
                .iter()
                .all(|v| (f64::from(i32::MIN + 1)..=f64::from(i32::MAX - 1)).contains(v))
            {
                return Err(surface::Error::Invalid);
            }
            TileId(c[0] as i32, c[1] as i32)
        }
        None => return Err(surface::Error::Missing(Missing::RoofCoverage)),
    };
    surface::roof_cohort([home.0, home.1], |[i, j]| {
        roof_member(g, TileId(i, j), x, y)
    })
}
/// Native `precipitation_top`: the actual ready ground, every upper deck and
/// the roof cohort over the point. Any unready/invalid part is an error,
/// which footing reports as Missing(Exposure).
pub(crate) fn precipitation_top(
    view: &crate::source::View<'_>,
    x: f64,
    y: f64,
) -> Result<f64, surface::Error> {
    use sop_core::play::Ground;
    let exposure = surface::Error::Missing(Missing::Exposure);
    if !view.ready(x, y) {
        return Err(exposure);
    }
    let mut top = view.terrain_height(x, y);
    if !top.is_finite() {
        return Err(exposure);
    }
    let mut valid = true;
    view.each_level(x, y, &mut |level, h| {
        if level > 0 {
            if h.is_finite() {
                top = top.max(h);
            } else {
                valid = false;
            }
        }
    });
    if !valid {
        return Err(exposure);
    }
    top = top.max(roof(view, x, y)?);
    if top.is_finite() { Ok(top) } else { Err(exposure) }
}
/// The shelter latch key (native `Streaming::joined`): the source map and the
/// revision of every resident roof owner. A bounded 64-bit cache key, not a
/// unique proof: retiring, re-admitting or regenerating a tile alters it
/// except on a hash collision. A map address can be reused after a load, so
/// `Audio::begin_epoch` independently resets the PassageCache at every
/// Source epoch transition. GPU recovery keeps CPU payloads and generations,
/// so it keeps the key. Bounded by the resident cache, no allocation.
pub(crate) fn roof_revision(view: &crate::source::View<'_>) -> u64 {
    use sop_world::streaming::Readiness;
    let crate::source::View::Source(g) = view else {
        return 0;
    };
    let map = std::sync::Arc::as_ptr(g.index) as usize as u64;
    map.wrapping_mul(0x94d0_49bb_1331_11eb)
        ^ surface::cohort_revision(g.cache.residents().map(|r| {
            let ready = r.payload.is_some()
                && matches!(
                    r.readiness,
                    Readiness::Collision | Readiness::Coarse | Readiness::Fine
                );
            ([r.ticket.tile.0, r.ticket.tile.1], r.ticket.generation, ready)
        }))
}
/// Native contact footing for the walker (main.rs step order): perch
/// override, the actual Source sound receipt at the walker's admitted layer,
/// then the weather cover/clearing. With cover > 0.48 snow needs the
/// exposure: the actual precipitation top (ground, decks, Source roof
/// cohort). An unready or missing part is Missing(Exposure), never a guessed
/// open sky or ceiling.
pub(crate) fn footing(
    view: &crate::source::View<'_>,
    game: &Game,
    cover: f64,
    cleared: f64,
) -> Result<surface::Footing, surface::Error> {
    use sop_core::play::Ground;
    let w = &game.walker;
    let base = if w.perch > 0.25 {
        Ok(surface::Footing::Hard)
    } else {
        match view {
            crate::source::View::Source(g) => {
                let tile = g
                    .coverage
                    .at([w.x, w.y])
                    .and_then(|id| g.cache.resident(id))
                    .and_then(|r| r.payload.as_ref())
                    .ok_or(surface::Error::Missing(Missing::Tile))?;
                tile.sound
                    .as_ref()
                    .map_err(|_| surface::Error::Missing(Missing::Preparation))?
                    .foot_surface(
                        w.x,
                        w.y,
                        game.walker_support.level.unwrap_or(0),
                        view.ready(w.x, w.y) && game.walker_support.height.is_some(),
                    )
            }
            crate::source::View::Legacy(_) => Err(surface::Error::Missing(Missing::Tile)),
        }
    };
    let mesh_y = game.walker_support.view(view).height(w.x, w.y) + w.visual_offset();
    base.and_then(|base| {
        let exposure = if cover > 0.48 {
            precipitation_top(view, w.x, w.y).ok()
        } else {
            None
        };
        surface::contact_footing(base, w.perch, mesh_y, Some((cover, cleared)), exposure)
    })
}
/// Native Navigation::tyre_surface over the browser's resident tiles. The
/// order is: an invalid point, then the car's own tile missing from coverage,
/// then the 20 m Source around, then every named tile's admitted street receipt.
fn tyre_surface(
    view: &crate::source::View<'_>,
    nearby: &mut NearbyTiles,
    x: f64,
    y: f64,
) -> Result<TyreSurface, surface::Error> {
    let crate::source::View::Source(g) = view else {
        return Err(surface::Error::Missing(Missing::GraphCoverage));
    };
    if !x.is_finite() || !y.is_finite() {
        return Err(surface::Error::Invalid);
    }
    if g.coverage.at([x, y]).is_none() {
        return Err(surface::Error::Missing(Missing::GraphCoverage));
    }
    g.coverage
        .around([x, y], TYRE_RADIUS, nearby)
        .map_err(|_| surface::Error::Limit)?;
    let mut tiles: [Option<&[RawStreetEdge]>; TYRE_TILES] = [None; TYRE_TILES];
    for (slot, &(_, id)) in tiles.iter_mut().zip(nearby.entries()) {
        *slot = g
            .cache
            .resident(id)
            .and_then(|r| r.payload.as_ref())
            .and_then(|p| p.navigation.as_ref().ok())
            .map(|n| n.drive.as_slice());
    }
    surface::tyre_surface_streets(x, y, true, &tiles[..nearby.entries().len()])
}
/// Browser counterpart of the native navigation revision. It changes whenever
/// the set of resident tiles holding a street receipt changes. It is bounded
/// by the resident cache and does not allocate.
fn street_revision(cache: &Cache<PreparedTile>) -> u64 {
    cache
        .residents()
        .filter(|r| r.payload.as_ref().is_some_and(|p| p.navigation.is_ok()))
        .fold(0u64, |sum, r| {
            let t = r.ticket;
            let id = ((u64::from(t.tile.0 as u32) << 32) | u64::from(t.tile.1 as u32))
                ^ t.generation.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            sum.wrapping_add(id.wrapping_mul(0xbf58_476d_1ce4_e5b9) | 1)
        })
}
/// Passage query on the Source sound receipt (native Streaming::passage_at).
pub(crate) fn passage(
    view: &crate::source::View<'_>,
    x: f64,
    y: f64,
) -> Result<bool, surface::Error> {
    match view {
        crate::source::View::Source(g) => g
            .coverage
            .at([x, y])
            .and_then(|id| g.cache.resident(id))
            .and_then(|r| r.payload.as_ref())
            .ok_or(surface::Error::Missing(Missing::Tile))?
            .sound
            .as_ref()
            .map_err(|_| surface::Error::Missing(Missing::Preparation))?
            .passage_at(x, y),
        crate::source::View::Legacy(_) => Err(surface::Error::Missing(Missing::Tile)),
    }
}
