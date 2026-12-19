//! Native Source touch capture. No motion is applied here. The resulting thumb
//! and pedal state is merged with the normal keyboard and gamepad controls.
#[path = "native_touch_camera.rs"]
mod camera;
#[path = "native_road_return.rs"]
mod road;
use crate::native_fares::Seat as Fare;
use crate::native_mission_hud::Handoff;
use crate::{App, native_pointer::Panel};
use sop_app::{mvp::TouchPhase as Phase, touch::Raw};
use sop_render::street_touch::{Action, Buttons, Layout, Picture, Point, Target};
use winit::{event_loop::ActiveEventLoop, keyboard::KeyCode};
/// Source touch.ts samples the primary pointer once before the first press.
/// An attached digitizer alone does not make a laptop a touch-first device.
#[cfg(windows)]
mod primary {
    use windows_sys::Win32::{
        Devices::Display::{AR_LAPTOP, AR_NOSENSOR, AR_NOT_SUPPORTED, GetAutoRotationState},
        System::Power::{
            POWER_PLATFORM_ROLE_V2, PlatformRoleMobile, PlatformRoleSlate,
            PowerDeterminePlatformRoleEx,
        },
        UI::{
            HiDpi::GetSystemMetricsForDpi,
            WindowsAndMessaging::{
                NID_EXTERNAL_TOUCH, NID_INTEGRATED_TOUCH, NID_READY,
                SM_CONVERTIBLESLATEMODE, SM_DIGITIZER, SM_REMOTESESSION,
            },
        },
    };

    fn coarse(flags: u32, mobile: bool, slate: bool, rotation: Option<i32>) -> bool {
        flags & NID_READY != 0
            && flags & (NID_INTEGRATED_TOUCH | NID_EXTERNAL_TOUCH) != 0
            && mobile && slate
            && rotation.is_none_or(|state| state & (AR_LAPTOP | AR_NOSENSOR | AR_NOT_SUPPORTED) == 0)
    }

    pub(super) fn detect() -> bool {
        // SAFETY: these are scalar queries, except for a single writable
        // AR_STATE. The device flags and posture are independent of DPI.
        unsafe {
            let flags = GetSystemMetricsForDpi(SM_DIGITIZER, 96) as u32;
            if flags & NID_READY == 0 || GetSystemMetricsForDpi(SM_REMOTESESSION, 96) != 0 {
                return false;
            }
            let role = PowerDeterminePlatformRoleEx(POWER_PLATFORM_ROLE_V2);
            let mut rotation = 0;
            coarse(
                flags,
                role == PlatformRoleMobile || role == PlatformRoleSlate,
                GetSystemMetricsForDpi(SM_CONVERTIBLESLATEMODE, 96) == 0,
                (GetAutoRotationState(&mut rotation) != 0).then_some(rotation),
            )
        }
    }

    #[test]
    fn only_a_ready_touch_tablet_starts_with_controls() {
        let ready = NID_READY | NID_INTEGRATED_TOUCH;
        assert!(coarse(ready, true, true, Some(0)));
        assert!(coarse(NID_READY | NID_EXTERNAL_TOUCH, true, true, None));
        assert!(!coarse(NID_READY, true, true, None));
        assert!(!coarse(NID_INTEGRATED_TOUCH, true, true, None));
        assert!(!coarse(ready, false, true, Some(0)));
        assert!(!coarse(ready, true, false, Some(0)));
        for state in [AR_LAPTOP, AR_NOSENSOR, AR_NOT_SUPPORTED] {
            assert!(!coarse(ready, true, true, Some(state)));
        }
    }
}

#[cfg(any(target_os="linux",test))]
#[path = "native_touch_linux.rs"]
mod linux;

pub(super) fn primary_touch() -> bool {
    #[cfg(windows)]
    { primary::detect() }
    #[cfg(target_os="linux")]
    { linux::detect() }
    // Elsewhere keep the first real touch as the activation witness.
    #[cfg(not(any(windows,target_os="linux")))]
    { false }
}

