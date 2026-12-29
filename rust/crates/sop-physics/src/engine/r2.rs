//! R2 integration inside the SAME Scene/world. run_r2_pair owns its sole fixed step;
//! the existing later host contact hook acknowledges/publishes without stepping.
mod shore;
use super::{
    actors::{Inputs, Proxies},
    hatch::Hatch,
    *,
};
use rapier3d_f64::math::Vector;
type Dynamic = (
    Option<sop_core::city_identity::CityActorId>,
    Body,
    super::prop_impacts::Motion,
    f64,
    backend::FixingBounds,
);
/// The active Source driver state is frozen with the fixed-step controls.
pub(super) fn impact_scale(car: &sop_core::driving::Car) -> f64 {
    car.impact_damage_scale()
}

/// car.ts physicalUpdate emits one landing before the move/wall hit.
/// Damage uses raw closing speed. Dents, crash audio, jolt and the value
/// returned to the driving controller all use the same scaled blow.
pub(super) fn apply_landing(
    car: &mut Car,
    landing: Option<motion::Impact>,
) -> Result<Option<motion::Impact>, Error> {
    let Some(mut hit) = landing else { return Ok(None) };
    car.damage += hit.speed * 2. * impact_scale(car);
    hit.speed *= 2.2;
    car.knock_dent(hit.x, hit.y, hit.speed, None).map_err(|_| Error::Invalid)?;
    Ok(Some(hit))
}

#[path="fire_effects.rs"]
mod fire_effects;
#[path="player_air_effects.rs"]mod player_air_effects;
pub use player_air_effects::CarContact as PlayerAirCarContact;
#[path="police_mass_effect.rs"]mod police_mass_effect;
use sop_core::{
    driving::{Car, Controls, motion},
    play::native_car,
};
#[allow(
    dead_code,
    reason = "Same exact native rider owner layouts; no native host is linked by the standalone physics carrier"
)]
#[path = "../native_rider_capacity.rs"]
#[allow(
    clippy::duplicate_mod,
    reason = "Exact pure native record layout without linking the Main host into the standalone physics carrier"
)]
mod rider_capacity;
#[allow(clippy::duplicate_mod,reason="Exact actual officer skin-cache layout, without linking the Main host")]
#[allow(dead_code,reason="Budget-only copy; the real police owner calls the skin-cache adapter")]
#[path="../native_police_r2_bounds.rs"]
mod officer_bounds;
#[allow(clippy::duplicate_mod,reason="Exact source-owned external person retirement witness layout")]
#[allow(dead_code,reason="Budget-only copy; the real external-person owners consume these witnesses")]
#[path="../native_crowd/rigid_contacts.rs"]
mod person_witness;
/// The existing fixed bank covers all actor primitives and one Scene-wide
/// bicycle hull. The full bank stays charged even with fewer live peers.
const PRIMITIVE_SHAPES:usize=(actors::PROXY_CAPACITY+2)*128;
pub(super) const SHAPE_CAPACITY_BYTES:usize=PRIMITIVE_SHAPES+super::fences::HISTORY_BYTES;
pub(super) const BICYCLE_HULL_BYTES: usize = 64 * 1024;
const _: () = {
    use rapier3d_f64::parry::shape::{Capsule, Cuboid, Cylinder, RoundCuboid};
    let header = 2 * std::mem::size_of::<usize>();
    assert!(std::mem::size_of::<Capsule>() + header <= 96);
    assert!(std::mem::size_of::<Cuboid>() + header <= 96);
    assert!(std::mem::size_of::<Cylinder>() + header <= 96);
    assert!(std::mem::size_of::<RoundCuboid>() + header <= 96);
    assert!((actors::PROXY_CAPACITY + 2) * 96 + BICYCLE_HULL_BYTES <= PRIMITIVE_SHAPES);
};
/// Logical static-source envelope inside the already prepaid collider arena.
/// R33's five required tiles need 44 cooked layers,16 real stairs and5 bench banks.
/// R1 retains64; R2's body+static union still rounds to the same4096 slots.
pub(super) const STATIC_COLLIDERS: usize = 128;
// Cache49 already invoices 4096 Rapier collider slots. Keep every possible
// proxy, prop, hatch and both auxiliary bodies before lending the remainder
// to concurrent static banks. Tree storage is separately bounded at 128.
pub(super) const CACHE_STATIC_COLLIDERS: usize =
    4096 - (NATIVE_R2_PROP_CAPACITY + 1 + actors::PROXY_CAPACITY + 2);
const _: () = assert!(CACHE_STATIC_COLLIDERS == 457);
pub(super) fn records_capacity_bytes(limits: Limits) -> usize {
    use rapier3d_f64::{
        control::Wheel,
        dynamics::RigidBody,
        geometry::{Collider, ColliderHandle},
    };
    use std::mem::size_of;
    let bodies = limits.props + 1 + actors::PROXY_CAPACITY + 2;
    let colliders = limits.colliders + bodies;
    size_of::<R2>() + backend::substeps::reservation() + foot_bin::Sweep::heap_bytes() + loose_effects::Effects::heap_bytes()
        + size_of::<super::player_air::Hull>() + 2*size_of::<usize>()
        + Proxies::heap_capacity_bytes()
        + super::sparse_contacts::Budget::heap_capacity_bytes()
        + super::person_queries::Queries::capacity_bytes(limits.props)
        + super::ridden::CAPACITY*size_of::<Option<super::ridden::Rider>>()
        + 2*super::driver::CAPACITY*(size_of::<Option<super::driver::Planned>>()+size_of::<Option<sop_core::city_identity::CityActorId>>())
        + super::npc_prop_impacts::Effects::heap_capacity_bytes()
        + size_of::<Inputs>()
        + Inputs::heap_capacity_bytes()
        + 2*(size_of::<super::ridden::Inputs<'static>>()+super::ridden::CAPACITY*size_of::<Option<super::ridden::Input<'static>>>()) // prepared + mutable lease tables
        + 2*size_of::<Option<super::driver::AdmissionSupport>>() // retained Main prefix + transactional full-ID admission request
        + super::driver::CAPACITY*size_of::<Option<sop_core::city_identity::CityActorId>>() // exact old-roster snapshot during candidate selection
        + 2*size_of::<super::driver::Plan>() // exact retained/candidate local48 full-ID/AI plans
        + super::driver::CONTACT_MEMBERSHIP_SCRATCH_BYTES // complete contact index + construction overlap
        + size_of::<[Option<[f64;2]>;super::driver::CAPACITY]>() // actual read-only peer centres
        + actors::contact_capacity::police_phase_bytes() // actual Source AI next-controls/readback table
        + 2*actors::CAPACITY*32 // retained and transactional native fall queue
        + actors::CAPACITY*64 // additional cold swept trunk bounds
        + (actors::CAPACITY+2)*(128+size_of::<backend::FixingBounds>()) // motion, fence blows and fixing bounds
        + 512
        + super::trunks::Trunks::scratch_bytes()
        + super::trunks::Trunks::records_bytes().saturating_sub(128*1024) // old host category, actual larger Native bank remainder
        + 2*std::mem::size_of::<[Option<super::trunks::TreeKnock>;super::trunks::STORAGE_CAPACITY]>() // live/drained tree timber receipts
        + bodies.next_power_of_two() * (size_of::<RigidBody>() + 32)
        + colliders.next_power_of_two() * (size_of::<Collider>() + 32)
        + bodies * 4 * size_of::<ColliderHandle>()
        + (8 + 4*actors::CAPACITY) * size_of::<Wheel>()
        + (16+8*actors::CAPACITY) * size_of::<Vector>()
        + 2 * actors::contact_capacity::HOST_CAR_PAIRS * actors::contact_capacity::HOST_CONTACT_RECORD_BYTES
        + 2 * std::mem::size_of::<super::prop_impacts::Batch>()
        + super::prop_impacts::records_bytes(limits.props)
        + super::npc_prop_impacts::drained_capacity_bytes(limits.props)
        + NATIVE_R2_PROP_CAPACITY * std::mem::size_of::<super::prop_impacts::Motion>()
        + std::mem::size_of::<Option<u64>>() // fixed original prop audio sequence guard
        + (super::ridden::CAPACITY+3)*(std::mem::size_of::<rapier3d_f64::prelude::MassProperties>()+2*std::mem::size_of::<usize>()) // actual custom collider mass boxes + one sequential sealed-transition overlap
        + rider_capacity::retained_capacity_bytes()
        + (actors::contact_capacity::OFFICERS+actors::contact_capacity::MEDICAL_PEOPLE+actors::contact_capacity::FIRE_PEOPLE) * size_of::<officer_bounds::Cache>()
        + actors::contact_capacity::SERVICE_PHASE_BYTES
        + 2 * size_of::<person_witness::Frame>()
        // Full-ID retirement and pose revisions, retained plus transaction.
        + 2 * size_of::<person_witness::RevisionFrame<{actors::contact_capacity::CROWD_QUERIES}>>()
}
pub(super) struct R2 {
    visit:Option<shore::Visit>,
    hatch: Option<Hatch>,
    owned: Option<OwnedVehicle>,
    riders:super::ridden::Riders,
    proxies: Proxies,
    contact_budget:super::sparse_contacts::Budget,
    pub(super) pending: bool,
    last: Option<Readback>,
    last_step: Option<u64>,
    prop_effects: super::prop_impacts::Effects,
    pub(super) loose:loose_effects::Effects,
    pub(super) sweep:foot_bin::Sweep,
    npc_prop_effects: super::npc_prop_impacts::Effects,
}
struct OwnedVehicle {
    id: sop_core::city_identity::CityActorId,
    hatch: super::owned::Controller,
    birth:Option<super::ridden::Birth>,
    last: Option<Readback>,
}
impl R2 {
    pub(super) fn taxi_chassis(&mut self, id: sop_core::city_identity::CityActorId, step: u64)
        -> Result<Option<&mut Hatch>, Error> {
        if self.pending || self.owned.as_ref().is_some_and(|o| o.id == id)
            || self.proxies.snapshots().any(|p| p.key == actors::Key::Car(Some(id))) {
            return Err(Error::ForeignSource);
        }
        let Some(rider) = self.riders.slots.iter_mut().flatten().find(|r| r.id == id) else {
            return Ok(None);
        };
        if rider.birth.is_some() || self.last_step != Some(step) { return Err(Error::ForeignSource); }
        match &mut rider.bike {
            super::owned::Controller::FourWheel(h) => Ok(Some(h)),
            _ => Err(Error::ForeignSource),
        }
    }
    pub(super) fn player_air_collider(&self,handle:rapier3d_f64::prelude::ColliderHandle)->bool{self.proxies.budget_slots().any(|(s,b)|b.collider==handle&&matches!(s.key,actors::Key::PlayerAir(_)))}

