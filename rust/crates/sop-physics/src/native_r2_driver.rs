// Existing Source AI phases feed the same finite controller.
// No new policy, movement, step or synthetic actor is introduced here.
use sop_core::driving::Car;
use sop_core::traffic::CityVehicle;
use sop_core::{city_identity::CityActorId, driving::Controls, traffic::MotionIntent};
pub const CAPACITY: usize = super::actors::contact_capacity::CARS;
#[path="native_r2_driver/membership.rs"]mod membership;
#[path="native_r2_driver/roster.rs"]mod roster;
#[path="native_r2_driver/parking.rs"]pub mod parking;
#[path="native_r2_driver/taxi_surface.rs"]pub mod taxi_surface;
// Stack scratch and a conservative construction overlap, charged by the
// existing complete R2 record quote before actual host admission begins.
pub(super) const CONTACT_MEMBERSHIP_SCRATCH_BYTES:usize=2*std::mem::size_of::<membership::Membership>() + roster::SCRATCH;
#[derive(Clone, Copy, Debug)]
pub enum Intent<T = MotionIntent> {
    Traffic(T),
    Police(Option<Controls>),
    Medical(Option<Controls>),
    Fire(Option<Controls>),
    /// Actual Motion-owned bare cycle, selected by finite contact closure.
    /// This imports its Source pose once and supplies no driving controls.
    SourceLoose,
    /// Genuine same-issuer initially settled tile car. No driving policy; the
    /// existing canonical controller becomes the sole collision authority.
    Parked,
}
#[derive(Clone, Copy)]
pub struct Planned {
    pub id: CityActorId,
    pub intent: Option<Intent>,
}
/// Same current1024 City-car union, retaining each full-ID motion authority.
/// Actual sparse pair admission remains separate from logical/global density.
pub struct Plan {
    pub values: Box<[Option<Planned>; CAPACITY]>,
    pub retired: Box<[Option<CityActorId>; CAPACITY]>,
}
impl Default for Plan {
    fn default() -> Self {
        Self {
            values: vec![None; CAPACITY].into_boxed_slice().try_into().unwrap_or_else(|_|panic!("fixed Source owner length")),
            retired: vec![None; CAPACITY].into_boxed_slice().try_into().unwrap_or_else(|_|panic!("fixed Source owner length")),
        }
    }
}
impl Plan {
    /// One immutable pass. The borrow prevents a stale slot or generation
    /// after a caller mutates the public roster.
    pub fn membership(&self) -> impl Fn(CityActorId) -> bool + '_ {
        let slot=self.slot_lookup();
        move |id| slot(id).is_some()
    }
    /// Reuse the contact table for the mutable owner pass. Keep the first
    /// equal full ID, just like scanning the roster in original slot order.
    pub fn slot_lookup(&self) -> impl Fn(CityActorId) -> Option<usize> + '_ {
        let mut table = membership::Membership::ZERO;
        table.rebuild(self);
        move |id| table.slot(self, id)
    }
    pub fn contains(&self, id: CityActorId) -> bool {
        self.values.iter().flatten().any(|p| p.id == id)
    }
    pub fn ids(&self) -> impl Iterator<Item = CityActorId> + '_ {
        self.values.iter().flatten().map(|p| p.id)
    }
    pub fn is_empty(&self)->bool {self.len()==0}
    pub fn len(&self) -> usize {
        self.values.iter().flatten().count()
    }
}

#[derive(Clone,Copy)]
pub struct ContactCandidate<'a,T=MotionIntent>{pub vehicle:&'a CityVehicle,pub intent:Option<Intent<T>>,pub loose:bool}

