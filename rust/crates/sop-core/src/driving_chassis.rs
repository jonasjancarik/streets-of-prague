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
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TwoWheelState {
    pub wheels: Option<two_wheel::TwoWheel>,
    pub fell: Option<two_wheel::Fall>,
    pub tipped: Option<i8>,
    pub lean: f64,
    pub pedaling: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(try_from = "Wire", into = "Wire")]
pub(super) enum Chassis {
    FourWheel(FourWheelState),
    TwoWheel(two_wheel::Kind, TwoWheelState),
}

impl Default for Chassis {
    fn default() -> Self {
        Self::from_profile(vehicle::profile(Default::default(), None).unwrap())
    }
}
impl Chassis {
    pub fn from_profile(p: vehicle::Profile) -> Self {
        Self::FourWheel(FourWheelState {
            class: p.class,
            body_style: p.body_style,
            variant: p.variant,
            physical_spec: p.spec,
            axles: p.axles,
        })
    }
}

// Preserve the source-flat legacy four-wheel snapshot fields. A real `two`
// discriminator selects a distinct state, and cannot fall back to Hatch when
// malformed or accompanied by hidden four-wheel parameters.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Wire {
    #[serde(skip_serializing_if = "Option::is_none")]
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
            Ok(Self::from_profile(p))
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
