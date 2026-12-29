//! Bounded temporary contact bodies. They never publish actor movement.
//! Full IDs/shape ownership are captured before Game; later legacy motion is not
//! compared against that pose when the once-only solved receipt is delivered.
use super::{
    Error,
    backend::{Backend, Body},
};
use rapier3d_f64::{
    math::{Pose, Rotation, Vector},
    parry::bounding_volume::{Aabb, BoundingVolume},
    prelude::*,
};
use sop_core::city_identity::CityActorId;
#[allow(clippy::duplicate_mod,reason="Exact bounded actor-pair layout shared with standalone native carriers")]
#[path="../native_contact_capacity.rs"]
pub mod contact_capacity;
pub const CAPACITY:usize=contact_capacity::ACTORS;
pub const PROXY_CAPACITY:usize=contact_capacity::PROXY_ACTORS;
const CONTACT_CAPACITY:usize=contact_capacity::SOLVER_PAIRS;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct RailKey { epoch:u32, car:u8, part:u8 }
impl RailKey {
    /// Only the actual prepared Native funicular owner produces this key.
    pub fn for_prepared_car(epoch:u32,car:usize,part:usize)->Option<Self>{
        (epoch>0&&car<3&&(part==0||car==2&&part==1)).then_some(Self{epoch,car:car as u8,part:part as u8})
    }
    pub fn epoch(self)->u32{self.epoch}
    pub fn car(self)->usize{usize::from(self.car)}
    pub fn part(self)->usize{usize::from(self.part)}
}
/// A separate rail namespace. Split words preserve every Source u64 ID bit
/// without inflating the enum to u64 alignment; map epochs retire old scenes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TramKey { epoch:u32, id:[u32;2], part:u8 }
impl TramKey {
    pub fn for_prepared_actor(epoch:u32,id:sop_core::trams::TramId,part:usize)->Option<Self>{
        // The first service actor is TramId(0). Only map epochs start at one.
        (epoch>0&&part<3).then_some(Self{epoch,id:[id.0 as u32,(id.0>>32)as u32],part:part as u8})
    }
    pub fn epoch(self)->u32{self.epoch}
    pub fn id(self)->sop_core::trams::TramId{sop_core::trams::TramId(u64::from(self.id[0])|(u64::from(self.id[1])<<32))}
    pub fn part(self)->usize{usize::from(self.part)}
}
impl serde::Serialize for TramKey {
    fn serialize<S:serde::Serializer>(&self,s:S)->Result<S::Ok,S::Error>{
        use serde::ser::SerializeStruct;
        let mut v=s.serialize_struct("TramKey",3)?;v.serialize_field("epoch",&self.epoch)?;v.serialize_field("id",&self.id().0)?;v.serialize_field("part",&self.part)?;v.end()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Key {
    Car(Option<CityActorId>),
    Person(CityActorId),
    ExternalPerson(CityActorId),
    Walker,
    Funicular(RailKey),
    Tram(TramKey),
    PlayerAir(sop_core::helicopter::Key),
}
impl Key {
    fn city_id(self)->Option<CityActorId>{match self{Self::Car(id)=>id,Self::Person(id)|Self::ExternalPerson(id)=>Some(id),Self::Walker|Self::Funicular(_)|Self::Tram(_)|Self::PlayerAir(_)=>None}}
}
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub enum Primitive {
    Box {
        half: [f64; 3],
        offset: [f64; 3],
    },
    Capsule {
        radius: f64,
        half_segment: f64,
        offset: f64,
    },
    /// Exact Source Chopper car-query cylinder, never a support/solid surface.
    Cylinder { radius:f64, half_height:f64, offset:f64 },
}
impl Primitive {
    fn valid_capsule(radius: f64, half_segment: f64, offset: f64) -> bool {
        radius.is_finite() && radius > 0. && radius <= 1.
            && (0. ..=3.).contains(&half_segment)
            && offset.is_finite() && offset.abs() <= 4.
    }
    /// The same canonical chassis for owned snapshots and proposed-body queries.
    /// Creating its shape never claims an actor key or a movement authority.
    pub fn car_chassis(car:&sop_core::driving::Car)->Self{
        let d=car.dimensions();Self::Box{half:[d.length/2.,d.height/2.,d.width/2.],offset:[0.,d.height/2.,0.]}
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Snapshot {
    pub key: Key,
    pub primitive: Primitive,
    pub matrix: [[f64; 4]; 4],
    pub velocity: [f64; 3],
    pub angular_velocity: [f64; 3],
    pub mass: f64,
}
/// An upright-axis civilian has yaw only, no angular velocity or scale.
/// Keep these narrower inputs until a physical proxy is actually needed.
pub struct PersonQuery {
    pub id: CityActorId,
    pub primitive: Primitive,
    pub position: [f64; 3],
    pub heading: f64,
    pub velocity: [f64; 3],
}
impl PersonQuery {
    pub(super) fn snapshot(&self) -> Snapshot {
        Snapshot {
            key: Key::Person(self.id),
            primitive: self.primitive,
            matrix: glam::DMat4::from_rotation_translation(
                glam::DQuat::from_rotation_y(self.heading),
                glam::DVec3::from_array(self.position),
            ).to_cols_array_2d(),
            velocity: self.velocity,
            angular_velocity: [0.; 3],
            mass: 0.,
        }
    }
    /// Yaw leaves both endpoints of a vertical capsule unchanged. Use the
    /// same endpoints, skin and velocity expansion as Snapshot::query_aabb.
    /// A fallen person's box needs the full orientation-dependent path.
    pub(super) fn capsule_bounds(&self, prediction: f64) -> Result<Option<Aabb>, Error> {
        let Primitive::Capsule { radius, half_segment, offset } = self.primitive else {
            return Ok(None);
        };
        if !Primitive::valid_capsule(radius, half_segment, offset)
            || !self.heading.is_finite()
            || !self.position.into_iter().chain(self.velocity).all(f64::is_finite)
            || !prediction.is_finite() || prediction < 0.
        {
            return Err(Error::Invalid);
        }
        let [x, y, z] = self.position;
        let mut bounds = Aabb::new(
            Vector::new(x, y + (offset - half_segment), z) - Vector::splat(radius),
            Vector::new(x, y + (offset + half_segment), z) + Vector::splat(radius),
        );
        bounds.loosen(prediction / 2. + super::DT * glam::DVec3::from_array(self.velocity).length());
        Ok(Some(bounds))
    }
}
impl Snapshot {
    /// Exact rigid primitive extent, without allocating a SharedShape. This is
    /// also the Source civilian query extent before local collider admission.
    pub(super) fn query_aabb(&self, prediction: f64) -> Result<Aabb, Error> {
        self.validate()?;
        if !prediction.is_finite() || prediction < 0. { return Err(Error::Invalid); }
        let m = glam::DMat4::from_cols_array_2d(&self.matrix);
        let (lo, hi, radius) = match self.primitive {
            Primitive::Box { half, offset } => {
                let c = m.transform_point3(glam::DVec3::from_array(offset));
                let extent = m.x_axis.truncate().abs() * half[0]
                    + m.y_axis.truncate().abs() * half[1] + m.z_axis.truncate().abs() * half[2];
                (c - extent, c + extent, glam::DVec3::from_array(half).length() + glam::DVec3::from_array(offset).length())
            }
            Primitive::Capsule { radius, half_segment, offset } => {
                let a = m.transform_point3(glam::DVec3::new(0., offset - half_segment, 0.));
                let b = m.transform_point3(glam::DVec3::new(0., offset + half_segment, 0.));
                (a.min(b) - glam::DVec3::splat(radius), a.max(b) + glam::DVec3::splat(radius), radius + half_segment + offset.abs())
            }
            Primitive::Cylinder{radius,half_height,offset}=>{
                let c=m.transform_point3(glam::DVec3::new(0.,offset,0.));
                let axis=m.y_axis.truncate().abs();
                let radial=(glam::DVec3::ONE-axis*axis).max(glam::DVec3::ZERO);
                let e=axis*half_height+glam::DVec3::from_array(radial.to_array().map(f64::sqrt))*radius;
                (c-e,c+e,radius+half_height+offset.abs())
            }
        };
        let mut aabb = Aabb::new(Vector::from_array(lo.to_array()), Vector::from_array(hi.to_array()));
        aabb.loosen(prediction / 2. + super::DT * (glam::DVec3::from_array(self.velocity).length()
            + radius * glam::DVec3::from_array(self.angular_velocity).length()));
        Ok(aabb)
    }
    /// Same primitive/skin/swept bounds used by the sole-step query bank.
    /// A dormant logical car needs a body whenever this actual query can touch it.
    pub fn car_query_relevant(&self,car:&sop_core::driving::Car,height:Option<f64>)->Result<bool,Error>{
        self.car_query()(super::driver::ParkedProbe::new(car,height))
    }
    /// Validate the same frozen walker geometry only once per roster pass.
    /// Propagate errors at the first actual query as in the scalar path.
    pub fn car_query(&self)->impl Fn(super::driver::ParkedProbe<'_>)->Result<bool,Error> {
        let bounds=self.query_aabb(0.05);
        move |probe|{
        let bounds=bounds?;
        let (car,height,radius)=(probe.car(),probe.height(),probe.radius());
        if !radius.is_finite(){return Err(Error::Invalid);}
        let Some(height)=height else{return Ok(true);};if !height.is_finite(){return Err(Error::Invalid);}
        let centre=Vector::new(car.x,height,-car.y);let closest=centre.clamp(bounds.mins,bounds.maxs);
        Ok((centre-closest).length_squared()<=radius*radius)
        }
    }
    fn validate(&self) -> Result<(), Error> {
        if self.key == Key::Car(None) {
            return Err(Error::ForeignSource);
        }
        super::RigidPose::from_matrix(self.matrix)?;
        if self
            .velocity
            .into_iter()
            .chain(self.angular_velocity)
            .chain([self.mass])
            .any(|v| !v.is_finite())
            || self.mass < 0.
            || (matches!(self.key, Key::Car(_)) && self.mass == 0.)
        {
            return Err(Error::Invalid);
        }
        if matches!(self.key,Key::PlayerAir(_))
            && (self.mass!=0.||!matches!(self.primitive,Primitive::Cylinder{..})
                ||self.matrix[1]!=[0.,1.,0.,0.]) {return Err(Error::ForeignSource);}
        let valid = match self.primitive {
            Primitive::Box { half, offset } => {
                half.into_iter()
                    .all(|v| v.is_finite() && v > 0. && v <= 10.)
                    && offset.into_iter().all(|v| v.is_finite() && v.abs() <= 10.)
            }
            Primitive::Capsule {
                radius,
                half_segment,
                offset,
            } => Primitive::valid_capsule(radius, half_segment, offset),
            Primitive::Cylinder{radius,half_height,offset}=>
                matches!(self.key,Key::PlayerAir(_))&&radius==1.3&&half_height==1.5&&offset==1.5,
        };
        if valid { Ok(()) } else { Err(Error::Invalid) }
    }
    fn pose(&self) -> Pose {
        let m = glam::DMat4::from_cols_array_2d(&self.matrix);
        let (_, q, t) = m.to_scale_rotation_translation();
        Pose::from_parts(
            Vector::from_array(t.to_array()),
            Rotation::from_array(q.to_array()),
        )
    }
}
/// Real legacy effect delivery requirements, checked before the dynamic step.
/// The32m bound covers the existing <=16m consumer square, one source dt of
/// profile/current speed and the Source controller's ±3.2m lateral offset.
pub fn legacy_car_consumer(
    car: &sop_core::driving::Car,
    held: bool,
    world: &impl sop_core::play::Ground,
) -> Result<Option<&'static str>, Error> {
    legacy_car_consumer_with_riders(car,held,world,false)
}
pub fn legacy_car_consumer_with_riders(
    car:&sop_core::driving::Car,held:bool,world:&impl sop_core::play::Ground,
    riders_preflighted:bool,
)->Result<Option<&'static str>,Error>{
    if car.two_wheel().is_some() && (car.rider.is_some() || car.courier.is_some()) && !riders_preflighted {
        return Ok(Some("actual_cycle_rider_effects_unavailable"));
    }
    sop_core::driving::body_contact::validate(car).map_err(|_| Error::Invalid)?;
    if held {
        return Ok(None);
    }
    match sop_core::play::native_car::readiness(car, world, 0.05) {
        Ok(()) => {}
        Err(sop_core::play::native_car::Error::Unready) => {
            return Ok(Some("actual_legacy_consumer_support"));
        }
        Err(_) => return Err(Error::Invalid),
    }
    let Some(bounds)=legacy_car_consumer_region(car)? else{return Ok(Some("actual_legacy_consumer_motion_bound"));};
    if ![bounds[0][0],car.x,bounds[1][0]].into_iter().all(|x| {
        [bounds[0][1],car.y,bounds[1][1]].into_iter().all(|y|world.ready(x,y))
    }) {return Ok(Some("actual_legacy_consumer_swept_support"));}
    Ok(None)
}
/// The SAME Source consumer envelope used by the guard above. A refused
/// actual owner can request these CPU Worlds without inventing floor or GPU
/// readiness, changing the solve or guessing a second safety radius.
pub fn legacy_car_consumer_region(car:&sop_core::driving::Car)->Result<Option<[[f64;2];2]>,Error>{
    sop_core::driving::body_contact::validate(car).map_err(|_|Error::Invalid)?;
    let accel = car.four_wheel().map_or_else(
        || match car.kind() {
            sop_core::driving::VehicleKind::TwoWheel(k) => {
                sop_core::two_wheel::profile(k).spec().accel
            }
            _ => 0.,
        },
        |c| c.physical_spec.accel,
    );
    let speed = car.speed().max(car.vmax()) + (accel.abs() + 9.81 + 3.) * super::DT;
    let d = car.dimensions();
    let consumer = (d.length / 2. + d.width / 2. + speed * 0.05 + 2.5).max(8.);
    if consumer > 16. {
        return Ok(None);
    }
    let span = consumer + speed * super::DT + 6.4 + 0.01;
    if !span.is_finite() || span > 32. {
        return Ok(None);
    }
    Ok(Some([[car.x-span,car.y-span],[car.x+span,car.y+span]]))
}
// Both counters are subsets of the preallocated proxy bank. Leave
// arithmetic on the combined full-ID union in usize.
const _: () = assert!(PROXY_CAPACITY < u16::MAX as usize);
pub struct Inputs {
    pub(super) driver_tune: sop_core::vehicle::DriverTune,
    values: Box<[Option<Snapshot>; PROXY_CAPACITY]>,
    len: usize,
    cars: usize,
    people: usize,
    air: u16,
    primary: usize,
    parked: u16,
    flight: bool,
    walking: bool,
    namespace: Option<sop_core::city_identity::CityIds>,
}
impl Default for Inputs {
    fn default() -> Self {
        Self {
            driver_tune: Default::default(),
            values: vec![None; PROXY_CAPACITY].into_boxed_slice().try_into().expect("fixed Source input bank length"),
            len: 0,
            cars: 0,
            people: 0,
            air: 0,
            primary: 0,
            parked: 0,
            flight: false,
            walking: false,
            namespace: None,
        }
    }
}
impl Inputs {
    pub const fn heap_capacity_bytes()->usize{PROXY_CAPACITY*std::mem::size_of::<Option<Snapshot>>()}
    pub fn driver_tuning(&mut self, tune: sop_core::vehicle::DriverTune) -> Result<(), Error> {
        if !tune.valid() { return Err(Error::Invalid); }
        self.driver_tune = tune;
        Ok(())
    }
    pub fn clear(&mut self){self.driver_tune=Default::default();self.values[..self.len].fill(None);self.len=0;self.cars=0;self.people=0;self.air=0;self.primary=0;self.parked=0;self.flight=false;self.walking=false;self.namespace=None;}
    /// The actual Scene's primary allocation pool: cars and service people
    /// compete for these same leases. Secondary civilians stay independently
    /// bounded. Providers still authenticate actual body/person ownership;
    /// this borrowed namespace only certifies the simultaneous capacity union.
    pub fn bind_city_namespace(&mut self, ids: &sop_core::city_identity::CityIds) -> Result<(), Error> {
        if self.len != 0 || ids.capacity() != contact_capacity::CITY_CAR_BODIES { return Err(Error::ForeignSource); }
        self.namespace = Some(ids.clone());
        Ok(())
    }
    /// Service owners pass the actual primary pool retained by their leases.
    /// A foreign scene with coincidentally equal ID bits cannot enlarge this
    /// Scene's mixed union or publish a stale service-person snapshot.
    pub fn push_primary(&mut self, snapshot: Snapshot, owner: &sop_core::city_identity::CityIds) -> Result<(), Error> {
        if self.namespace.as_ref().is_none_or(|ids| !ids.same_pool(owner))
            || snapshot.key.city_id().is_none_or(|id| !owner.contains(id) || !owner.is_live(id)) {
            return Err(Error::ForeignSource);
        }
        self.push(snapshot)
    }
    /// Called after service and car admission. Ridden vehicles are
    /// already committed to the same bank, but submitted separately.
    pub fn crowd_query_limit(&self, ridden: usize) -> usize {
        if self.namespace.is_none() { return contact_capacity::CROWD_PEOPLE; }
        contact_capacity::crowd_query_limit(self.primary + usize::from(self.parked) + ridden)
    }
    pub fn remaining(&self)->usize{PROXY_CAPACITY-self.len}
    pub fn push_tram_group(&mut self,group:[Snapshot;3])->Result<(),Error>{
        if self.remaining()<3{return Err(Error::Limit);}
        let Key::Tram(first)=group[0].key else{return Err(Error::ForeignSource);};
        for(i,s)in group.iter().enumerate(){
            s.validate()?;
            if !matches!(s.key,Key::Tram(k)if k.epoch()==first.epoch()&&k.id()==first.id()&&k.part()==i)
                ||self.iter().any(|old|old.key==s.key){return Err(Error::ForeignSource);}
        }
        for s in group{self.values[self.len]=Some(s);self.len+=1;}Ok(())
    }
    pub fn push_walking(&mut self,s:Snapshot)->Result<(),Error>{
        // A just-recovered walker may still use the authored Getup box.
        if s.key!=Key::Walker || self.flight || s.mass!=0. || !matches!(s.primitive,Primitive::Capsule{..}|Primitive::Box{..}){return Err(Error::ForeignSource);}
        self.push(s)?;
        self.walking=true;
        Ok(())
    }
    /// Unlike a contact-only pedestrian, flight commits the actual solved
    /// capsule. Seal the role with the same input bank and identity.
    pub fn push_flight(&mut self, s: Snapshot) -> Result<(),Error> {
        if s.key!=Key::Walker || s.mass!=0. || !matches!(s.primitive,Primitive::Capsule{..}) {
            return Err(Error::ForeignSource);
        }
        let [pitch,yaw,roll]=s.angular_velocity;
        if s.matrix[1]!=[0.,1.,0.,0.] || pitch!=0. || roll!=0. || yaw.abs()*super::DT>std::f64::consts::PI+1e-12 {
            return Err(Error::Invalid);
        }
        self.push(s)?;
        self.flight=true;
        Ok(())
    }
    pub fn push(&mut self, s: Snapshot) -> Result<(), Error> {
        s.validate()?;
        if self.values[..self.len]
            .iter()
            .flatten()
            .any(|v| v.key == s.key || s.key.city_id().is_some_and(|id|v.key.city_id()==Some(id)))
        {
            return Err(Error::ForeignSource);
        }
        if self.len == PROXY_CAPACITY {
            return Err(Error::Limit);
        }
        let cars = self.cars + usize::from(matches!(s.key, Key::Car(_)));
        let people = self.people + usize::from(matches!(s.key, Key::Person(_)|Key::ExternalPerson(_)));
        let air = self.air + u16::from(matches!(s.key,Key::PlayerAir(_)));
        let mut parked = self.parked;
        let primary = if let Some(ids) = &self.namespace {
            let is_primary = if let Some(id) = s.key.city_id() {
                if !ids.is_live(id) { return Err(Error::ForeignSource); }
                let primary = ids.contains(id);
                if matches!(s.key, Key::Car(_)) && !primary {
                    // Only the explicit Parked pool of this SAME issuer may
                    // supply a non-primary car. Crowd and foreign keys refuse.
                    if ids.parked_pool().is_none_or(|pool| !pool.contains(id)) { return Err(Error::ForeignSource); }
                    parked += 1;
                }
                if !primary && !matches!(s.key,Key::Car(_)) && ids.crowd_pool().is_none_or(|pool|!pool.contains(id)){return Err(Error::ForeignSource);}
                primary
            } else { false };
            let primary = self.primary + usize::from(is_primary);
            // Parked cars share the fixed car-body union, not Crowd slots.
            // Car(None) is rejected by validate(); all remaining secondary
            // identities are people from the actual secondary pool.
            let secondary = cars + people - primary - usize::from(parked);
            if primary > contact_capacity::CITY_CAR_BODIES || secondary > contact_capacity::crowd_query_limit(primary + usize::from(parked)) {
                return Err(Error::Limit);
            }
            primary
        } else {
            if people > contact_capacity::PEOPLE { return Err(Error::Limit); }
            self.primary
        };
        if cars > contact_capacity::CARS || usize::from(air)>contact_capacity::PLAYER_AIR_QUERIES {
            return Err(Error::Limit);
        }
        if matches!(s.key,Key::Funicular(_))&&self.iter().filter(|v|matches!(v.key,Key::Funicular(_))).count()==contact_capacity::FUNICULAR_PARTS{return Err(Error::Limit);}
        self.values[self.len] = Some(s);
        self.len += 1;
        self.cars = cars;
        self.people = people;
        self.air = air;
        self.primary = primary;
        self.parked = parked;
        Ok(())
    }
    pub fn iter(&self) -> impl Iterator<Item = &Snapshot> {
        self.values[..self.len].iter().flatten()
    }
    pub fn is_empty(&self)->bool {self.len()==0}
    pub fn len(&self) -> usize {
        self.len
    }
}
#[derive(Clone, Copy)]
struct Slot {
    source: Snapshot,
    body: Body,
}
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Contact {
    /// None is the original Hatch; Some is the actual owned City body.
    pub source:Option<CityActorId>,
    pub already_solved:bool,
    pub key: Key,
    pub point: [f64; 3],
    pub normal: [f64; 3],
    pub impulse: [f64; 3],
    pub closing_speed: f64,
    pub mass: f64,
    /// Source bump() uses car.vx/vy, not wheel spin, point velocity or
    /// the other person's motion. Preserve both solver witnesses below.
    pub car_velocity: [f64; 2],
    pub car_mass: f64,
    pub hatch_velocity: [f64; 3],
    pub other_velocity:[f64;3],
}
impl Contact {
    pub fn car_speed(&self) -> f64 {
        self.car_velocity[0].hypot(self.car_velocity[1])
    }
}
pub(super) struct Proxies {
    // Slots retain their exact order and holes. The unoccupied suffix is
    // often thousands of rows when a local scene has only a few contacts.
    used_end: usize,
    slots: Box<[Option<Slot>; PROXY_CAPACITY]>,
    // Keep the fixed pair bank off the event thread's stack, including its
    // constructor temporary. Box::new([None; N]) would still build it inline.
    contacts: Box<[Option<Contact>; CONTACT_CAPACITY]>,
    len: usize,
    pending: bool,
    pub(super) flight: bool,
    walking: bool,
}
impl Default for Proxies {
    fn default() -> Self {
        Self {
            used_end: 0,
            slots: vec![None; PROXY_CAPACITY].into_boxed_slice().try_into().unwrap_or_else(|_|panic!("fixed Source proxy bank length")),
            contacts: vec![None; CONTACT_CAPACITY]
                .into_boxed_slice()
                .try_into()
                .expect("fixed R2 contact bank length"),
            len: 0,
            pending: false,
            flight: false,
            walking: false,
        }
    }
}
impl Proxies {
    pub(super) const fn heap_capacity_bytes() -> usize {
        CONTACT_CAPACITY * std::mem::size_of::<Option<Contact>>()+PROXY_CAPACITY*std::mem::size_of::<Option<Slot>>()
    }
    fn trim_slots(&mut self){
        while self.used_end!=0 && self.slots[self.used_end-1].is_none(){self.used_end-=1;}
    }
    pub(super) fn retire_car(&mut self,b:&mut Backend,id:Option<CityActorId>)->usize{
        let key=Key::Car(id);let mut removed=0;
        for s in self.slots[..self.used_end].iter_mut(){if s.is_some_and(|s|s.source.key==key){b.remove(s.take().unwrap().body);removed+=1;}}
        let mut n=0;
        for i in 0..self.len{if let Some(c)=self.contacts[i]&&c.source!=id&&c.key!=key{self.contacts[n]=Some(c);n+=1;}}
        self.contacts[n..self.len].fill(None);self.len=n;self.trim_slots();removed
    }
    /// Cold synchronization only. A changed identity/primitive requires a new
    /// shape; the caller must complete this before admission of the fixed tick.
    pub fn prepare(&mut self, b: &mut Backend, input: &Inputs) -> Result<(), Error> {
        if self.pending {
            return Err(Error::ForeignSource);
        }
        for s in input.iter() {
            s.validate()?;
        }
        // A ground contact proxy is sealed at its *beginning* pose. On
        // takeoff retire that proxy before creating the dynamic flight body
        // from the actual current Walker, then keep the solved pose in flight.
        let takeoff=input.flight && !self.flight;
        if input.flight && self.flight {
            let from=input.iter().find(|s|s.key==Key::Walker).ok_or(Error::ForeignSource)?;
            let slot=self.slots[..self.used_end].iter().flatten().find(|s|s.source.key==Key::Walker)
                .ok_or(Error::ForeignSource)?;
            let rb=&b.world.bodies[slot.body.body];
            let requested=from.pose();
            if !rb.is_dynamic() || slot.source.primitive!=from.primitive
                || (rb.translation()-requested.translation).length_squared()>=1e-14
                || rb.rotation().dot(requested.rotation).abs()<=1.-1e-10 {
                return Err(Error::ForeignSource);
            }
        }
        let changed_foot=self.walking!=input.walking;
        self.walking=input.walking;
        self.flight=input.flight;
        for slot in self.slots[..self.used_end].iter_mut() {
            if slot.is_some_and(|s| {
                ((takeoff || changed_foot) && s.source.key==Key::Walker) || !input
                    .iter()
                    .any(|n| n.key == s.source.key && n.primitive == s.source.primitive)
            }) {
                b.remove(slot.take().unwrap().body);
            }
        }
        self.trim_slots();
        for s in input.iter() {
            if let Some(slot) = self
                .slots[..self.used_end]
                .iter_mut()
                .flatten()
                .find(|v| v.source.key == s.key)
            {
                slot.source = *s;
                continue;
            }
            let i = self
                .slots[..self.used_end]
                .iter()
                .position(Option::is_none)
                .unwrap_or(self.used_end);
            if i==PROXY_CAPACITY{return Err(Error::Limit);}
            let collider = match s.primitive {
                Primitive::Box { half, offset } => {
                    ColliderBuilder::cuboid(half[0], half[1], half[2])
                        .translation(Vector::from_array(offset))
                }
                Primitive::Capsule {
                    radius,
                    half_segment,
                    offset,
                } => ColliderBuilder::capsule_y(half_segment, radius)
                    .translation(Vector::new(0., offset, 0.)),
                Primitive::Cylinder{radius,half_height,offset}=>
                    ColliderBuilder::cylinder(half_height,radius).translation(Vector::new(0.,offset,0.))
                        .sensor(true).mass(0.).collision_groups(InteractionGroups::none()),
            }
            .user_data(if matches!(s.key,Key::Car(_)|Key::Person(_)|Key::ExternalPerson(_)|Key::Walker){super::bridge_opening::SOURCE_ORIGIN}else{0})
            .friction(0.)
            .friction_combine_rule(CoefficientCombineRule::Min)
            .restitution(0.25);
            // Explicit first-profile interoperability: frictionless kinematic
            // peer contacts. Public0.36.1 exposes whole-step normal impulse but
            // not the full-step world tangent basis. Never guess that impulse.
            let (body, collider) = if matches!(s.key,Key::Person(_)|Key::ExternalPerson(_)|Key::Walker) {
                // One translational effective mass for the whole character,
                // independent of animation shape. Only the chassis keeps
                // solved motion. Source owns the actual knock and fall.
                b.world.insert(
                    RigidBodyBuilder::dynamic().gravity_scale(0.).lock_rotations().pose(s.pose()),
                    collider.mass(75.).user_data(if self.walking && s.key==Key::Walker {
                        super::raycast_vehicle::FOOT_PROXY
                    } else {super::raycast_vehicle::PERSON_PROXY})
                        .active_hooks(ActiveHooks::FILTER_CONTACT_PAIRS|ActiveHooks::MODIFY_SOLVER_CONTACTS),
                )
            } else {
                b.world.insert(RigidBodyBuilder::kinematic_velocity_based().pose(s.pose()),collider)
            };
            self.used_end=self.used_end.max(i+1);
            self.slots[i] = Some(Slot {
                source: *s,
                body: Body { body, collider },
            });
        }
        Ok(())
    }
    /// No identity/shape mutation or resource allocation in the simulation step.
    pub fn before(&mut self, b: &mut Backend, input: &Inputs) -> Result<(), Error> {
        if self.pending || self.walking!=input.walking || self.flight!=input.flight || input.len() != self.slots[..self.used_end].iter().flatten().count() {
            return Err(Error::ForeignSource);
        }
        for s in input.iter() {
            let slot = self
                .slots[..self.used_end]
                .iter()
                .flatten()
                .find(|p| p.source.key == s.key && p.source.primitive == s.primitive)
                .ok_or(Error::ForeignSource)?;
            if slot.source.matrix != s.matrix
                || slot.source.velocity != s.velocity
                || slot.source.angular_velocity != s.angular_velocity
            {
                return Err(Error::ForeignSource);
            }
        }
        for slot in self.slots[..self.used_end].iter().flatten() {
            let s = slot.source;
            let body = &mut b.world.bodies[slot.body.body];
            // The flight capsule is axially symmetric. A yaw-only turn
            // changes heading without sweeping any extra volume. Keep the
            // ordinary rotation limit for every other body and on landing.
            if s.key==Key::Walker {body.set_allow_fast_rotation(self.flight);}
            if !(self.flight && s.key==Key::Walker) {
                body.set_position(s.pose(), false);
            }
            let mut angular = Vector::from_array(s.angular_velocity);
            if self.flight && s.key==Key::Walker {
                // Rapier 0.36 integrate_linearized normalizes (w*dt/2,1)
                // on each solver iteration. Invert that yaw response, so a
                // requested turn reaches the Source heading without pose resets.
                let params=&b.world.integration_parameters;
                let half_step=params.dt/(2.*params.num_solver_iterations as f64);
                angular.y=(angular.y*half_step).tan()/half_step;
            }
            let lever = body.center_of_mass() - body.position().translation;
            body.set_linvel(Vector::from_array(s.velocity) + angular.cross(lever), false);
            body.set_angvel(angular, false);
            // A station wait can remove this real kinematic body from Rapier's
            // active set. Source movement must reactivate it; setting velocity
            // with wake=false alone leaves the collision body one tick behind.
            // Zero-motion snapshots retain ordinary sleeping/support behavior.
            if s.velocity.into_iter().chain(s.angular_velocity).any(|v|v!=0.) {
                body.wake_up(true);
            }
            let pose = *body.position();
            // Wheel queries run before the sole pipeline step. Publish this
            // actual begin-frame body+local shape pose, not last step's cached
            // collider transform. No collision/island pipeline is consumed.
            let collider = &mut b.world.colliders[slot.body.collider];
            let local = *collider.position_wrt_parent().ok_or(Error::Backend)?;
            collider.set_position(pose * local);
            let aabb = collider.compute_aabb();
            b.world
                .broad_phase
                .set_aabb(&b.world.integration_parameters, slot.body.collider, aabb);
        }
        // Only the preceding sealed prefix was ever occupied. Keep the full
        // hard-bound bank reserved without clearing14MiB for a sparse frame.
        self.contacts[..self.len].fill(None);
        self.len = 0;
        Ok(())
    }
    #[allow(dead_code,reason="Canonical lower-level contact probe retained for existing CPU qualification")]
    pub fn after(
        &mut self,
        b: &Backend,
        collider: ColliderHandle,
        before_velocity: Vector,
        before_omega: Vector,
    ) -> Result<(), Error> {
        let body=b.world.colliders[collider].parent().ok_or(Error::Invalid)?;
        self.after_from(b,None,collider,before_velocity,before_omega,b.world.bodies[body].mass()).map(|_|())
    }
    pub fn after_from(
        &mut self,b:&Backend,source:Option<CityActorId>,collider:ColliderHandle,
        before_velocity:Vector,before_omega:Vector,car_mass:f64,
    )->Result<super::backend::Candidates,Error>{
        if !car_mass.is_finite() || car_mass <= 0. {return Err(Error::Invalid);}
        let candidates=b.contact_candidates(collider);
        for slot in self.slots[..self.used_end].iter().flatten() {
            if !candidates.may_contain(slot.body.collider){continue;}
            let pair = b.world.narrow_phase.contact_pair(collider, slot.body.collider);
            if pair.is_none() && b.split.is_none() { continue; }
            let first = pair.is_some_and(|p| p.collider1 == collider);
            let peer = &b.world.bodies[slot.body.body];
            let incoming = if self.flight && slot.source.key == Key::Walker {
                (Vector::from_array(slot.source.velocity), Vector::from_array(slot.source.angular_velocity))
            } else { (peer.linvel(), peer.angvel()) };
            let super::backend::substeps::Totals {
                mut total, largest: mut dominant, mut closing, point: mut weighted_point,
                mut impulse, mut normal, incoming: mut weighted_velocity, other_incoming: mut peer_velocity,
            } = b.early_totals(collider, slot.body.collider, (before_velocity, before_omega), incoming);
            for manifold in pair.map_or(&[][..], |p| p.solver_manifolds()) {
                // Cuboid Hatch versus the preflighted primitive peer: no
                // composite/subshape transforms or soft-surface materials.
                let n = manifold.data.normal * if first { 1. } else { -1. };
                let mut seen = super::backend::SolverPoints::default();
                let mut sum = 0.;
                for sc in &manifold.data.solver_contacts {
                    let i = (sc.contact_id[0] & 0x7fff_ffff) as usize;
                    if !seen.insert(i, manifold.points.len())
                        .map_err(|e| e.at("actors solver contact index"))?
                    {
                        continue;
                    }
                    let p = &manifold.points[i];
                    let lambda = p.data.impulse;
                    if !lambda.is_finite() || lambda < 0. {
                        return Err(Error::BackendAt("actors solver impulse/finite state"));
                    }
                    let (local, dh, dp) = if first {
                        (p.local_p1, p.data.solver_dp1, p.data.solver_dp2)
                    } else {
                        (p.local_p2, p.data.solver_dp2, p.data.solver_dp1)
                    };
                    let point = b.world.colliders[collider]
                        .position()
                        .transform_point(local);
                    let hvel = before_velocity + before_omega.cross(dh);
                    let pvel = incoming.0 + incoming.1.cross(dp);
                    closing = closing.max((hvel - pvel).dot(n).max(0.));
                    weighted_point += point * lambda;
                    weighted_velocity += hvel * lambda;
                    peer_velocity+=pvel*lambda;
                    total += lambda;
                    sum += lambda;
                }
                impulse += n * sum;
                if sum > dominant {
                    dominant = sum;
                    normal = n;
                }
            }
            if total > 0. {
                let point = weighted_point / total;
                if !point.is_finite() || !impulse.is_finite() || self.len >= CONTACT_CAPACITY {
                    return Err(Error::BackendAt("actors solver impulse/finite state"));
                }
                let hatch_velocity = weighted_velocity / total;
                self.contacts[self.len] = Some(Contact {
                    source,already_solved:false,
                    key: slot.source.key,
                    point: point.to_array(),
                    normal: normal.to_array(),
                    impulse: impulse.to_array(),
                    closing_speed: closing,
                    mass: slot.source.mass,
                    car_velocity: [before_velocity.x,-before_velocity.z],car_mass,
                    hatch_velocity: hatch_velocity.to_array(),
                    other_velocity:(peer_velocity/total).to_array(),
                });
                self.len += 1;
            }
        }
        self.pending = true;
        Ok(candidates)
    }
    /// The actual two dynamic chassis share the same solve. Retain normal
    /// gameplay evidence without relaying a second physical impulse.
    #[allow(clippy::too_many_arguments,reason="Actual full-ID pair, bodies and both presolve snapshots remain explicit")]
    #[allow(dead_code,reason="Canonical lower-level contact probe retained for existing CPU qualification")]
    pub fn dynamic_pair(&mut self,b:&Backend,other:CityActorId,a:Body,peer:Body,
        am:super::prop_impacts::Motion,bm:super::prop_impacts::Motion,mass:f64)->Result<(),Error>{
        self.dynamic_pair_from(b,None,other,a,peer,am,bm,mass)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn dynamic_pair_from(&mut self,b:&Backend,source:Option<CityActorId>,other:CityActorId,a:Body,peer:Body,am:super::prop_impacts::Motion,bm:super::prop_impacts::Motion,mass:f64)->Result<(),Error>{
        if let Some(c)=super::prop_impacts::solved(b,a,peer,am,bm)?{
            if self.len==CONTACT_CAPACITY{return Err(Error::Limit);}
            self.contacts[self.len]=Some(Contact{source,already_solved:true,key:Key::Car(Some(other)),
                point:c.point.to_array(),normal:c.normal.to_array(),impulse:c.impulse.to_array(),
                car_velocity:[am.components().0.x,-am.components().0.z],car_mass:b.world.bodies[a.body].mass(),
                closing_speed:c.closing,mass,hatch_velocity:c.incoming.to_array(),other_velocity:c.other_incoming.to_array()});
            self.len+=1;
        }Ok(())
    }
    pub(super) fn walking_body(&self)->Option<Body>{
        if !self.walking{return None;}
        self.budget_slots().find_map(|(s,b)|(s.key==Key::Walker).then_some(b))
    }
    pub(super) fn budget_slots(&self)->impl Iterator<Item=(&Snapshot,Body)>{self.slots[..self.used_end].iter().flatten().map(|s|(&s.source,s.body))}
    pub(super) fn player_air_body(&self,key:sop_core::helicopter::Key)->Option<Body>{
        self.slots[..self.used_end].iter().flatten().find(|s|s.source.key==Key::PlayerAir(key)).map(|s|s.body)
    }
    pub(super) fn car_body(&self,id:Option<CityActorId>)->Option<(&Snapshot,Body)>{
        self.slots[..self.used_end].iter().flatten().find(|s|s.source.key==Key::Car(id)).map(|s|(&s.source,s.body))
    }
    pub(super) fn retire_player_air(&mut self,b:&mut Backend,key:sop_core::helicopter::Key)->Result<bool,Error>{
        if self.pending{return Ok(false);}
        for slot in self.slots[..self.used_end].iter_mut(){
            if slot.is_some_and(|s|s.source.key==Key::PlayerAir(key)){
                b.remove(slot.take().unwrap().body);self.trim_slots();return Ok(true);
            }
        }
        Ok(true)
    }
    // A separating or stationary overlap can have zero normal impulse.
    // Source still permits an already requested tram shove. Query only the
    // sealed Rapier pair, without manufacturing an impact in contacts().
    pub(super) fn tram_overlap(
        &self, b:&Backend, car:ColliderHandle, epoch:u32, id:sop_core::trams::TramId,
    )->Option<sop_core::driving::body_contact::Contact>{
        if !self.pending {return None;}
        self.slots[..self.used_end].iter().flatten().filter_map(|s|{
            let Key::Tram(key)=s.source.key else{return None};
            if key.epoch()!=epoch || key.id()!=id {return None;}
            let rail=s.body.collider;
            let pair=b.world.narrow_phase.contact_pair(rail,car)?;
            let (m,p)=pair.find_deepest_contact()?;
            if !p.dist.is_finite() || p.dist>=0. {return None;}
            let first=pair.collider1==rail;
            let n=m.data.normal*if first {1.} else {-1.};
            let at=b.world.colliders[rail].position().transform_point(if first {p.local_p1} else {p.local_p2});
            Some((p.dist,sop_core::driving::body_contact::Contact{
                hit:0.,point:[at.x,-at.z],normal:[n.x,-n.z],impulse:false,
            }))
        }).min_by(|a,b|a.0.total_cmp(&b.0)).map(|(_,touch)|touch)
    }
    pub fn snapshots(&self) -> impl Iterator<Item = &Snapshot> {
        self.slots[..self.used_end].iter().flatten().map(|s| &s.source)
    }
    /// Source trams use the frozen begin-frame body/old velocity at their car
    /// contact phase. Rapier may integrate this collision-only proxy internally;
    /// restore that sealed pose before receipts/queries/publication. Service
    /// remains the sole mover and performs its actual update at the later phase.
    /// People likewise expose their sealed pose and incoming velocity to
    /// contact consumers, including the strongest-hit injury selector.
    pub(super) fn restore_frozen_sources(&self,b:&mut Backend)->Result<(),Error>{
        for s in self.slots[..self.used_end].iter().flatten().filter(|s|matches!(s.source.key,Key::Tram(_)|Key::Person(_)|Key::ExternalPerson(_)|Key::Walker)){
            let body=&mut b.world.bodies[s.body.body];
            if body.is_dynamic() {
                if !body.translation().is_finite() || !body.rotation().is_finite() ||
                    !body.linvel().is_finite() || !body.angvel().is_finite() {
                    return Err(Error::BackendAt("nonfinite solved person contact"));
                }
                if self.flight && s.source.key==Key::Walker {
                    // This is the one integrated player body. Its motion and
                    // contact impulses must survive through flight readback.
                    continue;
                }
                let angular=Vector::from_array(s.source.angular_velocity);
                let lever=body.center_of_mass()-body.position().translation;
                body.set_linvel(Vector::from_array(s.source.velocity)+angular.cross(lever),false);
                body.set_angvel(angular,false);
            }
            let pose=s.source.pose();b.world.bodies[s.body.body].set_position(pose,false);
            let collider=&mut b.world.colliders[s.body.collider];let local=*collider.position_wrt_parent().ok_or(Error::Backend)?;
            collider.set_position(pose*local);let aabb=collider.compute_aabb();b.world.broad_phase.set_aabb(&b.world.integration_parameters,s.body.collider,aabb);
        }Ok(())
    }
    pub fn contacts(&self) -> impl Iterator<Item = &Contact> {
        self.contacts[..self.len].iter().flatten()
    }
    pub(super) fn rail_readbacks<'a>(&'a self,b:&'a Backend)->impl Iterator<Item=(RailKey,[[f64;4];4])>+'a{
        self.slots[..self.used_end].iter().flatten().filter_map(|s|{let Key::Funicular(key)=s.source.key else{return None;};let p=b.world.bodies[s.body.body].position();Some((key,glam::DMat4::from_rotation_translation(glam::DQuat::from_array(p.rotation.to_array()),glam::DVec3::from_array(p.translation.to_array())).to_cols_array_2d()))})
    }
    pub(super) fn tram_readbacks<'a>(&'a self,b:&'a Backend)->impl Iterator<Item=(TramKey,[[f64;4];4])>+'a{
        self.slots[..self.used_end].iter().flatten().filter_map(|s|{let Key::Tram(key)=s.source.key else{return None;};let p=b.world.bodies[s.body.body].position();Some((key,glam::DMat4::from_rotation_translation(glam::DQuat::from_array(p.rotation.to_array()),glam::DVec3::from_array(p.translation.to_array())).to_cols_array_2d()))})
    }
    pub fn acknowledge(&mut self) {
        self.pending = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_primary_pool_keeps_cars_and_dustmen_in_one_unchanged_actor_envelope() {
        std::thread::Builder::new().name("refuse-primary-union-1MiB".into()).stack_size(1024 * 1024).spawn(|| {
            use sop_core::{city_identity::CityIds, network::{GraphBudget, GraphLimits}};
            let budget = GraphBudget::new(GraphLimits::default());
            let primary = CityIds::new_with_crowd_pool(&budget, 1024, 2416).unwrap();
            let civilians = primary.crowd_pool().unwrap();
            let mut leases: Vec<_> = (0..1024).map(|_| primary.allocate().unwrap()).collect();
            let civilian_leases: Vec<_> = (0..49).map(|_| civilians.allocate().unwrap()).collect();
            let profile = sop_core::vehicle::profile(sop_core::vehicle::FourWheelClass::Garbage, None).unwrap();
            let cart = sop_core::driving::Car::from_profile(profile, 0., 0., 0.).unwrap();
            let row = |key| Snapshot { key, primitive: Primitive::Capsule { radius: 0.3, half_segment: 0.5, offset: 0.8 },
                matrix: glam::DMat4::IDENTITY.to_cols_array_2d(), velocity: [0.; 3], angular_velocity: [0.; 3], mass: 0. };
            let mut input = Inputs::default();
            input.bind_city_namespace(&primary).unwrap();
            //341 actual cart places +682 crew places +one other primary person.
            // The input capacity test constructs no policy/body/movement owner.
            for (i, lease) in leases.iter().enumerate() {
                let mut s = row(if i < 341 { Key::Car(Some(lease.id())) } else { Key::ExternalPerson(lease.id()) });
                if i < 341 { s.primitive = Primitive::car_chassis(&cart); s.mass = cart.mass(); }
                input.push_primary(s, &primary).unwrap();
            }
            for lease in &civilian_leases[..48] { input.push(row(Key::Person(lease.id()))).unwrap(); }
            assert_eq!(input.primary, 1024);
            assert_eq!(input.people, 683 + 48);
            assert_eq!(input.len(), 1072);
            assert!(input.len() < CAPACITY);
            assert_eq!(input.push(row(Key::Person(civilian_leases[48].id()))), Err(Error::Limit));
            assert_eq!(input.push(row(Key::ExternalPerson(leases[0].id()))), Err(Error::ForeignSource));
            let stale = leases.pop().unwrap().id();
            input.clear();
            assert!(input.namespace.is_none());
            input.bind_city_namespace(&primary).unwrap();
            assert_eq!(input.push(row(Key::ExternalPerson(stale))), Err(Error::ForeignSource));
            let replacement = primary.allocate().unwrap();
            assert_eq!(replacement.id().slot(), stale.slot());
            assert_ne!(replacement.id().generation(), stale.generation());
            assert_eq!(input.push(row(Key::ExternalPerson(stale))), Err(Error::ForeignSource));
            let foreign = CityIds::new(&budget, 1024).unwrap();
            let foreign_lease = foreign.allocate().unwrap();
            assert_eq!(foreign_lease.id(), leases[0].id(), "same encoded full ID still belongs to another scene");
            let before = input.len();
            assert_eq!(input.push_primary(row(Key::ExternalPerson(foreign_lease.id())), &foreign), Err(Error::ForeignSource));
            assert_eq!(input.len(), before);
            input.push_primary(row(Key::ExternalPerson(replacement.id())), &primary).unwrap();
            drop(leases);
            drop(replacement);
            assert_eq!(primary.active(), 0);
            assert_eq!(primary.available(), 1024);
            input.clear();
            assert!(input.namespace.is_none());
            // Match the R2 record invoice. The fixed driver settings live
            // beside the original handle and counters, never in the actor bank.
            assert!(std::mem::size_of::<Inputs>() <= 64 + std::mem::size_of::<sop_core::vehicle::DriverTune>());
            eprintln!("Refuse actual mixed primary union: Inputs={} heap={} unchangedActors={} proxies={} records={}",
                std::mem::size_of::<Inputs>(), Inputs::heap_capacity_bytes(), CAPACITY, PROXY_CAPACITY,
                super::super::Scene::r2_record_capacity_bytes(super::super::Limits::default()));
        }).unwrap().join().unwrap();
    }

    #[test]
    fn falling_walker_follows_one_dynamic_capsule_over_a_full_turn_and_descent(){
        let mut b=Backend::new();
        let mut proxies=Proxies::default();
        let mut id=None;
        let mut current=glam::dvec3(11.,120.,-13.);
        let mut yaw=0.8;
        let dt=super::super::DT;
        for i in 0..240 {
            let angular=match i {
                35=>std::f64::consts::PI/dt,
                170=> -1.6/dt,
                0..192=>2.,
                _=> -1.25,
            };
            let v=glam::dvec3(7.*f64::cos(yaw),-17.,-7.*f64::sin(yaw));
            let walker=Snapshot{key:Key::Walker,primitive:Primitive::Capsule{radius:0.3,half_segment:0.5,offset:0.8},
                matrix:glam::DMat4::from_rotation_translation(glam::DQuat::from_rotation_y(yaw),current).to_cols_array_2d(),
                velocity:v.to_array(),angular_velocity:[0.,angular,0.],mass:0.};
            if i==120 {
                let mut stale=walker;
                stale.matrix[3][0]+=0.01;
                let mut wrong=Inputs::default();
                wrong.push_flight(stale).unwrap();
                assert!(matches!(proxies.prepare(&mut b,&wrong),Err(Error::ForeignSource)));
            }
            let mut input=Inputs::default();
            input.push_flight(walker).unwrap();
            proxies.prepare(&mut b,&input).unwrap();
            proxies.before(&mut b,&input).unwrap();
            let handle=proxies.slots[0].unwrap().body.body;
            assert_eq!(handle,*id.get_or_insert(handle));
            b.step();
            proxies.restore_frozen_sources(&mut b).unwrap();
            let rb=&b.world.bodies[handle];
            assert!(rb.is_dynamic());
            current+=v*dt;
            yaw+=angular*dt;
            assert!((glam::DVec3::from_array(rb.translation().to_array())-current).length_squared()<1e-14);
            let d=glam::DQuat::from_array(rb.rotation().to_array()).dot(glam::DQuat::from_rotation_y(yaw)).abs();
            assert!(d>1.-1e-10,"tick {i} yaw dot {d}");
        }
    }

    #[test]
    fn proxy_extent_retains_handles_reuses_holes_and_drains(){
        let mut b=Backend::new();
        let mut proxies=Proxies::default();
        let mut input=Inputs::default();
        let walker=Snapshot{key:Key::Walker,primitive:Primitive::Capsule{radius:0.3,half_segment:0.5,offset:0.8},
            matrix:glam::DMat4::IDENTITY.to_cols_array_2d(),velocity:[0.;3],angular_velocity:[0.;3],mass:0.};
        let budget=sop_core::network::GraphBudget::new(sop_core::network::GraphLimits::default());
        let ids=sop_core::city_identity::CityIds::new(&budget,1).unwrap();
        let lease=ids.allocate().unwrap();
        let car=Snapshot{key:Key::Car(Some(lease.id())),primitive:Primitive::Box{half:[1.;3],offset:[0.;3]},mass:1000.,..walker};
        input.push(car).unwrap();input.push(walker).unwrap();
        proxies.prepare(&mut b,&input).unwrap();
        let survivor=proxies.slots[1].unwrap().body.collider;
        assert_eq!(proxies.retire_car(&mut b,Some(lease.id())),1);
        assert_eq!(proxies.snapshots().count(),1);
        assert_eq!(proxies.used_end,2);
        proxies.prepare(&mut b,&input).unwrap();
        assert_eq!(proxies.slots[1].unwrap().body.collider,survivor);
        assert_eq!(proxies.budget_slots().map(|(s,_)|s.key).collect::<Vec<_>>(),[car.key,walker.key]);
        proxies.prepare(&mut b,&Inputs::default()).unwrap();
        assert_eq!(proxies.used_end,0);
        assert!(proxies.slots.iter().all(Option::is_none));
    }

    #[test]
    fn first_service_tram_has_three_distinct_parts_in_its_map_epoch() {
        use sop_core::trams::TramId;
        assert!(TramKey::for_prepared_actor(0, TramId(0), 0).is_none());
        assert!(TramKey::for_prepared_actor(1, TramId(0), 3).is_none());
        let mut input = Inputs::default();
        for (epoch, id) in [(1, TramId(0)), (1, TramId(1 << 32)), (2, TramId(0))] {
            let group = std::array::from_fn(|part| {
                let key = TramKey::for_prepared_actor(epoch, id, part).unwrap();
                assert_eq!((key.epoch(), key.id(), key.part()), (epoch, id, part));
                Snapshot {
                    key: Key::Tram(key),
                    primitive: Primitive::Box { half: [4., 1., 1.], offset: [0.; 3] },
                    matrix: glam::DMat4::IDENTITY.to_cols_array_2d(),
                    velocity: [0.; 3],
                    angular_velocity: [0.; 3],
                    mass: 0.,
                }
            });
            input.push_tram_group(group).unwrap();
            assert_eq!(input.push_tram_group(group), Err(Error::ForeignSource));
        }
        assert_eq!(input.len(), 9);
    }

    #[test]
    fn authentic_tram_three_part_frozen_solve_keeps_velocity_full_id_and_atomic_groups(){
        std::thread::Builder::new().name("actual-tram-solve-1MiB".into()).stack_size(1024*1024).spawn(authentic_tram_three_part_body).unwrap().join().unwrap();
    }
    fn authentic_tram_three_part_body(){
        let Some(bank)=std::env::var_os("SOP_NATIVE_TRAM_BANK")else{eprintln!("qualified carrier supplies authentic SOP_NATIVE_TRAM_BANK");return;};
        let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
        let models=sop_world::models::tram_service::PreparedTrams::decode(&std::fs::read(bank).unwrap(),&std::fs::read(public.join("trams.glb")).unwrap(),&std::fs::read(public.join("car-drivers.glb")).unwrap()).unwrap();
        let model=&models.metadata.kinds[0];assert_eq!(model.name,"15T");
        let bottom=model.sections.iter().map(|s|s.layout["bottom"].as_f64().unwrap()).fold(f64::INFINITY,f64::min);
        let roof=model.sections.iter().map(|s|s.layout["roof"].as_f64().unwrap()).fold(f64::NEG_INFINITY,f64::max);
        let full_id=sop_core::trams::TramId((1u64<<63)+17);
        let group=std::array::from_fn(|part|Snapshot{key:Key::Tram(TramKey::for_prepared_actor(7,full_id,part).unwrap()),primitive:Primitive::Box{half:[sop_core::trams::SECTION/2.,(roof-bottom)/2.,1.25],offset:[0.,(roof+bottom)/2.,0.]},matrix:glam::DMat4::from_translation(glam::dvec3((part as f64-1.)*sop_core::trams::STEP,0.,0.)).to_cols_array_2d(),velocity:[10.,0.,0.],angular_velocity:[0.;3],mass:0.});
        let mut malformed=group;malformed[2].key=group[1].key;
        let mut input=Inputs::default();assert_eq!(input.push_tram_group(malformed),Err(Error::ForeignSource));assert_eq!(input.len(),0);
        input.push_tram_group(group).unwrap();assert_eq!(input.push_tram_group(group),Err(Error::ForeignSource));assert_eq!(input.len(),3);
        let run=|speed:f64, gap:f64|{
            let mut input=Inputs::default();input.push_tram_group(group.map(|mut row|{row.velocity=[speed,0.,0.];row})).unwrap();
            let mut b=Backend::new();b.world.gravity=Vector::ZERO;let mut proxies=Proxies::default();proxies.prepare(&mut b,&input).unwrap();
            let car=sop_core::driving::Car::new(0.,0.,0.);let d=car.dimensions();let x=sop_core::trams::STEP+sop_core::trams::SECTION/2.+d.length/2.+gap;
            let(body,collider)=b.world.insert(RigidBodyBuilder::dynamic().translation(Vector::new(x,1.4,0.)),ColliderBuilder::cuboid(d.length/2.,d.height/2.,d.width/2.).mass(car.mass()));
            proxies.before(&mut b,&input).unwrap();let v=b.world.bodies[body].linvel();let w=b.world.bodies[body].angvel();b.step();proxies.restore_frozen_sources(&mut b).unwrap();proxies.after(&b,collider,v,w).unwrap();
            for slot in proxies.slots.iter().flatten(){assert_eq!(b.world.bodies[slot.body.body].position(),&slot.source.pose());assert_eq!(b.world.bodies[slot.body.body].linvel().x,speed);assert_eq!(b.world.colliders[slot.body.collider].position(),&(slot.source.pose()* *b.world.colliders[slot.body.collider].position_wrt_parent().unwrap()));}
            let hit=proxies.contacts().copied().max_by(|a,b|a.closing_speed.total_cmp(&b.closing_speed));
            if let Some(hit)=hit{assert!(matches!(hit.key,Key::Tram(key)if key.id()==full_id&&key.epoch()==7&&key.part()==2));}assert!(b.finite());
            let touch=proxies.tram_overlap(&b,collider,7,full_id);
            assert!(proxies.tram_overlap(&b,collider,8,full_id).is_none());
            assert!(proxies.tram_overlap(&b,collider,7,sop_core::trams::TramId(17)).is_none());
            (b.world.bodies[body].linvel().x,hit,touch)
        };
        let(moving,hit,_)=run(10.,-0.1);let hit=hit.expect("actual moving tram must emit its solved normal receipt");
        let(stationary,_,touch)=run(0.,-0.1);
        let touch=touch.expect("stationary solver overlap");
        assert!(!touch.impulse && touch.hit==0. && touch.normal[0]>0.99);
        assert!(run(-1.,-0.1).2.is_some());
        assert!(run(0.,0.001).2.is_none());
        assert!(run(0.,0.5).2.is_none());
        assert!(hit.closing_speed>9.&&glam::DVec3::from_array(hit.impulse).length()>0.);assert!(moving>stationary+1.);
    }
    #[test]
    fn authentic_funicular_rest_to_motion_reactivates_same_kinematic_body(){
        let Some(bank)=std::env::var_os("SOP_NATIVE_FUNI_BANK")else{eprintln!("actual funicular bank not supplied; qualified carrier supplies SOP_NATIVE_FUNI_BANK");return;};
        let data=std::env::var_os("SOP_NATIVE_DATA").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let sha=sop_world::asset_hash::sha256(&std::fs::read(data.join("index.json")).unwrap());
        let p=sop_world::models::funicular::Prepared::decode(&std::fs::read(bank).unwrap(),sha).unwrap();
        struct Flat;impl sop_core::play::Ground for Flat{fn height(&self,_:f64,_:f64)->f64{21.25729733129762}fn solid(&self,_:f64,_:f64)->bool{false}}
        let mut source=sop_core::funicular::State::default();let clock=127090.26666572311;
        source.update(&p.metadata.lines,&p.cars,clock,&Flat);let a=source.poses[0];
        source.update(&p.metadata.lines,&p.cars,clock+super::super::DT,&Flat);let target=source.poses[0];
        let(from,half,offset)=p.rigid_part(0,0,&a).unwrap();let(to,_,_)=p.rigid_part(0,0,&target).unwrap();
        let mut input=Inputs::default();input.push(Snapshot{key:Key::Funicular(RailKey::for_prepared_car(2,0,0).unwrap()),primitive:Primitive::Box{half,offset},matrix:from.to_cols_array_2d(),velocity:[0.;3],angular_velocity:[0.;3],mass:0.}).unwrap();
        let mut b=Backend::new();b.world.gravity=Vector::ZERO;let mut proxies=Proxies::default();proxies.prepare(&mut b,&input).unwrap();
        let handle=proxies.slots.iter().flatten().next().unwrap().body.body;
        for _ in 0..6000{proxies.before(&mut b,&input).unwrap();b.step();proxies.acknowledge();}
        assert!(b.world.bodies[handle].is_sleeping(),"real stationary support can sleep");
        let(_,qa,ta)=from.to_scale_rotation_translation();let(_,qb,tb)=to.to_scale_rotation_translation();let q=qb*qa.conjugate();let q=if q.w<0.{-q}else{q};
        let row=input.values.iter_mut().flatten().next().unwrap();row.velocity=((tb-ta)/super::super::DT).to_array();row.angular_velocity=(q.to_scaled_axis()/super::super::DT).to_array();
        proxies.prepare(&mut b,&input).unwrap();proxies.before(&mut b,&input).unwrap();b.step();
        assert_eq!(proxies.slots.iter().flatten().next().unwrap().body.body,handle,"Source target must reuse the real body");
        let actual=b.world.bodies[handle].translation();let error=(glam::DVec3::from_array(actual.to_array())-tb).length();
        assert!(error<1e-6,"authentic Source target cannot lag after a stationary wait: {error}");
        assert!(!b.world.bodies[handle].is_sleeping());assert_eq!(source.poses[0].point,target.point);assert!(b.finite());
    }
    #[test]
    fn authentic_four_funicular_parts_keep_one_solver_and_retire_epoch_keys(){
        let Some(bank)=std::env::var_os("SOP_NATIVE_FUNI_BANK")else{eprintln!("actual funicular bank not supplied; qualified carrier supplies SOP_NATIVE_FUNI_BANK");return;};
        let data=std::env::var_os("SOP_NATIVE_DATA").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public/data/praha_now"));
        let sha=sop_world::asset_hash::sha256(&std::fs::read(data.join("index.json")).unwrap());
        let p=sop_world::models::funicular::Prepared::decode(&std::fs::read(bank).unwrap(),sha).unwrap();
        let mut input=Inputs::default();
        for id in 0..3{let at=p.cars[id].path.at(0.);let pose=sop_core::funicular::Pose{point:at.point,heading:at.heading,height:21.25729733129762,slope:0.1150956465339884,visible:true,..Default::default()};
            for part in 0..=usize::from(p.metadata.cars[id].frame.is_some()){
                let(matrix,half,offset)=p.rigid_part(id,part,&pose).unwrap();
                input.push(Snapshot{key:Key::Funicular(RailKey::for_prepared_car(1,id,part).unwrap()),primitive:Primitive::Box{half,offset},matrix:matrix.to_cols_array_2d(),velocity:[0.;3],angular_velocity:[0.;3],mass:0.}).unwrap();
            }
        }
        assert_eq!(input.len(),4);assert_eq!(std::mem::size_of::<Key>(),20);assert_eq!(std::mem::size_of::<Option<Contact>>(),200);
        let mut b=Backend::new();b.world.gravity=Vector::ZERO;let mut proxies=Proxies::default();proxies.prepare(&mut b,&input).unwrap();
        let first=input.iter().next().unwrap();let m=glam::DMat4::from_cols_array_2d(&first.matrix);let(_,q,_)=m.to_scale_rotation_translation();
        let position=m.transform_point3(glam::dvec3(0.,1.4,3.));let velocity=q*glam::dvec3(0.,0.,-6.);
        let car=sop_core::driving::Car::new(0.,0.,0.);let d=car.dimensions();
        let (body,collider)=b.world.insert(RigidBodyBuilder::dynamic().pose(Pose::from_parts(Vector::from_array(position.to_array()),Rotation::from_array(q.to_array()))).linvel(Vector::from_array(velocity.to_array())),ColliderBuilder::cuboid(d.length/2.,d.height/2.,d.width/2.).mass(car.mass()));
        let mut hit=None;for _ in 0..40{proxies.before(&mut b,&input).unwrap();let v=b.world.bodies[body].linvel();let w=b.world.bodies[body].angvel();b.step();proxies.after(&b,collider,v,w).unwrap();hit=proxies.contacts().copied().find(|c|matches!(c.key,Key::Funicular(k)if k.car()==0));if hit.is_some(){break;}proxies.acknowledge();}
        let hit=hit.expect("actual funicular body has a real solver receipt");assert!(hit.closing_speed>4.&&glam::DVec3::from_array(hit.impulse).length()>0.);assert_eq!(hit.source,None);assert!(matches!(hit.key,Key::Funicular(k)if k.epoch()==1&&k.car()==0&&k.part()==0));
        assert!(proxies.before(&mut b,&input).is_err(),"receipt must be acknowledged once");proxies.acknowledge();
        for s in input.values.iter_mut().flatten(){let Key::Funicular(k)=s.key else{unreachable!()};s.key=Key::Funicular(RailKey::for_prepared_car(2,k.car(),k.part()).unwrap());}
        proxies.prepare(&mut b,&input).unwrap();assert_eq!(b.world.bodies.len(),5);assert!(proxies.snapshots().all(|s|matches!(s.key,Key::Funicular(k)if k.epoch()==2)));assert!(b.finite());
    }
    #[test]
    fn legacy_consumer_refuses_missing_swept_support_and_uninstalled_rider_before_step() {
        struct Ground(bool);
        impl sop_core::play::Ground for Ground {
            fn height(&self, _: f64, _: f64) -> f64 {
                0.
            }
            fn solid(&self, _: f64, _: f64) -> bool {
                false
            }
            fn ready(&self, x: f64, y: f64) -> bool {
                self.0 || x.abs() <= 8. && y.abs() <= 8.
            }
        }
        let c = sop_core::driving::Car::new(0., 0., 0.);
        assert_eq!(legacy_car_consumer(&c, false, &Ground(true)).unwrap(), None);
        assert_eq!(
            legacy_car_consumer(&c, false, &Ground(false)).unwrap(),
            Some("actual_legacy_consumer_swept_support")
        );
        let mut cycle =
            sop_core::driving::Car::from_two_wheel(sop_core::two_wheel::Kind::Bike, 0., 0., 0.)
                .unwrap();
        cycle.rider = Some(sop_core::crowd::Look::SOURCE_SELF);
        assert_eq!(
            legacy_car_consumer(&cycle, false, &Ground(true)).unwrap(),
            Some("actual_cycle_rider_effects_unavailable")
        );
    }
    #[test]
    fn new_and_moved_authenticated_proxy_is_query_visible_without_a_world_step() {
        use rapier3d_f64::{geometry::Ray, pipeline::QueryFilter};
        let mut b = Backend::new();
        let mut proxies = Proxies::default();
        let snapshot = |x| Snapshot {
            key: Key::Walker,
            primitive: Primitive::Box {
                half: [0.5; 3],
                offset: [0., 0.5, 0.],
            },
            matrix: glam::DMat4::from_translation(glam::DVec3::new(x, 0., 0.)).to_cols_array_2d(),
            velocity: [0.; 3],
            angular_velocity: [0.; 3],
            mass: 0.,
        };
        let ray = |b: &Backend, x| {
            b.world
                .broad_phase
                .as_query_pipeline(
                    b.world.narrow_phase.query_dispatcher(),
                    &b.world.bodies,
                    &b.world.colliders,
                    QueryFilter::default(),
                )
                .cast_ray(&Ray::new(Vector::new(x, 2., 0.), Vector::NEG_Y), 3., true)
        };
        for x in [5., 7.] {
            let mut input = Inputs::default();
            input.push(snapshot(x)).unwrap();
            proxies.prepare(&mut b, &input).unwrap();
            proxies.before(&mut b, &input).unwrap();
            let hit = ray(&b, x).unwrap();
            assert!((hit.1 - 1.).abs() < 1e-10);
            assert_eq!(
                b.world.bodies[proxies.slots[0].unwrap().body.body]
                    .position()
                    .translation,
                Vector::new(x, 0., 0.)
            );
            if x == 7. {
                assert!(ray(&b, 5.).is_none());
            }
        }
        // No Backend::step or CollisionPipeline ran to make either query work.
    }
    #[test]
    fn overlapping_person_cannot_jack_a_parked_car_or_support_wheels() {
        parked_contact(false);
    }
    #[test]
    fn walking_into_a_parked_car_cannot_push_it() {
        parked_contact(true);
    }
    fn parked_contact(walking: bool) {
        let mut b=Backend::new();
        b.world.gravity=Vector::ZERO;
        let (body,collider)=b.world.insert(RigidBodyBuilder::dynamic(),
            ColliderBuilder::cuboid(1.,0.5,0.5).mass(1100.).user_data(super::super::bridge_opening::SOURCE_ORIGIN));
        let mut input=Inputs::default();
        let pose=glam::DMat4::from_translation(glam::DVec3::new(0.65,-0.75,0.35));
        let mut walker=Snapshot{key:Key::Walker,primitive:Primitive::Capsule{radius:0.3,half_segment:0.5,offset:0.8},
            matrix:pose.to_cols_array_2d(),velocity:[0.;3],angular_velocity:[0.;3],mass:0.};
        if walking {
            walker.velocity = [0., 0., -3.];
            input.push_walking(walker).unwrap();
        } else {
            input.push(walker).unwrap();
        }
        let mut proxies=Proxies::default();
        proxies.prepare(&mut b,&input).unwrap();
        let person=proxies.slots[0].unwrap().body;
        assert!(!super::super::raycast_vehicle::support_collider(person.collider,&b.world.colliders[person.collider]));
        for _ in 0..120 {
            proxies.before(&mut b,&input).unwrap();
            b.step();
            proxies.restore_frozen_sources(&mut b).unwrap();
            proxies.after(&b,collider,Vector::ZERO,Vector::ZERO).unwrap();
            assert!(b.world.narrow_phase.contact_pair(collider,person.collider).is_some());
            assert!(b.world.bodies[body].translation().length()<1e-8);
            assert!(b.world.bodies[body].angvel().length()<1e-8);
            proxies.acknowledge();
        }
    }
    #[test]
    fn glancing_proxy_contact_relays_only_genuine_accumulated_normal_once() {
        let mut b = Backend::new();
        b.world.gravity = Vector::ZERO;
        let (body, collider) = b.world.insert(
            RigidBodyBuilder::dynamic().linvel(Vector::new(4., 0., 1.)),
            ColliderBuilder::cuboid(1., 0.5, 0.5).mass(1100.).user_data(super::super::bridge_opening::SOURCE_ORIGIN),
        );
        let mut input = Inputs::default();
        input
            .push_walking(Snapshot {
                key: Key::Walker,
                primitive: Primitive::Box {
                    half: [1., 0.5, 1.],
                    offset: [0.; 3],
                },
                matrix: glam::DMat4::from_translation(glam::DVec3::new(2.2, 0., 0.))
                    .to_cols_array_2d(),
                velocity: [0.; 3],
                angular_velocity: [0.; 3],
                mass: 0.,
            })
            .unwrap();
        let mut proxies = Proxies::default();
        proxies.prepare(&mut b, &input).unwrap();
        let mut hit = None;
        for _ in 0..30 {
            proxies.before(&mut b, &input).unwrap();
            let v = b.world.bodies[body].linvel();
            let w = b.world.bodies[body].angvel();
            b.step();
            proxies.restore_frozen_sources(&mut b).unwrap();
            proxies.after(&b, collider, v, w).unwrap();
            if let Some(c) = proxies.contacts().next() {
                hit = Some(*c);
            }
            if hit.is_some() {
                assert!(proxies.before(&mut b, &input).is_err());
                break;
            }
            proxies.acknowledge();
        }
        let hit = hit.unwrap();
        assert_eq!(hit.key, Key::Walker);
        assert!(hit.impulse[0] > 0. && hit.closing_speed > 1.);
        assert!(hit.impulse[0] < 500., "finite person impulse {:?}",hit.impulse);
        assert_eq!(hit.other_velocity,[0.;3]);
        assert!(
            hit.impulse[2].abs() < 1e-10,
            "no fabricated tangent {:?}",
            hit.impulse
        );
        assert!(
            (b.world.bodies[body].linvel().z - 1.).abs() < 1e-10,
            "frictionless side velocity changed"
        );
        proxies.acknowledge();
        let mut changed = input;
        changed.values[0].as_mut().unwrap().matrix[3][0] += 0.01;
        let before = *b.world.bodies[body].position();
        assert!(proxies.before(&mut b, &changed).is_err());
        assert_eq!(*b.world.bodies[body].position(), before);
    }
}
