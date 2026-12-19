//! R2 keyed Original/owned-vehicle adaptation. No IO, clock, spawn, RNG or second world.
#[path="native_parked_contacts.rs"]
mod parked_contacts;
use crate::{
    App, GroundView,
    native_motion::Key,
    native_physics::actors::{Inputs, Key as ActorKey, Primitive, Snapshot},
    native_physics_main::State,
    native_player_vehicle::NativePlayerVehicle,
};
use anyhow::{Context, Result, ensure};
use sop_core::{
    driving::{Car, Controls},
    play::{Game, Ground, PlayOptions, native_car},
    presentation::car_transform,
};

// Diagnostic only. One host thread, one previous observation, no ticket ownership.
// (stage, ticket if applicable, work serial, last host wait, last cohort wait)
type ParkingObservation = (&'static str, Option<sop_world::streaming::Ticket>, Option<u64>, Option<&'static str>, Option<&'static str>);

fn parking_trace_enabled() -> bool {
    static ENABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLE.get_or_init(|| std::env::var("SOP_NATIVE_PARKING_TRACE").as_deref() == Ok("1"))
}

fn parking_transition(app: &App, now: Option<ParkingObservation>) {
    thread_local! {
        static LAST: std::cell::Cell<(u32, Option<ParkingObservation>, u16)> =
            const { std::cell::Cell::new((0, None, 0)) };
    }
    LAST.with(|last| {
        let (epoch, prior, count) = last.get();
        let prior = if epoch == app.scene_epoch { prior } else {
            last.set((app.scene_epoch, None, count));
            None
        };
        if count >= 256 || prior == now { return; }
        last.set((app.scene_epoch, now, count + 1));
        // None means both parking gates cleared. Later R2 gates can still hold.
        tracing::info!(epoch = app.scene_epoch, frame = app.frames,
            sequence = ?app.physics.scripted_sequence(), ordinal = count + 1,
            capped = (count == 255), before = ?prior, after = ?now,
            "r2_parking_transition");
    });
}

// Source main.ts applies the two contact axes independently after the board
// kick. Preserve its stencil and support, including the readiness boundary.
pub fn foot_recoil(game:&mut Game,world:&impl Ground,before:[f64;2],delta:[f64;2]){
    if delta==[0.;2] {return;}
    let w=&mut game.walker;
    let distance=(w.x-before[0]).hypot(w.y-before[1]);
    let view=game.walker_support.view(world);
    let point=unblocked_step([w.x,w.y],delta,world,|from,[x,y]|{
        view.walker_stencil(x,y)||w.fence_from(world,view.level==sop_core::support::ROOFTOP,from,[x,y],Some(view.height)).unwrap_or(true)
    });
    w.x=point[0];
    w.y=point[1];
    game.distance_walked+=(w.x-before[0]).hypot(w.y-before[1])-distance;
    game.walker_support.track(world,w.x,w.y);
}
fn unblocked_step(mut p:[f64;2],delta:[f64;2],view:&impl Ground,blocked:impl Fn([f64;2],[f64;2])->bool)->[f64;2]{
    for i in 0..2 {
        if delta[i]==0.{continue;}
        let mut next=p;
        next[i]+=delta[i];
        let [x,y]=next;
        if [[0.,0.],[0.3,0.],[-0.3,0.],[0.,0.3],[0.,-0.3]].iter().all(|d|view.ready(x+d[0],y+d[1]))
            && !blocked(p,next){p=next;}
    }
    p
}
#[test]
fn sweep_recoil_tests_each_axis_against_ready_foot_stencil(){
    struct Corner;
    impl Ground for Corner{
        fn ready(&self,x:f64,_:f64)->bool{x>=-0.35}
        fn solid(&self,x:f64,y:f64)->bool{x>0.35 && y>0.}
        fn height(&self,_:f64,_:f64)->f64{0.}
    }
    let blocked=|_:[f64;2],[x,y]:[f64;2]|sop_core::play::foot_blocked(&Corner,x,y);
    assert_eq!(unblocked_step([0.,0.],[-0.1,0.2],&Corner,blocked),[0.,0.2]);
    assert_eq!(unblocked_step([0.,0.],[0.1,0.2],&Corner,blocked),[0.1,0.]);
    assert_eq!(unblocked_step([0.,0.2],[0.1,0.2],&Corner,blocked),[0.,0.4]);
}

/// Borrows the one solve through the later Source tram contact phase. The
/// service's frozen circle centres/velocity must agree with all three sealed
/// rigid snapshots; neither a missing group nor an old epoch means no contact.
pub struct TramContacts<'a>(pub &'a State);
/// Sequential access to the SAME Scene while a Source pre-contact callback
/// updates an aircraft-shunted car before the later tram receipt consumer.
pub struct TramContactsCell<'a,'b>(pub &'a std::cell::RefCell<&'b mut State>);
impl crate::native_motion::trams::RigidContacts for TramContactsCell<'_,'_>{
    fn stamp(&self)->std::result::Result<(u64,u64),crate::native_motion::Error>{TramContacts(&self.0.borrow()).stamp()}
    fn covers(&self,epoch:u32,body:&crate::native_motion::trams::TramBody)->bool{TramContacts(&self.0.borrow()).covers(epoch,body)}
    fn shove_overlap(&self,epoch:u32,id:sop_core::trams::TramId,car:Key)->Option<sop_core::driving::body_contact::Contact>{
        TramContacts(&self.0.borrow()).shove_overlap(epoch,id,car)
    }
    fn contact(&self,epoch:u32,id:sop_core::trams::TramId,car:Key)->Option<sop_core::driving::body_contact::Contact>{TramContacts(&self.0.borrow()).contact(epoch,id,car)}
}
impl crate::native_motion::trams::RigidContacts for TramContacts<'_>{
    fn stamp(&self)->std::result::Result<(u64,u64),crate::native_motion::Error>{self.0.r2_contacts_stamp().map_err(|_|crate::native_motion::Error::Sequence)}
    fn covers(&self,epoch:u32,body:&crate::native_motion::trams::TramBody)->bool{
        self.0.r2_tram_covers(epoch,body.key.id(),std::array::from_fn(|i|body.circles[i*7+3]),body.velocity)
    }
    fn shove_overlap(&self,epoch:u32,id:sop_core::trams::TramId,car:Key)->Option<sop_core::driving::body_contact::Contact>{
        self.0.r2_tram_overlap(epoch,id,match car{Key::Foreground=>None,Key::City(id)=>Some(id)})
    }
    fn contact(&self,epoch:u32,id:sop_core::trams::TramId,car:Key)->Option<sop_core::driving::body_contact::Contact>{
        let source=match car{Key::Foreground=>None,Key::City(id)=>Some(id)};
        self.0.r2_contacts().filter(|c|c.source==source&&matches!(c.key,ActorKey::Tram(key) if key.epoch()==epoch&&key.id()==id))
            .reduce(|old,next|if next.closing_speed>old.closing_speed{next}else{old})
            .map(|c|sop_core::driving::body_contact::Contact{hit:c.closing_speed,point:[c.point[0],-c.point[2]],normal:[c.normal[0],-c.normal[2]],impulse:c.impulse.into_iter().any(|v|v!=0.)})
    }
}
pub fn tram_shoves(physics:&mut State,trams:Option<&crate::native_tram_service::State>,motion:&mut crate::native_motion::NativeMotion,host:&mut impl crate::native_motion::HostBodies,traffic:&mut crate::native_traffic::NativeTraffic)->Result<()>{
    for i in 0..motion.tram_events().len(){
        let event=&motion.tram_events()[i];if !event.rigid_shove{continue;}let key=event.car;
        let right=trams.and_then(|t|t.rigid_shove_right(&event.tram)).context("actual full-ID Source tram shove frame")?;
        let source=match key{Key::Foreground=>None,Key::City(id)=>Some(id)};
        let car=if host.body(key).is_some(){host.car_mut(key).context("actual tram shove hosted car")?}
            else if let Some(vehicle)=source.and_then(|id|motion.vehicle_mut(id)){&mut vehicle.car}
            else{&mut traffic.vehicle_mut(source.context("actual tram shove City ID")?).context("actual tram shove Traffic body")?.car};
        physics.r2_tram_shove(source,car,right)?;
    }Ok(())
}

pub(super) use crate::native_city_continuation::Prefix;

/// Whole actual playable tile owners, not sparse probes pretending to certify
/// an unready interior. Cold Source side preparation queries only these boxes.
fn ready_region(world:&GroundView<'_>,bounds:[[f64;2];2])->bool{
    if !bounds.iter().flatten().all(|v|v.is_finite())||(0..2).any(|a|bounds[0][a]>bounds[1][a]){return false;}
    match world{
        GroundView::Bounded(w)=>{
            let b=w.bounds;
            bounds[0][0]>b[0]+0.5&&bounds[0][1]>b[1]+0.5&&bounds[1][0]<b[2]-0.5&&bounds[1][1]<b[3]-0.5
                &&world.ready(bounds[0][0],bounds[0][1])&&world.ready(bounds[1][0],bounds[1][1])
        }
        GroundView::Stream(s)=>{
            let Some(lo)=s.coverage.at(bounds[0])else{return false;};
            let Some(hi)=s.coverage.at(bounds[1])else{return false;};
            if lo.cells_through(hi).unwrap_or(u64::MAX)>16{return false;}
            let index=s.index();
            for x in lo.0..=hi.0{for y in lo.1..=hi.1{
                let point=[f64::from(x)*index.tile-index.origin[0]+0.01,
                    f64::from(y)*index.tile-index.origin[1]+0.01];
                if s.coverage.at(point)!=Some(sop_world::streaming::TileId(x,y))||!s.cache.playable(sop_world::streaming::TileId(x,y)){return false;}
            }}
            true
        }
    }
}

