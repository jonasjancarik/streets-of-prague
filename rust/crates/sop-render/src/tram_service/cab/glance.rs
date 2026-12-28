//! A reversible head check from the driving eye. The two edge pictures
//! are aids for a narrow screen. Holding one turns the view towards the
//! real glass, without moving the observer or changing their orbit.
use super::{view, wing};
use glam::{DMat4, DVec3};
use sop_core::Camera;

pub(in crate::tram_service) const WIDTH: f64 = 0.158;
pub(in crate::tram_service) const HEIGHT: f64 = 0.294;
pub(in crate::tram_service) const ASPECT: f64 = WIDTH / HEIGHT;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Left,
    Right,
}
impl Side {
    pub fn from_index(index: usize) -> Option<Self> {
        [Self::Left, Self::Right].get(index).copied()
    }
    /// frame is the vehicle basis at the nominal seated position. Use
    /// the actual eye so that both ends of the seat travel centre the glass.
    pub fn look(self, camera: &mut Camera, frame: DMat4, phase: f64) {
        if phase <= 0. {
            return;
        }
        let centre = frame.transform_point3(wing(self as usize, 0.5, 0.5) - view::SEATED);
        let eye = DVec3::from(camera.eye);
        let offset = centre - eye;
        let forward = (DVec3::from(camera.target) - eye).normalize();
        let t = phase.min(1.);
        let q = t * t * (3. - 2. * t);
        let look = forward
            .lerp(offset.normalize(), q)
            .try_normalize()
            .unwrap_or(forward);
        // Keep context around the bracket and a similar apparent size
        // on the near and far side. Magnification starts after the turn.
        let half_angle = (HEIGHT / (2. * offset.length() * 0.49)).clamp(0.18, 0.28);
        let base = (camera.fov.to_radians() * 0.5).tan();
        camera.target = (eye + look).to_array();
        camera.fov = 2. * (base + (half_angle - base) * q * q).atan().to_degrees();
    }
}

/// Actual viewport, in physical pixels. Hit testing and rendering must
/// agree even in a tall window or on a high-DPI monitor.
pub(in crate::tram_service) fn inset([w, h]: [f32; 2], index: usize) -> [f32; 4] {
    let height = (h * 0.272).min(w * 0.30);
    let width = height * ASPECT as f32;
    let x = if index == 0 {
        w * 0.012
    } else {
        w * 0.988 - width
    };
    [x, h * 0.26, width, height]
}

fn hit(size: [f64; 2], point: [f64; 2]) -> Option<Side> {
    for side in [Side::Left, Side::Right] {
        let [x, y, w, h] = inset(size.map(|v| v as f32), side as usize).map(f64::from);
        let u = (point[0] - x) / w;
        let v = (point[1] - y) / h;
        if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
            continue;
        }
        // Same rounded silhouette as the discard in mirrors.wgsl.
        let dx = (0.019 - u.min(1. - u) * WIDTH).max(0.);
        let dy = (0.019 - v.min(1. - v) * HEIGHT).max(0.);
        if dx * dx + dy * dy <= 0.019 * 0.019 {
            return Some(side);
        }
    }
    None
}

impl super::Button {
    /// Index the pan and tilt axes in the same order as the two motor pairs.
    pub fn mirror_step(self) -> Option<(usize, i8)> {
        use super::Button::*;
        match self {
            West => Some((0, -1)),
            East => Some((0, 1)),
            Down => Some((1, -1)),
            Up => Some((1, 1)),
            _ => None,
        }
    }
}

impl super::Panel {
    pub fn mirror_at(&self, x: f64, y: f64) -> Option<Side> {
        if self.insets {
            hit(self.size, [x, y])
        } else {
            None
        }
    }
    pub fn mirror_centres(&self) -> Option<[[f64; 2]; 2]> {
        self.insets.then(|| {
            std::array::from_fn(|i| {
                let [x, y, w, h] = inset(self.size.map(|v| v as f32), i).map(f64::from);
                [x + w * 0.5, y + h * 0.5]
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::dvec3;

    #[test]
    fn only_the_drawn_mirror_is_a_target() {
        for [w, h] in [[360., 800.], [1440., 900.], [2560., 1080.], [3840., 2160.]] {
            let size = [w, h];
            assert_eq!(hit(size, [w / 2., h / 2.]), None);
            for side in [Side::Left, Side::Right] {
                let [x, y, dx, dy] = inset([w as f32, h as f32], side as usize).map(f64::from);
                for [u, v] in [[0.5, 0.5], [0.04, 0.2], [0.9, 0.83]] {
                    assert_eq!(hit(size, [x + u * dx, y + v * dy]), Some(side));
                }
                for [u, v] in [[0.01, 0.01], [0.99, 0.99], [-0.001, 0.5], [0.5, 1.001]] {
                    assert_eq!(hit(size, [x + u * dx, y + v * dy]), None);
                }
            }
        }
        assert_eq!(Side::from_index(2), None);
    }

    #[test]
    fn a_glance_centres_the_mounted_glass_without_leaving_the_seat() {
        let cab = DMat4::from_translation(dvec3(-4119., 8., 1357.))
            * DMat4::from_rotation_y(0.77)
            * DMat4::from_rotation_z(-0.075);
        let frame = cab * DMat4::from_translation(view::SEATED);
        for side in [Side::Left, Side::Right] {
            for lift in [-0.04, 0., 0.04] {
                let mut initial = Camera {
                    eye: [0.; 3],
                    target: [0.; 3],
                    up: [0.; 3],
                    fov: 55.,
                    near: 0.02,
                };
                view::apply_seated(&mut initial, frame, 1., 0.08, -0.01, lift);
                let mut last = initial.fov;
                for k in 0..=16 {
                    let mut view = initial;
                    side.look(&mut view, frame, k as f64 / 16.);
                    assert_eq!(view.eye, initial.eye);
                    assert_eq!(view.up, initial.up);
                    if k == 0 {
                        assert_eq!(view.target, initial.target);
                    }
                    assert!(view.fov <= last + 1e-8);
                    last = view.fov;
                    if k == 16 {
                        let (p, v) = view.matrices(1.6);
                        let project =
                            |x, y| (p * v * cab).project_point3(wing(side as usize, x, y));
                        let centre = project(0.5, 0.5);
                        assert!(centre.x.abs() < 1e-6 && centre.y.abs() < 1e-6);
                        let height = 0.5 * (project(0.5, 0.).y - project(0.5, 1.).y);
                        assert!((0.42..0.54).contains(&height), "{side:?} {lift} {height}");
                    }
                }
            }
        }
    }
}
