//! Canonical Source four-wheel restore/qualification and optional-field policy.
use anyhow::{Context,Result,ensure};
use super::{RawObject,SaveData,SavePatch,live::RestorePlan};
use sop_core::{driving::Car,support::Support,traffic::CityVehicle,vehicle::{self,BodyStyle,FourWheelClass,Profile}};
pub struct Restored {
    pub car: Car,
    pub support: Support,
    pub paint: String,
}
/// Source base Van and named ordinary SUV/Estate/Coupe/Pickup have undefined c.ram. Preserve
/// actual damage/blows and all opaque siblings while matching JSON omission.
pub fn source_optionals(data: SaveData) -> Result<SaveData> {
    let raw = data
        .field_raw(&["car"])?
        .context("captured ordinary car is absent")?;
    let car = RawObject::parse(&raw)?;
    ensure!(
        matches!(
            data.field_value(&["car", "type"])?
                .and_then(|v| v.as_str().map(str::to_owned))
                .as_deref(),
            Some("hatch" | "van" | "suv" | "estate" | "mini" | "mpv" | "smallvan" | "classic" | "coupe" | "pickup" | "taxi" | "bus" | "minibus" | "ambulance" | "fire" | "police" | "truck" | "artic" | "garbage")
        ),
        "captured ordinary type mismatch"
    );
    if data.field_value(&["car","type"])?.as_ref().and_then(|v|v.as_str())==Some("police")&&car.get("ram").is_some_and(|r|r.get()=="true"){return Ok(data);}
    ensure!(
        car.get("ram").is_none_or(|v| v.get() == "false"),
        "captured ordinary ram is unsupported"
    );
    let car = car.without("ram")?;
    Ok(data.patched([SavePatch::from_raw(&["car"], car.get())])?)
}
/// No constructor RNG is invented. Sedan None is the existing explicit native
/// base profile. Van None is its genuine source base (no VARIANTS.van exists).
/// Named families require their actual suv/estate/flat6/v8 catalogue records.
pub fn profile(class: FourWheelClass, name: Option<&str>) -> Result<Profile> {
    ensure!(
        matches!(
            class,
            FourWheelClass::Hatch | FourWheelClass::Sedan
                | FourWheelClass::Van
                | FourWheelClass::Suv
                | FourWheelClass::Estate
                | FourWheelClass::Mini | FourWheelClass::Mpv | FourWheelClass::Smallvan | FourWheelClass::Classic
                | FourWheelClass::Coupe
                | FourWheelClass::Pickup
                | FourWheelClass::Taxi
                | FourWheelClass::Bus | FourWheelClass::Minibus
                | FourWheelClass::Ambulance | FourWheelClass::Fire
                | FourWheelClass::Truck | FourWheelClass::Artic | FourWheelClass::Garbage
        ),
        "owned four-wheel class is not prepared"
    );
    let p = vehicle::profile(class, name).context("saved four-wheel variant is not prepared")?;
    ensure!(p.body_style==BodyStyle::Default && ((class.ordinary()&&(p.variant.is_some()||matches!(class,FourWheelClass::Hatch|FourWheelClass::Sedan|FourWheelClass::Van))) || (!class.ordinary()&&p.variant.is_none())),"saved four-wheel engine/body is not prepared");
    Ok(p)
}
pub fn qualify(car: &Car, paint: &str) -> Result<()> {
    ensure!(
        supported_paint(paint),
        "saved four-wheel paint is not prepared"
    );
    ensure!(
        (sop_core::traffic::CityVehicle::supported_player_four_wheel(car)||sop_core::traffic::CityVehicle::supported_bus_body(car)||CityVehicle::supported_ambulance_body(car)||CityVehicle::supported_fire_body(car)||CityVehicle::police_body_key_for(car,paint).is_some()||CityVehicle::supported_heavy_road_body(car)),
        "actual four-wheel profile differs from source catalogue"
    );
    ensure!(
        car.four_wheel()
            .is_none_or(|c| c.class != FourWheelClass::Taxi)
            || paint == CityVehicle::PLAYER_TAXI_PAINT,
        "actual Taxi owner paint must be source canonical yellow"
    );
    ensure!(!CityVehicle::supported_bus_body(car)||paint==CityVehicle::SOURCE_BUS_PAINT,"actual Source bus paint is fixed");
    ensure!(!CityVehicle::supported_fire_body(car)||paint==CityVehicle::SOURCE_FIRE_PAINT,"actual Source Fire paint is fixed");
    ensure!(!CityVehicle::supported_ambulance_body(car)||paint==CityVehicle::SOURCE_AMBULANCE_PAINT,"actual Source ambulance paint is fixed");
    ensure!(
        car.courier.is_none(),
        "owned four-wheel box is not prepared"
    );
    ensure!(
        car.damage_state().is_some_and(|d| !d.ram()||CityVehicle::supported_police_body(car)),
        "owned four-wheel ram is not prepared"
    );
    ensure!(
        car.bridge().is_some_and(|b| b.fatal().is_none())
            && car
                .physical
                .as_ref()
                .is_none_or(|p| p.fatal_rim().is_none()),
        "owned four-wheel failed query state is not prepared"
    );
    sop_core::driving::body_contact::validate(car)
        .map_err(|e| anyhow::anyhow!("owned four-wheel body: {e:?}"))?;
    Ok(())
}
pub fn read(
    data: &SaveData,
    plan: &RestorePlan,
    target: [f64; 2],
) -> Result<Option<Restored>> {
    read_with_hatch_paint(data,plan,target,None)
}
pub fn read_with_hatch_paint(data:&SaveData,plan:&RestorePlan,target:[f64;2],original_paint:Option<&str>)->Result<Option<Restored>> {
    let Some(candidate) = &plan.car else {
        return Ok(None);
    };
    if data.field_raw(&["car","type"])?.is_some_and(|r|serde_json::from_str::<String>(r.get()).is_ok_and(|v|v=="ambulance")){
        ensure!(data.field_raw(&["car","box"])?.is_none(),"saved ambulance box is not prepared; original retained");
        // TYPES fixes paint and has no VARIANTS. Ignore requested opaque fields
        // exactly like Source, retaining the original document until capture.
        let mut car=Car::from_profile(profile(FourWheelClass::Ambulance,None)?,target[0],target[1],plan.car_heading).context("saved Source ambulance pose")?;
        car.damage=candidate.damage;car.restore_dents(super::damage::read(data)?).map_err(|e|anyhow::anyhow!("saved ambulance dents: {e:?}"))?;
        qualify(&car,CityVehicle::SOURCE_AMBULANCE_PAINT)?;
        return Ok(Some(Restored{car,support:Support::default(),paint:CityVehicle::SOURCE_AMBULANCE_PAINT.into()}));
    }
    if data.field_raw(&["car","type"])?.is_some_and(|r|serde_json::from_str::<String>(r.get()).is_ok_and(|v|v=="fire")){
        ensure!(data.field_raw(&["car","box"])?.is_none(),"saved fire box is not prepared; original retained");
        // TYPES fixes paint and has no VARIANTS. Ignore requested opaque fields
        // exactly like Source, retaining the original document until capture.
        let mut car=Car::from_profile(profile(FourWheelClass::Fire,None)?,target[0],target[1],plan.car_heading).context("saved Source fire pose")?;
        car.damage=candidate.damage;car.restore_dents(super::damage::read(data)?).map_err(|e|anyhow::anyhow!("saved fire dents: {e:?}"))?;
        qualify(&car,CityVehicle::SOURCE_FIRE_PAINT)?;
        return Ok(Some(Restored{car,support:Support::default(),paint:CityVehicle::SOURCE_FIRE_PAINT.into()}));
    }
    // Source TYPES.bus/minibus force colour and have no VARIANTS records.
    // Ignore these requested fields without decoding opaque UTF16 paint/name;
    // retain the actual source document untouched until a later capture.
    let source_bus=data.field_raw(&["car","type"])?.and_then(|v|serde_json::from_str::<String>(v.get()).ok()).and_then(|v|match v.as_str(){"bus"=>Some(FourWheelClass::Bus),"minibus"=>Some(FourWheelClass::Minibus),_=>None});
    if let Some(class)=source_bus{
        ensure!(data.field_raw(&["car","box"])?.is_none(),"saved Bus box is not prepared; original retained");
        let mut car=Car::from_profile(profile(class,None)?,target[0],target[1],plan.car_heading).context("saved Source Bus pose")?;
        car.damage=candidate.damage;car.restore_dents(super::damage::read(data)?).map_err(|e|anyhow::anyhow!("saved Bus dents: {e:?}"))?;
        qualify(&car,CityVehicle::SOURCE_BUS_PAINT)?;
        return Ok(Some(Restored{car,support:Support::default(),paint:CityVehicle::SOURCE_BUS_PAINT.into()}));
    }
    // Source ignores requested Taxi paint. Decode only type/variant here, so an
    // opaque UTF16 saved paint does not prevent preparing the canonical body.
    // The authoritative document and exact selected-load auto stay unchanged.
    if data.field_raw(&["car", "type"])?.is_some_and(|raw| {
        serde_json::from_str::<String>(raw.get()).is_ok_and(|value| value == "taxi")
    }) {
        ensure!(
            data.field_raw(&["car", "box"])?.is_none(),
            "saved Taxi box is not prepared; original retained"
        );
        let name = data.field_value(&["car", "variant"])?;
        let name = name.as_ref().and_then(|v| v.as_str());
        let p = profile(FourWheelClass::Taxi, name)?;
        let mut car = Car::from_profile(p, target[0], target[1], plan.car_heading)
            .context("saved Taxi pose is invalid")?;
        car.damage = candidate.damage;
        car.restore_dents(super::damage::read(data)?)
            .map_err(|e| anyhow::anyhow!("saved Taxi dents: {e:?}"))?;
        qualify(&car, CityVehicle::PLAYER_TAXI_PAINT)?;
        return Ok(Some(Restored {
            car,
            support: Support::default(),
            paint: CityVehicle::PLAYER_TAXI_PAINT.into(),
        }));
    }
    let Some(desc) = &candidate.descriptor else {
        return Ok(None);
    };
    // The historical original Hatch has no City ID in Source saves. Preserve
    // that exact default/paint path; named or other-painted bodies are owned.
    if desc.type_key=="hatch" && desc.model.is_none() && original_paint.is_none_or(|p|p==desc.paint) {return Ok(None);}
    let class = match desc.type_key.as_str() {
        "hatch" => FourWheelClass::Hatch,
        "sedan" => FourWheelClass::Sedan,
        "van" => FourWheelClass::Van,
        "suv" => FourWheelClass::Suv,
        "estate" => FourWheelClass::Estate,
        "mini" => FourWheelClass::Mini,
        "mpv" => FourWheelClass::Mpv,
        "smallvan" => FourWheelClass::Smallvan,
        "classic" => FourWheelClass::Classic,
        "coupe" => FourWheelClass::Coupe,
        "pickup" => FourWheelClass::Pickup,
        "bus"=>FourWheelClass::Bus,
        "minibus"=>FourWheelClass::Minibus,
        "truck"=>FourWheelClass::Truck,
        "artic"=>FourWheelClass::Artic,
        "garbage"=>FourWheelClass::Garbage,
        _ => return Ok(None),
    };
    ensure!(
        data.field_raw(&["car", "box"])?.is_none(),
        "saved four-wheel box is not prepared; original retained"
    );
    let p = profile(class, desc.model.as_deref())?;
    let mut car = Car::from_profile(p, target[0], target[1], plan.car_heading)
        .context("saved four-wheel pose is invalid")?;
    car.damage = candidate.damage;
    car.restore_dents(super::damage::read(data)?)
        .map_err(|e| anyhow::anyhow!("saved four-wheel dents: {e:?}"))?;
    qualify(&car, &desc.paint)?;
    Ok(Some(Restored {
        car,
        support: Support::default(),
        paint: desc.paint.clone(),
    }))
}

