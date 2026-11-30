use super::*;
use crate::audio::radio::{
    http::{self, Outcome, Phase, Reason},
    media::ports::*,
    mp3,
};
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    time::Duration,
};
const MP3: &[u8] = include_bytes!("../../../../../../tests/fixtures/radio-mp3/sine440.mp3");
const ORIGIN: &str = "http://127.0.0.1:19";
#[test]
fn actual_source_body_profile_strips_icy_and_admits_source_observed_text_mp3_mime() {
    let wire = b"abc\x01metadata paddingdef\x00";
    assert_eq!(&wire[4..20], b"metadata padding");
    let (addr, thread) = server(move |mut stream| {
        write!(stream, "HTTP/1.1 200 OK\r\nConnection: close\r\nAccess-Control-Allow-Origin: *\r\nContent-Type: text/plain\r\nicy-metaint: 3\r\nContent-Length: {}\r\n\r\n", wire.len()).unwrap();
        for slice in wire.chunks(2) {
            stream.write_all(slice).unwrap();
        }
    });
    let (mut owner, _reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let (
        p,
        DecoderPorts {
            mut input,
            output: _output,
        },
    ) = owner.worker(token).unwrap().split();
    let pool = http::Pool::owned_loopback(&[addr]).unwrap();
    let job = pool
        .prepare(&format!("http://{addr}/audio"), ORIGIN, p)
        .unwrap()
        .with_source_body();
    let receipt = std::thread::spawn(move || job.run()).join().unwrap();
    thread.join().unwrap();
    assert_eq!(receipt.outcome, Outcome::Eof);
    assert_eq!(receipt.bytes, wire.len() as u64);
    let mut bytes = [0; 32];
    assert_eq!(input.read(&mut bytes), ReadState::Data(6));
    assert_eq!(&bytes[..6], b"abcdef");
    assert_eq!(input.read(&mut bytes), ReadState::End(InputEnd::Eof));
}
fn server(
    action: impl FnOnce(TcpStream) + Send + 'static,
) -> (SocketAddr, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let t = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut data = [0; 4096];
        let mut n = 0;
        while n < data.len() {
            let k = stream.read(&mut data[n..]).unwrap();
            assert_ne!(k, 0);
            n += k;
            if data[..n].windows(4).any(|b| b == b"\r\n\r\n") {
                break;
            }
        }
        let s = std::str::from_utf8(&data[..n])
            .unwrap()
            .to_ascii_lowercase();
        assert!(s.starts_with("get /"));
        assert!(s.contains("range: bytes=0-\r\n"));
        assert!(s.contains("accept-encoding: identity\r\n"));
        assert!(s.contains("origin: "));
        if s.starts_with("get /tainted ") {
            assert!(s.contains("origin: null\r\n"));
        }
        assert!(!s.contains("\r\ncookie:"));
        assert!(!s.contains("\r\nauthorization:"));
        assert!(!s.contains("icy-metadata"));
        action(stream);
    });
    (addr, t)
}
fn response(mut stream: TcpStream, status: &str, headers: &str, body: &[u8]) {
    write!(stream,"HTTP/1.1 {status}\r\nConnection: close\r\nAccess-Control-Allow-Origin: *\r\nContent-Type: audio/mpeg\r\n{headers}\r\n").unwrap();
    stream.write_all(body).unwrap();
}
fn run(status: &'static str, headers: String, body: Vec<u8>) -> (http::Receipt, Vec<u8>) {
    let (addr, t) = server(move |stream| response(stream, status, &headers, &body));
    let (mut owner, _reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let (
        p,
        DecoderPorts {
            mut input,
            output: _output,
        },
    ) = owner.worker(token).unwrap().split();
    let pool = http::Pool::owned_loopback(&[addr]).unwrap();
    let job = pool
        .prepare(&format!("http://{addr}/audio"), ORIGIN, p)
        .unwrap();
    let receipt = std::thread::spawn(move || job.run()).join().unwrap();
    t.join().unwrap();
    assert_eq!(pool.active(), 0);
    let mut got = Vec::new();
    loop {
        let mut bytes = [0; 16384];
        match input.read(&mut bytes) {
            ReadState::Data(n) => got.extend(&bytes[..n]),
            ReadState::End(_) => break,
            ReadState::Starved => panic!("finished producer must be terminal"),
        }
    }
    (receipt, got)
}
#[test]
fn http_real_loopback_fixed_chunked_ranges_and_explicit_rejections() {
    for (status, headers, body, expected) in [
        (
            "200 OK",
            "Content-Length: 3\r\n",
            b"abc".as_slice(),
            Outcome::Eof,
        ),
        (
            "200 OK",
            "Transfer-Encoding: chunked\r\n",
            b"1\r\na\r\n2\r\nbc\r\n0\r\n\r\n",
            Outcome::Eof,
        ),
        (
            "206 Partial Content",
            "Content-Length: 3\r\nContent-Range: bytes 0-2/3\r\n",
            b"abc",
            Outcome::Eof,
        ),
        (
            "206 Partial Content",
            "Content-Length: 3\r\nContent-Range: bytes 1-3/4\r\n",
            b"abc",
            Outcome::Unsupported(Reason::Range),
        ),
        (
            "200 OK",
            "Content-Length: 3\r\nContent-Encoding: gzip\r\n",
            b"abc",
            Outcome::Unsupported(Reason::Encoding),
        ),
        (
            "200 OK",
            "Content-Length: 3\r\nicy-metaint: 1024\r\n",
            b"abc",
            Outcome::Unsupported(Reason::Icy),
        ),
        (
            "403 Forbidden",
            "Content-Length: 3\r\n",
            b"abc",
            Outcome::HttpStatus(403),
        ),
        (
            "200 OK",
            "Content-Length: 30\r\n",
            b"abc",
            Outcome::Network(Phase::Body),
        ),
        (
            "200 OK",
            "Content-Length: 3\r\nAccess-Control-Allow-Origin: *\r\n",
            b"abc",
            Outcome::Unsupported(Reason::Headers),
        ),
    ] {
        let (receipt, got) = run(status, headers.into(), body.into());
        assert_eq!(receipt.outcome, expected);
        if expected == Outcome::Eof {
            assert_eq!(got, b"abc");
            assert_eq!(receipt.bytes, 3);
        } else {
            assert!(got.is_empty());
        }
    }
    let (receipt, _) = run(
        "200 OK",
        format!("Content-Length: 0\r\nX-Too-Large: {}\r\n", "a".repeat(2049)),
        vec![],
    );
    assert_eq!(receipt.outcome, Outcome::Limit(Reason::Headers));
}
#[test]
fn http_cors_mime_and_header_caps_precede_any_audio() {
    for (headers, expected) in [
        (
            "Content-Type: audio/mpeg\r\n".to_owned(),
            Outcome::Unsupported(Reason::Cors),
        ),
        (
            "Access-Control-Allow-Origin: http://wrong.invalid\r\nContent-Type: audio/mpeg\r\n"
                .to_owned(),
            Outcome::Unsupported(Reason::Cors),
        ),
        (
            "Access-Control-Allow-Origin: *\r\nContent-Type: text/plain\r\n".to_owned(),
            Outcome::Unsupported(Reason::Mime),
        ),
        (
            format!(
                "Access-Control-Allow-Origin: *\r\nContent-Type: audio/mpeg\r\n{}",
                (0..33).map(|i| format!("X-{i}: a\r\n")).collect::<String>()
            ),
            Outcome::Limit(Reason::Headers),
        ),
    ] {
        let (addr, t) = server(move |mut stream| {
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n{headers}\r\nabc"
            )
            .unwrap();
        });
        let (mut owner, _reader, _guard, mut c, mut host) = setup();
        let token = enter(&mut owner, &mut c, &mut host);
        let (p, _ports) = owner.worker(token).unwrap().split();
        let pool = http::Pool::owned_loopback(&[addr]).unwrap();
        let job = pool
            .prepare(&format!("http://{addr}/audio"), ORIGIN, p)
            .unwrap();
        let r = std::thread::spawn(move || job.run()).join().unwrap();
        t.join().unwrap();
        assert_eq!(r.outcome, expected);
        assert_eq!(r.bytes, 0);
        assert!(c.has_loading_static());
    }
}
#[test]
fn http_redirects_taint_origin_and_refuse_unowned_targets_without_request() {
    let (target, t) = server(move |mut stream| {
        write!(stream,"HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: null\r\nContent-Type: audio/mpeg\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc").unwrap();
    });
    let (first, f) = server(move |stream| {
        response(
            stream,
            "302 Found",
            &format!("Location: http://{target}/tainted\r\nContent-Length: 0\r\n"),
            b"",
        )
    });
    let (mut owner, _reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let (p, _ports) = owner.worker(token).unwrap().split();
    let pool = http::Pool::owned_loopback(&[first, target]).unwrap();
    let job = pool
        .prepare(&format!("http://{first}/audio"), ORIGIN, p)
        .unwrap();
    let r = std::thread::spawn(move || job.run()).join().unwrap();
    f.join().unwrap();
    t.join().unwrap();
    assert_eq!(r.outcome, Outcome::Eof);
    assert_eq!(r.redirects, 1);
    let (addr, t) = server(move |stream| {
        response(
            stream,
            "302 Found",
            "Location: https://example.invalid/station\r\nContent-Length: 0\r\n",
            b"",
        )
    });
    let (mut owner, _reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let (p, _ports) = owner.worker(token).unwrap().split();
    let pool = http::Pool::owned_loopback(&[addr]).unwrap();
    let job = pool
        .prepare(&format!("http://{addr}/audio"), ORIGIN, p)
        .unwrap();
    let r = std::thread::spawn(move || job.run()).join().unwrap();
    t.join().unwrap();
    assert_eq!(r.outcome, Outcome::Unsupported(Reason::Scope));
}
#[test]
fn http_complete_mp3_feed_decoder_and_callback_are_bit_exact() {
    let (addr, t) = server(move |stream| {
        response(
            stream,
            "200 OK",
            &format!("Content-Length: {}\r\n", MP3.len()),
            MP3,
        )
    });
    let (mut owner, mut reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    reader.poll();
    let (p, ports) = owner.worker(token).unwrap().split();
    let pool = http::Pool::owned_loopback(&[addr]).unwrap();
    let job = pool
        .prepare(&format!("http://{addr}/audio"), ORIGIN, p)
        .unwrap();
    let network = std::thread::spawn(move || job.run());
    let decode = std::thread::spawn(move || {
        let mut d = mp3::Worker::open(ports).unwrap();
        loop {
            match d.step() {
                mp3::Step::Stopped(s) => return (s, d.frames),
                mp3::Step::Backpressure => std::thread::yield_now(),
                _ => {}
            }
        }
    });
    let mut pcm = Vec::new();
    while !decode.is_finished() {
        while let DecodedFrame::Pcm { samples, .. } = reader.peek(token.into()) {
            pcm.push(samples[0]);
            reader.consume(token.into());
        }
        std::thread::yield_now();
    }
    while let DecodedFrame::Pcm { samples, .. } = reader.peek(token.into()) {
        pcm.push(samples[0]);
        reader.consume(token.into());
    }
    let (end, frames) = decode.join().unwrap();
    assert_eq!(end, mp3::Stop::EofBoundaryUnknown);
    assert_eq!(frames, 222336);
    assert_eq!(pcm.len(), 222336);
    assert_eq!(network.join().unwrap().outcome, Outcome::Eof);
    t.join().unwrap();
    assert!(c.has_loading_static());
    let reference = super::mp3_tests::decode(MP3).0;
    assert_eq!(pcm, reference);
}
#[test]
fn http_cancel_pending_header_body_and_full_ring_without_false_stall() {
    for kind in 0..3 {
        let started = Arc::new(AtomicBool::new(false));
        let observed = started.clone();
        let (addr, server) = server(move |mut stream| {
            observed.store(true, Ordering::Release);
            if kind == 1 {
                write!(stream,"HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nContent-Type: audio/mpeg\r\nContent-Length: 1000000\r\n\r\n").unwrap();
            }
            if kind == 2 {
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nContent-Type: audio/mpeg\r\nContent-Length: 1048576\r\n\r\n"
                );
                let _ = stream.write_all(&[7; 1048576]);
            }
            let mut b = [0; 128];
            let _ = stream.read(&mut b);
        });
        let (mut owner, mut reader, _guard, mut c, mut host) = setup();
        let token = enter(&mut owner, &mut c, &mut host);
        let (p, _ports) = owner.worker(token).unwrap().split();
        let pool = http::Pool::owned_loopback(&[addr]).unwrap();
        let job = pool
            .prepare(&format!("http://{addr}/audio"), ORIGIN, p)
            .unwrap()
            .test_timing(Duration::from_millis(100));
        let network = std::thread::spawn(move || job.run());
        let start = std::time::Instant::now();
        while !started.load(Ordering::Acquire) {
            assert!(start.elapsed() < Duration::from_secs(3));
            std::thread::yield_now();
        }
        if kind == 2 {
            // Wait until the encoded ring is full, then exceed network deadline.
            let start = std::time::Instant::now();
            while owner.shared.slots[0].encoded.len() <= 131072 - 16384 {
                assert!(start.elapsed() < Duration::from_secs(3));
                std::thread::yield_now();
            }
            std::thread::sleep(Duration::from_millis(200));
            assert!(!network.is_finished());
        } else {
            std::thread::sleep(Duration::from_millis(30));
        }
        c.apply(Command::Set(false), &mut owner.effects(&mut host))
            .unwrap();
        reader.poll();
        let start = std::time::Instant::now();
        let receipt = network.join().unwrap();
        assert!(start.elapsed() < Duration::from_secs(2));
        assert_eq!(receipt.outcome, Outcome::Cancelled);
        server.join().unwrap();
        assert_eq!(pool.active(), 0);
    }
}
#[test]
fn http_stall_receipts_are_local_and_never_source_media_errors() {
    for phase in [Phase::Header, Phase::Body] {
        let (addr, t) = server(move |mut stream| {
            if phase == Phase::Body {
                write!(stream,"HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nContent-Type: audio/mpeg\r\nContent-Length: 100\r\n\r\n").unwrap();
            }
            let mut b = [0];
            let _ = stream.read(&mut b);
        });
        let (mut owner, _reader, _guard, mut c, mut host) = setup();
        let token = enter(&mut owner, &mut c, &mut host);
        let (p, _ports) = owner.worker(token).unwrap().split();
        let pool = http::Pool::owned_loopback(&[addr]).unwrap();
        let job = pool
            .prepare(&format!("http://{addr}/audio"), ORIGIN, p)
            .unwrap()
            .test_timing(Duration::from_millis(30));
        let receipt = std::thread::spawn(move || job.run()).join().unwrap();
        t.join().unwrap();
        assert_eq!(receipt.outcome, Outcome::Stall(phase));
        assert!(c.has_loading_static());
    }
}
#[test]
fn http_runtime_cleanup_precedes_producer_retirement_even_on_unwind() {
    for unwind in [false, true] {
        let idle = unwind.then(|| TcpListener::bind("127.0.0.1:0").unwrap());
        let (addr, t) = if let Some(listener) = &idle {
            (listener.local_addr().unwrap(), None)
        } else {
            let (addr, t) =
                server(move |stream| response(stream, "200 OK", "Content-Length: 3\r\n", b"abc"));
            (addr, Some(t))
        };
        let (mut owner, _reader, _guard, mut c, mut host) = setup();
        let token = enter(&mut owner, &mut c, &mut host);
        let (p, _ports) = owner.worker(token).unwrap().split();
        let pool = http::Pool::owned_loopback(&[addr]).unwrap();
        let job = pool
            .prepare(&format!("http://{addr}/audio"), ORIGIN, p)
            .unwrap();
        struct Probe {
            shared: Arc<Shared>,
            seen: Arc<AtomicBool>,
        }
        impl Drop for Probe {
            fn drop(&mut self) {
                assert_eq!(
                    self.shared.slots[0].retired_parts.load(Ordering::Acquire) & 1,
                    0
                );
                self.seen.store(true, Ordering::Release);
            }
        }
        let seen = Arc::new(AtomicBool::new(false));
        let probe = Probe {
            shared: owner.shared.clone(),
            seen: seen.clone(),
        };
        let result = std::thread::spawn(move || {
            job.run_with(move |runtime| {
                runtime.spawn(async move {
                    let _probe = probe;
                    std::future::pending::<()>().await;
                });
                if unwind {
                    panic!("injected HTTP worker unwind after runtime task registration");
                }
            })
        })
        .join();
        assert_eq!(result.is_err(), unwind);
        assert!(seen.load(Ordering::Acquire));
        assert_eq!(pool.active(), 0);
        assert_ne!(
            owner.shared.slots[0].retired_parts.load(Ordering::Acquire) & 1,
            0
        );
        if unwind {
            // No connection was attempted before the injected failure.
            let listener = idle.unwrap();
            listener.set_nonblocking(true).unwrap();
            assert_eq!(
                listener.accept().unwrap_err().kind(),
                std::io::ErrorKind::WouldBlock
            );
        } else {
            t.unwrap().join().unwrap();
        }
    }
}
#[test]
fn http_client_worker_actual_requested_allocations_and_bounds_are_reported() {
    let (addr, t) = server(move |stream| {
        response(
            stream,
            "200 OK",
            &format!("Content-Length: {}\r\n", MP3.len()),
            MP3,
        )
    });
    let (mut owner, _reader, _guard, mut c, mut host) = setup();
    let token = enter(&mut owner, &mut c, &mut host);
    let (p, _ports) = owner.worker(token).unwrap().split();
    let pool = http::Pool::owned_loopback(&[addr]).unwrap();
    let job = pool
        .prepare(&format!("http://{addr}/audio"), ORIGIN, p)
        .unwrap();
    let (receipt, memory) = std::thread::spawn(move || {
        let mut receipt = None;
        let memory = crate::audio::oneshot::audit_requested_bytes(|| receipt = Some(job.run()));
        (receipt.unwrap(), memory)
    })
    .join()
    .unwrap();
    t.join().unwrap();
    println!(
        "HTTP loopback peak={} retained={} cumulative_requested={} max_chunk={} bytes={}",
        memory.0, memory.1, memory.2, receipt.max_chunk, receipt.bytes
    );
    assert_eq!(receipt.outcome, Outcome::Eof);
    assert!(memory.0 < 4 * 1024 * 1024); // Observed fixture assertion, not a hard reqwest/parser cap.
    assert_eq!(pool.active(), 0);
}
#[test]
fn http_large_body_and_parser_preallocation_are_measured_separately() {
    for large_header in [false, true] {
        let (addr, t) = server(move |mut stream| {
            if large_header {
                let header = format!(
                    "HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nContent-Type: audio/mpeg\r\nContent-Length: 0\r\nX-Large: {}\r\n\r\n",
                    "a".repeat(262144)
                );
                let _ = stream.write_all(header.as_bytes());
            } else {
                write!(stream,"HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\nContent-Type: audio/mpeg\r\nContent-Length: 4194304\r\n\r\n").unwrap();
                for _ in 0..64 {
                    stream.write_all(&[7; 65536]).unwrap();
                }
            }
        });
        let (mut owner, _reader, _guard, mut c, mut host) = setup();
        let token = enter(&mut owner, &mut c, &mut host);
        let (
            p,
            DecoderPorts {
                mut input,
                output: _output,
            },
        ) = owner.worker(token).unwrap().split();
        let pool = http::Pool::owned_loopback(&[addr]).unwrap();
        let job = pool
            .prepare(&format!("http://{addr}/audio"), ORIGIN, p)
            .unwrap();
        let consume = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            let mut total = 0;
            let mut data = [0; 16384];
            loop {
                match input.read(&mut data) {
                    ReadState::Data(n) => {
                        assert!(data[..n].iter().all(|&b| b == 7));
                        total += n;
                    }
                    ReadState::Starved => input.wait(),
                    ReadState::End(e) => return (total, e),
                }
            }
        });
        let (receipt, memory) = std::thread::spawn(move || {
            let mut receipt = None;
            let memory = crate::audio::oneshot::audit_requested_bytes(|| receipt = Some(job.run()));
            (receipt.unwrap(), memory)
        })
        .join()
        .unwrap();
        let (total, end) = consume.join().unwrap();
        t.join().unwrap();
        println!(
            "HTTP large_header={large_header} peak={} net_retained={} cumulative_requested={} max_chunk={} copied={} receipt={:?}",
            memory.0, memory.1, memory.2, receipt.max_chunk, total, receipt.outcome
        );
        if large_header {
            assert_eq!(receipt.outcome, Outcome::Limit(Reason::Headers));
            assert_eq!(total, 0);
            assert_eq!(end, InputEnd::Cancelled);
        } else {
            assert_eq!(receipt.outcome, Outcome::Eof);
            assert_eq!(total, 4194304);
            assert_eq!(end, InputEnd::Eof);
        }
        assert_eq!(pool.active(), 0);
    }
}
#[test]
fn http_job_pool_and_input_scope_are_bounded_without_network() {
    let addr = "127.0.0.1:12345".parse().unwrap();
    let pool = http::Pool::owned_loopback(&[addr]).unwrap();
    let mut owners = Vec::new();
    let mut jobs = Vec::new();
    for i in 0..5 {
        let (mut owner, reader, guard, mut c, mut host) = setup();
        let token = enter(&mut owner, &mut c, &mut host);
        let (p, ports) = owner.worker(token).unwrap().split();
        let result = pool.prepare("http://127.0.0.1:12345/audio", ORIGIN, p);
        if i < 4 {
            jobs.push(result.ok().unwrap());
        } else {
            assert!(matches!(result, Err(Outcome::Limit(Reason::Jobs))));
        }
        owners.push((owner, reader, guard, c, host, ports));
    }
    assert_eq!(pool.active(), 4);
    drop(jobs);
    assert_eq!(pool.active(), 0);
    for (url, origin, expected) in [
        (
            "http://127.0.0.1:12345/audio",
            "http://127.0.0.1:12345",
            Outcome::Unsupported(Reason::Credentials),
        ),
        (
            "https://example.invalid/audio",
            ORIGIN,
            Outcome::Unsupported(Reason::Scope),
        ),
        (
            "http://user:pass@127.0.0.1:12345/audio",
            ORIGIN,
            Outcome::Unsupported(Reason::Url),
        ),
        (
            "http://127.0.0.1:12345/audio#fragment",
            ORIGIN,
            Outcome::Unsupported(Reason::Url),
        ),
    ] {
        let (mut owner, _reader, _guard, mut c, mut host) = setup();
        let token = enter(&mut owner, &mut c, &mut host);
        let (p, _ports) = owner.worker(token).unwrap().split();
        assert!(matches!(pool.prepare(url,origin,p),Err(e) if e==expected));
    }
    assert_eq!(pool.active(), 0);
}
