//! One actual-data resource probe before adopting the optional paired override.
use super::*;
use crate::{AssetSource, MapIndex, tile_job::TileBytes};
use std::{
    future::Future,
    path::PathBuf,
    task::{Context as TaskContext, Poll, Waker},
};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
        match std::fs::read(self.0.join(p)) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        _ => panic!("immediate actual input"),
    }
}
#[test]
#[ignore = "actual Prague complete water packets in Source-ground and R1 profiles; no game/GPU"]
fn actual_praha_water_packets_fit_original_envelope() -> Result<()> {
    actual_praha_water_packets(false)
}
#[test]
#[cfg(not(target_arch="wasm32"))]
#[ignore = "same three actual Prague water packets with full Native constructor and default None spacing; no game/GPU"]
fn actual_praha_native_default_water_packets_fit_original_envelope() -> Result<()> {
    actual_praha_water_packets(true)
}
#[test]
#[cfg(not(target_arch = "wasm32"))]
#[ignore = "requires SOP_TEST_PRAHA_DATA with the beta survey"]
fn beta_tram_water_page_at_52_62() -> Result<()> {
    beta_water_page(TileId(52, 62), false)
}
#[test]
#[cfg(not(target_arch = "wasm32"))]
#[ignore = "requires SOP_TEST_PRAHA_DATA with the beta survey"]
fn beta_tram_water_page_at_52_66() -> Result<()> {
    beta_water_page(TileId(52, 66), false)?;
    beta_water_page(TileId(52, 66), true)
}
#[cfg(not(target_arch = "wasm32"))]
fn beta_water_page(tile: TileId, capture: bool) -> Result<()> {
    let files = Files(PathBuf::from(std::env::var_os("SOP_TEST_PRAHA_DATA").context("beta data path")?));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
    let mut input = ready(TileBytes::fetch(&files, &index, tile))?
        .with_source_ground()
        .with_ground_spacing(crate::ground_quality::Spacing { fine: 4., flat: 8. })?
        .with_roof_clutter(false)
        .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
        .with_ground_relief_request(crate::ground_relief::Request::Requested)
        .with_worker_budget(crate::tile_job::physics_budget::WorkerBudget::for_facade_cache(false));
    ready(input.fetch_shell(&files, &index, crate::building_shell::Request::Requested));
    if sources.traffic_sign_source().is_some() {
        ready(input.fetch_traffic_signs(&files, &index, &sources, Default::default(), &||false))?;
    }
    ready(input.fetch_ground_relief(&files, &index));
    let p = if capture {
        let packet = input.build_r1(index, Some(sources), None, ||false)?;
        assert!(packet.physics.as_ref().unwrap().is_some());
        packet
    } else {
        input.build_with_sources_and_coverage_and_bins(index, Some(sources), &[], None, ||false)?
    };
    let prepare = |cancel: bool| weir::prepare_native(&p.world, &p.chunks, p.source_digest,
        Budget { preparation_bytes: PREPARATION_BYTES, retained_bytes: PAIR_LIMIT }, &||cancel);
    let bank = prepare(false)?;
    let faces = p.chunks.iter().filter(|c| c.role == crate::render_roles::Role::GroundBase)
        .map(|c| c.indices.len() / 3).sum::<usize>();
    if tile == TileId(52, 66) { assert!(faces > 131072); }
    eprintln!("{tile:?} capture {capture} faces {faces} water work {} peak {} retained {}",
        bank.stats.work, bank.stats.preparation_peak, bank.retained_bytes());
    assert!(bank.stats.work <= 2 * weir::WORK);
    assert!(bank.pair.is_some() && bank.matches_chunks(&Arc::downgrade(&p.chunks)));
    assert!(bank.retained_bytes() <= PAIR_LIMIT && bank.stats.preparation_peak <= PREPARATION_BYTES);
    assert!(prepare(true).is_err());
    Ok(())
}

