//! Praha 15T desk. Metres from the desk datum, X forward, Y up and Z right.
//! See docs/tram-15t-references.md for the service car and build notes.
use glam::{DMat4, DVec3, Quat, Vec3, dvec3, vec3};
use sop_world::models::tram_service::Vertex;

mod geometry;
pub mod glance;
pub(super) mod mask;
#[cfg(test)]
mod registration;
pub mod view;
pub const DESK: usize = 80;
pub const LEVER: usize = DESK + 1;
pub const WIPER: usize = DESK + 2;
// The generated mesh shares the packed body vertex layout. Only the
// CPU scratch holds full-precision vertices. Use its last 3,072 slots
// for the 92,160 u16 indices and upload that tail unchanged.
pub(super) const UNIQUE: usize = 20_480;
const TAIL: usize = 3_072;
pub(super) const VERTICES: usize = UNIQUE + TAIL;
pub(super) const INDEX_OFFSET: u64 = (UNIQUE * super::vertices::STRIDE) as u64;
pub(super) const BYTES: u64 = INDEX_OFFSET + (TAIL * size_of::<Vertex>()) as u64;
const _: () = assert!(UNIQUE < u16::MAX as usize && INDEX_OFFSET.is_multiple_of(4));
pub(super) fn fill(vertices: &mut [Vertex]) -> [(u32, u32); super::CAB_RANGES] {
    geometry::fill(vertices)
}

/// The canonical mesh contains a simplified dashboard for street views.
/// Locate only complete, untextured, non-door groups. If the source mesh
/// changes we keep the original part instead of deleting unknown faces.
pub(super) fn replaced_parts(
    source: &sop_world::models::tram_service::PreparedTrams,
) -> [std::ops::Range<usize>; 5] {
    let section = &source.metadata.kinds[0].sections[0];
    let body = &source.metadata.draws[section.body];
    let first = body.first as usize;
    let vertices = &source.vertices[first..first + body.count as usize];
    let group = |count: usize, lead: fn(&Vertex) -> bool, bounds: fn(&Vertex) -> bool| {
        let Some(at) = vertices.iter().position(lead) else {
            return 0..0;
        };
        if at % 3 != 0
            || at + count > vertices.len()
            || !vertices[at..at + count]
                .iter()
                .all(|v| bounds(v) && v.uv == [0.; 2] && v.opening == [0.; 3])
        {
            return 0..0;
        }
        first + at..first + at + count
    };
    let dash = group(
        936,
        |v| v.position[0] > 3.8 && v.position[1] > 1.24 && (0.038..0.0385).contains(&v.colour[0]),
        |v| {
            let [x, y, z] = v.position;
            (3.85..4.59).contains(&x)
                && (1.07..1.56).contains(&y)
                && z.abs() < 1.
                && (0.1..0.27).contains(&v.glow)
        },
    );
    let plinth = group(
        300,
        |v| {
            v.position[0] > 3.9
                && (0.0527..0.0531).contains(&v.colour[0])
                && (0.18..0.2).contains(&v.glow)
        },
        |v| {
            let [x, y, z] = v.position;
            (3.85..5.25).contains(&x) && (1.13..1.5).contains(&y) && z.abs() < 1.08 && v.glow < 0.36
        },
    );
    let blade = stock_wiper(source);
    // Two 48-vertex arms and two pairs of 36-vertex prisms.
    let mirrors = group(
        240,
        |v| {
            let [x, y, z] = v.position;
            (4.564..4.565).contains(&x)
                && (2.477..2.478).contains(&y)
                && (-1.382..-1.381).contains(&z)
        },
        |v| {
            let [x, y, z] = v.position;
            (4.44..4.601).contains(&x)
                && (2.237..2.479).contains(&y)
                && (1.184..1.452).contains(&z.abs())
                && v.glow == 0.
                && ((0.019..0.02).contains(&v.colour[0]) || (0.304..0.306).contains(&v.colour[0]))
        },
    );
    // The street chair has an upholstered shell, back, column, pan
    // and cushion. Remove precisely this group behind the detailed desk.
    let chair = group(
        420,
        |v| (v.glow - 0.57).abs() < 0.001 && (0.040..0.042).contains(&v.colour[0]),
        |v| {
            let [x, y, z] = v.position;
            (3.57..4.07).contains(&x)
                && (0.389..1.661).contains(&y)
                && (-0.541..-0.139).contains(&z)
                && [0.57, 0.44, 0.25, 0.24, 0.34]
                    .iter()
                    .any(|g| (v.glow - g).abs() < 0.001)
        },
    );
    [
        dash,
        plinth,
        blade.start as usize..blade.end as usize,
        mirrors,
        chair,
    ]
}

