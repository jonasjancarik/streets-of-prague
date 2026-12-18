use anyhow::Result;
use sop_world::{
    AssetSource, MapIndex,
    land_use::{self, Request},
    streaming::TileId,
    tile_job::TileBytes,
};
use std::{path::PathBuf, sync::Arc};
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
fn ready<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(v) => v,
        _ => panic!("fixture unexpectedly pending"),
    }
}
#[test]
#[ignore = "requires actual Újezd 2_3 assets"]
fn actual_ujezd_separated_asphalt_and_paths() -> Result<()> {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files))?);
    let catalogue = Arc::new(sop_world::native_bins::Catalogue::decode(
        index.clone(),
        &ready(files.read("street-furniture.json"))?,
        &ready(files.read("lamps.bin.gz"))?,
    )?);
    let tile = ready(TileBytes::fetch(&files, &index, TileId(2, 3)))?
        .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
        .with_land_use_request(Request::Requested)
        .build_with_sources_and_coverage_and_bins(
            index, Some(sources), &[], Some(catalogue), || false,
        )?;
    let bank = tile.land_use.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?
        .as_ref().expect("requested land");
    assert!(bank.world.ptr_eq(&Arc::downgrade(&tile.world)));
    assert_eq!(bank.source_digest, tile.source_digest);
    assert_eq!(tile.world.tiles[0].metadata.areas["cover_asphalt"].len(), 2);
    assert!(tile.chunks.iter().any(|c| c.material == sop_world::MaterialFamily::AreaAsphalt));
    for name in ["worn_edge", "worn"] {
        let count: usize = bank.parts.iter()
            .filter(|part| land_use::SPECS.get(part.layer as usize).is_some_and(|s|s.name == name))
            .map(|part| part.indices.len() / 3).sum();
        println!("{name} {count} triangles");
        assert!(count > 0);
    }
    println!("{:?}", bank.stats);
    Ok(())
}

