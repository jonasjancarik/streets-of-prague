//! One explicit local CPU probe. No window, GPU, sound device or HTTP source.
use anyhow::{Context, Result, ensure};
use serde_json::json;
use sop_app::{
    persistence::{self, SavePatch, Storage},
    progress::Progress,
};
use sop_core::{
    clock::PragueTime,
    driving::{Car, Controls},
    network::DriveGraph,
    play::{Game, Ground},
};
use sop_world::{
    AssetSource, MapIndex, bounded::World, streaming::TileId, tile_job::TileBytes,
    tile_sources::TileSources, timetables::buses,
};
use std::{path::PathBuf, sync::Arc};
#[path = "../src/assets.rs"]
#[allow(dead_code, reason = "Local timetable probe does not exercise optional country transport")]
mod assets;
#[allow(
    dead_code,
    reason = "CPU probe imports only the worker preparation/restore APIs"
)]
#[path = "../src/native_departures.rs"]
mod native_departures;

struct Probe<'a> {
    world: &'a World,
}
impl Ground for Probe<'_> {
    fn road_at(&self, x: f64, y: f64) -> Option<bool> {
        self.world.road_at(x, y)
    }
    fn ready(&self, x: f64, y: f64) -> bool {
        let b = self.world.bounds;
        x >= b[0] && y >= b[1] && x < b[2] && y < b[3]
    }
    fn height(&self, x: f64, y: f64) -> f64 {
        if self.ready(x, y) {
            self.world.ground(x, y)
        } else {
            f64::NAN
        }
    }
    fn terrain_height(&self, x: f64, y: f64) -> f64 {
        self.world.terrain_height(x, y)
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        !self.ready(x, y) || self.world.blocked(x, y)
    }
    fn water_at(&self, x: f64, y: f64) -> Option<bool> {
        self.ready(x, y)
            .then(|| self.world.water_at(x, y))
            .flatten()
    }
    fn water_height(&self, x: f64, y: f64) -> f64 {
        Ground::water_height(self.world, x, y)
    }
    fn level_height(&self, x: f64, y: f64, l: i32) -> f64 {
        self.world.level_height(x, y, l)
    }
    fn raw_level_height(&self, x: f64, y: f64, l: i32) -> f64 {
        self.world.raw_level_height(x, y, l)
    }
    fn each_level(&self, x: f64, y: f64, f: &mut dyn FnMut(i32, f64)) {
        self.world.each_level(x, y, f)
    }
    fn has_levels(&self, x: f64, y: f64) -> bool {
        Ground::has_levels(self.world, x, y)
    }
    fn cell_at(&self, x: f64, y: f64, l: i32, z: f64) -> u8 {
        self.world.cell_at(x, y, l, z)
    }
    fn rooftop_at(&self, x: f64, y: f64) -> f64 {
        Ground::rooftop_at(self.world, x, y)
    }
}
impl buses::Ground for Probe<'_> {
    fn loaded(&mut self, x: f64, y: f64) -> bool {
        self.ready(x, y)
    }
    fn on_road(&mut self, x: f64, y: f64) -> Option<bool> {
        self.road_at(x, y)
    }
    fn solid(&mut self, x: f64, y: f64) -> bool {
        Ground::solid(self, x, y)
    }
}
fn safe(g: &impl Ground, x: f64, y: f64) -> bool {
    [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]]
        .iter()
        .all(|d| {
            let (x, y) = (x + d[0], y + d[1]);
            g.ready(x, y)
                && g.height(x, y).is_finite()
                && !g.solid(x, y)
                && g.water_at(x, y) == Some(false)
        })
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    ensure!(
        args.len() == 3,
        "world directory, generated transit directory, fresh output directory required"
    );
    let world_dir = PathBuf::from(&args[0]).canonicalize()?;
    let transit_dir = PathBuf::from(&args[1]).canonicalize()?;
    let out = PathBuf::from(&args[2]);
    ensure!(
        world_dir.is_dir() && transit_dir.is_dir() && !out.exists(),
        "local directories and fresh output required"
    );
    std::fs::create_dir_all(&out)?;
    let source = assets::Assets::new(world_dir.to_str().context("world path UTF8")?)?;
    let index_bytes = source.read("index.json").await?;
    let index = Arc::new(MapIndex::decode(&index_bytes)?);
    ensure!(
        index.area == "centrum",
        "probe is pinned to actual centrum CRS"
    );
    let id = TileId(4, 8);
    let context = Arc::new(TileSources::fetch(&source).await?);
    let prepared = TileBytes::fetch(&source, &index, id)
        .await?
        .build_with_sources(index.clone(), Some(context))?;
    ensure!(
        prepared.sound.is_ok(),
        "effective tile context unavailable: {:?}",
        prepared.sound.as_ref().err()
    );
    let road = prepared
        .world
        .carriageway_mask()
        .context("shared world road field unavailable")?;
    let without_context = TileBytes::fetch(&source, &index, id)
        .await?
        .build(index.clone())?;
    ensure!(
        without_context.world.road_at(-1100., 700.).is_none(),
        "unprepared source field became clear pavement"
    );
    ensure!(
        without_context.world.carriageway_error().is_some(),
        "missing source field diagnostic omitted"
    );
    ensure!(
        without_context.chunks.len() == prepared.chunks.len(),
        "optional road field changed coarse readiness"
    );
    ensure!(
        prepared.world.retained_bytes()? - prepared.world.carriageway_bytes()
            == without_context.world.retained_bytes()? - without_context.world.carriageway_bytes(),
        "mask heap was not charged exactly once"
    );
    drop(without_context);
    std::fs::write(out.join("carriageway.bin"), road.cells())?;
    let raw = std::fs::read(transit_dir.join("buses.json"))?;
    let routes = buses::Routes::decode(&raw)?;
    let mut shards = Vec::new();
    for (i, present) in routes.shards.iter().enumerate() {
        if *present {
            shards.push((
                i,
                std::fs::read(transit_dir.join(format!("bus-timetable-{i}.json")))?,
            ));
        }
    }
    let mut stops =
        native_departures::Prepared::decode(&raw, shards.iter().map(|(i, b)| (*i, b.as_slice())))?;
    let target = stops
        .stops
        .stops
        .iter()
        .position(|s| s.platform.as_deref() == Some("U361Z4P"))
        .context("real194 target missing")?;
    let stop = &mut stops.stops.stops[target];
    let before = [stop.x, stop.y];
    let bounds = prepared.world.bounds;
    ensure!(
        before[0] - 30. >= bounds[0]
            && before[0] + 30. < bounds[2]
            && before[1] - 30. >= bounds[1]
            && before[1] + 30. < bounds[3],
        "need neighbor receipts for complete30m query"
    );
    let nav = prepared.navigation.map_err(anyhow::Error::msg)?;
    let mut graph = DriveGraph::default();
    let receipt = graph.add_batch(nav.drive)?;
    let mut ground = Probe {
        world: &prepared.world,
    };
    let placement = buses::place(stop, receipt.edges(), &mut ground)?;
    ensure!(
        placement == buses::Placement::Placed,
        "real stop cannot place: {placement:?}"
    );
    let placed = [stop.x, stop.y];
    ensure!(
        ground.road_at(placed[0], placed[1]) == Some(false),
        "placed pavement must be a known off-road field value"
    );
    ensure!(
        safe(&ground, stop.x, stop.y),
        "placed stop is not actually supported"
    );
    let mut start = None;
    for offset in [0., 1., -1., 2., -2.] {
        let x = stop.x + offset;
        let y = stop.y - 20.;
        if (0..=80).all(|n| safe(&ground, x, y + f64::from(n) * 0.25)) {
            start = Some([x, y]);
            break;
        }
    }
    let start = start.context("no safe native20m northbound approach; do not write a save")?;
    let mut game = Game::default();
    game.walker.x = start[0];
    game.walker.y = start[1];
    game.car = Car::new(start[0] - 2., start[1] + 5., game.walker.h);
    game.refresh_support(&ground);
    let initial = game.clone();
    let mut trace = Vec::new();
    let mut near = false;
    for frame in 0..400 {
        ensure!(
            game.step_ready(&ground, 1. / 60.),
            "CPU game support became unavailable"
        );
        game.tick(
            &ground,
            Controls {
                throttle: 1.,
                ..Default::default()
            },
            1. / 60.,
        );
        ensure!(
            safe(&ground, game.walker.x, game.walker.y)
                && game.walker.flight.is_none()
                && game.collisions == 0,
            "ordinary native walker hit invalid support"
        );
        if frame % 60 == 0 {
            trace.push(json!({"frame":frame,"x":game.walker.x,"y":game.walker.y,"support":game.walker_support}));
        }
        if stops.stops.at(game.walker.x, game.walker.y, None) == Some(target) {
            near = true;
            break;
        }
    }
    ensure!(
        near,
        "ordinary native walk did not reach actual target board"
    );
    let profile = out.join("profile");
    let progress = Progress::new(
        PragueTime {
            day: 0,
            seconds: 43200.,
        },
        334.,
    )?;
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs_f64()
        * 1000.;
    // Same explicit fresh-session fields as native saves::WriteJob::capture_fields.
    // These describe this new isolated profile, never an imported document.
    let street = serde_json::value::to_raw_value(&json!(null))?;
    let weather = serde_json::value::to_raw_value(
        &json!({"kind":progress.weather.kind(),"fixed":progress.weather.fixed}),
    )?;
    let jobs = serde_json::value::to_raw_value(&json!({"done":{},"failed":0,"earned":0}))?;
    let rep = serde_json::value::to_raw_value(&json!({}))?;
    let data = persistence::live::capture_fresh(
        &index,
        persistence::live::FreshCaptureInput {
            at,
            pose: persistence::live::LocalPose {
                east: start[0],
                north: start[1],
                heading: initial.walker.h,
            },
            clock: &progress.clock,
            wallet: &progress.wallet,
            health: &progress.health,
            street: &street,
            heat: 0.,
            season: Some(progress.season_day),
            weather: &weather,
            jobs: &jobs,
            rep: &rep,
            car: persistence::live::FreshCar::OnFoot,
            ticket: persistence::live::FreshTicket::Absent,
        },
    )?;
    let mut store = persistence::FileStorage::open(&profile)?;
    let encoded = persistence::encode(&data)?;
    store.set_item(&persistence::key("hand:1"), &encoded)?;
    let loaded =
        persistence::read_save(&store, "hand:1", &index.area).context("source save read failed")?;
    let resume = persistence::live::prepare_restore(&loaded, &index)?;
    ensure!(resume.car.is_none(), "onfoot seed unexpectedly owns a car");
    ensure!(
        (resume.target[0] - start[0]).abs() < 1e-5 && (resume.target[1] - start[1]).abs() < 1e-5,
        "saved geography did not roundtrip"
    );
    let saturday = data.patched([SavePatch::set(&["clock"], json!(5. * 86400. + 43200.))])?;
    store.set_item(
        &persistence::key("hand:2"),
        &persistence::encode(&saturday)?,
    )?;
    let descriptor = stops.routes.sign_descriptor(&stops.stops.stops[target])?;
    let report = json!({"profile":"NativeKnown actual tile CPU support +source carriageway +exact source placement; no GPU/actor/visual claim","world":world_dir,"transit":transit_dir,"tile":[4,8],"stop_index":target,"platform":"U361Z4P","before":before,"placed":placed,"angle":stops.stops.stops[target].angle,"height":ground.height(placed[0],placed[1]),"descriptor":descriptor,"bounds":bounds,"carriageway_bytes":road.retained_bytes(),"carriageway_work":road.work(),"carriageway_sha256":sop_world::asset_hash::sha256(road.cells()),"start":start,"start_height":ground.height(start[0],start[1]),"start_support":initial.walker_support,"walked":game.distance_walked,"final":[game.walker.x,game.walker.y],"trace":trace,"clock_monday":progress.clock.t,"clock_saturday":5.*86400.+43200.,"save_dir":profile,"slot":"hand:1","jump_slot":"hand:2"});
    std::fs::write(out.join("report.json"), serde_json::to_vec_pretty(&report)?)?;
    let retired = Arc::downgrade(&prepared.world);
    let recovery_owner = prepared.world.clone();
    drop(prepared.world);
    ensure!(
        retired.upgrade().is_some(),
        "retained recovery owner lost shared road tile"
    );
    drop(recovery_owner);
    ensure!(
        retired.upgrade().is_none(),
        "retired world/mask retained by another hidden owner"
    );
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