pub(super) fn car_snapshot(key: Key, car: &Car, matrix: [[f64; 4]; 4], held: bool) -> Snapshot {
    Snapshot {
        key: ActorKey::Car(match key {
            Key::Foreground => None,
            Key::City(id) => Some(id),
        }),
        primitive: Primitive::car_chassis(car),
        matrix,
        velocity: if held { [0.; 3] } else { [car.vx, 0., -car.vy] },
        angular_velocity: if held { [0.; 3] } else { [0., car.w, 0.] },
        mass: car.mass(),
    }
}
/// Cold canonical animation envelope. Every retained VAT row is an endpoint
/// of native linear vertex interpolation/blending, so its convex AABB encloses
/// those blends too. Not a sampled-curve or skinned-exact collision claim.
pub use crate::native_physics::people_primitives::PeoplePrimitives;
impl App {
    fn prepare_walker_flight(&mut self)->Result<bool>{
        let w=&self.game.walker;
        let prefix=self.r2_prefix.context("flight retained fixed credit absent")?;
        if w.flight.is_none() && (self.game.driving || self.game.boarding.active()
            || self.play_options().external_walker_motion || w.down>0. || w.z<=0.45
            || !(w.jumping() || prefix.controls.jump)) {
            return Ok(true);
        }
        let canopy=self.gpu.as_ref().is_some_and(|g|g.renderer.canopy_prepared());
        if w.flight.is_some() && prefix.controls.jump && !canopy {
            self.physics.r2_consumer_wait(Some("actual_bailout_canopy_picture"));
            return Ok(false);
        }
        let mvp=self.mvp.as_ref().context("flight actual world absent")?;
        if self.r2_people.as_ref().is_none_or(|p|!p.owns(&mvp.avatar)){self.r2_people=Some(PeoplePrimitives::prepare(&mvp.avatar)?);}
        let primitive=self.r2_people.as_ref().unwrap().primitive(false,w.animation);
        let stream=self.streaming.as_ref().context("flight actual graph owner")?;
        let world=GroundView::new(&mvp.world,Some(stream));
        let request=crate::native_player_air_main::FlightRequest{epoch:self.scene_epoch,sequence:self.physics.r2_next_sequence()?,dt:prefix.dt,controls:prefix.controls,primitive,canopy};
        if !self.player_air.prepare_flight(&self.game,&world,&self.physics,stream.navigation.drive.budget(),request)? {
            if let Some(point)=self.player_air.demand(){self.physics.plan_player_air_source(u64::from(self.scene_epoch),[[point[0]-4.,point[1]-4.],[point[0]+4.,point[1]+4.]])?;}
            self.physics.r2_consumer_wait(Some("actual_bailout_source_or_static_cast"));
            return Ok(false);
        }
        Ok(true)
    }
    pub(super) fn prepare_r2_tick(&mut self) -> Result<bool> {
        let _cpu_phase = crate::native_cpu_phase("r2_prepare");
        let subphase = crate::native_cpu_phase("r2_prefix");
        if self.game.driving && self.game.car_support.level.is_some_and(|l|l>0)
            && let Some(stream)=&self.streaming
            && crate::native_bridge::owners(&stream.coverage,&self.game,stream.index().tile)?
                .any(|tile|stream.cache.resident(tile).is_none_or(|r|r.payload.is_none())){
            self.physics.r2_consumer_wait(Some("bridge_roof_support"));
            return Ok(false);
        }
        let trace = parking_trace_enabled();
        let mut reason = ("retire.refresh_sources", None);
        if !self.retire_parking_observed(trace.then_some(&mut reason))? {
            if trace { parking_transition(self, Some((reason.0, reason.1, None, None, None))); }
            let _held = crate::native_cpu_phase("parking_held_retire");
            self.physics.r2_consumer_wait(Some("actual_source_tile_parking"));
            return Ok(false);
        }
        let mut picture = false;
        if !self.poll_live_parking(trace.then_some(&mut picture))? {
            if trace {
                let (stage, ticket, serial) = if picture {
                    ("live.picture", None, None)
                } else if let Some(c) = self.parking.cold.as_deref() {
                    c.hold_observation()
                } else {
                    ("live.no_cohort", None, None)
                };
                let cohort_wait = if picture { None } else {
                    self.parking.cold.as_deref().and_then(|c| c.wait)
                };
                parking_transition(self, Some((stage, ticket, serial, self.parking.wait, cohort_wait)));
            }
            let _held = crate::native_cpu_phase("parking_held_live");
            self.physics.r2_consumer_wait(Some("actual_source_tile_parking"));
            return Ok(false);
        }
        if trace { parking_transition(self, None); }
        // Parked contacts need the full swept jump and descent on the first attempt.
        if !self.prepare_walker_flight()? || !self.prepare_parked_r2()?{return Ok(false);}
        if let Some((contacts,crowd))=self.cycle_contacts.as_mut().zip(self.city_crowd.as_mut()){
            contacts.cancel_external(crowd)?;
        }
        if let (Some(medical),Some((motion,_)))=(&mut self.medical.owner,&mut self.city_motion){medical.consume_retirements(&mut self.physics,motion,u64::from(self.scene_epoch))?;}
        if let (Some(fire),Some((motion,_)))=(&mut self.fire.owner,&mut self.city_motion){fire.consume_retirements(&mut self.physics,motion,u64::from(self.scene_epoch))?;}
        if let Some((motion,_))=&self.city_motion{
            self.player_vehicle.prepare_cabin_source_order(&self.game,motion)
                .map_err(|e|anyhow::anyhow!("R2 cabin Source order preflight: {e:?}"))?;
        }
        self.audio_events.r2_prop_preflight(u64::from(self.scene_epoch)).map_err(anyhow::Error::msg)?;
        self.physics.r2_consumer_wait(None);
        if let Some((motion,_))=&mut self.city_motion{motion.prepare_external_capacity().map_err(|e|anyhow::anyhow!("R2 cold receipt capacity: {e:?}"))?;}
        // Reuse the same charged heap bank through readiness retries and real
        // fixed ticks. A full-bank rail envelope never creates a giant stack
        // temporary or allocates another input array every step.
        let mut input=self.r2_input.take().unwrap_or_default();input.clear();
        input.driver_tuning(self.driving_tune.tune()).map_err(|e|anyhow::anyhow!("R2 driver tune {e:?}"))?;
        if let Some(ids)=&self.city_ids{
            if let Some(refuse)=&self.refuse.owner{ensure!(refuse.namespace().same_pool(ids),"R2 Refuse actual current namespace");}
            input.bind_city_namespace(ids).map_err(|e|anyhow::anyhow!("R2 actual city namespace: {e:?}"))?;
        }else if let Some(refuse)=&self.refuse.owner{input.bind_city_namespace(refuse.namespace()).map_err(|e|anyhow::anyhow!("R2 Refuse actual namespace: {e:?}"))?;}
        macro_rules! hold {
            ($why:expr) => {{
                self.physics.r2_consumer_wait(Some($why));
                self.r2_input=Some(input);
                return Ok(false);
            }};
        }
        if let Some(stream)=&self.streaming{
            if !stream.navigation.city_hold_ready(){hold!("actual_navigation_contact_prefix_capacity");}
            if self.contact_record.is_none(){
                let bytes=crate::native_city_continuation::contact_record_bytes();
                self.contact_record=match stream.navigation.drive.budget().reserve_memory(bytes){Ok(credit)=>Some(credit),Err(_)=>hold!("actual_contact_prefix_record_credit")};
            }
        }
        let road=self.play_options().road_conditions;
        ensure!([road.wet,road.snow,road.street_snow].into_iter().all(|v|v.is_finite()&&(0. ..=1.).contains(&v)),"R2 invalid actual road conditions");
        let mvp = self.mvp.as_ref().context("R2 actual world absent")?;
        let world = GroundView::new(&mvp.world, self.streaming.as_ref());
        if let Some(traffic)=&mut self.city_traffic&&let Some(point)=traffic.release_refuse_birth(&world,u64::from(self.scene_epoch),self.physics.r2_next_sequence()?)?{
            self.refuse.waits.borrow_mut().target=Some(point);hold!("actual_refuse_first_physical_support");
        }
        if let Some(traffic)=&mut self.city_traffic&&let Some(point)=traffic.release_police_birth(&world,u64::from(self.scene_epoch),self.physics.r2_next_sequence()?)?{
            if let Some(police)=&mut self.police.owner{police.shot_readiness(Some(point));}
            hold!("actual_police_patrol_first_physical_support");
        }
        if let Some(police)=&mut self.police.owner&&let Some(point)=police.release_source_births(&world,self.scene_epoch,self.physics.r2_next_sequence()?)?{
            police.shot_readiness(Some(point));hold!("actual_police_first_physical_support");
        }

        if self.r2_people.as_ref().is_none_or(|p|!p.owns(&mvp.avatar)){self.r2_people=Some(PeoplePrimitives::prepare(&mvp.avatar)?);}
        // A constructor already drawn at the prior Source crowd phase can
        // await its real support/look while the next fixed prefix is held.
        // Park that exact, ready constructor before reserving ejections;
        // tick_city restores it and publishes birth at the original phase.
        // No ID, actor/contact or new constructor is published here.
        if self.gpu.as_ref().is_some_and(|g|g.renderer.city_avatars_ready())
            && let (Some(crowd),Some(view))=(&mut self.city_crowd,&self.crowd_visuals)
        {
            let extra=self.gpu.as_ref().is_some_and(|g|g.renderer.simple_people_ready()&&g.renderer.simple_people_owns(&mvp.avatar));
            crowd.prepare_r2_pending(&world,&mut|p|view.ready_person(p)||extra&&(
                self.cycle_visuals.as_ref().is_some_and(|v|v.assets.supports(&mvp.avatar,p.appearance.look))
                ||self.people_visuals.as_ref().is_some_and(|v|v.assets.supports(&mvp.avatar,p.appearance.look))))?;
        }
        let source_at=self.player_vehicle.body(&self.game,Key::Foreground).map_or([self.game.walker.x,self.game.walker.y],|(c,_)|[c.x,c.y]);
        let source_owned=self.player_vehicle.city_id().and_then(|id|self.player_vehicle.body(&self.game,Key::City(id))).map_or(source_at,|(c,_)|[c.x,c.y]);
        // Source GetOut/approach cancellation has already returned the linear
        // lease to Motion. Relabel its SAME finite controller before responder
        // far-return or the next Plan; Game/clock/body state are not advanced.
        if let Some(id)=self.physics.r2_owned_id().filter(|_|self.player_vehicle.city_id().is_none()){
            let v=self.city_motion.as_ref().and_then(|m|m.0.vehicle(id)).context("R2 exited owner publication missing actual Motion lease")?;
            if !sop_core::play::native_car::ready(&v.car,&world,native_physics_dt()){hold!("actual_owned_handback_support");}
            let matrix=if v.car.physical.is_some(){crate::native_ridden_host::matrix(&v.car,&v.support,&world)?}else{match car_transform(&v.car,&v.support,&world){
                Ok(p)=>p.render_matrix_f64().to_cols_array_2d(),
                Err(sop_core::presentation::ExtractError::Unready)=>hold!("actual_owned_handback_support"),
                Err(e)=>anyhow::bail!("R2 exited owner pose: {e:?}"),
            }};
            if !self.physics.handback_r2_owned(u64::from(self.scene_epoch),id,&v.car,matrix)?{hold!("actual_owned_handback_capacity");}
        }
        let rider = if self.game.driving { source_owned } else { [self.game.walker.x, self.game.walker.y] };
        let player = self.player_air.current().map_or(rider, |(_, air)| air.point);
        let far = crate::native_ridden_host::far_returns(
            self.city_traffic.as_ref(), self.city_motion.as_ref().map(|m| &m.0),
            self.police.owner.as_ref(), self.medical.owner.as_deref(), self.fire.owner.as_deref(),
            [source_at, source_owned, rider].into_iter()
                .chain(self.player_air.flight_target())
                .chain(self.player_air.owner.iter().flat_map(|o| o.contact_centres(player))),
            self.physics.parked_prop_queries(u64::from(self.scene_epoch)),
        )?;
        crate::native_r2_police::return_far(&mut self.physics,self.police.owner.as_mut(),self.city_motion.as_mut().map(|m|&mut m.0),&far,&world,u64::from(self.scene_epoch))?;
        if let Some(medical)=self.medical.owner.as_deref_mut(){medical.return_far_r2(&mut self.physics,&far,&world,u64::from(self.scene_epoch))?;}
        if let Some(fire)=self.fire.owner.as_deref_mut(){fire.return_far_r2(&mut self.physics,&far,&world,u64::from(self.scene_epoch))?;}
        let original_body=self.player_vehicle.body(&self.game,Key::Foreground);
        let previous_owned=self.physics.r2_owned_id();
        let owned_id=self.player_vehicle.city_id().filter(|_|{
            // Cold source bodies and a validated existing Source Physical handoff
            // use the same prepared controller; readiness never drops the old solver.
            ((sop_core::traffic::CityVehicle::supported_player_four_wheel(&self.game.car)||self.player_vehicle.source_police_taken()&&sop_core::traffic::CityVehicle::supported_police_body(&self.game.car)||sop_core::traffic::CityVehicle::supported_bus_body(&self.game.car)||sop_core::traffic::CityVehicle::supported_heavy_road_body(&self.game.car)||sop_core::traffic::CityVehicle::supported_ambulance_body(&self.game.car)||sop_core::traffic::CityVehicle::supported_fire_body(&self.game.car))&&self.game.car.physical.as_ref().is_none_or(|p|p.handoff(&self.game.car).is_ok()))||matches!(self.game.car.kind(),sop_core::driving::VehicleKind::TwoWheel(_))
        }).or(previous_owned);
        let handback_id=previous_owned.filter(|id|Some(*id)!=owned_id);
        if owned_id.is_some()&&self.player_vehicle.city_id().is_some_and(|id|Some(id)!=owned_id){hold!("actual_second_owned_vehicle_unsupported");}
        let owned=if let Some(id)=owned_id{
            let (car,support)=self.player_vehicle.body(&self.game,Key::City(id)).or_else(||{
                self.city_motion.as_ref().and_then(|m|m.0.vehicle(id)).map(|v|(&v.car,&v.support))
            }).context("R2 actual owned vehicle lease disappeared")?;
            if !sop_core::play::native_car::ready(car,&world,native_physics_dt()){hold!("actual_owned_vehicle_support");}
            let pose=if car.physical.is_some(){crate::native_ridden_host::matrix(car,support,&world)?}else{match car_transform(car,support,&world){
                Ok(p)=>p.render_matrix_f64().to_cols_array_2d(),
                Err(sop_core::presentation::ExtractError::Unready)=>hold!("actual_owned_vehicle_support"),
                Err(e)=>anyhow::bail!("R2 actual owned vehicle pose: {e:?}"),
            }};
            Some((id,car,pose))
        }else{None};
        let original=if let Some((car,support))=original_body{Some((car,match car_transform(car,support,&world){
            Ok(p) => p.render_matrix_f64().to_cols_array_2d(),
            Err(sop_core::presentation::ExtractError::Unready) => hold!("actual_actor_support"),
            Err(e) => anyhow::bail!("R2 original pose: {e:?}"),
        }))}else{None};
        let matrix=if let Some((_,m))=original{m}else if let Some(matrix)=self.player_air_anchor(){matrix}else{match crate::native_physics_host::without_original_anchor(&self.player_vehicle,&self.game,&world)?{Some(m)=>m,None=>hold!("actual_walker_support")}};
        let at=[matrix[3][0],-matrix[3][2]];
        // The ordinary first Traffic phase cold-creates this owner after Game.
        // With no admitted cycle yet there is no effect consumer to require.
        // Every actual mounted proxy below still requires the complete owner.
        if self.cycle_consumers_requested() && self.cycle_contacts.as_ref().is_some_and(|c|c.fault().is_some()
            ||c.bags().iter().any(|b|!world.ready(b.x,b.y)||!world.height(b.x,b.y).is_finite())){
            hold!("actual_cycle_effect_frame_unavailable");
        }
        drop(subphase);
        let subphase = crate::native_cpu_phase("r2_inputs");
        // The parked Original, an owned car and the actual on-foot/riding
        // player may occupy three different places. Never use a stale Walker
        // location after returning to driving.
        let centres=[at,owned.map_or(at,|(_,c,_)|[c.x,c.y]),if self.game.driving{at}else{[self.game.walker.x,self.game.walker.y]}];
        let me=self.player_air.current().map_or(centres[2],|(_,s)|s.point);
        if let Some(proof)=self.r2_prefix.and_then(|p|p.support){
            let current=(proof.cpu_only()&&self.player_vehicle.city_id()==Some(proof.id)&&proof.matches_car(proof.id,&self.game.car,self.game.car_support.level))||crate::native_ridden_host::support_current(proof,self.city_traffic.as_ref(),self.city_motion.as_ref().map(|m|&m.0),self.police.owner.as_ref(),self.medical.owner.as_deref(),self.fire.owner.as_deref());
            if proof.cpu_only()&&!current{if let Some(prefix)=self.r2_prefix.as_mut(){prefix.support=None;}}
            else{ensure!(current,"R2 held finite admission body changed");}
        }
        // A satisfied CPU query request still owns its accepted floors until
        // the whole preflight/Source prefix finishes, not merely this guard.
        if let Some(prefix)=self.r2_prefix.as_mut()&&prefix.support.is_some_and(|p|!p.cpu_only()){prefix.support=None;}
        let mut admission_support=self.r2_prefix.and_then(|p|p.support).filter(|p|p.cpu_only());
        let ridden_plan=crate::native_ridden_host::Plan::prepare(self.city_traffic.as_ref(),self.city_motion.as_ref().map(|m|&m.0),self.police.owner.as_ref(),self.medical.owner.as_deref(),self.fire.owner.as_deref(),self.physics.r2_ridden_ids().chain(handback_id),owned_id,centres.into_iter().chain(self.player_air.flight_target()).chain(self.player_air.owner.iter().flat_map(|o|o.contact_centres(me))),[original.map(|(c,m)|(c,m[3][1])),owned.map(|(_,c,m)|(c,m[3][1]))],&world,&mut admission_support,self.physics.parked_prop_queries(u64::from(self.scene_epoch)));
        let mut ridden_plan = match ridden_plan {
            Ok(p) => p,
            Err(crate::native_ridden_host::AdmissionError::Fault(error)) => return Err(error),
            Err(crate::native_ridden_host::AdmissionError::Hold(reason)) => {
                if let Some(prefix) = self.r2_prefix.as_mut() { prefix.support = admission_support; }
                hold!(reason)
            }
        };
        if let (Some(traffic),Some(stream),Some(signals))=(&self.city_traffic,&self.streaming,&self.signal_head_placement) {
            ridden_plan.clear_signal_posts(traffic,&world,signals,|id|
                Ok(stream.signal_delta(u64::from(self.scene_epoch),&self.physics,id)?.is_some()))?;
        }
        let vehicle=|id|self.city_traffic.as_ref().and_then(|t|t.vehicle(id)).or_else(||self.city_motion.as_ref().and_then(|m|m.0.vehicle(id))).or_else(||self.police.owner.as_ref().and_then(|p|p.vehicle(id))).or_else(||self.medical.owner.as_deref().and_then(|m|m.vehicle(id))).or_else(||self.fire.owner.as_deref().and_then(|f|f.vehicle(id)));
        // Resolve all full IDs once while Traffic, Motion and responders
        // are immutably borrowed. Only the existence query sorts coordinates.
        let selected = ridden_plan.membership();
        let mut finite = [None;crate::native_ridden_host::CAPACITY];
        let mut peer_centres = [[0.;2];crate::native_ridden_host::CAPACITY];
        let mut peer_count=0;
        for (i,id) in ridden_plan.ids().enumerate() {
            let v=vehicle(id).with_context(||format!("R2 query vehicle owner absent: {id:?}"))?;
            finite[i]=Some(v);
            peer_centres[i]=[v.car.x,v.car.y];
            peer_count=i+1;
        }
        let peers = || finite[..peer_count].iter().flatten().copied();
        let car_proxy_relevant=|car:&sop_core::driving::Car,height:Option<f64>|->Result<bool>{
            // The late Source aircraft/car sensor consumes these same real
            // kinematic owners. Its 8m query must not disappear merely because
            // no finite car or prop is close to this aircraft.
            if self.player_air.owner.as_ref().is_some_and(|o|o.contact_centres(me).any(|p|(car.x-p[0]).abs()<=8.+car.dimensions().length&&(car.y-p[1]).abs()<=8.+car.dimensions().length)){return Ok(true);}
            if crate::native_physics::driver::proxy_relevant(car,height,
                original.into_iter().map(|(c,m)|(c,Some(m[3][1])))
                    .chain(owned.into_iter().map(|(_,c,m)|(c,Some(m[3][1]))))){return Ok(true);}
            for finite in peers() {
                if crate::native_physics::driver::contact_reachable(&finite.car,finite.support.height,car,height){return Ok(true);}
            }
            self.physics.r2_prop_proxy_relevant(u64::from(self.scene_epoch),car,height)
        };
        let peer_centres = &mut peer_centres[..peer_count];
        peer_centres.sort_unstable_by(|a,b| a[0].total_cmp(&b[0]));
        let ordered = peer_centres.iter().all(|p| p[0].is_finite());
        let near_peer = |x:f64,y:f64,v:f64| {
            let reach = 16.+v*native_physics_dt();
            let start = if ordered {peer_centres.partition_point(|p| x-p[0]>reach)} else {0};
            peer_centres[start..].iter().take_while(|p| !ordered || x-p[0]>=-reach)
                .any(|p| (x-p[0]).abs()<=reach && (y-p[1]).abs()<=reach)
        };
        let near = |x: f64, y: f64, v: f64| -> bool {
            centres.into_iter().chain(self.player_air.flight_target()).chain(self.player_air.owner.iter().flat_map(|o|o.contact_centres(me))).any(|at|
                (x-at[0]).abs()<=16.+v*native_physics_dt()&&(y-at[1]).abs()<=16.+v*native_physics_dt()) || near_peer(x,y,v)
        };
        // Source throws use the OTHER presolve contact-point velocity. Include
        // actual admitted peer/profile/angular bounds, not only Bike.vmax.
        let peer_speed=original.into_iter().map(|(c,_)|c).chain(owned.map(|(_,c,_)|c))
            .chain(self.city_traffic.iter().flat_map(|t|t.agents()).map(|a|&a.vehicle().car).filter(|c|near(c.x,c.y,c.speed())))
            .chain(self.city_motion.iter().flat_map(|m|m.0.loose()).map(|v|&v.vehicle().car).filter(|c|near(c.x,c.y,c.speed())))
            .map(|c|{let spin=c.external_motion.map_or(c.w.abs(),|m|glam::DVec3::from_array(m.angular_velocity).length());c.speed().max(c.vmax())+spin*c.dimensions().length}).fold(0.,f64::max);
        ensure!(peer_speed.is_finite(),"R2 actual incoming rider velocity bound");
        let _=peer_speed;
        if let Some(traffic) = &self.city_traffic {
            for a in traffic.agents() {
                let v = a.vehicle();
                if Some(v.id())!=owned_id&&(selected(v.id())||near(v.car.x, v.car.y, v.car.speed())) {
                    if !selected(v.id())&&!car_proxy_relevant(&v.car,v.support.height)?{continue;}
                    let held=traffic.actor_held(v.id());
                    if let Some(reason) = crate::native_physics::actors::legacy_car_consumer_with_riders(
                        &v.car, held, &world, self.cycle_consumers_requested(),
                    ).map_err(|e| {
                        // Keep the refused body before teardown. These pure checks do not
                        // re-query Ground or advance the retained Source prefix.
                        let car = &v.car;
                        anyhow::anyhow!(
                            "R2 car consumer: {e:?} id={:?} held={held} ridden={} body={:?} region={:?} speed={} car={car:?}",
                            v.id(), selected(v.id()),
                            sop_core::driving::body_contact::validate(car),
                            native_car::readiness_region(car, 0.05), car.speed(),
                        )
                    })? {
                        crate::native_ridden_host::consumer_support(v,reason,&mut admission_support)?;
                        if let Some(prefix)=self.r2_prefix.as_mut(){prefix.support=admission_support;}
                        hold!(reason);
                    }
                    if selected(v.id()){continue;}
                    let pose = if held { traffic.poses().iter().find(|p|p.id==v.id()).map(|p|p.transform)
                        .or_else(||self.city_motion.as_ref().and_then(|(_,b)|b.traffic_cycle_poses().iter().find(|p|p.id==v.id())).map(|p|p.transform))
                        .context("R2 held Traffic pose unavailable")?
                    }else{match car_transform(&v.car, &v.support, &world) {
                        Ok(p) => p,
                        Err(sop_core::presentation::ExtractError::Unready) => hold!("actual_legacy_actor_support"),
                        Err(e) => anyhow::bail!("R2 traffic primitive: {e:?}"),
                    }};
                    input
                        .push(car_snapshot(
                            Key::City(v.id()),
                            &v.car,
                            pose.render_matrix_f64().to_cols_array_2d(),
                            held,
                        ))
                        .map_err(|e| anyhow::anyhow!("R2 traffic capacity: {e:?}"))?;
                }
            }
        }
        if let Some((motion, _)) = &self.city_motion {
            for a in motion.loose() {
                let v = a.vehicle();
                if Some(v.id())!=owned_id && !selected(v.id()) && near(v.car.x, v.car.y, v.car.speed()) && car_proxy_relevant(&v.car,v.support.height)? {
                    if let Some(reason)=crate::native_physics::actors::legacy_car_consumer(&v.car,a.held(),&world).map_err(|e|anyhow::anyhow!("R2 loose consumer: {e:?}"))?{crate::native_ridden_host::consumer_support(v,reason,&mut admission_support)?;if let Some(prefix)=self.r2_prefix.as_mut(){prefix.support=admission_support;}hold!(reason);}
                    let pose = if a.held() {
                        a.retained_transform()
                            .context("R2 held loose pose unavailable")?
                    } else {
                        match car_transform(&v.car, &v.support, &world) {
                            Ok(p) => p,
                            Err(sop_core::presentation::ExtractError::Unready) => hold!("actual_legacy_actor_support"),
                            Err(e) => anyhow::bail!("R2 loose primitive: {e:?}"),
                        }
                    };
                    input
                        .push(car_snapshot(
                            Key::City(v.id()),
                            &v.car,
                            pose.render_matrix_f64().to_cols_array_2d(),
                            a.held(),
                        ))
                        .map_err(|e| anyhow::anyhow!("R2 loose capacity: {e:?}"))?;
                }
            }
        }
        if let Some(id) = self.player_vehicle.city_id()
            && Some(id)!=owned_id && near(self.game.car.x, self.game.car.y, self.game.car.speed()) && car_proxy_relevant(&self.game.car,self.game.car_support.height)? {
                if let Some(reason)=crate::native_physics::actors::legacy_car_consumer_with_riders(&self.game.car,self.game.car_held,&world,self.cycle_consumers_requested()).map_err(|e|anyhow::anyhow!("R2 hosted consumer: {e:?}"))?{
                    if matches!(reason,"actual_legacy_consumer_support"|"actual_legacy_consumer_swept_support"){admission_support=Some(crate::native_physics::driver::AdmissionSupport::legacy_consumer_car(id,&self.game.car,self.game.car_support.level).map_err(|e|anyhow::anyhow!("actual hosted support envelope: {e:?}"))?);}
                    if let Some(prefix)=self.r2_prefix.as_mut(){prefix.support=admission_support;}hold!(reason);
                }
                let pose = car_transform(&self.game.car, &self.game.car_support, &world)
                    .map_err(|e| anyhow::anyhow!("R2 hosted primitive: {e:?}"))?;
                input
                    .push(car_snapshot(
                        Key::City(id),
                        &self.game.car,
                        pose.render_matrix_f64().to_cols_array_2d(),
                        self.game.car_held,
                    ))
                    .map_err(|e| anyhow::anyhow!("R2 hosted capacity: {e:?}"))?;
        }
        drop(subphase);
        let subphase = crate::native_cpu_phase("r2_queries");
        // Actual retained Source Figure idle geometry provides vertical bounds;
        // the existing Native person contact radius is 0.3 map metres. This is
        // a conservative primitive, not skinned-mesh contact or body mass parity.
        if self
            .r2_people
            .as_ref()
            .is_none_or(|p| !p.owns(&mvp.avatar))
        {
            self.r2_people = Some(PeoplePrimitives::prepare(&mvp.avatar)?);
        }
        let people = self.r2_people.as_ref().unwrap();
        let walker_snapshot = if let Some(body)=self.player_air.flight_body(){Some(body)}else if !self.game.driving
            && !self.game.boarding.active()
            && !self.play_options().external_walker_motion
            && near(
                self.game.walker.x,
                self.game.walker.y,
                self.game.walker.vx.hypot(self.game.walker.vy),
            )
        {
            let w = &self.game.walker;
            let roof=self.person_contacts.as_ref().is_some_and(|p|p.owns_roof_perch(w.perch));
            if w.flight.is_some()||!w.perch.is_finite()||(w.perch.abs()>0.05&&!roof)||(w.base_scale-1.35).abs()>1e-8{hold!("actual_walker_unsupported_primitive");}
            let Some(support_height)=self.game.walker_support.height else{hold!("actual_walker_support");};
            let h=support_height+w.visual_offset();
            Some(Snapshot {
                    key: ActorKey::Walker,
                    primitive: people.primitive(w.down > 0., w.animation),
                    matrix: glam::DMat4::from_rotation_translation(
                        glam::DQuat::from_rotation_y(w.h),
                        glam::DVec3::new(w.x, h, -w.y),
                    )
                    .to_cols_array_2d(),
                    velocity: [w.vx, 0., -w.vy],
                    angular_velocity: [0.; 3],
                    mass: 0.,
                })
        } else { None };
        let epoch = u64::from(self.scene_epoch);
        self.physics.begin_r2_person_queries(epoch,&ridden_plan,original.is_some(),owned_id)?;
        if let Some((car,matrix))=original { self.physics.r2_person_query_cold_car(epoch,None,car,Some(matrix[3][1]))?; }
        if let Some((id,car,matrix))=owned { self.physics.r2_person_query_cold_car(epoch,Some(id),car,Some(matrix[3][1]))?; }
        for v in peers() {
            self.physics.r2_person_query_cold_car(epoch,Some(v.id()),&v.car,v.support.height)?;
        }
        for s in input.iter() { if let ActorKey::Car(Some(id))=s.key { let v=vehicle(id).context("R2 person query proxy owner absent")?;
            self.physics.r2_person_query_cold_car(epoch,Some(id),&v.car,Some(s.matrix[3][1]))?; } }
        if let Some(walker)=walker_snapshot.as_ref() { self.physics.r2_person_query_snapshot(epoch,walker)?; }
        let mut road_peers=0;let mut police_peers=0;let mut medical_peers=0;let mut fire_peers=0;let mut police_limit=crate::native_physics::actors::contact_capacity::POLICE_CARS;
        let proxies = input.iter().filter_map(|p|match p.key{ActorKey::Car(Some(id))=>Some(id),_=>None})
            .map(|id|vehicle(id).with_context(||format!("R2 local vehicle owner absent: {id:?}")));
        for v in proxies.chain(peers().map(Ok)) {
            let v=v?;
            let id=v.id();
            let car=&v.car;
            if crate::native_physics::ridden::police_profile(car){if let Some(p)=&self.police.owner{police_limit=p.r2_car_admission_limit(id)?;}police_peers+=1;}
            else if crate::native_medical::source_body(id,car){medical_peers+=1;}
            else if crate::native_fire::source_body(id,car){fire_peers+=1;}
            else{road_peers+=1;}
        }
        ensure!(road_peers<=crate::native_physics::actors::contact_capacity::ROAD_PEERS&&police_peers<=police_limit&&medical_peers<=crate::native_physics::actors::contact_capacity::MEDICAL_CARS&&fire_peers<=crate::native_physics::actors::contact_capacity::FIRE_CARS,"R2 local road/police/medical/fire peer envelope: road={road_peers}, police={police_peers}, medical={medical_peers}, fire={fire_peers}");
        if let Some(reason)=crate::native_r2_police::append(&mut self.police,&world,&mut input,&near,people,self.gpu.as_ref().map(|g|&g.renderer),&ridden_plan,&mut admission_support)?{if let Some(prefix)=self.r2_prefix.as_mut(){prefix.support=admission_support;}hold!(reason);}
        if let Some(m)=self.medical.owner.as_deref_mut()&&let Some(reason)=m.append_r2(&mut input,&ridden_plan,&near,&world,&mut admission_support)?{if let Some(prefix)=self.r2_prefix.as_mut(){prefix.support=admission_support;}hold!(reason);}
        if let Some(f)=self.fire.owner.as_deref_mut()&&let Some(reason)=f.append_r2(&mut input,&ridden_plan,&near,&world,&mut admission_support)?{if let Some(prefix)=self.r2_prefix.as_mut(){prefix.support=admission_support;}hold!(reason);}
        if let Some(refuse)=self.refuse.owner.as_deref_mut()&&let Some(reason)=refuse.append_r2(&mut input,&self.physics,epoch,&near,&world)?{hold!(reason);}
        let _r2_people=crate::native_cpu_phase("r2_people");
        if let Some((id,point))=self.r2_prefix.and_then(|p|p.person_floor) {
            let crowd=self.city_crowd.as_mut().context("retained pedestrian owner missing")?;
            if !crowd.retry_contact_floor(id,point,&world)? {hold!("actual_person_support");}
            self.r2_prefix.as_mut().unwrap().person_floor=None;
        }
        macro_rules! person_floor {
            ($id:expr,$p:expr) => {{
                self.r2_prefix.as_mut().context("pedestrian floor outside R2 prefix")?
                    .person_floor=Some(($id,[$p.x,$p.y]));
                hold!("actual_person_support");
            }};
        }
        if let Some(crowd) = &self.city_crowd {
            let query_limit=input.crowd_query_limit(ridden_plan.len());
            let mut civilian_proxies=0;
            for (id,p,held) in crowd.contact_people() {
                // Permanent Source map holes have logical people, no body.
                // Missing INSIDE indexed cells still takes the hold below.
                if crowd.source_point_absent([p.x,p.y]) { continue; }
                let Some(height)=p.support.height else {
                    let radius=match people.primitive(p.state==sop_core::crowd::State::Down,p.animation){
                        Primitive::Capsule{radius,..}|Primitive::Cylinder{radius,..}=>radius,Primitive::Box{half,offset}=>half[0].hypot(half[2])+offset[0].hypot(offset[2]),
                    }+p.vx.hypot(p.vy)*native_physics_dt();
                    if self.physics.r2_person_unknown_relevant(epoch,id,[p.x,p.y],radius)? {person_floor!(id,p);}
                    continue;
                };
                let candidate=Snapshot {
                    key:ActorKey::Person(id),
                    primitive:people.primitive(p.state==sop_core::crowd::State::Down,p.animation),
                    matrix:glam::DMat4::from_rotation_translation(glam::DQuat::from_rotation_y(p.heading),glam::DVec3::new(p.x,height+p.z,-p.y)).to_cols_array_2d(),
                    velocity:[p.vx,0.,-p.vy],angular_velocity:[0.;3],mass:0.,
                };
                if !self.physics.r2_person_proxy_relevant(epoch,&candidate)? {continue;}
                if held {person_floor!(id,p);}
                civilian_proxies+=1;
                if civilian_proxies>query_limit {hold!("actual_local_crowd_query_capacity");}
                input.push(candidate).map_err(|e|anyhow::anyhow!("R2 person capacity: {e:?}"))?;
            }
        }
        if let Some(walker) = walker_snapshot {
            let admitted=if self.player_air.flight_body().is_some(){input.push_flight(walker)}
                else if self.game.walker.down<=0. && self.game.walker.z<0.5 && !self.game.boarding.active(){
                    input.push_walking(walker)
                }else{input.push(walker)};
            admitted.map_err(|e|anyhow::anyhow!("R2 walker capacity: {e:?}"))?;
        }
        if self.options.funiculars {
            if self.gpu.as_ref().is_none_or(|g|self.funicular.prepared.as_ref().is_none_or(|p|!g.renderer.funicular_ready(p))){hold!("actual_funicular_picture_owner");}
            if let Some(reason)=self.funicular.prepare_physics(self.progress.clock.t,&world,&near,&mut input)?{hold!(reason);}
        }
        if self.options.trams{
            let Some(trams)=self.tram_service.owner.as_mut()else{hold!("actual_tram_runtime_owner");};
            if self.gpu.as_ref().is_none_or(|g|g.renderer.trams_admission(&trams.models).is_err()){hold!("actual_tram_picture_owner");}
            let rail_near=|x:f64,y:f64,v:f64|near(x,y,v)||self.physics.r2_prop_centres().any(|at|(x-at[0]).abs()<=16.+v*native_physics_dt()&&(y-at[1]).abs()<=16.+v*native_physics_dt());
            if let Some(reason)=trams.prepare_physics(self.progress.clock.t,&world,&rail_near,&mut input,ridden_plan.len())?{hold!(reason);}
        }
        drop(_r2_people);
        drop(subphase);
        let subphase = crate::native_cpu_phase("r2_pairs");
        let cars = input
            .iter()
            .filter(|p| matches!(p.key, ActorKey::Car(_)))
            .count();
        ensure!(cars+ridden_plan.len()<=crate::native_physics::actors::contact_capacity::CARS&&input.iter().count()+ridden_plan.len()<=crate::native_physics::actors::PROXY_CAPACITY,"R2 local combined actual actor envelope");
        let dynamic=usize::from(original.is_some())+usize::from(owned.is_some())+ridden_plan.len();
        let possible_pairs=usize::from(cars>0||dynamic>1);

        if let Some((id,car,_))=owned{
            // A genuine restored Hatch has its own paid formed-model binding;
            // it is deliberately excluded from the generic near-car bank.
            // An incomplete/stale dedicated owner must not fall through to it.
            let ready=self.gpu.as_ref().is_some_and(|g|if self.source_hatch.as_ref().is_some_and(|s|s.id()==id)||g.renderer.source_hatch_id()==Some(id){
                self.source_hatch.as_ref().is_some_and(|s|s.owns(self.scene_epoch,id)
                    &&mvp.formed_hatch.as_ref().is_some_and(|m|s.owns_model(m)&&m.supports_car(car)))
                    &&g.renderer.source_hatch_ready()&&g.renderer.source_hatch_id()==Some(id)
            }else if let sop_core::driving::VehicleKind::TwoWheel(kind)=car.kind(){self.cycle_visuals.as_ref().is_some_and(|s|s.assets.owns(&mvp.avatar)&&g.renderer.city_two_wheel_wheels_ready(&s.assets.bodies,kind))}else if sop_core::traffic::CityVehicle::supported_police_body(car){self.police.assets.as_ref().is_some_and(|a|g.renderer.police_cars_ready(&a.bodies))}else if sop_core::traffic::CityVehicle::supported_ambulance_body(car){self.medical.assets.as_ref().is_some_and(|a|g.renderer.ambulances_ready(&a.body))}else{self.near_traffic_source.as_ref().is_some_and(|s|g.renderer.check_near_city_source(s).is_ok())});
            if !ready{hold!("actual_owned_vehicle_picture");}
        }

        if possible_pairs > 0 {
            let Some((motion, bridge)) = &self.city_motion else {
                anyhow::bail!("R2 car contact owner absent");
            };
            // Actual sparse host capacity is checked after Scene bodies/proxy
            // admission below, before any Source credit or wheel update.
            ensure!(bridge.fault().is_none(), "R2 car bridge fault");
            if cars==0 {
                if self.city_traffic.as_ref().is_none_or(|t|!t.initialized()&&(!t.agents().is_empty()||!motion.initial_external_ready())){hold!("actual_initial_owned_pair_consumer");}
            }else{
            let Some(traffic) = self.city_traffic.as_ref() else {
                hold!("actual_car_consumer");
            };
            if !traffic.initialized()
                || !traffic.signal_status().ready
                || self.traffic_signals.source().is_none()
                || self
                    .gpu
                    .as_ref()
                    .is_none_or(|g| !g.renderer.city_cars_ready())
                || self.camera.is_none()
                || self.window.is_none()
            {
                hold!("actual_car_consumer");
            }
            let stream = self.streaming.as_ref().context("R2 graph source absent")?;
            let at = crate::native_traffic::population_point(&self.game, self.player_air.current().map(|(_,air)|air.point));
            stream.coverage.around(at, 330., &mut self.city_nearby)?;
            if stream.navigation.near(&self.city_nearby).is_err() {
                hold!("actual_car_graph");
            }
            }
        }
        if ridden_plan.ids().any(|id|self.city_traffic.as_ref().and_then(|t|t.vehicle(id)).or_else(||self.city_motion.as_ref().and_then(|m|m.0.vehicle(id))).is_some_and(|v|v.car.two_wheel().is_some()))&&self.cycle_visuals.as_ref().is_none_or(|v|self.gpu.as_ref().is_none_or(|g|!g.renderer.city_ridden_wheels_ready(&v.assets.bodies))){hold!("actual_ridden_wheel_picture");}
        if let Some(source)=self.standing_source.as_ref()
            && self.gpu.as_ref().is_none_or(|g|!g.renderer.standing_tree_owns(source)){
            hold!("actual_trunk_model_picture_owner");
        }
        let mut air_credit = None;
        if self.options.player_helicopters {
            if !self.player_air.hull_ready{hold!("actual_player_air_body_source");}
            if self.fire.fires.is_none()||self.fire.sources.is_none()||self.fire.particles.is_none(){hold!("actual_player_air_shared_effect_owners");}
            if self.gpu.as_ref().is_none_or(|g|!self.player_air.effects_ready(&g.renderer)){hold!("actual_player_air_shared_effects");}
            let Some(owner)=self.player_air.owner.as_deref_mut()else{hold!("actual_player_air_source_owner");};
            let prefix=self.r2_prefix.context("aircraft retained fixed credit absent")?;
            let ctl=prefix.controls;
            let turn=if let Some(aim)=ctl.aim&&let Some(key)=owner.occupied(){
                let heading=owner.vehicle(key).context("actual aircraft pilot owner")?.aircraft.snapshot().heading;
                (sop_core::network::turn_of(heading,aim.h)*1.2).clamp(-1.,1.)
            }else{ctl.steer};
            let controls=Some(sop_core::helicopter::Controls{movement:ctl.throttle,turn,up:ctl.handbrake,down:ctl.run});
            let geometry=self.physics.player_air_geometry_revision().context("aircraft actual static revision")?;
            let physics=&self.physics;
            let credit = crate::native_player_air::Credit{epoch:self.scene_epoch,sequence:physics.r2_next_sequence()?,geometry,dt:prefix.dt,controls};
            if !owner.prepare(credit,&world,
                |key,s|physics.player_air_relevant(key,s.point).map_err(|_|sop_core::helicopter::Error::Invalid),
                |key,from,to|physics.cast_player_air(key,from,to))? {
                if let Some(bounds)=owner.demand(){self.physics.plan_player_air_source(u64::from(self.scene_epoch),bounds)?;}
                hold!("actual_player_air_source_or_static_cast");
            }
            air_credit = Some(credit);
            for (key,before,after) in owner.requests(){
                input.push(crate::native_physics::Scene::player_air_query(key,before,after).map_err(|e|anyhow::anyhow!("actual aircraft query: {e:?}"))?).map_err(|e|anyhow::anyhow!("actual aircraft query capacity: {e:?}"))?;
            }
        }

        drop(subphase);
        let _subphase = crate::native_cpu_phase("r2_scene");
        // Borrow the role-exchange witness after mutable responder preparation
        // (Root2931); validate the SAME live Source/rigid owner here.
        let previous=if let Some(id)=handback_id {
            let v=self.city_traffic.as_ref().and_then(|t|t.vehicle(id)).or_else(||self.city_motion.as_ref().and_then(|m|m.0.vehicle(id))).or_else(||self.police.owner.as_ref().and_then(|p|p.vehicle(id))).or_else(||self.medical.owner.as_deref().and_then(|m|m.vehicle(id))).or_else(||self.fire.owner.as_deref().and_then(|f|f.vehicle(id))).context("R2 previous owned lease must remain live")?;
            let matrix=if v.car.physical.is_some(){crate::native_ridden_host::matrix(&v.car,&v.support,&world)?}else{match car_transform(&v.car,&v.support,&world){
                Ok(p)=>p.render_matrix_f64().to_cols_array_2d(),
                Err(sop_core::presentation::ExtractError::Unready)=>hold!("actual_owned_handback_support"),
                Err(e)=>anyhow::bail!("R2 previous owned pose: {e:?}"),
            }};
            Some((id,&v.car,matrix))
        }else{None};
        let prepared=crate::native_ridden_host::prepared(&ridden_plan,self.city_traffic.as_ref(),self.city_motion.as_ref().map(|m|&m.0),self.police.owner.as_ref(),self.medical.owner.as_deref(),self.fire.owner.as_deref(),&world)?;
        let walker=if let Some(s)=self.player_air.flight_body(){
            Some(([s.matrix[3][0],-s.matrix[3][2]],[s.velocity[0],-s.velocity[2]]))
        }else{(!self.game.driving&&!self.player_air.active()).then_some(([self.game.walker.x,self.game.walker.y],[self.game.walker.vx,self.game.walker.vy]))};
        if !self.physics.prepare_r2_original_with_previous(u64::from(self.scene_epoch),original,matrix,walker,&input,self.standing_source.as_ref(),owned,&prepared,&ridden_plan.retired[..],previous,self.streaming.as_ref().map(|s|&s.cache))?
        {
            if let Some((contacts,crowd))=self.cycle_contacts.as_mut().zip(self.city_crowd.as_mut()){contacts.cancel_external(crowd)?;}
            self.r2_input=Some(input);
            return Ok(false);
        }
        if self.player_air.flight_body().is_some()
            && !self.physics.player_air_geometry_revision().is_some_and(|revision| self.player_air.flight_geometry_current(revision)) {
            hold!("actual_player_air_static_owner_refined");
        }
        if let Some(credit) = air_credit {
            let Some(revision) = self.physics.player_air_geometry_revision() else {
                hold!("actual_player_air_static_owner_refined");
            };
            let owner = self.player_air.owner.as_deref_mut().context("aircraft retained owner")?;
            if !owner.geometry_current(revision)
                && (self.physics.r2_next_sequence()? != credit.sequence
                    || !owner.reprepare_unselected(credit, revision, &world,
                        |key, s| self.physics.player_air_relevant(key, s.point)
                            .map_err(|_| sop_core::helicopter::Error::Invalid),
                        |key, from, to| self.physics.cast_player_air(key, from, to))?
                    || !owner.geometry_current(revision))
            {
                hold!("actual_player_air_static_owner_refined");
            }
        }
        if self.city_traffic.as_ref().is_some_and(|t|t.mounted_riders()>0)||self.city_motion.as_ref().is_some_and(|m|m.0.mounted_riders()>0) {
            let Some(stream)=self.streaming.as_ref()else{hold!("actual_rider_graph");};
            let Some(view)=self.cycle_visuals.as_ref()else{hold!("actual_rider_picture");};
            anyhow::ensure!(view.assets.owns(&mvp.avatar),"actual rider FigureKit owner");
            let near=|x:f64,y:f64,v:f64|centres.into_iter().chain(self.player_air.flight_target()).chain(self.player_air.owner.iter().flat_map(|o|o.contact_centres(me))).any(|at|(x-at[0]).abs()<=16.+v*native_physics_dt()&&(y-at[1]).abs()<=16.+v*native_physics_dt()) || near_peer(x,y,v);
            let Some(gpu)=self.gpu.as_ref()else{hold!("actual_rider_picture");};
            if !crate::native_cycle_view::Ready::from_renderer(&gpu.renderer).basic()
                ||!gpu.renderer.simple_people_owns(&mvp.avatar)
                ||!gpu.renderer.city_avatars_ready()
                {
                hold!("actual_rider_picture");
            }
            let Some(crowd)=self.city_crowd.as_mut()else{hold!("actual_rider_people_owner");};
            crowd.sync_graph(&stream.navigation.walk,stream.navigation.revision())?;
            let Some(contacts)=self.cycle_contacts.as_mut()else{hold!("actual_rider_effect_owner");};
            let stamp=(u64::from(self.scene_epoch),self.physics.r2_next_sequence()?);
            // The one finite roster can contact standing Source, and every actual
            // loose owner can encounter its ordinary wall pass. Other logical
            // Traffic riders need only the real conservative car/rail query risk.
            let motion=self.city_motion.as_ref().map(|m|&m.0);
            let traffic=self.city_traffic.as_ref();
            // A tram can shunt a mounted Traffic actor outside the player
            // roster. Fund the same rider and bag before the solve even if
            // no other road vehicle reaches this section of track.
            let rail_at=self.player_air.effects.as_ref().map_or(me,|c|c.me);
            let rail=self.tram_service.owner.as_ref().map(|t|t.road_contacts::<false>(rail_at, |_| {}));
            let requests=traffic.into_iter().flat_map(|t|t.agents().iter().map(move|a|(a.vehicle(),t.actor_held(a.vehicle().id()),false)))
                .chain(motion.into_iter().flat_map(|m|m.loose().iter().map(|a|(a.vehicle(),a.held(),true))))
                .filter(|(v,held,loose)|v.car.cycle_rider().is_some()&&!held&&Some(v.id())!=owned_id&&(selected(v.id())||*loose||near(v.car.x,v.car.y,v.car.speed())
                    ||rail.as_ref().is_some_and(|test|test(&v.car,v.support.height))
                    ||original.into_iter().chain(owned.map(|(_,c,m)|(c,m))).any(|(c,m)|crate::native_physics::driver::contact_reachable(&v.car,v.support.height,c,Some(m[3][1])))
                    ||traffic.into_iter().flat_map(|t|t.agents()).map(|a|a.vehicle()).chain(motion.into_iter().flat_map(|m|m.loose()).map(|a|a.vehicle()))
                        .any(|other|other.id()!=v.id()&&crate::native_physics::driver::contact_reachable(&v.car,v.support.height,&other.car,other.support.height))))
                .filter_map(|(v,_,_)|v.car.cycle_rider().map(|rider|crate::native_crowd::rider_reservation::Request{id:v.id(),rider,bag:v.car.courier.is_some(),region:[[v.car.x,v.car.y];2]}));
            if let Err(reason)=contacts.reserve_external_iter(stamp,crowd,&stream.navigation.walk,&world,requests,&mut |bounds|ready_region(&world,bounds)){
                self.physics.r2_consumer_wait(Some(match reason{
                    crate::native_motion_bridge::cycles::Error::Limit=>"actual_rider_capacity",
                    _=>"actual_rider_support_or_source_preparation",
                }));
                self.r2_input=Some(input);
                return Ok(false);
            }
        }
        if let Some((motion,_))=&self.city_motion{
            let pairs=self.physics.r2_prepared_car_pairs().context("R2 sparse pair proof absent")?;
            match motion.preflight_external_contacts(pairs){Ok(())=>{},Err(crate::native_motion::Error::Limit)=>hold!("actual_sparse_car_consumer_capacity"),Err(e)=>anyhow::bail!("R2 sparse car consumer: {e:?}")}
        }
        let mut refuse_people=self.refuse.owner.as_deref_mut().map(|owner|crate::native_refuse::People{owner,world:&world});
        crate::native_r2_police::begin(&mut self.police,self.medical.owner.as_deref_mut(),self.fire.owner.as_deref_mut(),refuse_people.as_mut().map(|p|p as &mut dyn crate::native_person_contacts::ExternalPeople),&input,(u64::from(self.scene_epoch),self.physics.r2_next_sequence()?))?;
        if let Some(crowd) = self.city_crowd.as_mut() {
            let mut ids = [None; crate::native_crowd::CONTACT_QUERIES];
            let mut n = 0;
            for p in input.iter() {
                if let ActorKey::Person(id) = p.key {
                    ids[n] = Some(id);
                    n += 1;
                }
            }
            let revisions=std::array::from_fn(|i|ids[i].and_then(|id|crowd.contact_revision(id)).unwrap_or_default());
            crowd.rigid_contacts.begin_with_revisions(
                (
                    u64::from(self.scene_epoch),
                    self.physics.r2_next_sequence()?,
                ),
                ids,revisions,
            )?;
        }
        drop(selected);
        self.r2_ridden_plan=ridden_plan;
        self.r2_input = Some(input);
        Ok(true)
    }
}
fn native_physics_dt() -> f64 {
    crate::native_physics_main::DT
}

