//! Main-thread live Radio owner. This is intentionally !Send; only PCM reader,
//! encoded/decoder ports and worker shutdown handles cross threads.
use super::{facade, http, live_workers, media, mp3, source};
use crate::audio::{RadioAttachment, RadioConstruction, RadioOwner, Sound};
use anyhow::{Result, ensure};
use sop_app::persistence::{
    Storage,
    preferences::{self, PersistenceOutcome},
    radio_preferences::{Change, EditError, ListenerId, Policy, PolicyEffects, RadioPreferences, ResourceError},
};
use std::{any::Any, io, sync::Arc};
const MAX_CARS: usize = 1025;
const PREFERENCE_RESERVE: usize = 512 * 1024;
pub use live_workers::Shutdown;
pub use source::{Command, Owner as Car};
pub struct Prepared {
    media: media::Owner,
    reader: Option<media::Reader>,
    retained: Arc<media::Retained>,
    workers: live_workers::Pool,
    prefs: RadioPreferences,
    context: Option<usize>,
    cars: Vec<Car>,
}
pub struct Session {
    source: RadioOwner,
    media: media::Owner,
    workers: live_workers::Pool,
    preferences: RadioPreferences,
    cars: Vec<Car>,
    played: [Option<source::StreamToken>; 2],
    intent: bool,
    persistence: PersistenceOutcome,
    gate: Option<Failure>,
    last_failure: Option<Failure>,
    last_http: Option<http::Receipt>,
    last_decode: Option<live_workers::DecodeReceipt>,
    playing: u64,
    media_errors: u64,
    profiles: u64,
    failed_station: Option<usize>,
    failure_pending: Option<usize>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Failure {
    MediaNetwork,
    MediaDecode,
    NativeUnsupported,
    NativeResource,
    NativeStall,
    Cancelled,
    FiniteEofUnqualified,
}
#[derive(serde::Serialize)]
pub struct Status {
    pub context: usize,
    pub on: bool,
    pub intent: bool,
    pub station: Option<&'static str>,
    pub station_id: Option<&'static str>,
    pub want: bool,
    pub warm: bool,
    pub warm_away: f64,
    pub owner_key: Option<u64>,
    pub linger_key: Option<u64>,
    pub linger_station: Option<i32>,
    pub linger_away: Option<f64>,
    pub streaming: bool,
    pub loading_static: bool,
    pub pending_generations: u32,
    pub consumed_frames: u64,
    pub playing_events: u64,
    pub media_errors: u64,
    pub native_gate: Option<Failure>,
    pub last_failure: Option<Failure>,
    pub persistence_failed: bool,
    pub profile_notices: u64,
    pub decoder: Option<live_workers::DecodeReceipt>,
    pub failed_station: Option<usize>,
    pub dns_pending_host: usize,
    pub dns_refused_host: usize,
}
fn load_policy<S: Storage>(store: &S) -> Result<RadioPreferences>
where
    S::Error: 'static,
{
    let raw = match store.get_item(sop_app::persistence::radio_preferences::KEY) {
        Ok(Some(raw)) => raw,
        Err(error)
            if (&error as &dyn Any)
                .downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == io::ErrorKind::FileTooLarge) =>
        {
            // FileStorage refuses before returning the policy's bytes. This is
            // the same native resource gate as parse's MAX_BYTES, not a source
            // unavailable-storage default that may widen station exclusions.
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "radio policy exceeds the native storage byte limit",
            )
            .into());
        }
        Ok(None) | Err(_) => return Ok(RadioPreferences::default()),
    };
    RadioPreferences::parse(&raw).map_err(|e| anyhow::anyhow!("radio preferences: {e:?}"))
}
impl Prepared {
    /// Loads source radio-preferences once; malformed-resource refusal remains
    /// explicit. This allocates workers/rings but draws no RNG or network bytes.
    pub fn new<S: Storage>(store: &S) -> Result<Self>
    where
        S::Error: 'static,
    {
        Self::with_policy(
            load_policy(store)?,
            http::Pool::stations().map_err(|e| anyhow::anyhow!("radio transport: {e:?}"))?,
        )
    }
    #[cfg(test)]
    fn with_http<S: Storage>(store: &S, http: http::Pool) -> Result<Self>
    where
        S::Error: 'static,
    {
        Self::with_policy(load_policy(store)?, http)
    }
    fn with_policy(prefs: RadioPreferences, http: http::Pool) -> Result<Self> {
        ensure!(
            media::Owner::memory().total
                + 2 * mp3::DECODER_CAP
                + mp3::GLOBAL_CAP
                + live_workers::OWNED_METADATA_ALLOWANCE
                + PREFERENCE_RESERVE
                <= mp3::APPLICATION_CAP,
            "live radio application payload budget"
        );
        ensure!(
            prefs.retained_bytes() + 8 * std::mem::size_of::<ListenerId>() <= PREFERENCE_RESERVE,
            "radio preference payload budget"
        );
        let (media, reader, retained) =
            media::Owner::new().map_err(|e| anyhow::anyhow!("radio rings: {e:?}"))?;
        Ok(Self {
            media,
            reader: Some(reader),
            retained: Arc::new(retained),
            workers: live_workers::Pool::new(http)?,
            prefs,
            context: None,
            cars: Vec::with_capacity(MAX_CARS),
        })
    }
    /// Call from Sound::open_with_radio's exact source construction hook.
    pub fn attach(
        &mut self,
        construction: RadioConstruction<'_>,
        store: &impl Storage,
        hidden: bool,
    ) -> Result<RadioAttachment> {
        let reader = self
            .reader
            .take()
            .context("radio reader already attached")?;
        let attachment = construction.prepare_live(
            &mut self.prefs,
            store,
            ListenerId(1),
            hidden,
            reader,
            self.retained.clone(),
        )?;
        self.context = Some(attachment.owner.controller().context());
        Ok(attachment)
    }
    pub fn finish(self, owner: RadioOwner) -> Result<Session> {
        ensure!(
            self.context == Some(owner.controller().context()) && owner.readiness().live_transport,
            "foreign live radio attachment"
        );
        let intent = owner.initial_intent();
        Ok(Session {
            source: owner,
            media: self.media,
            workers: self.workers,
            preferences: self.prefs,
            cars: self.cars,
            played: [None; 2],
            intent,
            persistence: PersistenceOutcome::NotNeeded,
            gate: None,
            last_failure: None,
            last_http: None,
            last_decode: None,
            playing: 0,
            media_errors: 0,
            profiles: 0,
            failed_station: None,
            failure_pending: None,
        })
    }
}
use anyhow::Context as _;
impl Session {
    #[cfg(test)]
    pub(crate) fn test_queue_full(&self) {
        self.source.fill_test_queue();
    }
    pub fn take_failure_notice(&mut self)->Option<&'static str>{
        source::STATIONS.get(self.failure_pending.take()?).map(|s|s.name)
    }
    pub fn status(&self) -> Status {
        let c = self.source.controller();
        #[cfg(windows)]
        let dns = self
            .workers
            .dns_stats()
            .map(|s| (s.pending, s.refused))
            .unwrap_or_default();
        #[cfg(not(windows))]
        let dns = (0, 0);
        Status {
            context: c.context(),
            on: c.station().is_some(),
            intent: self.intent,
            station: c.station().map(|s| s.name),
            station_id: c.station().map(|s| s.id),
            want: c.wants_audio(),
            warm: c.warm(),
            warm_away: c.away(),
            owner_key: c.owner().map(|o| o.key),
            linger_key: c.lingering().map(|l| l.key),
            linger_station: c.lingering().map(|l| l.index),
            linger_away: c.lingering().map(|l| l.away),
            streaming: c.streaming(),
            loading_static: c.has_loading_static(),
            pending_generations: self.workers.pending(),
            consumed_frames: self.media.playback().map(|(_, n)| n).sum(),
            playing_events: self.playing,
            media_errors: self.media_errors,
            native_gate: self.gate,
            last_failure: self.last_failure,
            persistence_failed: self.persistence == PersistenceOutcome::Failed,
            profile_notices: self.profiles,
            decoder: self.last_decode,
            failed_station: self.failed_station.filter(|&index| c.station_index() == index as i32),
            dns_pending_host: dns.0,
            dns_refused_host: dns.1,
        }
    }
    pub fn station_index(&self) -> Option<i32> {
        self.source
            .controller()
            .station()
            .and_then(|s| source::STATIONS.iter().position(|v| v.id == s.id))
            .map(|n| n as i32)
    }
    pub fn on(&self) -> bool {
        self.station_index().is_some()
    }
    pub fn intent(&self) -> bool {
        self.intent
    }
    pub fn persistence(&self) -> PersistenceOutcome {
        self.persistence
    }
    pub fn lingering(&self) -> Option<source::Linger> {
        self.source.controller().lingering()
    }
    pub fn remembered(&self, key: u64) -> Option<i32> {
        self.source
            .controller()
            .owner()
            .filter(|c| c.key == key)
            .and_then(|c| c.remembered)
            .or_else(|| {
                self.cars
                    .iter()
                    .find(|c| c.key == key)
                    .and_then(|c| c.remembered)
            })
    }
    pub fn detach_car_namespace(&mut self) {
        self.source.detach_car_namespace();
        self.cars.clear();
    }
    /// Reclaim only dead car records, and only under admission pressure.
    /// Existing owners and lingering audio keep their normal Source lifetime.
    pub fn prepare_car(&mut self, key: u64, live: impl Fn(u64) -> bool) {
        if self.cars.len() < MAX_CARS || self.source.controller().owner().is_some_and(|o| o.key == key)
            || self.cars.iter().any(|c| c.key == key) { return; }
        let owner = self.source.controller().owner().map(|o| o.key);
        let linger = self.lingering().map(|o| o.key);
        self.cars.retain(|c| Some(c.key) == owner || Some(c.key) == linger || live(c.key));
    }
    pub fn forget_car(&mut self, key: u64) -> bool {
        let c = self.source.controller();
        if c.owner().is_some_and(|c| c.key == key) || c.lingering().is_some_and(|c| c.key == key) {
            return false;
        }
        self.cars.retain(|c| c.key != key);
        true
    }
    pub fn station_policy(&self) -> Policy {
        self.preferences.policy()
    }
    pub fn edit_stations(
        &mut self,
        change: Change<'_>,
        sound: &mut Sound,
        store: &mut impl Storage,
    ) -> Result<PersistenceOutcome, EditError> {
        let target = self.source.controller().owner().map(|car| car.key);
        let mut listener = StationListener {
            owner: &mut self.source,
            media: &mut self.media,
            sound,
            host: Host {
                workers: &self.workers,
                store,
                cars: &mut self.cars,
                target,
                known_target: target.is_some(),
                intent: &mut self.intent,
                persistence: &mut self.persistence,
                fail: &mut self.failed_station,
                failure_pending: &mut self.failure_pending,
                open: None,
            },
        };
        let outcome = self.preferences.edit_with_writer(
            change,
            &mut listener,
            PREFERENCE_RESERVE,
            |listener, key, text| listener.host.store.set_item(key, text).is_ok(),
        )?;
        if let Some((stream, reservation)) = listener.host.open.take() {
            let worker = self.media.worker(stream).expect("reserved live station generation");
            self.workers.submit(reservation, stream, worker);
        }
        self.gate = None;
        Ok(outcome)
    }
    /// SetStreaming belongs before foreground update; Update belongs after it,
    /// as in source Sound.update. Warm is a later HUD call with actual near-car
    /// and near-linger queries. Missing queries mean no Warm call, never a guess.
    pub fn apply(
        &mut self,
        mut command: Command,
        sound: &mut Sound,
        store: &mut impl Storage,
    ) -> Result<source::Receipt, facade::Error> {
        let clear_gate = match command {
            Command::Pick(i) => i == -1 || self.source.controller().allows_station(i),
            Command::Set(_) | Command::Next | Command::Prev | Command::PolicyChanged(_) => true,
            _ => false,
        };
        if let Command::SetStreaming(ref mut value) = command {
            *value &= self.gate.is_none();
        }
        if let Command::Update {
            owner: Some(ref mut car),
            ..
        } = command
            && let Some(remembered) = self.remembered(car.key)
        {
            car.remembered = Some(remembered);
        }
        let target = match command {
            Command::Update {
                want: true,
                owner: Some(car),
            } => Some(car.key),
            _ => self.source.controller().owner().map(|c| c.key),
        };
        let known_target = target.is_some()
            && self
                .source
                .controller()
                .owner()
                .is_some_and(|c| Some(c.key) == target);
        let mut host = Host {
            workers: &self.workers,
            store,
            cars: &mut self.cars,
            target,
            known_target,
            intent: &mut self.intent,
            persistence: &mut self.persistence,
            fail: &mut self.failed_station,
            failure_pending: &mut self.failure_pending,
            open: None,
        };
        let receipt = self
            .source
            .apply(command, sound, &mut self.media.effects(&mut host))?;
        if let Some((stream, reservation)) = host.open.take() {
            let worker = self
                .media
                .worker(stream)
                .expect("source Open installed actual media generation");
            self.workers.submit(reservation, stream, worker);
        }
        if let Command::Media { stream, event: source::MediaEvent::Playing } = command
            && self.failed_station == Some(stream.index())
            && self.source.controller().streams().any(|token| token == stream)
        {
            self.failed_station = None;
        }
        // A refused user action cannot accidentally retry the old station.
        if clear_gate {
            self.gate = None;
        }
        Ok(receipt)
    }
    /// Bounded generation-aware delivery. Full source queues retain terminal or
    /// Playing observations for later admission; committed source effects never replay.
    pub fn poll(
        &mut self,
        sound: &mut Sound,
        store: &mut impl Storage,
    ) -> Result<(), facade::Error> {
        for _ in 0..16 {
            let Some(notice) = self.media.peek_notice() else {
                break;
            };
            if notice.kind == media::Kind::Profile && self.media.current(notice) {
                self.profiles += 1;
            }
            self.media.acknowledge(notice);
        }
        for _ in 0..4 {
            let Some(done) = self.workers.completed() else {
                break;
            };
            if self.source.controller().streams().any(|s| s == done.stream) {
                let failure = classify(done.http.outcome, done.decode.stop);
                self.last_http = Some(done.http);
                self.last_decode = Some(done.decode);
                if let Some(failure) = failure {
                    self.last_failure = Some(failure);
                    if matches!(failure, Failure::MediaNetwork | Failure::MediaDecode) {
                        self.media.failed(done.stream);
                        self.apply(
                            Command::Media {
                                stream: done.stream,
                                event: source::MediaEvent::Error,
                            },
                            sound,
                            store,
                        )?;
                        self.media_errors += 1;
                    } else if matches!(
                        failure,
                        Failure::NativeUnsupported | Failure::NativeResource | Failure::NativeStall
                    ) {
                        self.gate = Some(failure);
                        self.apply(Command::SetStreaming(false), sound, store)?;
                    }
                }
            }
            self.workers.acknowledge(done);
        }
        for old in &mut self.played {
            if old.is_some_and(|s| !self.source.controller().streams().any(|v| v == s)) {
                *old = None;
            }
        }
        let values = {
            let mut values = self.media.playback();
            [values.next(), values.next()]
        };
        for (stream, frames) in values.into_iter().flatten() {
            if frames > 0 && !self.played.contains(&Some(stream)) {
                self.apply(
                    Command::Media {
                        stream,
                        event: source::MediaEvent::Playing,
                    },
                    sound,
                    store,
                )?;
                let slot = self
                    .played
                    .iter_mut()
                    .find(|s| s.is_none())
                    .expect("two logical source streams");
                *slot = Some(stream);
                self.playing += 1;
            }
        }
        self.media.reap();
        Ok(())
    }
    /// Cancels source workers now and returns sendable join handles. Host retires
    /// these on its worker; Sound/Voice retains the real rings until sink shutdown.
    pub fn retire(self, sound: Sound) -> Shutdown {
        // The !Send source/media owners remain alive through actual sink/Voice
        // destruction. Only then cancel remaining jobs and offload their joins.
        drop(sound);
        drop(self.media);
        self.workers.shutdown()
    }
}

