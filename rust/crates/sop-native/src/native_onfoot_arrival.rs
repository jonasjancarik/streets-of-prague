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
/// A read-only view of the existing authenticated density owner. Arrival
/// retains the real graph/map scope; this does not own pixels or another job.
pub trait Density {
    fn owns(&self,index:&Arc<MapIndex>,graph:&sop_core::network::WalkGraph)->bool;
    fn pull(&self,index:&Arc<MapIndex>,graph:&sop_core::network::WalkGraph,edge:&WalkEdge)->Result<f64,sop_core::network::NetworkError>;
}
impl<T:Density+?Sized> Density for Arc<T>{
    fn owns(&self,index:&Arc<MapIndex>,graph:&sop_core::network::WalkGraph)->bool{(**self).owns(index,graph)}
    fn pull(&self,index:&Arc<MapIndex>,graph:&sop_core::network::WalkGraph,edge:&WalkEdge)->Result<f64,sop_core::network::NetworkError>{(**self).pull(index,graph,edge)}
}
#[cfg(not(target_arch="wasm32"))]
impl Density for native_footfall::Prepared {
    fn owns(&self,index:&Arc<MapIndex>,graph:&sop_core::network::WalkGraph)->bool{self.owns(index,graph)}
    fn pull(&self,index:&Arc<MapIndex>,graph:&sop_core::network::WalkGraph,edge:&WalkEdge)->Result<f64,sop_core::network::NetworkError>{
        self.field(index,graph).map_err(|_|sop_core::network::NetworkError::Invalid("actual arrival density map/graph"))?.pull(edge)
    }
}
pub struct Arrival {
    pub target: [f64; 2],
    pub began: bool,
    pub placed: bool,
    pub crowd: Option<crate::native_crowd::arrival::Receipt>,
    pub traffic_released: usize,
    source_scatter:bool,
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
        }
    }
}
/// The authentic teleportTo placement prefix, also used when the Source
/// foreground has no population owners. No Scene, actor or density is made.
pub fn place(at:&mut Arrival,hold:&mut Option<&'static str>,game:&mut Game,ground:&impl Ground)->Result<bool>{
    at.begin(game)?;
    if !at.placed {
        // All broad reads are real existing NativeKnown collision cells. Refuse on
        // first unready query; no missing cell becomes empty or a guessed height.
        let mut work = 0usize;
        let mut preparing = false;
        let point = sop_world::placement::nearest_walkable(
            |x, y| {
                work += 1;
                ensure!(work <= 100_000, "Metro arrival placement work cap");
                // Before track(), Source uses the global grid, where a positive
                // bridge mask opens blocked ground. Never guess a missing deck.
                let cell = sop_core::support::untracked_cell(ground, x, y);
                preparing = cell.is_none();
                cell.context("Metro arrival collision is preparing")
            },
            game.walker.x,
            game.walker.y,
            150.,
        );
        let point = match point {
            Ok(p) => p,
            Err(_) if preparing => {
                *hold = Some("The arrival pavement is preparing");
                return Ok(false);
            }
            Err(e) => return Err(e),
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
    step_with_density(at,hold,footfall,index,game,nav,coverage,ground,crowd,traffic,random,&mut |traffic,_|{let n=traffic.release_agents_for_arrival()?;before_scatter()?;Ok(n)})
}
#[allow(clippy::too_many_arguments,reason="Same Source arrival owners; only the borrowed authenticated density provider varies")]
pub fn step_with_density<F:Density+?Sized>(
    at:&mut Arrival,hold:&mut Option<&'static str>,footfall:&F,index:&Arc<MapIndex>,game:&mut Game,nav:&Navigation,coverage:&Coverage,ground:&impl Ground,crowd:&mut NativeCrowd,traffic:&mut NativeTraffic,random:&mut dyn FnMut()->f64,release_and_reset:&mut dyn FnMut(&mut NativeTraffic, &mut Game) -> Result<usize>,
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
        if !at.source_scatter {
            let centre=[game.walker.x,game.walker.y];
            let mut nearby=NearbyTiles::new(128)?;coverage.around(centre,330.,&mut nearby)?;
            let Ok(demand)=nav.near(&nearby)else{*hold=Some("Source destination density graph preparing");return Ok(false);};
            let mut draw=0.;
            for edge in demand.walk_shared(){let pts=&edge.raw().pts;let p=pts[pts.len()/2];if (p[0]-centre[0]).hypot(p[1]-centre[1])<330.{draw+=edge.path().length()*footfall.pull(index,&nav.walk,edge)?;}}
            let want=crowd.source_population_settings().unwrap().wanted(draw,40.)?;
            coverage.around(centre,330.*0.6,&mut nearby)?;
            let Ok(near)=nav.near(&nearby)else{*hold=Some("Source destination scatter graph preparing");return Ok(false);};
            let n=near.walk_shared().count();let _stage=nav.walk.budget().reserve_memory(n*size_of::<Arc<WalkEdge>>()+64)?;
            let mut edges=Vec::new();edges.try_reserve_exact(n)?;edges.extend(near.walk_shared().cloned());
            let sampler=sop_core::crowd::population::Sampler::new(&nav.walk,&edges,|edge|Ok(edge.path().length()*footfall.pull(index,&nav.walk,edge)?))?;
            at.traffic_released=release_and_reset(traffic, game)?;
            crowd.make_source_pass(&nav.walk,sampler,want,false,centre)?;at.source_scatter=true;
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
