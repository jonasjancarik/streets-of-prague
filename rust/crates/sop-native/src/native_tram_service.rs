//! One real scheduled service/ride owner. No second mover, private traffic IDs,
//! copied Game or persisted ride state is introduced here.
use crate::native_tram_picture::Pictures;
use sop_app::sound::tram_actor::{Actor as TramActor,Part as TramPart};
use anyhow::{Context,Result, ensure};
use sop_core::{
    clock::Clock,
    money::{PidRide, Wallet},
    network::{GraphBudget, GraphMemory, NetworkError},
    play::Game,
    trams::{MAX_TRAMS, Part, Ride, Scene, Service, TramId, WorldSteps},
};
use sop_world::{models::tram_service::PreparedTrams, tram_service::PreparedService};
use std::{mem::size_of, sync::Arc};
#[path="native_tram_blockage.rs"]
pub(crate) mod blockage;
#[path="native_tram_passengers.rs"]
mod passengers;
#[cfg(all(test,feature="rapier-physics"))]
#[path="native_tram_driving_tests.rs"]
mod driving_tests;
#[cfg(all(test,feature="rapier-physics"))]
#[path="native_tram_physics_tests.rs"]
mod physics_tests;
#[cfg(feature="rapier-physics")]
#[path="native_tram_physics.rs"]
mod physics;
#[cfg(feature="rapier-physics")]
#[path="native_tram_clearance.rs"]
pub(crate) mod clearance;
#[cfg(feature="rapier-physics")]
#[path="native_tram_parking.rs"]
mod parking;
#[cfg(feature="rapier-physics")]
pub(crate) const PARKING_REACH: f64 = 8.;
/// Fixed native runtime envelope for the authenticated 442-actor/2,552-halt bank.
/// The map of 23 December needs 17.2 MB: its lines carry about four times the points.
/// Additional candidate storage is charged while it coexists with the live owner.
pub const RUNTIME_STAGING_BYTES: usize = 32 * 1024 * 1024;
pub(crate) const ALONG: [f64; 7] = [-3.85, -2.57, -1.28, 0., 1.28, 2.57, 3.85];
/// Rapier uses each section's height. Source main.ts tests all 21 circles
/// against levels[1].gz, including the front and rear on grades. Retain the
/// union so either consumer can require this same parked owner before solve.
#[cfg(feature = "rapier-physics")]
fn parked_part_relevant(
    car_height: Option<f64>,
    section: usize,
    height: impl Fn(usize) -> Option<f64>,
) -> bool {
    use sop_core::driving::body_contact::apart;
    !apart(car_height, height(section)) || (section != 1 && !apart(car_height, height(1)))
}

#[cfg(all(test, feature = "rapier-physics"))]
#[test]
fn parked_tram_grade_preserves_both_contact_queries() {
    // At 3 m the Source floors still touch. Unknown support is conservative.
    for front in [None, Some(-3.01), Some(3.), Some(7.)] {
        for middle in [None, Some(-4.), Some(0.), Some(3.01)] {
            for rear in [None, Some(-3.), Some(4.)] {
                let heights: [Option<f64>; 3] = [front, middle, rear];
                let near = |h: Option<f64>| h.is_none_or(|z| z.abs() <= 3.);
                for i in 0..3 {
                    assert_eq!(
                        parked_part_relevant(Some(0.), i, |j| heights[j]),
                        near(middle) || near(heights[i])
                    );
                    assert!(parked_part_relevant(None, i, |j| heights[j]));
                }
            }
        }
    }
}

pub use crate::native_motion::trams::{TramBody as Body, TramKey as Key};
#[derive(Clone, Copy, serde::Serialize)]
pub struct Landing {
    pub tram: TramId,
    pub route: usize,
    pub halt: usize,
    pub exit: [f64; 2],
    pub point: [f64; 2],
}
pub struct Seat {
    pub part: Part,
    pub velocity: [f64; 2],
}
pub struct State {
    pub net:Arc<sop_core::trams::manual::TrackNet>,
    pub passengers:passengers::Passengers,
    pub controls:sop_core::trams::manual::Controls,
    pub takeovers:u64,
    pub last_driver:Option<sop_core::city_identity::CityActorId>,
    audio_growth:Vec<GraphMemory>,
    #[cfg(feature="rapier-physics")]
    physics:physics::Physics,
    #[cfg(feature="rapier-physics")]
    clearance:clearance::Clearance,
    epoch: u32,
    scope: Arc<()>,
    serial: u32,
    pub prepared: Arc<PreparedService>,
    pub models: Arc<PreparedTrams>,
    pub service: Service,
    pub ride: Ride,
    /// Optical magnification around the driver's look direction.
    pub cab_zoom:f64,
    pub pid: PidRide,
    pub board: sop_core::trams::board::Board,
    pub pictures: Pictures,
    bodies: Vec<Body>,
    obstacles: Vec<sop_core::traffic::Obstacle>,
    audio_rows: Vec<TramActor>,
    body_sequence: u64,
    world_steps: u64,
    real_frames: u64,
    boardings: u64,
    alightings: u64,
    fault: Option<String>,
    pub last_landing: Option<Landing>,
    constructor_draws: usize,
    constructor_population: usize,
    constructor_clock: f64,
    _memory: GraphMemory,
}
impl crate::native_crowd::TramView for State {
    fn rail_bodies(&self, visit: &mut sop_core::crowd::RailBodyVisitor<'_>) {
        for t in self.bodies() {
            visit(&t.parts, &t.heights);
        }
    }

