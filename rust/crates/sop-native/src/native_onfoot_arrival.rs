//! Shared actual Source teleportTo on-foot arrival. No reset/new body/clock.
use crate::{
    native_crowd::NativeCrowd, native_traffic::NativeTraffic,
    navigation::Navigation,
};
use anyhow::{Context, Result, ensure};
use sop_core::{
    network::{GraphMemory, WalkEdge},
    play::{Game, Ground},
};
use sop_world::{
    MapIndex,
    streaming::{Coverage, NearbyTiles},
};
use std::{mem::size_of, sync::Arc};
#[cfg(not(target_arch="wasm32"))]
use crate::native_footfall;
/// The same live built-up receipts used by peopleWanted and Footfall.
pub trait District {
    fn ready(&self, index: &Arc<MapIndex>, graph: &sop_core::network::WalkGraph) -> Result<bool>;
    fn few(&self, point: [f64; 2], tiles: &NearbyTiles) -> Option<f64>;
    fn busy(&self, x: f64, y: f64) -> Result<f64, sop_core::network::NetworkError>;
}
/// A read-only view of the existing authenticated density owner. Arrival
/// retains the real graph/map scope; this does not own pixels or another job.
pub trait Density {
    fn raster(&self, index: &Arc<MapIndex>, graph: &sop_core::network::WalkGraph) -> Option<&sop_core::footfall::Footfall> { let _ = (index, graph); None }
    fn owns(&self,index:&Arc<MapIndex>,graph:&sop_core::network::WalkGraph)->bool;
    fn pull(&self,index:&Arc<MapIndex>,graph:&sop_core::network::WalkGraph,edge:&WalkEdge)->Result<f64,sop_core::network::NetworkError>;
}
impl<T:Density+?Sized> Density for Arc<T>{
    fn raster(&self, index: &Arc<MapIndex>, graph: &sop_core::network::WalkGraph) -> Option<&sop_core::footfall::Footfall> { (**self).raster(index, graph) }
    fn owns(&self,index:&Arc<MapIndex>,graph:&sop_core::network::WalkGraph)->bool{(**self).owns(index,graph)}
    fn pull(&self,index:&Arc<MapIndex>,graph:&sop_core::network::WalkGraph,edge:&WalkEdge)->Result<f64,sop_core::network::NetworkError>{(**self).pull(index,graph,edge)}
}
#[cfg(not(target_arch="wasm32"))]
impl Density for native_footfall::Prepared {
    fn raster(&self, index: &Arc<MapIndex>, graph: &sop_core::network::WalkGraph) -> Option<&sop_core::footfall::Footfall> { self.field(index, graph).ok() }
    fn owns(&self,index:&Arc<MapIndex>,graph:&sop_core::network::WalkGraph)->bool{self.owns(index,graph)}
    fn pull(&self,index:&Arc<MapIndex>,graph:&sop_core::network::WalkGraph,edge:&WalkEdge)->Result<f64,sop_core::network::NetworkError>{
        self.field(index,graph).map_err(|_|sop_core::network::NetworkError::Invalid("actual arrival density map/graph"))?.pull(edge)
    }
}
/// Source main.ts scatterPeople. First collect the actual walkNear
/// neighbourhood. Only a nonempty sampler needs peopleWanted's wider ring.
pub(crate) enum Scatter {
    Waiting(&'static str),
    Empty,
    Ready(sop_core::crowd::population::Sampler, usize),
}

pub(crate) struct Neighbourhood<'a> {
    pub nav: &'a Navigation,
    pub coverage: &'a Coverage,
    pub index: &'a Arc<MapIndex>,
    pub district: Option<&'a dyn District>,
}

