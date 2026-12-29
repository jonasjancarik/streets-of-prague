//! Source height-specific openings for retained, fully cooked ground parapets.
//! No per-step allocation/table/geometry copy. Only a tagged candidate enters
//! the bounded current Scene chunk lookup; all unknown provenance stays solid.
use super::{Chunk,backend::Backend};
use rapier3d_f64::prelude::{Collider,ColliderHandle,ContactModificationContext,PairFilterContext,PhysicsHooks,SolverFlags,RigidBody};
use sop_world::streaming::TileId;
const PARAPET:u64=0x534f504252504152;
pub(super) const SOURCE_ORIGIN:u128=0x534f504f52494749_u128<<64;
pub(super) fn parapet_tag(tile:TileId)->u128{((PARAPET as u128)<<64)|((tile.0 as u32 as u128)<<32)|tile.1 as u32 as u128}
pub(super) fn source_origin_tag(reference_up:f64)->u128{debug_assert!(reference_up.is_finite()&&reference_up>=0.);SOURCE_ORIGIN|reference_up.to_bits() as u128}
fn source_origin(body:&RigidBody,tag:u128)->Option<[f64;3]>{
    if tag>>64!=SOURCE_ORIGIN>>64{return None;}
    let up=f64::from_bits(tag as u64);if !up.is_finite()||up<0.{return None;}
    Some((body.translation()+body.rotation()*rapier3d_f64::math::Vector::Y*up).to_array())
}
fn tile(c:&Collider)->Option<TileId>{((c.user_data>>64)==PARAPET as u128).then_some(TileId((c.user_data>>32)as u32 as i32,c.user_data as u32 as i32))}
pub(super) struct Hooks<'a>{pub chunks:&'a[Chunk]}
impl Hooks<'_>{
    fn current(&self,id:TileId,handle:ColliderHandle)->Option<&sop_world::bounded::World>{self.chunks.iter().find(|c|c.ticket.tile==id&&c.colliders.contains(&handle)).map(|c|c.world.as_ref())}
    fn open(&self,id:TileId,handle:ColliderHandle,point:[f64;2],height:f64)->bool{self.current(id,handle).is_some_and(|w|w.source_bridge_opening(point,height))}
    pub fn wheel(&self,origin:[f64;3],bounds:[f64;4],handle:ColliderHandle,c:&Collider)->bool{
        super::raycast_vehicle::support_collider(handle,c)
            && tile(c).is_none_or(|id|!self.current(id,handle).is_some_and(|w|w.source_bridge_opening_rays(bounds,origin[1])))
    }
}
// Only Backend::detach assigns a nonzero release serial to a rigid body.
// The collider must lose its standing root tag and remain wheel-supporting.
pub(super) fn released(body:&RigidBody)->bool {body.is_dynamic() && body.user_data!=0}
impl PhysicsHooks for Hooks<'_>{
    fn filter_contact_pair(&self,c:&PairFilterContext)->Option<SolverFlags>{
        // Only a grounded, walking player can sweep loose furniture. Other
        // people retain the vehicle-only bridge. Ground is still Source-owned.
        use super::raycast_vehicle::{person_proxy,FOOT_PROXY};
        let a=c.colliders[c.collider1].user_data;
        let b=c.colliders[c.collider2].user_data;
        if person_proxy(a) || person_proxy(b) {
            let (who,tag,body)=if person_proxy(a) {(a,b,c.rigid_body2)} else {(b,a,c.rigid_body1)};
            let rb=c.bodies.get(body?)?;
            return ((tag>>64==SOURCE_ORIGIN>>64 && rb.is_dynamic()) || (who==FOOT_PROXY && released(rb)))
                .then_some(SolverFlags::COMPUTE_RIGID_IMPULSES);
        }
        super::trunks::root_proxy::Hooks.filter_contact_pair(c)
    }
    fn modify_solver_contacts(&self,c:&mut ContactModificationContext){
        let tags=[c.collider1,c.collider2].map(|h|c.colliders[h].user_data);
        if tags.contains(&super::raycast_vehicle::FOOT_PROXY) &&
            [c.rigid_body1,c.rigid_body2].into_iter().flatten().any(|h|released(&c.bodies[h])) {
            // Let Rapier resolve penetration and the low-restitution foot impact.
            if let Some(m)=c.rigid_mut(){*m.restitution=0.1;}
            return;
        }
        if tags.into_iter().any(super::raycast_vehicle::person_proxy) {
            // Walking already tests solid cars. Replaying the player's requested
            // velocity each tick mustn't drive a stationary chassis. Keep impacts
            // where the car itself approaches, including a swinging corner.
            if tags.contains(&super::raycast_vehicle::FOOT_PROXY) {
                let first = tags[1] == super::raycast_vehicle::FOOT_PROXY;
                let handle = if first { c.rigid_body1 } else { c.rigid_body2 };
                let bodies = c.bodies;
                if let (Some(car), Some(m)) = (handle.and_then(|h| bodies.get(h)), c.rigid_mut()) {
                    let toward_player = if first { *m.normal } else { -*m.normal };
                    m.solver_contacts.retain(|p| {
                        let point = if first { p.anchor1 } else { p.anchor2 };
                        car.velocity_at_point(point).dot(toward_player) > 0.05
                    });
                }
            }
            // A new Source pose may already overlap a vehicle. Keep every
            // manifold point and relative approach speed, but don't convert
            // that pre-existing overlap into a fresh push on each rebind.
            if let Some(m)=c.rigid_mut(){
                for point in m.solver_contacts.iter_mut() {
                    if point.dist<0. {point.dist=0.;}
                }
            }
            return;
        }
        super::trunks::root_proxy::Hooks.modify_solver_contacts(c);
        let a=&c.colliders[c.collider1];let b=&c.colliders[c.collider2];
        let (id,handle,body,tag,first)=if let Some(id)=tile(a){(id,c.collider1,c.rigid_body2,b.user_data,true)}else if let Some(id)=tile(b){(id,c.collider2,c.rigid_body1,a.user_data,false)}else{return;};
        let Some(body)=body.and_then(|h|c.bodies.get(h)) else{return;};
        let Some(origin)=source_origin(body,tag) else{return;};
        let height=origin[1];
        if !height.is_finite(){return;}
        if let Some(m)=c.rigid_mut(){m.solver_contacts.retain(|p|{let a=if first{p.anchor1}else{p.anchor2};!self.open(id,handle,[a.x,-a.z],height)});}
    }
}
pub(super) fn origin(b:&Backend,body:rapier3d_f64::prelude::RigidBodyHandle)->[f64;3]{b.world.bodies[body].translation().to_array()}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::*;
    use sop_world::{AssetSource,tile_job::{TileBytes,physics_budget::WorkerBudget},streaming::{Budget,Cache}};
    use std::{sync::Arc,path::PathBuf,future::Future,task::{Context,Poll,Waker}};
    struct Files(PathBuf);
    impl AssetSource for Files {
        async fn read(&self,p:&str)->anyhow::Result<Vec<u8>>{sop_world::validate_path(p)?;let path=self.0.join(p);anyhow::ensure!(std::fs::metadata(&path)?.len()<=sop_world::MAX_ASSET_BYTES as u64,"actual Source input cap");Ok(std::fs::read(path)?)}
        async fn read_optional(&self,p:&str)->anyhow::Result<Option<Vec<u8>>>{sop_world::validate_path(p)?;match std::fs::read(self.0.join(p)){Ok(v)=>Ok(Some(v)),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),Err(e)=>Err(e.into())}}
    }
    fn ready<F:Future>(f:F)->F::Output{let mut f=std::pin::pin!(f);match f.as_mut().poll(&mut Context::from_waker(Waker::noop())){Poll::Ready(v)=>v,_=>panic!("immediate real Source input")}}
    // Exact R181 snapshot1796651076890-23412, step1598. No invented surface,
    // body dimensions, contact or replayed traffic cohort is substituted here.
    const MODEL:[[f64;4];4]=[
        [-0.998344822622512,-0.02854301108608854,0.04992906629374137,0.],
        [-0.027222086119782038,0.9992663535498781,0.026939055113664394,0.],
        [-0.05066135776025514,0.02553529285654082,-0.998389390793301,0.],
        [87.03463066166921,14.061342272550794,23.400541488613666,1.],
    ];
    #[test]
    fn actual_legii_parapet_keeps_full_geometry_underdeck_boundaries_and_same_scene_drive(){
        let data=std::env::var_os("SOP_SOURCE_DATA").map(PathBuf::from).unwrap_or_else(||PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/ujezd_now"));
        let files=Files(data);let index=Arc::new(MapIndex::decode(&ready(files.read("index.json")).unwrap()).unwrap());
        let context=Arc::new(ready(sop_world::tile_sources::TileSources::fetch(&files)).unwrap());
        let cache=Cache::<()>::new(Budget{cpu_bytes:768*1024*1024,..Default::default()}).unwrap();
        let scene_credit=cache.reserve_temporary_cpu(R2_SHAPE_BYTES+R2_OWNER_RECORD_BYTES).unwrap();
        let worker=cache.reserve_temporary_cpu(WorkerBudget::Generated.bytes()).unwrap();
        let mut input=ready(TileBytes::fetch(&files,&index,TileId(2,2))).unwrap().with_worker_budget(WorkerBudget::Generated);
        ready(input.fetch_shell(&files,&index,sop_world::building_shell::Request::Requested));
        let tile=input.build_r1(index.clone(),Some(context),None,||false).unwrap();
        let ir=tile.physics.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(ir.stats().triangles,93428,"all original physical Source faces remain; no geometry removed");
        assert!(ir.layers().iter().all(|l|l.role()==sop_world::physics_source::Role::Solid));
        let tagged=ir.layers().iter().filter(|l|l.provenance()==sop_world::physics_source::Provenance::BridgeGroundParapet).collect::<Vec<_>>();
        assert!(!tagged.is_empty());assert!(tagged.iter().all(|l|l.kind()==sop_world::physics_source::Kind::StepWall&&l.level()==0));
        let lower=ir.layers().iter().find(|l|l.provenance()==sop_world::physics_source::Provenance::StepWall).unwrap();assert!(!lower.triangles().is_empty(),"real retaining walls remain solid");
        let deck_height=tile.world.raw_level_height(85.065,-23.482142857142854,1);
        assert!(tile.world.source_bridge_opening([85.065,-23.482142857142854],MODEL[3][1]));
        assert_eq!(tile.world.cell_at(85.065,-23.482142857142854,0,4.7),255,"actual underdeck Source query remains blocked");
        assert!(!tile.world.source_bridge_opening([85.065,-23.482142857142854],4.7));
        assert!(!tile.world.source_bridge_opening([85.,-40.],MODEL[3][1]),"outside real bridge mask");
        assert!(!tile.world.source_bridge_opening([85.,-23.],f64::NAN));
        assert!(ir.stats().peak_bytes<=32*1024*1024&&ir.stats().work<=32_000_000);
        let cooked=Cooked::prepare(ir,CookLimits::default(),||false).unwrap();
        assert_eq!(cooked.stats().triangles,93428);assert_eq!(cooked.colliders.len(),ir.layers().len());
        for (c,l)in cooked.colliders.iter().zip(ir.layers()){
            let mesh=c.shape().as_trimesh().unwrap();assert_eq!(mesh.indices(),l.triangles());
            for (p,q)in mesh.vertices().iter().zip(l.positions()){assert_eq!(p.to_array().map(f64::to_bits),[q[0],q[2],-q[1]].map(f64::to_bits));}
            assert_eq!(super::tile(c).is_some(),l.provenance()==sop_world::physics_source::Provenance::BridgeGroundParapet);
        }
        let shape=cooked.stats().shape_reservation_bytes;assert!(shape<125*1024*1024);
        let assets=Arc::new(bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
        let mut scene=Scene::new(1,index,assets,Limits{shape_bytes:R2_SHAPE_BYTES,..Default::default()}).unwrap();
        let ticket=sop_world::streaming::Ticket{tile:TileId(2,2),generation:3};scene.expect(1,ticket).unwrap();
        let token=scene.prepare_install(1,ticket,cooked).unwrap();drop(token);assert_eq!(scene.status().chunks,0,"cancelled candidate has no tagged owner");
        let cooked=Cooked::prepare(ir,CookLimits::default(),||false).unwrap();scene.install(1,ticket,cooked).unwrap();
        let handle=scene.chunks[0].colliders.iter().copied().find(|h|super::tile(&scene.backend.world.colliders[*h]).is_some()).unwrap();
        let collider=&scene.backend.world.colliders[handle];let hooks=Hooks{chunks:&scene.chunks};
        assert!(!hooks.wheel(MODEL[3][..3].try_into().unwrap(),[85.,-24.5,89.,-22.5],handle,collider),"actual bridge origin excludes only proven tagged parapet from wheels");
        assert!(hooks.wheel([MODEL[3][0],4.7,MODEL[3][2]],[85.,-24.5,89.,-22.5],handle,collider),"underdeck origin keeps same collider");
        assert!(Hooks{chunks:&[]}.wheel(MODEL[3][..3].try_into().unwrap(),[85.,-24.5,89.,-22.5],handle,collider),"missing/retired owner stays solid");
        assert!(!hooks.open(TileId(3,2),handle,[85.,-23.],MODEL[3][1]),"foreign/missing tile owner cannot certify this opening");
        assert!(hooks.wheel([MODEL[3][0],deck_height-sop_core::support::CLIMB-0.1,MODEL[3][2]],[85.,-24.5,89.,-22.5],handle,collider),"strict below-opening Source height remains a real support candidate");
        for h in &scene.chunks[0].colliders{if super::tile(&scene.backend.world.colliders[*h]).is_none(){assert!(hooks.wheel(MODEL[3][..3].try_into().unwrap(),[85.,-24.5,89.,-22.5],*h,&scene.backend.world.colliders[*h]),"real boundary/retaining/deck collider must remain physical");}}
        let foreign=scene.backend.insert_static(scene.backend.world.colliders[handle].clone());
        assert!(Hooks{chunks:&scene.chunks}.wheel(MODEL[3][..3].try_into().unwrap(),[85.,-24.5,89.,-22.5],foreign,&scene.backend.world.colliders[foreign]),"same-tile tag without actual Chunk handle ownership must stay solid");
        scene.backend.remove_static(foreign);
        let profile=sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Hatch,Some("Prairie|Dova|1.0 T")).expect("actual Source Prairie Dova1.0T");
        let mut car=sop_core::driving::Car::from_profile(profile,MODEL[3][0],-MODEL[3][2],-3.091622442645098).unwrap();
        assert_eq!((car.dimensions().length,car.dimensions().width,car.dimensions().height),(3.9,1.75,1.45));
        assert_eq!(car.mass(),1050.);car.vx=0.02096663096940104;car.vy=-0.0025148266813874625;car.w=0.0031864237858962438;car.steer=0.05107892853885626;
        let mut matrix=MODEL;let peers=actors::Inputs::default();let start=car.x;let mut ticks=0;let mut walls=0;
        while car.x>77.5&&ticks<600{
            scene.prepare_r2(1,&car,matrix,&peers).unwrap();
            if ticks==0{
                let status=scene.r2_status();let h=&status["body_handle"];let h=rapier3d_f64::prelude::RigidBodyHandle::from_raw_parts(h[0].as_u64().unwrap() as u32,h[1].as_u64().unwrap() as u32);
                let body=&scene.backend.world.bodies[h];let c=&scene.backend.world.colliders[body.colliders()[0]];
                assert_eq!(source_origin(body,c.user_data).unwrap(),MODEL[3][..3]);
                assert!(source_origin(body,0).is_none());assert!(source_origin(body,SOURCE_ORIGIN|f64::NAN.to_bits() as u128).is_none());
                let reference=source_origin(body,source_origin_tag(1.45)).unwrap();
                assert_eq!(reference,(body.translation()+body.rotation()*rapier3d_f64::math::Vector::Y*1.45).to_array());
                assert!(!tile.world.source_bridge_opening([85.065,-23.482142857142854],reference[1]),"known nonzero reference stays strict at contact CLIMB boundary");
                assert!(!tile.world.source_bridge_opening_rays([85.,-24.5,89.,-22.5],reference[1]),"whole wheel envelope cannot borrow centre-only height proof");
            }
            let step=scene.run_r2(1,&mut car,Some(sop_core::driving::Controls{throttle:0.6,steer:0.,..Default::default()}),&peers,Default::default()).unwrap();
            walls+=step.collisions;ticks+=1;scene.take_r2_prop_impacts(1).unwrap();scene.take_tree_knocks(1).unwrap();scene.acknowledge_r2(1).unwrap();
            matrix=sop_core::presentation::Transform{origin:car.origin,axes:car.axes}.render_matrix_f64().to_cols_array_2d();
            assert!(car.x.is_finite()&&car.y.is_finite()&&car.damage.is_finite());
        }
        assert!(car.x<77.5,"ordinary R2 throttle failed to cross real quay parapet: x={},y={},ticks={ticks},walls={walls}",car.x,car.y);
        assert_eq!(car.damage,0.);assert_eq!(walls,0,"no phantom Source wall impulse on the genuine bridge");
        assert!(scene.chunks[0].colliders.iter().any(|h|super::tile(&scene.backend.world.colliders[*h]).is_some()));
        println!("actual R181bridge: Source triangles={},tagged={},lower={},coldWork={},peak={},cookedShape={shape},deck={deck_height},ordinaryTicks={ticks},drive={}m,end=[{},{}],walls={walls},cache={}B; same World/ticket/IR, no traffic replay claim",ir.stats().triangles,tagged.iter().map(|l|l.triangles().len()).sum::<usize>(),lower.triangles().len(),ir.stats().work,ir.stats().peak_bytes,start-car.x,car.x,car.y,cache.counts().cpu_bytes);
        drop(scene);drop(tagged);drop(tile);drop(worker);drop(scene_credit);assert_eq!(cache.counts().cpu_bytes,0);
    }
}