#[test]
#[ignore = "actual local Ujezd1_2; no directed facade cache"]
fn actual_ujezd_1_2_land_survives_captured_ground_upgrade() -> Result<()> {
    let files=Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files))?);
    let catalogue=Arc::new(sop_world::native_bins::Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json"))?,&ready(files.read("lamps.bin.gz"))?)?);
    let tile=ready(TileBytes::fetch(&files,&index,TileId(1,2)))?
        .with_standing_request(sop_world::standing_trees::Request::Requested)
        .with_land_use_request(Request::Requested)
        .build_r1(index,Some(sources),Some(catalogue),||false)?;
    let land=tile.land_use.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().expect("requested complete land family");
    assert!(tile.world.source_ground);
    assert!(tile.physics.as_ref().is_ok_and(|p|p.is_some()));
    assert!(tile.cpu_budget_bytes<=96*1024*1024);
    assert!(land.stats.prior_work>70_000_000,"prior work {} paved {:?} pavement {:?}",land.stats.prior_work,
        tile.world.paved.as_ref().map(|p|(p.stats.parent_clip_work,p.stats.work)),
        tile.world.pavement.as_ref().and_then(|p|p.stats.map(|s|s.work)));
    assert!(land.stats.prior_work+land.stats.work<=land_use::WORK);
    assert!(land.parts.iter().any(|p|land_use::SPECS.get(p.layer as usize).is_some_and(|s|s.name=="dtm_green")));
    println!("Actual Ujezd1_2 captured packet={} land={} stats={:?}",tile.cpu_budget_bytes,land.heap_bytes(),land.stats);
    Ok(())
}
#[test]
#[ignore = "actual local Ujezd directed cache; explicit path"]
fn actual_land_packets_and_refusal() -> Result<()> {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let cache = Files(
        std::env::var_os("SOP_R1_FACADE_CACHE")
            .expect("actual directed cache")
            .into(),
    );
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files))?);
    let catalogue = Arc::new(sop_world::native_bins::Catalogue::decode(
        index.clone(),
        &ready(files.read("street-furniture.json"))?,
        &ready(files.read("lamps.bin.gz"))?,
    )?);
    for (tile, captured) in [
        (TileId(2, 1), true),
        (TileId(2, 2), true),
        (TileId(2, 1), false),
        (TileId(2, 2), false),
        (TileId(1, 1), false),
    ] {
        let mut bytes = ready(TileBytes::fetch(&files, &index, tile))?
            .with_standing_request(sop_world::standing_trees::Request::Requested)
            .with_land_use_request(Request::Requested);
        let fine = tile != TileId(1, 1);
        if fine {
            ready(bytes.fetch_facades(&cache, &files));
        }
        let p = if captured {
            bytes.build_r1(
                index.clone(),
                Some(sources.clone()),
                Some(catalogue.clone()),
                || false,
            )?
        } else {
            bytes.build_with_sources_and_coverage_and_bins(
                index.clone(),
                Some(sources.clone()),
                &[],
                Some(catalogue.clone()),
                || false,
            )?
        };
        let bank = p
            .land_use
            .as_ref()
            .map_err(|e| anyhow::anyhow!("tile{tile:?}: {e}"))?
            .as_ref()
            .expect("actual requested land bank");
        assert!(std::sync::Weak::ptr_eq(
            &bank.world,
            &Arc::downgrade(&p.world)
        ));
        assert_eq!(bank.source_digest, p.source_digest);
        assert_eq!(bank.tile, tile);
        if captured {
            assert!(p.cpu_budget_bytes <= 96 * 1024 * 1024);
        }
        assert!(bank.heap_bytes() <= bank.stats.preparation_limit);
        // The real ordinary streaming cache admits the exact whole packet,
        // including this bank. It cannot hide output behind an auxiliary cap.
        let mut residency = sop_world::streaming::Cache::new(sop_world::streaming::Budget {
            tiles: 49,
            jobs: 2,
            cpu_bytes: 768 * 1024 * 1024,
            gpu_bytes: 512 * 1024 * 1024,
        })?;
        residency.reconcile([sop_world::streaming::Demand { cpu_required: false, gpu_requested: true,
            tile,
            priority: 0,
            required: true,
        }])?;
        let ticket = residency.requests()[0];
        assert!(residency.finish(ticket, Ok(((), p.cpu_budget_bytes))));
        assert_eq!(residency.counts().cpu_bytes, p.cpu_budget_bytes);
        assert!(!bank.parts.is_empty());
        assert!(bank.stats.work + bank.stats.prior_work <= 100_000_000);
        assert!(bank.parts.iter().all(|c| {
            c.vertices
                .iter()
                .all(|v| v.position.into_iter().chain([v.lay]).all(f32::is_finite))
        }));
        if !fine {
            assert!(
                bank.parts
                    .iter()
                    .any(|c| c.visibility != Default::default()),
                "real dense bore flags retained"
            );
        }
        println!(
            "LAND actual tile={tile:?} fine={fine} captured={captured} packet={} bank={} gpu={} stats={:?}",
            p.cpu_budget_bytes,
            bank.heap_bytes(),
            bank.gpu_bytes(),
            bank.stats
        );
        let before = p.world.ground(2.7, -184.);
        assert!(
            land_use::prepare(
                &p.world,
                &p.chunks,
                p.source_digest,
                land_use::Budget {
                    preparation_bytes: land_use::PREPARATION_BYTES,
                    retained_bytes: 0,
                    prior_work: 0
                },
                &|| false
            )
            .is_err()
        );
        assert_eq!(before.to_bits(), p.world.ground(2.7, -184.).to_bits());
    }
    let ordinary = ready(TileBytes::fetch(&files, &index, TileId(2, 1)))?.build(index)?;
    assert_eq!(ordinary.world.land_use_request, Request::Unrequested);
    assert!(ordinary.land_use.unwrap().is_none());
    Ok(())
}

#[test]
#[ignore = "requires the deployed beta-1fc762a18d6a survey with native companions"]
fn actual_podbaba_woodland_preserves_furniture_zones() -> Result<()> {
    let files = Files(PathBuf::from(std::env::var_os("SOP_ACTUAL_PRAHA").unwrap()));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files))?);
    let catalogue = Arc::new(sop_world::native_bins::Catalogue::decode(
        index.clone(),
        &ready(files.read("street-furniture.json"))?,
        &ready(files.read("lamps.bin.gz"))?,
    )?);
    let tile = ready(TileBytes::fetch(&files, &index, TileId(47, 81)))?
        .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
        .with_standing_request(sop_world::standing_trees::Request::Requested)
        .with_source_ground()
        .build_with_sources_and_coverage_and_bins(
            index, Some(sources), &[], Some(catalogue.clone()), || false,
        )?;
    assert_eq!(tile.world.standing.as_ref().unwrap().instances.matrices.len(), 4167);
    let bins = tile.bins.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?
        .as_ref().expect("complete woodland furniture");
    assert!(bins.owns(&tile.world, &catalogue));
    assert_eq!(bins.source_digest(), tile.source_digest);
    Ok(())
}