impl Neighbourhood<'_> {
    pub fn scatter(
        &self, footfall: &(impl Density + ?Sized), centre: [f64; 2], radius: f64,
        settings: sop_core::crowd::population::Settings,
    ) -> Result<Scatter> {
        use sop_core::crowd::population::{FEW, LIFE_RADIUS, Sampler};
        use sop_core::network::NetworkError;

        let graph = &self.nav.walk;
        ensure!(footfall.owns(self.index, graph), "foreign scatter Footfall owner");
        let mut tiles = NearbyTiles::new(128)?;
        self.coverage.around(centre, radius, &mut tiles)?;
        let Ok(near) = self.nav.near(&tiles) else {
            return Ok(Scatter::Waiting("Source scatter graph preparing"));
        };
        let count = near.walk_shared().count();
        if count == 0 { return Ok(Scatter::Empty); }
        let field = if let Some(area) = self.district {
            if !area.ready(self.index, graph)? {
                return Ok(Scatter::Waiting("Source built-up receipts preparing"));
            }
            Some((area, footfall.raster(self.index, graph).context("scatter raster owner absent")?))
        } else { None };
        let weight = |edge: &WalkEdge| {
            let pull = match field {
                Some((area, raster)) => raster.pull_with_beyond(edge, |x,y| area.busy(x,y)),
                None => footfall.pull(self.index, graph, edge),
            }?;
            Ok(edge.path().length() * pull)
        };
        let waiting = Scatter::Waiting("Source neighbourhood preparing");
        let sampler = match Sampler::from_ordered(graph, count, near.walk_shared(), weight) {
            Err(NetworkError::Limit("built-up publication readiness")) => return Ok(waiting),
            result => result?,
        };
        self.coverage.around(centre, LIFE_RADIUS, &mut tiles)?;
        let Ok(demand) = self.nav.near(&tiles) else {
            return Ok(Scatter::Waiting("Source density graph preparing"));
        };
        let mut draw = 0.;
        for edge in demand.walk_shared() {
            let pts = &edge.raw().pts;
            let p = pts[pts.len()/2];
            if (p[0]-centre[0]).hypot(p[1]-centre[1]) < LIFE_RADIUS {
                draw += match weight(edge) {
                    Err(NetworkError::Limit("built-up publication readiness")) => return Ok(waiting),
                    result => result?,
                };
            }
        }
        let few = match self.district {
            Some(area) => match area.few(centre, &tiles) {
                Some(few) => few,
                None => return Ok(waiting),
            },
            None => FEW,
        };
        Ok(Scatter::Ready(sampler, settings.wanted(draw, few)?))
    }
}

