use super::*;
use crate::audio::radio::{
    media::ports::*,
    mp3::{self, Step as DecodeStep, Stop},
};
const MP3: &[u8] = include_bytes!("../../../../../../tests/fixtures/radio-mp3/sine440.mp3");
fn feed(p: &mut EncodedProducer, bytes: &[u8]) {
    for c in bytes.chunks(MAX_CHUNK) {
        assert_eq!(p.push(c), Push::Accepted);
    }
    assert_eq!(p.finish(InputEnd::Eof), Push::Accepted);
}
fn drain(reader: &mut Reader, key: MediaKey, pcm: &mut Vec<f32>) {
    while let DecodedFrame::Pcm { samples, .. } = reader.peek(key) {
        assert_eq!(samples[0], samples[1]);
        pcm.push(samples[0]);
        reader.consume(key);
    }
}
pub(super) fn decode(bytes: &[u8]) -> (Vec<f32>, Stop, u64) {
    let (mut owner, mut reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let (mut producer, ports) = owner.worker(token).unwrap().split();
    feed(&mut producer, bytes);
    reader.poll();
    let mut decoder = match mp3::Worker::open(ports) {
        Ok(d) => d,
        Err(s) => return (vec![], s, 0),
    };
    let mut pcm = Vec::with_capacity(256000);
    for _ in 0..1000 {
        match decoder.step() {
            DecodeStep::Stopped(s) => return (pcm, s, decoder.packets),
            _ => drain(&mut reader, token.into(), &mut pcm),
        }
    }
    panic!("bounded fixture decoder did not terminate")
}
#[test]
fn mp3_persistent_nonzero_raw_pcm_and_backpressure() {
    let (expected, end, packets) = decode(MP3);
    println!(
        "raw MP3 frames={} packets={} end={end:?}",
        expected.len(),
        packets
    );
    assert_eq!(end, Stop::EofBoundaryUnknown);
    assert_eq!(expected.len(), 193 * 1152);
    assert!(expected.iter().any(|x| x.abs() > 0.5));
    if let Ok(path) = std::env::var("SOP_MP3_PCM") {
        let bytes: Vec<u8> = expected.iter().flat_map(|x| x.to_le_bytes()).collect();
        std::fs::write(path, bytes).unwrap();
    }
    let (mut owner, mut reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let (mut producer, ports) = owner.worker(token).unwrap().split();
    feed(&mut producer, MP3);
    reader.poll();
    let mut decoder = mp3::Worker::open(ports).unwrap();
    loop {
        if decoder.step() == DecodeStep::Backpressure {
            break;
        }
    }
    let packets = decoder.packets;
    let frames = decoder.frames;
    for _ in 0..100 {
        assert_eq!(decoder.step(), DecodeStep::Backpressure);
    }
    assert_eq!((decoder.packets, decoder.frames), (packets, frames));
    let mut actual = Vec::new();
    drain(&mut reader, token.into(), &mut actual);
    loop {
        match decoder.step() {
            DecodeStep::Stopped(s) => {
                assert_eq!(s, end);
                break;
            }
            _ => drain(&mut reader, token.into(), &mut actual),
        }
    }
    assert_eq!(actual, expected);
}
#[test]
fn mp3_starvation_is_not_eof_and_awaiting_input_cancels() {
    let (mut owner, mut reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let (mut producer, ports) = owner.worker(token).unwrap().split();
    reader.poll();
    let thread = std::thread::spawn(move || {
        let mut decoder = mp3::Worker::open(ports).unwrap();
        let mut n = 0;
        loop {
            match decoder.step() {
                DecodeStep::Packet(k) => n += k,
                DecodeStep::Backpressure => std::thread::yield_now(),
                DecodeStep::Stopped(s) => return (n, s),
            }
        }
    });
    std::thread::sleep(std::time::Duration::from_millis(15));
    assert!(!thread.is_finished());
    for byte in &MP3[..10000] {
        assert_eq!(producer.push(&[*byte]), Push::Accepted);
    }
    std::thread::sleep(std::time::Duration::from_millis(15));
    assert!(!thread.is_finished());
    assert_eq!(producer.finish(InputEnd::Cancelled), Push::Accepted);
    let (_, end) = thread.join().unwrap();
    assert_eq!(end, Stop::Cancelled);
    // A distinct real transport failure is never relabelled as Source Error.
    let (mut owner, _reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let (mut producer, ports) = owner.worker(token).unwrap().split();
    producer.finish(InputEnd::TransportFailure);
    assert!(matches!(
        mp3::Worker::open(ports),
        Err(Stop::TransportFailure)
    ));
}
#[test]
fn split_ports_all_retirement_orders_and_unwind_do_not_reuse_live_memory() {
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let (mut owner, mut reader, _guard, mut c, mut host) = setup();
        let token = enter(&mut owner, &mut c, &mut host);
        let (p, DecoderPorts { input, output }) = owner.worker(token).unwrap().split();
        let mut ports: [Option<Box<dyn Send>>; 3] = [
            Some(Box::new(p)),
            Some(Box::new(input)),
            Some(Box::new(output)),
        ];
        c.apply(Command::Pick(1), &mut owner.effects(&mut host))
            .unwrap();
        reader.poll();
        for (n, i) in order.into_iter().enumerate() {
            assert_eq!(owner.reap(), 0);
            drop(ports[i].take());
            assert_eq!(owner.reap(), usize::from(n == 2));
        }
    }
    let (mut owner, mut reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let worker = owner.worker(token).unwrap();
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let (_p, _ports) = worker.split();
        panic!("owner unwinds after complete unique split");
    }));
    c.apply(Command::Pick(1), &mut owner.effects(&mut host))
        .unwrap();
    reader.poll();
    assert_eq!(owner.reap(), 1);
}
#[test]
fn mp3_explicit_prefix_profile_and_scan_bounds() {
    let mut tagged = b"ID3\x04\0\0\0\0\0\x03abc".to_vec();
    tagged.extend(MP3);
    assert_eq!(decode(&tagged).0, decode(MP3).0);
    for bytes in [
        b"ID3\x04\0\x80\0\0\0\0".as_slice(),
        b"ID3\x03\0\0\0\x04\0\0",
    ] {
        assert!(matches!(
            decode(bytes).1,
            Stop::LocalUnsupported | Stop::LocalLimit
        ));
    }
    let (mut owner, _reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let (mut producer, ports) = owner.worker(token).unwrap().split();
    let t = std::thread::spawn(move || mp3::Worker::open(ports).err().unwrap());
    // Terminal scan budget must escape upstream sync loops, not retry forever.
    for _ in 0..16 {
        loop {
            match producer.push(&[0; MAX_CHUNK]) {
                Push::Full => std::thread::yield_now(),
                Push::Accepted => break,
                _ => break,
            }
        }
        if t.is_finished() {
            break;
        }
    }
    assert_eq!(t.join().unwrap(), Stop::LocalLimit);
    for n in [0, 1, 3, 9, 417, 418, 419, 835, 836, MP3.len() - 1] {
        let (_, end, _) = decode(&MP3[..n]);
        assert!(matches!(
            end,
            Stop::DecodeFailure | Stop::EofBoundaryUnknown
        ));
    }
    // Standards-shaped 48kHz MPEG1 LayerIII headers: unsupported before codec.
    let mut other_rate = vec![0; 768];
    for at in [0, 384] {
        other_rate[at..at + 4].copy_from_slice(&[255, 251, 148, 0]);
    }
    assert_eq!(decode(&other_rate).1, Stop::LocalUnsupported);
    // Opaque tag bodies, count and size have independent caps.
    let mut tags = Vec::new();
    for _ in 0..5 {
        tags.extend_from_slice(b"ID3\x04\0\0\0\0\0\0");
    }
    tags.extend(MP3);
    assert_eq!(decode(&tags).1, Stop::LocalLimit);
    let mut metadata_limit = b"ID3\x04\0\0\0\x04\0\0".to_vec();
    metadata_limit.extend(MP3);
    assert_eq!(decode(&metadata_limit).1, Stop::LocalLimit);
}
#[test]
fn mp3_stereo_constructed_silence_and_midstream_profile_change() {
    let make = |header: [u8; 4], size: usize| {
        let mut bytes = vec![0; size * 4];
        for at in (0..bytes.len()).step_by(size) {
            bytes[at..at + 4].copy_from_slice(&header);
        }
        bytes
    };
    let stereo = make([255, 251, 144, 0], 417);
    let (mut owner, mut reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let (mut producer, ports) = owner.worker(token).unwrap().split();
    feed(&mut producer, &stereo);
    reader.poll();
    let mut decoder = mp3::Worker::open(ports).unwrap();
    let mut frames = 0;
    loop {
        match decoder.step() {
            DecodeStep::Stopped(s) => {
                assert_eq!(s, Stop::EofBoundaryUnknown);
                break;
            }
            _ => {
                while let DecodedFrame::Pcm {
                    samples, channels, ..
                } = reader.peek(token.into())
                {
                    assert_eq!(channels, 2);
                    assert_eq!(samples, [0.; 2]);
                    reader.consume(token.into());
                    frames += 1;
                }
            }
        }
    }
    assert_eq!(frames, 4608);
    // First valid mono packets establish the profile; a later stereo packet
    // is rejected before codec.decode (not resampled/downmixed/reset).
    let mut mixed = make([255, 251, 144, 192], 417);
    mixed.extend(stereo);
    let (pcm, end, packets) = decode(&mixed);
    assert_eq!(end, Stop::LocalUnsupported);
    assert_eq!(packets, 4);
    assert_eq!(pcm.len(), 4608);
}
#[test]
fn mp3_requested_allocation_bounds_cold_and_warm() {
    // Run this test alone in a fresh process to record cold lazy codebooks.
    // Input/PCM buffers and output collection are allocated outside the meter.
    let (mut owner, mut reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let (mut producer, ports) = owner.worker(token).unwrap().split();
    feed(&mut producer, MP3);
    reader.poll();
    let mut pcm = Vec::with_capacity(256000);
    let mut decoder = None;
    let (peak, retained, requested) = crate::audio::oneshot::audit_requested_bytes(|| {
        let mut d = mp3::Worker::open(ports).unwrap();
        loop {
            match d.step() {
                DecodeStep::Stopped(_) => break,
                _ => drain(&mut reader, token.into(), &mut pcm),
            }
        }
        decoder = Some(d);
    });
    println!(
        "MP3 cold requested={requested} peak={peak} retained={retained}, media={}",
        Owner::memory().total
    );
    assert!(
        peak + std::mem::size_of::<mp3::Worker>() + 32768 <= mp3::DECODER_CAP + mp3::GLOBAL_CAP
    );
    let cold_retained = retained;
    drop(decoder.take());
    let (token, mut producer, ports) = {
        c.apply(Command::Pick(1), &mut owner.effects(&mut host))
            .unwrap();
        reader.poll();
        let token = c.streams().next().unwrap();
        let (p, d) = owner.worker(token).unwrap().split();
        (token, p, d)
    };
    feed(&mut producer, MP3);
    pcm.clear();
    let (peak, retained, requested) = crate::audio::oneshot::audit_requested_bytes(|| {
        let mut d = mp3::Worker::open(ports).unwrap();
        loop {
            match d.step() {
                DecodeStep::Stopped(_) => break,
                _ => drain(&mut reader, token.into(), &mut pcm),
            }
        }
        decoder = Some(d);
    });
    println!("MP3 warm full decode requested={requested} peak={peak} retained={retained}");
    assert!(peak + std::mem::size_of::<mp3::Worker>() + 32768 <= mp3::DECODER_CAP);
    assert!(cold_retained.saturating_sub(retained) <= mp3::GLOBAL_CAP as isize);
    assert!(Owner::memory().total + 4 * mp3::DECODER_CAP + mp3::GLOBAL_CAP <= mp3::APPLICATION_CAP);
}
#[test]
fn split_ports_unique_threads_and_pending_packet_cancel_are_explicit() {
    fn send<T: Send>() {}
    send::<EncodedProducer>();
    send::<EncodedConsumer>();
    send::<DecodedWriter>();
    trait IfSync<A> {
        fn marker() {}
    }
    impl<T: ?Sized> IfSync<()> for T {}
    impl<T: ?Sized + Sync> IfSync<u8> for T {}
    let _ = <EncodedProducer as IfSync<_>>::marker;
    let _ = <EncodedConsumer as IfSync<_>>::marker;
    let _ = <DecodedWriter as IfSync<_>>::marker;
    let (mut owner, mut reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let (mut producer, ports) = owner.worker(token).unwrap().split();
    feed(&mut producer, MP3);
    reader.poll();
    let mut d = mp3::Worker::open(ports).unwrap();
    while d.step() != DecodeStep::Backpressure {}
    c.apply(Command::Set(false), &mut owner.effects(&mut host))
        .unwrap();
    assert_eq!(d.step(), DecodeStep::Stopped(Stop::Cancelled));
    // Cancellation is out-of-band even with full PCM and a retained notice.
    drop(d);
    drop(producer);
    reader.poll();
    assert_eq!(owner.reap(), 0);
    while let Some(n) = owner.peek_notice() {
        owner.acknowledge(n);
    }
    assert_eq!(owner.reap(), 1);
    // Producer abandonment wakes a waiting decoder and never means EOF.
    let token = enter(&mut owner, &mut c, &mut host);
    let (producer, ports) = owner.worker(token).unwrap().split();
    let t = std::thread::spawn(move || mp3::Worker::open(ports).err().unwrap());
    drop(producer);
    assert_eq!(t.join().unwrap(), Stop::Cancelled);
}
#[test]
fn mp3_separate_concurrent_feed_decoder_and_callback_cross_ring_capacity() {
    let (mut owner, mut reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let (mut producer, ports) = owner.worker(token).unwrap().split();
    reader.poll();
    let feed = std::thread::spawn(move || {
        for _ in 0..4 {
            for chunk in MP3.chunks(173) {
                loop {
                    match producer.push(chunk) {
                        Push::Accepted => break,
                        Push::Full => std::thread::yield_now(),
                        e => panic!("unexpected feed {e:?}"),
                    }
                }
            }
        }
        assert_eq!(producer.finish(InputEnd::Eof), Push::Accepted);
    });
    let decoder = std::thread::spawn(move || {
        let mut d = mp3::Worker::open(ports).unwrap();
        loop {
            match d.step() {
                DecodeStep::Packet(_) => {}
                DecodeStep::Backpressure => std::thread::yield_now(),
                DecodeStep::Stopped(s) => return (s, d.packets, d.frames),
            }
        }
    });
    let mut n = 0;
    let start = std::time::Instant::now();
    while !decoder.is_finished() {
        crate::audio::oneshot::audit_allocations(|| {
            while let DecodedFrame::Pcm { .. } = reader.peek(token.into()) {
                reader.consume(token.into());
                n += 1;
            }
        });
        assert!(
            start.elapsed().as_secs() < 10,
            "concurrent decoder failed to progress"
        );
        std::thread::yield_now();
    }
    while let DecodedFrame::Pcm { .. } = reader.peek(token.into()) {
        reader.consume(token.into());
        n += 1;
    }
    feed.join().unwrap();
    let (end, packets, frames) = decoder.join().unwrap();
    assert_eq!(end, Stop::EofBoundaryUnknown);
    assert_eq!(packets, 4 * 193);
    assert_eq!(frames, 4 * 222336);
    assert_eq!(n, frames);
}
#[test]
fn mp3_profile_notice_full_or_exhausted_is_not_cancel_or_source_error() {
    let (mut owner, _reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let mut worker = owner.worker(token).unwrap();
    for _ in 0..4 {
        assert_eq!(worker.notice(Kind::PcmAvailable, 0), Push::Accepted);
    }
    let (mut producer, ports) = worker.split();
    feed(&mut producer, MP3);
    let mut d = mp3::Worker::open(ports).unwrap();
    assert_eq!(d.step(), DecodeStep::Backpressure);
    assert_eq!(d.packets, 0);
    owner.acknowledge(owner.peek_notice().unwrap());
    assert_eq!(d.step(), DecodeStep::Packet(1152));
    assert!(c.has_loading_static());
    let (mut owner, _reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let (mut producer, ports) = owner.worker(token).unwrap().split();
    feed(&mut producer, MP3);
    owner.shared.next_notice.store(u64::MAX, Ordering::Relaxed);
    let mut d = mp3::Worker::open(ports).unwrap();
    assert_eq!(d.step(), DecodeStep::Stopped(Stop::LocalLimit));
    assert_eq!(d.packets, 0);
    assert!(c.has_loading_static());
    // A manually retired legacy Worker cannot be revived by splitting it.
    let (mut owner, _reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let mut worker = owner.worker(token).unwrap();
    worker.retire();
    let (
        mut producer,
        DecoderPorts {
            mut input,
            mut output,
        },
    ) = worker.split();
    assert_eq!(producer.push(&[1]), Push::Cancelled);
    assert_eq!(input.read(&mut [0; 1]), ReadState::End(InputEnd::Cancelled));
    assert_eq!(output.profile(1), Push::Cancelled);
}