#[cfg(test)]
#[path = "live_tests.rs"]
mod tests;
fn classify(http: http::Outcome, decode: mp3::Stop) -> Option<Failure> {
    use http::Outcome as H;
    use mp3::Stop as D;
    Some(match (http, decode) {
        (H::Network(_) | H::HttpStatus(_), _) => Failure::MediaNetwork,
        (H::Stall(_), _) => Failure::NativeStall,
        (H::Limit(_), _) | (_, D::LocalLimit) => Failure::NativeResource,
        (H::Unsupported(_), _) | (_, D::LocalUnsupported) => Failure::NativeUnsupported,
        (_, D::DecodeFailure) => Failure::MediaDecode,
        (H::Eof, D::EofBoundaryUnknown) => Failure::FiniteEofUnqualified,
        (_, D::Cancelled) => Failure::Cancelled,
        _ => return None,
    })
}
struct StationListener<'a, S> {
    owner: &'a mut RadioOwner,
    media: &'a mut media::Owner,
    sound: &'a mut Sound,
    host: Host<'a, S>,
}
impl<S: Storage> PolicyEffects for StationListener<'_, S> {
    type Permit = Option<facade::PreparedAction<media::Permit<Permit>>>;
    fn prepare_change(
        &mut self, policy: Policy, listeners: &[ListenerId],
    ) -> Result<Self::Permit, ResourceError> {
        if listeners != [self.owner.listener()] {
            return Err(ResourceError::Listeners);
        }
        self.owner.prepare(
            Command::PolicyChanged(policy), self.sound, &mut self.media.effects(&mut self.host),
        ).map(Some).map_err(|error| match error {
            facade::Error::Source(source::Error::Resource(reason)) => reason,
            _ => ResourceError::Generation,
        })
    }
    fn notify(&mut self, permit: &mut Self::Permit, listener: ListenerId, _: Policy) {
        debug_assert_eq!(listener, self.owner.listener());
        self.owner.commit(
            permit.take().expect("single reserved radio listener"),
            self.sound,
            &mut self.media.effects(&mut self.host),
        );
    }
}
struct Host<'a, S> {
    workers: &'a live_workers::Pool,
    store: &'a mut S,
    cars: &'a mut Vec<Car>,
    target: Option<u64>,
    known_target: bool,
    intent: &'a mut bool,
    persistence: &'a mut PersistenceOutcome,
    fail: &'a mut Option<usize>,
    failure_pending: &'a mut Option<usize>,
    open: Option<(source::StreamToken, live_workers::Reservation)>,
}
struct Permit {
    job: Option<live_workers::Reservation>,
}
impl<S: Storage> source::Effects for Host<'_, S> {
    type Permit = Permit;
    fn reserve(&mut self, budget: source::Budget) -> Result<Permit, ResourceError> {
        if budget.owner_writes > 0
            && !self.known_target
            && self.cars.len() == MAX_CARS
            && self
                .target
                .is_some_and(|key| !self.cars.iter().any(|c| c.key == key))
        {
            return Err(ResourceError::Full);
        }
        Ok(Permit {
            job: if budget.opens > 0 {
                Some(self.workers.reserve()?)
            } else {
                None
            },
        })
    }
    fn clock(&mut self, _: &mut Permit) -> source::ContextFrame {
        unreachable!("actual Sound clock adapter")
    }
    fn random(&mut self, _: &mut Permit) -> source::UnitRandom {
        unreachable!("actual Sound RNG adapter")
    }
    fn paused(&mut self, _: &mut Permit, _: source::StreamToken) -> bool {
        unreachable!("actual media mirror")
    }
    fn radio_intent(&mut self, _: &mut Permit) -> bool {
        preferences::radio_intent(self.store)
    }
    fn save_intent(&mut self, _: &mut Permit, on: bool) -> bool {
        *self.intent = on;
        *self.persistence = preferences::save_radio_intent(on, self.store);
        *self.persistence != PersistenceOutcome::Failed
    }
    fn emit(&mut self, permit: &mut Permit, effect: source::Effect) {
        match effect {
            source::Effect::Open { stream } => {
                self.open = Some((stream, permit.job.take().expect("whole Open reserved")));
            }
            source::Effect::OwnerStation { key, index } => {
                if let Some(car) = self.cars.iter_mut().find(|c| c.key == key) {
                    car.remembered = Some(index);
                } else {
                    self.cars.push(Car {
                        key,
                        remembered: Some(index),
                    });
                }
            }
            source::Effect::Fail { index } => {
                *self.fail = Some(index);
                *self.failure_pending = Some(index);
            }
            // Retiring a failed generation must not hide a later station or retry.
            source::Effect::Close { stream } if *self.fail == Some(stream.index()) => {
                *self.fail = None;
            }
            _ => {}
        }
    }
}
