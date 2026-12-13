use sop_world::Vertex;
#[path = "../src/building_stone.rs"]
mod building_stone;
use building_stone::{FacadeInput, Limits, SourceIdentity};
use flate2::read::GzDecoder;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
use std::{collections::BTreeMap, io::Read};
#[derive(Clone, Copy, Default)]
struct Stats {
    on: bool,
    live: usize,
    peak: usize,
    allocations: usize,
}
thread_local! {static STATS:Cell<Stats>=const{Cell::new(Stats{on:false,live:0,peak:0,allocations:0})};}
struct Alloc;
fn plus(n: usize) {
    let _ = STATS.try_with(|c| {
        let mut s = c.get();
        if s.on {
            s.live += n;
            s.peak = s.peak.max(s.live);
            s.allocations += 1;
            c.set(s);
        }
    });
}
fn minus(n: usize) {
    let _ = STATS.try_with(|c| {
        let mut s = c.get();
        if s.on {
            s.live -= n;
            c.set(s);
        }
    });
}
unsafe impl GlobalAlloc for Alloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            plus(l.size());
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() {
            plus(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        minus(l.size());
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            minus(l.size());
            plus(n);
        }
        q
    }
}
#[global_allocator]
static ALLOC: Alloc = Alloc;
fn counted<T>(f: impl FnOnce() -> T) -> (T, Stats) {
    STATS.with(|c| {
        c.set(Stats {
            on: true,
            ..Stats::default()
        })
    });
    let out = f();
    let s = STATS.with(|c| {
        let s = c.get();
        c.set(Stats::default());
        s
    });
    (out, s)
}
const NAMES: [&str; 12] = [
    "position",
    "normal",
    "color",
    "facade",
    "sky",
    "detail",
    "footShade",
    "steps",
    "plateMounts",
    "plaqueMounts",
    "doorPlates",
    "boards",
];
fn input(f: &[Vec<f32>; 12]) -> FacadeInput<'_> {
    FacadeInput {
        position: &f[0],
        normal: &f[1],
        color: &f[2],
        facade: &f[3],
        sky: &f[4],
        detail: &f[5],
        foot_shade: &f[6],
        steps: &f[7],
        plate_mounts: &f[8],
        plaque_mounts: &f[9],
        door_plates: &f[10],
        boards: &f[11],
    }
}
fn identity() -> SourceIdentity {
    SourceIdentity {
        key: 17,
        generation: 42,
    }
}
fn fixture() -> serde_json::Value {
    let mut bytes = Vec::new();
    GzDecoder::new(&include_bytes!("../../../tests/fixtures/building-stone.json.gz")[..])
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= 64 * 1024 * 1024);
    serde_json::from_slice(&bytes).unwrap()
}
fn fields(g: &serde_json::Value) -> [Vec<f32>; 12] {
    std::array::from_fn(|i| {
        g[NAMES[i]]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| f32::from_bits(v.as_u64().unwrap() as u32))
            .collect()
    })
}
#[test]
fn complete_executed_source_walls_preserved_and_stone_indexed_with_both_streams() {
    let f = fixture();
    assert_eq!(f["browser"], "158.0.8127.89");
    let mut totals = [0; 17];
    let mut vertices = 0;
    for c in f["cases"].as_array().unwrap() {
        for g in c["groups"].as_array().unwrap() {
            if g.is_null() {
                continue;
            }
            let fields = fields(g);
            let p = building_stone::prepare(input(&fields), identity(), Limits::default()).unwrap();
            assert_eq!(p.identity(), identity());
            assert!(p.same_owner(&p));
            let raw = p.complete().input();
            let retained = [
                raw.position,
                raw.normal,
                raw.color,
                raw.facade,
                raw.sky,
                raw.detail,
                raw.foot_shade,
                raw.steps,
                raw.plate_mounts,
                raw.plaque_mounts,
                raw.door_plates,
                raw.boards,
            ];
            for (a, b) in retained.iter().zip(&fields) {
                assert_eq!(
                    bytemuck::cast_slice::<f32, u32>(a),
                    bytemuck::cast_slice::<f32, u32>(b),
                    "{}",
                    c["name"]
                );
            }
            let whole = p.complete();
            assert_eq!(whole.positions().len(), whole.normals().len());
            assert_eq!(whole.colors().len(), whole.facades().len());
            assert_eq!(whole.details().len(), fields[4].len());
            assert_eq!(whole.foot_shades().len() * 12, fields[6].len());
            assert_eq!(whole.steps().len() * 8, fields[7].len());
            assert_eq!(whole.plate_mounts().len() * 3, fields[8].len());
            assert_eq!(whole.plaque_mounts().len() * 3, fields[9].len());
            assert_eq!(whole.door_plates().len() * 3, fields[10].len());
            assert_eq!(whole.boards(), fields[11]);
            let subset = p.stone();
            let mut at = 0;
            let mut identities = BTreeMap::new();
            for i in 0..fields[4].len() {
                let k = fields[5][i * 4 + 2] as usize;
                if i % 3 == 0 {
                    totals[k] += 1;
                }
                if !(2..=4).contains(&k) {
                    continue;
                }
                let ix = subset.indices()[at] as usize;
                at += 1;
                let v = &subset.vertices()[ix];
                let a = &subset.attributes()[ix];
                assert_eq!(v.position, whole.positions()[i]);
                assert_eq!(v.normal, whole.normals()[i]);
                assert_eq!(v.color, whole.colors()[i]);
                assert_eq!(v.uv, [0.; 2]);
                assert_eq!(a.facade, whole.facades()[i]);
                assert_eq!(a.detail, whole.details()[i]);
                assert_eq!(a.sky, fields[4][i]);
                let mut key = bytemuck::bytes_of(v).to_vec();
                key.extend_from_slice(bytemuck::bytes_of(a));
                if let Some(old) = identities.insert(key, ix) {
                    assert_eq!(old, ix);
                }
            }
            assert_eq!(at, subset.indices().len());
            assert_eq!(identities.len(), subset.vertices().len());
            assert_eq!(
                p.triangle_counts().iter().sum::<usize>() * 3,
                fields[4].len()
            );
            let s = p.accounting();
            assert_eq!(
                s.borrowed_bytes,
                fields.iter().map(|v| v.len() * 4).sum::<usize>()
            );
            assert!(s.retained_bytes + s.borrowed_bytes <= s.peak_bytes);
            assert!(s.peak_bytes <= Limits::default().peak_bytes);
            assert!(s.work <= Limits::default().work);
            vertices += fields[4].len();
        }
    }
    assert_eq!(vertices, 181_014);
    assert!((2..=4).all(|k| totals[k] > 0));
    assert!(
        totals
            .iter()
            .enumerate()
            .filter(|(k, _)| !(2..=4).contains(k))
            .any(|(_, n)| *n > 0)
    );
    println!(
        "20 actual Chrome wall cases; {vertices} retained vertices; surface triangles {totals:?}"
    );
}
fn small() -> [Vec<f32>; 12] {
    let mut f: [Vec<f32>; 12] = std::array::from_fn(|_| Vec::new());
    f[0] = vec![0.; 18];
    f[1] = vec![1.; 18];
    f[2] = vec![0.5; 18];
    f[3] = vec![0.; 24];
    f[4] = vec![0.7; 6];
    f[5] = vec![0.; 24];
    for i in 0..6 {
        f[5][i * 4 + 2] = 2.;
    }
    f
}
#[test]
fn dense_primary_obeys_actual_bytes_and_work_above_the_old_vertex_target() {
    // One complete triangle above the former 131,070-vertex ceiling.
    let mut f = small();
    for field in &mut f[..6] {
        let stride = field.len() / 6;
        *field = field[..3 * stride].repeat(43_691);
    }
    f[5].chunks_exact_mut(4).for_each(|v| v[2] = 0.);
    let prepare = |limits| building_stone::prepare(input(&f), identity(), limits);
    let primary = prepare(Limits::default()).unwrap();
    assert_eq!(primary.complete().positions().len(), 131_073);
    let charge = primary.accounting();
    assert!(charge.peak_bytes <= Limits::default().peak_bytes);
    assert!(prepare(Limits { peak_bytes: charge.peak_bytes - 1, ..Limits::default() }).is_err());
    assert!(prepare(Limits { work: charge.work - 1, ..Limits::default() }).is_err());
    assert!(prepare(Limits { vertices: 131_070, ..Limits::default() }).is_err());
}
#[test]
fn identity_seams_reordering_owners_and_caps() {
    let mut f = small();
    f[3][12] = -0.;
    f[5][17] = 0.5;
    f[4][5] = 0.8;
    let p = building_stone::prepare(input(&f), identity(), Limits::default()).unwrap();
    assert_eq!(p.stone().vertices().len(), 4);
    let q = building_stone::prepare(input(&f), identity(), Limits::default()).unwrap();
    assert!(!p.same_owner(&q));
    assert_eq!(p.stone().indices(), q.stone().indices());
    let a = p.accounting();
    assert!(
        building_stone::prepare(
            input(&f),
            identity(),
            Limits {
                peak_bytes: a.peak_bytes - 1,
                ..Limits::default()
            }
        )
        .is_err()
    );
    assert!(
        building_stone::prepare(
            input(&f),
            identity(),
            Limits {
                work: a.work - 1,
                ..Limits::default()
            }
        )
        .is_err()
    );
    assert!(
        building_stone::prepare(
            input(&f),
            identity(),
            Limits {
                vertices: 5,
                ..Limits::default()
            }
        )
        .is_err()
    );
    f[0][0] = f32::NAN;
    assert!(building_stone::prepare(input(&f), identity(), Limits::default()).is_err());
    f[0][0] = 0.;
    f[5][2] = 3.;
    assert!(building_stone::prepare(input(&f), identity(), Limits::default()).is_err());
    f[5][2] = 2.;
    f[5][2] = 17.;
    assert!(building_stone::prepare(input(&f), identity(), Limits::default()).is_err());
    f[5][2] = 2.;
    f[11] = vec![0., 0., 0., 1., 0., 6.];
    assert!(building_stone::prepare(input(&f), identity(), Limits::default()).is_ok());
    f[11][5] = 9.;
    assert!(building_stone::prepare(input(&f), identity(), Limits::default()).is_err());
    f[11][5] = 6.;
    f[11][4] = 1.;
    assert!(building_stone::prepare(input(&f), identity(), Limits::default()).is_err());
}

#[test]
fn preparation_requested_allocations_stay_in_reserved_envelope_and_failed_work_cleans_up() {
    let f = small();
    let (p, s) =
        counted(|| building_stone::prepare(input(&f), identity(), Limits::default()).unwrap());
    let a = p.accounting();
    assert_eq!(s.allocations, 11);
    assert_eq!(s.live + std::mem::size_of_val(&p), a.retained_bytes);
    assert!(s.peak + a.borrowed_bytes + std::mem::size_of_val(&p) <= a.peak_bytes);
    for work in 0..a.work {
        let (_, s) = counted(|| {
            let r = building_stone::prepare(
                input(&f),
                identity(),
                Limits {
                    work,
                    ..Limits::default()
                },
            );
            assert!(r.is_err());
            drop(r);
        });
        assert_eq!(s.live, 0, "work failure {work}");
    }
    println!(
        "small packet 11 requested allocations, peak={} retained={}, reserved={} including borrowed={}; no per-vertex heap nodes",
        s.peak, s.live, a.peak_bytes, a.borrowed_bytes
    );
}
