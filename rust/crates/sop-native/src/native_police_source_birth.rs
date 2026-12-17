//! Same actual sealed Scene and canonical swept peers in both hosts.
use super::{BirthPeers,BirthReady};
use sop_core::{city_identity::{CityActorId,CityIds},driving::Car,network::NetworkError,play::Ground,support::Support};
use sop_world::{MapIndex,streaming::Coverage};
use std::sync::Arc;
pub(crate) fn frame(scene:&crate::native_physics::Scene,index:&Arc<MapIndex>,expected:Option<(u32,u64)>,source:(u32,u64))->Result<super::BirthFrame,NetworkError>{
    if expected!=Some(source)||source.0==0||source.1==0||!scene.owns_index(index){return Err(NetworkError::Invalid("Police actual Source/Scene birth frame owner"));}
    let physical=scene.r2_contacts_stamp().map_err(|_|NetworkError::Invalid("Police actual pending birth solve"))?;
    if physical.0!=u64::from(source.0)||physical.1==0{return Err(NetworkError::Invalid("Police actual pending birth epoch/sequence"));}
    scene.sealed_placement(physical).map_err(|_|NetworkError::Invalid("Police actual sealed birth receipt"))?;
    Ok(super::BirthFrame{epoch:source.0,sequence:physical.1})
}
#[allow(clippy::too_many_arguments,reason="Borrowed actual Source owners; no copied peer table or second Scene")]
pub(crate) fn clear<H:crate::native_motion::HostBodies>(world:&impl Ground,index:&Arc<MapIndex>,coverage:&Coverage,ids:&CityIds,scene:&crate::native_physics::Scene,expected_scope:Option<(u32,u64)>,car:&Car,support:&Support,id:Option<CityActorId>,scope:(u32,u64),peers:BirthPeers<'_,H>)->Result<BirthReady,NetworkError>{
        if expected_scope!=Some(scope)||scope.0==0||scope.1==0||!peers.traffic.police_ids().same_pool(ids)||id.is_some_and(|id|!ids.contains(id)||!ids.is_live(id)){
            return Err(NetworkError::Invalid("Police actual sealed birth namespace/scope"));
        }
        // The entire new chassis must be supportable on the next solve.
        // A missing indexed tile is still retained below through Missing.
        if crate::native_traffic::birth_outside_map(world,car)? {
            return Ok(BirthReady::Blocked);
        }
        for point in car.world_samples(){
            if coverage.at(point).is_none(){return Ok(BirthReady::Blocked);}
            if !world.ready(point[0],point[1]){return Ok(BirthReady::Missing(point));}
        }
        let matrix=match sop_core::presentation::car_transform(car,support,world){
            Ok(p)=>p.render_matrix_f64().to_cols_array_2d(),
            Err(sop_core::presentation::ExtractError::Unready)=>return Ok(BirthReady::Missing([car.x,car.y])),
            Err(_)=>return Err(NetworkError::Invalid("Police constructor actual body transform")),
        };

        let physical=frame(scene,index,expected_scope,scope)?;
        let query=scene.sealed_placement(physical.scope()).map_err(|_|NetworkError::Invalid("Police physical birth solve stamp"))?;
        match query.clear(car,matrix){
            Ok(true)=>{},Ok(false)=>return Ok(BirthReady::Blocked),
            Err(crate::native_physics::Error::Support(tile))=>{
                let at=index.tile_interior(tile).ok_or(NetworkError::Invalid("Police actual missing Scene page"))?;
                return Ok(BirthReady::Missing(at));
            },
            Err(crate::native_physics::Error::Outside(_))=>return Ok(BirthReady::Blocked),
            Err(_)=>return Err(NetworkError::Invalid("Police actual sealed Scene geometry")),
        }
        // Every City peer is authenticated against its actual linear owner
        // before geometry/self-skip. Staged constructors remain PRIMARY only.
        let peer=|other:&Car,floor:&Support,other_id:Option<CityActorId>|->Result<BirthReady,NetworkError>{
            if id.is_some()&&id==other_id{return Ok(BirthReady::Ready);}
            let other_matrix=match sop_core::presentation::car_transform(other,floor,world){
                Ok(p)=>p.render_matrix_f64().to_cols_array_2d(),
                Err(sop_core::presentation::ExtractError::Unready)=>return Ok(BirthReady::Missing([other.x,other.y])),
                Err(_)=>return Err(NetworkError::Invalid("Police actual peer body transform")),
            };
            query.car_peer_clear(car,matrix,other,other_matrix).map(|clear|if clear{BirthReady::Ready}else{BirthReady::Blocked}).map_err(|_|NetworkError::Invalid("Police actual swept peer geometry"))
        };
        macro_rules! inspect{($car:expr,$floor:expr,$id:expr)=>{match peer($car,$floor,$id)?{BirthReady::Ready=>{},other=>return Ok(other)}}}
        for key in peers.bodies.keys().into_iter().flatten().chain((0..peers.bodies.external_count()).filter_map(|i|peers.bodies.external_key(i))){
            let body=peers.bodies.body(key).ok_or(NetworkError::Invalid("Police actual host peer absent"))?;
            if matches!(key,crate::native_motion::Key::City(_)) && !peers.bodies.road_peer_owned(key,ids){return Err(NetworkError::Invalid("Police actual hosted peer lease issuer/full ID"));}
            inspect!(body.car,body.support,match key{crate::native_motion::Key::City(id)=>Some(id),_=>None});
        }
        for vehicle in peers.traffic.agents().iter().map(|a|a.vehicle()).chain(peers.motion.loose().iter().map(|l|l.vehicle())).chain(peers.police.iter().map(|c|&c.vehicle)){
            if !vehicle.has_road_peer_owner(ids){return Err(NetworkError::Invalid("Police actual peer lease issuer"));}
            inspect!(&vehicle.car,&vehicle.support,Some(vehicle.id()));
        }
        for vehicle in peers.staged.iter().flatten(){
            if !vehicle.has_city_owner(ids){return Err(NetworkError::Invalid("Police actual staged peer lease issuer"));}
            inspect!(&vehicle.car,&vehicle.support,Some(vehicle.id()));
        }
        Ok(BirthReady::Ready)
}
