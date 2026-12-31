//! Browser host glue for the SAME Native Source Crowd constructor/scatter.
//! One private cold cursor commits before the first actual fixed Source step.
use super::*;
use anyhow::Context;
use sop_core::{Camera,crowd::{Wardrobe,Person},network::{GraphMemory,NetworkError},play::Ground};
use sop_world::{ambience_spatial::{FootfallMap,Beyond},streaming::{Coverage,NearbyTiles,TileId}};
/// Source constructs against its loaded grid: the SAME coverage tiles whose
/// walk receipts form the constructor topology. Native pins that accepted
/// cohort; here every member is requested through the existing traffic ground
/// donor union (City::regions) and must be real before any constructor query.
/// Graph-paid; dropped once all constructors exist (scatter is separately strict).
struct Cohort{tiles:Vec<(TileId,[f64;2])>,_memory:GraphMemory}
#[derive(Default)]
pub(super) struct Arrival{
    random:Option<SessionRandom>,before:u64,roster_started:bool,pub ready:bool,
    cohort:Option<Cohort>,ground_wait:bool,
}
impl Arrival{
    pub fn sealed(&self)->bool{self.roster_started&&!self.ready}
    /// True only while the retained constructor awaits real cohort ground.
    pub fn ground_wait(&self)->bool{self.ground_wait}
    /// One interior box per cohort tile: the donor union selects exactly that
    /// member (no neighbour from a shared closed edge, no nearest-N cut).
    pub fn constructor_regions(&self)->impl Iterator<Item=[[f64;2];2]>+'_{
        self.cohort.iter().flat_map(|c|c.tiles.iter().map(|(_,p)|[[p[0]-0.5,p[1]-0.5],[p[0]+0.5,p[1]+0.5]]))
    }
    pub fn begin(&mut self,live:&SessionRandom)->Result<()>{
        if self.random.is_none(){self.before=live.draws();self.random=Some(*live);}
        ensure!(self.before==live.draws(),"cold pedestrian Source stream changed before publication");Ok(())
    }
    pub fn random(&mut self)->&mut SessionRandom{self.random.as_mut().expect("actual cold Source stream")}
    pub fn commit(&mut self,live:&mut SessionRandom)->Result<()>{
        ensure!(!self.ready&&live.draws()==self.before,"cold Source cursor commit once");
        *live=self.random.take().expect("actual cold Source cursor");self.ready=true;Ok(())
    }
    pub fn status(&self)->serde_json::Value{serde_json::json!({"ready":self.ready,"roster_started":self.roster_started,"before_draws":self.before,"private_draws":self.random.map(|r|r.draws()),
        "constructor_cohort":self.cohort.as_ref().map(|c|c.tiles.iter().map(|(t,_)|*t).collect::<Vec<_>>()),"constructor_ground_wait":self.ground_wait})}
}
// Source's synchronous constructor sees only its already loaded grid. It does
// not ask an asynchronous worker to load every randomly chosen room position.
// Floor support is acquired later by the authentic initial scatter/live path.
// Same contract as Native's pinned constructor_ground: only cohort members
// with real ground are ready; anything else is solid255, never sampled.
struct ConstructorGround<'a,G>{world:&'a G,coverage:&'a Coverage,tiles:&'a [(TileId,[f64;2])]}
impl<G:Ground> Ground for ConstructorGround<'_,G>{
    fn tram_track(&self, x: f64, y: f64, level: i32) -> Option<sop_core::play::TramTrack> {
        if !self.ready(x, y) { return None; }
        self.world.tram_track(x, y, level)
    }
    fn ready(&self,x:f64,y:f64)->bool{self.coverage.at([x,y]).is_some_and(|tile|self.tiles.iter().any(|(t,_)|*t==tile))&&self.world.ready(x,y)}
    fn height(&self,_:f64,_:f64)->f64{f64::NAN}
    fn solid(&self,x:f64,y:f64)->bool{self.base_cell(x,y)!=0}
    fn base_cell(&self,x:f64,y:f64)->u8{if self.ready(x,y){self.world.base_cell(x,y)}else{255}}
}
/// The exact topology tiles, captured with it. Fallible preparation only;
/// the caller publishes it together with the constructor topology.
fn capture_cohort(roads:&roads::Roads,coverage:&Coverage,at:[f64;2])->Result<Cohort>{
    let index=roads.index()?;
    let maximum=index.tiles.len().min(128);
    let _nearby=roads.walk.budget().reserve_memory(NearbyTiles::retained_bytes_bound(maximum)?)?;
    let mut nearby=NearbyTiles::new(maximum)?;coverage.around(at,380.,&mut nearby)?;
    let n=nearby.entries().len();
    let memory=roads.walk.budget().reserve_memory(std::mem::size_of::<Cohort>()+n*std::mem::size_of::<(TileId,[f64;2])>())?;
    let mut tiles=Vec::new();tiles.try_reserve_exact(n)?;
    ensure!(tiles.capacity()==n,"actual paid constructor cohort capacity");
    for &(_,tile) in nearby.entries(){
        let b=index.tile_bounds(tile).context("Source constructor cohort tile bounds")?;
        let p=[(b[0]+b[2])/2.,(b[1]+b[3])/2.];
        ensure!(coverage.at(p)==Some(tile),"Source constructor cohort tile centre");
        tiles.push((tile,p));
    }
    Ok(Cohort{tiles,_memory:memory})
}
#[allow(clippy::too_many_arguments,reason="Actual shared Source constructor, immutable picture and private cold cursor")]
pub(super) fn construct(arrival:&mut Arrival,crowd:&mut crate::native_crowd::NativeCrowd,roads:&roads::Roads,coverage:&Coverage,at:[f64;2],world:&impl Ground,wardrobe:Wardrobe,picture:&mut dyn FnMut(&Person)->bool)->Result<bool>{
    if crowd.source_constructors_complete(){arrival.cohort=None;arrival.ground_wait=false;return Ok(true);}
    if !arrival.roster_started{
        let edges=roads.walk_candidates(coverage,at,380.)?;
        if edges.values.is_empty(){return Ok(false);}
        let members=capture_cohort(roads,coverage,at)?;
        // Crowd.add reads Source's global walk.edges once, in insertion order;
        // scatterPeople below intentionally reads the tile occurrence lists.
        let _list=roads.walk.budget().reserve_memory(edges.values.len()*std::mem::size_of::<std::sync::Arc<sop_core::network::WalkEdge>>()+64)?;
        let mut unique=Vec::new();unique.try_reserve_exact(edges.values.len())?;
        unique.extend(roads.walk.edges().iter().filter(|e|edges.values.iter().any(|v|std::sync::Arc::ptr_eq(e,v))).cloned());
        crowd.set_source_constructor_topology(sop_core::crowd::PopulationTopology::prepare(&roads.walk,&unique)?)?;
        arrival.cohort=Some(members);arrival.roster_started=true;
    }
    let Arrival{random,cohort,ground_wait,..}=&mut *arrival;
    let members=cohort.as_ref().context("Source constructor World cohort owner")?;
    // Every member's real ground precedes the first AND each resumed query.
    // Waiting consumes no draw; the retained cursor/topology are unchanged.
    *ground_wait = !members.tiles.iter().all(|(tile,p)|coverage.at(*p)==Some(*tile)&&world.ready(p[0],p[1]));
    if *ground_wait{return Ok(false);}
    let random=random.as_mut().context("actual cold Source stream")?;
    let ground=ConstructorGround{world,coverage,tiles:&members.tiles};
    let done=crowd.construct_source_roster(&roads.walk,&ground,wardrobe,&mut||random.draw(),&mut |_|true,picture)?;
    if done{arrival.cohort=None;}
    Ok(done)
}
pub(crate) fn pull(field:&FootfallMap,e:&sop_core::network::WalkEdge)->Result<f64,NetworkError>{
    // This bounded Source map has no generated country owner. Source's beyond
    // callback therefore reads a genuinely absent builtUp entry, exactly0.
    sop_core::footfall::source_pull(e,|x,y|field.at(x,y,|_,_|Beyond::CheckedSourceAbsent).map_err(|_|NetworkError::Invalid("actual pedestrian Footfall")))
}
#[allow(clippy::too_many_arguments,reason="Same Source scatter inputs and one retained chosen callback")]
pub(super) fn scatter(crowd:&mut crate::native_crowd::NativeCrowd,roads:&roads::Roads,coverage:&sop_world::streaming::Coverage,field:&FootfallMap,at:[f64;2],world:&impl Ground,camera:Camera,radius:f64,wardrobe:Wardrobe,only_far:bool,random:&mut dyn FnMut()->f64,picture:&mut dyn FnMut(&Person)->bool)->Result<bool>{
    let settings=crowd.source_population_settings().context("same Source population owner")?;
    if !crowd.source_scatter_active(){
        let demand=roads.walk_candidates(coverage,at,330.)?;
        let mut draw=0.;for edge in &demand.values{let pts=&edge.raw().pts;let p=pts[pts.len()/2];if (p[0]-at[0]).hypot(p[1]-at[1])<330.{draw+=edge.path().length()*pull(field,edge)?;}}
        let want=settings.wanted(draw,40.)?;
        drop(demand);
        let edges=roads.walk_candidates(coverage,at,if only_far{330_f64.min(radius+90.)}else{330.*0.6})?;
        if edges.values.is_empty(){crowd.source_empty_scatter(world)?;return Ok(true);}
        let sampler=sop_core::crowd::population::Sampler::new(&roads.walk,&edges.values,|e|Ok(e.path().length()*pull(field,e)?))?;
        crowd.make_source_pass(&roads.walk,roads.revision(),sampler,want,only_far,at)?;
    }
    Ok(crowd.advance_source_scatter(&roads.walk,world,wardrobe,random,&mut|p|(p[0]-camera.eye[0]).hypot(p[1]+camera.eye[2])>radius,&mut|b|roads.source_region_ready(coverage,world,b),picture)?)
}
