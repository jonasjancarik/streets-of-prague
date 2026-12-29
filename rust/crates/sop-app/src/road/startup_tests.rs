//! One real bridge-start regression: production World and cold Source owners.
use super::*;
use sop_world::{AssetSource,MapIndex,streaming::{Budget,Cache,TileId},tile_job::TileBytes,tile_sources::TileSources};
use std::{future::Future,path::PathBuf,task::{Context as TaskContext,Poll,Waker}};
struct Files(PathBuf);
impl AssetSource for Files{
 async fn read(&self,p:&str)->Result<Vec<u8>>{Ok(std::fs::read(self.0.join(p))?)}
 async fn read_optional(&self,p:&str)->Result<Option<Vec<u8>>>{match std::fs::read(self.0.join(p)){Ok(v)=>Ok(Some(v)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
}
fn ready<F:Future>(f:F)->F::Output{let mut f=std::pin::pin!(f);match f.as_mut().poll(&mut TaskContext::from_waker(Waker::noop())){Poll::Ready(v)=>v,_=>panic!("immediate real file fixture")}}
struct Worlds(Vec<Arc<sop_world::bounded::World>>);
impl Worlds{fn at(&self,x:f64,y:f64)->Option<&sop_world::bounded::World>{self.0.iter().find(|w|{let b=w.tiles[0].metadata.r#box;x>=b[0]&&y>=b[1]&&x<b[2]&&y<b[3]}).map(AsRef::as_ref)}}
impl Ground for Worlds{
 fn ready(&self,x:f64,y:f64)->bool{self.at(x,y).is_some()}
 fn height(&self,x:f64,y:f64)->f64{self.at(x,y).map_or(f64::NAN,|w|w.height(x,y))}
 fn cell_at(&self,x:f64,y:f64,l:i32,z:f64)->u8{self.at(x,y).map_or(255,|w|w.cell_at(x,y,l,z))}
 fn terrain_height(&self,x:f64,y:f64)->f64{self.at(x,y).map_or(f64::NAN,|w|w.terrain_height(x,y))}
 fn solid(&self,x:f64,y:f64)->bool{self.at(x,y).is_none_or(|w|w.solid(x,y))}
 fn base_cell(&self,x:f64,y:f64)->u8{self.at(x,y).map_or(255,|w|w.base_cell(x,y))}
 fn each_level(&self,x:f64,y:f64,v:&mut dyn FnMut(i32,f64)){if let Some(w)=self.at(x,y){w.each_level(x,y,v);}}
 fn has_levels(&self,x:f64,y:f64)->bool{self.at(x,y).is_some_and(|w|w.has_levels(x,y))}
 fn level_height(&self,x:f64,y:f64,l:i32)->f64{self.at(x,y).map_or(f64::NAN,|w|w.level_height(x,y,l))}
 fn raw_level_height(&self,x:f64,y:f64,l:i32)->f64{self.at(x,y).map_or(f64::NAN,|w|w.raw_level_height(x,y,l))}
}
#[test]
#[ignore="requires SOP_NATIVE_DATA=actual public/data/praha_now"]
fn actual_jiraskuv_quay_rejects_an_obstructed_footprint_before_construction() -> Result<()> {
    use sop_core::{play::foot_blocked, support::Support};
    let files = Files(PathBuf::from(std::env::var("SOP_NATIVE_DATA")?));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(TileSources::fetch(&files))?);
    let cache = Cache::<()>::new(Budget { cpu_bytes: 768*1024*1024, ..Budget::default() })?;
    let loan = cache.reserve_temporary_cpu(sop_world::tile_job::physics_budget::WorkerBudget::SourceSupport.bytes()).context("cold worker")?;
    let mut input = ready(TileBytes::fetch(&files, &index, TileId(53,59)))?;
    ready(input.fetch_shell(&files, &index, sop_world::building_shell::Request::Requested));
    let world = input.build_source_support_world(index.clone(), sources.clone(), || false)?.world;
    assert!(world.retained_bytes()? < loan.bytes());
    let mut graph = DriveGraph::default();
    let _batch = graph.add_batch(world.tiles[0].metadata.drive.iter().map(sop_world::roads::Street::graph_edge).collect::<Result<Vec<_>>>()?)?;
    let edges = graph.edges().iter().collect::<Vec<_>>();
    let selection = select(&graph, &edges, 0, [-4011.4125089311196, 1735.1710945044194])?;
    assert_eq!(selection.edge.raw().id, "8571419401>10174495021>0");
    let old = resolve(&selection, &world, None)?;
    let [x,y] = old.foot.context("Source start")?;
    assert!((x + 4012.8413680343806).hypot(y - 1742.1640426715821) < 1e-8);
    let mut s = Support::default();
    assert_eq!(s.track(&world,x,y), 0);
    assert!(foot_blocked(&s.view(&world),x,y));
    let fresh = resolve_fresh_foot(&selection, &world)?;
    let [a,b] = fresh.foot.context("actual tracked Foot start")?;
    assert!(fresh.ready);
    assert_eq!(old.omitted, fresh.omitted);
    let mut s = Support::default();
    assert_eq!(s.track(&world,a,b), 0);
    assert!(!foot_blocked(&s.view(&world),a,b));
    assert!(!foot_blocked(&s.view(&world),a - 0.1,b));
    assert!((a-x).hypot(b-y) <= 1.00001);
    println!("Jiráskův most Ground {:?} => {:?}, queries {}", old.foot, fresh.foot, fresh.foot_queries);
    Ok(())
}
#[test]
#[ignore="requires SOP_SOURCE_DATA=actual public/data/ujezd_now; no device"]
fn actual_legii_bridge_start_keeps_source_foot_original_and_starter_on_prepared_deck()->Result<()>{
 let files=Files(PathBuf::from(std::env::var("SOP_SOURCE_DATA")?));
 let index=Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
 let sources=Arc::new(ready(TileSources::fetch(&files))?);
 let cache=Cache::<()>::new(Budget{cpu_bytes:768*1024*1024,..Budget::default()})?;
 let loan=cache.reserve_temporary_cpu(sop_world::tile_job::physics_budget::WorkerBudget::SourceSupport.bytes()).context("actual same-Cache cold worker")?;
 let mut worlds=Worlds(Vec::with_capacity(2));
 for id in [TileId(3,2),TileId(2,2)]{let mut input=ready(TileBytes::fetch(&files,&index,id))?;ready(input.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));worlds.0.push(input.build_source_support_world(index.clone(),sources.clone(),||false)?.world);}
 let retained=worlds.0.iter().map(|w|w.retained_bytes()).collect::<Result<Vec<_>>>()?.into_iter().sum::<usize>();assert!(retained<loan.bytes());
 let mut graph=DriveGraph::default();let batch=graph.add_batch(worlds.0[0].tiles[0].metadata.drive.iter().map(sop_world::roads::Street::graph_edge).collect::<Result<Vec<_>>>()?)?;
 let edges=graph.edges().iter().collect::<Vec<_>>();let selection=select(&graph,&edges,0,[145.,-20.])?;
 assert_eq!(selection.edge.raw().id,"299059749>1225419809>0");assert!((selection.station-276.).abs()<1e-12);
 let plan=resolve(&selection,&worlds,None)?;assert!(plan.ready);assert_eq!(plan.omitted,None);assert_eq!(plan.bike_omitted,None);
 let fresh = resolve_fresh_foot(&selection,&worlds)?;
 assert_eq!(fresh.foot,plan.foot);
 assert_eq!(fresh.bike,plan.bike);
 let foot=plan.foot.context("actual Source foot")?;assert!((foot[0]-145.00766519302016).hypot(foot[1]+16.78143284649765)<1e-8,"must replay nearestWalkable, not just selected point");
 for p in [foot,[selection.pose[0],selection.pose[1]]]{assert_ne!(worlds.base_cell(p[0],p[1]),0);assert_eq!(sop_core::support::untracked_cell(&worlds,p[0],p[1]),Some(0));let mut support=sop_core::support::Support::default();assert_eq!(support.track(&worlds,p[0],p[1]),1);assert!((support.height.unwrap()-worlds.raw_level_height(p[0],p[1],1)).abs()<1e-12);}
 let mut draws=0;let mut random=||{draws+=1;0.5};
 let(profile,paint)=sop_core::traffic::source_constructor_profile(sop_core::vehicle::FourWheelClass::Hatch,&mut random)?;
 let car=Car::from_profile(profile,selection.pose[0],selection.pose[1],selection.pose[2]).context("real Source Hatch")?;
 let mut game=sop_core::play::Game::default();let mut player=crate::road_player::NativePlayerVehicle::default();
 player.replace_cold_source_original(&mut game,car,paint,None,&worlds).unwrap_or_else(|e|panic!("actual Original publication: {:?}",e.error));
 assert!(player.original_present());assert_eq!(game.car_support.level,Some(1));assert!((game.car_support.height.unwrap()-16.20635247473857).abs()<1e-5);
 let ids=sop_core::city_identity::CityIds::new(graph.budget(),8)?;player.publish_source_original(&mut game,&ids).map_err(|e|anyhow::anyhow!("same Original membership: {e:?}"))?;
 let p=plan.bike.context("actual Source starter pose")?;let mut support=sop_core::support::Support::default();support.track(&worlds,p[0],p[1]);
 let bike=Car::from_two_wheel(sop_core::two_wheel::Kind::Bike,p[0],p[1],p[2]).context("real Source Bike")?;
 let starter=sop_core::traffic::StartupBike::prepare(graph.budget(),&ids,bike,support,true)?.construct(&ids,&mut random)?.context("Source Bike retained")?;
 assert!(starter.is_source_startup_bike());assert_eq!(starter.support.level,Some(1));assert!(starter.support.height.unwrap()>15.);assert_eq!(draws,3);
 let g=&game.car.interaction_geometry;let door=g.doors.iter().find(|d|d.n==2).context("actual nearest front door")?;
 let along=(door.front+door.back)/2.-0.25;let left=door.side*(g.width/2.+0.55);let q=[game.car.x+game.car.h.cos()*along-game.car.h.sin()*left,game.car.y+game.car.h.sin()*along+game.car.h.cos()*left];
 assert!((q[0]-foot[0]).hypot(q[1]-foot[1])<1.);assert_eq!(sop_core::support::untracked_cell(&worlds,q[0],q[1]),Some(0));
 println!("actual Source bridge: selected={:?},foot={foot:?},Original level={:?}/height={:?},Bike={p:?}/level={:?},door2={q:?},worldBytes={retained},coldLoan={}",selection.pose,game.car_support.level,game.car_support.height,starter.support.level,loan.bytes());
 drop(starter);drop(player);drop(game);drop(edges);drop(selection);drop(batch);drop(graph);drop(worlds);drop(sources);drop(loan);assert_eq!(cache.counts().cpu_bytes,0);Ok(())
}

fn startup_tile(id: TileId) -> Result<sop_world::tile_job::PreparedTile> {
    let files = Files(PathBuf::from(std::env::var("SOP_NATIVE_DATA")?));
    let index = Arc::new(MapIndex::decode(&ready(files.read("index.json"))?)?);
    let sources = Arc::new(ready(TileSources::fetch(&files))?);
    let mut input = ready(TileBytes::fetch(&files, &index, id))?;
    ready(input.fetch_shell(&files, &index, sop_world::building_shell::Request::Requested));
    let catalogue = Arc::new(sop_world::native_bins::Catalogue::from_map(index.clone(), ready(files.read("street-furniture.json"))?, &ready(files.read("lamps.bin.gz"))?)?);
    input.with_source_ground()
        .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
        .with_standing_request(sop_world::standing_trees::Request::Requested)
        .build_with_sources_and_coverage_and_bins_and_physics(index, Some(sources), &[], Some(catalogue), true, || false)
}

struct Street<'a>(&'a sop_world::bounded::World, &'a sop_world::native_bins::Receipt);
impl Ground for Street<'_> {
    fn solid(&self,x:f64,y:f64)->bool { self.0.solid(x,y) }
    fn height(&self,x:f64,y:f64)->f64 { self.0.height(x,y) }
    fn road_at(&self,x:f64,y:f64)->Option<bool> { self.0.road_at(x,y) }
    fn starter_bay_clear(&self,x:f64,y:f64)->bool { self.0.starter_bay_clear(x,y) }
    fn starter_furniture_clear(&self,car:&Car,z:f64)->bool { self.1.starter_clear(car,z) }
    fn crossing_rail(&self, x: f64, y: f64, level: i32, tangent: [f64; 2]) -> bool {
        self.0.crossing_rail(x, y, level, tangent)
    }
}

#[test]
#[ignore = "requires SOP_NATIVE_DATA=actual Prague with street furniture"]
fn spojovaci_fresh_pair_stays_clear_of_both_tram_tracks() -> Result<()> {
    let tile = startup_tile(TileId(78, 66))?;
    let world = &tile.world;
    let street = Street(world, tile.bins.as_ref().unwrap().as_deref().unwrap());
    let mut graph = DriveGraph::default();
    let batch = graph.add_batch(world.tiles[0].metadata.drive.iter()
        .map(sop_world::roads::Street::graph_edge).collect::<Result<Vec<_>>>()?)?;
    let target = [2362.34, 3578.37];
    let mut search = StreetSearch::new(&graph, batch.edges().iter(), 1, target)?;
    let first = search.advance(&graph, 1)?.context("missing street")?;
    assert_eq!(first.edge.raw().id, "318031956>8533550691>0");
    assert_eq!(first.station, 54.);
    let p = resolve_fresh_foot(&first, &street)?;
    assert!(p.ready && p.omitted.is_none() && p.bike_omitted.is_none());
    let [x, y, _] = p.bike.unwrap();
    // The full bank carries the surveyed lane. Public tiles may
    // derive its centre from the way and kerbs instead.
    if first.edge.raw().source_lane.is_some() {
        assert!((x - 2356.791).hypot(y - 3576.493) < 0.02, "{x} {y}");
    }
    assert!(street.crossing_rail(x, y, 0, [0., 1.]));
    assert!(search.alternative(&street, &first, &p, false)?.is_none());
    let Some((bay, parked)) = search.alternative(&street, &first, &p, true)? else {
        for station in [45., 42., 39., 36., 33., 30., 27., 24.] {
            let point = first.edge.path().at(station);
            let alt = Selection::along(&first.edge, 1, station, point, 0., 0)?;
            let q = resolve_fresh_foot(&alt, &street)?;
            let [x, y] = alt.foot_target;
            eprintln!("Kerb {station}: pavement {:?}, bay {}, foot {}, car {:?}, bike {:?}, rail {}",
                street.road_at(x, y), street.starter_bay_clear(x, y), q.foot == Some(alt.foot_target),
                q.omitted, q.bike_omitted, alt.on_tracks(&q, &street));
        }
        anyhow::bail!("missing kerb clear of the tracks");
    };
    assert!(parked.ready && parked.omitted.is_none() && parked.bike_omitted.is_none());
    assert!(!bay.on_tracks(&parked, &street));
    assert!(search.alternative(&street, &bay, &parked, true)?.is_none());
    let [x, y, _] = parked.bike.unwrap();
    assert!(street.starter_bay_clear(x, y));
    assert_eq!(street.road_at(x, y), Some(false));
    assert!((x - target[0]).hypot(y - target[1]) <= 30.);
    println!("Spojovací fresh start {:?}, bike {:?} at {:.1}", bay.pose, parked.bike, bay.station);
    Ok(())
}

#[test]
#[ignore = "requires SOP_NATIVE_DATA=December 23 Prague"]
fn ujezd_memorial_starters_use_a_stable_kerb() -> Result<()> {
    let tile = startup_tile(TileId(51, 61))?;
    let world = tile.world.clone();
    let street = Street(&world, tile.bins.as_ref().unwrap().as_deref().unwrap());
    let old = Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, -4365.2932, 2423.0460, 1.5751).unwrap();
    assert_eq!(native_car::starter(&old, &street), Ok(native_car::Starter::Blocked));
    let mut graph = DriveGraph::default();
    let batch = graph.add_batch(world.tiles[0].metadata.drive.iter()
        .map(sop_world::roads::Street::graph_edge).collect::<Result<Vec<_>>>()?)?;
    let target = [-4381.498510442221, 2394.194652973886];
    let mut search = StreetSearch::new(&graph, batch.edges().iter(), 1, target)?;
    let stairs = search.advance(&graph, 1)?.context("missing street")?;
    let first = resolve(&stairs, &world, None)?;
    assert!(first.ready && first.omitted.is_some() && first.bike_omitted.is_some(),
        "stairs {:?}, bike {:?}, omissions {:?} {:?}", stairs.pose, first.bike, first.omitted, first.bike_omitted);
    let (bay, parked) = search.nearby_parking(&street, false)?.context("missing stable parking")?;
    assert!(parked.ready && parked.omitted.is_none() && parked.bike_omitted.is_none());
    assert_eq!(world.road_at(bay.pose[0], bay.pose[1]), Some(true));
    let bike = parked.bike.unwrap();
    assert!((bike[0] - bay.pose[0]).hypot(bike[1] - bay.pose[1]) <= 6.31);
    assert_eq!(world.road_at(bike[0], bike[1]), Some(false));
    // The first nominal bay on Vítězná is still in the tram turn.
    assert!((bay.pose[0] + 4362.45).hypot(bay.pose[1] - 2390.67) > 5.);
    assert!((bay.pose[0] + 4350.13).hypot(bay.pose[1] - 2390.4) > 5.);
    println!("Újezd parking {:?} {:?} on {}", bay.pose, parked.bike, bay.edge.raw().id);
    Ok(())
}

#[test]
fn sliced_street_search_resumes_exact_samples_and_breaks_ties_by_serial() -> Result<()> {
    let edge = |id: &str| serde_json::from_value::<sop_core::network::RawStreetEdge>(
        serde_json::json!({"id":id,"u":"a","v":"b","hw":"primary","width":6.,
            "name":"Test","pts":[[0.,0.],[60000.,0.]]})
    );
    let mut graph = DriveGraph::default();
    let batch = graph.add_batch(vec![edge("first")?, edge("second")?])?;
    let edges = batch.edges();
    let target = [59100., 0.];
    let expected = select(&graph, &[&edges[0], &edges[1]], 3, target)?;
    let mut scan = StreetSearch::new(&graph, [&edges[1], &edges[0], &edges[1]].into_iter(), 3, target)?;
    assert!(scan.advance(&graph, 3)?.is_none());
    assert!(scan.advance(&graph, 4).is_err());
    assert!(scan.advance(&graph, 3)?.is_none());
    let actual = scan.advance(&graph, 3)?.unwrap();
    assert!(Arc::ptr_eq(&actual.edge, &edges[0]));
    assert_eq!(actual.samples, expected.samples);
    assert_eq!(actual.station, 59100.);
    assert_eq!(actual.pose, expected.pose);
    Ok(())
}
