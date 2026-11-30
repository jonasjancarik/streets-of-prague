use super::*;
use crate::audio::tram::{
    controller::{self, Actor, Listener, Part},
    recordings,
};
use serde_json::{Value, json};
fn bank() -> Arc<Bank> {
    struct Files;
    impl AssetSource for Files {
        async fn read(&self, path: &str) -> anyhow::Result<Vec<u8>> {
            Ok(std::fs::read(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../public")
                    .join(path),
            )?)
        }
    }
    use sop_world::AssetSource;
    let runtime = tokio::runtime::Runtime::new().unwrap();
    Arc::new(runtime.block_on(recordings::bank(&Files)).unwrap())
}
fn random(seed: &mut u64) -> f64 {
    *seed = *seed * 16807 % 2147483647;
    *seed as f64 / 2147483647.
}
fn actor() -> Actor {
    Actor {
        key: 0,
        parts: [Part {
            x: 0.,
            y: 0.,
            angle: 0.,
        }; 3],
        speed: 8.,
        dwell: 0.,
        halt: 0,
        front: 1.,
        halt_ahead: Some(100.),
        ring: None,
        spotted: 0.,
        for_player: false,
        blocker: false,
    }
}
fn frame(sources: &[Actor], dt: f64) -> Frame<'_> {
    Frame {
        dt,
        sources,
        listener: Listener {
            x: 0.,
            y: 0.,
            right: None,
        },
    }
}
fn state() -> Gate {
    Gate {
        running: true,
        on: true,
        playing: false,
    }
}
#[test]
fn actual_source_attach_has_four_clock_reads_each_before_three_offsets_even_held_off() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../../../tests/fixtures/tram-audio-control.json"
    ))
    .unwrap();
    let expected = &fixture["cases"][0]["attach"];
    let mut seed = 17;
    let clack = prepare_clack(|| random(&mut seed)).unwrap();
    let (mut c, mut d) = Control::new(clack).unwrap();
    let bank = bank();
    let order = std::cell::RefCell::new(Vec::new());
    let reads = std::cell::Cell::new(0);
    c.attach(
        bank.clone(),
        || {
            let at = reads.get() * 128;
            reads.set(reads.get() + 1);
            order.borrow_mut().push(json!({"clock":at}));
            at
        },
        || {
            let r = random(&mut seed);
            order.borrow_mut().push(json!({"random":r}));
            r
        },
    )
    .unwrap();
    controller::tests::equal(&json!(*order.borrow()), &expected["order"]);
    assert_eq!(reads.get(), 4);
    assert_eq!(c.retained_pcm_bytes(), 8_035_024);
    assert_eq!(d.frame(), [0.; 2]);
    assert_eq!(d.frames, 0);
    assert_eq!(
        c.attach(bank, || panic!(), || panic!()),
        Err(Error::AlreadyAttached)
    );
    c.set_state(state());
    d.frame();
    assert!(c.ready());
}
#[test]
fn fixed_source_clack_and_invalid_buffers_have_explicit_admission() {
    eprintln!(
        "tram fixed state: queue={} model={} plan={} dsp={}",
        std::mem::size_of::<Queue>(),
        std::mem::size_of::<Model>(),
        std::mem::size_of::<Plan>(),
        std::mem::size_of::<super::super::dsp::Dsp>()
    );
    let mut draws = 0;
    let clack = prepare_clack(|| {
        draws += 1;
        0.5
    })
    .unwrap();
    assert_eq!(draws, 6615);
    assert_eq!(clack.samples().len(), 6615);
    assert_eq!(clack.pcm_bytes(), 26_460);
    assert!(matches!(
        Control::new(PreparedClack {
            samples: Arc::from([0.; 3])
        }),
        Err(Error::Invalid)
    ));
    let mut bad = clack.samples().to_vec();
    bad[3] = f32::NAN;
    assert!(matches!(
        Control::new(PreparedClack {
            samples: bad.into()
        }),
        Err(Error::Invalid)
    ));
    assert_eq!(prepare_clack(|| f64::NAN).err().unwrap(), Error::Random);
}
#[test]
fn source_queue_is_bounded_wrapping_and_numeric_batches_cross_threads() {
    let q = Queue::new();
    q.head.store(usize::MAX - 7, Ordering::Relaxed);
    q.tail.store(usize::MAX - 7, Ordering::Relaxed);
    let mut p = Plan {
        count: 1,
        ..Plan::default()
    };
    for i in 0..CAPACITY {
        assert!(q.available());
        p.ops[0] = Op::Release {
            slot: 0,
            at: i as u64,
        };
        q.publish(&p);
    }
    assert!(!q.available());
    for i in 0..CAPACITY {
        assert!(matches!(q.pop().unwrap().ops[0],Op::Release{at,..}if at==i as u64));
    }
    assert!(q.pop().is_none());
    let q = Arc::new(Queue::new());
    let producer = q.clone();
    let thread = std::thread::spawn(move || {
        let mut p = Plan {
            count: 1,
            ..Plan::default()
        };
        for i in 0..4000 {
            while !producer.available() {
                std::thread::yield_now();
            }
            p.ops[0] = Op::Place {
                slot: 0,
                at: i,
                gain: i as f64,
                pan: -(i as f64),
            };
            producer.publish(&p);
        }
    });
    for i in 0..4000 {
        let p = loop {
            if let Some(p) = q.pop() {
                break p;
            }
            std::thread::yield_now();
        };
        assert!(
            matches!(p.ops[0],Op::Place{at,gain,pan,..}if at==i&&gain==i as f64&&pan==-(i as f64))
        );
    }
    thread.join().unwrap();
}
#[test]
fn outstanding_slot_reservations_precede_rng_and_do_not_silently_drop_source_shots() {
    let mut seed = 17;
    let clack = prepare_clack(|| random(&mut seed)).unwrap();
    let (mut c, mut d) = Control::new(clack).unwrap();
    c.attach(bank(), || 0, || random(&mut seed)).unwrap();
    c.set_state(state());
    let mut actors = [actor()];
    actors[0].spotted = 1.;
    assert!(matches!(
        c.submit(frame(&actors, 5.), || 0, || random(&mut seed)),
        Submit::Queued { shots: 1, .. }
    ));
    for _ in 0..128 {
        d.frame();
    }
    for i in 1..32 {
        actors[0].front = 1. + 24. * i as f64;
        actors[0].ring = Some(i);
        let at = d.frames;
        assert!(matches!(
            c.submit(frame(&actors, 5.), || at, || random(&mut seed)),
            Submit::Queued { shots: 8, .. }
        ));
        for _ in 0..128 {
            d.frame();
        }
    }
    assert_eq!(c.stats().outstanding, 249);
    let before = c.model;
    actors[0].front += 24.;
    actors[0].ring = Some(32);
    assert_eq!(
        c.submit(frame(&actors, 5.), || panic!(), || panic!()),
        Submit::Rejected(Error::Voices)
    );
    assert_eq!(c.stats().outstanding, 249);
    assert_eq!(c.model.voices[0].rung, before.voices[0].rung);
    assert_eq!(c.stats().voice_full, 1);
    for _ in 0..44100 * 5 {
        d.frame();
    }
    assert_eq!(c.stats().outstanding, 0);
    assert_eq!(c.stats().retired, 249);
}
#[test]
fn frame_submission_queue_callback_hold_and_epoch_have_no_heap_or_pcm_owner_work() {
    let mut seed = 17;
    let bank = bank();
    let clack = prepare_clack(|| random(&mut seed)).unwrap();
    let (mut c, mut d) = Control::new(clack).unwrap();
    c.attach(bank.clone(), || 0, || random(&mut seed)).unwrap();
    c.set_state(state());
    let refs = Arc::strong_count(&bank);
    let mut actors = [actor()];
    crate::audio::oneshot::audit_allocations(|| {
        for i in 0..1024 {
            actors[0].front += 0.1;
            let at = d.frames;
            assert!(matches!(
                c.submit(frame(&actors, 0.016), || at, || random(&mut seed)),
                Submit::Queued { .. }
            ));
            c.begin_epoch(i);
            for _ in 0..128 {
                d.frame();
            }
            if i % 64 == 0 {
                c.set_state(Gate {
                    running: false,
                    ..state()
                });
                let before = d.frames;
                for _ in 0..31 {
                    assert_eq!(d.frame(), [0.; 2]);
                }
                assert_eq!(d.frames, before);
                c.set_state(state());
            }
        }
    });
    assert_eq!(Arc::strong_count(&bank), refs);
    assert_eq!(c.model.voices[0].key, Some(0));
    assert_eq!(c.stats().queue_full, 0);
}
