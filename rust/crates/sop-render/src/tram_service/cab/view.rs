//! The wheel has a detent at the seated position. Inside it the eye is
//! fixed and the optics magnify. Outside it the player can see the whole
//! desk over the seat, as in the photographs in tram-15t-references.md.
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
// Centre the seat cushion as well as the keys. Use the same coordinates
// throughout the inspection arc so that the mirror and input frusta agree.
const SHOULDER: DVec3 = dvec3(-0.353, 0.21217, -0.00177);
// Oblique view from the door. See the 9326 comparison in registration.rs.
const BESIDE: DVec3 = dvec3(-0.15189, 0.16577, 0.44219);
pub(super) const SIDE: f64 = 0.33;
const STOP: f64 = 0.64;
pub(super) const REAR: f64 = 0.46;

/// A large wheel event can always return to normal in one movement.
/// It cannot also start the opposite gesture.
pub fn wheel(zoom: f64, delta_y: f64) -> f64 {
    let next = zoom * (-0.0025 * delta_y).exp();
    let (lo, hi) = if zoom > 1. {
        (1., 3.)
    } else if zoom < 1. {
        (
            if zoom <= REAR {
                SIDE
            } else if zoom <= STOP {
                REAR
            } else {
                STOP
            },
            1.,
        )
    } else {
        (STOP, 3.)
    };
    next.clamp(lo, hi)
}

pub fn apply(camera: &mut sop_core::Camera, frame: DMat4, zoom: f64, yaw: f64, pitch: f64) {
    apply_seated(camera, frame, zoom, yaw, pitch, 0.);
}

/// The driver's head follows the suspension. The three inspection views
/// are fixed to the vehicle so that the adjustment itself can be seen.
pub fn apply_seated(
    camera: &mut sop_core::Camera,
    frame: DMat4,
    zoom: f64,
    yaw: f64,
    pitch: f64,
    seat_offset: f64,
) {
    // Use the vertical of the pitched leading body.
    let ease = |step: f64| {
        let t = step.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let lift = ease((1. - zoom) / (1. - STOP));
    let back = ease((STOP - zoom) / (STOP - REAR));
    let beside = ease((REAR - zoom) / (REAR - SIDE));
    let offset = DVec3::Y * seat_offset * (1. - lift)
        + OVERVIEW * lift
        + (SHOULDER - OVERVIEW) * back
        + (BESIDE - SHOULDER) * beside;
    let eye = frame.transform_point3(offset);
    if zoom > 1. {
        camera.fov = 2.
            * ((camera.fov.to_radians() * 0.5).tan() / zoom)
                .atan()
                .to_degrees();
    } else {
        camera.fov += (49.7 - camera.fov) * back + (56.619 - 49.7) * beside;
    }
    let shoulder = back - beside;
    let tilt = DIP * (1. - lift) + 0.548 * (lift - back) + 0.46136 * shoulder + 0.76012 * beside;
    let pitch = (pitch - tilt).clamp(-1.54, 1.54);
    let (s, c) = (yaw - 0.01256 * shoulder + 0.19571 * beside).sin_cos();
    let forward = dvec3(c * pitch.cos(), pitch.sin(), -s * pitch.cos());
    camera.eye = eye.to_array();
    camera.target = (eye + frame.transform_vector3(forward)).to_array();
    camera.up = if beside == 0. {
        frame.y_axis.truncate().to_array()
    } else {
        let right = dvec3(s, 0., c);
        let (sin, cos) = (0.07969 * beside).sin_cos();
        frame
            .transform_vector3(right.cross(forward) * cos - right * sin)
            .to_array()
    };
}

/// Mirrors and the picker must agree on camera ownership. Preserve the
/// seated radius and the three short segments of the inspection path.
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
    let rear = cab.transform_vector3(SHOULDER);
    on_segment(delta, arm)
        || on_segment(delta - arm, rear - arm)
        || on_segment(delta - rear, cab.transform_vector3(BESIDE) - rear)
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
        assert_eq!(wheel(REAR, 500.), SIDE);
        assert_eq!(wheel(SIDE, 500.), SIDE);
        assert_eq!(wheel(SIDE, -500.), 1.);
        assert_eq!(wheel(1., -f64::MAX), 3.);
        assert_eq!(wheel(3., 800.), 1.);
    }

    #[test]
    fn height_follows_the_car_and_merges_into_the_fixed_overview() {
        let car = DMat4::from_translation(dvec3(-4481., 12., 1921.))
            * DMat4::from_rotation_y(1.34)
            * DMat4::from_rotation_z(-0.080);
        let frame = car * DMat4::from_translation(SEATED);
        for setting in [-0.04, 0., 0.04] {
            for zoom in (33..=100).map(|i| f64::from(i) / 100.).chain([2.4]) {
                let mut camera = sop_core::Camera {
                    eye: [0.; 3],
                    target: [0.; 3],
                    up: [0.; 3],
                    fov: 55.,
                    near: 0.02,
                };
                apply_seated(&mut camera, frame, zoom, 0., 0., setting);
                let eye = DVec3::from(camera.eye);
                assert!(inside(car, eye));
                if zoom >= 1. {
                    assert!(eye.distance(frame.transform_point3(DVec3::Y * setting)) < 1e-8);
                }
                if zoom <= STOP {
                    apply(&mut camera, frame, zoom, 0., 0.);
                    assert!(eye.distance(camera.eye.into()) < 1e-8);
                }
            }
        }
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
            insets: false,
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
        for n in 0..=16 {
            camera.fov = 55.;
            apply(
                &mut camera,
                frame,
                REAR - (REAR - SIDE) * f64::from(n) / 16.,
                0.,
                0.,
            );
            let eye = DVec3::from(camera.eye);
            assert!(inside(cab, eye));
            let up = DVec3::from(camera.up);
            assert!(up.is_normalized());
            if n == 0 {
                // In unrolled views up is the vehicle vertical. The view
                // matrix removes its component along the gaze.
                assert_eq!(up, cab.y_axis.truncate());
            } else {
                assert!(up.dot(eye - DVec3::from(camera.target)).abs() < 1e-8);
            }
        }
        let eye = DVec3::from(camera.eye);
        assert!(eye.distance(frame.transform_point3(BESIDE)) < 1e-8);
        assert!(!inside(cab, eye + cab.z_axis.truncate() * 0.12));
        camera.fov = 55.;
        apply(&mut camera, frame, 1., 0., 0.);
        assert!(DVec3::from(camera.eye).distance(frame.w_axis.truncate()) < 1e-8);
        apply(&mut camera, frame, 3., 1.2, 0.17);
        assert!(DVec3::from(camera.eye).distance(frame.w_axis.truncate()) < 1e-8);
        assert!(camera.fov < 20.);
    }
}
