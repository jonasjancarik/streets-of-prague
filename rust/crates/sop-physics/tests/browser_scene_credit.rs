// Run the real browser loan/drop code with production Cache and R2 shape bounds.
// Physics already depends on World; this preserves that dependency direction.
#[path = "../../sop-web/src/rapier/credit.rs"]
mod browser_scene_credit;

#[test]
#[ignore="requires actual Praha Source data; SOP_NATIVE_DATA"]
fn actual_r182_birth_52_61_remaining_recipe_keeps_whole_source_and_cook(){
    use sop_world::{AssetSource,MapIndex,streaming::{Budget,Cache,TileId},tile_job::{TileBytes,PreparedTile,physics_budget::WorkerBudget}};
    use std::{sync::Arc,path::PathBuf,future::Future,task::{Context,Poll,Waker}};
    struct Files(PathBuf);
    impl AssetSource for Files{
        async fn read(&self,p:&str)->anyhow::Result<Vec<u8>>{Ok(std::fs::read(self.0.join(p))?)}
        async fn read_optional(&self,p:&str)->anyhow::Result<Option<Vec<u8>>>{match std::fs::read(self.0.join(p)){Ok(v)=>Ok(Some(v)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
    }
    fn ready<F:Future>(f:F)->F::Output{let mut f=std::pin::pin!(f);match f.as_mut().poll(&mut Context::from_waker(Waker::noop())){Poll::Ready(v)=>v,Poll::Pending=>panic!("actual immediate files")}}
    // Same compact ordered fingerprints as the existing required-page case;
    // raw geometry never escapes into the later captured-ledger phase.
    let witness=|p:&PreparedTile|{
        let ir=p.physics.as_ref().unwrap().as_ref().unwrap();
        let layers=ir.layers().iter().map(|l|{
            let mut raw=Vec::new();for p in l.positions(){for n in p{raw.extend(n.to_bits().to_le_bytes());}}for t in l.triangles(){for n in t{raw.extend(n.to_le_bytes());}}
            serde_json::json!({"kind":format!("{:?}",l.kind()),"provenance":format!("{:?}",l.provenance()),"level":l.level(),"role":format!("{:?}",l.role()),"origin":l.origin().map(f64::to_bits),"bounds":l.bounds().map(|b|b.map(f64::to_bits)),"geometry":sop_world::asset_hash::sha256(&raw),"degenerate":l.degenerate_triangles()})
        }).collect::<Vec<_>>();
        let chunks=p.chunks.iter().map(|c|{
            let mut raw=Vec::new();for v in &c.vertices{for n in v.position.into_iter().chain(v.normal).chain(v.color).chain(v.uv){raw.extend(n.to_bits().to_le_bytes());}}for n in &c.indices{raw.extend(n.to_le_bytes());}
            serde_json::json!({"geometry":sop_world::asset_hash::sha256(&raw),"bounds":c.bounds.map(|b|b.map(f32::to_bits)),"double":c.double_sided,"visibility":format!("{:?}",c.visibility),"material":format!("{:?}",c.material),"role":format!("{:?}",c.role)})
        }).collect::<Vec<_>>();
        serde_json::json!({"digest":p.source_digest,"layers":layers,"chunks":chunks,"coverage":sop_world::physics_source::Kind::ALL.map(|k|format!("{:?}",ir.coverage(k)))})
    };
    let files=Files(PathBuf::from(std::env::var_os("SOP_NATIVE_DATA").expect("actual Praha Source root")));
    let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
    assert_eq!(index.area,"praha");let id=TileId(52,61);
    let sources=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
    let build=|recipe|{
        let mut bytes=ready(TileBytes::fetch(&files,&index,id)).unwrap();
        ready(bytes.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));
        bytes=bytes.with_ground_relief_request(sop_world::ground_relief::Request::Requested);
        ready(bytes.fetch_ground_relief(&files,&index));
        bytes.with_source_ground().with_worker_budget(recipe).build_with_sources_and_coverage_and_bins_and_physics(index.clone(),Some(sources.clone()),&[],None,true,||false).unwrap()
    };
    let cache=Cache::<()>::new(Budget{cpu_bytes:768*1024*1024,..Default::default()}).unwrap();
    let reference_loan=cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).unwrap();
    let reference=build(WorkerBudget::Generated);let expected=witness(&reference);
    drop((reference,reference_loan));assert_eq!(cache.counts().cpu_bytes,0);
    let(recipe,borrowed)=browser_scene_credit::generated_shape_recipe(238_694_460,sop_physics::R2_SHAPE_BYTES-17_248_016).unwrap();
    let loan=cache.reserve_temporary_cpu(recipe.bytes()).unwrap();
    let tile=build(recipe);let ir=tile.physics.as_ref().unwrap().as_ref().unwrap();
    ir.check_world(&index,&tile.world,id,tile.source_digest).unwrap();
    assert_eq!(witness(&tile),expected);
    assert!(tile.shell.as_ref().is_ok_and(|s|s.is_some())&&tile.ground_relief.as_ref().is_ok_and(|g|g.is_some())&&tile.world.source_roof_readiness().is_ready());
    let conversion=sop_physics::Cooked::conversion_bytes(ir).unwrap();let limits=sop_physics::CookLimits::default();
    let peak=tile.cpu_budget_bytes+conversion+limits.reservation_bytes;
    assert!(peak<=loan.bytes());
    let cooked=sop_physics::Cooked::prepare_with_conversion(ir,limits,conversion,||false).unwrap();
    let live=tile.cpu_budget_bytes+cooked.owned_bytes_without_world().unwrap();
    assert!(live<=loan.bytes()-borrowed,"complete Scene credit must restore before publication");
    eprintln!("actual52_61 recipe={} borrowed={borrowed} packet={} cook_peak={peak} retained_live={live}; complete ordered Source/render parity",recipe.bytes(),tile.cpu_budget_bytes);
    drop((cooked,tile,loan));assert_eq!(cache.counts().cpu_bytes,0);
}
