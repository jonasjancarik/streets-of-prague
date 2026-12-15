//! A Source null variant is a constructor choice, not a native base profile.
//! The candidate owns the copied session cursor; imported JSON stays unchanged.
use anyhow::{Context,Result,ensure};
use super::{SaveData,SavePatch,RawObject,live::RestorePlan};
use sop_core::{vehicle::FourWheelClass,network::{GraphBudget,GraphMemory},random::SessionRandom};
use std::sync::{Arc,Weak};
/// main.ts restores through new Car(type, seeded, ..., paint, box) before
/// setVariant. Even when the saved profile and paint are already known, the
/// paint roll and each applicable refit roll advance the session stream.
/// Only use for resolved bodies. Pending::resolve performs its own draws.
pub fn replay_resolved(car: &sop_core::driving::Car, random: &mut SessionRandom) {
    random.draw();
    // The exported catalogue requires named models on this path for all
    // seven VARIANTS families, including single-option Coupe and Pickup.
    if car.four_wheel().is_some_and(|body| body.variant.is_some()) {
        random.draw();
    }
}

pub struct Pending {pub class:FourWheelClass,paint:String,damage:f64,dents:sop_core::damage::DentState}
pub struct Choice(Arc<Receipt>);
struct Receipt {source:Weak<SaveData>,class:FourWheelClass,name:String,paint:String,_memory:GraphMemory}
// Receipt bound256 plus the five additive option-word owners: Session,
// WriteJob, Prepared, and Resume's pending/choice. Pending replaces the existing
// bounded restore-body DTO and is smaller than that already admitted payload.
const INLINE_BYTES:usize=5*std::mem::size_of::<usize>();
const CHOICE_BYTES:usize=256+INLINE_BYTES;
const _:()=assert!(std::mem::size_of::<Receipt>()+2*std::mem::size_of::<usize>()+128+7+INLINE_BYTES<=CHOICE_BYTES);
const _:()=assert!(std::mem::size_of::<Pending>()<=std::mem::size_of::<super::four_wheel::Restored>());
impl Clone for Choice{fn clone(&self)->Self{Self(self.0.clone())}}
impl Pending {
 pub fn read(data:&SaveData,plan:&RestorePlan)->Result<Option<Self>>{
  let Some(car)=&plan.car else{return Ok(None)};
  let police=data.field_raw(&["car","type"])?.is_some_and(|v|serde_json::from_str::<String>(v.get()).is_ok_and(|v|v=="police"));
  // Fixed bodies ignore variant text, including opaque JS code units.
  // Only test the JSON tag here. Named bodies validate the value at lookup.
  if !police && data.field_raw(&["car","variant"])?.is_some_and(|v| v.get().trim() != "null") {return Ok(None);}
  let kind=data.field_value(&["car","type"])?;
  let class=match kind.as_ref().and_then(|v|v.as_str()){Some("police")=>FourWheelClass::Police,Some("hatch")=>FourWheelClass::Hatch,Some("sedan")=>FourWheelClass::Sedan,Some("suv")=>FourWheelClass::Suv,Some("estate")=>FourWheelClass::Estate,Some("taxi")=>FourWheelClass::Taxi,Some("coupe")=>FourWheelClass::Coupe,Some("pickup")=>FourWheelClass::Pickup,Some("truck")=>FourWheelClass::Truck,Some("artic")=>FourWheelClass::Artic,Some("garbage")=>FourWheelClass::Garbage,_=>return Ok(None)};
  ensure!(data.field_raw(&["car","box"])?.is_none(),"saved constructor box is not prepared; original retained");
  let paint=if class==FourWheelClass::Police{match data.field_raw(&["car","paint"])?.and_then(|r|serde_json::from_str::<String>(r.get()).ok()){
    Some(v)if v.is_empty()=>v,
    Some(v)if v==sop_core::police::Livery::City.paint()=>v,
    _=>sop_core::police::Livery::Silver.paint().to_owned(),
  }}else if class==FourWheelClass::Garbage{"#e8701e".to_owned()}else if class==FourWheelClass::Taxi{sop_core::traffic::CityVehicle::PLAYER_TAXI_PAINT.to_owned()}else{car.descriptor.as_ref().context("saved constructor descriptor is not UTF8")?.paint.clone()};
  ensure!(super::cycle::supported_paint(&paint)||class==FourWheelClass::Police&&paint.is_empty(),"saved constructor paint is not prepared");
  let dents=super::damage::read(data)?;ensure!(class==FourWheelClass::Police||!dents.ram(),"saved constructor ram is not prepared");
  Ok(Some(Self{class,paint,damage:car.damage,dents}))
 }
 pub fn resolve(mut self,source:&Arc<SaveData>,target:[f64;2],heading:f64,random:&mut SessionRandom,budget:&GraphBudget)->Result<(super::four_wheel::Restored,Choice)>{
  let memory=budget.reserve_memory(CHOICE_BYTES)?;
  let profile=if self.class==FourWheelClass::Police{{let (profile,livery)=sop_core::traffic::source_police_profile(Some(&self.paint),&mut||random.draw())?;self.paint=livery.paint().to_owned();profile}}else{sop_core::traffic::source_constructor_profile(self.class,&mut||random.draw())?.0};
  let name=if self.class==FourWheelClass::Police||self.class.heavy_road(){""}else{profile.variant.as_ref().context("Source constructor did not choose a named variant")?.name.as_str()};
  ensure!(name.len()<=128,"Source constructor choice name bound");
  let receipt=Choice(Arc::new(Receipt{source:Arc::downgrade(source),class:self.class,name:name.to_owned(),paint:self.paint.clone(),_memory:memory}));
  let mut car=sop_core::driving::Car::from_profile(profile,target[0],target[1],heading).context("saved constructor pose")?;
  car.damage=self.damage;car.restore_dents(self.dents).map_err(|e|anyhow::anyhow!("saved constructor dents: {e:?}"))?;
  super::four_wheel::qualify(&car,&self.paint)?;
  Ok((super::four_wheel::Restored{car,support:Default::default(),paint:self.paint},receipt))
 }
}
impl Choice {
 pub const fn allocation_bytes()->usize{CHOICE_BYTES}
 pub const fn receipt_bytes()->usize{std::mem::size_of::<Receipt>()}

 pub fn owns(&self,data:&Arc<SaveData>)->bool{self.0.source.ptr_eq(&Arc::downgrade(data))}
 pub fn matches_descriptor(&self,data:&Arc<SaveData>,kind:&str,model:Option<&str>,paint:&str)->bool{self.owns(data)&&kind==self.0.class.body_key()&&model==(if self.0.class==FourWheelClass::Police||self.0.class.heavy_road(){None}else{Some(self.0.name.as_str())})&&paint==self.0.paint}
}
/// Merge only actual qualified car fields; imported opaque siblings survive the
/// first capture. capture_new_vehicle still authenticates descriptor and damage.
pub fn replacement(data:&SaveData,actual:&serde_json::value::RawValue)->Result<Box<serde_json::value::RawValue>>{
 let old=data.field_raw(&["car"])?.context("constructor source car absent")?;
 let old=RawObject::parse(&old)?;let actual=RawObject::parse(actual)?;
 let mut patches=Vec::with_capacity(7);
 for key in ["type","paint","variant","damage","broken","blows","ram"]{let value=actual.get(key).context("actual constructor capture field absent")?;patches.push(SavePatch::from_raw(&[key],value.get()));}
 Ok(old.patched(patches)?)
}