pub fn finish_fallback(app: &mut App) -> Result<()> {
    if !app.options.rapier_r2 {
        return Ok(());
    }
    let stamp = app.physics.r2_contacts_stamp()?;
    if app.city_motion.as_ref().is_some_and(|m|m.0.has_external_contacts()&&m.0.initial_external_ready()){
        let hatch_key=app.hatch_key();let foreground_key=app.car_key();
        let listener=crate::native_player_air_main::listener(&app.player_air,&app.game,app.camera,foreground_key);
        let mvp=app.mvp.as_ref().context("R2 initial pair World absent")?;
        let world=GroundView::new(&mvp.world,app.streaming.as_ref());
        let motion=&mut app.city_motion.as_mut().unwrap().0;
        motion.finish_initial_external_owned(&mut app.player_vehicle.bodies(&mut app.game),&world).map_err(|e|anyhow::anyhow!("R2 actual initial owned pair: {e:?}"))?;
        app.contact_audio.consume_contacts(sop_app::sound::EventStamp{epoch:stamp.0,sequence:stamp.1},motion.events(),hatch_key,listener,app.sound.as_mut());
    }
    if app.r2_person_stamp != Some(stamp) {
        let mut random = || app.random.draw();
        let impact = person_contacts(
            &app.physics,
            app.city_crowd.as_mut(),
            app.city_traffic.as_ref(),
            &mut app.game,
            &mut random,
        )?;
        app.r2_person_stamp = Some(stamp);
        if let Some(hit)=impact {
            app.hurt_on_foot(hit.damage())?;
            crate::native_audio::person_crash(hit.crash(),app.scene_epoch,app.hatch_key(),
                crate::native_player_air_main::listener(&app.player_air,&app.game,app.camera,app.car_key()),
                app.sound.as_mut(),&mut app.person_crashes,&mut app.last_person_crash);
            app.camera_shake=app.camera_shake.max(0.6);
        }
    }
    ensure!(
        app.city_motion
            .as_ref()
            .is_none_or(|m| !m.0.has_external_contacts()),
        "R2 required car consumer held after preflight"
    );
    Ok(())
}
pub fn queue_car_contacts(
    physics: &State,
    motion: Option<&mut crate::native_motion::NativeMotion>,
) -> Result<()> {
    let (owner,sequence)=physics.r2_contacts_stamp()?;
    let records=physics.r2_contacts().filter_map(|c| {
        if let ActorKey::Car(Some(id)) = c.key {
            Some(Some(crate::native_motion::CarContact {
                source:c.source.map_or(Key::Foreground,Key::City),
                other: Key::City(id),
                response:if c.already_solved{crate::native_motion::ExternalResponse::AlreadySolved}else{crate::native_motion::ExternalResponse::LegacyRelay},
                contact: sop_core::driving::body_contact::Contact {
                    hit: c.closing_speed,
                    point: [c.point[0], -c.point[2]],
                    normal: [c.normal[0], -c.normal[2]],
                    impulse: true,
                },
                impulse: [c.impulse[0], -c.impulse[2]],
                incoming_velocity:[c.hatch_velocity[0],-c.hatch_velocity[2]],
                other_velocity:[c.other_velocity[0],-c.other_velocity[2]],
            }))
        }else{None}
    });
    if let Some(motion) = motion {
        motion
            .queue_car_contacts_iter(owner, sequence, records)
            .map_err(|e| anyhow::anyhow!("R2 solved car receipt: {e:?}"))?;
        motion.queue_external_falls(owner,sequence,physics.r2_ridden_falls()).map_err(|e|anyhow::anyhow!("R2 real Bike fall: {e:?}"))?;
    } else {
        ensure!(records.count() == 0, "R2 solved actor without real legacy owner");
    }
    Ok(())
}
/// Source person effects remain in the existing post-body contact/RNG phase.
/// The solved impulse/point is retained for diagnosis; no person mass is invented.
pub fn person_contacts(
    physics: &State,
    crowd: Option<&mut crate::native_crowd::NativeCrowd>,
    traffic: Option<&crate::native_traffic::NativeTraffic>,
    game: &mut Game,
    random: &mut dyn FnMut() -> f64,
) -> Result<Option<crate::native_rigid_person_effects::WalkerImpact>> {
    if physics.r2_contacts().next().is_none() { return Ok(None); }
    crate::native_rigid_person_effects::apply(physics.r2_contacts_stamp()?,||physics.r2_contacts(),crowd,traffic,game,random)
}
#[allow(clippy::too_many_arguments)]
pub fn tick(
    physics: &mut State,
    player: &mut NativePlayerVehicle,
    motion:Option<&mut crate::native_motion::NativeMotion>,
    traffic:Option<&mut crate::native_traffic::NativeTraffic>,
    police:Option<&mut crate::native_police::State>,
    medical:Option<&mut crate::native_medical::State>,
    fire:Option<&mut crate::native_fire::State>,
    plan:&crate::native_ridden_host::Plan,
    game: &mut Game,
    world: &GroundView<'_>,
    ctl: Controls,
    dt: f64,
    options: PlayOptions,
    input: &Inputs,
    epoch: u64,
    mut evict:impl FnMut(bool)->bool,
) -> Result<bool> {
    let _cpu_phase = crate::native_cpu_phase("r2_game");
    let player_city=player.city_id();
    let original_present=player.original_present();
    let original_in_game = player_city.is_none();
    let owned_id=physics.r2_owned_id();
    let mut borrowed=crate::native_ridden_host::borrow(plan,traffic,motion,police,medical,fire,world,if original_in_game{owned_id}else{None})?;
    if !original_present&&options.car_absent{
        if !game.step_ready_with_options(world,dt,options){return Ok(false);}
        if let Some(id)=owned_id{
            let v=borrowed.loose_owned.as_deref_mut().context("R2 actual remaining loose owned body absent")?;
            physics.run_r2_without_original(epoch,Some((id,&mut v.car,None)),input,options.road_conditions,&mut borrowed.riders)?;
            v.support.track(world,v.car.x,v.car.y);
        }else{physics.run_r2_without_original(epoch,None,input,options.road_conditions,&mut borrowed.riders)?;}
        let ran=game.tick_with_car_step_and_boarding(world,ctl,dt,options,|_,_,_,_|->Result<native_car::Step>{anyhow::bail!("absent storage Car reached the physical mover")}, &mut evict)?;
        ensure!(ran,"R2 no-car Game readiness changed after the sole Scene step");
        for p in borrowed.riders.iter_mut().flatten(){p.vehicle.support.track(world,p.vehicle.car.x,p.vehicle.car.y);}
        return Ok(true);
    }
    let ran = game.tick_with_car_step_and_boarding(
        world,
        ctl,
        dt,
        options,
        |car, support, request, dt| -> Result<native_car::Step> {
            let finish=|physics:&mut State,car:&mut sop_core::driving::Car,support:&mut sop_core::support::Support,mut step:native_car::Step|->Result<_>{
                if request.controls.is_some(){
                    step.impact=step.impact.max(crate::native_bridge::landing(physics,player_city,world,car,support)?);
                }
                support.track(world,car.x,car.y);
                Ok(step)
            };
            if !original_present{
                let out=if let Some(id)=owned_id{
                    ensure!(player_city==Some(id),"R2 actual no-Original current key");
                    physics.run_r2_without_original(epoch,Some((id,car,request.controls)),input,options.road_conditions,&mut borrowed.riders)?.context("R2 actual owned readback absent")?
                }else{
                    let out=request.advance_legacy(car,support,world,dt,options).map_err(|e|anyhow::anyhow!("R2 actual other current body: {e:?}"))?;
                    physics.run_r2_without_original(epoch,None,input,options.road_conditions,&mut borrowed.riders)?;out
                };
                finish(physics,car,support,out)
            }else if original_in_game {
                let step=if let Some(id)=owned_id{
                    let v=borrowed.loose_owned.as_deref_mut().context("R2 loose vehicle owner absent")?;
                    let(step,_)=physics.run_r2_pair_ridden(epoch,car,request.controls,Some((id,&mut v.car,None)),input,options.road_conditions,&mut borrowed.riders)?;
                    v.support.track(world,v.car.x,v.car.y);step
                }else{physics.run_r2_pair_ridden(epoch,car,request.controls,None,input,options.road_conditions,&mut borrowed.riders)?.0};
                finish(physics,car,support,step)
            } else {
                let parked=player.parked_mut().context("R2 actual parked Hatch absent")?;
                let out=if let Some(id)=owned_id{
                    ensure!(player_city==Some(id),"R2 hosted vehicle key mismatch");
                    let(_,out)=physics.run_r2_pair_ridden(epoch,&mut parked.car,None,Some((id,car,request.controls)),input,options.road_conditions,&mut borrowed.riders)?;
                    finish(physics,car,support,out.context("R2 owned vehicle readback absent")?)?
                }else{
                    let out=request.advance_legacy(car,support,world,dt,options).map_err(|e|anyhow::anyhow!("R2 other legacy actor: {e:?}"))?;
                    physics.run_r2_pair_ridden(epoch,&mut parked.car,None,None,input,options.road_conditions,&mut borrowed.riders)?;out
                };
                parked.support.track(world,parked.car.x,parked.car.y);
                Ok(out)
            }
        },
        &mut evict,
    )?;
    for p in borrowed.riders.iter_mut().flatten(){p.vehicle.support.track(world,p.vehicle.car.x,p.vehicle.car.y);}
    Ok(ran)
}

