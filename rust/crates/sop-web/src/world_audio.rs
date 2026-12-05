//! Browser Source city ambience (audio.ts Ambience): the crowd, traffic,
//! night hum and bird loops, as loud and as muffled as Source soundmix.ts says
//! for where the player is and when. Rust owns every rule:
//!
//! - the shared Source targets (`sop-native/src/audio/ambience/targets.rs`,
//!   compiled unchanged: ambienceGains, ambienceMuffle, shelter, aloft);
//! - the native ambience input chain (native_ambience.rs) over the browser's
//!   resident Source tiles: the Source footfall density (paid when admitted),
//!   Source `around(150)` coverage, the tiles' own street receipts for
//!   roadNoise (`sop_world::ambience_spatial::road_noise_streets`), builtUp,
//!   the shelter latch, the Source clock, season and Weather;
//! - busyT's 0.5 s cadence on the render clock, frozen while paused;
//! - admission of the seven decoded recordings at their exact qualified
//!   Source frame counts, and their start offsets (Source
//!   `Math.random() * duration`) from the audio random stream.
//!
//! The encoded footfall.png is qualified by the native loader profile
//! (`ambience_spatial::qualified_gray8_png`) before the browser's decoded
//! pixels are believed.
//!
//! WebAudio is the output only: the page plays the seven loops through a
//! lowpass and a gain into the Source `city` bus and moves those two params
//! to the targets this owner queued (Source setTargetAtTime 2 s and 1 s).
//! The decoded PCM is the page's, as in Source; it never enters Wasm memory.
//! The browser has no aircraft, so `aloft` is Source's 0 for anyone not in a
//! helicopter.
use anyhow::{Context, Result, bail, ensure};
use sop_app::{progress::Progress, sound::Gate};
use sop_core::{network::RawStreetEdge, play::Game};
use sop_world::{
    ambience_spatial::{self as spatial, Beyond, FootfallMap, FootfallMeta, RefreshCadence},
    streaming::{Cache, NearbyTiles, TemporaryCpu},
    tile_job::PreparedTile,
};

#[allow(
    dead_code,
    reason = "shared native module; the browser reads the names, frames and targets"
)]
#[path = "../../sop-native/src/audio/ambience/targets.rs"]
mod targets;
pub use targets::{BirdSeason, Frame, NAMES, Name, Targets};

/// Source `footfall.around(x, y, 150)` and `edgesNear(x, y, ROAD_FAR = 150)`.
const RADIUS: f64 = 150.;
/// Tiles a 150 m Source `around` names in the browser's Source world (250 m
/// tiles name at most 9). Coverage refuses a query that needs more.
pub const TILES: usize = 16;
pub const LOOPS: usize = 7;
const RATE: f64 = 44_100.;
/// Page target array: sequence, seven gains, seven cutoffs.
pub const TARGET_WORDS: usize = 1 + 2 * LOOPS;

/// Why no Ambience update was made this frame (native InputError, plus
/// BuiltUp for a map whose countryside builtUp this host does not own).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputError {
    Pending,
    MissingWorld,
    Coverage,
    Graph,
    Spatial,
    Shelter,
    Season,
    BuiltUp,
}
/// Native ambience LoopControl::submit outcomes (no queue here, so no Full).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Submit {
    Queued,
    Held,
    MissingBank,
    Invalid,
}
#[derive(Clone, Copy, Debug)]
struct Cached {
    actor: [f64; 2],
    busy: f64,
    road: f64,
}
/// The admitted footfall density and the one Source-cache loan that paid for
/// it before it was allocated (dropped after it).
pub(crate) struct Density {
    pub(crate) map: FootfallMap,
    pub(crate) charge: TemporaryCpu,
}
enum DensityOwner{Local(Density),Source(std::sync::Arc<Density>)}
impl std::ops::Deref for DensityOwner{type Target=Density;fn deref(&self)->&Density{match self{Self::Local(d)=>d,Self::Source(d)=>d}}}
/// The seven loops the page decoded in one audio context, with the Source
/// start offsets (seconds) drawn for that context.
#[derive(Clone, Copy, Debug)]
struct Attached {
    generation: u32,
    offsets: [f64; LOOPS],
}

