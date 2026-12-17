//! Actual main.ts takeSeat/leaveCar/throwOff for the admitted unoccupied cycles.
//! Query fidelity is NativeKnown, identical to the live native foot stencil;
//! Source fences/transit/theft/rental remain separately qualified gates.
use super::*;
use sop_core::{
    crowd::Look,
    driving::{body_contact, cycle::bags},
    interaction::distance,
    play::Ground,
    support::{ROOFTOP, Support},
    two_wheel::{Fall, Kind},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MountAction {
    None,
    Hatch,
    Mounted(CityActorId),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InteractionChoice { Vehicle(Option<Key>), Bag(BagAction) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BagAction {
    Take(u64),
    PutDown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum ExitCause {
    Exit,
    ControllerFall(Fall),
    ContactThrow,
}
/// Source fallOut is independent of the vehicle's storage owner.
#[derive(Clone,Copy,Debug,Default)]
pub struct FallOut {
    pub hurt_points: f64,
    pub shake: f64,
    pub knock_velocity: Option<[f64;2]>,
}
impl FallOut {
    pub(super) fn from_car(car:&Car) -> Result<Self,Error> {
        let speed=sop_core::interaction::distance(car.vx,car.vy);
        let hurt_points=speed*1.2;
        if !hurt_points.is_finite() { return Err(Error::InvalidGame); }
        if speed<4. {return Ok(Self::default());}
        Ok(Self {hurt_points,shake:0.6,knock_velocity:Some([car.vx*0.6,car.vy*0.6])})
    }
}
#[derive(Debug, serde::Serialize)]
pub struct PlayerOutcome {
    pub vehicle: CityActorId,
    pub cause: ExitCause,
    pub hurt_points: f64,
    pub shake: f64,
    pub knock_velocity: Option<[f64; 2]>,
}
impl PlayerOutcome {
    /// Source throwOff hurts BEFORE its final knock; death may itself knock the
    /// Walker down first. Ordinary fallOut already knocked before hurt, so this
    /// consuming completion must not replay it. No health/lease work lives here.
    pub fn after_hurt(self, game: &mut Game) {
        if self.cause != ExitCause::Exit
            && let Some([vx, vy]) = self.knock_velocity
        {
            game.walker.knock(vx, vy);
        }
    }
}
pub(super) fn tracked(car: &Car, support: &Support, world: &impl Ground) -> Result<Support, Error> {
    if !world.ready(car.x, car.y) {
        return Err(Error::Unready);
    }
    let mut support = support.clone();
    support.track(world, car.x, car.y);
    if support.height.is_none_or(|z| !z.is_finite()) {
        return Err(Error::InvalidGame);
    }
    Ok(support)
}
fn foot_support(game: &Game, world: &impl Ground) -> Result<Support, Error> {
    if !world.ready(game.walker.x, game.walker.y) {
        return Err(Error::Unready);
    }
    let mut support = game.walker_support.clone();
    support.track(world, game.walker.x, game.walker.y);
    if support.height.is_none_or(|z| !z.is_finite()) {
        return Err(Error::InvalidGame);
    }
    Ok(support)
}
fn exit_blocked(game:&Game,world: &impl Ground, support: &Support, p: [f64; 2]) -> Result<bool, Error> {
    let z = support.height.ok_or(Error::InvalidGame)?;
    for d in [[0., 0.], [0.3, 0.], [-0.3, 0.], [0., 0.3], [0., -0.3]] {
        let [x, y] = [p[0] + d[0], p[1] + d[1]];
        if !world.ready(x, y) {
            return Err(Error::Unready);
        }
        if world.walker_cell_at(x, y, support.level.unwrap_or(0), z) != 0 {
            return Ok(true);
        }
    }
    game.walker.fence_blocked_at(world,support.level==Some(ROOFTOP),p[0],p[1],Some(z)).map_err(|_|Error::Unready)
}
pub(super) struct ExitPlacement {
    pub(super) point: [f64; 2],
    pub(super) heading: f64,
    pub(super) support: Support,
    pub(super) car_support: Support,
}
pub(super) fn prepare_exit(game: &Game, world: &impl Ground) -> Result<ExitPlacement, Error> {
    prepare_exit_at(game,world,None)
}
pub(super) fn prepare_exit_at(game:&Game,world:&impl Ground,at:Option<[f64;2]>)->Result<ExitPlacement,Error>{
    let c = &game.car;
    if !c.source_loose().append_ready(){return Err(Error::Reservation);}
    let car_support = tracked(c, &game.car_support, world)?;
    let mut support = game.walker_support.clone();
    if !support.restore_surface(
        c.x,
        c.y,
        car_support.level.unwrap_or(0),
        car_support.height.ok_or(Error::InvalidGame)?,
    ) {
        return Err(Error::InvalidGame);
    }
    if at.is_some_and(|p|p.into_iter().any(|v|!v.is_finite())){return Err(Error::InvalidGame)}
    let mut point = at;
    for side in if at.is_some(){&[][..]}else{&[1.,-1.][..]} {
        let offset = side * (c.dimensions().width / 2. + 0.8);
        let p = [c.x - c.h.sin() * offset, c.y + c.h.cos() * offset];
        if !exit_blocked(game,world, &support, p)? {
            point = Some(p);
            break;
        }
    }
    let point = if let Some(p) = point {
        p
    } else if support.level.unwrap_or(0) != 0 {
        [c.x, c.y]
    } else {
        sop_world::placement::nearest_walkable(
            |x, y| {
                anyhow::ensure!(world.ready(x, y), "cycle exit search support unavailable");
                Ok(world.grid_at(x, y))
            },
            c.x,
            c.y,
            60.,
        )
        .map_err(|_| Error::Unready)?
    };
    if !world.ready(point[0], point[1]) {
        return Err(Error::Unready);
    }
    support.track(world, point[0], point[1]);
    if support.height.is_none_or(|z| !z.is_finite()) {
        return Err(Error::InvalidGame);
    }
    Ok(ExitPlacement {
        point,
        heading: c.h,
        support,
        car_support,
    })
}
pub(super) fn select_loose(
    game: &Game,
    motion: &NativeMotion,
    traffic: &(impl AsRef<[sop_core::traffic::Agent]> + ?Sized),
    world: &impl Ground,
    bags: &[bags::Bag],
    original_present: bool,
) -> Result<Option<Key>, Error> {
    select_loose_with_external(game,motion,traffic,world,bags,original_present,std::iter::empty())
}
#[allow(clippy::too_many_arguments,reason="Same Source selector with actual externally owned cars appended in Source order")]
fn select_loose_with_external<'v>(
    game:&Game,motion:&NativeMotion,traffic:&(impl AsRef<[sop_core::traffic::Agent]>+?Sized),world:&impl Ground,bags:&[bags::Bag],original_present:bool,
    external:impl ExactSizeIterator<Item=&'v CityVehicle>,
)->Result<Option<Key>,Error>{
    if game.paused || game.driving || game.boarding.active() || game.walker.flight.is_some() {
        return Ok(None);
    }
    let foot = foot_support(game, world)?;
    if foot.level == Some(ROOFTOP) {
        return Ok(None);
    }
    if motion.loose().len() + traffic.as_ref().len() + external.len() > 1024 || bags.len() > 128 {
        return Err(Error::InvalidGame);
    }
    let point = [game.walker.x, game.walker.y];
    let mut best = None;
    let mut best_d = f64::INFINITY;
    let mut to_best = f64::INFINITY;
    let mut inspect = |key: Key, c: &Car, s: &Support| -> Result<(), Error> {
        body_contact::validate(c).map_err(|_| Error::InvalidGame)?;
        if c.burnt==Some(true)||c.overturned() {
            return Ok(());
        }
        let d = c.interaction_vehicle().gap(point);
        if d > 1.8 {
            return Ok(());
        }
        let support = tracked(c, s, world)?;
        if body_contact::apart(foot.height, support.height) {
            return Ok(());
        }
        if d < best_d {
            best_d = d;
            best = Some(key);
            to_best = if c.two_wheel().is_some() {
                distance(c.x - point[0], c.y - point[1])
            } else {
                d
            };
        }
        Ok(())
    };
    // Exact gap first proves that an out-of-reach body cannot win or take
    // priority over a reachable lying bag. Its unloaded support is irrelevant.
    if original_present { inspect(Key::Foreground, &game.car, &game.car_support)?; }
    for v in motion.loose() {
        let v = v.vehicle();
        inspect(Key::City(v.id()), &v.car, &v.support)?;
    }
    for a in traffic.as_ref() {
        let v = a.vehicle();
        inspect(Key::City(v.id()), &v.car, &v.support)?;
    }
    for v in external{inspect(Key::City(v.id()),&v.car,&v.support)?;}
    let mut near = 2.;
    for b in bags {
        let d = distance(b.x - point[0], b.y - point[1]);
        if d < near {
            near = d;
        }
    }
    if near < 2. && (best.is_none() || best_d > 1.8 || near <= to_best) {
        return Err(Error::BagInteractionRequired);
    }
    if best_d > 1.8 {
        return Ok(None);
    }
    Ok(best)
}

impl NativePlayerVehicle {
    /// One ordinary Source E choice, before any specialized transfer. Hosts can
    /// carry this same key through occupied-driver or existing loose admission.
    pub fn interaction_selection(&self,game:&Game,motion:&NativeMotion,traffic:&(impl AsRef<[sop_core::traffic::Agent]>+?Sized),world:&impl Ground,bags:&[bags::Bag])->Result<Option<Key>,Error>{
        select_loose(game,motion,traffic,world,bags,self.original_present())
    }
    /// Resolve bag/vehicle priority through the very same source E selector.
    /// A carried bag suppresses ground pickup but never a reachable vehicle.
    pub fn bag_action(&self,game:&Game,motion:&NativeMotion,traffic:&(impl AsRef<[sop_core::traffic::Agent]>+?Sized),world:&impl Ground,bags:&[bags::Bag],carried:&bags::Carried)->Result<Option<BagAction>,Error>{
        Ok(match self.interaction_choice(game,motion,traffic,world,bags,carried)?{InteractionChoice::Bag(action)=>Some(action),InteractionChoice::Vehicle(_)=>None})
    }
    pub fn interaction_choice(
        &self,
        game: &Game,
        motion: &NativeMotion,
        traffic: &(impl AsRef<[sop_core::traffic::Agent]> + ?Sized),
        world: &impl Ground,
        bags: &[bags::Bag],
        carried: &bags::Carried,
    ) -> Result<InteractionChoice, Error> {
        self.interaction_choice_with_external(game,motion,traffic,world,bags,carried,std::iter::empty())
    }
    #[allow(clippy::too_many_arguments,reason="Same one Source E selector, with authenticated actual hosted cars in their existing owner order")]
    pub fn interaction_choice_with_external<'v>(&self,game:&Game,motion:&NativeMotion,traffic:&(impl AsRef<[sop_core::traffic::Agent]>+?Sized),world:&impl Ground,bags:&[bags::Bag],carried:&bags::Carried,external:impl ExactSizeIterator<Item=&'v CityVehicle>)->Result<InteractionChoice,Error>{
        if game.paused
            || game.driving
            || game.boarding.active()
            || game.walker.flight.is_some()
            || foot_support(game, world)?.level == Some(ROOFTOP)
        {
            return Ok(InteractionChoice::Vehicle(None));
        }
        let available = if carried.carried().is_some() {
            &[][..]
        } else {
            bags
        };
        match select_loose_with_external(game, motion, traffic, world, available, self.original_present(),external) {
            Err(Error::BagInteractionRequired) => {
                let mut nearest = None;
                let mut reach = 2.;
                for bag in available {
                    let d = distance(bag.x - game.walker.x, bag.y - game.walker.y);
                    if d < reach {
                        reach = d;
                        nearest = Some(BagAction::Take(bag.id));
                    }
                }
                nearest.map(InteractionChoice::Bag).ok_or(Error::InvalidGame)
            }
            Ok(None) if carried.carried().is_some() => Ok(InteractionChoice::Bag(BagAction::PutDown)),
            Ok(best) => Ok(InteractionChoice::Vehicle(best)),
            Err(error) => Err(error),
        }
    }
    /// Actual ordinary-E ownership selection. The original hatch remains its
    /// first native loose member, followed by city loose insertion order then
    /// live Traffic. Occupied city cars never disappear behind a nearer test-only
    /// cycle filter, and genuine bags keep source E priority.
    #[allow(clippy::too_many_arguments)]
    pub fn try_mount_loose(
        &mut self,
        game: &mut Game,
        motion: &mut NativeMotion,
        traffic: &(impl AsRef<[sop_core::traffic::Agent]> + ?Sized),
        world: &impl Ground,
        bags: &[bags::Bag],
        look: Look,
    ) -> Result<MountAction, Error> {
        let best = select_loose(game, motion, traffic, world, bags, self.original_present())?;
        self.mount_selected_cycle(game, motion, world, best, look)
    }
    pub(super) fn mount_selected_cycle(
        &mut self,
        game: &mut Game,
        motion: &mut NativeMotion,
        world: &impl Ground,
        best: Option<Key>,
        look: Look,
    ) -> Result<MountAction, Error> {
        match best {
            Some(Key::Foreground) if self.original_present() => Ok(MountAction::Hatch),
            Some(Key::Foreground) => Err(Error::InvalidGame),
            Some(Key::City(id)) => {
                let v = motion
                    .loose()
                    .iter()
                    .find(|v| v.vehicle().id() == id)
                    .ok_or(Error::Occupied)?;
                if v.vehicle().car.share.is_some() {
                    return Err(Error::RentalRequired);
                }
                if v.held() {
                    return Err(Error::Unready);
                }
                if v.vehicle().car.two_wheel().is_none() || v.vehicle().car.rider.is_some() {
                    return Err(Error::Occupied);
                }
                self.validate_seat(game, v.vehicle(), world, look)?;
                let transfer = motion.take_for_control(id).map_err(Error::Motion)?;
                match self.adopt_restored(game, transfer, motion, world, look) {
                    Ok(()) => Ok(MountAction::Mounted(id)),
                    Err(rejected) => {
                        let error = rejected.error;
                        match motion.return_controlled(rejected.transfer) {
                            Ok(()) => Err(error),
                            Err(r) => {
                                self.stranded = Some(r.transfer);
                                self.fault = Some(Error::Motion(r.error));
                                Err(Error::Motion(r.error))
                            }
                        }
                    }
                }
            }
            None => Ok(MountAction::None),
        }
    }
    pub fn preflight_cycle_entry(&self,game:&Game,vehicle:&CityVehicle,world:&impl Ground,look:Look)->Result<(),Error>{
        self.validate_adoption_state(game,look)?;
        if vehicle.car.two_wheel().is_none(){return Err(Error::InvalidGame);}
        body_contact::validate(&vehicle.car).map_err(|_|Error::InvalidGame)?;
        if !sop_core::play::native_car::ready(&vehicle.car,world,0.05){return Err(Error::Unready);}
        tracked(&vehicle.car,&vehicle.support,world)?;Ok(())
    }
    pub(super) fn validate_seat(
        &self,
        game: &Game,
        vehicle: &CityVehicle,
        world: &impl Ground,
        look: Look,
    ) -> Result<(), Error> {
        self.validate_adoption_state(game, look)?;
        if vehicle.car.two_wheel().is_none() || vehicle.car.rider.is_some() {
            return Err(Error::Occupied);
        }
        body_contact::validate(&vehicle.car).map_err(|_| Error::InvalidGame)?;
        if !sop_core::play::native_car::ready(&vehicle.car, world, 0.05) {
            return Err(Error::Unready);
        }
        tracked(&vehicle.car, &vehicle.support, world)?;
        Ok(())
    }
    /// Cold restored candidate uses the SAME source immediate seat and real
    /// reserved return capacity. Caller supplies qualified SELF, never NPC Look.
    #[allow(clippy::result_large_err)]
    pub fn adopt_restored(
        &mut self,
        game: &mut Game,
        transfer: ControlTransfer,
        motion: &NativeMotion,
        world: &impl Ground,
        look: Look,
    ) -> Result<(), RejectedControl> {
        if let Err(error) = self.validate_seat(game, transfer.vehicle(), world, look) {
            return Err(RejectedControl { error, transfer });
        }
        self.take_control(game, transfer, motion)?;
        game.car
            .seat_cycle(look)
            .expect("source seat fields validated before linear handoff");
        self.self_look = Some(look);
        game.take_seat();
        Ok(())
    }
    /// Source parked box -> carried bag; the actual carried colour then rides
    /// the same cycle, including the actual Orange Fetch parcel.
    pub fn source_box_after_mount(&self,game:&mut Game,carried:&mut bags::Carried)->Result<(),Error>{
        if self.city_id().is_none()||self.phase()!=Some(ControlPhase::Seated)||!game.driving||game.car.two_wheel().is_none(){return Err(Error::InvalidGame)}
        let colour=match carried.carried(){Some(c)=>Some(c),None=>game.car.courier};
        carried.carry(colour);game.car.courier=colour;Ok(())
    }
    pub fn controller_fall(&self, game: &Game) -> Option<Fall> {
        self.city_id()
            .and_then(|_| game.car.two_wheel().and_then(|c| c.fell))
    }
    pub fn contact_throw_required(&self, game: &Game) -> bool {
        self.city_id().is_some()
            && game.car.two_wheel().is_some()
            && game.driving
            && game.last_impact
                > if matches!(
                    game.car.kind(),
                    sop_core::driving::VehicleKind::TwoWheel(Kind::Moto)
                ) {
                    12.
                } else {
                    7.
                }
    }
    /// Atomic source placement + same-lease return. No ordinary Game.interact
    /// exit may run before this call; it owns the driving->on-foot transition.
    pub fn quick_exit(
        &mut self,
        game: &mut Game,
        motion: &mut NativeMotion,
        world: &impl Ground,
        cause: ExitCause,
    ) -> Result<PlayerOutcome, Error> {
        self.quick_exit_scripted(game,motion,world,cause,None)
    }
    pub(super) fn quick_exit_scripted(&mut self,game:&mut Game,motion:&mut NativeMotion,world:&impl Ground,cause:ExitCause,step:Option<&mut super::scripted::ScriptReturn>)->Result<PlayerOutcome,Error>{
        if self.fault.is_some()
            || self.parked.is_none()
            || self.city_kind() != Some(game.car.kind())
            || game.paused
            || !game.driving
            || game.boarding.active()
        {
            return Err(Error::InvalidGame);
        }
        let id = self.city_id().ok_or(Error::NotControlled)?;
        let reservation = self.return_slot.as_ref().ok_or(Error::Reservation)?;
        self.script_return_ready(motion,reservation,step.as_deref())?;
        if game.car.two_wheel().is_none() {
            return Err(Error::InvalidGame);
        }
        if let ExitCause::ControllerFall(f) = cause
            && self.controller_fall(game) != Some(f)
        {
            return Err(Error::InvalidGame);
        }
        if cause == ExitCause::ContactThrow && !self.contact_throw_required(game) {
            return Err(Error::InvalidGame);
        }
        body_contact::validate(&game.car).map_err(|_| Error::InvalidGame)?;
        let placement = prepare_exit(game, world)?;
        let fall = match cause {
            ExitCause::ControllerFall(f) => Some(f),
            _ => None,
        };
        let k = match fall {
            Some(Fall::Over) => 5.,
            Some(_) => 1.25,
            None => 1.,
        };
        let velocity = [game.car.vx * k, game.car.vy * k];
        let speed = distance(velocity[0], velocity[1]);
        let thrown = cause != ExitCause::Exit;
        let outcome = PlayerOutcome {
            vehicle: id,
            cause,
            hurt_points: if thrown {
                speed
                    * if matches!(fall, Some(Fall::Slide | Fall::Kerb)) {
                        0.8
                    } else {
                        1.5
                    }
            } else if speed >= 4. {
                speed * 1.2
            } else {
                0.
            },
            shake: if thrown {
                0.8
            } else if speed >= 4. {
                0.6
            } else {
                0.
            },
            knock_velocity: if thrown || speed >= 4. {
                let m = if fall == Some(Fall::Over) { 0.8 } else { 0.6 };
                Some([velocity[0] * m, velocity[1] * m])
            } else {
                None
            },
        };
        if ![speed, outcome.hurt_points, outcome.shake]
            .into_iter()
            .chain(velocity)
            .chain(outcome.knock_velocity.into_iter().flatten())
            .all(f64::is_finite)
        {
            return Err(Error::InvalidGame);
        }
        // Every fallible world/identity/capacity check is complete. These source
        // mutations and publication execute synchronously with exclusive owners.
        game.car_support = placement.car_support;
        game.car.clear_cycle_fall();
        game.car
            .leave_cycle()
            .expect("validated actual two-wheel body");
        if thrown {
            game.car
                .tip_cycle(velocity[0], velocity[1])
                .expect("validated finite source tip");
            if fall.is_none() {
                game.car.vx *= 0.4;
                game.car.vy *= 0.4;
            }
        }
        self.publish_script_return(game,motion,world,step,false,false)?;
        [game.walker.x, game.walker.y] = placement.point;
        game.walker.h = placement.heading;
        game.walker_support = placement.support;
        if cause == ExitCause::Exit
            && let Some([vx, vy]) = outcome.knock_velocity
        {
            game.walker.knock(vx, vy);
        }
        game.boarding_camera_transition();
        Ok(outcome)
    }
}

/// Read-only execution of the SAME ordinary exit query. It records only the
/// first actual missing sample, never guesses another exit or consumes RNG.
pub fn exit_readiness(game: &Game, world: &impl Ground) -> Result<Option<[f64; 2]>, Error> {
    let query = ExitQuery {
        world,
        missing: std::cell::Cell::new(None),
    };
    match prepare_exit(game, &query) {
        Ok(_) => Ok(None),
        Err(Error::Unready) => query.missing.get().map(Some).ok_or(Error::Unready),
        Err(error) => Err(error),
    }
}
struct ExitQuery<'a,G>{world:&'a G,missing:std::cell::Cell<Option<[f64;2]>>}
impl<G:Ground> Ground for ExitQuery<'_,G> {
    fn walker_cell_at(&self,x:f64,y:f64,level:i32,z:f64)->u8{
        self.world.walker_cell_at(x,y,level,z)
    }
    fn walker_fence(&self,x:f64,y:f64,up:f64,ground:Option<f64>)->Result<bool,sop_core::network::NetworkError>{
        let hit=self.world.walker_fence(x,y,up,ground);
        if hit.is_err()&&self.missing.get().is_none(){self.missing.set(Some([x,y]));}
        hit
    }
    fn doorstep_at(&self,x:f64,y:f64)->bool{self.world.doorstep_at(x,y)}
    fn crowd_fence(&self,x:f64,y:f64,r:f64,up:f64,include:&dyn Fn(i32,i32)->bool)->Result<bool,sop_core::network::NetworkError>{
        let hit=self.world.crowd_fence(x,y,r,up,include);
        if hit.is_err()&&self.missing.get().is_none(){self.missing.set(Some([x,y]));}
        hit
    }
    fn ready_region(&self, bounds:[[f64;2];2])->bool {self.world.ready_region(bounds)}
    fn height(&self, x: f64, y: f64) -> f64 {
        self.world.height(x, y)
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.world.solid(x, y)
    }
    fn ready(&self, x: f64, y: f64) -> bool {
        let ready=self.world.ready(x,y);if !ready&&self.missing.get().is_none(){self.missing.set(Some([x,y]));}ready
    }
    fn road_at(&self, x: f64, y: f64) -> Option<bool> {
        self.world.road_at(x, y)
    }
    fn terrain_height(&self, x: f64, y: f64) -> f64 {
        self.world.terrain_height(x, y)
    }
    fn water_at(&self, x: f64, y: f64) -> Option<bool> {
        self.world.water_at(x, y)
    }
    fn water_height(&self, x: f64, y: f64) -> f64 {
        self.world.water_height(x, y)
    }
    fn rooftop_at(&self, x: f64, y: f64) -> f64 {
        self.world.rooftop_at(x, y)
    }
    fn level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        self.world.level_height(x, y, level)
    }
    fn raw_level_height(&self, x: f64, y: f64, level: i32) -> f64 {
        self.world.raw_level_height(x, y, level)
    }
    fn each_level(&self, x: f64, y: f64, visit: &mut dyn FnMut(i32, f64)) {
        self.world.each_level(x, y, visit)
    }
    fn has_levels(&self, x: f64, y: f64) -> bool {
        self.world.has_levels(x, y)
    }
    fn placement_cell(&self, x: f64, y: f64) -> Option<u8> {
        let cell = self.world.placement_cell(x,y);
        if cell.is_none() && self.missing.get().is_none() {
            self.missing.set(Some([x,y]));
        }
        cell
    }
    fn base_cell(&self, x: f64, y: f64) -> u8 {
        self.world.base_cell(x, y)
    }
    fn cell_at(&self, x: f64, y: f64, level: i32, z: f64) -> u8 {
        self.world.cell_at(x, y, level, z)
    }
    fn revision(&self, x: f64, y: f64) -> u64 {
        self.world.revision(x, y)
    }
}
