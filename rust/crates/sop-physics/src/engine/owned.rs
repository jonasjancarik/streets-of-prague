//! Only the admitted source-admitted four-wheel cars and Source Bike/Moto share the existing second slot.
//! Each keeps its actual City lease/key in R2; this enum never steps the Scene.
use super::{Error, backend::Backend, bike::Bike, hatch::Hatch, tires::Targets};
use sop_core::driving::{Car, Controls};
// Inline controllers, including the fixed four-wheel damage cache, are paid by
// the Scene's typed record quote before allocation. Keep that one owned record
// rather than introduce a separate per-car allocation and lifetime.
#[allow(clippy::large_enum_variant)]
pub(super) enum Controller {
    FourWheel(Hatch),
    Bike(Bike),
}
impl Controller {
    pub(super) fn query_aabb(&self, b: &Backend) -> Result<rapier3d_f64::parry::bounding_volume::Aabb, Error> {
        match self { Self::FourWheel(h) => h.query_aabb(b), Self::Bike(v) => v.query_aabb(b) }
    }
    pub fn sync_roadblock_transition(
        &mut self,
        effect: sop_core::police::roadblock::MassEffect,
        b: &mut Backend,
        c: &Car,
        epoch: u64,
        id: sop_core::city_identity::CityActorId,
    ) -> Result<(), Error> {
        match self {
            Self::FourWheel(h) => h.sync_roadblock_transition(effect, b, c, epoch, id),
            Self::Bike(_) => Err(Error::ForeignSource),
        }
    }
    pub fn sync_source_mass(&mut self,b:&mut Backend,c:&Car,epoch:u64,id:sop_core::city_identity::CityActorId)->Result<(),Error>{match self{Self::FourWheel(h)=>h.sync_source_mass(b,c,epoch,id),Self::Bike(_)=>if c.source_roadblock_owner().is_none(){Ok(())}else{Err(Error::ForeignSource)}}}
    pub fn stopped_reference_up(&self)->f64{match self{Self::FourWheel(h)=>h.stopped_reference_up(),Self::Bike(_)=>0.}}
    pub fn source_reference(&self,b:&Backend)->rapier3d_f64::math::Vector{match self{Self::FourWheel(h)=>h.source_reference(b),Self::Bike(v)=>b.world.bodies[v.body()].position().translation}}
    pub fn refresh_source_effect(&mut self,b:&Backend,epoch:u64,c:&mut Car)->Result<(),Error>{match self{Self::FourWheel(v)=>v.refresh_source_effect(b,epoch,c),Self::Bike(v)=>v.refresh_source_effect(b,epoch,c)}}
    pub fn insert_source_parked(b:&mut Backend,v:&sop_core::traffic::CityVehicle,m:[[f64;4];4],epoch:u64,sequence:u64)->Result<Self,Error>{
        let c=&v.car;
        if c.requires_external_import(){return Self::insert_stopped(b,c,m,epoch,Some(v.id()),sequence);}
        let controller=if c.external_motion.is_some(){
            if !v.source_parked_readback(epoch,sequence){return Err(Error::ForeignSource);}
            if c.two_wheel().is_some(){Self::Bike(Bike::insert_parked_snapshot(b,c,m,sequence)?)}else{Self::FourWheel(Hatch::insert_parked_snapshot(b,c,m,sequence)?)}
        }else if c.two_wheel().is_some(){Self::insert_source_loose(b,c,m,sequence)?}else{Self::insert_near(b,c,m,sequence)?};
        // Source tile cars start settled. A genuine contact wakes this same body.
        if c.external_motion.is_none_or(|m|m.sleeping){b.world.bodies[controller.body()].sleep();}
        Ok(controller)
    }
    pub fn insert_stopped(b:&mut Backend,c:&Car,m:[[f64;4];4],epoch:u64,id:Option<sop_core::city_identity::CityActorId>,sequence:u64)->Result<Self,Error>{
        if !c.stopped_external_matches(id,epoch){return Err(Error::ForeignSource);}
        let reference=c.stopped_reference_up(id,epoch).ok_or(Error::ForeignSource)?;
        if c.two_wheel().is_some(){if reference!=0.{return Err(Error::ForeignSource);}Ok(Self::Bike(Bike::insert_parked_snapshot(b,c,m,sequence)?))}else{let spec=c.four_wheel().ok_or(Error::ForeignSource)?.physical_spec;if !(0. ..=spec.height).contains(&reference){return Err(Error::ForeignSource);}let mut h=Hatch::insert_parked_snapshot(b,c,m,sequence)?;if let Err(e)=h.restore_stopped_reference(reference){b.remove(super::Body{body:h.body(),collider:h.collider()});return Err(e);}Ok(Self::FourWheel(h))}
    }
    pub fn insert_source_loose(b:&mut Backend,c:&Car,m:[[f64;4];4],sequence:u64)->Result<Self,Error>{
        Ok(Self::Bike(Bike::insert_source_loose(b,c,m,sequence)?))
    }
    pub fn insert_near(b:&mut Backend,c:&Car,m:[[f64;4];4],sequence:u64)->Result<Self,Error>{
        match c.kind(){
            sop_core::driving::VehicleKind::TwoWheel(_)=>Ok(Self::Bike(Bike::insert_ridden(b,c,m,sequence)?)),
            sop_core::driving::VehicleKind::FourWheel(_) if super::ridden::responder_profile(c)||super::ridden::live_burn_profile(c)=>Ok(Self::FourWheel(Hatch::insert_responder(b,c,m,sequence)?)),
            sop_core::driving::VehicleKind::FourWheel(_) if super::ridden::admitted(c)=>Ok(Self::FourWheel(Hatch::insert_owned_four_wheel(b,c,m,sequence)?)),
            _=>Err(Error::ForeignSource),
        }
    }
    pub fn legacy_import_pending(&self)->bool {matches!(self,Self::FourWheel(h) if h.import_pending())}
    pub fn validate_import(&self,b:&Backend,c:&Car)->Result<(),Error>{match self{Self::FourWheel(h)=>h.validate_import(b,c),Self::Bike(_)=>if c.physical.is_none(){Ok(())}else{Err(Error::ForeignSource)}}}
    pub fn validate_import_at(&self,b:&Backend,c:&Car,m:[[f64;4];4])->Result<(),Error>{match self{Self::FourWheel(h)=>h.validate_import_at(b,c,m),Self::Bike(_)=>self.validate_import(b,c)}}
    pub fn validate_import_controls(&self,ctl:Option<Controls>)->Result<(),Error>{match self{Self::FourWheel(_)=>Hatch::validate_controls(ctl),Self::Bike(_)=>Ok(())}}
    pub fn commit_import(&mut self,b:&Backend,c:&mut Car)->Result<(),Error>{match self{Self::FourWheel(h)=>h.commit_import(b,c),Self::Bike(_)=>if c.physical.is_none(){Ok(())}else{Err(Error::ForeignSource)}}}
    pub fn fallen(&self)->bool{matches!(self,Self::Bike(v) if v.fallen())}
    pub fn player_adopted(&mut self){if let Self::Bike(v)=self{v.player_adopted();}}
    pub fn observation(&self,b:&Backend,epoch:u64)->serde_json::Value{match self{Self::Bike(v)=>v.observation(b,epoch),Self::FourWheel(v)=>v.observation(b,epoch)}}
    pub fn two_wheel_kind(&self)->Option<sop_core::two_wheel::Kind>{match self{Self::Bike(v)=>Some(v.kind()),Self::FourWheel(_)=>None}}
    pub fn four_wheel_class(&self)->Option<sop_core::vehicle::FourWheelClass>{
        match self {Self::FourWheel(v)=>Some(v.class()),Self::Bike(_)=>None}
    }
    pub fn matches(&self,car:&Car)->bool{
        match self {Self::FourWheel(v)=>v.matches(car)&&(sop_core::traffic::CityVehicle::supported_player_four_wheel(car)||sop_core::traffic::CityVehicle::supported_bus_body(car)||sop_core::traffic::CityVehicle::supported_heavy_road_body(car)||super::ridden::responder_profile(car)||super::ridden::live_burn_profile(car)),Self::Bike(v)=>car.kind()==sop_core::driving::VehicleKind::TwoWheel(v.kind())}
    }
    pub fn insert(
        b: &mut Backend,
        c: &Car,
        m: [[f64; 4]; 4],
        sequence: u64,
    ) -> Result<Self, Error> {
        match c.kind() {
            sop_core::driving::VehicleKind::FourWheel(_) => {
                Ok(Self::FourWheel(Hatch::insert_owned_four_wheel(b, c, m, sequence)?))
            }
            sop_core::driving::VehicleKind::TwoWheel(_) => {
                Ok(Self::Bike(Bike::insert(b, c, m, sequence)?))
            }
        }
    }
    pub fn wheel_count(&self) -> u8 {
        match self {
            Self::FourWheel(_) => 4,
            Self::Bike(_) => 2,
        }
    }
    pub fn body(&self) -> rapier3d_f64::dynamics::RigidBodyHandle {
        match self {
            Self::FourWheel(v) => v.body(),
            Self::Bike(v) => v.body(),
        }
    }
    pub fn collider(&self) -> rapier3d_f64::geometry::ColliderHandle {
        match self {
            Self::FourWheel(v) => v.collider(),
            Self::Bike(v) => v.collider(),
        }
    }
    pub fn prepare_queries(&mut self, b: &mut Backend) -> Result<(), Error> {
        match self {
            Self::FourWheel(v) => v.prepare_queries(b),
            Self::Bike(v) => v.prepare_queries(b),
        }
    }
    pub fn tire_targets(
        &self,
        source:&Car,
        road: sop_core::vehicle::RoadConditions,
        driven: bool,
    ) -> Result<Targets, Error> {
        match self {
            Self::FourWheel(v) => v.source_tire_targets(source,road,driven),
            Self::Bike(v) => v.tire_targets(road, driven),
        }
    }
    pub fn tires_status(&self) -> serde_json::Value {
        match self {
            Self::FourWheel(v) => v.tires_status(),
            Self::Bike(v) => v.tires_status(),
        }
    }
    pub fn update(
        &mut self,
        b: &mut Backend,
        ctl: Option<Controls>,
        t: Targets,
        source: &Car,
        chunks:&[super::Chunk],
    ) -> Result<(), Error> {
        match self {
            Self::FourWheel(v) => v.update_with_sources(b,ctl,t,source,chunks),
            Self::Bike(v) => v.update_with_sources(b, ctl, t, source.two_wheel().and_then(|s| s.tipped),chunks),
        }
    }
    pub fn publish(&mut self, b: &Backend, epoch: u64, c: &mut Car) -> Result<(), Error> {
        match self {
            Self::FourWheel(v) => v.publish(b, epoch, c),
            Self::Bike(v) => v.publish(b, epoch, c),
        }
    }
    pub fn pending_landing(&self)->bool{match self{Self::FourWheel(v)=>v.pending_landing(),Self::Bike(v)=>v.pending_landing()}}
    pub fn take_landing(&mut self) -> Option<sop_core::physical::Landing> {
        match self {
            Self::FourWheel(v) => v.take_landing(),
            Self::Bike(v) => v.take_landing(),
        }
    }
}
