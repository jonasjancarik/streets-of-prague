//! One foreground player and car; reference dt clamp and ordered updates.
pub use crate::camera::{Chase, Spring};
#[path = "native_car.rs"]
pub mod native_car;
use crate::driving::{Car, Controls};
use serde::{Deserialize, Serialize};
/// Passenger access lane beside a tram halt without a boarding island.
#[derive(Clone,Copy,Debug,Deserialize)]
pub struct TramStopLane{
    pub x:f64,pub y:f64,pub ang:f64,pub near:f64,pub far:f64,pub from:f64,pub to:f64,
}
/// Unit tangent and signed distance to the right of a tram centreline.
/// Only available inside the clearance band on the specified deck.
#[derive(Clone, Copy, Debug)]
pub struct TramTrack {
    pub along: [f64; 2],
    pub side: f64,
}

pub trait Ground {
    fn tram_track(&self, _x: f64, _y: f64, _level: i32) -> Option<TramTrack> { None }
    fn tram_level(&self,_x:f64,_y:f64)->Option<i32>{None}
    /// Is this lane sample in the envelope of a transverse tram track
    /// on the same road level? Along is the lane's unit tangent.
    fn crossing_rail(&self,_x:f64,_y:f64,_level:i32,_along:[f64;2])->bool{false}
    fn tram_stop_lanes(&self,_x:f64,_y:f64)->&[TramStopLane]{&[]}
    /// Full prepared owner coverage for a suspended Source query box. Unknown
    /// providers fail closed; sparse point probes are not whole-region proof.
    fn ready_region(&self, _bounds:[[f64;2];2])->bool {false}
    /// Search only. Permanent holes are known blocked cells, while every
    /// indexed tile must be ready before any constructor draws. A body still
    /// needs full ready_region coverage before the host may install it.
    fn placement_region_ready(&self, bounds: [[f64; 2]; 2]) -> bool {
        self.ready_region(bounds)
    }
    /// Source TileWorld.grid.at. Cold placement can retain a pending query.
    /// 254 is isolated open ground, 255 is solid. Tracked actors use cell_at.
    fn placement_cell(&self, x: f64, y: f64) -> Option<u8> {
        crate::support::project_cell(self, x, y)
    }
    /// Synchronous readers see missing membership as solid, as in tiles.ts.
    fn grid_at(&self, x: f64, y: f64) -> u8 {
        self.placement_cell(x, y).unwrap_or(255)
    }
    /// A frozen constructor may use only its original cohort across tile boundaries.
    fn walker_fence(&self,x:f64,y:f64,up:f64,_ground:Option<f64>)->Result<bool,crate::network::NetworkError>{
        self.crowd_fence(x,y,0.15,up,&|_,_|true)
    }
    fn doorstep_at(&self,_x:f64,_y:f64)->bool{false}
    fn crowd_fence(&self, _x:f64, _y:f64, _radius:f64, _up:f64, _include:&dyn Fn(i32,i32)->bool) -> Result<bool,crate::network::NetworkError> {
        Ok(false)
    }
    fn height(&self, x: f64, y: f64) -> f64;
    fn solid(&self, x: f64, y: f64) -> bool;
    /// Only a definite exclusion from the active map counts. A missing
    /// resident or a pending provider must continue to hold placement.
    fn outside_coverage(&self, _x: f64, _y: f64) -> bool { false }
    /// A known tile outside current residency, distinct from pending
    /// preparation, failed support and a provider with unknown coverage.
    fn unloaded_tile(&self, _x: f64, _y: f64) -> bool { false }
    fn ready(&self, _x: f64, _y: f64) -> bool {
        true
    }
    /// Actual prepared source carriageway field. None is unavailable, distinct
    /// from a known off-road point. Rendering/ground readiness is independent.
    fn road_at(&self, _x: f64, _y: f64) -> Option<bool> {
        None
    }
    /// Alternate starter bays require known clearance from rails and crossings.
    fn starter_bay_clear(&self, _x: f64, _y: f64) -> bool { false }
    /// Permanent props can be present before the pedestrian overlay is published.
    fn starter_furniture_clear(&self, _car: &crate::driving::Car, _z: f64) -> bool { true }
    fn terrain_height(&self, x: f64, y: f64) -> f64 {
        self.height(x, y)
    }
    /// None means absent tile data; false means loaded dry/closed water.
    fn water_at(&self, _x: f64, _y: f64) -> Option<bool> {
        None
    }
    fn water_height(&self, _x: f64, _y: f64) -> f64 {
        f64::NAN
    }
    fn rooftop_at(&self, _x: f64, _y: f64) -> f64 {
        f64::NEG_INFINITY
    }
    fn level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        if level == 0 {
            self.height(x, y)
        } else {
            f64::NAN
        }
    }
    fn raw_level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        self.level_height(x, y, level)
    }
    fn each_level(&self, _x: f64, _y: f64, _visit: &mut dyn FnMut(i32, f64)) {}
    fn has_levels(&self, _x: f64, _y: f64) -> bool {
        false
    }
    fn base_cell(&self, x: f64, y: f64) -> u8 {
        if self.solid(x, y) { 255 } else { 0 }
    }
    fn cell_at(&self, x: f64, y: f64, _level: i32, _z: f64) -> u8 {
        self.base_cell(x, y)
    }
    /// Five-point on-foot stencil. Providers with independent standing sections
    /// exclude only their own fence raster and preserve every other obstacle.
    fn walker_cell_at(&self,x:f64,y:f64,level:i32,z:f64)->u8 {
        self.cell_at(x,y,level,z)
    }
    fn revision(&self, _x: f64, _y: f64) -> u64 {
        0
    }
}
impl<T: Ground + ?Sized> Ground for std::sync::Arc<T> {
    fn tram_level(&self,x:f64,y:f64)->Option<i32>{(**self).tram_level(x,y)}
    fn tram_track(&self, x: f64, y: f64, level: i32) -> Option<crate::play::TramTrack> {
        (**self).tram_track(x, y, level)
    }
    fn crossing_rail(&self,x:f64,y:f64,level:i32,along:[f64;2])->bool{(**self).crossing_rail(x,y,level,along)}
    fn tram_stop_lanes(&self,x:f64,y:f64)->&[TramStopLane]{(**self).tram_stop_lanes(x,y)}
    fn placement_cell(&self,x:f64,y:f64)->Option<u8> { (**self).placement_cell(x,y) }
    fn walker_fence(&self,x:f64,y:f64,up:f64,ground:Option<f64>)->Result<bool,crate::network::NetworkError>{
        (**self).walker_fence(x,y,up,ground)
    }
    fn doorstep_at(&self,x:f64,y:f64)->bool{(**self).doorstep_at(x,y)}
    fn crowd_fence(&self, x:f64, y:f64, radius:f64, up:f64, include:&dyn Fn(i32,i32)->bool) -> Result<bool, crate::network::NetworkError> {
        (**self).crowd_fence(x,y,radius,up,include)
    }
    fn ready_region(&self, bounds:[[f64;2];2])->bool {(**self).ready_region(bounds)}
    fn placement_region_ready(&self, bounds:[[f64;2];2])->bool {(**self).placement_region_ready(bounds)}
    fn height(&self, x: f64, y: f64) -> f64 {
        (**self).height(x, y)
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        (**self).solid(x, y)
    }
    fn outside_coverage(&self, x:f64, y:f64)->bool { (**self).outside_coverage(x,y) }
    fn unloaded_tile(&self, x: f64, y: f64) -> bool {
        (**self).unloaded_tile(x, y)
    }
    fn ready(&self, x: f64, y: f64) -> bool {
        (**self).ready(x, y)
    }
    fn road_at(&self, x: f64, y: f64) -> Option<bool> {
        (**self).road_at(x, y)
    }
    fn starter_bay_clear(&self, x: f64, y: f64) -> bool { (**self).starter_bay_clear(x, y) }
    fn starter_furniture_clear(&self, car: &crate::driving::Car, z: f64) -> bool {
        (**self).starter_furniture_clear(car, z)
    }
    fn terrain_height(&self, x: f64, y: f64) -> f64 {
        (**self).terrain_height(x, y)
    }
    fn water_at(&self, x: f64, y: f64) -> Option<bool> {
        (**self).water_at(x, y)
    }
    fn water_height(&self, x: f64, y: f64) -> f64 {
        (**self).water_height(x, y)
    }
    fn rooftop_at(&self, x: f64, y: f64) -> f64 {
        (**self).rooftop_at(x, y)
    }
    fn level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        (**self).level_height(x, y, level)
    }
    fn raw_level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        (**self).raw_level_height(x, y, level)
    }
    fn each_level(&self, x: f64, y: f64, visit: &mut dyn FnMut(i32, f64)) {
        (**self).each_level(x, y, visit)
    }
    fn has_levels(&self, x: f64, y: f64) -> bool {
        (**self).has_levels(x, y)
    }
    fn base_cell(&self, x: f64, y: f64) -> u8 {
        (**self).base_cell(x, y)
    }
    fn cell_at(&self, x: f64, y: f64, level: i32, z: f64) -> u8 {
        (**self).cell_at(x, y, level, z)
    }
    fn walker_cell_at(&self,x:f64,y:f64,level:i32,z:f64)->u8{
        (**self).walker_cell_at(x,y,level,z)
    }
    fn revision(&self, x: f64, y: f64) -> u64 {
        (**self).revision(x, y)
    }
}
pub use crate::player::Walker;
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    #[default]
    Third,
    Overhead,
    Eye,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct PlayOptions {
    /// A genuine Source choreography owner (Arrest) steps this same Walker.
    /// Car motion and world/health clocks retain their ordinary authority.
    pub external_walker_motion: bool,
    /// Actual player aircraft owner. The hidden Walker remains at boarding
    /// coordinates; this immutable context supplies no second flight mover.
    pub player_air: Option<(crate::helicopter::Key,crate::helicopter::Snapshot)>,
    /// A genuine host retirement removed the current stored car from the world.
    /// Its real data may remain inert; driving/boarding with absence is invalid.
    pub car_absent: bool,
    /// Host proves the visible canopy's retained resources are prepared.
    pub canopy_ready: bool,
    /// Host runs the source person capsule pass after actual city/body updates.
    /// It then owns car outlines/climbing instead of the old MVP rectangle.
    pub external_person_contacts: bool,
    /// Actual host weather/tuning. Defaults retain the existing dry MVP.
    pub road_conditions: crate::vehicle::RoadConditions,
    pub cycle_tuning: crate::two_wheel::Tuning,
    /// NativeKnown opt-in: unavailable unoccupied car holds independently while
    /// the actual on-foot footprint stays ready. Driving/boarding never bypass.
    pub actor_local_parked_car: bool,
    /// An installed native owner advances the real unoccupied original body in
    /// the guarded loose phase. This never bypasses driving/boarding controls.
    pub external_parked_car_motion: bool,
}
/// Actual post-boarding car phase, selected by Game rather than by a host copy.
#[derive(Clone, Copy, Debug)]
pub struct CarStepRequest {
    pub controls: Option<Controls>,
    pub held: bool,
    pub externally_parked: bool,
}
impl CarStepRequest {
    pub fn advance_legacy(self, car: &mut Car, support: &mut crate::support::Support,
        ground: &impl Ground, dt: f64, options: PlayOptions) -> Result<native_car::Step,native_car::Error> {
        if car.external_motion.is_some() { return Err(native_car::Error::Unsupported); }
        if self.held {
            car.vx=0.;car.vy=0.;car.w=0.;
            Ok(native_car::Step::default())
        } else if self.externally_parked { Ok(native_car::Step::default()) }
        else { native_car::advance_on(car,support,ground,self.controls,dt,options.road_conditions,options.cycle_tuning) }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Game {
    pub walker: Walker,
    pub car: Car,
    #[serde(default)]
    pub walker_support: crate::support::Support,
    #[serde(default)]
    pub car_support: crate::support::Support,
    #[serde(default)]
    pub boarding: crate::boarding::Boarding,
    #[serde(skip)]
    pub player_outcomes: crate::flight::PlayerOutcomes,
    #[serde(skip)]
    native_impacts: native_car::Impacts,
    pub driving: bool,
    pub paused: bool,
    pub elapsed: f64,
    pub view: View,
    pub orbit_yaw: f64,
    pub orbit_pitch: f64,
    pub collisions: u64,
    pub last_impact: f64,
    pub distance_walked: f64,
    pub distance_driven: f64,
    #[serde(skip)]
    pub car_held: bool,
    #[serde(skip)]
    pub camera: Chase,
    #[serde(skip)]
    pub(crate) orbit_age: f64,
}
impl Default for Game {
    fn default() -> Self {
        Self {
            walker: Walker {
                x: 2.7,
                y: -184.,
                h: std::f64::consts::FRAC_PI_2,
                speed: 0.,
                phase: 0.,
                ..Default::default()
            },
            car: Car::new(1., -179., std::f64::consts::FRAC_PI_2),
            walker_support: Default::default(),
            car_support: Default::default(),
            boarding: Default::default(),
            player_outcomes: Default::default(),
            native_impacts: Default::default(),
            driving: false,
            paused: false,
            elapsed: 0.,
            view: View::default(),
            orbit_yaw: 0.,
            orbit_pitch: 0.,
            collisions: 0,
            last_impact: 0.,
            distance_walked: 0.,
            distance_driven: 0.,
            car_held: false,
            camera: Chase::default(),
            orbit_age: 0.,
        }
    }
}
impl Game {
    /// Drain the successful native step notifications BEFORE changing body owner.
    /// A second drain, paused/held/invalid tick or restored Game has no replay.
    pub fn take_native_impacts(&mut self) -> native_car::Impacts {
        std::mem::take(&mut self.native_impacts)
    }
    pub fn refresh_support(&mut self, ground: &impl Ground) {
        if ground.ready(self.car.x, self.car.y) {
            self.car_support.track(ground, self.car.x, self.car.y);
        }
        if ground.ready(self.walker.x, self.walker.y) {
            self.walker_support
                .track(ground, self.walker.x, self.walker.y);
        }
    }
    pub fn active_ground<'a, G: Ground>(&'a self, world: &'a G) -> crate::support::View<'a, G> {
        if self.driving {
            self.car_support.view(world)
        } else {
            self.walker_support.view(world)
        }
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    /// streetView.ts lookAround, shared by mouse and controller. The
    /// on-foot limits belong only to walking in first person.
    pub fn look_around(&mut self,right:f64,down:f64,foot:bool,sensitivity:f64)->bool {
        let scale=if foot{sensitivity/100.}else{1.};
        let turn=self.orbit_yaw.to_degrees()-right*scale;
        let pitch=self.orbit_pitch.to_degrees()-down*scale;
        if !turn.is_finite() || !pitch.is_finite() {return false;}
        let limit=if foot{82.}else{60.};
        self.orbit_yaw=(turn-360.*((turn+180.)/360.).floor()).to_radians();
        self.orbit_pitch=pitch.clamp(-limit,limit).to_radians();
        self.orbit_age=0.;
        true
    }
    pub fn orbit(&mut self, yaw: f64, pitch: f64) {
        self.orbit_yaw = yaw;
        self.orbit_pitch = pitch.clamp(-0.65, 0.8);
        self.orbit_age = 0.;
    }
    /// Source player's E: doors and approach are played out.
    pub fn interact(&mut self, ground: &impl Ground) -> bool {
        self.interact_mode(ground, false, false)
    }
    pub fn interact_with_options(&mut self, ground: &impl Ground, options: PlayOptions) -> bool {
        !options.car_absent && self.interact_mode(ground, false, false)
    }
    /// Source internal/test enterOrExit(quick=true), explicitly requested by caller.
    pub fn interact_quick(&mut self, ground: &impl Ground) -> bool {
        self.interact_mode(ground, true, false)
    }
    /// Source GetIn.cancel shared by genuine scripted transitions.
    pub fn cancel_boarding(&mut self){let previous=self.boarding.door_mask();self.boarding.cancel(&self.car,&mut self.walker);self.sync_boarding_doors(previous);}
    fn sync_boarding_doors(&mut self, previous: u8) {
        for n in 1..=4 {
            let on = self.boarding.open_doors.contains(&n);
            if on != (previous & (1 << (n - 1)) != 0) {
                self.car.open_door(n, on);
            }
        }
    }
    pub fn boarding_camera_transition(&mut self) {
        self.orbit_yaw = 0.;
        self.orbit_pitch = 0.;
        self.camera.blend = self.camera.last;
        self.camera.blend_time = 0.;
        self.camera.fresh = true;
    }
    /// Source takeSeat transition, shared by timed seating and internal quick
    /// restore after the host has admitted the actual body/owner/resources.
    pub fn take_seat(&mut self) {
        self.car.remove_source_loose();
        self.walker.perch = 0.;
        self.driving = true;
        self.boarding_camera_transition();
    }
    fn leave_car(&mut self, ground: &impl Ground, at: [f64; 2]) {
        if self.car.source_loose().is_bound() && !self.car.source_loose().is_member()
            && self.car.reappend_source_loose().is_err() { return; }
        [self.walker.x, self.walker.y] = at;
        self.walker.h = self.car.h;
        self.walker_support = self.car_support.clone();
        self.walker_support.track(ground, at[0], at[1]);
        self.driving = false;
        self.car.set_touch_driver(false);
        self.boarding_camera_transition();
    }
    /// Host must retain the actual occupied vehicle owner and driver callback.
    pub fn interact_with_driver(&mut self, ground:&impl Ground)->bool { self.interact_mode(ground,false,true) }
    /// Source F on a scheduled bus calls enterOrExit() with quick=true.
    /// Keep the actual driver until spawnAt is admitted, even without a door.
    pub fn take_over_bus(&mut self, ground:&impl Ground)->bool {
        !self.driving && !self.boarding.active() && self.interact_mode(ground,true,true)
    }
    /// Called only after publishing the displaced driver and releasing its
    /// linear traffic authority. Direct entry consumes no walking phase.
    pub fn seat_after_driver_release(&mut self) -> bool {
        if !self.boarding.direct_driver {return false;}
        self.boarding.direct_driver = false;
        self.boarding.entry_driver = false;
        self.take_seat();
        true
    }
    pub fn cancel_boarding_with_driver(&mut self, mut evict:impl FnMut(bool)->bool) {
        let previous=self.boarding.door_mask();
        if self.boarding.cancel(&self.car,&mut self.walker).evicted.is_some(){evict(false);}
        self.sync_boarding_doors(previous);
    }
    fn interact_mode(&mut self, ground: &impl Ground, quick: bool, driver:bool) -> bool {
        if self.paused || self.walker.flight.is_some() || !self.car.source_loose().append_ready() {
            return false;
        }
        if self.boarding.active() {
            if quick || self.boarding.walking() {
                let previous = self.boarding.door_mask();
                self.boarding.cancel(&self.car, &mut self.walker);
                self.sync_boarding_doors(previous);
            }
            if !quick {
                return true;
            }
        }
        self.refresh_support(ground);
        let Some(plan) = self.plan_for_car(&self.car,&self.car_support,ground,quick) else {
            return false;
        };
        let previous = self.boarding.door_mask();
        match plan {
            crate::interaction::Plan::Enter { approach, .. } => {
                if !quick && let Some(approach) = approach {
                    self.boarding.enter(&self.walker, approach.door, driver);
                } else if driver {
                    self.boarding.direct_driver = true;
                    self.boarding.entry_driver = true;
                } else {
                    self.take_seat();
                }
            }
            crate::interaction::Plan::Exit { approach, .. } => {
                if !quick {
                    self.boarding.exit(&self.car, approach.door);
                } else {
                    self.leave_car(ground, approach.beside);
                }
            }
        }
        self.sync_boarding_doors(previous);
        true
    }
    /// Source CarPool.render door clock; never advances player/physics clocks.
    /// Returns source door-shut events for an eventual audio consumer.
    pub fn advance_presentation(&mut self, dt: f64) -> u8 {
        if !dt.is_finite() || dt < 0. {
            return 0;
        }
        self.car.swing_doors(dt)
    }
    fn boarding_ready(&self, ground: &impl Ground) -> bool {
        let Some(play) = self.boarding.play else {
            return true;
        };
        let v = self.car.interaction_vehicle();
        let door = play.door();
        let seat = v.seat(door);
        let beside = v.beside(door, 0.55);
        let points = if matches!(play, crate::boarding::Play::In { .. }) {
            [
                seat,
                beside,
                [self.walker.x, self.walker.y],
                v.goal(door, [self.walker.x, self.walker.y]),
            ]
        } else {
            [seat, beside, seat, beside]
        };
        ground.ready(self.car.x, self.car.y)
            && points.iter().all(|p| {
                [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]]
                    .iter()
                    .all(|d| ground.ready(p[0] + d[0], p[1] + d[1]))
            })
    }
    /// Source selection/approach geometry consumed by timed and quick boarding.
    /// It returns owned values and never retains tile/world references.
    pub fn interaction_plan(&self, ground: &impl Ground) -> Option<crate::interaction::Plan> {
        self.interaction_plan_for_car(&self.car, &self.car_support, ground)
    }
    /// Same source door/reach plan for a borrowed candidate, before any body or
    /// lease moves. This does not claim occupancy or resource readiness.
    pub fn interaction_plan_for_car(
        &self,
        car: &Car,
        support: &crate::support::Support,
        ground: &impl Ground,
    ) -> Option<crate::interaction::Plan> {
        self.plan_for_car(car, support, ground, false)
    }
    pub fn quick_entry_available(&self, car:&Car, support:&crate::support::Support, ground:&impl Ground) -> bool {
        !self.driving && matches!(self.plan_for_car(car,support,ground,true),Some(crate::interaction::Plan::Enter{..}))
    }
    fn plan_for_car(&self, car:&Car, support:&crate::support::Support, ground:&impl Ground, quick:bool) -> Option<crate::interaction::Plan> {
        use crate::interaction::{Plan, reachable};
        if self.paused
            || self.walker.flight.is_some()
            || self.boarding.active()
            || !ground.ready(car.x, car.y)
            || !car.interaction_geometry.valid()
        {
            return None;
        }
        let mut car_support = support.clone();
        car_support.track(ground, car.x, car.y);
        let vehicle = car.interaction_vehicle();
        let ready = |x: f64, y: f64| {
            [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]]
                .iter()
                .all(|d| ground.ready(x + d[0], y + d[1]))
        };
        if self.driving {
            let view = car_support.view(ground);
            let door = vehicle.exit_door(|[x, y]| !ready(x, y) || view.walker_stencil(x,y) || self.walker.fence_blocked_at(ground,view.level==crate::support::ROOFTOP,x,y,Some(view.height)).unwrap_or(true))?;
            let mut approach = vehicle.approach(door, [car.x, car.y]);
            approach.goal = approach.beside;
            Some(Plan::Exit {
                approach,
                support_level: car_support.level,
            })
        } else {
            if self.walker.down > 0.
                || self.walker_support.level == Some(crate::support::ROOFTOP)
                || !ground.ready(self.walker.x, self.walker.y)
            {
                return None;
            }
            let mut walker_support = self.walker_support.clone();
            walker_support.track(ground, self.walker.x, self.walker.y);
            if walker_support.level == Some(crate::support::ROOFTOP)
                || !reachable(
                    vehicle,
                    [self.walker.x, self.walker.y],
                    walker_support.height,
                    car_support.height,
                )
            {
                return None;
            }
            if quick {
                return Some(Plan::Enter { approach:None, support_level:car_support.level });
            }
            let view = walker_support.view(ground);
            // A missing door probe is not an obstructed entrance. Wait
            // until both front-door candidates can actually be compared.
            let incomplete = std::cell::Cell::new(false);
            let approach = vehicle
                .entry_door([self.walker.x, self.walker.y], |[x, y]| {
                    if !ready(x,y) { incomplete.set(true); return true; }
                    view.walker_stencil(x,y) || self.walker.fence_blocked_at(ground,view.level==crate::support::ROOFTOP,x,y,Some(view.height))
                        .unwrap_or_else(|_| { incomplete.set(true); true })
                })
                .map(|door| vehicle.approach(door, [self.walker.x, self.walker.y]));
            if incomplete.get() { return None; }
            Some(Plan::Enter {
                approach,
                support_level: car_support.level,
            })
        }
    }
    pub fn tick(&mut self, ground: &impl Ground, ctl: Controls, dt: f64) {
        self.tick_with_options(ground, ctl, dt, PlayOptions::default());
    }
    /// Shared preflight lets host Clock/Health run before movement without
    /// advancing them on a native streaming/paused admission failure.
    pub fn step_ready(&self, ground: &impl Ground, dt: f64) -> bool {
        self.step_ready_with_options(ground, dt, PlayOptions::default())
    }
    /// Shared with the host's streaming/demand policy: body identity is not a
    /// reason to demand a far parked hatch for local pedestrian movement.
    pub fn requires_car_support(&self, options: PlayOptions) -> bool {
        if options.car_absent {
            return false;
        }
        self.driving || self.boarding.active() || !options.actor_local_parked_car
    }
    pub fn step_ready_with_options(
        &self,
        ground: &impl Ground,
        dt: f64,
        options: PlayOptions,
    ) -> bool {
        if self.paused || !dt.is_finite() || dt <= 0. || !self.car.source_loose().append_ready()
            || (options.car_absent && (self.driving || self.boarding.active()))
        {
            return false;
        }
        if options.player_air.is_some_and(|(key,s)|key.epoch()==0||key.serial()==0||!s.validate()||!options.external_walker_motion||self.driving||self.boarding.active()) {return false;}
        let foot=options.player_air.map_or([self.walker.x,self.walker.y],|(_,s)|s.point);
        let car_ready = if options.car_absent {
            Ok(())
        } else {
            native_car::readiness(&self.car, ground, dt.min(0.05))
        };
        let actors_ready = if options.car_absent {
            [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]]
                .into_iter()
                .all(|[x, y]| ground.ready(foot[0] + x, foot[1] + y))
        } else if self.requires_car_support(options) {
            car_ready.is_ok()
        } else {
            matches!(car_ready, Ok(()) | Err(native_car::Error::Unready))
                && self.car_support.height.is_none_or(f64::is_finite)
                && [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]]
                    .into_iter()
                    .all(|[x, y]| ground.ready(foot[0] + x, foot[1] + y))
        };
        actors_ready
            && options.player_air.is_none_or(|(_,s)|[[0.,0.],[0.3,0.],[-0.3,0.],[0.,0.3],[0.,-0.3]].into_iter().all(|d|ground.ready(s.point[0]+d[0],s.point[1]+d[1])))
            && (!self.boarding.active() || self.walker.down > 0. || self.boarding_ready(ground))
    }
    pub fn tick_with_options(
        &mut self,
        ground: &impl Ground,
        ctl: Controls,
        dt: f64,
        options: PlayOptions,
    ) {
        self.tick_with_car_step(ground,ctl,dt,options,|car,support,request,dt| {
            request.advance_legacy(car,support,ground,dt,options)
        }).expect("native gameplay requires a validated ready admitted vehicle");
    }
    /// One external car-step authority at the existing source ordering boundary.
    /// Readiness is checked before boarding/time; the host preflights its own
    /// resources before calling this method. A callback error aborts the tick
    /// and is fatal to that host; it never falls through to legacy movement.
    pub fn tick_with_car_step<E>(
        &mut self, ground: &impl Ground, ctl: Controls, dt: f64, options: PlayOptions,
        step_car: impl FnOnce(&mut Car,&mut crate::support::Support,CarStepRequest,f64)->Result<native_car::Step,E>,
    )->Result<bool,E> {
        self.tick_with_car_step_and_boarding(ground,ctl,dt,options,step_car, |_| false)
    }
    /// Same Source Boarding phase; occupied hosts provide the genuine driver.
    pub fn tick_with_car_step_and_boarding<E>(
        &mut self,ground:&impl Ground,ctl:Controls,dt:f64,options:PlayOptions,
        step_car:impl FnOnce(&mut Car,&mut crate::support::Support,CarStepRequest,f64)->Result<native_car::Step,E>,
        mut evict:impl FnMut(bool)->bool,
    )->Result<bool,E>{
        self.player_outcomes = Default::default();
        self.native_impacts = Default::default();
        if self.boarding.direct_driver || !self.step_ready_with_options(ground, dt, options) {
            return Ok(false);
        }
        let dt = dt.min(0.05);
        let scripted = self.boarding.active();
        self.elapsed += dt;
        self.orbit_age += dt;
        self.last_impact = 0.;
        if options.player_air.is_some(){
            // Flight is committed by its actual host. Re-querying the remote
            // hidden Walker would both pin a false actor and overwrite its
            // remembered Source boarding support. Genuine cars stay local to
            // their existing support owner.
            if !options.car_absent {self.car_support.track(ground,self.car.x,self.car.y);}
        }else if options.car_absent {
            self.walker_support.track(ground, self.walker.x, self.walker.y);
        } else {
            self.refresh_support(ground);
        }
        let ctl = if scripted {
            let previous = self.boarding.door_mask();
            if self.walker.down > 0. {
                if self.boarding.cancel(&self.car, &mut self.walker).evicted.is_some(){evict(false);}
            } else {
                let mut called=false;
                let events = self.boarding.update(
                    &mut self.car,
                    &mut self.walker,
                    dt,
                    if self.view == View::Overhead {
                        1.35
                    } else {
                        1.
                    },
                    |pulled|{called=true;evict(pulled)},
                );
                if !called && let Some(pulled)=events.evicted{evict(pulled);}
                if let Some(at) = events.left {
                    self.leave_car(ground, at);
                }
                if events.seated {
                    self.take_seat();
                }
            }
            self.sync_boarding_doors(previous);
            if !self.driving && ground.ready(self.walker.x, self.walker.y) {
                self.walker_support
                    .track(ground, self.walker.x, self.walker.y);
            }
            Controls {
                handbrake: true,
                ..Default::default()
            }
        } else {
            ctl
        };
        self.car_held = !options.car_absent
            && options.actor_local_parked_car
            && !self.driving
            && !scripted
            && matches!(
                native_car::readiness(&self.car, ground, dt),
                Err(native_car::Error::Unready)
            );
        let step = if options.car_absent { native_car::Step::default() } else {
            step_car(&mut self.car,&mut self.car_support,CarStepRequest {
            controls:self.driving.then_some(ctl),held:self.car_held,
            externally_parked:options.external_parked_car_motion && !self.driving && !scripted,
        },dt)?
        };
        self.native_impacts = step.impacts;
        self.last_impact = step.impact;
        self.collisions += step.collisions;
        self.distance_driven += step.distance;
        if !self.driving && !scripted && !options.external_walker_motion {
            let ctl = self.on_foot_controls(ctl);
            let collision_support = self.walker_support.clone();
            let walk_ground = collision_support.view(ground);
            let w = &mut self.walker;
            let car_apart = self
                .walker_support
                .height
                .zip(self.car_support.height)
                .is_some_and(|(a, b)| (a - b).abs() > 3.);
            let car_solid = |x: f64, y: f64| {
                let shape = self.car.dimensions();
                // main.ts apart(): traffic on another deck cannot touch a walker.
                if options.car_absent || car_apart || options.external_person_contacts {
                    return false;
                }
                let (c, s) = (self.car.h.cos(), self.car.h.sin());
                let (dx, dy) = (x - self.car.x, y - self.car.y);
                (dx * c + dy * s).abs() < shape.length / 2. + 0.25
                    && (-dx * s + dy * c).abs() < shape.width / 2. + 0.25
            };
            let before = [w.x, w.y];
            self.player_outcomes = w.update_world(
                dt,
                ctl,
                &mut self.walker_support,
                ground,
                |x, y| walk_ground.walker_stencil(x,y) || car_solid(x, y),
                crate::flight::MotionOptions {
                    figure_size: if self.view == View::Overhead {
                        1.35
                    } else {
                        1.
                    },
                    allow_deploy: options.canopy_ready,
                },
            );
            let distance = (w.x - before[0]).hypot(w.y - before[1]);
            self.distance_walked += distance;
            if ground.ready(w.x, w.y) {
                self.walker_support.track(ground, w.x, w.y);
            }
        }
        Ok(true)
    }
    /// Source host composition shared by keyboard, touch, gamepad and replay.
    /// Street views move across the screen; looking turns the on-foot body.
    pub fn on_foot_controls(&mut self, ctl: Controls) -> Controls {
        let (controls,turn)=self.foot_intent(ctl);
        self.walker.h+=turn;
        self.orbit_yaw-=turn;
        controls
    }
    /// Evaluate a retained jump or flight without consuming camera input on a hold.
    pub fn foot_intent(&self, mut ctl: Controls) -> (Controls,f64) {
        if self.view == View::Overhead {
            return (ctl,0.);
        }
        if self.walker.flight.is_none()
            && let Some(aim) = ctl.aim
        {
            ctl.throttle = aim.h.sin() * aim.mag;
            ctl.steer = -aim.h.cos() * aim.mag;
            ctl.run |= aim.mag > 0.9;
            ctl.aim = None;
        }
        let turn=if self.walker.down <= 0. {self.orbit_yaw} else {0.};
        ctl.strafe = true;
        (ctl,turn)
    }
}
pub fn foot_blocked(g: &impl Ground, x: f64, y: f64) -> bool {
    [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]]
        .iter()
        .any(|p| g.solid(x + p[0], y + p[1]))
}
