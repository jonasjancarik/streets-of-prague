//! Optional metadata interest for genuine responder positions, not terrain.
//! One bounded owner joins the existing navigation receipt service.
use crate::{
    native_police::{MAX_CARS, State},
    navigation::Navigation,
};
use sop_core::network::{DriveGraphIdentity, GraphMemory, NetworkError};
use sop_world::{
    MapIndex,
    streaming::{Coverage, NearbyTiles, TileId},
};
use std::sync::Arc;
const POINTS: usize = MAX_CARS + 2;
pub struct Local {
    index: Arc<MapIndex>,
    graph: DriveGraphIdentity,
    keys:Vec<Option<[i64;2]>>,
    points:Vec<Option<[f64;2]>>,
    epoch: Option<u64>,
    wanted:Vec<TileId>,
    base_len:usize,
    len: usize,
    nearby: NearbyTiles,
    error: Option<NetworkError>,
    _memory: GraphMemory,
}
impl Local {
    pub fn new(index: Arc<MapIndex>, nav: &Navigation) -> Result<Self, NetworkError> {
        Self::new_room(index,nav,POINTS,128)
    }
    #[cfg(feature="rapier-physics")]
    pub fn new_source(index:Arc<MapIndex>,nav:&Navigation,primary:usize)->Result<Self,NetworkError>{
        if primary!=sop_render::police_cars::MAX_INSTANCES{return Err(NetworkError::Invalid("Native full Police metadata namespace"));}
        let points=primary+2;
        Self::new_room(index,nav,points,points*128+128)
    }
    /// Same full Source limits/query policy, funded from actual live role
    /// obligations. Native's existing historical/full constructors stay intact.
    #[cfg(target_arch="wasm32")]
    pub fn new_source_obligations(index:Arc<MapIndex>,nav:&Navigation,primary:usize,actual:usize)->Result<Self,NetworkError>{
        if primary!=sop_render::police_cars::MAX_INSTANCES||actual>primary{return Err(NetworkError::Invalid("full Source metadata actual primary obligations"));}
        let points=actual.checked_add(2).ok_or(NetworkError::Limit("Police actual metadata point count"))?;
        let tiles=points.checked_mul(128).ok_or(NetworkError::Limit("Police actual metadata tile count"))?;
        // Authored city membership is an additional mathematical union bound,
        // never a cut to the1026 points or128 members of an individual query.
        let tiles=if index.countryside.is_none(){tiles.min(index.tile_ids().count())}else{tiles};
        Self::new_room(index,nav,points,tiles)
    }
    fn new_room(index:Arc<MapIndex>,nav:&Navigation,points:usize,tiles:usize)->Result<Self,NetworkError>{
        let bytes=size_of::<Self>()+points*(size_of::<Option<[i64;2]>>()+size_of::<Option<[f64;2]>>())+tiles*size_of::<TileId>()+size_of::<NearbyTiles>()+128*size_of::<(f64,TileId)>();
        let memory=nav.drive.budget().reserve_memory(bytes)?;
        let nearby=NearbyTiles::new(128).map_err(|_|NetworkError::Limit("police metadata nearby"))?;
        let mut keys=Vec::new();let mut positions=Vec::new();let mut wanted=Vec::new();
        keys.try_reserve_exact(points).map_err(|_|NetworkError::Limit("police metadata keys"))?;
        positions.try_reserve_exact(points).map_err(|_|NetworkError::Limit("police metadata positions"))?;
        wanted.try_reserve_exact(tiles).map_err(|_|NetworkError::Limit("police metadata union"))?;
        if keys.capacity()!=points||positions.capacity()!=points||wanted.capacity()!=tiles||size_of::<Self>()+points*(size_of::<Option<[i64;2]>>()+size_of::<Option<[f64;2]>>())+tiles*size_of::<TileId>()+nearby.retained_bytes()>bytes{return Err(NetworkError::Limit("police metadata paid layout"));}
        keys.resize(points,None);positions.resize(points,None);
        Ok(Self{index,graph:nav.drive.identity(),keys,points:positions,wanted,base_len:0,epoch:None,len:0,nearby,error:None,_memory:memory})
    }
    /// Append the unchanged other Native interests to this same prepaid owner.
    /// Reconcile's cached Police prefix is preserved between scheduling passes.
    pub fn join_city(&mut self,tiles:&[TileId])->Result<&[TileId],NetworkError>{
        self.wanted.truncate(self.base_len);
        for &tile in tiles{if !self.wanted.contains(&tile){if self.wanted.len()==self.wanted.capacity(){return Err(NetworkError::Limit("actual city metadata union"));}self.wanted.push(tile);}}
        Ok(&self.wanted)
    }
    pub fn reconcile(
        &mut self,
        index: &Arc<MapIndex>,
        nav: &Navigation,
        coverage: &Coverage,
        epoch: u64,
        me: [f64; 2],
        police: &State,
    ) -> Result<&[TileId], NetworkError> {
        if !Arc::ptr_eq(index, &self.index) || !nav.drive.owns_identity(&self.graph) {
            return Err(NetworkError::Invalid("foreign police metadata owner"));
        }
        #[cfg(target_arch="wasm32")]
        if police.full_source(){
            let actual=police.cars().len().checked_add(police.contact_officers().count()).ok_or(NetworkError::Limit("Police actual metadata roles"))?;
            if actual.checked_add(2).is_none_or(|needed|needed>self.points.len()){
                // New Vecs/query scratch are fully prepaid while all old arrays
                // and their GraphMemory still live. Failure leaves self intact.
                let next=Self::new_source_obligations(self.index.clone(),nav,sop_render::police_cars::MAX_INSTANCES,actual)?;
                *self=next;
            }
        }
        self.points.fill(None);
        self.points[0]=Some(me);
        let mut n=1;
        for point in police.cars().iter().map(|c|[c.vehicle.car.x,c.vehicle.car.y]).chain(police.contact_officers().iter().filter(|_|police.full_source()).map(|o|o.actor.point)){
            if n==self.points.len()-1{return Err(NetworkError::Limit("actual Police metadata primary union"));}
            self.points[n]=Some(point);n+=1;
        }
        self.points[n]=police.wanted.known();
        let points=&self.points;
        if points
            .iter()
            .flatten()
            .flatten()
            .any(|v| !v.is_finite() || v.abs() > 1e7)
        {
            return Err(NetworkError::Invalid("police metadata position"));
        }
        // Native scheduling bucket only. Actual Source nearby queries remain
        // exact: 500m covers their 330m radius plus the <142m bucket movement.
        let same=points.iter().zip(&self.keys).all(|(p,key)|p.map(|p|p.map(|v|(v/100.).floor()as i64))==*key);
        if self.epoch == Some(epoch) && same {
            return self.error.map_or(Ok(&self.wanted[..self.len]), Err);
        }
        self.epoch = Some(epoch);
        for (out,p) in self.keys.iter_mut().zip(points){*out=p.map(|p|p.map(|v|(v/100.).floor()as i64));}
        self.wanted.clear();
        self.len = 0;
        self.error = None;
        let result = (|| {
            for &point in points.iter().flatten() {
                if coverage.at(point).is_none() {
                    return Err(NetworkError::Invalid("police metadata outside map"));
                }
                coverage
                    .around(point, 500., &mut self.nearby)
                    .map_err(|_| NetworkError::Limit("police metadata scope"))?;
                for &(_, tile) in self.nearby.entries() {
                    if self.wanted[..self.len].contains(&tile) {
                        continue;
                    }
                    if self.len == self.wanted.capacity() {
                        return Err(NetworkError::Limit("police metadata tile union"));
                    }
                    self.wanted.push(tile);
                    self.len += 1;
                }
            }
            Ok(())
        })();
        if let Err(error) = result {
            self.len = 0;self.base_len=0;self.wanted.clear();
            self.error = Some(error);
            return Err(error);
        }
        self.base_len=self.len;
        Ok(&self.wanted[..self.len])
    }
    pub(crate) fn ready(&self,nav:&Navigation)->Result<bool,anyhow::Error>{
        if self.epoch.is_none()||self.error.is_some(){return Ok(false);}
        nav.startup_scope_ready(&self.index,&self.wanted[..self.base_len])
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"epoch":self.epoch,"tiles":self.len,"error":self.error.map(|e|format!("{e:?}")),"byte_reservation":self._memory.bytes(),"point_capacity":self.points.capacity(),"tile_capacity":self.wanted.capacity()})
    }
}
