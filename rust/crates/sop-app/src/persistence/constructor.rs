//! Source keeps the constructor choice for a null or unmatched variant.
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

pub struct Pending {pub class:FourWheelClass,model:Option<&'static str>,paint:String,damage:f64,dents:sop_core::damage::DentState}
pub struct Choice(Arc<Receipt>);
#[derive(Clone, Copy)]
enum Body {
    Road(FourWheelClass),
    Cycle(sop_core::two_wheel::Kind),
}
impl Body {
    fn key(self) -> &'static str {
        match self {
            Self::Road(class) => class.body_key(),
            Self::Cycle(sop_core::two_wheel::Kind::Bike) => "bike",
            Self::Cycle(sop_core::two_wheel::Kind::Moto) => "moto",
        }
    }
}
struct Receipt {source:Weak<SaveData>,kind:Body,name:String,paint:String,_memory:GraphMemory}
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
  let kind=data.field_value(&["car","type"])?;
  let class = match kind.as_ref().and_then(|v| v.as_str()) {
      Some("police") => FourWheelClass::Police,
      Some("hatch") => FourWheelClass::Hatch,
      Some("sedan") => FourWheelClass::Sedan,
      Some("suv") => FourWheelClass::Suv,
      Some("estate") => FourWheelClass::Estate,
      Some("mini") => FourWheelClass::Mini,
      Some("mpv") => FourWheelClass::Mpv,
      Some("smallvan") => FourWheelClass::Smallvan,
      Some("classic") => FourWheelClass::Classic,
      Some("taxi") => FourWheelClass::Taxi,
      Some("coupe") => FourWheelClass::Coupe,
      Some("pickup") => FourWheelClass::Pickup,
      Some("van") => FourWheelClass::Van,
      Some("truck") => FourWheelClass::Truck,
      Some("artic") => FourWheelClass::Artic,
      Some("garbage") => FourWheelClass::Garbage,
      _ => return Ok(None),
  };
  // save.ts checks the JSON tags before this point. Lone JS surrogates
  // cannot match the catalogue, but must not poison a valid sibling paint.
  let saved = data.field_raw(&["car","variant"])?.context("missing saved variant")?;
  let model = if class.ordinary() {
      serde_json::from_str::<String>(saved.get()).ok()
          .and_then(|name| sop_core::vehicle::saved_model(class, &name))
  } else { None };
  let paint_raw = data.field_raw(&["car","paint"])?.context("missing saved paint")?;
  let paint = match class {
      FourWheelClass::Police => match serde_json::from_str::<String>(paint_raw.get()).ok() {
          Some(v) if v.is_empty() || v == sop_core::police::Livery::City.paint() => v,
          _ => sop_core::police::Livery::Silver.paint().to_owned(),
      },
      FourWheelClass::Garbage => "#e8701e".to_owned(),
      FourWheelClass::Taxi => sop_core::traffic::CityVehicle::PLAYER_TAXI_PAINT.to_owned(),
      _ => serde_json::from_str::<String>(paint_raw.get()).context("saved constructor paint is not UTF8")?,
  };
  // Already concrete profiles keep the existing strict restore path. Empty
  // paint must use the original palette roll, even with a known named model.
  if !paint.is_empty() && (model.is_some() ||
      (class == FourWheelClass::Van && saved.get().trim() == "null")) {
      return Ok(None);
  }
  ensure!(data.field_raw(&["car","box"])?.is_none(),"saved constructor box is not prepared; original retained");
  ensure!(paint.is_empty() || super::cycle::supported_paint(&paint),"saved constructor paint is not prepared");
  let dents=super::damage::read(data)?;ensure!(class==FourWheelClass::Police||!dents.ram(),"saved constructor ram is not prepared");
  Ok(Some(Self{class,model,paint,damage:car.damage,dents}))
 }
 pub fn resolve(mut self,source:&Arc<SaveData>,target:[f64;2],heading:f64,random:&mut SessionRandom,budget:&GraphBudget)->Result<(super::four_wheel::Restored,Choice)>{
  let memory=budget.reserve_memory(CHOICE_BYTES)?;
  let profile = if self.class == FourWheelClass::Police {
      let (profile, livery) = sop_core::traffic::source_police_profile(Some(&self.paint), &mut || random.draw())?;
      self.paint = livery.paint().to_owned();
      profile
  } else {
      let (chosen, paint) = sop_core::traffic::source_constructor_profile(self.class, &mut || random.draw())?;
      if self.paint.is_empty() { self.paint = paint.to_owned(); }
      match self.model {
          Some(name) => sop_core::vehicle::profile(self.class, Some(name)).context("saved Source variant disappeared")?,
          None => chosen,
      }
  };
  let name = if self.class.ordinary() && self.class != FourWheelClass::Van {
      profile.variant.as_ref().context("Source constructor did not choose a named variant")?.name.as_str()
  } else { "" };
  ensure!(name.len()<=128,"Source constructor choice name bound");
  let receipt=Choice(Arc::new(Receipt{source:Arc::downgrade(source),kind:Body::Road(self.class),name:name.to_owned(),paint:self.paint.clone(),_memory:memory}));
  let mut car=sop_core::driving::Car::from_profile(profile,target[0],target[1],heading).context("saved constructor pose")?;
  car.damage=self.damage;car.restore_dents(self.dents).map_err(|e|anyhow::anyhow!("saved constructor dents: {e:?}"))?;
  super::four_wheel::qualify(&car,&self.paint)?;
  Ok((super::four_wheel::Restored{car,support:Default::default(),paint:self.paint},receipt))
 }
}
impl Choice {
 /// Only the staged cycle reader can bind a newly resolved palette to a save.
 pub(super) fn cycle(source: &Arc<SaveData>, kind: sop_core::two_wheel::Kind, paint: &str, memory: GraphMemory) -> Self {
     Self(Arc::new(Receipt {
         source: Arc::downgrade(source), kind: Body::Cycle(kind), name: String::new(),
         paint: paint.to_owned(), _memory: memory,
     }))
 }
 pub const fn allocation_bytes()->usize{CHOICE_BYTES}
 pub const fn receipt_bytes()->usize{std::mem::size_of::<Receipt>()}

 pub fn owns(&self,data:&Arc<SaveData>)->bool{self.0.source.ptr_eq(&Arc::downgrade(data))}
 pub fn matches_descriptor(&self,data:&Arc<SaveData>,kind:&str,model:Option<&str>,paint:&str)->bool{self.owns(data)&&kind==self.0.kind.key()&&model==(!self.0.name.is_empty()).then_some(self.0.name.as_str())&&paint==self.0.paint}
}
/// Merge only actual qualified car fields; imported opaque siblings survive the
/// first capture. capture_new_vehicle still authenticates descriptor and damage.
pub fn replacement(data:&SaveData,actual:&serde_json::value::RawValue)->Result<Box<serde_json::value::RawValue>>{
 let old=data.field_raw(&["car"])?.context("constructor source car absent")?;
 let old=RawObject::parse(&old)?;let actual=RawObject::parse(actual)?;
 let mut patches=Vec::with_capacity(7);
 let cycle = actual.get("type").is_some_and(|v| matches!(v.get(), r#""bike""# | r#""moto""#));
 for key in ["type","paint","variant","damage","broken","blows","ram"] {
     if cycle && key == "ram" { continue; }
     let value=actual.get(key).context("actual constructor capture field absent")?;
     patches.push(SavePatch::from_raw(&[key],value.get()));
 }
 Ok(old.patched(patches)?)
}
