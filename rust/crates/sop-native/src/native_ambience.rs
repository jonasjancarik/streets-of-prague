//! Native ownership of qualified source ambience inputs and optional recordings.
//! World/cache readiness is explicit; no pending input becomes a guessed value.
use crate::{audio, profiling::TrackedAssets, streaming::Streaming};
use sop_world::ambience_spatial::{FootfallMap, FootfallMeta, RefreshCadence, road_noise};
use sop_world::streaming::NearbyTiles;

pub struct Prepared {
    density: FootfallMap,
    loops: audio::PreparedAmbience,
    bank_bytes: usize,
}
/// Runs on a dedicated blocking preparation job via the runtime's I/O handle.
/// Errors disable this optional producer, not the playable world/foreground audio.
pub async fn prepare(data: &TrackedAssets, samples: &TrackedAssets, source_anywhere:bool) -> Result<Prepared, String> {
    let density=if source_anywhere {FootfallMap::source_failed_load()}else{
        let raster=audio::load_density_raster(data,FootfallMeta::decode).await.map_err(|e|e.to_string())?;
        let(meta,size,red)=raster.into_parts();FootfallMap::from_red(meta,size,&red).map_err(|e|e.to_string())?
    };
    let bank = std::sync::Arc::new(
        audio::ambience_bank(samples)
            .await
            .map_err(|e| e.to_string())?,
    );
    let loops = audio::prepare_ambience(bank).map_err(|e| format!("ambience filters: {e:?}"))?;
    let bank_bytes = loops.retained_bytes();
    Ok(Prepared {
        density,
        loops,
        bank_bytes,
    })
}
#[derive(Clone, Copy, Debug)]
enum InputError {
    Pending,
    MissingWorld,
    Coverage,
    Graph,
    Spatial,
    Shelter,
    Season,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
struct Cached {
    actor: [f64; 2],
    busy: f64,
    road: f64,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
struct LastFrame {
    busy: f64,
    road: f64,
    hour: f64,
    rain: f64,
    snow: f64,
    shelter: f64,
    aloft: f64,
    season: [f64; 3],
}
pub struct State {
    enabled: bool,
    density: Option<FootfallMap>,
    prepared: Option<audio::PreparedAmbience>,
    bank_bytes: usize,
    load_error: Option<String>,
    input_error: Option<InputError>,
    spatial_error: Option<InputError>,
    cadence: RefreshCadence,
    query_due: bool,
    nearby: Option<NearbyTiles>,
    cached: Option<Cached>,
    queries: u64,
    calls: u64,
    last_frame: Option<LastFrame>,
    last_submit: Option<audio::AmbienceSubmission>,
    attachment: Option<audio::AmbienceAttachment>,
}
impl State {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            density: None,
            prepared: None,
            bank_bytes: 0,
            load_error: None,
            input_error: enabled.then_some(InputError::Pending),
            spatial_error: None,
            cadence: RefreshCadence::new(),
            query_due: false,
            nearby: enabled.then(|| NearbyTiles::new(4096).expect("bounded ambience query")),
            cached: None,
            queries: 0,
            calls: 0,
            last_frame: None,
            last_submit: None,
            attachment: None,
        }
    }
    pub fn loaded(&mut self, result: Result<Prepared, String>) {
        match result {
            Ok(p) => {
                self.bank_bytes = p.bank_bytes;
                self.density = Some(p.density);
                self.prepared = Some(p.loops);
                self.load_error = None;
            }
            Err(e) => self.load_error = Some(e),
        }
    }
    pub fn attach(&mut self, sound: Option<&mut audio::Sound>) {
        if let Some(sound) = sound
            && !sound.ambience_ready()
            && let Some(p) = &self.prepared
        {
            self.attachment = Some(sound.attach_ambience(p.clone()));
        }
    }
    // Source main.ts busyT is shared with parkHelicopters. It runs even
    // when the audio device or the optional recording bank is absent.
    pub(super) fn finish_frame(&mut self, real_dt: f64) -> anyhow::Result<bool> {
        let due = self.cadence.advance(real_dt)
            .map_err(|_| anyhow::anyhow!("invalid Source spatial frame"))?;
        self.query_due |= self.enabled && due;
        Ok(due)
    }
    fn spatial(
        &mut self,
        actor: [f64; 2],
        stream: Option<&Streaming>,
    ) -> Result<(), InputError> {
        let density = self.density.as_ref().ok_or(InputError::Pending)?;
        if std::mem::take(&mut self.query_due) {
            self.queries = self.queries.saturating_add(1);
            let result = (|| {
                let stream = stream.ok_or(InputError::MissingWorld)?;
                if !stream.built_up_ready(){return Err(InputError::Pending);}
                if stream.coverage.at(actor).is_none() {
                    return Err(InputError::Coverage);
                }
                let tiles = self.nearby.as_mut().ok_or(InputError::Pending)?;
                stream
                    .coverage
                    .around(actor, 150., tiles)
                    .map_err(|_| InputError::Coverage)?;
                let near = stream
                    .navigation
                    .near(tiles)
                    .map_err(|_| InputError::Graph)?;
                let busy = density
                    .busy_150(actor[0], actor[1], |x,y| stream.built_up_at(x,y))
                    .map_err(|_| InputError::Spatial)?;
                let road = road_noise(near.drive(), actor[0], actor[1])
                    .map_err(|_| InputError::Spatial)?;
                Ok(Cached { actor, busy, road })
            })();
            match result {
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
        if let Some(e) = self.spatial_error {
            return Err(e);
        }
        Ok(())
    }
    /// Source busyT advances with main render dt (zero while gameplay is paused),
    /// independently of Sound's running/on guard. Last targets/loops are retained
    /// across missing inputs and ordinary scene epochs; no synthetic update occurs.
    pub fn update(
        &mut self,
        player: (&sop_core::play::Game,Option<([f64;2],f64)>),
        progress: &sop_app::progress::Progress,
        stream: Option<&Streaming>,
        shelter: Option<f64>,
        sound: Option<&mut audio::Sound>,
    ) {
        if !self.enabled {
            return;
        }
        let (game,air)=player;
        let aloft=air.map_or(0.,|(_,a)|a);
        if !aloft.is_finite()||!(0. ..=1.).contains(&aloft){self.input_error=Some(InputError::Spatial);return;}
        let actor = if let Some((point,_))=air{point}else if game.driving {
            [game.car.x, game.car.y]
        } else {
            [game.walker.x, game.walker.y]
        };
        if let Err(e) = self.spatial(actor, stream) {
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
        self.input_error = None;
        let cached = self.cached.expect("qualified spatial values");
        let weather = progress.weather.conditions();
        let frame = audio::SourceAmbienceFrame {
            busy: cached.busy,
            road: cached.road,
            hour: (progress.clock.t % 86400.) / 3600.,
            rain: weather.rain,
            snow: weather.snow,
            shelter,
            aloft,
            season: Some(audio::BirdSeason {
                fresh: season.fresh,
                dry: season.dry,
                cold: season.cold,
            }),
        };
        if let Some(sound) = sound {
            self.calls = self.calls.saturating_add(1);
            self.last_submit = Some(sound.ambience(frame));
            self.last_frame = Some(LastFrame {
                busy: frame.busy,
                road: frame.road,
                hour: frame.hour,
                rain: frame.rain,
                snow: frame.snow,
                shelter,
                aloft,
                season: [season.fresh, season.dry, season.cold],
            });
        }
    }
    pub fn status(&self, sound: Option<&audio::Sound>) -> serde_json::Value {
        let ready = sound.is_some_and(audio::Sound::ambience_ready);
        let stats = sound.map(audio::Sound::ambience_stats);
        serde_json::json!({"enabled":self.enabled,"density_ready":self.density.is_some(),"pending_attachment":self.prepared.is_some()&&!ready,"attached":ready,
            "attachment":self.attachment.map(|v|format!("{v:?}")),"load_error":self.load_error,"input_error":self.input_error.map(|v|format!("{v:?}")),
            "density_bytes":self.density.as_ref().map_or(0,FootfallMap::retained_bytes),"nearby_query_bytes":self.nearby.as_ref().map_or(0,NearbyTiles::retained_bytes),"bank_and_filter_bytes":if self.prepared.is_some()||ready{self.bank_bytes}else{0},
            "spatial_queries":self.queries,"cadence_remaining":self.cadence.remaining(),"cached":self.cached,"calls":self.calls,"last_frame":self.last_frame,
            "last_submission":self.last_submit.map(|v|format!("{v:?}")),"queue_full":stats.map(|s|s.full),"invalid":stats.map(|s|s.invalid),"incomplete":stats.map(|s|s.incomplete),"attach_rejected":stats.map(|s|s.attach_rejected)})
    }
}

#[cfg(test)]
#[test]
fn helipads_and_spatial_audio_share_source_time_even_when_muted() {
    use sop_core::trams::WorldSteps;
    for enabled in [false, true] {
        let mut state = State::new(enabled);
        let mut timer = 0.;
        let mut pulses = 0;
        for i in 0..180 {
            let frame = WorldSteps::new(1./60., if i%2==0 { 12. } else { 1. }, (20..40).contains(&i)).unwrap();
            timer -= frame.real_dt;
            let due = timer < 0.;
            if due {
                timer = 0.5;
                pulses += 1;
            }
            assert_eq!(state.finish_frame(frame.real_dt).unwrap(), due);
            assert_eq!(std::mem::take(&mut state.query_due), enabled && due);
            // Status, capture and extra redraws on a paused or accelerated run.
            for _ in 0..i%7 {
                assert!(!state.finish_frame(0.).unwrap());
                assert_eq!(state.cadence.remaining(), timer);
            }
        }
        assert_eq!(pulses, 6);
    }
}