/// Paired lower bars, upper bar and shoe of the canonical 15T. Match
/// complete untextured prisms and leave any substitute mesh alone.
pub(super) fn collector_parts(
    source: &sop_world::models::tram_service::PreparedTrams,
) -> [std::ops::Range<usize>; 3] {
    let section = &source.metadata.kinds[0].sections[0];
    let body = &source.metadata.draws[section.body];
    let first = body.first as usize;
    let empty = [0..0, 0..0, 0..0];
    if body.count < 324 {
        return empty;
    }
    let v = &source.vertices[first..first + 324];
    if v[108..]
        .iter()
        .any(|a| a.uv != [0.; 2] || a.opening != [0.; 3])
    {
        return empty;
    }
    let fits = |range: std::ops::Range<usize>, a: [f32; 3], b: [f32; 3]| {
        (0..3).all(|axis| {
            let mut min = f32::INFINITY;
            let mut max = f32::NEG_INFINITY;
            for x in &v[range.clone()] {
                min = min.min(x.position[axis]);
                max = max.max(x.position[axis]);
            }
            (min - a[axis]).abs() < 0.001 && (max - b[axis]).abs() < 0.001
        })
    };
    if !fits(108..216, [1.24, 5.4, -0.845], [1.36, 5.6, 0.845])
        || !fits(216..288, [0.33, 3.789, -0.175], [1.72, 4.666, 0.175])
        || !fits(288..324, [0.3297, 4.6127, -0.03], [1.3203, 5.5321, 0.03])
    {
        return empty;
    }
    [
        first + 108..first + 216,
        first + 216..first + 288,
        first + 288..first + 324,
    ]
}

/// Recognise the fitted wiper in the canonical, unindexed 15T front.
/// Two 60-vertex links precede two 36-vertex rubber blade sections.
/// The stock draw remains unchanged for every other tram. Fail closed
/// if the bank no longer has the expected geometry.
fn stock_wiper(source: &sop_world::models::tram_service::PreparedTrams) -> std::ops::Range<u32> {
    let section = &source.metadata.kinds[0].sections[0];
    let body = &source.metadata.draws[section.body];
    let first = body.first as usize;
    let vertices = &source.vertices[first..first + body.count as usize];
    let blade = |v: &Vertex| {
        let [x, y, z] = v.position;
        x > 4.9
            && (1.48..2.6).contains(&y)
            && (0.67..0.77).contains(&z)
            && v.colour[0] < 0.006
            && v.glow == 0.
    };
    let Some(at) = vertices.iter().position(blade) else {
        return 0..0;
    };
    if at < 120
        || at % 3 != 0
        || at + 72 > vertices.len()
        || !vertices[at..at + 72].iter().all(blade)
    {
        return 0..0;
    }
    if !vertices[at - 120..at].iter().all(|v| {
        let [x, y, z] = v.position;
        x > 5.08
            && (1.2..2.04).contains(&y)
            && (-0.04..0.76).contains(&z)
            && (0.014..0.015).contains(&v.colour[0])
            && v.glow == 0.
    }) {
        return 0..0;
    }
    let blade = body.first + at as u32;
    blade - 120..blade + 72
}

macro_rules! define_controls {
    ($($name:ident = ($plate:expr,$x:expr,$y:expr,$w:expr,$h:expr),)*) => {
        #[repr(u8)]
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Button { $($name,)* }
        pub const BUTTONS:&[Button]=&[$(Button::$name,)*];
        impl Button {
            fn key(self)->(i32,i32,i32,i32,i32) {
                match self { $(Self::$name=>($plate,$x,$y,$w,$h),)* }
            }
            pub fn name(self)->&'static str {
                match self { $(Self::$name=>stringify!($name),)* }
            }
        }
        const _: ()=assert!(BUTTONS.len()<128);
    };
}
include!("cab/layout.rs");

