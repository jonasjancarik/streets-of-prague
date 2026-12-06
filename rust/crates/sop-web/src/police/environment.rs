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
    fn birth_frame(&self,source:(u32,u64))->Result<crate::native_police::BirthFrame,NetworkError>{
        let scene=self.scene.ok_or(NetworkError::Invalid("Police actual sealed Scene absent"))?.try_borrow().map_err(|_|NetworkError::Invalid("Police reentrant physical birth frame"))?;
        crate::native_police::source_birth_clearance::frame(&scene,self.index,self.scope,source)
    }
    fn source_birth<H:crate::native_motion::HostBodies>(&self,car:&Car,support:&Support,id:Option<CityActorId>,scope:(u32,u64),peers:BirthPeers<'_,H>)->Result<BirthReady,NetworkError>{
        let scene=self.scene.ok_or(NetworkError::Invalid("Police actual sealed Scene absent"))?.try_borrow().map_err(|_|NetworkError::Invalid("Police reentrant physical birth query"))?;
        crate::native_police::source_birth_clearance::clear(self.world,self.index,self.coverage,self.ids,&scene,self.scope,car,support,id,scope,peers)
    }
}
