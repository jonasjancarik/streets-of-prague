//! NativeKnownActors live ownership bridge. No renderer/GPU owner or substitute
//! actors live here. Main owns the Game/Clock order and keeps these CPU owners
//! across pause and GPU recovery.
use crate::{
    native_motion::{self, Key, NativeMotion, TrafficAccess},
    native_traffic::{self, BodyKey, ExternalBody, Frame, Held, NativeTraffic, Pose, Receipt},
};
use sop_core::{
    city_identity::CityActorId,
    network::{DriveGraph, NetworkError},
    play::{Game, Ground},
    presentation,
    traffic::CityVehicle,
    vehicle::FourWheelClass,
};

#[derive(Clone, Copy, Debug)]
pub enum Error {
    Traffic(NetworkError),
    Motion(native_motion::Error),
    Pose,
    Limit,
    Sequence,
    Ownership,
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
            Self::Traffic(e) => write!(f, "native traffic: {e:?}"),
            Self::Motion(e) => write!(f, "native motion: {e:?}"),
            Self::Pose => f.write_str("native body pose unavailable"),
            Self::Limit => f.write_str("native motion bridge limit"),
            Self::Sequence => f.write_str("native motion bridge phase mismatch"),
            Self::Ownership => f.write_str("duplicate native body ownership"),
        }
    }
}
impl std::error::Error for Error {}
struct Access<'a>(&'a mut NativeTraffic);
impl TrafficAccess for Access<'_> {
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
    fn take_for_shunt(&mut self, id: CityActorId) -> Option<CityVehicle> {
        self.0.take_for_shunt(id)
    }
}
pub struct NativeMotionBridge {
    external: Vec<ExternalBody>,
    poses: Vec<Pose>,
    next: Vec<Pose>,
    colors: Vec<Option<(CityActorId, [f32; 4])>>,
    seen: Vec<Option<CityActorId>>,
    pending: Option<(u64, Receipt)>,
    fault: Option<Error>,
    skipped: Option<Held>,
}
impl NativeMotionBridge {
    pub fn new() -> Result<Self, Error> {
        fn reserve<T>(n: usize) -> Result<Vec<T>, Error> {
            let mut v = Vec::new();
            v.try_reserve_exact(n).map_err(|_| Error::Limit)?;
            Ok(v)
        }
        let mut colors = reserve(1024)?;
        colors.resize(1024, None);
        let mut seen = reserve(1024)?;
        seen.resize(1024, None);
        Ok(Self {
            external: reserve(1024)?,
            poses: reserve(1024)?,
            next: reserve(1024)?,
            colors,
            seen,
            pending: None,
            fault: None,
            skipped: None,
        })
    }
    pub fn loose_poses(&self) -> &[Pose] {
        &self.poses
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
        if let Some(e) = self.fault {
            return Err(e);
        }
        if self.pending.is_some() {
            return Err(Error::Sequence);
        }
        let result = (|| {
            self.external.clear();
            for v in motion.loose() {
                if self.external.len() == 1024 {
                    return Err(Error::Limit);
                }
                self.external.push(
                    ExternalBody::from_vehicle(v.vehicle(), v.active_this_step(), v.held())
                        .map_err(Error::Traffic)?,
                );
            }
            let receipt = traffic
                .step_with_people(
                    graph,
                    world,
                    frame,
                    self.external.iter().copied(),
                    people,
                    random,
                    ready,
                )
                .map_err(Error::Traffic)?;
            self.pending = Some((traffic.step_sequence(), receipt));
            Ok(receipt)
        })();
        self.latch(result)
    }
    /// Call for the matching step_traffic receipt EVEN when updated=false.
    /// A Held receipt closes the loose phase without consulting an old hash.
    pub fn collide(
        &mut self,
        motion: &mut NativeMotion,
        traffic: &mut NativeTraffic,
        game: &mut Game,
        world: &impl Ground,
    ) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        let Some((sequence, receipt)) = self.pending.take() else {
            return Err(Error::Sequence);
        };
        if sequence != traffic.step_sequence() {
            self.fault = Some(Error::Sequence);
            return Err(Error::Sequence);
        }
        let result = if receipt.updated {
            self.skipped = None;
            motion
                .collide(game, &mut Access(traffic), world)
                .and_then(|()| motion.collide_standing(game, &mut Access(traffic), world))
                .map_err(Error::Motion)
        } else {
            self.skipped = receipt.held;
            if motion.frame_pending() {
                motion
                    .finish_frame_without_contacts()
                    .map_err(Error::Motion)
            } else {
                Ok(())
            }
        };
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
        let result = (|| {
            traffic.refresh_poses(world).map_err(Error::Traffic)?;
            self.next.clear();
            self.seen.fill(None);
            for pose in traffic.poses() {
                let slot = self
                    .seen
                    .get_mut(pose.id.slot() as usize)
                    .ok_or(Error::Limit)?;
                if slot.is_some() {
                    return Err(Error::Ownership);
                }
                *slot = Some(pose.id);
            }
            for v in motion.loose() {
                if self.next.len() == 1024 {
                    return Err(Error::Limit);
                }
                let vehicle = v.vehicle();
                let id = vehicle.id();
                let slot = self.seen.get_mut(id.slot() as usize).ok_or(Error::Limit)?;
                if slot.is_some() {
                    return Err(Error::Ownership);
                }
                *slot = Some(id);
                let c = &vehicle.car;
                let class = c.four_wheel().ok_or(Error::Pose)?.class;
                let transform = if v.held() {
                    v.retained_transform().ok_or(Error::Pose)?
                } else {
                    presentation::car_transform(c, &vehicle.support, world)
                        .map_err(|_| Error::Pose)?
                };
                let height = vehicle
                    .support
                    .height
                    .filter(|h| h.is_finite())
                    .ok_or(Error::Pose)?;
                let cached = self
                    .colors
                    .get_mut(id.slot() as usize)
                    .ok_or(Error::Limit)?;
                let color = if let Some((old, color)) = *cached
                    && old == id
                {
                    color
                } else {
                    let color = native_traffic::paint(vehicle.paint()).map_err(Error::Traffic)?;
                    *cached = Some((id, color));
                    color
                };
                self.next.push(Pose {
                    id,
                    class,
                    paint: color,
                    x: c.x,
                    y: c.y,
                    h: c.h,
                    height,
                    level: vehicle.support.level,
                    vx: c.vx,
                    vy: c.vy,
                    braking: c.braking,
                    angular_velocity: c.w,
                    loose: true,
                    broken: c.damage_state().map_or(0, |d| d.broken()),
                    transform,
                });
            }
            std::mem::swap(&mut self.poses, &mut self.next);
            Ok(())
        })();
        self.latch(result)
    }
    pub fn scratch_bytes(&self) -> usize {
        self.external.capacity() * std::mem::size_of::<ExternalBody>()
            + (self.poses.capacity() + self.next.capacity()) * std::mem::size_of::<Pose>()
            + self.colors.capacity() * std::mem::size_of::<Option<(CityActorId, [f32; 4])>>()
            + self.seen.capacity() * std::mem::size_of::<Option<CityActorId>>()
    }
    pub fn status(&self, motion: &NativeMotion) -> serde_json::Value {
        let c = motion.counters();
        serde_json::json!({"profile":"native_known_actors","fault":self.fault.map(|e|format!("{e:?}")).or_else(||motion.fatal().map(|e|format!("{e:?}"))),
            "loose":motion.loose().len(),"poses":self.poses,"skipped_contacts":self.skipped,
            "events":motion.events().iter().map(|e|serde_json::json!({"a":format!("{:?}",e.a),"b":format!("{:?}",e.b),"detached":e.detached,"hit":e.contact.hit,"crash":e.crash,"mass":e.mass,"point":e.contact.point,"normal":e.contact.normal,"kinematic_a":e.kinematic_a,"kinematic_b":e.kinematic_b})).collect::<Vec<_>>(),
            "counters":{"queries":c.queries,"candidates":c.candidates,"pairs":c.pairs,"moved":c.moved,"held":c.held,"resumed":c.resumed,
                "standing_queries":c.standing_queries,"standing_circles":c.standing_circles,"standing_hits":c.standing_hits,"standing_resolved":c.standing_resolved,"standing_work":c.standing_work},
            "held":motion.loose().iter().filter(|v|v.held()).map(|v|v.vehicle().id()).collect::<Vec<_>>(),
            "body_states":motion.loose().iter().map(|v|serde_json::json!({"id":v.vehicle().id(),"settled":v.settled(),"held":v.held(),"hold_reason":v.hold_reason().map(|r|format!("{r:?}"))})).collect::<Vec<_>>(),
            "scratch_bytes":self.scratch_bytes()+motion.scratch_bytes()})
    }
}
