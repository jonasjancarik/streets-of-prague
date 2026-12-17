//! Only the reference Physical mode is exposed by this MVP.
use crate::{physical::Physics, play::Ground};
use serde::{Deserialize, Serialize};
fn zero(v: &f64) -> bool {
    *v == 0.
}
#[path = "body_contact.rs"]
pub mod body_contact;
#[path = "driving_bridge.rs"]
pub mod bridge;
#[path = "driving_chassis.rs"]
mod chassis;
#[path = "driving_cycle.rs"]
pub mod cycle;
#[path="external_stop.rs"]
mod external_stop;
pub use external_stop::StoppedExternal;

/// Fixed readback of a host-owned six-DOF body, in map axes [east,north,up].
/// No integration, retained World handle, or logical-save representation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ExternalMotion {
    pub owner: u64,
    pub sequence: u64,
    pub linear_velocity: [f64; 3],
    pub angular_velocity: [f64; 3],
    pub wheel_rotation: [f64; 4],
    pub wheel_steering: [f64; 4],
    pub wheel_contact: [bool; 4],
    pub suspension_length: [f64; 4],
    pub up: f64,
    pub sleeping: bool,
    /// Real active wheels. Four-slot storage is retained; unused two-wheel
    /// entries must be exactly zero/false, never phantom suspension contacts.
    pub wheel_count: u8,
}
/// Real two-wheel readback only; SCALE/overhead fitting belongs to presentation.
#[derive(Clone,Copy,Debug,serde::Serialize)]
pub struct CycleWheels{pub rotation:[f64;2],pub steering:[f64;2],pub travel:[f64;2]}
impl ExternalMotion {
    pub fn valid_wheels(self)->bool{
        let count=usize::from(self.wheel_count);
        if !matches!(count,2|4){return false;}
        for i in 0..4{
            if ![self.wheel_rotation[i],self.wheel_steering[i],self.suspension_length[i]].into_iter().all(f64::is_finite)||self.suspension_length[i]<0.{return false;}
            if i>=count&&(self.wheel_rotation[i]!=0.||self.wheel_steering[i]!=0.||self.suspension_length[i]!=0.||self.wheel_contact[i]){return false;}
        }
        true
    }
}
#[path = "cycle_velocity.rs"]
pub mod cycle_velocity;
#[path = "motion.rs"]
pub mod motion;
#[path = "native_coast.rs"]
pub mod native_coast;
use chassis::Chassis;
pub use chassis::{FourWheelState, TwoWheelState, VehicleKind};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequiresFourWheel;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VelocityError {
    Bridge(bridge::Error),
    RequiresFourWheel,
    RolloverActive,
    Damage(crate::damage::DamageError),
    Rim(crate::physical::RimError),
}
impl From<RequiresFourWheel> for VelocityError {
    fn from(_: RequiresFourWheel) -> Self {
        Self::RequiresFourWheel
    }
}
impl From<crate::damage::DamageError> for VelocityError {
    fn from(e: crate::damage::DamageError) -> Self {
        Self::Damage(e)
    }
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Controls {
    pub throttle: f64,
    pub steer: f64,
    pub handbrake: bool,
    pub run: bool,
    /// One simulation-step request, not a held keyboard state.
    pub jump: bool,
    pub strafe: bool,
    pub aim: Option<Aim>,
    /// Source Physical control cap. Finite negative values preserve hold/brake
    /// semantics; callers validate finiteness rather than clamping to zero.
    pub cap: Option<f64>,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct Aim {
    pub h: f64,
    pub mag: f64,
}
pub const LENGTH: f64 = 3.9;
pub const WIDTH: f64 = 1.75;
pub const HEIGHT: f64 = 1.45;
/// The three actual source courier-box colours. This is a visual attachment,
/// not a separate actor or collider.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CourierColour {
    #[serde(rename = "#d70f64")]
    Pink,
    #[serde(rename = "#2fbf71")]
    Green,
    #[serde(rename = "#0a9fdc")]
    Blue,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize)]
