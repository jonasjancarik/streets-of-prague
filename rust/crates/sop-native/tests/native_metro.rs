#[path = "../src/native_metro.rs"]
#[allow(dead_code)]
mod native_metro;
use native_metro::{Prepared, State};
use sop_core::play::Ground;
use std::sync::Arc;
struct FixtureGround(bool);
impl Ground for FixtureGround {
    fn ready(&self, _: f64, _: f64) -> bool {
        self.0
    }
    fn height(&self, _: f64, _: f64) -> f64 {
        3.
    }
    fn solid(&self, _: f64, _: f64) -> bool {
        false
    }
}
fn prepared(area: &str) -> Arc<Prepared> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../../public/data/{area}_now"));
    let index = Arc::new(
        sop_world::MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap(),
    );
    Arc::new(Prepared::decode(index, &std::fs::read(root.join("metro.json")).unwrap()).unwrap())
}
fn focus() -> [f64;2] { [-14., -32.] }
#[test]
fn metro_deck_waits_for_support_then_uses_original_entrance() {
    struct Deck(f64);
    impl Ground for Deck {
        fn ready(&self, _: f64, _: f64) -> bool { true }
        fn height(&self, _: f64, _: f64) -> f64 { self.0 }
        fn solid(&self, _: f64, _: f64) -> bool { true }
        fn each_level(&self, _: f64, _: f64, visit: &mut dyn FnMut(i32, f64)) {
            visit(1, self.0);
        }
    }
    let mut state = State::new(prepared("centrum"));
    let points: Vec<_> = state.placements().rows().iter().map(|r| r.point).collect();
    state.refresh(&Deck(f64::NAN), focus(), 100., true, 1.25).unwrap();
    assert!(state.placements().rows().iter().all(|r| !r.placed));
    state.refresh(&Deck(8.), focus(), 100., true, 1.25).unwrap();
    assert!(!state.instances().is_empty());
    for inst in state.instances() {
        let i = inst.key as usize;
        assert_eq!(state.placements().rows()[i].point, points[i]);
        assert_eq!(inst.root[3][1], 8.);
    }
}

#[test]
fn source_data_missing_height_worker_ownership_and_page_reset() {
    assert!(prepared("ujezd").source.is_none());
    let p = prepared("centrum");
    let mut state = State::new(p.clone());
    state
        .refresh(&FixtureGround(false), focus(), 100., true,1.25)
        .unwrap();
    assert_eq!(state.status().instances, 0);
    assert!(state.decode_request().unwrap().is_none());
    state
        .refresh(&FixtureGround(true), focus(), 100., true,1.25)
        .unwrap();
    assert!(state.status().instances > 0);
    let job = state.decode_request().unwrap().unwrap();
    assert!(state.decode_request().unwrap().is_none());
    state.reset_scene().unwrap();
    assert!(!state.complete(job.run()).unwrap());
    assert!(!state.status().decode_pending);
    state
        .refresh(&FixtureGround(true), focus(), 100., true,1.25)
        .unwrap();
    let job = state.decode_request().unwrap().unwrap();
    let completion = job.run();
    let mut foreign = State::new(p);
    assert!(!foreign.complete(completion).unwrap());
    // Original physical job remains pending if a foreign State sees its receipt.
    assert!(state.status().decode_pending);
    let mut state = State::new(prepared("centrum"));
    state
        .refresh(&FixtureGround(true), focus(), 100., true,1.25)
        .unwrap();
    let job = state.decode_request().unwrap().unwrap();
    assert!(state.complete(job.run()).unwrap());
    assert_eq!(state.status().detail_ready, 1);
    state.gpu_reset();
    assert_eq!(state.status().detail_ready, 1);
    let positions=state.instances().iter().map(|i|(i.key,i.station,i.root,i.angle)).collect::<Vec<_>>();
    for few in [1.,1.25,1.6,2.4]{
        state.refresh(&FixtureGround(true),focus(),100.,true,few).unwrap();
        assert_eq!(state.status().few_reach,Some(few));
        assert_eq!(state.status().detail_enter_m,Some(55.*few));assert_eq!(state.status().detail_keep_m,Some(55.*few*1.15));
        assert_eq!(state.instances().iter().map(|i|(i.key,i.station,i.root,i.angle)).collect::<Vec<_>>(),positions,"quality cannot re-place or replace an entrance");
        state.gpu_reset();assert_eq!(state.status().few_reach,Some(few),"GPU recreation retains the actual cached policy");
        assert!(state.status().detail_wanted<=sop_world::models::metro_markers::DETAIL_SLOTS);
    }

}

