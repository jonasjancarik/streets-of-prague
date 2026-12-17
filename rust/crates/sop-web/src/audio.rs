//! Browser playback consumes shared Source recipes and actual presentation
//! events. One owner for the browser's Source sound: door shuts and
//! footfalls/landings are shared Source recipes the page plays as recorded
//! one-shots; engine/drivetrain/tyres, crashes and the weather (rain, snow
//! wind, thunder), the passing traffic (`traffic_audio`, the actual Traffic
//! agents), the traffic horns and bicycle bells (`foreground_audio::horns`,
//! once per accepted step) and the player's own held horn/bicycle bell
//! (`foreground_audio::player_horn`, on input edges) are the shared native
//! Source graphs (`foreground_audio`)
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
        self as surface, Missing, PassageCache, PassageSample, TyreLatch, TyreSurface,
    },
    streaming::{Cache, NearbyTiles, TemporaryCpu},
    tile_job::PreparedTile,
};

/// Recent typed records per domain (Copy, preallocated, overwritten).
const HISTORY: usize = 16;
/// Page batch bound (`audio.mjs` refuses more); extra recipes are counted.
const BATCH: usize = 8;
/// Complete owned NPC notice batch and both bounded collected vectors. Reserve
/// this once from the City's already Cache-paid Graph before any Scene step.
pub(crate) const NPC_IMPACT_BYTES: usize =
    std::mem::size_of::<sop_physics::npc_prop_impacts::Batch>()
    + sop_physics::npc_prop_impacts::ACTORS
        * (std::mem::size_of::<sop_physics::npc_prop_impacts::Event>()
            + std::mem::size_of::<sop_physics::npc_prop_impacts::Intrinsic>());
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

