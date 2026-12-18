use super::transport::Control;
use super::*;
use serde_json::Value;
use sop_app::persistence::radio_preferences::{Policy, ResourceError};
use source::{
    Budget, Command, ContextFrame, Controller, Effect, Effects, MediaEvent, Owner, StreamToken,
    UnitRandom,
};
use std::sync::Arc;
fn fixture() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../tests/fixtures/radio-dsp-audio.json"
    ))
    .unwrap()
}
fn random(seed: &mut u64) -> f64 {
    *seed = *seed * 16807 % 2147483647;
    *seed as f64 / 2147483647.
}
type PreparedPcm = (Arc<[f32]>, Arc<[[f32; 2]]>, u64);
fn prepared() -> PreparedPcm {
    let mut seed = 17;
    let noise = (0..88200)
        .map(|_| (random(&mut seed) * 2. - 1.) as f32)
        .collect();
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
    (noise, pcm, seed)
}
struct Media {
    token: StreamToken,
    paused: bool,
    started: bool,
    pos: usize,
}
struct Host {
    frame: u64,
    seed: u64,
    intent: bool,
    owners: Vec<Owner>,
    media: Vec<Media>,
    pcm: Arc<[[f32; 2]]>,
    kind: u8,
    stops: Vec<(u64, u64)>,
    starts: Vec<source::StaticToken>,
    panic_start: bool,
    full: bool,
}
impl Host {
    fn new(seed: u64, pcm: Arc<[[f32; 2]]>, kind: &str) -> Self {
        Self {
            frame: 0,
            seed,
            intent: false,
            owners: Vec::with_capacity(16),
            media: Vec::with_capacity(64),
            pcm,
            kind: match kind {
                "stereo" => 2,
                "mixed" => 3,
                "none" => 0,
                _ => 1,
            },
            stops: Vec::with_capacity(64),
            starts: Vec::with_capacity(64),
            panic_start: false,
            full: false,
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
    fn reserve(&mut self, _: Budget) -> Result<(), ResourceError> {
        if self.full {
            Err(ResourceError::Full)
        } else {
            Ok(())
        }
    }
    fn clock(&mut self, _: &mut ()) -> ContextFrame {
        ContextFrame::new(self.frame).unwrap()
    }
    fn random(&mut self, _: &mut ()) -> UnitRandom {
        UnitRandom::new(random(&mut self.seed)).unwrap()
    }
    fn emit(&mut self, _: &mut (), e: Effect) {
        match e {
            Effect::OwnerStation { key, index } => {
                self.owners
                    .iter_mut()
                    .find(|o| o.key == key)
                    .unwrap()
                    .remembered = Some(index)
            }
            Effect::Open { stream } => self.media.push(Media {
                token: stream,
                paused: true,
                started: false,
                pos: 0,
            }),
            Effect::Close { stream } => {
                self.media
                    .iter_mut()
                    .find(|m| m.token == stream)
                    .unwrap()
                    .paused = true
            }
            Effect::Play { stream } => {
                let m = self.media.iter_mut().find(|m| m.token == stream).unwrap();
                m.paused = false;
                m.started = true;
            }
            Effect::StaticStop { voice, at } => self.stops.push((voice.generation(), at.frames())),
            Effect::StaticStart { voice, .. } => {
                self.starts.push(voice);
                assert!(!self.panic_start, "injected invalid source host");
            }
            _ => {}
        }
    }
    fn save_intent(&mut self, _: &mut (), on: bool) -> bool {
        self.intent = on;
        true
    }
    fn radio_intent(&mut self, _: &mut ()) -> bool {
        self.intent
    }
    fn paused(&mut self, _: &mut (), s: StreamToken) -> bool {
        self.media.iter().find(|m| m.token == s).unwrap().paused
    }
}
impl DecodedMedia for Host {
    fn peek(&mut self, key: MediaKey) -> DecodedFrame {
        let m = self
            .media
            .iter()
            .find(|m| MediaKey::from(m.token) == key)
            .unwrap();
        let channels = if self.kind == 2 || (self.kind == 3 && key.index() == 0) {
            2
        } else {
            1
        };
        if self.kind == 0 || !m.started || m.paused {
            DecodedFrame::Unavailable {
                stream: key,
                sample_rate: 44100,
                channels,
            }
        } else {
            DecodedFrame::Pcm {
                stream: key,
                sample_rate: 44100,
                channels,
                samples: self.pcm[m.pos % 88200],
            }
        }
    }
    fn consume(&mut self, key: MediaKey) {
        self.media
            .iter_mut()
            .find(|m| MediaKey::from(m.token) == key)
            .unwrap()
            .pos += 1;
    }
}
fn command(e: &Value, host: &mut Host) -> Option<Command> {
    let a = e["args"].as_array().unwrap();
    Some(match e["method"].as_str().unwrap() {
        "pick" => Command::Pick(a[0].as_i64().unwrap() as i32),
        "set" => Command::Set(a[0].as_bool().unwrap()),
        "setStreaming" => Command::SetStreaming(a[0].as_bool().unwrap()),
        "update" => Command::Update {
            want: a[0].as_bool().unwrap(),
            owner: a.get(1).map(|v| host.owner(v.as_u64().unwrap())),
        },
        "warm" => Command::Warm {
            near: a[0].as_bool().unwrap(),
            dt: a[1].as_f64().unwrap(),
            near_linger: a.get(2).and_then(Value::as_bool).unwrap_or(false),
        },
        "emit" => Command::Media {
            stream: host.media[(a[0].as_u64().unwrap() - 1) as usize].token,
            event: if a[1] == "playing" {
                MediaEvent::Playing
            } else {
                MediaEvent::Error
            },
        },
        _ => return None,
    })
}
#[test]
fn actual_source_speaker_static_raw_and_shared_radio_graphs() {
    use crate::audio::mixer::{self, Bus};
    use sop_app::sound::Gate;
    let f = fixture();
    let (noise, pcm, seed) = prepared();
    let path = std::env::var_os("SOP_RADIO_DSP_PROBE_DIR").map(std::path::PathBuf::from);
    if let Some(p) = &path {
        std::fs::create_dir_all(p).unwrap();
    }
    let mut worst = 0f64;
    for c in f["cases"].as_array().unwrap() {
        let (mut audio, mut dsp) = Control::new(noise.clone()).unwrap();
        let mut host = Host::new(seed, pcm.clone(), c["media"].as_str().unwrap());
        let mut radio =
            Controller::new(false, Policy::default(), &mut audio.effects(&mut host)).unwrap();
        assert!(audio.bind_context(radio.context()));
        audio.set_running(true);
        let (mut mix, mut processor) = mixer::Control::new();
        let mut on = true;
        let gate = |on, running| Gate {
            on,
            running,
            playing: true,
        };
        mix.source_state(gate(on, true));
        let mixed = c["mixed"] == true;
        let events = c["events"].as_array().unwrap();
        let mut event = 0;
        let length = c["length"].as_u64().unwrap();
        let mut pcm = Vec::with_capacity(length as usize * 2);
        for frame in 0..length {
            while event < events.len() && events[event]["frame"].as_u64() == Some(frame) {
                let e = &events[event];
                host.frame = e["clock"].as_u64().unwrap_or(frame);
                if let Some(command) = command(e, &mut host) {
                    radio.apply(command, &mut audio.effects(&mut host)).unwrap();
                    assert_eq!(radio.station_index(), e["tuned"].as_i64().unwrap() as i32);
                } else {
                    let a = e["args"].as_array().unwrap();
                    match e["method"].as_str().unwrap() {
                        "hold" => {
                            audio.set_running(false);
                            mix.source_state(gate(on, false));
                            let before = dsp.frames;
                            let mb = processor.frames;
                            crate::audio::oneshot::audit_allocations(|| {
                                for _ in 0..a[0].as_u64().unwrap() {
                                    assert_eq!(dsp.frame(&mut host), [0.; 2]);
                                    if mixed {
                                        assert_eq!(processor.frame([[0.; 2]; 9]), [0.; 2]);
                                    }
                                }
                            });
                            assert_eq!(dsp.frames, before);
                            assert_eq!(processor.frames, mb);
                            audio.set_running(true);
                            mix.source_state(gate(on, true));
                        }
                        "epoch" => audio.begin_epoch(9),
                        "toggle" => {
                            on = !on;
                            if mixed {
                                assert_eq!(mix.source_on(on), mixer::Submit::Queued);
                                mix.source_state(gate(on, true));
                            }
                        }
                        "volume" => assert_eq!(
                            mix.volume(Bus::Radio, a[0].as_f64().unwrap() as f32),
                            mixer::Submit::Queued
                        ),
                        "anc" => {
                            assert_eq!(mix.anc(a[0].as_bool().unwrap()), mixer::Submit::Queued)
                        }
                        "quiet" => mix.set_state(gate(on, true), a[0].as_bool().unwrap()),
                        "duck" => assert_eq!(
                            mix.duck(
                                sop_app::sound::EventStamp {
                                    epoch: 0,
                                    sequence: event as u64
                                },
                                a[0].as_f64().unwrap()
                            ),
                            mixer::Submit::Queued
                        ),
                        _ => panic!("fixture command"),
                    }
                }
                event += 1;
            }
            let raw = dsp.frame(&mut host);
            let out = if mixed {
                let mut buses = [[0.; 2]; 9];
                buses[Bus::Radio as usize] = raw;
                processor.frame(buses)
            } else {
                raw
            };
            pcm.extend(out);
        }
        assert_eq!(host.seed, c["seed_after"].as_u64().unwrap());
        assert!(pcm.iter().all(|v| v.is_finite()));
        let mut error = 0f64;
        for s in c["samples"].as_array().unwrap() {
            let i = s["frame"].as_u64().unwrap() as usize;
            for ch in 0..2 {
                error = error
                    .max((f64::from(pcm[i * 2 + ch]) - s["output"][ch].as_f64().unwrap()).abs());
            }
        }
        eprintln!("{} sparse maxabs={error}", c["name"]);
        worst = worst.max(error);
        if let Some(p) = &path {
            let bytes: Vec<_> = pcm.iter().flat_map(|v| v.to_le_bytes()).collect();
            std::fs::write(
                p.join(format!("native-{}.f32", c["name"].as_str().unwrap())),
                bytes,
            )
            .unwrap();
        }
    }
    assert!(worst < 0.03, "radio source graph drift {worst}");
}
fn setup(kind: &str) -> (Control, dsp::Dsp, Controller, Host) {
    let (noise, pcm, seed) = prepared();
    let (mut control, dsp) = Control::new(noise).unwrap();
    let mut host = Host::new(seed, pcm, kind);
    let radio = Controller::new(false, Policy::default(), &mut control.effects(&mut host)).unwrap();
    assert!(control.bind_context(radio.context()));
    assert!(!control.bind_context(radio.context()));
    control.set_running(true);
    (control, dsp, radio, host)
}
fn apply(
    control: &mut Control,
    dsp: &dsp::Dsp,
    radio: &mut Controller,
    host: &mut Host,
    command: Command,
) {
    host.frame = dsp.frames;
    radio.apply(command, &mut control.effects(host)).unwrap();
}
fn enter(control: &mut Control, dsp: &dsp::Dsp, radio: &mut Controller, host: &mut Host) {
    apply(control, dsp, radio, host, Command::Pick(0));
    let owner = host.owner(0);
    apply(
        control,
        dsp,
        radio,
        host,
        Command::Update {
            want: true,
            owner: Some(owner),
        },
    );
}
#[test]
fn eighth_tail_saturation_refuses_new_start_before_source_effects_but_stops_and_reuses() {
    let (mut control, mut dsp, mut radio, mut host) = setup("none");
    enter(&mut control, &dsp, &mut radio, &mut host);
    for _ in 0..128 {
        dsp.frame(&mut host);
    }
    for i in 1..8 {
        apply(&mut control, &dsp, &mut radio, &mut host, Command::Pick(i));
        for _ in 0..128 {
            dsp.frame(&mut host);
        }
    }
    let first = host.starts[0];
    assert_eq!(host.starts.len(), 8);
    let media = host.media.len();
    let stops = host.stops.len();
    let owners = host.owners.clone();
    let seed = host.seed;
    host.frame = dsp.frames;
    assert_eq!(
        radio.apply(Command::Pick(8), &mut control.effects(&mut host)),
        Err(source::Error::Resource(ResourceError::Full))
    );
    assert_eq!(radio.station_index(), 7);
    assert_eq!(host.owners, owners);
    assert_eq!(host.seed, seed);
    assert_eq!(host.media.len(), media);
    assert_eq!(host.stops.len(), stops);
    assert_eq!(control.stats().static_full, 1);
    apply(
        &mut control,
        &dsp,
        &mut radio,
        &mut host,
        Command::Warm {
            near: true,
            dt: 0.,
            near_linger: false,
        },
    );
    apply(
        &mut control,
        &dsp,
        &mut radio,
        &mut host,
        Command::SetStreaming(false),
    );
    apply(
        &mut control,
        &dsp,
        &mut radio,
        &mut host,
        Command::Set(false),
    );
    assert!(!host.intent);
    assert_eq!(radio.station_index(), -1);
    for _ in 0..128 * 110 {
        dsp.frame(&mut host);
    }
    assert_eq!(control.stats().retired, 8);
    assert_eq!(control.observe(first), None);
    apply(
        &mut control,
        &dsp,
        &mut radio,
        &mut host,
        Command::SetStreaming(true),
    );
    apply(&mut control, &dsp, &mut radio, &mut host, Command::Pick(8));
    let current = *host.starts.last().unwrap();
    assert_ne!(first.generation(), current.generation());
    assert_eq!(control.observe(current), Some(1.));
    assert_eq!(control.observe(first), None);
    let stream = radio.streams().next().unwrap();
    apply(
        &mut control,
        &dsp,
        &mut radio,
        &mut host,
        Command::Media {
            stream,
            event: MediaEvent::Playing,
        },
    );
    for _ in 0..128 {
        dsp.frame(&mut host);
    }
    assert!(control.observe(current).unwrap() < 1.);
}
#[test]
fn complete_queue_host_refusal_unused_and_unwinding_permits_release_native_resources() {
    let (mut control, mut dsp, mut radio, mut host) = setup("none");
    enter(&mut control, &dsp, &mut radio, &mut host);
    for _ in 1..super::transport::CAPACITY {
        apply(
            &mut control,
            &dsp,
            &mut radio,
            &mut host,
            Command::Warm {
                near: true,
                dt: 0.,
                near_linger: false,
            },
        );
    }
    let starts = host.starts.len();
    let seed = host.seed;
    let owners = host.owners.clone();
    assert_eq!(
        radio.apply(Command::Pick(1), &mut control.effects(&mut host)),
        Err(source::Error::Resource(ResourceError::Full))
    );
    assert_eq!(host.starts.len(), starts);
    assert_eq!(host.seed, seed);
    assert_eq!(host.owners, owners);
    assert_eq!(radio.station_index(), 0);
    assert_eq!(control.stats().queue_full, 1);
    for _ in 0..128 {
        dsp.frame(&mut host);
    }
    assert_eq!(control.stats().pending_automation, 0);
    host.full = true;
    assert!(
        radio
            .prepare(Command::Pick(1), &mut control.effects(&mut host))
            .is_err()
    );
    assert_eq!(control.stats().pending_automation, 0);
    host.full = false;
    let reserved = radio
        .prepare(Command::Pick(1), &mut control.effects(&mut host))
        .unwrap();
    assert_eq!(control.stats().pending_automation, 3);
    drop(reserved);
    assert_eq!(control.stats().pending_automation, 0);
    host.panic_start = true;
    host.frame = dsp.frames;
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || radio.apply(Command::Pick(1), &mut control.effects(&mut host))
        ))
        .is_err()
    );
    assert_eq!(control.stats().pending_automation, 0);
    assert_eq!(host.owners[0].remembered, Some(1));
    assert!(host.intent); // External source writes are not rolled back.
}
struct Fault<'a> {
    host: &'a mut Host,
    bad: MediaKey,
    mode: u8,
}
impl DecodedMedia for Fault<'_> {
    fn peek(&mut self, key: MediaKey) -> DecodedFrame {
        if key != self.bad {
            return self.host.peek(key);
        }
        let mut data = match self.host.peek(key) {
            DecodedFrame::Pcm { samples, .. } => samples,
            _ => [0.; 2],
        };
        let mut stream = key;
        let mut rate = 44100;
        let mut channels = 2;
        match self.mode {
            0 => {
                return DecodedFrame::Unavailable {
                    stream: key,
                    sample_rate: 44100,
                    channels: 2,
                };
            }
            1 => data[0] = f32::NAN,
            2 => rate = 48000,
            3 => channels = 3,
            4 => stream.generation += 1,
            5 => data[0] = f32::MAX,
            _ => stream.context += 1,
        };
        DecodedFrame::Pcm {
            stream,
            sample_rate: rate,
            channels,
            samples: data,
        }
    }
    fn consume(&mut self, key: MediaKey) {
        self.host.consume(key);
    }
}
#[test]
fn missing_or_invalid_one_station_is_not_consumed_and_does_not_freeze_other_or_clock() {
    let (mut control, mut dsp, mut radio, mut host) = setup("stereo");
    apply(&mut control, &dsp, &mut radio, &mut host, Command::Pick(0));
    apply(
        &mut control,
        &dsp,
        &mut radio,
        &mut host,
        Command::Warm {
            near: true,
            dt: 0.,
            near_linger: false,
        },
    );
    let owner = host.owner(0);
    apply(
        &mut control,
        &dsp,
        &mut radio,
        &mut host,
        Command::Update {
            want: true,
            owner: Some(owner),
        },
    );
    for _ in 0..128 {
        dsp.frame(&mut host);
    }
    apply(
        &mut control,
        &dsp,
        &mut radio,
        &mut host,
        Command::Update {
            want: false,
            owner: None,
        },
    );
    let keys: Vec<_> = radio.streams().map(MediaKey::from).collect();
    assert_eq!(keys.len(), 2);
    for mode in 0..7 {
        let before = dsp.frames;
        let bad_pos = host
            .media
            .iter()
            .find(|m| MediaKey::from(m.token) == keys[0])
            .unwrap()
            .pos;
        let good_pos = host
            .media
            .iter()
            .find(|m| MediaKey::from(m.token) == keys[1])
            .unwrap()
            .pos;
        let out = dsp.frame(&mut Fault {
            host: &mut host,
            bad: keys[0],
            mode,
        });
        assert!(out.iter().all(|v| v.is_finite()));
        assert_eq!(dsp.frames, before + 1);
        assert_eq!(
            host.media
                .iter()
                .find(|m| MediaKey::from(m.token) == keys[0])
                .unwrap()
                .pos,
            bad_pos
        );
        assert_eq!(
            host.media
                .iter()
                .find(|m| MediaKey::from(m.token) == keys[1])
                .unwrap()
                .pos,
            good_pos + 1
        );
        if mode == 0 {
            assert_eq!(dsp.input.unavailable, 1);
        } else {
            assert_eq!(dsp.input.invalid, 1);
        }
    }
}
#[test]
fn current_static_observation_is_quantum_and_generation_bound_across_callback_thread() {
    fn assert_send<T: Send>() {}
    assert_send::<dsp::Dsp>();
    struct Silent;
    impl DecodedMedia for Silent {
        fn peek(&mut self, key: MediaKey) -> DecodedFrame {
            DecodedFrame::Unavailable {
                stream: key,
                sample_rate: 44100,
                channels: 1,
            }
        }
        fn consume(&mut self, _: MediaKey) {
            panic!("no decoded frames")
        }
    }
    let (mut control, mut dsp, mut radio, mut host) = setup("none");
    enter(&mut control, &dsp, &mut radio, &mut host);
    let voice = host.starts[0];
    assert_eq!(control.observe(voice), Some(1.));
    let (tx, rx) = std::sync::mpsc::channel::<u64>();
    let (ack, done) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || {
        let mut media = Silent;
        while let Ok(n) = rx.recv() {
            for _ in 0..n {
                dsp.frame(&mut media);
            }
            ack.send(dsp.frames).unwrap();
        }
    });
    tx.send(127).unwrap();
    assert_eq!(done.recv().unwrap(), 127);
    assert_eq!(control.observe(voice), Some(1.));
    tx.send(1).unwrap();
    assert_eq!(done.recv().unwrap(), 128);
    assert_eq!(control.observe(voice), Some(0.15f32));
    control.begin_epoch(99);
    assert_eq!(control.observe(voice), Some(0.15f32));
    host.frame = 128;
    let stream = radio.streams().next().unwrap();
    radio
        .apply(
            Command::Media {
                stream,
                event: MediaEvent::Playing,
            },
            &mut control.effects(&mut host),
        )
        .unwrap();
    tx.send(128 * 110).unwrap();
    assert_eq!(done.recv().unwrap(), 128 * 111);
    assert_eq!(control.observe(voice), None);
    host.frame = 128 * 111;
    radio
        .apply(Command::Pick(1), &mut control.effects(&mut host))
        .unwrap();
    let new = *host.starts.last().unwrap();
    assert_eq!(control.observe(new), Some(1.));
    assert_eq!(control.observe(voice), None);
    drop(tx);
    thread.join().unwrap();
}
#[test]
fn source_effect_submission_and_full_callback_have_no_heap_or_pcm_owner_work() {
    let (mut control, mut dsp, mut radio, mut host) = setup("stereo");
    enter(&mut control, &dsp, &mut radio, &mut host);
    let refs = Arc::strong_count(&host.pcm);
    let noise_refs = control.noise_references(); // Context-owned immutable data.
    crate::audio::oneshot::audit_allocations(|| {
        for i in 0..1024 {
            host.frame = dsp.frames;
            radio
                .apply(
                    Command::Warm {
                        near: true,
                        dt: 0.016,
                        near_linger: false,
                    },
                    &mut control.effects(&mut host),
                )
                .unwrap();
            control.begin_epoch(i);
            for _ in 0..128 {
                dsp.frame(&mut host);
            }
            if i % 64 == 0 {
                control.set_running(false);
                let before = dsp.frames;
                for _ in 0..31 {
                    assert_eq!(dsp.frame(&mut host), [0.; 2]);
                }
                assert_eq!(dsp.frames, before);
                control.set_running(true);
            }
        }
    });
    assert_eq!(Arc::strong_count(&host.pcm), refs);
    assert_eq!(control.noise_references(), noise_refs);
    assert_eq!(control.stats().queue_full, 0);
    assert_eq!(dsp.frames, 128 * 1024);
    assert!(radio.has_loading_static()); // Decoded PCM does not infer Playing.
    eprintln!(
        "radio DSP fixed: control={} shared={} queue={} dsp={} plan={} lease={} coeff payload={}",
        std::mem::size_of::<Control>(),
        std::mem::size_of::<transport::Shared>(),
        std::mem::size_of::<transport::Queue>(),
        std::mem::size_of::<dsp::Dsp>(),
        std::mem::size_of::<Plan>(),
        std::mem::size_of::<transport::Lease>(),
        4 * 40
    );
}

