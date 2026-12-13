//! Finite-map tram ribbons can straddle the last real ground owner.
use sop_world::{
    AssetSource, MapIndex, building_shell,
    facade_shade::{Error, Ground, Source, prepare_tram_sliced},
    static_tram::{Kind, Request},
    streaming::{Ticket, TileId},
    tile_job::TileBytes,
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
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("file read pending"),
    }
}

#[test]
#[ignore = "requires original Újezd map and Source ground assets"]
fn both_ujezd_rail_ends_keep_full_ribbon_and_require_real_interior() -> anyhow::Result<()> {
    let disk =
        Disk(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&ready(disk.read("index.json"))?)?);
    let sources = Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&disk))?);
    let catalogue = Arc::new(sop_world::native_bins::Catalogue::decode(
        index.clone(),
        &ready(disk.read("street-furniture.json"))?,
        &ready(disk.read("lamps.bin.gz"))?,
    )?);
    let ticket = |tile| Ticket {
        tile,
        generation: 1,
    };
    for (end, neighbor, count) in [(0, 1, 1220), (4, 3, 284)] {
        let home = TileId(1, end);
        let mut tiles = std::collections::BTreeMap::new();
        for id in [home, TileId(1, neighbor)] {
            let mut input = ready(TileBytes::fetch(&disk, &index, id))?
                .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
                .with_static_tram_request(Request::Requested)
                .with_ground_relief_request(sop_world::ground_relief::Request::Requested);
            ready(input.fetch_shell(&disk, &index, building_shell::Request::Requested));
            ready(input.fetch_ground_relief(&disk, &index));
            ready(
                input.fetch_traffic_signs(&disk, &index, &sources, Default::default(), &|| false),
            )?;
            let tile = input.build_with_sources_and_coverage_and_bins(
                index.clone(),
                Some(sources.clone()),
                &[],
                Some(catalogue.clone()),
                || false,
            )?;
            tiles.insert(id, tile);
        }
        let source = Source::from_tram(
            ticket(home),
            &tiles[&home],
            Kind::Rail,
            Default::default(),
            &|| false,
        )?;
        assert_eq!(
            source.needed_tiles(),
            tiles.keys().copied().collect::<Vec<_>>()
        );
        let grounds = source
            .needed_tiles()
            .iter()
            .map(|&g| Ground::from_tile_with_source_proof(ticket(g), &tiles[&g]))
            .collect::<Result<Vec<_>, _>>()?;
        let limit = 4 * 1024 * 1024 - 2 * size_of::<usize>();
        let run = |owners: &[Ground], bytes, cancel| {
            prepare_tram_sliced(&source, owners, bytes, &|| cancel, &|_| {})
        };
        assert!(matches!(
            run(&grounds[..1], limit, false),
            Err(Error::Foreign)
        ));
        assert!(matches!(run(&grounds, limit, true), Err(Error::Cancelled)));
        let p = run(&grounds, limit, false)?;
        assert_eq!(p.sources().len(), count);
        assert!(p.retained_bytes() <= limit);
        assert!(run(&grounds, p.retained_bytes() - 1, false).is_err());
        let mut exterior = 0;
        for &[x, y, z, alpha] in p.sources().iter().flatten() {
            if -f64::from(z) < -index.origin[1] || -f64::from(z) > index.size[1] - index.origin[1] {
                exterior += 1;
                assert!(p.patches.indices().iter().any(|&i| {
                    let v = p.patches.vertices()[i as usize];
                    v.position == [x, y, z] && v.alpha == alpha
                }));
            }
        }
        assert!(exterior > 0);
        eprintln!(
            "{home:?} exterior corners {exterior}, retained {} bytes, {:?}",
            p.retained_bytes(),
            p.metrics()
        );
    }
    Ok(())
}