fn actual_praha_water_packets(native:bool) -> Result<()> {
    let files = Files(PathBuf::from(std::env::var_os("SOP_TEST_PRAHA_DATA").context("actual Prague data path")?));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
    let catalogue = Arc::new(crate::native_bins::Catalogue::decode(index.clone(), &ready(files.read("street-furniture.json"))?, &ready(files.read("lamps.bin.gz"))?)?);
    let receipt=std::env::var_os("SOP_WATER_NATIVE_RECEIPT").map(|path|->Result<serde_json::Value>{Ok(serde_json::from_slice(&std::fs::read(path)?)?)}).transpose()?;
    let reply=receipt.as_ref().map(|r|r.get("reply").unwrap_or(r));
    let exact=reply.map(|r|->Result<&serde_json::Value>{
        let error=r["mapped_water"]["cpu"]["tiles"].as_array().context("actual water rows")?.iter().find(|r|!r["error"].is_null()).context("actual failed water tile")?;
        r["static_tram"]["layers"].as_array().context("actual render input rows")?.iter().find(|r|r["ticket"]["tile"]==error["ticket"]["tile"]).context("actual water render input")
    }).transpose()?;
    let cases=if let Some(row)=exact {let id:[i32;2]=serde_json::from_value(row["ticket"]["tile"].clone())?;vec![(TileId(id[0],id[1]),row["r1_captured"]==true)]}
        else {[TileId(53,61),TileId(53,59),TileId(50,61)].into_iter().flat_map(|id|[false,true].map(|captured|(id,captured))).collect()};
    for (id,captured) in cases {
        let input = ready(TileBytes::fetch(&files,&index,id))?
            .with_standing_request(crate::standing_trees::Request::Requested)
            .with_land_use_request(crate::land_use::Request::Requested)
            .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
            .with_static_tram_request(crate::static_tram::Request::Requested);
        let mut input=if native {
            #[cfg(target_arch="wasm32")]
            { anyhow::bail!("Native water constructor is unavailable on wasm32"); }
            #[cfg(not(target_arch="wasm32"))]
            {
            let mut input=input.with_source_ground().with_roof_clutter(true)
                .with_ground_work(crate::ground_work::Profile::NativeFullCityCache49)
                .with_ground_relief_request(crate::ground_relief::Request::Requested);
            ready(input.fetch_shell(&files,&index,crate::building_shell::Request::Requested));
            if sources.traffic_sign_source().is_some(){ready(input.fetch_traffic_signs(&files,&index,&sources,Default::default(),&||false))?;}
            ready(input.fetch_ground_relief(&files,&index));
            if captured||sources.traffic_sign_source().is_some(){input=input.with_worker_budget(crate::tile_job::physics_budget::WorkerBudget::for_facade_cache(false));}
            input
            }
        }else{input.with_ground_spacing(crate::ground_quality::Spacing::default())?};
        if let Some(row)=exact && !row["render_spacing"].is_null(){input=input.with_ground_spacing(crate::ground_quality::Spacing{fine:row["render_spacing"]["fine"].as_f64().context("actual fine spacing")?,flat:row["render_spacing"]["flat"].as_f64().context("actual flat spacing")?})?;}
        let p=if captured {input.build_r1(index.clone(),Some(sources.clone()),Some(catalogue.clone()),||false)?}
            else {input.build_with_sources_and_coverage_and_bins(index.clone(),Some(sources.clone()),&[],Some(catalogue.clone()),||false)?};
        if native {
            assert!(p.world.source_ground&&(exact.is_some()||p.world.render_spacing.is_none())&&p.world.render_roof_clutter&&p.shell_requested);
            if let Some(row)=exact {assert_eq!(row["source_digest"],serde_json::to_value(p.source_digest)?);assert_eq!(row["stats"],serde_json::to_value(p.static_tram.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().context("actual tram Source bank")?.stats)?);}
            assert_eq!(p.world.standing_request,crate::standing_trees::Request::Requested);
            assert_eq!(p.world.land_use_request,crate::land_use::Request::Requested);
            assert_eq!(p.world.mapped_fences_request,crate::mapped_fences::Request::Requested);
            assert_eq!(p.world.static_tram_request,crate::static_tram::Request::Requested);
            assert!(p.world.render_ground_layers().is_some());
            assert!(p.world.road_markings.requested&&p.world.road_paint.requested);
            assert!(p.ground_relief.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.is_some());
        }
        assert_eq!(p.physics.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.is_some(),captured);
        let mut roles=std::collections::BTreeMap::new();
        for c in p.chunks.iter().filter(|c|c.role.ground_level()==Some(0)&&c.visibility.visible(true,false)) {
            let row=roles.entry(c.role).or_insert((0usize,0usize,0usize));row.0+=1;row.1+=c.vertices.len();row.2+=c.indices.len()/3;
        }
        eprintln!("WATER_PRAHA_INPUT native={native} tile={id:?} captured={captured} spacing={:?} packet={} source_digest={:02x?} roles={roles:?} paved={:?} markings={:?} road_paint={:?}",p.world.render_spacing,p.cpu_budget_bytes,p.source_digest,p.world.paved,p.world.road_markings,p.world.road_paint);
        let d=&p.world.tiles[0].metadata;let [x0,y0,x1,y1]=d.r#box;
        let samples=[[x0,y0],[x1,y1],[(x0+x1)/2.,(y0+y1)/2.]];
        let support=samples.map(|q|p.world.ground(q[0],q[1]).to_bits());
        let bank=super::weir::prepare(&p.world,&p.chunks,p.source_digest,Budget{preparation_bytes:PREPARATION_BYTES,retained_bytes:OUTPUT_BYTES},&||false).with_context(||format!("actual water {id:?} captured={captured}"))?;
        bank.check(&p.world,p.source_digest)?;
        let pair=bank.pair().context("actual complete water pair")?;
        assert!(pair.matches(&Arc::downgrade(&p.chunks)));
        assert!(bank.retained_bytes()<=OUTPUT_BYTES&&bank.stats.preparation_peak<=PREPARATION_BYTES&&bank.stats.work<=super::weir::WORK);
        assert_eq!(pair.kept.capacity(),pair.kept.len());assert_eq!(pair.boundary.capacity(),pair.boundary.len());assert_eq!(bank.parts.capacity(),bank.parts.len());
        for part in bank.parts.iter().chain(std::iter::once(&pair.base)){
            assert!(part.indices.len().is_multiple_of(3)&&part.indices.iter().all(|i|(i as usize)<part.vertices.len()));
            assert!(part.indices.bytes().len().is_multiple_of(4));
        }
        for row in &pair.boundary{assert!(row.indices.iter().all(|i|(i as usize)<row.vertices.len()));}
        assert_eq!(samples.map(|q|p.world.ground(q[0],q[1]).to_bits()),support);
        if id==TileId(53,61)&&!captured{
            assert!(super::weir::prepare(&p.world,&p.chunks,p.source_digest,Budget{preparation_bytes:PREPARATION_BYTES,retained_bytes:bank.retained_bytes()-1},&||false).is_err());
            assert!(super::weir::prepare(&p.world,&p.chunks,p.source_digest,Budget{preparation_bytes:PREPARATION_BYTES,retained_bytes:OUTPUT_BYTES},&||true).is_err());
        }
        eprintln!("WATER_PRAHA native={native} tile={id:?} captured={captured} output={} gpu={} part_rows={} kept_rows={} boundary_rows={} pair={:?} stats={:?}",bank.retained_bytes(),bank.gpu_bytes(),bank.parts.len(),pair.kept.len(),pair.boundary.len(),pair.stats,bank.stats);
    }
    Ok(())
}
#[test]
#[ignore = "actual water family packet/paired coverage and real profile bounds; no game/GPU"]
fn actual_weir_pair_credit() -> Result<()> {
    let files = Files(std::env::var_os("SOP_TEST_WATER_DATA").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now")));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
    let fine = std::env::var_os("SOP_R1_FACADE_CACHE").map(|p| Files(PathBuf::from(p)));
    let catalogue = Arc::new(crate::native_bins::Catalogue::decode(
        index.clone(),
        &ready(files.read("street-furniture.json"))?,
        &ready(files.read("lamps.bin.gz"))?,
    )?);
    let rows = std::fs::read_dir(files.0.join("tiles"))?
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let p = e.path();
            if p.extension()?.to_str()? != "json" {
                return None;
            }
            let s = p.file_stem()?.to_str()?;
            let (i, j) = s.split_once('_')?;
            Some(TileId(i.parse().ok()?, j.parse().ok()?))
        })
        .collect::<Vec<_>>();
    ensure!(rows.len() <= 49, "actual small map bound");
    let mut admitted = 0;
    for id in rows {
        let raw = ready(files.read(&format!("tiles/{}_{}.json", id.0, id.1)))?;
        let d: serde_json::Value = serde_json::from_slice(&raw)?;
        if d["areas"]["water"].as_array().is_none_or(Vec::is_empty) {
            continue;
        }
        for captured in [false, true] {
            if captured && id != TileId(2, 1) && id != TileId(2, 2) {
                continue;
            }
            let mut input = ready(TileBytes::fetch(&files, &index, id))?
                .with_standing_request(crate::standing_trees::Request::Requested)
                .with_land_use_request(crate::land_use::Request::Requested)
                .with_mapped_fences_request(crate::mapped_fences::Request::Requested)
                .with_static_tram_request(crate::static_tram::Request::Requested);
            if (id == TileId(2, 1) || id == TileId(2, 2))
                && let Some(f) = &fine
            {
                ready(input.fetch_facades(f, &files));
            }
            let p = if captured {
                input.build_r1(
                    index.clone(),
                    Some(sources.clone()),
                    Some(catalogue.clone()),
                    || false,
                )?
            } else {
                input.build_with_sources_and_coverage_and_bins(
                    index.clone(),
                    Some(sources.clone()),
                    &[],
                    Some(catalogue.clone()),
                    || false,
                )?
            };
            let world = Arc::downgrade(&p.world);
            let chunks = Arc::downgrade(&p.chunks);
            eprintln!(
                "WATER_PAIR_INPUT tile={id:?} captured={captured} fine={} ground_triangles={}",
                p.world.water_refinement(),
                p.chunks
                    .iter()
                    .filter(|c| c.role == crate::render_roles::Role::GroundBase)
                    .map(|c| c.indices.len() / 3)
                    .sum::<usize>()
            );
            let result = super::weir::prepare(
                &p.world,
                &p.chunks,
                p.source_digest,
                Budget {
                    preparation_bytes: PREPARATION_BYTES,
                    retained_bytes: OUTPUT_BYTES,
                },
                &|| false,
            );
            match result {
                Ok(bank) => {
                    let pair = bank.pair().context("complete pair")?;
                    ensure!(pair.matches(&chunks), "exact actual chunk owner");
                    bank.check(&p.world, p.source_digest)?;
                    if id == TileId(3, 3) {
                        assert_eq!(
                            (pair.stats.full_base_vertices, pair.stats.full_base_indices),
                            (5538, 27516)
                        );
                    }
                    eprintln!(
                        "WATER_ACTUAL_PAIR {}",
                        serde_json::json!({"tile":[id.0,id.1],"captured":captured,"base_packet":p.cpu_budget_bytes,"aux":bank.retained_bytes(),"gpu":bank.gpu_bytes(),"work":bank.stats.work,"peak":bank.stats.preparation_peak,"pair":pair.stats,"source_labels":p.world.tiles[0].grid.labels.is_some()})
                    );
                    assert!(
                        bank.retained_bytes() <= OUTPUT_BYTES
                            && bank.stats.work <= super::weir::WORK
                            && bank.stats.preparation_peak <= PREPARATION_BYTES
                    );
                    if id == TileId(2, 1) || id == TileId(2, 2) {
                        assert!(
                            super::weir::prepare(
                                &p.world,
                                &p.chunks,
                                p.source_digest,
                                Budget {
                                    preparation_bytes: 1,
                                    retained_bytes: 1
                                },
                                &|| false
                            )
                            .is_err()
                        );
                        assert!(
                            super::weir::prepare(
                                &p.world,
                                &p.chunks,
                                p.source_digest,
                                Budget {
                                    preparation_bytes: PREPARATION_BYTES,
                                    retained_bytes: OUTPUT_BYTES
                                },
                                &|| true
                            )
                            .is_err()
                        );
                    }
                    if id == TileId(4, 0) {
                        let w = &p.world;
                        let start = [515., -452.];
                        let mut pts = vec![start];
                        for d in [[1., 0.], [-1., 0.], [0., 1.], [0., -1.]] {
                            pts.push([start[0] + d[0], start[1] + d[1]]);
                        }
                        // Conservative union of constructor origin and actual
                        // Source centre shift, plus original Hatch corners.
                        for x in [512.125, 513., 513.875] {
                            for y in [-448.95, -447., -445.62, -443.67] {
                                pts.push([x, y]);
                            }
                        }
                        for q in &pts {
                            ensure!(
                                w.ground(q[0], q[1]).is_finite()
                                    && !w.blocked(q[0], q[1])
                                    && w.cell_at(q[0], q[1], 0, 0.) == 0
                                    && w.water_at(q[0], q[1]) == Some(false),
                                "weir genuine cold Foot/Hatch unsupported: {q:?}"
                            );
                        }
                        eprintln!(
                            "WATER_WEIR_APPROACH start={start:?} actual_support_samples={} qualified=true",
                            pts.len()
                        );
                    }
                    if !captured {
                        admitted += 1;
                    }
                    drop(p);
                    assert!(world.upgrade().is_none() && chunks.upgrade().is_none());
                }
                Err(error) => {
                    eprintln!("WATER_PAIR_REFUSED tile={id:?} captured={captured} error={error:#}");
                    if id == TileId(2, 1)
                        || id == TileId(2, 2)
                        || id == TileId(3, 3)
                        || id == TileId(4, 0)
                        || id == TileId(4, 3)
                    {
                        return Err(error);
                    }
                }
            }
        }
    }
    assert_eq!(admitted, 21, "complete actual small-map water family");
    eprintln!("WATER_PAIR_ADMITTED actual_normal_tiles={admitted}");
    Ok(())
}