impl App {
    pub(super) fn prepare_parked_r2(&mut self)->Result<bool>{
        let _cpu_phase = crate::native_cpu_phase("parked_r2_prepare");
        let external_walker=self.play_options().external_walker_motion;
        if self.parking.live.is_none(){return Ok(true);}
        let (Some(stream),Some(mvp),Some((motion,bridge)),Some(traffic))=(&self.streaming,&self.mvp,&mut self.city_motion,&mut self.city_traffic)else{anyhow::bail!("parking actual live scene owners absent");};
        let registry=self.parking.live.as_mut().unwrap();
        ensure!(registry.owns(stream.index(),self.scene_epoch),"parking actual live map/epoch");
        let world=GroundView::new(&mvp.world,Some(stream));
        if self.r2_people.as_ref().is_none_or(|p|!p.owns(&mvp.avatar)){self.r2_people=Some(PeoplePrimitives::prepare(&mvp.avatar)?);}
        let walker=if let Some(body)=self.player_air.flight_body(){Some(body)}else if !self.game.driving&&!self.game.boarding.active()&&!external_walker{
            let w=&self.game.walker;let h=self.game.walker_support.height.context("parked actual Walker height preparing")?+w.visual_offset();
            Some(Snapshot{key:ActorKey::Walker,primitive:self.r2_people.as_ref().unwrap().primitive(w.down>0.,w.animation),matrix:glam::DMat4::from_rotation_translation(glam::DQuat::from_rotation_y(w.h),glam::DVec3::new(w.x,h,-w.y)).to_cols_array_2d(),velocity:[w.vx,0.,-w.vy],angular_velocity:[0.;3],mass:0.})
        }else{None};
        let original=self.player_vehicle.original_present().then(||self.player_vehicle.original_storage(&self.game));
        let owned_id=self.player_vehicle.city_id();
        let owned=owned_id.and_then(|id|self.player_vehicle.body(&self.game,Key::City(id)));
        let me=self.player_air.current().map_or([self.game.walker.x,self.game.walker.y],|(_,s)|s.point);
        let rail_at=self.player_air.effects.as_ref().map(|c|c.me).or_else(||self.player_air.current().map(|(_,s)|s.point)).unwrap_or(if self.game.driving{[self.game.car.x,self.game.car.y]}else{[self.game.walker.x,self.game.walker.y]});
        let walker_query=walker.as_ref().map(Snapshot::car_query);
        // Only zero-motion parking owners can transfer during this pass.
        // They are absent from movers() on both sides of that transfer.
        let mut index=parked_contacts::Index::build(traffic,motion);
        let mut sweeps = parked_contacts::Sweeps::build(traffic, motion,index.as_ref());
        for (c,_) in original.into_iter().chain(owned) { sweeps.car(c); }
        for c in self.police.owner.iter().flat_map(|p| p.cars()) { sweeps.car(&c.vehicle.car); }
        for r in self.medical.owner.iter().flat_map(|m| m.rigs()) { sweeps.car(&r.vehicle.car); }
        for r in self.fire.owner.iter().flat_map(|f| f.rigs()) { sweeps.car(&r.vehicle.car); }
        if !self.game.driving && !external_walker { sweeps.approach(me,16.); }
        let rail = self.tram_service.owner.as_ref().map(|t| t.road_contacts::<true>(rail_at, |v| {
            let reach = crate::native_tram_service::PARKING_REACH + 2.5 * v.speed.abs() / 60. + 0.05;
            for p in &v.parts {
                sweeps.mark([p.x,p.y], if p.angle.is_finite() { reach } else { f64::INFINITY });
            }
        }));
        let funicular=self.funicular.contact_frame();
        let fire_relevant=|id:sop_core::city_identity::CityActorId,car:&Car,support:&sop_core::support::Support,motion:&crate::native_motion::NativeMotion,traffic:&crate::native_traffic::NativeTraffic,registry:&crate::native_parking_registry::Registry|->Result<bool>{
            let height=support.height;
            // Actual current owners, not last-frame DTO positions. A long
            // fuse gives a new logical ignition its next sole pre-solve; an
            // already armed/immediate fuse is covered on EVERY pre-solve.
            if let Some(fires)=self.fire.fires.as_deref(){for key in fires.keys(){
                let source=match key{
                    sop_core::fire::Key::Original=>(!self.player_vehicle.original_omitted()).then(||(self.player_vehicle.original_storage(&self.game),!self.player_vehicle.original_present())),
                    sop_core::fire::Key::City(other)=>owned.filter(|_|owned_id==Some(other)).map(|b|(b,false))
                        .or_else(||traffic.vehicle(other).or_else(||motion.vehicle(other)).or_else(||self.police.owner.as_ref().and_then(|p|p.vehicle(other))).or_else(||self.medical.owner.as_deref().and_then(|p|p.vehicle(other))).or_else(||self.fire.owner.as_deref().and_then(|p|p.vehicle(other))).map(|v|((&v.car,&v.support),false)))
                        .or_else(||registry.mission_body(other).map(|b|((b.car,b.support),false)))
                        .or_else(||self.fire.sources.as_deref().and_then(|s|s.retained_body(other)).map(|b|(b,true))),
                }.context("armed Source Fire actual retained owner absent")?;
                let ((origin,floor),inert)=source;
                if origin.damage<sop_core::fire::BURNING||origin.burnt==Some(true){continue;}
                if key==sop_core::fire::Key::City(id){return Ok(true);}
                if crate::native_fire_sources::armed_blast_relevant(origin,floor,inert,car,height){return Ok(true);}
            }}

            Ok(false)
        };
        // The city tail publishes a selected bus before Traffic and standing
        // contacts, after this pass over the existing agents. Cover its actual
        // station without constructing the route or drawing its paint early.
        // The nearby catchment includes the heavy centre offset (2.52 m),
        // first step and 8 m resting-circle query, in either route direction.
        let arriving_bus = self.bus_service.owner.as_ref()
            .filter(|bus| bus.pending_origin() != Some(crate::native_buses::Origin::Refill))
            .and_then(|bus| bus.spawn_point());
        // Neither the aircraft roster nor the camera changes across the
        // handback and promotion scans. In particular, avoid rebuilding a
        // distant aircraft snapshot for every parked car when none is near.
        let mut centres = self.player_air.owner.iter().flat_map(|o| o.contact_centres(me));
        let first = centres.next();
        let camera_ray = self.camera.map(|camera| {
            let a = glam::DVec3::from_array(camera.eye);
            let delta = glam::DVec3::from_array(camera.target) - a;
            (a, delta, delta.length_squared())
        });
        if let Some(p) = arriving_bus { sweeps.approach(p,16.); }
        for p in first.into_iter().chain(centres.clone()) { sweeps.approach(p,8.); }
        if let Some((a,delta,_)) = camera_ray {
            sweeps.mark([a.x,-a.z],delta.x.abs().max(delta.z.abs()));
        }
        for b in funicular.iter().flat_map(|f|f.bodies.iter().flatten()) {
            sweeps.mark(b.point,b.length/2.+b.width/2.+2.5*b.velocity[0].hypot(b.velocity[1])/60.+0.05);
        }
        let relevant=|id:sop_core::city_identity::CityActorId,probe:crate::native_physics::driver::ParkedProbe<'_>,support:&sop_core::support::Support,motion:&crate::native_motion::NativeMotion,traffic:&crate::native_traffic::NativeTraffic,props:&dyn Fn(crate::native_physics::driver::ParkedProbe<'_>)->Result<bool>,index:Option<&parked_contacts::Index<'_>>|->Result<bool>{
            let height=probe.height();
            let car=probe.car();
            if !sweeps.may_reach(probe) {
                if walker_query.as_ref().map(|query|query(probe)).transpose()
                    .map_err(|e|anyhow::anyhow!("parked actual Walker query: {e:?}"))?.unwrap_or(false) {
                    return Ok(true);
                }
                return props(probe);
            }
            if arriving_bus.is_some_and(|[x, y]| (car.x-x).hypot(car.y-y) <= 16. + car.dimensions().length) {
                return Ok(true);
            }
            if original.into_iter().chain(owned).any(|(c,s)|crate::native_physics::driver::contact_query_reachable(c,s.height,car,height))
                ||parked_contacts::reachable(index,traffic,motion,id,probe,support,&world)
                ||self.police.owner.iter().flat_map(|p|p.cars()).any(|c|crate::native_physics::driver::contact_query_reachable(&c.vehicle.car,c.vehicle.support.height,car,height))
                ||self.medical.owner.iter().flat_map(|m|m.rigs()).any(|r|crate::native_physics::driver::contact_query_reachable(&r.vehicle.car,r.vehicle.support.height,car,height))
                ||self.fire.owner.iter().flat_map(|f|f.rigs()).any(|r|crate::native_physics::driver::contact_query_reachable(&r.vehicle.car,r.vehicle.support.height,car,height)){return Ok(true);}
            // Same actual interaction catchment used by finite nearby ownership;
            // no nearest-N filter, and no removal while a door/approach is active.
            if !self.game.driving&&!external_walker&&(car.x-me[0]).hypot(car.y-me[1])<=16.+car.dimensions().length{return Ok(true);}
            if walker_query.as_ref().map(|query|query(probe)).transpose().map_err(|e|anyhow::anyhow!("parked actual Walker query: {e:?}"))?.unwrap_or(false){return Ok(true);}
            if let Some(p) = first {
                let reach = 8. + car.dimensions().length;
                let near = |p: [f64; 2]| (car.x - p[0]).abs() <= reach && (car.y - p[1]).abs() <= reach;
                if near(p) || centres.clone().any(near) { return Ok(true); }
            }
            if let Some((a,delta,length_squared)) = camera_ray {
                let c=glam::DVec3::new(car.x,height.unwrap_or(a.y),-car.y);let t=if length_squared>0.{((c-a).dot(delta)/length_squared).clamp(0.,1.)}else{0.};
                if c.distance_squared(a+delta*t)<=probe.radius().powi(2){return Ok(true);}
            }
            if rail.as_ref().is_some_and(|test|test(car,height)){return Ok(true);}
            if funicular.as_ref().is_some_and(|f|f.bodies.iter().flatten().any(|b|{
                let radius=probe.radius()+b.length/2.+b.width/2.+2.5*b.velocity[0].hypot(b.velocity[1])/60.+0.05;
                !sop_core::driving::body_contact::apart(height,Some(b.height))&&(car.x-b.point[0]).hypot(car.y-b.point[1])<=radius
            })){return Ok(true);}
            props(probe)
        };
        // A taken car loses its Source tileCars association only at takeSeat;
        // an approach/cancellation retains it and the same reserved Motion owner.
        if self.game.driving&&let Some(id)=owned_id&&registry.linked(id){registry.taken(id)?;}
        let any_handback = {
            // The mover index excludes exactly resting parking owners.
            // Handing one back cannot change the other movers or prop sweeps.
            // Release every immutable borrow before any ownership change.
            let props=self.physics.parked_prop_queries(u64::from(self.scene_epoch));
            registry.select_handbacks(|id|{
                let Some(v)=motion.vehicle(id)else{return Ok(false);};
                if !v.car.external_motion.is_some_and(|m|
                    m.sleeping && m.linear_velocity == [0.;3] && m.angular_velocity == [0.;3]
                ){return Ok(false);}
                Ok(!relevant(id,crate::native_physics::driver::ParkedProbe::new(&v.car,v.support.height),&v.support,motion,traffic,&props,index.as_ref())?)
            })?
        };
        if any_handback {
            for home in 0..registry.home_len(){
            for row in 0..registry.home_count(home){
                let Some(id)=registry.handback_at(home,row)else{continue;};
                let v=motion.vehicle(id).context("selected parked handback owner absent")?;
                let key=sop_core::fire::Key::City(id);
                if self.fire.fires.as_ref().is_some_and(|f|f.contains(key))||self.fire.owner.as_ref().is_some_and(|f|f.references(key))||self.fire.sources.as_ref().is_some_and(|s|s.pending_damage().any(|(k,_)|k==key))||fire_relevant(id,&v.car,&v.support,motion,traffic,registry)?{continue;}
                match motion.parked_handback_ready(id){Ok(())=>{},Err(crate::native_motion::Error::Sequence)=>continue,Err(e)=>anyhow::bail!("parked handback Motion owner: {e:?}")}
                if !self.physics.parked_handback_ready(u64::from(self.scene_epoch),v)?{continue;}
                traffic.parked_handback_ready()?;
                bridge.parked_handback_picture_ready(motion,id).map_err(|e|anyhow::anyhow!("parked picture handback preflight: {e:?}"))?;
                let sequence=v.car.external_motion.context("parked settled readback")?.sequence;
                let plan=match registry.prepare_handback(stream.index(),&stream.cache,v,sequence,&world){Ok(Some(p))=>p,Ok(None)=>continue,Err(e) if e.downcast_ref::<sop_core::network::NetworkError>().is_some_and(|e|matches!(e,sop_core::network::NetworkError::Limit(_)))=>{self.physics.r2_consumer_wait(Some("actual_parked_handback_credit"));return Ok(false);},Err(e)=>return Err(e)};
                let witness=self.physics.handback_r2_parked(u64::from(self.scene_epoch),v)?;
                bridge.handback_parked_picture(motion,id).map_err(|e|anyhow::anyhow!("parked acknowledged picture handback: {e:?}"))?;
                let vehicle=motion.retire_mission_loose(id).map_err(|e|anyhow::anyhow!("parked same-lease handback: {e:?}"))?;
                registry.commit_handback(plan,witness,vehicle)?;
                traffic.forget_parked_active_snapshot(id);
                traffic.install_parked_sources(&stream.cache,stream.index(),self.scene_epoch,registry.banks())?;
            }}
            index=parked_contacts::Index::build(traffic,motion);
        }
        // A genuine zero-census Registry may still use the primary pool. Only
        // an actual logical target requires its separately funded parked pool.
        let parked_ids=traffic.police_ids().parked_pool();
        let planned = {
            let props=self.physics.parked_prop_queries(u64::from(self.scene_epoch));
            let mut wake_queries = parked_ids.as_ref()
                .map(|ids| motion.sleeping_parked_contacts(self.scene_epoch, ids));
            let mut sleeping_overlap = |p: &sop_core::traffic::ParkedCar| {
                let scan = wake_queries.as_mut().context("actual parked wake issuer")?;
                scan(p).map_err(|e| anyhow::anyhow!("actual sleeping parked contact preflight: {e:?}"))
            };
            if self.fire.fires.as_ref().is_some_and(|f| f.keys().next().is_some()){registry.plan_promotions_with_provider(motion,&world,stream.navigation.drive.budget(),|p,provider|if sleeping_overlap(p)?||p.car().requires_external_import()&&p.car().external_motion.as_ref().is_some_and(|m|m.linear_velocity!=[0.;3]||m.angular_velocity!=[0.;3])||fire_relevant(p.id(),p.car(),p.support(),motion,traffic,provider)?{Ok(true)}else{relevant(p.id(),crate::native_physics::driver::ParkedProbe::parked(p),p.support(),motion,traffic,&props,index.as_ref())})?}else{registry.plan_promotions(motion,&world,stream.navigation.drive.budget(),|p|if sleeping_overlap(p)?||p.car().requires_external_import()&&p.car().external_motion.as_ref().is_some_and(|m|m.linear_velocity!=[0.;3]||m.angular_velocity!=[0.;3]){Ok(true)}else{relevant(p.id(),crate::native_physics::driver::ParkedProbe::parked(p),p.support(),motion,traffic,&props,index.as_ref())})?}
        };
        if !planned{self.physics.r2_consumer_wait(registry.wait().or(Some("actual_parked_vehicle_support")));return Ok(false);}
        if !registry.publish_promotions(motion,bridge,&world)?{self.physics.r2_consumer_wait(Some("actual_parked_picture_capacity"));return Ok(false);}
        Ok(true)
    }
}