pub struct Arrival {
    pub target: [f64; 2],
    pub began: bool,
    pub placed: bool,
    pub crowd: Option<crate::native_crowd::arrival::Receipt>,
    pub traffic_released: usize,
    source_scatter:bool,
    pub(crate) station_arrival: bool,
    search: sop_world::placement::ArrivalSearch,
}
impl Arrival {
    /// Source teleportTo changes the streaming location before loadNow.
    /// No scatter, placement or simulation credit runs in this prefix.
    pub fn begin(&mut self, game: &mut Game) -> Result<()> {
        ensure!(!game.driving&&!game.boarding.active()&&self.target.into_iter().all(f64::is_finite),"Source on-foot placement actual role/target");
        if !self.began {
            game.walker.end_flight();
            game.walker_support.invalidate_teleport_position();
            [game.walker.x, game.walker.y] = self.target;
            game.walker.vx = 0.;
            game.walker.vy = 0.;
            self.began = true;
        }
        Ok(())
    }
    pub fn new(target: [f64; 2]) -> Self {
        Self {
            target,
            began: false,
            placed: false,
            crowd: None,
            traffic_released: 0,
            source_scatter:false,
            station_arrival: false,
            search: sop_world::placement::ArrivalSearch::new(target),
        }
    }
}
/// The authentic teleportTo placement prefix, also used when the Source
/// foreground has no population owners. No Scene, actor or density is made.
pub fn place(at:&mut Arrival,hold:&mut Option<&'static str>,game:&mut Game,ground:&impl Ground)->Result<bool>{
    at.begin(game)?;
    if !at.placed {
        let Some(point) = at.search.advance(|x, y| sop_core::support::untracked_cell(ground, x, y))?
            .filter(|p| ground.ready(p[0], p[1])) else {
            *hold = Some("The arrival pavement is preparing");
            return Ok(false);
        };
        [game.walker.x, game.walker.y] = point;
        game.walker_support.track(ground, point[0], point[1]);
        ensure!(
            game.walker_support.height.is_some_and(f64::is_finite),
            "Metro arrival support invalid"
        );
        at.placed = true;
    }
    *hold=None;Ok(true)
}
#[cfg(test)]
mod placement_tests {
    use super::*;
    #[cfg(not(target_arch="wasm32"))]
    #[test]
    fn destination_scatter_waits_for_receipts_then_uses_live_country_weights() {
        use sop_core::{crowd::population::Settings, footfall::{Footfall, pull_at}, network::{NetworkError, WalkGraph}};
        use std::cell::Cell;

        struct Field(Footfall);
        impl Density for Field {
            fn raster(&self, _: &Arc<MapIndex>, _: &WalkGraph) -> Option<&Footfall> { Some(&self.0) }
            fn owns(&self, _: &Arc<MapIndex>, graph: &WalkGraph) -> bool { self.0.same_budget(graph.budget()) }
            fn pull(&self, _: &Arc<MapIndex>, _: &WalkGraph, _: &WalkEdge) -> Result<f64, NetworkError> {
                panic!("an accepted live district must supply beyond-raster density")
            }
        }
        struct Area(Cell<u8>);
        impl District for Area {
            fn ready(&self, _: &Arc<MapIndex>, _: &WalkGraph) -> Result<bool> { Ok(self.0.get() != 0) }
            fn few(&self, _: [f64;2], _: &NearbyTiles) -> Option<f64> { (self.0.get() > 2).then_some(4.) }
            fn busy(&self, x: f64, y: f64) -> Result<f64, NetworkError> {
                assert_eq!([x,y], [200.,0.]);
                if self.0.get() == 1 { return Err(NetworkError::Limit("built-up publication readiness")); }
                Ok(0.002)
            }
        }
        let index = Arc::new(MapIndex::decode(br#"{"format":2,"area":"fixture","built":"arrival","size":[2000,2000],"origin":[1000,1000],"tile":2000,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":2000}}"#).unwrap());
        let coverage = Coverage::new(&index);
        let mut nav = Navigation::default();
        nav.reconcile_metadata(index.clone(), 1, &[sop_world::streaming::TileId(0,0)]).unwrap();
        let work = nav.next_metadata_work().unwrap().unwrap();
        let raw = serde_json::to_vec(&serde_json::json!({"i":0,"j":0,"box":[-1000,-1000,1000,1000],
            "drive":[], "buildings":[],
            "walk":[{"id":"walk","u":"a","v":"b","hw":"footway","width":2,"pts":[[150,0],[250,0]]}]})).unwrap();
        assert_eq!(nav.complete_metadata(work.prepare(raw)).unwrap(), crate::navigation::MetadataCompletion::Installed);
        let field = Field(Footfall::prepare_red8(nav.walk.budget(), [2,2], [0.,0.,2.,2.], 1., &[0;4], 1).unwrap());
        let area = Area(Cell::new(0));
        let scope = Neighbourhood { nav:&nav, coverage:&coverage, index:&index, district:Some(&area) };
        let settings = Settings::new(1., None).unwrap();
        let before = nav.walk.budget().usage().bytes;
        for phase in 0..3 {
            area.0.set(phase);
            assert!(matches!(scope.scatter(&field, [200.,0.], 198., settings).unwrap(), Scatter::Waiting(_)));
            assert_eq!(nav.walk.budget().usage().bytes, before);
        }
        area.0.set(3);
        let Scatter::Ready(sampler, want) = scope.scatter(&field, [200.,0.], 198., settings).unwrap() else { panic!("ready scatter") };
        let weight = 100. * pull_at(0.002).unwrap();
        assert_eq!(sampler.total(), weight);
        assert_eq!(want, settings.wanted(weight, 4.).unwrap());
        assert_ne!(want, settings.wanted(weight, 40.).unwrap());
    }

    struct Deck(f64);
    impl Ground for Deck {
        fn ready(&self, _: f64, _: f64) -> bool { true }
        fn height(&self, _: f64, _: f64) -> f64 { 0. }
        fn solid(&self, x: f64, _: f64) -> bool { x.abs() < 1.5 }
        fn each_level(&self, x: f64, _: f64, visit: &mut dyn FnMut(i32, f64)) {
            visit(1, if x == 1. { self.0 } else { 6. });
        }
        fn level_height(&self, _: f64, _: f64, level: i32) -> f64 {
            if level == 1 { 6. } else { 0. }
        }
        fn has_levels(&self, _: f64, _: f64) -> bool { true }
    }
    #[test]
    fn hospital_prefix_preserves_the_pending_target_across_loading() {
        let mut game=Game::default();
        game.walker.vx=2.;
        game.walker.vy=-3.;
        let mut at=Arrival::new([0.,2.]);
        at.begin(&mut game).unwrap();
        assert_eq!([game.walker.x,game.walker.y],at.target);
        assert_eq!([game.walker.vx,game.walker.vy],[0.;2]);
        assert!(at.began && !at.placed && at.crowd.is_none() && !at.source_scatter);
        assert!(place(&mut at,&mut None,&mut game,&Deck(6.)).unwrap());
        at.begin(&mut game).unwrap();
        assert_eq!(game.walker_support.level,Some(1));
        assert!(at.placed);
    }
    #[test]
    fn arrival_deck_waits_on_unresolved_footprint_then_tracks_once() {
        let mut game = Game::default();
        let mut at = Arrival::new([0., 2.]);
        let mut hold = None;
        assert!(!place(&mut at, &mut hold, &mut game, &Deck(f64::NAN)).unwrap());
        assert!(at.began && !at.placed && hold.is_some());
        assert_eq!(game.walker_support.level, None);
        assert!(place(&mut at, &mut hold, &mut game, &Deck(6.)).unwrap());
        assert!(at.placed && hold.is_none());
        assert_eq!([game.walker.x, game.walker.y], at.target);
        assert_eq!(game.walker_support.level, Some(1));
        assert_eq!(game.walker_support.height, Some(6.));
        assert_eq!(Deck(6.).base_cell(0., 2.), 255);
        assert!(place(&mut at, &mut hold, &mut game, &Deck(f64::NAN)).unwrap());
        assert_eq!(game.walker_support.level, Some(1));
    }
}

#[allow(clippy::too_many_arguments)]
#[allow(
    dead_code,
    reason = "Legacy no-responder wrapper retains exact default behavior"
)]
#[cfg(not(target_arch="wasm32"))]
pub fn step(
    at: &mut Arrival,
    hold: &mut Option<&'static str>,
    footfall: &native_footfall::Prepared,
    index: &Arc<MapIndex>,
    game: &mut Game,
    nav: &Navigation,
    coverage: &Coverage,
    ground: &impl Ground,
    crowd: &mut NativeCrowd,
    traffic: &mut NativeTraffic,
    random: &mut dyn FnMut() -> f64,
) -> Result<bool> {
    step_with_reset(
        at,
        hold,
        footfall,
        index,
        game,
        nav,
        coverage,
        ground,
        crowd,
        traffic,
        random,
        &mut || Ok(()),
    )
}
#[allow(clippy::too_many_arguments)]
#[cfg(not(target_arch="wasm32"))]
pub fn step_with_reset(
    at: &mut Arrival,
    hold: &mut Option<&'static str>,
    footfall: &native_footfall::Prepared,
    index: &Arc<MapIndex>,
    game: &mut Game,
    nav: &Navigation,
    coverage: &Coverage,
    ground: &impl Ground,
    crowd: &mut NativeCrowd,
    traffic: &mut NativeTraffic,
    random: &mut dyn FnMut() -> f64,
    before_scatter: &mut dyn FnMut() -> Result<()>,
) -> Result<bool> {
    step_with_density(at,hold,footfall,None,index,game,nav,coverage,ground,crowd,traffic,random,&mut |traffic,_|{let n=traffic.release_agents_for_arrival()?;before_scatter()?;Ok(n)})
}
#[allow(clippy::too_many_arguments,reason="Same Source arrival owners; only the borrowed authenticated density provider varies")]
pub fn step_with_density<F:Density+?Sized>(
    at:&mut Arrival,hold:&mut Option<&'static str>,footfall:&F,district:Option<&dyn District>,index:&Arc<MapIndex>,game:&mut Game,nav:&Navigation,coverage:&Coverage,ground:&impl Ground,crowd:&mut NativeCrowd,traffic:&mut NativeTraffic,random:&mut dyn FnMut()->f64,release_and_reset:&mut dyn FnMut(&mut NativeTraffic, &mut Game) -> Result<usize>,
)->Result<bool>{
    ensure!(
        footfall.owns(index, &nav.walk),
        "foreign Source arrival map/graph"
    );
    ensure!(
        !game.driving && !game.boarding.active(),
        "Source arrival body role changed"
    );
    ensure!(
        at.target.into_iter().all(f64::is_finite) && coverage.at(at.target).is_some(),
        "Source arrival outside actual map"
    );
    if !at.began {ensure!(crowd.preflight_arrival(&nav.walk)? && traffic.preflight_arrival_release()?,"Metro pending population changed during hold");}
    if !place(at,hold,game,ground)?{return Ok(false);}
    if crowd.source_population_enabled(){
        // Temporary native train workaround. The player has a verified
        // pavement and the usual service reset still runs exactly once.
        // Leave ambient walkers in place for ordinary city-life updates.
        // Do not start a destination pass or retain a delayed pass.
        if at.station_arrival && !at.source_scatter {
            at.traffic_released = release_and_reset(traffic, game)?;
            crowd.station_handoff(ground)?;
            game.camera.fresh = true;
            return Ok(true);
        }
        if !at.source_scatter {
            let centre=[game.walker.x,game.walker.y];
            let scope = Neighbourhood { nav, index, coverage, district };
            let settings = crowd.source_population_settings().context("arrival population settings")?;
            let (sampler, want) = match scope.scatter(footfall, centre, 330.*0.6, settings)? {
                Scatter::Waiting(reason) => { *hold = Some(reason); return Ok(false); }
                Scatter::Empty => {
                    at.traffic_released = release_and_reset(traffic, game)?;
                    crowd.source_empty_scatter(ground)?;
                    *hold = None;
                    game.camera.fresh = true;
                    return Ok(true);
                }
                Scatter::Ready(sampler, want) => (sampler, want),
            };
            at.traffic_released=release_and_reset(traffic, game)?;
            crowd.make_source_pass(&nav.walk,nav.revision(),sampler,want,false,centre)?;at.source_scatter=true;
        }
        if !crowd.advance_source_scatter(&nav.walk,ground,crowd.source_wardrobe(),random,&mut |_|false,
            &mut|bounds|ground.ready_region(bounds),&mut |p|p.appearance.look.hex.iter().all(|&v|v<=0xffffff))?{
            *hold=Some("Source destination actual chosen civilian support preparing");return Ok(false);
        }
        *hold=None;game.camera.fresh=true;return Ok(true);
    }
    if at.crowd.is_none() {
        // Fresh destination district in actual TileWorld.around receipt order. Never
        // graph.edges(), a remembered origin list, or a reconstructed graph owner.
        let mut nearby = NearbyTiles::new(49)?;
        coverage.around([game.walker.x, game.walker.y], 180., &mut nearby)?;
        let near = match nav.near(&nearby) {
            Ok(n) => n,
            Err(_) => {
                *hold = Some("The destination walk graph is preparing");
                return Ok(false);
            }
        };
        let centre = coverage
            .at([game.walker.x, game.walker.y])
            .context("Metro arrival outside actual map coverage")?;
        for dx in [-188., 0., 188.] {
            for dy in [-188., 0., 188.] {
                let point = [game.walker.x + dx, game.walker.y + dy];
                if coverage
                    .at(point)
                    .is_none_or(|t| t.0.abs_diff(centre.0) > 1 || t.1.abs_diff(centre.1) > 1)
                    || !ground.ready(point[0], point[1])
                {
                    *hold = Some("The actual destination district is preparing");
                    return Ok(false);
                }
            }
        }
        let count = near.walk_shared().count();
        ensure!(
            count <= sop_core::footfall::MAX_EDGES,
            "Metro destination sampler cap"
        );
        let _stage: GraphMemory = nav
            .walk
            .budget()
            .reserve_memory(count * size_of::<Arc<WalkEdge>>() + 64)?;
        let mut edges = Vec::new();
        edges.try_reserve_exact(count)?;
        edges.extend(near.walk_shared().cloned());
        ensure!(
            edges.capacity() == count,
            "Metro destination sampler capacity"
        );
        crowd.sync_graph(&nav.walk, nav.revision())?;
        let sampler = sop_core::footfall::PeopleSampler::prepare_with_pull(&nav.walk,&edges,&mut|edge|footfall.pull(index,&nav.walk,edge))?;
        // Geometry/graph/budget preflight is complete before Source releases agents
        // or consumes placement RNG. The actual kept person remains on its own route.
        at.traffic_released = release_and_reset(traffic, game)?;
        at.crowd = Some(crowd.relocate_for_arrival(&sampler, ground, random)?);
    }
    if !crowd.arrival_support_ready(at.crowd.as_ref().unwrap(), ground)? {
        *hold = Some("Relocated people's actual support is preparing");
        return Ok(false);
    }
    *hold = None;
    game.camera.fresh = true;
    Ok(true)
}