pub(super) fn buttons(
    surface: Option<Surface>,
    prompt: Option<crate::native_game_hud::FootPrompt>,
    handoff: Option<Handoff>,
    door: bool,
    foot: bool,
    taxi: Option<bool>,
) -> Buttons {
    use crate::native_game_hud::FootPrompt;
    match surface.map(|s| s.seat) {
        Some(Seat::Street) if foot => {
            let action = if let Some(parcel) = handoff {
                Some(match parcel {
                    Handoff::TakeParcel => Action::TakeParcel,
                    Handoff::HandOverParcel => Action::Deliver,
                })
            } else if door {
                Some(Action::Ride)
            } else {
                match prompt {
                    Some(FootPrompt::Car | FootPrompt::Helicopter) => Some(Action::Enter),
                    Some(FootPrompt::Cycle) => Some(Action::Ride),
                    Some(FootPrompt::TakeBag) => Some(Action::TakeBag),
                    Some(FootPrompt::PutBag) => Some(Action::PutBag),
                    Some(FootPrompt::Train(_)) => Some(Action::Train),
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
                ..Default::default()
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
    Rider(Fare),
    Taxi,
    Boat,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Surface {
    seat: Seat,
    pub(super) layout: Layout,
}
#[derive(Clone, Copy)]
struct Finger {
    // None is the mouse. Every u64 remains available for physical contacts.
    id: Option<u64>,
    target: Target,
    at: Point,
}

// Bind the press to the displayed owner, run and line. A second finger
// or a delayed release after a keyboard advance cannot skip the next line.
fn dialogue_contact<T: PartialEq>(
    held: &mut Option<(u64, T)>,
    id: u64,
    phase: Phase,
    hit: Option<T>,
) -> Option<bool> {
    if let Some((finger, line)) = held {
        if *finger == id {
            let advance = matches!(phase, Phase::End) && hit.as_ref() == Some(line);
            if matches!(phase, Phase::End | Phase::Cancel) {
                *held = None;
            }
            return Some(advance);
        }
        return (matches!(phase, Phase::Start) && hit.is_some()).then_some(false);
    }
    if matches!(phase, Phase::Start) {
        *held = Some((id, hit?));
        return Some(false);
    }
    None
}

#[derive(Default)]
pub(super) struct State {
    enabled: bool,
    dialogue: Option<(u64, crate::native_mission_dialog::PictureKey)>,
    buttons: Buttons,
    horn_sent: bool,
    road: Option<road::Return>,
    road_deferred: bool,
    camera: camera::Gesture,
    assist: Option<Seat>,
    published: Option<Surface>,
    fingers: [Option<Finger>; 16],
    origin: Option<Point>,
    push: Point,
}
impl State {
    pub(super) fn enable(&mut self) {
        self.enabled = true;
    }
    fn mouse_held(&self) -> bool {
        self.fingers.iter().flatten().any(|f| f.id.is_none())
    }
    pub(super) fn enabled(&self) -> bool {
        self.enabled
    }
    fn held(&self) -> bool {
        self.fingers.iter().any(Option::is_some)
    }
    // Source activates at window capture, including the first menu tap.
    // The street still requires a published control surface for hit testing.
    fn activate(&mut self, phase: Phase) -> bool {
        if self.enabled || !matches!(phase, Phase::Start) {
            return false;
        }
        self.enable();
        true
    }
    pub(super) fn reset_vehicle(&mut self) {
        self.assist = None;
        self.cancel();
    }
    pub(super) fn release_frame(&mut self){ self.road_deferred=false; }
    pub(super) fn road_input(&mut self,game:&sop_core::play::Game,body:u64,input:sop_core::driving::Controls,dt:f64)->sop_core::driving::Controls {
        if self.road_deferred {return input;}
        if let Some(road)=&mut self.road {
            if let Some(ctl)=road.step(game,body,input,dt){return ctl;}
            self.road=None;
        }
        input
    }
    pub(super) fn cancel(&mut self) {
        self.road=None;
        self.road_deferred=false;
        self.dialogue = None;
        self.camera.sync(None);
        self.published = None;
        self.buttons = Buttons::default();
        // Lane assist is a vehicle switch in touch.ts, independent of the
        // captured fingers. Never retain a flight descent across interruption.
        if !matches!(self.assist, Some(Seat::Car(_))) {
            self.assist = None;
        }
        self.fingers.fill(None);
        self.origin = None;
        self.push = [0.; 2];
    }
    fn sync(&mut self, next: Option<Surface>) {
        if let Some(surface) = next && self.assist != Some(surface.seat) {
            self.assist = None;
        }
        if self.published != next {
            self.cancel();
        }
    }
    fn update(&mut self, id: impl Into<Option<u64>>, phase: Phase, at: Point) -> bool {
        let id = id.into();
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
                self.assist = (self.assist != Some(surface.seat)).then_some(surface.seat);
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
    #[cfg(test)]
    fn merge(&self,controls:sop_core::driving::Controls,heading:f64,forward:f64)->sop_core::driving::Controls {
        self.merge_view(controls,heading,forward,false)
    }
    fn merge_view(
        &self,
        controls: sop_core::driving::Controls,
        heading: f64,
        forward: f64,
        wheel: bool,
    ) -> sop_core::driving::Controls {
        let Some(s) = self.published else {
            return controls;
        };
        let mut raw = self.raw();
        if s.seat == Seat::Boat {
            // boats.ts consumes signed move/turn, never an absolute aim.
            // Keep each idle axis available to the pad or keyboard.
            let mut merged = controls;
            if let Some(a) = raw.merge(Default::default(), false, 0., 0.).aim {
                let gain = a.mag / raw.x.hypot(raw.y);
                if raw.x != 0. {
                    merged.steer = -raw.x * gain;
                }
                if raw.y != 0. {
                    merged.throttle = raw.y * gain;
                }
            }
            return merged;
        }
        let air = !wheel && raw.stick_only && s.seat == Seat::Aircraft;
        if air {
            raw.stick_only = false;
        }
        let mut merged = raw.merge_vehicle(controls, s.layout.pedals, heading, forward, wheel);
        // Only a live touch aim supplies helicopter power. A gamepad aim
        // falling through the dead zone must keep its own pedals.
        if air && let Some(a) = raw.merge(Default::default(), false, 0., 0.).aim {
            merged.throttle = a.mag;
        }
        merged.run |= self.assist == Some(s.seat) || self.down(Action::Fast);
        merged
    }
    fn pressed(&self, id: impl Into<Option<u64>>) -> Option<Action> {
        let id = id.into();
        self.fingers.iter().flatten().find_map(|f| match f.target {
            Target::Button(a) if f.id == id => Some(a),
            _ => None,
        })
    }
    // The ticket and taxi controls use DOM click. The other street controls
    // use pointerdown, including the bell and the parcel handoff.
    fn click(action:Action)->bool {
        matches!(action,Action::Ticket|Action::Fine|Action::Taxi|Action::CancelTaxi)
    }
    fn contact(&mut self,id:impl Into<Option<u64>>,phase:Phase,at:Point)->(bool,Option<Action>) {
        let id = id.into();
        let captured=self.pressed(id);
        let consumed=self.update(id,phase,at);
        if !consumed {return (false,None);}
        let action=match phase {
            Phase::Start if captured.is_none()=>self.pressed(id).filter(|a|!Self::click(*a)),
            Phase::End=>captured.filter(|a|Self::click(*a) && at.iter().all(|v|v.is_finite())
                && self.published.is_some_and(|s|s.layout.hit(at.map(|v|v/s.layout.scale),self.buttons)
                    ==Some(Target::Button(*a)))),
            _=>None,
        };
        (true,action)
    }
    fn retain_holds(&mut self, buttons: Buttons) {
        for slot in &mut self.fingers {
            if !buttons.shoot && matches!(slot,Some(Finger{target:Target::Button(Action::Shoot),..})){ *slot=None; }
            if let Some(Finger{target:Target::Button(a),..})=slot
                && Self::click(*a) && buttons.taxi!=Some(*a) && !buttons.transport.contains(&Some(*a)) {
                *slot=None;
            }
            if let Some(Finger {
                target: Target::Button(a @ (Action::Fast | Action::HoldWait | Action::Water)),
                ..
            }) = slot
                && !buttons.transport.contains(&Some(*a))
            {
                *slot = None;
            }
        }
    }
    pub(super) fn shoot(&self) -> bool {
        self.down(Action::Shoot)
    }
    pub(super) fn water(&self) -> bool {
        self.down(Action::Water)
    }
    pub(super) fn waiting(&self) -> bool {
        self.down(Action::HoldWait)
    }
    pub(super) fn horn(&self) -> bool {
        self.down(Action::Horn) || self.down(Action::Bell)
    }
    fn down(&self, a: Action) -> bool {
        self.fingers
            .iter()
            .flatten()
            .any(|f| f.target == Target::Button(a))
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
        let buttons=Buttons{returning:self.road.is_some(),..buttons};
        self.retain_holds(buttons);
        let [gas, brake, hand] = self.pedals();
        let p = Picture {
            layout: s.layout,
            origin: self.origin,
            push: self.push,
            gas,
            brake,
            hand,
            assist: self.assist == Some(s.seat),
            aircraft: s.seat == Seat::Aircraft,
            buttons,
            horn: self.horn(),
            fast: self.down(Action::Fast) || self.waiting(),
            water: self.water() || self.shoot(),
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
            "horn":self.horn(),"fast":self.down(Action::Fast),"wait":self.waiting(),"transport":self.buttons.transport.map(|a|a.map(|b|format!("{b:?}"))),"action":self.buttons.action.map(|a|format!("{a:?}")),
            "stick_only":raw.stick_only,"assist":self.published.is_some_and(|s| self.assist == Some(s.seat)),
            "scale":self.published.map(|s|s.layout.scale),"hardware_qualified":false})
    }
}
#[derive(Default)]
pub(super) struct Transport {
    primary: Option<Action>,
    limit_kmh: Option<f64>,
    fare: Option<Action>,
    takeover: Option<Action>,
    doors: bool,
    beacon: bool,
    shoot: bool,
    water: bool,
    fast: bool,
    coming: bool,
    hide_taxi_cancel: bool,
}
impl Transport {
    // At this point only the taxi can supply Enter on the street. Apply
    // this before foot_action and attach merge other owners' identical keys.
    fn taxi_pending(mut self, seat: Seat, pending: bool) -> Self {
        if pending {
            match seat {
                Seat::Street => {
                    self.hide_taxi_cancel = true;
                    self.coming = false;
                    if self.primary == Some(Action::Enter) { self.primary = None; }
                }
                Seat::Taxi => {
                    self.primary = None;
                    self.fast = false;
                }
                _ => {}
            }
        }
        self
    }

    // Resolve competing offers in enterOrExit order. A waiting taxi already
    // owns Enter, while an open ferry or cabin supplied Ride. Only a street
    // surface can have a boardable bus, aircraft or boat here.
    pub(super) fn foot_action(mut self, boarding: bool, bus: bool,
        prompt: Option<crate::native_game_hud::FootPrompt>, boat: bool) -> Self {
        if boarding {
            if bus {
                self.primary = Some(Action::Ride);
            } else if boat || matches!(prompt, Some(crate::native_game_hud::FootPrompt::Helicopter)) {
                self.primary = Some(Action::Enter);
            }
        }
        self
    }
    pub(super) fn attach(self, b: &mut Buttons, board: bool, foot: bool) {
        if self.hide_taxi_cancel && b.taxi == Some(Action::CancelTaxi) {
            b.taxi = None;
        }
        b.shoot = self.shoot && foot;
        b.limit_kmh = self.limit_kmh;
        if !matches!(b.action, Some(Action::TakeParcel | Action::Deliver)) {
            b.action = self.primary.or(b.action);
        }
        if self.beacon {
            b.transport = [
                Some(Action::Beacon),
                self.water.then_some(Action::Water),
                None,
            ];
            return;
        }
        b.transport = [
            if self.fast {
                Some(Action::Fast)
            } else if foot && (board || self.coming) {
                Some(Action::HoldWait)
            } else {
                None
            },
            self.takeover.or(self.doors.then_some(Action::Doors)),
            self.fare,
        ];
    }
}
impl Seat {
    fn fare(self) -> Option<Fare> {
        match self {
            Self::Street => Some(Fare::Street),
            Self::Rider(s) => Some(s),
            _ => None,
        }
    }
}
impl App {
    fn fare_button(&self, seat: Seat) -> Option<Action> {
        let s = seat.fare()?;
        if self.fare_visible(s, true) {
            Some(Action::Fine)
        } else if self.fare_visible(s, false) {
            Some(Action::Ticket)
        } else {
            None
        }
    }
    pub(super) fn touch_transport(&self, s: Option<Surface>) -> Transport {
        let Some(s) = s else {
            return Transport::default();
        };
        let mut t = Transport {
            shoot:self.pistol.armed,
            fare: self.fare_button(s.seat),
            fast: s.layout.passenger,
            limit_kmh: match s.seat {
                Seat::Car(_) if self.street_touch.assist == Some(s.seat) => {
                    self.lane_assist.hint().map(|(limit, _)| limit)
                }
                _ => None,
            },
            ..Default::default()
        };
        match s.seat {
            Seat::Street => {
                t.coming = self.taxi.coming();
                if self.platform_eligible()
                    && self
                        .city_traffic
                        .as_ref()
                        .is_some_and(|a| self.taxi.near(a, &self.game))
                {
                    t.primary = Some(Action::Enter);
                } else if self.platform_eligible() {
                    let p = [self.game.walker.x, self.game.walker.y];
                    if self.funicular.boardable(p, false).is_some()
                        || self.ferries.near(p, false).is_some()
                    {
                        t.primary = Some(Action::Ride);
                    }
                }
            }
            Seat::Boat | Seat::Taxi => t.primary = Some(Action::Exit),
            Seat::Rider(Fare::Bus) => {
                t.takeover = Some(Action::TakeBus);
                t.primary = Some(Action::GetOff);
            }
            Seat::Rider(Fare::Tram) => {
                if self.tram_service.takeover.is_none()
                    && self.tram_service.takeover_requested.is_none()
                {
                    t.takeover = Some(Action::TakeTram);
                }
                if let Some(o) = self.tram_service.owner.as_ref() {
                    t.primary = if o.can_leave().unwrap_or(false) {
                        Some(if o.ride.actual(&o.service).is_ok_and(|v| v.dwell > 0.) {
                            Action::GetOff
                        } else {
                            Action::GetOffHere
                        })
                    } else if let Ok((next, n)) = o.ride.upcoming(&o.service) {
                        Some(if n > 0 && o.ride.destination == Some(next[0]) {
                            Action::Requested
                        } else {
                            Action::Request
                        })
                    } else {
                        None
                    };
                }
            }
            Seat::Rider(Fare::Ferry) => {
                t.primary = self
                    .ferries
                    .owner
                    .as_ref()
                    .and_then(|o| o.me.and_then(|id| o.pose(id)))
                    .is_some_and(|p| p.stop.is_some())
                    .then_some(Action::GetOff)
            }
            Seat::Rider(Fare::Funicular) => {
                t.primary = self
                    .funicular
                    .owner
                    .rider
                    .is_some_and(|id| self.funicular.owner.poses[id].stop.is_some())
                    .then_some(Action::GetOff)
            }
            Seat::Tram => {
                // main.ts falls back to the driver's ordinary Exit label
                // until ride.canLeave permits getting off.
                if self.tram_service.owner.as_ref().is_some_and(|o|o.can_leave().unwrap_or(false)) {
                    t.primary = Some(Action::GetOff);
                }
                t.doors = true;
            }
            Seat::Car(_) if self.game.car.two_wheel().is_some() => t.primary = Some(Action::GetOff),
            Seat::Car(_) if self.player_vehicle.city_id().is_some() => {
                use sop_core::traffic::CityVehicle as City;
                let c = &self.game.car;
                t.doors = self.options.stop_waiting
                    && City::supported_bus_body(c)
                    && self.stop_waiting.driven_stop(c).is_some();
                t.water = City::supported_fire_body(c);
                t.beacon = c.burnt != Some(true)
                    && (t.water
                        || City::supported_ambulance_body(c)
                        || City::supported_police_body(c));
            }
            _ => {}
        }
        t.taxi_pending(s.seat, self.taxi.touch_pending())
    }
    fn touch_camera_frame(&self) -> Option<camera::Frame> {
        let panel = self.pointer_panel();
        if !(panel == Panel::None || panel == Panel::Taxi && self.taxi.riding())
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
        } else if self.boats.active() {
            Seat::Boat
        } else if self.taxi.riding() {
            Seat::Taxi
        } else if self.tram_service.active() {
            Seat::Rider(Fare::Tram)
        } else if self.bus_service.active() {
            Seat::Rider(Fare::Bus)
        } else if self.funicular.active() {
            Seat::Rider(Fare::Funicular)
        } else if self.ferries.active() {
            Seat::Rider(Fare::Ferry)
        } else if self.surface_ride() && !self.boats.active() {
            return None;
        } else {
            Seat::Street
        };
        let mut layout = Layout::new(
            frame.size,
            frame.dpr,
            matches!(seat, Seat::Car(_) | Seat::Aircraft | Seat::Tram),
        )?;
        layout.passenger = matches!(seat, Seat::Rider(_) | Seat::Taxi);
        let layout = match seat {
            Seat::Car(_) | Seat::Aircraft => layout.vehicle(self.audio_preferences.touch_stick()),
            _ => layout,
        };
        Some(Surface { seat, layout })
    }
    pub(super) fn touch_overlay(&self) -> Option<Surface> {
        if self.street_touch.enabled() {
            self.touch_surface()
        } else {
            None
        }
    }
    pub(super) fn merge_street_touch(&mut self,wheel:bool) {
        if !self.street_touch.held() && self.street_touch.assist.is_none() {
            return;
        }
        self.street_touch.sync(self.touch_surface());
        if self.street_touch.published.is_some() {
            let car = &self.game.car;
            let forward = car.vx * car.h.cos() + car.vy * car.h.sin();
            self.input = self.street_touch.merge_view(self.input, car.h, forward,wheel);
        }
    }
    pub(super) fn sync_touch_horn(&mut self) {
        if !self.street_touch.horn_sent && !self.street_touch.horn() {
            return;
        }
        let down = self.street_touch.horn() && self.street_touch.published == self.touch_surface();
        if self.street_touch.horn_sent != down {
            self.street_touch.horn_sent = down;
            // Bell presses already incremented the actual tram ring in
            // street_button. An ordinary car press here would clear its
            // crowd pulse. Both controls release on the last captured up.
            if down && self.street_touch.down(Action::Bell) {
                return;
            }
            if !self.keyboard_keys.contains(&KeyCode::KeyQ) && !self.pad.key_down(KeyCode::KeyQ) {
                self.horn_input(down);
            }
        }
    }
    fn street_button(&mut self, a: Action) -> anyhow::Result<()> {
        match a {
            Action::TakeParcel | Action::Deliver => {
                self.parcel_button(if a == Action::TakeParcel {
                    Handoff::TakeParcel
                } else {
                    Handoff::HandOverParcel
                })?;
            }
            Action::GetOff | Action::GetOffHere | Action::Request | Action::Requested => {
                if self.touch_transport(self.touch_surface()).primary == Some(a) {
                    self.interact_native()?;
                }
            }
            Action::Jump => {
                if self.transit_on_foot()
                    && !self.missions.as_ref().is_some_and(|m| m.dialog_active())
                {
                    self.input.jump = true;
                    self.statistics.did(crate::native_statistics::Event::Jump);
                }
            }
            Action::Taxi | Action::CancelTaxi => {
                if self.taxi.busy() == (a == Action::CancelTaxi) {
                    self.taxi_key(KeyCode::KeyT);
                }
            }
            Action::CancelRoad => self.street_touch.road=None,
            Action::Road => {
                if self.touch_surface().is_some_and(|s|s.seat==Seat::Car(self.car_key())) {
                    self.street_touch.road_deferred=self.retained_r2_frame();
                    self.street_touch.road=self.streaming.as_ref().and_then(|stream|
                        road::Return::pick(&stream.navigation,&stream.coverage,&self.game,self.car_key()));
                    if self.street_touch.road.is_some(){
                        self.street_touch.assist=None;
                    }else{
                        let cs=self.pause_menu.status().language==sop_app::persistence::preferences::Lang::Cs;
                        self.ticket_notice.show(if cs {"Návrat na silnici není možný"}else{"Cannot return to the road here"});
                    }
                }
            }
            Action::Beacon => {
                if self.touch_transport(self.touch_surface()).beacon {
                    let key = KeyCode::KeyX;
                    let _ = self.police_key(key) || self.medical_key(key) || self.fire_key(key);
                }
            }
            Action::Shoot => {self.pistol.pulled=true;}
            Action::Water | Action::Horn | Action::Fast | Action::HoldWait => {}
            Action::Fine | Action::Ticket => {
                if let Some(s) = self.touch_surface()
                    && self.fare_button(s.seat) == Some(a)
                    && let Some(fare) = s.seat.fare()
                {
                    self.seat_fare(fare, KeyCode::KeyB)?;
                }
            }
            Action::TakeTram | Action::TakeBus | Action::Doors => {
                if let Some(s) = self.touch_surface()
                    && self.city_continuation.is_none()
                {
                    let t = self.touch_transport(Some(s));
                    if a == Action::Doors && t.doors {
                        if s.seat == Seat::Tram {
                            self.tram_key(KeyCode::KeyX)?;
                        } else {
                            self.bus_key(KeyCode::KeyX)?;
                        }
                    } else if t.takeover == Some(a) {
                        if a == Action::TakeTram {
                            self.tram_key(KeyCode::KeyF)?;
                        } else {
                            self.bus_key(KeyCode::KeyF)?;
                        }
                    }
                }
            }
            Action::Bell => {
                self.tram_driver_key(KeyCode::KeyQ)?;
            }
            _ => {
                self.interact_native()?;
            }
        }
        Ok(())
    }
    pub(super) fn dialogue_hit(
        &self,
        [x, y]: Point,
    ) -> Option<crate::native_mission_dialog::PictureKey> {
        let line = self.mission_portraits.dialogue.as_ref()?;
        let gpu = self.gpu.as_ref()?;
        let size = self.window.as_ref()?.inner_size();
        if (size.width, size.height) != (gpu.config.width, gpu.config.height)
            || !self.missions.as_ref()?.picture_matches(line)
        {
            return None;
        }
        (self.mission_portraits.hit(x, y)
            || gpu
                .renderer
                .hud_status()
                .is_some_and(|hud| hud.contains_pixel(x, y)))
        .then(|| line.clone())
    }
    pub(super) fn street_touch_event(
        &mut self,
        id: u64,
        phase: Phase,
        at: Point,
        event_loop: &ActiveEventLoop,
    ) -> bool {
        let activated = self.street_touch.activate(phase);
        if matches!(phase, Phase::Start) {
            self.settings_panel
                .expose_touch_drive(self.audio_preferences.touch_stick());
        }
        if self.photo.active() && self.pointer_panel()==Panel::None && !self.navigation_map.active() {
            self.photo_contact(crate::native_photo_pointer::Owner::Finger(id),phase,at);
            return true;
        }
        let surface = self.touch_surface();
        let before = self.street_touch.held();
        self.street_touch.sync(surface);
        if activated && surface.is_some() {
            // Publish the actual viewport before assigning any finger to a control.
            self.refresh(0.);
        }
        if surface.is_some() && self.pointer_panel() == Panel::None {
            let hit = self.dialogue_hit(at);
            if let Some(advance) = dialogue_contact(&mut self.street_touch.dialogue, id, phase, hit)
            {
                if matches!(phase, Phase::Start) {
                    self.pad.keyboard_used();
                    self.profiler.input("touch");
                    self.audio_gesture();
                }
                if advance
                    && let Err(error) =
                        self.mission_dialog_key(crate::native_mission_dialog::Key::Pointer)
                {
                    tracing::warn!(%error,"phone touch input unavailable");
                }
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
                return true;
            }
        }
        let mut consumed = self.control_contact(Some(id), phase, at);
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
            || self
                .hud_touch(id, phase, at, event_loop)
                .unwrap_or_else(|error| {
                    tracing::warn!(%error,"HUD touch action unavailable");
                    true
                })
    }
    fn control_contact(&mut self, id: Option<u64>, phase: Phase, at: Point) -> bool {
        let (consumed,action) = self.street_touch.contact(id,phase,at);
        if let Some(a) = action
            && let Err(error) = self.street_button(a)
        {
            tracing::warn!(%error,?a,"touch action unavailable");
        }
        self.sync_touch_horn();
        consumed
    }
    // touch.ts captures pointer controls, but only real touches can own
    // the background camera. Leave HUD, menus and ordinary mouse look alone.
    fn control_mouse(&mut self, event: &WindowEvent) -> bool {
        use winit::event::{ElementState, MouseButton};
        let held = self.street_touch.mouse_held();
        let (phase, at) = match event {
            WindowEvent::MouseInput { button: MouseButton::Left, state: ElementState::Pressed, .. }
                if !held && !self.desktop.grabbed && self.desktop.drag.is_none() => {
                    let Some(at) = self.pointer.map_position() else { return false };
                    if self.dialogue_hit(at).is_some() { return false; }
                    (Phase::Start, at)
                }
            WindowEvent::CursorMoved { position, .. } if held => (Phase::Move, [position.x, position.y]),
            WindowEvent::MouseInput { button: MouseButton::Left, state: ElementState::Released, .. }
                if held => (Phase::End, self.pointer.map_position().unwrap_or([f64::NAN; 2])),
            WindowEvent::CursorLeft { .. } if held => (Phase::Cancel, [0.; 2]),
            _ => return false,
        };
        let surface = self.touch_surface();
        if self.street_touch.published != surface && !held { return false; }
        self.street_touch.sync(surface);
        let consumed = self.control_contact(None, phase, at);
        if consumed || held {
            if matches!(phase, Phase::Start) {
                self.pad.keyboard_used();
                self.profiler.input("mouse");
                self.audio_gesture();
            }
            self.key_controls();
            if let Some(w) = &self.window { w.request_redraw(); }
        }
        // Leaving the window cancels only this control. A physical finger
        // can still be steering. Focus loss separately cancels every input.
        if held && matches!(phase, Phase::Cancel) {
            self.pointer.cancel();
            return true;
        }
        // Keep the ordinary cursor position current for release and hover.
        (consumed || held) && matches!(phase, Phase::Start | Phase::End)
    }
    pub(super) fn street_touch_window(
        &mut self,
        event: &WindowEvent,
        event_loop: &ActiveEventLoop,
    ) -> bool {
        if self.options.touch && self.control_mouse(event) { return true; }
        match event {
            WindowEvent::Touch(t) => {
                let phase = match t.phase {
                    TouchPhase::Started => Phase::Start,
                    TouchPhase::Moved => Phase::Move,
                    TouchPhase::Ended => Phase::End,
                    TouchPhase::Cancelled => Phase::Cancel,
                };
                self.street_touch_event(t.id, phase, [t.location.x, t.location.y], event_loop)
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
    #[test]
    fn phone_tap_requires_same_finger_owner_and_published_line() {
        let mut held = None;
        let line = Some((5, 1));
        for (phase, release, expected) in [
            (Phase::Cancel, line, false),
            (Phase::End, None, false),
            (Phase::End, Some((5, 2)), false),
            (Phase::End, Some((6, 1)), false),
            (Phase::End, line, true),
        ] {
            assert_eq!(dialogue_contact(&mut held, 7, Phase::Start, None), None);
            assert_eq!(
                dialogue_contact(&mut held, 7, Phase::Start, line),
                Some(false)
            );
            assert_eq!(
                dialogue_contact(&mut held, 8, Phase::Start, line),
                Some(false)
            );
            assert_eq!(dialogue_contact(&mut held, 8, Phase::End, line), None);
            assert_eq!(
                dialogue_contact(&mut held, 7, Phase::Move, None),
                Some(false)
            );
            assert_eq!(
                dialogue_contact(&mut held, 7, phase, release),
                Some(expected)
            );
            assert_eq!(dialogue_contact(&mut held, 7, Phase::End, line), None);
        }
    }
    fn ready(seat: Seat, dpr: f64) -> State {
        let layout = Layout::new(
            [(960. * dpr) as u32, (640. * dpr) as u32],
            dpr,
            matches!(seat, Seat::Car(_) | Seat::Tram | Seat::Aircraft),
        )
        .unwrap();
        State {
            enabled: true,
            published: Some(Surface { layout, seat }),
            ..Default::default()
        }
    }
    #[test]
    fn mouse_does_not_alias_any_touch_or_release_its_stick() {
        let mut s = ready(Seat::Street, 1.);
        s.buttons.taxi = Some(Action::Taxi);
        assert!(s.update(u64::MAX, Phase::Start, [100., 443.]));
        let at = [865., 538.];
        assert_eq!(s.contact(None, Phase::Start, at), (true, None));
        assert!(s.mouse_held());
        assert_eq!(s.contact(None, Phase::End, at), (true, Some(Action::Taxi)));
        assert!(!s.mouse_held());
        assert!(s.held());
        assert!(s.update(u64::MAX, Phase::End, [100., 443.]));
        assert!(!s.held());
    }
    #[test]
    fn fare_and_taxi_clicks_require_the_same_live_control_on_release() {
        for a in [Action::Ticket,Action::Fine,Action::Taxi,Action::CancelTaxi] {
            let mut s=ready(Seat::Street,2.);
            if matches!(a,Action::Ticket|Action::Fine) {
                s.buttons.transport[2]=Some(a);
            } else {
                s.buttons.taxi=Some(a);
            }
            let at=[1730.,1076.];
            assert_eq!(s.contact(1,Phase::Start,at),(true,None));
            assert_eq!(s.contact(2,Phase::End,at),(false,None));
            assert_eq!(s.contact(1,Phase::Cancel,at),(true,None));
            assert_eq!(s.contact(1,Phase::Start,at),(true,None));
            assert_eq!(s.contact(1,Phase::End,[12.,12.]),(true,None));
            assert_eq!(s.contact(1,Phase::Start,at),(true,None));
            s.retain_holds(Buttons::default());
            assert_eq!(s.contact(1,Phase::End,at),(false,None));
            assert_eq!(s.contact(1,Phase::Start,at),(true,None));
            assert_eq!(s.contact(1,Phase::End,at),(true,Some(a)));
            assert_eq!(s.contact(1,Phase::End,at),(false,None));
        }
    }
    #[test]
    fn rider_speed_and_wait_are_distinct_holds_and_release_when_the_offer_goes_away() {
        let mut s = ready(Seat::Street, 1.);
        let mut b = Buttons::default();
        Transport::default().attach(&mut b, true, true);
        s.buttons = b;
        assert!(s.update(10, Phase::Start, [880., 530.]));
        assert!(s.waiting());
        assert!(!s.merge(Default::default(), 0., 0.).run);
        s.retain_holds(Buttons::default());
        assert!(!s.waiting() && !s.held());
        let p = s.published.as_mut().unwrap();
        p.seat = Seat::Rider(Fare::Bus);
        p.layout.passenger = true;
        let offer = Transport {
            primary: Some(Action::Exit),
            takeover: Some(Action::TakeBus),
            fast: true,
            fare: Some(Action::Ticket),
            ..Default::default()
        };
        offer.attach(&mut s.buttons, false, false);
        assert!(!s.update(20, Phase::Start, [96., 544.]));
        for (i, a) in [Action::Exit, Action::Ticket, Action::Fast, Action::TakeBus]
            .into_iter()
            .enumerate()
        {
            let id = 21 + i as u64;
            assert!(s.update(id, Phase::Start, [865., 600. - 62. * i as f64]));
            assert_eq!(s.pressed(id), Some(a));
        }
        assert!(!s.waiting());
        assert!(s.merge(Default::default(), 0., 0.).run);
        s.buttons.transport[2] = Some(Action::Fine);
        assert_eq!(s.pressed(22), Some(Action::Ticket));
        s.update(23, Phase::End, [0.; 2]);
        assert!(!s.merge(Default::default(), 0., 0.).run);
        s.sync(None);
        assert!(!s.held());
    }
    #[test]
    fn fire_service_buttons_are_independent_of_horn_and_pedals() {
        let mut s = ready(Seat::Car(27), 1.);
        let mut b = buttons(s.published, None, None, false, false, None);
        Transport {
            beacon: true,
            water: true,
            ..Default::default()
        }
        .attach(&mut b, false, false);
        s.buttons = b;
        for (id, x, y) in [
            (1, 880., 410.),
            (2, 880., 344.),
            (3, 780., 460.),
            (4, 900., 610.),
        ] {
            assert!(s.update(id, Phase::Start, [x, y]));
        }
        assert_eq!(s.pressed(1), Some(Action::Beacon));
        assert!(s.water() && s.horn() && s.raw().pedal == 1.);
        s.retain_holds(Buttons::default());
        assert!(!s.water() && s.horn() && s.raw().pedal == 1.);
        s.cancel();
        assert!(!s.water() && !s.horn() && s.raw().pedal == 0.);
    }
    #[test]
    fn pedal_boat_thumb_drives_both_axes_and_releases_to_the_other_device() {
        let mut s = ready(Seat::Boat, 1.);
        let other = Controls {
            steer: 0.25,
            throttle: -0.4,
            ..Default::default()
        };
        assert!(s.update(41, Phase::Start, [96., 544.]));
        for (x, y, turn, pedal) in [
            (0., 0., 0.25, -0.4),
            (4., 0., 0.25, -0.4),
            (48., 0., -1., -0.4),
            (0., 48., 0.25, 1.),
            (0., -48., 0.25, -1.),
            (-28.8, 38.4, 0.6, 0.8),
        ] {
            s.update(41, Phase::Move, [96. + x, 544. - y]);
            let ctl = s.merge(other, 1.3, -1.);
            assert!(
                (ctl.steer - turn).abs() < 1e-10
                    && (ctl.throttle - pedal).abs() < 1e-10
                    && ctl.aim.is_none()
            );
        }
        s.update(41, Phase::Cancel, [0.; 2]);
        let ctl = s.merge(other, 1.3, -1.);
        assert_eq!([ctl.throttle, ctl.steer], [-0.4, 0.25]);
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
        assert!(s.assist.is_none());
    }
    #[test]
    fn menu_touch_enables_the_next_street_without_stealing_the_tap() {
        let mut s = State::default();
        assert!(!s.activate(Phase::Move));
        assert!(s.activate(Phase::Start));
        assert!(s.enabled());
        assert!(!s.update(8, Phase::Start, [100., 443.]));
        assert!(!s.activate(Phase::Start));
        assert!(!s.held());
    }
    #[test]
    fn same_car_keeps_the_switch_but_no_finger_across_interruption() {
        let mut s = ready(Seat::Car(55), 1.);
        let bank = s.published.as_mut().unwrap();
        bank.layout = bank.layout.vehicle(false);
        let same = *bank;
        assert!(s.update(1, Phase::Start, [100., 443.]));
        assert!(s.update(2, Phase::Start, [900., 590.]));
        s.cancel();
        assert!(!s.held());
        assert!(!s.merge(Default::default(), 0., 0.).run);
        s.sync(Some(same));
        s.published = Some(same);
        let resumed = s.merge(Default::default(), 0., 0.);
        assert!(resumed.run);
        assert_eq!(resumed.throttle, 0.);
        assert!(!resumed.handbrake);
        assert!(!s.update(2, Phase::Move, [900., 590.]));
        s.reset_vehicle();
        s.published = Some(same);
        assert!(!s.merge(Default::default(), 0., 0.).run);
    }
    #[test]
    fn competing_street_offers_match_the_single_interact_action() {
        use crate::native_game_hud::FootPrompt::{Helicopter, Cycle};
        let street = ready(Seat::Street, 1.).published;
        for (primary,bus,prompt,boat,expected) in [
            (Action::Ride,false,Helicopter,false,Action::Enter),
            (Action::Enter,true,Helicopter,false,Action::Ride),
            (Action::Ride,false,Cycle,true,Action::Enter),
            (Action::Ride,false,Cycle,false,Action::Ride),
            (Action::Enter,false,Cycle,false,Action::Enter),
        ] {
            for parcel in [None,Some(Handoff::TakeParcel)] {
                let mut b=buttons(street,Some(prompt),parcel,bus,true,None);
                Transport{primary:Some(primary),..Default::default()}
                    .foot_action(true,bus,Some(prompt),boat).attach(&mut b,false,true);
                assert_eq!(b.action,Some(if parcel.is_some(){Action::TakeParcel}else{expected}));
            }
        }
        let rider=Transport{primary:Some(Action::GetOff),..Default::default()};
        assert_eq!(rider.foot_action(false,true,Some(Helicopter),true).primary,Some(Action::GetOff));
    }
    #[test]
    fn pending_taxi_filters_before_other_owners_supply_the_same_button() {
        use crate::native_game_hud::FootPrompt::{Car, Helicopter};
        let street = ready(Seat::Street, 1.).published;
        for (prompt, boat, bus, expected) in [
            (None, false, false, None),
            (Some(Car), false, false, Some(Action::Enter)),
            (Some(Helicopter), false, false, Some(Action::Enter)),
            (None, true, false, Some(Action::Enter)),
            (None, false, true, Some(Action::Ride)),
        ] {
            let mut b = buttons(street, prompt, None, bus, true, Some(true));
            Transport { primary: Some(Action::Enter), fare: Some(Action::Ticket), ..Default::default() }
                .taxi_pending(Seat::Street, true)
                .foot_action(true, bus, prompt, boat).attach(&mut b, false, true);
            assert_eq!(b.action, expected);
            assert_eq!(b.taxi, None);
            assert_eq!(b.transport[2], Some(Action::Ticket));
        }
        // Withdrawal must retire a captured CancelTaxi, even if a timetable
        // still supplies a wait button in the same picture.
        let mut held = ready(Seat::Street, 2.);
        held.buttons.taxi = Some(Action::CancelTaxi);
        let at = [1730., 1076.];
        assert_eq!(held.contact(1, Phase::Start, at), (true, None));
        let mut next = held.buttons;
        Transport { coming: true, ..Default::default() }
            .taxi_pending(Seat::Street, true).attach(&mut next, true, true);
        held.retain_holds(next);
        held.buttons = next;
        assert_eq!(held.contact(1, Phase::End, at), (false, None));
        for board in [false, true] {
            let mut b = Buttons::default();
            Transport { coming: true, ..Default::default() }
                .taxi_pending(Seat::Street, true).attach(&mut b, board, true);
            assert_eq!(b.transport[0], board.then_some(Action::HoldWait));
        }
        for (seat, pending, exit) in [
            (Seat::Taxi, true, None),
            (Seat::Taxi, false, Some(Action::Exit)),
            (Seat::Boat, true, Some(Action::Exit)),
            (Seat::Car(27), true, Some(Action::Exit)),
        ] {
            let mut b = buttons(ready(seat, 1.).published, None, None, false, false, None);
            let taxi = seat == Seat::Taxi;
            Transport {
                primary: matches!(seat, Seat::Taxi | Seat::Boat).then_some(Action::Exit),
                fast: taxi, ..Default::default()
            }.taxi_pending(seat, pending).attach(&mut b, false, false);
            assert_eq!(b.action, exit);
            assert_eq!(b.transport[0], (taxi && !pending).then_some(Action::Fast));
        }
    }

    #[test]
    fn only_a_boardable_door_replaces_the_actual_foot_action() {
        use crate::native_game_hud::FootPrompt;
        let s = ready(Seat::Street, 1.).published;
        let actions = buttons(s, Some(FootPrompt::Car), None, false, true, Some(false));
        assert_eq!(actions.taxi, Some(Action::Taxi));
        assert!(actions.jump);
        assert_eq!(actions.action, Some(Action::Enter));
        {
            let board = buttons(s, Some(FootPrompt::Car), None, true, true, Some(true));
            assert_eq!(board.action, Some(Action::Ride));
            assert_eq!(board.taxi, Some(Action::CancelTaxi));
            for (step, action) in [
                (Handoff::TakeParcel, Action::TakeParcel),
                (Handoff::HandOverParcel, Action::Deliver),
            ] {
                let mut b = buttons(s, None, Some(step), true, true, Some(false));
                Transport { primary: Some(Action::Ride), ..Default::default() }.attach(&mut b, true, true);
                assert_eq!(b.action, Some(action));
                assert_eq!(b.taxi, Some(Action::Taxi));
            }
        }
        assert!(!buttons(s, None, None, false, false, None).jump);
    }
    #[test]
    fn bell_holds_the_shared_horn_until_release_or_surface_loss() {
        let mut s = ready(Seat::Tram, 1.);
        for end in [Phase::End, Phase::Cancel] {
            s.buttons = buttons(s.published, None, None, false, false, None);
            assert!(s.update(5, Phase::Start, [780., 460.]));
            assert_eq!(s.pressed(5), Some(Action::Bell));
            assert!(s.horn());
            s.update(5, Phase::Move, [890., 410.]);
            assert!(s.horn());
            s.update(5, end, [0.; 2]);
            assert!(!s.horn());
        }
        s.update(5, Phase::Start, [780., 460.]);
        assert!(s.horn());
        s.sync(None);
        assert!(!s.horn());
    }
    #[test]
    fn captured_horn_contacts_release_independently_and_cannot_slide_into_exit() {
        let mut s = ready(Seat::Car(15), 1.);
        s.buttons = buttons(s.published, None, None, false, false, None);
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