pub struct World {
    density: Option<DensityOwner>,
    source_density:bool,
    density_error: Option<String>,
    cadence: RefreshCadence,
    cached: Option<Cached>,
    input_error: Option<InputError>,
    spatial_error: Option<InputError>,
    queries: u64,
    calls: u64,
    attached: Option<Attached>,
    attach_rejected: u64,
    invalid: u64,
    sequence: u64,
    targets: Option<Targets>,
    last_frame: Option<Frame>,
    last_submit: Option<Submit>,
}
impl Default for World {
    fn default() -> Self {
        Self {
            density: None,
            source_density:false,
            density_error: None,
            cadence: RefreshCadence::new(),
            cached: None,
            input_error: Some(InputError::Pending),
            spatial_error: None,
            queries: 0,
            calls: 0,
            attached: None,
            attach_rejected: 0,
            invalid: 0,
            sequence: 0,
            targets: None,
            last_frame: None,
            last_submit: None,
        }
    }
}

impl World {
    /// Source loadFootfall into the shared FootfallMap: `meta` is footfall.json,
    /// `png` the encoded footfall.png (qualified here), `rgba` the browser's
    /// decoded pixels at the PNG's own size (Source drew it on a canvas and
    /// read the red channel). The map's exact retained bytes are reserved from
    /// the Source cache before it is allocated, and the transient red plane
    /// is reserved for the length of the admission. A refusal keeps ambience
    /// waiting with the error reported; nothing is guessed.
    pub fn admit_density(
        &mut self,
        cache: Option<&Cache<PreparedTile>>,
        meta: &[u8],
        png: &[u8],
        rgba: &[u8],
    ) -> Result<()> {
        let result = (|| {
            ensure!(self.density.is_none(), "footfall density already admitted");
            ensure!(
                meta.len() <= spatial::MAX_META_BYTES,
                "metadata exceeds 16 KiB"
            );
            let cache =
                cache.context("footfall density requires the Source tile cache admission")?;
            let meta =
                FootfallMeta::decode(meta).map_err(|e| anyhow::anyhow!("footfall.json {e:?}"))?;
            let [w, h] = spatial::qualified_gray8_png(png).map_err(|e| {
                anyhow::anyhow!(
                    "footfall.png: only current unprofiled opaque gray8 PNG is qualified ({e:?})"
                )
            })?;
            let cells = w * h;
            ensure!(
                rgba.len() == cells * 4,
                "decoded footfall pixels differ from the PNG size"
            );
            let bound = FootfallMap::retained_bytes_bound(&meta)
                .map_err(|e| anyhow::anyhow!("footfall bound {e:?}"))?;
            let charge = cache
                .reserve_temporary_cpu(bound)
                .with_context(|| format!("Source footfall density CPU admission ({bound} B)"))?;
            ensure!(
                cache.owns_temporary_cpu(&charge),
                "footfall density loan owner"
            );
            let scratch = cache
                .reserve_temporary_cpu(cells)
                .with_context(|| format!("Source footfall red plane admission ({cells} B)"))?;
            let mut red = Vec::new();
            red.try_reserve_exact(cells)?;
            for px in rgba.as_chunks::<4>().0 {
                // Gray8 decodes to equal channels, fully opaque.
                ensure!(
                    px[0] == px[1] && px[1] == px[2] && px[3] == 255,
                    "footfall pixels are not opaque gray"
                );
                red.push(px[0]);
            }
            let map = FootfallMap::from_red(meta, [w, h], &red)
                .map_err(|e| anyhow::anyhow!("footfall raster {e:?}"))?;
            drop(red);
            drop(scratch);
            ensure!(
                map.retained_bytes() <= charge.bytes(),
                "footfall density exceeds its paid invoice"
            );
            Ok(Density { map, charge })
        })();
        match result {
            Ok(d) => {
                self.density = Some(DensityOwner::Local(d));
                self.density_error = None;
                Ok(())
            }
            Err(e) => {
                self.density_error = Some(format!("{e:#}"));
                Err(e)
            }
        }
    }
    /// The seven recordings the page decoded for context `generation`, as
    /// frame counts in Source AMBIENCE (NAMES) order. Admitted only at each
    /// clip's qualified Source length, once per context (native attach); the
    /// Source start offsets are then drawn, one per loop in that order.
    pub fn attach(
        &mut self,
        generation: u32,
        frames: &[u32],
        mut random: impl FnMut() -> f64,
    ) -> Result<[f64; LOOPS]> {
        let result = (|| {
            if self.attached.is_some_and(|a| a.generation == generation) {
                bail!("ambience already attached to this audio context");
            }
            ensure!(frames.len() == LOOPS, "seven Source ambience recordings");
            for (name, &n) in NAMES.into_iter().zip(frames) {
                ensure!(
                    n as usize == name.source_frames(),
                    "amb-{}: actual Source expects {} frames, the browser decoded {n}",
                    name.tag(),
                    name.source_frames()
                );
            }
            let mut offsets = [0.; LOOPS];
            for (i, name) in NAMES.into_iter().enumerate() {
                let r = random();
                ensure!((0. ..1.).contains(&r), "ambience start draw");
                offsets[i] = r * (name.source_frames() as f64 / RATE);
            }
            Ok(offsets)
        })();
        match result {
            Ok(offsets) => {
                self.attached = Some(Attached {
                    generation,
                    offsets,
                });
                Ok(offsets)
            }
            Err(e) => {
                self.attach_rejected += 1;
                Err(e)
            }
        }
    }
    /// The page's context closed: its loops are gone with it.
    pub fn detach(&mut self) {
        self.attached = None;
    }
    /// Native ambience spatial(): busyT on the render clock (0 while paused);
    /// a failed refresh keeps the last values but reports its error until a
    /// refresh succeeds.
    fn spatial(
        &mut self,
        dt: f64,
        actor: [f64; 2],
        view: &crate::source::View<'_>,
        nearby: &mut NearbyTiles,
    ) -> Result<(), InputError> {
        let density = &self.density.as_ref().ok_or(InputError::Pending)?.map;
        if self.cadence.advance(dt).map_err(|_| InputError::Spatial)? {
            self.queries += 1;
            match query(density, actor, view, nearby) {
                Ok(c) => {
                    self.cached = Some(c);
                    self.spatial_error = None;
                }
                Err(e) => {
                    self.spatial_error = Some(e);
                    return Err(e);
                }
            }
        }
        self.cached.ok_or(InputError::Pending)?;
        self.spatial_error.map_or(Ok(()), Err)
    }
    /// One Source Sound.update for the city (native ambience update order):
    /// the player (driving: the car), the latched shelter, the Source clock,
    /// season and Weather. Called once per render frame after the foreground
    /// and weather updates.
    #[allow(
        clippy::too_many_arguments,
        reason = "the native ambience update's own inputs"
    )]
    pub(crate) fn update(
        &mut self,
        dt: f64,
        game: &Game,
        progress: &Progress,
        view: &crate::source::View<'_>,
        shelter: Option<f64>,
        nearby: &mut NearbyTiles,
        gate: Gate,
    ) {
        let actor = if game.driving {
            [game.car.x, game.car.y]
        } else {
            [game.walker.x, game.walker.y]
        };
        if let Err(e) = self.spatial(if game.paused { 0. } else { dt }, actor, view, nearby) {
            self.input_error = Some(e);
            return;
        }
        let Some(shelter) = shelter else {
            self.input_error = Some(InputError::Shelter);
            return;
        };
        let Some(season) = sop_core::season::Season::at(progress.season_day) else {
            self.input_error = Some(InputError::Season);
            return;
        };
        let Some(cached) = self.cached else {
            self.input_error = Some(InputError::Pending);
            return;
        };
        self.input_error = None;
        let weather = progress.weather.conditions();
        let frame = Frame {
            busy: cached.busy,
            road: cached.road,
            hour: (progress.clock.t % 86400.) / 3600.,
            rain: weather.rain,
            snow: weather.snow,
            shelter,
            aloft: 0.,
            season: Some(BirdSeason {
                fresh: season.fresh,
                dry: season.dry,
                cold: season.cold,
            }),
        };
        self.calls += 1;
        self.last_frame = Some(frame);
        self.last_submit = Some(self.submit(frame, gate));
    }
    /// Native LoopControl::submit: held unless the context runs with sound
    /// on; nothing to move before the loops exist; Source targets otherwise.
    fn submit(&mut self, frame: Frame, gate: Gate) -> Submit {
        if !(gate.running && gate.on) {
            return Submit::Held;
        }
        if self.attached.is_none() {
            return Submit::MissingBank;
        }
        match targets::targets(frame) {
            Ok(t) => {
                self.sequence += 1;
                self.targets = Some(t);
                Submit::Queued
            }
            Err(_) => {
                self.invalid += 1;
                Submit::Invalid
            }
        }
    }
    /// The latest queued targets for the page: sequence (0 = none yet), the
    /// seven gains, then the seven lowpass cutoffs.
    pub fn write_targets(&self, out: &mut [f64; TARGET_WORDS]) {
        out[0] = self.sequence as f64;
        if let Some(t) = &self.targets {
            out[1..=LOOPS].copy_from_slice(&t.gains);
            out[1 + LOOPS..].copy_from_slice(&t.cutoffs);
        }
    }
    pub(crate) fn bind_source_density(&mut self,source:&std::sync::Arc<Density>)->Result<()>{
        ensure!(self.density.as_ref().is_none_or(|d|matches!(d,DensityOwner::Source(d) if std::sync::Arc::ptr_eq(d,source))),"ambience already owns another density raster");
        if self.density.is_none(){self.density=Some(DensityOwner::Source(source.clone()));self.source_density=true;self.density_error=None;}
        Ok(())
    }
    pub fn density_bytes(&self) -> usize {
        if self.source_density{0}else{self.density.as_ref().map_or(0, |d| d.charge.bytes())}
    }
    pub fn status(&self) -> serde_json::Value {
        let f = self.last_frame;
        serde_json::json!({
            "density":{"ready":self.density.is_some(),"error":self.density_error,"cpu_charge":self.density_bytes(),
                "retained_bytes":self.density.as_ref().map(|d|d.map.retained_bytes()),"samples":self.density.as_ref().map(|d|d.map.sample_count()),
                "owner":if self.source_density{"SourceJob"}else{"Audio"},"owner_cpu_charge":self.density.as_ref().map_or(0,|d|d.charge.bytes()),
                "size":self.density.as_ref().and_then(|d|d.map.meta()).map(|m|m.size())},
            "input_error":self.input_error.map(|e|format!("{e:?}")),"spatial_error":self.spatial_error.map(|e|format!("{e:?}")),
            "cached":self.cached.map(|c|serde_json::json!({"actor":c.actor,"busy":c.busy,"road":c.road})),
            "cadence_remaining":self.cadence.remaining(),"queries":self.queries,"calls":self.calls,
            "last_frame":f.map(|f|serde_json::json!({"busy":f.busy,"road":f.road,"hour":f.hour,"rain":f.rain,"snow":f.snow,"shelter":f.shelter,"aloft":f.aloft,
                "season":f.season.map(|s|[s.fresh,s.dry,s.cold])})),
            "last_submission":self.last_submit.map(|s|format!("{s:?}")),"sequence":self.sequence,
            "targets":self.targets.map(|t|serde_json::json!({"gains":t.gains,"cutoffs":t.cutoffs})),
            "attached":self.attached.map(|a|serde_json::json!({"generation":a.generation,"offsets":a.offsets})),
            "attach_rejected":self.attach_rejected,"invalid":self.invalid,
            "names":NAMES.map(Name::tag),"source":"tile_street_receipts+footfall+builtup"})
    }
}