/// Exact consumer/spacing of the accepted ColdHalf riverbank failure. This does
/// not request an R1 capture or substitute the default ground recipe.
#[test]
#[ignore = "actual ColdHalf Ujezd4_0 complete paired bank/integrity; no game/GPU"]
fn actual_cold_half_weir_pair_4_0() -> Result<()> {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
    let spacing = crate::ground_quality::Spacing { fine: 2., flat: 8. };
    let mut input =
        ready(TileBytes::fetch(&files, &index, TileId(4, 0)))?.with_ground_spacing(spacing)?;
    ready(input.fetch_shell(&files, &index, crate::building_shell::Request::Requested));
    let p =
        input
            .build_with_sources_and_coverage_and_bins(index, Some(sources), &[], None, || false)?;
    assert!(p.world.source_ground);
    // Actual Source4_0 now includes the no-IPR Mánes building omitted by the
    // old water-only capture. No landmark manifest/model was supplied here:
    // tiles.ts therefore keeps its ordinary buildBuildings fallback, not an
    // empty water footprint. Source's genuine water predicate makes it afloat.
    let building=p.world.tiles[0].metadata.buildings.iter().find(|b|b.id=="way/7649964").context("actual Mánes Source row")?;
    assert!(building.no_ipr&&building.own&&building.name.as_deref()==Some("Mánes"));
    let ring=&building.rings[0];let water=&p.world.tiles[0].metadata.areas["water"];
    let wet=|x,y|water.iter().any(|poly|crate::bounded::in_polygon(poly,x,y));
    let centre=ring.iter().fold([0.,0.],|sum,p|[sum[0]+p[0]/ring.len() as f64,sum[1]+p[1]/ring.len() as f64]);
    assert!(wet(centre[0],centre[1]));assert_eq!(ring.iter().filter(|p|wet(p[0],p[1])).count(),12);assert_eq!(ring.len(),19);
    let base=ring.iter().map(|point|p.world.capture_height(point[0],point[1])).fold(f64::INFINITY,f64::min);
    assert_eq!(base.to_bits(),5.699999809265137_f64.to_bits(),"actual Source minimum-footprint ground");
    let top=(f64::from(4.2_f32)+base) as f32;
    assert_eq!(top.to_bits(),9.899999618530273_f32.to_bits());
    let osm=p.world.osm_buildings.as_ref().context("complete real OSM fallback")?;
    assert_eq!((osm.stats.built,osm.stats.triangles,osm.body_vertices),(3,99,297));
    // Source emits the genuine metadata-order Mánes row first: nineteen wall
    // edges (38 triangles), then its seventeen roof triangles. Check all of
    // them, not only a flat roof or aggregate packet count.
    let manes=&osm.vertices[..55*3];
    // Executed unmodified TS buildBuildings plus tileWorker Float32/base lift:
    // ordered position/normal/color/drapeUv words cover triangle winding and
    // every original44B attribute, rather than only an aggregate face census.
    assert_eq!(crate::asset_hash::sha256(bytemuck::cast_slice(manes)),[0x56,0x4b,0x4f,0x05,0xff,0x7a,0xee,0x00,0x2b,0x6d,0x39,0x41,0x49,0xb3,0xc6,0xb9,0xc1,0x91,0x3c,0xc8,0xf9,0xdf,0x05,0xcb,0xaf,0x5a,0x1f,0x1a,0xff,0x27,0x49,0xeb],"actual Source Mánes ordered world-space triangles/attributes");
    assert_eq!(manes.as_chunks::<3>().0.iter().filter(|tri|tri.iter().all(|v|v.normal[1]>0.99)).count(),17);
    assert_eq!(manes.as_chunks::<3>().0.iter().filter(|tri|tri.iter().all(|v|v.normal[1]==0.)).count(),38);
    assert_eq!(manes.iter().map(|v|v.position[1]).fold(f32::INFINITY,f32::min).to_bits(),(base as f32).to_bits());
    assert_eq!(manes.iter().map(|v|v.position[1]).fold(f32::NEG_INFINITY,f32::max).to_bits(),top.to_bits());
    assert_eq!(manes.iter().map(|v|v.position[0]).fold(f32::INFINITY,f32::min),444.11_f32);
    assert_eq!(manes.iter().map(|v|v.position[0]).fold(f32::NEG_INFINITY,f32::max),511.11_f32);
    eprintln!("WATER_MANES_SOURCE_FALLBACK {}",serde_json::json!({"id":building.id,"walls":38,"roof":17,"base":base,"top":top,"landmark_replacement":p.world.landmarks.excludes_house(2),"source_manifest_input":"same actual TileSources; no fabricated model"}));
    assert_eq!(p.world.render_spacing, Some(spacing));
    assert!(p.physics.as_ref().is_ok_and(Option::is_none));
    assert_eq!(
        p.source_digest,
        [
            242, 134, 27, 101, 186, 36, 173, 93, 17, 234, 135, 71, 42, 74, 213, 14, 159, 32, 125,
            58, 98, 254, 133, 32, 186, 229, 98, 240, 250, 70, 224, 214
        ]
    );
    let points = [
        [513.42, -443.85],
        [509., -452.],
        [509., -460.],
        [509., -468.],
    ];
    let support = points.map(|[x, y]| p.world.ground(x, y).to_bits());
    let bank = super::weir::prepare(
        &p.world,
        &p.chunks,
        p.source_digest,
        Budget {
            preparation_bytes: PREPARATION_BYTES,
            retained_bytes: OUTPUT_BYTES,
        },
        &|| false,
    )?;
    bank.check(&p.world, p.source_digest)?;
    let pair = bank.pair().context("actual complete Source pair")?;
    assert!(pair.matches(&Arc::downgrade(&p.chunks)));
    assert!(
        bank.parts
            .iter()
            .any(|p| p.kind == Kind::Rim && !p.indices.is_empty())
    );
    assert!(
        bank.parts
            .iter()
            .any(|p| p.kind == Kind::Open && !p.indices.is_empty())
    );
    assert!(pair.stats.boundary_indices > pair.stats.boundary_vertices);
    for row in &pair.boundary {
        if row.indices.is_empty() {
            assert!(row.vertices.len().is_multiple_of(3));
        } else {
            assert!(
                row.vertices.len() * size_of::<crate::Vertex>() + row.indices.len() * 4
                    < row.indices.len() * size_of::<crate::Vertex>()
            );
        }
        assert!(row.indices.len().is_multiple_of(3));
        assert!(row.chunk < p.chunks.len());
        assert!(
            row.indices
                .iter()
                .all(|i| (i as usize) < row.vertices.len())
        );
        assert!(row.vertices.iter().all(|v| {
            v.position
                .iter()
                .chain(&v.normal)
                .chain(&v.color)
                .chain(&v.uv)
                .all(|x| x.is_finite())
        }));
    }
    assert_eq!(points.map(|[x, y]| p.world.ground(x, y).to_bits()), support);
    // The survey's real quay opening/notch remains intact; this fix restores
    // the refused Source picture and never flattens or changes its support.
    assert!(f64::from_bits(support[1]) - f64::from_bits(support[2]) > 4.);
    assert!(f64::from_bits(support[3]) - f64::from_bits(support[2]) > 4.);
    assert!(bank.retained_bytes() <= OUTPUT_BYTES);
    assert!(bank.stats.preparation_peak <= PREPARATION_BYTES);
    assert!(bank.stats.work <= super::weir::WORK);
    eprintln!(
        "WATER_COLD_HALF_PAIR {}",
        serde_json::json!({"tile":[4,0],"aux":bank.retained_bytes(),"gpu":bank.gpu_bytes(),"work":bank.stats.work,"peak":bank.stats.preparation_peak,"pair":pair.stats,"unchanged_support":support})
    );
    Ok(())
}
