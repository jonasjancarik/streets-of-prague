//! Source ordinary four-wheel profiles. Simulation admission does not qualify a
//! native body/model; the host must resolve and ready that exact body separately.
use crate::interaction::{Door, VehicleGeometry};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FourWheelClass {
    #[default]
    Hatch,
    Sedan,
    Suv,
    Van,
    Coupe,
    Estate,
    Taxi,
    Pickup,
    Police,
    Bus,
    Minibus,
    Ambulance,
    Fire,
    Truck,
    Artic,
    Garbage,
    Mini,
    Mpv,
    Smallvan,
    Classic,
}
impl FourWheelClass {
    /// Genuine ordinary Source road bodies; service and fitted bodies have separate owners.
    pub const fn ordinary(self)->bool {matches!(self,Self::Hatch|Self::Sedan|Self::Suv|Self::Van|Self::Coupe|Self::Estate|Self::Mini | Self::Mpv | Self::Smallvan | Self::Classic|Self::Taxi|Self::Pickup)}
    pub const fn heavy_road(self)->bool {matches!(self,Self::Truck|Self::Artic|Self::Garbage)}
    pub const fn body_key(self) -> &'static str {
        match self {
            Self::Hatch => "hatch",
            Self::Sedan => "sedan",
            Self::Suv => "suv",
            Self::Van => "van",
            Self::Coupe => "coupe",
            Self::Estate => "estate",
            Self::Mini => "mini",
            Self::Mpv => "mpv",
            Self::Smallvan => "smallvan",
            Self::Classic => "classic",
            Self::Taxi => "taxi",
            Self::Pickup => "pickup",
            Self::Police => "police",
            Self::Bus => "bus",
            Self::Minibus => "minibus",
            Self::Ambulance => "ambulance",
            Self::Fire => "fire",
            Self::Truck => "truck",
            Self::Artic => "artic",
            Self::Garbage => "garbage",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyStyle {
    #[default]
    Default,
    PoliceCity,
}
impl BodyStyle {
    pub const fn body_key(self, class: FourWheelClass) -> &'static str {
        match self {
            Self::Default => class.body_key(),
            Self::PoliceCity => "police_city",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Drive {
    Fwd,
    Rwd,
    Awd,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Axles {
    pub front: f64,
    pub rear: f64,
    pub track: f64,
    pub radius: f64,
}
impl Default for Axles {
    fn default() -> Self {
        Self {
            front: 1.15,
            rear: -1.27,
            track: 1.46,
            radius: 0.31,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dimensions {
    pub length: f64,
    pub width: f64,
    pub height: f64,
}
/// Effective source drivingSpec fields consumed by PhysicalHandling. Length and
/// width stay solely in interaction_geometry; there is no duplicate shape source.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhysicalSpec {
    pub height: f64,
    pub mass: f64,
    pub accel: f64,
    pub vmax: f64,
    pub grip: f64,
    pub drive: Drive,
    pub brake: f64,
    pub radius: f64,
    pub response: f64,
    pub drag: f64,
    pub reverse: f64,
    pub weather: f64,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub cabin: Option<[f64; 2]>,
}
impl Default for PhysicalSpec {
    fn default() -> Self {
        Self {
            height: 1.45,
            mass: 1100.,
            accel: 9.,
            vmax: 36.,
            grip: 9.,
            drive: Drive::Fwd,
            brake: 17.,
            radius: 3.2 * 1.65,
            response: 11. * 15.,
            drag: 0.6,
            reverse: 0.3,
            weather: 1.,
            cabin: Some([-1.15, 0.85]),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VariantIdentity {
    pub id: String,
    pub name: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub class: FourWheelClass,
    #[serde(default)]
    pub body_style: BodyStyle,
    pub variant: Option<VariantIdentity>,
    pub spec: PhysicalSpec,
    pub axles: Axles,
    pub toughness: f64,
    pub geometry: VehicleGeometry,
}
impl Profile {
    pub fn body_key(&self) -> &'static str {
        self.body_style.body_key(self.class)
    }
    pub fn dimensions(&self) -> Dimensions {
        Dimensions {
            length: self.geometry.length,
            width: self.geometry.width,
            height: self.spec.height,
        }
    }
    /// Admit only exact exported source records for this bounded catalog. No
    /// arbitrary dimensions/masses or unsupported chassis reach preparation.
    pub fn valid(&self) -> bool {
        let Some(record) = CATALOG.iter().chain(BUS_CATALOG.iter()).chain(SERVICE_CATALOG.iter()).chain(HEAVY_CATALOG.iter()).find(|r| {
            r.class == self.class
                && r.body_style == self.body_style
                && r.variant.map(|v| v.1) == self.variant.as_ref().map(|v| v.name.as_str())
        }) else {
            return false;
        };
        self.spec == record.spec
            && self.axles == record.axles
            && self.toughness == record.toughness
            && self.geometry.length == record.length
            && self.geometry.width == record.width
            && self.geometry.doors == record.doors
            && self.variant.as_ref().map(|v| v.id.as_str()) == record.variant.map(|v| v.0)
    }
}
struct Record {
    class: FourWheelClass,
    body_style: BodyStyle,
    variant: Option<(&'static str, &'static str)>,
    spec: PhysicalSpec,
    axles: Axles,
    toughness: f64,
    length: f64,
    width: f64,
    doors: &'static [Door],
}
impl Record {
    fn owned(&self) -> Profile {
        Profile {
            class: self.class,
            body_style: self.body_style,
            variant: self.variant.map(|(id, name)| VariantIdentity {
                id: id.into(),
                name: name.into(),
            }),
            spec: self.spec,
            axles: self.axles,
            toughness: self.toughness,
            geometry: VehicleGeometry {
                length: self.length,
                width: self.width,
                doors: self.doors.to_vec(),
            },
        }
    }
}
include!("vehicle_profiles.rs");
include!("vehicle_bus_profiles.rs");
include!("vehicle_service_profiles.rs");
include!("vehicle_heavy_profiles.rs");
/// Source Car.setVariant only overrides the fresh constructor when an
/// exact name exists for this type. Never retain an arbitrary saved string.
pub fn saved_model(class: FourWheelClass, requested: &str) -> Option<&'static str> {
    CATALOG.iter()
        .filter(|r| r.class == class && r.body_style == BodyStyle::Default)
        .filter_map(|r| r.variant.map(|v| v.1))
        .find(|&name| name == requested)
}

/// Source identity uses Car.setVariant's exact make|model|engine string. None
/// selects the base TYPES record, not a random traffic/refit distribution.
pub fn profile(class: FourWheelClass, variant: Option<&str>) -> Option<Profile> {
    profile_with_style(class, BodyStyle::Default, variant)
}
pub fn profile_with_style(
    class: FourWheelClass,
    body_style: BodyStyle,
    variant: Option<&str>,
) -> Option<Profile> {
    CATALOG
        .iter()
        .chain(BUS_CATALOG.iter()).chain(SERVICE_CATALOG.iter()).chain(HEAVY_CATALOG.iter())
        .find(|r| {
            r.class == class && r.body_style == body_style && r.variant.map(|v| v.1) == variant
        })
        .map(Record::owned)
}
pub fn profiles() -> impl Iterator<Item = Profile> {
    CATALOG.iter().map(Record::owned)
}
/// Roaming traffic chooses its route before drawing a paint and trim.
pub(crate) fn traffic_turn_radius(kind: &str) -> f64 {
    CATALOG.iter().find(|r| r.variant.is_none() && r.class.body_key() == kind)
        .map_or(0., |r| r.spec.radius)
}

/// Chassis geometry for the rear-cursor vehicles before the paint draw.
pub(crate) fn traffic_long_axles(kind: &str) -> Option<(FourWheelClass, Axles)> {
    HEAVY_CATALOG.iter().chain(BUS_CATALOG)
        .find(|r| r.class.body_key() == kind)
        .map(|r| (r.class, r.axles))
}

/// Old saves describe six dents before the constructor picks a variant.
/// All Source variants of each type share the outline used by Car.uncrush.
/// Refuse an ambiguous future entry instead of drawing a second variant.
pub fn saved_body_dimensions(key: &str) -> Option<[f64; 2]> {
    let mut sizes = CATALOG.iter().chain(BUS_CATALOG).chain(SERVICE_CATALOG).chain(HEAVY_CATALOG)
        .filter(|record| record.class.body_key() == key)
        .map(|record| [record.length, record.width]);
    let first = sizes.next()?;
    sizes.all(|size| size == first).then_some(first)
}
/// Authenticate an existing borrowed body without constructing an owned profile.
/// Live physics/presentation admission must not allocate variant or door storage.
pub fn matches_car(car: &crate::driving::Car) -> bool {
    canonical_index(car).is_some()
}
/// Stable within the compiled immutable Source catalogue. Only transient
/// same-body burn provenance uses this allocation-free index; saves do not.
/// Read-only same-catalogue identity for a retained Source phase. This is not
/// a constructor/admission permit or a persistent save/model identifier.
pub fn canonical_profile_stamp(car:&crate::driving::Car)->Option<u16>{canonical_index(car)}
pub(crate) fn canonical_index(car:&crate::driving::Car)->Option<u16>{
    let c = car.four_wheel()?;
    CATALOG.iter().chain(BUS_CATALOG.iter()).chain(SERVICE_CATALOG.iter()).chain(HEAVY_CATALOG.iter()).position(|r| {
        r.class == c.class
            && r.body_style == c.body_style
            && r.variant.map(|v| v.0) == c.variant.as_ref().map(|v| v.id.as_str())
            && r.variant.map(|v| v.1) == c.variant.as_ref().map(|v| v.name.as_str())
            && r.spec == c.physical_spec
            && r.axles == c.axles
            && r.toughness == c.toughness
            && r.length == car.interaction_geometry.length
            && r.width == car.interaction_geometry.width
            && r.doors == car.interaction_geometry.doors
    }).and_then(|i|u16::try_from(i).ok()).filter(|i|*i<u16::MAX)
}
/// Actual source weather input, supplied explicitly by a host with that state.
/// A parked/loose car has driven=false; no weather producer is inferred here.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct RoadConditions {
    pub wet: f64,
    pub snow: f64,
    pub street_snow: f64,
    pub driven: bool,
}
impl Default for RoadConditions {
    fn default() -> Self {
        Self {
            wet: 0.,
            snow: 0.,
            street_snow: 0.,
            driven: true,
        }
    }
}
impl RoadConditions {
    pub fn multiplier(self, spec: PhysicalSpec) -> f64 { self.multiplier_for_weather(spec.weather) }
    pub fn multiplier_for_weather(self,weather:f64)->f64 {
        1. - if self.driven {
            weather
                * (0.25 * self.wet)
                    .max(0.45 * self.snow * self.street_snow)
                    .max(0.25 * self.snow)
        } else {
            0.
        }
    }
}

/// Source dev.ts driving multipliers consumed by the physical controllers.
/// Radius and response multiply an already prepared four-wheel drivingSpec.
/// Arcade-only fade and turn have no physical inputs.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct DriverTune {
    pub accel: f64,
    pub vmax: f64,
    pub brake: f64,
    pub grip: f64,
    pub radius: f64,
    pub response: f64,
    pub drag: f64,
    pub weather: f64,
}
impl Default for DriverTune {
    fn default() -> Self {
        Self { accel: 1., vmax: 1., brake: 1., grip: 1., radius: 1., response: 1., drag: 1., weather: 1. }
    }
}
impl DriverTune {
    pub fn valid(self) -> bool {
        [self.accel, self.vmax, self.brake, self.grip, self.radius, self.response, self.drag]
            .into_iter().all(|v| (0.1..=10.).contains(&v))
            && (0. ..=10.).contains(&self.weather)
    }
}
