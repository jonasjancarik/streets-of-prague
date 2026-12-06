//! Host assembly around the existing shared Police policy, bodies and arrest.
//! One Wanted moves from the cold owner only after genuine paid readiness.
use anyhow::{Context,Result,ensure};
use sop_core::{network::GraphBudget,police::Wanted};
use sop_world::{MapIndex,streaming::{Cache,TemporaryCpu},tile_job::PreparedTile};
use std::{mem::size_of,ops::{Deref,DerefMut},sync::Arc};
mod assets;
mod environment;
pub(crate) use environment::Environment;
mod runtime;
mod inspector;
pub(crate) mod take;
#[allow(dead_code,reason="The unchanged pure Native recovery adapter retains its Native foreground wrappers")]
#[path="../../sop-native/src/recovery.rs"]
mod recovery;
pub(crate) use assets::Assets;
pub(crate) const INITIAL_POSE_ROOM:usize=sop_render::city_avatars::MAX_INSTANCES;
pub(crate) fn pose_room(obligations:usize,primary:usize)->Result<usize>{
    ensure!(primary==sop_render::police_cars::MAX_INSTANCES&&obligations<=primary,"actual Police picture obligations/issuer bound");
    // update_inner can add one patrol and one dispatched chaser, followed by
    // one actual roadblock layout. Crew leaving a car reuses its existing ID.
    let births=2+sop_core::police::roadblock::Layout::CAPACITY;
    Ok(obligations.saturating_add(births).min(primary).max(INITIAL_POSE_ROOM).next_power_of_two().min(primary))
}
#[cfg(test)]
mod pose_room_tests{
    #[test]
    fn complete_police_prefix_room_covers_births_without_shrinking_live_policy(){
        for (obligations,expected) in [(0,8),(2,8),(3,16),(10,16),(11,32),(1018,1024),(1024,1024)]{
            let room=super::pose_room(obligations,1024).unwrap();
            assert_eq!(room,expected);
            assert!(room>=obligations.saturating_add(2+sop_core::police::roadblock::Layout::CAPACITY).min(1024));
        }
        assert!(super::pose_room(0,8).is_err());
        assert!(super::pose_room(1025,1024).is_err());
        for (count,room) in [(0,8),(2,8),(3,16),(1018,1024),(1024,1024)]{assert_eq!(super::body_room(count,1024).unwrap(),room);}
        assert!(super::body_room(1025,1024).is_err());
    }
}
pub(crate) fn body_room(count:usize,primary:usize)->Result<usize>{
    ensure!(primary==sop_render::police_cars::MAX_INSTANCES&&count<=primary,"actual Police complete body picture bound");
    Ok(count.saturating_add(2+sop_core::police::roadblock::Layout::CAPACITY).min(primary).max(INITIAL_POSE_ROOM).next_power_of_two().min(primary))
}
pub(super) struct Pictures<'a,'s>{pub scope:crate::native_police_view::SourceReady<'a,'s>,pub room:usize}
impl crate::native_police::Pictures for Pictures<'_,'_>{
    fn source_room(&self,assets:&crate::native_police_assets::Assets,ids:&sop_core::city_identity::CityIds)->Result<(),sop_core::network::NetworkError>{self.scope.source_room_for(assets,ids,self.room)}
    fn preflight(&self,assets:&crate::native_police_assets::Assets,additional:usize)->Result<(),sop_core::network::NetworkError>{
        if additional>self.room||self.scope.bodies>=sop_render::police_cars::MAX_INSTANCES{return Err(sop_core::network::NetworkError::Limit("actual Police complete picture obligations"));}
        self.scope.source_room_for(assets,self.scope.ids,self.room)
    }
    fn air(&self,assets:&crate::native_police_assets::Assets,capacity:usize)->bool{self.scope.renderer.police_air_ready(&assets.air,capacity)}
}

#[allow(clippy::large_enum_variant,reason="Retain the existing inline cold Wanted until its one synchronous transfer; City pays this exact enum")]
pub(crate) enum Law{
    Cold(Option<Wanted>),
    Police(Box<Police>),
}
impl Law{
    pub fn cold(budget:&GraphBudget,heat:f64)->Result<Self>{Ok(Self::Cold(Some(Wanted::new(budget,heat)?)))}
    pub fn police(&self)->Option<&Police>{match self{Self::Police(p)=>Some(p),_=>None}}
    pub fn police_mut(&mut self)->Option<&mut Police>{match self{Self::Police(p)=>Some(p),_=>None}}
    #[allow(clippy::too_many_arguments,reason="All existing same-city owners are borrowed before moving the sole Wanted")]
    pub fn admit(&mut self,cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,nav:&crate::navigation::Navigation,traffic:&crate::native_traffic::NativeTraffic,motion:&crate::native_motion::NativeMotion,assets:&Arc<Assets>,renderer:&sop_render::Renderer,density:&crate::source::footfall::Prepared,scene:&sop_physics::Scene,epoch:u64,air_seed:u32)->Result<()>{
        if self.police().is_some(){return Ok(());}
        let Self::Cold(wanted)=self else{unreachable!()};
        let next=Police::new(cache,index,nav,traffic,motion,assets,renderer,density,scene,epoch,air_seed,wanted)?;
        *self=Self::Police(next);Ok(())
    }
}
impl Deref for Law{type Target=Wanted;fn deref(&self)->&Wanted{match self{Self::Cold(w)=>w.as_ref().expect("cold Wanted is borrowed only during synchronous publication"),Self::Police(p)=>&p.owner.wanted}}}
impl DerefMut for Law{fn deref_mut(&mut self)->&mut Wanted{match self{Self::Cold(w)=>w.as_mut().expect("cold Wanted is borrowed only during synchronous publication"),Self::Police(p)=>&mut p.owner.wanted}}}

