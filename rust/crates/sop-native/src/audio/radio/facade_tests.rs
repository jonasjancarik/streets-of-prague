use super::*;
use crate::audio::{Bus, ControlledRadioEndpoint, MixVolumes, Sound, Voice};
use serde_json::Value;
use sop_app::{
    persistence::{
        Storage,
        radio_preferences::{
            Change, ListenerId, Policy, PolicyEffects, RadioPreferences, ResourceError,
        },
    },
    sound::{EventStamp, Gate},
};
use source::{Command, Effect, Effects, MediaEvent, Owner, StreamToken};
use std::{
    cell::Cell,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};
struct Store {
    on: bool,
    blocked: bool,
    reads: Cell<usize>,
    writes: Arc<AtomicUsize>,
    fail_write: bool,
}
impl Storage for Store {
    type Error = ();
    fn length(&self) -> Result<usize, ()> {
        Ok(0)
    }
    fn key(&self, _: usize) -> Result<Option<String>, ()> {
        Ok(None)
    }
    fn get_item(&self, k: &str) -> Result<Option<String>, ()> {
        match k {
            "radio" => {
                self.reads.set(self.reads.get() + 1);
                Ok(Some(if self.on { "on" } else { "off" }.into()))
            }
            "radio-preferences" if self.blocked => Ok(Some(format!(
                "{{\"blocked\":{}}}",
                serde_json::to_string(&sop_app::persistence::radio_preferences::STATION_IDS)
                    .unwrap()
            ))),
            _ => Ok(None),
        }
    }
    fn set_item(&mut self, _: &str, _: &str) -> Result<(), ()> {
        self.writes.fetch_add(1, Ordering::Relaxed);
        if self.fail_write { Err(()) } else { Ok(()) }
    }
    fn remove_item(&mut self, _: &str) -> Result<(), ()> {
        Ok(())
    }
}
struct Slot {
    paused: AtomicBool,
    started: AtomicBool,
    pos: AtomicUsize,
}
struct Feed {
    slots: [Slot; 64],
    pcm: Arc<Vec<[f32; 2]>>,
    kind: u8,
}
struct Reader(Arc<Feed>);
impl Feed {
    fn new(kind: &str) -> Arc<Self> {
        let pcm = (0..88200)
            .map(|i| {
                let t = i as f64 / RATE;
                [
                    0.06 * (2. * std::f64::consts::PI * 110. * t).sin()
                        + 0.035 * (2. * std::f64::consts::PI * 1400. * t).sin()
                        + 0.03 * (2. * std::f64::consts::PI * 9000. * t).sin(),
                    0.03 * (2. * std::f64::consts::PI * 260. * t).sin()
                        + 0.06 * (2. * std::f64::consts::PI * 2100. * t).sin()
                        + 0.015 * (2. * std::f64::consts::PI * 9000. * t).sin(),
                ]
                .map(|v| v as f32)
            })
            .collect();
        Arc::new(Self {
            slots: std::array::from_fn(|_| Slot {
                paused: AtomicBool::new(true),
                started: AtomicBool::new(false),
                pos: AtomicUsize::new(0),
            }),
            pcm: Arc::new(pcm),
            kind: match kind {
                "none" => 0,
                "mono" => 1,
                "mixed" => 3,
                _ => 2,
            },
        })
    }
    fn slot(&self, key: MediaKey) -> &Slot {
        &self.slots[key.generation as usize - 1]
    }
}
impl DecodedMedia for Reader {
    fn peek(&mut self, key: MediaKey) -> DecodedFrame {
        let s = self.0.slot(key);
        let ch = if self.0.kind == 2 || (self.0.kind == 3 && key.index == 0) {
            2
        } else {
            1
        };
        if self.0.kind == 0
            || s.paused.load(Ordering::Acquire)
            || !s.started.load(Ordering::Acquire)
        {
            DecodedFrame::Unavailable {
                stream: key,
                sample_rate: 44100,
                channels: ch,
            }
        } else {
            DecodedFrame::Pcm {
                stream: key,
                sample_rate: 44100,
                channels: ch,
                samples: self.0.pcm[s.pos.load(Ordering::Relaxed) % 88200],
            }
        }
    }
    fn consume(&mut self, key: MediaKey) {
        self.0.slot(key).pos.fetch_add(1, Ordering::Relaxed);
    }
}
struct Host {
    feed: Arc<Feed>,
    media: Vec<StreamToken>,
    owners: Vec<Owner>,
    intent: bool,
    full: bool,
    effects: usize,
    failures: usize,
}
impl Host {
    fn new(feed: Arc<Feed>) -> Self {
        Self {
            feed,
            media: Vec::with_capacity(64),
            owners: Vec::with_capacity(8),
            intent: true,
            full: false,
            effects: 0,
            failures: 0,
        }
    }
    fn owner(&mut self, key: u64) -> Owner {
        if !self.owners.iter().any(|o| o.key == key) {
            self.owners.push(Owner {
                key,
                remembered: None,
            });
        }
        *self.owners.iter().find(|o| o.key == key).unwrap()
    }
}
impl Effects for Host {
    type Permit = ();
    fn reserve(&mut self, b: source::Budget) -> Result<(), ResourceError> {
        if self.full || self.media.len() + usize::from(b.opens) > 64 {
            Err(ResourceError::Full)
        } else {
            Ok(())
        }
    }
    fn clock(&mut self, _: &mut ()) -> source::ContextFrame {
        panic!("facade must use actual Sound clock")
    }
    fn random(&mut self, _: &mut ()) -> source::UnitRandom {
        panic!("facade must use same Sound RNG")
    }
    fn save_intent(&mut self, _: &mut (), on: bool) -> bool {
        self.intent = on;
        true
    }
    fn radio_intent(&mut self, _: &mut ()) -> bool {
        self.intent
    }
    fn paused(&mut self, _: &mut (), s: StreamToken) -> bool {
        self.feed.slot(s.into()).paused.load(Ordering::Acquire)
    }
    fn emit(&mut self, _: &mut (), e: Effect) {
        self.effects += 1;
        match e {
            Effect::Open { stream } => self.media.push(stream),
            Effect::Close { stream } => self
                .feed
                .slot(stream.into())
                .paused
                .store(true, Ordering::Release),
            Effect::Play { stream } => {
                let s = self.feed.slot(stream.into());
                s.started.store(true, Ordering::Release);
                s.paused.store(false, Ordering::Release);
            }
            Effect::OwnerStation { key, index } => {
                self.owners
                    .iter_mut()
                    .find(|o| o.key == key)
                    .unwrap()
                    .remembered = Some(index)
            }
            Effect::Fail { .. } => self.failures += 1,
            _ => {}
        }
    }
}
fn command(e: &Value, h: &mut Host) -> Option<Command> {
    let a = e["args"].as_array().unwrap();
    Some(match e["method"].as_str().unwrap() {
        "pick" => Command::Pick(a[0].as_i64().unwrap() as i32),
        "set" => Command::Set(a[0].as_bool().unwrap()),
        "setStreaming" => Command::SetStreaming(a[0].as_bool().unwrap()),
        "update" => Command::Update {
            want: a[0].as_bool().unwrap(),
            owner: a.get(1).map(|v| h.owner(v.as_u64().unwrap())),
        },
        "warm" => Command::Warm {
            near: a[0].as_bool().unwrap(),
            dt: a[1].as_f64().unwrap(),
            near_linger: a.get(2).and_then(Value::as_bool).unwrap_or(false),
        },
        "emit" => Command::Media {
            stream: h.media[a[0].as_u64().unwrap() as usize - 1],
            event: if a[1] == "playing" {
                MediaEvent::Playing
            } else {
                MediaEvent::Error
            },
        },
        _ => return None,
    })
}
fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../tests/fixtures/radio-facade-audio.json"
    ))
    .unwrap()
}
fn store(c: &Value) -> Store {
    Store {
        on: c["saved"].as_bool().unwrap(),
        blocked: c["blocked"].as_bool().unwrap_or(false),
        reads: Cell::new(0),
        writes: Arc::new(AtomicUsize::new(0)),
        fail_write: false,
    }
}
fn prepared(
    c: &Value,
) -> (
    Sound,
    Voice,
    facade::Owner,
    Host,
    Arc<Feed>,
    RadioPreferences,
    Store,
) {
    let feed = Feed::new(c["media"].as_str().unwrap_or("stereo"));
    let s = store(c);
    let mut prefs = RadioPreferences::load(&s).unwrap();
    let endpoint =
        ControlledRadioEndpoint::new(Reader(feed.clone()), feed.clone(), 88200 * 8).unwrap();
    let (sound, voice, owner) = Sound::prepare_context(
        Vec::new(),
        MixVolumes::default(),
        false,
        c["on"].as_bool().unwrap_or(true),
        17,
        Some(|construction: facade::Construction<'_>| {
            construction.prepare(
                &mut prefs,
                &s,
                ListenerId(23),
                c["hidden"].as_bool().unwrap_or(false),
                endpoint,
            )
        }),
    )
    .unwrap();
    (
        sound,
        *voice,
        owner.unwrap(),
        Host::new(feed.clone()),
        feed,
        prefs,
        s,
    )
}
fn gate(on: bool, running: bool) -> Gate {
    Gate {
        on,
        running,
        playing: true,
    }
}
#[test]
fn actual_source_constructor_and_twelve_full_voice_graphs() {
    fn is_send<T: Send>() {}
    is_send::<Voice>();
    is_send::<Sound>();
    let f = fixture();
    let path = std::env::var_os("SOP_RADIO_FACADE_PROBE_DIR").map(std::path::PathBuf::from);
    if let Some(p) = &path {
        std::fs::create_dir_all(p).unwrap();
    }
    for c in f["cases"].as_array().unwrap() {
        let (mut sound, mut voice, mut owner, mut host, _feed, prefs, s) = prepared(c);
        assert_eq!(
            owner.controller().station_index(),
            c["constructed"]["station"].as_i64().unwrap() as i32
        );
        assert_eq!(
            sound.random,
            c["constructed"]["state"]
                .as_str()
                .unwrap()
                .parse::<u64>()
                .unwrap()
        );
        assert_eq!(prefs.listener_count(), 1);
        assert_eq!(owner.listener(), ListenerId(23));
        assert_eq!(s.reads.get(), 1);
        assert_eq!(s.writes.load(Ordering::Relaxed), 0);
        assert!(owner.readiness().controlled_pcm);
        assert!(!owner.readiness().live_decoder && !owner.readiness().live_transport);
        for n in c["constructed"]["noise_samples"].as_array().unwrap() {
            assert_eq!(
                sound.foreground.noise()[n["i"].as_u64().unwrap() as usize],
                n["value"].as_f64().unwrap() as f32
            );
        }
        let mut on = c["on"].as_bool().unwrap_or(true);
        sound.sync_source_state(gate(on, true), false);
        let events = c["events"].as_array().unwrap();
        let mut event = 0;
        let mut pcm = Vec::with_capacity(c["length"].as_u64().unwrap() as usize * 2);
        for frame in 0..c["length"].as_u64().unwrap() {
            while event < events.len() && events[event]["frame"].as_u64().unwrap() == frame {
                let e = &events[event];
                if let Some(cmd) = command(e, &mut host) {
                    owner.apply(cmd, &mut sound, &mut host).unwrap();
                } else {
                    let a = e["args"].as_array().unwrap();
                    match e["method"].as_str().unwrap() {
                        "hold" => {
                            sound.sync_source_state(gate(on, false), false);
                            let before = sound.clock_frames();
                            for _ in 0..a[0].as_u64().unwrap() {
                                assert_eq!(voice.next(), Some(0.));
                                assert_eq!(voice.next(), Some(0.));
                            }
                            assert_eq!(sound.clock_frames(), before);
                            sound.sync_source_state(gate(on, true), false);
                        }
                        "epoch" => sound.begin_epoch(9),
                        "toggle" => {
                            on = !on;
                            sound.set_source_on(on);
                            sound.sync_source_state(gate(on, true), false);
                        }
                        "anc" => {
                            sound.set_anc(a[0].as_bool().unwrap());
                        }
                        "volume" => {
                            sound.set_volume(Bus::Radio, a[0].as_f64().unwrap() as f32);
                        }
                        "quiet" => sound.set_state(gate(on, true), a[0].as_bool().unwrap()),
                        "duck" => {
                            sound.mix.duck(
                                EventStamp {
                                    epoch: 0,
                                    sequence: event as u64,
                                },
                                a[0].as_f64().unwrap(),
                            );
                        }
                        _ => panic!("fixture control"),
                    }
                }
                event += 1;
            }
            pcm.push(voice.next().unwrap());
            pcm.push(voice.next().unwrap());
        }
        assert_eq!(
            sound.random,
            c["seed_after"].as_str().unwrap().parse::<u64>().unwrap()
        );
        let mut error = 0f64;
        for v in c["samples"].as_array().unwrap() {
            let i = v["frame"].as_u64().unwrap() as usize;
            for ch in 0..2 {
                error = error
                    .max((f64::from(pcm[i * 2 + ch]) - v["output"][ch].as_f64().unwrap()).abs());
            }
        }
        eprintln!("{} Voice sparse error={error}", c["name"]);
        assert!(error < 0.03);
        if let Some(p) = &path {
            let bytes: Vec<_> = pcm.iter().flat_map(|v| v.to_le_bytes()).collect();
            std::fs::write(
                p.join(format!("native-{}.f32", c["name"].as_str().unwrap())),
                bytes,
            )
            .unwrap();
        }
    }
}

