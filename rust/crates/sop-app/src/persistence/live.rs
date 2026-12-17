//! Pure source SaveData adapters, preserving existing authoritative raw state or
//! composing a fresh document from complete caller-owned inputs. These functions
//! never stream tiles, change a Game, choose a model or write a storage slot.
mod fresh;
use super::{DecodeError, SaveData, SavePatch};
pub use fresh::{
    FreshCaptureInput, FreshCar, FreshTicket, QualifiedCarInput, capture_fresh, capture_new_vehicle,
};
use serde_json::{Value, json, value::RawValue};
use sop_core::{
    clock::Clock,
    health::Health,
    money::{HeldTicket, ResumeVitals, Wallet},
};
use sop_world::{
    MapIndex,
    geo::{compass_from_heading, heading_from_compass},
};
use std::{error::Error, fmt};

#[derive(Debug)]
pub enum AdapterError {
    Save(DecodeError),
    Projection(String),
    WrongArea,
    InvalidLiveField(&'static str),
    MissingLiveField(&'static str),
    InvalidBaseline(&'static str),
    CarDescriptorMismatch,
    TicketLifecycleMismatch,
}
impl fmt::Display for AdapterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Save(e) => write!(f, "{e}"),
            Self::Projection(e) => write!(f, "save geography: {e}"),
            Self::WrongArea => f.write_str("save area does not match map index"),
            Self::InvalidLiveField(field) => write!(f, "invalid live save field: {field}"),
            Self::MissingLiveField(field) => {
                write!(f, "missing qualified live save field: {field}")
            }
            Self::InvalidBaseline(field) => write!(f, "invalid save baseline field: {field}"),
            Self::CarDescriptorMismatch => {
                f.write_str("live car descriptor does not match saved car")
            }
            Self::TicketLifecycleMismatch => {
                f.write_str("live ticket does not match its explicit capture lifecycle")
            }
        }
    }
}
impl Error for AdapterError {}
impl From<DecodeError> for AdapterError {
    fn from(e: DecodeError) -> Self {
        Self::Save(e)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LocalPose {
    pub east: f64,
    pub north: f64,
    /// Source actor heading in radians, east = zero, north = +pi/2.
    pub heading: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarDescriptor {
    pub type_key: String,
    pub paint: String,
    pub model: Option<String>,
}

#[derive(Clone, Debug)]
pub struct SavedCarCandidate {
    pub raw: Box<RawValue>,
    /// None if a source string is not representable as UTF-8. Even Some does not
    /// establish model support; the host must resolve its actual registry.
    pub descriptor: Option<CarDescriptor>,
    pub damage: f64,
}

#[derive(Clone, Debug)]
pub struct RestorePlan {
    pub target: [f64; 2],
    /// Choose only after country readiness and an actual world.hasAt check.
    pub unavailable_fallback: [f64; 2],
    /// Source resume uses this heading only when it creates a supported car.
    /// On foot, source teleport does not assign the saved heading to the walker.
    pub car_heading: f64,
    pub clock_t: f64,
    pub night: bool,
    pub vitals: ResumeVitals,
    pub held_ticket: Option<HeldTicket>,
    pub car: Option<SavedCarCandidate>,
}

/// No mutation, including for an unresolved/unsupported saved model. Weather,
/// jobs, reputation and other opaque fields remain in the caller's SaveData.
pub fn prepare_restore(source: &SaveData, index: &MapIndex) -> Result<RestorePlan, AdapterError> {
    area(source, index)?;
    if !index
        .origin
        .iter()
        .chain(&index.size)
        .all(|v| v.is_finite())
        || index.size.iter().any(|v| *v <= 0.0)
    {
        return Err(AdapterError::Projection("invalid map coordinates".into()));
    }
    let projection = index.projection().map_err(projection_error)?;
    let position = source.position();
    let target = projection
        .to_local(position.lon, position.lat)
        .map_err(projection_error)?;
    // Source clamp is max(a,min(b,v)); unlike f64::clamp it permits b<a.
    let unavailable_fallback = std::array::from_fn(|i| {
        (-index.origin[i] + 40.0).max((index.size[i] - index.origin[i] - 40.0).min(target[i]))
    });
    let clock_t = source.clock();
    let clock = Clock {
        t: clock_t,
        linked_time: false,
    };
    let raw_car = required_raw(source, &["car"], "car")?;
    let car = if raw_car.get().trim() == "null" {
        None
    } else {
        Some(SavedCarCandidate {
            raw: raw_car,
            descriptor: descriptor(source)?,
            damage: number(source, &["car", "damage"], "car.damage")?,
        })
    };
    Ok(RestorePlan {
        target,
        unavailable_fallback,
        car_heading: heading_from_compass(position.heading).map_err(projection_error)?,
        clock_t,
        night: clock.night(),
        vitals: ResumeVitals::from_source(
            number(source, &["money"], "money")?,
            number(source, &["health"], "health")?,
            number(source, &["heat"], "heat")?,
        ),
        held_ticket: ticket(source)?,
        car,
    })
}

/// main.ts resume checks Object.hasOwn(TYPES, type) *after* restoring
/// the player and the world. Keep the opaque candidate in prepare_restore
/// for save inspection, but do not build a car or spend RNG for a stale type.
/// A recognized type still needs full host admission, even if its paint
/// or variant cannot be represented as UTF-8.
pub fn prepare_resume(source: &SaveData, index: &MapIndex) -> Result<RestorePlan, AdapterError> {
    let mut plan = prepare_restore(source, index)?;
    if plan.car.is_some() {
        let kind = required_raw(source, &["car", "type"], "car.type")?;
        if !source_car_type(kind.get()) {
            plan.car = None;
        }
    }
    Ok(plan)
}

fn source_car_type(raw: &str) -> bool {
    // All sixteen four-wheel serde names are the original TYPES keys.
    // A lone JS surrogate cannot equal any of those names or either cycle.
    serde_json::from_str::<sop_core::vehicle::FourWheelClass>(raw).is_ok()
        || serde_json::from_str::<String>(raw).is_ok_and(|s| matches!(s.as_str(), "bike" | "moto"))
}

#[test]
fn source_type_membership_is_exact_and_case_sensitive() {
    for name in [
        "hatch", "sedan", "coupe", "estate", "suv", "van", "taxi", "pickup", "mini", "mpv", "smallvan", "classic",
        "police", "bike", "moto", "truck", "artic", "bus", "minibus", "fire",
        "ambulance", "garbage",
    ] {
        assert!(source_car_type(&serde_json::to_string(name).unwrap()), "{name}");
    }
    assert!(source_car_type(r#""ha\u0074ch""#));
    for raw in [r#""Bike""#, r#""constructor""#, r#""__proto__""#, r#""\ud800""#] {
        assert!(!source_car_type(raw));
    }
}

/// The host asserts this is its actual occupied and supported model, rather than
/// inferring a type/paint/model from geometry or an unresolved save candidate.
#[derive(Clone, Copy, Debug)]
pub struct QualifiedCarDescriptor<'a> {
    pub type_key: &'a str,
    pub paint: &'a str,
    pub model: Option<&'a str>,
}

#[derive(Clone, Copy, Debug)]
pub enum CarCapture<'a> {
    /// Only valid when the baseline already has no saved car.
    StillOnFoot,
    /// Explicit completed exit/discard/burnt-car transition; clears the saved car.
    Exited,
    /// This slice updates only an existing, matching car's damage.
    Occupied {
        descriptor: QualifiedCarDescriptor<'a>,
        damage: f64,
    },
}

#[derive(Clone, Copy, Debug)]
pub enum TicketCapture {
    /// Requires the live numeric ticket to match; retains the raw subtree/extras.
    Unchanged,
    /// Explicit new purchase replaces all previous ticket fields, as source does.
    Purchased,
    /// Both explicit clear forms require that the wallet no longer holds a ticket.
    Expired,
    Cleared,
}

pub struct CaptureInput<'a> {
    pub at: f64,
    /// Caller selects the source capture actor: unburnt occupied car, else walker.
    pub pose: LocalPose,
    pub clock: &'a Clock,
    pub wallet: &'a Wallet,
    pub health: &'a Health,
    pub car: CarCapture<'a>,
    pub ticket: TicketCapture,
}

/// Patch only implemented fields on an existing save. No new-game defaults,
/// unsupported-system serialization or implicit car/ticket lifecycle changes.
/// The host owns source settled/playing/saving eligibility before calling this.
pub fn capture_existing(
    source: &SaveData,
    index: &MapIndex,
    input: CaptureInput<'_>,
) -> Result<SaveData, AdapterError> {
    area(source, index)?;
    for (field, value) in [
        ("at", input.at),
        ("actor.east", input.pose.east),
        ("actor.north", input.pose.north),
        ("actor.heading", input.pose.heading),
        ("clock", input.clock.t),
        ("money", input.wallet.balance),
        ("health", input.health.value),
    ] {
        if !value.is_finite() {
            return Err(AdapterError::InvalidLiveField(field));
        }
    }
    if !(0.0..sop_core::clock::WEEK).contains(&input.clock.t) {
        return Err(AdapterError::InvalidLiveField("clock"));
    }
    let projection = index.projection().map_err(projection_error)?;
    let [lon, lat] = projection
        .to_lon_lat(input.pose.east, input.pose.north)
        .map_err(projection_error)?;
    let heading = compass_from_heading(input.pose.heading).map_err(projection_error)?;
    let mut patches = vec![
        SavePatch::set(&["at"], json!(input.at)),
        SavePatch::set(&["lat"], json!(lat)),
        SavePatch::set(&["lon"], json!(lon)),
        SavePatch::set(&["heading"], json!(heading)),
        SavePatch::set(&["clock"], json!(input.clock.t)),
        SavePatch::set(&["money"], json!(input.wallet.balance)),
        SavePatch::set(&["health"], json!(input.health.value)),
    ];
    let baseline_car = required_raw(source, &["car"], "car")?;
    match input.car {
        CarCapture::StillOnFoot if baseline_car.get().trim() != "null" => {
            return Err(AdapterError::MissingLiveField(
                "resolved car or explicit exit",
            ));
        }
        CarCapture::StillOnFoot => {}
        CarCapture::Exited => patches.push(SavePatch::set(&["car"], Value::Null)),
        CarCapture::Occupied {
            descriptor: live,
            damage,
        } => {
            if !damage.is_finite() {
                return Err(AdapterError::InvalidLiveField("car.damage"));
            }
            if baseline_car.get().trim() == "null" {
                return Err(AdapterError::MissingLiveField("saved car baseline"));
            }
            let saved = descriptor(source)?
                .ok_or(AdapterError::MissingLiveField("UTF-8 car descriptor"))?;
            if saved.type_key != live.type_key
                || saved.paint != live.paint
                || saved.model.as_deref() != live.model
            {
                return Err(AdapterError::CarDescriptorMismatch);
            }
            patches.push(SavePatch::set(&["car", "damage"], json!(damage)));
        }
    }
    match input.ticket {
        TicketCapture::Unchanged => {
            if ticket(source)? != input.wallet.held() {
                return Err(AdapterError::TicketLifecycleMismatch);
            }
        }
        TicketCapture::Purchased => {
            let t = input
                .wallet
                .held()
                .ok_or(AdapterError::TicketLifecycleMismatch)?;
            if !t.from.is_finite() || !t.minutes.is_finite() || t.minutes <= 0.0 {
                return Err(AdapterError::InvalidLiveField("ticket"));
            }
            patches.push(SavePatch::set(
                &["ticket"],
                json!({"from":t.from,"minutes":t.minutes}),
            ));
        }
        TicketCapture::Expired | TicketCapture::Cleared => {
            if input.wallet.held().is_some() {
                return Err(AdapterError::TicketLifecycleMismatch);
            }
            patches.push(SavePatch::set(&["ticket"], Value::Null));
        }
    }
    source.patched(patches).map_err(AdapterError::Save)
}

fn projection_error(e: impl fmt::Display) -> AdapterError {
    AdapterError::Projection(e.to_string())
}
fn area(source: &SaveData, index: &MapIndex) -> Result<(), AdapterError> {
    if source.matches_area(&index.area) {
        Ok(())
    } else {
        Err(AdapterError::WrongArea)
    }
}
fn required_raw(
    source: &SaveData,
    path: &[&str],
    name: &'static str,
) -> Result<Box<RawValue>, AdapterError> {
    source
        .field_raw(path)?
        .ok_or(AdapterError::InvalidBaseline(name))
}
fn number(source: &SaveData, path: &[&str], name: &'static str) -> Result<f64, AdapterError> {
    source
        .field_value(path)?
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite())
        .ok_or(AdapterError::InvalidBaseline(name))
}
fn ticket(source: &SaveData) -> Result<Option<HeldTicket>, AdapterError> {
    let raw = required_raw(source, &["ticket"], "ticket")?;
    if raw.get().trim() == "null" {
        return Ok(None);
    }
    Ok(Some(HeldTicket {
        from: number(source, &["ticket", "from"], "ticket.from")?,
        minutes: number(source, &["ticket", "minutes"], "ticket.minutes")?,
    }))
}
fn descriptor(source: &SaveData) -> Result<Option<CarDescriptor>, AdapterError> {
    let mut fields = Vec::with_capacity(3);
    for name in ["type", "paint", "variant"] {
        match source.field_value(&["car", name]) {
            Ok(Some(value)) => fields.push(value),
            Err(DecodeError::ValueViewUnavailable) => return Ok(None),
            Err(e) => return Err(e.into()),
            Ok(None) => return Err(AdapterError::InvalidBaseline("car descriptor")),
        }
    }
    let type_key = fields[0]
        .as_str()
        .ok_or(AdapterError::InvalidBaseline("car.type"))?
        .to_owned();
    let paint = fields[1]
        .as_str()
        .ok_or(AdapterError::InvalidBaseline("car.paint"))?
        .to_owned();
    let model = if fields[2].is_null() {
        None
    } else {
        Some(
            fields[2]
                .as_str()
                .ok_or(AdapterError::InvalidBaseline("car.variant"))?
                .to_owned(),
        )
    };
    Ok(Some(CarDescriptor {
        type_key,
        paint,
        model,
    }))
}
