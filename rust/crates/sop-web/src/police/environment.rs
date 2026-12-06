//! Borrowed actual Source World, immutable lines/signals and the sealed Scene.
use super::*;
use crate::native_police::{BirthPeers,BirthReady};
use sop_core::{city_identity::{CityActorId,CityIds},driving::Car,network::{NetworkError,Point},play::Ground,support::Support};
use sop_world::{police_tracks::PreparedTracks,streaming::Coverage};
use std::cell::RefCell;
pub(crate) struct Environment<'a,'s,G>{
    pub world:&'a G,pub index:&'a Arc<MapIndex>,pub coverage:&'a Coverage,pub ids:&'a CityIds,
    pub scene:Option<&'a RefCell<&'s mut sop_physics::Scene>>,pub scope:Option<(u32,u64)>,
    pub signals:&'a crate::native_signal_placement::State,pub tracks:&'a PreparedTracks,
    pub camera:sop_core::Camera,pub radius:f64,pub clock:f64,
}
impl<G:Ground> crate::native_police::Environment for Environment<'_,'_,G>{
    type World=G;
    fn world(&self)->&G{self.world}
    fn air_height(&self,point:Point)->Result<Option<f64>,NetworkError>{
        if !point.into_iter().all(f64::is_finite){return Err(NetworkError::Invalid("Police actual air coordinates"));}
        if self.coverage.at(point).is_none(){return Ok(Some(0.));}
        if !self.world.ready(point[0],point[1]){return Ok(None);}
        let(_,height)=sop_core::support::guess(self.world,point[0],point[1]);
        if !height.is_finite(){return Err(NetworkError::Invalid("Police actual air surface"));}Ok(Some(height))
    }
    fn offscreen(&self,point:Point)->bool{(point[0]-self.camera.eye[0]).hypot(point[1]+self.camera.eye[2])>self.radius}
    fn track_near(&self,point:Point,radius:f64)->Result<Option<bool>,NetworkError>{
        if !self.tracks.owns_map(self.index){return Err(NetworkError::Invalid("Police actual track map owner"));}
        self.tracks.near(point,radius).map(Some).map_err(|_|NetworkError::Invalid("Police actual track query"))
    }
    fn foot_scope(&self,a:Point,b:Point)->Result<(),NetworkError>{
        let bounds=[[a[0].min(b[0])-30.,a[1].min(b[1])-30.],[a[0].max(b[0])+30.,a[1].max(b[1])+30.]];
        for tile in self.coverage.source_support(bounds).map_err(|_|NetworkError::Limit("Police actual foot support cohort"))?{
            let bounds=self.index.tile_bounds(tile).ok_or(NetworkError::Invalid("Police foot tile ownership"))?;
            if !self.world.ready((bounds[0]+bounds[2])/2.,(bounds[1]+bounds[3])/2.){return Err(NetworkError::Invalid("police foot collision coverage unavailable"));}
        }Ok(())
    }
    fn red_against(&self,point:Point,heading:f64,far:f64)->Result<bool,NetworkError>{self.signals.against(point,heading,far,self.clock).map_err(|_|NetworkError::Invalid("actual police signal gathering unavailable"))}
    fn source_birth<H:crate::native_motion::HostBodies>(&self,car:&Car,support:&Support,id:Option<CityActorId>,scope:(u32,u64),peers:BirthPeers<'_,H>)->Result<BirthReady,NetworkError>{
        if self.scope!=Some(scope)||scope.0==0||scope.1==0||!peers.traffic.police_ids().same_pool(self.ids)||id.is_some_and(|id|!self.ids.contains(id)||!self.ids.is_live(id)){
            return Err(NetworkError::Invalid("Police actual sealed birth namespace/scope"));
        }
        for point in car.world_samples(){
            if self.coverage.at(point).is_none(){return Ok(BirthReady::Blocked);}
            if !self.world.ready(point[0],point[1]){return Ok(BirthReady::Missing(point));}
        }
        let matrix=match sop_core::presentation::car_transform(car,support,self.world){
            Ok(p)=>p.render_matrix_f64().to_cols_array_2d(),
            Err(sop_core::presentation::ExtractError::Unready)=>return Ok(BirthReady::Missing([car.x,car.y])),
            Err(_)=>return Err(NetworkError::Invalid("Police constructor actual body transform")),
        };
        let scene=self.scene.ok_or(NetworkError::Invalid("Police actual sealed Scene absent"))?.try_borrow().map_err(|_|NetworkError::Invalid("Police reentrant physical birth query"))?;
        if !scene.owns_index(self.index){return Err(NetworkError::Invalid("Police physical birth map"));}
        let query=scene.sealed_placement((u64::from(scope.0),scope.1)).map_err(|_|NetworkError::Invalid("Police physical birth solve stamp"))?;
        match query.clear(car,matrix){
            Ok(true)=>{},Ok(false)=>return Ok(BirthReady::Blocked),
            Err(sop_physics::Error::Support(tile))=>{let b=self.index.tile_bounds(tile).ok_or(NetworkError::Invalid("Police actual missing Scene page"))?;return Ok(BirthReady::Missing([(b[0]+b[2])/2.,(b[1]+b[3])/2.]));},
            Err(sop_physics::Error::Outside(_))=>return Ok(BirthReady::Blocked),
            Err(_)=>return Err(NetworkError::Invalid("Police actual sealed Scene geometry")),
        }
        let peer=|other:&Car,floor:&Support,other_id:Option<CityActorId>|->Result<BirthReady,NetworkError>{
            if id.is_some()&&id==other_id{return Ok(BirthReady::Ready);}
            if other_id.is_some_and(|key|!self.ids.contains(key)||!self.ids.is_live(key)){return Err(NetworkError::Invalid("Police actual peer namespace/full ID"));}
            let other_matrix=match sop_core::presentation::car_transform(other,floor,self.world){
                Ok(p)=>p.render_matrix_f64().to_cols_array_2d(),
                Err(sop_core::presentation::ExtractError::Unready)=>return Ok(BirthReady::Missing([other.x,other.y])),
                Err(_)=>return Err(NetworkError::Invalid("Police actual peer body transform")),
            };
            query.car_peer_clear(car,matrix,other,other_matrix).map(|clear|if clear{BirthReady::Ready}else{BirthReady::Blocked}).map_err(|_|NetworkError::Invalid("Police actual swept peer geometry"))
        };
        macro_rules! inspect{($car:expr,$floor:expr,$id:expr)=>{match peer($car,$floor,$id)?{BirthReady::Ready=>{},other=>return Ok(other)}}}
        for key in peers.bodies.keys().into_iter().flatten().chain((0..peers.bodies.external_count()).filter_map(|i|peers.bodies.external_key(i))){
            let body=peers.bodies.body(key).ok_or(NetworkError::Invalid("Police actual host peer absent"))?;
            inspect!(body.car,body.support,match key{crate::native_motion::Key::City(id)=>Some(id),_=>None});
        }
        for vehicle in peers.traffic.agents().iter().map(|a|a.vehicle()).chain(peers.motion.loose().iter().map(|l|l.vehicle())).chain(peers.police.iter().map(|c|&c.vehicle)){
            if !vehicle.has_city_owner(self.ids){return Err(NetworkError::Invalid("Police actual peer lease issuer"));}
            inspect!(&vehicle.car,&vehicle.support,Some(vehicle.id()));
        }
        for vehicle in peers.staged.iter().flatten(){
            if !vehicle.has_city_owner(self.ids){return Err(NetworkError::Invalid("Police actual staged peer lease issuer"));}
            inspect!(&vehicle.car,&vehicle.support,Some(vehicle.id()));
        }
        Ok(BirthReady::Ready)
    }
}
