//! Owned, disjoint source chassis state. No four-wheel specification on bikes.
use crate::{two_wheel, vehicle};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VehicleKind {
    FourWheel(vehicle::FourWheelClass),
    TwoWheel(two_wheel::Kind),
}

#[derive(Clone, Debug)]
pub struct FourWheelState {
    pub class: vehicle::FourWheelClass,
    pub body_style: vehicle::BodyStyle,
    pub variant: Option<vehicle::VariantIdentity>,
    pub physical_spec: vehicle::PhysicalSpec,
    pub axles: vehicle::Axles,
    pub toughness: f64,
    pub(super) dents: crate::damage::DentState,
    pub(super) rollover: Option<crate::rollover::Rollover>,
    pub(super) lean: f64,
    pub(super) bridge: super::bridge::State,
}
impl FourWheelState {
    pub fn damage_state(&self) -> &crate::damage::DentState {
        &self.dents
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TwoWheelState {
    /// Source render-history only; source saves do not retain lastH.
    #[serde(skip)]
    pub last_h: Option<f64>,
    pub wheels: Option<two_wheel::TwoWheel>,
    pub fell: Option<two_wheel::Fall>,
    pub tipped: Option<i8>,
    pub lean: f64,
    pub pedaling: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(try_from = "Wire", into = "Wire")]
pub(super) enum Chassis {
    FourWheel(Box<FourWheelState>),
    TwoWheel(two_wheel::Kind, TwoWheelState),
}

impl Default for Chassis {
    fn default() -> Self {
        Self::from_profile(vehicle::profile(Default::default(), None).unwrap())
    }
}
impl Chassis {
    pub fn from_profile(p: vehicle::Profile) -> Self {
        Self::FourWheel(Box::new(FourWheelState {
            class: p.class,
            body_style: p.body_style,
            variant: p.variant,
            physical_spec: p.spec,
            axles: p.axles,
            toughness: p.toughness,
            dents: Default::default(),
            rollover: None,
            lean: 0.,
            bridge: Default::default(),
        }))
    }
}

// Preserve the source-flat legacy four-wheel snapshot fields. A real `two`
// discriminator selects a distinct state, and cannot fall back to Hatch when
// malformed or accompanied by hidden four-wheel parameters.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Wire {
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present_kind"
    )]
    two: Option<two_wheel::Kind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    two_state: Option<TwoWheelState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    class: Option<vehicle::FourWheelClass>,
    #[serde(skip_serializing_if = "Option::is_none")]
    body_style: Option<vehicle::BodyStyle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    variant: Option<vehicle::VariantIdentity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    physical_spec: Option<vehicle::PhysicalSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    axles: Option<vehicle::Axles>,
    #[serde(skip_serializing_if = "Option::is_none")]
    dents: Option<crate::damage::DentState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rollover: Option<crate::rollover::Snapshot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lean: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bridge: Option<super::bridge::State>,
}
fn present_kind<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<two_wheel::Kind>, D::Error> {
    two_wheel::Kind::deserialize(d).map(Some)
}
impl TryFrom<Wire> for Chassis {
    type Error = &'static str;
    fn try_from(w: Wire) -> Result<Self, Self::Error> {
        if let Some(kind) = w.two {
            if w.class.is_some()
                || w.body_style.is_some()
                || w.variant.is_some()
                || w.physical_spec.is_some()
                || w.axles.is_some()
                || w.dents.is_some()
                || w.rollover.is_some()
                || w.lean.is_some()
                || w.bridge.is_some()
            {
                return Err("two-wheel snapshot contains four-wheel chassis fields");
            }
            let state = w.two_state.unwrap_or_default();
            if !state.lean.is_finite() || state.tipped.is_some_and(|side| side != -1 && side != 1) {
                return Err("invalid two-wheel body state");
            }
            Ok(Self::TwoWheel(kind, state))
        } else {
            if w.two_state.is_some() {
                return Err("two-wheel state without its kind");
            }
            let p = vehicle::profile_with_style(
                w.class.unwrap_or_default(),
                w.body_style.unwrap_or_default(),
                w.variant.as_ref().map(|v| v.name.as_str()),
            )
            .ok_or("unknown four-wheel body or variant")?;
            if w.variant != p.variant
                || w.physical_spec.is_some_and(|s| s != p.spec)
                || w.axles.is_some_and(|a| a != p.axles)
            {
                return Err("four-wheel snapshot does not match its source profile");
            }
            let rollover = w
                .rollover
                .map(|s| crate::rollover::Rollover::restore(&p, s))
                .transpose()
                .map_err(|_| "invalid source rollover snapshot")?;
            let lean = w.lean.unwrap_or(0.);
            if !lean.is_finite() {
                return Err("nonfinite source car lean");
            }
            if w.bridge.is_some_and(|b| !b.valid()) {
                return Err("invalid source bridge state");
            }
            let mut chassis = Self::from_profile(p);
            if let Chassis::FourWheel(c) = &mut chassis {
                c.dents = w.dents.unwrap_or_default();
                c.rollover = rollover;
                c.lean = lean;
                c.bridge = w.bridge.unwrap_or_default();
            }
            Ok(chassis)
        }
    }
}
impl From<Chassis> for Wire {
    fn from(c: Chassis) -> Self {
        match c {
            Chassis::FourWheel(c) => Self {
                class: Some(c.class),
                body_style: Some(c.body_style),
                variant: c.variant,
                physical_spec: Some(c.physical_spec),
                axles: Some(c.axles),
                dents: if c.dents == Default::default() {
                    None
                } else {
                    Some(c.dents)
                },
                rollover: c.rollover.map(|r| r.snapshot()),
                lean: if c.lean == 0. { None } else { Some(c.lean) },
                bridge: if c.bridge.is_default() {
                    None
                } else {
                    Some(c.bridge)
                },
                ..Self::default()
            },
            Chassis::TwoWheel(kind, state) => Self {
                two: Some(kind),
                two_state: Some(state),
                ..Self::default()
            },
        }
    }
}

