//! Fresh source-v2 composition from complete caller-owned state. No gameplay
//! defaults, model inference, storage writes or live mutations.
use super::{
    AdapterError, CaptureInput, CarCapture, LocalPose, QualifiedCarDescriptor, capture_existing,
    descriptor, number, ticket,
};
use crate::persistence::{DecodeLimits, SaveData, SavePatch, decode, json as raw_json};
use serde_json::{json, value::RawValue};
use sop_core::{clock::Clock, health::Health, money::Wallet};
use sop_world::{MapIndex, geo::compass_from_heading};
use std::borrow::Cow;

/// Host-qualified actual vehicle, with its complete available source car fields.
/// Required fields are type/paint/variant/damage; optional keys remain omitted
/// when undefined. No missing colour/model/vehicle state is filled in here.
#[derive(Clone, Copy, Debug)]
pub struct QualifiedCarInput<'a> {
    pub descriptor: QualifiedCarDescriptor<'a>,
    pub raw: &'a RawValue,
}
#[derive(Clone, Copy, Debug)]
pub enum FreshCar<'a> {
    OnFoot,
    Occupied(QualifiedCarInput<'a>),
}
#[derive(Clone, Copy, Debug)]
pub enum FreshTicket<'a> {
    Absent,
    /// Preserves all source held-ticket fields, including opaque metadata.
    HeldRaw(&'a RawValue),
    /// Explicit new purchase creates only the source from/minutes object.
    Purchased,
}

/// Every required source subsystem is supplied explicitly; intentionally no
/// Default implementation. The host owns new-game policies and capture eligibility.
pub struct FreshCaptureInput<'a> {
    pub at: f64,
    pub pose: LocalPose,
    pub clock: &'a Clock,
    pub wallet: &'a Wallet,
    pub health: &'a Health,
    pub street: &'a RawValue,
    pub heat: f64,
    pub season: Option<f64>,
    pub weather: &'a RawValue,
    pub jobs: &'a RawValue,
    pub rep: &'a RawValue,
    pub car: FreshCar<'a>,
    pub ticket: FreshTicket<'a>,
}