#[test]
fn future_start_observation_waits_for_its_rendered_quantum_and_rejects_other_contexts() {
    for (at, after_second) in [(256, 1.), (192, 0.15f32)] {
        let (mut control, mut dsp, mut radio, mut host) = setup("none");
        apply(&mut control, &dsp, &mut radio, &mut host, Command::Pick(0));
        let owner = host.owner(0);
        host.frame = at;
        radio
            .apply(
                Command::Update {
                    want: true,
                    owner: Some(owner),
                },
                &mut control.effects(&mut host),
            )
            .unwrap();
        let voice = host.starts[0];
        for _ in 0..128 {
            dsp.frame(&mut host);
        }
        assert_eq!(control.observe(voice), Some(1.));
        control.begin_epoch(15);
        for _ in 0..128 {
            dsp.frame(&mut host);
        }
        assert_eq!(control.observe(voice), Some(after_second));
        for _ in 0..128 {
            dsp.frame(&mut host);
        }
        assert_eq!(control.observe(voice), Some(0.15f32));
        let (mut other, other_dsp, mut other_radio, mut other_host) = setup("none");
        enter(&mut other, &other_dsp, &mut other_radio, &mut other_host);
        assert_eq!(control.observe(other_host.starts[0]), None);
        assert_eq!(other.observe(voice), None);
    }
}

