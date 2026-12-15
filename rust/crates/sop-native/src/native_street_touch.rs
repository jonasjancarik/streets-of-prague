//! Native Source touch capture. No motion is applied here. The resulting thumb
//! and pedal state is merged with the normal keyboard and gamepad controls.
#[path = "native_touch_camera.rs"]
mod camera;
use crate::{App, native_pointer::Panel};
use sop_app::{mvp::TouchPhase as Phase, touch::Raw};
use sop_render::street_touch::{Action, Buttons, Layout, Picture, Point, Target};
use winit::keyboard::KeyCode;
pub(super) fn buttons(
    surface: Option<Surface>,
    prompt: Option<crate::native_game_hud::FootPrompt>,
    handoff: bool,
    board: Option<&str>,
    foot: bool,
    taxi: Option<bool>,
) -> Buttons {
    use crate::native_game_hud::FootPrompt;
    match surface.map(|s| s.seat) {
        Some(Seat::Street) if foot => {
            let door = board.is_some_and(|s| {
                [
                    "E GET ON THE ",
                    "X GET ON THE ",
                    "E NASTOUPIT DO LINKY ",
                    "X NASTOUPIT DO LINKY ",
                ]
                .iter()
                .any(|prefix| s.starts_with(prefix))
            });
            let action = if handoff {
                Some(Action::Deliver)
            } else if door {
                Some(Action::Ride)
            } else {
                match prompt {
                    Some(FootPrompt::Car | FootPrompt::Helicopter) => Some(Action::Enter),
                    Some(FootPrompt::Cycle) => Some(Action::Ride),
                    Some(FootPrompt::TakeBag) => Some(Action::TakeBag),
                    Some(FootPrompt::PutBag) => Some(Action::PutBag),
                    Some(FootPrompt::Metro(_)) => Some(Action::Metro),
                    _ => None,
                }
            };
            Buttons {
                action,
                jump: true,
                taxi: taxi.map(|cancel| {
                    if cancel {
                        Action::CancelTaxi
                    } else {
                        Action::Taxi
                    }
                }),
                horn: None,
            }
        }
        Some(seat @ (Seat::Car(_) | Seat::Tram | Seat::Aircraft)) => Buttons {
            action: Some(Action::Exit),
            horn: match seat {
                Seat::Car(_) => Some(Action::Horn),
                Seat::Tram => Some(Action::Bell),
                _ => None,
            },
            ..Default::default()
        },
        _ => Buttons::default(),
    }
}
use winit::event::{TouchPhase, WindowEvent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seat {
    Street,
    Car(u64),
    Aircraft,
    Tram,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Surface {
    seat: Seat,
    layout: Layout,
}
#[derive(Clone, Copy)]
struct Finger {
    id: u64,
    target: Target,
    at: Point,
}

#[derive(Default)]
pub(super) struct State {
    enabled: bool,
    buttons: Buttons,
    horn_sent: bool,
    camera: camera::Gesture,
    assist: bool,
    published: Option<Surface>,
    fingers: [Option<Finger>; 16],
    origin: Option<Point>,
    push: Point,
}
impl State {
    fn held(&self) -> bool {
        self.fingers.iter().any(Option::is_some)
    }
    pub(super) fn cancel(&mut self) {
        self.camera.sync(None);
        self.published = None;
        self.buttons = Buttons::default();
        self.assist = false;
        self.fingers.fill(None);
        self.origin = None;
        self.push = [0.; 2];
    }
    fn sync(&mut self, next: Option<Surface>) {
        if self.published != next {
            self.cancel();
        }
    }
    fn update(&mut self, id: u64, phase: Phase, at: Point) -> bool {
        let Some(surface) = self.published else {
            return false;
        };
        let l = surface.layout;
        let found = self
            .fingers
            .iter()
            .position(|f| f.is_some_and(|p| p.id == id));
        if matches!(phase, Phase::End | Phase::Cancel) || !at.iter().all(|v| v.is_finite()) {
            let Some(i) = found else { return false };
            if self.fingers[i].take().unwrap().target == Target::Stick {
                self.origin = None;
                self.push = [0.; 2];
            }
            return true;
        }
        let p = at.map(|v| v / l.scale);
        let i = if let Some(i) = found {
            i
        } else {
            if !matches!(phase, Phase::Start) {
                return false;
            }
            let Some(target) = l.hit(p, self.buttons) else {
                return false;
            };
            let Some(i) = self.fingers.iter().position(Option::is_none) else {
                return true;
            };
            if target == Target::Toggle {
                self.assist = !self.assist;
            }
            if target == Target::Stick {
                if self.origin.is_some() {
                    return true;
                }
                let [x, y] = l.centre;
                self.origin = Some(if (p[0] - x).hypot(p[1] - y) > l.radius {
                    p
                } else {
                    l.centre
                });
            }
            self.fingers[i] = Some(Finger { id, target, at: p });
            i
        };
        let f = self.fingers[i].as_mut().unwrap();
        f.at = p;
        if f.target == Target::Stick {
            let [x, y] = self.origin.unwrap();
            let (dx, dy) = (p[0] - x, y - p[1]);
            let divisor = dx.hypot(dy).max(48.);
            self.push = [dx / divisor, dy / divisor];
        }
        true
    }
    fn pedals(&self) -> [bool; 3] {
        let mut down = [false; 3];
        if let Some(s) = self.published {
            for f in self.fingers.iter().flatten() {
                match f.target {
                    Target::Hand => down[2] = true,
                    Target::Pedals => match s.layout.pedal(f.at) {
                        1 => down[0] = true,
                        -1 => down[1] = true,
                        _ => {}
                    },
                    Target::Stick | Target::Toggle | Target::Button(_) => {}
                }
            }
        }
        down
    }
    fn raw(&self) -> Raw {
        let [gas, brake, hand] = self.pedals();
        Raw {
            x: self.push[0],
            y: self.push[1],
            pedal: gas as u8 as f64 - brake as u8 as f64,
            brake: hand,
            stick_only: self.published.is_some_and(|s| s.layout.stick_only),
        }
    }
    fn merge(
        &self,
        controls: sop_core::driving::Controls,
        heading: f64,
        forward: f64,
    ) -> sop_core::driving::Controls {
        let Some(s) = self.published else {
            return controls;
        };
        let mut raw = self.raw();
        let air = raw.stick_only && s.seat == Seat::Aircraft;
        if air {
            raw.stick_only = false;
        }
        let mut merged = raw.merge(controls, s.layout.pedals, heading, forward);
        // Only a live touch aim supplies helicopter power. A gamepad aim
        // falling through the dead zone must keep its own pedals.
        if air && let Some(a) = raw.merge(Default::default(), false, 0., 0.).aim {
            merged.throttle = a.mag;
        }
        merged.run |= self.assist;
        merged
    }
    fn pressed(&self, id: u64) -> Option<Action> {
        self.fingers.iter().flatten().find_map(|f| match f.target {
            Target::Button(a) if f.id == id => Some(a),
            _ => None,
        })
    }
    pub(super) fn horn(&self) -> bool {
        self.fingers
            .iter()
            .flatten()
            .any(|f| f.target == Target::Button(Action::Horn))
    }
    pub(super) fn draw(
        &mut self,
        r: &mut sop_render::Renderer,
        surface: Option<Surface>,
        buttons: Buttons,
        cs: bool,
    ) {
        self.sync(surface);
        let Some(s) = surface else { return };
        let [gas, brake, hand] = self.pedals();
        let p = Picture {
            layout: s.layout,
            origin: self.origin,
            push: self.push,
            gas,
            brake,
            hand,
            assist: self.assist,
            aircraft: s.seat == Seat::Aircraft,
            buttons,
            horn: self.horn(),
            cs,
        };
        if r.street_touch(p) {
            self.published = Some(s);
            self.buttons = buttons;
        } else {
            self.cancel();
        }
    }
    pub(super) fn status(&self) -> serde_json::Value {
        let raw = self.raw();
        serde_json::json!({"visible":self.published.is_some(),"contacts":self.fingers.iter().flatten().count(),
            "stick":self.push,"pedal":raw.pedal,"handbrake":raw.brake,
            "horn":self.horn(),"action":self.buttons.action.map(|a|format!("{a:?}")),
            "stick_only":raw.stick_only,"assist":self.assist,
            "scale":self.published.map(|s|s.layout.scale),"hardware_qualified":false})
    }
}
impl App {
    fn touch_camera_frame(&self) -> Option<camera::Frame> {
        if self.pointer_panel() != Panel::None
            || self.game.paused
            || !self.overhead_input_available()
            || self.photo.active()
            || self.navigation_map.active()
            || self.metro_trip.active()
            || self.progress.health.dead()
            || self.recovery.state.frozen > 0.
            || self.police.active()
            || self.exit_after_source.is_some()
        {
            return None;
        }
        let window = self.window.as_ref()?;
        let size = window.inner_size();
        Some(camera::Frame {
            size: [size.width, size.height],
            dpr: window.scale_factor(),
            view: self.game.view,
            epoch: self.scene_epoch,
        })
    }
    fn touch_surface(&self) -> Option<Surface> {
        let frame = self.touch_camera_frame()?;
        let seat = if self.game.driving {
            Seat::Car(self.car_key())
        } else if self.player_air.active() {
            Seat::Aircraft
        } else if self
            .tram_service
            .owner
            .as_ref()
            .is_some_and(|o| o.driving())
        {
            Seat::Tram
        } else if self.surface_ride() && !self.boats.active() {
            return None;
        } else {
            Seat::Street
        };
        let layout = Layout::new(frame.size, frame.dpr, seat != Seat::Street)?;
        let layout = match seat {
            Seat::Car(_) | Seat::Aircraft => layout.vehicle(self.audio_preferences.touch_stick()),
            _ => layout,
        };
        Some(Surface { seat, layout })
    }
    pub(super) fn touch_overlay(&self) -> Option<Surface> {
        if self.street_touch.enabled {
            self.touch_surface()
        } else {
            None
        }
    }
    pub(super) fn merge_street_touch(&mut self) {
        if !self.street_touch.held() && !self.street_touch.assist {
            return;
        }
        self.street_touch.sync(self.touch_surface());
        if self.street_touch.published.is_some() {
            let car = &self.game.car;
            let forward = car.vx * car.h.cos() + car.vy * car.h.sin();
            self.input = self.street_touch.merge(self.input, car.h, forward);
        }
    }
    pub(super) fn sync_touch_horn(&mut self) {
        if !self.street_touch.horn_sent && !self.street_touch.horn() {
            return;
        }
        let down = self.street_touch.horn() && self.street_touch.published == self.touch_surface();
        if self.street_touch.horn_sent != down {
            self.street_touch.horn_sent = down;
            if !self.keyboard_keys.contains(&KeyCode::KeyQ) && !self.pad.key_down(KeyCode::KeyQ) {
                self.horn_input(down);
            }
        }
    }
    fn street_button(&mut self, a: Action) -> anyhow::Result<()> {
        match a {
            Action::Jump => {
                if self.transit_on_foot()
                    && !self.missions.as_ref().is_some_and(|m| m.dialog_active())
                {
                    self.input.jump = true;
                }
            }
            Action::Taxi | Action::CancelTaxi => {
                if self.taxi.busy() == (a == Action::CancelTaxi) {
                    self.taxi_key(KeyCode::KeyT);
                }
            }
            Action::Horn => {}
            Action::Bell => {
                self.tram_driver_key(KeyCode::KeyQ)?;
            }
            _ => {
                self.interact_native()?;
            }
        }
        Ok(())
    }
    pub(super) fn street_touch_event(&mut self, id: u64, phase: Phase, at: Point) -> bool {
        if matches!(phase, Phase::Start) {
            self.settings_panel
                .expose_touch_drive(self.audio_preferences.touch_stick());
        }
        let surface = self.touch_surface();
        let before = self.street_touch.held();
        self.street_touch.sync(surface);
        if matches!(phase, Phase::Start) && surface.is_some() && !self.street_touch.enabled {
            self.street_touch.enabled = true;
            // Publish the actual viewport before assigning any finger to a control.
            self.refresh(0.);
        }
        let fresh = matches!(phase, Phase::Start) && self.street_touch.pressed(id).is_none();
        let mut consumed = self.street_touch.update(id, phase, at);
        if consumed
            && fresh
            && let Some(a) = self.street_touch.pressed(id)
            && let Err(error) = self.street_button(a)
        {
            tracing::warn!(%error,?a,"touch action unavailable");
        }
        self.sync_touch_horn();
        if !consumed {
            self.street_touch.camera.sync(self.touch_camera_frame());
            if (!matches!(phase, Phase::Start) || self.street_touch_background(at))
                && let Some(motion) = self.street_touch.camera.update(id, phase, at)
            {
                match motion {
                    camera::Motion::Look([right, down]) => self.street_look(right, down),
                    camera::Motion::Zoom(factor) => {
                        if let Err(e) = self.overhead_zoom.pad(factor) {
                            tracing::debug!(?e, "touch zoom unavailable");
                        }
                    }
                    camera::Motion::Held => {}
                }
                consumed = true;
            }
        }
        if consumed || before && !self.street_touch.held() {
            self.key_controls();
            if let Some(w) = &self.window {
                w.request_redraw();
            }
        }
        if consumed && matches!(phase, Phase::Start) {
            self.profiler.input("touch");
            self.audio_gesture();
        }
        consumed
    }
    pub(super) fn street_touch_window(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::Touch(t) => {
                let phase = match t.phase {
                    TouchPhase::Started => Phase::Start,
                    TouchPhase::Moved => Phase::Move,
                    TouchPhase::Ended => Phase::End,
                    TouchPhase::Cancelled => Phase::Cancel,
                };
                self.street_touch_event(t.id, phase, [t.location.x, t.location.y])
            }
            WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged { .. }
            | WindowEvent::Focused(false)
            | WindowEvent::Occluded(true) => {
                let held = self.street_touch.held();
                self.street_touch.cancel();
                self.sync_touch_horn();
                if held {
                    self.key_controls();
                }
                false
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::driving::Controls;
    fn ready(seat: Seat, dpr: f64) -> State {
        let layout = Layout::new(
            [(960. * dpr) as u32, (640. * dpr) as u32],
            dpr,
            seat != Seat::Street,
        )
        .unwrap();
        State {
            enabled: true,
            published: Some(Surface { layout, seat }),
            ..Default::default()
        }
    }
    #[test]
    fn one_hand_uses_actual_forward_speed_and_ignores_hidden_pedals() {
        let mut s = ready(Seat::Car(27), 1.);
        let bank = s.published.as_mut().unwrap();
        bank.layout = bank.layout.vehicle(true);
        assert!(!s.update(4, Phase::Start, [910., 517.]));
        assert!(s.update(1, Phase::Start, [96., 496.]));
        let forward = s.merge(Default::default(), 0., 1.);
        assert_eq!(forward.throttle, 1.);
        let backing = s.merge(Default::default(), 0., -0.31);
        assert_eq!(backing.throttle, -1.);
        assert_eq!(
            backing.aim.unwrap().h,
            forward.aim.unwrap().h + std::f64::consts::PI
        );
        s.update(1, Phase::Move, [48., 544.]);
        assert_eq!(s.merge(Default::default(), 0., 2.).throttle, -1.);
        s.update(1, Phase::End, [0.; 2]);
        assert_eq!(s.merge(Default::default(), 0., 2.).throttle, 0.);
        s.published.as_mut().unwrap().seat = Seat::Aircraft;
        assert!(s.update(7, Phase::Start, [48., 544.]));
        assert_eq!(s.merge(Default::default(), 0., -4.).throttle, 1.);
        assert!(s.update(8, Phase::Start, [905., 610.]));
        assert!(s.merge(Default::default(), 0., 0.).handbrake);
    }
    #[test]
    fn assist_is_one_toggle_per_press_and_cannot_follow_a_different_car() {
        let mut s = ready(Seat::Car(55), 1.);
        let bank = s.published.as_mut().unwrap();
        bank.layout = bank.layout.vehicle(false);
        for phase in [Phase::Start, Phase::Move, Phase::End] {
            assert!(s.update(1, phase, [100., 443.]));
            assert!(s.merge(Default::default(), 0., 3.).run);
        }
        assert!(!s.held());
        s.sync(ready(Seat::Car(56), 1.).published);
        assert!(!s.assist);
    }
    #[test]
    fn only_a_boardable_door_replaces_the_actual_foot_action() {
        use crate::native_game_hud::FootPrompt;
        let s = ready(Seat::Street, 1.).published;
        let actions = buttons(
            s,
            Some(FootPrompt::Car),
            false,
            Some("HOLD SPACE TO WAIT FOR A BUS"),
            true,
            Some(false),
        );
        assert_eq!(actions.taxi, Some(Action::Taxi));
        assert!(actions.jump);
        assert_eq!(actions.action, Some(Action::Enter));
        for label in ["E GET ON THE B TO X", "X NASTOUPIT DO LINKY 12 SMĚR E"] {
            let board = buttons(
                s,
                Some(FootPrompt::Car),
                false,
                Some(label),
                true,
                Some(true),
            );
            assert_eq!(board.action, Some(Action::Ride));
            assert_eq!(board.taxi, Some(Action::CancelTaxi));
            assert_eq!(
                buttons(s, None, true, Some(label), true, None).action,
                Some(Action::Deliver)
            );
        }
        assert!(!buttons(s, None, false, None, false, None).jump);
    }
    #[test]
    fn captured_horn_contacts_release_independently_and_cannot_slide_into_exit() {
        let mut s = ready(Seat::Car(15), 1.);
        s.buttons = buttons(s.published, None, false, None, false, None);
        for id in [5, 6] {
            s.update(id, Phase::Start, [780., 460.]);
        }
        assert!(s.horn());
        s.update(5, Phase::Move, [890., 410.]);
        assert_eq!(s.pressed(5), Some(Action::Horn));
        s.update(6, Phase::Cancel, [0.; 2]);
        assert!(s.horn());
        s.update(5, Phase::End, [0.; 2]);
        assert!(!s.horn());
        s.update(7, Phase::Start, [890., 410.]);
        assert_eq!(s.pressed(7), Some(Action::Exit));
        s.cancel();
        assert_eq!(s.pressed(7), None);
    }
    #[test]
    fn floating_origin_source_dead_zone_saturation_and_cancel() {
        let mut s = ready(Seat::Street, 2.);
        assert!(s.update(55, Phase::Start, [600., 800.]));
        assert!(s.update(55, Phase::Move, [600., 789.]));
        let ctl = Controls {
            throttle: -1.,
            ..Default::default()
        };
        assert!(s.raw().merge(ctl, false, 0., 0.).aim.is_none());
        s.update(66, Phase::Start, [88., 900.]);
        s.update(66, Phase::Move, [30., 960.]);
        assert_eq!(s.origin, Some([300., 400.]));
        s.update(55, Phase::Move, [600., 400.]);
        let result = s.raw().merge(ctl, false, 0., 0.);
        assert_eq!(result.throttle, -1.);
        let aim = result.aim.unwrap();
        assert_eq!(aim.mag, 1.);
        assert_eq!(aim.h, std::f64::consts::FRAC_PI_2);
        assert!(s.update(55, Phase::Cancel, [0.; 2]));
        assert!(!s.update(55, Phase::Move, [600., 800.]));
        assert!(!s.held());
        assert!(s.raw().merge(ctl, false, 0., 0.).aim.is_none());
    }
    #[test]
    fn two_pedals_slide_and_handbrake_do_not_steal_the_stick() {
        let mut s = ready(Seat::Car(15), 1.);
        s.update(1, Phase::Start, [144., 544.]);
        s.update(2, Phase::Start, [900., 600.]);
        s.update(3, Phase::Start, [880., 460.]);
        assert_eq!(s.push, [1., 0.]);
        assert_eq!(s.pedals(), [true, false, true]);
        s.update(2, Phase::Move, [842., 600.]);
        assert_eq!(s.raw().pedal, 0.);
        s.update(2, Phase::Move, [800., 600.]);
        assert_eq!(s.raw().pedal, -1.);
        s.update(4, Phase::Start, [900., 600.]);
        let mixed = s.raw().merge(
            Controls {
                throttle: 0.25,
                ..Default::default()
            },
            true,
            0.,
            0.,
        );
        assert_eq!(mixed.throttle, 0.25);
        assert!(mixed.handbrake);
        s.update(2, Phase::End, [0.; 2]);
        s.update(3, Phase::Cancel, [0.; 2]);
        assert_eq!(s.pedals(), [true, false, false]);
        assert_eq!(s.raw().pedal, 1.);
        s.update(4, Phase::Move, [500., 500.]);
        assert_eq!(s.raw().pedal, 0.);
        assert_eq!(s.push, [1., 0.]);
    }
    #[test]
    fn unpublished_or_changed_seat_viewport_and_modal_cannot_replay_held_input() {
        for next in [
            None,
            ready(Seat::Street, 1.).published,
            ready(Seat::Car(4), 1.).published,
            ready(Seat::Car(3), 1.5).published,
            ready(Seat::Tram, 1.).published,
        ] {
            let mut s = ready(Seat::Car(3), 1.);
            s.update(1, Phase::Start, [120., 544.]);
            for id in 2..40 {
                s.update(id, Phase::Start, [900., 600.]);
            }
            assert_eq!(s.fingers.iter().flatten().count(), 16);
            s.sync(next);
            assert!(!s.held());
            assert_eq!(s.push, [0.; 2]);
            assert_eq!(s.raw().pedal, 0.);
            assert!(!s.update(1, Phase::Move, [128., 544.]));
        }
    }
}
