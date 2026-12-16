use super::*;
use crate::{AssetSource, MapIndex, streaming::TileId, tile_job::TileBytes};
use std::{
    future::Future,
    path::PathBuf,
    sync::Arc,
    task::{Context as TaskContext, Poll, Waker},
};
struct Files(PathBuf);
impl AssetSource for Files {
    async fn read(&self, p: &str) -> Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> Result<Option<Vec<u8>>> {
        if self.0.join(p).exists() { self.read(p).await.map(Some) } else { Ok(None) }
    }
}
fn ready<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())) {
        Poll::Ready(v) => v,
        Poll::Pending => panic!("immediate real source"),
    }
}
fn praha() -> Files {
    Files(std::env::var_os("SOP_NATIVE_DATA").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now")
    }))
}
fn bake(files: &Files, index: &Arc<MapIndex>, sources: &Arc<crate::tile_sources::TileSources>, id: TileId, shell: bool) -> crate::tile_job::PreparedTile {
    let mut bytes = ready(TileBytes::fetch(files, index, id)).unwrap().with_ground_relief_request(Request::Requested);
    if shell {
        ready(bytes.fetch_shell(files, index, crate::building_shell::Request::Requested));
    }
    ready(bytes.fetch_ground_relief(files, index));
    bytes.build_with_sources(index.clone(), Some(sources.clone())).unwrap()
}
fn texel(l: &Layer, i: usize, j: usize) -> f32 {
    math::half_value(l.texels[j * l.extent[0] as usize + i])
}

/// The Old Town: a TIN tile. tinRelief's 1 m texels over Source's box, the
/// sky view's 250 texels; courtyards see less sky, roofs all of it; the same
/// inputs give the same bytes; the shell's walls reuse the identical field.
#[test]
fn actual_old_town_tin_relief_and_sky_view_follow_source() {
    let files = praha();
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files)).unwrap());
    let id = TileId(56, 64);
    let tile = bake(&files, &index, &sources, id, false);
    let p = tile.ground_relief.as_ref().unwrap().as_ref().unwrap();
    let b = tile.world.tiles[0].metadata.r#box;
    assert_eq!((p.tile, p.kind), (id, ReliefKind::Tin));
    assert_eq!(p.relief.extent, [251, 251]);
    assert_eq!(p.relief.box_, [b[0] - 0.5, b[1] - 0.5, b[0] + 250.5, b[1] + 250.5]);
    assert_eq!((p.sky.extent, p.sky.box_), ([250, 250], [b[0], b[1], b[0] + 250., b[1] + 250.]));
    // Shade in [.55, 1.35] x broad in [.93, 1.07], f16-truncated.
    assert!(p.stats.relief_min >= 0.51 && p.stats.relief_max <= 1.45, "{:?}", p.stats);
    assert!(p.stats.relief_max > p.stats.relief_min, "actual slopes");
    assert!(p.stats.shadowers > 0 && p.stats.sky_enclosed > 0 && p.stats.sky_mean < 0.97, "{:?}", p.stats);
    // Recompute every pixel separately, including shared edges where
    // adjacent texels request different sides of an actual surveyed step.
    let broad = math::Broad(math::lattice());
    for (i, j) in (0..251).flat_map(|j| (0..251).map(move |i| (i, j))) {
        let (x, y) = (b[0] + i as f64, b[1] + j as f64);
        let side = tile.world.relief_label(x, y);
        let dx = tile.world.relief_sample(x + 0.5, y, side) - tile.world.relief_sample(x - 0.5, y, side);
        let dy = tile.world.relief_sample(x, y + 0.5, side) - tile.world.relief_sample(x, y - 0.5, side);
        let s = if dx.is_finite() && dy.is_finite() { math::shade(dx, dy, math::light()) } else { math::shade(0., 0., math::light()) };
        assert_eq!(p.relief.texels[j * 251 + i], math::three_half(s * broad.at(x, y)), "texel {i},{j}");
    }
    // Ground under a building outline is a roof: the whole sky.
    let open = (0..250).flat_map(|j| (0..250).map(move |i| (i, j))).filter(|&(i, j)| texel(&p.sky, i, j) == 1.).count();
    assert!(open > 0);
    let again = bake(&files, &index, &sources, id, false);
    assert_eq!(again.ground_relief.as_ref().unwrap().as_ref().unwrap().source_digest, p.source_digest);
    // With the shell requested its neighbour shapes are reused: same receipt.
    let shelled = bake(&files, &index, &sources, id, true);
    assert_eq!(shelled.ground_relief.as_ref().unwrap().as_ref().unwrap().source_digest, p.source_digest);
    // The retained receipt is charged in the tile's residency.
    let plain = ready(TileBytes::fetch(&files, &index, id)).unwrap().build_with_sources(index.clone(), Some(sources.clone())).unwrap();
    assert!(plain.ground_relief.as_ref().unwrap().is_none());
    assert!(tile.cpu_budget_bytes >= plain.cpu_budget_bytes + p.retained_bytes());
}

#[test]
fn shared_half_edges_require_the_same_coordinate_and_side() {
    let s = EdgeSample { coordinate: 1.5, side: Some(0), height: -0. };
    assert_eq!(s.read(1.5, Some(0), || panic!("duplicate query")).to_bits(), (-0.0_f64).to_bits());
    assert_eq!(s.read(1.5_f64.next_up(), Some(0), || 4.), 4.);
    assert_eq!(s.read(1.5, Some(1), || 5.), 5.);
    assert_eq!(s.read(1.5, None, || 6.), 6.);
}

