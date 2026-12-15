//! Source touch.ts app contacts, separate from controls already captured
//! by the stick or pedals. Deltas are expressed in logical pixels.
use super::{Phase, Point};
use sop_core::play::View;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    pub view: View,
    pub size: [u32; 2],
    pub dpr: f64,
    pub epoch: u32,
}
#[derive(Default)]
pub(super) struct Gesture {
    frame: Option<Frame>,
    contacts: [Option<(u64, Point)>; 16],
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Motion {
    Held,
    Look(Point),
    Zoom(f64),
}
impl Gesture {
    pub(super) fn sync(&mut self, frame: Option<Frame>) {
        if self.frame != frame {
            self.frame = frame;
            self.contacts.fill(None);
        }
    }
    fn spread(&self) -> Option<f64> {
        let mut points = self.contacts.iter().flatten();
        let (_, a) = points.next()?;
        let (_, b) = points.next()?;
        if points.next().is_some() {
            return None;
        }
        let d = (a[0] - b[0]).hypot(a[1] - b[1]);
        (d.is_finite() && d > 0.).then_some(d)
    }
    pub(super) fn update(&mut self, id: u64, phase: Phase, at: Point) -> Option<Motion> {
        let frame = self.frame?;
        let overhead = frame.view == View::Overhead;
        let found = self
            .contacts
            .iter()
            .position(|f| f.is_some_and(|(key, _)| key == id));
        if matches!(phase, Phase::End | Phase::Cancel) || !at.into_iter().all(f64::is_finite) {
            self.contacts[found?] = None;
            return Some(Motion::Held);
        }
        let p = at.map(|v| v / frame.dpr);
        if matches!(phase, Phase::Start) {
            if found.is_none()
                && (overhead || self.contacts[0].is_none())
                && let Some(slot) = self.contacts.iter_mut().find(|f| f.is_none())
            {
                *slot = Some((id, p));
            }
            return Some(Motion::Held);
        }
        let i = found?;
        let old = overhead.then(|| self.spread()).flatten();
        let (_, prev) = self.contacts[i].replace((id, p))?;
        if overhead {
            if let Some((before, after)) = old.zip(self.spread()) {
                let factor = before / after;
                if factor.is_finite() && factor > 0. {
                    return Some(Motion::Zoom(factor));
                }
            }
            return Some(Motion::Held);
        }
        let side = f64::from(frame.size[0].min(frame.size[1])) / frame.dpr;
        let scale = 180. / side.max(240.);
        Some(Motion::Look([
            (p[0] - prev[0]) * scale,
            (p[1] - prev[1]) * scale,
        ]))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn frame(view: View) -> Frame {
        Frame {
            view,
            size: [1920, 1280],
            dpr: 2.,
            epoch: 3,
        }
    }
    #[test]
    fn only_first_swipe_turns_and_never_crosses_camera_or_scene() {
        let mut g = Gesture::default();
        for view in [View::Eye, View::Third] {
            g.sync(Some(frame(view)));
            g.update(8, Phase::Start, [300., 200.]);
            g.update(7, Phase::Start, [400., 200.]);
            assert_eq!(g.update(7, Phase::Move, [600., 300.]), None);
            assert_eq!(
                g.update(8, Phase::Move, [940., 520.]),
                Some(Motion::Look([90., 45.]))
            );
            assert_eq!(
                g.update(8, Phase::Move, [300., 520.]),
                Some(Motion::Look([-90., 0.]))
            );
            g.sync(Some(Frame {
                epoch: 4,
                ..frame(view)
            }));
            assert_eq!(g.update(8, Phase::Move, [320., 530.]), None);
        }
    }
    #[test]
    fn zero_spread_and_third_finger_rebase_without_a_zoom_jump() {
        let mut g = Gesture::default();
        g.sync(Some(frame(View::Overhead)));
        for i in [3, 5] {
            g.update(i, Phase::Start, [200., 200.]);
        }
        assert_eq!(g.update(5, Phase::Move, [300., 200.]), Some(Motion::Held));
        assert_eq!(
            g.update(5, Phase::Move, [400., 200.]),
            Some(Motion::Zoom(0.5))
        );
        g.update(1, Phase::Start, [900., 600.]);
        assert_eq!(g.update(5, Phase::Move, [800., 200.]), Some(Motion::Held));
        g.update(1, Phase::Cancel, [0.; 2]);
        assert_eq!(
            g.update(5, Phase::Move, [500., 200.]),
            Some(Motion::Zoom(2.))
        );
        g.update(3, Phase::End, [0.; 2]);
        assert_eq!(g.update(5, Phase::Move, [700., 200.]), Some(Motion::Held));
        g.sync(None);
        assert_eq!(g.update(5, Phase::Move, [400., 200.]), None);
    }
}
