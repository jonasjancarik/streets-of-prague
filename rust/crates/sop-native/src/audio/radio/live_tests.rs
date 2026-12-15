use super::*;
use crate::audio::{MixVolumes, Voice};
use sop_app::sound::Gate;
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    net::TcpListener,
    thread,
    time::{Duration, Instant},
};
#[derive(Default)]
struct Store {
    values: BTreeMap<String, String>,
    writes: usize,
    fail: bool,
}
impl Storage for Store {
    type Error = ();
    fn length(&self) -> Result<usize, ()> {
        Ok(self.values.len())
    }
    fn key(&self, n: usize) -> Result<Option<String>, ()> {
        Ok(self.values.keys().nth(n).cloned())
    }
    fn get_item(&self, k: &str) -> Result<Option<String>, ()> {
        Ok(self.values.get(k).cloned())
    }
    fn set_item(&mut self, k: &str, v: &str) -> Result<(), ()> {
        self.writes += 1;
        if self.fail {
            Err(())
        } else {
            self.values.insert(k.into(), v.into());
            Ok(())
        }
    }
    fn remove_item(&mut self, k: &str) -> Result<(), ()> {
        self.values.remove(k);
        Ok(())
    }
}
fn boot(store: &Store, pool: http::Pool, target: Option<String>) -> (Session, Sound, Voice) {
    let mut prepared = Prepared::with_http(store, pool).unwrap();
    if let Some(target) = target {
        prepared.workers.test_target(0, target);
    }
    let (sound, voice, owner) = Sound::prepare_context(
        vec![],
        MixVolumes::default(),
        false,
        true,
        0x12345678,
        Some(|construction: RadioConstruction<'_>| prepared.attach(construction, store, false)),
    )
    .unwrap();
    sound.sync_source_state(
        Gate {
            running: true,
            on: true,
            playing: true,
        },
        false,
    );
    (prepared.finish(owner.unwrap()).unwrap(), sound, *voice)
}
fn render(voice: &mut Voice, n: usize) -> f64 {
    (0..n * 2)
        .map(|_| f64::from(voice.next().unwrap()).powi(2))
        .sum()
}
fn pump(
    session: &mut Session,
    sound: &mut Sound,
    voice: &mut Voice,
    store: &mut Store,
    done: impl Fn(&Session) -> bool,
) {
    let until = Instant::now() + Duration::from_secs(3);
    while !done(session) {
        assert!(
            Instant::now() < until,
            "radio worker deadline: {:?}",
            session.status().last_failure
        );
        render(voice, 128);
        session.poll(sound, store).unwrap();
        thread::sleep(Duration::from_millis(1));
    }
}
#[test]
fn native_policy_file_limit_refuses_construction_without_defaulting_exclusions() {
    use sop_app::persistence::{FileStorage, radio_preferences};
    use std::{
        fs,
        sync::atomic::{AtomicU64, Ordering},
    };
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.codex-attachments/radio-policy-limit")
        .join(format!(
            "{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
    let mut store = FileStorage::open_with_limit(&root, radio_preferences::MAX_BYTES).unwrap();
    let mut raw = r#"{"blocked":["wave"]}"#.to_owned();
    raw.extend(std::iter::repeat_n(
        ' ',
        radio_preferences::MAX_BYTES - raw.len(),
    ));
    store.set_item(radio_preferences::KEY, &raw).unwrap();
    let prepared = Prepared::new(&store).unwrap();
    assert!(!prepared.prefs.policy().allows(0));
    drop(prepared);

    // Same actual key/profile, one byte beyond the native read boundary. The
    // writer's admission limit is deliberately not relaxed to create this case.
    let path = root.join("kv-726164696f2d707265666572656e636573.json");
    raw.push(' ');
    fs::write(&path, raw.as_bytes()).unwrap();
    assert_eq!(
        store.get_item(radio_preferences::KEY).unwrap_err().kind(),
        io::ErrorKind::FileTooLarge
    );
    let error = Prepared::new(&store)
        .err()
        .expect("oversized policy admitted");
    assert_eq!(
        error.downcast_ref::<io::Error>().unwrap().kind(),
        io::ErrorKind::FileTooLarge
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        raw.as_bytes(),
        "refusal rewrote policy"
    );

    // A genuine ordinary read failure still follows the source caught-read
    // default. Only the typed native size refusal changes admission.
    fs::write(&path, [0xff]).unwrap();
    assert_eq!(
        store.get_item(radio_preferences::KEY).unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
    let prepared = Prepared::new(&store).unwrap();
    assert!(prepared.prefs.policy().allows(0));
    assert_eq!(fs::read(path).unwrap(), [0xff]);
}
#[test]
fn complete_owned_feed_reaches_actual_voice_then_hold_mute_and_cancel_preserve_source_owner() {
    const MP3: &[u8] = include_bytes!("../../../../../tests/fixtures/radio-mp3/sine440.mp3");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let mut data = [0; 4096];
        let mut n = 0;
        while !data[..n].windows(4).any(|s| s == b"\r\n\r\n") {
            n += s.read(&mut data[n..]).unwrap();
        }
        write!(s,"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nAccess-Control-Allow-Origin: *\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",MP3.len()).unwrap();
        s.write_all(MP3).unwrap();
    });
    let mut store = Store::default();
    let pool = http::Pool::owned_loopback(&[address]).unwrap();
    let (mut radio, mut sound, mut voice) =
        boot(&store, pool, Some(format!("http://{address}/mp3")));
    radio
        .apply(Command::Pick(0), &mut sound, &mut store)
        .unwrap();
    radio
        .apply(
            Command::Update {
                want: true,
                owner: Some(Car {
                    key: 2,
                    remembered: None,
                }),
            },
            &mut sound,
            &mut store,
        )
        .unwrap();
    assert_eq!(radio.remembered(2), Some(0));
    assert_eq!(radio.status().playing_events, 0);
    pump(&mut radio, &mut sound, &mut voice, &mut store, |s| {
        s.status().playing_events > 0
    });
    assert!(!radio.status().loading_static);
    assert_eq!(radio.status().failed_station, None);
    assert_eq!(radio.take_failure_notice(), None);
    assert!(radio.status().consumed_frames > 0);
    render(&mut voice, 22050); // Source loading-static fade/tail has completed.
    assert!(
        render(&mut voice, 22050) > 0.001,
        "actual source speaker/Radio bus is silent after static"
    );
    let old_context = radio.status().context;
    sound.begin_epoch(88);
    assert_eq!(radio.status().context, old_context);
    assert_eq!(radio.remembered(2), Some(0));
    // Source hold closes downloading before freezing the shared clock. Metadata
    // polling keeps actual retirement live under the held callback.
    radio
        .apply(Command::SetStreaming(false), &mut sound, &mut store)
        .unwrap();
    sound.sync_source_state(
        Gate {
            running: false,
            on: true,
            playing: false,
        },
        false,
    );
    let clock = sound.clock_frames();
    assert_eq!(render(&mut voice, 4096), 0.);
    assert_eq!(sound.clock_frames(), clock);
    let until = Instant::now() + Duration::from_secs(3);
    while radio.workers.pending() != 0 {
        assert!(Instant::now() < until);
        render(&mut voice, 128);
        radio.poll(&mut sound, &mut store).unwrap();
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(radio.remembered(2), Some(0));
    assert!(radio.intent());
    sound.sync_source_state(
        Gate {
            running: true,
            on: false,
            playing: false,
        },
        false,
    );
    render(&mut voice, 4096);
    assert!(sound.clock_frames() > clock, "master mute freezes clock");
    drop(voice);
    radio.retire(sound).run();
    server.join().unwrap();
}
#[test]
fn station_memory_survives_transfer_but_not_retirement_or_namespace_reuse() {
    use sop_core::{city_identity::CityIds, network::{GraphBudget, GraphLimits}};
    let budget = GraphBudget::new(GraphLimits::default());
    let city = CityIds::new(&budget, 3).unwrap();
    let lease = city.allocate().unwrap();
    let key = lease.id().encoded();
    assert_eq!(city.resolve_live(key), Some(lease.id()));
    for token in [0, 1, 2, u64::MAX] { assert!(city.resolve_live(token).is_none()); }
    let pool = http::Pool::owned_loopback(&["127.0.0.1:19".parse().unwrap()]).unwrap();
    let mut store = Store::default();
    let (mut radio, mut sound, voice) = boot(&store, pool, None);
    radio.apply(Command::SetStreaming(false), &mut sound, &mut store).unwrap();
    let enter = |key, index| Command::Update {
        want: true, owner: Some(Car { key, remembered: Some(index) })
    };
    radio.apply(enter(key, 0), &mut sound, &mut store).unwrap();
    let second = city.allocate().unwrap();
    radio.apply(enter(second.id().encoded(), 1), &mut sound, &mut store).unwrap();
    assert_eq!(radio.lingering().unwrap().key, key);
    let next = CityIds::new(&budget, 3).unwrap();
    let replacement = next.allocate().unwrap();
    assert_eq!(replacement.id().encoded(), key);
    let random = sound.random;
    radio.detach_car_namespace();
    assert_eq!(sound.random, random);
    assert_eq!(radio.remembered(key), None);
    assert_eq!(radio.remembered(second.id().encoded()), None);
    assert_eq!(radio.lingering().unwrap().index, 0);
    radio.apply(enter(key, 2), &mut sound, &mut store).unwrap();
    assert_eq!(radio.remembered(key), Some(2));
    assert_eq!(radio.lingering().unwrap().index, 1);
    let retired = next.allocate().unwrap();
    let old = retired.id().encoded();
    drop(retired);
    let fresh = next.allocate().unwrap();
    assert_ne!(fresh.id().encoded(), old);
    assert!(next.resolve_live(old).is_none());
    radio.cars.resize(MAX_CARS, Car { key: old, remembered: Some(0) });
    radio.prepare_car(fresh.id().encoded(), |_| true);
    assert_eq!(radio.cars.len(), MAX_CARS);
    radio.prepare_car(fresh.id().encoded(), |k| next.resolve_live(k).is_some());
    assert_eq!(radio.cars.len(), 1);
    assert_eq!(radio.remembered(key), Some(2));
    radio.apply(enter(fresh.id().encoded(), 1), &mut sound, &mut store).unwrap();
    assert_eq!(radio.remembered(fresh.id().encoded()), Some(1));
    drop(voice);
    radio.retire(sound).run();
}

#[test]
fn pool_refusal_precedes_source_rng_car_or_store_and_user_storage_failure_keeps_memory() {
    let address = "127.0.0.1:19".parse().unwrap();
    let pool = http::Pool::owned_loopback(&[address]).unwrap();
    let mut store = Store::default();
    let (mut radio, mut sound, voice) = boot(&store, pool, None);
    radio
        .apply(Command::Pick(0), &mut sound, &mut store)
        .unwrap();
    let holds: Vec<_> = (0..4).map(|_| radio.workers.reserve().unwrap()).collect();
    let random = sound.random;
    let writes = store.writes;
    assert!(matches!(
        radio.apply(
            Command::Update {
                want: true,
                owner: Some(Car {
                    key: 2,
                    remembered: None
                })
            },
            &mut sound,
            &mut store
        ),
        Err(facade::Error::Source(source::Error::Resource(
            ResourceError::Full
        )))
    ));
    assert_eq!(sound.random, random);
    assert_eq!(store.writes, writes);
    assert_eq!(radio.remembered(2), None);
    drop(holds);
    store.fail = true;
    let receipt = radio
        .apply(Command::Set(false), &mut sound, &mut store)
        .unwrap();
    assert!(receipt.persistence_failures > 0);
    assert!(!radio.on());
    assert!(!radio.intent());
    assert_eq!(radio.persistence(), PersistenceOutcome::Failed);
    drop(voice);
    radio.retire(sound).run();
}
#[test]
fn station_failure_pulses_once_and_clears_on_recovery_or_retirement() {
    let mut store = Store::default();
    let pool = http::Pool::owned_loopback(&["127.0.0.1:19".parse().unwrap()]).unwrap();
    let (mut radio, mut sound, voice) =
        boot(&store, pool, Some("http://127.0.0.1:19/mp3".into()));
    radio.apply(Command::Pick(0), &mut sound, &mut store).unwrap();
    radio.apply(Command::Update { want: true, owner: Some(Car { key: 2, remembered: None }) },
        &mut sound, &mut store).unwrap();
    assert_eq!(radio.status().playing_events, 0);
    let stream = radio.source.controller().streams().next().unwrap();
    radio.apply(Command::Media { stream, event: source::MediaEvent::Error }, &mut sound, &mut store).unwrap();
    assert_eq!(radio.status().failed_station, Some(0));
    assert_eq!(radio.take_failure_notice(), Some(source::STATIONS[0].name));
    assert_eq!(radio.take_failure_notice(), None);
    radio.apply(Command::Media { stream, event: source::MediaEvent::Playing }, &mut sound, &mut store).unwrap();
    assert_eq!(radio.status().failed_station, None);
    radio.apply(Command::Media { stream, event: source::MediaEvent::Error }, &mut sound, &mut store).unwrap();
    radio.apply(Command::Set(false), &mut sound, &mut store).unwrap();
    assert_eq!(radio.status().failed_station, None);
    assert_eq!(radio.take_failure_notice(), Some(source::STATIONS[0].name));
    assert_eq!(radio.take_failure_notice(), None);
    drop(voice);
    radio.retire(sound).run();
}

#[test]
fn local_gate_and_source_media_failure_are_distinct_and_refused_tune_cannot_retry_old_station() {
    assert_eq!(
        classify(
            http::Outcome::Stall(http::Phase::Body),
            mp3::Stop::TransportFailure
        ),
        Some(Failure::NativeStall)
    );
    assert_eq!(
        classify(http::Outcome::HttpStatus(404), mp3::Stop::TransportFailure),
        Some(Failure::MediaNetwork)
    );
    assert_eq!(
        classify(http::Outcome::Cancelled, mp3::Stop::Cancelled),
        Some(Failure::Cancelled)
    );
    let pool = http::Pool::owned_loopback(&["127.0.0.1:19".parse().unwrap()]).unwrap();
    let mut store = Store::default();
    let (mut radio, mut sound, mut voice) = boot(&store, pool, None);
    radio.gate = Some(Failure::NativeUnsupported);
    radio
        .apply(Command::SetStreaming(true), &mut sound, &mut store)
        .unwrap();
    assert!(!radio.status().streaming);
    assert!(radio.intent());
    radio.source.fill_test_queue();
    assert!(matches!(
        radio.apply(Command::Next, &mut sound, &mut store),
        Err(facade::Error::Source(source::Error::Resource(
            ResourceError::Full
        )))
    ));
    assert_eq!(radio.gate, Some(Failure::NativeUnsupported));
    render(&mut voice, 128);
    radio
        .apply(Command::Pick(1234), &mut sound, &mut store)
        .unwrap();
    assert_eq!(radio.gate, Some(Failure::NativeUnsupported));
    radio
        .apply(Command::Set(false), &mut sound, &mut store)
        .unwrap();
    assert_eq!(radio.gate, None);
    assert!(!radio.intent());
    fn is_send<T: Send>() {}
    is_send::<Shutdown>();
    drop(voice);
    radio.retire(sound).run();
}