pub fn capture_fresh(
    index: &MapIndex,
    input: FreshCaptureInput<'_>,
) -> Result<SaveData, AdapterError> {
    let limits = DecodeLimits::default();
    for (field, n) in [
        ("at", input.at),
        ("actor.east", input.pose.east),
        ("actor.north", input.pose.north),
        ("actor.heading", input.pose.heading),
        ("clock", input.clock.t),
        ("money", input.wallet.balance),
        ("health", input.health.value),
        ("heat", input.heat),
    ] {
        if !n.is_finite() {
            return Err(AdapterError::InvalidLiveField(field));
        }
    }
    if !(0.0..sop_core::clock::WEEK).contains(&input.clock.t) {
        return Err(AdapterError::InvalidLiveField("clock"));
    }
    if input.season.is_some_and(|n| !n.is_finite()) {
        return Err(AdapterError::InvalidLiveField("season"));
    }
    if index.area.len() > limits.max_bytes {
        return Err(crate::persistence::DecodeError::ResourceLimit.into());
    }
    let projection = index.projection().map_err(super::projection_error)?;
    let [lon, lat] = projection
        .to_lon_lat(input.pose.east, input.pose.north)
        .map_err(super::projection_error)?;
    let heading = compass_from_heading(input.pose.heading).map_err(super::projection_error)?;
    let car = match input.car {
        FreshCar::OnFoot => "null",
        FreshCar::Occupied(car) => {
            if car.raw.get().trim() == "null" {
                return Err(AdapterError::MissingLiveField("qualified car data"));
            }
            car.raw.get()
        }
    };
    let held_ticket;
    let ticket_raw = match input.ticket {
        FreshTicket::Absent => {
            if input.wallet.held().is_some() {
                return Err(AdapterError::TicketLifecycleMismatch);
            }
            "null"
        }
        FreshTicket::HeldRaw(raw) => {
            if input.wallet.held().is_none() {
                return Err(AdapterError::TicketLifecycleMismatch);
            }
            raw.get()
        }
        FreshTicket::Purchased => {
            let ticket = input
                .wallet
                .held()
                .ok_or(AdapterError::TicketLifecycleMismatch)?;
            if !ticket.from.is_finite() || !ticket.minutes.is_finite() || ticket.minutes <= 0.0 {
                return Err(AdapterError::InvalidLiveField("ticket"));
            }
            held_ticket = json!({"from":ticket.from,"minutes":ticket.minutes}).to_string();
            &held_ticket
        }
    };
    // Check aggregate raw size before cloning opaque state. Each field remains a
    // flat RawValue, so rejection/drop does not walk unknown recursive Values.
    let raw_fields = [
        ("street", input.street.get()),
        ("car", car),
        ("ticket", ticket_raw),
        ("weather", input.weather.get()),
        ("jobs", input.jobs.get()),
        ("rep", input.rep.get()),
    ];
    let mut bytes = 2usize;
    for (key, raw) in raw_fields {
        bytes = bytes
            .saturating_add(key.len() + 4)
            .saturating_add(raw.len());
        if bytes > limits.max_bytes {
            return Err(crate::persistence::DecodeError::ResourceLimit.into());
        }
    }
    let mut fields: Vec<(&str, Cow<'_, str>)> = vec![
        ("v", Cow::Borrowed("2")),
        ("area", Cow::Owned(json!(index.area).to_string())),
        ("at", Cow::Owned(json!(input.at).to_string())),
        ("lat", Cow::Owned(json!(lat).to_string())),
        ("lon", Cow::Owned(json!(lon).to_string())),
        ("heading", Cow::Owned(json!(heading).to_string())),
        ("money", Cow::Owned(json!(input.wallet.balance).to_string())),
        ("health", Cow::Owned(json!(input.health.value).to_string())),
        ("heat", Cow::Owned(json!(input.heat).to_string())),
        ("clock", Cow::Owned(json!(input.clock.t).to_string())),
    ];
    if let Some(season) = input.season {
        fields.push(("season", Cow::Owned(json!(season).to_string())));
    }
    fields.extend(
        raw_fields
            .into_iter()
            .map(|(key, raw)| (key, Cow::Borrowed(raw))),
    );
    let mut object = raw_json::Object::parse("{}", limits)?;
    for (key, value) in fields {
        // RawValue alone establishes syntax, but the save decoder additionally
        // checks explicit depth/member limits and all nested source semantics.
        object.set(key, raw_json::raw_value(value.into_owned())?)?;
        object.bounded_size(limits)?;
    }
    let save = decode(&object.encode())?;
    if let FreshCar::Occupied(car) = input.car {
        match_car(&save, car.descriptor)?;
    }
    if ticket(&save)? != input.wallet.held() {
        return Err(AdapterError::TicketLifecycleMismatch);
    }
    Ok(save)
}

/// An explicit actual vehicle transition can replace a saved car. Old Occupied
/// capture continues requiring its existing baseline; no implicit inference.
pub fn capture_new_vehicle(
    source: &SaveData,
    index: &MapIndex,
    input: CaptureInput<'_>,
    car: QualifiedCarInput<'_>,
) -> Result<SaveData, AdapterError> {
    super::area(source, index)?;
    if car.raw.get().trim() == "null" {
        return Err(AdapterError::MissingLiveField("qualified car data"));
    }
    let CarCapture::Occupied {
        descriptor: live,
        damage,
    } = input.car
    else {
        return Err(AdapterError::MissingLiveField("new occupied vehicle"));
    };
    if live.type_key != car.descriptor.type_key
        || live.paint != car.descriptor.paint
        || live.model != car.descriptor.model
    {
        return Err(AdapterError::CarDescriptorMismatch);
    }
    let baseline = source.patched([SavePatch::from_raw(&["car"], car.raw.get())])?;
    match_car(&baseline, car.descriptor)?;
    if number(&baseline, &["car", "damage"], "car.damage")? != damage {
        return Err(AdapterError::InvalidLiveField(
            "qualified car damage mismatch",
        ));
    }
    capture_existing(&baseline, index, input)
}

fn match_car(source: &SaveData, live: QualifiedCarDescriptor<'_>) -> Result<(), AdapterError> {
    let saved =
        descriptor(source)?.ok_or(AdapterError::MissingLiveField("UTF-8 car descriptor"))?;
    if saved.type_key != live.type_key
        || saved.paint != live.paint
        || saved.model.as_deref() != live.model
    {
        return Err(AdapterError::CarDescriptorMismatch);
    }
    Ok(())
}
