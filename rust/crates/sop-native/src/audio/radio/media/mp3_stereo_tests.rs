use super::*;
use crate::audio::radio::{
    media::ports::*,
    mp3::{self, Step as DecodeStep, Stop},
};
const STEREO: &[u8] = include_bytes!("../../../../../../tests/fixtures/radio-mp3-stereo/RL.mp3");
const MONO: &[u8] = include_bytes!("../../../../../../tests/fixtures/radio-mp3/sine440.mp3");
fn feeder(mut producer: EncodedProducer) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        for chunk in STEREO.chunks(997) {
            loop {
                match producer.push(chunk) {
                    Push::Accepted => break,
                    Push::Full => std::thread::yield_now(),
                    Push::Cancelled => return,
                    e => panic!("unexpected feed {e:?}"),
                }
            }
        }
        let _ = producer.finish(InputEnd::Eof);
    })
}
fn drain(reader: &mut Reader, key: MediaKey, pcm: &mut Vec<[f32; 2]>) {
    while let DecodedFrame::Pcm {
        samples, channels, ..
    } = reader.peek(key)
    {
        assert_eq!(channels, 2);
        pcm.push(samples);
        reader.consume(key);
    }
}
fn decode(block: bool) -> (Vec<[f32; 2]>, (usize, isize, usize)) {
    let (mut owner, mut reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    reader.poll();
    let (producer, ports) = owner.worker(token).unwrap().split();
    let feed = feeder(producer);
    let (ready, wait) = std::sync::mpsc::channel();
    let (resume, go) = std::sync::mpsc::channel();
    let decoder = std::thread::spawn(move || {
        let mut result = None;
        let memory = crate::audio::oneshot::audit_requested_bytes(|| {
            let mut d = mp3::Worker::open(ports).unwrap();
            let mut blocked = false;
            loop {
                match d.step() {
                    DecodeStep::Backpressure if block && !blocked => {
                        let old = (d.packets, d.frames);
                        for _ in 0..100 {
                            assert_eq!(d.step(), DecodeStep::Backpressure);
                        }
                        assert_eq!(old, (d.packets, d.frames));
                        ready.send(()).unwrap();
                        go.recv().unwrap();
                        blocked = true;
                    }
                    DecodeStep::Backpressure => std::thread::yield_now(),
                    DecodeStep::Stopped(s) => {
                        assert_eq!(s, Stop::EofBoundaryUnknown);
                        result = Some((d.packets, d.frames));
                        break;
                    }
                    _ => {}
                }
            }
        });
        (result.unwrap(), memory)
    });
    if block {
        wait.recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        resume.send(()).unwrap();
    }
    let mut pcm = Vec::with_capacity(1300000);
    while !decoder.is_finished() {
        drain(&mut reader, token.into(), &mut pcm);
        std::thread::yield_now();
    }
    drain(&mut reader, token.into(), &mut pcm);
    let ((packets, frames), memory) = decoder.join().unwrap();
    feed.join().unwrap();
    assert_eq!(frames, pcm.len() as u64);
    assert_eq!(packets * 1152, frames);
    assert!(c.has_loading_static());
    (pcm, memory)
}
#[test]
fn stereo_real_activity_persistent_decode_and_full_output_are_exact() {
    let (pcm, memory) = decode(false);
    println!(
        "stereo frames={} decoder peak={} net_retained={} cumulative={}",
        pcm.len(),
        memory.0,
        memory.1,
        memory.2
    );
    assert!(pcm.iter().any(|p| p[0].abs() > 0.1));
    assert!(pcm.iter().any(|p| p[1].abs() > 0.1));
    assert!(pcm.iter().any(|p| p[0] != p[1]));
    let (blocked, _) = decode(true);
    assert_eq!(blocked.len(), pcm.len());
    assert!(
        blocked
            .iter()
            .zip(&pcm)
            .all(|(a, b)| a[0].to_bits() == b[0].to_bits() && a[1].to_bits() == b[1].to_bits())
    );
    if let Ok(dir) = std::env::var("SOP_MP3_STEREO_OUT") {
        let path = std::path::Path::new(&dir);
        let bytes: Vec<u8> = pcm
            .iter()
            .flat_map(|p| p.iter().flat_map(|x| x.to_le_bytes()))
            .collect();
        std::fs::write(path.join("native.f32"), bytes).unwrap();
        // Exact raw frame sequence returned by the same MpaReader/gapless=false
        // boundary. This is not a guessed trim or a file-timeline replacement.
        use symphonia::core::{
            formats::{FormatOptions, FormatReader},
            io::{MediaSourceStream, MediaSourceStreamOptions, ReadOnlySource},
        };
        let mss = MediaSourceStream::new(
            Box::new(ReadOnlySource::new(std::io::Cursor::new(STEREO))),
            MediaSourceStreamOptions { buffer_len: 65536 },
        );
        let mut reader = symphonia::default::formats::MpaReader::try_new(
            mss,
            &FormatOptions {
                enable_gapless: false,
                ..Default::default()
            },
        )
        .unwrap();
        let mut bytes = Vec::new();
        while let Ok(packet) = reader.next_packet() {
            bytes.extend_from_slice(&(packet.data.len() as u32).to_le_bytes());
            bytes.extend_from_slice(&packet.data);
        }
        std::fs::write(path.join("packets.bin"), bytes).unwrap();
    }
}
#[test]
fn stereo_decoder_fixed_reserve_is_not_widened() {
    // Warm all fixed codec tables first; then audit another complete stereo run.
    drop(decode(false));
    let (_, memory) = decode(false);
    assert!(memory.0 + std::mem::size_of::<mp3::Worker>() + 32768 <= mp3::DECODER_CAP);
    println!(
        "stereo warm peak={} net_retained={} cumulative={}, worker_layout={} scratch_reserve=32768, reserve={}",
        memory.0,
        memory.1,
        memory.2,
        std::mem::size_of::<mp3::Worker>(),
        mp3::DECODER_CAP
    );
}
#[test]
fn stereo_cancellation_while_both_encoded_and_pcm_are_backpressured() {
    let (mut owner, mut reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    reader.poll();
    let (producer, ports) = owner.worker(token).unwrap().split();
    let feed = feeder(producer);
    let (ready, wait) = std::sync::mpsc::channel();
    let (resume, go) = std::sync::mpsc::channel();
    let decoder = std::thread::spawn(move || {
        let mut d = mp3::Worker::open(ports).unwrap();
        while d.step() != DecodeStep::Backpressure {}
        ready.send(()).unwrap();
        go.recv().unwrap();
        assert_eq!(d.step(), DecodeStep::Stopped(Stop::Cancelled));
    });
    wait.recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    let start = std::time::Instant::now();
    while owner.shared.slots[0].encoded.len() <= 131072 - 997 {
        assert!(start.elapsed() < std::time::Duration::from_secs(5));
        std::thread::yield_now();
    }
    c.apply(Command::Set(false), &mut owner.effects(&mut host))
        .unwrap();
    resume.send(()).unwrap();
    decoder.join().unwrap();
    feed.join().unwrap();
    reader.poll();
    assert_eq!(owner.reap(), 0);
    while let Some(n) = owner.peek_notice() {
        owner.acknowledge(n);
    }
    assert_eq!(owner.reap(), 1);
}
#[test]
fn stereo_actual_first_frame_profiles_and_real_channel_changes_are_gated() {
    use symphonia::core::{
        formats::{FormatOptions, FormatReader},
        io::{MediaSourceStream, MediaSourceStreamOptions, ReadOnlySource},
    };
    for (first, second, channels, frames) in [(STEREO, MONO, 2, 1209600), (MONO, STEREO, 1, 222336)]
    {
        let mss = MediaSourceStream::new(
            Box::new(ReadOnlySource::new(std::io::Cursor::new(first))),
            MediaSourceStreamOptions { buffer_len: 65536 },
        );
        let mut r = symphonia::default::formats::MpaReader::try_new(
            mss,
            &FormatOptions {
                enable_gapless: false,
                ..Default::default()
            },
        )
        .unwrap();
        let p = &r.default_track().unwrap().codec_params;
        assert_eq!(p.sample_rate, Some(44100));
        assert_eq!(p.channels.unwrap().count(), channels);
        let packet = r.next_packet().unwrap();
        assert_eq!((if packet.data[3] >> 6 == 3 { 1 } else { 2 }), channels);
        assert_eq!(packet.data[2] & 12, 0);
        let (mut owner, mut reader, _guard, mut c, mut host) = setup();
        let token = enter(&mut owner, &mut c, &mut host);
        reader.poll();
        let (mut producer, ports) = owner.worker(token).unwrap().split();
        let feed = std::thread::spawn(move || {
            for bytes in [first, second] {
                for chunk in bytes.chunks(997) {
                    loop {
                        match producer.push(chunk) {
                            Push::Accepted => break,
                            Push::Full => std::thread::yield_now(),
                            Push::Cancelled => return,
                            e => panic!("unexpected {e:?}"),
                        }
                    }
                }
            }
            let _ = producer.finish(InputEnd::Eof);
        });
        let decoder = std::thread::spawn(move || {
            let mut d = mp3::Worker::open(ports).unwrap();
            loop {
                match d.step() {
                    DecodeStep::Backpressure => std::thread::yield_now(),
                    DecodeStep::Stopped(s) => return (s, d.frames),
                    _ => {}
                }
            }
        });
        let mut consumed = 0;
        while !decoder.is_finished() {
            while let DecodedFrame::Pcm {
                channels: actual, ..
            } = reader.peek(token.into())
            {
                assert_eq!(usize::from(actual), channels);
                reader.consume(token.into());
                consumed += 1;
            }
            std::thread::yield_now();
        }
        while let DecodedFrame::Pcm {
            channels: actual, ..
        } = reader.peek(token.into())
        {
            assert_eq!(usize::from(actual), channels);
            reader.consume(token.into());
            consumed += 1;
        }
        let (end, n) = decoder.join().unwrap();
        assert_eq!(end, Stop::LocalUnsupported);
        assert_eq!(n, frames);
        assert_eq!(consumed, n);
        feed.join().unwrap();
    }
}