impl Button {
    fn domed(self) -> bool {
        use Button::*;
        matches!(
            self,
            Dim | Bright
                | Test
                | Hazard
                | Fog
                | CabDoorOpen
                | CabDoorClose
                | ShadeUp
                | ShadeDown
                | BatteryOn
                | BatteryOff
                | Distress
                | HeatGlass
                | HeatMirrors
                | HeatFoot
                | FootUp
                | FootDown
                | Sander
                | RailOne
                | RailTwo
                | Beam
                | Announce
                | Automatic
                | PointCoast
                | PointThrow
                | Open
                | First
                | Close
                | Release
                | Wash
        )
    }
    fn depth(self) -> f32 {
        match self {
            _ if self.key().0 == 5 => 0.0045,
            Self::Emergency | Self::Rescue => 0.034,
            Self::Open | Self::First | Self::Release | Self::Close => 0.0105,
            Self::TurnLeft | Self::TurnRight => 0.037,
            Self::ApexDispatch
            | Self::ApexMenu
            | Self::ApexAnnounce
            | Self::ApexStop
            | Self::ApexDestination
            | Self::ApexTraffic
            | Self::ApexVehicle
            | Self::ApexOperations => 0.0045,
            Self::Bell | Self::Grip | Self::Flash => 0.,
            _ if self.domed() => 0.0027,
            _ => 0.0018,
        }
    }
}

pub fn stop_index(name: &str) -> u32 {
    STOPS
        .iter()
        .position(|&s| s == name)
        .map_or(37, |i| i as u32)
}

const CENTRE: Vec3 = vec3(0.879, -0.293, 0.);
// Parked position fitted jointly to the end switches in U7 and 9326.
const PIVOT: Vec3 = vec3(0.588, -0.454, -0.353);
const BELL: Vec3 = vec3(0., 0.200, 0.058);
const FLASH_Z: f32 = -0.056;
// Centreline of the grab at the inside announcement key.
const GRAB: Vec3 = vec3(-0.066, -0.123, -0.092);
const GRAB_END: f32 = 0.151;
const GRAB_BEND: f32 = 0.026;
const RELEASE_AXIS: Vec3 = vec3(-0.8, 0., -0.6);
const RELEASE_HUB: Vec3 = vec3(
    GRAB.x + GRAB_BEND * (1. + RELEASE_AXIS.x),
    GRAB.y,
    -GRAB_END + GRAB_BEND * (1. + RELEASE_AXIS.z),
);
const GRAB_TRAVEL: f32 = 0.003;
const DECK: f32 = -1.160;
const JAMB: Vec3 = vec3(-0.385, -0.369, 1.392);
// The auxiliary sheet uses artwork units. Share one conversion between
// the rack mesh, handset and ray casting, including the key extents.
const RACK_SCALE: f32 = 0.648;
const LIFT_PHONE: Vec3 = vec3(-0.218, 0.182, 0.130);
const ARM_PIN: Vec3 = vec3(-0.154, -0.324, 0.289);
const ARM_UP: f32 = 1.565;
const ARM_SWING: f32 = 1.54;
const SEAT_STROKE: f32 = 0.003;

fn seat_tab(up: bool) -> Vec3 {
    vec3(if up { 0.166 } else { 0.111 }, -0.647, 0.260)
}

// The lift moves the whole inclined tray vertically. Both switches are
// normal to that tray. Dimensions here are a joint estimate from U7 and
// 9326, not measurements of the adjustment mechanism.
const HEEL: f32 = 0.344;
const TOE: f32 = 0.976;
const TREAD: f32 = -0.948;
const TREAD_ANGLE: f32 = 0.164;
const LIFT_STEP: f32 = 0.051;
const PLATE_HALF: f32 = 0.022;
const PEDAL_CENTRE: f32 = 0.058;
const PEDAL_OFFSET: f32 = 0.149;
const PEDAL_RUN: f32 = 0.825;
const PEDAL_TOP: f32 = 0.023;

fn tread(x: f32) -> Vec3 {
    vec3(x, TREAD + (x - HEEL) * TREAD_ANGLE.tan(), 0.)
}

