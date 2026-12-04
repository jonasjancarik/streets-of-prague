//! NativeCockpit: source VR_SEAT position with an explicit native desktop policy.
//! Ordinary TypeScript desktop Eye deliberately follows vehicles from outside.
//! This helper neither advances look/physics nor queries or substitutes ground.
use glam::{DVec3, DVec4};
use sop_core::{
    Camera,
    play::{Game, View},
    presentation::Transform,
    vehicle::{BodyStyle, FourWheelClass},
};
use sop_world::models::{PreparedHatch, formed_sedan::PreparedFormedSedan};

pub const PROFILE: &str = "NativeCockpit";
/// Native dashboard framing, NOT a constant from the TypeScript camera.
pub const NEUTRAL_PITCH: f64 = -8. * std::f64::consts::PI / 180.;
const PITCH_LIMIT: f64 = std::f64::consts::PI / 3.;
const MAX_LAYOUT: usize = 57;

/// Actual prepared cabin, selected by the same BodyFrame owner as `body`.
/// An unavailable asset is distinct from a malformed prepared cabin.
#[derive(Clone, Copy)]
pub enum Cabin<'a> {
    Unavailable,
    Hatch(&'a PreparedHatch),
    Sedan(&'a PreparedFormedSedan),
    Ordinary(&'a sop_world::models::near_traffic::Body),
    Police(&'a sop_world::models::near_traffic::Body),
    Ambulance(&'a sop_world::models::ambulance_service::PreparedAmbulance),
    Fire(&'a sop_world::models::fire_service::PreparedFire),
    Bus(&'a sop_world::models::bus_service::PreparedBuses),
    Heavy(&'a sop_world::models::heavy_road::Body),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Inactive,
    Unready,
    UnsupportedBody,
    InvalidCabin,
    InvalidTransform,
    InvalidLook,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "native vehicle eye: {self:?}")
    }
}
impl std::error::Error for Error {}

/// Only the controlled body's glass and SELF/donor are omitted. Other people,
/// vehicle glass, the actual coachwork, dashboard and cabin remain visible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VisibilityPolicy {
    pub hide_self: bool,
    pub hide_own_glazing: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub camera: Camera,
    pub local_eye: [f64; 3],
    pub visibility: VisibilityPolicy,
}

/// Fully seated canonical prepared body only. The caller must pass the
/// genuine BodyFrame transform paired with the actual prepared body. Inactive
/// and Unready use the existing chase path; malformed inputs are diagnostics.
/// All work is bounded by 57 layout scalars and fixed-size vector/matrix math.
pub fn frame(game: &Game, cabin: Cabin<'_>, body: Transform) -> Result<Frame, Error> {
    if game.view != View::Eye || !game.driving || game.boarding.play.is_some() {
        return Err(Error::Inactive);
    }
    let chassis = game.car.four_wheel().ok_or(Error::UnsupportedBody)?;
    if (chassis.body_style != BodyStyle::Default && !(chassis.class==FourWheelClass::Police && chassis.body_style==BodyStyle::PoliceCity))
        || !(chassis.class.ordinary() || chassis.class.heavy_road() || matches!(chassis.class,FourWheelClass::Ambulance|FourWheelClass::Bus|FourWheelClass::Minibus|FourWheelClass::Fire|FourWheelClass::Police))
        || (chassis.class.ordinary() && !sop_core::traffic::CityVehicle::supported_player_four_wheel(&game.car))
        || (chassis.class==FourWheelClass::Ambulance&&!sop_core::traffic::CityVehicle::supported_ambulance_body(&game.car))
        || (matches!(chassis.class,FourWheelClass::Bus|FourWheelClass::Minibus)&&!sop_core::traffic::CityVehicle::supported_bus_body(&game.car))
        || (chassis.class==FourWheelClass::Police&&!sop_core::traffic::CityVehicle::supported_police_body(&game.car))
        || (chassis.class.heavy_road()&&!sop_core::traffic::CityVehicle::supported_heavy_road_body(&game.car))
        || (chassis.class==FourWheelClass::Fire&&!sop_core::traffic::CityVehicle::supported_fire_body(&game.car))
    {
        return Err(Error::UnsupportedBody);
    }
    let local_eye = match cabin {
        Cabin::Unavailable => return Err(Error::Unready),
        Cabin::Hatch(p) if chassis.class == FourWheelClass::Hatch => seat_eye(&p.fittings.cabin_layout)?,
        Cabin::Sedan(p) if chassis.class == FourWheelClass::Sedan => {
            if p.body.class != FourWheelClass::Sedan {
                return Err(Error::InvalidCabin);
            }
            seat_eye(&p.body.cabin_layout)?
        }
        Cabin::Ordinary(p) if chassis.class.ordinary()=>{
            if p.class!=chassis.class || matches!(chassis.class,FourWheelClass::Hatch|FourWheelClass::Sedan){return Err(Error::InvalidCabin);}
            seat_eye(&p.cabin_layout)?
        }
        Cabin::Police(p) if chassis.class==FourWheelClass::Police=>{
            if p.class!=FourWheelClass::Police{return Err(Error::InvalidCabin);}
            seat_eye(&p.cabin_layout)?
        }
        Cabin::Ambulance(p) if chassis.class==FourWheelClass::Ambulance=>{
            if p.metadata.vr_cab!=[1.85,1.95]||p.metadata.pages.iter().any(|page|page.driver_seat.is_some()){return Err(Error::InvalidCabin);}
            // Genuine Source VR_CAB, independent of a driver-seat/cabin mesh.
            let d=game.car.dimensions();[d.length/2.-p.metadata.vr_cab[0],p.metadata.vr_cab[1],-(d.width/2.-0.6)]
        }
        Cabin::Fire(p) if chassis.class==FourWheelClass::Fire=>{
            if p.metadata.vr_cab!=[0.95,2.4]||p.metadata.pages.iter().any(|page|page.part.driver_seat.is_some()){return Err(Error::InvalidCabin);}
            let d=game.car.dimensions();[d.length/2.-p.metadata.vr_cab[0],p.metadata.vr_cab[1],-(d.width/2.-0.6)]
        }
        Cabin::Heavy(p) if chassis.class.heavy_road()=>{
            let d=game.car.dimensions();if p.class!=chassis.class||p.pages[1].driver_seat.is_none(){return Err(Error::InvalidCabin);}
            [d.length/2.-p.vr_cab[0],p.vr_cab[1],-(d.width/2.-0.6)]
        }
        Cabin::Bus(p) if matches!(chassis.class,FourWheelClass::Bus|FourWheelClass::Minibus)=>{
            let kind=usize::from(chassis.class==FourWheelClass::Minibus);
            let b=&p.metadata.bodies[kind];let d=game.car.dimensions();
            if b.kind!=game.car.body_key()||b.spec.length!=d.length||b.spec.width!=d.width||b.pages[1].driver_seat.is_none(){return Err(Error::InvalidCabin);}
            // Source main.ts VR_CAB fallback: these procedural bodies do not
            // publish VR_SEAT.frame, even though their street donor has a seat.
            let cab=if kind==0{[1.1,1.95]}else{[1.05,1.85]};
            [d.length/2.-cab[0],cab[1],-(d.width/2.-0.6)]
        }
        _ => return Err(Error::UnsupportedBody),
    };
    if !body
        .origin
        .into_iter()
        .all(|v| v.is_finite() && v.abs() <= 1e6)
        || !body.axes.into_iter().flatten().all(f64::is_finite)
    {
        return Err(Error::InvalidTransform);
    }
    let m = body.render_matrix_f64();
    // The original rigid body, never a fitted/scaled actor or skin matrix.
    for (a, v) in [m.x_axis, m.y_axis, m.z_axis].into_iter().enumerate() {
        for (b, w) in [m.x_axis, m.y_axis, m.z_axis].into_iter().enumerate() {
            if (v.dot(w) - if a == b { 1. } else { 0. }).abs() > 1e-6 {
                return Err(Error::InvalidTransform);
            }
        }
    }
    if (m.determinant() - 1.).abs() > 1e-6 {
        return Err(Error::InvalidTransform);
    }
    if ![game.orbit_yaw, game.orbit_pitch]
        .into_iter()
        .all(|v| v.is_finite() && v.abs() <= 1e6)
    {
        return Err(Error::InvalidLook);
    }
    let tau = std::f64::consts::TAU;
    let yaw = game.orbit_yaw - tau * ((game.orbit_yaw + std::f64::consts::PI) / tau).floor();
    let pitch = (game.orbit_pitch + NEUTRAL_PITCH).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    // Local +X is ahead, +Y up, -Z left in the source coachwork matrix.
    // Position is exact VR_SEAT; orientation/neutral pitch are native policy.
    let ahead = DVec4::new(
        yaw.cos() * pitch.cos(),
        pitch.sin(),
        -yaw.sin() * pitch.cos(),
        0.,
    );
    let eye = m.transform_point3(local_eye.into());
    let target = eye + (m * ahead).truncate() * 10.;
    let up = m.y_axis.truncate();
    let camera = Camera {
        eye: eye.to_array(),
        target: target.to_array(),
        up: up.to_array(),
        fov: 55.,
        // Existing source close-wall near, chosen here for the close dashboard.
        near: 0.055,
    };
    Ok(Frame {
        camera,
        local_eye,
        visibility: VisibilityPolicy {
            hide_self: true,
            hide_own_glazing: true,
        },
    })
}

fn seat_eye(l: &[f64]) -> Result<[f64; 3], Error> {
    if l.len() < 12
        || l.len() > MAX_LAYOUT
        || !(l.len() - 9).is_multiple_of(3)
        || !l.iter().all(|v| v.is_finite() && v.abs() <= 10000.)
        || l[0] <= l[1]
        || l[2] <= 0.12
        || l[8] <= 0.04
        || l[4] <= l[3]
        || l[5] - l[3] <= 0.4
        || !l[9..].as_chunks::<3>().0.iter().all(|s| s[2] > 0.)
    {
        return Err(Error::InvalidCabin);
    }
    // car.ts VR_SEAT: driver seat, roof-limited eyes, original body matrix.
    let eye = DVec3::new(l[9] - 0.06, (l[3] + 0.205 + 0.74).min(l[5] - 0.1), -l[10]);
    if eye.x <= l[1] || eye.x >= l[0] || eye.z.abs() >= l[2] || eye.y <= l[3] {
        return Err(Error::InvalidCabin);
    }
    Ok(eye.to_array())
}