    pub(super) fn walker_body(&self)->Option<(actors::Snapshot,Body)>{if !self.proxies.flight{return None;}self.proxies.budget_slots().find(|(s,_)|s.key==actors::Key::Walker).map(|(s,b)|(*s,b))}
    pub(super) fn player_air_body(&self,key:sop_core::helicopter::Key)->Option<Body>{
        self.proxies.player_air_body(key)
    }
    pub(super) fn pending_sequence(&self,sequence:u64)->bool{
        self.pending&&self.last_step==Some(sequence)
    }
}
#[derive(Clone, Copy, serde::Serialize)]
struct Readback {
    model: [[f64; 4]; 4],
    motion: sop_core::driving::ExternalMotion,
    position: [f64; 2],
    heading: f64,
    travel: [f64; 4],
}
fn readback(car: &Car) -> Result<Readback, Error> {
    Ok(Readback {
        model: sop_core::presentation::Transform {
            origin: car.origin,
            axes: car.axes,
        }
        .render_matrix_f64()
        .to_cols_array_2d(),
        motion: car.external_motion.ok_or(Error::Backend)?,
        position: [car.x, car.y],
        heading: car.h,
        travel: car.travel,
    })
}
// One qualified Source extent for actual readiness and SAME-Scene support.
// This includes canonical long bodies; Core retains its existing 16m bound.
fn source_support_footprint(car:&Car,matrix:[[f64;4];4])->Result<pins::Footprint,Error>{
    RigidPose::from_matrix(matrix)?;
    let [[x0,y0],[x1,y1]]=native_car::readiness_region(car,DT).map_err(|_|Error::Invalid)?;
    // Keep the accepted rigid placement as the pin centre, as before. Ordinary
    // Source transforms have zero offset; no different pose can borrow its pins.
    let dx=matrix[3][0]-car.x;let dy=-matrix[3][2]-car.y;
    Ok(pins::Footprint{bounds:[x0+dx,y0+dy,x1+dx,y1+dy]})
}
impl Scene {
    pub fn retire_player_air(&mut self,epoch:u64,key:sop_core::helicopter::Key)->Result<bool,Error>{
        self.check_epoch(epoch)?;
        if u64::from(key.epoch())!=epoch{return Err(Error::ForeignSource);}
        let Some(r)=&mut self.r2 else{return Ok(true);};
        if r.pending{return Ok(false);}
        r.proxies.retire_player_air(&mut self.backend,key)
    }
    /// Full logical civilians share this existing prepaid bound bank before
    /// the final solver admission. Current props, sleeping cars and real wheel
    /// rays remain covered; this performs no Rapier/control/effect update.
    pub fn begin_r2_person_queries(&mut self, epoch: u64, plan: &driver::Plan, original: bool,
        owned: Option<sop_core::city_identity::CityActorId>) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        if !self.r2_budget||self.r2.as_ref().is_some_and(|r|r.pending){return Err(Error::ForeignSource);}
        if self.person_queries.is_none(){self.person_queries=Some(Box::new(super::person_queries::Queries::new(self.limits.props)?));}
        let Some(r) = self.r2.as_mut() else {
            // Source selects genuine cold-car/Walker relevance before creating
            // the first finite R2 owner. This same prepaid query bank must have
            // a current stamp even while there are no dynamic cars yet.
            if !self.r2_budget { return Err(Error::ForeignSource); }
            return self.person_queries.as_deref_mut().unwrap().begin(
                &self.backend, std::iter::empty(),
                self.props.iter().map(|p| p.body), epoch, self.steps + 1,
            );
        };
        if r.pending { return Err(Error::ForeignSource); }
        let b = &self.backend;
        let selected = plan.membership();
        let dynamic = r.hatch.iter().filter(|_| original)
            .map(|h| h.query_aabb(b).map(|a| (None, Body { body: h.body(), collider: h.collider() }, a)))
            .chain(r.owned.iter().filter(|v| Some(v.id) == owned || selected(v.id))
                .map(|v| v.hatch.query_aabb(b).map(|a| (Some(v.id), Body { body: v.hatch.body(), collider: v.hatch.collider() }, a))))
            .chain(r.riders.slots.iter().flatten().filter(|v| selected(v.id) || Some(v.id) == owned)
                .map(|v| v.bike.query_aabb(b).map(|a| (Some(v.id), Body { body: v.bike.body(), collider: v.bike.collider() }, a))));
        self.person_queries.as_deref_mut().unwrap()
            .begin(b, dynamic, self.props.iter().map(|p| p.body), epoch, self.steps + 1)
    }
    pub fn r2_person_unknown_relevant(&self,epoch:u64,id:sop_core::city_identity::CityActorId,point:[f64;2],radius:f64)->Result<bool,Error>{
        self.check_epoch(epoch)?;let previous=self.r2.as_ref().and_then(|r|r.proxies.budget_slots().find(|(s,_)|s.key==actors::Key::Person(id)).map(|(_,b)|b.collider));
        self.person_queries.as_deref().ok_or(Error::ForeignSource)?.unknown_relevant(&self.backend,point,radius,previous,epoch,self.steps+1)
    }
    pub fn r2_person_proxy_relevant(&self, epoch: u64, candidate: &actors::Snapshot) -> Result<bool, Error> {
        self.check_epoch(epoch)?;
        let previous = self.r2.as_ref().and_then(|r| r.proxies.budget_slots().find(|(s, _)| s.key == candidate.key).map(|(_, b)| b.collider));
        self.person_queries.as_deref().ok_or(Error::ForeignSource)?
            .relevant(&self.backend, candidate, previous, epoch, self.steps + 1)
    }
    pub fn r2_civilian_proxy(&self, epoch: u64, candidate: &actors::PersonQuery) -> Result<Option<actors::Snapshot>, Error> {
        self.check_epoch(epoch)?;
        let previous = self.r2.as_ref().and_then(|r| r.proxies.budget_slots()
            .find(|(s, _)| s.key == actors::Key::Person(candidate.id)).map(|(_, b)| b.collider));
        self.person_queries.as_deref().ok_or(Error::ForeignSource)?
            .civilian(&self.backend, candidate, previous, epoch, self.steps + 1)
    }
    pub fn r2_person_query_snapshot(&mut self, epoch:u64, candidate:&actors::Snapshot) -> Result<(),Error> {
        self.check_epoch(epoch)?;
        self.person_queries.as_deref_mut().ok_or(Error::ForeignSource)?
            .snapshot(&self.backend,candidate,epoch,self.steps+1)
    }
    pub fn r2_person_query_cold_car(&mut self, epoch:u64, id:Option<sop_core::city_identity::CityActorId>, car:&Car, height:Option<f64>) -> Result<(),Error> {
        self.check_epoch(epoch)?;
        self.person_queries.as_deref_mut().ok_or(Error::ForeignSource)?
            .cold_car(id,car,height,epoch,self.steps+1)
    }
    /// Repartition only unused capacity within the host's prepaid R2 profile. Actual
    /// retained shapes must fit first; the host must reserve real R2 cache
    /// credit before constructing/promoting this owner. No oversized allocation yet.
    pub fn configure_r2_budget(&mut self) -> Result<(), Error> {
        if self.r2.is_some() {
            return Ok(());
        }
        let limits = Limits {
            colliders: if self.memory_profile == SceneMemoryProfile::NativeFullCityCache49
                && self.limits.props == NATIVE_R2_PROP_CAPACITY {
                CACHE_STATIC_COLLIDERS
            } else {
                STATIC_COLLIDERS
            },
            shape_bytes: self.limits.shape_bytes.min(self.memory_profile.shape_limit()+self.supplementary_shape_bytes()),
            ..self.limits
        };
        let status = self.status();
        if status
            .shape_reservation_bytes
            .checked_add(if self.memory_profile==SceneMemoryProfile::NativeFullCityCache49&&self.r2_budget{0}else{SHAPE_CAPACITY_BYTES})
            .is_none_or(|n| n > limits.shape_bytes)
            || status
                .owned_bytes
                .checked_add(records_capacity_bytes(limits))
                .is_none_or(|n| n > super::R2_OWNER_RECORD_BYTES)
        {
            return Err(Error::Limit);
        }
        self.limits = limits;
        self.r2_budget = true;
        Ok(())
    }
    /// Every retained body, including a sleeping/detached one, participates in
    /// rail selection. Visibility and the active player never retire support.
    pub fn r2_prop_centres(&self)->impl Iterator<Item=[f64;2]>+'_ {
        self.props.iter().map(|p|{let v=self.backend.world.bodies[p.body.body].translation();[v.x,-v.z]})
    }
    /// Origins for ranking unused CPU data only. Sleeping objects can
    /// start a contact far from the player. A fixed prop cannot wake a
    /// parked vehicle. Neither this hint nor its absence grants a pin.
    pub fn contact_centres(&self) -> impl Iterator<Item = [f64; 2]> + '_ {
        let props = self.props.iter().filter_map(|p| {
            let b = &self.backend.world.bodies[p.body.body];
            (!b.is_fixed()).then(|| [b.translation().x, -b.translation().z])
        });
        let vehicles = self.r2_ridden_footprints.iter().map_while(Option::as_ref).map(|(_, f)| {
            let [x, y, u, v] = f.bounds;
            [(x + u) * 0.5, (y + v) * 0.5]
        });
        props.chain(vehicles)
    }
    pub fn r2_record_capacity_bytes(limits:Limits)->usize{records_capacity_bytes(limits)}
    /// Only actual unpublished cold stock may replace its inert Original.
    /// Zero elapsed/readback alone cannot certify that no body was adopted.
    pub fn cold_road_bodies_absent(&self,epoch:u64)->Result<bool,Error>{
        self.check_epoch(epoch)?;
        Ok(self.steps==0&&self.proxy.is_none()&&self.r2.as_ref().is_none_or(|r|!r.pending&&r.hatch.is_none()&&r.owned.is_none()&&r.riders.ids().next().is_none()&&!r.proxies.snapshots().any(|s|matches!(s.key,actors::Key::Car(_)))))
    }
    /// Called only by the actual consumed Source vehicle-retirement transition.
    /// Backend removal retires the real body/collider, not merely its rendering.
    /// A Source tile may retire its genuine parked lease after World replacement
    /// but before the new epoch has imported ANY road actor. This typed path
    /// proves absence; the generic exact-body retirement remains strict.
    fn cold_parked_retirement_ready(&self,epoch:u64,car:&Car,id:sop_core::city_identity::CityActorId)->Result<(),Error>{
        self.check_epoch(epoch)?;
        if self.fault||self.r2.is_some()||!self.cold_road_bodies_absent(epoch)?
            ||car.physical.is_some()||!(car.external_motion.is_none()&&!car.requires_external_import()||car.stopped_external_matches(Some(id),epoch)){return Err(Error::ForeignSource);}
        Ok(())
    }
    pub fn source_parked_retirement_ready(&self,epoch:u64,map:&Arc<MapIndex>,ids:&sop_core::city_identity::CityIds,vehicle:&sop_core::traffic::CityVehicle)->Result<(),Error>{
        self.check_epoch(epoch)?;let id=vehicle.id();
        if !Arc::ptr_eq(map,&self.map)||!vehicle.source_parked_origin()||!ids.is_live(id)
            ||ids.parked_pool().is_none_or(|pool|!vehicle.has_city_owner(&pool))
            ||!ids.source_loose_scope().and_then(|scope|scope.position(vehicle.car.source_loose())).is_ok_and(|p|p.is_some())||vehicle.car.physical.is_some(){return Err(Error::ForeignSource);}
        let Some(r)=&self.r2 else{return self.cold_parked_retirement_ready(epoch,&vehicle.car,id);};
        let count=r.proxies.snapshots().filter(|s|s.key==actors::Key::Car(Some(id))).count()+usize::from(r.owned.as_ref().is_some_and(|v|v.id==id))+usize::from(r.riders.contains(id));
        if self.fault||r.pending||count>1{return Err(Error::ForeignSource);}Ok(())
    }
    pub fn retire_source_parked_car(&mut self,epoch:u64,map:&Arc<MapIndex>,ids:&sop_core::city_identity::CityIds,vehicle:&sop_core::traffic::CityVehicle)->Result<(),Error>{
        self.source_parked_retirement_ready(epoch,map,ids,vehicle)?;
        if self.r2.is_none(){return Ok(());}
        self.retire_r2_car(epoch,Some(vehicle.id()))
    }
    pub fn retire_r2_car(&mut self,epoch:u64,id:Option<sop_core::city_identity::CityActorId>)->Result<(),Error>{
        self.check_epoch(epoch)?;let r=self.r2.as_mut().ok_or(Error::ForeignSource)?;
        let mut removed=r.proxies.retire_car(&mut self.backend,id);
        if let Some(id)=id{
            if r.owned.as_ref().is_some_and(|v|v.id==id){let v=r.owned.take().unwrap();self.backend.remove(Body{body:v.hatch.body(),collider:v.hatch.collider()});removed+=1;}
            if let Some((v,_))=r.riders.take(id){self.backend.remove(Body{body:v.body(),collider:v.collider()});removed+=1;}
        }else{
            let h=r.hatch.take().ok_or(Error::ForeignSource)?;self.backend.remove(Body{body:h.body(),collider:h.collider()});r.last=None;removed+=1;
        }
        if removed>1{return Err(Error::ForeignSource);}
        if let Some(id)=id {
            footprint_bank::remove(&mut self.r2_ridden_footprints, |(owner,_)| *owner == id);
            if self.r2_primary_id==Some(id){self.r2_primary_id=None;self.r2_primary_footprints[1]=None;}
        }
        else {self.r2_primary_footprints[0]=None;}
        Ok(())
    }
    /// Acknowledged Source ownership retirement invalidates only its full-ID
    /// footprint. Rebuild cached pins from every surviving admitted owner,
    /// including sleeping bodies, rails, Walker and retained query props.
    pub fn refresh_source_retirement_support(&mut self,epoch:u64)->Result<(),Error>{
        self.check_epoch(epoch)?;
        if !self.r2_acknowledged(epoch)? {return Err(Error::ForeignSource);}
        match self.prepare_pins_pair(None,None,self.r2_primary_footprints[0],self.r2_primary_footprints[1]) {
            Ok(())|Err(Error::Support(_))=>Ok(()), // genuine missing support remains in pins/demands
            Err(error)=>Err(error),
        }
    }
    pub fn set_r2_walker_support(&mut self,point:Option<([f64;2],[f64;2])>)->Result<(),Error>{
        self.r2_walker_support=point.map(|(p,v)|{
            if !p.into_iter().chain(v).all(f64::is_finite){return Err(Error::Invalid);}
            // Rotated bin plus walker reach and Source grid padding.
            let r=2.+v[0].hypot(v[1])*DT;
            if r>8.{return Err(Error::Limit);}
            Ok(pins::Footprint{bounds:[p[0]-r,p[1]-r,p[0]+r,p[1]+r]})
        }).transpose()?;Ok(())
    }
    pub fn prepare_r2_support(&mut self,car:&Car,matrix:[[f64;4];4],owned:Option<(&Car,[[f64;4];4])>)->Result<(),Error>{
        self.prepare_r2_support_original(Some((car,matrix)),owned)
    }
    pub fn prepare_r2_support_original(&mut self,original:Option<(&Car,[[f64;4];4])>,owned:Option<(&Car,[[f64;4];4])>)->Result<(),Error>{
        self.prepare_r2_actor_support(original, owned, None)
    }

    /// The host has published current Walker, rail and ridden footprints.
    /// Include fresh kinematic inputs before admitting any support changes.
    pub fn prepare_r2_streamed_support(
        &mut self,
        epoch: u64,
        original: Option<(&Car, [[f64; 4]; 4])>,
        owned: Option<(&Car, [[f64; 4]; 4])>,
        anchor: [f64; 2],
        input: &actors::Inputs,
    ) -> Result<(), Error> {
        if self.memory_profile != SceneMemoryProfile::NativeFullCityCache49
            || !self.r2_acknowledged(epoch)?
        {
            return Err(Error::ForeignSource);
        }
        self.prepare_r2_actor_support(original, owned, Some((anchor, input)))
    }

    fn prepare_r2_actor_support(
        &mut self,
        original: Option<(&Car, [[f64; 4]; 4])>,
        owned: Option<(&Car, [[f64; 4]; 4])>,
        stream: Option<([f64; 2], &actors::Inputs)>,
    ) -> Result<(), Error> {
        let next = [
            original.map(|(c, m)| source_support_footprint(c, m)).transpose()?,
            owned.map(|(c, m)| source_support_footprint(c, m)).transpose()?,
        ];
        let idle = stream.map(|(at, actors)| self.stream_posts(at, actors, next)).transpose()?;
        let result = self.prepare_pins_for_posts(None, None, next[0], next[1], idle.as_ref());
        if matches!(result, Ok(()) | Err(Error::Support(_))) {
            self.r2_primary_footprints = next;
            self.r2_primary_id = self.r2.as_ref().and_then(|r| r.owned.as_ref()).map(|v| v.id);
        }
        result
    }
    pub fn r2_ridden_falls(&self)->impl Iterator<Item=(sop_core::city_identity::CityActorId,[f64;2])>+'_ {self.r2.iter().flat_map(|r|r.riders.slots.iter().flatten()).filter(|r|r.bike.fallen()).map(|r|{let v=self.backend.velocity(Body{body:r.bike.body(),collider:r.bike.collider()});(r.id,[v[0],-v[2]])})}
    pub fn r2_police_ids(&self)->impl Iterator<Item=sop_core::city_identity::CityActorId>+'_ {self.r2.iter().flat_map(|r|r.riders.slots.iter().flatten()).filter(|r|r.bike.four_wheel_class()==Some(sop_core::vehicle::FourWheelClass::Police)).map(|r|r.id)}
    pub fn r2_ridden_ids(&self)->impl Iterator<Item=sop_core::city_identity::CityActorId>+'_ {self.r2.iter().flat_map(|r|r.riders.ids())}
    pub fn set_r2_ridden_footprints(&mut self,input:&super::ridden::PreparedInputs<'_>)->Result<(),Error>{
        let rows = input.iter().enumerate().filter_map(|(i, slot)| slot.as_ref().map(|p| (i,p)))
            .map(|(i,p)| {
                if i >= actors::CAPACITY { return Err(Error::Limit); }
                Ok((p.vehicle.id(),source_support_footprint(&p.vehicle.car,p.matrix)?))
            });
        footprint_bank::publish(&mut self.r2_ridden_footprints, rows)
    }
    pub fn set_r2_rail_footprints(&mut self,input:&actors::Inputs)->Result<(),Error>{
        let rows = input.iter().filter_map(|s| match s.key {
            actors::Key::Funicular(k)=>Some((s,k.epoch())),
            actors::Key::Tram(k)=>Some((s,k.epoch())),
            actors::Key::PlayerAir(k)=>Some((s,k.epoch())),
            _=>None,
        }).map(|(s,epoch)| {
            if u64::from(epoch)!=self.epoch {return Err(Error::ForeignSource);}
            let m=DMat4::from_cols_array_2d(&s.matrix);RigidPose::from_matrix(s.matrix)?;
            if matches!(s.key,actors::Key::PlayerAir(_)){
                let radius=self.player_air_hull.as_ref().ok_or(Error::ForeignSource)?.radius()+1.;
                let c=m.w_axis.truncate();let to=c+DVec3::from_array(s.velocity)*DT;
                return Ok(pins::Footprint{bounds:[c.x.min(to.x)-radius,(-c.z).min(-to.z)-radius,c.x.max(to.x)+radius,(-c.z).max(-to.z)+radius]});
            }
            let actors::Primitive::Box{half,offset}=s.primitive else{return Err(Error::ForeignSource);};
            let c=m.transform_point3(DVec3::from_array(offset));
            let radius=DVec3::from_array(half).length()+1.;
            let v=DVec3::from_array(s.velocity);let angular=DVec3::from_array(s.angular_velocity).length();
            let pad=radius+(v.length()+angular*(radius+DVec3::from_array(offset).length()))*DT;
            if !pad.is_finite()||pad>16.{return Err(Error::Limit);}
            Ok(pins::Footprint{bounds:[c.x-pad,-c.z-pad,c.x+pad,-c.z+pad]})
        });
        footprint_bank::publish(&mut self.r2_rail_footprints, rows)
    }
    pub fn prepare_r2_ridden(&mut self,epoch:u64,input:&super::ridden::PreparedInputs<'_>,retired:&[Option<sop_core::city_identity::CityActorId>])->Result<(),Error>{
        self.check_epoch(epoch)?;let r=self.r2.as_mut().ok_or(Error::ForeignSource)?;
        if r.pending||input.iter().flatten().any(|p|r.proxies.snapshots().any(|s|s.key==actors::Key::Car(Some(p.vehicle.id()))))||input.iter().flatten().count()+r.proxies.snapshots().count()>actors::PROXY_CAPACITY||input.iter().flatten().count()+r.proxies.snapshots().filter(|s|matches!(s.key,actors::Key::Car(_))).count()>actors::contact_capacity::CARS{return Err(Error::ForeignSource);}
        r.riders.prepare(&mut self.backend,input,epoch,self.steps,retired)?;
        let _=self.prepare_r2_contact_budget(epoch)?;Ok(())
    }


    pub fn prepare_r2_contact_budget(&mut self,epoch:u64)->Result<bool,Error>{
        self.check_epoch(epoch)?;let r=self.r2.as_mut().ok_or(Error::ForeignSource)?;
        let dynamic=r.hatch.iter().map(|h|(None,Body{body:h.body(),collider:h.collider()}))
            .chain(r.owned.iter().map(|v|(Some(v.id),Body{body:v.hatch.body(),collider:v.hatch.collider()})))
            .chain(r.riders.bodies().map(|(id,body)|(Some(id),body)));
        r.contact_budget.prepare(&self.backend,&r.proxies,dynamic,epoch,self.steps+1)
    }
    pub fn r2_prepared_car_pairs(&self)->Option<usize>{self.r2.as_ref().and_then(|r|r.contact_budget.host_quote(self.backend.split.is_some()))}
    fn validate_r2_contact_budget(&self,epoch:u64)->Result<(),Error>{
        let r=self.r2.as_ref().ok_or(Error::ForeignSource)?;
        let dynamic=r.hatch.iter().map(|h|(None,Body{body:h.body(),collider:h.collider()}))
            .chain(r.owned.iter().map(|v|(Some(v.id),Body{body:v.hatch.body(),collider:v.hatch.collider()})))
            .chain(r.riders.bodies().map(|(id,body)|(Some(id),body)));
        r.contact_budget.validate(&self.backend,&r.proxies,dynamic,epoch,self.steps+1)
    }
    pub(super) fn r2_body(&self) -> Option<Body> {
        self.r2.as_ref().and_then(|r| r.hatch.as_ref()).map(|h| Body {
            body: h.body(),
            collider: h.collider(),
        })
    }
    /// Between driving decisions only the actual tram bodies and their
    /// authoritative R2 transforms are consumed. Keep all sections in
    /// the same order as the complete snapshot.
    pub fn r2_tram_drive_status(&self) -> serde_json::Value {
        self.r2.as_ref().map_or(serde_json::Value::Null, |r| serde_json::json!({
            "active": true,
            "proxies": r.proxies.snapshots()
                .filter(|row| matches!(row.key, actors::Key::Tram(_))).collect::<Vec<_>>(),
            "tram_readbacks": r.proxies.tram_readbacks(&self.backend)
                .map(|(key,matrix)| serde_json::json!({"key":key,"matrix":matrix}))
                .collect::<Vec<_>>(),
        }))
    }
    pub fn r2_status(&self) -> serde_json::Value {
        self.r2.as_ref().map_or(serde_json::Value::Null,|r|serde_json::json!({"active":true,"sparse_contact_admission":r.contact_budget.counts(),"local_envelope":({let mut envelope=actors::contact_capacity::status();envelope["footprint_inputs"]=self.pins.body_capacity().into();envelope}),"pending_contacts":r.pending,"readback":r.last,
            "owned_four_wheel":r.owned.as_ref().filter(|v|v.hatch.wheel_count()==4).map(|v|serde_json::json!({"id":v.id,"class":v.hatch.four_wheel_class(),"body_handle":v.hatch.body().into_raw_parts(),"body":v.hatch.observation(&self.backend,self.epoch),"readback":v.last,"tires":v.hatch.tires_status()})),"owned_van":r.owned.as_ref().filter(|v|v.hatch.four_wheel_class()==Some(sop_core::vehicle::FourWheelClass::Van)).map(|v|serde_json::json!({"id":v.id,"readback":v.last,"tires":v.hatch.tires_status()})),"owned_moto":r.owned.as_ref().filter(|v|v.hatch.two_wheel_kind()==Some(sop_core::two_wheel::Kind::Moto)).map(|v|serde_json::json!({"id":v.id,"readback":v.last,"state":v.hatch.tires_status()})),"owned_bike":r.owned.as_ref().filter(|v|v.hatch.two_wheel_kind()==Some(sop_core::two_wheel::Kind::Bike)).map(|v|serde_json::json!({"id":v.id,"readback":v.last,"state":v.hatch.tires_status()})),"original_present":r.hatch.is_some(),"tires":r.hatch.as_ref().map(|h|h.tires_status()),"contacts":r.proxies.contacts().collect::<Vec<_>>(),"proxies":r.proxies.snapshots().collect::<Vec<_>>(),"body_handle":r.hatch.as_ref().map(|h|h.body().into_raw_parts()),"known_record_capacity_bytes":records_capacity_bytes(self.limits),"primitive_shape_capacity_bytes":PRIMITIVE_SHAPES,"fence_shape_history_bytes":super::fences::HISTORY_BYTES,"proxy_slots":actors::PROXY_CAPACITY,"rail_readbacks":r.proxies.rail_readbacks(&self.backend).map(|(key,matrix)|serde_json::json!({"key":key,"matrix":matrix})).collect::<Vec<_>>(),"tram_readbacks":r.proxies.tram_readbacks(&self.backend).map(|(key,matrix)|serde_json::json!({"key":key,"matrix":matrix})).collect::<Vec<_>>(),"temporary_kinematic_mass_approximation":true,"legacy_proxy_friction":0.,"legacy_receipt":"accumulated_solver_normal_only",
            "nearby_four_wheel":r.riders.slots.iter().flatten().filter(|p|p.bike.four_wheel_class().is_some()).map(|p|serde_json::json!({"id":p.id,"class":p.bike.four_wheel_class(),"body_handle":p.bike.body().into_raw_parts(),"readback":p.bike.observation(&self.backend,self.epoch),"state":p.bike.tires_status()})).collect::<Vec<_>>(),"nearby_sedans":r.riders.slots.iter().flatten().filter(|p|p.bike.four_wheel_class()==Some(sop_core::vehicle::FourWheelClass::Sedan)).map(|p|serde_json::json!({"id":p.id,"body_handle":p.bike.body().into_raw_parts(),"readback":p.bike.observation(&self.backend,self.epoch),"state":p.bike.tires_status()})).collect::<Vec<_>>(),"ridden_bikes":r.riders.slots.iter().flatten().filter(|p|p.bike.two_wheel_kind().is_some()).map(|p|serde_json::json!({"id":p.id,"body_handle":p.bike.body().into_raw_parts(),"readback":p.bike.observation(&self.backend,self.epoch),"state":p.bike.tires_status()})).collect::<Vec<_>>(),"npc_prop_gameplay_notices":true,"npc_prop_impacts":r.npc_prop_effects.status(),"prop_impact_notices":true,"prop_impacts":r.prop_effects.status(),"pending_knock_confirmation":self.props.iter().filter(|p|p.pending_fixing.is_some()).count(),"tree_contacts":"source_trunks","tree_fall":self.trunks.is_some()}))
    }
    /// Borrowed equivalents of the existing Native R2/Scene resource and
    /// ownership observer. No JSON, actor selection, publication or solve.
    pub fn scripted_foot_invariants(&self,original_present:bool,r2_ready:bool)->Result<(),(&'static str,usize,usize)>{
        self.scripted_foot_resources(Some(original_present),r2_ready)
    }
    /// Source admits its first R2 owners inside the first fixed callback. Before
    /// that callback, prove genuine absence of both movement authorities and a
    /// zero-tick R2-budgeted Scene, with the same resource/Source-roster checks.
    pub fn scripted_initial_foot_invariants(&self)->Result<(),(&'static str,usize,usize)>{
        if self.steps!=0{return Err(("r2.initial_scene_steps",self.steps as usize,0));}
        if !self.r2_budget{return Err(("r2.initial_budget",0,1));}
        if self.r2.is_some()||self.proxy.is_some(){return Err(("r2.initial_authority",1,0));}
        self.scripted_foot_resources(None,false)
    }
    fn scripted_foot_resources(&self,original_present:Option<bool>,r2_ready:bool)->Result<(),(&'static str,usize,usize)>{
        macro_rules! eq{($field:literal,$actual:expr,$expected:expr)=>{{let(a,b)=($actual,$expected);if a!=b{return Err(($field,a,b));}}}}
        macro_rules! le{($field:literal,$actual:expr,$limit:expr)=>{{let(a,b)=($actual,$limit);if a>b{return Err(($field,a,b));}}}}
        eq!("scene.memory_profile",usize::from(self.memory_profile==SceneMemoryProfile::NativeFullCityCache49),1);
        let s=self.status();if s.fault{return Err(("scene.fault",1,0));}
        let extra=self.supplementary_shape_bytes();
        eq!("scene.supplementary_shapes",extra,s.shape_reservation_bytes.saturating_sub(NATIVE_R2_SHAPE_BYTES));
        eq!("scene.shape_limit",s.shape_limit_bytes,NATIVE_R2_SHAPE_BYTES+extra);
        le!("scene.shape_credit",s.shape_reservation_bytes,s.shape_limit_bytes);
        eq!("scene.chunk_limit",s.chunk_limit,NATIVE_R2_SOURCE_CHUNKS);le!("scene.chunks",s.chunks,s.chunk_limit);
        eq!("scene.static_collider_limit",s.static_collider_limit,CACHE_STATIC_COLLIDERS);
        le!("scene.static_colliders",s.static_colliders,s.static_collider_limit);
        if s.owned_bytes>=R2_OWNER_RECORD_BYTES{return Err(("scene.owner_record_credit",s.owned_bytes,R2_OWNER_RECORD_BYTES-1));}
        if let Some(original_present)=original_present{
            let r=self.r2.as_ref().ok_or(("r2.active",0,1))?;
            eq!("r2.original_present",usize::from(r.hatch.is_some()),usize::from(original_present));
        }
        let constants=&actors::contact_capacity::ROAD_PEERS;
        eq!("r2.road_peers",*constants,1024);eq!("r2.people",actors::contact_capacity::PEOPLE,97);
        eq!("r2.actors",actors::CAPACITY,1122);eq!("r2.proxy_slots",actors::PROXY_CAPACITY,3476);
        eq!("r2.primitive_shape_capacity",PRIMITIVE_SHAPES,(actors::PROXY_CAPACITY+2)*128);
        eq!("r2.prop_slots",NATIVE_R2_PROP_CAPACITY,160);
        eq!("r2.footprint_inputs",self.pins.body_capacity(),actors::PROXY_CAPACITY+5+NATIVE_R2_PROP_CAPACITY);
        le!("r2.owner_records",records_capacity_bytes(self.limits),R2_OWNER_RECORD_BYTES-1);
        if let Some(c)=self.r2.as_ref().and_then(|r|r.contact_budget.counts())&&r2_ready{
            le!("r2.solver_pairs",c.solver,actors::contact_capacity::SOLVER_PAIRS);
            le!("r2.host_pairs",c.host,actors::contact_capacity::HOST_CAR_PAIRS);
        }
        // Match the AUTHENTICATED active rosters, not enum-variant counts:
        // an expired weak Source must not become an invented active prop.
        let bins=self.poses.len();let boards=self.props.iter().filter_map(boards::of).count();
        let benches=self.props.iter().filter_map(benches::of).count();let poles=self.props.iter().filter_map(wire_poles::of).count();
        let lamps=self.props.iter().filter_map(lamp_posts::of).count();let signs=self.props.iter().filter_map(sign_posts::of).count();
        le!("props.bins",bins,32);le!("props.boards",boards,super::boards::CAPACITY);le!("props.benches",benches,self.bench_capacity());
        le!("props.wire_poles",poles,32);le!("props.lamp_posts",lamps,32);le!("props.sign_posts",signs,sign_posts::CAPACITY);
        le!("props.base_pool",self.base_prop_count(),BASE_PROP_CAPACITY);le!("props.total",s.props,NATIVE_R2_PROP_CAPACITY);
        eq!("props.authenticated_rosters",s.props,bins+boards+benches+poles+lamps+signs);
        self.with_render_poses(|_|()).map_err(|_|("props.bin_source_proofs",1,0))?;
        Ok(())
    }
    /// NativeKnown standing trunks have a genuine 2D disk but no authored rigid
    /// height. Do not invent a cylinder: first-profile admission holds before a
    /// possible contact with that exact admitted disk. No tree falling claim.
    pub fn r2_standing_contact(
        &self,
        car: &Car,
        matrix: [[f64; 4]; 4],
        input: &Inputs,
    ) -> Result<Option<(sop_world::streaming::TileId, usize)>, Error> {
        let d = car.dimensions();
        let m = DMat4::from_cols_array_2d(&matrix);
        RigidPose::from_matrix(matrix)?;
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for x in [-d.length / 2., d.length / 2.] {
            for y in [0., d.height] {
                for z in [-d.width / 2., d.width / 2.] {
                    let p = m.transform_point3(DVec3::new(x, y, z));
                    let at = [p.x, -p.z];
                    for a in 0..2 {
                        min[a] = min[a].min(at[a]);
                        max[a] = max[a].max(at[a]);
                    }
                }
            }
        }
        let peer = input
            .iter()
            .map(|p| DVec3::from_array(p.velocity).length())
            .fold(0., f64::max);
        let spin = car.external_motion.map_or(car.w.abs(), |s| {
            DVec3::from_array(s.angular_velocity).length()
        });
        let accel = car
            .four_wheel()
            .ok_or(Error::Invalid)?
            .physical_spec
            .accel
            .abs() * input.driver_tune.accel.max(1.);
        let extra = (car.speed() + 2.5 * peer + spin * d.length) * DT + 2. * accel * DT * DT + 0.05;
        if !extra.is_finite() || extra > 5. {
            return Err(Error::Limit);
        }
        let mut work = 0;
        for chunk in &self.chunks {
            if chunk.world.standing_request == sop_world::standing_trees::Request::Unrequested {
                continue;
            }
            let standing = chunk
                .world
                .standing
                .as_ref()
                .ok_or(Error::Support(chunk.ticket.tile))?;
            for (i, t) in standing.instances.matrices.iter().enumerate() {
                work += 1;
                if work > 65536 {
                    return Err(Error::Limit);
                }
                let r = 0.35
                    + 0.06 * DVec3::new(f64::from(t[0]), f64::from(t[1]), f64::from(t[2])).length();
                let x = f64::from(t[12]);
                let y = -f64::from(t[14]);
                let dx = x - x.clamp(min[0] - extra, max[0] + extra);
                let dy = y - y.clamp(min[1] - extra, max[1] + extra);
                if dx.hypot(dy) <= r + 1e-6 {
                    return Ok(Some((chunk.ticket.tile, i)));
                }
            }
        }
        Ok(None)
    }
    /// One actual solved-world/manifold scan shared by player, owned and NPC bodies.
    /// Returns Source thresholds only; callers apply one selected wall outcome.
    #[allow(clippy::too_many_arguments)]
    fn solved_world_impacts(&mut self,car:&mut Car,source:Option<sop_core::city_identity::CityActorId>,chassis:Body,pairs:backend::Candidates,velocity:Vector,omega:Vector,vehicle_landing:Option<sop_core::physical::Landing>,mut wall:Option<motion::Impact>,controlled:bool)->Result<(Option<motion::Impact>,Option<motion::Impact>),Error>{
        let collider=chassis.collider;
        let mut observe = controlled && tracing::enabled!(target: "sop_physics::wall_contact", tracing::Level::DEBUG);
        let mut landing = vehicle_landing.map(|l| motion::Impact {
            speed: l.speed,
            kind: motion::ImpactKind::Car,
            x: l.x,
            y: l.y,
            mass: car.mass(),
        });
        let trunk_handles = self
            .trunks
            .as_ref()
            .map_or([None; super::trunks::STORAGE_CAPACITY], |t| t.handles());
        let step_handles=self.doorsteps.as_ref().map_or([None;super::steps::CAPACITY],|s|s.handles());
        // The same solver response and existing Source Wall notification path
        // owns mature fixed-stem impacts; no second shove or timber snap event.
        for other in self
            .chunks
            .iter()
            .flat_map(|c| c.colliders.iter().copied())
            .chain(trunk_handles.into_iter().flatten())
            .chain(step_handles.into_iter().flatten())
            .chain(self.benches.iter().flat_map(|b|b.handles()))
        {
            // Reuse the chassis pair mask, including first-half contacts. Keep
            // Source order and the full handle lookup for every possible hit.
            if !pairs.may_contain(other) {
                continue;
            }
            for sample in self.backend.surface_hits(collider, other) {
                let backend::substeps::Hit { normal, point, lever, impulse: lambda, face, .. } = sample?;
                let speed = (velocity + omega.cross(lever)).dot(normal).max(0.);
                // Report just the first loaded lateral contact per controlled
                // chassis and solve. A cooked collider may combine several
                // Source layers, so retain the actual triangle in map space.
                if observe && normal.y.abs() <= 0.7 {
                    observe = false;
                    let owner = self.chunks.iter().find_map(|chunk| {
                        let slot = chunk.colliders.iter().position(|h| *h == other)?;
                        Some((chunk.ticket, slot))
                    });
                    let shape = &self.backend.world.colliders[other];
                    let triangle = shape.shape().as_trimesh().and_then(|mesh| {
                        let indices = mesh.indices().get(face as usize)?;
                        Some(indices.map(|i| {
                            let v = shape.position().transform_point(mesh.vertices()[i as usize]);
                            [v.x, -v.z, v.y]
                        }))
                    });
                    tracing::debug!(target: "sop_physics::wall_contact",
                        epoch=self.epoch, step=self.steps, ?source, ?owner, ?other, face, ?triangle,
                        doorstep=step_handles.contains(&Some(other)),
                        trunk=trunk_handles.contains(&Some(other)),
                        bench=self.benches.iter().flat_map(|b| b.handles()).any(|h| h == other),
                        speed, impulse=lambda, ?point, ?normal, "first lateral solver contact");
                }
                let snap=if let Some(trunks) = self.trunks.as_mut() {
                    trunks.contact(
                        (self.epoch, self.steps),
                        other,
                        point.to_array(),
                        normal.to_array(),
                        (normal * lambda).to_array(),
                        speed,
                        (-velocity.z).atan2(velocity.x),source,
                    )
                }else{None};
                if let Some((give,first))=snap {
                    if first {car.damage+=give*2.*impact_scale(car);car.knock_dent(point.x,-point.z,speed*give,None).map_err(|_|Error::Invalid)?;}
                    if give==0.{continue;}
                }
                let vertical = snap.is_none() && normal.y.abs() > 0.7;
                let mut hit = motion::Impact {
                    speed:snap.map_or(speed,|(give,_)|speed*give),
                    kind: if snap.is_some(){motion::ImpactKind::Post}else if vertical {
                        motion::ImpactKind::Car
                    } else {
                        motion::ImpactKind::Wall
                    },
                    x: point.x,
                    y: -point.z,
                    mass: car.mass(),
                };
                let slot = if vertical { &mut landing } else { &mut wall };
                if hit.speed > if vertical { 0.8 } else { 1.2 }
                    && slot.is_none_or(|old| hit.speed > old.speed)
                {
                    if !vertical && self.backend.world.colliders[other].user_data == super::fences::TAG {
                        let state = self.chunks.iter()
                            .find(|c| c.fence_handle == Some(other))
                            .and_then(|c| c.world.fence_sections.get())
                            .ok_or(Error::ForeignSource)?;
                        hit.kind = super::fences::standing_material(state, face as usize)?;
                    }
                    if car.two_wheel().is_some()
                        && tracing::enabled!(target: "sop_physics::cycle_contact", tracing::Level::DEBUG)
                    {
                        let chunk = self.chunks.iter().find_map(|c| {
                            let index = c.colliders.iter().position(|h| *h == other)?;
                            Some((c.ticket.tile, index))
                        });
                        tracing::debug!(target: "sop_physics::cycle_contact",
                            epoch=self.epoch, step=self.steps, ?source, ?chunk,
                            doorstep=step_handles.contains(&Some(other)),
                            trunk=trunk_handles.contains(&Some(other)),
                            bench=self.benches.iter().flat_map(|b| b.handles()).any(|h| h == other),
                            vertical, speed, impulse=lambda, ?point, ?normal,
                            "cycle solver contact candidate");
                    }
                    *slot = Some(hit);
                }
            }
        }
        Ok((wall,landing))
    }
    /// Actual halfway pose for the last accepted R2 tick. This is presentation
    /// data only. It cannot certify readiness, commit an effect or advance time.
    pub fn r2_midpoint(&self, epoch: u64, step: u64,
        id: Option<sop_core::city_identity::CityActorId>) -> Option<[[f64;4];4]>
    {
        if self.fault || self.epoch != epoch || self.steps != step { return None; }
        let r = self.r2.as_ref()?;
        if r.last_step != Some(step) { return None; }
        let body = match id {
            None => r.hatch.as_ref()?.body(),
            Some(id) => r.owned.as_ref().filter(|v| v.id == id)?.hatch.body(),
        };
        self.backend.midpoint(step, id, body)
    }

    pub fn r2_contacts_stamp(&self) -> Result<(u64, u64), Error> {
        let r = self.r2.as_ref().ok_or(Error::ForeignSource)?;
        Ok((self.epoch,r.last_step.ok_or(Error::ForeignSource)?))
    }
    pub fn r2_acknowledged(&self,epoch:u64)->Result<bool,Error>{self.check_epoch(epoch)?;Ok(!self.fault&&self.r2.as_ref().is_none_or(|r|!r.pending))}
    /// A held Source tail can need a previously absent static query tile before
    /// consuming its solved contacts. It may add that source, never replace an
    /// installed collider owner or acknowledge/advance the pending rigid step.
    pub fn r2_additive_source_current(&self,scope:(u64,u64),tile:TileId)->Result<bool,Error>{
        self.check_epoch(scope.0)?;
        if self.fault||scope.1==0||self.steps!=scope.1||self.r2_contacts_stamp()?!=scope{return Err(Error::ForeignSource);}
        Ok(!self.chunks.iter().any(|c|c.ticket.tile==tile))
    }
    pub fn r2_pending_contacts(&self) -> bool {
        self.r2.as_ref().is_some_and(|r| r.pending)
    }
    pub fn r2_next_sequence(&self) -> Result<u64, Error> {
        self.r2.as_ref().ok_or(Error::ForeignSource)?;
        self.steps.checked_add(1).ok_or(Error::Limit)
    }
    pub fn r2_active(&self) -> bool {
        self.r2.is_some()
    }
    /// Cold/pre-tick admission. Inputs have the exact current actor identity,
    /// source primitive, pose and velocity. Allocation happens only on change.
    pub fn prepare_r2(
        &mut self,
        epoch: u64,
        car: &Car,
        matrix: [[f64; 4]; 4],
        input: &Inputs,
    ) -> Result<(), Error> {
        self.prepare_r2_original(epoch,Some((car,matrix)),input)
    }
    pub fn prepare_r2_original(&mut self,epoch:u64,original:Option<(&Car,[[f64;4];4])>,input:&Inputs)->Result<(),Error>{
        self.check_epoch(epoch)?;
        if original.as_ref().is_some_and(|(car,_)|car.burnt==Some(true)&&!u32::try_from(epoch).is_ok_and(|epoch|car.source_burn_matches(epoch,sop_core::fire::Key::Original))){return Err(Error::ForeignSource);}
        self.validate_step_sources()?;
        // A returned owned body keeps its dynamic owner through LEFT/Rise/loose.
        // Reject contradictory proxy input before support pins or backend mutation.
        if self.r2.as_ref().is_some_and(|r|input.iter().any(|p|matches!(p.key,actors::Key::Car(Some(id)) if r.owned.as_ref().is_some_and(|v|v.id==id)||r.riders.contains(id)))) {
            return Err(Error::ForeignSource);
        }
        if epoch > u64::from(u32::MAX) {
            return Err(Error::Limit);
        }
        if self.fault {
            return Err(Error::Backend);
        }
        if let Some((_,matrix))=original {RigidPose::from_matrix(matrix)?;}
        if self.r2.as_ref().is_some_and(|r| r.pending || r.hatch.is_some()!=original.is_some()) {
            return Err(Error::ForeignSource);
        }
        // Existing bins + dynamic Hatch use the actual whole-world support
        // receipts. These are source-owned pins, never wheel-ray fake floors.
        if let Some((car,matrix))=original {
            let half=legacy_hatch_half(car,LegacyHatchRole::NullControl)?;
            let r=DVec3::from_array(half).length()+1.;
            let pos=[matrix[3][0],-matrix[3][2]];
            let speed=car.external_motion.map_or(car.speed(),|m|DVec3::from_array(m.linear_velocity).length());
            let pad=r+speed*DT;
            self.prepare_pins_with_footprint(None,None,Some(pins::Footprint{bounds:[pos[0]-pad,pos[1]-pad,pos[0]+pad,pos[1]+pad]}))?;
            if r>8.{return Err(Error::Limit);}
        }
        let prepare_static=self.r2.is_none()||self.r2.as_ref().and_then(|r|r.hatch.as_ref()).is_some_and(|h|!h.queries_prepared());
        if self.r2.is_none() {
            self.configure_r2_budget()?;
            // All direct native records, canonical wheel arrays and conservative
            // public body/collider arena capacities stay inside the existing
            // R2 record reservation. Actual backend scratch remains separately unmeasured.
            if self
                .status()
                .owned_bytes
                .checked_add(records_capacity_bytes(self.limits))
                .is_none_or(|n| n > super::R2_OWNER_RECORD_BYTES)
                || self
                    .status()
                    .shape_reservation_bytes
                    .checked_add(SHAPE_CAPACITY_BYTES.saturating_sub(self.reserved_r2_shapes()))
                    .is_none_or(|n| n > self.limits.shape_bytes)
            {
                return Err(Error::Limit);
            }
            let hatch=original.map(|(car,matrix)|Hatch::insert_at_scene_step(&mut self.backend,car,matrix,self.steps)).transpose()?;
            self.backend.split = backend::substeps::enabled().then(backend::substeps::Split::new);
            self.r2 = Some(Box::new(R2 {
                visit:None,
                hatch,
                owned: None,
                riders:Default::default(),
                proxies: Proxies::default(),
                contact_budget:Default::default(),
                pending: false,
                last: None,
                last_step: None,
                prop_effects: super::prop_impacts::Effects::new(self.limits.props),
                loose:Default::default(),
                sweep:Default::default(),
                npc_prop_effects: super::npc_prop_impacts::Effects::new(self.limits.props),
            }));
            if let Some((proxy, _)) = self.proxy {
                self.backend.disable_proxy(proxy);
            }
        }
        self.r2
            .as_mut()
            .unwrap()
            .proxies
            .prepare(&mut self.backend, input)?;
        // Register actual cooked static AABBs for first wheel queries without
        // running CollisionPipeline or consuming island modified-body flags.
        // PhysicsPipeline remains the sole simulation/island owner.
        if prepare_static {
            for chunk in &self.chunks {
                for &handle in &chunk.colliders {
                    let aabb = self.backend.world.colliders[handle].compute_aabb();
                    self.backend.world.broad_phase.set_aabb(
                        &self.backend.world.integration_parameters,
                        handle,
                        aabb,
                    );
                }
            }
            if let Some(h)=self.r2.as_mut().unwrap().hatch.as_mut(){h.prepare_queries(&mut self.backend)?;}
        }
        let _=self.prepare_r2_contact_budget(epoch)?;
        Ok(())
    }
    pub fn r2_owned_id(&self) -> Option<sop_core::city_identity::CityActorId> {
        self.r2
            .as_ref()
            .and_then(|r| r.owned.as_ref().map(|v| v.id))
    }
    pub fn prepare_r2_owned(
        &mut self,
        epoch: u64,
        id: sop_core::city_identity::CityActorId,
        car: &Car,
        matrix: [[f64; 4]; 4],
        original: &Car,
        original_matrix: [[f64; 4]; 4],
    ) -> Result<(), Error> {
        self.prepare_r2_owned_original(epoch,id,car,matrix,Some((original,original_matrix)))
    }
    fn validate_r2_owned_handback(&self,epoch:u64,id:sop_core::city_identity::CityActorId,car:&Car,matrix:[[f64;4];4])->Result<(),Error>{
        self.check_epoch(epoch)?;RigidPose::from_matrix(matrix)?;
        let r=self.r2.as_ref().ok_or(Error::ForeignSource)?;
        let old=r.owned.as_ref().ok_or(Error::ForeignSource)?;
        if r.pending||old.id!=id||!old.hatch.matches(car){return Err(Error::ForeignSource);}
        if old.hatch.legacy_import_pending(){old.hatch.validate_import_at(&self.backend,car,matrix)?;}
        else if car.physical.is_some()||old.birth.map_or_else(||car.external_motion.is_none_or(|m|m.owner!=epoch||m.sequence!=self.steps||m.wheel_count!=old.hatch.wheel_count()||!m.valid_wheels()),|b|!b.matches(id,car,matrix,epoch,self.steps)){return Err(Error::ForeignSource);}
        Ok(())
    }
    /// A real App exit has published this exact lease back to its provider.
    /// No slot pressure or missing/stale witness may orphan the current owner.
    pub fn handback_r2_owned(&mut self,epoch:u64,id:sop_core::city_identity::CityActorId,car:&Car,matrix:[[f64;4];4])->Result<bool,Error>{
        self.validate_r2_owned_handback(epoch,id,car,matrix)?;
        let r=self.r2.as_mut().unwrap();
        let Some(slot)=r.riders.vacancy()else{return Ok(false);};
        let old=r.owned.take().unwrap();
        r.riders.install(slot,super::ridden::Rider{id:old.id,bike:old.hatch,birth:old.birth});
        Ok(true)
    }
    pub fn prepare_r2_owned_original(&mut self,epoch:u64,id:sop_core::city_identity::CityActorId,car:&Car,matrix:[[f64;4];4],original:Option<(&Car,[[f64;4];4])>)->Result<(),Error>{
        self.prepare_r2_owned_original_with_previous(epoch,id,car,matrix,original,None)
    }
    /// A role exchange moves the same two linear controllers, never their bodies.
    /// The previous owner must still supply its actual current Car/readback.
    #[allow(clippy::too_many_arguments,reason="Borrowed exact old/new owners at the existing pre-solve boundary")]
    pub fn prepare_r2_owned_original_with_previous(&mut self,epoch:u64,id:sop_core::city_identity::CityActorId,car:&Car,matrix:[[f64;4];4],original:Option<(&Car,[[f64;4];4])>,previous:Option<(sop_core::city_identity::CityActorId,&Car,[[f64;4];4])>)->Result<(),Error>{
        self.check_epoch(epoch)?;
        if car.burnt==Some(true)&&!u32::try_from(epoch).is_ok_and(|epoch|car.source_burn_matches(epoch,sop_core::fire::Key::City(id))){return Err(Error::ForeignSource);}
        let r = self.r2.as_ref().ok_or(Error::ForeignSource)?;
        if r.proxies.snapshots().any(|p|p.key==actors::Key::Car(Some(id))) {return Err(Error::ForeignSource);}
        if r.pending {
            return Err(Error::ForeignSource);
        }
        if let Some(v)=r.riders.slots.iter().flatten().find(|v|v.id==id){
            if !v.bike.matches(car){return Err(Error::ForeignSource);}
            if v.bike.legacy_import_pending(){v.bike.validate_import_at(&self.backend,car,matrix)?;}
            else if car.physical.is_some()||v.birth.map_or_else(||car.external_motion.is_none_or(|m|m.owner!=epoch||m.sequence!=self.steps||m.wheel_count!=v.bike.wheel_count()||!m.valid_wheels()),|b|!b.matches(id,car,matrix,epoch,self.steps)){return Err(Error::ForeignSource);}
        }
        let changing = r.owned.as_ref().is_some_and(|v|v.id!=id);
        if changing {
            let (old_id,old_car,old_matrix)=previous.ok_or(Error::ForeignSource)?;
            self.validate_r2_owned_handback(epoch,old_id,old_car,old_matrix)?;
            if !r.riders.contains(id) { return Err(Error::ForeignSource); }
        } else if previous.is_some() { return Err(Error::ForeignSource); }
        if !changing&&r.owned.is_some(){self.validate_r2_owned_handback(epoch,id,car,matrix)?;}
        let original_body=r.hatch.as_ref().map(|h|Body{body:h.body(),collider:h.collider()});
        let next=[original.map(|(c,m)|source_support_footprint(c,m)).transpose()?,Some(source_support_footprint(car,matrix)?)];
        self.r2_primary_footprints=next;self.r2_primary_id=Some(id);
        self.prepare_pins_pair(None,None,next[0],next[1])?;
        if changing {
            let r=self.r2.as_mut().unwrap();
            // Reuse the next controlled car's occupied roster slot. Even a full
            // roster needs no extra slot, controller allocation or body teardown.
            let slot=r.riders.slots.iter().position(|v|v.as_ref().is_some_and(|v|v.id==id)).unwrap();
            let mut next=r.riders.slots[slot].take().unwrap();
            let old=r.owned.take().unwrap();
            r.riders.install(slot,super::ridden::Rider{id:old.id,bike:old.hatch,birth:old.birth});
            next.bike.player_adopted();
            r.owned=Some(OwnedVehicle{id,hatch:next.bike,birth:next.birth,last:None});
            let _=self.prepare_r2_contact_budget(epoch)?;
            return Ok(());
        }
        if self.r2.as_ref().unwrap().owned.is_some(){let _=self.prepare_r2_contact_budget(epoch)?;return Ok(());}
        RigidPose::from_matrix(matrix)?;
        let (mut hatch,birth) = if let Some((mut bike,birth))=self.r2.as_mut().unwrap().riders.take(id){bike.player_adopted();(bike,birth)}else{
            let controller=if car.requires_external_import(){super::owned::Controller::insert_stopped(&mut self.backend,car,matrix,epoch,Some(id),self.steps)?}else{super::owned::Controller::insert(&mut self.backend,car,matrix,self.steps)?};
            let birth=(!controller.legacy_import_pending()).then(||super::ridden::Birth::new(id,car,matrix,epoch,self.steps));
            (controller,birth)
        };
        // Both actual chassis must be query-visible on their very first frame,
        // before any controller ray or sole pipeline step. Use body×local pose,
        // never the potentially stale cached collider transform.
        for body in original_body.into_iter().chain(std::iter::once(Body {
                body: hatch.body(),
                collider: hatch.collider(),
            })) {
            let pose = *self.backend.world.bodies[body.body].position();
            let c = &mut self.backend.world.colliders[body.collider];
            c.set_position(pose * *c.position_wrt_parent().ok_or(Error::Backend)?);
            self.backend.world.broad_phase.set_aabb(
                &self.backend.world.integration_parameters,
                body.collider,
                c.compute_aabb(),
            );
        }
        if let Err(error) = hatch.prepare_queries(&mut self.backend) {
            self.backend.remove(Body {
                body: hatch.body(),
                collider: hatch.collider(),
            });
            return Err(error);
        }
        if car.requires_external_import()&&car.claim_external_stop(Some(id),epoch).is_err(){self.backend.remove(Body{body:hatch.body(),collider:hatch.collider()});return Err(Error::ForeignSource);}
        self.r2.as_mut().unwrap().owned = Some(OwnedVehicle {
            id,
            hatch,
            birth,
            last: None,
        });
        let _=self.prepare_r2_contact_budget(epoch)?;
        Ok(())
    }
    pub fn run_r2(
        &mut self,
        epoch: u64,
        car: &mut Car,
        controls: Option<Controls>,
        input: &Inputs,
        road: sop_core::vehicle::RoadConditions,
    ) -> Result<native_car::Step, Error> {
        self.run_r2_pair(epoch, car, controls, None, input, road)
            .map(|p| p.0)
    }
    /// Update both actual controllers, perform the ONE Scene step, then publish
    /// both readbacks. No logical Car copy or second legacy movement exists.
    pub fn run_r2_pair(
        &mut self,
        epoch: u64,
        car: &mut Car,
        controls: Option<Controls>,
        owned: Option<(
            sop_core::city_identity::CityActorId,
            &mut Car,
            Option<Controls>,
        )>,
        input: &Inputs,
        road: sop_core::vehicle::RoadConditions,
    ) -> Result<(native_car::Step, Option<native_car::Step>), Error> {
        self.run_r2_pair_ridden(epoch,car,controls,owned,input,road,&mut Vec::new())
    }
    #[allow(clippy::too_many_arguments,reason="Explicit same-Scene source owners, immutable preflight and borrowed full-ID roster")]
    pub fn run_r2_pair_ridden(
        &mut self,
        epoch: u64,
        car: &mut Car,
        controls: Option<Controls>,
        owned: Option<(
            sop_core::city_identity::CityActorId,
            &mut Car,
            Option<Controls>,
        )>,
        input: &Inputs,
        road: sop_core::vehicle::RoadConditions,
        ridden:&mut super::ridden::Inputs<'_>,
    ) -> Result<(native_car::Step, Option<native_car::Step>), Error> {
        let(a,b)=self.run_r2_frame(epoch,Some((car,controls)),owned,input,road,ridden)?;
        Ok((a.ok_or(Error::ForeignSource)?,b))
    }
    pub fn run_r2_without_original(&mut self,epoch:u64,owned:Option<(sop_core::city_identity::CityActorId,&mut Car,Option<Controls>)>,input:&Inputs,road:sop_core::vehicle::RoadConditions,ridden:&mut super::ridden::Inputs<'_>)->Result<Option<native_car::Step>,Error>{
        self.run_r2_frame(epoch,None,owned,input,road,ridden).map(|p|p.1)
    }
    /// Run before each solve. A detached prop never competes a second time,
    /// so its spin, fixing witness and knock all belong to one release.
    fn release_r2_fixings(
        &mut self,
        dynamic: &[Option<Dynamic>],
        mut midpoint: Option<&mut loose_effects::Effects>,
    ) -> Result<(), Error> {
        for (i, prop) in self.props.iter_mut().enumerate() {
            if prop.detached {
                continue;
            }
            let mut best = None;
            let bounds = self.backend.fixing_bounds(prop.body)?;
            for &(id, body, _, _, area) in dynamic.iter().flatten() {
                if !area.overlaps(bounds) {
                    continue;
                }
                let hit = match prop.source {
                    PropSource::Sign(..) => super::sign_posts::standing_contact(&self.backend, body, prop)?,
                    PropSource::Lamp(..) => super::lamp_posts::standing_contact(&self.backend, body, prop)?,
                    PropSource::Pole(..) => super::wire_poles::standing_contact(&self.backend, body, prop)?,
                    _ => self.backend.standing_contact(body, prop.body)
                        .map_err(|_| Error::BackendAt("standing prop witness"))?,
                };
                let Some(hit) = hit else { continue };
                let b = &self.backend.world.bodies[body.body];
                let velocity = match prop.source {
                    PropSource::Pole(..) | PropSource::Lamp(..) | PropSource::Sign(..) => b.linvel(),
                    _ => b.velocity_at_point(Vector::from_array(hit.point)),
                };
                let speed = velocity.dot(Vector::from_array(hit.normal)).max(0.);
                if speed > prop.tough() && best.as_ref().is_none_or(|(_, s, _, _)| speed > *s) {
                    best = Some((id, speed, hit, body));
                }
            }
            let Some((by, speed, hit, body)) = best else { continue };
            let backend::Contact { point, normal } = hit;
            match prop.source {
                PropSource::Sign(..) => super::sign_posts::detach(&mut self.backend, prop, body, speed, normal)?,
                PropSource::Lamp(..) => super::lamp_posts::detach(&mut self.backend, prop, body, speed, normal)?,
                PropSource::Pole(..) => super::wire_poles::detach(&mut self.backend, prop, body, speed, normal)?,
                _ => {
                    self.backend.detach(prop.body);
                    prop.detached = true;
                }
            }
            self.backend.car_spin(prop, speed)?;
            prop.heard_step = Some(self.steps + 1);
            prop.pending_fixing = Some((speed, hit));
            prop.pending_fixing_by = by;
            if let Some(row) = prop.row {
                self.knocks.push(Knock { row, speed, point, normal });
            }
            if let Some(loose) = midpoint.as_deref_mut() {
                loose.append_release(&self.backend, i, prop, self.steps + 1)?;
            }
        }
        super::benches::castor_grip(&mut self.backend, &self.props);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn run_r2_frame(&mut self,epoch:u64,mut original:Option<(&mut Car,Option<Controls>)>,mut owned:Option<(sop_core::city_identity::CityActorId,&mut Car,Option<Controls>)>,input:&Inputs,road:sop_core::vehicle::RoadConditions,ridden:&mut super::ridden::Inputs<'_>)->Result<(Option<native_car::Step>,Option<native_car::Step>),Error>{
        self.check_epoch(epoch)?;
        if self.fault || self.steps == u64::MAX {
            return Err(Error::BackendAt("prior world fault/step overflow"));
        }
        self.validate_r2_contact_budget(epoch)?;
        let before_step = self.steps;
        let mut partial_solve = false;
        let mut r = self.r2.take().ok_or(Error::ForeignSource)?;
        let result = (|| {
            if let Some((car,_))=original.as_ref()&&car.burnt==Some(true)&&!u32::try_from(epoch).is_ok_and(|epoch|car.source_burn_matches(epoch,sop_core::fire::Key::Original)){return Err(Error::ForeignSource);}
            if let Some((id,car,_))=owned.as_ref()&&car.burnt==Some(true)&&!u32::try_from(epoch).is_ok_and(|epoch|car.source_burn_matches(epoch,sop_core::fire::Key::City(*id))){return Err(Error::ForeignSource);}
            if self.trunks.as_ref().is_some_and(|t|t.pending_knocks()){return Err(Error::ForeignSource);}
            if r.visit.is_some_and(|p|p.crossing){return Err(Error::ForeignSource);}
            if r.visit.is_some_and(|p|p.checked!=self.steps){r.visit=None;}
            if r.pending
                || r.hatch.is_some()!=original.is_some()
                || original.as_ref().is_some_and(|(car,_)|car.external_motion.is_some_and(|s|s.owner!=epoch||s.sequence!=self.steps))
                || r.owned.as_ref().map(|v| v.id) != owned.as_ref().map(|v| v.0)
                || input.iter().any(|p|matches!(p.key,actors::Key::Car(Some(id)) if r.owned.as_ref().is_some_and(|v|v.id==id)||r.riders.contains(id)))
            {
                return Err(Error::ForeignSource);
            }
            if let Some((_,car,ctl))=owned.as_ref(){
                let controller=&r.owned.as_ref().unwrap().hatch;
                controller.validate_import(&self.backend,car)?;controller.validate_import_controls(*ctl)?;
            }
            // A transfer must not release one old solver before another real
            // controller rejects this frame. Extra validation is transfer-only.
            if r.owned.as_ref().is_some_and(|v|v.hatch.legacy_import_pending())||r.riders.slots.iter().flatten().any(|v|v.bike.legacy_import_pending()){
                for rider in r.riders.slots.iter().flatten(){
                    let source=ridden.iter().flatten().find(|p|p.vehicle.id()==rider.id).ok_or(Error::ForeignSource)?;
                    rider.bike.validate_import_at(&self.backend,&source.vehicle.car,source.matrix)?;
                    let controls=super::ridden::controls(&source.vehicle.car,source.intent)?;
                    rider.bike.validate_import_controls(controls)?;rider.bike.tire_targets(&source.vehicle.car,road,controls.is_some())?;
                }
            }
            let tires=original.as_ref().map(|(car,ctl)|r.hatch.as_ref().unwrap().source_tire_targets(car,road,ctl.is_some())?.player(car, input.driver_tune)).transpose()?;
            let other_tires = owned
                .as_ref()
                .map(|(_, source, ctl)| {
                    r.owned
                        .as_ref()
                        .unwrap()
                        .hatch
                        .tire_targets(source,road, ctl.is_some())?
                        .player(source, input.driver_tune)
                })
                .transpose()?;
            let chassis=r.hatch.as_ref().map(|h|Body{body:h.body(),collider:h.collider()});
            let peer = r.owned.as_ref().map(|v| Body {
                body: v.hatch.body(),
                collider: v.hatch.collider(),
            });
            let mut props =
                [super::prop_impacts::Motion::default(); NATIVE_R2_PROP_CAPACITY];
            let mut bound=chassis.map(|c|super::prop_impacts::Motion::sample(&self.backend,c).map(|m|m.bound(8.))).transpose()?.unwrap_or(8.);
            if let Some(p) = peer {
                bound = bound.max(super::prop_impacts::Motion::sample(&self.backend, p)?.bound(8.));
            }
            for (i, p) in self.props.iter().enumerate() {
                props[i] = super::prop_impacts::Motion::sample(&self.backend, p.body)?;
                bound = bound.max(props[i].bound(8.));
            }
            for p in ridden.iter().flatten(){let body=r.riders.bodies().find(|(id,_)|*id==p.vehicle.id()).ok_or(Error::ForeignSource)?.1;bound=bound.max(super::prop_impacts::Motion::sample(&self.backend,body)?.bound(8.));}
            // Native benches borrow paid rigid slots beyond the shared base.
            // Posts and boards use independent receipts.
            let semantic_props=self.props.iter().filter(|p|matches!(p.source,PropSource::Bin(_)|PropSource::Bench(..))).count();
            if let Some((car,_))=original.as_ref(){r.prop_effects.preflight(car,semantic_props*if owned.is_some(){2}else{1},bound*2.)?;}
            if let Some((_, c, _)) = owned.as_ref() {
                r.prop_effects
                    .preflight(c, semantic_props * 2, bound * 2.)?;
            }
            for p in ridden.iter().flatten(){r.npc_prop_effects.preflight(&p.vehicle.car,semantic_props,bound*2.)?;}
            if ridden.iter().flatten().count()>super::npc_prop_impacts::ACTORS{return Err(Error::Limit);}
            // The input and full-tick support leases are sealed once. Actor
            // proxies use velocities, including the corrected flight yaw.
            self.backend.begin_r2_tick();
            r.proxies.before(&mut self.backend, input)?;
            let before=original.as_ref().map(|(car,_)|[car.x,car.y]);
            let peer_before = owned.as_ref().map(|(_, c, _)| [c.x, c.y]);
            if let Some(h)=r.hatch.as_mut(){h.update_with_sources(&mut self.backend,original.as_ref().unwrap().1,tires.unwrap(),original.as_ref().unwrap().0,&self.chunks).map_err(|e|e.at("Hatch wheel update"))?;}
            if let Some((_,source,_))=owned.as_mut(){r.owned.as_mut().unwrap().hatch.commit_import(&self.backend,source)?;}
            if let Some((_, source, ctl)) = owned.as_ref() {
                r.owned.as_mut().unwrap().hatch.update(
                    &mut self.backend,
                    *ctl,
                    other_tires.unwrap(),
                    source,
                    &self.chunks,
                )?;
            }
            r.riders.update_with_sources(&mut self.backend,ridden,road,&self.chunks)?;
            if let(Some((car,_)),Some(body))=(original.as_mut(),chassis){self.shatter_shelters_body(car,None,body)?;}
            if let(Some((id,car,_)),Some(body))=(owned.as_mut(),peer){self.shatter_shelters_body(car,Some(*id),body)?;}
            for p in ridden.iter_mut().flatten(){let id=p.vehicle.id();let body=r.riders.bodies().find(|(actual,_)|*actual==id).ok_or(Error::ForeignSource)?.1;self.shatter_shelters_body(&mut p.vehicle.car,Some(id),body)?;}
            const {
                assert!(size_of::<Option<Dynamic>>()+size_of::<super::fences::Blows>()<=128+size_of::<backend::FixingBounds>());
                assert!(super::ridden::CAPACITY<=actors::CAPACITY);
            }
            let mut fence_a=super::fences::Blows::default();
            let mut fence_b=super::fences::Blows::default();
            let mut fence_riders=[super::fences::Blows::default();super::ridden::CAPACITY];
            if let(Some((car,_)),Some(body))=(original.as_mut(),chassis){fence_a=self.break_fences(car,body)?;}
            if let(Some((_,car,_)),Some(body))=(owned.as_mut(),peer){fence_b=self.break_fences(car,body)?;}
            for (slot,p) in ridden.iter_mut().flatten().enumerate(){
                let body=r.riders.bodies().find(|(actual,_)|*actual==p.vehicle.id()).ok_or(Error::ForeignSource)?.1;
                fence_riders[slot]=self.break_fences(&mut p.vehicle.car,body)?;
            }
            let am=chassis.map(|c|super::prop_impacts::Motion::sample(&self.backend,c)).transpose()?;
            let bm = peer
                .map(|p| super::prop_impacts::Motion::sample(&self.backend, p))
                .transpose()?;
            let a_motion=chassis.map(|c|{let b=&self.backend.world.bodies[c.body];(b.linvel(),b.angvel())});
            let peer_motion = peer.map(|p| {
                let b = &self.backend.world.bodies[p.body];
                (b.linvel(), b.angvel())
            });
            let mut dynamic:[Option<Dynamic>;actors::CAPACITY+2]=[None;actors::CAPACITY+2];
            let mut n=0;
            if let Some((car,_))=original.as_ref(){dynamic[n]=Some((None,chassis.unwrap(),am.unwrap(),car.mass(),self.backend.fixing_bounds(chassis.unwrap())?));n+=1;}
            if let Some((id,c,_))=owned.as_ref(){dynamic[n]=Some((Some(*id),peer.unwrap(),bm.unwrap(),c.mass(),self.backend.fixing_bounds(peer.unwrap())?));n+=1;}
            for (id,body) in r.riders.bodies(){dynamic[n]=Some((Some(id),body,super::prop_impacts::Motion::sample(&self.backend,body)?,ridden.iter().flatten().find(|p|p.vehicle.id()==id).ok_or(Error::ForeignSource)?.vehicle.car.mass(),self.backend.fixing_bounds(body)?));n+=1;}
            dynamic[..n].sort_unstable_by_key(|v|v.as_ref().unwrap().0.map_or(0,|id|id.encoded()));
            self.knocks.clear();
            self.release_r2_fixings(&dynamic[..n], None)?;
            r.loose.begin(&self.backend,&self.props,self.steps+1)?;
            let foot=r.proxies.walking_body().map(|body| {
                super::prop_impacts::Motion::sample(&self.backend,body)
                    .map(|motion|(body,motion,self.backend.world.bodies[body.body].translation()))
            }).transpose()?;
            if self.backend.split.is_some() {
                self.backend.step_with_sources(&self.chunks);
                partial_solve = true;
                self.backend.save_first_half(self.steps + 1, chassis.map(|b| b.body),
                    r.owned.as_ref().map(|v| (v.id, v.hatch.body())))?;
                // Refresh the wheel rays with the same controls. Imports,
                // external input impulses and gameplay receipts remain single.
                if let Some((car, ctl)) = original.as_ref() {
                    r.hatch.as_mut().unwrap().update_with_sources(
                        &mut self.backend, *ctl, tires.unwrap(), car, &self.chunks)?;
                }
                if let Some((_, car, ctl)) = owned.as_ref() {
                    r.owned.as_mut().unwrap().hatch.update(
                        &mut self.backend, *ctl, other_tires.unwrap(), car, &self.chunks)?;
                }
                r.riders.update_with_sources(&mut self.backend, ridden, road, &self.chunks)?;
                r.contact_budget.admit_midpoint(&self.backend)?;
                // The first half may have reached a standing fixing. Test it
                // before the second solve can absorb the incoming velocity.
                // Keep the original motion samples for full-tick receipts.
                for row in dynamic[..n].iter_mut().flatten() {
                    row.4 = self.backend.fixing_bounds(row.1)?;
                }
                self.release_r2_fixings(&dynamic[..n], Some(&mut r.loose))?;
            }
            self.backend.step_with_sources(&self.chunks);
            r.sweep.read(&self.backend,foot,&mut self.props,&props,&mut r.loose,self.steps+1)?;
            r.proxies.restore_frozen_sources(&mut self.backend)?;
            self.steps += 1;
            if !self.backend.finite() {
                return Err(Error::BackendAt("nonfinite solved world"));
            }
            for i in 0..n{let (source,body,motion,car_mass,_)=dynamic[i].unwrap();
                // Presolve motion, not post-solve velocity, owns impact evidence.
                let (v,w)=motion.components();let pairs=r.proxies.after_from(&self.backend,source,body.collider,v,w,car_mass).map_err(|e|e.at("actor contact readback"))?;
                for peer in dynamic.iter().take(n).skip(i+1).flatten(){if !pairs.may_contain(peer.1.collider){continue;}r.proxies.dynamic_pair_from(&self.backend,source,peer.0.ok_or(Error::ForeignSource)?,body,peer.1,motion,peer.2,peer.3)?;}
            }
            if r.proxies.contacts().any(|c|!r.contact_budget.contains(c.source,c.key)){return Err(Error::BackendAt("unreserved sparse contact pair"));}
            r.riders.publish(&self.backend,ridden,epoch)?;
            if let Some((_, c, _)) = owned.as_mut() {
                let v = r.owned.as_mut().unwrap();
                v.hatch.publish(&self.backend, epoch, c)?;
                c.finish_external_stop(Some(v.id),epoch).map_err(|_|Error::ForeignSource)?;
                v.birth=None;
                v.last = Some(readback(c)?);
            }
            if let Some((car,_))=original.as_mut(){r.hatch.as_mut().unwrap().publish(&self.backend,epoch,car).map_err(|e|e.at("Hatch readback"))?;r.last=Some(readback(car)?);}
            r.last_step=Some(self.steps);
            r.pending = true;
            r.prop_effects.begin();
            r.npc_prop_effects.begin(epoch,self.steps);
            if let Some(t) = self.trunks.as_mut() {
                t.begin();
            }
            let a=if let Some((car,controls))=original.as_mut(){
                let(v,w)=a_motion.unwrap();
                Some(self.finish_r2_body(r.hatch.as_mut().unwrap().take_landing(),&mut r.prop_effects,&mut r.loose,None,car,*controls,before.unwrap(),chassis.unwrap(),am.unwrap(),&props,v,w,fence_a)?)
            }else{None};
            let other = if let Some((id, c, ctl)) = owned.as_mut() {
                let (v, w) = peer_motion.unwrap();
                Some(self.finish_r2_body(
                    r.owned.as_mut().unwrap().hatch.take_landing(),
                    &mut r.prop_effects,
                    &mut r.loose,
                    Some(*id),
                    c,
                    *ctl,
                    peer_before.unwrap(),
                    peer.unwrap(),
                    bm.unwrap(),
                    &props,
                    v,
                    w,
                    fence_b,
                )?)
            } else {
                None
            };
            for (slot,p) in ridden.iter_mut().flatten().enumerate(){
                let id=p.vehicle.id();let (_,body,am,_,_)=dynamic[..n].iter().flatten().find(|v|v.0==Some(id)).copied().ok_or(Error::ForeignSource)?;
                let mut prop_wall=None;
                let mut board_wall:Option<motion::Impact>=None;
                let pairs=self.backend.contact_candidates(body.collider);
                for(i,prop)in self.props.iter_mut().enumerate(){
                    // A broken fixing can own an event even without a solver impulse.
                    if prop.pending_fixing.is_none()&&!pairs.may_contain(prop.body.collider){continue;}
                    if r.loose.released_contact(&self.backend,prop,Some(id),&mut p.vehicle.car,body,am,props[i])? { continue; }
                    if matches!(prop.source,PropSource::Sign(..)){if let Some(hit)=super::sign_posts::contact(&mut self.backend,&mut self.sign_events,prop,Some(id),&mut p.vehicle.car,body,am,props[i],self.steps)?&&board_wall.is_none_or(|old|hit.speed>old.speed){board_wall=Some(hit);}}else if matches!(prop.source,PropSource::Lamp(..)){if let Some(hit)=super::lamp_posts::contact(&mut self.backend,&mut self.lamp_events,prop,Some(id),&mut p.vehicle.car,body,am,props[i],self.steps)?&&board_wall.is_none_or(|old|hit.speed>old.speed){board_wall=Some(hit);}}else if matches!(prop.source,PropSource::Pole(..)){if let Some(hit)=super::wire_poles::contact(&mut self.backend,&mut self.pole_events,prop,Some(id),&mut p.vehicle.car,body,am,props[i],self.steps)?&&board_wall.is_none_or(|old|hit.speed>old.speed){board_wall=Some(hit);}}else if matches!(prop.source,PropSource::Board(_)){
                        if let Some(hit)=super::boards::contact(&mut self.backend,&mut self.board_events,prop,Some(id),&mut p.vehicle.car,body,am,props[i],self.steps)?
                            && board_wall.is_none_or(|old|hit.speed>old.speed){board_wall=Some(hit);}
                    }else if let Some(k)=r.npc_prop_effects.contact(&mut self.backend,prop,id,&mut p.vehicle.car,body,am,props[i],self.steps,&mut prop_wall)?{self.knocks.push(k);}
                }
                let landing=r.riders.slots.iter_mut().flatten().find(|v|v.id==id).ok_or(Error::ForeignSource)?.bike.take_landing();
                let(v,w)=am.components();
                let source_damage_before=p.vehicle.car.damage;
                let(world_wall,landing)=self.solved_world_impacts(&mut p.vehicle.car,Some(id),body,pairs,v,w,landing,board_wall,false)?;
                let landing=apply_landing(&mut p.vehicle.car,landing)?;
                let prop_wins=prop_wall.is_some_and(|p|world_wall.is_none_or(|w|p.contact.closing_speed>=w.speed));
                let world_wall=if prop_wins{r.npc_prop_effects.finish_car(slot,&mut p.vehicle.car,prop_wall)?;None}else{world_wall};
                let car=&mut p.vehicle.car;let before=source_damage_before;
                let tough=match car.kind(){sop_core::driving::VehicleKind::FourWheel(_)=>car.four_wheel().ok_or(Error::Invalid)?.toughness,sop_core::driving::VehicleKind::TwoWheel(k)=>sop_core::two_wheel::profile(k).spec().toughness};
                let damage=world_wall.map_or(0.,|w|if w.kind==motion::ImpactKind::Post{0.}else{(w.speed-tough).max(0.)*impact_scale(car)});
                if let Some(t)=self.trunks.as_mut(){t.finish(world_wall,true,damage);}
                if let Some(hit)=world_wall&&hit.kind!=motion::ImpactKind::Post{car.damage+=damage;car.knock_dent(hit.x,hit.y,hit.speed,None).map_err(|_|Error::Invalid)?;}
                let world_wall=fence_riders[slot].apply(car,world_wall);
                r.npc_prop_effects.intrinsic(slot,id,[landing,world_wall],before,car.damage)?;
            }
            self.advance_tree_falls()?;
            r.npc_prop_effects.finish();
            r.loose.rails(&self.backend,&r.proxies,&mut self.props,&props)?;
            // The spill listener consumes gameplay RNG, so even simultaneous
            // landings must follow Source launch order, not the storage slots.
            // Post-solve detachments first participate on the following step.
            for i in r.loose.release_order() {
                let prop = &mut self.props[i];
                if let Some(hit) = super::benches::landing(&self.backend, prop, props[i])
                    .map_err(|e| e.at("furniture landing"))? {
                    r.prop_effects.furniture_landing(&self.backend, prop, hit, self.steps)?;
                }
            }
            for(i,prop)in self.props.iter_mut().enumerate(){super::wire_poles::landing(&self.backend,&mut self.pole_events,prop,props[i],self.steps)?;}
            for(i,prop)in self.props.iter_mut().enumerate(){super::lamp_posts::landing(&self.backend,&mut self.lamp_events,prop,props[i],self.steps)?;super::sign_posts::landing(&self.backend,&mut self.sign_events,prop,props[i],self.steps)?;}
            for (p,&motion) in self.props.iter_mut().zip(&props){
                super::boards::landing(&self.backend,&mut self.board_events,p,motion,self.steps)?;
            }
            r.loose.apart(&self.backend,&mut self.props,&props)?;
            r.prop_effects.finish();
            Ok((a, other))
        })();
        // Outside a tick the public controller contract and cold scratch
        // preparation always see the standard city timestep, even on failure.
        if self.backend.split.is_some() { self.backend.world.integration_parameters.dt = DT; }
        if result.is_err() && (partial_solve || self.steps != before_step) {
            self.fault = true;
        }
        self.r2 = Some(r);
        if result.is_ok() {
            self.refresh_poses()?;
        }
        result
    }
    #[allow(clippy::too_many_arguments)]
    fn finish_r2_body(
        &mut self,
        vehicle_landing: Option<sop_core::physical::Landing>,
        effects: &mut super::prop_impacts::Effects,
        loose: &mut super::loose_effects::Effects,
        source: Option<sop_core::city_identity::CityActorId>,
        car: &mut Car,
        controls: Option<Controls>,
        before: [f64; 2],
        chassis: Body,
        am: super::prop_impacts::Motion,
        props: &[super::prop_impacts::Motion; NATIVE_R2_PROP_CAPACITY],
        velocity: Vector,
        omega: Vector,
        fence:super::fences::Blows,
    ) -> Result<native_car::Step, Error> {
        let mut wall: Option<motion::Impact> = None;
        let pairs=self.backend.contact_candidates(chassis.collider);
        for (i, prop) in self.props.iter_mut().enumerate() {
            if prop.pending_fixing.is_none()&&!pairs.may_contain(prop.body.collider){continue;}
            if loose.released_contact(&self.backend,prop,source,car,chassis,am,props[i])? { continue; }
            if matches!(prop.source,PropSource::Sign(..)){if let Some(hit)=super::sign_posts::contact(&mut self.backend,&mut self.sign_events,prop,source,car,chassis,am,props[i],self.steps)?&&wall.is_none_or(|old|hit.speed>old.speed){wall=Some(hit);}continue;}
            if matches!(prop.source,PropSource::Lamp(..)){if let Some(hit)=super::lamp_posts::contact(&mut self.backend,&mut self.lamp_events,prop,source,car,chassis,am,props[i],self.steps)?&&wall.is_none_or(|old|hit.speed>old.speed){wall=Some(hit);}continue;}
            if matches!(prop.source,PropSource::Pole(..)){if let Some(hit)=super::wire_poles::contact(&mut self.backend,&mut self.pole_events,prop,source,car,chassis,am,props[i],self.steps)?&&wall.is_none_or(|old|hit.speed>old.speed){wall=Some(hit);}continue;}
            if matches!(prop.source,PropSource::Board(_)){
                if let Some(hit)=super::boards::contact(&mut self.backend,&mut self.board_events,prop,source,car,chassis,am,props[i],self.steps)?
                    && wall.is_none_or(|old|hit.speed>old.speed){wall=Some(hit);}
                continue;
            }
            let (hit, knock) = effects.contact_owned(
                &mut self.backend,
                prop,
                source,
                car,
                chassis,
                am,
                props[i],
                self.steps,
            )?;
            if let Some(k) = knock {
                self.knocks.push(k);
            }
            if let Some(hit) = hit
                && wall.is_none_or(|old| hit.speed > old.speed)
            {
                wall = Some(hit);
            }
        }
        let (wall,landing)=self.solved_world_impacts(car,source,chassis,pairs,velocity,omega,vehicle_landing,wall,controls.is_some())?;
        let toughness = match car.kind(){sop_core::driving::VehicleKind::FourWheel(_)=>car.four_wheel().ok_or(Error::Invalid)?.toughness,sop_core::driving::VehicleKind::TwoWheel(k)=>sop_core::two_wheel::profile(k).spec().toughness};
        let wall_damage = wall.map_or(0., |hit| if hit.kind==motion::ImpactKind::Post{0.}else{(hit.speed - toughness).max(0.) * impact_scale(car)});
        if let Some(trunks) = self.trunks.as_mut() {
            trunks.finish(wall, controls.is_some(), wall_damage);
        }
        if car.two_wheel().is_some() && (wall_damage > 0. || landing.is_some()) {
            tracing::debug!(target: "sop_physics::cycle_contact",
                epoch=self.epoch, step=self.steps, ?source, wall_damage,
                landing_damage=landing.map_or(0., |l| l.speed * 2. * impact_scale(car)),
                "cycle impact damage");
        }
        let landing = apply_landing(car, landing)?;
        let physical_wall=wall;
        let wall=fence.apply(car,wall);
        let collisions = u64::from(wall.is_some());
        let impact = wall
            .iter()
            .chain(landing.iter())
            .map(|r| r.speed)
            .fold(0., f64::max);
        if let Some(hit) = physical_wall && hit.kind!=motion::ImpactKind::Post {
            car.damage += wall_damage;
            car.knock_dent(hit.x, hit.y, hit.speed, None)
                .map_err(|_| Error::Invalid)?;
        }
        let notices = if controls.is_some() {
            [landing, wall]
        } else {
            [None; 2]
        };
        Ok(native_car::Step {
            distance: if controls.is_some() {
                (car.x - before[0]).hypot(car.y - before[1])
            } else {
                0.
            },
            collisions,
            fall:car.two_wheel().and_then(|s|s.fell),
            impact,
            impacts: native_car::Impacts::from_records(notices).map_err(|_| Error::Backend)?,
        })
    }
    pub fn r2_contacts(&self) -> impl Iterator<Item = &actors::Contact> {
        self.r2.iter().flat_map(|r| r.proxies.contacts())
    }
    pub fn r2_tram_overlap(&self,epoch:u32,id:sop_core::trams::TramId,source:Option<sop_core::city_identity::CityActorId>)->Option<sop_core::driving::body_contact::Contact>{
        let r=self.r2.as_ref()?;
        if !r.pending || u64::from(epoch)!=self.epoch {return None;}
        let collider=match source {
            None=>r.hatch.as_ref()?.collider(),
            Some(key)=>r.owned.as_ref().filter(|v|v.id==key).map(|v|v.hatch.collider())
                .or_else(||r.riders.bodies().find(|(k,_)|*k==key).map(|(_,b)|b.collider))?,
        };
        r.proxies.tram_overlap(&self.backend,collider,epoch,id)
    }
    pub fn r2_tram_covers(&self,epoch:u32,id:sop_core::trams::TramId,roots:[[f64;2];3],velocity:[f64;2])->bool{
        self.r2.as_ref().is_some_and(|r|r.pending&&u64::from(epoch)==self.epoch&&
            r.proxies.snapshots().filter_map(|s|if let actors::Key::Tram(key)=s.key{(key.epoch()==epoch&&key.id()==id&&
                (s.matrix[3][0]-roots[key.part()][0]).abs()<1e-8&&(-s.matrix[3][2]-roots[key.part()][1]).abs()<1e-8&&
                (s.velocity[0]-velocity[0]).abs()<1e-8&&(-s.velocity[2]-velocity[1]).abs()<1e-8).then_some(1u8<<key.part())}else{None}).fold(0,|mask,part|mask|part)==7)
    }
    /// Source's later explicit shove is a velocity policy, not another contact
    /// impulse/solve. Update the SAME real body and its already-published stamp;
    /// wheel, controller and fixed-clock phases are never repeated.
    pub fn r2_tram_shove(&mut self,source:Option<sop_core::city_identity::CityActorId>,car:&mut Car,right:[f64;2])->Result<(),Error>{
        let r=self.r2.as_mut().ok_or(Error::ForeignSource)?;
        let motion=car.external_motion.ok_or(Error::ForeignSource)?;
        if !r.pending||r.last_step!=Some(motion.sequence)||motion.owner!=self.epoch
            ||right.into_iter().any(|v|!v.is_finite())||(right[0].hypot(right[1])-1.).abs()>1e-8{return Err(Error::ForeignSource);}
        let body=match source{None=>r.hatch.as_ref().map(|h|h.body()),Some(id)=>r.owned.as_ref().filter(|v|v.id==id).map(|v|v.hatch.body()).or_else(||r.riders.bodies().find(|(key,_)|*key==id).map(|(_,b)|b.body))}.ok_or(Error::ForeignSource)?;
        let amount=1.2-(car.vx*right[0]+car.vy*right[1]);
        if amount>0.{
            let delta=[right[0]*amount,right[1]*amount];let rigid=&mut self.backend.world.bodies[body];
            rigid.set_linvel(rigid.linvel()+Vector::new(delta[0],0.,-delta[1]),true);
            car.vx+=delta[0];car.vy+=delta[1];
            let m=car.external_motion.as_mut().unwrap();m.linear_velocity[0]+=delta[0];m.linear_velocity[1]+=delta[1];m.sleeping=false;
            match source{None=>r.last=Some(readback(car)?),Some(id)=>if let Some(v)=r.owned.as_mut().filter(|v|v.id==id){v.last=Some(readback(car)?);}}
        }Ok(())
    }
    pub fn take_r2_prop_impacts(
        &mut self,
        epoch: u64,
    ) -> Result<super::prop_impacts::Batch, Error> {
        self.check_epoch(epoch)?;
        let r = self.r2.as_mut().ok_or(Error::ForeignSource)?;
        if !r.pending {
            return Err(Error::ForeignSource);
        }
        r.prop_effects
            .take_owned(epoch, self.steps, r.owned.as_ref().map(|v| v.id))
    }
    pub fn take_r2_npc_prop_impacts(&mut self,epoch:u64)->Result<super::npc_prop_impacts::Batch,Error>{
        self.check_epoch(epoch)?;let r=self.r2.as_mut().ok_or(Error::ForeignSource)?;
        if !r.pending{return Err(Error::ForeignSource);}r.npc_prop_effects.take(epoch,self.steps)
    }
    pub fn acknowledge_r2(&mut self, epoch: u64) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        let r = self.r2.as_mut().ok_or(Error::ForeignSource)?;
        if !r.pending || r.prop_effects.pending() {
            return Err(Error::ForeignSource);
        }
        if r.npc_prop_effects.pending(){r.npc_prop_effects.acknowledge_empty()?;}
        r.proxies.acknowledge();
        r.pending = false;
        Ok(())
    }
}