/// Whole body plus its suspension rays, swept for the same fixed-step closure.
/// Source dimensions enclose wheel hardpoints/ray span; rotation is spherical.
/// Immutable for one admission query only. The same swept radius feeds
/// road coverage, the walker, dynamic props, camera and funicular tests.
#[derive(Clone, Copy)]
pub struct ParkedProbe<'a> {
    car: &'a Car,
    height: Option<f64>,
    radius: f64,
}
impl<'a> ParkedProbe<'a> {
    pub fn new(car: &'a Car, height: Option<f64>) -> Self {
        Self { car, height, radius: contact_radius(car) }
    }
    pub fn parked(owner: &'a sop_core::traffic::ParkedCar) -> Self {
        Self { car: owner.car(), height: owner.support().height, radius: owner.contact_radius() }
    }
    pub fn car(self) -> &'a Car { self.car }
    pub fn height(self) -> Option<f64> { self.height }
    pub fn radius(self) -> f64 { self.radius }
}
pub fn contact_radius(car: &Car) -> f64 {
    contact_envelope(car).0
}
use sop_core::driving::body_contact::contact_envelope;
// Cheap outer bound only: every admitted pair still uses the original exact
// radius and height test below. L1 norms enclose the corresponding Euclidean
// norms. The deliberately loose factor2 also keeps rounding at this broad
// rejection boundary far outside the exact contact boundary. Non-finite bounds
// cannot reject and fall through to the original handling.
fn contact_radius_outer(car: &Car) -> f64 {
    let d = car.dimensions();
    let r = d.length.abs() + d.width.abs() + d.height.abs();
    let (speed, spin) = car.external_motion.map_or_else(
        || (car.vx.abs() + car.vy.abs(), car.w.abs()),
        |v| (v.linear_velocity.into_iter().map(f64::abs).sum(), v.angular_velocity.into_iter().map(f64::abs).sum()),
    );
    2. * (r + (2.5 * speed + spin * r) / 60. + 0.05)
}
pub fn contact_reachable(a: &Car, ah: Option<f64>, b: &Car, bh: Option<f64>) -> bool {
    contact_reachable_with_queries(a, ah, b, bh, false)
}
/// Parked admission must also cover the real Source circle/capsule queries.
/// Those compare Support floors, whereas Rapier's swept contact uses the live
/// six-DOF origin. An airborne/rolled owner can therefore query a dormant car
/// without its current 3D sphere touching it. Keep the sole physical response;
/// this only admits the queried canonical owner before that legacy callback.
pub fn contact_query_reachable(a: &Car, ah: Option<f64>, b: &Car, bh: Option<f64>) -> bool {
    contact_reachable_with_queries(a, ah, b, bh, true)
}
#[inline]
fn contact_reachable_with_queries(a: &Car, ah: Option<f64>, b: &Car, bh: Option<f64>, legacy_query: bool) -> bool {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    let outer = contact_radius_outer(a) + contact_radius_outer(b);
    if outer.is_finite() && (dx.abs() > outer || dy.abs() > outer) {
        return false;
    }
    let (ar, asweep) = contact_envelope(a);
    let (br, bsweep) = contact_envelope(b);
    swept_contact(a, ah, b, bh, ar + br, legacy_query.then_some(asweep + bsweep))
}

