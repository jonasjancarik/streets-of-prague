use serde::Deserialize;
use sop_world::{
    furniture_placement::{
        self, Error, Geo, Height, Input, Limits, Line, Output, Passage, Source, Walk, Zones,
    },
    tree_land::Building,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    collections::BTreeMap,
    io::Read,
};
thread_local! {static TRACK:Cell<bool>=const{Cell::new(false)};static LIVE:Cell<usize>=const{Cell::new(0)};static PEAK:Cell<usize>=const{Cell::new(0)};}
struct Allocator;
fn increase(n: usize) {
    if TRACK.try_with(Cell::get).unwrap_or(false) {
        let _ = LIVE.try_with(|v| {
            v.set(v.get() + n);
            let _ = PEAK.try_with(|p| p.set(p.get().max(v.get())));
        });
    }
}
fn decrease(n: usize) {
    if TRACK.try_with(Cell::get).unwrap_or(false) {
        let _ = LIVE.try_with(|v| v.set(v.get() - n));
    }
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            increase(l.size());
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() {
            increase(l.size());
        }
        p
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let next = unsafe { System.realloc(p, l, n) };
        if !next.is_null() {
            decrease(l.size());
            increase(n);
        }
        next
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        decrease(l.size());
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
type Polygon = sop_world::bounded::Polygon;
#[derive(Deserialize)]
#[serde(untagged)]
enum Number {
    Value(f64),
    Special(String),
}
impl Number {
    fn value(&self) -> f64 {
        match self {
            Self::Value(v) => *v,
            Self::Special(s) => match s.as_str() {
                "-0" => -0.,
                "nan" => f64::NAN,
                "inf" => f64::INFINITY,
                "-inf" => f64::NEG_INFINITY,
                _ => panic!("source number"),
            },
        }
    }
}
#[derive(Deserialize)]
struct Golden {
    browser: String,
    cases: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    input: Data,
    zone_input: ZoneData,
    #[serde(rename = "box")]
    box_: [f64; 4],
    ground: bool,
    grids: Vec<Grid>,
    queries: Vec<Query>,
    spots: Vec<SourceSpot>,
    matrices: Vec<Vec<u32>>,
}
#[derive(Deserialize)]
struct Data {
    buildings: Vec<Building>,
    mapped: Vec<f32>,
    trees: Vec<Vec<f64>>,
    #[serde(rename = "furnitureEnabled")]
    enabled: bool,
}
#[derive(Deserialize)]
struct ZoneData {
    size: [f64; 2],
    origin: [f64; 2],
    areas: BTreeMap<String, Vec<Polygon>>,
    roads: Vec<(String, Vec<Polygon>)>,
    furniture_buildings: Vec<Building>,
    walls: Vec<Line>,
    fences: Vec<Line>,
    passages: Vec<Passage>,
    walk: Vec<Walk>,
    reserved: Vec<f32>,
    structures: Vec<Polygon>,
    tree_matrices: Vec<u32>,
}
#[derive(Deserialize)]
struct Grid {
    width: usize,
    height: usize,
    cells: Vec<u8>,
}
#[derive(Deserialize)]
struct Query {
    x: Number,
    y: Number,
    value: Number,
}
#[derive(Deserialize)]
struct SourceSpot {
    kind: u8,
    x: Number,
    y: Number,
    z: Number,
    angle: Number,
    slope: Option<[Number; 2]>,
}
struct Recorded<'a> {
    queries: &'a [Query],
    at: usize,
    error: String,
}
impl Height for Recorded<'_> {
    fn sample(&mut self, x: f64, y: f64) -> Result<f64, Error> {
        let Some(q) = self.queries.get(self.at) else {
            self.error = format!("extra query {} ({x},{y})", self.at);
            return Err(Error::Invalid);
        };
        if x.to_bits() != q.x.value().to_bits() || y.to_bits() != q.y.value().to_bits() {
            self.error = format!(
                "query{} expected ({},{}) got({x},{y})",
                self.at,
                q.x.value(),
                q.y.value()
            );
            return Err(Error::Invalid);
        }
        self.at += 1;
        Ok(q.value.value())
    }
}
fn load() -> Golden {
    const CAP: usize = 64 * 1024 * 1024;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(&include_bytes!("../../../tests/fixtures/furniture.json.gz")[..])
        .take(CAP as u64 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= CAP);
    serde_json::from_slice(&bytes).unwrap()
}
fn same(value: f64, expected: &Number) -> bool {
    let expected = expected.value();
    if expected.is_nan() {
        value.is_nan()
    } else {
        value.to_bits() == expected.to_bits()
    }
}
fn check(output: &Output, case: &Case, failures: &mut Vec<String>) {
    if output.spots.len() != case.spots.len() {
        failures.push(format!(
            "{} spots {} != {}",
            case.name,
            output.spots.len(),
            case.spots.len()
        ));
        return;
    }
    for (i, (spot, expected)) in output.spots.iter().zip(&case.spots).enumerate() {
        if spot.kind as u8 != expected.kind
            || !same(spot.x, &expected.x)
            || !same(spot.y, &expected.y)
            || !same(spot.z, &expected.z)
            || !same(spot.angle, &expected.angle)
            || match (&spot.slope, &expected.slope) {
                (None, None) => false,
                (Some(a), Some(b)) => !same(a[0], &b[0]) || !same(a[1], &b[1]),
                _ => true,
            }
        {
            failures.push(format!("{} spot{i}: {spot:?}", case.name));
        }
    }
    for (kind, (actual, expected)) in output.matrices.iter().zip(&case.matrices).enumerate() {
        let actual: Vec<_> = actual.iter().flatten().map(|v| v.to_bits()).collect();
        if actual != *expected {
            let count = actual.iter().zip(expected).filter(|(a, b)| a != b).count();
            let first = actual
                .iter()
                .zip(expected)
                .enumerate()
                .find(|(_, (a, b))| a != b);
            failures.push(format!(
                "{} matrices kind{kind} lengths{}/{} differences{count} first{first:?}",
                case.name,
                actual.len(),
                expected.len()
            ));
        }
    }
    let nonfinite = output
        .spots
        .iter()
        .any(|p| ![p.x, p.y, p.z, p.angle].into_iter().all(f64::is_finite))
        || output
            .matrices
            .iter()
            .flatten()
            .flatten()
            .any(|v| !v.is_finite());
    if nonfinite {
        assert!(matches!(
            output.validate_native_data(),
            Err(Error::NonfiniteOutput)
        ));
    } else {
        output.validate_native_data().unwrap();
    }
}
#[test]
fn actual_worker_inference_mapping_grates_and_all_matrix_buckets_match() {
    let fixture = load();
    assert_eq!(fixture.browser, "158.0.8127.89");
    assert_eq!(fixture.cases.len(), 34);
    let mut failures = Vec::new();
    let mut spots = 0;
    let mut queries = 0;
    let mut maximum = (String::new(), 0u64);
    let mut kinds = [false; 20];
    for case in fixture.cases {
        if !case.ground || !case.input.enabled {
            let output = furniture_placement::source_disabled(Limits::default()).unwrap();
            check(&output, &case, &mut failures);
            assert!(case.queries.is_empty());
            continue;
        }
        let d = &case.zone_input;
        let geo = Geo {
            size: d.size,
            origin: d.origin,
        };
        let zones = Zones::new(geo, &case.grids[0].cells, Limits::default()).unwrap();
        assert_eq!(
            zones.dimensions(),
            [case.grids[0].width, case.grids[0].height]
        );
        let reserved: Vec<[f32; 2]> = d.reserved.as_chunks::<2>().0.to_vec();
        let mapped: Vec<[f32; 4]> = case.input.mapped.as_chunks::<4>().0.to_vec();
        let matrices: Vec<[f32; 16]> = d
            .tree_matrices
            .as_chunks::<16>()
            .0
            .iter()
            .map(|m| m.map(f32::from_bits))
            .collect();
        let source = Source {
            geo,
            areas: &d.areas,
            roads: &d.roads,
            furniture_buildings: &d.furniture_buildings,
            walls: &d.walls,
            fences: &d.fences,
            passages: &d.passages,
            walk: &d.walk,
            reserved: &reserved,
            structures: &d.structures,
            tree_matrices: &matrices,
        };
        let input = Input {
            source: &source,
            zones: &zones,
            buildings: &case.input.buildings,
            mapped: &mapped,
            surveyed_trees: &case.input.trees,
            box_: case.box_,
        };
        let mut height = Recorded {
            queries: &case.queries,
            at: 0,
            error: String::new(),
        };
        match furniture_placement::prepare_enabled(input, &mut height, Limits::default()) {
            Err(e) => failures.push(format!("{}: {e:?} {}", case.name, height.error)),
            Ok(output) => {
                check(&output, &case, &mut failures);
                if height.at != case.queries.len() {
                    failures.push(format!(
                        "{} query count{} != {}",
                        case.name,
                        height.at,
                        case.queries.len()
                    ));
                }
                for p in &output.spots {
                    kinds[p.kind as usize] = true;
                }
                if output.work > maximum.1 {
                    maximum = (case.name.clone(), output.work);
                }
            }
        }
        spots += case.spots.len();
        queries += case.queries.len();
    }
    eprintln!(
        "Furniture: {spots} spots, {queries} queries, maximum work{maximum:?}, {} failures",
        failures.len()
    );
    for f in &failures {
        eprintln!("{f}");
    }
    assert_eq!(spots, 480);
    assert_eq!(queries, 6238);
    assert!(kinds.into_iter().all(|v| v));
    assert!(failures.is_empty());
}

