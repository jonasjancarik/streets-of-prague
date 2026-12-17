use serde::Deserialize;
use sop_world::tree_instances::{
    self, Canopy, DecodedCanopy, Environment, Error, Geo, Input, Limits, Raster, Room, Young,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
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
#[derive(Deserialize)]
struct Golden {
    browser: String,
    cases: Vec<Case>,
    boundaries: Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    input: Data,
    grids: Vec<Grid>,
    queries: Vec<Query>,
    count: usize,
    big: usize,
    shrubs: usize,
    conifers: usize,
    perennials: Vec<u32>,
    matrices: Vec<u32>,
    colours: Vec<u32>,
    yearly: Vec<u32>,
    outlines: Vec<u32>,
    land_input: Option<sop_world::tree_land::Input>,
}
#[derive(Deserialize)]
struct Data {
    size: [f64; 2],
    origin: [f64; 2],
    trees: Vec<Vec<f64>>,
    #[serde(default)]
    shrubs: Vec<[f64; 2]>,
    canopy: Option<Canopy>,
}
#[derive(Deserialize)]
struct Grid {
    width: usize,
    height: usize,
    cells: Vec<u8>,
}
#[derive(Deserialize)]
struct Query {
    kind: String,
    x: f64,
    y: f64,
    value: Option<f64>,
}
struct Recorded<'a> {
    queries: &'a [Query],
    at: usize,
    error: String,
}
impl Recorded<'_> {
    fn next(&mut self, kind: &str, x: f64, y: f64) -> Result<Option<f64>, Error> {
        let Some(q) = self.queries.get(self.at) else {
            self.error = format!("extra query {kind}({x},{y}) at {}", self.at);
            return Err(Error::Invalid);
        };
        if q.kind != kind || q.x.to_bits() != x.to_bits() || q.y.to_bits() != y.to_bits() {
            self.error = format!(
                "query {} expected {}({},{}) got {kind}({x},{y})",
                self.at, q.kind, q.x, q.y
            );
            return Err(Error::Invalid);
        }
        self.at += 1;
        Ok(q.value)
    }
}
impl Environment for Recorded<'_> {
    fn room(&mut self, x: f64, y: f64) -> Result<Room, Error> {
        Ok(match self.next("room", x, y)? {
            None => Room::NoDeck,
            Some(v) => Room::Clearance(v),
        })
    }
    fn height(&mut self, x: f64, y: f64) -> Result<f64, Error> {
        self.next("height", x, y)?.ok_or(Error::Height)
    }
}
fn load() -> Golden {
    const CAP: usize = 64 * 1024 * 1024;
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(
        &include_bytes!("../../../tests/fixtures/tree-instances-e0af0444.json.gz")[..],
    )
    .take(CAP as u64 + 1)
    .read_to_end(&mut bytes)
    .unwrap();
    assert!(bytes.len() <= CAP);
    serde_json::from_slice(&bytes).unwrap()
}
fn same(
    actual: impl Iterator<Item = f32>,
    expected: &[u32],
    context: &str,
    failures: &mut Vec<String>,
) {
    let actual: Vec<_> = actual.map(f32::to_bits).collect();
    if actual.len() != expected.len() {
        failures.push(format!(
            "{context}: lengths {} != {}",
            actual.len(),
            expected.len()
        ));
        return;
    }
    let count = actual.iter().zip(expected).filter(|(a, b)| a != b).count();
    if count != 0 {
        let first: Vec<_> = actual
            .iter()
            .zip(expected)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .take(4)
            .map(|(i, (&a, &b))| (i, f32::from_bits(a), f32::from_bits(b), a, b))
            .collect();
        failures.push(format!("{context}: {count} values, first {first:?}"));
    }
}
#[test]
fn complete_actual_source_tree_pipeline_matches_ordered_queries_and_float32_bits() {
    let fixture = load();
    assert_eq!(fixture.browser, "158.0.8127.108");
    assert_eq!(fixture.cases.len(), 43);
    assert_eq!(fixture.boundaries.len(), 3);
    let main_count: usize = fixture.cases.iter().map(|c| c.count).sum();
    let main_queries: usize = fixture.cases.iter().map(|c| c.queries.len()).sum();
    assert_eq!(main_count, 12_324);
    assert_eq!(main_queries, 33_978);
    let mut total = 0;
    let mut queries = 0;
    let mut failures = Vec::new();
    let mut maximum = (String::new(), 0);
    let mut maximum_combined = (String::new(), 0);
    for case in fixture.cases.into_iter().chain(fixture.boundaries) {
        let geo = Geo {
            size: case.input.size,
            origin: case.input.origin,
        };
        let young = case
            .grids
            .get(1)
            .map_or(Young::Absent, |g| Young::Cells(&g.cells));
        let prepared = case
            .land_input
            .as_ref()
            .map(sop_world::tree_land::prepare)
            .transpose()
            .unwrap();
        if let Some(p) = &prepared {
            assert_eq!(p.land.red, case.grids[0].cells, "{} land", case.name);
            assert_eq!(p.young.is_some(), case.grids.len() > 1);
            if let Some(y) = &p.young {
                assert_eq!(y.red, case.grids[1].cells, "{} young", case.name);
            }
        }
        let raster = match &prepared {
            Some(p) => p.raster().unwrap(),
            None => Raster::new(geo, &case.grids[0].cells, young, Limits::default()).unwrap(),
        };
        assert_eq!(
            raster.dimensions(),
            [case.grids[0].width, case.grids[0].height]
        );
        let canopy = case
            .input
            .canopy
            .as_ref()
            .map(|c| DecodedCanopy::decode(geo, c, Limits::default()).unwrap());
        let input = Input {
            raster: &raster,
            trees: &case.input.trees,
            shrubs: &case.input.shrubs,
            canopy: canopy.as_ref(),
        };
        let mut environment = Recorded {
            queries: &case.queries,
            at: 0,
            error: String::new(),
        };
        let previous_work = prepared.as_ref().map_or(0, |p| p.work)
            + canopy.as_ref().map_or(0, DecodedCanopy::work);
        match tree_instances::prepare_mapped(
            input,
            &mut environment,
            Limits {
                work: Limits::default().work - previous_work,
                ..Default::default()
            },
            case.land_input.as_ref(), &[],
        ) {
            Err(error) => failures.push(format!("{}: {error:?}, {}", case.name, environment.error)),
            Ok(instances) => {
                same(instances.perennials.iter().flat_map(|p|p.pose),&case.perennials,&format!("{} perennials",case.name),&mut failures);
                if environment.at != case.queries.len() {
                    failures.push(format!(
                        "{}: {} queries != {}",
                        case.name,
                        environment.at,
                        case.queries.len()
                    ));
                }
                if instances.count() != case.count
                    || (instances.big, instances.shrubs, instances.conifers)
                        != (case.big, case.shrubs, case.conifers)
                {
                    failures.push(format!(
                        "{}: count/groups {} {:?} != {} {:?}",
                        case.name,
                        instances.count(),
                        (instances.big, instances.shrubs, instances.conifers),
                        case.count,
                        (case.big, case.shrubs, case.conifers)
                    ));
                }
                same(
                    instances.matrices.iter().flatten().copied(),
                    &case.matrices,
                    &format!("{} matrices", case.name),
                    &mut failures,
                );
                same(
                    instances.colours.iter().flatten().copied(),
                    &case.colours,
                    &format!("{} colours", case.name),
                    &mut failures,
                );
                same(
                    instances.yearly.iter().copied(),
                    &case.yearly,
                    &format!("{} yearly", case.name),
                    &mut failures,
                );
                same(
                    instances.outlines.iter().flatten().copied(),
                    &case.outlines,
                    &format!("{} outlines", case.name),
                    &mut failures,
                );
                assert!(instances.retained_bytes() <= Limits::default().bytes);
                assert!(instances.work + previous_work <= Limits::default().work);
                assert_eq!(instances.trunks().matrices, instances.matrices);
                if case.name.starts_with("boundary:fit35:") {
                    let matrix = instances
                        .matrices
                        .iter()
                        .find(|m| m[12] == 534. && m[14] == -839.)
                        .unwrap();
                    if case.name.ends_with(":-1") {
                        assert_eq!(matrix[0], 0.);
                    } else {
                        assert_ne!(matrix[0], 0.);
                    }
                }
                if instances.work > maximum.1 {
                    maximum = (case.name.clone(), instances.work);
                }
                if instances.work + previous_work > maximum_combined.1 {
                    maximum_combined = (case.name.clone(), instances.work + previous_work);
                }
            }
        }
        total += case.count;
        queries += case.queries.len();
    }
    eprintln!(
        "Trees: {total} instances, {queries} queries, maximum placement work {maximum:?}, combined {maximum_combined:?}, {} failures",
        failures.len()
    );
    for f in &failures {
        eprintln!("{f}");
    }
    assert!(total >= main_count);
    assert!(queries >= main_queries);
    assert!(failures.is_empty());
}

