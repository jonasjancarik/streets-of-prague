//! One actual retained-R30 district, service owners and metadata publication.
//! The unrelated observed live-owner credit is retained, never hypothetical
//! destruction credit. No renderer, actor movement, clock or game RNG is used.
use super::*;
use crate::{native_crowd, native_fire, native_fire_assets, native_fire_particles,
    native_fire_sources, native_fire_view, native_fires, native_medical,
    native_medical_assets, native_medical_view, native_police_routes,
    native_service_packets, native_traffic};
use sop_core::{city_identity::CityIds,network::NetworkError};
use sop_world::{MapIndex,navigation::Input};

#[test]
#[ignore = "actual local Source assets and district; run in the coherent native batch"]
fn actual_all_services_metadata_query_and_birth_credit_coexist(){
    let public=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public");
    let root=public.join("data/praha_now");
    let index=Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
    let coverage=Coverage::new(&index);
    let mut nav=Navigation::default();
    // Exact union retained in R30 receipt1796325756598-6792, including its
    // metadata-only pages. The later producer is genuinely another Source tile.
    let tiles=[(49,60),(49,61),(49,62),(50,58),(50,59),(50,60),(50,61),(50,62),(50,63),(50,64),
        (51,58),(51,59),(51,60),(51,61),(51,62),(51,63),(51,64),(52,58),(52,59),(52,60),(52,61),(52,62),(52,63),
        (53,59),(53,60),(53,61),(53,62),(53,63),(48,58),(48,59),(49,58),(49,59),(55,61)];
    for (i,j) in tiles{
        let tile=TileId(i,j);let raw=std::fs::read(root.join(format!("tiles/{i}_{j}.json"))).unwrap();
        let input=Input::prepare_metadata_bounded(&index,tile,&raw,&||false,metadata::WORKER_BYTES).unwrap();
        let fingerprint=metadata::fingerprint(&input).unwrap();let batches=nav.add_input(input).unwrap();
        nav.tiles.insert(tile,TileReceipt{batches,fingerprint,index:index.clone(),worlds:0,metadata:true});
    }
    let ids=CityIds::new(nav.drive.budget(),1024).unwrap();
    let source=ids.allocate().unwrap();
    let traffic=native_traffic::NativeTraffic::new(&nav.drive,ids.clone(),native_traffic::Limits::default()).unwrap();
    let mut crowd=native_crowd::NativeCrowd::new_with_capacity(&nav.walk,ids,0,16).unwrap();
    let budget=nav.drive.budget().clone();
    let usage=budget.usage().bytes;
    const OBSERVED:usize=83_362_059;
    assert!(usage<=OBSERVED,"actual district/Traffic/Crowd must fit observed retained-owner context: {usage}");
    let _observed=budget.reserve_memory(OBSERVED-usage).unwrap();
    let runtime=tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let assets=crate::assets::Assets::new(public.to_str().unwrap()).unwrap();
    let cancel=std::sync::atomic::AtomicBool::new(false);
    // Sequential preparation matches production; the CPU cache worker credit
    // is separate from the Graph invoice tested here.
    let medical_assets=runtime.block_on(native_medical_assets::Assets::prepare(&assets,&cancel)).unwrap();
    let fire_assets=runtime.block_on(native_fire_assets::Assets::prepare(&assets,&cancel)).unwrap();
    let _medical=native_medical::State::new(&nav,&traffic,medical_assets).unwrap();
    let _brigade=native_fire::State::new(&nav,&traffic,fire_assets).unwrap();
    let _fires=native_fires::State::new(&nav.drive,1024).unwrap();
    let _sources=native_fire_sources::Sources::new(&nav.drive,1024).unwrap();
    let _particles=native_fire_particles::Particles::new(&nav.drive,1).unwrap();
    let _medical_view=native_medical_view::View::new(&budget,1024).unwrap();
    let _fire_view=native_fire_view::View::new(&budget,1024).unwrap();
    let _packets=native_service_packets::Packets::new(&nav.drive).unwrap();
    let mut routes=native_police_routes::State::new(&nav).unwrap();
    let new=index.tiles.iter().map(|t|TileId(t[0],t[1])).find(|t|!nav.tiles.contains_key(t)).unwrap();
    nav.reconcile_metadata(index.clone(),1,&[TileId(52,60),new]).unwrap();
    let work=nav.next_metadata_work().unwrap().expect("actual32MiB worker plus map pin must admit");
    let during_worker=budget.usage().bytes;
    let raw=std::fs::read(root.join(work.path())).unwrap();
    let finished=work.prepare(raw);
    assert_eq!(nav.complete_metadata(finished).unwrap(),MetadataCompletion::Installed,
        "actual input/fingerprint/new graph allocation must publish BEFORE worker releases its credit");
    let after_worker=budget.usage().bytes;
    assert!(after_worker<during_worker);
    let edge=nav.drive.edges().iter().find(|e|e.path().length()>20.).unwrap();
    let a=edge.path().at(2.);let b=edge.path().at(8.);let from=[a.x,a.y];let to=[b.x,b.y];
    // Admission may wait on incomplete metadata coverage, but credit pressure
    // is a typed transient result, never a failed Source dispatch/rerolled choice.
    let mut nearby=NearbyTiles::new(49).unwrap();coverage.around(from,40.,&mut nearby).unwrap();
    for &(_,tile)in nearby.entries(){
        if nav.tiles.contains_key(&tile){continue;}
        let raw=std::fs::read(root.join(format!("tiles/{}_{}.json",tile.0,tile.1))).unwrap();
        let input=Input::prepare_metadata_bounded(&index,tile,&raw,&||false,metadata::WORKER_BYTES).unwrap();
        let fingerprint=metadata::fingerprint(&input).unwrap();let batches=nav.add_input(input).unwrap();
        nav.tiles.insert(tile,TileReceipt{batches,fingerprint,index:index.clone(),worlds:0,metadata:true});
    }
    let path=routes.route_with_foot(&nav,&coverage,from,to,false,None).unwrap().expect("genuine same-road query");
    drop(path);
    let key=native_crowd::SourceBirthKey{epoch:1,stamp:1,source:source.id()};
    let mut birth=crowd.reserve_source_birth(&nav.walk,key,native_crowd::SourceBirthKind::Base,0).unwrap().unwrap();
    let point=nav.walk.edges()[0].path().at(2.);
    crowd.begin_source_birth(&mut birth,key,&nav.walk,[point.x,point.y],None).unwrap();
    assert!(budget.usage().bytes<=budget.limits().bytes);
    println!("actual all-service worker={during_worker}, published={after_worker}, birth={}B, final={}/{}B",birth.retained_bytes(),budget.usage().bytes,budget.limits().bytes);
    crowd.cancel_source_birth(birth).unwrap();
    // Insufficient real credit still refuses; this is not a net-only waiver.
    let rest=budget.reserve_memory(budget.limits().bytes-budget.usage().bytes).unwrap();
    assert!(matches!(budget.reserve_memory(1),Err(NetworkError::Limit("retained graph budget"))));
    drop(rest);
}