struct Listener<'a> {
    owner: &'a mut facade::Owner,
    sound: &'a mut Sound,
    host: &'a mut Host,
    writes: Arc<AtomicUsize>,
    before: usize,
    notified: bool,
}
impl PolicyEffects for Listener<'_> {
    type Permit = Option<facade::PreparedAction<()>>;
    fn prepare_change(
        &mut self,
        policy: Policy,
        listeners: &[ListenerId],
    ) -> Result<Self::Permit, ResourceError> {
        assert_eq!(listeners, &[self.owner.listener()]);
        self.owner
            .prepare(Command::PolicyChanged(policy), self.sound, self.host)
            .map(Some)
            .map_err(|e| match e {
                facade::Error::Source(source::Error::Resource(e)) => e,
                _ => panic!("invalid reservation domain"),
            })
    }
    fn notify(&mut self, p: &mut Self::Permit, id: ListenerId, _: Policy) {
        assert_eq!(id, self.owner.listener());
        assert_eq!(self.writes.load(Ordering::Relaxed), self.before + 1);
        self.owner.commit(p.take().unwrap(), self.sound, self.host);
        self.notified = true;
    }
}
#[test]
fn policy_listener_reserves_before_store_then_commits_even_after_caught_storage_error() {
    let c = &fixture()["cases"][0];
    let (mut sound, mut voice, mut owner, mut host, _, mut prefs, mut store) = prepared(c);
    sound.sync_source_state(gate(true, true), false);
    // Fill the complete native queue without advancing the callback.
    for _ in 0..super::transport::CAPACITY {
        owner
            .apply(
                Command::Warm {
                    near: true,
                    dt: 0.,
                    near_linger: false,
                },
                &mut sound,
                &mut host,
            )
            .unwrap();
    }
    let rng = sound.random;
    let before = host.effects;
    let mut listener = Listener {
        owner: &mut owner,
        sound: &mut sound,
        host: &mut host,
        writes: store.writes.clone(),
        before: 0,
        notified: false,
    };
    assert!(
        prefs
            .edit(
                Change::Allowed {
                    id: "wave",
                    allowed: false
                },
                &mut store,
                &mut listener
            )
            .is_err()
    );
    assert!(!listener.notified);
    assert_eq!(store.writes.load(Ordering::Relaxed), 0);
    assert!(prefs.policy().allowed[0]);
    assert_eq!(sound.random, rng);
    assert_eq!(host.effects, before);
    for _ in 0..256 {
        voice.next();
    }
    store.fail_write = true;
    let mut listener = Listener {
        owner: &mut owner,
        sound: &mut sound,
        host: &mut host,
        writes: store.writes.clone(),
        before: 0,
        notified: false,
    };
    assert_eq!(
        prefs
            .edit(
                Change::Allowed {
                    id: "wave",
                    allowed: false
                },
                &mut store,
                &mut listener
            )
            .unwrap(),
        sop_app::persistence::preferences::PersistenceOutcome::Failed
    );
    assert!(listener.notified);
    assert!(!prefs.policy().allowed[0]);
}
#[test]
fn constructor_capacity_precedes_radio_rng_storage_and_listener_delivery() {
    let mut prefs = RadioPreferences::default();
    for i in 0..8 {
        prefs.register(ListenerId(i)).unwrap();
    }
    let s = store(&fixture()["cases"][0]);
    let (mix, _processor) = crate::audio::mixer::Control::new();
    let mut rng = 17;
    let feed = Feed::new("stereo");
    let endpoint = ControlledRadioEndpoint::new(Reader(feed.clone()), feed, 88200 * 8).unwrap();
    let result = facade::Construction {
        noise: vec![0.; 88200].into(),
        mix: &mix,
        random: &mut rng,
        on: true,
        radio_volume: 1.,
    }
    .prepare(&mut prefs, &s, ListenerId(9), false, endpoint);
    assert!(result.is_err());
    assert_eq!(rng, 17);
    assert_eq!(s.reads.get(), 0);
    assert_eq!(prefs.listener_count(), 8);
    assert!(ControlledRadioEndpoint::new(Reader(Feed::new("stereo")), Arc::new(()), 0).is_err());
    assert!(
        ControlledRadioEndpoint::new(
            Reader(Feed::new("stereo")),
            Arc::new(()),
            facade::MAX_CONTROLLED_BYTES + 1
        )
        .is_err()
    );
}
#[test]
fn owner_domain_and_prepared_action_remain_single_producer_and_context_bound() {
    // Compile-time ambiguity detects accidentally making these producer types Send.
    trait AmbiguousIfSend<A> {
        fn marker() {}
    }
    impl<T: ?Sized> AmbiguousIfSend<()> for T {}
    impl<T: ?Sized + Send> AmbiguousIfSend<u8> for T {}
    let _ = <facade::Owner as AmbiguousIfSend<_>>::marker;
    let _ = <facade::PreparedAction<()> as AmbiguousIfSend<_>>::marker;
    let _ = <transport::Lease as AmbiguousIfSend<_>>::marker;
    let c = &fixture()["cases"][0];
    let (mut sound, _, mut owner, mut host, _, _, _) = prepared(c);
    let (mut other, _, _, _, _, _, _) = prepared(c);
    let before = other.random;
    assert!(matches!(
        owner.prepare(Command::Set(false), &mut other, &mut host),
        Err(facade::Error::ForeignContext)
    ));
    assert_eq!(other.random, before);
    assert_eq!(host.effects, 0);
    let action = owner
        .prepare(Command::Set(false), &mut sound, &mut host)
        .unwrap();
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || owner.commit(action, &mut other, &mut host)
        ))
        .is_err()
    );
    assert_eq!(host.effects, 0);
}
#[test]
fn controlled_reader_and_owner_have_no_callback_heap_or_final_pcm_drop() {
    let c = &fixture()["cases"][0];
    let (mut sound, mut voice, mut owner, mut host, feed, _, _) = prepared(c);
    sound.sync_source_state(gate(true, true), false);
    let occupied = host.owner(0);
    owner
        .apply(
            Command::Update {
                want: true,
                owner: Some(occupied),
            },
            &mut sound,
            &mut host,
        )
        .unwrap();
    let refs = Arc::strong_count(&feed);
    let noise_refs = Arc::strong_count(&sound.foreground.noise());
    crate::audio::oneshot::audit_allocations(|| {
        for i in 0..1024 {
            owner
                .apply(
                    Command::Warm {
                        near: true,
                        dt: 0.016,
                        near_linger: false,
                    },
                    &mut sound,
                    &mut host,
                )
                .unwrap();
            sound.begin_epoch(i);
            for _ in 0..256 {
                voice.next();
            }
            if i % 64 == 0 {
                let clock = sound.clock_frames();
                sound.sync_source_state(gate(true, false), false);
                for _ in 0..256 {
                    assert_eq!(voice.next(), Some(0.));
                }
                assert_eq!(sound.clock_frames(), clock);
                sound.sync_source_state(gate(true, true), false);
            }
        }
    });
    assert_eq!(Arc::strong_count(&feed), refs);
    assert_eq!(Arc::strong_count(&sound.foreground.noise()), noise_refs);
    drop(owner);
    assert_eq!(Arc::strong_count(&feed), refs);
    let remaining = Arc::strong_count(&feed);
    drop(voice);
    assert_eq!(Arc::strong_count(&feed), remaining - 1);
    assert!(Arc::strong_count(&feed) >= 2); // Sound still retains the actual bank owner.
}
#[test]
fn shared_foreground_noise_preserves_seeded_graph_and_default_constructor_rng() {
    use crate::audio::foreground::{CarInput, EngineKind, Foreground, Frame, Submission, Surface};
    let (mut old, mut a) = Foreground::new(17);
    let noise = old.noise();
    let (mut new, mut b) = Foreground::new_with_noise(noise.clone()).unwrap();
    assert!(Arc::ptr_eq(&noise, &new.noise()));
    old.set_state(gate(true, true), false);
    new.set_state(gate(true, true), false);
    for kind in [
        EngineKind::Petrol,
        EngineKind::Diesel,
        EngineKind::Electric,
        EngineKind::Moto,
    ] {
        let frame = Frame {
            source_dt: 0.016,
            actor: Some(CarInput {
                key: kind as u64 + 1,
                kind,
                vmax: 36.,
                forward_speed: 12.,
                speed: 13.,
                lateral_slip: 3.,
                two_wheels: kind == EngineKind::Moto,
            }),
            throttle: 0.7,
            surface: Some(Surface::Setts),
            wet: Some(0.4),
        };
        assert!(matches!(old.submit(frame), Submission::Queued { .. }));
        assert!(matches!(new.submit(frame), Submission::Queued { .. }));
        for _ in 0..4410 {
            assert_eq!(a.buses(), b.buses());
        }
    }
    for n in [vec![0.; 3], vec![f32::NAN; 88200], vec![1.1; 88200]] {
        assert!(Foreground::new_with_noise(n.into()).is_err());
    }
    let (sound, voice, owner) = Sound::prepare_context(
        Vec::new(),
        MixVolumes::default(),
        false,
        true,
        17,
        None::<fn(facade::Construction<'_>) -> anyhow::Result<facade::Attachment>>,
    )
    .unwrap();
    assert!(owner.is_none() && sound.radio.is_none() && voice.radio.is_none());
    let mut expected = 17;
    for _ in 0..(6615 + 799200 + 3) {
        crate::audio::uniform(&mut expected);
    }
    assert_eq!(sound.random, expected);
}

#[test]
fn each_source_operation_reads_fresh_actual_clock_even_within_one_reserved_action() {
    struct Advance {
        host: Host,
        voice: Voice,
        first: bool,
        starts: Vec<u64>,
    }
    impl Effects for Advance {
        type Permit = ();
        fn reserve(&mut self, b: source::Budget) -> Result<(), ResourceError> {
            self.host.reserve(b)
        }
        fn clock(&mut self, _: &mut ()) -> source::ContextFrame {
            unreachable!("facade owns clock")
        }
        fn random(&mut self, _: &mut ()) -> source::UnitRandom {
            unreachable!("facade owns RNG")
        }
        fn save_intent(&mut self, p: &mut (), on: bool) -> bool {
            self.host.save_intent(p, on)
        }
        fn radio_intent(&mut self, p: &mut ()) -> bool {
            self.host.radio_intent(p)
        }
        fn paused(&mut self, p: &mut (), s: StreamToken) -> bool {
            self.host.paused(p, s)
        }
        fn emit(&mut self, p: &mut (), e: Effect) {
            self.host.emit(p, e);
            if matches!(e, Effect::Open { .. }) && self.first {
                self.first = false;
                for _ in 0..256 {
                    self.voice.next();
                }
            }
            if let Effect::StaticStart { at, .. } = e {
                self.starts.push(at.frames());
            }
        }
    }
    let c = &fixture()["cases"][0];
    let (mut sound, voice, mut owner, mut host, _, _, _) = prepared(c);
    sound.sync_source_state(gate(true, true), false);
    let occupied = host.owner(0);
    let mut advance = Advance {
        host,
        voice,
        first: true,
        starts: Vec::with_capacity(1),
    };
    assert_eq!(sound.clock_frames(), 0);
    owner
        .apply(
            Command::Update {
                want: true,
                owner: Some(occupied),
            },
            &mut sound,
            &mut advance,
        )
        .unwrap();
    assert_eq!(sound.clock_frames(), 128);
    assert_eq!(advance.starts, &[128]);
    eprintln!(
        "radio facade fixed: owner={} prepared={} callback={} Sound={} Voice={}; actual controlled PCM=705600 bytes",
        std::mem::size_of::<facade::Owner>(),
        std::mem::size_of::<facade::PreparedAction<()>>(),
        std::mem::size_of::<facade::Callback>(),
        std::mem::size_of::<Sound>(),
        std::mem::size_of::<Voice>()
    );
}