/// The synth, the Source tyre and ambience query scratch, the Source passing
/// traffic input scratch, the honk origin index and the one Source-cache loan
/// that paid for all of them (dropped after them).
///
/// The Synth struct itself (52,288 B on wasm32 before the inline toot tails;
/// the invoice reads its actual `size_of`) is heap-owned. That box is
/// the `size_of::<Synth>()` term of `Synth::retained_bytes_bound`, so the
/// existing invoice pays for it before it is allocated. Inline, it would
/// make `Option<Paid>`, and with it `Audio` and `WebGame`, 52 KB larger even
/// while it is `None`. Every `WebGame` temporary in the async startup poll
/// frames would then carry those bytes, and with them the R78 Bus startup
/// overran the 1 MiB Wasm stack. Only the pointer, the scratch and honk
/// index headers and the loan stay inline.
struct Paid {
    synth: Box<Synth>,
    tyre_tiles: NearbyTiles,
    world_tiles: NearbyTiles,
    traffic_inputs: Vec<crate::traffic_audio::Input>,
    /// The native 1,024-row honk origin index (`fg::horns`), keyed by full
    /// City id, rebuilt in place each accepted step.
    honk_index: fg::horns::Index,
    charge: TemporaryCpu,
}
impl Paid {
    /// The whole permanent audio invoice: the shared synth (engine, crash,
    /// weather, passing traffic, toot and player horn graphs, all ten block
    /// channels) plus
    /// the fixed `around` scratch of the Source tyre (20 m) and ambience
    /// (150 m) queries, the passing traffic input scratch (one entry per
    /// possible agent) and the honk origin index (one row per possible origin).
    fn invoice() -> Result<usize> {
        Synth::retained_bytes_bound()?
            .checked_add(NearbyTiles::retained_bytes_bound(TYRE_TILES)?)
            .and_then(|n| n.checked_add(NearbyTiles::retained_bytes_bound(world::TILES).ok()?))
            .and_then(|n| n.checked_add(crate::traffic_audio::scratch_bytes()))
            .and_then(|n| n.checked_add(fg::horns::Index::bytes_bound()))
            .context("audio invoice overflow")
    }
    fn retained_bytes(&self) -> usize {
        self.synth.retained_bytes()
            + self.tyre_tiles.retained_bytes()
            + self.world_tiles.retained_bytes()
            + self.traffic_bytes()
            + self.honk_index.bytes()
    }
    fn traffic_bytes(&self) -> usize {
        self.traffic_inputs.capacity() * std::mem::size_of::<crate::traffic_audio::Input>()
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
    /// Source passing traffic adapter (actual Traffic agents; counters only).
    traffic: crate::traffic_audio::State,
    /// Source traffic horns/bells adapter (accepted steps; counters only).
    horns: fg::horns::State,
    /// The player's own horn/bell input (Source honk; counters only).
    player_horn: fg::player_horn::State,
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
            traffic: crate::traffic_audio::State::default(),
            horns: fg::horns::State::default(),
            player_horn: fg::player_horn::State::default(),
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
                traffic_inputs: crate::traffic_audio::scratch()?,
                honk_index: fg::horns::Index::new(),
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
        // Native Events::reset: the horn is no longer held; the synth epoch
        // retires the player's Horn graph.
        self.player_horn.reset();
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
            third: false,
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
    pub(crate) fn bind_source_density(&mut self,source:&std::sync::Arc<world::Density>)->Result<()>{self.world.bind_source_density(source)}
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
    /// Source passing traffic, once per render frame after the Ambience
    /// (Source Sound.update order). `sources` borrows the actual Traffic
    /// agents, or says why they are unknown. Before the synth exists the
    /// agents are still read and checked, and the update is NoDevice.
    pub(crate) fn traffic(
        &mut self,
        sources: crate::traffic_audio::Sources<'_>,
        listener: crate::traffic_audio::Listener,
    ) -> crate::traffic_audio::Outcome {
        let device = self
            .synth
            .as_mut()
            .map(|p| (&mut p.traffic_inputs, p.synth.traffic()));
        self.traffic.update(sources, listener, device)
    }
    /// Source `Traffic.onHonk` -> `Sound.toot` for ONE accepted traffic step
    /// (native order: right after the step, before the next replaces its
    /// events): the step's ordered events, its exact pre-controller origins,
    /// the stamp (City scene epoch, `step_sequence`) and the accepted pose's
    /// listener. Consumed once, synth or not; a horn's two pitch draws come
    /// from this audio stream only after its tail is reserved. Returns the
    /// latest non-duplicate outcome for Settings > Sound.
    pub(crate) fn honks(
        &mut self,
        step: EventStamp,
        events: &[crate::native_traffic::Event],
        origins: &[crate::native_traffic::HonkOrigin],
        cycles: &[crate::native_traffic::CycleHonkOrigin],
        listener: crate::traffic_audio::Listener,
    ) -> Option<fg::horns::Outcome> {
        let ear = fg::horns::Ear {
            x: listener.x,
            y: listener.y,
            right: listener.right,
        };
        let random = &mut self.random;
        let device = self
            .synth
            .as_mut()
            .map(|p| (&mut p.honk_index, &mut *p.synth));
        self.horns
            .consume(step, events, origins, cycles, ear, device, || random.draw());
        self.horns.outcome()
    }
    /// Source `honk(on)` for the player's own horn or bicycle bell: one
    /// press or release edge of Q, controller Y or the touch Horn (and the
    /// host's releases on pause, focus loss and suspend), with the actual
    /// controlled body's kind. No random draw; nothing before the synth.
    pub fn horn(&mut self, on: bool, game: &Game) -> Option<fg::horns::HornSubmit> {
        let synth = self.synth.as_mut().map(|p| &mut *p.synth);
        self.player_horn.input(on, game, synth)
    }
    /// Source per-frame horn rule: held after leaving the vehicle stops.
    pub fn horn_frame(&mut self, game: &Game) {
        let synth = self.synth.as_mut().map(|p| &mut *p.synth);
        self.player_horn.frame(game, synth);
    }
    /// The player's horn voice exists (prepaid synth) and its input is wired.
    pub fn police(&mut self,police:&crate::native_police::State,game:&Game,owned:Option<sop_core::city_identity::CityActorId>,ground:&impl sop_core::play::Ground,camera:Option<Camera>)->Result<()>{
        use sop_core::play::Ground as _;
        let z=if game.driving{game.car_support.view(ground).height(game.car.x,game.car.y)}else{game.walker.flight.as_ref().map_or_else(||game.walker_support.view(ground).height(game.walker.x,game.walker.y),|f|f.height)};
        let random=&mut self.random;
        if let Some(p)=self.synth.as_mut(){p.synth.police(police,game,owned,z,camera.as_ref().and_then(fg::ear_right),||random.draw())?;}Ok(())
    }
    pub fn police_shot(&mut self,from:[f64;3],game:&Game,camera:Camera){
        let at=if game.driving{[game.car.x,game.car.y]}else{[game.walker.x,game.walker.y]};let random=&mut self.random;
        if let Some(p)=self.synth.as_mut(){p.synth.shot(from,at,fg::ear_right(&camera),&mut||random.draw());}
    }
    pub fn player_horn_ready(&self) -> bool {
        self.synth.is_some()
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
    /// Same Native NPC notification order: landing, actual prop notices, wall.
    /// Physics already applied damage to the real body; this emits audio only.
    pub fn npc_impacts(
        &mut self,
        batch: &sop_physics::npc_prop_impacts::Batch,
        listener: fg::Listener,
    ) -> Result<()> {
        ensure!(batch.events().all(|e| e.contact.body.is_some()), "foreign NPC audio body");
        for event in batch.intrinsic() {
            self.impacts(sop_core::play::native_car::Impacts::from_records([event.records[0], None])
                .map_err(|e| anyhow::anyhow!("NPC landing audio: {e:?}"))?, event.body.encoded(), listener)?;
        }
        for event in batch.events() {
            let r = &event.contact;
            let Some(n) = r.notice else { continue };
            let body = r.body.context("actual NPC audio owner")?.encoded();
            self.crash(fg::CrashInput {
                a: if n.by_prop { batch.prop_key(r.row) } else { body },
                b: (!r.rule.landing() && n.by_prop).then_some(body),
                kind: if r.rule.standing() { fg::CrashKind::Wall }
                    else if r.rule.is_bench() { fg::CrashKind::Timber }
                    else { fg::CrashKind::Bin },
                speed: n.speed, x: r.point[0], y: -r.point[2], mass: n.mass,
            }, listener)?;
        }
        for event in batch.intrinsic() {
            self.impacts(sop_core::play::native_car::Impacts::from_records([event.records[1], None])
                .map_err(|e| anyhow::anyhow!("NPC wall audio: {e:?}"))?, event.body.encoded(), listener)?;
        }
        Ok(())
    }
    /// Source person knock by the occupied car (native person contacts):
    /// the car lifetime and the walker lifetime, Kind::Person.
    pub fn person(
        &mut self,
        car: u64,
        victim: Option<sop_core::city_identity::CityActorId>,
        point: [f64; 2],
        speed: f64,
        mass: f64,
        listener: fg::Listener,
    ) -> Result<()> {
        let b = Some(victim.map_or_else(||self.walker_key(), |id|id.encoded()));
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
                s["traffic_scratch_bytes"]=p.traffic_bytes().into();s["honk_index_bytes"]=p.honk_index.bytes().into();
                s["cpu_charge"]=p.charge.bytes().into();s["invoice"]=Paid::invoice().ok().into();s}),
            "weather":{"calls":self.weather_calls,"input_error":self.weather_error,"source":"progress.weather+shelter"},
            "world":self.world.status(),
            "traffic":self.traffic.status(self.synth.as_ref().map(Paid::traffic_bytes)),
            "horns":self.horns.status(self.synth.as_ref().map(|p|p.honk_index.bytes())),
            "player_horn":self.player_horn.status(self.player_horn_ready()),
            "ledger":{"synth":self.synth.as_ref().map(|p|p.charge.bytes()),"density":self.world.density_bytes(),
                "total":self.synth.as_ref().map_or(0,|p|p.charge.bytes())+self.world.density_bytes()},
            "output":format!("{:?}",self.output),
            "synth_error":self.synth_error,
            "tyre":{"surface":self.tyre.last().and_then(Result::ok),"error":self.tyre.last().and_then(Result::err).map(|e|format!("{e:?}")),
                "refresh_in":self.tyre.refresh_in(),"revision":self.tyre.revision(),"queries":self.tyre_queries,
                "tiles":self.synth.as_ref().map(|p|p.tyre_tiles.entries().len()),"source":"tile_street_receipts"},
            "scope":"shared_source_doors_footfalls_engine_tyres_crashes_weather_city_ambience_passing_traffic_horns_bells_player_horn_police_sirens_rotors_shots"})
    }
}

// One canonical World roof/exposure provider shared with the visible rain/snow bank.
pub(crate) use crate::roof::{roof,precipitation_top,roof_revision};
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