fn pedal(right: bool) -> (Vec3, Quat) {
    let z = PEDAL_CENTRE + if right { PEDAL_OFFSET } else { -PEDAL_OFFSET };
    (
        tread(PEDAL_RUN) + Vec3::Z * z,
        Quat::from_rotation_z(TREAD_ANGLE),
    )
}
// A slightly raked common hinge keeps the printed sheets and the
// continuous moulding together. The display is offset in the console.
// See the paired photo measurements in docs/tram-15t-references.md.
const TILT: f32 = -0.030;
fn facet(side: i32) -> (i32, f32) {
    match side {
        -3 => (150, 0.831),
        -2 => (380, 0.831),
        -1 => (252, 0.121),
        0 => (324, 0.),
        1 => (126, -0.06),
        2 => (352, -0.419),
        3 => (346, -0.913),
        5 => (520, -1.055),
        _ => unreachable!("no desk facet for {side}"),
    }
}
fn width(side: i32) -> i32 {
    facet(side).0
}
fn plate(side: i32) -> (Vec3, Quat) {
    if side == 5 {
        // Diagonal face beneath the APEX with a slight upward rake.
        return (
            vec3(0.535, -0.680, 0.654),
            Quat::from_rotation_y(facet(5).1) * Quat::from_rotation_z(-0.118),
        );
    }
    let tilt = Quat::from_rotation_z(TILT);
    let s = side.signum();
    let mut at = CENTRE + Vec3::Z * (s as f32 * width(0) as f32 * 0.0005);
    let mut q = tilt;
    for i in 1..=side.abs() {
        let (w, bend) = facet(s * i);
        q = tilt * Quat::from_rotation_y(bend);
        at += q * Vec3::Z * (s as f32 * w as f32 * if i == side.abs() { 0.0005 } else { 0.001 });
    }
    (at, q)
}
// The central membrane and telltales sit higher under the crown of the
// red rim. This datum is shared by the foil, lamp faces and ray casting.
fn print_top(side: i32) -> f32 {
    match side {
        -1 => 0.146,
        0 => 0.148,
        1 => 0.144,
        5 => 0.302,
        _ => 0.130,
    }
}
fn local(side: i32, x: i32, y: i32, depth: f32) -> Vec3 {
    vec3(
        -depth,
        print_top(side) - y as f32 * 0.001,
        (x as f32 - 0.5 * width(side) as f32) * 0.001,
    )
}

/// Mount shared by the moulded housing and its rear view. Pan and tilt
/// calibrate the reflected ray at the default seated eye. The housing
/// stays still when the driver adjusts the glass inside it.
pub(super) fn mirror_plane(side: usize, [pan, tilt]: [f64; 2]) -> (DVec3, DVec3) {
    let s = if side == 0 { -1. } else { 1. };
    let middle = dvec3(0.5737, 0.353 + view::WINDOW, 0.34 + s * 1.39);
    let toward = (view::SEATED - middle).normalize();
    // The narrower Z 600 field must retain a strip of the car flank
    // and still cover the platform at the far doors.
    let behind = dvec3(-1., -0.231 + tilt, s * 0.105 + pan).normalize();
    (middle, (toward + behind).normalize())
}

pub(super) fn wing(side: usize, u: f64, v: f64) -> DVec3 {
    let (middle, normal) = mirror_plane(side, [0.; 2]);
    let right = DVec3::Y.cross(normal).normalize();
    let up = normal.cross(right);
    middle + right * ((u - 0.5) * glance::WIDTH) + up * ((0.5 - v) * glance::HEIGHT)
}

const HEADER: Vec3 = vec3(0.454, 0.493 + view::WINDOW as f32, 0.075);
fn header_angle() -> Quat {
    Quat::from_rotation_z(0.47)
}

/// Shared by the real bezels and the projected, perspective-correct picture.
/// Slot 2 is the driving display when DISP is requested at rest.
pub(super) fn screen(slot: usize) -> (Vec3, Quat, [f32; 2]) {
    if slot < 2 {
        let q = header_angle();
        let pos = HEADER + q * vec3(-0.018, 0., if slot == 0 { -0.145 } else { 0.145 });
        (pos, q, [0.228, 0.16])
    } else {
        let (p, q) = plate(0);
        (p + q * local(0, 162, 130, 0.0015), q, [0.224, 0.167])
    }
}

/// Use this exact pose for picking both ends of the moving grip.
pub fn lever(demand: f64, side: f32) -> DMat4 {
    let tilt = (std::f64::consts::PI * f64::from(side) / 0.36).sin() * 0.16;
    DMat4::from_translation(PIVOT.as_dvec3())
        * DMat4::from_rotation_x(tilt)
        * DMat4::from_rotation_z(-demand * if demand < 0. { 0.585 } else { 0.55 })
}

/// Visual pose only. Leave the simulation values untouched. Three bits
/// for the sprung switches, ten for the grip and eleven for 0.05 km/h.
/// This stays exactly representable in the existing f32 instance word.
pub fn motion(speed: f64, handle: f64, pressure: f64) -> f32 {
    let v = (speed * 72.).round().clamp(0., 2047.) as u32;
    let h = ((handle + 1.) * 500.).round().clamp(0., 1000.) as u32;
    let travel = (pressure.clamp(0., 1.) * 7.).round() as u32;
    (v | (h << 11) | (travel << 21)) as f32
}

const LATCH_TRAVEL: f32 = 0.008;
const FLASH_TRAVEL: f32 = 0.004;
const BELL_TRAVEL: f32 = 0.003;