pub fn supported_paint(paint: &str) -> bool {
    paint.len() == 7
        && paint.starts_with('#')
        && paint.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
}

/// Called only for a matching actual captured car lifetime. Keep the generic
/// adapter's descriptor checks intact: normalize ONLY the ignored source Taxi
/// paint after exact baseline+qualified actual Taxi type/variant checks.
pub fn taxi_capture_baseline(
    data: &SaveData,
    descriptor: super::live::QualifiedCarDescriptor<'_>,
) -> Result<SaveData> {
    ensure!(
        descriptor.type_key == "taxi"
            && descriptor.paint == CityVehicle::PLAYER_TAXI_PAINT
            && descriptor.model.is_some() && profile(FourWheelClass::Taxi,descriptor.model).is_ok(),
        "actual Taxi descriptor is not qualified"
    );
    ensure!(
        data.field_value(&["car", "type"])? == Some(serde_json::json!("taxi"))
            && data.field_value(&["car", "variant"])?
                == Some(serde_json::json!(descriptor.model)),
        "Taxi normalization cannot repair a foreign baseline descriptor"
    );
    Ok(data.patched([SavePatch::set(
        &["car", "paint"],
        serde_json::json!(CityVehicle::PLAYER_TAXI_PAINT),
    )])?)
}

/// Source bus TYPES fixes paint and has no saved variant or Car.line.
/// Only normalize ignored fields on the same actual qualified body lifetime.
pub fn bus_capture_baseline(data:&SaveData,descriptor:super::live::QualifiedCarDescriptor<'_>)->Result<SaveData>{
    ensure!(matches!(descriptor.type_key,"bus"|"minibus")&&descriptor.paint==CityVehicle::SOURCE_BUS_PAINT&&descriptor.model.is_none(),"actual Bus descriptor is not qualified");
    ensure!(data.field_raw(&["car","type"])?.is_some_and(|r|serde_json::from_str::<String>(r.get()).is_ok_and(|v|v==descriptor.type_key)),"Bus normalization cannot repair a foreign baseline");
    Ok(data.patched([SavePatch::set(&["car","paint"],serde_json::json!(CityVehicle::SOURCE_BUS_PAINT)),SavePatch::set(&["car","variant"],serde_json::json!(null))])?)
}