pub(crate) struct Police{
    pub owner:Box<crate::native_police::State>,
    pub metadata:Option<crate::native_police_metadata::Local>,
    pub inspector:Option<Box<crate::native_police::inspector::Inspector>>,
    pub inspector_view:Option<Box<crate::native_inspector_view::View>>,
    pub arrest:Box<crate::native_police::arrest::Scene<crate::source::footfall::ArrivalDensity>>,
    pub view:crate::native_police_view::View,
    pub signals:crate::native_signal_placement::State,
    pub recovery:recovery::Recovery,
    pub shake:f64,
    assets:Arc<Assets>,
    scope:Option<crate::traffic::Scope>,
    pub pending_take:Option<take::Pending>,
    pub take_support:Option<[[f64;2];2]>,
    pub fade:sop_app::police_presentation::Fade,
    rows:[String;4],
    _wrappers:TemporaryCpu,
}
impl Police{
    #[allow(clippy::too_many_arguments,reason="Actual model/Ground/density/namespace/renderer receipts precede sole-Wanted admission")]
    fn new(cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,nav:&crate::navigation::Navigation,traffic:&crate::native_traffic::NativeTraffic,motion:&crate::native_motion::NativeMotion,assets:&Arc<Assets>,renderer:&sop_render::Renderer,density:&crate::source::footfall::Prepared,scene:&sop_physics::Scene,epoch:u64,air_seed:u32,wanted:&mut Option<Wanted>)->Result<Box<Self>>{
        ensure!(assets.owns(index),"Police assets same actual map");
        // State and View own their real Graph permits. These distinct wrapper
        // and arrest boxes remain paid by the same Cache while a City lives.
        let bytes=size_of::<Self>()+size_of::<crate::native_police::arrest::Scene<crate::source::footfall::ArrivalDensity>>()+4*128;
        let wrappers=cache.reserve_temporary_cpu(bytes).context("Police actual city/arrest wrapper ownership")?;
        let primary=traffic.police_ids().capacity();
        let count=traffic.agents().iter().filter(|a|a.vehicle().police_body_key().is_some()).count()+motion.loose().iter().filter(|l|l.vehicle().police_body_key().is_some()).count();
        let view=crate::native_police_view::View::new_source_room(nav.drive.budget(),primary,body_room(count,primary)?,pose_room(0,primary)?)
            .context("Police actual initial CPU picture room")?;
        let arrest=Box::new(crate::native_police::arrest::Scene::new(index.clone(),density.arrival(index,&nav.walk)?,nav).context("Police actual same-map arrival owner")?);
        let mut signals=crate::native_signal_placement::State::new(traffic.police_signal_source().context("same Police/Traffic signal source")?.clone(),index,&nav.drive).context("Police actual signal placement owner")?;
        signals.sync_graph(&nav.drive,nav.revision())?;
        let metadata=if index.area=="praha"{Some(crate::native_police_metadata::Local::new_source_obligations(index.clone(),nav,primary,count).context("Police actual full Source local topology room")?)}else{None};
        let ready=Pictures{scope:crate::native_police_view::SourceReady{renderer,view:&view,ids:traffic.police_ids(),bodies:count,scene:crate::native_police_view::SourceScene::Cold(scene),epoch,sequence:None,map:index},room:pose_room(0,traffic.police_ids().capacity())?};
        let owner=Box::new(crate::native_police::State::new_source(nav,traffic,motion,assets.models.clone(),wanted,air_seed,&ready).context("Police actual Source owner/search storage")?);
        // No fallible work follows the successful linear Wanted transfer.
        Ok(Box::new(Self{owner,metadata,inspector:None,inspector_view:None,arrest,view,signals,recovery:Default::default(),shake:0.,assets:assets.clone(),scope:None,pending_take:None,take_support:None,fade:Default::default(),rows:std::array::from_fn(|_|String::with_capacity(128)),_wrappers:wrappers}))
    }
}

impl Police{
    pub fn rows(&mut self,language:sop_app::persistence::preferences::Lang)->&[String]{
        use std::fmt::Write;let cs=language==sop_app::persistence::preferences::Lang::Cs;
        for row in &mut self.rows{row.clear();}
        if self.recovery.state.wasted_t>0.{self.rows[0].push_str(if cs{"ZTRACEN"}else{"WASTED"});}
        else if self.arrest.active(){self.rows[0].push_str(if cs{"DOPADEN"}else{"BUSTED"});self.rows[1].push_str(if cs{"Policie vas odvadi na stanici."}else{"The police are taking you to the station."});}
        else if self.owner.wanted.stars()>0{let _=write!(self.rows[0],"{} {}",if cs{"HLEDAN"}else{"WANTED"},"*****".get(..usize::from(self.owner.wanted.stars())).expect("actual Source five stars"));self.rows[1].push_str(match(cs,self.owner.wanted.seen()){(true,true)=>"Policie vas vidi.",(true,false)=>"Policie vas hleda.",(false,true)=>"The police can see you.",(false,false)=>"The police are searching for you."});}
        else{return &[];}
        &self.rows
    }
}
