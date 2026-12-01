//! Actual Praha metadata and native World owners; no actor/GPU admission.
#[allow(dead_code)]
#[path = "../src/native_crowd.rs"]
mod native_crowd;
#[path = "../src/native_foot_courier.rs"]
mod native_foot_courier;
#[allow(dead_code)]
#[path = "../src/native_mission_handoff.rs"]
mod native_mission_handoff;
#[allow(dead_code)]
#[path = "../src/native_mission_passenger.rs"]
mod native_mission_passenger;
#[allow(dead_code)]
#[path = "../src/native_motion.rs"]
mod native_motion;
#[allow(dead_code)]
#[path = "../src/native_motion_bridge.rs"]
mod native_motion_bridge;
#[allow(dead_code)]
#[path = "../src/native_traffic.rs"]
mod native_traffic;
#[allow(dead_code)]
#[path = "../src/navigation.rs"]
mod navigation;
use sop_core::{
    play::{Game, Ground, View},
    taxi_mission::Error,
};
use sop_world::{
    MapIndex,
    bounded::World,
    streaming::{Coverage, TileId},
    tile_job::TileBytes,
};
use std::{collections::BTreeMap, sync::Arc};
struct Files(std::path::PathBuf);
impl sop_world::AssetSource for Files {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        Ok(std::fs::read(self.0.join(p))?)
    }
}
fn immediate<F: std::future::Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match f.as_mut().poll(&mut cx) {
        std::task::Poll::Ready(v) => v,
        _ => panic!("local file read pending"),
    }
}
struct Worlds {
    coverage: Coverage,
    worlds: BTreeMap<TileId, Arc<World>>,
}
impl Worlds {
    fn at(&self, x: f64, y: f64) -> Option<&World> {
        self.worlds
            .get(&self.coverage.at([x, y])?)
            .map(AsRef::as_ref)
    }
}
impl Ground for Worlds {
    fn ready(&self, x: f64, y: f64) -> bool {
        self.at(x, y).is_some()
    }
    fn height(&self, x: f64, y: f64) -> f64 {
        self.at(x, y).expect("owned World").ground(x, y)
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.at(x, y).expect("owned World").blocked(x, y)
    }
    fn level_height(&self, x: f64, y: f64, l: i32) -> f64 {
        self.at(x, y).expect("owned World").level_height(x, y, l)
    }
    fn cell_at(&self, x: f64, y: f64, l: i32, z: f64) -> u8 {
        self.at(x, y).expect("owned World").cell_at(x, y, l, z)
    }
}
#[test]
fn actual_praha_inputs_preserve_rng_graph_and_explicit_missing_readiness() -> anyhow::Result<()> {
    let files = Files(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"),
    );
    let index = Arc::new(MapIndex::decode(&std::fs::read(
        files.0.join("index.json"),
    )?)?);
    let coverage = Coverage::new(&index);
    let mut world = Worlds {
        coverage: Coverage::new(&index),
        worlds: BTreeMap::new(),
    };
    let mut game = Game::default();
    game.view = View::Eye;
    // Unchanged real foot-save geographic position (hand:1796120040582),
    // projected by the actual map CRS rather than an invented contact point.
    let [x, y] = index
        .projection()?
        .to_local(14.407037721644963, 50.079845779217706)?;
    game.walker.x = x;
    game.walker.y = y;
    let me = [game.walker.x, game.walker.y];
    let home = coverage.at(me).unwrap();
    let mut nav = navigation::Navigation::default();
    let mut draws = 0;
    assert!(matches!(
        native_foot_courier::prepare(&nav, &coverage, &world, &game),
        Err(Error::Unready(_))
    ));
    assert_eq!(draws, 0);
    for i in home.0 - 1..=home.0 + 1 {
        for j in home.1 - 1..=home.1 + 1 {
            let tile = TileId(i, j);
            let prepared =
                immediate(TileBytes::fetch(&files, &index, tile))?.build(index.clone())?;
            world.worlds.insert(tile, prepared.world);
        }
    }
    game.walker_support.place(&world, me[0], me[1], 0);
    assert!(matches!(
        native_foot_courier::prepare(&nav, &coverage, &world, &game),
        Err(Error::Unready(_))
    ));
    assert_eq!(draws, 0, "missing graph must not consume source random");
    let mut wanted = Vec::new();
    for i in home.0 - 2..=home.0 + 2 {
        for j in home.1 - 2..=home.1 + 2 {
            wanted.push(TileId(i, j));
        }
    }
    nav.reconcile_metadata(index, 1, &wanted)?;
    while let Some(work) = nav.next_metadata_work()? {
        let raw = std::fs::read(files.0.join(work.path()))?;
        assert_eq!(
            nav.complete_metadata(work.prepare(raw))?,
            navigation::MetadataCompletion::Installed
        );
    }
    let revision = nav.revision();
    let bytes = nav.walk.budget().usage().bytes;
    let saved = serde_json::to_string(&game)?;
    let prepared = native_foot_courier::prepare(&nav, &coverage, &world, &game)?;
    assert_eq!(draws, 0, "ready preparation has no RNG capability");
    assert!(nav.walk.budget().usage().bytes > bytes);
    drop(prepared);
    assert_eq!(
        nav.walk.budget().usage().bytes,
        bytes,
        "cancelled preparation retires scratch and names"
    );
    let prepared = native_foot_courier::prepare(&nav, &coverage, &world, &game)?;
    let result = prepared.plan(&mut || {
        draws += 1;
        0.5
    })?;
    let walk = result.expect("actual connected native foot recipe");
    eprintln!(
        "actual pedestrian recipe {:?} -> {:?}, distance {}, draws {draws}",
        walk.sender(),
        walk.recipient(),
        walk.distance()
    );
    assert!(draws >= 2);
    assert!(walk.distance() > 58. && walk.distance() <= 200.);
    assert_eq!(nav.revision(), revision);
    assert_eq!(serde_json::to_string(&game)?, saved);
    assert!(nav.walk.budget().usage().bytes > bytes);
    drop(walk);
    assert_eq!(
        nav.walk.budget().usage().bytes,
        bytes,
        "cold names/query/scratch/output charges must retire"
    );
    Ok(())
}