struct Provider {
    calls: usize,
    fail_at: Option<usize>,
    room: Room,
    height: f64,
}
impl Provider {
    fn new() -> Self {
        Self {
            calls: 0,
            fail_at: None,
            room: Room::NoDeck,
            height: 0.,
        }
    }
    fn query(&mut self, error: Error) -> Result<(), Error> {
        self.calls += 1;
        if self.fail_at == Some(self.calls) {
            Err(error)
        } else {
            Ok(())
        }
    }
}
impl Environment for Provider {
    fn room(&mut self, _x: f64, _y: f64) -> Result<Room, Error> {
        self.query(Error::Room)?;
        Ok(self.room)
    }
    fn height(&mut self, _x: f64, _y: f64) -> Result<f64, Error> {
        self.query(Error::Height)?;
        Ok(self.height)
    }
}
#[test]
fn inputs_limits_and_pure_provider_failures_never_publish_partial_instances() {
    let geo = Geo {
        size: [32., 32.],
        origin: [0., 0.],
    };
    let cells = vec![2; 1024];
    let raster = Raster::new(geo, &cells, Young::Absent, Limits::default()).unwrap();
    let trees = vec![vec![4., 4.], vec![12., 12., 2., 8., 2.], vec![20., 20., 1.]];
    let input = || Input {
        raster: &raster,
        trees: &trees,
        shrubs: &[],
        canopy: None,
    };
    let mut provider = Provider::new();
    let good = tree_instances::prepare(input(), &mut provider, Limits::default()).unwrap();
    assert_eq!(good.count(), 3);
    assert_eq!(provider.calls, 6);
    for limits in [
        Limits {
            trees: 2,
            ..Default::default()
        },
        Limits {
            cells: 1023,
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
        let result = tree_instances::prepare(input(), &mut Provider::new(), limits);
        assert!(matches!(result, Err(Error::Limit)));
    }
    let again = tree_instances::prepare(
        input(),
        &mut Provider::new(),
        Limits {
            work: good.work,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(again.matrices, good.matrices);
    assert_eq!(again.yearly, good.yearly);
    for (at, error) in [
        (1, Error::Room),
        (2, Error::Height),
        (5, Error::Room),
        (6, Error::Height),
    ] {
        let mut provider = Provider {
            fail_at: Some(at),
            ..Provider::new()
        };
        assert!(
            matches!(tree_instances::prepare(input(),&mut provider,Limits::default()),Err(e)if e==error)
        );
        assert_eq!(provider.calls, at);
    }
    for room in [
        Room::Clearance(f64::NAN),
        Room::Clearance(0.),
        Room::Clearance(-1.),
    ] {
        assert!(matches!(
            tree_instances::prepare(
                input(),
                &mut Provider {
                    room,
                    ..Provider::new()
                },
                Limits::default()
            ),
            Err(Error::Room)
        ));
    }
    assert!(matches!(
        tree_instances::prepare(
            input(),
            &mut Provider {
                height: f64::NAN,
                ..Provider::new()
            },
            Limits::default()
        ),
        Err(Error::Height)
    ));
    let invalid = vec![vec![4., f64::NAN]];
    let mut p = Provider::new();
    assert!(matches!(
        tree_instances::prepare(
            Input {
                raster: &raster,
                trees: &invalid,
                shrubs: &[],
                canopy: None
            },
            &mut p,
            Limits::default()
        ),
        Err(Error::Invalid)
    ));
    assert_eq!(p.calls, 0);
    // Tiny source Geo exercises reversed nearest-point clamp bounds and an empty
    // final pass; an exact work replay must not reject a conservative loop bound.
    let tiny = Raster::new(
        Geo {
            size: [0.1, 0.1],
            origin: [0., 0.],
        },
        &[2],
        Young::Absent,
        Limits::default(),
    )
    .unwrap();
    let input = || Input {
        raster: &tiny,
        trees: &[],
        shrubs: &[],
        canopy: None,
    };
    let first = tree_instances::prepare(input(), &mut Provider::new(), Limits::default()).unwrap();
    assert_eq!(first.count(), 0);
    assert!(
        tree_instances::prepare(
            input(),
            &mut Provider::new(),
            Limits {
                work: first.work,
                ..Default::default()
            }
        )
        .is_ok()
    );
}

#[test]
fn owned_preparation_peak_and_failure_cleanup_are_bounded() {
    let fixture = load();
    let mut maximum = 0;
    for name in [
        "real:praha:99_72",
        "synthetic:wood:young=false",
        "synthetic:source-shrub-density",
        "synthetic:canopy=2:low",
    ] {
        let case = fixture.cases.iter().find(|c| c.name == name).unwrap();
        let geo = Geo {
            size: case.input.size,
            origin: case.input.origin,
        };
        let young = case
            .grids
            .get(1)
            .map_or(Young::Absent, |g| Young::Cells(&g.cells));
        let raster = Raster::new(geo, &case.grids[0].cells, young, Limits::default()).unwrap();
        let canopy = case
            .input
            .canopy
            .as_ref()
            .map(|c| DecodedCanopy::decode(geo, c, Limits::default()).unwrap());
        let input = || Input {
            raster: &raster,
            trees: &case.input.trees,
            shrubs: &case.input.shrubs,
            canopy: canopy.as_ref(),
        };
        let mut environment = Recorded {
            queries: &case.queries,
            at: 0,
            error: String::new(),
        };
        LIVE.with(|v| v.set(0));
        PEAK.with(|v| v.set(0));
        TRACK.with(|v| v.set(true));
        let result = tree_instances::prepare(input(), &mut environment, Limits::default());
        TRACK.with(|v| v.set(false));
        let instances = result.unwrap();
        let peak = PEAK.with(Cell::get);
        maximum = maximum.max(peak);
        assert!(peak <= Limits::default().bytes);
        assert_eq!(LIVE.with(Cell::get), instances.retained_bytes());
        TRACK.with(|v| v.set(true));
        drop(instances);
        TRACK.with(|v| v.set(false));
        assert_eq!(LIVE.with(Cell::get), 0);
        LIVE.with(|v| v.set(0));
        PEAK.with(|v| v.set(0));
        let mut provider = Provider {
            fail_at: Some(2),
            ..Provider::new()
        };
        TRACK.with(|v| v.set(true));
        let result = tree_instances::prepare(input(), &mut provider, Limits::default());
        TRACK.with(|v| v.set(false));
        assert!(matches!(result, Err(Error::Height)));
        assert_eq!(LIVE.with(Cell::get), 0);
        LIVE.with(|v| v.set(0));
        PEAK.with(|v| v.set(0));
        TRACK.with(|v| v.set(true));
        let result = tree_instances::prepare(
            input(),
            &mut Provider::new(),
            Limits {
                bytes: 4096,
                ..Default::default()
            },
        );
        TRACK.with(|v| v.set(false));
        assert!(matches!(result, Err(Error::Limit)));
        assert_eq!(LIVE.with(Cell::get), 0);
    }
    eprintln!("Tree preparation maximum tracked owned peak {maximum} bytes");
}
