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
const CELL: f64 = 100.;
const PREFETCH: f64 = 500.;
// A forecast can be almost a cell diagonal from the player. Preserve
// the entire guaranteed disc, including margin beyond the 330 m roads.
#[cfg(not(target_arch="wasm32"))]
const CURRENT: f64 = PREFETCH - CELL * std::f64::consts::SQRT_2;
pub struct Local {
    index: Arc<MapIndex>,
    graph: DriveGraphIdentity,
    keys: Vec<[i64; 2]>,
    epoch: Option<u64>,
    wanted:Vec<TileId>,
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
        let bytes=size_of::<Self>()+points*size_of::<[i64;2]>()+tiles*size_of::<TileId>()+size_of::<NearbyTiles>()+128*size_of::<(f64,TileId)>();
        let memory=nav.drive.budget().reserve_memory(bytes)?;
        let nearby=NearbyTiles::new(128).map_err(|_|NetworkError::Limit("police metadata nearby"))?;
        let mut keys=Vec::new();let mut wanted=Vec::new();
        keys.try_reserve_exact(points).map_err(|_|NetworkError::Limit("police metadata keys"))?;
        wanted.try_reserve_exact(tiles).map_err(|_|NetworkError::Limit("police metadata union"))?;
        if keys.capacity()!=points||wanted.capacity()!=tiles||size_of::<Self>()+points*size_of::<[i64;2]>()+tiles*size_of::<TileId>()+nearby.retained_bytes()>bytes{return Err(NetworkError::Limit("police metadata paid layout"));}
        Ok(Self { index, graph: nav.drive.identity(), keys, wanted, epoch: None, nearby, error: None, _memory: memory })
    }
    pub fn responder_tiles(&self) -> &[TileId] { &self.wanted }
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
            let actual=police.cars().len().checked_add(police.contact_officers().len()).ok_or(NetworkError::Limit("Police actual metadata roles"))?;
            if actual.checked_add(2).is_none_or(|needed|needed>self.keys.capacity()){
                // New Vecs/query scratch are fully prepaid while all old arrays
                // and their GraphMemory still live. Failure leaves self intact.
                let next=Self::new_source_obligations(self.index.clone(),nav,sop_render::police_cars::MAX_INSTANCES,actual)?;
                *self=next;
            }
        }
        let points = std::iter::once(me)
            .chain(police.cars().iter().map(|c| [c.vehicle.car.x, c.vehicle.car.y]))
            .chain(police.contact_officers().iter().filter(|_| police.full_source()).map(|o| o.actor.point))
            .chain(police.wanted.known());
        if points.clone().flatten().any(|v| !v.is_finite() || v.abs() > 1e7) {
            return Err(NetworkError::Invalid("police metadata position"));
        }
        let keys = points.clone().map(|p| p.map(|x| (x / CELL).floor() as i64));
        if self.epoch == Some(epoch) && self.keys.iter().copied().eq(keys.clone()) {
            return self.error.map_or(Ok(&self.wanted), Err);
        }
        if keys.clone().count() + usize::from(police.wanted.known().is_none()) > self.keys.capacity() {
            return Err(NetworkError::Limit("actual Police metadata primary union"));
        }
        self.epoch = Some(epoch);
        self.keys.clear();
        self.keys.extend(keys);
        self.wanted.clear();
        self.error = None;
        let result = (|| {
            for point in points {
                if coverage.at(point).is_none() {
                    return Err(NetworkError::Invalid("police metadata outside map"));
                }
                coverage.around(point, PREFETCH, &mut self.nearby)
                    .map_err(|_| NetworkError::Limit("police metadata scope"))?;
                for &(_, tile) in self.nearby.entries() {
                    if self.wanted.contains(&tile) { continue; }
                    if self.wanted.len() == self.wanted.capacity() {
                        return Err(NetworkError::Limit("police metadata tile union"));
                    }
                    self.wanted.push(tile);
                }
            }
            Ok(())
        })();
        if let Err(error) = result {
            self.wanted.clear();
            self.error = Some(error);
        }
        result.map(|()| self.wanted.as_slice())
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn ready(
        &mut self, nav: &Navigation, coverage: &Coverage, at: [f64; 2], responding: bool,
    ) -> anyhow::Result<bool> {
        if self.epoch.is_none() || self.error.is_some() { return Ok(false); }
        // Preserve the full graph for a pursuit, remote actors or a
        // remembered target. A patrol still needs every local spawn edge.
        if responding || self.keys.len() != 1 {
            return nav.startup_scope_ready(&self.index, &self.wanted);
        }
        coverage.around(at, CURRENT, &mut self.nearby)?;
        for (_, tile) in self.nearby.entries() {
            if !nav.startup_scope_ready(&self.index, std::slice::from_ref(tile))? { return Ok(false); }
        }
        Ok(!self.nearby.entries().is_empty())
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"epoch":self.epoch,"tiles":self.wanted.len(),"error":self.error.map(|e|format!("{e:?}")),"byte_reservation":self._memory.bytes(),"point_capacity":self.keys.capacity(),"tile_capacity":self.wanted.capacity()})
    }
}

#[cfg(not(target_arch="wasm32"))]
#[test]
fn patrol_needs_current_streets_while_response_keeps_entire_scope() -> anyhow::Result<()> {
    let root = std::env::var_os("SOP_PRAGUE_DATA").map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
    let index = Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json"))?)?);
    let coverage = Coverage::new(&index);
    let mut nav = Navigation::full_city(&index)?;
    let mut m = Local::new(index.clone(), &nav)?;
    // Both positions occupy the same scheduling cell on Wilsonova.
    let from = [-2099., 2801.];
    let to = [-2001., 2899.];
    let mut tiles = NearbyTiles::new(128)?;
    coverage.around(from, PREFETCH, &mut tiles)?;
    m.wanted.extend(tiles.entries().iter().map(|&(_, tile)| tile));
    m.keys.push([-21, 28]);
    assert!(!m.ready(&nav, &coverage, from, false)?);
    m.epoch = Some(2);
    assert!(!m.ready(&nav, &coverage, from, false)?);
    coverage.around(from, CURRENT, &mut tiles)?;
    for &(_, tile) in tiles.entries() {
        crate::navigation::tests::load_fire_metadata(&mut nav, &root, &index, tile);
    }
    assert!(m.ready(&nav, &coverage, from, false)?);
    assert!(!m.ready(&nav, &coverage, from, true)?);
    assert!(!m.ready(&nav, &coverage, to, false)?);
    m.keys.push([-20, 29]);
    assert!(!m.ready(&nav, &coverage, from, false)?);
    for &tile in m.responder_tiles() {
        if !tiles.entries().iter().any(|&(_, id)| id == tile) {
            crate::navigation::tests::load_fire_metadata(&mut nav, &root, &index, tile);
        }
    }
    assert!(m.ready(&nav, &coverage, to, true)?);
    Ok(())
}