/// The main station: the only TIN-less tiles. relief() reads its four loaded
/// edge neighbours' heights; the glazed stairwells cast no sky-view shadow.
#[test]
fn actual_station_lattice_relief_reads_edges_and_skips_stairwells() {
    let files = praha();
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files)).unwrap());
    let id = TileId(60, 62);
    let tile = bake(&files, &index, &sources, id, false);
    let p = tile.ground_relief.as_ref().unwrap().as_ref().unwrap();
    let n = index.terrain.n as u32;
    assert_eq!((p.kind, p.relief.extent, p.stats.neighbor_edges), (ReliefKind::Lattice, [n, n], 4));
    let (shapes, _) = ready(crate::building_shell::fetch_shapes(&files, &index, id)).unwrap();
    assert!(shapes.iter().all(|s| !s.stairwell && s.minh < 3.));
    let raw: serde_json::Value = serde_json::from_slice(&ready(files.read("tiles/60_62.json")).unwrap()).unwrap();
    let stairwells = raw["buildings"].as_array().unwrap().iter().filter(|b| matches!(b["id"].as_str(), Some("way/839316634" | "way/839316635" | "way/839316636" | "way/839316637"))).count();
    assert_eq!(stairwells, 4, "the actual four glazed stairwells");
    assert_eq!(p.stats.shadowers, shapes.len());
}

/// The browser Bus crossing (R65 evidence: 2_1 coarse, 2_2 required, heading
/// north to 2_3), built exactly as sop-web's Source job builds it: Source
/// ground + Shell + relief + physics capture under World's no-facade recipe
/// (368MiB). Every mandatory producer exists and every checked phase fit that
/// same loan; the retained packet stays inside the R1 packet contract.
#[test]
fn browser_bus_crossing_builds_every_mandatory_part_under_the_no_facade_recipe() {
    use crate::tile_job::physics_budget::{RETAINED_BYTES, WorkerBudget};
    let files = Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    let sources = Arc::new(ready(crate::tile_sources::TileSources::fetch(&files)).unwrap());
    let recipe = WorkerBudget::for_facade_cache(false);
    assert_eq!((recipe, recipe.bytes()), (WorkerBudget::Generated, 368 * 1024 * 1024));
    for id in [TileId(2, 1), TileId(2, 2), TileId(2, 3)] {
        let mut bytes = ready(TileBytes::fetch(&files, &index, id)).unwrap();
        ready(bytes.fetch_shell(&files, &index, crate::building_shell::Request::Requested));
        bytes = bytes.with_ground_relief_request(Request::Requested);
        ready(bytes.fetch_ground_relief(&files, &index));
        let tile = bytes
            .with_source_ground()
            .with_worker_budget(recipe)
            .build_with_sources_and_coverage_and_bins_and_physics(index.clone(), Some(sources.clone()), &[], None, true, || false)
            .unwrap_or_else(|e| panic!("{id:?} under {recipe:?}: {e:#}"));
        let shell = tile.shell.as_ref().unwrap().as_ref().expect("Source Shell");
        assert!(shell.owns(&index) && shell.stats.worker_phase_bound <= recipe.bytes(), "{id:?} shell {}", shell.stats.worker_phase_bound);
        let relief = tile.ground_relief.as_ref().unwrap().as_ref().expect("Source relief");
        assert_eq!((relief.tile, relief.kind), (id, ReliefKind::Lattice));
        assert!(relief.stats.preparation_peak <= PREPARATION_BYTES && relief.stats.neighbor_edges > 0, "{id:?} {:?}", relief.stats);
        // ujezd lattice relief (63²) + the 250 m sky view: the retained invoice.
        assert_eq!(relief.retained_bytes(), size_of::<Prepared>() + 63 * 63 * 2 + 250 * 250 * 2);
        assert!(tile.physics.as_ref().unwrap().is_some(), "{id:?} actual physics IR");
        assert!(tile.cpu_budget_bytes <= RETAINED_BYTES, "{id:?} retained {}", tile.cpu_budget_bytes);
        eprintln!("browser {id:?}: retained {} relief {} shell phase {}", tile.cpu_budget_bytes, relief.retained_bytes(), shell.stats.worker_phase_bound);
    }
}

#[test]
fn legacy_bare_relief_uses_declared_tile_and_checks_grid_size() {
    struct Bare(usize);
    impl AssetSource for Bare {
        async fn read(&self, path: &str) -> Result<Vec<u8>> {
            assert_eq!(path, "tiles/0_0.bare.bin");
            Ok(vec![1; self.0])
        }
    }
    let raw = br#"{"format":2,"area":"fixture","built":"test","size":[10,10],"origin":[0,0],"tile":10,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":10,"bare":["0_0"]}}"#;
    let index = Arc::new(MapIndex::decode(raw).unwrap());
    let fetch = |n| ready(Inputs::fetch(&Bare(n), &index, TileId(0,0), false));
    assert!(fetch(7).is_err());
    let input = fetch(8).unwrap();
    assert_eq!(input.bare.unwrap(), [1; 8]);
    assert!(input.bytes >= size_of::<Inputs>() + 8);
    assert!(fetch(9).is_err());
}
