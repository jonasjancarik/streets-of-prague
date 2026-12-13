//! Actual player consequences at the same shared Police phase, before Traffic.
//! The Traffic profile owns no mission/transit/rental: active dependencies are
//! rejected explicitly rather than manufacturing a second boarding path.
use super::*;
use crate::{native_motion::{HostBodies,Key,NativeMotion},native_player_vehicle::{self as player,Retired,ScriptLeave},native_police::{self,Effect}};
use sop_app::progress::Progress;
use sop_core::{network::NetworkError,play::{Game,Ground},random::SessionRandom};
use std::cell::RefCell;

struct Transitions<'a,'s>{
    recovery:&'a mut recovery::Recovery,
    shake:&'a mut f64,
    scene:&'a RefCell<&'s mut sop_physics::Scene>,
    epoch:u64,
    contacts:&'a mut crate::native_person_contacts::NativePersonContacts,
    inspector:Option<&'a mut crate::native_police::inspector::Inspector>,
}
impl native_police::arrest::Transitions for Transitions<'_,'_>{
    fn busted(&mut self,wallet:&mut sop_core::money::Wallet){if let Some(i)=self.inspector.as_deref_mut(){i.busted(wallet);}}
    fn frozen(&self)->f64{self.recovery.state.frozen}
    fn set_frozen(&mut self,value:f64){self.recovery.state.frozen=value;}
    fn left(&mut self,receipt:ScriptLeave,game:&mut Game,motion:&mut NativeMotion,progress:&mut Progress,random:&mut dyn FnMut()->f64,police:&mut native_police::State)->Result<(),NetworkError>{
        if let Key::City(id)=receipt.key&&motion.vehicle(id).is_some_and(|v|v.car.share.is_some()){
            return Err(NetworkError::Invalid("browser Police rental leave dependency"));
        }
        if let Some(outcome)=receipt.outcome{
            if outcome.hurt_points>0.{crate::recovery::hurt_foot(self.recovery,game,progress,outcome.hurt_points,Some(police),self.inspector.as_deref_mut(),random).map_err(|_|NetworkError::Invalid("Police actual ordinary leave injury"))?;}
            *self.shake=self.shake.max(outcome.shake);outcome.after_hurt(game);
        }Ok(())
    }
    fn retired(&mut self,proof:&mut Option<Retired>,_police:&mut native_police::State)->Result<(),NetworkError>{
        let id=match proof.as_ref().ok_or(NetworkError::Invalid("Police actual retirement absent"))?{
            Retired::Original(p)=>{if p.epoch()!=self.epoch{return Err(NetworkError::Invalid("Police Original retirement epoch"));}None},
            Retired::City(p)=>{if p.epoch()!=self.epoch||p.vehicle().car.share.is_some(){return Err(NetworkError::Invalid("Police same City retirement/rental dependency"));}Some(p.vehicle().id())},
            Retired::None=>{drop(proof.take());return Ok(())},
        };
        self.scene.try_borrow_mut().map_err(|_|NetworkError::Invalid("Police retirement Scene borrow"))?.retire_r2_car(self.epoch,id).map_err(|_|NetworkError::Invalid("Police actual finite retirement"))?;
        self.contacts.reset();drop(proof.take());Ok(())
    }
}
impl Police{
    #[allow(clippy::too_many_arguments,reason="Same Source crime, real providers, navigation and accepted visibility frame")]
    pub(crate) fn crime(&mut self,kind:sop_core::police::Crime,at:[f64;2],cop:Option<sop_core::city_identity::CityActorId>,traffic:&mut crate::native_traffic::NativeTraffic,motion:&mut NativeMotion,crowd:&crate::native_crowd::NativeCrowd,nav:&crate::navigation::Navigation,coverage:&sop_world::streaming::Coverage,world:&impl Ground,random:&mut SessionRandom)->Result<()>{
        let scope=self.scope.context("Police crime awaits actual accepted Source visibility frame")?;
        let index=self.assets.index()?;
        // Clone only the existing issuer handle so mutable Traffic can deliver
        // Source enlist/getOut effects; no new pool, ID or actor is created.
        let ids=traffic.police_ids().clone();
        let environment=environment::Environment{world,index:&index,coverage,ids:&ids,scene:None,scope:None,signals:&self.signals,tracks:&self.assets.tracks,camera:scope.camera,radius:scope.radius,clock:scope.clock};
        self.owner.crime(kind,at,cop,&environment,traffic,motion,crowd,nav,coverage,scope.dim,&mut||random.draw())?;Ok(())
    }
    #[allow(clippy::too_many_arguments,reason="One borrowed post-solve Source phase, genuine existing owners and synchronous effects")]
    pub(crate) fn update(&mut self,scene:&mut sop_physics::Scene,owner:&mut crate::van::Owner,game:&mut Game,traffic:&mut crate::native_traffic::NativeTraffic,crowd:&mut crate::native_crowd::NativeCrowd,contacts:&mut crate::native_person_contacts::NativePersonContacts,bridge:&crate::native_motion_bridge::NativeMotionBridge,nav:&crate::navigation::Navigation,coverage:&sop_world::streaming::Coverage,index:&Arc<MapIndex>,ids:&sop_core::city_identity::CityIds,tracks:&sop_world::police_tracks::PreparedTracks,model:&sop_world::models::Model,figures:&sop_world::models::figure_parts::PreparedFigureParts,renderer:&sop_render::Renderer,world:&impl Ground,scope:crate::traffic::Scope,road:sop_core::vehicle::RoadConditions,progress:&mut Progress,random:&mut SessionRandom,audio:&mut crate::audio::Audio,recovery:&mut crate::recovery::Recovery,mut bus:Option<&mut crate::scheduled_bus::State>)->Result<bool>{
        use native_police::arrest::Transitions as _;
        let stamp=owner.motion.source_frame_stamp().context("same Police Source motion prefix")?;
        self.scope=Some(scope);
        let physical=scene.r2_contacts_stamp().map_err(|e|anyhow::anyhow!("same Police sealed Scene: {e:?}"))?;
        ensure!(physical==(scope.epoch,stamp),"Police actual Source/sole solve sequence agreement");
        let mut target=if let Some(target)=self.owner.air_frame_target(){target}else{crate::traffic::City::police_target(owner,game,world)?};target.riding|=bus.as_ref().is_some_and(|b|b.active());
        let protected=crowd.primary_actor_protection(ids,traffic.mounted_riders()+owner.motion.mounted_riders())?;
        let count=crate::native_police_view::View::body_count(&self.owner,traffic,&owner.motion)
            +usize::from(owner.player.city_id().is_some()&&sop_core::traffic::CityVehicle::supported_police_body(&game.car));
        let scene=RefCell::new(scene);
        let environment=environment::Environment{world,index,coverage,ids,scene:Some(&scene),scope:Some((u32::try_from(scope.epoch)?,stamp)),signals:&self.signals,tracks,camera:scope.camera,radius:scope.radius,clock:scope.clock};
        let room=super::pose_room(self.owner.actor_obligations(),ids.capacity())?;
        // A genuine resource hold precedes this Source prefix's constructors,
        // timers and RNG. The existing Source worker grows the same banks.
        if !self.view.source_has_room(super::body_room(count,ids.capacity())?,room)
            ||self.assets.models.roles().iter().any(|role|!renderer.source_police_people_has_room(&role.source,room)){return Ok(false);}
        let pictures=super::Pictures{scope:crate::native_police_view::SourceReady{renderer,view:&self.view,ids,bodies:count,scene:crate::native_police_view::SourceScene::Sealed(&scene),epoch:scope.epoch,sequence:Some(stamp),map:index},room};
        let mut transitions=Transitions{recovery,shake:&mut self.shake,scene:&scene,epoch:scope.epoch,contacts,inspector:self.inspector.as_deref_mut()};
        let mut host=owner.player.bodies(game);
        self.owner.update(native_police::Frame{
            epoch:u32::try_from(scope.epoch)?,guns:scope.guns,
            mass:&mut|effect,car|scene.try_borrow_mut().map_err(|_|NetworkError::Invalid("Police actual mass Scene borrow"))?.sync_police_roadblock_mass(effect,car).map_err(|_|NetworkError::Invalid("Police same-body mass transition")),
            retirement:None,environment:&environment,bodies:&mut host,navigation:nav,coverage,crowd,target,dt:1./60.,stamp,dim:scope.dim,conditions:road,protected_ids:protected,
        },traffic,&mut owner.motion,&pictures,&mut||random.draw(),&mut|police,host,crowd,traffic,motion,effect,random|{
            let permit=|motion:&NativeMotion,key:Key|->Result<Option<player::ScriptReturn>,NetworkError>{
                if let Key::City(id)=key{Ok(Some(player::ScriptReturn::new(bridge.pre_snapshot_return(motion,scope.epoch,stamp,id).map_err(|_|NetworkError::Invalid("Police actual pre-snapshot return"))?,scope.epoch,stamp)))}else{Ok(None)}
            };
            match effect{
                Effect::Busted{person,tackled}=>{
                    if transitions.frozen()>0.{return Ok(());}
                    let result=self.arrest.begin(police,host,traffic,motion,&environment,progress,scope.epoch,permit(motion,host.controlled_key())?,person,tackled,&mut transitions,&mut||random());
                    if result.is_ok()&&self.arrest.active()&&let Some(bus)=bus.as_deref_mut(){bus.owner.interrupted(traffic)?;bus.pid.leave();bus.permit=None;bus.ride_at=None;}
                    result
                },
                Effect::Shot{person,shot}|Effect::CarShot{car:person,shot}=>{
                    let actual=match effect{Effect::Shot{..}=>police.officers_mut().iter().any(|o|o.id()==person),Effect::CarShot{..}=>police.full_source()&&police.vehicle(person).is_some_and(|v|v.police_body_key().is_some()),_=>false};
                    if !actual{return Err(NetworkError::Invalid("Police actual shot full-ID source"));}
                    let points=if host.game().driving&&host.game().car.two_wheel().is_none(){3.}else{10.};
                    let fatal=shot.hit&&progress.health.value>0.&&progress.health.value<=points&&transitions.recovery.state.wasted_t<=0.;
                    let run=transitions.inspector.as_ref().is_some_and(|i|i.core.phase==sop_core::inspector::Phase::Decide);
                    let mut landing=None;
                    police.shot_readiness(None);
                    if fatal&&host.game().driving&&let Some(point)=player::exit_readiness(host.game(),world).map_err(|_|NetworkError::Invalid("Police fatal ordinary exit support"))?{
                        police.shot_readiness(Some(point));return Err(NetworkError::Invalid("police shot recovery source pending"));
                    }
                    if fatal&&let Some(bus)=bus.as_deref_mut().filter(|b|b.active()){
                        let Some(prepared)=bus.prepare_landing(traffic,motion,world,run).map_err(|_|NetworkError::Invalid("Police actual fatal Bus landing"))?else{
                            police.shot_readiness(bus.landing_wait);return Err(NetworkError::Invalid("police shot recovery source pending"));
                        };
                        if run{
                            use crate::native_police::Environment as _;
                            match environment.foot_scope(prepared.point(),prepared.point()){
                                Err(NetworkError::Invalid("police foot collision coverage unavailable"))=>{bus.landing_wait=Some(prepared.point());police.shot_readiness(bus.landing_wait);return Err(NetworkError::Invalid("police shot recovery source pending"));},
                                result=>result?,
                            }
                        }
                        landing=Some(prepared);
                    }
                    let mut returned=if fatal{permit(motion,host.controlled_key())?}else{None};
                    audio.police_shot(shot.from,host.game(),scope.camera);
                    police.tracers.fire(shot)?;crowd.police_shot(shot,random)?;crowd.fire_scare([shot.from[0],shot.from[1]],35.,random)?;
                    if shot.hit{
                        if host.game().driving{let key=host.controlled_key();host.car_mut(key).ok_or(NetworkError::Invalid("Police actual shot controlled body"))?.damage+=6.;}
                        use sop_app::recovery::{Action,Capabilities,Context};
                        let context=Context{mission:false,funicular:false,ferry:false,bus:bus.as_ref().is_some_and(|b|b.active()),boat:false,helicopter:None,car:host.game().driving,inspector:transitions.inspector.as_ref().is_some_and(|i|i.core.phase!=sop_core::inspector::Phase::Off),police:true,arrest:false};
                        let caps=Capabilities{car_exit:true,bus:bus.is_some(),police:true,inspector:true,..Default::default()};
                        transitions.recovery.hurt_live(&mut progress.health,points,context,caps,random,&mut|action,_,random|{
                            match action{
                                Action::LeaveBus=>{
                                    let bus=bus.as_deref_mut().ok_or(NetworkError::Invalid("Police lost actual Bus passenger owner"))?;
                                    bus.publish_landing(landing.take().ok_or(NetworkError::Invalid("Police actual Bus landing token"))?,traffic,host.game_mut(),world).map_err(|_|NetworkError::Invalid("Police actual Bus fatal leave"))?;
                                    if run&&let Some(inspector)=transitions.inspector.as_deref_mut(){inspector.update_with_context(scope.epoch,0.,&*host,police,traffic,crowd,nav,coverage,&environment,scope.dim,scope.wardrobe,model,figures,random,&mut progress.wallet,false,crate::native_police::inspector::PlayerContext{riding:false,suppress_foot:false,in_vehicle:false,air:None},true)?;}
                                    if let Some(inspector)=transitions.inspector.as_deref_mut(){inspector.cancel_trip();}
                                },
                                Action::ExitCar=>{
                                    host.arrest_cancel(motion,returned.as_mut()).map_err(|_|NetworkError::Invalid("Police fatal boarding cancel"))?;
                                    if host.game().driving{
                                        let receipt=host.arrest_leave(motion,world,None,returned.as_mut()).map_err(|_|NetworkError::Invalid("Police fatal shared ordinary leave"))?;
                                        if let Key::City(id)=receipt.key&&motion.vehicle(id).is_some_and(|v|v.car.share.is_some()){return Err(NetworkError::Invalid("Police fatal rental dependency"));}
                                        if let Some(outcome)=receipt.outcome{*transitions.shake=transitions.shake.max(outcome.shake);outcome.after_hurt(host.game_mut());}
                                    }
                                },
                                action=>crate::recovery::foot_action(action,host.game_mut(),Some(police),transitions.inspector.as_deref_mut())?,
                            }Ok(())
                        })?;
                        *transitions.shake=transitions.shake.max(0.3);
                    }Ok(())
                },
            }
        })?;
        owner.id=owner.player.city_id();
        Ok(self.owner.hold().is_none())
    }
    /// Once before the next sole solve. The host retains this completion across
    /// ordinary support holds; Clock itself remains in Session's accepted tail.
    #[allow(clippy::too_many_arguments,reason="Borrowed shared arrest/arrival, actual player and one source cursor")]
    pub(crate) fn player_prefix(&mut self,scene:&mut sop_physics::Scene,owner:&mut crate::van::Owner,game:&mut Game,traffic:&mut crate::native_traffic::NativeTraffic,crowd:&mut crate::native_crowd::NativeCrowd,contacts:&mut crate::native_person_contacts::NativePersonContacts,nav:&crate::navigation::Navigation,coverage:&sop_world::streaming::Coverage,index:&Arc<MapIndex>,ids:&sop_core::city_identity::CityIds,tracks:&sop_world::police_tracks::PreparedTracks,world:&impl Ground,scope:crate::traffic::Scope,progress:&mut Progress,random:&mut SessionRandom,started:&mut bool,frozen:&mut bool,recovery:&mut crate::recovery::Recovery)->Result<bool>{
        let scene=RefCell::new(scene);
        let environment=environment::Environment{world,index,coverage,ids,scene:None,scope:None,signals:&self.signals,tracks,camera:scope.camera,radius:scope.radius,clock:scope.clock};
        if !*started{
            // Same Source frozen decrement, with the real clock committed only
            // once by the existing Session tail after this entire step accepts.
            let mut clock=progress.clock;
            *frozen=recovery.state.before_arrest(&mut clock,1./60.);
            let mut transitions=Transitions{recovery,shake:&mut self.shake,scene:&scene,epoch:scope.epoch,contacts,inspector:self.inspector.as_deref_mut()};
            self.arrest.step(&mut self.owner,&mut owner.player.bodies(game),traffic,&mut owner.motion,&environment,progress,scope.epoch,1./60.,&mut transitions,&mut||random.draw())?;
            recovery.after_arrest(game,progress,random,index,Default::default(),1./60.)?;
            if let Some(hospital)=recovery.pending{
                ensure!(self.arrest.arrival.is_none(),"one actual Source on-foot arrival");
                self.arrest.arrival=Some(crate::native_onfoot_arrival::Arrival::new(hospital.local));
            }
            *started=true;
        }
        if self.arrest.arrival.is_some(){
            if !self.arrest.arrive(&mut self.owner,game,nav,coverage,world,crowd,traffic,&mut||random.draw(),
                &mut|traffic,_|Ok(traffic.release_agents_for_arrival()?))?{return Ok(false);}
            recovery.pending=None;
        }
        owner.id=owner.player.city_id();
        Ok(true)
    }
}