fn with_case<T>(case: &Case, f: impl FnOnce(Input<'_>) -> T) -> T {
    let d = &case.zone_input;
    let geo = Geo {
        size: d.size,
        origin: d.origin,
    };
    let zones = Zones::new(geo, &case.grids[0].cells, Limits::default()).unwrap();
    let reserved: Vec<_> = d.reserved.as_chunks::<2>().0.to_vec();
    let mapped: Vec<_> = case.input.mapped.as_chunks::<4>().0.to_vec();
    let matrices: Vec<_> = d
        .tree_matrices
        .as_chunks::<16>()
        .0
        .iter()
        .map(|m| m.map(f32::from_bits))
        .collect();
    let source = Source {
        geo,
        areas: &d.areas,
        roads: &d.roads,
        furniture_buildings: &d.furniture_buildings,
        walls: &d.walls,
        fences: &d.fences,
        passages: &d.passages,
        walk: &d.walk,
        reserved: &reserved,
        structures: &d.structures,
        tree_matrices: &matrices,
    };
    f(Input {
        source: &source,
        zones: &zones,
        buildings: &case.input.buildings,
        mapped: &mapped,
        surveyed_trees: &case.input.trees,
        box_: case.box_,
    })
}
#[test]
fn complete_zone_producer_matches_source_bytes_and_drives_actual_placement() {
    let fixture = load();
    let mut cells = 0;
    let mut maximum = 0;
    for case in fixture.cases.iter().filter(|c| c.ground && c.input.enabled) {
        with_case(case, |input| {
            let p = furniture_placement::prepare_zones(input.source, Limits::default())
                .unwrap_or_else(|e| panic!("{}: {e:?}", case.name));
            assert_eq!(p.image.width, case.grids[0].width);
            assert_eq!(p.image.height, case.grids[0].height);
            assert_eq!(p.image.red, case.grids[0].cells, "{} raw zones", case.name);
            cells += p.image.red.len();
            maximum = maximum.max(p.work);
            let mut height = Recorded {
                queries: &case.queries,
                at: 0,
                error: String::new(),
            };
            let output = furniture_placement::prepare_complete_enabled(
                furniture_placement::CompleteInput {
                    source: input.source,
                    buildings: input.buildings,
                    mapped: input.mapped,
                    surveyed_trees: input.surveyed_trees,
                    box_: input.box_,
                },
                &mut height,
                Limits::default(),
            )
            .unwrap();
            let mut failures = Vec::new();
            check(&output, case, &mut failures);
            assert!(failures.is_empty(), "{failures:?}");
            assert_eq!(height.at, case.queries.len(), "{}", case.name);
        });
    }
    eprintln!("Complete furniture zone cells {cells}, max charged work {maximum}");
}
struct Provider {
    calls: usize,
    fail_at: Option<usize>,
}
impl Height for Provider {
    fn sample(&mut self, _x: f64, _y: f64) -> Result<f64, Error> {
        self.calls += 1;
        if self.fail_at == Some(self.calls) {
            Err(Error::Unready)
        } else {
            Ok(0.)
        }
    }
}
#[test]
fn complete_input_caps_pure_provider_refusal_and_exact_work_are_atomic() {
    let fixture = load();
    let case = fixture
        .cases
        .iter()
        .find(|c| c.name == "synthetic:park:flat")
        .unwrap();
    with_case(case, |input| {
        let mut provider = Provider {
            calls: 0,
            fail_at: None,
        };
        let good =
            furniture_placement::prepare_enabled(input, &mut provider, Limits::default()).unwrap();
        assert!(!good.spots.is_empty());
        let calls = provider.calls;
        for limits in [
            Limits {
                cells: 0,
                ..Default::default()
            },
            Limits {
                vertices: 0,
                ..Default::default()
            },
            Limits {
                contours: 0,
                ..Default::default()
            },
            Limits {
                polygons: 0,
                ..Default::default()
            },
            Limits {
                segments: 0,
                ..Default::default()
            },
            Limits {
                spots: 0,
                ..Default::default()
            },
            Limits {
                bytes: 1,
                ..Default::default()
            },
            Limits {
                work: 0,
                ..Default::default()
            },
            Limits {
                work: good.work - 1,
                ..Default::default()
            },
        ] {
            assert!(matches!(
                furniture_placement::prepare_enabled(
                    input,
                    &mut Provider {
                        calls: 0,
                        fail_at: None
                    },
                    limits
                ),
                Err(Error::Limit)
            ));
        }
        let again = furniture_placement::prepare_enabled(
            input,
            &mut Provider {
                calls: 0,
                fail_at: None,
            },
            Limits {
                work: good.work,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(again.spots.len(), good.spots.len());
        assert_eq!(again.matrices, good.matrices);
        for at in [1, 2, calls] {
            let mut provider = Provider {
                calls: 0,
                fail_at: Some(at),
            };
            assert!(matches!(
                furniture_placement::prepare_enabled(input, &mut provider, Limits::default()),
                Err(Error::Unready)
            ));
            assert_eq!(provider.calls, at);
        }
        let bad = [[0., f32::NAN, 0., 0.]];
        let mut provider = Provider {
            calls: 0,
            fail_at: None,
        };
        assert!(matches!(
            furniture_placement::prepare_enabled(
                Input {
                    mapped: &bad,
                    ..input
                },
                &mut provider,
                Limits::default()
            ),
            Err(Error::Invalid)
        ));
        assert_eq!(provider.calls, 0);
        assert!(matches!(
            Zones::new(input.source.geo, &[], Limits::default()),
            Err(Error::Invalid)
        ));
        // Reused metadata buffers retain capacity even after shrinking. Charge
        // the visible nested allocation, not just four live polygon vertices.
        let mut ring = Vec::with_capacity(20_000);
        ring.extend([[0., 0.], [128., 0.], [128., 128.], [0., 128.]]);
        let areas = BTreeMap::from([("park".into(), vec![vec![ring]])]);
        let source = Source {
            areas: &areas,
            ..*input.source
        };
        let mut provider = Provider {
            calls: 0,
            fail_at: None,
        };
        assert!(matches!(
            furniture_placement::prepare_enabled(
                Input {
                    source: &source,
                    ..input
                },
                &mut provider,
                Limits {
                    bytes: 100_000,
                    ..Default::default()
                }
            ),
            Err(Error::Limit)
        ));
        assert_eq!(provider.calls, 0);
    });
}
#[test]
fn temporary_geometry_and_buffers_release_on_source_or_resource_failure() {
    let fixture = load();
    let mut maximum = 0;
    for name in [
        "furniture:real:praha:99_72",
        "synthetic:park:flat",
        "synthetic:mapped-grates:nan",
    ] {
        let case = fixture.cases.iter().find(|c| c.name == name).unwrap();
        with_case(case, |input| {
            let mut environment = Recorded {
                queries: &case.queries,
                at: 0,
                error: String::new(),
            };
            LIVE.with(|v| v.set(0));
            PEAK.with(|v| v.set(0));
            TRACK.with(|v| v.set(true));
            let result =
                furniture_placement::prepare_enabled(input, &mut environment, Limits::default());
            TRACK.with(|v| v.set(false));
            let output = result.unwrap();
            let peak = PEAK.with(Cell::get);
            maximum = maximum.max(peak);
            assert!(peak <= Limits::default().bytes);
            assert_eq!(
                LIVE.with(Cell::get) + std::mem::size_of::<Output>(),
                output.retained_bytes()
            );
            TRACK.with(|v| v.set(true));
            drop(output);
            TRACK.with(|v| v.set(false));
            assert_eq!(LIVE.with(Cell::get), 0);
            if !case.queries.is_empty() {
                LIVE.with(|v| v.set(0));
                PEAK.with(|v| v.set(0));
                let mut provider = Provider {
                    calls: 0,
                    fail_at: Some(1),
                };
                TRACK.with(|v| v.set(true));
                let result =
                    furniture_placement::prepare_enabled(input, &mut provider, Limits::default());
                TRACK.with(|v| v.set(false));
                assert!(matches!(result, Err(Error::Unready)));
                assert_eq!(LIVE.with(Cell::get), 0);
            }
            LIVE.with(|v| v.set(0));
            PEAK.with(|v| v.set(0));
            TRACK.with(|v| v.set(true));
            let result = furniture_placement::prepare_enabled(
                input,
                &mut Provider {
                    calls: 0,
                    fail_at: None,
                },
                Limits {
                    bytes: 4096,
                    ..Default::default()
                },
            );
            TRACK.with(|v| v.set(false));
            assert!(matches!(result, Err(Error::Limit)));
            assert_eq!(LIVE.with(Cell::get), 0);
        });
    }
    eprintln!("Furniture maximum tracked new owned peak {maximum} bytes");
}
#[test]
fn complete_zone_and_placement_share_limits_and_release_failed_stages() {
    let fixture = load();
    let mut maximum = 0;
    let mut maximum_work = 0;
    for name in [
        "synthetic:park:flat",
        "furniture:real:praha:80_59",
        "furniture:real:centrum:0_0",
    ] {
        let case = fixture.cases.iter().find(|c| c.name == name).unwrap();
        with_case(case, |input| {
            let complete = furniture_placement::CompleteInput {
                source: input.source,
                buildings: input.buildings,
                mapped: input.mapped,
                surveyed_trees: input.surveyed_trees,
                box_: input.box_,
            };
            LIVE.with(|v| v.set(0));
            PEAK.with(|v| v.set(0));
            TRACK.with(|v| v.set(true));
            let result = furniture_placement::prepare_complete_enabled(
                complete,
                &mut Provider {
                    calls: 0,
                    fail_at: None,
                },
                Limits::default(),
            );
            TRACK.with(|v| v.set(false));
            let good = result.unwrap();
            let peak = PEAK.with(Cell::get);
            maximum = maximum.max(peak);
            maximum_work = maximum_work.max(good.work);
            assert!(peak <= Limits::default().bytes);
            assert_eq!(
                LIVE.with(Cell::get) + std::mem::size_of::<Output>(),
                good.retained_bytes()
            );
            let work = good.work;
            TRACK.with(|v| v.set(true));
            drop(good);
            TRACK.with(|v| v.set(false));
            assert_eq!(LIVE.with(Cell::get), 0);
            for limits in [
                Limits {
                    bytes: 1,
                    ..Default::default()
                },
                Limits {
                    cells: 0,
                    ..Default::default()
                },
                Limits {
                    work: 0,
                    ..Default::default()
                },
                Limits {
                    work: work - 1,
                    ..Default::default()
                },
            ] {
                LIVE.with(|v| v.set(0));
                PEAK.with(|v| v.set(0));
                TRACK.with(|v| v.set(true));
                let result = furniture_placement::prepare_complete_enabled(
                    complete,
                    &mut Provider {
                        calls: 0,
                        fail_at: None,
                    },
                    limits,
                );
                TRACK.with(|v| v.set(false));
                assert!(matches!(
                    result,
                    Err(furniture_placement::ZoneError::Input(Error::Limit)
                        | furniture_placement::ZoneError::Raster(
                            sop_world::canvas_lines::Error::Limit
                        ))
                ));
                assert_eq!(LIVE.with(Cell::get), 0);
                assert!(PEAK.with(Cell::get) <= Limits::default().bytes);
            }
            let exact = furniture_placement::prepare_complete_enabled(
                complete,
                &mut Provider {
                    calls: 0,
                    fail_at: None,
                },
                Limits {
                    work,
                    ..Default::default()
                },
            )
            .unwrap();
            assert_eq!(exact.work, work);
            let mut provider = Provider {
                calls: 0,
                fail_at: Some(1),
            };
            LIVE.with(|v| v.set(0));
            PEAK.with(|v| v.set(0));
            TRACK.with(|v| v.set(true));
            let result = furniture_placement::prepare_complete_enabled(
                complete,
                &mut provider,
                Limits::default(),
            );
            TRACK.with(|v| v.set(false));
            assert!(matches!(
                result,
                Err(furniture_placement::ZoneError::Input(Error::Unready))
            ));
            assert_eq!(provider.calls, 1);
            assert_eq!(LIVE.with(Cell::get), 0);
        });
    }
    eprintln!(
        "Complete zone/placement allocator peak {maximum} bytes, max charged work {maximum_work}"
    );
}