    fn rail_doors(&self) -> Option<([Part; 6], u8)> {
        self.passengers.door_warning(&self.service, self.ride.vehicle)
    }

    fn rail_paths(&self, visit: &mut dyn FnMut([Part; 4], f64)) {
        for body in self.bodies() {
            let Some(actor) = self.service.actor(body.key.id()) else {
                continue;
            };
            let front = self.service.front(actor);
            // Match Service::clear even on a switch or a detached manual route.
            visit(
                std::array::from_fn(|i| self.service.path_at(actor, front + 1. + i as f64 * 3.5)),
                actor.speed,
            );
        }
    }
}

impl State {
    pub(crate) fn scripted_fault(&self)->Option<&str>{self.fault.as_deref()}
    /// A rostered duty starts already seated, before the first gameplay
    /// step. There is no sampled five-stop mission card on that first frame.
    pub(super) fn driver_mission_card(&self)->bool {
        self.driving() && !self.service.trip().is_some_and(|t|
            !t.phase.finished() && self.ride.vehicle==Some(t.tram))
    }
    /// Borrow the SAME manual tram/passenger owner for the mission's Source
    /// phase. No body lookup, passenger mutation, timer or RNG is performed.
    pub fn mission(&self,epoch:u32)->Result<Option<sop_core::tram_mission::Observation<'_>>>{
        let Some(id)=self.ride.vehicle.filter(|id|self.service.driven(*id))else{return Ok(None);};
        ensure!(epoch==self.epoch,"actual tram mission epoch");
        let vehicle=self.service.actor(id).context("actual driven mission tram")?;
        let manual=vehicle.manual.as_ref().context("actual manual mission tram")?;
        if manual.duty.is_some() { return Ok(None); }
        let p=self.seat()?.context("actual driven mission seat")?.part;
        let at=self.passengers.at.map(|n|self.passengers.mission_stop(&self.service,n)).transpose()?.map(|s|s.key);
        let next=self.passengers.next.map(|(n,_)|self.passengers.mission_stop(&self.service,n)).transpose()?;
        let result=sop_core::tram_mission::Observation{epoch:u64::from(epoch),scope:&self.scope,vehicle:id,point:[p.x,p.y],doors:manual.doors,at,next,on:self.passengers.on,off:self.passengers.off};
        result.validate()?;Ok(Some(result))
    }
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        epoch: u32,
        serial: u32,
        prepared: Arc<PreparedService>,
        models: Arc<PreparedTrams>,
        budget: &GraphBudget,
        clock: &Clock,
        random: &mut impl FnMut() -> f64,
    ) -> Result<Self> {
        ensure!(serial > 0, "tram source lifetime serial");
        // Every fallible retained allocation precedes the first Source constructor draw.
        let memory = budget.reserve_memory(
            size_of::<Self>()
                + MAX_TRAMS
                    * (size_of::<Body>()
                        + 21 * size_of::<sop_core::traffic::Obstacle>()
                        + size_of::<TramActor>())
                + 2 * size_of::<usize>(),
        )?;
        let pictures = Pictures::new(&models, &prepared.lines, budget)?;
        let bodies = Vec::with_capacity(MAX_TRAMS);
        let obstacles = Vec::with_capacity(MAX_TRAMS * 21);
        let audio_rows = Vec::with_capacity(MAX_TRAMS);
        let board = sop_core::trams::board::Board::new_all(prepared.lines.clone(), budget)?;
        let net=Arc::new(sop_core::trams::manual::TrackNet::new(&prepared.lines,budget)?);
        let passengers=passengers::Passengers::new(&prepared.lines,budget)?;
        #[cfg(feature="rapier-physics")]
        let physics=physics::Physics::new(&models,budget)?;
        let peak = size_of::<Self>()
                + bodies.capacity() * size_of::<Body>()
                + obstacles.capacity() * size_of::<sop_core::traffic::Obstacle>()
                + audio_rows.capacity() * size_of::<TramActor>()
                + pictures.retained_bytes()
                - size_of::<Pictures>()
                + board.retained_bytes()
                - size_of::<sop_core::trams::board::Board>()
                + Service::reservation_bytes(&prepared.lines)?
                + net.retained_bytes()+passengers.retained_bytes()
                + {#[cfg(feature="rapier-physics")]{physics.heap_bytes()}#[cfg(not(feature="rapier-physics"))]{0}};
        ensure!(
            peak <= RUNTIME_STAGING_BYTES,
            "tram runtime constructor peak of {peak} bytes exceeds the reserved {RUNTIME_STAGING_BYTES}"
        );
        let mut constructor_draws = 0;
        let service = Service::new_all(prepared.lines.clone(), budget, clock, &mut || {
            constructor_draws += 1;
            random()
        })?;
        let constructor_population = service.actors().len();
        Ok(Self {
            net,passengers,controls:Default::default(),takeovers:0,last_driver:None,audio_growth:Vec::new(),
            #[cfg(feature="rapier-physics")]
            physics,
            #[cfg(feature="rapier-physics")]
            clearance:Default::default(),
            epoch,
            scope: Arc::new(()),
            serial,
            prepared,
            models,
            service,
            ride: Default::default(),
            cab_zoom:1.,
            pid: Default::default(),
            board,
            pictures,
            bodies,
            obstacles,
            audio_rows,
            body_sequence: 0,
            world_steps: 0,
            real_frames: 0,
            boardings: 0,
            alightings: 0,
            fault: None,
            last_landing: None,
            constructor_population,
            constructor_draws,
            constructor_clock: clock.t,
            _memory: memory,
        })
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>()
            + self.bodies.capacity() * size_of::<Body>()
            + self.obstacles.capacity() * size_of::<sop_core::traffic::Obstacle>()
            + self.audio_rows.capacity() * size_of::<TramActor>()
            + self.service.retained_bytes()
            + self.net.retained_bytes()+self.passengers.retained_bytes()
            - size_of::<Service>()
            + self.pictures.retained_bytes()
            - size_of::<Pictures>()
            + self.board.retained_bytes()
            - size_of::<sop_core::trams::board::Board>()
            + 32
            + {#[cfg(feature="rapier-physics")]{self.physics.heap_bytes()}#[cfg(not(feature="rapier-physics"))]{0}}
    }
    pub fn epoch(&self) -> u32 {
        self.epoch
    }
    pub fn rebind(&mut self, epoch: u32) {
        self.epoch = epoch;
        self.bodies.clear();
        self.obstacles.clear();
        #[cfg(feature="rapier-physics")]
        self.physics.reset();
    }
    pub fn active(&self) -> bool {
        self.ride.vehicle.is_some()
    }
    /// Every fresh request supplies its own release mode, including X
    /// after a capacity wait. Check a delayed contact on the actual edge:
    /// the car may already be moving, unpowered or exchanging passengers.
    pub(crate) fn open_doors(
        &mut self,
        button: sop_render::tram_service::cab::Button,
        crowd: &mut crate::native_crowd::NativeCrowd,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<bool> {
        use sop_render::tram_service::cab::Button;
        use sop_core::trams::t15::Supply;
        let Some(id) = self.ride.vehicle else {return Ok(false);};
        let demand = matches!(button, Button::Release | Button::RailRelease);
        let active = self.passengers.vehicle == Some(id);
        if self.passengers.open_pending() || (!active && self.passengers.at_vehicle(&self.service,id).is_none()) {
            return Ok(false);
        }
        let Some(v) = self.service.actor_mut(id) else {return Ok(false);};
        let Some(d) = v.manual.as_mut() else {return Ok(false);};
        if d.t15.is_some_and(|c| v.speed != 0. || c.grip_position(v.speed) != -1.
            || c.panel.supply == Supply::Disconnected || c.panel.starting()) {
            return Ok(false);
        }
        if demand && (active || d.doors || d.locked) {
            // Release may interrupt closure but cannot toggle an open
            // doorway shut or manufacture a second passenger exchange.
            let Some(run) = &mut d.duty else {return Ok(false);};
            if !active && !(run.exchanged && run.closing > 0.) {return Ok(false);}
            if !run.resume_demand() {return Ok(false);}
            if active {
                run.begin_exchange();
                return Ok(true);
            }
        } else if let Some(run) = &mut d.duty {
            if run.closing > 0. && (button != Button::Open || !run.exchanged) {
                return Ok(false);
            }
            run.released = u8::from(button == Button::First);
            run.demand = demand;
        }
        self.passengers.open(&mut self.service, id, crowd, random)?;
        Ok(self.passengers.vehicle == Some(id) || self.passengers.open_pending())
    }
    pub fn driving(&self)->bool{self.ride.vehicle.is_some_and(|id|self.service.driven(id))}
    /// Source TramStreetView.eye: the canonical seat transformed by the SAME
    /// live open path, ground support, root and bogie pitch as its drawn body.
    pub fn driver_frame(&self,world:&impl sop_core::play::Ground)->Result<Option<glam::DMat4>>{
        if !self.driving(){return Ok(None);}let v=self.ride.actual(&self.service)?;
        let k=match v.kind{sop_core::trams::Kind::T15=>0,sop_core::trams::Kind::T3=>1,sop_core::trams::Kind::T14=>2,sop_core::trams::Kind::Kt8=>3,sop_core::trams::Kind::T52=>4};
        let model=&self.models.metadata.kinds[k];let spec=&model.sections[0];
        if let Some(seat)=spec.driver{
            let c=v.station+model.length/2.-spec.front-spec.length/2.;let a=self.service.path_at(v,c+spec.pivot);let b=self.service.path_at(v,c-spec.pivot);let xy=[(a.x+b.x)/2.,(a.y+b.y)/2.];
            if [xy,[a.x,a.y],[b.x,b.y]].into_iter().any(|p|!world.ready(p[0],p[1])){return Ok(None);}
            let mut support=self.pictures.support(v.id,2).unwrap_or_default();support.track_tram(world,xy[0],xy[1]);
            let hf=support.sample_bogie(world,a.x,a.y);let hb=support.sample_bogie(world,b.x,b.y);ensure!([hf,hb].into_iter().all(f64::is_finite),"actual tram cab ground");
            let root=glam::DMat4::from_translation(glam::dvec3(xy[0],(hf+hb)/2.,-xy[1]))*glam::DMat4::from_rotation_y((a.y-b.y).atan2(a.x-b.x))*glam::DMat4::from_rotation_z((hf-hb).atan2(2.*spec.pivot));
            let at=if v.manual.as_ref().is_some_and(|d|d.t15.is_some()){
                use sop_render::tram_service::cab::view;
                view::datum(seat)+view::SEATED
            }else{
                glam::dvec3(seat[0]+0.1,seat[1]+0.78,seat[2])
            };
            return Ok(Some(root*glam::DMat4::from_translation(at)));
        }
        anyhow::bail!("actual canonical tram cab has no authored driver seat")
    }
    pub fn start_duty(&mut self, budget: &GraphBudget) -> Result<()> {
        let v = self.ride.actual(&self.service)?;
        let (drive, _) = sop_core::trams::manual::Drive::lay(self.service.line_for(v), v.station, &self.net, budget)?;
        self.service.start_duty(v.id, drive)?;
        self.cab_zoom=1.;
        self.ride.destination = None;
        self.ride.scale = 1.;
        self.ride.waiting = false;
        self.pid.leave();
        Ok(())
    }
    pub fn prepare_takeover(&mut self,budget:&GraphBudget)->Result<(sop_core::trams::manual::Drive,f64)>{
        ensure!(self.active()&&!self.driving(),"actual tram passenger takeover");self.service.reserve_takeover()?;
        let need=self.service.storage_capacity();if need>self.audio_rows.capacity(){let delta=need-self.audio_rows.capacity();let credit=budget.reserve_memory(delta*size_of::<TramActor>()+size_of::<GraphMemory>())?;self.audio_growth.try_reserve_exact(1)?;self.audio_rows.try_reserve_exact(need-self.audio_rows.len())?;self.audio_growth.push(credit);}
        let v=self.ride.actual(&self.service)?;Ok(sop_core::trams::manual::Drive::lay(self.service.line_for(v),v.station,&self.net,budget)?)
    }
    pub fn commit_takeover(&mut self,drive:sop_core::trams::manual::Drive,start:f64)->Result<()>{
        let id=self.ride.vehicle.context("actual tram takeover ride")?;self.service.takeover(id,drive,start)?;
        self.cab_zoom=1.;
        self.ride.destination=None;self.ride.scale=1.;self.ride.waiting=false;self.pid.leave();self.takeovers+=1;Ok(())
    }
    pub fn key(&self, id: TramId) -> Option<Key> {
        self.service
            .actor(id)
            .map(|_| Key::new(self.scope.clone(), self.epoch, id))
    }
    pub fn owns(&self, key: &Key) -> bool {
        key.owns(&self.scope, self.epoch) && self.service.actor(key.id()).is_some()
    }
    pub fn contact_frame(&self) -> crate::native_motion::trams::Frame<'_> {
        crate::native_motion::trams::Frame::new(
            &self.scope,
            self.epoch,
            self.body_sequence,
            &self.bodies,
            self.ride.vehicle,
        ).with_driver(self.driving())
    }
    /// Conservative pre-solve activation over the SAME real Source service
    /// poses; no visibility, route/RNG advancement or body installation.
    #[cfg(feature="rapier-physics")]
    pub(crate) fn road_contacts<const PARKING: bool>(&self, at: [f64; 2], mut observe: impl FnMut(&sop_core::trams::Actor)) -> impl Fn(&sop_core::driving::Car, Option<f64>) -> bool + '_ {
        // The schedule and retained body set are immutable for this entire
        // admission pass. Select freeze_bodies(at, 430)'s cohort only once.
        let actors = self.service.actors();
        let eligible = move |v: &sop_core::trams::Actor| {
            let p = v.parts[1];
            !((p.x - at[0]).hypot(p.y - at[1]) > 430. && !self.physics.contains(v.id))
        };
        let mut local = [None; MAX_TRAMS];
        let mut count = 0;
        if actors.len() <= local.len() {
            for v in actors.iter().filter(|v| eligible(v)) {
                observe(v);
                local[count] = Some(v);
                count += 1;
            }
        } else if PARKING {
            for v in actors.iter().filter(|v| eligible(v)) { observe(v); }
        }
        move |car, height| {
            let car_radius = crate::native_physics::driver::contact_radius(car);
            let touches = |v: &sop_core::trams::Actor| {
                let travel = 2.5 * v.speed.abs() / 60.;
                v.parts.iter().enumerate().any(|(i, p)| {
                    let dx = car.x - p.x;
                    let dy = car.y - p.y;
                    let reachable = if PARKING {
                        parking::reachable(dx, dy, p.angle, car_radius + travel + 0.05)
                    } else {
                        let radius = car_radius + ALONG[ALONG.len()-1] + crate::native_motion::trams::BODY_RADIUS + travel + 0.05;
                        dx.abs() <= radius && dy.abs() <= radius && dx*dx + dy*dy <= radius*radius
                    };
                    reachable && parked_part_relevant(height, i, |part| self.body_height(v.id, part))
                })
            };
            if actors.len() > local.len() {
                actors.iter().any(|v| eligible(v) && touches(v))
            } else {
                local[..count].iter().flatten().copied().any(touches)
            }
        }
    }
    pub fn bodies(&self) -> &[Body] {
        &self.bodies
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn rigid_shove_right(&self,key:&Key)->Option<[f64;2]>{
        if !key.owns(&self.scope,self.epoch){return None;}
        self.bodies.iter().find(|b|b.key.id()==key.id()).map(|b|[b.parts[2].angle.sin(),-b.parts[2].angle.cos()])
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn prepare_physics(&mut self,clock:f64,world:&impl sop_core::play::Ground,near:&impl Fn(f64,f64,f64)->bool,input:&mut crate::native_physics::actors::Inputs,reserved:usize)->Result<Option<&'static str>>{
        self.physics.prepare(&self.service,self.epoch,self.ride.vehicle,clock,world,near,input,reserved)
    }
    #[cfg(feature="rapier-physics")]
    pub(crate) fn physics_support(&self) -> impl Iterator<Item = [[f64; 2]; 2]> + '_ {
        self.physics.needed.iter().map(|&[x0,y0,x1,y1]| [[x0,y0],[x1,y1]])
    }
    #[cfg(feature="rapier-physics")]
    fn body_height(&self,id:TramId,part:usize)->Option<f64>{self.physics.height(id,part).or_else(||self.pictures.height(id,part))}
    #[cfg(not(feature="rapier-physics"))]
    fn body_height(&self,id:TramId,part:usize)->Option<f64>{self.pictures.height(id,part)}
    /// Exactly Source trams.bodies before Traffic: all 21 actual circles and old
    /// velocity hold through this step even though the same live tram later moves.
    pub fn freeze_bodies(&mut self, at: [f64; 2], radius: f64) -> Result<u64> {
        ensure!(
            at.into_iter().chain([radius]).all(f64::is_finite)
                && radius >= 0.
                && self.body_sequence < u64::MAX,
            "tram source body frame"
        );
        self.bodies.clear();
        self.obstacles.clear();
        ensure!(self.service.actors().iter().filter(|v|{let p=v.parts[1];(p.x-at[0]).hypot(p.y-at[1])<=radius}).count()<=MAX_TRAMS,"exact frozen local tram body capacity exceeded");
        for v in self.service.actors() {
            let p = v.parts[1];
            let retained=false;
            #[cfg(feature="rapier-physics")]
            let retained=retained||self.physics.contains(v.id);
            if (p.x - at[0]).hypot(p.y - at[1]) > radius&&!retained {
                continue;
            }
            let mut circles = [[0.; 2]; 21];
            for (n, p) in v.parts.iter().enumerate() {
                for (i, d) in ALONG.iter().enumerate() {
                    circles[n * 7 + i] = [p.x + p.angle.cos() * d, p.y + p.angle.sin() * d];
                }
            }
            let height=self.body_height(v.id,1);let heights=std::array::from_fn(|i|self.body_height(v.id,i));
            self.bodies.push(Body {
                key: Key::new(self.scope.clone(), self.epoch, v.id),
                point: [p.x, p.y],
                velocity: [p.angle.cos() * v.speed, p.angle.sin() * v.speed],
                height,
                circles,
                parts: v.parts,
                heights,
                shove: v.shove,
                shove_count: v.shove_count,
            });
        }
        for t in &self.bodies {
            for p in &t.circles {
                self.obstacles.push(sop_core::traffic::Obstacle {
                    x: p[0],
                    y: p[1],
                    z: None,
                    r: 1.25,
                    vx: t.velocity[0],
                    vy: t.velocity[1],
                    kind: sop_core::traffic::ObstacleKind::Tram,
                    car_key: None,
                    piece_key: None,
                });
            }
        }
        self.body_sequence += 1;
        Ok(self.body_sequence)
    }
    /// Source trams.bodies frozen circles, without impersonating a car/person ID.
    pub fn obstacles(&self) -> &[sop_core::traffic::Obstacle] {
        &self.obstacles
    }
    pub(crate) fn copy_traffic(&self, traffic: &mut crate::native_traffic::NativeTraffic) -> Result<()> {
        use sop_core::traffic::rail_crossing::left_turn::Course;
        traffic.set_trams(self.obstacles(), &self.ride)?;
        traffic.set_tram_courses(|i| {
            let body = &self.bodies[i];
            let actor = self.service.actor(body.key.id()).expect("just frozen tram");
            let front = self.service.front(actor);
            let speed = if actor.ghost > 0. { 0. } else { actor.speed };
            // Scheduled cars stop at the next platform before continuing.
            // A manually driven cab can pass the marker, so keep its full path.
            let ahead = if actor.manual.is_none() {
                let line = self.service.line_for(actor);
                line.ahead(front, line.halts[actor.halt].station)
            } else {
                f64::INFINITY
            };
            let course = Course::until(body.heights[2], speed, ahead, |d| {
                let p = self.service.path_at(actor, front + d);
                [p.x, p.y]
            });
            (course, body.heights)
        });
        #[cfg(feature = "rapier-physics")]
        { traffic.tram_return = self.returning_driver(); }
        Ok(())
    }
    /// Actual Traffic/Crowd providers and the one shared RNG; rail motion only.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        clock: &Clock,
        dt: f64,
        at: [f64; 2],
        radius: f64,
        scene: &impl Scene,
        waiting: bool,
        random: &mut impl FnMut() -> f64,
    ) -> Result<f64> {
        ensure!(
            self.fault.is_none() && self.world_steps < u64::MAX,
            "tram fused step owner"
        );
        // Physics snapshots are ordered rear to front. Never infer slope from
        // rendered LODs, whose supports may not be refreshed at every fixed step.
        #[cfg(feature="rapier-physics")]
        if let Some(id) = self.ride.vehicle
            && let Some(v) = self.service.actor_mut(id)
            && let Some(c) = v.manual.as_mut().and_then(|d| d.t15.as_mut())
        {
            c.grade = match (self.physics.height(id, 2), self.physics.height(id, 0)) {
                (Some(front), Some(rear)) => ((front - rear) / (2. * sop_core::trams::STEP)).clamp(-0.1, 0.1),
                _ => 0.,
            };
        }
        self.service.drive_steps(dt,self.ride.vehicle,self.controls,&self.net)?;
        let hit=self.ride.vehicle.and_then(|id|self.service.actor_mut(id)).and_then(|v|v.manual.as_mut()).map_or(0.,|d|std::mem::replace(&mut d.hit,0.));
        if hit>0. && let Some(id)=self.ride.vehicle {self.service.line9_incident(id);}
        if let Err(e) = self
            .service
            .update(clock, dt, at, radius, scene, waiting, random)
        {
            self.fault = Some(e.to_string());
            return Err(e.into());
        }
        for body in &mut self.bodies {
            if let Some(v) = self.service.actor(body.key.id()) {
                body.parts = v.parts;
                body.shove = v.shove;
                body.shove_count = v.shove_count;
            }
        }
        self.world_steps += 1;
        Ok(hit)
    }
    /// Called ONCE before all real-frame world substeps. No elapsed time or RNG is
    /// consumed by status/selection, nor by the read-only route commands.
    pub fn frame_steps(
        &mut self,
        real_dt: f64,
        held: bool,
        fast: bool,
        loaded: &mut impl FnMut([f64; 2]) -> Result<bool, NetworkError>,
    ) -> Result<WorldSteps> {
        ensure!(self.real_frames < u64::MAX, "tram real frame sequence");
        let dt = if held { 0. } else { real_dt };
        let mut ride = self.ride;
        let scale = if self.active() {
            ride.speed_up(&self.service, dt, fast, loaded)?
        } else {
            1.
        };
        let steps = WorldSteps::new(real_dt, scale, held)?;
        self.ride = ride;
        self.real_frames += 1;
        Ok(steps)
    }
    pub fn begin_real_frame(&mut self, real_dt: f64) -> Result<()> {
        ensure!(
            real_dt.is_finite() && (0. ..=0.25).contains(&real_dt),
            "tram real frame dt"
        );
        self.pid.update(real_dt);
        Ok(())
    }
    pub fn finish_real_frame(&mut self, real_dt: f64) -> Result<()> {
        ensure!(
            real_dt.is_finite() && (0. ..=0.25).contains(&real_dt),
            "tram real frame dt"
        );
        if self.active() {
            self.ride.watch(&self.service, real_dt)?;
        }
        Ok(())
    }
    pub fn boardable(&self, game: &Game) -> Option<TramId> {
        if game.driving || game.boarding.active() || game.paused || self.active() {
            None
        } else {
            Ride::boardable(&self.service, [game.walker.x, game.walker.y])
        }
    }
    /// Inspector capacity/appearance is preflighted by Main before this operation.
    /// The actual renderer receipt is required here for every NEW boarding.
    pub fn board(
        &mut self,
        renderer: &sop_render::Renderer,
        game: &Game,
        id: TramId,
        wallet: &mut Wallet,
        now: f64,
    ) -> Result<()> {
        self.board_with(game,id,wallet,now,|source|renderer.trams_admission(source).map(|_|()))
    }
    /// Borrow the caller's authentic same-model picture admission. The Native
    /// Renderer wrapper preserves its current validation and call order.
    pub fn board_with(&mut self,game:&Game,id:TramId,wallet:&mut Wallet,now:f64,admit:impl FnOnce(&PreparedTrams)->Result<()>)->Result<()>{
        ensure!(
            self.boardable(game) == Some(id) && self.boardings < u64::MAX,
            "tram actual boarding candidate"
        );
        admit(&self.models)?;
        self.ride.board(&mut self.service, id)?;
        self.pid.board(wallet, now);
        self.boardings += 1;
        Ok(())
    }
    pub fn pick(&mut self, step: i32) -> Result<()> {
        self.ride.pick(&self.service, step)?;
        Ok(())
    }
    pub fn request_stop(&mut self) -> Result<()> {
        self.ride.request_stop(&self.service)?;
        Ok(())
    }
    pub fn can_leave(&self) -> Result<bool> {
        Ok(self.ride.can_leave(&self.service)?
            && !(self.ride.actual(&self.service)?.on_duty() && self.passengers.open_pending()))
    }
    pub fn exit_point(&self) -> Result<Part> {
        Ok(self.ride.exit_point(&self.service)?)
    }
    /// Main has already prepared the real shared nearestWalkable landing and person
    /// authority. This commits only the genuine ride cursor, never moves a walker.
    pub fn leave(&mut self) -> Result<()> {
        ensure!(self.alightings < u64::MAX, "tram alighting count");
        self.ride.leave(&mut self.service)?;
        self.passengers.clear_stop_labels();
        self.pid.leave();
        self.alightings += 1;
        Ok(())
    }
    /// Actual death/arrest/teleport end, including moving exits; no normal E override.
    pub fn interrupted(&mut self) {
        if let Some(id)=self.ride.vehicle{let _=self.service.leave_manual(id);}
        if let Some(id) = self.ride.vehicle
            && let Some(v) = self.service.actor_mut(id)
        {
            v.rider = false;
            v.hold = false;
        }
        self.ride = Default::default();
        self.passengers.clear_stop_labels();
        self.pid.leave();
    }
    pub fn seat(&self) -> Result<Option<Seat>> {
        if !self.active() {
            return Ok(None);
        }
        let (p, velocity) = self.ride.seat(&self.service)?;
        // Source Ride.seat copies only the real middle-part position, heading and
        // velocity. The shared walker support owner samples this new XY; a prior
        // rendered tram height must never become a fabricated player ground.
        Ok(Some(Seat { part: p, velocity }))
    }

    pub fn desk_audio(&self, clock:f64) -> Option<crate::audio::TramDesk> {
        let v = self.service.actor(self.ride.vehicle?)?;
        let drive = v.manual.as_ref()?;
        let ctl = drive.t15.as_ref()?;
        let p=&ctl.panel;
        if p.supply==sop_core::trams::t15::Supply::Disconnected {return None;}
        let velocity=(p.sweep.phase*std::f32::consts::TAU).sin().abs();
        Some(crate::audio::TramDesk {
            volume:p.volume,
            vigilance:p.vigilance.warning() || p.electrical.low_battery()
                || (p.alarm.ringing_s>0. && (clock*2.).fract()<0.42),
            warning:drive.duty.as_ref().is_some_and(|r| r.warning>0. || r.caution!=0),
            sand:p.sand.active,
            indicator:(p.hazards||p.turn!=0) && (clock*1.35).fract()<0.52,
            announce:p.announcement>0.,
            intercom:p.intercom.ringing(),
            brush:velocity*if p.sweep.mode==3 {1.}else{0.65},
            position:p.sweep.position(),
            pump:p.sweep.spray>0.,
            blower:p.equipment.blower,
        })
    }

    pub fn audio(&mut self) -> Result<&[TramActor]> {
        self.audio_rows.clear();
        for v in self.service.actors() {
            ensure!(v.id.0 <= u64::from(u32::MAX), "tram audio lifetime key");
            self.audio_rows.push(TramActor {
                key: (u64::from(self.serial) << 32) | v.id.0,
                parts: v.parts.map(|p| TramPart {
                    x: p.x,
                    y: p.y,
                    angle: p.angle,
                }),
                speed: v.speed,
                dwell: v.dwell,
                halt: u32::try_from(v.halt)?,
                front: self.service.front(v),
                halt_ahead: self.service.line_for(v).halts.get(v.halt).filter(|_|v.manual.is_none()).map(|h| {
                    self.service
                        .line_for(v)
                        .ahead(self.service.front(v), h.station)
                }),
                ring: v.ring,
                spotted: v.spotted,
                for_player: v.for_player,
                blocker: v.blocker.is_some(),
            });
        }
        Ok(&self.audio_rows)
    }
    pub fn status(&self) -> serde_json::Value {
        self.command_status(false)
    }
    pub fn command_status(&self, brief: bool) -> serde_json::Value {
        #[cfg(not(feature="rapier-physics"))]
        let physics=serde_json::Value::Null;
        #[cfg(feature="rapier-physics")]
        let physics=self.physics.status();
        #[cfg(feature="rapier-physics")]
        let clearance=self.clearance.status();
        #[cfg(not(feature="rapier-physics"))]
        let clearance=serde_json::Value::Null;
        let mut reply = serde_json::json!({"profile":"native_known_all_source_tram_services","physics":physics,"rail_clearance":clearance,"epoch":self.epoch,"scope":self.serial,"lines":self.service.lines().iter().map(|l|serde_json::json!({"ref":l.reference,"from":l.from,"to":l.to,"colour":l.colour,"halts":l.halts.len()})).collect::<Vec<_>>(),"population_capacity":self.prepared.population_capacity,"constructor_population":self.constructor_population,"constructor_draws":self.constructor_draws,"constructor_clock":self.constructor_clock,"last_landing":self.last_landing,"destination_at":self.ride.vehicle.and_then(|id|self.service.actor(id)).and_then(|v|self.ride.destination.and_then(|h|{let line=self.service.line_for(v);line.halts.get(h).map(|halt|{let p=line.at(halt.station);serde_json::json!({"route":v.line,"halt":h,"name":halt.name,"point":[p.x,p.y]})})})),"actors":null,"last_driver":self.last_driver,"driving":self.driving(),"trip":self.service.trip(),"takeovers":self.takeovers,"manual":self.ride.vehicle.and_then(|id|self.service.actor(id)).and_then(|v|v.manual.as_ref()).map(|d|serde_json::json!({"duty":d.duty,"t15":d.t15,"options":d.options,"preference":d.preference,"junction":d.junction.is_finite().then_some(d.junction),"locked":d.locked,"track_nodes":d.route.nodes.len()})),"passengers":self.passengers.status(&self.service),"track_net":serde_json::json!({"nodes":self.net.xy.len(),"edges":self.net.edges()}),"active":self.active(),"vehicle":self.ride.vehicle,"destination":self.ride.destination,"scale":self.ride.scale,"waiting":self.ride.waiting,"held":self.ride.held,"pid":self.pid.state.map(|s|match s{sop_core::money::PidState::Ticket=>"ticket",sop_core::money::PidState::Grace=>"grace",sop_core::money::PidState::Dodging=>"dodging",sop_core::money::PidState::Checked=>"checked"}),"grace":self.pid.left,"board":self.board.selected().map(|(i,h)|serde_json::json!({"route":self.board.selected_route(),"halt":i,"name":h.name,"platform":h.platform,"mine":self.board.mine.is_finite().then_some(self.board.mine),"next":self.board.next.is_finite().then_some(self.board.next),"rows":self.board.rows()})),"body_sequence":self.body_sequence,"world_steps":self.world_steps,"real_frames":self.real_frames,"boardings":self.boardings,"alightings":self.alightings,"pictures":self.pictures.status(),"fault":self.fault,"gaps":["manual_F_device_acceptance","global_circulation_density","rapier_tram_interoperability_acceptance"]});
        let actors = self.service.actors();
        if brief && self.driving() && let Ok(car) = self.ride.actual(&self.service) {
            // The longest test driver query (railLookout) tests the centre
            // of section 1 against the driven section 1 at <= 181 metres.
            // Preserve fleet order and extra space at the boundary. All
            // actual vehicles still participate in the completed tick.
            let origin = car.parts[1];
            let local = actors.iter().filter(|v| {
                let p = v.parts[1];
                v.id == car.id || v.rider
                    || !((p.x - origin.x).abs() > 200. || (p.y - origin.y).abs() > 200.)
            }).collect::<Vec<_>>();
            reply["actors"] = serde_json::json!(local);
            reply["actors_total"] = actors.len().into();
        } else {
            reply["actors"] = serde_json::json!(actors);
        }
        reply
    }
}
