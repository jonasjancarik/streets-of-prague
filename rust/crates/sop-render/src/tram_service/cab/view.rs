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
const STOP: f64 = 0.64;

/// A large wheel event can always return to normal in one movement.
/// It cannot also start the opposite gesture.
pub fn wheel(zoom: f64, delta_y: f64) -> f64 {
    let next = zoom * (-0.0025 * delta_y).exp();
    let (lo, hi) = if zoom > 1. {
        (1., 3.)
    } else if zoom < 1. {
        (STOP, 1.)
    } else {
        (STOP, 3.)
    };
    next.clamp(lo, hi)
}

pub fn apply(camera: &mut sop_core::Camera, frame: DMat4, zoom: f64, yaw: f64, pitch: f64) {
    // Use the pitched front section, not the track tangent at the joint.
    let t = ((1. - zoom) / (1. - STOP)).clamp(0., 1.);
    let blend = t * t * (3. - 2. * t);
    let eye = frame.transform_point3(OVERVIEW * blend);
    if zoom > 1. {
        camera.fov = 2.
            * ((camera.fov.to_radians() * 0.5).tan() / zoom)
                .atan()
                .to_degrees();
    }
    let pitch = (pitch - DIP - (0.548 - DIP) * blend).clamp(-1.54, 1.54);
    let (s, c) = yaw.sin_cos();
    let forward = dvec3(c * pitch.cos(), pitch.sin(), -s * pitch.cos());
    camera.eye = eye.to_array();
    camera.target = (eye + frame.transform_vector3(forward)).to_array();
    camera.up = frame.y_axis.truncate().to_array();
}

/// Mirrors and the picker must agree on camera ownership. Preserve the
/// original seated radius, and admit only the short path to the overview.
pub(crate) fn inside(cab: DMat4, eye: DVec3) -> bool {
    if cab.w_axis.truncate().distance_squared(eye) < 0.35 * 0.35 {
        return true;
    }
    let delta = eye - cab.transform_point3(SEATED);
    let arm = cab.transform_vector3(OVERVIEW);
    let t = (delta.dot(arm) / arm.length_squared()).clamp(0., 1.);
    (delta - arm * t).length_squared() < 0.06 * 0.06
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
        apply(&mut camera, frame, 1., 0., 0.);
        assert!(DVec3::from(camera.eye).distance(frame.w_axis.truncate()) < 1e-8);
        apply(&mut camera, frame, 3., 1.2, 0.17);
        assert!(DVec3::from(camera.eye).distance(frame.w_axis.truncate()) < 1e-8);
        assert!(camera.fov < 20.);
    }
}