impl Scene {
    /// Return one real far local body to the existing Source solver. Unsupported
    /// prop/tree/step/roof support retains the finite body and its actual pins.
    pub fn return_police_to_legacy(
        &mut self,
        epoch: u64,
        id: sop_core::city_identity::CityActorId,
        car: &mut Car,
        ground: &impl sop_core::play::Ground,
    ) -> Result<bool, Error> {
        self.check_epoch(epoch)?;
        let Some(r) = &self.r2 else {
            return Ok(false);
        };
        if r.pending {
            return Err(Error::ForeignSource);
        }
        let Some(slot) = r.riders.slots.iter().flatten().find(|r| r.id == id) else {
            return Ok(false);
        };
        let super::owned::Controller::FourWheel(h) = &slot.bike else {
            return Err(Error::ForeignSource);
        };
        if h.import_pending() {
            return Ok(false);
        }
        if car.external_motion.is_none_or(|m| {
            m.owner != epoch || m.sequence != self.steps || m.wheel_count != 4 || !m.valid_wheels()
        }) {
            return Err(Error::ForeignSource);
        }
        let Some(mut prepared) = h.prepare_legacy_return(&self.backend, car, ground, |handle| {
            self.chunks.iter().any(|c| c.colliders.contains(&handle))
        })?
        else {
            return Ok(false);
        };
        let (old,_) = self
            .r2
            .as_mut()
            .unwrap()
            .riders
            .take(id)
            .ok_or(Error::ForeignSource)?;
        self.backend.remove(Body {
            body: old.body(),
            collider: old.collider(),
        });
        car.external_motion = None;
        prepared.publish_handoff(car);
        car.physical = Some(prepared);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scripted_foot_checks_actual_scene_fault_credit_and_original_ownership() {
        let map=Arc::new(MapIndex::decode(br#"{"format":2,"area":"scripted-foot-resource-fixture","built":"primitive","size":[250,250],"origin":[0,0],"tile":250,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":250}}"#).unwrap());
        let assets=Arc::new(bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
        let limits=Limits{chunks:NATIVE_R2_SOURCE_CHUNKS,props:NATIVE_R2_PROP_CAPACITY,shape_bytes:NATIVE_R2_SHAPE_BYTES,..Limits::default()};
        let mut scene=Scene::new_with_memory_profile(1,map,assets,limits,SceneMemoryProfile::NativeFullCityCache49).unwrap();
        scene.configure_r2_budget().unwrap();
        assert_eq!(scene.limits.colliders,457);
        let billed = |colliders| records_capacity_bytes(Limits { colliders, ..limits });
        assert_eq!(billed(128), billed(457));
        assert!(billed(458) > billed(457));
        assert_eq!(scene.scripted_foot_invariants(false,false).unwrap_err().0,"r2.active");
        assert_eq!(scene.scripted_initial_foot_invariants(),Ok(()));
        scene.fault=true;
        assert_eq!(scene.scripted_initial_foot_invariants().unwrap_err().0,"scene.fault");
        scene.fault=false;
        scene.steps=1;
        assert_eq!(scene.scripted_initial_foot_invariants().unwrap_err().0,"r2.initial_scene_steps");
        scene.steps=0;
        scene.prepare_r2_original(1,None,&Inputs::default()).unwrap();
        assert_eq!(scene.scripted_initial_foot_invariants().unwrap_err().0,"r2.initial_authority");
        assert_eq!(scene.scripted_foot_invariants(false,false),Ok(()));
        assert_eq!(scene.scripted_foot_invariants(true,false).unwrap_err().0,"r2.original_present");
        scene.fault=true;
        assert_eq!(scene.scripted_foot_invariants(false,false).unwrap_err().0,"scene.fault");
        scene.fault=false;
        scene.limits.shape_bytes-=1;
        assert_eq!(scene.scripted_foot_invariants(false,false).unwrap_err().0,"scene.shape_limit");
        scene.limits.shape_bytes+=1;
        scene.r2.as_mut().unwrap().pending=true;
        assert_eq!(scene.scripted_foot_invariants(false,false),Ok(()),"Source continuation is a legitimate hold, not a fault");
        assert_eq!(scene.steps(),0,"checks do not advance the real Scene");
    }
    #[test]
    fn r2_required_static_sources_use_the_same_prepaid_collider_arena() {
        let r1 = Limits::default();
        let r2 = Limits {
            colliders: STATIC_COLLIDERS,
            ..r1
        };
        let bodies = r1.props + 1 + actors::PROXY_CAPACITY + 2;
        assert_eq!(r1.colliders, 64);
        assert_eq!(bodies, 3511);
        assert_eq!(bodies + r2.colliders, 3639);
        assert_eq!((bodies + r1.colliders).next_power_of_two(), 4096);
        assert_eq!((bodies + r2.colliders).next_power_of_two(), 4096);
        assert_eq!(records_capacity_bytes(r1), records_capacity_bytes(r2));
        // Actual R33 receipt1796337260366-21996: all five sources are required;
        // none of these genuine static owners may be dropped to make room.
        let required = [9, 6, 10, 10, 9].into_iter().sum::<usize>() + 16 + 5;
        assert_eq!(required, 65);
        assert!(required > r1.colliders && required <= r2.colliders);
        let index = Arc::new(MapIndex::decode(br#"{"format":2,"area":"r2-static-budget","built":"primitive","size":[250,250],"origin":[0,0],"tile":250,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":250}}"#).unwrap());
        let model = Arc::new(
            sop_world::models::furniture_bins::PreparedBins::prepare().unwrap(),
        );
        let assets = Arc::new(bins::Assets::prepare(model).unwrap());
        assert!(
            matches!(Scene::new(1, index.clone(), assets.clone(), r2), Err(Error::Limit)),
            "ordinary R1 construction retains its64 guard"
        );
        let mut scene = Scene::new(1, index, assets, r1).unwrap();
        assert_eq!(scene.status().static_collider_limit, 64);
        scene.configure_r2_budget().unwrap();
        assert_eq!(scene.status().static_collider_limit, STATIC_COLLIDERS);
        assert_eq!(scene.steps(), 0);
        assert!(
            scene.r2.is_none(),
            "budget promotion neither creates nor advances a body"
        );
        eprintln!("R33 static admission: required={required} logical={} bodies={bodies} body+static={} arena=4096 records={}", scene.limits.colliders, bodies + scene.limits.colliders, records_capacity_bytes(scene.limits));
    }
    #[test]
    fn full_proxy_capacity_and_real_western_headroom_stay_inside_existing_scene() {
        let records = records_capacity_bytes(Limits::default());
        eprintln!("R2 production inline={} proxies_inline={} contact={} contact_heap={} scene_inline={}",size_of::<R2>(),size_of::<Proxies>(),size_of::<Option<actors::Contact>>(),Proxies::heap_capacity_bytes(),size_of::<Scene>());

        let bike = size_of::<super::super::bike::Bike>();
        let four = size_of::<super::super::hatch::Hatch>();
        let controller = size_of::<super::super::owned::Controller>();
        eprintln!("Source wheel cache={} option={} Handoff={} exact_same_record_quote={records}/{}",size_of::<super::super::wheel_damage::Cache>(),size_of::<Option<super::super::wheel_damage::Cache>>(),size_of::<sop_core::physical::Handoff>(),super::super::R2_OWNER_RECORD_BYTES);
        let roster_delta = super::super::ridden::CAPACITY * controller.saturating_sub(bike);
        eprintln!("Sedan final BikeInline={bike} FourWheelInline={four} ControllerInline={controller} charged_records={records} inline_roster_delta={roster_delta} intrinsic_record={}",size_of::<super::super::npc_prop_impacts::Intrinsic>());
        let npc_controller = size_of::<super::super::bike::Bike>() + 4*size_of::<rapier3d_f64::control::Wheel>() + 8*size_of::<rapier3d_f64::math::Vector>();
        let actor_pairs=(actors::CAPACITY+2)*(actors::CAPACITY+1)/2;
        let proposed=records;
        eprintln!("Ridden preflight BikeInline={} Wheel={} Vector={} per_controller={npc_controller} actor_pairs={actor_pairs} conservative_records={proposed}",size_of::<super::super::bike::Bike>(),size_of::<rapier3d_f64::control::Wheel>(),size_of::<rapier3d_f64::math::Vector>());
        assert!(records < super::super::R2_OWNER_RECORD_BYTES);
        let aggregate=records+139*105+size_of::<Scene>().max(64*1024)+128*1024+Scene::step_record_capacity_bytes()+Scene::board_record_capacity_bytes()+Scene::shelter_record_capacity_bytes()+Scene::bench_record_capacity_bytes(Limits::default());
        eprintln!("Actual Prague aggregate owner reservation={aggregate}/{} fixed_scene_inline={} key={} proxy_slots={} road_dynamic_slots={} solver_pairs={} host_pairs={}",super::super::R2_OWNER_RECORD_BYTES,size_of::<Scene>(),size_of::<actors::Key>(),actors::PROXY_CAPACITY,actors::CAPACITY,actors::contact_capacity::SOLVER_PAIRS,actors::contact_capacity::HOST_CAR_PAIRS);
        assert!(aggregate<=super::super::R2_OWNER_RECORD_BYTES);
        // The driver supplies eight f64 tuning controls alongside the boxed snapshot bank.
        assert_eq!(size_of::<sop_core::vehicle::DriverTune>(), 8 * size_of::<f64>());
        assert!(size_of::<Inputs>() <= 64 + size_of::<sop_core::vehicle::DriverTune>());
        const {
            assert!(65_990_496 + SHAPE_CAPACITY_BYTES <= 64 * 1024 * 1024);
        }
        use rapier3d_f64::parry::shape::{Capsule, Cuboid, RoundCuboid};
        assert!(std::mem::size_of::<RoundCuboid>() + 2 * std::mem::size_of::<usize>() <= 128);
        assert!(std::mem::size_of::<Cuboid>() + 2 * std::mem::size_of::<usize>() <= 128);
        assert!(std::mem::size_of::<Capsule>() + 2 * std::mem::size_of::<usize>() <= 128);
        eprintln!(
            "R2 full known record capacity={records} primitive shape capacity={SHAPE_CAPACITY_BYTES}; prior complete Western shape=65990496 combined={}",
            65_990_496 + SHAPE_CAPACITY_BYTES
        );
    }
}

#[cfg(test)]
#[path = "r2/owned_tests.rs"]
mod owned_tests;

/// Linear proof that the acknowledged Scene removed this same sleeping chassis.
/// Its actual model pose survives logical storage and later re-materialization.
pub struct ParkedHandback{ id:sop_core::city_identity::CityActorId,epoch:u64,sequence:u64,pose:sop_core::presentation::Transform }
impl ParkedHandback{
    pub fn id(&self)->sop_core::city_identity::CityActorId{self.id}
    pub fn epoch(&self)->u64{self.epoch}
    pub fn sequence(&self)->u64{self.sequence}
    pub fn pose(&self)->sop_core::presentation::Transform{self.pose}
}
impl Scene{
    pub fn parked_handback_ready(&self,epoch:u64,vehicle:&sop_core::traffic::CityVehicle)->Result<bool,Error>{
        self.check_epoch(epoch)?;
        let Some(r)=&self.r2 else{return Ok(false);};
        if r.pending||r.last_step!=Some(self.steps)||r.prop_effects.pending()||r.npc_prop_effects.pending(){return Ok(false);}
        let Some(slot)=r.riders.slots.iter().flatten().find(|r|r.id==vehicle.id())else{return Ok(false);};
        if slot.birth.is_some()||slot.bike.pending_landing()||!slot.bike.matches(&vehicle.car)||!vehicle.source_parked_origin(){return Ok(false);}
        let c=&vehicle.car;let Some(m)=c.external_motion else{return Ok(false);};
        if m.owner!=epoch||m.sequence!=self.steps||!m.sleeping||!m.valid_wheels()||m.wheel_count!=slot.bike.wheel_count()||m.linear_velocity!=[0.;3]||m.angular_velocity!=[0.;3]{return Ok(false);}
        let body=&self.backend.world.bodies[slot.bike.body()];
        if !body.is_sleeping()||body.linvel()!=rapier3d_f64::math::Vector::ZERO||body.angvel()!=rapier3d_f64::math::Vector::ZERO{return Ok(false);}
        let matrix=glam::DMat4::from_rotation_translation(glam::DQuat::from_array(body.rotation().to_array()),glam::DVec3::from_array(body.translation().to_array()));
        let map=|v:glam::DVec4|[v.x,-v.z,v.y];
        if c.origin!=map(matrix.w_axis)||c.axes!=[map(matrix.x_axis),map(-matrix.z_axis),map(matrix.y_axis)]{return Err(Error::ForeignSource);}
        Ok(true)
    }
    pub fn handback_r2_parked(&mut self,epoch:u64,vehicle:&sop_core::traffic::CityVehicle)->Result<ParkedHandback,Error>{
        if !self.parked_handback_ready(epoch,vehicle)?{return Err(Error::ForeignSource);}
        let id=vehicle.id();let pose=sop_core::presentation::Transform{origin:vehicle.car.origin,axes:vehicle.car.axes};
        let (controller,_)=self.r2.as_mut().unwrap().riders.take(id).ok_or(Error::ForeignSource)?;
        self.backend.remove(Body{body:controller.body(),collider:controller.collider()});
        Ok(ParkedHandback{id,epoch,sequence:self.steps,pose})
    }
}

impl Scene{
    pub fn external_stop_epoch_ready(&self,epoch:u64)->Result<bool,Error>{
        self.check_epoch(epoch)?;
        Ok(!self.fault&&self.r2.as_ref().is_none_or(|r|!r.pending&&!r.prop_effects.pending()&&!r.npc_prop_effects.pending()&&r.riders.slots.iter().flatten().all(|v|v.birth.is_none()&&!v.bike.pending_landing())&&r.owned.as_ref().is_none_or(|v|v.birth.is_none()&&!v.hatch.pending_landing())))
    }
    pub fn external_car_stop_reference(&self,epoch:u64,id:Option<sop_core::city_identity::CityActorId>,car:&Car)->Result<Option<f64>,Error>{
        if !self.external_car_stop_ready(epoch,id,car)?{return Err(Error::ForeignSource);}
        if car.external_motion.is_none(){return Ok(None);}
        let r=self.r2.as_ref().ok_or(Error::ForeignSource)?;let up=if let Some(id)=id{r.riders.slots.iter().flatten().find(|r|r.id==id).map(|r|r.bike.stopped_reference_up()).or_else(||r.owned.as_ref().filter(|v|v.id==id).map(|v|v.hatch.stopped_reference_up()))}else{r.hatch.as_ref().map(|h|h.stopped_reference_up())};up.map(Some).ok_or(Error::ForeignSource)
    }
    pub fn external_car_stop_ready(&self,epoch:u64,id:Option<sop_core::city_identity::CityActorId>,car:&Car)->Result<bool,Error>{
        if !self.external_stop_epoch_ready(epoch)?{return Ok(false);}
        let Some(r)=&self.r2 else{return Ok(car.external_motion.is_none());};
        let profile=if let Some(id)=id{r.riders.slots.iter().flatten().find(|r|r.id==id).map(|v|v.bike.matches(car)&&car.external_motion.is_some_and(|m|m.wheel_count==v.bike.wheel_count())).or_else(||r.owned.as_ref().filter(|v|v.id==id).map(|v|v.hatch.matches(car)&&car.external_motion.is_some_and(|m|m.wheel_count==v.hatch.wheel_count())))}else{r.hatch.as_ref().map(|h|h.matches(car)&&car.external_motion.is_some_and(|m|m.wheel_count==4))};
        if profile==Some(false){return Ok(false);}
        let body=if let Some(id)=id{
            r.riders.slots.iter().flatten().find(|r|r.id==id).map(|r|Body{body:r.bike.body(),collider:r.bike.collider()}).or_else(||r.owned.as_ref().filter(|v|v.id==id).map(|v|Body{body:v.hatch.body(),collider:v.hatch.collider()}))
        }else{r.hatch.as_ref().map(|h|Body{body:h.body(),collider:h.collider()})};
        let Some(body)=body else{return Ok(car.external_motion.is_none());};let Some(m)=car.external_motion else{return Ok(false);};
        if m.owner!=epoch||m.sequence!=self.steps||!m.valid_wheels(){return Ok(false);}
        let b=&self.backend.world.bodies[body.body];if (b.mass()-car.mass()).abs()>1e-8{return Ok(false);}
        let model=glam::DMat4::from_rotation_translation(glam::DQuat::from_array(b.rotation().to_array()),glam::DVec3::from_array(b.translation().to_array()));let map=|v:glam::DVec4|[v.x,-v.z,v.y];
        let v=b.velocity_at_point(b.position().translation);let w=b.angvel();
        let reference=if let Some(id)=id{r.riders.slots.iter().flatten().find(|r|r.id==id).map(|r|r.bike.source_reference(&self.backend)).or_else(||r.owned.as_ref().filter(|v|v.id==id).map(|v|v.hatch.source_reference(&self.backend))).ok_or(Error::ForeignSource)?}else{r.hatch.as_ref().ok_or(Error::ForeignSource)?.source_reference(&self.backend)};
        let rv=b.velocity_at_point(reference);
        Ok([car.x,car.y,car.vx,car.vy,car.w]==[reference.x,-reference.z,rv.x,-rv.z,w.y]&&car.origin==map(model.w_axis)&&car.axes==[map(model.x_axis),map(-model.z_axis),map(model.y_axis)]&&m.linear_velocity==[v.x,-v.z,v.y]&&m.angular_velocity==[w.x,-w.z,w.y])
    }
}

#[cfg(test)]
mod cold_parked_retirement_tests{
 use super::*;
 use sop_core::{city_identity::CityIds,network::GraphBudget,support::Support,traffic::ParkedCar,vehicle::{self,FourWheelClass}};
 fn fixture()->Scene{
  let map=Arc::new(MapIndex::decode(br#"{"format":2,"area":"physics-owner-fixture","built":"primitive","size":[250,250],"origin":[0,0],"tile":250,"cols":1,"rows":1,"tiles":[[0,0,0]],"terrain":{"n":2,"step":250}}"#).unwrap());
  let assets=Arc::new(bins::Assets::prepare(Arc::new(sop_world::models::furniture_bins::PreparedBins::prepare().unwrap())).unwrap());
  Scene::new(3,map,assets,Limits::default()).unwrap()
 }
 fn vehicle(ids:&CityIds,budget:&GraphBudget)->sop_core::traffic::CityVehicle{
  let pool=ids.parked_pool().unwrap();let mut room=pool.reserve_capacity(1).unwrap();let car=Car::from_profile(vehicle::profile(FourWheelClass::Estate,Some("Schade|Regia Kombi|2.0 D")).unwrap(),10.,20.,0.).unwrap();
  let mut parked=ParkedCar::from_prepared(&pool,&mut room,car,Support::default(),"#123456").unwrap();parked.publish_source_loose().unwrap();let activation=parked.prepare_activation(budget).unwrap();parked.activate(activation).ok().unwrap()
 }
 #[test]
 fn reset_stale_parked_tile_retires_genuine_unimported_lease_before_first_r2(){
  use sop_core::driving::ExternalMotion;
  for stopped in [false,true]{
   let mut scene=fixture();let map=scene.map.clone();let budget=GraphBudget::new(Default::default());let ids=CityIds::new_with_parked_pool(&budget,4,1,1).unwrap();let mut vehicle=vehicle(&ids,&budget);let id=vehicle.id();
   if stopped{vehicle.car.vx=2.;vehicle.car.external_motion=Some(ExternalMotion{wheel_count:4,owner:2,sequence:7,linear_velocity:[2.,0.,0.],angular_velocity:[0.;3],wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:[true;4],suspension_length:[0.1;4],up:1.,sleeping:false});let stop=vehicle.car.prepare_external_stop(&budget,Some(id),2,3,Some(0.5)).unwrap();vehicle.car.apply_external_stop(stop,Some(id),2,3).unwrap();}
   let before=serde_json::to_value(&vehicle.car).unwrap();let order=ids.source_loose_scope().unwrap().position(vehicle.car.source_loose()).unwrap();assert!(order.is_some());
   assert!(scene.r2.is_none()&&scene.steps==0&&scene.r2_acknowledged(3).unwrap());
   assert_eq!(scene.retire_r2_car(3,Some(id)),Err(Error::ForeignSource),"generic retirement remains strict");
   let foreign_ids=CityIds::new_with_parked_pool(&budget,4,1,1).unwrap();let foreign_vehicle=self::vehicle(&foreign_ids,&budget);assert_eq!(foreign_vehicle.id(),id);
   assert_eq!(scene.source_parked_retirement_ready(3,&map,&foreign_ids,&vehicle),Err(Error::ForeignSource));
   let other_map=fixture().map.clone();assert_eq!(scene.source_parked_retirement_ready(3,&other_map,&ids,&vehicle),Err(Error::ForeignSource));
   assert_eq!(scene.source_parked_retirement_ready(2,&map,&ids,&vehicle),Err(Error::Epoch));
   if stopped{vehicle.car.x+=1.;assert_eq!(scene.source_parked_retirement_ready(3,&map,&ids,&vehicle),Err(Error::ForeignSource));vehicle.car.x-=1.;}
   scene.source_parked_retirement_ready(3,&map,&ids,&vehicle).unwrap();scene.retire_source_parked_car(3,&map,&ids,&vehicle).unwrap();
   assert!(scene.r2.is_none()&&scene.backend.world.bodies.is_empty());assert_eq!(serde_json::to_value(&vehicle.car).unwrap(),before);assert_eq!(ids.source_loose_scope().unwrap().position(vehicle.car.source_loose()).unwrap(),order);assert!(ids.is_live(id));
   let mut configured=Scene::new(3,map.clone(),scene.assets.clone(),Limits::default()).unwrap();configured.configure_r2_budget().unwrap();configured.prepare_r2_original(3,None,&Inputs::default()).unwrap();assert!(configured.r2.is_some());assert_eq!(configured.cold_parked_retirement_ready(3,&vehicle.car,id),Err(Error::ForeignSource),"a configuredR2 cannot use the cold no-body proof");
   if stopped{vehicle.car.claim_external_stop(Some(id),3).unwrap();assert_eq!(scene.source_parked_retirement_ready(3,&map,&ids,&vehicle),Err(Error::ForeignSource),"claimed/imported history is never absent-body credit");}
   drop(vehicle);assert!(!ids.is_live(id));assert!(scene.backend.world.bodies.is_empty());drop(foreign_vehicle);
  }
 }
}
