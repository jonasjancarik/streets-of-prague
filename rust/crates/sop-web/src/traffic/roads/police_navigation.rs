//! Borrowed navigation surface for the unchanged shared Native Police routes.
//! It reads the City's existing accepted row batches: no replacement topology,
//! prepared World, Cache ticket, edge ownership or request scheduler is made.
use super::*;
use sop_core::network::{NetworkError, WalkEdge};

#[derive(Default)]
pub struct KnownRoads { pub known_tiles: usize, pub missing_tiles: usize }

pub struct Near<'a> { roads: &'a Roads, tiles: &'a NearbyTiles }
impl Near<'_> {
    /// Coverage tile order and original per-row occurrence order, including
    /// genuine duplicates. `Roads::near` authenticated the complete cohort.
    pub fn drive_shared(&self) -> impl Iterator<Item = &Arc<DriveEdge>> {
        self.tiles.entries().iter().flat_map(|(_,tile)|self.roads.rows[tile].drive.edges())
    }
    pub fn walk_shared(&self) -> impl Iterator<Item = &Arc<WalkEdge>> {
        self.tiles.entries().iter().flat_map(|(_,tile)|self.roads.rows[tile].walk.edges())
    }
}
impl Roads {
    /// Accepted rows only append within a City. A changed digest is refused;
    /// scene replacement changes the actual graph identity. Thus row count is
    /// the exact existing topology revision, without a new mutable clock.
    pub fn revision(&self) -> u64 { self.rows.len() as u64 }

    pub fn near<'a>(&'a self, tiles: &'a NearbyTiles) -> Result<Near<'a>> {
        ensure!(self.map.upgrade().is_some(),"Police navigation actual map lifetime");
        ensure!(tiles.entries().iter().all(|(_,tile)|self.rows.contains_key(tile)),"Police navigation source receipts unavailable");
        Ok(Near { roads:self, tiles })
    }

    /// Identical learned-receipt semantics to Native Navigation: known rows
    /// may be visited, but an absent row remains explicitly missing.
    pub fn learned_drive_shared(
        &self, coverage: &Coverage, centre: [f64;2], radius: f64,
        nearby: &mut NearbyTiles, visit: &mut dyn FnMut(&Arc<DriveEdge>),
    ) -> std::result::Result<KnownRoads,NetworkError> {
        if self.map.upgrade().is_none(){return Err(NetworkError::Invalid("Police navigation actual map lifetime"));}
        coverage.around(centre,radius,nearby).map_err(|_|NetworkError::Limit("police learned coverage"))?;
        let mut result=KnownRoads::default();
        for (_,tile) in nearby.entries(){
            if let Some(row)=self.rows.get(tile){
                result.known_tiles+=1;
                for edge in row.drive.edges(){visit(edge);}
            }else{result.missing_tiles+=1;}
        }
        Ok(result)
    }
}