/// Source looseFurniture.update is after person and rail contacts and before
/// Fires. Only consume the already solved step, including on a retained frame.
#[allow(clippy::too_many_arguments, reason="single ordered pair of Source effect listeners")]
pub(super) fn finish_loose(
    physics: &mut State,
    events: &mut crate::native_audio::Events,
    mut sound: Option<&mut crate::audio::Sound>,
    mut particles: Option<&mut crate::native_fire_particles::Particles>,
    listener: crate::audio::PassingListener,
    eye: Option<[f64;2]>,
    world: &impl Ground,
    random: &mut dyn FnMut() -> f64,
) -> Result<()> {
    use crate::native_audio::ImpactSource;
    if !events.loose_pending() { return Ok(()); }
    let stamp = physics.r2_contacts_stamp()?;
    events.finish_landings(stamp,listener,sound.as_deref_mut(),&mut |source,point,speed,metal| {
        let (Some(p),Some(eye))=(particles.as_deref_mut(),eye) else { return };
        match source {
            ImpactSource::Spill(row,count,bottles) => {
                if let Some((at,velocity,level))=physics.bin_spill_motion(row) {
                    p.spill(at,velocity,(count,bottles,level),eye,world,random);
                }
            }
            ImpactSource::Prop => {
                let mut hit=crate::native_fire_particles::Hit::rail(point,speed);
                hit.metal=metal;
                p.hit(hit,eye,world,random);
            }
            _ => unreachable!("only detached landings in the loose phase"),
        }
    }).map_err(anyhow::Error::msg)?;
    physics.take_loose_cues(stamp.0,false,|cue| {
        events.loose_cue(cue,listener,sound.as_deref_mut());
        if let (Some(p),Some(eye))=(particles.as_deref_mut(),eye) {
            p.loose_hit(cue.hit,eye,world,random);
        }
    })
}
