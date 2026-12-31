//! NativeKnownActors live ownership bridge. No renderer/GPU owner or substitute
//! actors live here. Main owns the Game/Clock order and keeps these CPU owners
//! across pause and GPU recovery.
#[allow(
    dead_code,
    reason = "Cycle host resources remain gated until main installs all consumers"
)]
#[path = "native_cycle_contacts.rs"]
pub mod cycles;
use crate::{
    native_motion::{self, Key, NativeMotion, TrafficAccess},
    native_traffic::{
        self, BodyKey, CyclePose, ExternalBody, Frame, Held, NativeTraffic, Pose, Receipt,
        VehicleAdmission,
    },
};
use sop_core::{
    city_identity::CityActorId,
    driving::VehicleKind,
    network::{DriveGraph, NetworkError},
    play::{Game, Ground},
    presentation,
    traffic::CityVehicle,
    traffic::VehicleNeed,
    vehicle::FourWheelClass,
};

#[derive(Clone, Copy, Debug)]
pub enum Error {
    Held,
    Traffic(NetworkError),
    Motion(native_motion::Error),
    Pose,
    Limit,
    Sequence,
    Ownership,
    Cycle(cycles::Error),
    /// The caller retains its actual typed error/receipt. Bags may already have
    /// advanced, so this boundary is fused and neither body pass may be retried.
    #[allow(
        dead_code,
        reason = "Host installs the additive before-contact hook separately"
    )]
    BeforeContacts,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code, reason = "Host adopts presentation guard separately")]
pub enum PresentationReadiness {
    Ready,
    SupportUnavailable,
}
/// Single-use admission to the spare traffic picture. Local to one host
/// refresh. An early return drops it without publishing staged transforms.
#[cfg(not(target_arch="wasm32"))]
pub(crate) struct ReadyPicture {
    agents: usize,
    loose: usize,
    ground: Option<(u32, u64)>,
}