/// Live switch planes, including the two mechanically latched stops.
/// Stroke lengths match cab_motion and the lever end profiles.
#[derive(Default, Copy, Clone)]
struct Switches {
    handset: f32,
    arm: f32,
    lift: f32,
    pressed: u32,
    pressure: f32,
    emergency: bool,
    rescue: bool,
}
impl Switches {
    fn read(instruments: &[f32; 8]) -> Self {
        let flags = instruments[2] as u32;
        Self {
            handset: 0.,
            arm: 0.,
            lift: 0.,
            pressed: (flags >> 17) & 127,
            pressure: ((instruments[0] as u32 >> 21) & 7) as f32 / 7.,
            emergency: flags & (1 << 16) != 0,
            rescue: instruments[4] as u32 & (1 << 20) != 0,
        }
    }
    fn travel(self, key: Button) -> f32 {
        use Button::*;
        if key == Emergency && self.emergency || key == Rescue && self.rescue {
            return LATCH_TRAVEL;
        }
        if self.pressed != key as u32 + 1 {
            return 0.;
        }
        self.pressure
            * match key {
                Bell => BELL_TRAVEL,
                Flash => FLASH_TRAVEL,
                RailAnnounce | RailRelease => GRAB_TRAVEL,
                SeatRaise | SeatLower => SEAT_STROKE,
                Armrest => 0.,
                SandPedal | BellPedal => 0.008,
                Open | First | Close | Release => 0.0028,
                Emergency | Rescue | Grip | TurnLeft | TurnRight | ApexDispatch | ApexMenu
                | ApexAnnounce | ApexStop | ApexDestination | ApexTraffic | ApexVehicle
                | ApexOperations => 0.,
                _ if key.key().0 == 5 => 0.,
                _ => 0.0014,
            }
    }
}

pub struct Panel {
    switches: Switches,
    clip: DMat4,
    lever: DMat4,
    footrest: u32,
    dispatch: bool,
    calling: bool,
    insets: bool,
    size: [f64; 2],
}
impl crate::Renderer {
    pub fn tram_panel(&self, camera: sop_core::Camera, size: [u32; 2]) -> Option<Panel> {
        if size.contains(&0) {
            return None;
        }
        let trams = self.tram_service.as_ref()?;
        let cab = trams.cab_view(camera.eye)?;
        let stick = trams.frame.input.iter().find(|r| r.draw == LEVER)?;
        let glass = trams.frame.input.iter().find(|r| r.draw == WIPER)?;
        let (p, v) = camera.matrices(size[0] as f32 / size[1] as f32);
        let look = (DVec3::from(camera.target) - DVec3::from(camera.eye)).normalize();
        let insets = camera.fov >= 47.
            && trams
                .cab_plan(cab, look, camera.fov)
                .is_some_and(|p| p.display.insets());
        Some(Panel {
            switches: Switches {
                handset: ((glass.cab_indications >> 21) & 15) as f32 / 15.,
                arm: glass.aft_opening,
                lift: (((glass.instruments[6] as u32 >> 17) & 127) as f32 - 40.) * 0.001,
                ..Switches::read(&stick.instruments)
            },
            clip: p * v * cab,
            insets,
            dispatch: (stick.cab_indications >> 11) & 3 == 2,
            calling: glass.instruments[3] as u32 >> 17 != 0,
            footrest: (stick.instruments[1] as u32 >> 5) & 7,
            lever: p * v * DMat4::from_cols_array_2d(&stick.model),
            size: size.map(f64::from),
        })
    }
}
impl Panel {
    fn visible(&self, key: Button) -> bool {
        use Button::*;
        match key {
            // The adjustment tabs face the aisle. Never pick them through
            // the seat from the seated driving eye or the rear overview.
            Armrest | SeatLower | SeatRaise => {
                let eye = self.clip.inverse().z_axis;
                eye.z / eye.w > 0.32
            }
            ApexStop | ApexDestination => !self.dispatch,
            ApexTraffic | ApexVehicle | ApexOperations => self.dispatch && !self.calling,
            _ => true,
        }
    }

