//! One explicit actual-receipt regression, using the existing native replay inputs.
use super::*;
use crate::{
    AssetSource, MapIndex,
    facade_shade::{Ground, Limits, Source, prepare},
    streaming::{Ticket, TileId},
    tile_job::TileBytes,
    tile_sources::TileSources,
};
use std::{
    future::Future,
    path::PathBuf,
    sync::Arc,
    task::{Context, Poll, Waker},
};
struct Disk(PathBuf);
impl AssetSource for Disk {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(p)) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
fn ready<T>(f: impl Future<Output = T>) -> T {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        _ => panic!("immediate actual input"),
    }
}
#[test]
#[ignore = "explicit actual native receipt/home and existing Prague assets required; no game/GPU"]
fn actual_native_receipt_owner_cache_and_complete_rail_bank() {
    receipt_rail_bank(false);
}

#[test]
#[ignore = "R1209A Nerudova last pre-failure receipt and deployed Prague beta required"]
fn nerudova_rail_bank_with_late_southern_receiver() {
    receipt_rail_bank(true);
}

fn receipt_rail_bank(nerudova: bool) {
    let files = Disk(PathBuf::from(
        std::env::var_os("SOP_ACTUAL_PRAHA").expect("actual Prague data"),
    ));
    let raw: serde_json::Value = serde_json::from_slice(
        &std::fs::read(std::env::var_os("SOP_NATIVE_TRAM_ERROR").expect("actual native receipt"))
            .unwrap(),
    )
    .unwrap();
    let reply = raw.get("reply").unwrap_or(&raw);
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let bins = Arc::new(
        crate::native_bins::Catalogue::decode(
            index.clone(),
            &ready(files.read("street-furniture.json")).unwrap(),
            &ready(files.read("lamps.bin.gz")).unwrap(),
        )
        .unwrap(),
    );
    let rows = reply["static_tram"]["layers"].as_array().unwrap();
    let build = |id: TileId| {
        let recorded = rows
            .iter()
            .find(|r| r["ticket"]["tile"] == serde_json::json!([id.0, id.1]));
        // t9545 predates the final worker publication. Rebuild that single
        // neighbour from the same survey at default spacing. Its generation
        // belongs only to this geometry test, never a live replay claim.
        let late = nerudova && id == TileId(47, 66);
        assert_eq!(recorded.is_none(), late, "receiver {id:?}");
        let row = recorded.unwrap_or(&serde_json::Value::Null);
        let mut b = ready(TileBytes::fetch(&files, &index, id))
            .unwrap()
            .with_source_ground()
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_static_tram_request(crate::static_tram::Request::Requested)
            .with_roof_clutter(true)
            .with_standing_request(crate::standing_trees::Request::Requested)
            .with_land_use_request(crate::land_use::Request::Requested)
            .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
            .with_ground_relief_request(crate::ground_relief::Request::Requested);
        let spacing = &row["render_spacing"];
        if !spacing.is_null() {
            b = b
                .with_ground_spacing(crate::ground_quality::Spacing {
                    fine: spacing["fine"].as_f64().unwrap(),
                    flat: spacing["flat"].as_f64().unwrap(),
                })
                .unwrap();
        }
        ready(b.fetch_shell(&files, &index, crate::building_shell::Request::Requested));
        ready(b.fetch_ground_relief(&files, &index));
        ready(b.fetch_traffic_signs(&files, &index, &sources, Default::default(), &|| false))
            .unwrap();
        let captured = row["r1_captured"] == true;
        if !captured {
            b = b.with_worker_budget(
                crate::tile_job::physics_budget::WorkerBudget::for_facade_cache(false),
            );
        }
        let p = if captured {
            b.build_r1(
                index.clone(),
                Some(sources.clone()),
                Some(bins.clone()),
                || false,
            )
        } else {
            b.build_with_sources_and_coverage_and_bins(
                index.clone(),
                Some(sources.clone()),
                &[],
                Some(bins.clone()),
                || false,
            )
        }
        .unwrap();
        if late {
            return (Ticket { tile: id, generation: 1 }, p);
        }
        assert_eq!(
            row["source_digest"],
            serde_json::to_value(p.source_digest).unwrap()
        );
        assert_eq!(
            row["stats"],
            serde_json::to_value(p.static_tram.as_ref().unwrap().as_ref().unwrap().stats).unwrap()
        );
        (
            Ticket {
                tile: id,
                generation: row["ticket"]["generation"].as_u64().unwrap(),
            },
            p,
        )
    };
    let home_id = if nerudova {
        [47, 67]
    } else {
        std::env::var("SOP_RAIL_HOME")
            .ok()
            .map(|s| serde_json::from_str::<[i32; 2]>(&s).unwrap())
            .unwrap_or([53, 58])
    };
    let home = build(TileId(home_id[0], home_id[1]));
    let source = Source::from_tram(
        home.0,
        &home.1,
        crate::static_tram::Kind::Rail,
        Limits::default(),
        &|| false,
    )
    .unwrap();
    let mut tiles = vec![home];
    if nerudova {
        assert_eq!(
            source.needed_tiles(),
            &[TileId(46, 67), TileId(47, 66), TileId(47, 67), TileId(48, 67)]
        );
    }
    for &id in source.needed_tiles() {
        if !tiles.iter().any(|(t, _)| t.tile == id) {
            tiles.push(build(id));
        }
    }
    let owners = source
        .needed_tiles()
        .iter()
        .map(|id| {
            let (ticket, tile) = tiles.iter().find(|(t, _)| t.tile == *id).unwrap();
            Ground::from_tile_with_source_proof(*ticket, tile).unwrap()
        })
        .collect::<Vec<_>>();
    let mut b = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for t in &source.triangles {
        for p in t {
            b[0] = b[0].min(p[0]);
            b[1] = b[1].min(p[2]);
            b[2] = b[2].max(p[0]);
            b[3] = b[3].max(p[2]);
        }
    }
    let bounds = Some([
        b[0].next_down(),
        b[1].next_down(),
        b[2].next_up(),
        b[3].next_up(),
    ]);
    if home_id==[50,57] {
        let index=super::super::GroundIndex::prepare_in_bounds_mode(&owners,Limits::default(),&||false,bounds,Some(&source.triangles),true).unwrap();
        let tri=source.triangles.iter().find(|t|t[0][0]==-4616.1962890625_f32&&t[0][2]==-1274.4625244140625_f32&&t[2][3]==0.125).expect("exact failed Source face");
        let mut candidates=Vec::with_capacity(32);
        index.query_page(tri.map(|p|p.map(f64::from)),None,&mut candidates,&||false).unwrap();
        let cut=*candidates.iter().find(|t|t.has_bore_source()).expect("actual cut receiver carries private cutter proof");
        let original=index.source(&cut).unwrap().unwrap();
        assert_eq!(original.map(|p|p.map(|v|(v as f32).to_bits())),cut.points.map(|p|p.map(|v|(v as f32).to_bits())));
        let mut changed=cut;changed.points[0][0]+=0.01;
        assert!(index.source(&changed).is_err(),"bore proof authenticates every final word");
        let mut foreign=cut;foreign.source_code^=1<<28;
        assert!(index.source(&foreign).is_err(),"bore order does not authorize another owner");
    }
    if home_id == [53, 58] {
        let a = super::super::GroundIndex::prepare_in_bounds(
            &owners,
            Limits::default(),
            &|| false,
            bounds,
            Some(&source.triangles),
        )
        .unwrap();
        let other = super::super::GroundIndex::prepare_in_bounds(
            &owners,
            Limits::default(),
            &|| false,
            bounds,
            Some(&source.triangles),
        )
        .unwrap();
        let mut candidates = Vec::with_capacity(32);
        a.query_page(
            source.triangles[1492].map(|p| p.map(f64::from)),
            None,
            &mut candidates,
            &|| false,
        )
        .unwrap();
        let t = candidates
            .iter()
            .find(|t| {
                a.refined_curb_partition(t)
                    .is_some_and(|p| p.2 == crate::physics_source::Kind::Kerb)
            })
            .unwrap();
        assert!(
            a.curb_feature(t).is_none(),
            "actual refined face carries no invented discrete ID"
        );
        let mut meter = Meter {
            limits: Limits::default(),
            work: 0,
            bytes: 0,
            cancelled: &|| false,
        };
        let mut cache = Cache::new(candidates.len(), &mut meter).unwrap();
        let before = meter.work;
        let expected = cache.partition(&a, t, &mut meter).unwrap();
        let cold = meter.work - before;
        let before = meter.work;
        assert_eq!(cache.partition(&a, t, &mut meter).unwrap(), expected);
        assert!(
            meter.work - before < cold,
            "same actual immutable layer proof reused"
        );
        assert_eq!(
            cache.partition(&other, t, &mut meter),
            Err(super::super::Error::Foreign)
        );
        let mut changed = *t;
        changed.points[0][0] += 0.01;
        assert_eq!(
            cache.partition(&a, &changed, &mut meter).unwrap(),
            expected,
            "layer eligibility is not face authority"
        );
        assert!(
            a.source(&changed).is_err(),
            "each actual XYZ face must still authenticate independently"
        );
    }
    eprintln!(
        "ACTUAL_NATIVE_INPUT source_faces={} source_bytes={} owners={}",
        source.triangles.len(),
        source.retained_bytes(),
        owners.len()
    );
    if nerudova || std::env::var_os("SOP_NATIVE_RASTER").is_some() {
        // Use the same metered cooperative continuation as the native worker.
        let projected = crate::facade_shade::prepare_tram_sliced(&source, &owners,
            1024 * 1024 - 2 * std::mem::size_of::<usize>(), &|| false, &|_| std::thread::yield_now());
        eprintln!("ACTUAL_RASTER {:?}", projected.as_ref().map(|p| (p.metrics(), p.retained_bytes(), p.stored_vertices(), p.draw_indices(), p.sources().len(), p.pieces().len(), p.receivers().len(), p.references().len(), p.patches.vertices().len(), p.patches.indices().len())));
        let p = projected.expect("complete real raster preparation and retained input caps");
        assert_eq!(p.sources(), source.triangles);
        assert_eq!(p.metrics().source_triangles, source.triangles.len());
        for piece in p.pieces() {
            assert!(piece.count > 0);
            let refs = &p.references()[piece.first as usize..(piece.first + piece.count) as usize];
            assert!(refs.windows(2).all(|ids| p.receivers()[ids[0] as usize].order < p.receivers()[ids[1] as usize].order));
            let t = p.source_piece(piece).unwrap();
            assert!(t.iter().flatten().all(|v| v.is_finite()));
        }
        assert!(matches!(crate::facade_shade::prepare_raster(&source, &[], Limits::default(), 1024 * 1024 - 16, &|| false), Err(super::super::Error::Foreign)));
        assert!(matches!(crate::facade_shade::prepare_raster(&source, &owners, Limits::default(), 1024 * 1024 - 16, &|| true), Err(super::super::Error::Cancelled)));
        let unproven=tiles.iter().map(|(ticket,tile)|Ground::from_tile(*ticket,tile).unwrap()).collect::<Vec<_>>();
        assert!(matches!(crate::facade_shade::prepare_raster(&source,&unproven,Limits::default(),1024*1024-16,&||false),Err(super::super::Error::Foreign)),"new native visibility API requires authenticated producer provenance");
        return;
    }
    let projected = prepare(&source, &owners, Limits::default(), &|| false);
    eprintln!(
        "ACTUAL_NATIVE_BANK {:?}",
        projected.as_ref().map(|p| (
            p.source_triangles,
            p.work,
            p.vertices().len(),
            p.indices().len()
        ))
    );
    let prepared = projected.expect("complete actual bank under unchanged preparation limits");
    let expanded = |p: &crate::facade_shade::Prepared| {
        p.indices().iter().fold(0xcbf29ce484222325u64, |h, &i| {
            let v = p.vertices()[i as usize];
            [
                v.position[0].to_bits(),
                v.position[1].to_bits(),
                v.position[2].to_bits(),
                v.alpha.to_bits(),
            ]
            .into_iter()
            .fold(h, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3))
        })
    };
    let expected = (
        expanded(&prepared),
        prepared.indices().len(),
        prepared.bounds(),
    );
    eprintln!(
        "ACTUAL_EXPANDED home={home_id:?} fingerprint={} triangles={} bounds={:?}",
        expected.0,
        expected.1 / 3,
        expected.2
    );
    let prior = match home_id {
        [52, 61] => Some(1173226019750391856_u64),
        [53, 61] => Some(14763754933032001334_u64),
        [54, 61] => Some(1535472375797542313_u64),
        _ => None,
    };
    if let Some(prior) = prior {
        assert_eq!(expected.0, prior, "original accepted expanded geometry");
    }
    let compact = crate::facade_shade::Retained::pack(prepared, Limits::default(), source.retained_bytes(), 1024 * 1024 - 2 * std::mem::size_of::<usize>(), &|| false).unwrap();
    compact.validate().unwrap();
    let mut vertices = vec![0; compact.vertex_count() * 16];
    compact.write_vertices(&mut vertices).unwrap();
    let mut fingerprint = 0xcbf29ce484222325u64;
    let mut decoded_indices = 0;
    for page in 0..compact.index_pages() {
        let range = compact.index_range(page).unwrap();
        let mut indices = vec![0; range.len() * 4];
        compact.write_index_page(page, &mut indices).unwrap();
        for word in indices.chunks_exact(4) {
            let index = u32::from_ne_bytes(word.try_into().unwrap()) as usize;
            for word in vertices[index * 16..index * 16 + 16].chunks_exact(4) {
                fingerprint = (fingerprint ^ u64::from(u32::from_ne_bytes(word.try_into().unwrap()))).wrapping_mul(0x100000001b3);
            }
            decoded_indices += 1;
        }
    }
    assert_eq!((fingerprint, decoded_indices, compact.bounds()), expected, "every original ordered position/alpha/index word survives actual retained encoding");
    eprintln!("ACTUAL_RETAINED work={} bytes={} vertices={} indices={}",compact.metrics.work,compact.retained_bytes(),compact.vertex_count(),compact.index_count());
    assert!(
        compact.retained_bytes() + 2 * std::mem::size_of::<usize>() <= 1024 * 1024,
        "unchanged Native tile auxiliary CPU cap"
    );
    let unproven = tiles
        .iter()
        .map(|(ticket, tile)| Ground::from_tile(*ticket, tile).unwrap())
        .collect::<Vec<_>>();
    assert!(
        matches!(
            prepare(&source, &unproven, Limits::default(), &|| false),
            Err(super::super::Error::Uncovered { .. })
        ),
        "missing original lineage must refuse"
    );
}