/// One busyT refresh (native native_ambience spatial order): the Source world,
/// builtUp readiness, the player's own tile, the 150 m around, every named
/// tile's admitted street receipt (roadNoise), then the footfall density.
fn query(
    density: &FootfallMap,
    actor: [f64; 2],
    view: &crate::source::View<'_>,
    nearby: &mut NearbyTiles,
) -> Result<Cached, InputError> {
    let crate::source::View::Source(g) = view else {
        return Err(InputError::MissingWorld);
    };
    // Source main.ts footfall.beyond reads world.builtUp, which only tiles
    // outside the original map (the countryside) fill. A map without a
    // countryside never has an entry: every point beyond the raster is a
    // checked absence (0). With a countryside this host has no builtUp owner.
    if g.index.countryside.is_some() {
        return Err(InputError::BuiltUp);
    }
    if g.coverage.at(actor).is_none() {
        return Err(InputError::Coverage);
    }
    g.coverage
        .around(actor, RADIUS, nearby)
        .map_err(|_| InputError::Coverage)?;
    let mut tiles: [Option<&[RawStreetEdge]>; TILES] = [None; TILES];
    for (slot, &(_, id)) in tiles.iter_mut().zip(nearby.entries()) {
        *slot = g
            .cache
            .resident(id)
            .and_then(|r| r.payload.as_ref())
            .and_then(|p| p.navigation.as_ref().ok())
            .map(|n| n.drive.as_slice());
    }
    // Native near() refuses before any value is read; then busy, then road.
    let road = spatial::road_noise_streets(&tiles[..nearby.entries().len()], actor[0], actor[1])
        .map_err(|e| match e {
            spatial::Error::MissingGraph => InputError::Graph,
            _ => InputError::Spatial,
        })?;
    let busy = density
        .busy_150(actor[0], actor[1], |_, _| Beyond::CheckedSourceAbsent)
        .map_err(|_| InputError::Spatial)?;
    Ok(Cached { actor, busy, road })
}
