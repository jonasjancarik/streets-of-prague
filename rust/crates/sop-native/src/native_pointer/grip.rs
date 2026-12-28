//! Captured master controller drag. Relative travel uses the viewport
//! height so it stays usable with small panels and with optical zoom.
use super::{Capture, State, Target};
use sop_core::trams::{TramId, t15::Lever};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Axis {
    Undecided,
    Thrust,
    Tip,
    Returned,
}

#[derive(Clone, Copy)]
pub(super) struct Grip {
    pub(super) finger: Option<u64>,
    pub(super) witness: u64,
    origin: [f32; 2],
    stroke: f32,
    axis: Axis,
    travel: f32,
    pub(super) closing: bool,
}

impl Grip {
    pub(super) fn begin(target: Target, origin: [f64; 2], height: u32) -> Self {
        Self {
            finger: None,
            witness: target.witness,
            origin: origin.map(|a| a as f32),
            stroke: Self::stroke(height),
            axis: Axis::Undecided,
            travel: 0.,
            closing: false,
        }
    }

    pub(super) fn tipped(self) -> bool {
        self.axis == Axis::Tip
    }

    pub(super) fn stroke(height: u32) -> f32 {
        (height as f32 * 0.22).max(64.)
    }
    fn input(self) -> Lever {
        Lever::from_travel(f64::from(self.travel))
    }

    /// The gesture locks to one axis. A diagonal motion while holding
    /// power can never operate the doors or cancel a speed selection.
    pub(super) fn update(&mut self, point: [f64; 2]) -> bool {
        let dx = (point[0] as f32 - self.origin[0]) / self.stroke;
        let dy = (self.origin[1] - point[1] as f32) / self.stroke;
        if self.axis == Axis::Undecided {
            if dx > 0.32 && dx > 2. * dy.abs() {
                self.axis = Axis::Tip;
                return true;
            }
            if dy.abs() > 0.075 && dy.abs() >= dx.abs() * 0.5 {
                self.axis = Axis::Thrust;
            }
        }
        // Leave the lateral detent only once and keep the longitudinal
        // lock until the hand is lifted. Give shaky hands some hysteresis.
        if self.tipped() && dx < 0.18 {
            self.axis = Axis::Returned;
        }
        if self.axis == Axis::Thrust {
            self.travel = dy.clamp(-1.4, 1.);
        }
        false
    }
}
impl State {
    pub(crate) fn cancel_lever(&mut self) {
        if matches!(self.capture, Capture::Grip(_)) {
            self.capture = Capture::None;
            self.pressed = None;
        }
    }

    pub(crate) fn lever_input(&mut self, epoch: u32, tram: Option<TramId>, enabled: bool) -> Lever {
        if let Capture::Grip(g) = self.capture {
            if enabled
                && tram.is_some_and(|t| (u64::from(epoch) << 32 | t.0) == g.witness)
                && self.pressed.is_some_and(|p| p.witness == g.witness)
            {
                return g.input();
            }
            self.cancel_lever();
        }
        Lever::Coast
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_pointer::Panel;
    use sop_render::tram_service::cab::Button;
    use winit::keyboard::KeyCode;
    fn start() -> State {
        let t = Target {
            witness: 4 << 32 | 13,
            panel: Panel::None,
            key: KeyCode::F24,
            item: Some(Button::Grip as usize),
        };
        State {
            pressed: Some(t),
            capture: Capture::Grip(Grip::begin(t, [400., 500.], 1000)),
            ..Default::default()
        }
    }
    #[test]
    fn lateral_is_one_shot_and_cannot_turn_into_traction() {
        let mut s = start();
        let Capture::Grip(g) = &mut s.capture else {
            panic!()
        };
        assert!(!g.update([405., 501.]));
        assert!(g.update([490., 505.]));
        assert!(!g.update([550., 100.]));
        assert!(g.tipped());
        assert!(!g.update([400., 500.]));
        assert!(!g.tipped());
        assert!(!g.update([550., 100.]));
        assert!(!g.tipped());
        assert_eq!(g.input(), Lever::Coast);
    }
    #[test]
    fn loss_of_focus_vehicle_epoch_or_keyboard_override_drops_the_command() {
        for cancel in 0..4 {
            let mut s = start();
            let Capture::Grip(g) = &mut s.capture else {
                panic!()
            };
            assert!(!g.update([400., 470.]));
            assert_eq!(g.input(), Lever::Detent);
            assert!(!g.update([530., 240.]));
            assert_eq!(
                s.lever_input(4, Some(TramId(13)), true),
                Lever::Proportional(1.)
            );
            if cancel == 0 {
                s.cancel();
            }
            assert_eq!(
                s.lever_input(
                    if cancel == 2 { 5 } else { 4 },
                    Some(TramId(if cancel == 1 { 14 } else { 13 })),
                    cancel != 3
                ),
                Lever::Coast
            );
            assert_eq!(s.lever_input(4, Some(TramId(13)), true), Lever::Coast);
        }
    }
}
