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
    keys: [Option<[i64; 2]>; POINTS],
    epoch: Option<u64>,
    wanted: [TileId; 128],
    len: usize,
    nearby: NearbyTiles,
    error: Option<NetworkError>,
    _memory: GraphMemory,
}
impl Local {
    pub fn new(index: Arc<MapIndex>, nav: &Navigation) -> Result<Self, NetworkError> {
        let memory = nav.drive.budget().reserve_memory(8192)?;
        let nearby =
            NearbyTiles::new(128).map_err(|_| NetworkError::Limit("police metadata nearby"))?;
        if size_of::<Self>() + nearby.retained_bytes() > 8192 {
            return Err(NetworkError::Limit("police metadata bytes"));
        }
        Ok(Self {
            index,
            graph: nav.drive.identity(),
            keys: [None; POINTS],
            epoch: None,
            wanted: [TileId(0, 0); 128],
            len: 0,
            nearby,
            error: None,
            _memory: memory,
        })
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
        let mut points = [None; POINTS];
        points[0] = Some(me);
        for (out, car) in points[1..=MAX_CARS].iter_mut().zip(police.cars()) {
            *out = Some([car.vehicle.car.x, car.vehicle.car.y]);
        }
        points[POINTS - 1] = police.wanted.known();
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
        let keys = points.map(|p| p.map(|p| p.map(|v| (v / 100.).floor() as i64)));
        if self.epoch == Some(epoch) && self.keys == keys {
            return self.error.map_or(Ok(&self.wanted[..self.len]), Err);
        }
        self.epoch = Some(epoch);
        self.keys = keys;
        self.len = 0;
        self.error = None;
        let result = (|| {
            for point in points.into_iter().flatten() {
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
                    if self.len == 128 {
                        return Err(NetworkError::Limit("police metadata tile union"));
                    }
                    self.wanted[self.len] = tile;
                    self.len += 1;
                }
            }
            Ok(())
        })();
        if let Err(error) = result {
            self.len = 0;
            self.error = Some(error);
            return Err(error);
        }
        Ok(&self.wanted[..self.len])
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"epoch":self.epoch,"tiles":self.len,"error":self.error.map(|e|format!("{e:?}")),"byte_reservation":8192})
    }
}