// The immutable roster already has both swept radii. It needs exactly
// this 3D test, without the separate parked Source query expansion.
#[inline]
fn swept_contact(a: &Car, ah: Option<f64>, b: &Car, bh: Option<f64>, radius: f64, query: Option<f64>) -> bool {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    if !radius.is_finite() {
        return false;
    }
    if dx.abs() > radius || dy.abs() > radius {
        return false;
    }
    let az = a.external_motion.map(|_| a.origin[2]).or(ah);
    let bz = b.external_motion.map(|_| b.origin[2]).or(bh);
    let dz = az.zip(bz).map_or(0., |(a, b)| a - b);
    let horizontal = dx * dx + dy * dy;
    if horizontal + dz * dz <= radius * radius { return true; }
    query.is_some_and(|sweep| !sop_core::driving::body_contact::apart(ah, bh)
        && horizontal <= radius * radius && legacy_query_reachable(a, b, sweep))
}
fn legacy_query_reachable(a: &Car, b: &Car, sweep: f64) -> bool {
    use sop_core::driving::body_contact::StandingCapsule;
    // Failed query geometry stays admitted so the existing strict validator
    // reports it; an invalid body is never silently filtered out here.
    let (Ok(ac), Ok(bc), Ok(ap), Ok(bp)) = (a.collision_circles(), b.collision_circles(), StandingCapsule::new(a), StandingCapsule::new(b)) else { return true; };
    let sweep=sweep+projected_heading_sweep(a)+projected_heading_sweep(b);
    let radius = ac.radius + bc.radius + sweep;
    if !radius.is_finite() { return true; }
    // Complete actual circle and standing-capsule queries, conservatively
    // expanded by the same fixed-step translation/rotation margin. The full
    // 3D sphere above is deliberately NOT flattened into a new contact chain.
    for &p in ac.points() {
        if bc.points().iter().any(|q|(p[0]-q[0]).powi(2)+(p[1]-q[1]).powi(2)<=radius*radius) { return true; }
        if bp.sample(p, ac.radius+sweep).map_or(true, |v|v.is_some()) { return true; }
    }
    bc.points().iter().any(|&p|ap.sample(p, bc.radius+sweep).map_or(true, |v|v.is_some()))
}
// The physical sweep bounds rotation of the rigid body. Source instead
// rotates its circles and standing capsule by the heading of the projected
// forward axis. Hatch/Bike readback keeps the last heading below 0.15, so
// reacquisition can rotate that footprint even on a tiny rigid rotation.
// This margin is for admission only, after both horizontal and floor gates.
fn projected_heading_sweep(car: &Car) -> f64 {
    let Some(state)=car.external_motion else {return 0.;};
    let turn=glam::DVec3::from_array(state.angular_velocity).length()/60.;
    if turn==0. {return 0.;}
    // Projection length changes by at most the angular travel. Away from
    // the hold threshold, heading rate is bounded by spin / projection.
    let minimum=car.pitch.cos().abs()-turn;
    let chord=if minimum<=0.15 {2.} else {(turn/minimum).min(2.)};
    (car.dimensions().length/2.-car.collision_radius()).abs()*chord
}
/// Proxies are needed by actual finite contacts/queries, not by each retained
/// peer's broad Source CPU neighbourhood. Unknown height stays conservative.
pub fn proxy_relevant<'a>(
    candidate: &Car,
    height: Option<f64>,
    finite: impl IntoIterator<Item = (&'a Car, Option<f64>)>,
) -> bool {
    finite
        .into_iter()
        .any(|(car, h)| contact_reachable(car, h, candidate, height))
}

