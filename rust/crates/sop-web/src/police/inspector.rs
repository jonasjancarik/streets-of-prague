//! Borrowed browser ports for the existing shared independent Inspector.
use super::*;
use sop_core::{play::{Game,Ground},random::SessionRandom};
use sop_app::progress::Progress;
impl Police{
    #[allow(clippy::too_many_arguments,reason="Actual issuer/graph/epoch, shared role obligations and authenticated renderer/assets preflight")]
    pub(crate) fn reserve_inspector(&mut self,epoch:u64,ids:&sop_core::city_identity::CityIds,nav:&crate::navigation::Navigation,traffic:&crate::native_traffic::NativeTraffic,crowd:&crate::native_crowd::NativeCrowd,motion:&crate::native_motion::NativeMotion,mvp:&sop_app::mvp::Mvp,assets:&crate::traffic::assets::Assets,renderer:&sop_render::Renderer)->Result<Option<crate::native_police::inspector::NoTicketPermit>>{
        if self.inspector.is_none(){self.inspector=Some(Box::new(crate::native_police::inspector::Inspector::new(ids.clone(),nav.walk.budget(),epoch)?));}
        if self.inspector_view.is_none(){self.inspector_view=Some(Box::new(crate::native_inspector_view::View::prepare(assets.detailed.clone(),nav.walk.budget())?));}
        let view=self.inspector_view.as_ref().expect("actual Inspector view");
        ensure!(view.owns(&assets.detailed),"Inspector same canonical avatar bank");
        if !view.ready(renderer){return Ok(None);}
        let protected=traffic.mounted_riders().checked_add(motion.mounted_riders()).and_then(|n|n.checked_add(crowd.future_actor_obligations())).context("Inspector actual protected Source room")?;
        match self.inspector.as_mut().expect("actual Inspector owner").reserve_trip(&mvp.avatar,&assets.cycles.figures,renderer,protected,assets.start_population().simple()){
            Ok(permit)=>Ok(Some(permit)),
            Err(sop_core::network::NetworkError::Limit(_))=>Ok(None),
            Err(error)=>Err(error.into()),
        }
    }
    #[allow(clippy::too_many_arguments,reason="Actual shared Inspector, current body/Scene source, graph/coverage/models/wallet and one Source RNG")]
    pub(crate) fn inspector_step(&mut self,owner:&mut crate::van::Owner,game:&mut Game,traffic:&crate::native_traffic::NativeTraffic,crowd:&crate::native_crowd::NativeCrowd,nav:&crate::navigation::Navigation,coverage:&sop_world::streaming::Coverage,index:&Arc<MapIndex>,ids:&sop_core::city_identity::CityIds,tracks:&sop_world::police_tracks::PreparedTracks,model:&sop_world::models::Model,figures:&sop_world::models::figure_parts::PreparedFigureParts,world:&impl Ground,scope:crate::traffic::Scope,progress:&mut Progress,random:&mut SessionRandom,dt:f64,pay:bool,riding:bool,run_now:bool)->Result<()>{
        let Some(inspector)=self.inspector.as_deref_mut()else{return Ok(())};
        if inspector.core.phase==sop_core::inspector::Phase::Off{inspector.forgive_debt_if_clear(self.owner.wanted.stars());return Ok(());}
        let bodies=owner.player.bodies(game);
        let environment=super::Environment{world,index,coverage,ids,scene:None,scope:None,signals:&self.signals,tracks,camera:scope.camera,radius:scope.radius,clock:scope.clock};
        inspector.update_with_context(scope.epoch,dt,&bodies,&mut self.owner,traffic,crowd,nav,coverage,&environment,scope.dim,scope.wardrobe,model,figures,&mut||random.draw(),&mut progress.wallet,pay,
            crate::native_police::inspector::PlayerContext{riding,suppress_foot:riding,in_vehicle:bodies.game().driving||riding,air:None},run_now)?;
        inspector.forgive_debt_if_clear(self.owner.wanted.stars());Ok(())
    }
}
