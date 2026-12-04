//! Retained actual emergency-network adapter. No diagnostic query changes it.
use crate::navigation::Navigation;
use sop_core::{
    network::{DriveEdge, DriveGraphIdentity, GraphMemory, NetworkError, WalkEdge},
    police::{Nearby, Network, Way},
};
use sop_world::streaming::{Coverage, NearbyTiles};
use std::sync::Arc;

/// Escaping dispatch candidates retain their actual payload credit. Source
/// graph edges themselves remain charged by their existing owners.
pub(crate) struct ReservedEdges {
    edges: Vec<Arc<DriveEdge>>,
    _memory: GraphMemory,
}
impl std::ops::Deref for ReservedEdges {
    type Target = [Arc<DriveEdge>];
    fn deref(&self) -> &Self::Target {
        &self.edges
    }
}
struct Queries<'a> {
    nav: &'a Navigation,
    coverage: &'a Coverage,
    tiles: &'a mut NearbyTiles,
}
impl Nearby for Queries<'_> {
    fn learned_drive(
        &mut self,
        at: [f64; 2],
        radius: f64,
        visit: &mut dyn FnMut(&Arc<DriveEdge>),
    ) -> Result<bool, NetworkError> {
        self.nav
            .learned_drive_shared(self.coverage, at, radius, self.tiles, visit)
            .map(|r| r.missing_tiles == 0)
    }
    fn drive(
        &mut self,
        at: [f64; 2],
        radius: f64,
        visit: &mut dyn FnMut(&Arc<DriveEdge>),
    ) -> Result<(), NetworkError> {
        self.coverage
            .around(at, radius, self.tiles)
            .map_err(|_| NetworkError::Limit("police nearby coverage"))?;
        let near = self
            .nav
            .near(self.tiles)
            .map_err(|_| NetworkError::Invalid("police street receipts unavailable"))?;
        for edge in near.drive_shared() {
            visit(edge)
        }
        Ok(())
    }
    fn walk(
        &mut self,
        at: [f64; 2],
        radius: f64,
        visit: &mut dyn FnMut(&Arc<WalkEdge>),
    ) -> Result<(), NetworkError> {
        self.coverage
            .around(at, radius, self.tiles)
            .map_err(|_| NetworkError::Limit("police nearby coverage"))?;
        let near = self
            .nav
            .near(self.tiles)
            .map_err(|_| NetworkError::Invalid("police path receipts unavailable"))?;
        for edge in near.walk_shared() {
            visit(edge)
        }
        Ok(())
    }
}
pub struct State {
    owner: DriveGraphIdentity,
    network: Option<Network>,
    revision: Option<u64>,
    nearby: NearbyTiles,
    _memory: GraphMemory,
}
impl State {
    pub fn new(nav: &Navigation) -> Result<Self, NetworkError> {
        let memory = nav.drive.budget().reserve_memory(8192)?;
        let nearby =
            NearbyTiles::new(49).map_err(|_| NetworkError::Limit("police nearby allocation"))?;
        if nearby.retained_bytes() + std::mem::size_of::<Self>() > 8192 {
            return Err(NetworkError::Limit("police nearby bytes"));
        }
        Ok(Self {
            owner: nav.drive.identity(),
            network: None,
            revision: None,
            nearby,
            _memory: memory,
        })
    }
    fn prepare(&mut self, nav: &Navigation, coverage: &Coverage) -> Result<&Network, NetworkError> {
        if !nav.drive.owns_identity(&self.owner) {
            return Err(NetworkError::Invalid("foreign police routing owner"));
        }
        if self.revision != Some(nav.revision())
            || self
                .network
                .as_ref()
                .is_some_and(|n| !n.valid(&nav.drive, &nav.walk))
        {
            // Retain the previous learned-order/cost snapshot until the atomic
            // replacement is ready; old invalid routes never guide a car.
            self.revision = None;
        }
        if self.revision.is_none() {
            let mut query = Queries {
                nav,
                coverage,
                tiles: &mut self.nearby,
            };
            self.network = Some(Network::refresh(
                self.network.as_ref(),
                &nav.drive,
                &nav.walk,
                &mut query,
            )?);
            self.revision = Some(nav.revision());
        }
        Ok(self.network.as_ref().unwrap())
    }
    pub fn ensure(&mut self, nav: &Navigation, coverage: &Coverage) -> Result<(), NetworkError> {
        self.prepare(nav, coverage).map(|_| ())
    }
    #[allow(clippy::too_many_arguments)]
    pub fn ahead(&mut self,nav:&Navigation,coverage:&Coverage,at:[f64;2],velocity:[f64;2],aligned:bool,near:f64,far:f64)->Result<sop_core::police::roadblock::Ahead,NetworkError>{
        self.prepare(nav,coverage)?;let mut query=Queries{nav,coverage,tiles:&mut self.nearby};self.network.as_ref().unwrap().ahead(&nav.drive,&nav.walk,at,velocity,aligned,near,far,&mut query)
    }
    pub fn route(
        &mut self,
        nav: &Navigation,
        coverage: &Coverage,
        from: [f64; 2],
        to: [f64; 2],
        levels: [i32; 2],
    ) -> Result<Option<Way>, NetworkError> {
        self.route_with_foot(nav, coverage, from, to, true, Some(levels))
    }
    /// SAME actual emergency network; roads-only medical retries cannot reuse
    /// a mixed path merely because the endpoints are unchanged.
    #[allow(clippy::too_many_arguments)]
    pub fn route_with_foot(
        &mut self,
        nav: &Navigation,
        coverage: &Coverage,
        from: [f64; 2],
        to: [f64; 2],
        allow_foot: bool,
        levels: Option<[i32; 2]>,
    ) -> Result<Option<Way>, NetworkError> {
        self.prepare(nav, coverage)?;
        let mut query = Queries {
            nav,
            coverage,
            tiles: &mut self.nearby,
        };
        self.network.as_ref().unwrap().route_with_foot(
            &nav.drive, &nav.walk, from, to, allow_foot, levels, &mut query,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn lookout(
        &mut self,
        nav: &Navigation,
        coverage: &Coverage,
        search: &mut sop_core::police::Search,
        look: &mut Option<sop_core::police::Look>,
        at: [f64; 2],
        dt: f64,
        first: bool,
        others: &[[f64; 2]],
        level: i32,
        random: &mut impl FnMut() -> f64,
    ) -> Result<sop_core::police::Lookout, NetworkError> {
        self.prepare(nav, coverage)?;
        let mut query = Queries {
            nav,
            coverage,
            tiles: &mut self.nearby,
        };
        self.network.as_ref().unwrap().lookout(
            &nav.drive, &nav.walk, search, look, at, dt, first, others, level, &mut query, random,
        )
    }
    pub fn speed_limit(
        &mut self,
        nav: &Navigation,
        coverage: &Coverage,
        at: [f64; 2],
    ) -> Result<f64, NetworkError> {
        self.prepare(nav, coverage)?;
        let mut query = Queries {
            nav,
            coverage,
            tiles: &mut self.nearby,
        };
        self.network
            .as_ref()
            .unwrap()
            .speed_limit(&nav.drive, &nav.walk, at, &mut query)
    }
    pub fn reserved_edges(
        &mut self,
        nav: &Navigation,
        coverage: &Coverage,
        at: [f64; 2],
        radius: f64,
    ) -> Result<ReservedEdges, NetworkError> {
        self.prepare(nav, coverage)?;
        coverage
            .around(at, radius, &mut self.nearby)
            .map_err(|_| NetworkError::Limit("emergency actual candidate receipts"))?;
        let near = nav
            .near(&self.nearby)
            .map_err(|_| NetworkError::Invalid("emergency actual candidate source preparing"))?;
        let count = near.drive_shared().count();
        if count > nav.drive.budget().limits().candidates {
            return Err(NetworkError::Limit("emergency candidate maximum"));
        }
        let memory = nav
            .drive
            .budget()
            .reserve_memory(count * std::mem::size_of::<Arc<DriveEdge>>())?;
        let mut edges = Vec::with_capacity(count);
        edges.extend(near.drive_shared().cloned());
        Ok(ReservedEdges {
            edges,
            _memory: memory,
        })
    }
    pub fn edges(
        &mut self,
        nav: &Navigation,
        coverage: &Coverage,
        at: [f64; 2],
        radius: f64,
    ) -> Result<Vec<Arc<DriveEdge>>, NetworkError> {
        if !nav.drive.owns_identity(&self.owner) {
            return Err(NetworkError::Invalid("foreign police candidate owner"));
        }
        coverage
            .around(at, radius, &mut self.nearby)
            .map_err(|_| NetworkError::Limit("police candidate tiles"))?;
        let near = nav
            .near(&self.nearby)
            .map_err(|_| NetworkError::Invalid("police candidate receipts unavailable"))?;
        let count = near.drive_shared().count();
        if count > nav.drive.budget().limits().candidates {
            return Err(NetworkError::Limit("police edge candidates"));
        }
        let mut result = Vec::with_capacity(count);
        result.extend(near.drive_shared().cloned());
        Ok(result)
    }
    pub fn roadside(
        &mut self,
        nav: &Navigation,
        coverage: &Coverage,
        at: [f64; 2],
        level: i32,
    ) -> Result<Option<[f64; 2]>, NetworkError> {
        self.roadside_with_foot(nav, coverage, at, true, level)
    }
    pub fn roadside_with_foot(
        &mut self,
        nav: &Navigation,
        coverage: &Coverage,
        at: [f64; 2],
        allow_foot: bool,
        level: i32,
    ) -> Result<Option<[f64; 2]>, NetworkError> {
        self.prepare(nav, coverage)?;
        let mut query = Queries {
            nav,
            coverage,
            tiles: &mut self.nearby,
        };
        self.network
            .as_ref()
            .unwrap()
            .roadside(&nav.drive, &nav.walk, at, allow_foot, level, &mut query)
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"revision":self.revision,"incomplete_sync_edges":self.network.as_ref().map(Network::incomplete_edges),"bytes":self.retained_bytes()})
    }
    pub fn retained_bytes(&self) -> usize {
        8192 + self.network.as_ref().map_or(0, Network::retained_bytes)
    }
}
