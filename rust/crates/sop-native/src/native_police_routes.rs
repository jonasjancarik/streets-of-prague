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
            .map_err(|tile| {
                eprintln!("emergency street receipt missing: tile={tile:?} at={at:?} radius={radius}");
                NetworkError::Invalid("police street receipts unavailable")
            })?;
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
        self.candidate_edges(nav, coverage, at, radius)
    }
    pub(crate) fn candidate_edges(
        &mut self, nav: &Navigation, coverage: &Coverage, at: [f64;2], radius: f64,
    ) -> Result<ReservedEdges, NetworkError> {
        if !nav.drive.owns_identity(&self.owner) {
            return Err(NetworkError::Invalid("foreign emergency candidate owner"));
        }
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
    /// Source wayOut samples the FULL authored edge, not its intersection with
    /// the350m candidate neighborhood. Certify every possible endpoint before
    /// policy mutation or random draws; a held prefix only repeats readiness.
    pub fn way_out_ready(
        &mut self,
        nav: &Navigation,
        coverage: &Coverage,
        at: [f64; 2],
        mut scope: impl FnMut([f64; 2], f64) -> Result<bool, NetworkError>,
    ) -> Result<bool, NetworkError> {
        if !scope(at, 350.)? { return Ok(false); }
        let edges = self.candidate_edges(nav, coverage, at, 350.)?;
        // The entire 40 m endpoint query of a segment inside the inner
        // circle was certified by the initial 350 m query. A straight
        // segment stays within its endpoints' disk. Keep a small margin
        // for interpolation and tile boundaries, including exact tangency.
        let endpoint = sop_core::police::ROUTE_ENDPOINT_RADIUS + 0.0001;
        let inside = |p: [f64; 2]| {
            (p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2) < (350. - endpoint).powi(2)
        };
        // Scope stores a union of navigation tiles for this attempt. A
        // repeated subset cannot add an interest or change readiness.
        // On larger maps the small directory can fill, in which case
        // unrecorded tiles simply continue through the ordinary checks.
        let mut seen = [sop_world::streaming::TileId(0, 0); 128];
        let mut count = 0;
        let mut ready = true;
        for edge in edges.iter().filter(|e| !e.raw().bridge && !e.raw().tunnel) {
            for pair in edge.path().pts().windows(2) {
                let [a,b] = [pair[0],pair[1]];
                if inside(a) && inside(b) { continue; }
                let mid = [(a[0]+b[0])*0.5,(a[1]+b[1])*0.5];
                let radius = (b[0]-a[0]).hypot(b[1]-a[1])*0.5 + endpoint;
                coverage.around(mid, radius, &mut self.nearby)
                    .map_err(|_| NetworkError::Limit("departure endpoint coverage"))?;
                let mut new_tile = false;
                for &(_, tile) in self.nearby.entries() {
                    if seen[..count].contains(&tile) { continue; }
                    new_tile = true;
                    if let Some(slot) = seen.get_mut(count) {
                        *slot = tile;
                        count += 1;
                    }
                }
                if new_tile { ready &= scope(mid, radius)?; }
            }
        }
        Ok(ready)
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

#[cfg(test)]
mod departure_tests {
    use super::*;
    // Three genuine dispatches to one fire, including two uphill starts on
    // Hybernská. The last, flatter departure is the control. Use the same
    // road, ground and vehicle solver as an offscreen engine.
    #[test]
    fn fire_engine_can_leave_hybernska_for_the_wilsonova_viaduct() -> anyhow::Result<()> {
        use sop_core::{driving::Car, play::native_car, police, support::Support, vehicle};
        use sop_world::{AssetSource, MapIndex, streaming::TileId, tile_job::TileBytes, tile_sources::TileSources};
        let root = std::env::var_os("SOP_PRAGUE_DATA").map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let files = crate::assets::Assets::Local(root.clone());
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        let index = Arc::new(MapIndex::decode(&rt.block_on(files.read("index.json"))?)?);
        let sources = Arc::new(rt.block_on(TileSources::fetch(&files))?);
        let target = [-1979.330485963643, 3208.8327324000943];
        let coverage = Coverage::new(&index);
        let mut tiles = NearbyTiles::new(49)?;
        coverage.around(target, 440., &mut tiles)?;
        let mut nav = Navigation::full_city(&index)?;
        for &(_, tile) in tiles.entries() {
            crate::navigation::tests::load_fire_metadata(&mut nav, &root, &index, tile);
        }
        let mut routes = State::new(&nav)?;
        let stop = routes.roadside_with_foot(&nav, &coverage, target, true, 2)?.unwrap();
        let fire = vehicle::profile(vehicle::FourWheelClass::Fire, None).unwrap();
        for (tile, x, y, h) in [
            (TileId(61, 64), -2054.66584913602, 3000.1704207804273, -0.49572420908430237),
            (TileId(60, 64), -2097.382740519963, 3037.7855904850235, -0.44660065970065266),
            (TileId(60, 64), -2243.302417187526, 3068.1865007855868, 0.004374099604762476),
        ] {
            let world = rt.block_on(TileBytes::fetch(&files, &index, tile))?
                .with_source_ground()
                .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
                .build_with_sources(index.clone(), Some(sources.clone()))?.world;
            let way = routes.route_with_foot(&nav, &coverage, [x, y], stop, true, Some([0, 2]))?.unwrap();
            let dt = 1. / 60.;
            let mut car = Car::from_profile(fire.clone(), x, y, h).unwrap();
            let mut support = Support::default();
            support.track(world.as_ref(), x, y);
            let mut follower = police::Follower { replan: 2., ..Default::default() };
            let mut distance = 0.;
            for _ in 0..480 {
                let driver = police::Driver {
                    point: [car.x, car.y],
                    heading: car.h,
                    forward_speed: car.forward(),
                };
                let aim = police::along(driver, &mut follower, way.line(), way.foot(), 25., 14.)?;
                let controls = police::pedals(driver, &mut follower, aim, dt)?;
                assert_eq!(follower.reverse, 0., "reversed on a clear hill at {x}, {y}");
                let step = native_car::advance_on(
                    &mut car, &mut support, world.as_ref(), Some(controls), dt,
                    Default::default(), Default::default(),
                ).unwrap();
                assert_eq!(step.collisions, 0);
                distance = (car.x - x) * h.cos() + (car.y - y) * h.sin();
                if distance > 4. { break; }
            }
            assert!(distance > 4., "no forward progress from {x}, {y} in eight seconds");
        }
        Ok(())
    }

    #[test]
    fn actual_fire_departure_certifies_full_authored_candidates_before_policy() {
        use sop_world::MapIndex;
        use std::collections::BTreeSet;
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now");
        let index=Arc::new(MapIndex::decode(&std::fs::read(root.join("index.json")).unwrap()).unwrap());
        let coverage=Coverage::new(&index);
        let at=[-4373.63214408067,2125.772635509082];
        let mut tiles=NearbyTiles::new(49).unwrap();
        coverage.around(at,431.,&mut tiles).unwrap();
        let mut wanted:BTreeSet<_>=tiles.entries().iter().map(|(_,t)|*t).collect();
        let original=wanted.clone();
        let mut nav=Navigation::full_city(&index).unwrap();
        let load = |nav: &mut Navigation, tile| {
            crate::navigation::tests::load_fire_metadata(nav, &root, &index, tile);
        };
        for &tile in &wanted {load(&mut nav,tile);}
        let mut routes=State::new(&nav).unwrap();
        let candidates=routes.edges(&nav,&coverage,at,350.).unwrap();
        let order:Vec<_>=candidates.iter().map(|e|e.raw().id.clone()).collect();
        let before=nav.drive.budget().usage().bytes;
        let mut scopes=0;
        assert!(!routes.way_out_ready(&nav,&coverage,at,|point,radius| {
            scopes+=1;
            coverage.around(point,radius,&mut tiles).unwrap();
            wanted.extend(tiles.entries().iter().map(|(_,t)|*t));
            Ok(nav.near(&tiles).is_ok())
        }).unwrap());
        assert_eq!(nav.drive.budget().usage().bytes,before,"candidate payload credit returns on a hold");
        assert!(wanted.len()<=128,"existing service intent bound remains unchanged: {}",wanted.len());
        // Every sampled point on eligible authored edges must retain all
        // actual route endpoints, including those outside the old disk.
        assert!(scopes <= wanted.len() + 1);
        for edge in candidates.iter().filter(|e| !e.raw().bridge && !e.raw().tunnel) {
            for pair in edge.path().pts().windows(2) {
                let [a, b] = [pair[0], pair[1]];
                for t in [0., 0.25, 0.5, 0.75, 1.] {
                    let p = [a[0] + (b[0]-a[0])*t, a[1] + (b[1]-a[1])*t];
                    coverage.around(p, sop_core::police::ROUTE_ENDPOINT_RADIUS, &mut tiles).unwrap();
                    assert!(tiles.entries().iter().all(|(_, id)| wanted.contains(id)));
                }
            }
        }
        let mut witness=None;
        for edge in candidates.iter().filter(|e|!e.raw().bridge&&!e.raw().tunnel) {
            for &point in edge.path().pts() {
                if (point[0]-at[0]).hypot(point[1]-at[1])<250. {continue;}
                coverage.around(point,40.,&mut tiles).unwrap();
                if nav.near(&tiles).is_err(){witness=Some(point);break;}
            }
            if witness.is_some(){break;}
        }
        let witness=witness.expect("real full authored candidate extends outside old431m metadata");
        assert!(routes.route_with_foot(&nav,&coverage,at,witness,true,None).is_err());
        for &tile in wanted.difference(&original) {load(&mut nav,tile);}
        assert!(routes.way_out_ready(&nav,&coverage,at,|point,radius|{
            coverage.around(point,radius,&mut tiles).unwrap();Ok(nav.near(&tiles).is_ok())
        }).unwrap());
        assert_eq!(routes.edges(&nav,&coverage,at,350.).unwrap().iter().map(|e|e.raw().id.clone()).collect::<Vec<_>>(),order);
        let path=routes.route_with_foot(&nav,&coverage,at,witness,true,None).unwrap();
        assert!(path.is_some(),"actual missed endpoint has a Source departure route");
        eprintln!("actual Fire departure: old_tiles={} complete_tiles={} candidates={} scopes={} witness={witness:?}",original.len(),wanted.len(),candidates.len(),scopes);
    }
}
