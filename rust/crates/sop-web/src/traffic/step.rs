//! Linear continuation of the actual sole solve and Source city tail.
//! Holds retain the original camera/frame/Population; no control/RNG replay.
use super::*;
use anyhow::Context;
use sop_app::road_motion::{self as motion, HostBodies as _, Key};
use sop_core::{Camera, driving::Controls, play::Game, vehicle::RoadConditions};
#[derive(Clone, Copy)]
pub(crate) struct Scope {
    pub epoch: u64,
    pub clock: f64,
    pub camera: Camera,
    pub radius: f64,
    pub wardrobe: sop_core::crowd::Wardrobe,
    pub foot_before: [f64; 2],
    pub dim:f64,
    pub guns:sop_core::police::GunDifficulty,
}
pub(super) struct Pending {
    pub(super) started: bool,
    loose:bool,
    police:bool,
    inspector:bool,
    scope: Scope,
    population: Option<shared::Population>,
    population_frame:Option<PopulationFrame>,
    contacts: bool,
    vehicle_contacts:bool,
    player_prepared:bool,
    updated: bool,
    /// The accepted Traffic factor this step's ordinary and retained
    /// post-contact Population consumers both read; captured once.
    traffic: f64,
}
/// Two distinct authorities captured together after the sole solve and actual
/// deferred Source head. Their numeric sequences are deliberately not equated.
struct PopulationFrame{source:crate::native_motion::SourceFrame,physical_sequence:u64}
// This module is browser-only. The enclosing City's actual sizeof(Self)
// Cache prepayment includes this inline receipt before allocating the City.
const _:()=assert!(std::mem::size_of::<Option<PopulationFrame>>()==24);
/// Private authority for one current canonical birth-IR request. No caller
/// boolean can turn an arbitrary solved tail into a worker credit boundary.
pub(crate) struct BirthWorkerScope{
    stamp:(u64,u64),ticket:sop_world::streaming::Ticket,
    map:std::sync::Weak<sop_world::MapIndex>,
}
/// A solved Source Population cursor may need immutable support before it can
/// deliver the remaining contacts. This is not a stopped-Scene authority and
/// cannot authorize collider/actor publication or another solve.
pub(crate) struct PopulationGroundScope {
    stamp:(u64,u64),key:crate::source::grounds::Key,map:std::sync::Weak<sop_world::MapIndex>,
}
impl PopulationGroundScope {
    pub(crate) fn matches(&self,scene:&sop_physics::Scene,epoch:u64,key:crate::source::grounds::Key)->bool {
        self.key==key&&key.epoch==epoch
            &&crate::rapier::population_contact_current(scene,epoch,self.stamp)
            &&self.map.upgrade().is_some_and(|map|scene.owns_index(&map))
    }
}
impl BirthWorkerScope{
    pub(crate) fn matches(&self,scene:&sop_physics::Scene,epoch:u64,ticket:sop_world::streaming::Ticket)->bool{
        self.ticket==ticket&&self.stamp.0==epoch
            &&self.map.upgrade().is_some_and(|map|scene.owns_index(&map))
            &&scene.sealed_placement(self.stamp).is_ok()
    }
}
impl Pending{
    fn sealed_police_birth(&self)->bool{
        !self.started&&self.loose&&!self.police&&!self.inspector&&self.player_prepared
            &&self.population.is_none()&&!self.contacts&&!self.vehicle_contacts&&!self.updated
    }
}
impl City {
    pub(crate) fn population_ground_scope(&self,index:&std::sync::Arc<sop_world::MapIndex>,physics:&crate::rapier::State,key:crate::source::grounds::Key)->Result<Option<PopulationGroundScope>> {
        if self.wait!=Some("actual_source_population")||self.epoch!=physics.epoch||key.epoch!=self.epoch
            ||!physics.credit_ready()||!physics.scene.owns_index(index)
            ||!self.pending.as_ref().is_some_and(|p|p.scope.epoch==self.epoch&&p.started&&p.contacts&&p.vehicle_contacts&&p.population.is_some()) {return Ok(None);}
        let pending=self.pending.as_ref().expect("authenticated retained Population");
        let Some(frame)=pending.population_frame.as_ref()else{return Ok(None);};
        let Some(owner)=physics.owner.as_ref()else{return Ok(None);};
        let epoch=u32::try_from(self.epoch).context("Population Source frame epoch")?;
        if owner.motion.completed_source_frame(&frame.source,epoch).is_err(){return Ok(None);}
        self.runtime.traffic.check_population_picture(pending.population.as_ref().expect("authenticated actual Population token"),1./60.)?;
        let stamp=(self.epoch,frame.physical_sequence);
        let scope=PopulationGroundScope{stamp,key,map:std::sync::Arc::downgrade(index)};
        Ok(scope.matches(&physics.scene,physics.epoch,key).then_some(scope))
    }
    pub(crate) fn sealed_birth_worker_scope(&self,cache:&sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,index:&std::sync::Arc<sop_world::MapIndex>,physics:&crate::rapier::State,ticket:sop_world::streaming::Ticket)->Result<Option<BirthWorkerScope>>{
        if self.wait!=Some("actual_source_police")||!physics.credit_ready()
            ||self.epoch!=physics.epoch||!self.pending.as_ref().is_some_and(|p|p.scope.epoch==self.epoch&&p.sealed_police_birth())
            ||!cache.resident(ticket.tile).is_some_and(|r|r.ticket==ticket&&r.cpu_required()&&r.readiness==sop_world::streaming::Readiness::Queued){return Ok(None);}
        let Some(police)=self.wanted.police()else{return Ok(None);};
        if !police.owner.full_source()||!physics.scene.owns_index(index){return Ok(None);}
        // Match this exact tile against the genuine retained constructor/marker
        // union; a current player/optional page cannot borrow under this proof.
        let mut requested=false;
        for region in police.owner.birth_regions(){
            for tile in self.coverage.source_support(region?)?{requested|=tile==ticket.tile;}
        }
        if !requested{return Ok(None);}
        let stamp=physics.scene.r2_contacts_stamp().map_err(|e|anyhow::anyhow!("Police birth credit actual Scene stamp: {e:?}"))?;
        if stamp.0!=self.epoch||physics.owner.as_ref().and_then(|o|o.motion.source_frame_stamp())!=Some(stamp.1)
            ||physics.scene.sealed_placement(stamp).is_err(){return Ok(None);}
        Ok(Some(BirthWorkerScope{stamp,ticket,map:std::sync::Arc::downgrade(index)}))
    }
    pub(crate) fn scene_credit_boundary(&self)->bool{self.pending.is_none()}
    /// The sole solve has finished, but no Source prelude/iterator/contact or
    /// population batch has begun. Genuine streets needed by that prelude may
    /// publish here; all later continuation phases keep their topology sealed.
    pub(super) fn post_solve_metadata_barrier(&self) -> bool {
        self.wait == Some("actual_post_solve_source_streets")
            && self.pending.as_ref().is_some_and(|p|
                !p.started && !p.loose && !p.police && p.population.is_none() && !p.contacts && !p.vehicle_contacts)
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "Actual Scene, Source body owners, immutable picture receipts and the sole shared session cursor"
    )]
    pub fn tick(
        &mut self,
        physics: &mut crate::rapier::State,
        mvp: &sop_app::mvp::Mvp,
        assets: &assets::Assets,
        roads: &crate::van::Assets,
        game: &mut Game,
        world: &impl Ground,
        controls: Controls,
        road: RoadConditions,
        scope: Scope,
        random: &mut SessionRandom,
        progress:&mut sop_app::progress::Progress,
        renderer:&sop_render::Renderer,
        field:&sop_world::ambience_spatial::FootfallMap,
        audio: &mut crate::audio::Audio,
        recovery:&mut crate::recovery::Recovery,
    ) -> Result<bool> {
        if !physics.credit_ready(){self.wait=Some("capturing_worker_shape_credit");return Ok(false);}

        ensure!(
            scope.epoch == self.epoch && self.epoch == physics.epoch,
            "actual city/Scene epoch"
        );
        if self.wanted.police().is_some_and(|p|p.pending_take.is_some()){
            self.held=true;
            ensure!(self.pending.is_none()&&!physics.scene.r2_pending_contacts(),"chosen Police E before sole solve");
            let police=self.wanted.police_mut().expect("chosen Police owner");
            let q=police.pending_take.as_ref().expect("same E receipt");
            let owner=physics.owner.as_mut().context("same Police E player owner")?;
            let v=police.owner.vehicle(q.id).or_else(||self.runtime.traffic.vehicle(q.id)).or_else(||owner.motion.vehicle(q.id)).context("same held Police car")?;
            ensure!(q.epoch==self.epoch&&q.car==[v.car.x,v.car.y,v.car.h]&&q.walker==[game.walker.x,game.walker.y,game.walker.h]&&!game.driving&&!game.boarding.active(),"chosen Police E scope/pose changed before commit");
            if let Some(p)=police.owner.player_take_support(v,world)?{police.take_support=Some([[p[0]-8.,p[1]-8.],[p[0]+8.,p[1]+8.]]);self.wait=Some("actual_chosen_police_E_crew_support");return Ok(false);}
            let id=q.id;let at=[v.car.x,v.car.y];
            if !self.carjack_witness_ready(at,world)?{return Ok(false);}
            let owner=physics.owner.as_mut().context("same actual Police E owner")?;
            let police=self.wanted.police_mut().expect("same Police owner");
            police.take(id,owner,&physics.scene,game,&mut self.runtime.traffic,&self.crowd,&self.roads,&self.coverage,&mvp.world.index,&self.ids,world,renderer,random,recovery)?;
            police.cancel_take();
        }
        if self.pending.is_none()&&self.control.is_none()&&let Some(bus)=self.buses.as_mut(){
            self.runtime.traffic.set_bus_passenger(Some(&bus.owner.ride))?;
            self.people.set_bus_passenger(bus.owner.ride.vehicle);
            bus.owner.prepare_navigation(&mut self.runtime.traffic,&self.roads,&self.coverage,1./60.)?;
            if self.runtime.traffic.bus_selection_due(1./60.){
                let edges=self.roads.candidates(&self.coverage,self.at)?;
                if !bus.owner.selection_ready(&self.roads,&self.coverage,&edges.values)?{
                    self.wait=Some("actual_source_scheduled_bus_metadata");return Ok(false);
                }
            }
        }
        let (mut scope, mut controls, road) = *self.control.get_or_insert((scope, controls, road));
        if self.cycle_take.active(){
            self.held=true;
            ensure!(self.pending.is_none()&&!physics.scene.r2_pending_contacts(),"actual cycle E before sole solve");
            let id=self.cycle_take.car().context("same cycle E target")?;
            let next=physics.scene.r2_next_sequence().map_err(|e|anyhow::anyhow!("actual cycle E sequence: {e:?}"))?;
            let v=self.runtime.traffic.vehicle(id).context("same held cycle E Traffic owner")?;
            if !self.cycle_take.prepare(u32::try_from(self.epoch)?,next-1,v,world,&self.roads.walk,&mut self.crowd,&self.contacts,scope.wardrobe,random,&mut|p|assets.person(mvp,p))?{self.wait=Some("actual_cycle_E_rider_support_or_picture");return Ok(false);}
            let car=self.runtime.traffic.vehicle(id).context("same cycle crime target")?;
            if !self.carjack_witness_ready([car.car.x,car.car.y],world)?{return Ok(false);}
            let owner=physics.owner.as_mut().context("same immediate cycle player owner")?;
            self.cycle_take.commit(u32::try_from(self.epoch)?,next-1,&mut self.runtime.traffic,&mut owner.motion,&mut owner.player,&mut self.crowd,&mut self.contacts,game,world,&mut self.carried,random)?;
            owner.player.advance_presentation(game,0.).map_err(|e|anyhow::anyhow!("actual mounted SELF clock: {e:?}"))?;owner.adopt_cycle_picture(game)?;
            self.crime_carjack(game,world,&mut owner.motion,random)?;
        }
        // A held step keeps its own captured factor; paused edits are refused
        // while any Pending exists, so a fresh step reads the accepted value.
        let traffic = self.pending.as_ref().map_or(self.population.traffic(), |p| p.traffic);
        let density = shared::Density {
            graphics: traffic,
            country: 1.,
            quiet: false,
        };
        let admission = shared::VehicleAdmission {
            wardrobe: scope.wardrobe,
            spare_ejections: self.crowd.shared_rider_admission(
                self.buses.is_some(),
                self.buses.is_some(),
                self.runtime.traffic.mounted_riders()
                    + physics
                        .owner
                        .as_ref()
                        .map_or(0, |o| o.motion.mounted_riders()),
            ),
        };
        let mut ready = |need| assets.supports(mvp, need, roads);
        if self.pending.is_none() {
            self.held = true;
            if game.driving&&sop_core::traffic::CityVehicle::supported_bus_body(&game.car)
                &&(physics.owner.as_ref().and_then(|o|o.player.city_id()).is_some_and(|id|self.buses.as_ref().is_some_and(|b|b.waiting.driven_doors_open(id)))||game.car.door.is_some_and(|d|d[2]+d[3]>0.02)){
                controls=Controls{throttle:0.,handbrake:true,..controls};
            }
            if let Some(police)=self.wanted.police_mut(){
                let owner=physics.owner.as_mut().context("same Police player prefix owner")?;
                if !police.player_prefix(physics.scene.checked_mut()?,owner,game,&mut self.runtime.traffic,&mut self.crowd,&mut self.people,&self.roads,&self.coverage,&mvp.world.index,&self.ids,&assets.police.tracks,world,scope,progress,random,&mut self.police_prefix,&mut self.police_frozen,recovery)?{
                    self.wait=Some("actual_police_player_arrival");return Ok(false);
                }
                let mut clock=progress.clock;clock.advance(1./60.);scope.clock=clock.t;
                self.control.as_mut().unwrap().0=scope;
                if self.police_frozen{controls=Controls{handbrake:true,..Default::default()};}
            }
            {
                let owner = physics
                    .owner
                    .as_ref()
                    .context("same driver preparation owner")?;
                if !self.prepare_driver(owner, mvp, assets, game, world, scope.wardrobe, random)? {
                    return Ok(false);
                }
            }
            if game.boarding.direct_driver() && !self.take.cancelling() {
                let owner=physics.owner.as_mut().context("direct driver owner")?;
                let (id,_) = self.take.publish(&mut self.crowd,world,&mut||random.draw())?
                    .context("direct driver release")?;
                self.finish_driver(owner,game,world,random,id)?;
                ensure!(game.seat_after_driver_release(),"direct seat changed");
                owner.player.reconcile_boarding(game,&mut owner.motion)
                    .map_err(|e|anyhow::anyhow!("direct seat: {e:?}"))?;
            }
            if self.take.cancelling() {
                let owner = physics
                    .owner
                    .as_mut()
                    .context("same driver cancellation owner")?;
                let mut published = None;
                game.cancel_boarding_with_driver(|_| {
                    match self
                        .take
                        .publish(&mut self.crowd, world, &mut || random.draw())
                    {
                        Ok(Some((id, shared))) => {
                            published = Some(Ok(id));
                            shared
                        }
                        Ok(None)=>false,
                        Err(e) => {
                            published = Some(Err(e));
                            false
                        }
                    }
                });
                if let Some(id) = published {
                    self.finish_driver(owner, game, world, random, id?)?;
                }
                owner
                    .player
                    .reconcile_boarding(game, &mut owner.motion)
                    .map_err(|e| anyhow::anyhow!("same cancelled return: {e:?}"))?;
            }
            if !self.prepare(physics, mvp, game, world)? {
                return Ok(false);
            }
            let owner = physics
                .owner
                .as_mut()
                .context("same actual player/motion owner")?;
            owner
                .player
                .prepare_boarding_step(game, &owner.motion)
                .map_err(|e| anyhow::anyhow!("actual boarding preparation: {e:?}"))?;
            {
                let scripted=self.wanted.police().is_some_and(|p|p.arrest.scripted())||self.buses.as_ref().is_some_and(|b|b.active());
                let (mut finite, owned) = self.plan.borrow(
                    &mut self.runtime.traffic,
                    &mut owner.motion,
                    self.wanted.police_mut().map(|p|&mut *p.owner),
                    world,
                    owner.id,
                )?;
                let mut published = None;
                crate::van::solve_with_player_policy(
                    physics.scene.checked_mut()?,
                    game,
                    world,
                    &mut owner.player,
                    owned,
                    &physics.input,
                    controls,
                    road,
                    self.epoch,
                    &mut finite,
                    scripted,
                    |_| {
                        if !self.take.active() {
                            return false;
                        }
                        match self
                            .take
                            .publish(&mut self.crowd, world, &mut || random.draw())
                        {
                            Ok(Some((id, shared))) => {
                                published = Some(Ok(id));
                                shared
                            }
                            Ok(None)=>false,
                            Err(e) => {
                                published = Some(Err(e));
                                false
                            }
                        }
                    },
                )?;
                drop(finite);
                if let Some(id) = published {
                    self.finish_driver(owner, game, world, random, id?)?;
                }
            }
            let stamp = physics
                .scene
                .r2_contacts_stamp()
                .map_err(|e| anyhow::anyhow!("sole solved city stamp: {e:?}"))?;
            self.runtime
                .traffic
                .install_r2_movers(stamp.0, stamp.1, self.plan.plan.ids())?;
            if let Some(police)=self.wanted.police_mut(){police.owner.install_source_r2_movers(stamp.0,stamp.1,&|id|self.plan.plan.contains(id))?;}
            let records = physics.scene.r2_contacts().filter_map(|c| {
                if let sop_physics::actors::Key::Car(Some(other)) = c.key {
                    Some(Some(motion::CarContact {
                        source: c.source.map_or(Key::Foreground, Key::City),
                        other: Key::City(other),
                        response: if c.already_solved {
                            motion::ExternalResponse::AlreadySolved
                        } else {
                            motion::ExternalResponse::LegacyRelay
                        },
                        contact: sop_core::driving::body_contact::Contact {
                            hit: c.closing_speed,
                            point: [c.point[0], -c.point[2]],
                            normal: [c.normal[0], -c.normal[2]],
                            impulse: true,
                        },
                        impulse: [c.impulse[0], -c.impulse[2]],
                        incoming_velocity: [c.hatch_velocity[0], -c.hatch_velocity[2]],
                        other_velocity: [c.other_velocity[0], -c.other_velocity[2]],
                    }))
                } else {
                    None
                }
            });
            owner
                .motion
                .queue_car_contacts_iter(stamp.0, stamp.1, records)
                .map_err(|e| anyhow::anyhow!("actual solved city contacts: {e:?}"))?;
            self.at = if game.driving {
                [game.car.x, game.car.y]
            } else {
                [game.walker.x, game.walker.y]
            };
            self.pending = Some(Pending {
                scope,
                population: None,
                population_frame:None,
                contacts: false,
                vehicle_contacts:false,player_prepared:false,
                updated: false,
                started: false,
                loose:false,police:false,inspector:false,
                traffic,
            });
        }
        if !self.pending.as_ref().expect("actual solved player tail").player_prepared{
            let owner=physics.owner.as_mut().context("same post-solve player owner")?;
            if let Some(fall)=owner.player.controller_fall(game)&&!finish_cycle_exit(owner,game,world,sop_app::road_player::ExitCause::ControllerFall(fall),&mut self.player_exit_support,recovery,progress,&mut self.wanted,random)?{self.wait=Some("actual_cycle_fall_exit_support");return Ok(false);}
            self.at=if game.driving{[game.car.x,game.car.y]}else{[game.walker.x,game.walker.y]};
            let landing=std::mem::take(&mut game.player_outcomes.hurt_points);
            crate::recovery::hurt_city(recovery,game,progress,landing,&mut self.wanted,&mut||random.draw())?;
            self.pending.as_mut().unwrap().player_prepared=true;
        }
        if !self
            .pending
            .as_ref()
            .expect("actual solved continuation")
            .started
        {
            let scope = self
                .pending
                .as_ref()
                .expect("actual solved continuation")
                .scope;
            if self.roads.missing(&self.coverage, self.at)?.is_some() {
                self.wait = Some("actual_post_solve_source_streets");
                return Ok(false);
            }
            if !self.pending.as_ref().unwrap().loose{
            if self.wanted.police().is_none(){self.update_wanted(game, world, random)?;}
            self.runtime.traffic.set_signal_time(scope.clock)?;
            self.crowd.prepare_frame(world)?;
            let owner=physics.owner.as_mut().context("same pre-Police Source motion owner")?;
            owner.motion.advance_loose_guarded(world,1./60.,false).map_err(|e|anyhow::anyhow!("same loose Source phase: {e:?}"))?;
            owner.player.advance_parked(game,world,1./60.).map_err(|e|anyhow::anyhow!("same parked Source phase: {e:?}"))?;
            self.pending.as_mut().unwrap().loose=true;
            }
            if !self.pending.as_ref().unwrap().police{
                if let Some(police)=self.wanted.police_mut(){
                    let owner=physics.owner.as_mut().context("same Police Source owner")?;
                    if !police.update(physics.scene.checked_mut()?,owner,game,&mut self.runtime.traffic,&mut self.crowd,&mut self.people,&self.bridge,&self.roads,&self.coverage,&mvp.world.index,&self.ids,&assets.police.tracks,&mvp.avatar,&assets.cycles.figures,renderer,world,scope,road,progress,random,audio,recovery,self.buses.as_deref_mut())?{
                        self.wait=Some("actual_source_police");return Ok(false);
                    }
                }
                self.pending.as_mut().unwrap().police=true;
            }
            if !self.pending.as_ref().unwrap().inspector{
                if let Some(police)=self.wanted.police_mut(){
                    let owner=physics.owner.as_mut().context("same Inspector Source owner")?;
                    if let Some(inspector)=police.inspector.as_deref().filter(|i|i.core.phase!=sop_core::inspector::Phase::Off){
                        let point=if game.driving{[game.car.x,game.car.y]}else{[game.walker.x,game.walker.y]};
                        let heading=if game.driving{game.car.h}else{game.walker.h};
                        let mut missing=inspector.core.person.as_ref().map(|p|p.point).filter(|p|!world.ready(p[0],p[1]));
                        if inspector.core.person.is_none(){for side in [0.,1.,-1.]{let angle=heading+side*std::f64::consts::FRAC_PI_2;let d=if side==0.{0.}else{1.5};let p=[point[0]+angle.cos()*d,point[1]+angle.sin()*d];if !world.ready(p[0],p[1]){missing=Some(p);break;}}}
                        if let Some(p)=missing{self.people_support=Some([[p[0]-8.,p[1]-8.],[p[0]+8.,p[1]+8.]]);self.wait=Some("actual_source_inspector_support");return Ok(false);}
                    }
                    police.inspector_step(owner,game,&self.runtime.traffic,&self.crowd,&self.roads,&self.coverage,&mvp.world.index,&self.ids,&assets.police.tracks,&mvp.avatar,&assets.cycles.figures,world,scope,progress,random,1./60.,false,self.buses.as_ref().is_some_and(|b|b.active()),false)?;
                }
                self.pending.as_mut().unwrap().inspector=true;
            }
            let edges = self.roads.candidates(&self.coverage, self.at)?;
            let owner = physics
                .owner
                .as_mut()
                .context("same post-solve Source body owner")?;
            let mut offscreen = |x: f64, y: f64| {
                (x - scope.camera.eye[0]).hypot(y + scope.camera.eye[2]) > scope.radius
            };
            let controlled_id=owner.player.city_id();
            let mut base=owner.player.bodies(game);
            let mut bodies=crate::native_police::Bodies::optional(&mut base,self.wanted.police_mut().map(|p|&mut *p.owner))?;
            let mut frame = shared::Frame {
                game: bodies.game(),
                dt: 1. / 60.,
                clock: scope.clock,
                density,
                edges: shared::Candidates::Ready(&edges.values),
                offscreen: &mut offscreen,
                profile: shared::Profile::NativeKnownActors,
            };
            self.crowd.gather_traffic_people(world, &self.runtime.traffic);
            let mut deferred = self.bridge.step_traffic_owned_deferred(
                &self.roads.drive,
                world,
                &mut self.runtime.traffic,
                &owner.motion,
                &bodies,
                &mut frame,
                self.crowd.pre_traffic(),
                &mut || random.draw(),
                admission,
                &mut ready,
            )?;
            let receipt = deferred.receipt();

            if let Some(bus)=self.buses.as_mut(){
                bus.owner.remember_runs(&self.runtime.traffic);
                crate::native_bus_passenger::follow_seat(&bus.owner,&self.runtime.traffic,bodies.game_mut(),world)?;
                if receipt.updated{
                    bus.waiting.discover_bus_only(self.epoch.try_into()?,[scope.camera.eye[0],-scope.camera.eye[2]],&bus.stops.stops,&bus.owner.assets.service.routes)?;
                    bus.waiting.observe_buses(&self.runtime.traffic);
                    let id=controlled_id;
                    let line=id.and_then(|id|bus.owner.route_of(id)).map(|i|&bus.owner.assets.service.lines[i]);
                    let protected=self.crowd.waiting_protected(self.runtime.traffic.mounted_riders()+owner.motion.mounted_riders(),true);
                    let game=bodies.game_mut();
                    let driven=id.filter(|_|sop_core::traffic::CityVehicle::supported_bus_body(&game.car)).map(|id|(id,&mut game.car,game.driving,line.map_or("",|l|l.reference.as_str()),line.map_or("",|l|l.destination.as_str())));
                    bus.waiting.update_prepared(1./60.,scope.clock,world,&self.roads.walk,&mut self.crowd,&mut self.runtime.traffic,driven,&mut|x,y|Ok(field.at(x,y,|_,_|sop_world::ambience_spatial::Beyond::CheckedSourceAbsent)?),scope.wardrobe,protected,&mut||random.draw(),&mut offscreen,&mut|p|assets.person(mvp,p),&mut|_|{})?;
                    if let Some(id)=bus.waiting.take_closed_bus(){
                        if let Some(v)=owner.motion.vehicle_mut(id){v.car.passenger_doors(false);}
                        if let Some(v)=self.runtime.traffic.vehicle_mut(id){v.car.passenger_doors(false);}
                    }
                }
            }
            self.crowd.update_owned_before_contacts(
                &self.roads.walk,
                Some(&|edge|super::people::pull(field,edge)),
                None,
                world,
                &bodies,
                &self.runtime.traffic,
                &owner.motion,
                1. / 60.,
                receipt.updated,
                if mvp.detailed_avatar.is_some() {
                    1.
                } else {
                    1.35
                },
                false,
                &mut || random.draw(),
                &mut |x, y| !offscreen(x, y),
            )?;
            let pending = self
                .pending
                .as_mut()
                .expect("actual solved-before-Source credit");
            pending.population = deferred.take_population();
            if pending.population.is_some(){
                // This head follows solve_with_player_policy above. Contacts
                // still belong to THIS exact Scene step, while Source Motion
                // is active until the next real collision/standing tail.
                let stamp=physics.scene.r2_contacts_stamp().map_err(|e|anyhow::anyhow!("Population retained physical contact step: {e:?}"))?;
                ensure!(stamp.0==pending.scope.epoch&&physics.scene.r2_pending_contacts(),"Population actual post-solve contact authority");
                let source=owner.motion.retain_source_frame(self.epoch.try_into()?).map_err(|e|anyhow::anyhow!("Population retained Source frame: {e:?}"))?;
                pending.population_frame=Some(PopulationFrame{source,physical_sequence:stamp.1});
            }
            pending.updated = receipt.updated;
            pending.started = true;
        }
        let pending = self.pending.as_mut().expect("actual solved continuation");
        ensure!(
            pending.scope.epoch == physics.epoch && physics.scene.r2_pending_contacts(),
            "actual held solved city phase"
        );
        let scope = pending.scope;
        let owner = physics
            .owner
            .as_mut()
            .context("same held city player owner")?;
        if !pending.contacts {
            let mut person_ready = |p: &sop_core::crowd::Person| assets.person(mvp, p);
            let mut draw = || random.draw();
            let mut inputs = crate::native_motion_bridge::cycles::Inputs {
                crash: None,
                crowd: &mut self.crowd,
                graph: &self.roads.walk,
                wardrobe: scope.wardrobe,
                random: &mut draw,
                ready: &mut person_ready,
            };
            if !pending.vehicle_contacts{
            let police=self.wanted.police_mut().context("same Police vehicle contacts owner")?;
            let environment=crate::police::Environment{world,index:&mvp.world.index,coverage:&self.coverage,ids:&self.ids,scene:None,scope:None,signals:&police.signals,tracks:&assets.police.tracks,camera:scope.camera,radius:scope.radius,clock:scope.clock};
            let mut base=owner.player.bodies(game);
            let mut bodies=crate::native_police::Bodies::new(&mut base,&mut police.owner)?;
            match self.bridge.collide_owned_with_contacts(
                &mut owner.motion,
                &mut self.runtime.traffic,
                &mut bodies,
                world,
                Some((&mut self.contacts, &mut inputs)),
                |_, _, _, _| Ok(()),
                |input,host,traffic,motion,notice|{
                    let input=input.ok_or(crate::native_motion_bridge::Error::BeforeContacts)?;
                    crate::native_police::PairInput{environment:&environment,navigation:&self.roads,coverage:&self.coverage,crowd:input.crowd,random:input.random,dim:scope.dim}
                        .apply(host,traffic,motion,notice).map_err(|_|crate::native_motion_bridge::Error::BeforeContacts)
                },
            ) {
                Ok(()) => {}
                Err(crate::native_motion_bridge::Error::Held) => {
                    self.wait = Some("actual_contact_source_readiness");
                    return Ok(false);
                }
                Err(e) => return Err(e.into()),
            }
                pending.vehicle_contacts=true;
            }
            if owner.player.contact_throw_required(game)&&!finish_cycle_exit(owner,game,world,sop_app::road_player::ExitCause::ContactThrow,&mut self.player_exit_support,recovery,progress,&mut self.wanted,random)?{self.wait=Some("actual_cycle_contact_exit_support");return Ok(false);}
            let stamp = physics
                .scene
                .r2_contacts_stamp()
                .map_err(|e| anyhow::anyhow!("actual person effect stamp: {e:?}"))?;
            let impact = crate::native_rigid_person_effects::apply(
                stamp,
                || physics.scene.r2_contacts(),
                Some(&mut self.crowd),
                Some(&self.runtime.traffic),
                game,
                &mut || random.draw(),
            )?;
            if let Some(hit)=impact {crate::recovery::hurt_city(recovery,game,progress,hit.damage(),&mut self.wanted,&mut||random.draw())?;}
            {
                let police=self.wanted.police_mut().context("same Police person contacts owner")?;
                let environment=crate::police::Environment{world,index:&mvp.world.index,coverage:&self.coverage,ids:&self.ids,scene:None,scope:None,signals:&police.signals,tracks:&assets.police.tracks,camera:scope.camera,radius:scope.radius,clock:scope.clock};
                let mut base=owner.player.bodies(game);
                let mut bodies=crate::native_police::Bodies::new(&mut base,&mut police.owner)?;
                let mut contact_owner=crate::native_police::ContactOwner{inspector:police.inspector.as_deref_mut(),bodies:&mut bodies,environment:&environment,traffic:&self.runtime.traffic,navigation:&self.roads,coverage:&self.coverage,dim:scope.dim};
                crate::native_police::rigid_effects::apply(stamp,||physics.scene.r2_contacts(),&mut contact_owner,&mut self.people,&self.crowd,&owner.motion,world,&mut||random.draw())?;
                self.people.step_owner(&mut self.crowd,&mut contact_owner,&self.runtime.traffic,&owner.motion,world,1./60.,pending.updated,&mut||random.draw())?;
            }
            if let Some(hit)=impact {
                self.people.event(sop_app::road_people::Event::Shake{amount:0.6})?;
                self.people.event(hit.crash())?;
            }
            // These are the shared semantic contacts delivered by this exact
            // once-only Source contact phase, before it is sealed complete.
            for event in self.people.events(){if let sop_app::road_people::Event::PlayerHurt{points}=*event{crate::recovery::hurt_city(recovery,game,progress,points,&mut self.wanted,&mut||random.draw())?;}}
            pending.contacts = true;
        }
        if let Some(population) = pending.population.take() {
            let edges = self.roads.candidates(&self.coverage, self.at)?;
            let mut offscreen = |x: f64, y: f64| {
                (x - scope.camera.eye[0]).hypot(y + scope.camera.eye[2]) > scope.radius
            };
            let mut frame = shared::Frame {
                game,
                dt: 1. / 60.,
                clock: scope.clock,
                density,
                edges: shared::Candidates::Ready(&edges.values),
                offscreen: &mut offscreen,
                profile: shared::Profile::NativeKnownActors,
            };
            let mut people_error = None;
            let mut life_error = None;
            let mut original_retirement = None;
            let mut bus_error=None;
            let has_buses=self.buses.is_some();
            let mut refill=|t:&mut sop_core::traffic::Traffic,rng:&mut dyn FnMut()->f64,avoid:&mut dyn FnMut(f64,f64)->bool,protected:usize|{
                self.buses.as_mut().expect("actual scheduled bus owner").owner.refill(t,&self.roads,&self.coverage,world,renderer,&edges.values,rng,avoid,protected)
                    .map_err(|error|{bus_error=Some(error);sop_core::network::NetworkError::Invalid("actual Source bus refill")})
            };
            let physical=physics.scene.r2_contacts_stamp().map_err(|e|anyhow::anyhow!("Source life physical scope: {e:?}"))?;
            let rest = self.bridge.finish_population_polling(
                &mut self.runtime.traffic,
                &mut owner.motion,
                population,
                &self.roads.drive,
                world,
                &mut frame,
                &mut || random.draw(),
                admission,
                &mut ready,
                |life,draw,motion,actual,bridge|{
                    match physics.scene.checked_mut().and_then(|scene|life::run(life,actual,motion,bridge,&owner.player,game,scene,self.epoch,scope.camera,scope.radius)){
                        Ok(Some(proof))=>{original_retirement=Some(proof);return Ok(false);},
                        Ok(None)=>{},
                        Err(error)=>{life_error=Some(error);return Err(sop_core::network::NetworkError::Invalid("actual Source loose-car maintenance"));}
                    }
                    people::scatter(&mut self.crowd,&self.roads,&self.coverage,field,self.at,world,scope.camera,scope.radius,scope.wardrobe,true,draw,&mut|p|assets.person(mvp,p)).map_err(|error|{people_error=Some(error);sop_core::network::NetworkError::Invalid("actual Source pedestrian life")})
                },
                has_buses.then_some(&mut refill as &mut shared::BusRefillFn<'_>),
                &mut |v| {
                    drop(v);
                    Ok(())
                },
                |_,_,_,_,_,_|Ok(true),
            ).map_err(|error|life_error.or(people_error).or(bus_error).map_or_else(||anyhow::Error::from(error),|error|error.context("actual Source city life")))?;
            let original_boundary=original_retirement.is_some();
            if let Some(proof)=original_retirement.as_ref(){
                match owner.player.source_original_retirement_current(self.epoch,game,proof){
                    Ok(())=>{
                        ensure!(physics.scene.r2_contacts_stamp().map_err(|e|anyhow::anyhow!("Source Original physical scope: {e:?}"))?==physical,"stale Source Original physical step");
                        physics.scene.checked_mut()?.retire_r2_car(self.epoch,None).map_err(|e|anyhow::anyhow!("Source Original body retirement: {e:?}"))?;
                        let proof=owner.player.retire_source_original(self.epoch,game,&mut original_retirement).map_err(|e|anyhow::anyhow!("Source Original splice: {e:?}"))?;
                        self.runtime.traffic.mark_source_original_retired(self.epoch,&proof)?;
                    }
                    Err(crate::native_player_vehicle::Error::InvalidGame)=>{},
                    Err(e)=>anyhow::bail!("Source Original current owner: {e:?}"),
                }
            }
            if let Some(population) = rest {
                pending.population = Some(population);
                self.wait = Some(if original_boundary{"actual_source_loose_original_retirement"}else{"actual_source_population"});
                return Ok(false);
            }
        }
        {
            let props = physics
                .scene.checked_mut()?
                .take_r2_prop_impacts(self.epoch)
                .map_err(|e| anyhow::anyhow!("actual city prop effects: {e:?}"))?;
            ensure!(
                props.records().next().is_none(),
                "actual additional prop effect consumer required"
            );
        }
        // The same finite NPC body can hit a wall even when the controlled
        // Hatch has no contact. Consume its genuine notices once before ACK;
        // the complete temporary batch was funded when this City was created.
        let npcs = physics.scene.checked_mut()?.take_r2_npc_prop_impacts(self.epoch)
            .map_err(|e| anyhow::anyhow!("actual city NPC impacts: {e:?}"))?;
        let stamp = physics.scene.r2_contacts_stamp()
            .map_err(|e| anyhow::anyhow!("actual city NPC stamp: {e:?}"))?;
        ensure!(npcs.epoch() == stamp.0 && npcs.sequence() == stamp.1, "actual city NPC notice owner");
        let key = owner.id.map_or(audio.hatch_key(), |id| id.encoded());
        audio.npc_impacts(&npcs, crate::audio::Audio::listener(game, key, Some(scope.camera)))?;
        drop(npcs);
        physics
            .scene.checked_mut()?
            .acknowledge_r2(self.epoch)
            .map_err(|e| anyhow::anyhow!("actual city acknowledge: {e:?}"))?;
        owner
            .player
            .reconcile_boarding(game, &mut owner.motion)
            .map_err(|e| anyhow::anyhow!("actual city boarding reconcile: {e:?}"))?;
        owner
            .player
            .prepare_original(game, world)
            .map_err(|e| anyhow::anyhow!("actual Original publication: {e:?}"))?;
        self.contacts.refresh_poses()?;
        {
            let mut base=owner.player.bodies(game);
            let mut bodies=crate::native_police::Bodies::optional(&mut base,self.wanted.police_mut().map(|p|&mut *p.owner))?;
            self.bridge.refresh_poses_owned_with_cycles(&owner.motion,&mut self.runtime.traffic,&mut bodies,world,&mut self.contacts)?;
        }
        self.pending = None;
        self.wait = None;
        Ok(true)
    }
}

