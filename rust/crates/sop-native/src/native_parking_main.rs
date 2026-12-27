//! Source tile-car construction precedes population and the startup cars.
//! The candidate and accepted scene keep separate paid owners until publication.
use crate::*;
use native_parking_cohort::Cohort;
use native_parking_job::{ResultKind, Start, Work};
use sop_core::city_identity::CityIds;
use sop_world::{parking_inputs::context::Home, streaming::TemporaryCpu};
use std::sync::{Weak, atomic::AtomicBool};

type Homes = [Option<sop_world::streaming::TileId>; 49];

pub(super) struct PlacementOwner {
    pub(super) source: Arc<native_street_lamps::Placement>,
    _memory: Option<TemporaryCpu>,
}
pub(super) struct PlacementFinished {
    serial: u64,
    map: Weak<sop_world::MapIndex>,
    result: Result<Arc<native_street_lamps::Placement>>,
    memory: TemporaryCpu,
}
pub(super) struct Candidate {
    epoch: u32,
    target: [f64; 2],
    pub ids: CityIds,
    pub registry: native_parking_registry::Registry,
}
#[derive(Default)]
pub(super) struct State {
    pub(super) cold: Option<Box<Cohort>>,
    pub(super) candidate: Option<Box<Candidate>>,
    pub live: Option<Box<native_parking_registry::Registry>>,
    pub(super) placement: Option<PlacementOwner>,
    zones: Option<Arc<native_parking_job::PaidZones>>,
    previous: Option<native_parking_job::Previous>,
    placement_pending: Option<(u64, Weak<sop_world::MapIndex>)>,
    serial: u64,
    pub(super) live_mode:bool,
    needed:Option<[[f64;2];2]>,
    pub wait: Option<&'static str>,
    pub error: Option<String>,
    _memory:Option<sop_core::network::GraphMemory>,
    pub(super) picture_memory:Option<TemporaryCpu>,
    pub(super) picture_request: Option<crate::streaming::ActorGpuRequest>,
    pub(super) picture_pending:Option<crate::native_parking_picture::Pending>,
    pub(super) picture_serial:u64,
    pub(super) picture_error:Option<String>,
    pub(super) picture_failed:Option<(sop_render::RendererOwner,usize)>,
}
impl State {
    /// Scene-owned membership retires; shared map placement and in-flight
    /// capacity resources retain their existing serial/ACK/credit ownership.
    pub(super) fn reset_for_fresh(&mut self,stream:Option<&mut Streaming>)->Option<Box<native_parking_registry::Registry>> {
        self.cancel_candidate(stream);self.error=None;
        self.live.take()
    }
    pub fn initialize_departures(&mut self,epoch:u32,random:&mut sop_core::random::SessionRandom)->Result<()>{if let Some(c)=self.candidate_mut(epoch)?{c.registry.publish_source_membership()?;c.registry.initialize_departures(random)?;}Ok(())}
    #[allow(clippy::too_many_arguments,reason="Reuses the genuine Population phase and live source owners without a second movement path")]
    pub fn on_pavement_life(&mut self,life:&native_traffic::CityLife,traffic:&mut sop_core::traffic::Traffic,motion:&mut native_motion::NativeMotion,bridge:&mut native_motion_bridge::NativeMotionBridge,graph:&sop_core::network::DriveGraph,world:&impl sop_core::play::Ground,at:[f64;2],available:usize,random:&mut dyn FnMut()->f64,seen:&mut impl FnMut(f64,f64)->bool,context:&native_parking_context::DepartureContext<'_>)->Result<bool>{let Some(registry)=&mut self.live else{return Ok(true);};anyhow::ensure!(registry.owns(context.stream.index(),context.epoch),"pavement live source epoch/map");let source=self.placement.as_ref().context("pavement authentic post placement owner")?;registry.pavement_life(life.sequence(),traffic,motion,bridge,graph,world,at,available,context.loose_original,random,seen,&mut|p,n,half|context.clear(&source.source,p,n,half))}
    pub fn primary_ids(&self)->Option<&CityIds>{self.candidate.as_ref().map(|c|&c.ids)}
    pub(super) fn constructor_support_ready(&self,stream:&Streaming,epoch:u32)->Result<bool>{
        let Some(c)=&self.candidate else{return Ok(false);};
        anyhow::ensure!(c.epoch==epoch&&c.registry.owns(stream.index(),epoch),"completed parking constructor same map/epoch");
        Ok(native_crowd_main::support::parking_constructor_inputs_ready(self.cold.is_some()||self.placement_pending.is_some(),c.registry.source_tickets(),|ticket|stream.parking_source_home_current(ticket))&&c.registry.source_homes_current(stream.index(),&stream.cache))
    }
    pub fn candidate_ids(&self, epoch: u32, target: [f64; 2]) -> Option<&CityIds> {
        self.candidate.as_ref().filter(|c| c.epoch == epoch && c.target == target).map(|c| &c.ids)
    }
    pub fn candidate_mut(&mut self, epoch: u32) -> Result<Option<&mut Candidate>> {
        anyhow::ensure!(self.candidate.as_ref().is_none_or(|c| c.epoch == epoch), "parking candidate epoch");
        Ok(self.candidate.as_deref_mut())
    }
    fn clear_claims(&mut self, stream: &mut Streaming) {
        stream.actor_funding().cancel_scoped(&mut self.picture_request);
        stream.clear_parking_source_claims();
    }
    pub fn cancel_candidate(&mut self,stream:Option<&mut Streaming>) { self.previous=None; self.cold = None; self.candidate = None; self.needed=None; self.live_mode=false; self.wait = None;if let Some(stream)=stream{self.clear_claims(stream);}else{self.picture_request=None;} }
    pub fn bind_queries(&mut self,stream:&Streaming,epoch:u32,traffic:&mut native_traffic::NativeTraffic,people:&mut native_person_contacts::NativePersonContacts)->Result<()>{
        let Some(c)=self.candidate_mut(epoch)? else{return Ok(());};
        anyhow::ensure!(c.registry.owns(stream.index(),epoch),"parking same candidate query source");
        people.prepare_parked_queries(&stream.cache,c.registry.count())?;
        traffic.install_parked_sources(&stream.cache,stream.index(),epoch,c.registry.banks())?;Ok(())
    }
    pub fn omit_startup_overlap(&mut self,epoch:u32,player:&native_player_vehicle::NativePlayerVehicle,game:&Game)->Result<()>{
        let Some(c)=self.candidate_mut(epoch)?else{return Ok(());};
        if player.original_present(){let (car,_)=player.original_storage(game);c.registry.omit_near([car.x,car.y],6.)?;}
        if player.city_id().is_some(){c.registry.omit_near([game.car.x,game.car.y],5.)?;}Ok(())
    }
    pub fn publish(&mut self, epoch: u32, ids: &CityIds,stream:Option<&mut Streaming>) -> Result<()> {
        let Some(c) = &self.candidate else { return Ok(()); };
        anyhow::ensure!(c.epoch == epoch && c.ids.same_pool(ids), "parking exact candidate publication");
        let stream=stream.context("parking publication actual Source owner absent")?;
        anyhow::ensure!(c.registry.owns(stream.index(),epoch),"parking publication actual map owner");
        self.live = Some(Box::new(self.candidate.take().unwrap().registry));
        self.clear_claims(stream);
        self.wait = None;
        Ok(())
    }
    pub fn support_region(&self) -> Option<[[f64; 2]; 2]> {
        self.live.as_ref().and_then(|r| r.demand())
            .or(if self.live_mode { None } else { self.needed })
    }
    pub fn pending_live_support(&self) -> Option<[[f64; 2]; 2]> {
        self.needed.filter(|_| self.live_mode)
    }
    pub fn follow_published(&mut self,stream:&Streaming)->Result<()>{
        // A page may genuinely leave demand later in the same update. Only a
        // still-published transfer preserves its semantic home; actual onDrop
        // remains responsible for a retired page.
        if let Some(replacement)=stream.crowd_constructor_replacement().filter(|r|stream.cache.replacement_published(r)){
            if let Some(cold)=&mut self.cold{cold.follow_published(&stream.cache,replacement)?;}
            if let Some(c)=&mut self.candidate{c.registry.follow_published(stream.index(),&stream.cache,replacement)?;}
            if let Some(live)=&mut self.live{live.follow_published(stream.index(),&stream.cache,replacement)?;}
        }Ok(())
    }
    pub fn visit_accepted_light(
        &self,
        view: Option<sop_render::source_viewpoint::View>,
        visit: &mut native_parking_registry::AcceptedLightVisitor<'_>,
    ) -> Result<()> {
        if let Some(live) = &self.live {
            live.visit_accepted_light(view, visit)?;
        }
        Ok(())
    }
    pub fn status(&self,point:[f64;2],motion:Option<&native_motion::NativeMotion>) -> serde_json::Value {
        serde_json::json!({"wait":self.wait,"error":self.error,"placement_loading":self.placement_pending.is_some(),"picture_credit":self.picture_memory.as_ref().map(|p|p.bytes()),"renderer_preparing":self.picture_pending.is_some(),"renderer_error":self.picture_error,"cold":self.cold.as_ref().map(|c|c.status()),"candidate":self.candidate.as_ref().map(|c|c.registry.status(point,None)),"live":self.live.as_ref().map(|r|r.status(point,motion))})
    }
}
impl App {
    pub(super) fn source_vehicle_status(&self,slot:u32,generation:u32)->Result<serde_json::Value>{
        anyhow::ensure!(slot<1_048_576&&generation>0,"Source inspection ID scalars out of range");
        let stream=self.streaming.as_ref().context("Source inspection actual map absent")?;
        let ids=self.city_ids.as_ref().context("Source inspection actual namespace absent")?;
        let traffic=self.city_traffic.as_ref().context("Source inspection actual Traffic absent")?;
        anyhow::ensure!(traffic.police_ids().same_namespace(ids),"Source inspection same actual namespace");
        let motion=self.city_motion.as_ref().map(|(m,_)|m);
        let vehicle=motion.and_then(|m|m.loose().iter().map(|v|v.vehicle()).find(|v|v.id().slot()==slot&&v.id().generation()==generation));
        if let Some(v)=vehicle{anyhow::ensure!(v.has_city_owner(ids)||ids.parked_pool().is_some_and(|p|v.has_city_owner(&p)),"Source inspection Motion actual issuer");}
        let parking=if let Some(r)=&self.parking.live{anyhow::ensure!(r.owns(stream.index(),self.scene_epoch),"Source inspection Registry actual map/epoch");r.inspect_source(slot,generation,motion,ids)?}else{None};
        Ok(serde_json::json!({"profile":"native_actual_source_vehicle","epoch":self.scene_epoch,"map":stream.index().area,"namespace_valid":true,"allocator_slot":ids.namespace_slot_state(slot),"query":{"slot":slot,"generation":generation},"parking":parking,"motion":vehicle.map(|v|serde_json::json!({"id":v.id(),"point":[v.car.x,v.car.y],"damage":v.car.damage,"source_member":v.car.source_loose().is_member()})),"retired":traffic.retired_source_id(slot,generation)}))
    }
    pub(super) fn parking_requested(&self) -> bool {
        self.options.stream && self.options.traffic && self.options.rapier_r2 && !self.options.foundation
    }
    fn prepare_parking_picture_capacity(&mut self)->Result<bool>{
        let Some(c)=&self.parking.candidate else{return Ok(false);};
        let census=c.registry.census();
        self.prepare_parking_picture_census(census)
    }
    fn prepare_parking_picture_census(&mut self,census:native_parking_cohort::Census)->Result<bool>{
        let Some(stream)=&self.streaming else{return Ok(false);};
        let count=census.accepted.checked_add(1024).context("parking picture count overflow")?;
        if count>self.near_instances.capacity(){
            let bytes=std::mem::size_of::<Vec<sop_render::near_city_cars::Instance>>()+count*std::mem::size_of::<sop_render::near_city_cars::Instance>()+64;
            let Some(memory)=stream.cache.reserve_temporary_cpu(bytes)else{self.parking.wait=Some("actual parking accepted picture CPU credit");return Ok(false);};
            let mut rows=Vec::new();rows.try_reserve_exact(count)?;anyhow::ensure!(rows.capacity()==count,"actual parking picture allocation");
            rows.extend_from_slice(&self.near_instances);let old=std::mem::replace(&mut self.near_instances,rows);drop(old);self.parking.picture_memory=Some(memory);
        }
        if !self.car_areas.prepare_parked(&stream.cache,census.accepted)?{self.parking.wait=Some("actual parking car-area CPU credit");return Ok(false);}
        if census.moto>0{let Some(view)=&mut self.cycle_visuals else{self.parking.wait=Some("actual parked Moto picture assets");return Ok(false);};
            if !view.prepare_parked(&stream.cache,census.moto)?{self.parking.wait=Some("actual parked Moto picture CPU credit");return Ok(false);}
        }
        if self.options.source_atmosphere{
            let stream=self.streaming.as_mut().unwrap();
            if !self.street_lamps.vehicles.prepare_logical(&stream.cache,count)?{self.parking.wait=Some("actual complete car light/shade input credit");return Ok(false);}
            if !crate::native_spray::State::prepare_logical(&mut stream.spray,&stream.cache,count)?{self.parking.wait=Some("actual retained spray car credit");return Ok(false);}
        }
        if !self.prepare_parking_render_capacity(count)?{return Ok(false);}
        self.parking.wait=None;Ok(true)
    }
    fn prepare_parking_lamp_source(&mut self) -> Result<bool> {
        let Some(stream) = &self.streaming else { return Ok(false); };
        if self.parking.placement.as_ref().is_some_and(|p| p.source.survey.owns(stream.index())) { return Ok(true); }
        if let Some(source) = &self.street_lamp_source {
            anyhow::ensure!(source.survey.owns(stream.index()), "parking same visual lamp source map");
            self.parking.placement = Some(PlacementOwner { source: source.placement.clone(), _memory: None });
            return Ok(true);
        }
        if self.parking.placement_pending.as_ref().is_some_and(|(_,m)| m.ptr_eq(&Arc::downgrade(stream.index()))) { return Ok(false); }
        // The SAME Source parser's complete survey/lit construction bound.
        // It creates no lamp models, texture or GPU state.
        let Some(memory) = stream.cache.reserve_temporary_cpu(sop_world::street_lamps::PREPARATION_BYTES + std::mem::size_of::<PlacementOwner>() + 64) else {
            self.parking.wait = Some("actual parking lamp placement credit"); return Ok(false);
        };
        self.parking.serial = self.parking.serial.checked_add(1).context("parking placement serial exhausted")?;
        let serial = self.parking.serial;
        let index = stream.index().clone();
        let map = Arc::downgrade(&index);
        self.parking.placement_pending = Some((serial, map.clone()));
        self.parking.wait = Some("actual parking lamp source placements");
        let source = stream.parking_source();
        let proxy = self.proxy.clone();
        self.runtime.spawn(async move {
            let result = async {
                let raw = if index.is_source_anywhere() { Vec::new() } else { source.read_bounded("lamps.bin.gz", sop_world::street_lamps::MAX_ENCODED).await? };
                let lit = match source.read_bounded("lit.bin.gz", sop_world::street_lamps::lit::MAX_ENCODED).await {
                    Ok(bytes) => Ok(Some(bytes)),
                    Err(error) if missing_source(&error) => Ok(None),
                    Err(error) => Err(format!("{error:#}")),
                };
                tokio::task::spawn_blocking(move || native_street_lamps::Placement::decode(raw, lit, index).map(Arc::new)).await.context("parking placement source worker join")?
            }.await;
            let _ = proxy.send_event(Event::ParkingPlacement(Box::new(PlacementFinished { serial, map, result, memory })));
        });
        Ok(false)
    }
    pub(super) fn parking_placement_finished(&mut self, done: PlacementFinished) -> Result<()> {
        if !self.parking.placement_pending.as_ref().is_some_and(|(serial,map)| *serial == done.serial && map.ptr_eq(&done.map)) { return Ok(()); }
        self.parking.placement_pending = None;
        let Some(stream) = &self.streaming else { return Ok(()); };
        if !done.map.ptr_eq(&Arc::downgrade(stream.index())) { return Ok(()); }
        let PlacementFinished { result, mut memory, .. } = done;
        let source = result?;
        anyhow::ensure!(source.survey.owns(stream.index()) && source.lit_error.is_none(), "parking actual original lamp input");
        memory.shrink_to(source.retained_bytes() + std::mem::size_of::<PlacementOwner>() + 64)?;
        self.parking.placement = Some(PlacementOwner { source, _memory: Some(memory) });
        Ok(())
    }
    /// Called before the first full Crowd/Traffic/startup constructor stream.
    pub(super) fn poll_parking_constructors(&mut self, epoch: u32, target: [f64; 2], night: bool) -> Result<bool> {
        self.poll_parking_work(epoch, target, night, None)
    }
    // A tile result can land between redraw and the next R2 poll. If this
    // exact payload is a new live parking home, give the fixed consumer
    // first use of the shared worker. Discovery here never creates cars.
    #[cfg(feature="rapier-physics")]
    pub(super) fn parking_world_joined(&mut self, ticket:sop_world::streaming::Ticket) {
        let Some(live)=&self.parking.live else {return;};
        let Some(stream)=&self.streaming else {return;};
        if !stream.cache.resident(ticket.tile).is_some_and(|r|r.ticket==ticket
            && r.payload.as_ref().is_some_and(native_parking_cohort::accepted_world))
            || live.known_tiles().contains(&Some(ticket.tile)) { return; }
        // The normal poll owns readiness and reports errors. Do not infer
        // a new obligation from a stopped picture or incomplete view.
        if let Ok(Some(keep))=self.parking_semantic_keep(self.live_parking_target())
            && keep.contains(&Some(ticket.tile))
            && let Some(stream)=&mut self.streaming {
            stream.view_distance.offer_live_parking(std::time::Instant::now());
        }
    }
    /// Semantic Source around/keep, separate from CPU Worlds retained by actors.
    /// A missing camera or accepted stopped picture keeps the previous owners.
    fn parking_semantic_keep(&self, target: [f64; 2]) -> Result<Option<Homes>> {
        let (Some(stream),Some(gpu),Some(camera))=(&self.streaming,&self.gpu,self.camera)else{return Ok(None);};
        if self.menu_loading || self.menu_candidate.is_some() { return Ok(None); }
        let aspect=f64::from(gpu.config.width.max(1))/f64::from(gpu.config.height.max(1));
        let load=if self.game.view==sop_core::play::View::Overhead {self.overhead_zoom.offscreen_radius(camera.fov,aspect)?+220.}else{self.graphics_settings.inputs().view};
        let mut circles=[([0.;2],0.);9];let mut len=0;
        circles[len]=([camera.eye[0],-camera.eye[2]],load);len+=1;
        for view in stream.source_parking_views().into_iter().flatten(){circles[len]=(view.eye,f64::from(view.distance));len+=1;}
        circles[len] = (target, 380.); len += 1;
        if let Some(r)=&self.pending_restore {circles[len]=(r.target,380.);len+=1;}
        if let Some(point)=self.police.demand(){circles[len]=(point,300.);len+=1;}
        if self.game.boarding.play.is_some(){circles[len]=([self.game.walker.x,self.game.walker.y],160.);len+=1;circles[len]=([self.game.car.x,self.game.car.y],160.);len+=1;}
        if let Some(photo)=self.photo.streaming(self.scene_epoch)?{circles[len]=(photo.terrain,160.);len+=1;}
        let mut keep=stream.parking_semantic_keep(&gpu.renderer,&circles[..len])?;
        // A live constructor's already accepted tickets remain held through its
        // own atomic publication/cancellation, even before a GPU Page exists.
        if !self.parking.live_mode && let Some(cohort)=&self.parking.cold {for t in cohort.tickets(){if !keep.contains(&Some(t.tile)){let slot=keep.iter_mut().find(|t|t.is_none()).context("Source parking constructor/keep union exceeds49")?;*slot=Some(t.tile);}}}
        Ok(Some(keep))
    }
    #[cfg(feature="rapier-physics")]
    fn live_parking_target(&self)->[f64;2]{
        self.player_air.current().map_or_else(||if self.game.driving{[self.game.car.x,self.game.car.y]}else{[self.game.walker.x,self.game.walker.y]},|(_,s)|s.point)
    }
    #[cfg(feature="rapier-physics")]
    pub(super) fn refresh_live_parking(
        &mut self, admit: bool, observed: Option<&mut (&'static str, Option<sop_world::streaming::Ticket>)>,
    ) -> Result<bool> {
        // Observe an acknowledged same-Source publication before considering
        // any home stale, including recovery after a later stream update error.
        if let Some(stream)=&self.streaming{self.parking.follow_published(stream)?;}
        if self.city_continuation.is_some()||self.contact_prefix.is_some(){
            if let Some(out)=observed {out.0="retire.prefix";}
            return Ok(false);
        }
        let Some(stream) = &self.streaming else { return Ok(true); };
        if self.parking.live.is_none() { return Ok(true); }
        // The last picture protects its owners until the first readback.
        // Preparing new cars is allowed, as before, while retirement waits.
        let stopped = self.scene_stop.picture_held(self.scene_epoch, self.city_ids.as_ref(), Some(stream.index()))?;
        if stopped && !admit { return Ok(true); }
        let target = self.live_parking_target();
        let Some(keep) = self.parking_semantic_keep(target)? else { return Ok(true); };
        // One membership decision for both operations. Only retiring an
        // existing owner can hold the world. The new group may wait locally.
        if !stopped && !self.retire_outside(&keep, target, observed)? { return Ok(false); }
        if admit && self.poll_parking_work(self.scene_epoch, target, self.progress.parking_night, Some(keep))?
            && let Some(stream) = &mut self.streaming {
            stream.view_distance.parking_ready();
        }
        Ok(true)
    }
    #[cfg(feature="rapier-physics")]
    fn retire_outside(
        &mut self, keep: &Homes, point: [f64; 2],
        mut observed: Option<&mut (&'static str, Option<sop_world::streaming::Ticket>)>,
    ) -> Result<bool> {
        let Some(registry)=self.parking.live.as_mut()else{return Ok(true);};
        let (Some(stream),Some((motion,bridge)),Some(traffic))=(&self.streaming,&mut self.city_motion,&mut self.city_traffic)else{anyhow::bail!("parking retirement actual scene owners");};
        anyhow::ensure!(registry.owns(stream.index(),self.scene_epoch),"parking retirement actual map/epoch");
        if !self.physics.r2_acknowledged(u64::from(self.scene_epoch))?{
            if let Some(out)=observed {out.0="retire.ack";}
            return Ok(false);
        }
        let source_retired=crate::native_ridden_host::Plan::source_retirements(Some(traffic),Some(motion),self.police.owner.as_ref(),self.medical.owner.as_deref(),self.fire.owner.as_deref(),self.physics.r2_ridden_ids(),self.player_vehicle.city_id()).map_err(|(why,id)|anyhow::anyhow!("Source pre-admission retired roster: {why},fullID={id:?},epoch={}",self.scene_epoch))?;
        for id in source_retired.iter().flatten(){self.physics.retire_r2_car(u64::from(self.scene_epoch),Some(*id)).with_context(||format!("Source pre-admission retired fullID={id:?},epoch={}",self.scene_epoch))?;}
        let reference=|key:sop_core::fire::Key|native_loose_life::service_references(self.police.owner.as_ref(),self.medical.owner.as_deref(),self.fire.owner.as_deref(),self.refuse.owner.as_deref(),key)||self.missions.as_ref().is_some_and(|m|m.references_source_car(match key{sop_core::fire::Key::Original=>native_motion::Key::Foreground,sop_core::fire::Key::City(id)=>native_motion::Key::City(id)}));
        let mut retired=source_retired.iter().any(Option::is_some);
        while let Some(home)=registry.stale_home(stream.index(),&stream.cache,keep){
            if let Some(out)=observed.as_deref_mut() {
                *out=("retire.refresh_last_home",registry.source_tickets().nth(home));
            }
            retired=true;
            let logical_retained=registry.home_logical(home).filter(|p|{let key=sop_core::fire::Key::City(p.id());reference(key)||self.fire.fires.as_ref().is_some_and(|f|f.contains(key))}).count();
            let parked_memory=if logical_retained>0{self.fire.sources.as_deref_mut().context("parking retained logical Source store")?.prepare_retired_parked_with_cache(traffic.police_ids(),logical_retained,&stream.cache)?}else{None};
            traffic.parked_handback_ready()?;let mut retained=0;
            // Every refusal is checked before the first actual owner is removed.
            for row in 0..registry.home_count(home){if let Some(id)=registry.home_active_at(home,row){
                let Some(v)=motion.vehicle(id)else{
                    if let Some(out)=observed {out.0="retire.vehicle";}
                    return Ok(false);
                };
                match motion.parked_handback_ready(id){Ok(())=>{},Err(native_motion::Error::Sequence)=>{
                    if let Some(out)=observed {out.0="retire.handback";}
                    return Ok(false);
                },Err(e)=>anyhow::bail!("parking tile retirement phase: {e:?}")}
                bridge.parked_handback_picture_ready(motion,id).map_err(|e|anyhow::anyhow!("parking retired picture preflight: {e:?}"))?;
                self.physics.parked_source_retirement_ready(u64::from(self.scene_epoch),stream.index(),traffic.police_ids(),v).with_context(||format!("parking tile retirement home={home},row={row},id={id:?},epoch={}",self.scene_epoch))?;
                traffic.source_loose_retirement_ready(v)?;
                let key=sop_core::fire::Key::City(id);let referenced=reference(key)||self.fire.fires.as_ref().is_some_and(|f|f.contains(key));
                if referenced{let source=self.fire.sources.as_ref().context("parking retained actual Fire source")?;source.preflight_retire_actual(id)?;retained+=1;}
            }}
            if let Some(source)=&self.fire.sources{source.preflight_retire_count(retained)?;}
            for row in 0..registry.home_count(home){if let Some(id)=registry.home_active_at(home,row){
                let v=motion.vehicle(id).unwrap();traffic.mark_source_loose_retired(v)?;
                self.physics.retire_source_parked_car(u64::from(self.scene_epoch),stream.index(),traffic.police_ids(),v).with_context(||format!("parking tile retirement home={home},row={row},id={id:?},epoch={}",self.scene_epoch))?;
                bridge.handback_parked_picture(motion,id).map_err(|e|anyhow::anyhow!("parking retired accepted picture: {e:?}"))?;
                let v=motion.retire_mission_loose(id).map_err(|e|anyhow::anyhow!("parking same-lease tile drop: {e:?}"))?;
                let key=sop_core::fire::Key::City(id);let referenced=reference(key);
                if let Some(source)=&mut self.fire.sources{source.retire_source(v,self.fire.fires.as_deref_mut(),referenced,false)?;}else{anyhow::ensure!(!referenced,"parked Source reference storage absent");drop(v);}
                registry.retired_active(home,row,id)?;traffic.forget_parked_active_snapshot(id);
            }}
            if logical_retained==0{registry.retire_home(home)?;}else{registry.retire_home_with(home,&mut|p|Ok(traffic.source_parked_retirement_ready(p)?),&mut|p|{if reference(sop_core::fire::Key::City(p.id()))||self.fire.fires.as_ref().is_some_and(|f|f.contains(sop_core::fire::Key::City(p.id()))){self.fire.sources.as_deref_mut().unwrap().retain_parked(p,parked_memory.as_ref().context("parked tile retirement prepayment absent")?.clone())?;}else{drop(p);}Ok(())})?;}
            traffic.install_parked_sources(&stream.cache,stream.index(),self.scene_epoch,registry.banks())?;
        }
        if retired {
            return self.physics.refresh_source_retirement_support(
                u64::from(self.scene_epoch), point, &stream.cache,
            );
        }
        Ok(true)
    }
    /// Service the existing required-World priority before waiting for R1 to
    /// become ready. A paused parking Work still owns the shared worker slot;
    /// its MoreCredit continuation cannot run behind that readiness barrier.
    /// Only unpublished work is cancelled here. Running work retains its real
    /// loan until cancellation/join, and accepted recipes/City owners stay put.
    pub(super) fn yield_parking_for_required_world(&mut self){
        #[cfg(feature="rapier-physics")]
        let held_fixed=self.r2_prefix.is_some_and(|p|p.epoch==self.scene_epoch)||self.city_continuation.is_some_and(|p|p.epoch==self.scene_epoch);
        #[cfg(not(feature="rapier-physics"))]
        let held_fixed=false;
        let (Some(stream),Some(cohort))=(&mut self.streaming,&mut self.parking.cold)else{return;};
        if stream.parking_should_yield()||stream.parking_cpu_donor_should_yield(held_fixed,cohort.needed_cpu().is_some()){
            cohort.yield_required_world();self.parking.previous=None;
            self.parking.clear_claims(stream);
            self.parking.wait=Some("actual required World worker before parking");
        }
    }
    /// Parked cars only move on with the running game. A claim left from the
    /// moment of the pause would hold the streets that a new graphics level
    /// waits for, until the game resumes. The cars start over after it.
    pub(super) fn yield_parking_for_paused_level(&mut self) {
        if !self.game.paused || !self.parking.live_mode || !self.street_change_pending() { return; }
        let (Some(stream), Some(cohort)) = (&mut self.streaming, &mut self.parking.cold) else { return; };
        if !stream.parking_claimed() { return; }
        cohort.yield_required_world();
        self.parking.previous = None;
        self.parking.clear_claims(stream);
        self.parking.wait = Some("graphics level before parking");
    }
    fn poll_parking_work(&mut self, epoch: u32, target: [f64; 2], night: bool, current: Option<Homes>) -> Result<bool> {
        let live = current.is_some();
        if !self.parking_requested() { return Ok(true); }
        if self.parking._memory.is_none(){let Some(stream)=&self.streaming else{return Ok(false);};self.parking._memory=Some(stream.navigation.drive.budget().reserve_memory(std::mem::size_of::<State>()+std::mem::size_of::<Candidate>()+128)?); }
        let crowd_capacity=if self.options.crowd{self.source_crowd_settings().capacity()}else{0};
        if let Some(error) = &self.parking.error { anyhow::bail!("Source parking: {error}"); }
        if !live&&self.parking.candidate_ids(epoch, target).is_some() { return self.prepare_parking_picture_capacity(); }
        let Some(signals)=self.traffic_signals.source().cloned()else{self.parking.wait=Some("actual parking signal catalogue");return Ok(false);};
        if !self.prepare_parking_lamp_source()? { return Ok(false); }
        // Use the same loadNow list as the Crowd constructors. Only live
        // parking includes mirrors, menu holds and the moving camera.
        let homes=self.startup_stock.as_ref().map(|stock|stock.wanted()).unwrap_or_default();
        let keep = if let Some(keep) = current { keep } else {
            anyhow::ensure!(!homes.is_empty() && homes.len()<=49,"cold parking Source view outside home capacity");
            let mut selected=[None;49];
            for (slot,&tile) in selected.iter_mut().zip(homes){*slot=Some(tile);}
            selected
        };
        let (Some(stream), Some(mvp)) = (&mut self.streaming, &self.mvp) else { return Ok(false); };
        if self.parking.cold.as_ref().is_some_and(|c|if live{!c.same_scene(stream.index(),epoch)||!self.parking.live_mode}else{!c.matches(stream.index(),epoch,target)||self.parking.live_mode}) { self.parking.cancel_candidate(Some(&mut *stream)); }
        if self.signal_head_placement.is_none(){self.signal_head_placement=Some(native_signal_placement::State::new(signals,stream.index(),&stream.navigation.drive)?);}
        self.signal_head_placement.as_mut().unwrap().sync_graph(&stream.navigation.drive,stream.navigation.revision())?;
        let source = &self.parking.placement.as_ref().unwrap().source;
        let env = native_street_lamps_main::Env { world: &mvp.world, stream: Some(&stream.cache), navigation: Some(&stream.navigation) };
        if !self.street_lamps.prepare_parking_recipes(source, &env, &stream.cache, stream.cache.residents().filter_map(|r|r.payload.as_ref().map(|p| &p.world)))? { return Ok(false); }
        if self.parking.cold.is_none() {
            if live{
                let known=self.parking.live.as_ref().unwrap().known_tiles();
                let Some(next)=Cohort::live(stream.index(),&stream.cache,stream.navigation.drive.budget(),(epoch,target,night,self.parking.serial),&known,&keep)?else{return Ok(true);};
                self.parking.cold=Some(Box::new(next));self.parking.live_mode=true;
            }else{
                self.source_crowd.begin_parking_support(stream, epoch,homes)?;
                let mut next=Cohort::new(stream.index(), epoch, target, night, &stream.cache, stream.navigation.drive.budget(),&keep)?;next.seed_serial(self.parking.serial)?;
                self.parking.cold=Some(Box::new(next));self.parking.live_mode=false;
            }
        }
        if live&&self.parking.cold.as_ref().is_some_and(|c|!c.tickets_current(&stream.cache) || c.tickets().iter().any(|t| !keep.contains(&Some(t.tile)))){self.parking.previous=None;self.parking.cold=None;self.parking.needed=None;self.parking.live_mode=false;self.parking.clear_claims(stream);self.parking.wait=Some("actual parking source page retired");return Ok(false);}
        let cohort = self.parking.cold.as_mut().unwrap();
        stream.set_parking_source_homes(cohort.tickets())?;
        if stream.parking_should_yield(){cohort.yield_required_world();self.parking.previous=None;self.parking.clear_claims(stream);self.parking.wait=Some("actual required World worker before parking");return Ok(false);}
        if let Some(replacement) = stream.crowd_constructor_replacement().filter(|r|stream.cache.replacement_published(r)) { cohort.follow_published(&stream.cache, replacement)?; }
        if let Some(done) = cohort.waiting_publication() {
            let current = parking_posts_current(&self.street_lamps, source, self.signal_head_placement.as_ref(), #[cfg(feature="rapier-physics")] &stream.wire_poles, &self.physics, stream, self.stop_placement.platforms(self.departures.prepared.as_ref(),&self.stop_waiting,self.tram_service.owner.as_ref())?, done)?;
            cohort.retry_publication(stream.index(), &stream.cache, current)?;
        }
        if cohort.ready() {
            self.parking.previous=None;
            if live && !cohort.undisturbed(stream.index(), &stream.cache) {
                self.parking.cold=None;self.parking.needed=None;self.parking.live_mode=false;self.parking.clear_claims(stream);
                self.parking.wait=Some("street changed while parking was prepared");
                return Ok(false);
            }
            if live {
                // If this group's missing ground is already being cooked, let
                // that job finish before publishing. No job means no delay.
                // Live cars still use the ordinary mandatory collision path.
                if let Some(bounds) = self.parking.needed
                    && let Some(ticket) = self.physics.cooking_ahead()
                    && stream.cache.resident(ticket.tile).is_some_and(|r| r.ticket == ticket)
                    && stream.coverage.source_support(bounds)?.any(|id| id == ticket.tile)
                {
                    return Ok(false);
                }
                // Re-read positions on every publication attempt, after worker
                // latency and before reserving identities. Never touch live cars.
                let police = self.police.owner.iter().flat_map(|o| o.cars());
                let fire = self.fire.owner.iter().flat_map(|o| o.rigs());
                let medical = self.medical.owner.iter().flat_map(|o| o.rigs());
                let taxi = self.city_traffic.as_ref().and_then(|t| self.taxi.agent(t));
                let loose = self.city_motion.iter().flat_map(|(m, _)| m.loose());
                cohort.skip_occupied(|near| {
                    let vehicle = |v: &sop_core::traffic::CityVehicle| near([v.car.x, v.car.y]);
                    near(target) || near([self.game.car.x, self.game.car.y])
                        || police.clone().any(|r| vehicle(&r.vehicle))
                        || fire.clone().any(|r| vehicle(&r.vehicle) || near(r.target.point))
                        || medical.clone().any(|r| vehicle(&r.vehicle) || near(r.patient.point))
                        || taxi.is_some_and(|a| vehicle(a.vehicle()))
                        || loose.clone().any(|a| vehicle(a.vehicle()))
                });
                #[cfg(feature="rapier-physics")]
                {
                    let prop = self.physics.parked_prop_queries(u64::from(epoch));
                    self.parking.needed = cohort.contact_ground(
                        &GroundView::new(&mvp.world, Some(stream)),
                        |car, h| prop(crate::native_physics::driver::ParkedProbe::new(car, Some(h))),
                    )?;
                    if self.parking.needed.is_some() {
                        self.parking.wait = Some("unpublished parking contact ground");
                        return Ok(false);
                    }
                }
            }
            let census = cohort.census(stream.index(), &stream.cache)?;
            if live{
                let mut total=self.parking.live.as_ref().unwrap().census();total.accepted+=census.accepted;total.four_wheel+=census.four_wheel;total.moto+=census.moto;
                // Release the mutable Streaming borrow before preparing actual views.
                if !self.prepare_parking_picture_census(total)?{return Ok(false);}
                let stream=self.streaming.as_ref().unwrap();let ids=self.city_ids.as_ref().context("parking actual live namespace")?;
                // Refresh/view may publish a parked cohort between fixed steps.
                // Pay the full semantic destination BEFORE this namespace grows.
                if !self.fire.prepare_semantic_owner_for_parked(epoch,&stream.navigation.drive,ids,&stream.cache,census.accepted)?{self.parking.wait=Some("actual parked Source semantic DTO credit");return Ok(false);}
                match ids.ensure_parked_available(census.accepted){Ok(())=>{},Err(sop_core::network::NetworkError::Limit(_))=>{self.parking.wait=Some("actual parked namespace credit");return Ok(false);},Err(e)=>return Err(e.into())}
                let queries=(||->Result<()>{self.person_contacts.as_mut().context("parking actual person queries")?.prepare_parked_queries(&stream.cache,total.accepted)?;self.city_traffic.as_mut().context("parking actual Traffic query owner")?.prepare_parked_count(&stream.cache,total.accepted)?;Ok(())})();
                if let Err(e)=queries{if parking_credit_refusal(&e){self.parking.wait=Some("actual parked query credit");return Ok(false);}return Err(e);}
                if let Err(e)=self.parking.live.as_mut().unwrap().prepare_departure_capacity(&stream.cache,census.accepted){if parking_credit_refusal(&e){self.parking.wait=Some("actual pavement live order credit");return Ok(false);}return Err(e);}
                let next=match native_parking_registry::Registry::prepare(&mut self.parking.cold,stream.index(),&stream.cache,ids){Ok(r)=>r,Err(e) if parking_credit_refusal(&e)=>{self.parking.wait=Some("actual parked registry credit");return Ok(false);},Err(e)=>return Err(e)};
                if tracing::enabled!(target: "sop_native::residency", tracing::Level::DEBUG) {
                    for (home, ticket) in next.source_tickets().enumerate() {
                        tracing::debug!(target: "sop_native::residency", ?ticket, cars=next.home_count(home), "parking live cohort");
                    }
                }
                let registry=self.parking.live.as_mut().unwrap();registry.append(next)?;
                self.city_traffic.as_mut().unwrap().install_parked_sources(&stream.cache,stream.index(),epoch,registry.banks())?;
                self.parking.clear_claims(self.streaming.as_mut().unwrap());
                self.parking.live_mode=false;self.parking.wait=None;return Ok(true);
            }
            tracing::info!(epoch,accepted=census.accepted,four_wheel=census.four_wheel,moto=census.moto,pavement=census.pavement,recipe_bytes=census.recipe_bytes,"actual accepted Source parked cohort before identity publication");
            let ids = match CityIds::new_with_parked_pool(stream.navigation.drive.budget(), 1024,
                crowd_capacity, census.accepted){Ok(ids)=>ids,Err(sop_core::network::NetworkError::Limit(_))=>{self.parking.wait=Some("actual parked candidate namespace credit");return Ok(false);},Err(e)=>return Err(e.into())};
            let registry = match native_parking_registry::Registry::prepare(&mut self.parking.cold, stream.index(), &stream.cache, &ids){Ok(r)=>r,Err(e) if parking_credit_refusal(&e)=>{self.parking.wait=Some("actual parked candidate registry credit");return Ok(false);},Err(e)=>return Err(e)};
            self.parking.candidate = Some(Box::new(Candidate { epoch, target, ids, registry }));
            self.parking.wait = None;
            return self.prepare_parking_picture_capacity();
        }
        if let Some((ticket, bytes)) = cohort.pending_cpu_request() {
            // The paused job still owns its initial reservation and Source
            // lane. Reserve only the measured remainder for this exact work.
            if let Some(work) = cohort.resume_cpu_if_funded(stream.index(), &stream.cache)? {
                self.launch_parking_work(work, false);
            } else {
                stream.parking_credit_refused(ticket, bytes);
            }
            return Ok(false);
        }
        if let Some(work) = cohort.retry_graph(stream.navigation.drive.budget()) {
            cohort.resume(&work, stream.index())?; self.launch_parking_work(work, false); return Ok(false);
        }
        self.start_parking_home(epoch, live)?;
        Ok(false)
    }
    // A worker continuation can only prepare the next recipe. Keep the
    // census, registry publication and random draws in poll_parking_work.
    fn start_parking_home(&mut self, epoch:u32, live:bool)->Result<()>{
        let (Some(stream), Some(mvp), Some(cohort), Some(placement), Some(_)) =
            (&mut self.streaming, &self.mvp, &mut self.parking.cold, &self.parking.placement, &self.signal_head_placement)
            else { return Ok(()); };
        let source = &placement.source;
        let Some(ticket) = cohort.next() else { return Ok(()); };
        stream.set_parking_wire_home(Some(ticket))?;
        let prepared = stream.cache.resident(ticket.tile).filter(|r|r.ticket==ticket).and_then(|r|r.payload.as_ref()).context("parking next accepted World retired")?;
        let bounds=prepared.world.bounds;let bounds=[bounds[0]-26.,bounds[1]-26.,bounds[2]+26.,bounds[3]+26.];
        if !self.signal_head_placement.as_mut().unwrap().prepare_parking_region(&GroundView::new(&mvp.world,Some(stream)),bounds)?{
            self.parking.needed=Some([[bounds[0],bounds[1]],[bounds[2],bounds[3]]]);self.parking.wait=Some("actual parking signal pavement support");return Ok(());
        }
        self.parking.needed=None;
        if !self.street_lamps.parking_recipe_ready(source, &prepared.world) { self.parking.wait = Some("actual parking original post recipes"); return Ok(()); }
        let Some(wires) = stream.parking_wire_receipt(ticket).cloned() else { self.parking.wait = Some("actual parking wire recipe"); return Ok(()); };
        let stops=if live{self.stop_placement.platforms(self.departures.prepared.as_ref(),&self.stop_waiting,self.tram_service.owner.as_ref())?}else{None};
        let mut platforms=0usize;
        if let Some(s)=stops {
            s.visit(|_,_,_|{platforms=platforms.checked_add(1).context("parking platform count")?;Ok(())})?;
        }
        let posts = self.street_lamps.parking_recipe_count_bound(source) + wires.geometry.standing.len() + self.signal_head_placement.as_ref().map_or(0, |s|s.parking_recipe_count_bound());
        let post_bytes = posts.checked_add(platforms).and_then(|n|n.checked_mul(std::mem::size_of::<sop_world::parking_inputs::producer::Post>())).and_then(|n|n.checked_add(std::mem::size_of::<native_parking_context::Snapshot>())).context("parking original post bound")?;
        let home_bytes = if live{Home::pin_bytes(prepared)?}else{Home::pristine_pin_bytes(prepared)?};
        let mut bytes = Work::initial_credit(home_bytes, post_bytes)?;
        let assets = stream.parking_source();
        if assets.dynamic_country().is_some() && assets.needs_country_worker(ticket.tile) { bytes = bytes.max(sop_world::tile_job::physics_budget::WORKER_BYTES); }
        if !stream.parking_cache_spare() { self.parking.zones = None; self.parking.previous=None; }
        let Some(permit) = stream.parking_credit(ticket, bytes, live, self.physics.pending_jobs(), (epoch, self.frames)) else { self.parking.wait = Some("actual parking cold worker credit"); return Ok(()); };
        let prepared = stream.cache.resident(ticket.tile).unwrap().payload.as_ref().unwrap();
        let home = if live{Home::pin(stream.index(),ticket,prepared,home_bytes)?}else{Home::pin_pristine(stream.index(), epoch, ticket, prepared, home_bytes)?};
        let context = native_parking_context::Sources { epoch, page: home.page(), lamps: &self.street_lamps, lamp_source: source,
            #[cfg(feature="rapier-physics")] wires: &stream.wire_poles,
            #[cfg(feature="rapier-physics")] physics: &self.physics,
            #[cfg(feature="rapier-physics")] stream,
            wire_receipt: &wires, signals: self.signal_head_placement.as_ref(), stops };
        let snapshot = context.snapshot(post_bytes)?;
        let mut work = Work::new(Start { terraces:self.terraces.parking(), epoch, serial: cohort.next_serial()?, home, index: stream.index().clone(), source: assets, snapshot,
            night: cohort.night(), graph: stream.navigation.drive.budget().clone(), cancel: Arc::new(AtomicBool::new(false)), permit })?;
        work.zones = self.parking.zones.clone();
        work.previous=self.parking.previous.take();
        cohort.begin(&work, stream.index())?;self.parking.serial=work.key.serial;
        // The SAME claim now spans the asynchronous read, MoreCredit retries
        // and actual registry publication. A funded worker is not publication.
        // Cancel/required-World yield/scene replacement releases it explicitly.
        self.launch_parking_work(work, true);
        Ok(())
    }
    fn launch_parking_work(&self, work: Work, read: bool) {
        let scratch = self.streaming.as_ref().filter(|_| read && !work.local())
            .and_then(|stream| work.country_scratch(&stream.cache));
        let proxy = self.proxy.clone();
        self.runtime.spawn(async move {
            let local = read && work.local();
            let work = if read && !local { match work.read(scratch).await { Ok(w) => w, Err(e) => { let _=proxy.send_event(Event::ParkingReady(Box::new(ResultKind::Failed(e)))); return; } } } else { work };
            let credit = work.join_credit(); let key = work.key.clone();
            let result = match tokio::task::spawn_blocking(move || if local {work.run_local()} else {work.run()}).await {
                Ok(result) => { drop(credit); result },
                Err(error) => { tracing::error!(%error,"actual parking worker join"); ResultKind::Failed(native_parking_job::Failure::worker_join(key, credit)) },
            };
            let _ = proxy.send_event(Event::ParkingReady(Box::new(result)));
        });
    }
    pub(super) fn parking_finished(&mut self, mut result: ResultKind) -> Result<()> {
        let (Some(stream), Some(cohort), Some(source)) = (&mut self.streaming, &mut self.parking.cold, &self.parking.placement) else { return Ok(()); };
        // An already queued completion may outlive cancel/reset or a newer
        // constructor. Reject it before consulting CURRENT placement/Worlds.
        if !cohort.owns_pending(result.key(),stream.index()){return Ok(());}
        let current = if let ResultKind::Complete(done) = &result {
            parking_posts_current(&self.street_lamps, &source.source, self.signal_head_placement.as_ref(), #[cfg(feature="rapier-physics")] &stream.wire_poles, &self.physics, stream, self.stop_placement.platforms(self.departures.prepared.as_ref(),&self.stop_waiting,self.tram_service.owner.as_ref())?, done)?
        } else { None };
        if current == Some(true) && stream.parking_cache_spare()
            && let ResultKind::Complete(done) = &mut result
        {
            if let Some(zones)=done.take_zones(&stream.cache){self.parking.zones=Some(zones);}
            self.parking.previous=done.take_previous(&stream.cache);
        }
        #[cfg(feature="rapier-physics")]
        let joined = result.key().tile;
        let retry_inputs = result.take_retry_inputs();
        cohort.finish(result, stream.index(), &stream.cache, current, stream.navigation.drive.budget())?;
        if cohort.ready() {self.parking.previous=None;}
        if current == Some(true) && self.parking.live_mode {
            stream.view_distance.parking_home_joined(std::time::Instant::now());
        }
        // A measured loan increase need not wait for the next redraw/input.
        // Leave priority, stale homes and pressure to the regular poll path.
        if let Some((ticket, _)) = cohort.pending_cpu_request()
            && !stream.parking_should_yield()
            && !stream.parking_cpu_donor_should_yield(true, true)
            && cohort.tickets_current(&stream.cache)
            && stream.parking_source_home_current(ticket)
            && stream.parking_wire_receipt(ticket).is_some()
            && let Some(mut work) = cohort.resume_cpu_if_funded(stream.index(), &stream.cache)?
        {
            work.previous = retry_inputs;
            self.launch_parking_work(work, false);
            return Ok(());
        }
        drop(retry_inputs);
        #[cfg(feature="rapier-physics")]
        if current == Some(true) && self.parking.live_mode
            && self.r2_prefix.is_some_and(|p| p.epoch == self.scene_epoch)
            && !stream.parking_should_yield() && stream.parking_cache_spare()
            && !stream.parking_cpu_donor_should_yield(true, false)
            && let Some(next) = cohort.after_join(joined,stream.index(),self.scene_epoch,&stream.cache)
            && stream.parking_source_home_current(next)
            && stream.parking_wire_receipt(next).is_some()
            && let Some(signals) = &mut self.signal_head_placement
        {
            signals.sync_graph(&stream.navigation.drive,stream.navigation.revision())?;
            self.start_parking_home(self.scene_epoch,true)?;
        }
        Ok(())
    }
}
fn parking_credit_refusal(error:&anyhow::Error)->bool{error.downcast_ref::<sop_core::network::NetworkError>().is_some_and(|e|matches!(e,sop_core::network::NetworkError::Limit(_)))}
fn missing_source(error:&anyhow::Error)->bool { error.chain().any(|e|e.downcast_ref::<std::io::Error>().is_some_and(|e|e.kind()==std::io::ErrorKind::NotFound)||e.downcast_ref::<reqwest::Error>().is_some_and(|e|e.status()==Some(reqwest::StatusCode::NOT_FOUND))) }
#[allow(clippy::too_many_arguments,reason="Revalidates the same borrowed live owners against one paid parking job; no duplicate snapshot or owner")]
fn parking_posts_current(lamps:&native_street_lamps::State,source:&native_street_lamps::Placement,signals:Option<&native_signal_placement::State>,#[cfg(feature="rapier-physics")]wires:&native_wire_poles::State,physics:&native_physics_main::State,stream:&Streaming,stops:Option<native_stop_bank::Platforms<'_>>,done:&native_parking_job::Completed)->Result<Option<bool>> {
    #[cfg(not(feature="rapier-physics"))]let _=physics;
    if !lamps.parking_recipe_ready(source,done.home.page().world()){return Ok(None);}
    let Some(receipt)=stream.parking_wire_receipt(done.home.page().ticket())else{return Ok(None);};
    native_parking_context::Sources{epoch:done.key.epoch,page:done.home.page(),lamps,lamp_source:source,
        #[cfg(feature="rapier-physics")]wires,
        #[cfg(feature="rapier-physics")]physics,
        #[cfg(feature="rapier-physics")]stream,
        wire_receipt:receipt,signals,stops:if done.home.page().candidate_epoch().is_none(){stops}else{None}}.matches(&done.posts).map(Some)
}
