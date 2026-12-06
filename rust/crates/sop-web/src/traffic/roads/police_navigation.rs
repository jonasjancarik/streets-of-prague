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
    /// Existing accepted topology changes only, independent of Source time.
    /// Changed source digests are still refused; retired leased rows stay paid.
    pub fn revision(&self) -> u64 { self.revision }

    /// Native `Navigation::near` contract: the first absent receipt is named,
    /// never treated as an empty street. Police callers map any error alike.
    pub fn near<'a>(&'a self, tiles: &'a NearbyTiles) -> std::result::Result<Near<'a>, TileId> {
        let alive = self.map.upgrade().is_some();
        for (_, tile) in tiles.entries() {
            if !alive || !self.rows.contains_key(tile) {
                return Err(*tile);
            }
        }
        Ok(Near { roads:self, tiles })
    }

    /// Native `metadata_ready`: every tile of the City's actual bounded map
    /// domain has its accepted drive/walk receipt (directions plan only then).
    pub fn metadata_ready(&self) -> bool {
        self.missing_police_domain().is_ok_and(|tile|tile.is_none())
    }

    /// Native `minimap_edges`: learned receipts in Coverage order, borrowed
    /// only for the call. Missing rows are counted, never certified empty.
    pub fn minimap_edges(
        &self, coverage: &Coverage, centre: [f64;2], radius: f64,
        nearby: &mut NearbyTiles, mut add: impl FnMut(&DriveEdge) -> Result<()>,
    ) -> Result<KnownRoads> {
        ensure!(self.map.upgrade().is_some(),"map navigation actual map lifetime");
        coverage.around(centre, radius, nearby)?;
        let mut result = KnownRoads::default();
        for (_, tile) in nearby.entries() {
            if let Some(row) = self.rows.get(tile) {
                result.known_tiles += 1;
                for edge in row.drive.edges() { add(edge)?; }
            } else { result.missing_tiles += 1; }
        }
        Ok(result)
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