/// Every street rail square of a real map, prepared as the game does it. Prints one line
/// for each square and fails at the end. `SOP_RAIL_SQUARES` lists some as `30,66 33,55`.
#[test]
#[ignore = "needs a complete Prague map in SOP_ACTUAL_PRAHA"]
fn every_square_keeps_its_street_rails() {
    let files = Disk(PathBuf::from(std::env::var_os("SOP_ACTUAL_PRAHA").expect("actual Prague data")));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(TileSources::fetch(&files)).unwrap());
    let bins = Arc::new(crate::native_bins::Catalogue::decode(
        index.clone(),
        &ready(files.read("street-furniture.json")).unwrap(),
        &ready(files.read("lamps.bin.gz")).unwrap(),
    ).unwrap());
    let squares = std::env::var("SOP_RAIL_SQUARES").expect("squares to check");
    let squares = squares.split_whitespace().map(|s| {
        let (i, j) = s.split_once(',').expect("i,j");
        TileId(i.parse().unwrap(), j.parse().unwrap())
    }).collect::<Vec<_>>();
    let build = |id: TileId| {
        let mut input = ready(TileBytes::fetch(&files, &index, id)).unwrap()
            .with_source_ground()
            .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
            .with_static_tram_request(crate::static_tram::Request::Requested)
            .with_roof_clutter(true)
            .with_standing_request(crate::standing_trees::Request::Requested)
            .with_land_use_request(crate::land_use::Request::Requested)
            .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
            .with_ground_relief_request(crate::ground_relief::Request::Requested);
        ready(input.fetch_shell(&files, &index, crate::building_shell::Request::Requested));
        ready(input.fetch_ground_relief(&files, &index));
        ready(input.fetch_traffic_signs(&files, &index, &sources, Default::default(), &|| false)).unwrap();
        input.with_worker_budget(crate::tile_job::physics_budget::WorkerBudget::for_facade_cache(false))
            .build_with_sources_and_coverage_and_bins(index.clone(), Some(sources.clone()), &[], Some(bins.clone()), || false)
            .unwrap()
    };
    let check = |home: TileId| -> std::result::Result<String, String> {
        let ticket = |tile| Ticket { tile, generation: 1 };
        let first = build(home);
        let Ok(Some(bank)) = first.static_tram.as_ref().map(|b| b.as_deref()) else {
            return first.static_tram.as_ref().map(|_| "no trams".to_owned()).map_err(|e| format!("bank: {e}"));
        };
        let kind = crate::static_tram::Kind::Rail;
        let faces = bank.parts.iter().filter(|p| p.level == 0 && p.kind == kind).map(|p| p.indices.len() / 3).sum::<usize>();
        if faces == 0 { return Ok("no street rails".to_owned()); }
        let source = Source::from_tram(ticket(home), &first, kind, Limits::default(), &|| false)
            .map_err(|e| format!("{faces} faces: {e:?}"))?;
        let mut tiles = vec![(home, first)];
        for &id in source.needed_tiles() {
            if id != home { tiles.push((id, build(id))); }
        }
        let owners = source.needed_tiles().iter().map(|id| {
            let (_, tile) = tiles.iter().find(|(t, _)| t == id).unwrap();
            Ground::from_tile_with_source_proof(ticket(*id), tile).map_err(|e| format!("ground {id:?}: {e:?}"))
        }).collect::<std::result::Result<Vec<_>, _>>()?;
        let limit = crate::facade_shade::PROJECTION_BYTES - 2 * std::mem::size_of::<usize>();
        let rails = crate::facade_shade::prepare_tram_sliced(&source, &owners, limit, &|| false, &|_| {})
            .map_err(|e| format!("{faces} faces: {e:?}"))?;
        Ok(format!("{faces} faces, {} pieces, {} bytes, work {}", rails.pieces().len(), rails.retained_bytes(), rails.metrics().work))
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let failed = std::sync::atomic::AtomicUsize::new(0);
    let lanes = std::env::var("SOP_RAIL_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
    std::thread::scope(|scope| for _ in 0..lanes {
        scope.spawn(|| while let Some(&home) = squares.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
            let (word, text) = match check(home) {
                Ok(text) => ("ok", text),
                Err(text) => {
                    failed.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    ("FAIL", text)
                }
            };
            println!("RAILS {},{} {word} {text}", home.0, home.1);
        });
    });
    assert_eq!(failed.into_inner(), 0, "squares without their street rails");
}
