//! Linear foreground vehicle ownership, independent of source seat animation.
//! The Game stores the one controlled mutable body; this owner retains its
//! genuine city lease and parks the original reserved hatch intact. Host
//! admission remains closed until interaction, movement, render and saves agree.
use crate::native_motion::{
    ControlTransfer, Key, NativeMotion, ReturnMotionState, ReturnReservation,
};
use sop_core::{
    city_identity::CityActorId,
    driving::Car,
    play::Game,
    support::Support,
    traffic::{CityVehicle, CityVehicleOwner},
    vehicle::FourWheelClass,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    AlreadyControlled,
    InvalidGame,
    NotControlled,
    Reservation,
    Unready,
    Occupied,
    BagInteractionRequired,
    CourierCarryUnavailable,
    RentalRequired,
    RentalRefused,
    Unreachable,
    Motion(crate::native_motion::Error),
}
/// A clean refusal returns the actual caller's body AND lease unchanged.
#[derive(Debug)]
pub struct Rejected {
    pub error: Error,
    pub vehicle: CityVehicle,
}
#[derive(Debug)]
pub struct RejectedControl {
    pub error: Error,
    pub transfer: ControlTransfer,
}
/// A refused cold recipe keeps its same chosen body; no constructor redraw.
#[derive(Debug)]
pub struct RejectedOriginal { pub error:Error,pub car:Car }
#[derive(Debug)]
pub struct ParkedHatch {
    pub car: Car,
    pub support: Support,
    motion: ReturnMotionState,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[allow(
    dead_code,
    reason = "Timed city cabin phases are installed in the next host slice"
)]
pub enum ControlPhase {
    Entering,
    Seated,
    Exiting,
}

#[derive(Debug, Default)]
pub struct NativePlayerVehicle {
    original_absent: bool,
    // Authentic fresh Source exclusion, distinct from a later taken() body.
    original_omitted: bool,
    original_paint:Option<[u8;7]>,
    retirement_scope: std::sync::Arc<()>,
    city: Option<CityVehicleOwner>,
    phase: Option<ControlPhase>,
    self_look: Option<sop_core::crowd::Look>,
    prepared_elapsed: Option<f64>,
    parked: Option<ParkedHatch>,
    return_slot: Option<ReturnReservation>,
    return_motion: ReturnMotionState,
    original_motion: ReturnMotionState,
    fault: Option<Error>,
    stranded: Option<ControlTransfer>,
}
impl NativePlayerVehicle {
    /// Actual cold Source Original publication, before the StarterBike append.
    /// Candidate issuer/Car remain private until the existing scene transaction.
    pub fn publish_source_original(&mut self,game:&mut Game,ids:&sop_core::city_identity::CityIds)->Result<(),Error>{
        if !self.original_present(){return Ok(());}
        if game.elapsed!=0.||game.boarding.active(){return Err(Error::InvalidGame);}
        let car=if self.city.is_some(){&mut self.parked.as_mut().ok_or(Error::InvalidGame)?.car}else{&mut game.car};
        if car.external_motion.is_some()||car.physical.is_some()||car.source_loose().is_member(){return Err(Error::InvalidGame);}
        car.append_source_loose(ids).map_err(|_|Error::InvalidGame)
    }
    /// Actual cold host only, AFTER its Scene proves no road body was adopted.
    /// The caller preserves that proof through this synchronous publication.
    /// Existing owned body, lease, SELF and return destination are untouched.
    #[allow(clippy::result_large_err,reason="Refusal returns the exact unconsumed cold Source body without allocation")]
    #[allow(dead_code,reason="Browser cold Source publication consumes this shared hook before actual Scene adoption")]
    pub fn replace_cold_source_original(&mut self,game:&mut Game,car:Car,paint:&str,owned_at:Option<[f64;2]>,world:&impl sop_core::play::Ground)->Result<(),RejectedOriginal>{
        let checked=(||->Result<(Support,[u8;7],bool,Option<sop_core::presentation::Transform>),Error>{
            let inert=|c:&Car|c.physical.is_none()&&c.external_motion.is_none();
            if game.elapsed!=0.||game.boarding.active()||!inert(&game.car)||!inert(&car)
                ||self.parked.as_ref().is_some_and(|p|!inert(&p.car))||self.fault.is_some()||self.stranded.is_some()
                ||self.phase.is_some_and(|p|p!=ControlPhase::Seated)||self.prepared_elapsed.is_some_and(|t|t!=0.)
                ||self.city.is_some()!=self.parked.is_some()||self.city.is_some()!=owned_at.is_some()
                ||owned_at.into_iter().flatten().any(|v|!v.is_finite())
                ||!car.four_wheel().is_some_and(|c|c.class==FourWheelClass::Hatch&&sop_core::traffic::CityVehicle::supported_player_four_wheel(&car)){return Err(Error::InvalidGame);}
            let bytes:[u8;7]=paint.as_bytes().try_into().map_err(|_|Error::InvalidGame)?;
            if bytes[0]!=b'#'||!bytes[1..].iter().all(u8::is_ascii_hexdigit){return Err(Error::InvalidGame);}
            sop_core::play::native_car::readiness(&car,world,0.).map_err(|e|match e{sop_core::play::native_car::Error::Unready=>Error::Unready,_=>Error::InvalidGame})?;
            let mut blocked=false;for p in car.world_samples(){blocked|=sop_core::support::untracked_cell(world,p[0],p[1]).ok_or(Error::Unready)?!=0;}
            let mut support=Support::default();support.track(world,car.x,car.y);
            if support.height.is_none_or(|h|!h.is_finite()){return Err(Error::Unready);}
            let absent=blocked||owned_at.is_some_and(|p|(car.x-p[0]).hypot(car.y-p[1])<5.);
            let pose=if absent{None}else{Some(sop_core::presentation::car_transform(&car,&support,world).map_err(|e|match e{sop_core::presentation::ExtractError::Unready=>Error::Unready,_=>Error::InvalidGame})?)};
            Ok((support,bytes,absent,pose))
        })();
        let (support,paint,absent,pose)=match checked{Ok(v)=>v,Err(error)=>return Err(RejectedOriginal{error,car})};
        if self.city.is_some(){self.parked=Some(ParkedHatch{car,support,motion:ReturnMotionState{transform:pose,..Default::default()}});}
        else{game.car=car;game.car_support=support;game.car_held=false;}
        self.original_absent=absent;self.original_omitted=absent;self.original_paint=Some(paint);self.original_motion=ReturnMotionState{transform:pose,..Default::default()};Ok(())
    }
    /// Fresh unpublished Source startup stock only. Known blocking samples or
    /// owned-resume overlap omit this body; unavailable support is a refusal.
    pub fn from_source_startup(game:&mut Game,car:Car,owned_at:[f64;2],world:&impl sop_core::play::Ground)->Result<Self,Error>{Self::from_source_startup_with_owned_at(game,car,Some(owned_at),world)}
    pub fn from_source_startup_with_owned_at(game:&mut Game,car:Car,owned_at:Option<[f64;2]>,world:&impl sop_core::play::Ground)->Result<Self,Error>{
        if game.elapsed!=0.||game.driving||game.boarding.active()||game.car.external_motion.is_some()||game.car.physical.is_some()||owned_at.into_iter().flatten().any(|v|!v.is_finite())
            ||!car.four_wheel().is_some_and(|c|c.class==FourWheelClass::Hatch&&sop_core::traffic::CityVehicle::supported_player_four_wheel(&car)) {return Err(Error::InvalidGame);}
        sop_core::play::native_car::readiness(&car,world,0.).map_err(|e|match e{sop_core::play::native_car::Error::Unready=>Error::Unready,_=>Error::InvalidGame})?;
        let mut blocked=false;
        for p in car.world_samples(){blocked|=sop_core::support::untracked_cell(world,p[0],p[1]).ok_or(Error::Unready)?!=0;}
        let absent=blocked||owned_at.is_some_and(|p|(car.x-p[0]).hypot(car.y-p[1])<5.);
        let mut player=Self{original_absent:absent,original_omitted:absent,..Self::default()};
        game.car=car;game.car_support=Support::default();
        player.prepare_original(game,world)?;Ok(player)
    }
    pub fn set_source_original_paint(&mut self,paint:&str)->Result<(),Error>{
        let bytes:[u8;7]=paint.as_bytes().try_into().map_err(|_|Error::InvalidGame)?;
        if bytes[0]!=b'#'||!bytes[1..].iter().all(u8::is_ascii_hexdigit){return Err(Error::InvalidGame)}
        self.original_paint=Some(bytes);Ok(())
    }
    pub fn original_paint(&self)->Option<&str>{self.original_paint.as_ref().map(|p|std::str::from_utf8(p).expect("validated Source Original paint"))}
    /// Stock is the sole producer of this provenance; a catalogue-shaped body
    /// alone cannot authorize Source Original capture or adoption.
    pub fn source_original<'a>(
        &'a self,
        game: &Game,
        model: &sop_world::models::PreparedHatch,
    ) -> Option<&'a str> {
        (self.city.is_none() && self.original_present() && model.supports_car(&game.car))
            .then(|| self.original_paint())
            .flatten()
    }
    fn original_adoption_body(&self, game: &Game) -> bool {
        game.car.four_wheel().is_some_and(|c| {
            c.class == FourWheelClass::Hatch
                && (c.variant.is_none()
                    || self.original_paint.is_some() && sop_core::vehicle::matches_car(&game.car))
        })
    }
    pub fn original_present(&self) -> bool {
        !self.original_absent
    }
    pub fn original_omitted(&self) -> bool {
        self.original_absent && self.original_omitted
    }
    pub fn current_present(&self) -> bool {
        self.city.is_some() || self.original_present()
    }
    /// Inert retired storage has no World/support or door-render clock.
    pub fn refresh_support(&self, game: &mut Game, ground: &impl sop_core::play::Ground) {
        if self.current_present() {
            game.refresh_support(ground);
        } else if ground.ready(game.walker.x, game.walker.y) {
            game.walker_support
                .track(ground, game.walker.x, game.walker.y);
        }
    }
    pub fn advance_car_presentation(&self, game: &mut Game, dt: f64) -> u8 {
        if self.current_present() {
            game.advance_presentation(dt)
        } else {
            0
        }
    }
    #[allow(
        dead_code,
        reason = "Read-only owned cabin hook installed by the host separately"
    )]
    pub fn phase(&self) -> Option<ControlPhase> {
        self.phase
    }
    #[allow(
        dead_code,
        reason = "Read-only owned cabin hook installed by the host separately"
    )]
    pub fn controlled_look(&self) -> Option<sop_core::crowd::Look> {
        self.self_look
    }
    fn validate_adoption_state(
        &self,
        game: &Game,
        look: sop_core::crowd::Look,
    ) -> Result<(), Error> {
        if self.fault.is_some()
            || self.parked.is_some()
            || self.return_slot.is_some()
            || !self.original_adoption_body(game)
            || self.city.is_some()
            || game.driving
            || game.boarding.active()
            || game.walker.flight.is_some()
            || look.hex.into_iter().any(|c| c > 0xffffff)
        {
            return Err(Error::InvalidGame);
        }
        Ok(())
    }

    /// Key is permanent body identity. Foreground always identifies the original
    /// hatch; controlling a city vehicle does not rename it to that key.
    pub fn controlled_key(&self) -> Key {
        self.city
            .as_ref()
            .map_or(Key::Foreground, |v| Key::City(v.id()))
    }
    pub fn source_police_taken(&self)->bool{self.city.as_ref().is_some_and(CityVehicleOwner::source_police_taken)}
    pub fn city_id(&self) -> Option<CityActorId> {
        self.city.as_ref().map(CityVehicleOwner::id)
    }
    pub fn city_paint(&self) -> Option<&str> {
        self.city.as_ref().map(CityVehicleOwner::paint)
    }
    pub fn city_kind(&self) -> Option<sop_core::driving::VehicleKind> {
        self.city.as_ref().map(CityVehicleOwner::kind)
    }
    pub fn return_reservation(&self) -> Option<&ReturnReservation> {
        self.return_slot.as_ref()
    }
    /// Actual player role is separate from identity; parked key2 is not driven.
    pub fn controls(&self, game: &Game, key: Key) -> bool {
        game.driving && self.current_present() && key == self.controlled_key()
    }
    pub fn parked(&self) -> Option<&ParkedHatch> {
        (!self.original_absent)
            .then_some(())
            .and(self.parked.as_ref())
    }
    pub fn parked_mut(&mut self) -> Option<&mut ParkedHatch> {
        if self.original_absent {
            None
        } else {
            self.parked.as_mut()
        }
    }
    pub fn body<'a>(&'a self, game: &'a Game, key: Key) -> Option<(&'a Car, &'a Support)> {
        if key == Key::Foreground && self.original_absent {
            return None;
        }
        if key == self.controlled_key() {
            Some((&game.car, &game.car_support))
        } else if key == Key::Foreground {
            self.parked.as_ref().map(|p| (&p.car, &p.support))
        } else {
            None
        }
    }
    /// Ownership primitive, not an E selector or a render-readiness receipt.
    /// The caller preflights actual source mounting and the loose-source removal
    /// before this synchronous transfer. Both destination slots are checked
    /// before either body moves. All refusal paths return the incoming owner.
    #[allow(
        clippy::result_large_err,
        reason = "Cold transition refusal returns the actual linear body/lease without allocating"
    )]
    #[cfg(test)]
    fn take_control_body(&mut self, game: &mut Game, vehicle: CityVehicle) -> Result<(), Rejected> {
        self.take_control_body_for_phase(game, vehicle, ControlPhase::Seated)
    }
    #[allow(
        clippy::result_large_err,
        reason = "Refusal retains the real body and lease"
    )]
    fn take_control_body_for_phase(
        &mut self,
        game: &mut Game,
        mut vehicle: CityVehicle,
        phase: ControlPhase,
    ) -> Result<(), Rejected> {
        let error = if self.city.is_some() || self.parked.is_some() {
            Some(Error::AlreadyControlled)
        } else if game.driving
            || game.boarding.active()
            || !self.original_adoption_body(game)
        {
            Some(Error::InvalidGame)
        } else {
            None
        };
        if let Some(error) = error {
            return Err(Rejected { error, vehicle });
        }
        if vehicle.publish_source_loose().is_err(){return Err(Rejected{error:Error::InvalidGame,vehicle});}
        if phase==ControlPhase::Seated{vehicle.car.remove_source_loose();}
        let (car, support, owner) = vehicle.into_parts();
        // The replacements are REAL incoming vehicle values, never placeholders.
        game.car.set_touch_driver(false);
        let original = ParkedHatch {
            car: std::mem::replace(&mut game.car, car),
            support: std::mem::replace(&mut game.car_support, support),
            motion: ReturnMotionState {
                held: game.car_held,
                ..self.original_motion
            },
        };
        self.parked = Some(original);
        self.city = Some(owner);
        self.phase = Some(phase);
        game.driving = phase == ControlPhase::Seated;
        game.car_held = false;
        Ok(())
    }
    /// The production handoff requires the real Motion return destination;
    /// a numeric city key or caller-provided capacity boolean cannot authorize it.
    #[allow(
        clippy::result_large_err,
        reason = "Refusal retains the actual body and linear slot permit"
    )]
    pub fn take_control(
        &mut self,
        game: &mut Game,
        transfer: ControlTransfer,
        motion: &NativeMotion,
    ) -> Result<(), RejectedControl> {
        self.take_control_for_phase(game, transfer, motion, ControlPhase::Seated)
    }
    #[allow(
        clippy::result_large_err,
        reason = "Refusal retains actual body and slot"
    )]
    fn take_control_for_phase(
        &mut self,
        game: &mut Game,
        transfer: ControlTransfer,
        motion: &NativeMotion,
        phase: ControlPhase,
    ) -> Result<(), RejectedControl> {
        if motion.return_ready(transfer.reservation()).is_err()
            || transfer.vehicle().id() != transfer.reservation().id()
            || self.return_slot.is_some()
        {
            return Err(RejectedControl {
                error: Error::Reservation,
                transfer,
            });
        }
        let (vehicle, reservation, state) = transfer.into_parts();
        match self.take_control_body_for_phase(game, vehicle, phase) {
            Ok(()) => {
                self.return_slot = Some(reservation);
                self.return_motion = state;
                Ok(())
            }
            Err(rejected) => Err(RejectedControl {
                error: rejected.error,
                transfer: reservation.attach_with_state(rejected.vehicle, state),
            }),
        }
    }
    #[cfg(test)]
    #[allow(clippy::result_large_err)]
    pub fn take_unreserved_control(
        &mut self,
        game: &mut Game,
        vehicle: CityVehicle,
    ) -> Result<(), Rejected> {
        self.take_control_body(game, vehicle)
    }
    /// Caller must reserve the real loose destination BEFORE invoking this
    /// primitive. Returned CityVehicle owns the same lease and current body;
    /// publish it once to that reservation. No source dismount placement occurs
    /// here, and a refusal leaves both owners untouched.
    fn release_control_body(&mut self, game: &mut Game) -> Result<CityVehicle, Error> {
        self.release_control_body_after(game, false)
    }
    fn release_control_body_after(
        &mut self,
        game: &mut Game,
        completed: bool,
    ) -> Result<CityVehicle, Error> {
        let admitted = if completed {
            !game.driving
                && matches!(
                    self.phase,
                    Some(ControlPhase::Entering | ControlPhase::Exiting)
                )
        } else {
            game.driving
        };
        if self.city.is_none() || self.parked.is_none() || !admitted || game.boarding.active() {
            return Err(Error::NotControlled);
        }
        if self
            .city
            .as_ref()
            .is_some_and(|owner| owner.kind() != game.car.kind())
        {
            return Err(Error::InvalidGame);
        }
        let original = self.parked.take().expect("checked parked ownership slot");
        let owner = self.city.take().expect("checked controlled ownership slot");
        self.phase = None;
        self.self_look = None;
        game.car.set_touch_driver(false);
        let car = std::mem::replace(&mut game.car, original.car);
        let support = std::mem::replace(&mut game.car_support, original.support);
        self.original_motion = original.motion;
        game.car_held = original.motion.held;
        game.driving = false;
        Ok(owner.join(car, support))
    }
    /// The same Motion owner must still possess the exact reserved destination
    /// BEFORE either real body is replaced. Caller then publishes the returned
    /// transfer with return_controlled, in the same synchronous transition.
    pub fn release_control(
        &mut self,
        game: &mut Game,
        motion: &NativeMotion,
    ) -> Result<ControlTransfer, Error> {
        let reservation = self.return_slot.as_ref().ok_or(Error::Reservation)?;
        if self.city_id() != Some(reservation.id()) || motion.return_ready(reservation).is_err() {
            return Err(Error::Reservation);
        }
        let vehicle = self.release_control_body(game)?;
        let reservation = self
            .return_slot
            .take()
            .expect("validated return destination");
        Ok(reservation.attach_with_state(vehicle, self.return_motion))
    }
    #[cfg(test)]
    pub fn release_unreserved_control(&mut self, game: &mut Game) -> Result<CityVehicle, Error> {
        self.release_control_body(game)
    }
}
#[path = "native_player_bodies.rs"]
mod bodies;
#[path = "native_player_retirement.rs"]
mod retirement;
#[allow(
    unused_imports,
    reason = "Shared owner view is also used by path-imported harnesses"
)]
pub use bodies::Bodies;
#[allow(
    unused_imports,
    reason = "Consuming arrest retirement proof types also serve path-imported carriers"
)]
pub use retirement::{CityRetired, KeptVehicle, OriginalRetired, Retired, SourceOriginalRetirement};
#[path = "native_player_rental.rs"]
#[allow(
    dead_code,
    reason = "Source rental hook is installed with the complete shared-bike host"
)]
mod rental;
#[path = "native_player_seat.rs"]
mod seat;
#[allow(unused_imports, reason = "Actual fatal-shot preparation is consumed by Main; leaf owner tests share this re-export")]
pub use seat::exit_readiness;
#[allow(
    unused_imports,
    reason = "Additive source rental hook for the application owner"
)]
pub use rental::CycleRent;
#[allow(
    unused_imports,
    reason = "Host adopts the source interaction path separately"
)]
pub use seat::{FallOut, BagAction, InteractionChoice, ExitCause, MountAction, PlayerOutcome};

#[path = "native_player_cabin.rs"]
#[allow(
    dead_code,
    reason = "Host installs actual ready city-cabin adoption separately"
)]
mod cabin;

#[allow(
    unused_imports,
    reason = "Host installs cabin transition hooks separately"
)]
pub use cabin::{CabinAction, CabinProgress};

#[path = "native_player_scripted.rs"]
mod scripted;
#[allow(
    unused_imports,
    reason = "Scripted transition receipts also serve legacy path-imported carriers"
)]
pub use scripted::{ScriptLeave, ScriptReturn};