    fn plane(&self, key: Button) -> DMat4 {
        let travel = self.switches.travel(key);
        // The outboard end faces the far wall. Its pressable lip and
        // the grip are picked on the driver-facing tangent of the barrel.
        if matches!(key, Button::Grip | Button::Flash) {
            let at = if key == Button::Grip {
                vec3(-0.024, BELL.y, 0.004)
            } else {
                vec3(-0.013, BELL.y, FLASH_Z + 0.009 + travel)
            };
            return self.lever * DMat4::from_translation(at.as_dvec3());
        }
        if key == Button::Bell {
            return self.lever
                * DMat4::from_translation((BELL - Vec3::Z * travel).as_dvec3())
                * DMat4::from_rotation_y(std::f64::consts::FRAC_PI_2);
        }
        if matches!(key, Button::Armrest | Button::SeatLower | Button::SeatRaise) {
            let (mut at, q) = if key == Button::Armrest {
                let q = Quat::from_rotation_z(ARM_UP - ARM_SWING * self.switches.arm);
                (ARM_PIN + q * vec3(0.255, 0.009, 0.024), q)
            } else {
                (
                    seat_tab(key == Button::SeatRaise) - Vec3::Z * travel,
                    Quat::IDENTITY,
                )
            };
            at.y += self.switches.lift;
            let face = q * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
            return self.clip * DMat4::from_rotation_translation(face.as_dquat(), at.as_dvec3());
        }
        if key == Button::Intercom {
            let (side, x, y, ..) = key.key();
            let (base, q) = plate(side);
            let at = local(side, x, y, 0.067) * RACK_SCALE + LIFT_PHONE * self.switches.handset;
            return self.clip
                * DMat4::from_scale_rotation_translation(
                    DVec3::splat(f64::from(RACK_SCALE)),
                    q.as_dquat(),
                    (base + q * at).as_dvec3(),
                );
        }
        if key == Button::CabDoorToggle {
            return self.clip
                * DMat4::from_rotation_translation(
                    glam::DQuat::from_rotation_y(-std::f64::consts::FRAC_PI_2),
                    (JAMB + Vec3::Z * travel).as_dvec3(),
                );
        }
        if key == Button::RailRelease {
            // The side plunger sits on the left elbow of the right grab.
            let (origin, q) = plate(2);
            let at = RELEASE_HUB + RELEASE_AXIS * (0.021 - travel);
            let tilt = q * Quat::from_rotation_arc(-Vec3::X, RELEASE_AXIS);
            return self.clip
                * DMat4::from_rotation_translation(tilt.as_dquat(), (origin + q * at).as_dvec3());
        }
        if key == Button::RailAnnounce {
            // The hand wraps over the top of the grab. Pick the near
            // lip directly in front of the small button on its inside.
            let (origin, q) = plate(2);
            let at = GRAB + vec3(-0.008 - travel * 0.8, 0.012 - travel * 0.6, 0.);
            let tilt = q * Quat::from_rotation_z(-0.47);
            return self.clip
                * DMat4::from_rotation_translation(tilt.as_dquat(), (origin + q * at).as_dvec3());
        }
        if matches!(key, Button::SandPedal | Button::BellPedal) {
            let (mut pos, q) = pedal(key == Button::BellPedal);
            pos.y += (self.footrest as f32 - 2.) * LIFT_STEP;
            pos += q * Vec3::Y * (PEDAL_TOP - travel);
            return self.clip
                * DMat4::from_rotation_translation(q.as_dquat(), pos.as_dvec3())
                * DMat4::from_rotation_z(-std::f64::consts::FRAC_PI_2);
        }
        let (side, x, y, _, _) = key.key();
        let (base, q) = plate(side);
        let k = if side == 5 { RACK_SCALE } else { 1. };
        let centre = base + q * local(side, x, y, key.depth() - travel) * k;
        self.clip
            * DMat4::from_scale_rotation_translation(
                DVec3::splat(f64::from(k)),
                q.as_dquat(),
                centre.as_dvec3(),
            )
    }
    pub fn centre(&self, key: Button) -> Option<[f64; 2]> {
        if !self.visible(key) {
            return None;
        }
        let c = self.plane(key).w_axis;
        if c.w <= 0. || c.x.abs() > c.w || c.y.abs() > c.w {
            return None;
        }
        let x = (1. + c.x / c.w) * self.size[0] * 0.5;
        let y = (1. - c.y / c.w) * self.size[1] * 0.5;
        self.mirror_at(x, y).is_none().then_some([x, y])
    }
    pub fn hit(&self, x: f64, y: f64) -> Option<Button> {
        let u = 2. * x / self.size[0] - 1.;
        let v = 1. - 2. * y / self.size[1];
        if u.abs() > 1. || v.abs() > 1. || self.mirror_at(x, y).is_some() {
            return None;
        }
        let mut nearest = f64::INFINITY;
        let mut hit = None;
        for &key in BUTTONS {
            if !self.visible(key) {
                continue;
            }
            let plane = self.plane(key);
            let inverse = plane.inverse();
            let from = inverse.project_point3(dvec3(u, v, 0.));
            let ray = inverse.project_point3(dvec3(u, v, 0.9)) - from;
            if ray.x <= 0. || from.x >= 0. {
                continue;
            }
            let point = from - ray * (from.x / ray.x);
            let (_, _, _, w, h) = key.key();
            let miss = (point.y * 2000. / f64::from(h))
                .abs()
                .max((point.z * 2000. / f64::from(w)).abs());
            if miss <= 1.05 && miss < nearest {
                nearest = miss;
                hit = Some(key);
            }
        }
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seven_facets_share_hinges_and_the_switches_fit_the_print() {
        for side in -3..3 {
            // Compare equal heights on the steel edges. The laminated
            // sheets start at different heights below the raised lip.
            for height in [-130, 0, 130] {
                let edge = |s, x| {
                    let (p, q) = plate(s);
                    let y = (print_top(s) * 1000.).round() as i32 - height;
                    p + q * local(s, x, y, 0.)
                };
                let left = edge(side, width(side));
                let right = edge(side + 1, 0);
                assert!(left.distance(right) < 1e-6);
            }
        }
        for &key in BUTTONS {
            let (side, x, y, w, h) = key.key();
            if side.abs() <= 3 {
                assert!(
                    2 * x >= w && 2 * x + w <= 2 * width(side) && 2 * y >= h && 2 * y + h <= 520,
                    "{key:?}"
                );
            }
        }
    }

    #[test]
    fn picking_follows_view_and_rejects_rearward_camera() {
        for aspect in [1.33, 1.6, 2.1] {
            let p = DMat4::perspective_rh(1.13, aspect, 0.05, 6000.);
            let mut seen = vec![false; BUTTONS.len()];
            for (yaw, pitch) in [
                (-0.74, -0.35),
                (0., -0.35),
                (0.74, -0.35),
                (1.45, -1.85),
                (8., -2.),
                (0., -1.6),
            ] {
                let v = DMat4::look_to_rh(glam::DVec3::ZERO, dvec3(1., pitch, yaw), glam::DVec3::Y);
                for handle in [-1., 0., 1.] {
                    for (dispatch, calling) in [(false, false), (true, false), (true, true)] {
                        let panel = Panel {
                            switches: Switches::default(),
                            clip: p * v,
                            dispatch,
                            calling,
                            insets: false,
                            footrest: ((handle + 1.) * 2.) as u32,
                            lever: p * v * lever(handle, 0.),
                            size: [900. * aspect, 900.],
                        };
                        for &key in BUTTONS {
                            let Some([x, y]) = panel.centre(key) else {
                                continue;
                            };
                            seen[key as usize] = true;
                            assert_eq!(panel.hit(x, y), Some(key), "at {aspect} yaw {yaw}");
                        }
                        assert_eq!(panel.hit(0., 0.), None);
                    }
                }
            }
            // Stand in the aisle and follow the moving pad and both tabs.
            let side = p * DMat4::look_to_rh(
                dvec3(-0.288, 0.346, 0.442),
                dvec3(0.43, -1., -0.21),
                DVec3::Y,
            );
            for key in [Button::Armrest, Button::SeatLower, Button::SeatRaise] {
                assert!(!seen[key as usize], "{key:?} through seat");
            }
            for lift in [-0.040, 0., 0.040] {
                for arm in [0., 0.5, 1.] {
                    let panel = Panel {
                        switches: Switches {
                            lift,
                            arm,
                            ..Default::default()
                        },
                        clip: side,
                        lever: side * lever(-1., 0.),
                        size: [900. * aspect, 900.],
                        dispatch: false,
                        calling: false,
                        insets: false,
                        footrest: 2,
                    };
                    for key in [Button::Armrest, Button::SeatLower, Button::SeatRaise] {
                        let [x, y] = panel
                            .centre(key)
                            .unwrap_or_else(|| panic!("{key:?}, arm {arm}, lift {lift}"));
                        assert_eq!(
                            panel.hit(x, y),
                            Some(key),
                            "at {aspect} arm {arm} lift {lift}"
                        );
                        seen[key as usize] = true;
                    }
                }
            }
            assert!(seen.iter().all(|v| *v), "unreachable control {seen:?}");
            let back = p * DMat4::look_to_rh(glam::DVec3::ZERO, -glam::DVec3::X, glam::DVec3::Y);
            let panel = Panel {
                switches: Switches::default(),
                clip: back,
                dispatch: false,
                calling: false,
                insets: false,
                footrest: 2,
                lever: back * lever(0., 0.),
                size: [900. * aspect, 900.],
            };
            assert!(BUTTONS.iter().all(|&b| panel.centre(b).is_none()));
            assert_eq!(panel.hit(450. * aspect, 650.), None);
        }
    }
    #[test]
    fn visual_traction_and_speed_are_independent_of_momentary_switch_travel() {
        for speed in [0., 1.3888889, 7.218, 16.6666667] {
            for handle in [-1., -0.123, 0., 0.74, 1.] {
                for step in 0..=7 {
                    let word = motion(speed, handle, f64::from(step) / 7.) as u32;
                    assert_eq!(word >> 21, step);
                    assert!((f64::from(word & 2047) * 0.05 - 3.6 * speed).abs() < 0.0251);
                    assert!((f64::from((word >> 11) & 1023) * 0.002 - 1. - handle).abs() < 0.0011);
                }
            }
        }
    }

    #[test]
    fn plunger_picking_moves_on_its_own_axis_and_respects_both_latches() {
        use Button::*;
        let mut panel = Panel {
            clip: DMat4::IDENTITY,
            lever: lever(-1., 0.),
            switches: Switches::default(),
            dispatch: false,
            calling: false,
            insets: false,
            footrest: 2,
            size: [900.; 2],
        };
        let buttons = [
            (Emergency, LATCH_TRAVEL),
            (Rescue, LATCH_TRAVEL),
            (Flash, FLASH_TRAVEL),
            (Bell, BELL_TRAVEL),
            (BellPedal, 0.008),
            (SandPedal, 0.008),
            (First, 0.0028),
            (Test, 0.0014),
        ];
        for (down, travel) in buttons {
            let mut values = [0.; 8];
            values[0] = motion(0., -1., 1.);
            values[2] = (((down as u32 + 1) << 17) | (u32::from(down == Emergency) << 16)) as f32;
            values[4] = (u32::from(down == Rescue) << 20) as f32;
            for (key, _) in buttons {
                panel.switches = Switches::default();
                let a = panel.plane(key).w_axis.truncate();
                panel.switches = Switches::read(&values);
                let b = panel.plane(key).w_axis.truncate();
                let stroke = if key == down { travel } else { 0. };
                assert!(
                    (a.distance(b) - f64::from(stroke)).abs() < 1e-6,
                    "{down:?} on {key:?}"
                );
            }
        }
        panel.switches = Switches {
            emergency: true,
            rescue: true,
            ..Switches::default()
        };
        assert_eq!(panel.switches.travel(Emergency), LATCH_TRAVEL);
        assert_eq!(panel.switches.travel(Rescue), LATCH_TRAVEL);
    }

    #[test]
    fn cab_ranges_are_contiguous_and_finite() {
        let mut vertices = vec![bytemuck::Zeroable::zeroed(); VERTICES];
        let ranges = fill(&mut vertices);
        let mut end = 0;
        for (start, count) in ranges {
            assert_eq!(start, end);
            assert!(count > 0 && count % 3 == 0);
            end += count;
        }
        let (points, tail) = vertices.split_at(UNIQUE);
        let indices: &[u16] = bytemuck::cast_slice(tail);
        let active = &indices[..end as usize];
        let count = usize::from(*active.iter().max().unwrap()) + 1;
        eprintln!(
            "cab vertices {count}/{UNIQUE}, indices {end}/{}",
            indices.len()
        );
        assert!(count <= points.len());
        // Lamps include 90..94, buttons use 100 + an index below 128.
        // These must never reach the traveller branch in vs_tram.
        let (interior, people) = ranges[3];
        let (pane, glass) = ranges[4];
        let (bay, rails) = ranges[5];
        assert_eq!(glass, 6);
        for (index, &id) in active.iter().enumerate() {
            assert_eq!(
                points[usize::from(id)].glow >= 257.,
                (bay..bay + rails).contains(&(index as u32))
            );
            assert_eq!(
                points[usize::from(id)].glow == 256.,
                (interior..interior + people).contains(&(index as u32))
            );
            assert_eq!(
                points[usize::from(id)].glow == 97.,
                (pane..pane + glass).contains(&(index as u32))
            );
        }
        for tri in active.chunks_exact(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| &points[i as usize]);
            assert_eq!(a.glow, b.glow);
            assert_eq!(a.glow, c.glow);
            assert!(
                a.position != b.position && b.position != c.position && a.position != c.position,
                "degenerate triangle @tag {}",
                a.glow
            );
        }
        for v in &points[..count] {
            assert!(
                v.position
                    .iter()
                    .chain(&v.normal)
                    .chain(&v.uv)
                    .chain(&v.opening)
                    .all(|x| x.is_finite())
            );
            assert!((Vec3::from_array(v.normal).length() - 1.).abs() < 0.001);
        }
    }
}
