use sop_world::{
    AssetSource, MapIndex,
    models::charles_statues::{Bronze, PREPARATION_BYTES, Prepared, Templates},
    streaming::{Ticket, TileId},
    tile_job::TileBytes,
};
use std::{
    future::Future,
    path::PathBuf,
    sync::Arc,
    task::{Context, Poll, Waker},
};
struct Files(PathBuf);
impl AssetSource for Files {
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
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        _ => panic!("immediate actual Source data"),
    }
}
#[test]
#[ignore = "actual canonical Prague deck data and public Nepomuk asset"]
fn actual_charles_statue_family_decks_current_owners_bronze_and_joint_invoice() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let data = std::env::var_os("SOP_TEST_PRAHA_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("public/data/praha_now"));
    let assets = std::env::var_os("SOP_TEST_ASSETS")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("public"));
    let files = Files(data);
    let map = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let templates = Templates::prepare(&map).unwrap().unwrap();
    assert_eq!(templates.statue_count(), 31);
    assert_eq!(templates.template_vertices(), 125148);
    assert!(templates.retained_bytes() < PREPARATION_BYTES);
    let bronze = Arc::new(
        Bronze::prepare(&std::fs::read(assets.join("street-nepomuk.glb")).unwrap()).unwrap(),
    );
    assert_eq!(bronze.vertices.len(), 8306);
    assert_eq!(bronze.indices.len(), 25980);
    assert_eq!(bronze.jpeg.len(), 337018);
    assert_eq!(bronze.metal.len(), 4176);
    assert!(bronze.retained_bytes() < PREPARATION_BYTES);
    let empty = Prepared::bind(&templates, &map, &[], Some(&bronze)).unwrap();
    assert!(
        empty.groups.is_empty() && empty.nepomuk.is_none(),
        "unprepared deck cannot reveal floating statues/bronze"
    );
    let clone = Arc::new((*map).clone());
    assert!(Prepared::bind(&templates, &clone, &[], None).is_err());
    let solids = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let mut worlds = Vec::new();
    for tile in [TileId(52, 64), TileId(53, 64), TileId(54, 64)] {
        let p = ready(TileBytes::fetch(&files, &map, tile))
            .unwrap()
            .with_source_ground()
            .build_with_sources(map.clone(), Some(solids.clone()))
            .unwrap();
        assert!(p.world.charles_statue_grids_ready());
        worlds.push((
            Ticket {
                tile,
                generation: 7,
            },
            p.world,
        ));
    }
    let fallback = Prepared::bind(&templates, &map, &worlds, None).unwrap();
    let detailed = Prepared::bind(&templates, &map, &worlds, Some(&bronze)).unwrap();
    assert!(fallback.groups.iter().all(|g| g.kind != 2));
    assert!(detailed.groups.iter().any(|g| g.kind == 1));
    assert_eq!(detailed.groups.iter().filter(|g| g.kind == 2).count(), 1);
    assert!(detailed.nepomuk.is_some());
    assert!(
        detailed
            .groups
            .iter()
            .all(|g| g.part.count > 0 && g.witness < worlds.len())
    );
    assert_eq!(detailed.witnesses.len(), 3);
    assert!(detailed.owns(&map) && !detailed.owns(&clone));
    for (w, (_, world)) in detailed.witnesses.iter().zip(&worlds) {
        assert_eq!(w.ticket.generation, 7);
        assert!(w.world.ptr_eq(&Arc::downgrade(world)));
    }
    assert!(detailed.vertices.len() <= 135125 && detailed.indices.len() <= 152799);
    assert!(detailed.retained_bytes() < PREPARATION_BYTES);
    let peak = 2 * detailed.gpu_bytes() + 1024 * 1024 * 4 + 256 * 256 * 4 + 64;
    assert!(peak < 32 * 1024 * 1024);
    println!(
        "Charles Source templates={} bronze={} fallback_groups={} detailed_groups={} vertices={} indices={} retained={} GPU={} old_new_Queue={} nepomuk={:?}",
        templates.retained_bytes(),
        bronze.retained_bytes(),
        fallback.groups.len(),
        detailed.groups.len(),
        detailed.vertices.len(),
        detailed.indices.len(),
        detailed.retained_bytes(),
        detailed.gpu_bytes(),
        peak,
        detailed.nepomuk
    );
    drop(worlds);
    assert!(
        detailed
            .witnesses
            .iter()
            .all(|w| w.world.upgrade().is_none()),
        "render stamp never keeps a retired World/floor alive"
    );
}
