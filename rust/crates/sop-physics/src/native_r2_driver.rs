// Existing Source AI phases feed the same finite controller.
// No new policy, movement, step or synthetic actor is introduced here.
use sop_core::driving::Car;
use sop_core::traffic::CityVehicle;
use sop_core::{city_identity::CityActorId, driving::Controls, traffic::MotionIntent};
pub const CAPACITY: usize = super::actors::contact_capacity::CARS;
#[derive(Clone, Copy, Debug)]
pub enum Intent {
    Traffic(MotionIntent),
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
pub struct ContactCandidate<'a>{pub vehicle:&'a CityVehicle,pub intent:Option<Intent>,pub loose:bool}

/// Whole body plus its suspension rays, swept for the same fixed-step closure.
/// Source dimensions enclose wheel hardpoints/ray span; rotation is spherical.
pub fn contact_radius(car: &Car) -> f64 {
    let d = car.dimensions();
    let r = (d.length * d.length / 4. + d.width * d.width / 4. + d.height * d.height).sqrt();
    let spin = car.external_motion.map_or(car.w.abs(), |v| {
        glam::DVec3::from_array(v.angular_velocity).length()
    });
    let speed = car.external_motion.map_or(car.speed(), |v| {
        glam::DVec3::from_array(v.linear_velocity).length()
    });
    r + (2.5 * speed + spin * r) / 60. + 0.05
}
pub fn contact_reachable(a: &Car, ah: Option<f64>, b: &Car, bh: Option<f64>) -> bool {
    let radius = contact_radius(a) + contact_radius(b);
    if !radius.is_finite() {
        return false;
    }
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    if dx.abs() > radius || dy.abs() > radius {
        return false;
    }
    let az = a.external_motion.map(|_| a.origin[2]).or(ah);
    let bz = b.external_motion.map(|_| b.origin[2]).or(bh);
    let dz = az.zip(bz).map_or(0., |(a, b)| a - b);
    dx * dx + dy * dy + dz * dz <= radius * radius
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
    pub fn admit_contacts<'a,I:Iterator<Item=ContactCandidate<'a>>,E:From<&'static str>>(&mut self,sources:impl Fn()->I,owned:Option<CityActorId>,primaries:[Option<(&Car,f64)>;2],mut select:impl FnMut(&mut Self,ContactCandidate<'a>)->Result<(),E>)->Result<(),E>{
        for candidate in sources(){
            if Some(candidate.vehicle.id())==owned||self.contains(candidate.vehicle.id()){continue;}
            if primaries.into_iter().flatten().any(|(car,height)|contact_reachable(car,Some(height),&candidate.vehicle.car,candidate.vehicle.support.height)){
                select(self,candidate)?;
            }
        }
        let mut head=0;
        while head<self.len(){
            let id=self.values[head].ok_or("actual_finite_closure_order")?.id;
            let finite=sources().find(|c|c.vehicle.id()==id).ok_or("actual_finite_closure_owner")?.vehicle;
            for candidate in sources(){
                let other=candidate.vehicle.id();if Some(other)==owned||self.contains(other){continue;}
                if contact_reachable(&finite.car,finite.support.height,&candidate.vehicle.car,candidate.vehicle.support.height){
                    select(self,candidate)?;
                }
            }
            head+=1;
        }
        Ok(())
    }
}

/// Source bridge/ramp tracking can put one wheel on the adjoining base road.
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
            if !base.is_finite()||(base-height).abs()>0.25{return false;}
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