#[derive(Deserialize)]
pub(super) struct BodyWire {
    #[serde(flatten)]
    chassis: Chassis,
    #[serde(default)]
    share: Option<crate::bike_share::Share>,
    #[serde(default)]
    rider: Option<crate::crowd::Look>,
    #[serde(default)]
    courier: Option<super::cycle::bags::BagColour>,
    #[serde(default)]
    interaction_geometry: Option<crate::interaction::VehicleGeometry>,
    #[serde(default)]
    door: Option<[f32; 8]>,
    x: f64,
    y: f64,
    h: f64,
    vx: f64,
    vy: f64,
    w: f64,
    #[serde(default)]
    spin: f64,
    braking: bool,
    skid_front: f64,
    skid_back: f64,
    damage: f64,
    #[serde(default)]
    burnt: Option<bool>,
    steer: f64,
    roll: f64,
    pitch: f64,
    origin: [f64; 3],
    axes: [[f64; 3]; 3],
    travel: [f64; 4],
}
impl TryFrom<BodyWire> for super::Car {
    type Error = &'static str;
    fn try_from(w: BodyWire) -> Result<Self, Self::Error> {
        if w.share.as_ref().is_some_and(|s| {
            !matches!(w.chassis, Chassis::TwoWheel(two_wheel::Kind::Bike, _))
                || s.system >= 16
                || s.station.as_ref().is_some_and(|id| {
                    id.is_empty() || id.len() > crate::bike_share::MAX_STATION_BYTES
                })
        }) {
            return Err("source share requires a valid bike station association");
        }
        if (w.rider.is_some() || w.courier.is_some()) && !matches!(w.chassis, Chassis::TwoWheel(..))
        {
            return Err("rider/box requires a two-wheel chassis");
        }
        if w.rider
            .is_some_and(|r| r.hex.into_iter().any(|c| c > 0xffffff))
        {
            return Err("invalid source rider colour");
        }
        if !w.spin.is_finite() {
            return Err("nonfinite source spin");
        }
        let geometry = match &w.chassis {
            Chassis::FourWheel(c) => {
                if c.dents.ram() && c.class != vehicle::FourWheelClass::Police {
                    return Err("source ram accessory exists only for police bodies");
                }
                vehicle::profile_with_style(
                    c.class,
                    c.body_style,
                    c.variant.as_ref().map(|v| v.name.as_str()),
                )
                .ok_or("unknown four-wheel geometry")?
                .geometry
            }
            Chassis::TwoWheel(k, _) => {
                let d = two_wheel::profile(*k).dimensions();
                crate::interaction::VehicleGeometry {
                    length: d.length,
                    width: d.width,
                    doors: Vec::new(),
                }
            }
        };
        if w.interaction_geometry.as_ref().is_some_and(|g| {
            g.length != geometry.length || g.width != geometry.width || g.doors != geometry.doors
        }) {
            return Err("vehicle geometry does not match its selected source chassis");
        }
        let mut c = Self::body(w.chassis, geometry, w.x, w.y, w.h);
        c.share = w.share;
        c.rider = w.rider;
        c.courier = w.courier;
        c.burnt = w.burnt;
        c.door = w.door;
        c.vx = w.vx;
        c.vy = w.vy;
        c.w = w.w;
        c.spin = w.spin;
        c.braking = w.braking;
        c.skid_front = w.skid_front;
        c.skid_back = w.skid_back;
        c.damage = w.damage;
        c.steer = w.steer;
        c.roll = w.roll;
        c.pitch = w.pitch;
        c.origin = w.origin;
        c.axes = w.axes;
        c.travel = w.travel;
        Ok(c)
    }
}
