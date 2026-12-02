use anyhow::Result;
use sop_world::{AssetSource, MapIndex, standing_trees, streaming::TileId, tile_job::TileBytes};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    path::PathBuf,
    sync::Arc,
};
thread_local! {static ACTIVE:Cell<bool>=const{Cell::new(false)};static LIVE:Cell<usize>=const{Cell::new(0)};static PEAK:Cell<usize>=const{Cell::new(0)};}
struct Allocator;
fn add(n: usize) {
    if ACTIVE.get() {
        LIVE.with(|l| {
            l.set(l.get() + n);
            PEAK.with(|p| p.set(p.get().max(l.get())));
        });
    }
}
fn sub(n: usize) {
    if ACTIVE.get() {
        LIVE.with(|l| l.set(l.get() - n));
    }
}
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            add(l.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        sub(l.size());
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, n) };
        if !q.is_null() {
            sub(l.size());
            add(n);
        }
        q
    }
}
#[global_allocator]
static ALLOC: Allocator = Allocator;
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
        _ => panic!("local file unexpectedly pending"),
    }
}
#[test]
fn actual_home_and_dense_standing_preparation() -> Result<()> {
    let files =
        Files(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
    let index = Arc::new(MapIndex::decode(&std::fs::read(
        files.0.join("index.json"),
    )?)?);
    for tile in [TileId(2, 1), TileId(1, 1), TileId(2, 2)] {
        if tile == TileId(2, 1) {
            let ordinary = ready(TileBytes::fetch(&files, &index, tile))?.build(index.clone())?;
            assert_eq!(
                ordinary.world.standing_request,
                standing_trees::Request::Unrequested
            );
            assert!(ordinary.world.standing.is_none() && ordinary.world.standing_error.is_none());
            assert!(!ordinary.world.standing_tree_blocked(-6.1, -143.6, 0));
            let raw = std::fs::read(files.0.join("tiles/2_1.json"))?;
            assert!(standing_trees::prepare(&ordinary.world, &raw, 0).is_err());
            assert!(ordinary.world.standing.is_none());
        }
        let b = ready(TileBytes::fetch(&files, &index, tile))?
            .with_standing_request(standing_trees::Request::Requested);
        let p = b.build_with_sources_and_coverage_and_bins_and_physics(
            index.clone(),
            None,
            &[],
            None,
            false,
            || false,
        )?;
        let raw = std::fs::read(files.0.join(format!("tiles/{}_{}.json", tile.0, tile.1)))?;
        LIVE.set(0);
        PEAK.set(0);
        ACTIVE.set(true);
        let data = standing_trees::prepare(&p.world, &raw, standing_trees::PREPARATION_BYTES);
        ACTIVE.set(false);
        let peak = PEAK.get();
        let data = data?;
        println!("standing {tile:?}: {:?} requested_peak={peak}", data.stats);
        assert!(peak <= standing_trees::PREPARATION_BYTES);
        assert!(data.stats.count > 0);
        let live = p
            .world
            .standing
            .as_ref()
            .expect("actual TileJob publication");
        assert_eq!(data.stats.count, live.stats.count);
        let m = &live.instances.matrices[0];
        let (x, y) = (f64::from(m[12]), -f64::from(m[14]));
        assert!(p.world.standing_tree_blocked(x, y, 0));
        assert!(!p.world.standing_tree_blocked(x, y, 1));
        assert!(!p.world.standing_tree_blocked(x, y, -1));
        assert!(
            !p.world
                .standing_tree_blocked(x, y, sop_core::support::ROOFTOP)
        );
        assert_eq!(p.world.cell_at(x, y, 0, p.world.ground(x, y)), 255);
        assert!(!p.world.standing_tree_blocked(2.7, -184., 0));
        assert!(data.stats.work <= standing_trees::MAX_WORK);
        assert!(data.occupancy.blocked(
            f64::from(data.instances.matrices[0][12]),
            -f64::from(data.instances.matrices[0][14])
        ));
        assert!(!data.occupancy.blocked(1e6, 1e6));
    }
    Ok(())
}
