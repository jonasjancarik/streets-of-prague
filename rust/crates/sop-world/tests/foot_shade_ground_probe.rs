use anyhow::{Context, Result};
use sop_core::play::Ground;
use sop_world::{AssetSource, MapIndex, chunks::Chunk, streaming::TileId, tile_job::TileBytes};
use std::{path::PathBuf, sync::Arc};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(p)) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
fn immediate<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(v) => v,
        _ => panic!("file fixture unexpectedly pending"),
    }
}
fn hits(chunks: &[Chunk], p: [f64; 3]) -> Vec<serde_json::Value> {
    let mut hits = Vec::new();
    for (ci, c) in chunks.iter().enumerate() {
        if !c.visibility.visible(true, false) {
            continue;
        }
        for (ti, t) in c.indices.as_chunks::<3>().0.iter().enumerate() {
            let vs = t.map(|i| c.vertices[i as usize]);
            if vs.iter().any(|v| v.normal[1] < 0.9) {
                continue;
            }
            let [a, b, d] = vs.map(|v| v.position.map(f64::from));
            let cross = |a: [f64; 2], b: [f64; 2]| a[0] * b[1] - a[1] * b[0];
            let u = [b[0] - a[0], b[2] - a[2]];
            let v = [d[0] - a[0], d[2] - a[2]];
            let q = [p[0] - a[0], p[2] - a[2]];
            let den = cross(u, v);
            if den.abs() < 1e-10 {
                continue;
            }
            let x = cross(q, v) / den;
            let y = cross(u, q) / den;
            if x < -1e-6 || y < -1e-6 || x + y > 1. + 1e-6 {
                continue;
            }
            let h = a[1] + x * (b[1] - a[1]) + y * (d[1] - a[1]);
            if (h - p[1]).abs() > 2. {
                continue;
            }
            hits.push(serde_json::json!({"chunk":ci,"triangle":ti,"height":h,"shade_minus_render":p[1]-h,"colour":vs[0].color,"vertices":vs.map(|v|v.position)}));
        }
    }
    hits
}
#[test]
#[ignore = "actual authored shade versus native prepared ground preflight; needs SOP_FACADE_CACHE"]
fn authored_contact_and_actual_prepared_render_support() -> Result<()> {
    let data =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let cache = Files(
        std::env::var_os("SOP_FACADE_CACHE")
            .context("actual existing route cache")?
            .into(),
    );
    let index = Arc::new(MapIndex::decode(&std::fs::read(
        data.0.join("index.json"),
    )?)?);
    let mut reports = Vec::new();
    for captured in [false, true] {
        let mut bytes = immediate(TileBytes::fetch(&data, &index, TileId(2, 1)))?;
        immediate(bytes.fetch_facades(&cache, &data));
        let p = bytes.build_with_sources_and_coverage_and_bins_and_physics(
            index.clone(),
            None,
            &[],
            None,
            captured,
            || false,
        )?;
        assert!(p.facade_error.is_none(), "{:?}", p.facade_error);
        if captured {
            assert!(
                matches!(&p.physics, Ok(Some(_))),
                "{:?}",
                p.physics.as_ref().err()
            );
        }
        let f = p.facades.as_ref().context("actual source facade owner")?;
        let mut nearest = None;
        for g in f.groups() {
            for &t in g.facade.complete().foot_shades() {
                let mid: [f64; 3] =
                    std::array::from_fn(|i| t.iter().map(|p| f64::from(p[i]) / 3.).sum());
                let d = (mid[0] - 2.7).hypot(mid[2] - 184.);
                if nearest.as_ref().is_none_or(|(old, _)| d < *old) {
                    nearest = Some((d, t));
                }
            }
        }
        let (_, t) = nearest.context("authored ground shade")?;
        let samples = t
            .map(|q| q[..3].try_into().unwrap())
            .into_iter()
            .chain([std::array::from_fn(|i| t.iter().map(|p| p[i] / 3.).sum())]);
        let mut rows = Vec::new();
        for p0 in samples {
            let p0: [f32; 3] = p0;
            let point = p0.map(f64::from);
            assert!(p.world.ready(point[0], -point[2]));
            let render = hits(&p.chunks, point);
            assert!(
                !render.is_empty(),
                "no actual rendered surface at shade {point:?}"
            );
            rows.push(serde_json::json!({"point":point,"render":render,"support":p.world.height(point[0],-point[2]),"terrain_support":p.world.terrain_height(point[0],-point[2]),"source_alpha":t.map(|v|v[3])}));
        }
        let chunk_bytes = p.chunks.iter().map(Chunk::retained_bytes).sum::<usize>()
            + p.chunks.capacity() * std::mem::size_of::<Chunk>()
            + std::mem::size_of::<Vec<Chunk>>()
            + 2 * std::mem::size_of::<usize>();
        assert_eq!(p.ground_chunks_pin_bytes(), chunk_bytes);
        assert!(p.ground_world_pin_bytes() > 0);
        assert!(p.ground_world_pin_bytes() + chunk_bytes < p.cpu_budget_bytes);
        reports.push(serde_json::json!({"r1_capture_requested":captured,"physics_error":p.physics.as_ref().err(),"source_digest":p.source_digest,"samples":rows,
            "world_pin_bytes":p.ground_world_pin_bytes(),"chunks_pin_bytes":chunk_bytes,"resident_bytes":p.cpu_budget_bytes}));
        // A worker keeps exactly the original arrays, independently of residency.
        let pinned = Arc::clone(&p.chunks);
        assert!(Arc::ptr_eq(&pinned, &p.chunks));
        let chunk_weak = Arc::downgrade(&p.chunks);
        let world_weak = Arc::downgrade(&p.world);
        let original_vertices = p.chunks[0].vertices.as_ptr();
        drop(p);
        assert!(world_weak.upgrade().is_none());
        assert_eq!(pinned[0].vertices.as_ptr(), original_vertices);
        assert!(chunk_weak.upgrade().is_some());
        drop(pinned);
        assert!(chunk_weak.upgrade().is_none());
    }
    let report = serde_json::to_string_pretty(&reports)?;
    println!("{report}");
    if let Some(path) = std::env::var_os("SOP_FOOT_SHADE_REPORT") {
        std::fs::write(path, report)?;
    }
    Ok(())
}
#[test]
#[ignore = "actual approved FootShade footprint/cohort/resource preflight; needs SOP_FACADE_CACHE"]
fn actual_footprint_cohort_and_index_fit() -> Result<()> {
    use sop_world::facade_shade::{self, Ground, GroundIndex, Limits};
    use sop_world::streaming::Ticket;
    let tile = match std::env::var("SOP_FOOT_SHADE_TILE").as_deref() {
        Ok("2_2") => TileId(2, 2),
        _ => TileId(2, 1),
    };
    let foreign = if tile == TileId(2, 1) {
        TileId(2, 2)
    } else {
        TileId(2, 1)
    };
    let data =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let cache = Files(
        std::env::var_os("SOP_FACADE_CACHE")
            .context("route cache")?
            .into(),
    );
    let index = Arc::new(MapIndex::decode(&std::fs::read(
        data.0.join("index.json"),
    )?)?);
    let capture = std::env::var("SOP_FOOT_SHADE_PROFILE").map_or(true, |v| v != "ordinary");
    let mut bytes = immediate(TileBytes::fetch(&data, &index, tile))?;
    immediate(bytes.fetch_facades(&cache, &data));
    let home = bytes.build_with_sources_and_coverage_and_bins_and_physics(
        index.clone(),
        None,
        &[],
        None,
        capture,
        || false,
    )?;
    let facade = home.facades.as_ref().context("actual facade")?.clone();
    let needed = facade_shade::needed_tiles(&index, &facade, Limits::default())
        .context("actual needed cohort")?;
    eprintln!("needed ground cohort {needed:?}");
    let mut tiles = vec![home];
    for &needed_tile in &needed {
        if needed_tile == tile {
            continue;
        }
        let mut bytes = immediate(TileBytes::fetch(&data, &index, needed_tile))?;
        immediate(bytes.fetch_facades(&cache, &data));
        tiles.push(bytes.build_with_sources_and_coverage_and_bins_and_physics(
            index.clone(),
            None,
            &[],
            None,
            capture,
            || false,
        )?);
    }
    let grounds = tiles
        .iter()
        .map(|p| {
            let m = &p.world.tiles[0].metadata;
            Ground::from_tile(
                Ticket {
                    tile: TileId(m.i, m.j),
                    generation: 1,
                },
                p,
            )
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let pin = grounds.iter().map(Ground::pin_bytes).sum::<usize>();
    let resident = tiles.iter().map(|p| p.cpu_budget_bytes).sum::<usize>();
    eprintln!(
        "actual marked ground faces {}",
        tiles
            .iter()
            .flat_map(|p| p.chunks.iter())
            .filter(|c| c.role.ground_level() == Some(0))
            .map(|c| c.indices.len() / 3)
            .sum::<usize>()
    );
    let indexed = GroundIndex::prepare(&grounds, Limits::default(), &|| false)
        .context("actual ground index")?;
    eprintln!(
        "actual ground index bytes={} triangles={} work={}",
        indexed.retained_bytes(),
        indexed.triangles(),
        indexed.work()
    );
    // Independent recurrence follows the unchanged median split and leaf rule.
    // Check this actual tree and its exact paid allocation, not a synthetic world.
    fn nodes(n: usize) -> usize {
        if n <= 8 {
            1
        } else {
            1 + nodes(n / 2) + nodes(n - n / 2)
        }
    }
    assert_eq!(
        indexed.tree_nodes(),
        (nodes(indexed.triangles()), nodes(indexed.triangles()))
    );
    let tight = Limits {
        bytes: indexed.retained_bytes() - 1,
        ..Limits::default()
    };
    assert!(matches!(
        GroundIndex::prepare(&grounds, tight, &|| false),
        Err(facade_shade::Error::Limit)
    ));
    let source = facade_shade::Source::from_tile(
        Ticket {
            tile,
            generation: 1,
        },
        &tiles[0],
        Limits::default(),
        &|| false,
    )?;
    assert_eq!(source.needed_tiles(), needed);
    assert!(source.matches(&tiles[0]));
    assert!(matches!(
        facade_shade::Source::from_tile(
            Ticket {
                tile: foreign,
                generation: 1
            },
            &tiles[0],
            Limits::default(),
            &|| false
        ),
        Err(facade_shade::Error::Foreign)
    ));
    assert!(matches!(
        facade_shade::Source::from_tile(
            Ticket {
                tile,
                generation: 1
            },
            &tiles[0],
            Limits {
                bytes: 1,
                ..Limits::default()
            },
            &|| false
        ),
        Err(facade_shade::Error::Limit)
    ));
    if tile==TileId(2,2){
        let face=facade_shade::source_triangles(&facade).nth(279).context("actual retained Source face280")?.map(|p|p.map(f64::from));
        let mut page=Vec::with_capacity(Limits::default().local_candidates);let mut after=None;let mut count=0;let mut pages=0;let mut work=0;let mut first=None;let mut last=None;let mut order_hash=0xcbf29ce484222325_u64;
        loop{let(w,more)=indexed.query_page(face,after,&mut page,&||false)?;work+=w;pages+=1;assert!(!more||!page.is_empty());assert!(page.windows(2).all(|p|p[0].order<p[1].order));
            for t in &page{assert!(after.is_none_or(|a|t.order>a));first=first.or(Some(t.order));last=Some(t.order);for byte in t.order.to_le_bytes(){order_hash=(order_hash^u64::from(byte)).wrapping_mul(0x100000001b3);}count+=1;}
            after=page.last().map(|t|t.order);if !more{break;}
        }
        eprintln!("actual Source face280={face:?} exact_positive_area_candidates={count} pages32={pages} first={first:?} last={last:?} ordered_hash={order_hash:016x} diagnostic_query_work={work} winner_bytes={} stamp_stack_bytes={}",(512+1)*std::mem::size_of::<facade_shade::GroundTriangle>(),std::mem::size_of::<[usize;513]>());
    }
    let projected = match facade_shade::prepare(&source, &grounds, Limits::default(), &|| false) {
        Ok(p)=>p,
        Err(error)=>{
            if let facade_shade::Error::AmbiguousDetail{stage,face,orders,range}=error {
                eprintln!("actual strict shade refusal stage={stage} face={face} ground_orders={orders:?} range={range:?} source={:?}",face.checked_sub(1).and_then(|i|facade_shade::source_triangles(&facade).nth(i)));
                if stage=="plane crossing" {
                    // Read ONLY the already accepted actual owners in the exact
                    // index scan order. No alternate mesh/projection is built.
                    let mut order=0u32;
                    for tile in &tiles {
                        for (chunk,c) in tile.chunks.iter().enumerate().filter(|(_,c)|c.role.ground_level()==Some(0)&&c.visibility.visible(true,false)) {
                            for (first,t) in c.indices.as_chunks::<3>().0.iter().enumerate() {
                                let points=t.map(|i|c.vertices[i as usize].position.map(f64::from));
                                let [a,b,c0]=points;
                                if ((b[0]-a[0])*(c0[2]-a[2])-(b[2]-a[2])*(c0[0]-a[0])).abs()<=1e-14 { continue; }
                                if orders.contains(&order) {
                                    let m=&tile.world.tiles[0].metadata;
                                    eprintln!("actual crossing ground order={order} tile={:?} chunk={chunk} first={first} role={:?} points={points:?}",TileId(m.i,m.j),c.role);
                                }
                                order+=1;
                            }
                        }
                    }
                }
            }
            return Err(anyhow::Error::new(error).context("actual full decal"));
        }
    };
    eprintln!(
        "actual decal vertices={} bytes={} work={}",
        projected.vertices().len(),
        projected.retained_bytes(),
        projected.work
    );
    let report = serde_json::json!({"r1_capture_requested":capture,"needed":needed,"resident_bytes":resident,"worker_pin_bytes":pin,"worker_scratch_cap":Limits::default().bytes,"actual_preparation_bytes":projected.preparation_bytes,"index_bytes":indexed.retained_bytes(),"ground_triangles":indexed.triangles(),"index_work":indexed.work(),"tree_nodes":indexed.tree_nodes(),"total_work":projected.work,"max_candidates":projected.max_candidates,"authored_faces":projected.source_triangles,"subfaces":projected.subfaces,"plane_crossings":projected.plane_crossings,"streamed_faces":projected.streamed_faces,"streamed_candidates":projected.streamed_candidates,"max_streamed_candidates":projected.max_streamed_candidates,"source_area":projected.source_area,"covered_area":projected.covered_area,"quantized_cells":projected.quantized_cells,"quantized_area":projected.quantized_area,"collapsed_cells":projected.collapsed_cells,"collapsed_area":projected.collapsed_area,"max_quantized_width":projected.max_quantized_width,"max_quantized_ulp":projected.max_quantized_ulp,"output_vertices":projected.vertices().len(),"output_retained_bytes":projected.retained_bytes()});
    println!("{report:#}");
    if let Some(path) = std::env::var_os("SOP_SHADE_COHORT_REPORT") {
        std::fs::write(path, serde_json::to_string_pretty(&report)?)?;
    }
    assert!(resident + pin + Limits::default().bytes < 768 * 1024 * 1024);
    Ok(())
}
