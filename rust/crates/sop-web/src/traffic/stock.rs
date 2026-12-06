//! Actual Source standAtStart using shared Native selection, issuer and bodies.
use super::*;
use anyhow::Context;
use sop_app::road_startup::{Selection,Placement};
use sop_core::{driving::Car,network::{GraphBudget,GraphMemory},play::Game,traffic::{CityVehicle,StartupBike}};
const OWNER_BYTES:usize=16*1024;
struct Pending{hatch:Option<(Car,&'static str)>,factory:Option<StartupBike>,bike:Option<CityVehicle>,before:u64,hatch_end:u64,original:bool}
struct PoliceRestore{source:std::sync::Arc<sop_app::persistence::SaveData>,pending:Option<sop_app::persistence::constructor::Pending>,body:Option<sop_app::persistence::four_wheel::Restored>,target:[f64;2],heading:f64}
pub(crate) struct State{
    target:Option<[f64;2]>,saved:bool,selection:Option<Selection>,placement:Option<Placement>,pending:Option<Pending>,
    pub support:Option<[[f64;2];2]>,pub ready:bool,picture_reset:Option<[f64;2]>,
    draws:Option<[u64;3]>,id:Option<sop_core::city_identity::CityActorId>,paint:Option<&'static str>,
    restore:Option<PoliceRestore>,choice:Option<sop_app::persistence::constructor::Choice>,
    _memory:GraphMemory,
}
const _:()=assert!(std::mem::size_of::<State>()+8192<=OWNER_BYTES);
impl State{
    pub fn new(graph:&GraphBudget)->Result<Self>{
        // Inline actual pending constructor/lease plus bounded Car/profile heap.
        ensure!(std::mem::size_of::<Self>()+8192<=OWNER_BYTES,"Source stock typed owner/constructor invoice");
        let memory=graph.reserve_memory(OWNER_BYTES)?;
        Ok(Self{target:None,saved:false,selection:None,placement:None,pending:None,support:None,ready:false,picture_reset:None,draws:None,id:None,paint:None,restore:None,choice:None,_memory:memory})
    }
    pub fn metadata_target(&self,fallback:[f64;2])->[f64;2]{self.target.unwrap_or(fallback)}
    pub fn has_new_picture(&self)->bool{self.picture_reset.is_some()}
    pub fn id(&self)->Option<sop_core::city_identity::CityActorId>{self.id}
    pub fn saved(&mut self){self.saved=true;}
    pub fn saved_police(&mut self,source:std::sync::Arc<sop_app::persistence::SaveData>,plan:&sop_app::persistence::live::RestorePlan)->Result<()>{
        let pending=sop_app::persistence::constructor::Pending::read(&source,plan)?.context("genuine saved Police constructor")?;ensure!(pending.class==sop_core::vehicle::FourWheelClass::Police&&!self.ready&&self.pending.is_none(),"cold actual Police choice");
        self.saved=true;self.target=Some(plan.target);self.restore=Some(PoliceRestore{source,pending:Some(pending),body:None,target:plan.target,heading:plan.car_heading});Ok(())
    }
    pub fn take_choice(&mut self)->Option<sop_app::persistence::constructor::Choice>{self.choice.take()}
    pub fn take_picture_reset(&mut self)->Option<[f64;2]>{self.picture_reset.take()}
    #[allow(clippy::too_many_arguments,reason="One actual cold Source recipe, same owner/issuer/Scene and private session cursor")]
    pub fn prepare(&mut self,roads:&mut roads::Roads,coverage:&sop_world::streaming::Coverage,game:&mut Game,owner:&mut crate::van::Owner,world:&impl Ground,ids:&CityIds,random:&mut SessionRandom,scene:Option<&sop_physics::Scene>,assets:&crate::van::Assets,mvp:&sop_app::mvp::Mvp)->Result<bool>{
        if self.ready{return Ok(true);}
        if let Some(scene)=scene{ensure!(scene.cold_road_bodies_absent(owner.epoch).map_err(|e|anyhow::anyhow!("Source stock actual body absence: {e:?}"))?,"Source stock cannot replace an adopted road body");}
        let owned=self.restore.as_ref().map(|p|p.target).or_else(||owner.player.city_id().map(|_|[game.car.x,game.car.y]));
        let target=*self.target.get_or_insert(owned.unwrap_or([game.walker.x,game.walker.y]));
        if self.selection.is_none(){
            let edges=roads.candidates_radius(coverage,target,380.)?;
            let _list=roads.drive.budget().reserve_memory(edges.values.len()*std::mem::size_of::<&std::sync::Arc<sop_core::network::DriveEdge>>()+64)?;
            let mut unique=Vec::new();unique.try_reserve_exact(edges.values.len())?;
            unique.extend(roads.drive.edges().iter().filter(|e|edges.values.iter().any(|v|std::sync::Arc::ptr_eq(e,v))));
            self.selection=Some(sop_app::road_startup::select(&roads.drive,&unique,0,target)?);
        }
        let selected=self.selection.as_ref().expect("chosen Source startup street");
        if self.pending.is_none(){
            let p=sop_app::road_startup::resolve(selected,world,owned)?;
            self.support=p.needed.map(|p|[[p[0]-8.,p[1]-8.],[p[0]+8.,p[1]+8.]]);
            if !p.ready{self.placement=Some(p);return Ok(false);}
            let b=p.bike.context("actual startup Bike pose")?;
            let car=Car::from_two_wheel(sop_core::two_wheel::Kind::Bike,b[0],b[1],b[2]).context("actual startup Bike profile")?;
            let mut support=sop_core::support::Support::default();support.place(world,b[0],b[1],0);
            if p.bike_omitted.is_none(){owner.motion.stock_room().map_err(|e|anyhow::anyhow!("Source startup Motion credit: {e:?}"))?;}
            let factory=StartupBike::prepare(roads.drive.budget(),ids,car,support,p.bike_omitted.is_none())?;
            self.pending=Some(Pending{hatch:None,factory:Some(factory),bike:None,before:random.draws(),hatch_end:0,original:false});self.placement=Some(p);
        }
        let p=self.pending.as_mut().expect("same reserved Source constructor");
        if !p.original{
            if p.hatch.is_none(){
                let (profile,paint)=sop_core::traffic::source_constructor_profile(sop_core::vehicle::FourWheelClass::Hatch,&mut||random.draw())?;
                let q=selected.pose;let car=Car::from_profile(profile,q[0],q[1],q[2]).context("actual Source startup Hatch")?;
                p.hatch=Some((car,paint));p.hatch_end=random.draws();
            }
            let (car,paint)=p.hatch.take().expect("retained actual Hatch choice");
            match owner.player.replace_cold_source_original(game,car,paint,owned,world){
                Ok(())=>{},Err(rejected)=>{p.hatch=Some((rejected.car,paint));anyhow::bail!("Source cold Original refusal: {:?}",rejected.error);}
            }
            self.paint=Some(paint);p.original=true;
            if !self.saved&&owned.is_none(){let f=self.placement.as_ref().and_then(|p|p.foot).context("Source startup foot")?;[game.walker.x,game.walker.y]=f;game.walker.h=selected.pose[2];game.walker_support=Default::default();game.walker_support.track(world,f[0],f[1]);}
            self.picture_reset=Some([selected.pose[0],selected.pose[1]]);
        }
        if let Some(q)=self.restore.as_mut(){
            // No paint draw until actual target/door ground and the inert
            // destination are ready. A retry retains this same constructor.
            let region=[[q.target[0]-8.,q.target[1]-8.],[q.target[0]+8.,q.target[1]+8.]];
            if !world.ready_region(region){self.support=Some(region);return Ok(false);}
            if let Some(pending)=q.pending.take(){let (body,choice)=pending.resolve(&q.source,q.target,q.heading,random,roads.drive.budget())?;q.body=Some(body);self.choice=Some(choice);}
            if let Some(body)=q.body.take(){owner.adopt_cold_police(game,body,world,assets,mvp)?;}
            self.restore=None;
        }
        ensure!(p.factory.is_some()||self.draws.is_some(),"Source starter constructor not committed; explicit cancellation required");
        if let Some(factory)=p.factory.take(){p.bike=factory.construct(ids,&mut||random.draw())?;self.draws=Some([p.before,p.hatch_end,random.draws()]);}
        if let Some(bike)=p.bike.take(){
            self.id=Some(bike.id());
            if let Err(rejected)=owner.motion.insert_startup_bike(bike,world){p.bike=Some(rejected.vehicle);anyhow::bail!("Source starter Bike publication: {:?}",rejected.error);}
        }
        self.support=None;self.pending=None;self.ready=true;Ok(true)
    }
    pub fn status(&self)->serde_json::Value{serde_json::json!({"ready":self.ready,"saved":self.saved,"target":self.target,"constructor_draws":self.draws,"hatch_paint":self.paint,"foot":self.placement.as_ref().and_then(|p|p.foot),"starter_id":self.id,"support":self.support,"invoice":OWNER_BYTES,"typed_bytes":std::mem::size_of::<Self>(),"selected":self.selection.as_ref().map(|s|serde_json::json!({"edge":s.edge.raw().id,"station":s.station,"pose":s.pose,"samples":s.samples})),"omitted":self.placement.as_ref().map(|p|p.omitted),"starter_omitted":self.placement.as_ref().map(|p|p.bike_omitted)})}
}
