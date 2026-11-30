use flate2::read::GzDecoder;
use serde::Deserialize;
use sop_world::{
    bounded::Polygon,
    kerb_height,
    kerb_raster::{self, Error, Input, Limits, Recipe},
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    io::Read,
};
thread_local! {static LIVE:Cell<usize>=const{Cell::new(0)};static PEAK:Cell<usize>=const{Cell::new(0)};static TRACK:Cell<bool>=const{Cell::new(false)};}
struct Allocator;
fn count(n: usize, add: bool) {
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
            count(l.size(), true);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        count(l.size(), false);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            count(l.size(), false);
            count(n, true);
        }
        q
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
#[derive(Deserialize)]
struct OwnedInput {
    #[serde(rename = "box")]
    box_: [f64; 4],
    low: Vec<Polygon>,
    joins: Vec<Polygon>,
}
impl OwnedInput {
    fn borrowed(&self) -> Input<'_> {
        Input {
            box_: self.box_,
            low: &self.low,
            joins: &self.joins,
        }
    }
}
#[derive(Deserialize)]
struct OwnedRecipe {
    #[serde(rename = "box")]
    box_: [f64; 4],
    road: Vec<Polygon>,
    sett: Vec<Polygon>,
    areas_parking: Vec<Polygon>,
    trambed: Vec<Polygon>,
    structures: Vec<Vec<Polygon>>,
    road_bridge: Vec<Polygon>,
    area_bridge: Vec<Polygon>,
}
#[derive(Deserialize)]
struct Case {
    name: String,
    input: OwnedInput,
    recipe: Option<OwnedRecipe>,
    raster: Option<kerb_height::Input>,
    same_area_object: Option<bool>,
}
#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
}
fn fixture() -> Fixture {
    let mut bytes = Vec::new();
    GzDecoder::new(&include_bytes!("../../../tests/fixtures/kerb-raster.json.gz")[..])
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= 64 * 1024 * 1024);
    serde_json::from_slice(&bytes).unwrap()
}
fn compare(actual: Option<&kerb_height::Input>, expected: Option<&kerb_height::Input>, name: &str) {
    assert_eq!(actual.is_some(), expected.is_some(), "{name}");
    if let (Some(a), Some(b)) = (actual, expected) {
        assert_eq!(a.box_, b.box_, "{name}");
        assert_eq!([a.w, a.h], [b.w, b.h], "{name}");
        assert_eq!(a.drop, b.drop, "{name} drop");
        assert_eq!(a.fade.is_some(), b.fade.is_some(), "{name}");
        if let (Some(a), Some(b)) = (&a.fade, &b.fade) {
            assert_eq!([a.w, a.h], [b.w, b.h], "{name}");
            assert_eq!(a.cells, b.cells, "{name} fade");
        }
    }
}
#[test]
fn complete_source_rasters_and_actual_caller_recipes_match() {
    let mut count = 0;
    let mut bytes = 0;
    let mut recipe_count = 0;
    let mut max_work = (String::new(), 0);
    for c in fixture().cases {
        let prepared = kerb_raster::prepare(c.input.borrowed(), Limits::default()).unwrap();
        compare(
            prepared.as_ref().map(|p| p.raster.source()),
            c.raster.as_ref(),
            &c.name,
        );
        if let Some(p) = prepared {
            bytes += p.raster.source().drop.len()
                + p.raster.source().fade.as_ref().map_or(0, |f| f.cells.len());
            if p.work > max_work.1 {
                max_work = (c.name.clone(), p.work);
            }
        }
        if let Some(r) = c.recipe {
            let structures: Vec<&[Polygon]> = r.structures.iter().map(Vec::as_slice).collect();
            let prepared = kerb_raster::prepare_recipe(
                Recipe {
                    box_: r.box_,
                    road: &r.road,
                    sett: &r.sett,
                    areas_parking: &r.areas_parking,
                    trambed: &r.trambed,
                    structures: &structures,
                    road_bridge: &r.road_bridge,
                    area_bridge: &r.area_bridge,
                },
                Limits::default(),
            )
            .unwrap();
            compare(
                prepared.as_ref().map(|p| p.raster.source()),
                c.raster.as_ref(),
                &c.name,
            );
            if let Some(p) = &prepared
                && p.work > max_work.1
            {
                max_work = (format!("{}:recipe", c.name), p.work);
            }
            recipe_count += 1;
        }
        if c.name.ends_with("patched=false") {
            assert_eq!(c.same_area_object, Some(true));
        }
        if c.name.ends_with("patched=true") {
            assert_eq!(c.same_area_object, Some(false));
        }
        count += 1;
    }
    eprintln!(
        "Kerb raster: {count} source cases, {bytes} complete output cells, {recipe_count} actual caller recipes, maximum work {max_work:?}"
    );
}
#[test]
fn complete_preflight_and_shared_stage_limits_are_transactional() {
    let f = fixture();
    let c = f
        .cases
        .iter()
        .find(|c| c.name == "actual-caller:parking-conflict:patched=false")
        .unwrap();
    let input = c.input.borrowed();
    let good = kerb_raster::prepare(input, Limits::default())
        .unwrap()
        .unwrap();
    for limits in [
        Limits {
            dimension: 1,
            ..Default::default()
        },
        Limits {
            cells: 1,
            ..Default::default()
        },
        Limits {
            polygons: 1,
            ..Default::default()
        },
        Limits {
            contours: 1,
            ..Default::default()
        },
        Limits {
            vertices: 1,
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
            work: good.work - 1,
            ..Default::default()
        },
        Limits {
            work: 100_000_001,
            ..Default::default()
        },
    ] {
        assert!(matches!(
            kerb_raster::prepare(input, limits),
            Err(Error::Limit)
        ));
    }
    let replay = kerb_raster::prepare(
        input,
        Limits {
            work: good.work,
            ..Default::default()
        },
    )
    .unwrap()
    .unwrap();
    assert_eq!(replay.work, good.work);
    compare(
        Some(replay.raster.source()),
        Some(good.raster.source()),
        "exact work replay",
    );
    let mut ring = Vec::with_capacity(1_000_000);
    ring.extend([[0., 0.], [1., 0.], [1., 1.], [0., 1.]]);
    let polys = vec![vec![ring]];
    assert!(matches!(
        kerb_raster::prepare(
            Input {
                low: &polys,
                ..input
            },
            Limits {
                bytes: 100_000,
                ..Default::default()
            }
        ),
        Err(Error::Limit)
    ));
    let bad = vec![vec![vec![[f64::NAN, 0.], [1., 0.], [1., 1.]]]];
    assert!(matches!(
        kerb_raster::prepare(Input { low: &bad, ..input }, Limits::default()),
        Err(Error::Invalid)
    ));
    let distant = vec![vec![vec![[1e6, 0.], [1e6, 1.], [999999., 1.]]]];
    assert!(matches!(
        kerb_raster::prepare(
            Input {
                low: &distant,
                ..input
            },
            Limits::default()
        ),
        Err(Error::Limit)
    ));
    assert!(matches!(
        kerb_raster::prepare(
            Input {
                box_: [0., 0., 0.1, 1.],
                ..input
            },
            Limits::default()
        ),
        Err(Error::Invalid)
    ));
    assert!(
        kerb_raster::prepare(
            Input {
                low: &[],
                joins: &[],
                ..input
            },
            Limits::default()
        )
        .unwrap()
        .is_none()
    );
    let structures = vec![&[][..]; 100];
    let recipe = Recipe {
        box_: [0., 0., 4., 4.],
        road: &[],
        sett: &[],
        areas_parking: &[],
        trambed: &[],
        structures: &structures,
        road_bridge: &[],
        area_bridge: &[],
    };
    assert!(matches!(
        kerb_raster::prepare_recipe(
            recipe,
            Limits {
                work: 99,
                ..Default::default()
            }
        ),
        Err(Error::Limit)
    ));
    let structures = vec![&[][..]; 4097];
    assert!(matches!(
        kerb_raster::prepare_recipe(
            Recipe {
                box_: [0., 0., 4., 4.],
                road: &[],
                sett: &[],
                areas_parking: &[],
                trambed: &[],
                structures: &structures,
                road_bridge: &[],
                area_bridge: &[]
            },
            Limits::default()
        ),
        Err(Error::Limit)
    ));
}
#[test]
fn retained_output_and_failed_stages_release_all_temporary_allocations() {
    let fixture = fixture();
    let mut max_peak = 0;
    for name in [
        "actual-caller:parking-conflict:patched=false",
        "actual-caller:centrum:10_11",
        "scalar-input:no-covered-join",
    ] {
        let c = fixture.cases.iter().find(|c| c.name == name).unwrap();
        LIVE.with(|v| v.set(0));
        PEAK.with(|v| v.set(0));
        TRACK.with(|v| v.set(true));
        let prepared = kerb_raster::prepare(c.input.borrowed(), Limits::default());
        TRACK.with(|v| v.set(false));
        let prepared = prepared.unwrap().unwrap();
        let late_work = prepared.work - 1;
        max_peak = max_peak.max(PEAK.with(Cell::get));
        assert!(PEAK.with(Cell::get) <= Limits::default().bytes);
        assert_eq!(
            LIVE.with(Cell::get) + std::mem::size_of_val(&prepared),
            prepared.retained_bytes()
        );
        TRACK.with(|v| v.set(true));
        drop(prepared);
        TRACK.with(|v| v.set(false));
        assert_eq!(LIVE.with(Cell::get), 0);
        for (bytes, work) in [(1, 100_000_000), (128 * 1024 * 1024, late_work)] {
            LIVE.with(|v| v.set(0));
            PEAK.with(|v| v.set(0));
            TRACK.with(|v| v.set(true));
            let prepared = kerb_raster::prepare(
                c.input.borrowed(),
                Limits {
                    bytes,
                    work,
                    ..Default::default()
                },
            );
            TRACK.with(|v| v.set(false));
            assert!(matches!(prepared, Err(Error::Limit)));
            assert_eq!(LIVE.with(Cell::get), 0);
        }
    }
    for name in ["scalar-input:empty", "scalar-input:subpixel"] {
        let c = fixture.cases.iter().find(|c| c.name == name).unwrap();
        LIVE.with(|v| v.set(0));
        TRACK.with(|v| v.set(true));
        let prepared = kerb_raster::prepare(c.input.borrowed(), Limits::default());
        TRACK.with(|v| v.set(false));
        assert!(prepared.unwrap().is_none());
        assert_eq!(LIVE.with(Cell::get), 0);
    }
    // Find the actual admission frontier rather than duplicating internal byte
    // formulas. One byte below it must fail after allocating, without leaking.
    let c = fixture
        .cases
        .iter()
        .find(|c| c.name == "actual-caller:parking-conflict:patched=false")
        .unwrap();
    let (mut lo, mut hi) = (0, Limits::default().bytes);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        match kerb_raster::prepare(
            c.input.borrowed(),
            Limits {
                bytes: mid,
                ..Default::default()
            },
        ) {
            Ok(Some(_)) => hi = mid,
            Err(Error::Limit) => lo = mid + 1,
            _ => panic!("unexpected byte-frontier result"),
        }
    }
    LIVE.with(|v| v.set(0));
    PEAK.with(|v| v.set(0));
    TRACK.with(|v| v.set(true));
    let result = kerb_raster::prepare(
        c.input.borrowed(),
        Limits {
            bytes: lo - 1,
            ..Default::default()
        },
    );
    TRACK.with(|v| v.set(false));
    assert!(matches!(result, Err(Error::Limit)));
    assert!(PEAK.with(Cell::get) > 0);
    assert_eq!(LIVE.with(Cell::get), 0);
    eprintln!("Kerb preparation maximum tracked new-owned peak {max_peak} bytes");
}
