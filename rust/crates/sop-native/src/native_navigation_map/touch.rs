//! Native input for the Source poster. All positions are physical pixels.
//! Track at most two contacts, never rotate, and never turn a pinch into a tap.
use super::{Frame, State};
use winit::event::TouchPhase;
type Point = [f64; 2];
#[derive(Clone, Copy)]
struct Finger {
    id: u64,
    at: Point,
}
#[derive(Default)]
pub(super) struct Contacts {
    fingers: [Option<Finger>; 2],
    origin: Point,
    moved: bool,
    blocked: usize,
}
#[derive(Debug, PartialEq)]
pub(in crate::native_navigation_map) enum Motion {
    None,
    Tap(Point),
    Transform { from: Point, to: Point, factor: f64 },
}
impl Contacts {
    fn count(&self) -> usize {
        self.fingers.iter().flatten().count() + self.blocked
    }
    fn pair(&self) -> (Point, f64) {
        let a = self.fingers[0].unwrap().at;
        let Some(Finger { at: b, .. }) = self.fingers[1] else {
            return (a, 0.);
        };
        (
            [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5],
            (a[0] - b[0]).hypot(a[1] - b[1]),
        )
    }
    fn advance(&mut self, phase: TouchPhase, id: u64, at: Point, dpr: f64, inside: bool) -> Motion {
        use TouchPhase::*;
        if phase == Cancelled || !at.iter().all(|v| v.is_finite()) {
            *self = Self::default();
            return Motion::None;
        }
        let index = self
            .fingers
            .iter()
            .position(|f| f.is_some_and(|p| p.id == id));
        if phase == Started {
            if index.is_some() {
                return Motion::None;
            }
            if self.blocked != 0 || self.count() == 2 || !inside {
                self.blocked = self.count().saturating_add(1);
                self.fingers = [None; 2];
                return Motion::None;
            }
            if self.fingers[0].is_none() {
                self.origin = at;
                self.moved = false;
                self.fingers[0] = Some(Finger { id, at });
            } else {
                self.fingers[1] = Some(Finger { id, at });
                self.moved = true;
            }
            return Motion::None;
        }
        if self.blocked != 0 {
            if phase == Ended {
                self.blocked -= 1;
            }
            return Motion::None;
        }
        let Some(i) = index else { return Motion::None };
        let (mut from, span) = self.pair();
        self.fingers[i] = Some(Finger { id, at });
        let (to, next) = self.pair();
        if phase == Ended {
            self.fingers[i] = None;
            if i == 0 {
                self.fingers.swap(0, 1)
            }
        }
        if !self.moved {
            if (at[0] - self.origin[0]).hypot(at[1] - self.origin[1]) < 3. * dpr {
                return if phase == Ended && inside {
                    Motion::Tap(at)
                } else {
                    Motion::None
                };
            }
            from = self.origin;
            self.moved = true;
        }
        let factor = if span >= 3. * dpr && next >= 3. * dpr {
            next / span
        } else {
            1.
        };
        if from == to && factor == 1. {
            Motion::None
        } else {
            Motion::Transform { from, to, factor }
        }
    }
}
fn transform(
    frame: Frame,
    from: Point,
    to: Point,
    factor: f64,
    limits: Point,
) -> Option<(Point, f64)> {
    if !factor.is_finite() || factor <= 0. {
        return None;
    }
    let anchor = frame.point(from).ok()??;
    let extent = (frame.half_height / factor).clamp(limits[0], limits[1]);
    let target = Frame {
        half_height: extent,
        ..frame
    }
    .point(to)
    .ok()??;
    Some((
        std::array::from_fn(|i| frame.centre[i] + (anchor[i] - target[i])),
        extent,
    ))
}
impl State {
    pub(crate) fn touching(&self) -> bool {
        self.contacts.count() > 0
    }
    pub(crate) fn cancel_touch(&mut self) {
        self.contacts = Contacts::default();
    }
    pub(crate) fn touch(&mut self, phase: TouchPhase, id: u64, at: Point) -> Option<Point> {
        let frame = self.frame?;
        let inside = frame.point(at).ok().flatten().is_some();
        match self
            .contacts
            .advance(phase, id, at, f64::from(frame.dpr), inside)
        {
            Motion::None => {}
            Motion::Tap(p) => return Some(p),
            Motion::Transform { from, to, factor } => {
                self.gesture(from, to, factor);
            }
        }
        None
    }
    pub(crate) fn gesture(&mut self, from: Point, to: Point, factor: f64) -> bool {
        if !self.active || self.search_active() {
            return false;
        }
        let (Some(frame), Some(p)) = (self.frame, self.prepared.as_ref()) else {
            return false;
        };
        // There may be many moves between published frames.
        let current = Frame {
            centre: self.centre,
            half_height: self.half_height,
            ..frame
        };
        let Some((centre, extent)) = transform(current, from, to, factor, self.zoom_range) else {
            return false;
        };
        self.centre = std::array::from_fn(|i| {
            centre[i].clamp(-p.index.origin[i], p.index.size[i] - p.index.origin[i])
        });
        self.half_height = extent;
        self.fit_on_open = false;
        self.dirty = true;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TouchPhase::*;
    #[test]
    fn tap_drag_cancel_and_foreign_lift() {
        let mut c = Contacts::default();
        let a = [10., 10.];
        let b = [14., 10.];
        let d = [19., 10.];
        assert_eq!(c.advance(Started, 99, a, 2., true), Motion::None);
        assert_eq!(c.advance(Ended, 2, b, 2., true), Motion::None);
        assert_eq!(c.advance(Ended, 99, b, 2., true), Motion::Tap(b));
        c.advance(Started, 6, a, 2., true);
        c.advance(Moved, 6, b, 2., true);
        assert_eq!(
            c.advance(Moved, 6, d, 2., true),
            Motion::Transform {
                from: a,
                to: d,
                factor: 1.
            }
        );
        assert_eq!(c.advance(Ended, 6, d, 2., true), Motion::None);
        c.advance(Started, 9, a, 1., true);
        c.advance(Cancelled, 9, a, 1., true);
        assert_eq!(c.advance(Ended, 9, a, 1., true), Motion::None);
    }
    #[test]
    fn pinch_then_pan_with_either_finger_never_picks() {
        for id in [42, 75] {
            let mut c = Contacts::default();
            c.advance(Started, 42, [300., 200.], 1., true);
            c.advance(Started, 75, [400., 200.], 1., true);
            let Motion::Transform { from, to, factor } =
                c.advance(Moved, 75, [500., 200.], 1., true)
            else {
                panic!()
            };
            assert_eq!(factor, 2.);
            let f = Frame {
                owner: 1,
                width: 960,
                height: 640,
                dpr: 1.,
                half_height: 235.,
                centre: [12., 34.],
                road_centre: [12., 34.],
                me: [0.; 2],
                heading: 0.,
                selected: None,
            };
            for min in [30., 140.] {
                let (centre, half_height) = transform(f, from, to, factor, [min, 1000.]).unwrap();
                assert_eq!(half_height, 117.5f64.max(min));
                let new = Frame {
                    centre,
                    half_height,
                    ..f
                };
                assert_eq!(f.point(from).unwrap(), new.point(to).unwrap());
            }
            assert!(transform(f, from, to, f64::NAN, [30., 1000.]).is_none());
            let x = if id == 42 { 300. } else { 500. };
            assert_eq!(c.advance(Ended, id, [x, 200.], 1., true), Motion::None);
            let other = 117 - id;
            let at = [800. - x, 210.];
            assert!(matches!(
                c.advance(Moved, other, at, 1., true),
                Motion::Transform { factor: 1., .. }
            ));
            assert_eq!(c.advance(Ended, other, at, 1., true), Motion::None);
            assert_eq!(c.count(), 0);
        }
    }
    #[test]
    fn too_many_contacts_or_touch_outside_does_not_select() {
        let mut c = Contacts::default();
        for n in 1..=4 {
            c.advance(Started, n, [1., 1.], 1., true);
        }
        for n in [2, 1, 4, 3] {
            assert_eq!(c.advance(Ended, n, [1., 1.], 1., true), Motion::None);
        }
        assert_eq!(c.count(), 0);
        c.advance(Started, 2, [1., 1.], 1., false);
        assert_eq!(c.advance(Ended, 2, [1., 1.], 1., true), Motion::None);
    }
}
