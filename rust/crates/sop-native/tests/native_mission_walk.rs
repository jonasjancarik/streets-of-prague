//! Read-only query integrity on explicit CPU cells, plus the actual reported
//! Andel native tile. No alternative walker, game scene or GPU admission.
#[path = "../src/native_mission_walk.rs"]
mod native_mission_walk;
#[allow(dead_code)]
#[path = "../src/navigation.rs"]
mod navigation;
use native_mission_walk::{Reply, query};
use navigation::Navigation;
use sop_core::{
    play::{Game, Ground},
    routing::WalkSpot,
};
use sop_world::{
    MapIndex,
    streaming::{Coverage, TileId},
};
use std::{cell::Cell, sync::Arc};
fn index() -> Arc<MapIndex> {
    Arc::new(MapIndex::decode(br#"{"format":2,"area":"fixture","built":"walk","size":[500,250],"origin":[0,0],"tile":250,"cols":2,"rows":1,"tiles":[[0,0,0],[1,0,0]],"terrain":{"n":2,"step":250}}"#).unwrap())
}
fn setup(second: bool, level: i32) -> (Navigation, Coverage) {
    let index = index();
    let coverage = Coverage::new(&index);
    let mut nav = Navigation::default();
    let wanted = if second {
        vec![TileId(0, 0), TileId(1, 0)]
    } else {
        vec![TileId(0, 0)]
    };
    nav.reconcile_metadata(index, 1, &wanted).unwrap();
    while let Some(work) = nav.next_metadata_work().unwrap() {
        let id = work.tile();
        let x = id.0 as f64 * 250.;
        let edge = if id.0 == 0 {
            serde_json::json!({"id":"first","u":"a","v":"b","hw":"footway","pts":[[20,50],[250,50]],"width":2,"level":level})
        } else {
            serde_json::json!({"id":"second","u":"b","v":"c","hw":"footway","pts":[[250,50],[480,50]],"width":2,"level":level})
        };
        let raw=serde_json::to_vec(&serde_json::json!({"i":id.0,"j":id.1,"box":[x,0.,x+250.,250.],"drive":[],"walk":[edge]})).unwrap();
        assert_eq!(
            nav.complete_metadata(work.prepare(raw)).unwrap(),
            navigation::MetadataCompletion::Installed
        );
    }
    (nav, coverage)
}
struct Cells {
    approach: Option<(f64, f64)>,
    level: i32,
    wall: bool,
    fence:bool,
    missing: bool,
    missing_goal: bool,
    unloaded: bool,
    calls: Cell<usize>,
}
impl Ground for Cells {
    fn unloaded_tile(&self, x: f64, y: f64) -> bool { self.unloaded && !self.ready(x, y) }
    fn walker_fence(&self,x:f64,y:f64,up:f64,ground:Option<f64>)->Result<bool,sop_core::network::NetworkError>{
        assert_eq!((up,ground),(0.,Some(f64::from(self.level)*10.)));
        Ok(self.fence&&x>440.&&y>52.)
    }
    fn ready(&self, x: f64, y: f64) -> bool {
        !self.missing
            && !(self.missing_goal && x > 440. && y > 52.)
            && x >= 0.
            && y >= 0.
            && x < 500.
            && y < 250.
    }
    fn height(&self, x: f64, y: f64) -> f64 {
        assert!(self.ready(x, y));
        0.
    }
    fn terrain_height(&self, x: f64, y: f64) -> f64 {
        assert!(self.ready(x, y));
        self.approach.unwrap().1
    }
    fn level_height(&self, x: f64, y: f64, l: i32) -> f64 {
        assert!(self.ready(x, y));
        if l == self.level && self.approach.is_none_or(|(edge, _)| y > edge) {
            f64::from(l) * 10.
        } else {
            f64::NAN
        }
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        panic!("query must use actual level-qualified cells")
    }
    fn cell_at(&self, x: f64, y: f64, l: i32, z: f64) -> u8 {
        assert!(self.ready(x, y));
        assert_eq!(l, self.level);
        assert_eq!(z, f64::from(l) * 10.);
        self.calls.set(self.calls.get() + 1);
        u8::from(self.wall && x > 440. && y > 52.)
    }
}
fn game(level: i32) -> Game {
    let mut game = Game::default();
    game.walker.x = 30.;
    game.walker.y = 45.;
    game.walker_support.level = Some(level);
    game.walker_support.height = Some(f64::from(level) * 10.);
    game
}
fn cells(level: i32) -> Cells {
    Cells {
        approach: None,
        level,
        wall: false,
        fence:false,
        missing: false,
        missing_goal: false,
        unloaded: false,
        calls: Cell::new(0),
    }
}
fn goal() -> WalkSpot {
    WalkSpot {
        x: 450.,
        y: 55.,
        level: None,
    }
}

#[test]
fn connector_uses_terrain_only_at_the_level_boundary() {
    for level in [-1, 1] {
        let (nav, coverage) = setup(true, level);
        let mut world = cells(level);
        let me = game(level);
        let z = me.walker_support.height.unwrap();
        world.approach = Some((45., z - 0.75));
        assert!(matches!(query(&nav, &coverage, &world, &me, goal()), Reply::Ready { .. }));
        world.approach = Some((45., z - 0.751));
        assert!(matches!(query(&nav, &coverage, &world, &me, goal()), Reply::NoRoute { .. }));
        world.approach = Some((46., z));
        assert!(matches!(query(&nav, &coverage, &world, &me, goal()), Reply::NoRoute { .. }));
    }
}

#[test]
fn sliced_walk_preserves_connectors_and_releases_both_graphs() {
    use native_mission_walk::advance;
    let (nav, coverage) = setup(true, 0);
    let (replacement, _) = setup(true, 0);
    assert_eq!(nav.revision(), replacement.revision());
    let bytes = || nav.walk.budget().usage().bytes;
    let base = bytes();
    for case in ["finish", "retarget", "replace", "missing", "cancel"] {
        let mut world = cells(0);
        let mut me = game(0);
        let mut pending = None;
        let mut time = 0.;
        assert!(advance(&mut pending, &nav, &coverage, &world, &me, goal(), &mut || {
            time += 2.;
            time
        }).is_none());
        assert!(pending.is_some() && bytes() > base);
        if case == "cancel" {
            drop(pending);
        } else {
            me.walker.x += 1.;
            let mut to = goal();
            if case == "retarget" { to.x -= 20.; }
            world.missing = case == "missing";
            let current = if case == "replace" { &replacement } else { &nav };
            let reply = advance(&mut pending, current, &coverage, &world, &me, to, &mut || 0.).unwrap();
            assert!(pending.is_none());
            if world.missing {
                assert!(matches!(reply, Reply::Unready { .. }));
            } else {
                let origin = if case == "finish" { game(0) } else { me };
                let expected = query(current, &coverage, &world, &origin, to);
                assert!(matches!(expected, Reply::Ready { .. }));
                assert_eq!(serde_json::to_value(reply).unwrap(), serde_json::to_value(expected).unwrap(), "{case}");
            }
        }
        assert_eq!(bytes(), base, "{case}");
        assert_eq!(replacement.walk.budget().usage().bytes, base, "{case}");
    }
}

#[test]
fn actual_start_connector_level_and_reply_lease_are_read_only() {
    for level in [0, 1] {
        let (nav, coverage) = setup(true, level);
        let world = cells(level);
        let game = game(level);
        assert!(
            !game.walker_support.grounded,
            "normal native support flag is not an airborne test"
        );
        let before = serde_json::to_string(&game).unwrap();
        let usage = nav.walk.budget().usage().bytes;
        let revision = nav.revision();
        let reply = query(&nav, &coverage, &world, &game, goal());
        let json = serde_json::to_value(&reply).unwrap();
        assert_eq!(json["state"], "ready", "{json}");
        assert_eq!(json["from"]["level"], level);
        assert!(json["goal"]["level"].is_null());
        assert_eq!(json["start_access"], true);
        assert_eq!(json["start_gap"], 5.);
        assert_eq!(json["reached"], true);
        assert_eq!(json["nearest_path"], false);
        assert_eq!(json["gap"], 0.);
        assert_eq!(
            json["points"].as_array().unwrap().len(),
            json["stations"].as_array().unwrap().len()
        );
        assert!(world.calls.get() > 0);
        assert!(nav.walk.budget().usage().bytes > usage);
        drop(reply);
        assert_eq!(nav.walk.budget().usage().bytes, usage);
        assert_eq!(nav.revision(), revision);
        assert_eq!(serde_json::to_string(&game).unwrap(), before);
        let block = nav
            .walk
            .budget()
            .reserve_memory(nav.walk.budget().limits().bytes - usage - 400_000)
            .unwrap();
        let reply=query(&nav,&coverage,&world,&game,goal());
        assert!(matches!(reply,Reply::Ready{..}),"actual obligations fit400000B");drop(reply);
        let pressured=nav.walk.budget().usage().bytes;
        let exhausted=nav.walk.budget().reserve_memory(nav.walk.budget().limits().bytes-pressured).unwrap();
        assert!(matches!(
            query(&nav, &coverage, &world, &game, goal()),
            Reply::Error { kind: "limit", .. }
        ));
        assert_eq!(nav.walk.budget().usage().bytes,nav.walk.budget().limits().bytes);
        drop(exhausted);assert_eq!(nav.walk.budget().usage().bytes,pressured);
        drop(block);
        assert_eq!(nav.walk.budget().usage().bytes, usage);
    }
}
#[test]
fn missing_graph_support_outside_and_known_blocked_goal_remain_distinct() {
    let (nav, coverage) = setup(false, 0);
    let world = cells(0);
    let mut me = game(0);
    assert!(matches!(
        query(&nav, &coverage, &world, &me, goal()),
        Reply::Missing {
            tile: TileId(1, 0),
            ..
        }
    ));
    let (nav, coverage) = setup(true, 0);
    let mut missing = cells(0);
    missing.missing = true;
    assert!(matches!(
        query(&nav, &coverage, &missing, &me, goal()),
        Reply::Unready { .. }
    ));
    me.walker_support.height = None;
    assert!(matches!(
        query(&nav, &coverage, &world, &me, goal()),
        Reply::Unready { .. }
    ));
    me.walker_support.height = Some(f64::NAN);
    assert!(matches!(
        query(&nav, &coverage, &world, &me, goal()),
        Reply::Error {
            kind: "invalid",
            ..
        }
    ));
    me = game(0);
    me.driving = true;
    assert!(matches!(
        query(&nav, &coverage, &world, &me, goal()),
        Reply::Unready { .. }
    ));
    me.driving = false;
    assert!(matches!(
        query(&nav, &coverage, &world, &me, WalkSpot { x: 510., ..goal() }),
        Reply::Outside { .. }
    ));
    let mut blocked = cells(0);
    blocked.wall = true;
    let reply = query(&nav, &coverage, &blocked, &me, goal());
    let json = serde_json::to_value(&reply).unwrap();
    assert_eq!(json["state"], "ready", "{json}");
    assert_eq!(json["reached"], true);
    assert_eq!(json["nearest_path"], true);
    assert_eq!(json["gap"], 5.);
    assert_eq!(
        json["points"].as_array().unwrap().last().unwrap(),
        &serde_json::json!([450., 50.]),
        "blocked pin was advertised as walkable"
    );
    let mut fenced=cells(0);
    fenced.fence=true;
    let stopped=serde_json::to_value(query(&nav,&coverage,&fenced,&me,goal())).unwrap();
    assert_eq!(stopped["nearest_path"],true);
    assert_eq!(stopped["gap"],5.);
    fenced.fence=false;
    let open=serde_json::to_value(query(&nav,&coverage,&fenced,&me,goal())).unwrap();
    assert_eq!(open["nearest_path"],false);
    assert_eq!(open["gap"],0.);
    let mut missing_pin = cells(0);
    missing_pin.missing_goal = true;
    assert!(
        matches!(
            query(&nav, &coverage, &missing_pin, &me, goal()),
            Reply::Unready { .. }
        ),
        "unknown goal approach became clear/nearest-path"
    );
    missing_pin.unloaded = true;
    let remote = serde_json::to_value(query(&nav, &coverage, &missing_pin, &me, goal())).unwrap();
    assert_eq!(remote["nearest_path"], true);
    assert_eq!(remote["gap"], 5.);
    missing_pin.missing = true;
    assert!(matches!(query(&nav, &coverage, &missing_pin, &me, goal()), Reply::Unready { .. }));
}

struct Files(std::path::PathBuf);
impl sop_world::AssetSource for Files {
    async fn read_optional(&self,p:&str)->anyhow::Result<Option<Vec<u8>>>{
        match std::fs::read(self.0.join(p)){
            Ok(v)=>Ok(Some(v)),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())
        }
    }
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
#[test]
fn actual_andel_road_end_has_a_native_world_walking_path_not_a_driving_shortcut()
-> anyhow::Result<()> {
    use sop_world::{
        streaming::{Budget, Cache, Demand},
        tile_job::TileBytes,
    };
    let source = Files(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"),
    );
    let index = Arc::new(MapIndex::decode(&std::fs::read(
        source.0.join("index.json"),
    )?)?);
    let coverage = Coverage::new(&index);
    let from = [-4498.67660754, 1326.74400398];
    let goal = WalkSpot {
        x: -4496.9603449,
        y: 1366.5748773,
        level: None,
    };
    let tile = coverage.at(from).unwrap();
    assert_eq!(coverage.at([goal.x, goal.y]), Some(tile));
    let sources=Arc::new(immediate(sop_world::tile_sources::TileSources::fetch(&source))?);
    let prepared = immediate(TileBytes::fetch(&source, &index, tile))?
        .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested)
        .build_with_sources(index,Some(sources))?;
    assert!(prepared.mapped_fences.as_ref().is_ok_and(Option::is_some));
    let world = prepared.world.clone();
    let mut cache = Cache::new(Budget {
        tiles: 1,
        jobs: 1,
        cpu_bytes: 256 * 1024 * 1024,
        gpu_bytes: 1,
    })?;
    cache.reconcile([Demand { cpu_required: false, gpu_requested: true,
        tile,
        priority: 0,
        required: true,
    }])?;
    let ticket = cache.requests()[0];
    let bytes = prepared.cpu_budget_bytes;
    assert!(cache.finish(ticket, Ok((prepared, bytes))));
    let mut nav = Navigation::default();
    nav.queue(ticket);
    nav.install_next(&cache);
    let mut actor = Game::default();
    actor.walker.x = from[0];
    actor.walker.y = from[1];
    actor.walker_support.place(&world, from[0], from[1], 0);
    let usage = nav.walk.budget().usage().bytes;
    let reply = query(&nav, &coverage, &world, &actor, goal);
    let json = serde_json::to_value(&reply)?;
    eprintln!("actual Andel walking reply {json}");
    assert_eq!(json["state"], "ready", "{json}");
    assert_eq!(json["start_access"], true);
    assert!(json["reached"] == true || json["nearest_path"] == true);
    assert!(
        json["gap"].as_f64().unwrap() <= 10.,
        "actual native final walk still cannot enter unchanged Source12m task radius: {json}"
    );
    assert!(json["length"].as_f64().unwrap() > 30.);
    drop(reply);
    assert_eq!(nav.walk.budget().usage().bytes, usage);
    Ok(())
}

#[test]
#[ignore="requires actual Prague Source assets; CPU only"]
fn actual_current_swan_bank_uses_source_world_and_authentic_network()->anyhow::Result<()>{
    use sop_world::{AssetSource,tile_job::TileBytes,tile_sources::TileSources};
    struct BoatFiles(std::path::PathBuf);
    impl AssetSource for BoatFiles{
        async fn read(&self,p:&str)->anyhow::Result<Vec<u8>>{Ok(std::fs::read(self.0.join(p))?)}
        async fn read_optional(&self,p:&str)->anyhow::Result<Option<Vec<u8>>>{match std::fs::read(self.0.join(p)){Ok(v)=>Ok(Some(v)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
    }
    let files=BoatFiles(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index=Arc::new(MapIndex::decode(&immediate(files.read("index.json"))?)?);
    let coverage=Coverage::new(&index);let tile=TileId(53,61);
    let bank=[-3990.0243323100317,2261.4014080019324];assert_eq!(coverage.at(bank),Some(tile));
    let sources=Arc::new(immediate(TileSources::fetch(&files))?);
    let catalogue=Arc::new(sop_world::native_bins::Catalogue::decode(index.clone(),&immediate(files.read("street-furniture.json"))?,&immediate(files.read("lamps.bin.gz"))?)?);
    let prepared=immediate(TileBytes::fetch(&files,&index,tile))?
        .with_source_ground().with_standing_request(sop_world::standing_trees::Request::Requested)
        .with_land_use_request(sop_world::land_use::Request::Requested)
        .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested)
        .with_static_tram_request(sop_world::static_tram::Request::Requested)
        .build_with_sources_and_coverage_and_bins(index.clone(),Some(sources),&[],Some(catalogue),||false)?;
    let world=prepared.world.clone();assert!(world.source_ground&&world.standing.is_some());
    let benches=prepared.benches.as_ref().unwrap().as_ref().unwrap().clone();
    let raw=immediate(files.read("tiles/53_61.json"))?;
    let input=sop_world::navigation::Input::prepare_metadata(&index,tile,&raw,&||false)?;
    let mut graph=sop_core::network::WalkGraph::with_budget(sop_core::network::GraphBudget::new(Default::default()));
    let _lease=graph.add_batch(input.walk)?;let before=graph.budget().usage().bytes;
    let reply=native_mission_walk::boat::query(&graph,&coverage,&*world,&|p|world.water_at(p[0],p[1]),bank,1);
    assert!(reply.missing().is_none());
    let native_mission_walk::boat::Approach::Ready{points,edge,entry,world_queries,query_wall_ms,..}=&reply else{panic!("actual bank query: {reply:?}")};
    assert_eq!(points.last(),Some(&bank));assert_eq!(points.first(),Some(entry));
    assert!(graph.edges().iter().any(|e|e.raw().id==*edge));assert!(*world_queries<=2_000_000);
    for pair in points.windows(2){let n=((pair[0][0]-pair[1][0]).hypot(pair[0][1]-pair[1][1])/0.1).ceil()as usize;
        for k in 0..=n{let t=k as f64/n.max(1)as f64;let p=[pair[0][0]+(pair[1][0]-pair[0][0])*t,pair[0][1]+(pair[1][1]-pair[0][1])*t];
            for a in [[0.,0.],[0.3,0.],[-0.3,0.],[0.,0.3],[0.,-0.3]]{let q=[p[0]+a[0],p[1]+a[1]];let z=sop_core::support::surface(&*world,q[0],q[1],0);
                assert_eq!(world.water_at(q[0],q[1]),Some(false));assert_eq!(benches.standing_cell(world.cell_at(q[0],q[1],0,z),q[0],q[1],0,|_|false),0);
            }
        }
    }
    eprintln!("actual swan approach {edge}, {world_queries} World queries, {query_wall_ms}ms");
    assert_eq!(graph.budget().usage().bytes-before,4*1024*1024);drop(reply);assert_eq!(graph.budget().usage().bytes,before);
    Ok(())
}

#[test]
fn actual_western_portal_queries_keep_source_access_and_levels() -> anyhow::Result<()> {
    use sop_world::{AssetSource, tile_job::TileBytes, tile_sources::TileSources};
    let files = Files(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"),
    );
    let index = Arc::new(MapIndex::decode(&immediate(files.read("index.json"))?)?);
    let coverage = Coverage::new(&index);
    let sources = Arc::new(immediate(TileSources::fetch(&files))?);
    let tile = immediate(TileBytes::fetch(&files, &index, TileId(51, 61)))?.build_r1(
        index.clone(),
        Some(sources),
        None,
        || false,
    )?;
    let mut nav = Navigation::default();
    nav.reconcile_metadata(index, 1, &[TileId(51, 61)])?;
    while let Some(work) = nav.next_metadata_work()? {
        let id = work.tile();
        let raw = immediate(files.read(&format!("tiles/{}_{}.json", id.0, id.1)))?;
        assert_eq!(
            nav.complete_metadata(work.prepare(raw))?,
            navigation::MetadataCompletion::Installed
        );
    }
    let ring = &tile.world.tiles[0].metadata.structures[0].polys[1][0];
    let (a, b) = (ring[0], ring[1]);
    let length = (b[0] - a[0]).hypot(b[1] - a[1]);
    let portal = [a[0] + (b[0] - a[0]) * 0.8, a[1] + (b[1] - a[1]) * 0.8];
    let normal = [-(b[1] - a[1]) / length, (b[0] - a[0]) / length];
    let outside = [portal[0] + normal[0] * 1.5, portal[1] + normal[1] * 1.5];
    let inside = [portal[0] - normal[0] * 0.75, portal[1] - normal[1] * 0.75];
    for (from, level, to) in [
        ([-4486.08, 2365.33], 0, outside),
        (outside, 0, inside),
        (inside, -1, [-4482.18, 2348.42]),
        ([-4482.18, 2348.42], -1, inside),
        (inside, -1, outside),
    ] {
        let mut actor = Game::default();
        actor.walker.x = from[0];
        actor.walker.y = from[1];
        // Explicit CPU query fixtures, not a game placement/level transition.
        actor
            .walker_support
            .place(&tile.world, from[0], from[1], level);
        let target_level = if level == -1 && to == inside {
            Some(-1)
        } else {
            None
        };
        let reply = query(
            &nav,
            &coverage,
            &tile.world,
            &actor,
            WalkSpot {
                x: to[0],
                y: to[1],
                level: target_level,
            },
        );
        let json = serde_json::to_value(&reply)?;
        eprintln!("Western portal query from={from:?} level={level} goal={to:?} reply={json}");
        assert_eq!(json["state"], "ready");
        assert_eq!(json["start_access"], true);
        assert!(json["gap"].as_f64().unwrap() <= 0.5);
    }
    // The SAME Core walker/cursor/controls as the host, following ONLY returned
    // points. Initial fixtures above prove queries; this checks natural entry
    // and return without placing/changing a level between movement steps.
    let mut actor = Game::default();
    actor.car = sop_core::driving::Car::new(-4349.83, 2202.05, 0.);
    actor.view = sop_core::play::View::Eye;
    actor.walker.x = -4486.08;
    actor.walker.y = 2365.33;
    actor
        .walker_support
        .place(&tile.world, actor.walker.x, actor.walker.y, 0);
    let mut traversed = [false, false];
    let mut steps = 0usize;
    for to in [outside, inside, [-4482.18, 2348.42], inside] {
        let target_level = if actor.walker_support.level == Some(-1) && to == inside {
            Some(-1)
        } else {
            None
        };
        let json = serde_json::to_value(query(
            &nav,
            &coverage,
            &tile.world,
            &actor,
            WalkSpot {
                x: to[0],
                y: to[1],
                level: target_level,
            },
        ))?;
        assert_eq!(json["state"], "ready", "{json}");
        assert_eq!(json["start_access"], true);
        assert!(json["gap"].as_f64().unwrap() <= 0.5, "{json}");
        let points = json["points"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
            .collect::<Vec<_>>();
        let mut at = 0;
        let mut best = f64::INFINITY;
        let mut stalled = 0;
        while (actor.walker.x - to[0]).hypot(actor.walker.y - to[1]) > 0.25 {
            assert!(
                at < points.len(),
                "actual portal Way ended; actor={:?} support={:?} goal={to:?}",
                actor.walker,
                actor.walker_support
            );
            let p = points[at];
            let d = (actor.walker.x - p[0]).hypot(actor.walker.y - p[1]);
            if d < 0.2 {
                at += 1;
                best = f64::INFINITY;
                stalled = 0;
                continue;
            }
            let h = (p[1] - actor.walker.y).atan2(p[0] - actor.walker.x);
            let delta = h - actor.walker.h;
            actor.orbit(delta.sin().atan2(delta.cos()), 0.);
            actor.tick(
                &tile.world,
                sop_core::driving::Controls {
                    throttle: if d < 1. { 0.4 } else { 0.8 },
                    ..Default::default()
                },
                1. / 60.,
            );
            steps += 1;
            if actor.walker_support.level == Some(-1) {
                for (i, p) in [[-4482.18, 2348.42], [-4481.9, 2351.95]].iter().enumerate() {
                    traversed[i] |= (actor.walker.x - p[0]).hypot(actor.walker.y - p[1]) < 1.;
                }
            }
            if d < best - 0.03 {
                best = d;
                stalled = 0;
            } else {
                stalled += 1;
            }
            assert!(
                steps < 6000 && stalled < 240,
                "real portal walk obstructed; actor={:?} support={:?} goal={to:?}",
                actor.walker,
                actor.walker_support
            );
        }
        eprintln!(
            "Actual Core portal movement goal={to:?} level={:?} point={:?} steps={steps}",
            actor.walker_support.level,
            [actor.walker.x, actor.walker.y]
        );
    }
    assert!(traversed.into_iter().all(|v| v));
    assert_eq!(actor.walker_support.level, Some(-1));
    let mut obstruction = actor.clone();
    let wrong = serde_json::to_value(query(
        &nav,
        &coverage,
        &tile.world,
        &obstruction,
        WalkSpot {
            x: outside[0],
            y: outside[1],
            level: None,
        },
    ))?;
    assert_eq!(wrong["state"], "ready");
    let points = wrong["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()])
        .collect::<Vec<_>>();
    let mut at = 0;
    let mut best = f64::INFINITY;
    let mut stalled = 0;
    for _ in 0..2000 {
        let p = points[at];
        let d = (obstruction.walker.x - p[0]).hypot(obstruction.walker.y - p[1]);
        if d < 0.2 {
            at += 1;
            if at == points.len() {
                break;
            }
            best = f64::INFINITY;
            stalled = 0;
            continue;
        }
        let delta =
            (p[1] - obstruction.walker.y).atan2(p[0] - obstruction.walker.x) - obstruction.walker.h;
        obstruction.orbit(delta.sin().atan2(delta.cos()), 0.);
        obstruction.tick(
            &tile.world,
            sop_core::driving::Controls {
                throttle: 0.8,
                ..Default::default()
            },
            1. / 60.,
        );
        if d < best - 0.03 {
            best = d;
            stalled = 0;
        } else {
            stalled += 1;
        }
        if stalled >= 240 {
            break;
        }
    }
    assert!(
        stalled >= 240 && obstruction.walker_support.level == Some(-1),
        "existing level-less graph return limitation changed; inspect it honestly"
    );
    eprintln!(
        "Preserved level-less graph obstruction point={:?}",
        [obstruction.walker.x, obstruction.walker.y]
    );
    // Approved LOCAL ordinary exit, not a WalkingWay/access-certificate claim.
    let mut local_steps = 0;
    while (actor.walker.x - outside[0]).hypot(actor.walker.y - outside[1]) > 0.2 {
        let delta =
            (outside[1] - actor.walker.y).atan2(outside[0] - actor.walker.x) - actor.walker.h;
        actor.orbit(delta.sin().atan2(delta.cos()), 0.);
        actor.tick(
            &tile.world,
            sop_core::driving::Controls {
                throttle: 0.4,
                ..Default::default()
            },
            1. / 60.,
        );
        local_steps += 1;
        assert!(
            local_steps < 300,
            "authored local portal exit obstructed: {:?} {:?}",
            actor.walker,
            actor.walker_support
        );
    }
    assert_eq!(actor.walker_support.level, Some(0));
    eprintln!(
        "Actual local portal exit steps={local_steps} natural_level={:?} point={:?}",
        actor.walker_support.level,
        [actor.walker.x, actor.walker.y]
    );
    Ok(())
}
