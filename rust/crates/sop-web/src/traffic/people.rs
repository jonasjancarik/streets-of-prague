//! Browser host glue for the SAME Native Source Crowd constructor/scatter.
//! One private cold cursor commits before the first actual fixed Source step.
use super::*;
use anyhow::Context;
use sop_core::{Camera,crowd::{Wardrobe,Person},network::NetworkError,play::Ground};
use sop_world::ambience_spatial::{FootfallMap,Beyond};
#[derive(Default)]
pub(super) struct Arrival{
    random:Option<SessionRandom>,before:u64,roster_started:bool,pub ready:bool,
}
impl Arrival{
    pub fn sealed(&self)->bool{self.roster_started&&!self.ready}
    pub fn begin(&mut self,live:&SessionRandom)->Result<()>{
        if self.random.is_none(){self.before=live.draws();self.random=Some(*live);}
        ensure!(self.before==live.draws(),"cold pedestrian Source stream changed before publication");Ok(())
    }
    pub fn random(&mut self)->&mut SessionRandom{self.random.as_mut().expect("actual cold Source stream")}
    pub fn commit(&mut self,live:&mut SessionRandom)->Result<()>{
        ensure!(!self.ready&&live.draws()==self.before,"cold Source cursor commit once");
        *live=self.random.take().expect("actual cold Source cursor");self.ready=true;Ok(())
    }
    pub fn status(&self)->serde_json::Value{serde_json::json!({"ready":self.ready,"roster_started":self.roster_started,"before_draws":self.before,"private_draws":self.random.map(|r|r.draws())})}
}
// Source's synchronous constructor sees only its already loaded grid. It does
// not ask an asynchronous worker to load every randomly chosen room position.
// Floor support is acquired later by the authentic initial scatter/live path.
struct ConstructorGround<'a,G>(&'a G);
impl<G:Ground> Ground for ConstructorGround<'_,G>{
    fn ready(&self,x:f64,y:f64)->bool{self.0.ready(x,y)}
    fn height(&self,_:f64,_:f64)->f64{f64::NAN}
    fn solid(&self,x:f64,y:f64)->bool{self.base_cell(x,y)!=0}
    fn base_cell(&self,x:f64,y:f64)->u8{if self.0.ready(x,y){self.0.base_cell(x,y)}else{255}}
}
#[allow(clippy::too_many_arguments,reason="Actual shared Source constructor, immutable picture and private cold cursor")]
pub(super) fn construct(arrival:&mut Arrival,crowd:&mut crate::native_crowd::NativeCrowd,roads:&roads::Roads,coverage:&sop_world::streaming::Coverage,at:[f64;2],world:&impl Ground,wardrobe:Wardrobe,picture:&mut dyn FnMut(&Person)->bool)->Result<bool>{
    if crowd.source_constructors_complete(){return Ok(true);}
    if !arrival.roster_started{
        let edges=roads.walk_candidates(coverage,at,380.)?;
        if edges.values.is_empty(){return Ok(false);}
        // Crowd.add reads Source's global walk.edges once, in insertion order;
        // scatterPeople below intentionally reads the tile occurrence lists.
        let _list=roads.walk.budget().reserve_memory(edges.values.len()*std::mem::size_of::<std::sync::Arc<sop_core::network::WalkEdge>>()+64)?;
        let mut unique=Vec::new();unique.try_reserve_exact(edges.values.len())?;
        unique.extend(roads.walk.edges().iter().filter(|e|edges.values.iter().any(|v|std::sync::Arc::ptr_eq(e,v))).cloned());
        crowd.set_source_constructor_topology(sop_core::crowd::PopulationTopology::prepare(&roads.walk,&unique)?)?;
        arrival.roster_started=true;
    }
    Ok(crowd.construct_source_roster(&roads.walk,&ConstructorGround(world),wardrobe,&mut||arrival.random().draw(),&mut |_|true,picture)?)
}
pub(crate) fn pull(field:&FootfallMap,e:&sop_core::network::WalkEdge)->Result<f64,NetworkError>{
    let p=e.path().at(e.path().length()/2.);
    // This bounded Source map has no generated country owner. Source's beyond
    // callback therefore reads a genuinely absent builtUp entry, exactly0.
    let busy=field.at(p.x,p.y,|_,_|Beyond::CheckedSourceAbsent).map_err(|_|NetworkError::Invalid("actual pedestrian Footfall"))?;
    sop_core::footfall::pull_at(busy)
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
        crowd.make_source_pass(&roads.walk,sampler,want,only_far,at)?;
    }
    Ok(crowd.advance_source_scatter(&roads.walk,world,wardrobe,random,&mut|p|(p[0]-camera.eye[0]).hypot(p[1]+camera.eye[2])>radius,&mut|b|roads.source_region_ready(coverage,world,b),picture)?)
}