use sop_world::AssetSource;
struct Local(std::path::PathBuf);
impl AssetSource for Local {
    async fn read(&self, p: &str) -> anyhow::Result<Vec<u8>> {
        sop_world::validate_path(p)?;
        Ok(std::fs::read(self.0.join(p))?)
    }
    async fn read_optional(&self, p: &str) -> anyhow::Result<Option<Vec<u8>>> {
        sop_world::validate_path(p)?;
        match std::fs::read(self.0.join(p)) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

#[test]
#[ignore = "Production Prague tile preparation for the two transfer sites"]
fn prague_metro_multilevel_entrance_support() {
    use sop_world::{streaming::Coverage,tile_job::{TileBytes,physics_budget::WorkerBudget}};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
    let files = Local(root);
    let metro = prepared("praha");
    let index = metro.catalogue.index().clone();
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let context = Arc::new(rt.block_on(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let catalogue = Arc::new(sop_world::native_bins::Catalogue::decode(index.clone(),
        &rt.block_on(files.read("street-furniture.json")).unwrap(),
        &rt.block_on(files.read("lamps.bin.gz")).unwrap()).unwrap());
    let coverage = Coverage::new(&index);
    let mut checked = 0;
    for name in ["Malostranská","Staroměstská"] {
        let station = metro.catalogue.stations().iter().find(|s|s.name==name).unwrap();
        let focus = metro.catalogue.entrances()[station.entrances.start].point;
        let tile = coverage.at(focus).unwrap();
        let mut bytes = rt.block_on(TileBytes::fetch(&files, &index, tile)).unwrap()
            .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
            .with_mapped_fences_request(sop_world::mapped_fences::Request::Requested)
            .with_static_tram_request(sop_world::static_tram::Request::Requested)
            .with_ground_spacing(sop_world::ground_quality::Spacing { fine:4., flat:8. }).unwrap()
            .with_worker_budget(WorkerBudget::generated_within(WorkerBudget::Generated.bytes()).unwrap());
        rt.block_on(bytes.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));
        rt.block_on(bytes.fetch_traffic_signs(&files,&index,&context,Default::default(),&||false)).unwrap();
        let prepared = bytes.build_r1(index.clone(), Some(context.clone()), Some(catalogue.clone()), ||false).unwrap();
        let world = prepared.world;
        struct Page<'a>(&'a sop_world::bounded::World, &'a Coverage, sop_world::streaming::TileId);
        impl Ground for Page<'_> {
            fn ready(&self,x:f64,y:f64)->bool { self.1.at([x,y]) == Some(self.2) }
            fn solid(&self,x:f64,y:f64)->bool { self.0.blocked(x,y) }
            fn height(&self,x:f64,y:f64)->f64 { self.0.height(x,y) }
            fn each_level(&self,x:f64,y:f64,visit:&mut dyn FnMut(i32,f64)){self.0.each_level(x,y,visit);}
        }
        let page = Page(&world,&coverage,tile);
        let mut state = State::new(metro.clone());
        state.refresh(&page,focus,35.,true,1.25).unwrap();
        for key in station.entrances.clone() {
            let from = metro.catalogue.entrances()[key].point;
            let row = state.placements().rows()[key];
            assert!(row.placed && row.shown && !row.gone,"{name} {key} {row:?}");
            // Fixed production tiles. Keep the four independent first
            // walkable footprints, including the on-site east exit.
            let expected = match key {
                55 => [-3537.7,3222.4],
                56 => [-3496.6,3194.6],
                57 => [-3541.8,3208.7],
                58 => [-4020.,3466.9],
                _ => panic!("unexpected station entrance {key}"),
            };
            assert_eq!(row.point, expected);
            let [x,y] = row.point;
            for (dx,dy) in [(0.,0.),(1.,0.),(-1.,0.),(0.,1.),(0.,-1.)] {
                assert_eq!(sop_core::support::untracked_cell(&page,x+dx,y+dy),Some(0));
            }
            assert_eq!(row.height,Some(sop_core::support::guess(&page,x,y).1));
            println!("{name} {key} {tile:?} {from:?} -> {:?} {:?}",row.point,row.height);
            state.clear_walker_silhouette([x,y,row.height.unwrap()],true);
            let marker = state.instances().iter().find(|i|i.key as usize == key).unwrap();
            assert!(marker.shaft_fade > 0.9);
            state.clear_walker_silhouette([x,y,row.height.unwrap()+4.],true);
            let marker = state.instances().iter().find(|i|i.key as usize == key).unwrap();
            assert_eq!(marker.shaft_fade,0.);
            checked += 1;
        }
    }
    assert_eq!(checked,4);
}

#[test]
#[ignore = "CPU-only real Centrum tile preparation, run explicitly for entrance qualification"]
fn actual_centrum_entrance_support_probe() {
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/centrum_now");
    let source = Local(root.clone());
    let prepared = prepared("centrum");
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let index = prepared.catalogue.index().clone();
    let tile = sop_world::streaming::Coverage::new(&index)
        .at([-758.8, 1035.1])
        .unwrap();
    assert_eq!(tile, sop_world::streaming::TileId(5, 10));
    let bytes = rt
        .block_on(sop_world::tile_job::TileBytes::fetch(&source, &index, tile))
        .unwrap();
    let world = bytes.build(index).unwrap().world;
    struct Seed(Arc<sop_world::bounded::World>);
    impl Ground for Seed {
        fn ready(&self, x: f64, y: f64) -> bool {
            self.0.tiles.iter().any(|t| {
                x >= t.metadata.r#box[0]
                    && x < t.metadata.r#box[2]
                    && y >= t.metadata.r#box[1]
                    && y < t.metadata.r#box[3]
            })
        }
        fn height(&self, x: f64, y: f64) -> f64 {
            if self.ready(x, y) {
                self.0.height(x, y)
            } else {
                f64::NAN
            }
        }
        fn solid(&self, x: f64, y: f64) -> bool {
            !self.ready(x, y) || self.0.solid(x, y)
        }
        fn base_cell(&self, x: f64, y: f64) -> u8 {
            self.0.base_cell(x, y)
        }
    }
    let world = Seed(world);
    // Source resume requires the center AND four one-metre neighbors clear.
    // The old seed's south neighbor is blocked, so the correct Source search
    // moves that seed one metre east; preserve that finding as a regression.
    let place = |p: [f64; 2]| {
        sop_world::placement::nearest_walkable(
            |x, y| Ok(if world.0.blocked(x, y) { 255 } else { 0 }),
            p[0],
            p[1],
            150.,
        )
        .unwrap()
    };
    assert_eq!(place([-758.3, 1024.1]), [-757.3, 1024.1]);
    let start = [-758.3, 1024.6];
    assert_eq!(place(start), start);
    let hatch = [start[0] - 2., start[1] + 5.];
    for k in 0..=48 {
        let y = start[1] + (1030.5 - start[1]) * k as f64 / 48.;
        for dx in [-0.3, 0., 0.3] {
            assert!(
                world.ready(start[0] + dx, y)
                    && !world.solid(start[0] + dx, y)
                    && world.height(start[0] + dx, y).is_finite(),
                "actual ordinary walking support"
            );
        }
    }
    // Both genuine constructor coordinates and Source settled body-centre
    // offset, not a runtime pose modification. Probe their conservative union.
    for x in [-0.875, 0., 0.875] {
        for y in [-1.95, 0., 1.95 + 1.381] {
            let p = [hatch[0] + x, hatch[1] + y];
            assert!(
                world.ready(p[0], p[1])
                    && !world.solid(p[0], p[1])
                    && world.height(p[0], p[1]).is_finite(),
                "cold actual Hatch envelope"
            );
        }
    }
    let mut state = State::new(prepared);
    let eye = [-758.3, 1030.1];
    state.refresh(&world, eye, 35., true,1.25).unwrap();
    let station = state
        .prepared()
        .catalogue
        .stations()
        .iter()
        .position(|s| s.name == "Malostranská")
        .unwrap();
    let key = state.prepared().catalogue.stations()[station]
        .entrances
        .start;
    let placement = state.placements().rows()[key];
    assert!(
        placement.placed && placement.shown && !placement.gone,
        "{placement:?}"
    );
    assert!(world.ready(eye[0], eye[1]) && !world.solid(eye[0], eye[1]));
    let delta = [eye[0] - placement.point[0], eye[1] - placement.point[1]];
    let dot = delta[0] * placement.facing.sin() - delta[1] * placement.facing.cos();
    assert!(dot > 3., "real source-facing front position");
    println!(
        "{}",
        serde_json::json!({"map":"centrum_now","tile":[5,10],"station":"Malostranská","key":key,"source_point":[-758.8,1035.1],"placed":placement,"eye":eye,"height":world.height(eye[0],eye[1]),"front_dot":dot,"status":state.status()})
    );
}
