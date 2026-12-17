use flate2::read::GzDecoder;
use serde::Deserialize;
use serde_json::Value;
use sop_world::sign_placement::{
    self, Catalogue, Environment, Error, Limits, Post, ProviderError, Style,
};
use std::io::Read;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! {static LIVE:Cell<usize>=const{Cell::new(0)};static PEAK:Cell<usize>=const{Cell::new(0)};static TRACK:Cell<bool>=const{Cell::new(false)};}
struct Allocator;
fn allocation(n: usize, add: bool) {
    let _ = TRACK.try_with(|t| {
        if t.get() {
            LIVE.with(|l| {
                let next = if add { l.get() + n } else { l.get() - n };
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
            allocation(l.size(), true);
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
            allocation(n, true);
        }
        q
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
#[derive(Deserialize)]
struct Call {
    kind: String,
    x: Value,
    y: Value,
    value: Value,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    names: Vec<String>,
    cols: usize,
    points_bits: Vec<u32>,
    queries: Vec<Call>,
    posts: Value,
    #[serde(rename = "box")]
    box_: Option<[f64; 4]>,
    native_admissible: Option<bool>,
}
#[derive(Deserialize)]
struct Asset {
    area: String,
    names: Vec<String>,
    cols: usize,
    points_bits: Vec<u32>,
}
#[derive(Deserialize)]
struct Boundary {
    area: String,
    #[serde(rename = "box")]
    box_: [f64; 4],
    points_bits: Vec<u32>,
}
#[derive(Deserialize)]
struct StyleCase {
    name: String,
    style: Option<Style>,
}
#[derive(Deserialize)]
struct Request {
    name: String,
    index: i32,
    names: Vec<String>,
}
#[derive(Deserialize)]
struct CatalogueCase {
    name: String,
    names: Vec<String>,
    cols: usize,
    results: Vec<Request>,
}
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
    styles: Vec<StyleCase>,
    catalogues: Vec<CatalogueCase>,
    assets: Vec<Asset>,
    boundaries: Vec<Boundary>,
}
fn points(bits: &[u32]) -> Vec<[f32; 4]> {
    assert_eq!(bits.len() % 4, 0);
    bits.as_chunks::<4>()
        .0
        .iter()
        .map(|r| std::array::from_fn(|i| f32::from_bits(r[i])))
        .collect()
}
fn fixture() -> Fixture {
    let mut bytes = Vec::new();
    GzDecoder::new(&include_bytes!("../../../tests/fixtures/sign-placement.json.gz")[..])
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= 64 * 1024 * 1024);
    serde_json::from_slice(&bytes).unwrap()
}
fn number(v: &Value) -> f64 {
    match v.as_str() {
        Some("nan") => f64::NAN,
        Some("inf") => f64::INFINITY,
        Some("-inf") => f64::NEG_INFINITY,
        Some("-0") => -0.,
        _ => v.as_f64().unwrap(),
    }
}
fn same(a: f64, b: f64) -> bool {
    a.is_nan() && b.is_nan() || a.to_bits() == b.to_bits()
}
struct Recorded<'a> {
    queries: &'a [Call],
    at: usize,
    error: String,
    fail: Option<usize>,
}
impl Recorded<'_> {
    fn call(&mut self, kind: &str, x: f64, y: f64) -> Result<&Value, ProviderError> {
        self.at += 1;
        if self.fail == Some(self.at) {
            return Err(ProviderError::Unready);
        }
        let Some(q) = self.queries.get(self.at - 1) else {
            self.error = format!("extra {kind} at {x:?},{y:?}");
            return Err(ProviderError::Invalid);
        };
        if q.kind != kind || !same(x, number(&q.x)) || !same(y, number(&q.y)) {
            self.error = format!(
                "query{} {kind}({x:?},{y:?}) expected {}({:?},{:?})",
                self.at,
                q.kind,
                number(&q.x),
                number(&q.y)
            );
            return Err(ProviderError::Invalid);
        }
        Ok(&q.value)
    }
}
impl Environment for Recorded<'_> {
    fn on_road(&mut self, x: f64, y: f64) -> Result<bool, ProviderError> {
        Ok(self.call("road", x, y)?.as_bool().unwrap())
    }
    fn inside(&mut self, x: f64, y: f64) -> Result<bool, ProviderError> {
        Ok(self.call("inside", x, y)?.as_bool().unwrap())
    }
    fn height(&mut self, x: f64, y: f64) -> Result<f64, ProviderError> {
        Ok(number(self.call("height", x, y)?))
    }
}
fn compare(posts: &[Post], expected: &Value) -> bool {
    let expected = expected.as_array().unwrap();
    if posts.len() != expected.len() {
        return false;
    }
    posts.iter().zip(expected).all(|(p, q)| {
        same(p.x, number(&q["x"]))
            && same(p.y, number(&q["y"]))
            && same(p.z, number(&q["z"]))
            && same(p.angle, number(&q["angle"]))
            && p.wall == q["wall"].as_bool().unwrap()
            && p.signs == serde_json::from_value::<Vec<u32>>(q["signs"].clone()).unwrap()
            && p.from.len() == q["from"].as_array().unwrap().len()
            && p.from
                .iter()
                .zip(q["from"].as_array().unwrap())
                .all(|(&a, b)| same(a, number(b)))
    })
}
#[test]
fn actual_source_styles_catalogue_changes_and_ordered_post_calls_match() {
    let f = fixture();
    for c in f.styles {
        assert_eq!(sign_placement::style(&c.name), c.style, "{}", c.name)
    }
    for c in f.catalogues {
        let mut table = Catalogue::new(c.names, c.cols, Limits::default()).unwrap();
        for q in c.results {
            assert_eq!(
                table.index(&q.name).unwrap().map_or(-1, |n| n as i32),
                q.index,
                "{}",
                c.name
            );
            assert_eq!(table.names(), q.names, "{}", c.name);
        }
    }
    let (mut failures, mut posts, mut queries) = (Vec::new(), 0, 0);
    let mut max_work = (String::new(), 0);
    for c in f.cases {
        let table = Catalogue::new(c.names, c.cols, Limits::default()).unwrap();
        let points: Vec<[f32; 4]> = c
            .points_bits
            .as_chunks::<4>()
            .0
            .iter()
            .map(|r| std::array::from_fn(|i| f32::from_bits(r[i])))
            .collect();
        let mut e = Recorded {
            queries: &c.queries,
            at: 0,
            error: String::new(),
            fail: None,
        };
        let result = sign_placement::prepare_posts(&table, &points, &mut e, Limits::default());
        match result {
            Err(error) => failures.push(format!("{}: {error:?} {}", c.name, e.error)),
            Ok(p) => {
                if !compare(&p.posts, &c.posts) || e.at != c.queries.len() {
                    failures.push(format!(
                        "{}: posts/order mismatch or {} !={} queries",
                        c.name,
                        e.at,
                        c.queries.len()
                    ));
                }
                if c.native_admissible == Some(false) {
                    assert_eq!(p.validate_native_data(), Err(Error::Invalid));
                } else {
                    p.validate_native_data().unwrap();
                }
                posts += p.posts.len();
                queries += e.at;
                if p.work > max_work.1 {
                    max_work = (c.name, p.work);
                }
            }
        }
    }
    for s in &failures {
        eprintln!("{s}");
    }
    eprintln!(
        "Sign posts: {posts} posts, {queries} ordered calls, maximum work {max_work:?}, {} failures",
        failures.len()
    );
    assert!(failures.is_empty());
}
#[test]
fn provider_refusal_caps_and_invalid_admission_never_continue_queries() {
    let f = fixture();
    let c = f
        .cases
        .iter()
        .find(|c| c.name == "post-rank-plates-duplicates")
        .unwrap();
    let table = Catalogue::new(c.names.clone(), c.cols, Limits::default()).unwrap();
    let points: Vec<[f32; 4]> = c
        .points_bits
        .as_chunks::<4>()
        .0
        .iter()
        .map(|r| std::array::from_fn(|i| f32::from_bits(r[i])))
        .collect();
    for at in [1, 2, c.queries.len()] {
        let mut e = Recorded {
            queries: &c.queries,
            at: 0,
            error: String::new(),
            fail: Some(at),
        };
        assert!(matches!(
            sign_placement::prepare_posts(&table, &points, &mut e, Limits::default()),
            Err(Error::Provider(ProviderError::Unready))
        ));
        assert_eq!(e.at, at);
    }
    for limits in [
        Limits {
            points: 1,
            ..Default::default()
        },
        Limits {
            posts: 0,
            ..Default::default()
        },
        Limits {
            slots: 1,
            ..Default::default()
        },
        Limits {
            text: 1,
            ..Default::default()
        },
        Limits {
            bytes: 1,
            ..Default::default()
        },
        Limits {
            work: 1,
            ..Default::default()
        },
        Limits {
            queries: 1,
            ..Default::default()
        },
    ] {
        let mut e = Recorded {
            queries: &c.queries,
            at: 0,
            error: String::new(),
            fail: None,
        };
        assert!(matches!(
            sign_placement::prepare_posts(&table, &points, &mut e, limits),
            Err(Error::Limit)
        ));
        assert!(e.error.is_empty());
    }
    let mut e = Recorded {
        queries: &[],
        at: 0,
        error: String::new(),
        fail: None,
    };
    assert!(matches!(
        sign_placement::prepare_posts(&table, &[[0., f32::NAN, 0., 0.]], &mut e, Limits::default()),
        Err(Error::Invalid)
    ));
    assert_eq!(e.at, 0);
    let before = table.names().to_vec();
    let mut tiny = Catalogue::new(
        before,
        table.cols(),
        Limits {
            names: table.names().len(),
            ..Default::default()
        },
    )
    .unwrap();
    let before = tiny.names().to_vec();
    assert_eq!(tiny.index("speed 37"), Err(Error::Limit));
    assert_eq!(tiny.names(), before);
}
#[test]
fn full_global_float32_receipts_and_combined_tile_jobs_preserve_ownership() {
    let f = fixture();
    for a in &f.assets {
        assert_eq!(
            a.points_bits.len() / 4,
            match a.area.as_str() {
                "ujezd" => 2523,
                "centrum" => 9790,
                "praha" => 69812,
                _ => panic!(),
            }
        );
        let raw = points(&a.points_bits);
        let table = Catalogue::new(a.names.clone(), a.cols, Limits::default()).unwrap();
        let boundary = f.boundaries.iter().find(|b| b.area == a.area).unwrap();
        let selected =
            sign_placement::select_points(&raw, boundary.box_, Limits::default()).unwrap();
        assert_eq!(
            selected
                .iter()
                .flat_map(|p| p.map(f32::to_bits))
                .collect::<Vec<_>>(),
            boundary.points_bits
        );
        for c in f
            .cases
            .iter()
            .filter(|c| c.name.starts_with(&format!("real-decoded:{}:", a.area)))
        {
            let mut e = Recorded {
                queries: &c.queries,
                at: 0,
                error: String::new(),
                fail: None,
            };
            let prepared = sign_placement::prepare_tile_posts(
                &table,
                &raw,
                c.box_.unwrap(),
                &mut e,
                Limits::default(),
            )
            .unwrap();
            assert!(compare(&prepared.posts, &c.posts), "{}", c.name);
            assert_eq!(e.at, c.queries.len());
            let mut e = Recorded {
                queries: &c.queries,
                at: 0,
                error: String::new(),
                fail: None,
            };
            assert!(matches!(
                sign_placement::prepare_tile_posts(
                    &table,
                    &raw,
                    c.box_.unwrap(),
                    &mut e,
                    Limits {
                        work: prepared.work - 1,
                        ..Default::default()
                    }
                ),
                Err(Error::Limit)
            ));
            assert!(e.error.is_empty());
            if a.area == "praha" {
                let mut e = Recorded {
                    queries: &c.queries,
                    at: 0,
                    error: String::new(),
                    fail: None,
                };
                assert!(matches!(
                    sign_placement::prepare_tile_posts(
                        &table,
                        &raw,
                        c.box_.unwrap(),
                        &mut e,
                        Limits {
                            bytes: 1024 * 1024,
                            ..Default::default()
                        }
                    ),
                    Err(Error::Limit)
                ));
                assert_eq!(e.at, 0);
                let local = points(&c.points_bits);
                let mut e = Recorded {
                    queries: &c.queries,
                    at: 0,
                    error: String::new(),
                    fail: None,
                };
                assert!(
                    sign_placement::prepare_posts(
                        &table,
                        &local,
                        &mut e,
                        Limits {
                            bytes: 1024 * 1024,
                            ..Default::default()
                        }
                    )
                    .is_ok()
                );
            }
        }
    }
    let too_many = vec![[0.; 4]; 262145];
    assert!(matches!(
        sign_placement::select_points(&too_many, [-1., -1., 1., 1.], Limits::default()),
        Err(Error::Limit)
    ));
    let too_local = vec![[0.; 4]; 65537];
    assert!(matches!(
        sign_placement::select_points(&too_local, [-1., -1., 1., 1.], Limits::default()),
        Err(Error::Limit)
    ));
}
#[test]
fn catalogue_and_post_staging_release_temporary_allocations_on_failure() {
    let f = fixture();
    let mut peak = 0;
    for name in [
        "post-rank-plates-duplicates",
        "real-decoded:praha:60_70",
        "height:huge",
    ] {
        let c = f.cases.iter().find(|c| c.name == name).unwrap();
        let table = Catalogue::new(c.names.clone(), c.cols, Limits::default()).unwrap();
        let raw = points(&c.points_bits);
        let mut e = Recorded {
            queries: &c.queries,
            at: 0,
            error: String::new(),
            fail: None,
        };
        LIVE.with(|v| v.set(0));
        PEAK.with(|v| v.set(0));
        TRACK.with(|v| v.set(true));
        let prepared = sign_placement::prepare_posts(&table, &raw, &mut e, Limits::default());
        TRACK.with(|v| v.set(false));
        let prepared = prepared.unwrap();
        peak = peak.max(PEAK.with(Cell::get));
        assert_eq!(
            LIVE.with(Cell::get) + std::mem::size_of_val(&prepared),
            prepared.retained_bytes()
        );
        let late = prepared.work - 1;
        TRACK.with(|v| v.set(true));
        drop(prepared);
        TRACK.with(|v| v.set(false));
        assert_eq!(LIVE.with(Cell::get), 0);
        for fail in [None, Some(c.queries.len() / 2)] {
            let mut e = Recorded {
                queries: &c.queries,
                at: 0,
                error: String::new(),
                fail,
            };
            LIVE.with(|v| v.set(0));
            TRACK.with(|v| v.set(true));
            let prepared = sign_placement::prepare_posts(
                &table,
                &raw,
                &mut e,
                Limits {
                    work: if fail.is_none() {
                        late
                    } else {
                        Limits::default().work
                    },
                    ..Default::default()
                },
            );
            TRACK.with(|v| v.set(false));
            assert!(matches!(
                prepared,
                Err(Error::Limit | Error::Provider(ProviderError::Unready))
            ));
            assert_eq!(LIVE.with(Cell::get), 0);
        }
    }
    let names = vec!["stop".to_owned()];
    let baseline = names.capacity() * std::mem::size_of::<String>()
        + names.iter().map(String::capacity).sum::<usize>();
    LIVE.with(|v| v.set(baseline));
    TRACK.with(|v| v.set(true));
    let table = Catalogue::new(names, 4, Limits::default());
    TRACK.with(|v| v.set(false));
    let mut table = table.unwrap();
    for name in ["no entry", "except access", "parking plate RES P1"] {
        TRACK.with(|v| v.set(true));
        let index = table.index(name);
        TRACK.with(|v| v.set(false));
        assert!(index.unwrap().is_some());
        assert_eq!(
            LIVE.with(Cell::get) + std::mem::size_of_val(&table),
            table.retained_bytes()
        );
    }
    TRACK.with(|v| v.set(true));
    drop(table);
    TRACK.with(|v| v.set(false));
    assert_eq!(LIVE.with(Cell::get), 0);
    assert!(peak <= Limits::default().bytes);
    eprintln!("Traffic sign staging maximum tracked new-owned peak {peak} bytes");
}

#[test]
fn island_boards_stand_alone_without_kerb_or_wall_search() {
    struct Island;
    impl Environment for Island {
        fn on_road(&mut self, _: f64, _: f64) -> Result<bool, ProviderError> {
            panic!("island noses are surveyed")
        }
        fn inside(&mut self, _: f64, _: f64) -> Result<bool, ProviderError> {
            panic!("island boards cannot mount on walls")
        }
        fn height(&mut self, _: f64, _: f64) -> Result<f64, ProviderError> {
            Ok(2.)
        }
    }
    let table = Catalogue::new(vec!["keep right board".into()], 10, Limits::default()).unwrap();
    let posts = sign_placement::prepare_posts(
        &table,
        &[[0., 1., 2., 3.], [0., 1., 2., 3.]],
        &mut Island,
        Limits::default(),
    )
    .unwrap();
    assert_eq!(posts.posts.len(), 2);
    posts.validate_native_data().unwrap();
}
