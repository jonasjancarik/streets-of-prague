use super::*;
use crate::{
    AssetSource,
    streaming::{Ticket, TileId},
    tile_job::TileBytes,
};
use std::{
    future::Future,
    path::PathBuf,
    task::{Context as TaskContext, Poll, Waker},
};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> Result<Vec<u8>> {
        crate::validate_path(p)?;
        let path = self.0.join(p);
        ensure!(
            std::fs::metadata(&path)?.len() <= crate::MAX_ASSET_BYTES as u64,
            "actual sign source input transport"
        );
        Ok(std::fs::read(path)?)
    }
    async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
        crate::validate_path(p)?;
        if self.0.join(p).exists() {
            self.read(p).await.map(Some)
        } else {
            Ok(None)
        }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        _ => panic!("immediate actual Source file fixture"),
    }
}
#[test]
#[ignore = "requires actual Home original Source/IPR/neighbor files; Root batches this existing target"]
fn actual_home_standing_signs_art_mount_cells_and_no_second_physical_source() -> Result<()> {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files))?);
    let home = TileId(2, 1);
    let baseline = ready(TileBytes::fetch(&files, &index, home))?.build_r1(
        index.clone(),
        Some(sources.clone()),
        None,
        || false,
    )?;
    let mut bytes = ready(TileBytes::fetch(&files, &index, home))?;
    ready(bytes.fetch_traffic_signs(&files, &index, &sources, Default::default(), &|| false))?;
    let tile = bytes.build_r1(index.clone(), Some(sources), None, || false)?;
    assert!(
        tile.world.traffic_signs_requested,
        "seed/stream Source request retained"
    );
    assert!(
        tile.world.traffic_signs_error.get().is_none(),
        "{:?}",
        tile.world.traffic_signs_error.get()
    );
    let signs = tile
        .world
        .traffic_signs
        .get()
        .expect("actual Source signs must publish");
    assert!(signs.owns_world(&tile.world));
    assert!(signs.counts.points >= 24 && signs.counts.groups > 0 && signs.counts.vertices > 0);
    assert_eq!(
        signs.counts.directions, 0,
        "actual Ujezd direction domain is empty"
    );
    assert!(matches!(
        signs.counts.roof_evidence,
        walls::RoofEvidence::SourceAbsent
    ));
    let a = baseline
        .physics
        .as_ref()
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .as_ref()
        .expect("baseline actual IR");
    let b = tile
        .physics
        .as_ref()
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .as_ref()
        .expect("same actual IR");
    assert_eq!(
        (a.stats().vertices, a.stats().triangles, a.layers().len()),
        (b.stats().vertices, b.stats().triangles, b.layers().len()),
        "standing posts have one selected prop authority, no R1 duplicate"
    );
    assert_eq!(a.source_digest(), b.source_digest());
    let art = signs.source().expect("actual map art owner");
    for role in [road_signs::Role::Base, road_signs::Role::Emissive] {
        let image = art
            .art()
            .image(role, &[], road_signs::COLD_IMAGE_BYTES, &|| false)?
            .expect("authentic pair");
        assert_eq!([image.width, image.height], [1536, 1536]);
        assert!(image.gpu_bytes() > image.rgba.len() as u64);
    }
    let ticket = Ticket {
        tile: home,
        generation: 1,
    };
    let strong = Arc::strong_count(&tile.world);
    let part = post::Part::Knock(0);
    let required = post::Post::reservation_bytes(signs, part)?;
    assert!(
        post::Post::prepare(
            ticket,
            &tile.world,
            signs,
            tile.source_digest,
            part,
            required - 1
        )
        .is_err()
    );
    let p = post::Post::prepare(
        ticket,
        &tile.world,
        signs,
        tile.source_digest,
        part,
        required,
    )?;
    assert_eq!(
        Arc::strong_count(&tile.world),
        strong,
        "retained part never pins a World"
    );
    assert_eq!(p.mass(), 25.);
    assert_eq!(p.tough(), 3.5);
    assert_eq!(p.give(), 0.06);
    assert!(!p.fixed());
    assert!(!p.vertices().is_empty() && p.legs().len() <= 2 && p.retained_bytes() <= required);
    assert!(!p.owns_world(&baseline.world));
    assert!(
        post::Post::prepare(
            Ticket {
                tile: TileId(1, 1),
                ..ticket
            },
            &tile.world,
            signs,
            tile.source_digest,
            part,
            required
        )
        .is_err()
    );
    // Only actual source-stamped clear cells are tested; the original blocked
    // building/fence floor remains authoritative throughout every group release.
    let mut newly_blocked = Vec::new();
    for row in 0..500 {
        for col in 0..500 {
            let x = tile.world.bounds[0] + (f64::from(col) + 0.5) / 2.;
            let y = tile.world.bounds[1] + (f64::from(row) + 0.5) / 2.;
            if !baseline.world.blocked(x, y) && signs.occupancy.blocked(x, y) {
                newly_blocked.push([x, y]);
            }
        }
    }
    assert!(
        !newly_blocked.is_empty(),
        "actual Source posts stamp real walk cells"
    );
    let before = tile.world.traffic_sign_revision();
    for i in 0..signs.worker().groups.len() {
        assert!(signs.occupancy.detach(i)?);
        assert!(!signs.occupancy.detach(i)?);
    }
    assert_eq!(
        tile.world.traffic_sign_revision() - before,
        signs.worker().groups.len() as u64
    );
    assert!(
        newly_blocked
            .iter()
            .all(|p| !signs.occupancy.blocked(p[0], p[1])),
        "all real loose owners released exactly once"
    );
    assert!(
        baseline.world.blocked(-80., -250.) == tile.world.blocked(-80., -250.),
        "unrelated base obstruction unchanged"
    );
    eprintln!(
        "actual Home signs counts={:?}; map_retained={}; selected_descriptor={required}; tile_retained={}",
        signs.counts,
        art.retained_bytes(),
        tile.cpu_budget_bytes
    );
    Ok(())
}
