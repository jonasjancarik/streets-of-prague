//! Holding a road-view inset is a momentary glance, not a desk switch.
//! The picture vanishes during the turn, so keep the press on its
//! original vehicle until release, cancellation or a change of view.
use super::{Capture, Panel, Published, State, Target};
use sop_core::trams::TramId;
use sop_render::tram_service::cab::glance::Side;
use winit::keyboard::KeyCode;

impl Target {
    pub(super) fn mirror(side: Side, witness: u64) -> Self {
        // Private HUD identifier. No key is ever sent to the game.
        Self {
            panel: Panel::None,
            key: KeyCode::F23,
            item: Some(side as usize),
            witness,
        }
    }
    pub(super) fn mirror_key(self) -> Option<Side> {
        if self.panel != Panel::None || self.key != KeyCode::F23 {
            return None;
        }
        Side::from_index(self.item?)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Glance {
    side: Side,
    witness: u64,
    phase: f64,
}

impl State {
    pub(super) fn glance(&self) -> Option<Glance> {
        match self.published {
            Published::Street(_, g) => g,
            _ => None,
        }
    }

    pub(super) fn clear_glance(&mut self) {
        if let Published::Street(_, g) = &mut self.published {
            *g = None;
        }
    }

    pub(crate) fn advance_glance(
        &mut self,
        epoch: u32,
        tram: Option<TramId>,
        enabled: bool,
        dt: f64,
    ) {
        if self.panel != Panel::None {
            return;
        }
        let witness = tram
            .filter(|_| enabled)
            .map(|id| u64::from(epoch) << 32 | id.0);
        let contact = match self.capture {
            Capture::Touch(_, t) => Some(t),
            Capture::None => self.pressed,
            _ => None,
        };
        if let Some((target, side)) = contact.and_then(|t| Some((t, t.mirror_key()?))) {
            if Some(target.witness) != witness {
                self.capture = Capture::None;
                self.pressed = None;
                self.clear_glance();
                return;
            }
            let previous = self
                .glance()
                .filter(|g| g.witness == target.witness && g.side == side);
            let phase = (previous.map_or(0., |g| g.phase) + dt / 0.28).min(1.);
            self.published = Published::Street(
                self.corners(),
                Some(Glance {
                    side,
                    witness: target.witness,
                    phase,
                }),
            );
        } else if let Published::Street(_, Some(g)) = &mut self.published {
            g.phase -= dt / 0.22;
            if g.phase <= 0. || Some(g.witness) != witness {
                self.clear_glance();
            }
        }
    }

    pub(crate) fn glance_for(&self, epoch: u32, id: TramId) -> Option<(Side, f64)> {
        self.glance()
            .filter(|g| g.witness == (u64::from(epoch) << 32 | id.0))
            .map(|g| (g.side, g.phase))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_mirror_hold_turns_and_returns_without_sending_a_key() {
        let id = TramId(411);
        for side in [Side::Left, Side::Right] {
            for touch in [false, true] {
                let t = Target::mirror(side, (7u64 << 32) | id.0);
                let mut s = State::default();
                if touch {
                    s.capture = Capture::Touch(8, t);
                } else {
                    s.pressed = Some(t);
                }
                let step = |s: &mut State| s.advance_glance(7, Some(id), true, 1. / 60.);
                step(&mut s);
                assert!(s.glance_for(7, id).unwrap().1 < 0.1);
                for _ in 0..24 {
                    s.publish(Panel::None, None);
                    s.publish_corners(None);
                    step(&mut s);
                }
                assert_eq!(s.glance_for(7, id), Some((side, 1.)));
                assert!(s.glance_for(8, id).is_none());
                assert!(s.glance_for(7, TramId(412)).is_none());
                if touch {
                    assert!(s.finish_touch(1, false).is_none());
                    step(&mut s);
                    assert_eq!(s.glance_for(7, id), Some((side, 1.)));
                    s.pressed = s.finish_touch(8, false);
                }
                assert!(s.release(Some(t)).is_none());
                step(&mut s);
                assert!((0.8..1.).contains(&s.glance_for(7, id).unwrap().1));
                for _ in 0..14 {
                    step(&mut s);
                }
                assert!(s.glance_for(7, id).is_none());
                for n in 0..6 {
                    s.pressed = Some(t);
                    step(&mut s);
                    match n {
                        0 => s.invalidate(),
                        1 => s.advance_glance(7, None, true, 1. / 60.),
                        2 => s.advance_glance(7, Some(id), false, 1. / 60.),
                        3 => s.advance_glance(9, Some(id), true, 1. / 60.),
                        4 => s.advance_glance(7, Some(TramId(400)), true, 1. / 60.),
                        _ => s.publish(Panel::Pause, None),
                    }
                    assert!(s.pressed.is_none() && s.glance().is_none());
                }
            }
        }
    }
}
