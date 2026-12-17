use serde_json::{Value, json};
use sop_core::network::{DriveGraph, RawStreetEdge};
use sop_world::sound_surface::*;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
struct Audit;
thread_local! {static AUDIT:Cell<bool>=const{Cell::new(false)};static ALLOC:Cell<usize>=const{Cell::new(0)};static FREE:Cell<usize>=const{Cell::new(0)};}
// Transparent test-only allocation audit; no unsafe in production sound queries.
unsafe impl GlobalAlloc for Audit {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let _ = AUDIT.try_with(|a| {
            if a.get() {
                ALLOC.with(|n| n.set(n.get() + 1));
            }
        });
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let _ = AUDIT.try_with(|a| {
            if a.get() {
                FREE.with(|n| n.set(n.get() + 1));
            }
        });
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let _ = AUDIT.try_with(|a| {
            if a.get() {
                ALLOC.with(|n| n.set(n.get() + 1));
                FREE.with(|n| n.set(n.get() + 1));
            }
        });
        unsafe { System.realloc(p, l, n) }
    }
}
#[global_allocator]
static ALLOCATOR: Audit = Audit;
#[test]
fn source_tile_candidate_sorting_allocates_and_frees_nothing_after_preparation() {
    use sop_world::{
        MapIndex,
        streaming::{Coverage, NearbyTiles},
    };
    let data: Value =
        serde_json::from_slice(include_bytes!("../../../tests/fixtures/nearby.json")).unwrap();
    for dataset in data["datasets"].as_array().unwrap() {
        let index = MapIndex::decode(&serde_json::to_vec(&dataset["index"]).unwrap()).unwrap();
        let coverage = Coverage::new(&index);
        let cases: Vec<([f64; 2], f64)> = dataset["cases"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                (
                    serde_json::from_value(c["point"].clone()).unwrap(),
                    c["radius"].as_f64().unwrap(),
                )
            })
            .collect();
        let mut scratch = NearbyTiles::new(4096).unwrap();
        ALLOC.with(|n| n.set(0));
        FREE.with(|n| n.set(0));
        AUDIT.with(|n| n.set(true));
        let mut valid = true;
        for _ in 0..4 {
            for &(point, radius) in &cases {
                valid &= coverage.around(point, radius, &mut scratch).is_ok();
                std::hint::black_box(scratch.entries());
            }
        }
        AUDIT.with(|n| n.set(false));
        assert!(valid);
        assert_eq!(ALLOC.with(Cell::get), 0);
        assert_eq!(FREE.with(Cell::get), 0);
    }
}
fn fixture() -> Value {
    serde_json::from_slice(include_bytes!("../../../tests/fixtures/sound-surface.json")).unwrap()
}
fn n(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn foot(v: &Value) -> Footing {
    serde_json::from_value(v.clone()).unwrap()
}
fn effective() -> EffectiveSource {
    EffectiveSource {
        bridge_preview: Override::CheckedNotAffected,
        hus_memorial: Override::CheckedNotAffected,
    }
}
fn tile(v: &Value) -> PreparedTile {
    PreparedTile::prepare(
        SoundTile::decode(&serde_json::to_vec(v).unwrap()).unwrap(),
        effective(),
    )
    .unwrap()
}
#[test]
fn actual_source_precedence_patch_patios_passages_and_directed_materials() {
    let fixture = fixture();
    for c in fixture["captures"].as_array().unwrap() {
        let t = tile(&c["tile"]);
        let mut graph = DriveGraph::default();
        let raw: Vec<RawStreetEdge> = serde_json::from_value(c["drive"].clone()).unwrap();
        let batch = graph.add_batch(raw).unwrap();
        for q in c["queries"].as_array().unwrap() {
            let x = n(&q["x"]);
            let y = n(&q["y"]);
            assert_eq!(
                t.passage_at(x, y).unwrap(),
                q["passage"].as_bool().unwrap(),
                "{} {x} {y}",
                c["name"]
            );
            assert_eq!(
                t.foot_surface(x, y, 0, true).unwrap(),
                foot(&q["foot"]),
                "{} {x} {y}",
                c["name"]
            );
            assert_eq!(
                t.foot_surface(x, y, -1, true).unwrap(),
                foot(&q["elevated"])
            );
        }
        for q in c["tyre"].as_array().unwrap() {
            let actual = tyre_surface(
                n(&q["x"]),
                n(&q["y"]),
                true,
                batch.edges().iter().map(|e| e.as_ref()),
            )
            .unwrap();
            assert_eq!(
                serde_json::to_value(actual).unwrap(),
                q["surface"],
                "{} {q}",
                c["name"]
            );
        }
    }
}
#[test]
fn actual_source_passage_revision_altitude_motion_cache_and_snow_contact() {
    let fixture = fixture();
    for case in fixture["passage"].as_array().unwrap() {
        let mut cache = PassageCache::default();
        let mut roof_calls = 0;
        let mut passage_calls = 0;
        let enclosed = case["enclosed"].as_u64().unwrap() as usize;
        for step in case["steps"].as_array().unwrap() {
            let input = PassageSample {
                x: n(&step["x"]),
                y: n(&step["y"]),
                mesh_y: n(&step["mesh_y"]),
                joined: step["joined"].as_u64().unwrap(),
            };
            let actual = cache
                .sample(
                    input,
                    |_, _| {
                        passage_calls += 1;
                        Ok(true)
                    },
                    |x, y| {
                        roof_calls += 1;
                        Ok(
                            if x == 0.0 && y == 0.0
                                || [[3.0, 0.0], [-3.0, 0.0], [0.0, 3.0], [0.0, -3.0]][..enclosed]
                                    .iter()
                                    .any(|p| p == &[x, y])
                            {
                                4.0
                            } else {
                                f64::NEG_INFINITY
                            },
                        )
                    },
                )
                .unwrap();
            assert_eq!(actual.to_bits(), n(&step["expected"]).to_bits());
            assert_eq!(roof_calls, step["roof_calls"].as_u64().unwrap());
            assert_eq!(passage_calls, step["passage_calls"].as_u64().unwrap());
        }
    }
    for c in fixture["snow"].as_array().unwrap() {
        assert_eq!(
            snow_footing(foot(&c["surface"]), n(&c["cover"]), n(&c["cleared"])).unwrap(),
            foot(&c["expected"])
        );
    }
    for c in fixture["contacts"].as_array().unwrap() {
        let i = &c["input"];
        assert_eq!(
            contact_footing(
                foot(&i["base"]),
                n(&i["perch"]),
                n(&i["mesh_y"]),
                Some((n(&i["cover"]), n(&i["cleared"]))),
                Some(n(&i["rain_surface"]))
            )
            .unwrap(),
            foot(&c["footing"])
        );
        assert_eq!(
            c["queries"].as_u64().unwrap(),
            u64::from(n(&i["perch"]) <= 0.25)
        );
    }
}
#[test]
fn missing_source_support_graph_roofs_weather_and_limits_never_invent_a_surface() {
    let empty = json!({"box":[0,0,10,10],"areas":{},"roads":{},"buildings":[]});
    assert!(matches!(
        SoundTile::decode(br#"{"box":[0,0,10,10]}"#),
        Err(Error::Invalid)
    ));
    let source = SoundTile::decode(&serde_json::to_vec(&empty).unwrap()).unwrap();
    assert!(matches!(
        PreparedTile::prepare(
            source,
            EffectiveSource {
                bridge_preview: Override::Pending,
                ..effective()
            }
        ),
        Err(Error::Missing(Missing::SourceOverrides))
    ));
    let t = tile(&empty);
    assert_eq!(
        t.foot_surface(1.0, 1.0, 0, false),
        Err(Error::Missing(Missing::Support))
    );
    assert_eq!(t.foot_surface(10.0, 1.0, 0, true), Err(Error::Outside));
    assert_eq!(t.foot_surface(1.0, 1.0, 0, true), Ok(Footing::Hard)); // actual complete unmatched source cover
    assert_eq!(
        tyre_surface(
            1.0,
            1.0,
            false,
            std::iter::from_fn(|| panic!("unready graph read"))
        ),
        Err(Error::Missing(Missing::GraphCoverage))
    );
    assert_eq!(
        tyre_surface(1.0, 1.0, true, std::iter::empty()),
        Ok(TyreSurface::Pavement)
    );
    let input = PassageSample {
        x: 1.0,
        y: 1.0,
        mesh_y: 0.0,
        joined: 1,
    };
    let mut cache = PassageCache::default();
    assert_eq!(
        cache.sample(
            input,
            |_, _| Ok(true),
            |_, _| Err(Error::Missing(Missing::RoofCoverage))
        ),
        Err(Error::Missing(Missing::RoofCoverage))
    );
    let mut calls = 0;
    assert_eq!(
        cache.sample(
            input,
            |_, _| {
                calls += 1;
                Ok(false)
            },
            |_, _| panic!("false passage must skip roofs")
        ),
        Ok(0.0)
    );
    assert_eq!(calls, 1);
    cache.reset();
    let mut roofs = 0;
    assert_eq!(
        cache.sample(
            input,
            |_, _| Ok(true),
            |_, _| {
                roofs += 1;
                if roofs == 2 {
                    Err(Error::Missing(Missing::RoofCoverage))
                } else {
                    Ok(5.0)
                }
            }
        ),
        Err(Error::Missing(Missing::RoofCoverage))
    );
    assert_eq!(
        cache.sample(input, |_, _| Ok(true), |_, _| Ok(5.0)),
        Ok(1.0)
    ); // failed probe was not cached as clear
    assert_eq!(
        contact_footing(Footing::Grass, 0.0, 0.0, None, None),
        Err(Error::Missing(Missing::Weather))
    );
    assert_eq!(
        contact_footing(Footing::Grass, 0.0, 0.0, Some((1.0, 0.0)), None),
        Err(Error::Missing(Missing::Exposure))
    );
    assert_eq!(
        contact_footing(Footing::Grass, 0.0, 0.0, Some((0.48, 0.0)), None),
        Ok(Footing::Grass)
    );
    let nested = format!(
        "{{\"box\":[0,0,10,10],\"unknown\":{}0{}}}",
        "[".repeat(65),
        "]".repeat(65)
    );
    assert!(matches!(
        SoundTile::decode(nested.as_bytes()),
        Err(Error::Limit)
    ));
    let mut broken = empty;
    broken["roads"] = json!({"road":[[]]});
    assert!(matches!(
        PreparedTile::prepare(
            SoundTile::decode(&serde_json::to_vec(&broken).unwrap()).unwrap(),
            effective()
        ),
        Err(Error::Invalid)
    ));
}
#[test]
fn prepared_spatial_and_graph_queries_allocate_and_free_nothing() {
    let f = fixture();
    let c = f["captures"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "centrum_now/0_0")
        .unwrap();
    let t = tile(&c["tile"]);
    let mut graph = DriveGraph::default();
    let batch = graph
        .add_batch(serde_json::from_value(c["drive"].clone()).unwrap())
        .unwrap();
    let query = &c["queries"][0];
    let x = n(&query["x"]);
    let y = n(&query["y"]);
    let mut cache = PassageCache::default();
    AUDIT.with(|v| v.set(true));
    for i in 0..1000 {
        let _ = std::hint::black_box(t.passage_at(x, y));
        let _ = std::hint::black_box(t.foot_surface(x, y, 0, true));
        let _ = std::hint::black_box(tyre_surface(
            x,
            y,
            true,
            batch.edges().iter().map(|e| e.as_ref()),
        ));
        let _ = std::hint::black_box(cache.sample(
            PassageSample {
                x,
                y,
                mesh_y: 0.0,
                joined: i,
            },
            |_, _| Ok(true),
            |_, _| Ok(5.0),
        ));
    }
    AUDIT.with(|v| v.set(false));
    assert_eq!(ALLOC.with(Cell::get), 0);
    assert_eq!(FREE.with(Cell::get), 0);
}
#[test]
fn structural_spatial_and_query_budgets_are_explicit() {
    let large = json!({"box":[-10,-10,10,10],"areas":{"park":[[vec![[0.0,0.0];65537]]]},"roads":{},"buildings":[]});
    let t = tile(&large);
    assert_eq!(t.foot_surface(0.0, 0.0, 0, true), Err(Error::Limit));
    assert_eq!(t.foot_surface(0.0, 0.0, 1, true), Ok(Footing::Hard));
    let huge = json!({"box":[0,0,10,10],"areas":{"park":[[[[-1e9,-1e9],[1e9,-1e9],[1e9,1e9],[-1e9,1e9]]]]},"roads":{},"buildings":[]});
    assert!(matches!(
        PreparedTile::prepare(
            SoundTile::decode(&serde_json::to_vec(&huge).unwrap()).unwrap(),
            effective()
        ),
        Err(Error::Limit)
    ));
    let noisy = format!(
        "{{\"box\":[0,0,10,10],\"unknown\":[{}[]]}}",
        "[],".repeat(262144)
    );
    assert!(matches!(
        SoundTile::decode(noisy.as_bytes()),
        Err(Error::Limit)
    ));
    let quoted =
        serde_json::to_vec(&json!({"box":[0,0,10,10],"areas":{},"roads":{},"buildings":[],"unknown":"{[".repeat(262145)})).unwrap();
    assert!(SoundTile::decode(&quoted).is_ok());
    let raw:RawStreetEdge=serde_json::from_value(json!({"id":"a","u":"u","v":"v","hw":"residential","pts":[[0,0],[10,0]],"width":4,"oneway":true})).unwrap();
    let mut graph = DriveGraph::default();
    let batch = graph.add_batch(vec![raw]).unwrap();
    assert_eq!(
        tyre_surface(
            1.0,
            1.0,
            true,
            std::iter::repeat_n(batch.edges()[0].as_ref(), 40000)
        ),
        Err(Error::Limit)
    );
}
#[test]
fn roof_cohort_known_empty_differs_from_missing_and_out_of_map() {
    // A 2x2 Source map; members outside it are absence, not missing data.
    let member = |missing: Option<[i32; 2]>, roof: f64| {
        move |c: [i32; 2]| {
            if !(0..2).contains(&c[0]) || !(0..2).contains(&c[1]) {
                RoofMember::OutOfDomain
            } else if Some(c) == missing {
                RoofMember::Missing
            } else {
                RoofMember::Ready(if c == [1, 0] { roof } else { f64::NEG_INFINITY })
            }
        }
    };
    assert_eq!(roof_cohort([0, 0], member(None, f64::NEG_INFINITY)), Ok(f64::NEG_INFINITY));
    assert_eq!(roof_cohort([0, 0], member(None, 9.)), Ok(9.));
    assert_eq!(roof_cohort([-9, -9], member(Some([0, 0]), 9.)), Ok(f64::NEG_INFINITY));
    // A roof already proven elsewhere never hides a missing member.
    assert_eq!(
        roof_cohort([0, 0], member(Some([1, 1]), 9.)),
        Err(Error::Missing(Missing::RoofCoverage))
    );
    // A ready top is finite or -Infinity; NaN and +Infinity are refused.
    for bad in [f64::NAN, f64::INFINITY] {
        assert_eq!(
            roof_cohort([0, 0], member(None, bad)),
            Err(Error::Missing(Missing::RoofCoverage))
        );
    }
    // Order independent; these tile/generation/readiness changes alter the
    // bounded key (a cache key, not a collision-free proof).
    let a = [([0, 0], 1, true), ([1, 0], 2, true)];
    let b = [([1, 0], 2, true), ([0, 0], 1, true)];
    assert_eq!(cohort_revision(a), cohort_revision(b));
    for changed in [
        [([0, 0], 1, true), ([1, 0], 3, true)],
        [([0, 0], 1, true), ([1, 0], 2, false)],
        [([0, 0], 1, true), ([1, 1], 2, true)],
    ] {
        assert_ne!(cohort_revision(a), cohort_revision(changed));
    }
    assert_ne!(cohort_revision(a), cohort_revision([([0, 0], 1, true)]));
}

#[test]
fn tyres_use_the_survey_path_and_offset_relative_to_the_road_middle() {
    let edge: RawStreetEdge = serde_json::from_value(json!({
        "id":"a","u":"from","v":"to","hw":"residential","pts":[[0,0],[20,0]],
        "width":6,"surface":"sett",
        "sourceLane":{"offset":2,"middle":1.5,"path":[[0,2],[20,2]],"speed":8}
    })).unwrap();
    let mut graph = DriveGraph::default();
    let rows = [edge];
    let batch = graph.add_batch(rows.to_vec()).unwrap();
    // Distance from the measured path must be strictly below 3 + .5 + 1.
    for (y, expected) in [(6.49,TyreSurface::Setts),(6.5,TyreSurface::Pavement)] {
        assert_eq!(tyre_surface(10.,y,true,batch.edges().iter().map(|e|e.as_ref())),Ok(expected));
        assert_eq!(tyre_surface_streets(10.,y,true,&[Some(&rows)]),Ok(expected));
    }
}