#[serde(rename_all="lowercase")]
pub enum Beacon {Lights,Siren,Off}
impl CourierColour {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pink => "#d70f64",
            Self::Green => "#2fbf71",
            Self::Blue => "#0a9fdc",
        }
    }
    pub const fn hex(self) -> u32 {
        match self {
            Self::Pink => 0xd70f64,
            Self::Green => 0x2fbf71,
            Self::Blue => 0x0a9fdc,
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [Self::Pink, Self::Green, Self::Blue]
            .into_iter()
            .find(|c| c.as_str() == s)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(try_from = "chassis::BodyWire")]
pub struct Car {
    /// Authenticated transient Source loose-array membership; never save data.
    #[serde(skip)]
    pub(crate) source_loose: crate::city_identity::SourceLoose,
    /// main.ts inCar.touchDriving, sampled for the active driver's fixed
    /// step. Never persisted or transferred to a loose or traffic owner.
    #[serde(skip)]
    touch_driver: bool,
    /// Actual Source transient player emergency-light selection. It follows
    /// this body through entry/exit, and Source saves intentionally omit it.
    #[serde(skip)]
    pub beacon:Option<Beacon>,
    #[serde(flatten)]
    chassis: Chassis,
    /// Source transient rental association. Source SaveData deliberately omits
    /// this; it follows the actual body through ordinary mounting and leaving.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<crate::bike_share::Share>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rider: Option<crate::crowd::Look>,
    /// Assigned only by the actual close-rider claim order. Transient like the
    /// source WeakMap/Look attachment, never derived from CityActorId or saved.
    #[serde(skip)]
    pub rider_seed: Option<u64>,
    #[serde(skip)]
    cycle_animation: Option<cycle::Ride>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub courier: Option<cycle::bags::BagColour>,
    /// Source Float32Array: four current angles, then four target angles.
    #[serde(default)]
    pub door: Option<[f32; 8]>,
    #[serde(default)]
    pub interaction_geometry: crate::interaction::VehicleGeometry,
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub vx: f64,
    pub vy: f64,
    pub w: f64,
    /// Source tail-impact recovery; not another selectable handling mode.
    #[serde(default, skip_serializing_if = "zero")]
    pub spin: f64,
    pub braking: bool,
    pub skid_front: f64,
    pub skid_back: f64,
    pub damage: f64,
    /// Source transient Car.burnt property. Constructors leave it undefined;
    /// a real burn transition owns setting it. It is not a damage threshold.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub burnt: Option<bool>,
    /// Source Refuse runtime state, carried by this exact Car through ownership.
    /// Neither flag belongs to Source save data or can be imported from BodyWire.
    #[serde(skip)]
    pub working:bool,
    #[serde(skip)]
    pub bin_round:bool,
    #[serde(skip)]
    source_burn:Option<crate::fire::BurnIdentity>,
    #[serde(skip)]
    pub(crate) source_roadblock:Option<crate::police::roadblock::Identity>,
    pub steer: f64,
    pub roll: f64,
    pub pitch: f64,
    pub origin: [f64; 3],
    pub axes: [[f64; 3]; 3],
    pub travel: [f64; 4],
    #[serde(skip)]
    pub physical: Option<Box<Physics>>,
    /// Readback from the host's exclusive external mover. Not a Source save,
    /// controller or alternative handling mode; legacy advancement refuses it.
    #[serde(skip)]
    pub external_motion: Option<ExternalMotion>,
    #[serde(skip)]
    external_stop:Option<std::sync::Arc<external_stop::Stopped>>,
    /// Source transient object references, omitted by source saves. The world
    /// owns raster admission; ordinary Physical never creates this controller.
    #[serde(skip)]
    pub tree_escape: Option<crate::tree_escape::TreeEscape>,
}
impl Car {
    pub fn source_loose(&self) -> &crate::city_identity::SourceLoose { &self.source_loose }
    pub fn append_source_loose(&mut self, ids:&crate::city_identity::CityIds)->Result<(),crate::network::NetworkError>{ids.append_source_loose(&mut self.source_loose)}
    pub fn remove_source_loose(&mut self){self.source_loose.remove();}
    pub fn reappend_source_loose(&mut self)->Result<(),crate::network::NetworkError>{self.source_loose.append_again()}
    pub fn source_burn_matches(&self,epoch:u32,key:crate::fire::Key)->bool{
        self.source_burn.is_some_and(|p|p.matches(self,epoch,key))
    }
    pub fn source_burn_owner(&self)->Option<(u32,crate::fire::Key)>{self.source_burn.and_then(|p|p.owner(self))}
    /// Same body and immutable Source profile. Native checks the actual Scene
    /// readback before consuming this linear token; this performs no movement.
    pub fn burn_from_source(&mut self,proof:crate::fire::Burn)->Result<(),crate::network::NetworkError>{
        let identity=proof.bind(self)?;
        self.source_burn=Some(identity);self.burnt=Some(true);self.braking=false;self.rider=None;
        Ok(())
    }
    pub fn rollover(&self) -> Option<&crate::rollover::Rollover> {
        self.four_wheel().and_then(|c| c.rollover.as_ref())
    }
    pub fn lean(&self) -> f64 {
        match &self.chassis {
            Chassis::FourWheel(c) => c.lean,
            Chassis::TwoWheel(_, c) => c.lean,
        }
    }
    /// Police, ambulance and brigade crews stay belted during a roll.
    /// Source switches a wreck to loose only once it has no roll state.
    /// R2 reports orientation through its existing physical readback.
    pub fn service_driven(&self, wrecked: bool) -> bool {
        !wrecked || self.rollover().is_some() || self.overturned()
    }
    pub fn overturned(&self) -> bool {
        if let Some(state) = self.external_motion {
            // Same 60-degree threshold as PhysicalHandling.tipped.
            return state.up < 0.5;
        }
        self.physical.as_ref().map_or_else(
            || {
                self.rollover().is_some_and(|r| {
                    r.snapshot().moving || r.face() != crate::rollover::Face::Wheels
                })
            },
            |p| p.tipped(),
        )
    }
    pub fn sunk(&self) -> f64 {
        let Some(c) = self.four_wheel() else {
            return 0.;
        };
        let Some(r) = c.rollover else {
            return 0.;
        };
        let s = r.snapshot();
        if s.moving {
            return 0.;
        }
        let (co, sn) = (s.angle.cos(), s.angle.sin());
        c.dents
            .blows()
            .iter()
            .filter(|b| b.landed && b.dy * co - b.dz * sn > 0.8)
            .map(|b| b.depth)
            .fold(0., f64::max)
            * 0.8
    }
    pub fn set_touch_driver(&mut self, enabled: bool) {
        self.touch_driver = enabled && self.two_wheel().is_none();
    }
    pub fn touch_driver(&self) -> bool {
        self.touch_driver
    }
    /// car.ts takeImpactDamage. Does not scale physical impulses, dent
    /// geometry, the driver's jolt or the reported closing speed.
    pub fn impact_damage_scale(&self) -> f64 {
        self.impact_scale_for(self.touch_driver)
    }
    pub(crate) fn impact_scale_for(&self, touch_player: bool) -> f64 {
        if self.two_wheel().is_some() { 1. } else if touch_player { 0.7 } else { 0.85 }
    }
    pub fn damage_state(&self) -> Option<&crate::damage::DentState> {
        self.four_wheel().map(|c| &c.dents)
    }
    pub fn armour_police(&mut self) -> Result<bool, crate::damage::DamageError> {
        let Chassis::FourWheel(c) = &mut self.chassis else {
            return Err(crate::damage::DamageError::Invalid);
        };
        if c.class != crate::vehicle::FourWheelClass::Police {
            return Err(crate::damage::DamageError::Invalid);
        }
        if c.dents.ram() || self.burnt == Some(true) { return Ok(false); }
        c.dents.armour();
        Ok(true)
    }
    pub fn restore_dents(
        &mut self,
        state: crate::damage::DentState,
    ) -> Result<(), crate::damage::DamageError> {
        let Chassis::FourWheel(car) = &mut self.chassis else {
            return Err(crate::damage::DamageError::Invalid);
        };
        car.dents = state;
        Ok(())
    }
    /// Source pistol.ts strike. Lamp damage does not deform the body.
    pub fn shot_at(&mut self, [x,y]: [f64;2]) {
        self.damage += crate::pistol::DAMAGE;
        let size=self.dimensions();
        let (sn,cs)=self.h.sin_cos();
        let (dx,dy)=(x-self.x,y-self.y);
        if let Chassis::FourWheel(c)=&mut self.chassis {
            c.dents.break_lamps(dx*cs+dy*sn,dy*cs-dx*sn,size.length/2.,size.width/2.,0.45+0.15);
        }
    }
    pub fn knock_dent(
        &mut self,
        x: f64,
        y: f64,
        force: f64,
        push: Option<[f64; 2]>,
    ) -> Result<(), crate::damage::DamageError> {
        let pose = [self.x, self.y, self.h];
        let d = self.dimensions();
        if let Chassis::FourWheel(c) = &mut self.chassis {
            c.dents
                .knock(pose, [d.length, d.width], [x, y], force, push)?;
        }
        Ok(())
    }
    pub fn dent_at(
        &mut self,
        along: f64,
        left: f64,
        levels: f64,
        push: Option<[f64; 2]>,
    ) -> Result<(), crate::damage::DamageError> {
        let d = self.dimensions();
        if let Chassis::FourWheel(c) = &mut self.chassis {
            c.dents.dent(d.length, d.width, along, left, levels, push)?;
        }
        Ok(())
    }
    pub fn landed_dent(
        &mut self,
        across: f64,
        up: f64,
        angle: f64,
        speed: f64,
    ) -> Result<(), crate::damage::DamageError> {
        if let Chassis::FourWheel(c) = &mut self.chassis {
            c.dents.landed(across, up, angle, speed)?;
        }
        Ok(())
    }
    /// Source leaveCar resets seat-owned controller references, preserving the
    /// actual body, damage, velocities, wheel picture and settled host state.
    pub fn leave_seat(&mut self) -> Result<(), body_contact::Error> {
        body_contact::validate(self)?;
        self.touch_driver = false;
        self.physical = None;
        self.tree_escape = None;
        self.rider = None;
        self.courier = None;
        Ok(())
    }
    pub fn kind(&self) -> VehicleKind {
        match &self.chassis {
            Chassis::FourWheel(c) => VehicleKind::FourWheel(c.class),
            Chassis::TwoWheel(k, _) => VehicleKind::TwoWheel(*k),
        }
    }
    pub fn four_wheel(&self) -> Option<&FourWheelState> {
        match &self.chassis {
            Chassis::FourWheel(c) => Some(c),
            _ => None,
        }
    }
    pub fn two_wheel(&self) -> Option<&TwoWheelState> {
        match &self.chassis {
            Chassis::TwoWheel(_, c) => Some(c),
            _ => None,
        }
    }
    pub fn logical_key(&self) -> &'static str {
        match &self.chassis {
            Chassis::FourWheel(c) => c.class.body_key(),
            Chassis::TwoWheel(k, _) => crate::two_wheel::profile(*k).body_key(),
        }
    }
    pub fn vmax(&self) -> f64 {
        match &self.chassis {
            Chassis::FourWheel(c) => c.physical_spec.vmax,
            Chassis::TwoWheel(k, _) => crate::two_wheel::profile(*k).spec().vmax,
        }
    }
    pub fn mass(&self) -> f64 {
        if let Some(identity)=self.source_roadblock{return identity.effective_mass(self);}
        match &self.chassis {
            Chassis::FourWheel(c) => c.physical_spec.mass,
            Chassis::TwoWheel(k, _) => crate::two_wheel::profile(*k).spec().mass,
        }
    }
    /// Core state only. Actual rider, rendering and entry/fall transitions must
    /// be prepared before a host admits a live two-wheel actor.
    pub fn from_two_wheel(kind: crate::two_wheel::Kind, x: f64, y: f64, h: f64) -> Option<Self> {
        if ![x, y, h].into_iter().all(f64::is_finite) {
            return None;
        }
        let p = crate::two_wheel::profile(kind);
        let shape = p.dimensions();
        let geometry = crate::interaction::VehicleGeometry {
            length: shape.length,
            width: shape.width,
            doors: Vec::new(),
        };
        Some(Self::body(
            Chassis::TwoWheel(kind, TwoWheelState::default()),
            geometry,
            x,
            y,
            h,
        ))
    }
    pub fn new(x: f64, y: f64, h: f64) -> Self {
        Self::body(Default::default(), Default::default(), x, y, h)
    }
    fn body(
        chassis: Chassis,
        geometry: crate::interaction::VehicleGeometry,
        x: f64,
        y: f64,
        h: f64,
    ) -> Self {
        Self {
            source_loose:Default::default(),
            touch_driver:false,
            chassis,
            beacon:None,
            share: None,
            rider: None,
            rider_seed: None,
            cycle_animation: None,
            courier: None,
            interaction_geometry: geometry,
            door: None,
            x,
            y,
            h,
            vx: 0.,
            vy: 0.,
            w: 0.,
            spin: 0.,
            braking: false,
            skid_front: 0.,
            skid_back: 0.,
            damage: 0.,
            burnt: None,
            working:false,
            bin_round:false,
            source_burn:None,
            source_roadblock:None,
            steer: 0.,
            roll: 0.,
            pitch: 0.,
            origin: [x, y, 0.],
            axes: [
                [h.cos(), h.sin(), 0.],
                [-h.sin(), h.cos(), 0.],
                [0., 0., 1.],
            ],
            travel: [0.; 4],
            physical: None,
            external_motion: None,
            external_stop:None,
            tree_escape: None,
        }
    }
    /// Admission prepares simulation state only. The host must separately ready
    /// the exact class body, materials and pipelines before spawning/rendering it.
    pub fn from_profile(profile: crate::vehicle::Profile, x: f64, y: f64, h: f64) -> Option<Self> {
        if ![x, y, h].iter().all(|n| n.is_finite()) {
            return None;
        }
        let mut car = Self::new(x, y, h);
        if car.admit_profile(profile) {
            Some(car)
        } else {
            None
        }
    }
    pub fn admit_profile(&mut self, profile: crate::vehicle::Profile) -> bool {
        if !profile.valid() {
            return false;
        }
        self.chassis = Chassis::from_profile(profile.clone());
        self.interaction_geometry = profile.geometry;
        self.physical = None;
        self.external_motion = None;
        self.door = None;
        self.travel = [0.; 4];
        true
    }
    /// A taxi booking changes its engine variant, never the existing body,
    /// dents, passenger doors, wheels or external motion authority.
    pub(crate) fn apply_taxi_variant(&mut self, profile: crate::vehicle::Profile) {
        let Chassis::FourWheel(c) = &mut self.chassis else { unreachable!("validated taxi") };
        debug_assert_eq!(c.class, crate::vehicle::FourWheelClass::Taxi);
        c.variant = profile.variant;
        c.physical_spec = profile.spec;
        c.toughness = profile.toughness;
    }
    pub fn dimensions(&self) -> crate::vehicle::Dimensions {
        crate::vehicle::Dimensions {
            length: self.interaction_geometry.length,
            width: self.interaction_geometry.width,
            height: match &self.chassis {
                Chassis::FourWheel(c) => c.physical_spec.height,
                Chassis::TwoWheel(k, _) => crate::two_wheel::profile(*k).spec().height,
            },
        }
    }
    pub fn body_key(&self) -> &'static str {
        match &self.chassis {
            Chassis::FourWheel(c) => c.body_style.body_key(c.class),
            Chassis::TwoWheel(k, _) => crate::two_wheel::profile(*k).body_key(),
        }
    }
    pub fn open_door(&mut self, n: u8, on: bool) {
        if !(1..=4).contains(&n) || (!on && self.door.is_none()) {
            return;
        }
        self.door.get_or_insert([0.; 8])[3 + n as usize] = if on { 1.1 } else { 0. };
    }
    /// Source Car.passengerDoors: the two actual paired bus leaves, not cab doors.
    pub fn passenger_doors(&mut self,on:bool){
        if !matches!(self.four_wheel().map(|f|f.class),Some(crate::vehicle::FourWheelClass::Bus|crate::vehicle::FourWheelClass::Minibus))||(!on&&self.door.is_none()){return;}
        let d=self.door.get_or_insert([0.;8]);d[6]=if on{1.45}else{0.};d[7]=d[6];
    }
    /// Source Car.swing, called once per rendered frame rather than physics step.
    /// Returns the real number of ordinary hatch door-shut events this frame.
    pub fn swing_doors(&mut self, dt: f64) -> u8 {
        self.swing_doors_with_crew(dt,true)
    }
    /// Source police-mode car without its crew keeps its door open.
    pub fn swing_doors_with_crew(&mut self,dt:f64,crew:bool)->u8 {
        let bus=matches!(self.four_wheel().map(|f|f.class),Some(crate::vehicle::FourWheelClass::Bus|crate::vehicle::FourWheelClass::Minibus));
        let speed = self.interaction_vehicle().speed;
        let Some(d) = &mut self.door else {
            return 0;
        };
        let mut open = 0.;
        let mut shut = 0;
        for i in 0..4 {
            if speed > 1.5 && crew {
                d[4 + i] = 0.;
            }
            let was = d[i];
            let leaf=bus&&i>1;let rate=if leaf{1.15}else{5.5};
            d[i] =
                (d[i] as f64 + (d[4 + i] as f64 - d[i] as f64).clamp(-rate * dt, rate * dt)) as f32;
            if was > 0. && d[i] <= 0. && !leaf {
                shut += 1;
            }
            open += d[i] as f64 + d[4 + i] as f64;
        }
        if open == 0. {
            self.door = None;
        }
        shut
    }
    pub fn speed(&self) -> f64 {
        self.vx.hypot(self.vy)
    }
    pub fn interaction_vehicle(&self) -> crate::interaction::Vehicle<'_> {
        crate::interaction::Vehicle {
            x: self.x,
            y: self.y,
            h: self.h,
            speed: crate::interaction::distance(self.vx, self.vy),
            geometry: &self.interaction_geometry,
        }
    }
    pub fn forward(&self) -> f64 {
        self.vx * self.h.cos() + self.vy * self.h.sin()
    }
    pub fn velocity(
        &mut self,
        ctl: Controls,
        ground: &impl Ground,
        dt: f64,
    ) -> Result<f64, VelocityError> {
        self.velocity_on(ctl, ground, dt, crate::vehicle::RoadConditions::default())
    }
    pub fn velocity_on(
        &mut self,
        ctl: Controls,
        ground: &impl Ground,
        dt: f64,
        condition: crate::vehicle::RoadConditions,
    ) -> Result<f64, VelocityError> {
        self.velocity_contact_on(ctl, ground, dt, condition)
            .map(|l| l.map_or(0., |l| l.speed))
    }
    pub fn velocity_contact(
        &mut self,
        ctl: Controls,
        ground: &impl Ground,
        dt: f64,
    ) -> Result<Option<crate::physical::Landing>, VelocityError> {
        self.velocity_contact_on(ctl, ground, dt, crate::vehicle::RoadConditions::default())
    }
    pub fn velocity_contact_on(
        &mut self,
        ctl: Controls,
        ground: &impl Ground,
        dt: f64,
        condition: crate::vehicle::RoadConditions,
    ) -> Result<Option<crate::physical::Landing>, VelocityError> {
        self.bridge_motion_ready().map_err(VelocityError::Bridge)?;
        self.velocity_contact_live_rims_on(
            ctl,
            ground,
            dt,
            condition,
            crate::physical::LiveRimInput {
                callback: None,
                limits: Default::default(),
            },
        )
    }
    pub(super) fn velocity_contact_live_rims_on(
        &mut self,
        ctl: Controls,
        ground: &impl Ground,
        dt: f64,
        condition: crate::vehicle::RoadConditions,
        rims: crate::physical::LiveRimInput<'_, '_>,
    ) -> Result<Option<crate::physical::Landing>, VelocityError> {
        self.bridge_ready().map_err(VelocityError::Bridge)?;
        if self.rollover().is_some() {
            return Err(VelocityError::RolloverActive);
        }
        if let Some(cause) = self.physical.as_ref().and_then(|p| p.fatal_rim()) {
            return Err(VelocityError::Rim(crate::physical::RimError::Fatal(cause)));
        }
        let spec = self.four_wheel().ok_or(RequiresFourWheel)?.physical_spec;
        let c = self.four_wheel().ok_or(RequiresFourWheel)?;
        let bend = if self.physical.as_ref().and_then(|p| p.bent_by()) != Some(c.dents.version()) {
            let shifts = std::array::from_fn(|i| {
                let x = if i < 2 { c.axles.front } else { c.axles.rear };
                let y = if i % 2 == 0 {
                    c.axles.track / 2.
                } else {
                    -c.axles.track / 2.
                };
                let b = c.dents.wheel_bend(x, c.axles.radius, -y);
                [b[0], -b[2], b[1]]
            });
            if !shifts.into_iter().flatten().all(f64::is_finite) {
                return Err(crate::damage::DamageError::Invalid.into());
            }
            Some((shifts, c.dents.version()))
        } else {
            None
        };
        let mut ph = match self.physical.take() {
            Some(ph) => ph,
            None => Box::new(Physics::new(self, ground)?),
        };
        if let Some((shifts, version)) = bend
            && let Err(error) = ph.bend(shifts, version)
        {
            self.physical = Some(ph);
            return Err(error.into());
        }
        let landing = ph.advance_contact_live_rims_on(
            self,
            ctl,
            dt,
            ground,
            condition.multiplier(spec),
            rims,
        );
        self.physical = Some(ph);
        if landing.is_ok() {
            self.spin = 0.;
        }
        landing.map_err(VelocityError::Rim)
    }
    /// Source Car.worldSamples, in the original sample order (no allocation).
    pub fn world_samples(&self)->impl Iterator<Item=[f64;2]>+use<> {
        let shape=self.dimensions();let (x,y,h)=(self.x,self.y,self.h);let (c,s)=(h.cos(),h.sin());
        let base=[[1.,1.],[1.,-1.],[-1.,1.],[-1.,-1.],[1.,0.],[-1.,0.],[0.,1.],[0.,-1.],[0.5,1.],[0.5,-1.],[-0.5,1.],[-0.5,-1.]];
        let extra=[-0.75,-0.25,0.25,0.75].into_iter().flat_map(|a|[[a,1.],[a,-1.]]).take(if shape.length>6.{8}else{0});
        base.into_iter().chain(extra).map(move |[a,b]|{let a=a*shape.length/2.;let b=b*shape.width/2.;[x+c*a-s*b,y+s*a+c*b]})
    }
    pub fn outline(&self) -> impl Iterator<Item = [f64; 2]> + use<> {
        let (c, s) = (self.h.cos(), self.h.sin());
        let shape = self.dimensions();
        let nl = (shape.length / 0.4).ceil() as usize;
        let nw = (shape.width / 0.4).ceil() as usize;
        let ends = (0..=nl).flat_map(move |i| {
            let a = (i as f64 / nl as f64 - 0.5) * shape.length;
            [[a, shape.width / 2.], [a, -shape.width / 2.]]
        });
        let sides = (1..nw).flat_map(move |i| {
            let b = (i as f64 / nw as f64 - 0.5) * shape.width;
            [[shape.length / 2., b], [-shape.length / 2., b]]
        });
        let (x, y) = (self.x, self.y);
        ends.chain(sides)
            .map(move |[a, b]| [x + c * a - s * b, y + s * a + c * b])
    }
}