#[test]
fn actual_r227_new_home_bins_follow_effective_survey_solids() -> Result<()> {
    let files=Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files))?);
    let catalogue=Arc::new(sop_world::native_bins::Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json"))?,&ready(files.read("lamps.bin.gz"))?)?);
    let tile=TileId(52,63);
    let packet=ready(TileBytes::fetch(&files,&index,tile))?
        .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
        .with_source_ground()
        .build_with_sources_and_coverage_and_bins(index,Some(sources),&[],Some(catalogue.clone()),||false)?;
    let bins=packet.bins.as_ref().map_err(|e|anyhow::anyhow!("{e}"))?.as_ref().expect("actual prepared Home bins");
    assert!(bins.owns(&packet.world,&catalogue));assert_eq!(bins.source_digest(),packet.source_digest);
    assert_eq!(bins.metadata_hash(),sop_world::asset_hash::sha256(&ready(files.read("tiles/52_63.json"))?));
    assert_eq!(bins.instances().iter().map(|b|b.row).collect::<Vec<_>>(),[15484,15549,15612,16143,16210]);
    assert!(packet.world.source_ground);
    for bin in bins.instances(){let z=packet.world.ground(f64::from(bin.matrix[12]),-f64::from(bin.matrix[14]));assert!(z.is_finite());assert_eq!(bin.matrix[13],(z-0.04)as f32);}
    println!("Actual52_63 complete native_bins placement: five owned rows; surveyed IPR solids exclude15256/16036; current source ground/matrices authentic");
    Ok(())
}

#[cfg(not(target_arch="wasm32"))]
#[test]
#[ignore="actual Prague Petřín and NH hotel line tiles"]
fn actual_funicular_beds_follow_source_lines() -> Result<()> {
    let files=Files(PathBuf::from(std::env::var_os("SOP_ACTUAL_PRAHA").unwrap()));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files))?);
    let catalogue=Arc::new(sop_world::native_bins::Catalogue::decode(index.clone(),&ready(files.read("street-furniture.json"))?,&ready(files.read("lamps.bin.gz"))?)?);
    let spec=land_use::SPECS[land_use::FUNICULAR];
    assert_eq!((spec.name,spec.pattern,spec.rgb),("funicular",9,[110,106,98]));
    assert!(spec.laid() && land_use::source_layers().all(|(i,_)|i!=land_use::FUNICULAR));
    for (i,j,expected) in [(49,56,2),(49,57,1),(49,62,3),(50,62,5),(51,62,3),(52,57,0)]{
        let id=TileId(i,j);
        let tile=ready(TileBytes::fetch(&files,&index,id))?
            .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
            .with_land_use_request(Request::Requested)
            .build_r1(index.clone(),Some(sources.clone()),Some(catalogue.clone()),||false)?;
        assert!(tile.physics.as_ref().is_ok_and(|p|p.is_some()));
        let bank=tile.land_use.as_ref().map_err(|e|anyhow::anyhow!("{id:?} {e}"))?.as_ref().unwrap();
        let rails=tile.world.tiles[0].metadata.rails.as_ref().unwrap();
        let lines=rails.iter().filter(|r|r.kind=="funicular").collect::<Vec<_>>();
        assert_eq!(lines.len(),expected);
        let mut triangles=0;
        for part in bank.parts.iter().filter(|p|usize::from(p.layer)==land_use::FUNICULAR){
            assert!(part.vertices.iter().all(|v|v.position.iter().all(|f|f.is_finite()) && v.lay.is_finite()));
            assert!(part.indices.iter().all(|&i|(i as usize)<part.vertices.len()));
            triangles+=part.indices.len()/3;
        }
        let segments:usize=lines.iter().map(|r|r.pts.len()-1).sum();
        assert_eq!(triangles==0,expected==0);
        assert!(triangles>=2*segments);
        eprintln!("{id:?} {expected} lines, {triangles} concrete triangles");
    }
    Ok(())
}