impl Plan {
    /// Complete contact-connected finite leases before any body is proxied.
    /// Source provider order is stable, no movement/RNG/query runs here.
    pub fn admit_contacts<'a,T,I:Iterator<Item=ContactCandidate<'a,T>>,E:From<&'static str>>(&mut self,sources:impl Fn()->I,owned:Option<CityActorId>,primaries:[Option<(&Car,f64)>;2],mut select:impl FnMut(&mut Self,ContactCandidate<'a,T>)->Result<(),E>)->Result<(),E>{
        let mut membership=membership::Membership::ZERO;
        membership.rebuild(self);
        for candidate in sources(){
            if Some(candidate.vehicle.id())==owned||membership.contains(self,candidate.vehicle.id()){continue;}
            if primaries.into_iter().flatten().any(|(car,height)|contact_reachable(car,Some(height),&candidate.vehicle.car,candidate.vehicle.support.height)){
                select(self,candidate)?;
                membership.rebuild(self);
            }
        }
        let mut head=0;
        while head<self.len(){
            let id=self.values[head].ok_or("actual_finite_closure_order")?.id;
            let finite=sources().find(|c|c.vehicle.id()==id).ok_or("actual_finite_closure_owner")?.vehicle;
            for candidate in sources(){
                let other=candidate.vehicle.id();if Some(other)==owned||membership.contains(self,other){continue;}
                if contact_reachable(&finite.car,finite.support.height,&candidate.vehicle.car,candidate.vehicle.support.height){
                    select(self,candidate)?;
                    membership.rebuild(self);
                }
            }
            head+=1;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path="native_r2_driver/membership_tests.rs"]mod membership_tests;

/// Bridge/ramp tracking can put a wheel on the base road or the next deck.
/// Complete Source cooking and the sole controller casts still own geometry.
/// Missing layers and distant lower roads never become invented support.
pub fn rider_level_supported(v:&CityVehicle,world:&impl sop_core::play::Ground)->bool {
    if v.car.cycle_rider().is_none(){return true;}
    let Some(level)=v.support.level else{return false;};
    if level==0{return true;}
    let Some(height)=v.support.height.filter(|h|h.is_finite()) else{return false;};
    let sop_core::driving::VehicleKind::TwoWheel(kind)=v.car.kind() else{return false;};
    let geometry=sop_world::models::cycles::wheel_geometry(kind);
    let (cs,sn)=(v.car.h.cos(),v.car.h.sin());let mut declared=false;
    for along in [0.,geometry.front,geometry.rear]{
        let x=v.car.x+cs*along;let y=v.car.y+sn*along;
        if !world.ready(x,y){return false;}
        let raw=world.raw_level_height(x,y,level);
        if raw.is_finite(){
            declared=true;
            if along==0. && (raw-height).abs()>0.25{return false;}
        }else{
            let base=world.level_height(x,y,0);
            if !base.is_finite() { return false; }
            if (base - height).abs() <= 0.25 { continue; }
            // Wilsonova 61_64 changes from deck 1 to 2 within a wheelbase.
            // Import only the surface the vehicle actually samples and
            // only with a real, masked road at that height. Terrain, roofs
            // and interpolated holes are not evidence of another deck.
            if along == 0. || !declared || level <= 0 || level == sop_core::support::ROOFTOP { return false; }
            let fit = v.support.sample(world, x, y);
            if !fit.is_finite() || (fit - height).abs() > 0.25 { return false; }
            let mut joined = false;
            world.each_level(x, y, &mut |other, z| {
                if other > 0 && other != level && other != sop_core::support::ROOFTOP && z == fit
                    && world.raw_level_height(x, y, other) == fit
                {
                    joined = true;
                }
            });
            if !joined { return false; }
        }
    }
    declared
}

/// Same actual R2 prefix owns this full-ID support request until retry/reset.
#[derive(Clone,Copy,PartialEq)]
pub struct AdmissionSupport {
    pub id:CityActorId,
    pub region:[[f64;2];2],
    pose:[f64;9],
    dimensions:[f64;4],
    kind:sop_core::driving::VehicleKind,
    level:Option<i32>,
    external:Option<(u64,u64)>,
    consumer:bool,
}
impl AdmissionSupport {
    pub fn new(v:&CityVehicle)->Result<Self,sop_core::play::native_car::Error>{
        let c=&v.car;let d=c.dimensions();
        Ok(Self{id:v.id(),region:sop_core::play::native_car::readiness_region(c,1./60.)?,pose:[c.x,c.y,c.h,c.vx,c.vy,c.w,c.pitch,c.roll,c.lean()],dimensions:[d.length,d.width,d.height,c.mass()],kind:c.kind(),level:v.support.level,external:c.external_motion.map(|s|(s.owner,s.sequence)),consumer:false})
    }
    pub fn legacy_consumer(v:&CityVehicle)->Result<Self,super::Error>{
        Self::legacy_consumer_car(v.id(),&v.car,v.support.level)
    }
    /// Host supplies its actual controlled full ID and the SAME Car/support;
    /// no temporary CityVehicle, lease or body is constructed for this proof.
    pub fn legacy_consumer_car(id:CityActorId,c:&Car,level:Option<i32>)->Result<Self,super::Error>{
        let d=c.dimensions();let region=super::actors::legacy_car_consumer_region(c)?.ok_or(super::Error::Invalid)?;
        Ok(Self{id,region,pose:[c.x,c.y,c.h,c.vx,c.vy,c.w,c.pitch,c.roll,c.lean()],dimensions:[d.length,d.width,d.height,c.mass()],kind:c.kind(),level,external:c.external_motion.map(|s|(s.owner,s.sequence)),consumer:true})
    }
    pub fn cpu_only(self)->bool{self.consumer}
    pub fn matches_car(self,id:CityActorId,car:&Car,level:Option<i32>)->bool{self.consumer&&Self::legacy_consumer_car(id,car,level).is_ok_and(|now|self==now)}
    pub fn matches(self,v:&CityVehicle)->bool{if self.consumer{Self::legacy_consumer(v).is_ok_and(|now|self==now)}else{Self::new(v).is_ok_and(|now|self==now)}}
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{city_identity::CityIds,network::{GraphBudget,GraphLimits},support::Support,vehicle::{self,FourWheelClass}};

    #[test]
    fn distant_pair_bound_preserves_exact_swept_contacts_and_unknown_heights(){
        // The pre-change predicate is the oracle, including its non-finite and
        // unknown-height behavior. Use real Source chassis, not proxy shapes.
        fn previous(a:&Car,ah:Option<f64>,b:&Car,bh:Option<f64>)->bool{
            let radius=contact_radius(a)+contact_radius(b);
            if !radius.is_finite(){return false;}
            let dx=a.x-b.x;let dy=a.y-b.y;
            if dx.abs()>radius||dy.abs()>radius{return false;}
            let az=a.external_motion.map(|_|a.origin[2]).or(ah);
            let bz=b.external_motion.map(|_|b.origin[2]).or(bh);
            let dz=az.zip(bz).map_or(0.,|(a,b)|a-b);
            dx*dx+dy*dy+dz*dz<=radius*radius
        }
        let mut a=Car::from_profile(vehicle::profile(FourWheelClass::Estate,None).unwrap(),-4113.663271060548,1523.2585983293332,0.).unwrap();
        let mut peers=[Car::from_profile(vehicle::profile(FourWheelClass::Hatch,None).unwrap(),0.,0.,0.).unwrap(),Car::from_two_wheel(sop_core::two_wheel::Kind::Bike,0.,0.,0.).unwrap()];
        let mut checked=0;let mut rejected=0;
        for external in [false,true]{
            a.vx=24.;a.vy=-7.;a.w=0.8;
            if external{a.origin[2]=12.8;a.external_motion=Some(sop_core::driving::ExternalMotion{owner:1,sequence:40,linear_velocity:[24.,-7.,3.],angular_velocity:[0.2,-0.4,0.8],wheel_rotation:[0.;4],wheel_steering:[0.;4],wheel_contact:[true;4],suspension_length:[0.;4],up:1.,sleeping:false,wheel_count:4});}
            for b in &mut peers{
                let radius=contact_radius(&a)+contact_radius(b);
                let outer=contact_radius_outer(&a)+contact_radius_outer(b);
                assert!(outer>radius);
                for gap in [0.,radius.next_down(),radius,radius.next_up(),outer+1.,700.]{
                    for direction in [[1.,0.],[0.,1.],[0.6,0.8]]{
                        b.x=a.x+gap*direction[0];b.y=a.y+gap*direction[1];
                        for height in [None,Some(12.8),Some(100.)]{
                            assert_eq!(contact_reachable(&a,Some(12.8),b,height),previous(&a,Some(12.8),b,height));
                            assert_eq!(contact_reachable(b,height,&a,Some(12.8)),previous(b,height,&a,Some(12.8)));
                            checked+=2;
                        }
                        rejected+=usize::from((a.x-b.x).abs()>outer||(a.y-b.y).abs()>outer);
                    }
                }
            }
        }
        for speed in [f64::NAN,f64::INFINITY,f64::MAX]{a.external_motion=None;a.vx=speed;let b=&peers[0];assert_eq!(contact_reachable(&a,None,b,None),previous(&a,None,b,None));}
        assert!(rejected>0);eprintln!("exact Source swept contact comparisons={checked}, distant pairs rejected before Euclidean norms={rejected}");
    }
    #[test]
    fn captured_consumer17_requests_actual_source51_59_without_gpu_or_new_identity(){
        use sop_world::streaming::{Budget,Cache,Coverage,Demand,TileId};
        let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
        let index=sop_world::MapIndex::decode(&std::fs::read(public.join("data/praha_now/index.json")).unwrap()).unwrap();
        let graph=GraphBudget::new(GraphLimits::default());let ids=CityIds::new(&graph,1024).unwrap();
        let leases:Vec<_>=(0..17).map(|_|ids.allocate().unwrap()).collect();
        let profile=vehicle::profile(FourWheelClass::Sedan,Some("Nordwerk|Corvan|2.0 D")).unwrap();
        let car=Car::from_profile(profile,-4311.496323229619,1945.7246843170378,-1.3989367487849689).unwrap();
        let mut support=Support::default();support.level=Some(0);support.height=Some(12.870054135806702);
        let mut vehicle=CityVehicle::from_restored_four_wheel(&graph,&ids,car,support,"#123456").unwrap();
        vehicle.car.vx=2.33636790209393;vehicle.car.vy= -13.445215616981857;
        assert_eq!((vehicle.id().slot(),vehicle.id().generation()),(17,1));
        let proof=AdmissionSupport::legacy_consumer(&vehicle).unwrap();assert!(proof.cpu_only()&&proof.matches(&vehicle));
        assert!((proof.region[0][0]+4326.629603785174).abs()<1e-10);
        assert!((proof.region[0][1]-1930.5914037614823).abs()<1e-10);
        let coverage=Coverage::new(&index);assert_eq!(coverage.at(proof.region[0]),Some(TileId(51,59)));
        let tiles:Vec<_>=coverage.source_support(proof.region).unwrap().collect();assert_eq!(tiles.len(),4);assert!(tiles.contains(&TileId(51,59)));
        let mut cache:Cache<()>=Cache::new(Budget::default()).unwrap();
        cache.reconcile(tiles.iter().map(|&tile|Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false})).unwrap();
        let ticket=cache.resident(TileId(51,59)).unwrap().ticket;
        assert!(cache.resident(ticket.tile).unwrap().cpu_required());assert!(!cache.resident(ticket.tile).unwrap().gpu_requested());
        assert_eq!(cache.resident(ticket.tile).unwrap().gpu_bytes,0);
        cache.reconcile(tiles.iter().map(|&tile|Demand{tile,priority:0,required:false,cpu_required:true,gpu_requested:false})).unwrap();
        assert_eq!(cache.resident(ticket.tile).unwrap().ticket,ticket,"same held CPU query does not churn optional render generations");
        vehicle.car.x+=0.1;assert!(!proof.matches(&vehicle));vehicle.car.x-=0.1;
        let old=vehicle.id();drop(vehicle);let returned=ids.allocate().unwrap();assert_eq!(returned.id().slot(),old.slot());assert_ne!(returned.id(),old);
        let car=Car::from_profile(vehicle::profile(FourWheelClass::Sedan,Some("Nordwerk|Corvan|2.0 D")).unwrap(),-4311.496323229619,1945.7246843170378,0.).unwrap();
        assert!(!proof.matches_car(returned.id(),&car,Some(0)),"reused slot cannot authenticate the old Source query");
        drop(leases);
        eprintln!("captured consumer17 proof={}B CPU-only missing={:?} region={:?}",std::mem::size_of::<AdmissionSupport>(),ticket,proof.region);
    }
    #[test]
    fn captured_r204_retained_consumer32_keeps_outer_cpu_tickets_until_actual_body_release(){
        use sop_world::streaming::{Budget,Cache,Coverage,Demand,TileId};
        use sop_core::play::Ground;
        let public=std::env::var_os("SOP_NATIVE_PUBLIC").map(std::path::PathBuf::from).unwrap_or_else(||std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../public"));
        let index=sop_world::MapIndex::decode(&std::fs::read(public.join("data/praha_now/index.json")).unwrap()).unwrap();
        let coverage=Coverage::new(&index);let graph=GraphBudget::new(GraphLimits::default());let ids=CityIds::new(&graph,1024).unwrap();
        let leases:Vec<_>=(0..32).map(|_|ids.allocate().unwrap()).collect();
        let car=Car::from_profile(vehicle::profile(FourWheelClass::Hatch,None).unwrap(),-3827.8173064552425,2415.769026606173,0.039905349053006654).unwrap();
        let mut support=Support::default();support.level=Some(1);support.height=Some(14.760000228881836);
        let mut vehicle=CityVehicle::from_restored_four_wheel(&graph,&ids,car,support,"#123456").unwrap();
        vehicle.car.vx=8.734088133697005;vehicle.car.vy=0.3487219607459955;
        assert_eq!((vehicle.id().slot(),vehicle.id().generation()),(32,1));
        let proof=AdmissionSupport::legacy_consumer(&vehicle).unwrap();assert!(proof.cpu_only()&&proof.matches(&vehicle));
        let captured=[[-3842.8333647885756,2400.75296827284],[-3812.8012481219093,2430.7850849395063]];
        for (a,b) in proof.region.iter().flatten().zip(captured.iter().flatten()){assert!((a-b).abs()<1e-10);}
        let ordinary=coverage.source_support([[vehicle.car.x-8.,vehicle.car.y-8.],[vehicle.car.x+8.,vehicle.car.y+8.]]).unwrap().collect::<Vec<_>>();
        assert_eq!(ordinary,[TileId(53,61)],"ordinary actor interest does not own the Source effect square");
        let footprint=coverage.source_support(proof.region).unwrap().collect::<Vec<_>>();assert_eq!(footprint,[TileId(53,61),TileId(53,62),TileId(54,61),TileId(54,62)]);
        let baseline=||{let mut v=Vec::new();for i in 51..=53{for j in 60..=62{v.push(Demand{tile:TileId(i,j),priority:0,required:true,cpu_required:false,gpu_requested:true});}}v.push(Demand{tile:TileId(51,59),priority:0,required:false,cpu_required:true,gpu_requested:false});v};
        let mut cache:Cache<()>=Cache::new(Budget{tiles:49,jobs:1,cpu_bytes:2*1024*1024*1024,gpu_bytes:949_402_044}).unwrap();
        cache.reconcile(baseline()).unwrap();while let Some(t)=cache.requests().pop(){assert!(cache.finish(t,Ok(((),1))));}
        let other=cache.reserve_temporary_cpu(1_103_373_364-385_875_968-10).unwrap();
        struct Query<'a>(&'a Coverage,&'a Cache<()>);
        impl Ground for Query<'_>{fn height(&self,_:f64,_:f64)->f64{0.}fn solid(&self,_:f64,_:f64)->bool{false}fn ready(&self,x:f64,y:f64)->bool{self.0.at([x,y]).and_then(|id|self.1.resident(id)).is_some_and(|r|r.payload.is_some())}}
        assert_eq!(super::super::actors::legacy_car_consumer(&vehicle.car,false,&Query(&coverage,&cache)).unwrap(),Some("actual_legacy_consumer_swept_support"));
        let demand=||{let mut v=baseline();coverage.require_source_support(&mut v,proof.region).unwrap();v};
        cache.reconcile(demand()).unwrap();let tickets=[TileId(54,61),TileId(54,62)].map(|id|cache.resident(id).unwrap().ticket);
        for ticket in tickets{
            assert_eq!(cache.requests(),[ticket]);let worker=cache.reserve_temporary_cpu(385_875_968).unwrap();
            // Actual R204 invoice: the admitted worker is paid, with no shortage.
            assert!(cache.cpu_headroom()>=1_044_110_282);
            for _ in 0..8{assert!(cache.reconcile(demand()).unwrap().is_empty());assert_eq!(cache.resident(ticket.tile).unwrap().ticket,ticket);assert!(cache.resident(ticket.tile).unwrap().cpu_required());assert!(!cache.resident(ticket.tile).unwrap().gpu_requested());}
            assert!(cache.finish(ticket,Ok(((),1))));drop(worker);
        }
        assert_eq!(super::super::actors::legacy_car_consumer(&vehicle.car,false,&Query(&coverage,&cache)).unwrap(),None);
        assert_eq!(cache.counts().stale_results,0);
        let old=vehicle.id();drop(vehicle);let returned=ids.allocate().unwrap();assert_eq!(returned.id().slot(),old.slot());assert_ne!(returned.id(),old);
        assert!(!proof.matches_car(returned.id(),&Car::new(0.,0.,0.),Some(1)));
        assert_eq!(cache.reconcile(baseline()).unwrap(),tickets,"only the actual consumer lifetime owns these CPU pages");
        // A cancelled actual Source query keeps its worker paid through stale destruction.
        cache.reconcile(demand()).unwrap();let stale=cache.requests()[0];let worker=cache.reserve_temporary_cpu(385_875_968).unwrap();cache.reconcile(baseline()).unwrap();assert!(!cache.finish(stale,Ok(((),1))));drop(worker);
        drop(other);cache.reconcile([]).unwrap();assert_eq!(cache.counts().cpu_bytes,0);assert_eq!(cache.cpu_headroom(),2*1024*1024*1024);
        drop((returned,leases));eprintln!("R204 genuine32:g1 Source envelope {:?}: two outer CPU tickets retained across real queued/loading/finish; worker385875968 paid; release/cancel/refund strict",proof.region);
    }
    #[test]
    fn captured_mixed_bridge_rider_keeps_real_level_and_refuses_missing_floor(){
        struct Ramp{missing:bool,lower:f64}
        impl sop_core::play::Ground for Ramp{
            fn height(&self,_:f64,_:f64)->f64{self.lower}
            fn solid(&self,_:f64,_:f64)->bool{false}
            fn raw_level_height(&self,x:f64,_:f64,level:i32)->f64{if !self.missing&&level==1&&x>=0. {13.65152379+x*0.0145}else{f64::NAN}}
        }
        let budget=GraphBudget::new(GraphLimits::default());let ids=CityIds::new(&budget,1).unwrap();
        let car=Car::from_two_wheel(sop_core::two_wheel::Kind::Bike,0.,0.,0.).unwrap();
        let mut support=Support::default();support.level=Some(1);support.height=Some(13.65152379);
        let mut v=CityVehicle::from_restored_cycle(&budget,&ids,car,support,"#123456").unwrap();v.car.seat_cycle(sop_core::crowd::Look::SOURCE_SELF).unwrap();
        assert!(rider_level_supported(&v,&Ramp{missing:false,lower:13.67462685}));
        assert!(!rider_level_supported(&v,&Ramp{missing:true,lower:13.67462685}));
        assert!(!rider_level_supported(&v,&Ramp{missing:false,lower:3.67462685}));
        assert_eq!(v.support.level,Some(1));assert_eq!(v.support.height,Some(13.65152379));
    }
    #[test]
    fn captured_retained_sedan_admits_contact_moto_outside_primary_and_seals_actual_support(){
        let graph=GraphBudget::new(GraphLimits::default());let ids=CityIds::new(&graph,64).unwrap();
        let mut leases:Vec<_>=(0..39).map(|_|Some(ids.allocate().unwrap())).collect();
        let car=Car::from_profile(vehicle::profile(FourWheelClass::Sedan,None).unwrap(),-4365.344428791128,2333.5966250844263,0.2625).unwrap();
        let mut support=Support::default();support.height=Some(12.568);support.level=Some(0);
        let sedan=CityVehicle::from_restored_four_wheel(&graph,&ids,car,support,"#123456").unwrap();
        drop(leases[7].take());
        let car=Car::from_two_wheel(sop_core::two_wheel::Kind::Moto,-4367.114052558466,2335.566699666949,-1.4664054016347992).unwrap();
        let mut support=Support::default();support.height=Some(12.568);support.level=Some(0);
        let mut moto=CityVehicle::from_restored_cycle(&graph,&ids,car,support,"#123456").unwrap();moto.car.seat_cycle(sop_core::crowd::Look::SOURCE_SELF).unwrap();
        moto.car.vx=0.16432528072982677;moto.car.vy= -1.5684115901058249;
        assert_eq!((sedan.id().slot(),sedan.id().generation()),(39,1));assert_eq!((moto.id().slot(),moto.id().generation()),(7,2));
        let walker=[-4354.436700981168,2315.6489420652356];
        assert!((moto.car.y-walker[1]).abs()>16.+moto.car.speed()/60.);
        let mut plan=Plan::default();plan.values[0]=Some(Planned{id:sedan.id(),intent:None});
        plan.admit_contacts(||[ContactCandidate{vehicle:&moto,intent:None,loose:false},ContactCandidate{vehicle:&sedan,intent:None,loose:false}].into_iter(),None,[None;2],|plan,c|->Result<(),&'static str>{let n=plan.len();if n==CAPACITY{return Err("capacity");}plan.values[n]=Some(Planned{id:c.vehicle.id(),intent:c.intent});Ok(())}).unwrap();
        assert_eq!(plan.ids().collect::<Vec<_>>(),[sedan.id(),moto.id()]);
        let witness=AdmissionSupport::new(&moto).unwrap();assert_eq!(witness.region,[[moto.car.x-8.,moto.car.y-8.],[moto.car.x+8.,moto.car.y+8.]]);
        for _ in 0..3{assert!(witness.matches(&moto));}moto.car.vx+=1.;assert!(!witness.matches(&moto));moto.car.vx-=1.;
        assert!(witness.matches(&moto));let old=moto.id();drop(moto);
        let car=Car::from_two_wheel(sop_core::two_wheel::Kind::Moto,-4367.114052558466,2335.566699666949,-1.4664054016347992).unwrap();
        let next=CityVehicle::from_restored_cycle(&graph,&ids,car,Support::default(),"#123456").unwrap();assert_eq!(next.id().slot(),old.slot());assert_ne!(next.id(),old);assert!(!witness.matches(&next));
        eprintln!("captured finite closure39:g1 ->7:g2; witness={}B, records={}B",std::mem::size_of::<Option<AdmissionSupport>>(),super::super::Scene::r2_record_capacity_bytes(Default::default()));
    }
}
