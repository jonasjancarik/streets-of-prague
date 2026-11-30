use flate2::read::GzDecoder;
use serde::Deserialize;
use serde_json::{Value, json};
use sop_world::sign_placement::raw::*;
use std::io::Read;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static LIVE:Cell<usize>=const{Cell::new(0)};static PEAK:Cell<usize>=const{Cell::new(0)};static TRACK:Cell<bool>=const{Cell::new(false)};static UNDERFLOW:Cell<bool>=const{Cell::new(false)};}
struct Allocator;
fn allocation(n: usize, add: bool) {
    let _ = TRACK.try_with(|t| {
        if t.get() {
            LIVE.with(|l| {
                let next = if add {
                    l.get() + n
                } else {
                    l.get().checked_sub(n).unwrap_or_else(|| {
                        UNDERFLOW.with(|v| v.set(true));
                        0
                    })
                };
                l.set(next);
                PEAK.with(|p| p.set(p.get().max(next)));
            })
        }
    });
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            allocation(l.size(), true)
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        allocation(l.size(), false);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            allocation(l.size(), false);
            allocation(n, true)
        }
        q
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
fn measured(f: impl FnOnce()) -> usize {
    struct Stop;
    impl Drop for Stop {
        fn drop(&mut self) {
            TRACK.with(|v| v.set(false));
        }
    }
    LIVE.with(|v| v.set(0));
    PEAK.with(|v| v.set(0));
    UNDERFLOW.with(|v| v.set(false));
    TRACK.with(|v| v.set(true));
    let stop = Stop;
    f();
    drop(stop);
    assert!(
        !UNDERFLOW.with(Cell::get),
        "allocation measurement crossed ownership scope"
    );
    assert_eq!(LIVE.with(Cell::get), 0, "retained allocations after drop");
    PEAK.with(Cell::get)
}
#[derive(Deserialize)]
struct Case {
    name: String,
    bytes: String,
    expected: Value,
}
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}
fn fixture() -> Fixture {
    let mut raw = Vec::new();
    GzDecoder::new(&include_bytes!("../../../tests/fixtures/sign-reader.json.gz")[..])
        .take(64 * 1024 * 1024)
        .read_to_end(&mut raw)
        .unwrap();
    serde_json::from_slice(&raw).unwrap()
}
fn bytes(s: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut word = 0u32;
    let mut bits = 0;
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => panic!("base64"),
        };
        word = (word << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((word >> bits) as u8);
        }
    }
    out
}
fn num(n: f64) -> Value {
    if n.is_nan() {
        json!("nan")
    } else if n == f64::INFINITY {
        json!("inf")
    } else if n == f64::NEG_INFINITY {
        json!("-inf")
    } else if n == 0.0 && n.is_sign_negative() {
        json!("-0")
    } else {
        json!(n)
    }
}
fn colour(c: &Colour) -> Value {
    json!({"depth":c.array_depth,"name":c.name})
}
fn output(a: &DecodedSource) -> Value {
    json!({"names":a.names(),"cols":a.cols(),"point_bits":a.points().iter().flatten().map(|n|n.to_bits()).collect::<Vec<_>>(),"turns":a.turns().iter().map(|t|json!({"key":t.key,"rows":t.rows.iter().map(|r|json!({"angle":num(r.angle),"text":r.text})).collect::<Vec<_>>()})).collect::<Vec<_>>(),"directions":a.directions().iter().map(|d|json!({"x":num(d.x),"y":num(d.y),"angle":num(d.angle),"kind":d.kind,"branches":d.branches.iter().map(|p|json!({"turn":num(p.turn),"places":p.places,"refs":p.refs,"symbol":p.symbol,"colour":colour(&p.colour)})).collect::<Vec<_>>(),"gantry":d.gantry.as_ref().map(|g|json!({"lanes":num(g.lanes),"half":num(g.half),"panels":g.panels.iter().map(|p|json!({"first":num(p.first),"last":num(p.last),"places":p.places,"refs":p.refs,"symbol":p.symbol,"colour":colour(&p.colour),"turns":p.turns})).collect::<Vec<_>>()}))})).collect::<Vec<_>>()})
}
fn compare(a: &Value, b: &Value, path: &str) {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => assert_eq!(a.as_f64(), b.as_f64(), "{path}"),
        (Value::Array(a), Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "{path} length");
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                compare(a, b, &format!("{path}[{i}]"))
            }
        }
        (Value::Object(a), Value::Object(b)) => {
            assert_eq!(a.len(), b.len(), "{path} fields");
            for (k, a) in a {
                compare(a, &b[k], &format!("{path}.{k}"))
            }
        }
        _ => assert_eq!(a, b, "{path}"),
    }
}
fn text_projection(a: &str, b: &[u16]) {
    assert!(a.encode_utf16().eq(b.iter().copied()));
}
fn labels_projection(a: &[String], b: &[Text]) {
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(b) {
        text_projection(a, b)
    }
}
fn native_projection(a: &Asset, b: &DecodedSource) {
    assert_eq!(a.catalogue().cols(), b.cols());
    labels_projection(a.catalogue().names(), b.names());
    assert_eq!(a.points().len(), b.points().len());
    for (a, b) in a.points().iter().flatten().zip(b.points().iter().flatten()) {
        assert_eq!(a.to_bits(), b.to_bits())
    }
    assert_eq!(a.turns().len(), b.turns().len());
    for (a, b) in a.turns().iter().zip(b.turns()) {
        text_projection(&a.key, &b.key);
        assert_eq!(a.rows.len(), b.rows.len());
        for ((angle, text), b) in a.rows.iter().zip(&b.rows) {
            assert_eq!(angle.to_bits(), b.angle.to_bits());
            text_projection(text, &b.text);
        }
    }
    assert_eq!(a.directions().len(), b.directions().len());
    for (a, b) in a.directions().iter().zip(b.directions()) {
        for (a, b) in [a.x, a.y, a.angle].into_iter().zip([b.x, b.y, b.angle]) {
            assert_eq!(a.to_bits(), b.to_bits())
        }
        assert_eq!(a.kind, b.kind);
        assert_eq!(a.branches.len(), b.branches.len());
        for (a, b) in a.branches.iter().zip(&b.branches) {
            assert_eq!(a.turn.to_bits(), b.turn.to_bits());
            labels_projection(&a.places, &b.places);
            labels_projection(&a.refs, &b.refs);
            text_projection(&a.symbol, &b.symbol);
            assert_eq!(a.colour, b.colour.name);
            assert_eq!(b.colour.array_depth, 0);
        }
        assert_eq!(a.gantry.is_some(), b.gantry.is_some());
        if let (Some(a), Some(b)) = (&a.gantry, &b.gantry) {
            assert_eq!(a.lanes.to_bits(), b.lanes.to_bits());
            assert_eq!(a.half.to_bits(), b.half.to_bits());
            assert_eq!(a.panels.len(), b.panels.len());
            for (a, b) in a.panels.iter().zip(&b.panels) {
                assert_eq!(a.first.to_bits(), b.first.to_bits());
                assert_eq!(a.last.to_bits(), b.last.to_bits());
                labels_projection(&a.places, &b.places);
                labels_projection(&a.refs, &b.refs);
                labels_projection(&a.turns, &b.turns);
                text_projection(&a.symbol, &b.symbol);
                assert_eq!(a.colour, b.colour.name);
                assert_eq!(b.colour.array_depth, 0);
            }
        }
    }
}
#[test]
fn actual_source_reader() {
    for c in fixture().cases {
        let raw = bytes(&c.bytes);
        let got = decode_source(&raw, ReaderLimits::default())
            .unwrap_or_else(|e| panic!("{}: {e:?}", c.name));
        if let Some(got) = got {
            assert!(!c.expected.is_null(), "{} accepted", c.name);
            compare(&output(&got), &c.expected, &c.name);
            if c.name.starts_with("asset:") {
                let asset = admit_native(&got, AdmissionLimits::default())
                    .unwrap_or_else(|e| panic!("{} native {e:?}", c.name));
                assert_eq!(asset.points().len(), got.points().len());
                assert_eq!(asset.catalogue().names().len(), got.names().len());
                native_projection(&asset, &got);
                println!(
                    "{} rows={} peak={} work={}",
                    c.name,
                    got.points().len(),
                    got.peak_bytes(),
                    got.work()
                );
            }
        } else {
            assert!(c.expected.is_null(), "{} refused", c.name)
        }
    }
}
#[test]
fn admission_is_atomic_and_retains_unsupported_raw() {
    let f = fixture();
    for name in [
        "surrogates-overflow",
        "array-property:length",
        "nested-colours",
    ] {
        let c = f.cases.iter().find(|c| c.name == name).unwrap();
        let input = bytes(&c.bytes);
        let raw = decode_source(&input, ReaderLimits::default())
            .unwrap()
            .unwrap();
        let before = output(&raw);
        let peak = measured(|| {
            assert!(matches!(
                admit_native(&raw, AdmissionLimits::default()),
                Err(AdmissionError::Unsupported)
            ));
        });
        assert!(peak < 128 * 1024 * 1024);
        compare(&output(&raw), &before, name);
    }
}
#[test]
fn supported_fractional_gantry_is_projected_without_coercion() {
    let c = fixture()
        .cases
        .into_iter()
        .find(|c| c.name == "fractional-source-gantry")
        .unwrap();
    let input = bytes(&c.bytes);
    let raw = decode_source(&input, ReaderLimits::default())
        .unwrap()
        .unwrap();
    let native = admit_native(&raw, AdmissionLimits::default()).unwrap();
    native_projection(&native, &raw);
    let g = native.directions()[0].gantry.as_ref().unwrap();
    assert_eq!(g.lanes, 2.5);
    assert_eq!(g.panels[0].first, 0.5);
    assert_eq!(g.panels[0].last, 1.5);
}
#[test]
fn hard_limits_and_exact_resource_frontiers() {
    let input=br#"{"signs":["stop"],"points":[[1,2,0,90]],"turns":[["n",0,"left"]],"directions":[[1,2,0,"plates",[[0,"A"]]]]}"#;
    let ready = decode_source(input, ReaderLimits::default())
        .unwrap()
        .unwrap();
    let cases = [
        ReaderLimits {
            raw_bytes: input.len() - 1,
            ..ReaderLimits::default()
        },
        ReaderLimits {
            depth: 1,
            ..ReaderLimits::default()
        },
        ReaderLimits {
            nodes: 1,
            ..ReaderLimits::default()
        },
        ReaderLimits {
            names: 0,
            ..ReaderLimits::default()
        },
        ReaderLimits {
            points: 0,
            ..ReaderLimits::default()
        },
        ReaderLimits {
            turn_rows: 0,
            ..ReaderLimits::default()
        },
        ReaderLimits {
            directions: 0,
            ..ReaderLimits::default()
        },
        ReaderLimits {
            branches: 0,
            ..ReaderLimits::default()
        },
        ReaderLimits {
            text_units: 0,
            ..ReaderLimits::default()
        },
        ReaderLimits {
            bytes: ready.peak_bytes() - 1,
            ..ReaderLimits::default()
        },
        ReaderLimits {
            work: ready.work() - 1,
            ..ReaderLimits::default()
        },
        ReaderLimits {
            depth: 65,
            ..ReaderLimits::default()
        },
    ];
    for limits in cases {
        measured(|| {
            assert!(matches!(
                decode_source(input, limits),
                Err(DecodeError::Limit)
            ));
        });
    }
    assert!(
        decode_source(
            input,
            ReaderLimits {
                bytes: ready.peak_bytes(),
                work: ready.work(),
                ..ReaderLimits::default()
            }
        )
        .unwrap()
        .is_some()
    );
    let native = admit_native(&ready, AdmissionLimits::default()).unwrap();
    let native_work = native.work();
    drop(native);
    for work in [0, 1, native_work - 1] {
        let peak = measured(|| {
            assert!(matches!(
                admit_native(
                    &ready,
                    AdmissionLimits {
                        work,
                        ..AdmissionLimits::default()
                    }
                ),
                Err(AdmissionError::Resource(_))
            ));
        });
        assert!(peak < 128 * 1024 * 1024);
    }
    let deeply_nested = format!("{}0{}", "[".repeat(65), "]".repeat(65));
    assert!(matches!(
        decode_source(deeply_nested.as_bytes(), ReaderLimits::default()),
        Err(DecodeError::Limit)
    ));
}
#[test]
fn complete_asset_and_refusal_allocation_cleanup() {
    let f = fixture();
    for c in &f.cases {
        let input = bytes(&c.bytes);
        let mut charged = 128 * 1024 * 1024;
        let actual = measured(|| {
            let out = decode_source(&input, ReaderLimits::default()).unwrap();
            if let Some(ref out) = out {
                charged = out.peak_bytes();
            }
            drop(out);
        });
        assert!(
            actual <= charged,
            "{} actual{actual} charge{charged}",
            c.name
        );
        if c.name.starts_with("asset:") {
            let raw = decode_source(&input, ReaderLimits::default())
                .unwrap()
                .unwrap();
            let native = measured(|| {
                let out = admit_native(&raw, AdmissionLimits::default()).unwrap();
                drop(out);
            });
            assert!(native + raw.peak_bytes() <= 128 * 1024 * 1024);
            println!(
                "{} allocation actual={actual} charged={charged} native additional={native}",
                c.name
            );
        }
    }
}