#[allow(clippy::too_many_arguments,reason="Actual linear cycle return followed by borrowed shared recovery/Police/Inspector and Source RNG") ]
fn finish_cycle_exit(owner:&mut crate::van::Owner,game:&mut Game,world:&impl Ground,cause:sop_app::road_player::ExitCause,support:&mut Option<[[f64;2];2]>,recovery:&mut crate::recovery::Recovery,progress:&mut sop_app::progress::Progress,law:&mut crate::police::Law,random:&mut SessionRandom)->Result<bool>{
    if let Some(at)=sop_app::road_player::exit_readiness(game,world).map_err(|e|anyhow::anyhow!("same actual cycle exit readiness: {e:?}"))?{*support=Some([[at[0]-8.,at[1]-8.],[at[0]+8.,at[1]+8.]]);return Ok(false);}
    *support=None;let mut outcome=owner.player.quick_exit(game,&mut owner.motion,world,cause).map_err(|e|anyhow::anyhow!("same actual cycle fall/throw return: {e:?}"))?;
    crate::recovery::hurt_city(recovery,game,progress,outcome.hurt_points,law,&mut||random.draw())?;
    if let Some([vx,vy])=outcome.knock_velocity.take(){game.walker.knock(vx,vy);}
    outcome.hurt_points=0.;owner.outcome=Some(outcome);Ok(true)
}

#[cfg(test)]
mod birth_credit_phase_tests{
    use super::*;
    fn held()->Pending{Pending{scope:Scope{epoch:1,clock:0.,camera:Camera{eye:[0.,2.,0.],target:[0.,0.,1.],up:[0.,1.,0.],fov:60.,near:0.1},radius:100.,wardrobe:Default::default(),foot_before:[0.,0.],dim:1.,guns:Default::default()},started:false,loose:true,police:false,inspector:false,population:None,population_frame:None,contacts:false,vehicle_contacts:false,player_prepared:true,updated:false,traffic:1.}}
    #[test]
    fn shape_credit_boundary_is_only_the_retained_pre_contact_police_phase(){
        assert!(held().sealed_police_birth());
        let changes:[fn(&mut Pending);8]=[|p|p.inspector=true,|p|p.started=true,|p|p.loose=false,|p|p.police=true,|p|p.contacts=true,|p|p.vehicle_contacts=true,|p|p.player_prepared=false,|p|p.updated=true];
        for change in changes{let mut p=held();change(&mut p);assert!(!p.sealed_police_birth());}
    }
}
