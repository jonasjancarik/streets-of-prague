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
#[allow(dead_code,reason="The unchanged pure Native recovery adapter retains its Native foreground wrappers")]
#[path="../../sop-native/src/recovery.rs"]
mod recovery;
pub(crate) use assets::Assets;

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
    pub arrest:Box<crate::native_police::arrest::Scene<crate::source::footfall::ArrivalDensity>>,
    pub view:crate::native_police_view::View,
    pub signals:crate::native_signal_placement::State,
    pub recovery:recovery::Recovery,
    pub shake:f64,
    assets:Arc<Assets>,
    scope:Option<crate::traffic::Scope>,
    _wrappers:TemporaryCpu,
}
impl Police{
    #[allow(clippy::too_many_arguments,reason="Actual model/Ground/density/namespace/renderer receipts precede sole-Wanted admission")]
    fn new(cache:&Cache<PreparedTile>,index:&Arc<MapIndex>,nav:&crate::navigation::Navigation,traffic:&crate::native_traffic::NativeTraffic,motion:&crate::native_motion::NativeMotion,assets:&Arc<Assets>,renderer:&sop_render::Renderer,density:&crate::source::footfall::Prepared,scene:&sop_physics::Scene,epoch:u64,air_seed:u32,wanted:&mut Option<Wanted>)->Result<Box<Self>>{
        ensure!(assets.owns(index),"Police assets same actual map");
        // State and View own their real Graph permits. These distinct wrapper
        // and arrest boxes remain paid by the same Cache while a City lives.
        let bytes=size_of::<Self>()+size_of::<crate::native_police::arrest::Scene<crate::source::footfall::ArrivalDensity>>();
        let wrappers=cache.reserve_temporary_cpu(bytes).context("Police actual city/arrest wrapper ownership")?;
        let view=crate::native_police_view::View::new_source(nav.drive.budget(),traffic.police_ids().capacity())?;
        let arrest=Box::new(crate::native_police::arrest::Scene::new(index.clone(),density.arrival(index,&nav.walk)?,nav)?);
        let mut signals=crate::native_signal_placement::State::new(traffic.police_signal_source().context("same Police/Traffic signal source")?.clone(),index,&nav.drive)?;
        signals.sync_graph(&nav.drive,nav.revision())?;
        let ready=crate::native_police_view::SourceReady{renderer,view:&view,ids:traffic.police_ids(),bodies:0,scene:crate::native_police_view::SourceScene::Cold(scene),epoch,sequence:None,map:index};
        let owner=Box::new(crate::native_police::State::new_source(nav,traffic,motion,assets.models.clone(),wanted,air_seed,&ready)?);
        // No fallible work follows the successful linear Wanted transfer.
        Ok(Box::new(Self{owner,arrest,view,signals,recovery:Default::default(),shake:0.,assets:assets.clone(),scope:None,_wrappers:wrappers}))
    }
}
