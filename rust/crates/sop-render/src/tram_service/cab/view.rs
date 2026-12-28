//! The wheel has a detent at the seated position. Inside it the eye is
//! fixed and the optics magnify. Outside it the player can see the whole
//! desk over the seat, as in the two photographs in tram-15t-references.md.
use super::{DMat4, DVec3, dvec3};

// The outer shell is tied to the stock 15T glazing. The detailed lower
// desk, footboard and controller sit 112 mm lower than that old datum.
// See the measured sight line in registration.rs. Both the renderer and
// the input camera must apply this translation before the bogie transforms.
pub(crate) const WINDOW: f64 = 0.112;
pub fn datum(seat: [f64; 3]) -> DVec3 {
    DVec3::from(seat) + dvec3(0.1, 0.78 - WINDOW, 0.)
}

pub const SEATED: DVec3 = dvec3(-0.136, 0.180, 0.);
pub(crate) const DIP: f64 = 0.246;
const OVERVIEW: DVec3 = dvec3(-0.265, 0.397, 0.);
// At the second stop the eye is just inside the partition. The first
// stop stays high enough to press controls on both wings and the rack.
const SHOULDER: DVec3 = dvec3(-0.350, 0.222, -0.024);
const STOP: f64 = 0.64;
const REAR: f64 = 0.46;

/// A large wheel event can always return to normal in one movement.
/// It cannot also start the opposite gesture.
pub fn wheel(zoom: f64, delta_y: f64) -> f64 {
    let next = zoom * (-0.0025 * delta_y).exp();
    let (lo, hi) = if zoom > 1. {
        (1., 3.)
    } else if zoom < 1. {
        (if zoom <= STOP { REAR } else { STOP }, 1.)
    } else {
        (STOP, 3.)
    };
    next.clamp(lo, hi)
}

pub fn apply(camera: &mut sop_core::Camera, frame: DMat4, zoom: f64, yaw: f64, pitch: f64) {
    // Use the pitched front section, not the track tangent at the joint.
    let ease = |step: f64| {
        let t = step.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let lift = ease((1. - zoom) / (1. - STOP));
    let back = ease((STOP - zoom) / (STOP - REAR));
    let offset = OVERVIEW * lift + (SHOULDER - OVERVIEW) * back;
    let eye = frame.transform_point3(offset);
    if zoom > 1. {
        camera.fov = 2.
            * ((camera.fov.to_radians() * 0.5).tan() / zoom)
                .atan()
                .to_degrees();
    }
    let pitch = (pitch - DIP - (0.548 - DIP) * lift + 0.058 * back).clamp(-1.54, 1.54);
    let (s, c) = yaw.sin_cos();
    let forward = dvec3(c * pitch.cos(), pitch.sin(), -s * pitch.cos());
    camera.eye = eye.to_array();
    camera.target = (eye + frame.transform_vector3(forward)).to_array();
    camera.up = frame.y_axis.truncate().to_array();
}

/// Mirrors and the picker must agree on camera ownership. Preserve the
/// original seated radius, and admit only the two short segments over and behind the seat.
pub(crate) fn inside(cab: DMat4, eye: DVec3) -> bool {
    if cab.w_axis.truncate().distance_squared(eye) < 0.35 * 0.35 {
        return true;
    }
    let delta = eye - cab.transform_point3(SEATED);
    let on_segment = |p: DVec3, v: DVec3| {
        let t = (p.dot(v) / v.length_squared()).clamp(0., 1.);
        (p - v * t).length_squared() < 0.06 * 0.06
    };
    let arm = cab.transform_vector3(OVERVIEW);
    on_segment(delta, arm) || on_segment(delta - arm, cab.transform_vector3(SHOULDER) - arm)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tram_service::cab::{BUTTONS, Button, Panel, lever};

    #[test]
    fn wheel_stops_at_seated_in_either_direction() {
        let start = wheel(1., -120.);
        assert!((1.3..1.4).contains(&start));
        assert_eq!(wheel(start, 800.), 1.);
        assert_eq!(wheel(1., f64::MAX), STOP);
        assert_eq!(wheel(STOP, -800.), 1.);
        assert_eq!(wheel(STOP, 800.), REAR);
        assert!(wheel(STOP, 90.) < STOP);
        assert_eq!(wheel(REAR, -500.), 1.);
        assert_eq!(wheel(1., -f64::MAX), 3.);
        assert_eq!(wheel(3., 800.), 1.);
    }

    #[test]
    fn over_seat_keeps_both_wings_live_on_a_pitched_curve() {
        let cab = DMat4::from_translation(dvec3(-4405., 12.082, 1340.))
            * DMat4::from_rotation_y(1.48)
            * DMat4::from_rotation_z(0.054);
        let frame = cab * DMat4::from_translation(SEATED);
        let mut camera = sop_core::Camera {
            eye: [0.; 3],
            target: [0.; 3],
            up: [0.; 3],
            fov: 55.,
            near: 0.2,
        };
        for n in 0..=16 {
            apply(
                &mut camera,
                frame,
                1. - (1. - STOP) * f64::from(n) / 16.,
                0.,
                0.,
            );
            assert!(inside(cab, camera.eye.into()));
            assert_eq!(camera.fov, 55.);
        }
        let eye = DVec3::from(camera.eye);
        assert!(!inside(cab, eye + cab.z_axis.truncate() * 0.19));
        assert!(!inside(cab, eye + cab.y_axis.truncate() * 0.15));
        let (p, v) = camera.matrices(1.6);
        let panel = Panel {
            switches: Default::default(),
            clip: p * v * cab,
            lever: p * v * cab * lever(-1., 0.),
            size: [1920., 1200.],
            footrest: 2,
            dispatch: false,
            calling: false,
        };
        for &key in BUTTONS {
            let (side, ..) = key.key();
            if side.abs() <= 3 && panel.visible(key) {
                let [x, y] = panel.centre(key).unwrap_or_else(|| panic!("{key:?}"));
                assert_eq!(panel.hit(x, y), Some(key));
            }
        }
        assert!(panel.centre(Button::Grip).is_some());
        for n in 0..=16 {
            apply(
                &mut camera,
                frame,
                STOP - (STOP - REAR) * f64::from(n) / 16.,
                0.,
                0.,
            );
            let eye = DVec3::from(camera.eye);
            assert!(inside(cab, eye));
            assert!(cab.inverse().transform_point3(eye).x > -0.50);
        }
        let eye = DVec3::from(camera.eye);
        assert!(eye.distance(frame.transform_point3(SHOULDER)) < 1e-8);
        assert!(!inside(cab, eye - cab.x_axis.truncate() * 0.09));
        apply(&mut camera, frame, 1., 0., 0.);
        assert!(DVec3::from(camera.eye).distance(frame.w_axis.truncate()) < 1e-8);
        apply(&mut camera, frame, 3., 1.2, 0.17);
        assert!(DVec3::from(camera.eye).distance(frame.w_axis.truncate()) < 1e-8);
        assert!(camera.fov < 20.);
    }
}