impl native_motion::FireTrafficAccess for NativeTraffic {
    fn fire_vehicle(&self,id:CityActorId)->Option<&CityVehicle>{self.vehicle(id)}
    fn release_source_fire(&mut self,id:CityActorId)->Option<CityVehicle>{NativeTraffic::release_source_fire(self,id)}
}
impl native_motion::StandingTrafficAccess for Access<'_> {
    fn traffic_actors(
        &self,
        out: &mut native_motion::Candidates,
    ) -> Result<(), native_motion::Error> {
        for a in self.0.agents() {
            out.push(Key::City(a.vehicle().id()))?;
        }
        Ok(())
    }
    fn resting_circles(
        &self,
        center: [f64; 2],
        radius: f64,
        out: &mut native_motion::StandingCircles,
    ) -> Result<(), native_motion::Error> {
        self.0
            .frozen_resting_circles(center, radius, &mut |body, point, radius| {
                out.push(native_motion::StandingCircle {
                    body: match body {
                        BodyKey::Foreground => Key::Foreground,
                        BodyKey::City(id) => Key::City(id),
                    },
                    point,
                    radius,
                })
                .map_err(|_| NetworkError::Limit("standing circle scratch"))
            })
            .map_err(|e| match e {
                NetworkError::Limit(_) => native_motion::Error::Limit,
                _ => native_motion::Error::Provider,
            })
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Held=>f.write_str("native actual rider birth is held"),
            Self::Traffic(e) => write!(f, "native traffic: {e:?}"),
            Self::Motion(e) => write!(f, "native motion: {e:?}"),
            Self::Pose => f.write_str("native body pose unavailable"),
            Self::Limit => f.write_str("native motion bridge limit"),
            Self::Sequence => f.write_str("native motion bridge phase mismatch"),
            Self::Ownership => f.write_str("duplicate native body ownership"),
            Self::Cycle(e) => write!(f, "{e}"),
            Self::BeforeContacts => f.write_str("native before-contact callback failed"),
        }
    }
}
impl std::error::Error for Error {}
pub(crate) struct Access<'a>(pub(crate) &'a mut NativeTraffic,pub(crate) Option<&'a dyn native_motion::RestingBodies>);
impl TrafficAccess for Access<'_> {
    fn resting_body(&self,id:CityActorId)->Result<Option<native_motion::Body<'_>>,native_motion::Error>{
        // The retained Source query and the actual registry must name the same
        // current dormant owner. Active Host/Motion/Traffic bodies win first.
        if self.0.parked_capsule(id).map_err(|_|native_motion::Error::Provider)?.is_none(){return Ok(None);}
        self.1.map_or(Ok(None),|parked|parked.resting_body(id))
    }
    fn retired_before_contacts(&self,id:CityActorId)->bool{self.0.retired_before_contacts(id)}
    fn candidates(
        &self,
        center: [f64; 2],
        radius: f64,
        out: &mut native_motion::Candidates,
    ) -> Result<(), native_motion::Error> {
        self.0
            .frozen_cars_near(center, radius, &mut |key| {
                out.push(match key {
                    BodyKey::Foreground => Key::Foreground,
                    BodyKey::City(id) => Key::City(id),
                })
                .map_err(|_| NetworkError::Limit("native motion candidate keys"))
            })
            .map_err(|e| match e {
                NetworkError::Limit(_) => native_motion::Error::Limit,
                _ => native_motion::Error::Provider,
            })
    }
    fn vehicle(&self, id: CityActorId) -> Option<&CityVehicle> {
        self.0.vehicle(id)
    }
    fn vehicle_mut(&mut self, id: CityActorId) -> Option<&mut CityVehicle> {
        self.0.vehicle_mut(id)
    }
    fn pair_mut(&mut self,a:CityActorId,b:CityActorId)->Option<(&mut sop_core::driving::Car,&mut sop_core::driving::Car)>{self.0.body_pair_mut(a,b)}
    fn take_for_shunt(&mut self, id: CityActorId) -> Option<CityVehicle> {
        self.0.take_for_shunt(id)
    }
}
enum BodyReadiness<'a> {
    Legacy(&'a mut dyn FnMut(FourWheelClass) -> bool),
    #[allow(
        dead_code,
        reason = "Additive cycle readiness overload remains gated in old main"
    )]
    Vehicles(VehicleAdmission, &'a mut dyn FnMut(VehicleNeed) -> bool),
}
#[derive(Clone,Copy)]
enum ContactPhase{Cars,Standing,Trams}
pub enum SourceContact {
    Road(native_motion::PairNotice),
    RiddenTramRelease([f64; 2]),
}
pub struct NativeMotionBridge {
    _memory: sop_core::network::GraphMemory,
    contact_phase:Option<ContactPhase>,
    external: Vec<ExternalBody>,
    poses: Vec<Pose>,
    next: Vec<Pose>,
    cycle_poses: Vec<CyclePose>,
    traffic_cycles: usize,
    next_cycles: Vec<CyclePose>,
    colors: Vec<Option<(CityActorId, [f32; 4])>>,
    seen: std::collections::HashSet<CityActorId>,
    pending: Option<(u64, Receipt, f64)>,
    fault: Option<Error>,
    skipped: Option<Held>,
    #[allow(
        dead_code,
        reason = "Controlled host installs genuine retained body poses"
    )]
    host_transforms: [Option<(Key, presentation::Transform)>; 2],
}
impl NativeMotionBridge {
    /// Same accepted parked picture changes owner synchronously; no solve or
    /// animation clock is advanced while its first physical publication waits.
    pub fn parked_picture_room(&self,cars:usize,cycles:usize)->Result<bool,Error>{if self.fault.is_some()||self.pending.is_some()||self.contact_phase.is_some(){return Err(Error::Sequence);}Ok(cars<=self.poses.capacity()-self.poses.len()&&cycles<=self.cycle_poses.capacity()-self.cycle_poses.len())}
    #[cfg(feature="rapier-physics")]
    pub fn publish_parked_picture(&mut self,motion:&NativeMotion,id:CityActorId,transform:presentation::Transform)->Result<(),Error>{
        let v=motion.vehicle(id).ok_or(Error::Ownership)?;if !v.source_parked_origin()||self.poses.iter().any(|p|p.id==id)||self.cycle_poses.iter().any(|p|p.id==id){return Err(Error::Ownership);}let c=&v.car;let mut paint=native_traffic::paint(v.paint()).map_err(Error::Traffic)?;if c.burnt==Some(true){paint[3]=2.;}let height=v.support.height.ok_or(Error::Pose)?;
        match c.kind(){VehicleKind::FourWheel(_)=>{if !self.parked_picture_room(1,0)?{return Err(Error::Limit);}self.poses.push(Pose{id,class:c.four_wheel().ok_or(Error::Pose)?.class,paint,x:c.x,y:c.y,h:c.h,height,level:v.support.level,vx:c.vx,vy:c.vy,braking:c.braking,angular_velocity:c.w,loose:true,seated_after_crash:v.crashed_driver(),broken:c.damage_state().map_or(0,|d|d.broken()),wheel_picture:native_traffic::WheelPicture::from_car(c),transform});},VehicleKind::TwoWheel(kind)=>{if !self.parked_picture_room(0,1)?{return Err(Error::Limit);}self.cycle_poses.push(CyclePose{stand:c.parked_stand(),share_system:c.share.as_ref().map(|s|s.system),id,kind,courier:c.courier,paint,x:c.x,y:c.y,h:c.h,height,level:v.support.level,vx:c.vx,vy:c.vy,angular_velocity:c.w,loose:true,braking:c.braking,transform,ride:c.cycle_animation(),rider:None,wheels:c.external_cycle_wheels()});}}Ok(())
    }
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn take_pavement_vehicle(
        &mut self, motion: &mut NativeMotion, id: CityActorId, pool: &sop_core::city_identity::CityIds,
    ) -> Result<sop_core::traffic::CityVehicle, Error> {
        motion.parked_handback_ready(id).map_err(Error::Motion)?;
        self.retire_source_loose_picture(motion,id,pool)?;
        motion.retire_mission_loose(id).map_err(Error::Motion)
    }
    pub fn parked_handback_picture_ready(&self,motion:&NativeMotion,id:CityActorId)->Result<(),Error>{self.parked_picture_room(0,0)?;motion.parked_handback_ready(id).map_err(Error::Motion)?;if self.cycle_poses[..self.traffic_cycles].iter().any(|p|p.id==id){return Err(Error::Sequence);}Ok(())}
    pub fn handback_parked_picture(&mut self,motion:&NativeMotion,id:CityActorId)->Result<(),Error>{self.parked_handback_picture_ready(motion,id)?;self.poses.retain(|p|p.id!=id);self.cycle_poses.retain(|p|p.id!=id);Ok(())}
    /// Called while the real Source lease and its issuer are still borrowed.
    pub fn source_loose_picture_retirement_ready(&self,motion:&NativeMotion,id:CityActorId,ids:&sop_core::city_identity::CityIds)->Result<(),Error>{
        self.parked_picture_room(0,0)?;
        let proof=motion.loose_picture_retirement(id,ids).map_err(Error::Motion)?;
        proof.check(self.poses.iter().map(|p|(p.id,VehicleKind::FourWheel(p.class),p.loose)).chain(self.cycle_poses.iter().enumerate().map(|(i,p)|(p.id,VehicleKind::TwoWheel(p.kind),p.loose&&i>=self.traffic_cycles))))
            .map_err(|error|{tracing::error!(?id,?error,frame=?motion.external_contact_scope(),life=?motion.source_loose_life_sequence(),"Source loose picture retirement preflight");Error::Ownership})
    }
    pub fn retire_source_loose_picture(&mut self,motion:&NativeMotion,id:CityActorId,ids:&sop_core::city_identity::CityIds)->Result<(),Error>{
        self.source_loose_picture_retirement_ready(motion,id,ids)?;
        let proof=motion.loose_picture_retirement(id,ids).map_err(Error::Motion)?;
        self.poses.retain(|p|!proof.matches(p.id));self.cycle_poses.retain(|p|!proof.matches(p.id));Ok(())
    }
    pub(crate) fn retire_taken_picture(&mut self, vehicle: &sop_core::traffic::CityVehicle) -> Result<(), Error> {
        self.parked_picture_room(0, 0)?;
        let cars = self.poses.iter().map(|p| (p.id, VehicleKind::FourWheel(p.class), p.loose));
        let cycles = self.cycle_poses.iter().enumerate().map(|(i,p)|
            (p.id, VehicleKind::TwoWheel(p.kind), p.loose && i >= self.traffic_cycles));
        native_motion::LoosePictureRetirement::check_vehicle(vehicle, cars.chain(cycles))
            .map_err(|_| Error::Ownership)?;
        self.poses.retain(|p| p.id != vehicle.id());
        self.cycle_poses.retain(|p| p.id != vehicle.id());
        Ok(())
    }
    pub(crate) fn continuation_bytes()->usize{std::mem::size_of::<Option<ContactPhase>>()}
    pub fn pre_snapshot_return(&self,motion:&NativeMotion,epoch:u64,stamp:u64,id:CityActorId)->Result<native_motion::PreSnapshotReturn,Error>{
        if self.fault.is_some()||self.pending.is_some(){return Err(Error::Sequence)}
        motion.pre_snapshot_return(epoch,stamp,id).map_err(Error::Motion)
    }
    /// Both active and candidate bridges own a real reservation until retirement.
    pub const fn capacity_bytes()->usize {
        std::mem::size_of::<Self>() + 1024*(std::mem::size_of::<ExternalBody>()
            +2*std::mem::size_of::<Pose>()+2*std::mem::size_of::<CyclePose>()
            +std::mem::size_of::<Option<(CityActorId,[f32;4])>>()
             ) + 2048*(std::mem::size_of::<CityActorId>()+1)+32
    }
    pub fn new(budget: &sop_core::network::GraphBudget) -> Result<Self, Error> {
        let memory=budget.reserve_memory(Self::capacity_bytes()).map_err(Error::Traffic)?;
        fn reserve<T>(n: usize) -> Result<Vec<T>, Error> {
            let mut v = Vec::new();
            v.try_reserve_exact(n).map_err(|_| Error::Limit)?;
            Ok(v)
        }
        let mut colors = reserve(1024)?;
        colors.resize(1024, None);
        let mut seen=std::collections::HashSet::new();
        seen.try_reserve(1024).map_err(|_|Error::Limit)?;
        if seen.capacity()>2048{return Err(Error::Limit);}
        Ok(Self {
            _memory:memory,
            contact_phase:None,
            external: reserve(1024)?,
            poses: reserve(1024)?,
            next: reserve(1024)?,
            cycle_poses: reserve(1024)?,
            traffic_cycles: 0,
            next_cycles: reserve(1024)?,
            colors,
            seen,
            pending: None,
            fault: None,
            skipped: None,
            host_transforms: [None; 2],
        })
    }
    #[allow(
        dead_code,
        reason = "Additive cycle host API; old main keeps its four-wheel path"
    )]
    pub fn loose_cycle_poses(&self) -> &[CyclePose] {
        &self.cycle_poses[self.traffic_cycles..]
    }
    pub fn traffic_cycle_poses(&self)->&[CyclePose]{&self.cycle_poses[..self.traffic_cycles]}
    #[allow(
        dead_code,
        reason = "Additive cycle host API; old main keeps its four-wheel path"
    )]
    pub fn merged_cycle_poses<'a>(
        &'a self,
        _traffic: &'a NativeTraffic,
    ) -> impl Iterator<Item = &'a CyclePose> {
        self.cycle_poses.iter()
    }
    /// Real source CPU presentation phase. Actual close-rider claims stay in
    /// the host view, which mutates these same leased cars before extraction.
    #[allow(
        dead_code,
        reason = "Additive cycle host API; old main keeps its four-wheel path"
    )]
    pub fn advance_cycle_presentation(
        &mut self,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
        dt: f64,
    ) -> Result<(), Error> {
        self.advance_cycle_presentation_owned(traffic, motion, dt, &|_| false)
    }

    pub fn advance_cycle_presentation_owned(
        &mut self,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
        dt: f64,
        owns: &impl Fn(CityActorId) -> bool,
    ) -> Result<(), Error> {
        self.advance_cycle_picture(traffic, motion, dt, owns, &|_| true)
    }

    pub fn advance_cycle_picture(
        &mut self,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
        dt: f64,
        owns: &impl Fn(CityActorId) -> bool,
        drawn: &impl Fn(&sop_core::traffic::CityVehicle) -> bool,
    ) -> Result<(), Error> {
        let result = traffic
            .advance_cycle_picture(dt, owns, drawn)
            .map_err(Error::Traffic)
            .and_then(|_| motion.advance_cycle_picture(dt, owns, drawn).map_err(Error::Motion));
        self.latch(result)
    }
    #[cfg(test)]
    #[allow(dead_code, reason="Standalone body-picture integration carriers exercise this test-only getter")]
    pub fn loose_poses(&self) -> &[Pose] {
        &self.poses
    }
    #[allow(
        dead_code,
        reason = "Host installs loose-picture refresh after actual door clocks"
    )]
    pub fn refresh_loose_wheel_pictures(&mut self, motion: &NativeMotion) -> Result<(), Error> {
        self.refresh_wheel_pictures(motion, &|_| None)
    }
    #[allow(
        dead_code,
        reason = "Host installs same-owner transfer-aware picture refresh"
    )]
    pub fn refresh_loose_wheel_pictures_owned(
        &mut self,
        motion: &NativeMotion,
        host: &impl native_motion::HostBodies,
    ) -> Result<(), Error> {
        self.refresh_wheel_pictures(motion, &|key| host.body(key).map(|b| b.car.kind()))
    }
    fn refresh_wheel_pictures(
        &mut self,
        motion: &NativeMotion,
        owned: &impl Fn(Key) -> Option<VehicleKind>,
    ) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        for pose in &self.poses {
            let kind = motion
                .vehicle(pose.id)
                .map(|v| v.car.kind())
                .or_else(|| owned(Key::City(pose.id)));
            if kind != Some(VehicleKind::FourWheel(pose.class)) {
                tracing::error!(id=?pose.id,expected=?VehicleKind::FourWheel(pose.class),actual=?kind,frame=?motion.external_contact_scope(),life=?motion.source_loose_life_sequence(),"loose wheel picture actual owner mismatch");
                return self.latch(Err(Error::Ownership));
            }
        }
        // Missing loose IDs are removed only after actual same-ID host proof.
        self.poses.retain_mut(|p| {
            if let Some(v) = motion.vehicle(p.id) {
                p.wheel_picture = native_traffic::WheelPicture::from_car(&v.car);
                true
            } else {
                false
            }
        });
        Ok(())
    }
    pub fn merged_poses<'a>(
        &'a self,
        traffic: &'a NativeTraffic,
    ) -> impl Iterator<Item = &'a Pose> {
        traffic.poses().iter().chain(&self.poses)
    }
    pub fn fault(&self) -> Option<Error> {
        self.fault
    }
    fn latch<T>(&mut self, result: Result<T, Error>) -> Result<T, Error> {
        if let Err(e) = result {
            self.fault = Some(e);
        }
        result
    }
    #[allow(clippy::too_many_arguments, dead_code)] // Existing no-person harness API.
    pub fn step_traffic(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        traffic: &mut NativeTraffic,
        motion: &NativeMotion,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        ready: &mut impl FnMut(FourWheelClass) -> bool,
    ) -> Result<Receipt, Error> {
        self.step_traffic_with_people(graph, world, traffic, motion, frame, &[], random, ready)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn step_traffic_with_people(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        traffic: &mut NativeTraffic,
        motion: &NativeMotion,
        frame: &mut Frame<'_>,
        people: &[native_traffic::PersonObstacle],
        random: &mut dyn FnMut() -> f64,
        ready: &mut impl FnMut(FourWheelClass) -> bool,
    ) -> Result<Receipt, Error> {
        self.step_traffic_impl(
            graph,
            world,
            traffic,
            motion,
            frame,
            people,
            random,
            &mut BodyReadiness::Legacy(ready),
            None,
            None,
        )
    }
    /// Legacy population/RNG/readiness policy with genuine owned host bodies.
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn step_traffic_owned_with_people(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        traffic: &mut NativeTraffic,
        motion: &NativeMotion,
        host: &impl native_motion::HostBodies,
        frame: &mut Frame<'_>,
        people: &[native_traffic::PersonObstacle],
        random: &mut dyn FnMut() -> f64,
        ready: &mut impl FnMut(FourWheelClass) -> bool,
    ) -> Result<Receipt, Error> {
        let (snapshot, borrowed) = self.owned_snapshot(host, frame)?;
        self.step_traffic_impl(
            graph,
            world,
            traffic,
            motion,
            frame,
            people,
            random,
            &mut BodyReadiness::Legacy(ready),
            Some(&snapshot),
            borrowed,
        )
    }
    #[allow(clippy::too_many_arguments)]
    #[allow(
        dead_code,
        reason = "Additive cycle host API; old main keeps its four-wheel path"
    )]
    pub fn step_traffic_with_vehicles(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        traffic: &mut NativeTraffic,
        motion: &NativeMotion,
        frame: &mut Frame<'_>,
        people: &[native_traffic::PersonObstacle],
        random: &mut dyn FnMut() -> f64,
        admission: VehicleAdmission,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
    ) -> Result<Receipt, Error> {
        self.step_traffic_impl(
            graph,
            world,
            traffic,
            motion,
            frame,
            people,
            random,
            &mut BodyReadiness::Vehicles(admission, ready),
            None,
            None,
        )
    }
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn step_traffic_owned_with_vehicles(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        traffic: &mut NativeTraffic,
        motion: &NativeMotion,
        host: &impl native_motion::HostBodies,
        frame: &mut Frame<'_>,
        people: &[native_traffic::PersonObstacle],
        random: &mut dyn FnMut() -> f64,
        admission: VehicleAdmission,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
    ) -> Result<Receipt, Error> {
        let (snapshot, borrowed) = self.owned_snapshot(host, frame)?;
        self.step_traffic_impl(
            graph,
            world,
            traffic,
            motion,
            frame,
            people,
            random,
            &mut BodyReadiness::Vehicles(admission, ready),
            Some(&snapshot),
            borrowed,
        )
    }
    /// Controller head only. The token must cross actual contacts/R1 before
    /// finish_population; ordinary legacy wrappers remain inline.
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn step_traffic_owned_deferred(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        traffic: &mut NativeTraffic,
        motion: &NativeMotion,
        host: &impl native_motion::HostBodies,
        frame: &mut Frame<'_>,
        people: &[native_traffic::PersonObstacle],
        random: &mut dyn FnMut() -> f64,
        admission: VehicleAdmission,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
    ) -> Result<native_traffic::DeferredStep, Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if self.pending.is_some() {
            return Err(Error::Sequence);
        }
        let result = (|| {
            let (snapshot, borrowed) = self.owned_snapshot(host, frame)?;
            self.prepare_external(motion, borrowed, true)?;
            let step = traffic
                .step_owned_with_vehicles_deferred(
                    graph,
                    world,
                    frame,
                    self.external.iter().copied(),
                    people,
                    random,
                    admission,
                    ready,
                    &snapshot,
                )
                .map_err(Error::Traffic)?;
            self.pending = Some((traffic.step_sequence(), step.receipt(), frame.dt));
            Ok(step)
        })();
        self.latch(result)
    }
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn finish_population(
        &mut self,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
        population: native_traffic::Population,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        admission: VehicleAdmission,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
        on_city_life: impl FnOnce(
            &native_traffic::CityLife,
            &mut dyn FnMut() -> f64,
            &mut NativeMotion,
        ) -> Result<(), NetworkError>,
    ) -> Result<Receipt, Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if self.pending.is_some() || motion.frame_pending() {
            return Err(Error::Sequence);
        }
        let result = traffic
            .finish_population(
                population,
                graph,
                world,
                frame,
                random,
                admission,
                ready,
                |life, random| on_city_life(life, random, motion),
            )
            .map_err(Error::Traffic);
        self.latch(result)
    }
    #[allow(clippy::too_many_arguments, dead_code)]
    pub(crate) fn finish_population_with_sources(
        &mut self,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
        population: native_traffic::Population,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        admission: VehicleAdmission,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
        on_city_life: impl FnOnce(
            &native_traffic::CityLife,
            &mut dyn FnMut() -> f64,
            &mut NativeMotion,
        ) -> Result<(), NetworkError>,
        on_bus_refill:Option<&mut native_traffic::BusRefillFn<'_>>,
        on_retired:&mut dyn FnMut(sop_core::traffic::CityVehicle)->Result<(),NetworkError>,
    ) -> Result<Receipt, Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if self.pending.is_some() || motion.frame_pending() {
            return Err(Error::Sequence);
        }
        let result = traffic
            .finish_population_with_sources(
                population,
                graph,
                world,
                frame,
                random,
                admission,
                ready,
                |life, random| on_city_life(life, random, motion),
                on_bus_refill,
                on_retired,
            )
            .map_err(Error::Traffic);
        self.latch(result)
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finish_population_polling(
        &mut self,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
        population: native_traffic::Population,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        admission: VehicleAdmission,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
        mut on_city_life: impl FnMut(
            &native_traffic::CityLife,
            &mut dyn FnMut() -> f64,
            &mut NativeMotion,
            &mut NativeTraffic,
            &mut Self,
        ) -> Result<bool, NetworkError>,
        on_bus_refill:Option<&mut native_traffic::BusRefillFn<'_>>,
        on_retired:&mut dyn FnMut(sop_core::traffic::CityVehicle)->Result<(),NetworkError>,
        mut before_life:impl FnMut(&native_traffic::CityLife,&mut dyn FnMut()->f64,&mut NativeMotion,&mut sop_core::traffic::Traffic,usize,&mut Self)->Result<bool,NetworkError>,
    ) -> Result<Option<native_traffic::Population>, Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if self.pending.is_some() || motion.frame_pending() {
            return Err(Error::Sequence);
        }
        // Both sequential Population callbacks transfer the same Motion lease
        // and its accepted picture. Neither callback owns a second roster.
        let owners=std::cell::RefCell::new((motion,&mut *self));
        let mut before=|life:&native_traffic::CityLife,traffic:&mut sop_core::traffic::Traffic,random:&mut dyn FnMut()->f64,available:usize|{
            let (motion,bridge)=&mut *owners.borrow_mut();
            before_life(life,random,motion,traffic,available,bridge)
        };
        let result = traffic
            .finish_population_polling(
                population,
                graph,
                world,
                frame,
                random,
                admission,
                ready,
                &mut |life, random, traffic| {
                    let (motion,bridge)=&mut *owners.borrow_mut();
                    on_city_life(life, random, motion, traffic,bridge)
                },
                on_bus_refill,
                on_retired,
                &mut Some(&mut before),
            )
            .map_err(Error::Traffic);
        self.latch(result)
    }
    #[allow(clippy::too_many_arguments, dead_code)]
    pub(crate) fn finish_population_with_buses(
        &mut self,
        traffic: &mut NativeTraffic,
        motion: &mut NativeMotion,
        population: native_traffic::Population,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        admission: VehicleAdmission,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
        on_city_life: impl FnOnce(
            &native_traffic::CityLife,
            &mut dyn FnMut() -> f64,
            &mut NativeMotion,
        ) -> Result<(), NetworkError>,
        on_bus_refill:&mut native_traffic::BusRefillFn<'_>,
    ) -> Result<Receipt, Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if self.pending.is_some() || motion.frame_pending() {
            return Err(Error::Sequence);
        }
        let result = traffic
            .finish_population_with_buses(
                population,
                graph,
                world,
                frame,
                random,
                admission,
                ready,
                |life, random| on_city_life(life, random, motion),
                on_bus_refill,
            )
            .map_err(Error::Traffic);
        self.latch(result)
    }
    fn prepare_external(
        &mut self,
        motion: &NativeMotion,
        borrowed: Option<(usize, ExternalBody)>,
        owned: bool,
    ) -> Result<(), Error> {
        if !owned {
            self.external.clear();
        }
        let extra_count = self.external.len();
        for v in motion.loose() {
            if self.external.len() == 1024 {
                return Err(Error::Limit);
            }
            self.external.push(
                ExternalBody::from_vehicle(v.vehicle(), v.active_this_step(), v.held())
                    .map_err(Error::Traffic)?,
            );
        }
        self.external.rotate_left(extra_count);
        if let Some((position, body)) = borrowed {
            if self.external.len() == 1024 || position > self.external.len() {
                return Err(Error::Ownership);
            }
            self.external.insert(position, body);
        }

        Ok(())
    }
    fn owned_snapshot(
        &mut self,
        host: &impl native_motion::HostBodies,
        frame: &Frame<'_>,
    ) -> Result<(native_traffic::HostSnapshot, Option<(usize, ExternalBody)>), Error> {
        if !std::ptr::eq(host.game(), frame.game) {
            return Err(Error::Ownership);
        }
        self.external.clear();
        if host.external_count() > 1024 {
            return Err(Error::Limit);
        }
        for index in 0..host.external_count() {
            // main.ts builds both carHash and the emergency list in
            // Police / Fire / Medical order. Physical contact iteration
            // keeps its own external_key order later in this tick.
            let key = host.crowd_responder_key(index).ok_or(Error::Ownership)?;
            let Key::City(id) = key else {
                return Err(Error::Ownership);
            };
            let body = host.body(key).ok_or(Error::Ownership)?;
            if host.controls(key)
                || host.keys().contains(&Some(key))
                || host.borrowed_loose_index(key).is_some()
            {
                return Err(Error::Ownership);
            }
            self.external.push(
                ExternalBody::from_car(
                    BodyKey::City(id),
                    body.car,
                    body.support,
                    host.external_active(key),
                    body.held,
                    false,
                )
                .map_err(Error::Traffic)?
                .with_emergency(host.external_emergency(key)),
            );
        }
        let mut values = [None; 2];
        let mut borrowed = None;
        for (i, key) in host.keys().into_iter().flatten().enumerate() {
            let b = host.body(key).ok_or(Error::Ownership)?;
            let value = ExternalBody::from_car(
                match key {
                    Key::Foreground => BodyKey::Foreground,
                    Key::City(id) => BodyKey::City(id),
                },
                b.car,
                b.support,
                host.active_keys().contains(&Some(key)),
                b.held,
                host.controls(key),
            )
            .map_err(Error::Traffic)?
            .with_emergency(host.controls(key)&&matches!(key,Key::City(_))&&(sop_core::traffic::CityVehicle::supported_police_body(b.car)||sop_core::traffic::CityVehicle::supported_ambulance_body(b.car)||sop_core::traffic::CityVehicle::supported_fire_body(b.car))&&b.car.beacon==Some(sop_core::driving::Beacon::Siren));
            if let Some(position) = host.borrowed_loose_index(key) {
                if borrowed.is_some() || host.controls(key) {
                    return Err(Error::Ownership);
                }
                borrowed = Some((position, value));
            } else {
                values[i] = Some(value)
            }
        }
        if host
            .keys()
            .into_iter()
            .flatten()
            .filter(|&key| host.controls(key))
            .count()
            != usize::from(frame.game.driving)
        {
            return Err(Error::Ownership);
        }
        let snapshot = native_traffic::HostSnapshot::from_values(values).map_err(Error::Traffic)?;
        Ok((snapshot, borrowed))
    }
    #[allow(clippy::too_many_arguments)]
    fn step_traffic_impl(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        traffic: &mut NativeTraffic,
        motion: &NativeMotion,
        frame: &mut Frame<'_>,
        people: &[native_traffic::PersonObstacle],
        random: &mut dyn FnMut() -> f64,
        ready: &mut BodyReadiness<'_>,
        hosts: Option<&native_traffic::HostSnapshot>,
        borrowed: Option<(usize, ExternalBody)>,
    ) -> Result<Receipt, Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if self.pending.is_some() {
            return Err(Error::Sequence);
        }
        let result = (|| {
            self.prepare_external(motion, borrowed, hosts.is_some())?;
            let receipt = match ready {
                BodyReadiness::Legacy(ready) if hosts.is_some() => traffic.step_owned_with_people(
                    graph,
                    world,
                    frame,
                    self.external.iter().copied(),
                    people,
                    random,
                    &mut |k| ready(k),
                    hosts.expect("matched owned snapshot"),
                ),
                BodyReadiness::Legacy(ready) => traffic.step_with_people(
                    graph,
                    world,
                    frame,
                    self.external.iter().copied(),
                    people,
                    random,
                    &mut |k| ready(k),
                ),
                BodyReadiness::Vehicles(admission, ready) if hosts.is_some() => traffic
                    .step_owned_with_vehicles(
                        graph,
                        world,
                        frame,
                        self.external.iter().copied(),
                        people,
                        random,
                        *admission,
                        &mut |k| ready(k),
                        hosts.expect("matched owned snapshot"),
                    ),
                BodyReadiness::Vehicles(admission, ready) => traffic.step_with_vehicles(
                    graph,
                    world,
                    frame,
                    self.external.iter().copied(),
                    people,
                    random,
                    *admission,
                    &mut |k| ready(k),
                ),
            }
            .map_err(Error::Traffic)?;
            self.pending = Some((traffic.step_sequence(), receipt, frame.dt));
            Ok(receipt)
        })();
        self.latch(result)
    }
    /// Call for the matching step_traffic receipt EVEN when updated=false.
    /// A Held receipt closes the loose phase without consulting an old hash.
    #[allow(
        dead_code,
        reason = "Legacy single-foreground harnesses retain this wrapper"
    )]
    pub fn collide(
        &mut self,
        motion: &mut NativeMotion,
        traffic: &mut NativeTraffic,
        game: &mut Game,
        world: &impl Ground,
    ) -> Result<(), Error> {
        self.collide_impl(motion, traffic, game, world, None, |_, _, _, _| Ok(()))
    }
    /// Actual player/body roles are independent of whether NPC cycle effects
    /// are installed. Run the same no-effects active + standing algorithms over
    /// the genuine HostBodies (including the parked original Hatch).
    #[allow(dead_code, reason = "Host adopts the owned non-cycle path separately")]
    pub fn collide_owned_without_cycles(
        &mut self,
        motion: &mut NativeMotion,
        traffic: &mut NativeTraffic,
        host: &mut impl native_motion::HostBodies,
        world: &impl Ground,
    ) -> Result<(), Error> {
        self.collide_impl(motion, traffic, host, world, None, |_, _, _, _| Ok(()))
    }
    /// Same no-cycle Source passes with canonical dormant parked query owners.
    pub fn collide_owned_without_cycles_with_parked(
        &mut self,motion:&mut NativeMotion,traffic:&mut NativeTraffic,host:&mut impl native_motion::HostBodies,world:&impl Ground,parked:Option<&dyn native_motion::RestingBodies>,
    )->Result<(),Error>{self.collide_impl_with_pair(motion,traffic,host,world,None,|_,_,_,_|Ok(()),|_,_,_,_,_|Ok(()),None,parked)}
    #[allow(
        dead_code,
        reason = "Additive cycle host API; old main keeps its four-wheel path"
    )]
    pub fn collide_with_cycles(
        &mut self,
        motion: &mut NativeMotion,
        traffic: &mut NativeTraffic,
        game: &mut Game,
        world: &impl Ground,
        state: &mut cycles::NativeCycleContacts,
        input: &mut cycles::Inputs<'_>,
    ) -> Result<(), Error> {
        self.collide_impl(
            motion,
            traffic,
            game,
            world,
            Some((state, input)),
            |_, _, _, _| Ok(()),
        )
    }
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn collide_owned_with_cycles(
        &mut self,
        motion: &mut NativeMotion,
        traffic: &mut NativeTraffic,
        host: &mut impl native_motion::HostBodies,
        world: &impl Ground,
        state: &mut cycles::NativeCycleContacts,
        input: &mut cycles::Inputs<'_>,
    ) -> Result<(), Error> {
        self.collide_impl(
            motion,
            traffic,
            host,
            world,
            Some((state, input)),
            |_, _, _, _| Ok(()),
        )
    }
    /// Source Crowd -> Bags -> missions -> both body passes. Only an actual
    /// updated matching Traffic receipt runs the hook. Initialization/Held does
    /// not age bags or call it; Root can update mission timers separately there.
    /// Body owners are read-only during this callback, while the actual input
    /// Crowd/RNG are exclusively reborrowed until the call returns.
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn collide_owned_with_cycles_after_bags<H: native_motion::HostBodies>(
        &mut self,
        motion: &mut NativeMotion,
        traffic: &mut NativeTraffic,
        host: &mut H,
        world: &impl Ground,
        state: &mut cycles::NativeCycleContacts,
        input: &mut cycles::Inputs<'_>,
        after_bags: impl FnOnce(
            &mut cycles::Inputs<'_>,
            &H,
            &NativeTraffic,
            &NativeMotion,
        ) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.collide_impl(
            motion,
            traffic,
            host,
            world,
            Some((state, input)),
            after_bags,
        )
    }
    /// Actual pair callbacks share the existing Step/Crowd/RNG. Preflight is
    /// pure; Released runs after real rider effects and before resolution;
    /// Resolved runs after genuine low-closing/non-traffic correction/dents.
    #[allow(clippy::too_many_arguments)]
    #[allow(dead_code,reason="Legacy no-rail wrapper remains available to existing hosts and focused carriers")]
    pub fn collide_owned_with_contacts<H:native_motion::HostBodies>(
        &mut self,motion:&mut NativeMotion,traffic:&mut NativeTraffic,host:&mut H,world:&impl Ground,
        cycles:Option<(&mut cycles::NativeCycleContacts,&mut cycles::Inputs<'_>)>,
        after_bags:impl FnOnce(&mut cycles::Inputs<'_>,&H,&NativeTraffic,&NativeMotion)->Result<(),Error>,
        contact:impl FnMut(Option<&mut cycles::Inputs<'_>>,&mut H,&mut NativeTraffic,&mut NativeMotion,native_motion::PairNotice)->Result<(),Error>,
    )->Result<(),Error>{self.collide_impl_with_pair(motion,traffic,host,world,cycles,|input,host,traffic,motion|after_bags(input,host,traffic,motion),contact,None,None)}
    #[allow(clippy::too_many_arguments)]
    fn collide_impl<H: native_motion::HostBodies>(
        &mut self,
        motion: &mut NativeMotion,
        traffic: &mut NativeTraffic,
        game: &mut H,
        world: &impl Ground,
        cycles: Option<(&mut cycles::NativeCycleContacts, &mut cycles::Inputs<'_>)>,
        after_bags: impl FnOnce(
            &mut cycles::Inputs<'_>,
            &H,
            &NativeTraffic,
            &NativeMotion,
        ) -> Result<(), Error>,
    ) -> Result<(), Error> {
        self.collide_impl_with_pair(motion,traffic,game,world,cycles,|input,host,traffic,motion|after_bags(input,host,traffic,motion),|_,_,_,_,_|Ok(()),None,None)
    }
    /// Source Trams are resolved after both car passes while the SAME cycle
    /// Step still owns rider effects/Bags. Legacy wrappers pass no tram frame.
    /// The actual pre-contact callback may mutate the existing body providers;
    /// it runs once after Bags and before Cars, including across held retries.
    #[allow(clippy::too_many_arguments)]
    #[cfg_attr(not(target_arch="wasm32"),allow(dead_code,reason="Shared browser contacts preserve the immutable parked-provider API"))]
    pub fn collide_owned_with_contacts_and_trams<H:native_motion::HostBodies>(
        &mut self,motion:&mut NativeMotion,traffic:&mut NativeTraffic,host:&mut H,world:&impl Ground,
        cycles:Option<(&mut cycles::NativeCycleContacts,&mut cycles::Inputs<'_>)>,
        after_bags:impl FnOnce(&mut cycles::Inputs<'_>,&mut H,&mut NativeTraffic,&mut NativeMotion)->Result<(),Error>,
        contact:impl FnMut(Option<&mut cycles::Inputs<'_>>,&mut H,&mut NativeTraffic,&mut NativeMotion,native_motion::PairNotice)->Result<(),Error>,
        trams:Option<native_motion::trams::Frame<'_>>,
        parked:Option<&dyn native_motion::RestingBodies>,
    )->Result<(),Error>{self.collide_impl_with_pair(motion,traffic,host,world,cycles,after_bags,contact,trams,parked)}
    #[allow(clippy::too_many_arguments)]
    fn collide_impl_with_pair<H: native_motion::HostBodies>(
        &mut self,
        motion: &mut NativeMotion,
        traffic: &mut NativeTraffic,
        game: &mut H,
        world: &impl Ground,
        cycles: Option<(&mut cycles::NativeCycleContacts, &mut cycles::Inputs<'_>)>,
        after_bags: impl FnOnce(
            &mut cycles::Inputs<'_>,
            &mut H,
            &mut NativeTraffic,
            &mut NativeMotion,
        ) -> Result<(), Error>,
        contact:impl FnMut(Option<&mut cycles::Inputs<'_>>,&mut H,&mut NativeTraffic,&mut NativeMotion,native_motion::PairNotice)->Result<(),Error>,
        trams:Option<native_motion::trams::Frame<'_>>,
        parked:Option<&dyn native_motion::RestingBodies>,
    ) -> Result<(), Error> {
        let mut contact=contact;
        let mut context=parked;
        self.collide_impl_with_pair_using(motion,traffic,game,world,cycles,|i,h,t,m,_|after_bags(i,h,t,m),|i,h,t,m,n|match n{
            SourceContact::Road(pair)=>contact(i,h,t,m,pair),
            SourceContact::RiddenTramRelease(_)=>Ok(()),
        },trams,&mut context,|p|*p)
    }
    /// Same accepted contact phase: mutate the borrowed parked owner only in
    /// the once-only before-Cars callback, then borrow its bodies for contacts.
    #[allow(clippy::too_many_arguments)]
    pub fn collide_owned_with_parked_provider<H:native_motion::HostBodies,C>(
        &mut self,motion:&mut NativeMotion,traffic:&mut NativeTraffic,host:&mut H,world:&impl Ground,
        cycles:Option<(&mut cycles::NativeCycleContacts,&mut cycles::Inputs<'_>)>,
        after_bags:impl FnOnce(&mut cycles::Inputs<'_>,&mut H,&mut NativeTraffic,&mut NativeMotion,&mut C)->Result<(),Error>,
        contact:impl FnMut(Option<&mut cycles::Inputs<'_>>,&mut H,&mut NativeTraffic,&mut NativeMotion,SourceContact)->Result<(),Error>,
        trams:Option<native_motion::trams::Frame<'_>>,context:&mut C,
        parked:impl for<'a> Fn(&'a C)->Option<&'a dyn native_motion::RestingBodies>,
    )->Result<(),Error>{self.collide_impl_with_pair_using(motion,traffic,host,world,cycles,after_bags,contact,trams,context,parked)}
    #[allow(clippy::too_many_arguments)]
    fn collide_impl_with_pair_using<H: native_motion::HostBodies,C>(
        &mut self,
        motion: &mut NativeMotion,
        traffic: &mut NativeTraffic,
        game: &mut H,
        world: &impl Ground,
        cycles: Option<(&mut cycles::NativeCycleContacts, &mut cycles::Inputs<'_>)>,
        after_bags: impl FnOnce(
            &mut cycles::Inputs<'_>,
            &mut H,
            &mut NativeTraffic,
            &mut NativeMotion,
            &mut C,
        ) -> Result<(), Error>,
        mut contact:impl FnMut(Option<&mut cycles::Inputs<'_>>,&mut H,&mut NativeTraffic,&mut NativeMotion,SourceContact)->Result<(),Error>,
        mut trams:Option<native_motion::trams::Frame<'_>>,
        context:&mut C,
        parked:impl for<'a> Fn(&'a C)->Option<&'a dyn native_motion::RestingBodies>,
    ) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        let Some((sequence, receipt, dt)) = self.pending.take() else {
            return Err(Error::Sequence);
        };
        if sequence != traffic.step_sequence() {
            self.fault = Some(Error::Sequence);
            return Err(Error::Sequence);
        }
        let result = if receipt.updated {
            self.skipped = None;
            if let Some((state, input)) = cycles {
                // main.ts updates dropped bags around px()/py(), including in flight.
                let eye = crate::native_traffic::population_point(game.game(), game.player_air().map(|(_,p)|p));
                let resume=self.contact_phase.is_some();
                let retain=state.retains_external()||motion.external_contact_scope().is_some()||trams.as_ref().is_some_and(|frame|frame.rigid());
                let step=if resume{state.resume_step(sequence,world,input)}else{state.begin_step(sequence,dt,eye,world,input)};
                match step{
                    Ok(mut effects)=>{
                        effects.retain_external_contacts(retain);
                        let result=(||{
                            if !resume{effects.with_inputs(|input|after_bags(input,game,traffic,motion,context))?;}
                            let mut phase=self.contact_phase.unwrap_or(ContactPhase::Cars);
                            loop{self.contact_phase=Some(phase);match phase{
                                ContactPhase::Cars=>{
                                    motion.collide_owned_with_contacts(game,&mut Access(traffic,parked(context)),world,&mut effects,&mut|motion,host,access,effects,notice|effects.with_inputs(|input|contact(Some(input),host,access.0,motion,SourceContact::Road(notice))).map_err(|_|native_motion::Error::ContactCallback)).map_err(Error::Motion)?;
                                    phase=ContactPhase::Standing;
                                }
                                ContactPhase::Standing=>{motion.collide_standing_owned(game,&mut Access(traffic,parked(context)),world,&mut effects).map_err(Error::Motion)?;phase=ContactPhase::Trams;}
                                ContactPhase::Trams=>{if let Some(frame)=trams.take(){motion.collide_trams_with_releases(game,&mut Access(traffic,parked(context)),world,&mut effects,frame,
                                    &mut |motion,host,access,effects,at|effects.with_inputs(|input|
                                        contact(Some(input),host,access.0,motion,SourceContact::RiddenTramRelease(at))
                                    ).map_err(|_|native_motion::Error::ContactCallback)
                                ).map_err(Error::Motion)?;}self.contact_phase=None;break;}
                            }}Ok(())
                        })();
                        let held=matches!(result,Err(Error::Motion(native_motion::Error::Held)));
                        if held{Err(Error::Held)}else{
                            let finished=if retain{effects.finish_external_contacts().map_err(Error::Motion)}else{Ok(())};
                            result.and(finished)
                        }
                    }
                    Err(e)=>{
                        #[cfg(feature="rapier-physics")]
                        state.cancel_external(input.crowd).map_err(Error::Cycle)?;
                        Err(Error::Cycle(e))
                    }
                }
            } else {
                motion
                    .collide_owned_without_cycles_with_contacts(game,&mut Access(traffic,parked(context)),world,&mut|motion,host,access,notice|contact(None,host,access.0,motion,SourceContact::Road(notice)).map_err(|_|native_motion::Error::ContactCallback))
                    .and_then(|()| {
                        motion.collide_standing_owned_without_cycles(
                            game,
                            &mut Access(traffic,parked(context)),
                            world,
                        )
                    })
                    .and_then(|()|{if let Some(frame)=trams.take(){motion.collide_trams_without_cycles(game,&mut Access(traffic,parked(context)),world,frame)}else{Ok(())}})
                    .map_err(Error::Motion)
            }
        } else {
            self.skipped = receipt.held;
            #[cfg(feature="rapier-physics")]
            if let Some((state,input))=cycles{
                state.cancel_external(input.crowd).map_err(Error::Cycle)?;
            }
            if motion.frame_pending() {
                motion
                    .finish_frame_without_contacts()
                    .map_err(Error::Motion)
            } else {
                Ok(())
            }
        };
        let result=if result.is_ok()&&receipt.updated{
            let ids=traffic.police_ids().clone();
            motion.reconcile_completed_source_contacts(game,&mut Access(traffic,parked(context)),&ids).map(|_|()).map_err(Error::Motion)
        }else{result};
        if matches!(result,Err(Error::Held)){self.pending=Some((sequence,receipt,dt));return result;}
        self.contact_phase=None;
        self.latch(result)
    }
    /// Preflight before cosmetic clocks, close claims or pose extraction. Only
    /// unavailable support retains the previous presentation without latching.
    /// All actual owners are still checked for invalid state/duplicate IDs.
    /// Hold the same immutable Ground view through the ensuing refreshes.
    /// No gameplay hold, lease, packet, bag, clock or claim is changed here.
    #[allow(dead_code, reason = "Host adopts presentation guard separately")]
    pub fn presentation_readiness(
        &mut self,
        motion: &NativeMotion,
        traffic: &mut NativeTraffic,
        world: &impl Ground,
    ) -> Result<PresentationReadiness, Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        let result = (|| {
            if let Some(e) = motion.fatal() {
                return Err(Error::Motion(e));
            }
            let mut ready = traffic.presentation_ready(world).map_err(Error::Traffic)?;
            self.seen.clear();
            for v in traffic
                .agents()
                .iter()
                .map(|a| a.vehicle())
                .chain(motion.loose().iter().map(|v| v.vehicle()))
            {
                let id = v.id();
                if self.seen.len()==1024{return Err(Error::Limit);}
                if !self.seen.insert(id){return Err(Error::Ownership);}
            }
            // Use the existing spare bank only. A missing support anywhere
            // discards this attempt without publishing even the ready prefix.
            self.next.clear();
            for (index, v) in motion.loose().iter().enumerate() {
                let vehicle = v.vehicle();
                let height = vehicle.support.height.filter(|h| h.is_finite()).ok_or(Error::Pose)?;
                let transform = if v.held() {
                    v.retained_transform().ok_or(Error::Pose)?
                } else {
                    match traffic.loose_picture_transform(index, vehicle, world) {
                        Ok(p) => p,
                        Err(presentation::ExtractError::Unready) => {
                            ready = false;
                            continue;
                        }
                        Err(_) => return Err(Error::Pose),
                    }
                };
                if let VehicleKind::FourWheel(class) = vehicle.car.kind() {
                    let color = self.loose_color(index, vehicle)?;
                    let mut pose = NativeTraffic::four_pose(vehicle, class, height, color, transform);
                    pose.loose = true;
                    self.next.push(pose);
                }
            }
            Ok(if ready {
                PresentationReadiness::Ready
            } else {
                PresentationReadiness::SupportUnavailable
            })
        })();
        self.latch(result)
    }
    /// Initialize is initialize()+refresh only. Afterwards refresh once after
    /// the body pass. Traffic poses stay traffic-only; each loose lease has one
    /// separate Pose of the same schema and the actual common Transform.
    pub fn refresh_poses(
        &mut self,
        motion: &NativeMotion,
        traffic: &mut NativeTraffic,
        world: &impl Ground,
    ) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        self.refresh_pose_set(motion,traffic,world,false)
    }
    fn loose_color(&mut self, index: usize, vehicle: &CityVehicle) -> Result<[f32; 4], Error> {
        let cached = self.colors.get_mut(index).ok_or(Error::Limit)?;
        if let Some((id, color)) = *cached && id == vehicle.id() {
            return Ok(color);
        }
        let color = native_traffic::paint(vehicle.paint()).map_err(Error::Traffic)?;
        *cached = Some((vehicle.id(), color));
        Ok(color)
    }
    fn refresh_pose_set(
        &mut self, motion:&NativeMotion, traffic:&mut NativeTraffic, world:&impl Ground, staged:bool,
    )->Result<(),Error>{
        let result = (|| {
            if staged { traffic.publish_ready_poses(world) } else { traffic.refresh_poses(world) }
                .map_err(Error::Traffic)?;
            if !staged { self.next.clear(); }
            let mut cursor = 0;
            self.next_cycles.clear();
            self.seen.clear();
            for pose in traffic.poses() {
                if self.seen.len()==1024{return Err(Error::Limit);}
                if !self.seen.insert(pose.id){return Err(Error::Ownership);}
            }
            traffic.append_cycle_poses(&mut self.next_cycles).map_err(Error::Traffic)?;
            let traffic_cycles=self.next_cycles.len();
            for pose in &self.next_cycles {
                if self.seen.len()==1024{return Err(Error::Limit);}
                if !self.seen.insert(pose.id){return Err(Error::Ownership);}
            }
            for (loose_index,v) in motion.loose().iter().enumerate() {
                if cursor + self.next_cycles.len() == 1024 {
                    return Err(Error::Limit);
                }
                let vehicle = v.vehicle();
                let id = vehicle.id();
                if self.seen.len()==1024{return Err(Error::Limit);}
                if !self.seen.insert(id){return Err(Error::Ownership);}
                let c = &vehicle.car;
                if staged && let VehicleKind::FourWheel(class) = c.kind() {
                    let pose = self.next.get_mut(cursor)
                        .filter(|p| p.id == id && p.class == class && p.loose)
                        .ok_or(Error::Ownership)?;
                    pose.seated_after_crash=vehicle.crashed_driver();
                    // Door animation advances between admission and publication.
                    if let Some(wheels) = &mut pose.wheel_picture {
                        wheels.doors = native_traffic::WheelPicture::door_angles(c);
                    }
                    cursor += 1;
                    continue;
                }
                let transform = if v.held() {
                    v.retained_transform().ok_or(Error::Pose)?
                } else if staged {
                    traffic.loose_picture_transform(loose_index, vehicle, world)
                        .map_err(|_| Error::Pose)?
                } else {
                    presentation::car_transform(c, &vehicle.support, world)
                        .map_err(|_| Error::Pose)?
                };
                let height = vehicle
                    .support
                    .height
                    .filter(|h| h.is_finite())
                    .ok_or(Error::Pose)?;
                let color = self.loose_color(loose_index, vehicle)?;
                match c.kind() {
                    VehicleKind::TwoWheel(kind) => self.next_cycles.push(CyclePose {
                        stand:c.parked_stand(),share_system:c.share.as_ref().map(|s|s.system),
                        wheels:c.external_cycle_wheels(),
                        id,
                        kind,
                        courier: c.courier,
                        paint: [color[0],color[1],color[2],if c.burnt==Some(true){2.}else{1.}],
                        x: c.x,
                        y: c.y,
                        h: c.h,
                        height,
                        level: vehicle.support.level,
                        vx: c.vx,
                        vy: c.vy,
                        angular_velocity: c.w,
                        loose: true,
                        braking: c.braking,
                        transform,
                        ride: c.cycle_animation(),
                        rider: c.cycle_rider(),
                    }),
                    VehicleKind::FourWheel(class) => {
                        let mut pose = NativeTraffic::four_pose(vehicle, class, height, color, transform);
                        pose.loose = true;
                        self.next.push(pose);
                        cursor += 1;
                    }
                }
            }
            if cursor != self.next.len() { return Err(Error::Ownership); }
            std::mem::swap(&mut self.poses, &mut self.next);
            std::mem::swap(&mut self.cycle_poses, &mut self.next_cycles);
            self.traffic_cycles=traffic_cycles;
            Ok(())
        })();
        self.latch(result)
    }
    #[allow(
        dead_code,
        reason = "Additive cycle host API; old main keeps its four-wheel path"
    )]
    pub fn refresh_poses_with_cycles(
        &mut self,
        motion: &NativeMotion,
        traffic: &mut NativeTraffic,
        world: &impl Ground,
        state: &mut cycles::NativeCycleContacts,
    ) -> Result<(), Error> {
        self.refresh_poses(motion, traffic, world)?;
        let result = state.refresh_poses().map_err(Error::Cycle);
        self.latch(result)
    }

    #[allow(
        dead_code,
        reason = "Controlled native host adopts this additive owner API"
    )]
    pub fn retained_transform(&self, key: Key) -> Option<presentation::Transform> {
        self.host_transforms
            .iter()
            .flatten()
            .find(|p| p.0 == key)
            .map(|p| p.1)
            .or_else(|| {
                if let Key::City(id) = key {
                    self.poses
                        .iter()
                        .find(|p| p.id == id)
                        .map(|p| p.transform)
                        .or_else(|| {
                            self.cycle_poses
                                .iter()
                                .find(|p| p.id == id)
                                .map(|p| p.transform)
                        })
                } else {
                    None
                }
            })
    }
    /// Original parked support may leave residency: retain only its genuine pose,
    /// never freeze a different ready controlled actor or synthesize a floor.
    #[allow(
        dead_code,
        reason = "Controlled native host adopts this additive owner API"
    )]
    pub fn presentation_readiness_owned(
        &mut self,
        motion: &NativeMotion,
        traffic: &mut NativeTraffic,
        host: &impl native_motion::HostBodies,
        world: &impl Ground,
    ) -> Result<PresentationReadiness, Error> {
        let mut ready =
            self.presentation_readiness(motion, traffic, world)? == PresentationReadiness::Ready;
        let keys = host.keys();
        if host.external_count() > 1024 {
            return self.latch(Err(Error::Limit));
        }
        for index in 0..keys.len() + host.external_count() {
            let key = if index < keys.len() {
                let Some(key) = keys[index] else { continue };
                key
            } else {
                host.external_key(index - keys.len())
                    .ok_or(Error::Ownership)?
            };
            let b = host.body(key).ok_or(Error::Ownership)?;
            sop_core::driving::body_contact::validate(b.car).map_err(|_| Error::Pose)?;
            if b.support.height.is_none_or(|h| !h.is_finite()) {
                return self.latch(Err(Error::Pose));
            }
            if let Key::City(id) = key
                && (motion.loose().iter().any(|v| v.vehicle().id() == id)
                    || traffic.vehicle(id).is_some())
            {
                return self.latch(Err(Error::Ownership));
            }
            match presentation::car_transform(b.car, b.support, world) {
                Ok(_) => (),
                Err(presentation::ExtractError::Unready)
                    if !host.controls(key)
                        && b.transform
                            .or_else(|| self.retained_transform(key))
                            .is_some() => {}
                Err(presentation::ExtractError::Unready) => ready = false,
                Err(_) => return self.latch(Err(Error::Pose)),
            }
        }
        Ok(if ready {
            PresentationReadiness::Ready
        } else {
            PresentationReadiness::SupportUnavailable
        })
    }
    #[allow(
        dead_code,
        reason = "Controlled native host adopts this additive owner API"
    )]
    pub fn refresh_poses_owned(
        &mut self,
        motion: &NativeMotion,
        traffic: &mut NativeTraffic,
        host: &mut impl native_motion::HostBodies,
        world: &impl Ground,
    ) -> Result<(), Error> {
        if self.presentation_readiness_owned(motion, traffic, host, world)?
            != PresentationReadiness::Ready
        {
            return Err(Error::Motion(native_motion::Error::Unready));
        }
        self.refresh_ready_poses(motion, traffic, host, world)
    }

    /// At the end of an already committed city tick, a stream transition
    /// can leave presentation support temporarily unavailable. Keep the
    /// previous complete picture until extraction can publish all owners.
    /// No clocks run here and no part of the city tick may be replayed.
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn publish_city_picture(
        &mut self,
        motion: &NativeMotion,
        traffic: &mut NativeTraffic,
        host: &mut impl native_motion::HostBodies,
        world: &impl Ground,
        contacts: Option<&mut cycles::NativeCycleContacts>,
    ) -> Result<PresentationReadiness, Error> {
        let ready=self.presentation_readiness_owned(motion, traffic, host, world)?;
        if ready==PresentationReadiness::Ready {
            self.refresh_ready_poses(motion, traffic, host, world)?;
            if let Some(state)=contacts {
                self.latch(state.refresh_poses().map_err(Error::Cycle))?;
            }
        }
        Ok(ready)
    }

    /// Called before any door, controlled rider or ambient rider clock.
    /// No world step, streaming publication or roster edit can intervene
    /// between this call and prepare_cycle_frame in the same App refresh.
    #[cfg(not(target_arch="wasm32"))]
    pub(crate) fn stage_picture(
        &mut self,
        motion: &NativeMotion,
        traffic: &mut NativeTraffic,
        host: &impl native_motion::HostBodies,
        world: &impl Ground,
    ) -> Result<Option<ReadyPicture>, Error> {
        Ok((self.presentation_readiness_owned(motion, traffic, host, world)?
            == PresentationReadiness::Ready).then(|| ReadyPicture {
                agents: traffic.agents().len(),
                loose: motion.loose().len(),
                ground: traffic.picture_ground(),
            }))
    }

    /// The intervening door and rider clocks cannot change owner, support
    /// or XY. Re-extract two-wheel poses AFTER advancing lean.
    /// Traffic publication still checks each staged four-wheeler's ID/class.
    /// A successful rider claim still requires its own new preflight.
    #[cfg(not(target_arch="wasm32"))]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare_cycle_frame(
        &mut self,
        ready: ReadyPicture,
        motion: &mut NativeMotion,
        traffic: &mut NativeTraffic,
        host: &mut impl native_motion::HostBodies,
        world: &impl Ground,
        state: &mut cycles::NativeCycleContacts,
        clock: impl FnOnce() -> anyhow::Result<Option<f64>>,
        drawn: &impl Fn(&CityVehicle) -> bool,
        owns: &impl Fn(CityActorId) -> bool,
    ) -> anyhow::Result<Option<f64>> {
        anyhow::ensure!(traffic.agents().len() == ready.agents && motion.loose().len() == ready.loose,
            "vehicle roster changed during presentation");
        let Some(dt) = clock()? else { return Ok(None) };
        self.advance_cycle_picture(traffic, motion, dt, owns, drawn)
            .map_err(|e| anyhow::anyhow!("cycle render clock: {e:?}"))?;
        // The single-use admission spans the same immutable Ground as its
        // preflight. Re-evaluate the exact key after the rider clock, using
        // a newer explicit host revision in preference to the admitted one.
        let revision = traffic.picture_ground().or(ready.ground);
        traffic.with_picture_ground(revision, |traffic|
            self.refresh_ready_poses(motion, traffic, host, world))
            .map_err(|e| anyhow::anyhow!("cycle pre-claim poses: {e:?}"))?;
        self.latch(state.refresh_poses().map_err(Error::Cycle))
            .map_err(|e| anyhow::anyhow!("cycle contacts: {e:?}"))?;
        Ok(Some(dt))
    }

    fn refresh_ready_poses(
        &mut self,
        motion: &NativeMotion,
        traffic: &mut NativeTraffic,
        host: &mut impl native_motion::HostBodies,
        world: &impl Ground,
    ) -> Result<(), Error> {
        let mut next = [None; 2];
        for (i, key) in host.keys().into_iter().flatten().enumerate() {
            let b = host.body(key).ok_or(Error::Ownership)?;
            let transform = match presentation::car_transform(b.car, b.support, world) {
                Ok(p) => {
                    if !b.held {
                        host.refresh_transform(key, world).map_err(Error::Motion)?;
                    }
                    p
                }
                Err(presentation::ExtractError::Unready) if !host.controls(key) => b
                    .transform
                    .or_else(|| self.retained_transform(key))
                    .ok_or(Error::Pose)?,
                Err(_) => return self.latch(Err(Error::Pose)),
            };
            next[i] = Some((key, transform));
        }
        for index in 0..host.external_count() {
            let key = host.external_key(index).ok_or(Error::Ownership)?;
            let b = host.body(key).ok_or(Error::Ownership)?;
            if !b.held {
                host.refresh_transform(key, world).map_err(Error::Motion)?;
            }
        }
        // No Traffic movement between preflight and here. The only possible
        // change was to two-wheel presentation, refreshed at publication.
        self.refresh_pose_set(motion, traffic, world,true)?;
        self.host_transforms = next;
        Ok(())
    }
    #[allow(
        dead_code,
        reason = "Controlled host preserves the existing real bag pose refresh"
    )]
    pub fn refresh_poses_owned_with_cycles(
        &mut self,
        motion: &NativeMotion,
        traffic: &mut NativeTraffic,
        host: &mut impl native_motion::HostBodies,
        world: &impl Ground,
        state: &mut cycles::NativeCycleContacts,
    ) -> Result<(), Error> {
        self.refresh_poses_owned(motion, traffic, host, world)?;
        let result = state.refresh_poses().map_err(Error::Cycle);
        self.latch(result)
    }
    pub fn scratch_bytes(&self) -> usize {
        Self::continuation_bytes()+self.external.capacity() * std::mem::size_of::<ExternalBody>()
            + (self.poses.capacity() + self.next.capacity()) * std::mem::size_of::<Pose>()
            + (self.cycle_poses.capacity() + self.next_cycles.capacity())
                * std::mem::size_of::<CyclePose>()
            + self.colors.capacity() * std::mem::size_of::<Option<(CityActorId, [f32; 4])>>()
            + (self.seen.capacity()*8).div_ceil(7).next_power_of_two() * (std::mem::size_of::<CityActorId>()+1)+32
    }
    pub fn status(&self, motion: &NativeMotion) -> serde_json::Value {
        self.command_status(motion, false)
    }

    pub(crate) fn command_status(&self, motion: &NativeMotion, brief: bool) -> serde_json::Value {
        let c = motion.counters();
        serde_json::json!({"loose_life":{"sequence":motion.source_loose_life_sequence(),"original_waited":motion.source_original_standing().seconds()},"profile":"native_known_actors","fault":self.fault.map(|e|format!("{e:?}")).or_else(||motion.fatal().map(|e|format!("{e:?}"))),
            "motion_cpu_credit":motion.retained_credit_bytes(),"loose":motion.loose().len(),"reserved_returns":motion.reserved_returns(),"poses":native_traffic::CommandPoses(&self.poses, brief),"cycles":self.loose_cycle_poses(),"cycle_poses":self.loose_cycle_poses(),"skipped_contacts":self.skipped,
            "events":motion.events().iter().map(|e|serde_json::json!({"a":format!("{:?}",e.a),"b":format!("{:?}",e.b),"detached":e.detached,"detached_source":e.detached_source,"hit":e.contact.hit,"crash":e.crash,"mass":e.mass,"point":e.contact.point,"normal":e.contact.normal,"kinematic_a":e.kinematic_a,"kinematic_b":e.kinematic_b})).collect::<Vec<_>>(),
            "counters":{"queries":c.queries,"candidates":c.candidates,"pairs":c.pairs,"moved":c.moved,"held":c.held,"resumed":c.resumed,
                "standing_queries":c.standing_queries,"standing_circles":c.standing_circles,"standing_hits":c.standing_hits,"standing_resolved":c.standing_resolved,"standing_work":c.standing_work},
            "held":motion.loose().iter().filter(|v|v.held()).map(|v|v.vehicle().id()).collect::<Vec<_>>(),
            "external_retired_before_effects":c.external_retired_before_effects,
            "tram_event_graph_bytes":motion.tram_event_reservation_bytes(),
            "body_states":motion.loose().iter().map(|v|serde_json::json!({"id":v.vehicle().id(),"settled":v.settled(),"held":v.held(),"hold_reason":v.hold_reason().map(|r|format!("{r:?}"))})).collect::<Vec<_>>(),
            "bridge_graph_bytes":self._memory.bytes(),"scratch_bytes":self.scratch_bytes()+motion.scratch_bytes()})
    }
}
