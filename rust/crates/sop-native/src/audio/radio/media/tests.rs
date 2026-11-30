use super::*;
#[path = "http_tests.rs"]
mod http_tests;
#[path = "mp3_stereo_tests.rs"]
mod mp3_stereo_tests;
#[path = "mp3_tests.rs"]
mod mp3_tests;
use serde_json::{Value, json};
use sop_app::persistence::radio_preferences::Policy;
use source::{Command, ContextFrame, Controller, Effect, Effects, StreamToken, UnitRandom};
use std::collections::VecDeque;
struct Host {
    clock: u64,
    random: VecDeque<f64>,
    intent: bool,
    owners: Vec<source::Owner>,
    tokens: Vec<StreamToken>,
    ops: Vec<Value>,
    full: bool,
}
impl Host {
    fn new() -> Self {
        Self {
            clock: 0,
            random: VecDeque::new(),
            intent: true,
            owners: Vec::with_capacity(8),
            tokens: Vec::with_capacity(128),
            ops: Vec::with_capacity(1024),
            full: false,
        }
    }
    fn owner(&mut self, key: u64) -> source::Owner {
        if !self.owners.iter().any(|o| o.key == key) {
            self.owners.push(source::Owner {
                key,
                remembered: None,
            });
        }
        *self.owners.iter().find(|o| o.key == key).unwrap()
    }
}
impl Effects for Host {
    type Permit = ();
    fn reserve(&mut self, _: source::Budget) -> Result<(), ResourceError> {
        if self.full {
            Err(ResourceError::Full)
        } else {
            Ok(())
        }
    }
    fn clock(&mut self, _: &mut ()) -> ContextFrame {
        let c = self.clock;
        self.clock += 128;
        ContextFrame::new(c).unwrap()
    }
    fn random(&mut self, _: &mut ()) -> UnitRandom {
        UnitRandom::new(self.random.pop_front().unwrap_or(0.37)).unwrap()
    }
    fn save_intent(&mut self, _: &mut (), v: bool) -> bool {
        self.intent = v;
        true
    }
    fn radio_intent(&mut self, _: &mut ()) -> bool {
        self.intent
    }
    fn paused(&mut self, _: &mut (), _: StreamToken) -> bool {
        panic!("media mirror must own paused")
    }
    fn emit(&mut self, _: &mut (), e: Effect) {
        match e {
            Effect::Open { stream } => {
                self.tokens.push(stream);
                self.ops
                    .push(json!(["open", stream.index(), stream.generation()]));
            }
            Effect::Close { stream } => self.ops.push(json!(["close", stream.generation()])),
            Effect::Play { stream } => self.ops.push(json!(["play", stream.generation()])),
            Effect::OwnerStation { key, index } => {
                self.owners
                    .iter_mut()
                    .find(|o| o.key == key)
                    .unwrap()
                    .remembered = Some(index)
            }
            _ => {}
        }
    }
}
fn setup() -> (Owner, Reader, Retained, Controller, Host) {
    let (mut owner, reader, guard) = Owner::new().unwrap();
    let mut host = Host::new();
    let controller =
        Controller::new(false, Policy::default(), &mut owner.effects(&mut host)).unwrap();
    (owner, reader, guard, controller, host)
}
#[test]
fn actual_consumption_is_observed_only_after_callback_and_held_poll_retires_connections() {
    let (mut owner, mut reader, _retained, mut controller, mut host) = setup();
    let token = enter(&mut owner, &mut controller, &mut host);
    reader.poll();
    let key = MediaKey::from(token);
    let mut worker = owner.worker(token).unwrap();
    assert_eq!(worker.profile(44100, 2), Push::Accepted);
    assert_eq!(worker.pcm(&[[0.1, -0.2]]), Push::Accepted);
    assert_eq!(
        owner.playback().next().unwrap().1,
        0,
        "decode is not playback"
    );
    assert!(matches!(reader.peek(key), DecodedFrame::Pcm { .. }));
    reader.consume(key);
    assert_eq!(
        owner.playback().next().unwrap().1,
        0,
        "observation waits for bounded poll"
    );
    reader.poll();
    assert_eq!(owner.playback().next().unwrap().1, 1);
    controller
        .apply(Command::Set(false), &mut owner.effects(&mut host))
        .unwrap();
    drop(worker);
    while let Some(notice) = owner.peek_notice() {
        owner.acknowledge(notice);
    }
    assert_eq!(owner.reap(), 0);
    // Exactly the operation used by Voice while held: no DSP or PCM time tick.
    DecodedMedia::poll(&mut reader);
    assert_eq!(owner.reap(), 1);
}
fn enter(owner: &mut Owner, c: &mut Controller, h: &mut Host) -> StreamToken {
    c.apply(Command::Pick(0), &mut owner.effects(h)).unwrap();
    let car = h.owner(0);
    c.apply(
        Command::Update {
            want: true,
            owner: Some(car),
        },
        &mut owner.effects(h),
    )
    .unwrap();
    c.streams().next().unwrap()
}
#[test]
fn actual_source_media_effect_order_and_paused_mirror() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../tests/fixtures/radio-audio-control.json"
    ))
    .unwrap();
    for case in fixture["logs"].as_array().unwrap().iter().take(4) {
        let (mut owner, mut reader, _guard) = Owner::new().unwrap();
        let mut host = Host::new();
        host.intent = case["saved"]["radio"] != "off";
        for (k, v) in case["owners"].as_object().unwrap() {
            host.owners.push(source::Owner {
                key: k.parse().unwrap(),
                remembered: Some(v.as_i64().unwrap() as i32),
            });
        }
        for row in case["constructor"]["logical"].as_array().unwrap() {
            if row[0] == "random" {
                host.random.push_back(row[1].as_f64().unwrap());
            }
        }
        let mut c = Controller::new(
            host.intent,
            Policy::default(),
            &mut owner.effects(&mut host),
        )
        .unwrap();
        for step in case["steps"].as_array().unwrap() {
            host.ops.clear();
            host.clock = step["frame"].as_u64().unwrap();
            for row in step["logical"].as_array().unwrap() {
                if row[0] == "random" {
                    host.random.push_back(row[1].as_f64().unwrap());
                }
            }
            let input = &step["input"];
            let a = input["args"].as_array().unwrap();
            let command = match input["method"].as_str().unwrap() {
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
                    stream: host.tokens[a[0].as_u64().unwrap() as usize - 1],
                    event: if a[1] == "playing" {
                        source::MediaEvent::Playing
                    } else {
                        source::MediaEvent::Error
                    },
                },
                _ => unreachable!(),
            };
            c.apply(command, &mut owner.effects(&mut host)).unwrap();
            let expected: Vec<_> = step["logical"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|v| matches!(v[0].as_str(), Some("open" | "close" | "play")))
                .cloned()
                .collect();
            assert_eq!(host.ops, expected, "{} {:?}", case["name"], input);
            assert_eq!(
                c.station_index(),
                step["state"]["tuned"].as_i64().unwrap() as i32
            );
            for (l, s) in owner
                .logical
                .iter()
                .flatten()
                .zip(step["state"]["streams"].as_array().unwrap())
            {
                assert_eq!(l.token.index(), s["index"].as_u64().unwrap() as usize);
                let snapshot = owner.snapshot(l.token.into()).unwrap();
                assert!(
                    snapshot.anonymous
                        && snapshot.captured_listeners
                        && snapshot.connected
                        && !snapshot.cancelled
                );
                assert_eq!(snapshot.source, Some(source::STATIONS[l.token.index()].url));
                assert_eq!(snapshot.paused, s["paused"].as_bool().unwrap());
            }
            let mut media_steps = Vec::new();
            reader.poll_with(|op, key| {
                let generation = key.generation;
                let row = match op {
                    Step::New => json!(["media_new", generation]),
                    Step::Anonymous => json!(["media_cors", generation, "anonymous"]),
                    Step::Source => {
                        json!(["media_src", generation, source::STATIONS[key.index].url])
                    }
                    Step::ErrorListener => json!(["media_listener", generation, "error"]),
                    Step::PlayingListener => json!(["media_listener", generation, "playing"]),
                    Step::Connected => json!(["media_source", generation]),
                    Step::Play => json!(["media_play", generation]),
                    Step::PausedTrue => json!(["media_paused", generation, true]),
                    Step::PausedFalse => json!(["media_paused", generation, false]),
                    Step::Pause => json!(["media_pause", generation]),
                    Step::ClearSource => json!(["media_remove", generation, "src"]),
                    Step::CancelLoad => json!(["media_load", generation]),
                    Step::MapInsert | Step::MapRemove | Step::Disconnected => return,
                };
                media_steps.push(row);
            });
            let expected_steps: Vec<_> = step["trace"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|op| {
                    let kind = op["kind"].as_str().unwrap();
                    let generation = op["stream"].as_u64()?;
                    Some(match kind {
                        "media_new" | "media_source" | "media_play" | "media_pause"
                        | "media_load" => json!([kind, generation]),
                        "media_cors" | "media_src" | "media_paused" => {
                            json!([kind, generation, op["value"]])
                        }
                        "media_listener" => json!([kind, generation, op["type"]]),
                        "media_remove" => json!([kind, generation, op["name"]]),
                        _ => return None,
                    })
                })
                .collect();
            assert_eq!(
                media_steps, expected_steps,
                "source low-level media order {} {:?}",
                case["name"], input
            );
            owner.reap();
        }
    }
}
#[test]
fn bounded_payload_and_exact_rings_without_callback_heap() {
    let (mut owner, mut reader, guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let mut w = owner.worker(token).unwrap();
    assert!(owner.worker(token).is_none());
    reader.poll();
    assert_eq!(w.profile(48000, 2), Push::Unsupported);
    assert_eq!(w.profile(44100, 2), Push::Accepted);
    let n = owner.peek_notice().unwrap();
    assert_eq!(n.kind, Kind::Profile);
    owner.acknowledge(n);
    let frame = [0.25, -0.5];
    let data = [frame; MAX_FRAMES];
    for _ in 0..PCM / MAX_FRAMES {
        assert_eq!(w.pcm(&data), Push::Accepted);
    }
    assert_eq!(w.pcm(&[frame]), Push::Full);
    crate::audio::oneshot::audit_allocations(|| {
        for _ in 0..PCM {
            match reader.peek(token.into()) {
                DecodedFrame::Pcm { samples, .. } => assert_eq!(samples, frame),
                _ => panic!("retained PCM"),
            };
            reader.consume(token.into());
        }
        assert!(matches!(
            reader.peek(token.into()),
            DecodedFrame::Unavailable { channels: 2, .. }
        ));
    });
    assert_eq!(w.pcm(&[[f32::NAN, 0.]]), Push::Invalid);
    assert_eq!(w.pcm(&[[17., 0.]]), Push::Invalid);
    let bytes = [3; MAX_CHUNK];
    for _ in 0..ENCODED / MAX_CHUNK {
        assert_eq!(w.encoded(&bytes), Push::Accepted);
    }
    assert_eq!(w.encoded(&[1]), Push::Full);
    let mut output = [0; MAX_CHUNK];
    for _ in 0..ENCODED / MAX_CHUNK {
        assert_eq!(w.read_encoded(&mut output).unwrap(), MAX_CHUNK);
        assert_eq!(output, bytes);
    }
    let memory = Owner::memory();
    assert_eq!(memory.ring_payload, 2_621_440);
    assert!(memory.total <= MEMORY_CAP);
    eprintln!(
        "media memory payload={} fixed/headers/maximum scratch={} total={} cap={}",
        memory.ring_payload, memory.fixed_and_headers, memory.total, MEMORY_CAP
    );
    drop(guard);
}
#[test]
fn icy_chunk_boundaries_are_explicit_and_transactional() {
    for split in 1..=26 {
        let mut icy = icy::Icy::new(Some(3)).unwrap();
        let mut data = vec![1, 2, 3, 1];
        data.extend([9; 16]);
        data.extend([4, 5, 6, 0, 7, 8]);
        let mut got = Vec::new();
        for chunk in data.chunks(split) {
            let mut out = [0; MAX_CHUNK];
            let n = icy.push(chunk, &mut out).unwrap();
            got.extend_from_slice(&out[..n]);
        }
        assert_eq!(got, [1, 2, 3, 4, 5, 6, 7, 8]);
        assert!(icy.finish().is_ok());
    }
    let mut icy = icy::Icy::new(Some(1)).unwrap();
    let mut out = [0; 20];
    assert_eq!(icy.push(&[1, 1], &mut []), Err(icy::Error::Output));
    assert_eq!(icy.push(&[1, 1], &mut out), Ok(1));
    assert_eq!(icy.finish(), Err(icy::Error::TruncatedMetadata));
    assert!(icy::Icy::new(Some(0)).is_err());
    assert!(icy::Icy::new(Some(1_048_577)).is_err());
}

#[test]
fn two_logical_streams_four_retiring_generations_require_both_acknowledgements() {
    let (mut owner, mut reader, _guard, mut c, mut host) = setup();
    let first = enter(&mut owner, &mut c, &mut host);
    let mut workers = Vec::new();
    workers.push(owner.worker(first).unwrap());
    reader.poll();
    for i in 1..4 {
        c.apply(Command::Pick(i), &mut owner.effects(&mut host))
            .unwrap();
        let current = c.streams().next().unwrap();
        workers.push(owner.worker(current).unwrap());
        reader.poll();
    }
    assert_eq!(owner.logical.iter().flatten().count(), 1);
    let before = host.ops.len();
    let station = c.station_index();
    assert!(
        c.apply(Command::Pick(4), &mut owner.effects(&mut host))
            .is_err()
    );
    assert_eq!(host.ops.len(), before);
    assert_eq!(c.station_index(), station);
    assert_eq!(workers[0].pcm(&[[0.; 2]]), Push::Cancelled);
    assert_eq!(workers[0].encoded(&[1]), Push::Cancelled);
    assert_eq!(workers[0].notice(Kind::Failure, 1), Push::Cancelled);
    workers[0].retire();
    assert_eq!(owner.reap(), 1);
    c.apply(Command::Pick(4), &mut owner.effects(&mut host))
        .unwrap();
    let new = c.streams().next().unwrap();
    let mut replacement = owner.worker(new).unwrap();
    assert_eq!(replacement.profile(44100, 1), Push::Accepted);
    assert_eq!(replacement.pcm(&[[0.7, f32::NAN]]), Push::Accepted); // unused mono channel is not data.
    assert!(matches!(
        reader.peek(new.into()),
        DecodedFrame::Unavailable { .. }
    ));
    reader.poll();
    assert!(matches!(
        reader.peek(first.into()),
        DecodedFrame::Unavailable { channels: 0, .. }
    ));
    reader.consume(first.into());
    assert!(matches!(reader.peek(new.into()),DecodedFrame::Pcm{samples:[x,y],..}if x==0.7&&y==0.7));
    reader.consume(new.into());
    // Every retiring worker can be cancelled while all ring/notice queues are
    // full; shutdown never needs another worker notice or an open reservation.
    c.apply(Command::Set(false), &mut owner.effects(&mut host))
        .unwrap();
    replacement.retire();
    for w in &mut workers {
        w.retire();
    }
    assert_eq!(owner.reap(), 3); // Three older routes were already acknowledged; current close is pending.
    reader.poll();
    while let Some(n) = owner.peek_notice() {
        assert!(!owner.current(n));
        owner.acknowledge(n);
    }
    owner.reap();
    assert!(
        owner
            .shared
            .slots
            .iter()
            .all(|s| s.state.load(Ordering::Acquire) == FREE)
    );
}

#[test]
fn notices_remain_pending_on_full_delivery_and_never_become_source_events() {
    let (mut owner, mut reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let mut worker = owner.worker(token).unwrap();
    reader.poll();
    for i in 0..4 {
        assert_eq!(worker.notice(Kind::PcmAvailable, i), Push::Accepted);
    }
    assert_eq!(worker.notice(Kind::Failure, 99), Push::Full);
    let n = owner.peek_notice().unwrap();
    assert_eq!(n.kind, Kind::PcmAvailable);
    assert!(c.has_loading_static());
    host.full = true;
    let effects = host.ops.len();
    assert!(
        c.prepare(
            Command::Media {
                stream: token,
                event: source::MediaEvent::Playing
            },
            &mut owner.effects(&mut host)
        )
        .is_err()
    );
    assert_eq!(owner.peek_notice(), Some(n));
    assert_eq!(host.ops.len(), effects);
    assert!(c.has_loading_static());
    host.full = false;
    owner.acknowledge(n);
    assert_eq!(worker.notice(Kind::Failure, 99), Push::Accepted); // still just an injected notice.
    let mut seen = vec![n.sequence];
    while let Some(n) = owner.peek_notice() {
        seen.push(n.sequence);
        owner.acknowledge(n);
    }
    assert_eq!(seen, vec![1, 2, 3, 4, 5]);
    assert!(c.has_loading_static());
    c.apply(Command::Set(false), &mut owner.effects(&mut host))
        .unwrap();
    worker.retire();
    assert_eq!(owner.reap(), 0); // callback close is late.
    reader.poll();
    assert_eq!(owner.reap(), 1);
}

#[test]
fn ring_wrap_concurrent_pcm_and_out_of_band_cancellation_preserve_ownership() {
    fn send<T: Send>() {}
    send::<Worker>();
    send::<Reader>();
    trait IfSend<A> {
        fn marker() {}
    }
    impl<T: ?Sized> IfSend<()> for T {}
    impl<T: ?Sized + Send> IfSend<u8> for T {}
    let _ = <Owner as IfSend<_>>::marker;
    let _ = <Lease as IfSend<_>>::marker;
    let ring = ring::Ring::<AtomicU64>::new(8);
    ring.near_wrap();
    assert!(ring.push(&[1, 2, 3, 4, 5, 6, 7, 8]));
    assert!(!ring.push(&[9]));
    let mut out = [0; 8];
    assert_eq!(ring.pop_into(&mut out), 8);
    assert_eq!(out, [1, 2, 3, 4, 5, 6, 7, 8]);
    let (mut owner, mut reader, guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let mut worker = owner.worker(token).unwrap();
    reader.poll();
    assert_eq!(worker.profile(44100, 2), Push::Accepted);
    owner.acknowledge(owner.peek_notice().unwrap());
    let thread = std::thread::spawn(move || {
        for i in 0..200_000 {
            let frames = [[i as f32 % 16., -(i as f32 % 16.)]];
            loop {
                match worker.pcm(&frames) {
                    Push::Accepted => break,
                    Push::Full => std::thread::yield_now(),
                    _ => panic!("active stream"),
                }
            }
        }
        worker
    });
    for i in 0..200_000 {
        loop {
            match reader.peek(token.into()) {
                DecodedFrame::Pcm { samples, .. } => {
                    assert_eq!(samples, [i as f32 % 16., -(i as f32 % 16.)]);
                    reader.consume(token.into());
                    break;
                }
                DecodedFrame::Unavailable { .. } => std::thread::yield_now(),
            }
        }
    }
    let mut worker = thread.join().unwrap();
    c.apply(Command::Set(false), &mut owner.effects(&mut host))
        .unwrap();
    assert!(worker.cancelled());
    worker.retire();
    reader.poll();
    assert_eq!(owner.reap(), 1);
    let references = Arc::strong_count(&guard.0);
    drop(owner);
    drop(worker);
    crate::audio::oneshot::audit_allocations(|| {
        reader.poll();
        assert!(matches!(
            reader.peek(token.into()),
            DecodedFrame::Unavailable { .. }
        ));
    });
    assert!(Arc::strong_count(&guard.0) < references);
    drop(reader);
    assert_eq!(Arc::strong_count(&guard.0), 1); // final ring destruction remains on retained owner, outside callback.
}

#[test]
fn multiple_workers_publish_ordered_bounded_notices_and_cancel_without_notice_space() {
    let (mut owner, mut reader, _guard, mut c, mut host) = setup();
    let first = enter(&mut owner, &mut c, &mut host);
    let a = owner.worker(first).unwrap();
    c.apply(
        Command::Update {
            want: false,
            owner: None,
        },
        &mut owner.effects(&mut host),
    )
    .unwrap();
    c.apply(
        Command::Warm {
            near: true,
            dt: 0.,
            near_linger: false,
        },
        &mut owner.effects(&mut host),
    )
    .unwrap();
    let second = c.streams().last().unwrap();
    assert_ne!(first, second);
    let b = owner.worker(second).unwrap();
    reader.poll();
    let a = std::thread::spawn(move || {
        let mut a = a;
        assert_eq!(a.profile(44100, 1), Push::Accepted);
        for i in 1..4 {
            assert_eq!(a.notice(Kind::PcmAvailable, i), Push::Accepted);
        }
        a
    });
    let b = std::thread::spawn(move || {
        let mut b = b;
        assert_eq!(b.profile(44100, 2), Push::Accepted);
        for i in 1..4 {
            assert_eq!(b.notice(Kind::PcmAvailable, i), Push::Accepted);
        }
        b
    });
    let (mut a, mut b) = (a.join().unwrap(), b.join().unwrap());
    assert_eq!(a.notice(Kind::End, 0), Push::Full);
    assert_eq!(b.notice(Kind::Failure, 0), Push::Full);
    for sequence in 1..=8 {
        let n = owner.peek_notice().unwrap();
        assert_eq!(n.sequence, sequence);
        if n.kind == Kind::Profile {
            let s = &owner.shared.slots[n.slot];
            assert_eq!(u64::from(s.profile.load(Ordering::Acquire)), n.value);
        }
        owner.acknowledge(n);
    }
    for _ in 0..4 {
        assert_eq!(a.notice(Kind::End, 0), Push::Accepted);
        assert_eq!(b.notice(Kind::Failure, 0), Push::Accepted);
    }
    c.apply(Command::Set(false), &mut owner.effects(&mut host))
        .unwrap();
    assert!(a.cancelled() && b.cancelled());
    a.retire();
    b.retire();
    reader.poll();
    assert_eq!(owner.reap(), 0); // pending stale notices retain physical generation.
    for sequence in 9..=16 {
        let n = owner.peek_notice().unwrap();
        assert_eq!(n.sequence, sequence);
        assert!(!owner.current(n));
        owner.acknowledge(n);
    }
    assert_eq!(owner.reap(), 2);
}

#[test]
fn cancellation_unblocks_full_worker_while_callback_is_late_and_generation_exhaustion_is_explicit()
{
    let (mut owner, mut reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let mut worker = owner.worker(token).unwrap();
    reader.poll();
    assert_eq!(worker.profile(44100, 2), Push::Accepted);
    owner.acknowledge(owner.peek_notice().unwrap());
    let frames = [[0.1, -0.1]; MAX_FRAMES];
    for _ in 0..PCM / MAX_FRAMES {
        assert_eq!(worker.pcm(&frames), Push::Accepted);
    }
    let bytes = [1; MAX_CHUNK];
    for _ in 0..ENCODED / MAX_CHUNK {
        assert_eq!(worker.encoded(&bytes), Push::Accepted);
    }
    owner
        .shared
        .next_notice
        .store(u64::MAX - 1, Ordering::Relaxed);
    assert_eq!(worker.notice(Kind::Failure, 0), Push::Generation);
    assert!(owner.peek_notice().is_none());
    assert!(c.has_loading_static()); // receiving PCM never synthesized Playing.
    let (tx, ready) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || {
        assert_eq!(worker.pcm(&[[0.; 2]]), Push::Full);
        assert_eq!(worker.encoded(&[2]), Push::Full);
        tx.send(()).unwrap();
        loop {
            match worker.pcm(&[[0.; 2]]) {
                Push::Full => std::thread::yield_now(),
                Push::Cancelled => break,
                _ => panic!("source was not consumed"),
            }
        }
        assert_eq!(worker.encoded(&[2]), Push::Cancelled);
    });
    ready.recv().unwrap();
    c.apply(Command::Set(false), &mut owner.effects(&mut host))
        .unwrap();
    assert!(matches!(
        reader.peek(token.into()),
        DecodedFrame::Unavailable { channels: 2, .. }
    ));
    thread.join().unwrap();
    assert_eq!(owner.reap(), 0);
    let old = owner.snapshot(token.into()).unwrap();
    assert!(
        old.paused
            && old.cancelled
            && !old.connected
            && old.source.is_none()
            && old.captured_listeners
    );
    reader.poll();
    assert_eq!(owner.reap(), 1);
    assert!(owner.snapshot(token.into()).is_none());
}

#[test]
fn source_hot_actions_injected_worker_and_callback_do_not_allocate_or_transfer_owners() {
    let (mut owner, mut reader, guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let mut worker = owner.worker(token).unwrap();
    reader.poll();
    assert_eq!(worker.profile(44100, 2), Push::Accepted);
    owner.acknowledge(owner.peek_notice().unwrap());
    let refs = Arc::strong_count(&guard.0);
    let sample = [[0.2, -0.3]];
    crate::audio::oneshot::audit_allocations(|| {
        for _ in 0..1024 {
            c.apply(
                Command::Warm {
                    near: true,
                    dt: 0.016,
                    near_linger: false,
                },
                &mut owner.effects(&mut host),
            )
            .unwrap();
            assert_eq!(worker.pcm(&sample), Push::Accepted);
            reader.poll();
            assert!(
                matches!(reader.peek(token.into()),DecodedFrame::Pcm{samples:[x,y],..}if x==0.2&&y== -0.3)
            );
            reader.consume(token.into());
        }
    });
    assert_eq!(Arc::strong_count(&guard.0), refs);
    assert!(c.has_loading_static());
    assert!(owner.peek_notice().is_none());
}