#[test]
fn retained_future_automation_refuses_before_clock_or_source_mutation() {
    let (mut control, mut dsp, mut radio, mut host) = setup("none");
    enter(&mut control, &dsp, &mut radio, &mut host);
    for _ in 0..128 {
        dsp.frame(&mut host);
    }
    let mut successes = 0;
    loop {
        host.frame = 1_000_000 + successes * 128;
        let seed = host.seed;
        let owners = host.owners.clone();
        let media = host.media.len();
        let result = radio.apply(
            Command::Warm {
                near: true,
                dt: 0.,
                near_linger: false,
            },
            &mut control.effects(&mut host),
        );
        if result.is_err() {
            assert_eq!(result, Err(source::Error::Resource(ResourceError::Full)));
            assert_eq!(host.seed, seed);
            assert_eq!(host.owners, owners);
            assert_eq!(host.media.len(), media);
            assert_eq!(control.stats().automation_full, 1);
            break;
        }
        successes += 1;
        assert!(successes <= AUTOMATION as u64);
        for _ in 0..128 {
            dsp.frame(&mut host);
        }
    }
    assert!(control.stats().pending_automation >= AUTOMATION - 2);
    assert!(control.stats().pending_automation <= AUTOMATION);
    // The permit reserves every possible target, including for shutdown. This
    // future-clock resource gate is separate from the eight-tail release proof.
    assert!(successes > 0);
}
