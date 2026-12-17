//! Source #t-steer and #t-right. Both hit tests and the retained HUD use
//! logical pixels. Convert to physical coordinates only at publication.
use super::{MAX_VERTICES, State, Vertex, glyph};
#[path="hud_corners.rs"]
pub mod corners;
pub type Point = [f64; 2];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub size: [u32; 2],
    pub scale: f64,
    pub centre: Point,
    pub radius: f64,
    pub pedals: bool,
    pub passenger: bool,
    pub stick_only: bool,
    toggle: Option<Rect>,
    gas: Rect,
    brake: Rect,
    hand: Rect,
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rect(f64, f64, f64, f64);
impl Rect {
    fn contains(self, [x, y]: Point) -> bool {
        x >= self.0 && y >= self.1 && x <= self.2 && y <= self.3
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Stick,
    Pedals,
    Hand,
    Toggle,
    Button(Action),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Enter,
    Exit,
    GetOff,
    GetOffHere,
    TakeParcel,
    Ride,
    Metro,
    TakeBag,
    PutBag,
    Deliver,
    Jump,
    Taxi,
    CancelTaxi,
    Horn,
    Road,
    CancelRoad,
    Bell,
    HoldWait,
    Fast,
    TakeTram,
    TakeBus,
    Ticket,
    Fine,
    Doors,
    Request,
    Requested,
    Beacon,
    Water,
    Shoot,
    BailOut,
    Train,
}
impl Action {
    fn text(self, cs: bool) -> &'static str {
        let (en, cz) = match self {
            Self::Enter => ("GET IN", "NASTOUPIT"),
            Self::Exit => ("GET OUT", "VYSTOUPIT"),
            Self::Ride => ("GET ON", "NASEDNOUT"),
            Self::Metro => ("METRO", "METRO"),
            Self::Train => ("TRAIN", "VLAK"),
            Self::TakeBag => ("PICK UP BAG", "ZVEDNOUT TAŠKU"),
            Self::PutBag => ("PUT DOWN BAG", "POLOŽIT TAŠKU"),
            Self::TakeParcel => ("TAKE PARCEL", "PŘEVZÍT ZÁSILKU"),
            Self::Deliver => ("HAND OVER PARCEL", "PŘEDAT ZÁSILKU"),
            Self::GetOff => ("GET OFF", "VYSTOUPIT"),
            Self::GetOffHere => ("GET OFF HERE", "VYSTOUPIT TADY"),
            Self::Jump => ("JUMP", "SKOK"),
            Self::Taxi => ("TAXI", "TAXI"),
            Self::CancelTaxi => ("CANCEL TAXI", "ZRUŠIT TAXI"),
            Self::Road => ("BACK ON ROAD", "ZPĚT NA SILNICI"),
            Self::CancelRoad => ("CANCEL RETURN", "ZRUŠIT NÁVRAT"),
            Self::Horn => ("HORN", "KLAKSON"),
            Self::Bell => ("BELL", "ZVONEK"),
            Self::HoldWait => ("HOLD TO WAIT", "PODRŽET A ČEKAT"),
            Self::Fast => ("HOLD TO SPEED UP", "PODRŽET A ZRYCHLIT"),
            Self::TakeTram => ("TAKE OVER THE TRAM", "PŘEVZÍT TRAMVAJ"),
            Self::TakeBus => ("TAKE OVER THE BUS", "PŘEVZÍT AUTOBUS"),
            Self::Ticket => ("BUY A TICKET", "KOUPIT JÍZDENKU"),
            Self::Fine => ("PAY THE FINE", "ZAPLATIT POKUTU"),
            Self::Doors => ("DOORS", "DVEŘE"),
            Self::Request => ("REQUEST STOP", "ZASTAVIT NA ZNAMENÍ"),
            Self::Requested => ("STOP REQUESTED", "ZASTAVENÍ OBJEDNÁNO"),
            Self::BailOut => ("JUMP OUT", "VYSKOČIT"),
            Self::Beacon => ("BLUE LIGHTS", "MAJÁKY"),
            Self::Shoot => ("SHOOT", "ST\u{158}ELBA"),
            Self::Water => ("WATER CANNON", "VODNÍ DĚLO"),
        };
        if cs { cz } else { en }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Buttons {
    pub action: Option<Action>,
    pub shoot: bool,
    pub jump: bool,
    pub taxi: Option<Action>,
    pub horn: Option<Action>,
    pub returning: bool,
    pub transport: [Option<Action>; 3],
    pub limit_kmh: Option<f64>,
}
fn assist_label(cs: bool, limit: Option<f64>, buffer: &mut [u8; 32]) -> &str {
    use std::io::Write;
    let base = if cs { "ASISTENT PRUHU" } else { "LANE ASSIST" };
    let Some(limit) = limit.filter(|v| v.is_finite() && *v > 0.) else {
        return base;
    };
    let mut dst = &mut buffer[..];
    if write!(dst, "{base} - {limit}").is_err() {
        return base;
    }
    let n = 32 - dst.len();
    std::str::from_utf8(&buffer[..n]).unwrap_or(base)
}
impl Layout {
    fn buttons(self, b: Buttons) -> impl Iterator<Item = (Action, Rect)> {
        let right = self.hand.2;
        let bottom = if self.pedals {
            self.hand.1 - 10.
        } else {
            self.gas.3
        };
        // CSS t-right stacks from the bottom. The invisible foot action
        // still reserves its slot, so a moving offer cannot shift Jump.
        let road = b.horn == Some(Action::Horn);
        let slot_count = 1 + usize::from(road)
            + usize::from(b.shoot)
            + usize::from(b.jump)
            + usize::from(b.taxi.is_some())
            + b.transport.iter().flatten().count();
        let gap = if bottom < 25. * slot_count as f64 && slot_count >= 3 {
            2.
        } else {
            10.
        };
        let height = if self.size[1] as f64 / self.scale <= 460. {
            44_f64
        } else {
            52.
        }
        .min((bottom + gap - 6.) / slot_count as f64 - gap);
        let mut y = bottom;
        let mut row = move |action: Option<Action>, w: f64, keep: bool| {
            let rect = Rect(right - w, y - height, right, y);
            if keep || action.is_some() {
                y -= height + gap;
            }
            action.map(|a| (a, rect))
        };
        [
            row(b.transport[0].filter(|a| *a == Action::Beacon), 166., false),
            row(b.transport[1].filter(|a| *a == Action::Water), 166., false),
            row(b.action, if self.passenger { 176. } else { 150. }, true),
            row(b.jump.then_some(Action::Jump), 96., false),
            row(b.shoot.then_some(Action::Shoot), 118., false),
            row(b.taxi, 144., false),
            b.horn.map(|a| {
                (
                    a,
                    Rect(
                        self.hand.0 - 82.,
                        self.hand.1,
                        self.hand.0 - 10.,
                        self.hand.3,
                    ),
                )
            }),
            row(road.then_some(if b.returning {Action::CancelRoad} else {Action::Road}), 176., false),
            row(b.transport[2], 176., false),
            row(b.transport[0].filter(|a| *a != Action::Beacon), 176., false),
            row(b.transport[1].filter(|a| *a != Action::Water), 176., false),
        ]
        .into_iter()
        .flatten()
        .filter(|(_, r)| r.1 >= 0. && r.3 - r.1 >= 15.)
    }
    pub fn hit(self, p: Point, b: Buttons) -> Option<Target> {
        self.buttons(b)
            .find(|(_, r)| r.contains(p))
            .map(|(a, _)| Target::Button(a))
            .or_else(|| self.target(p))
    }
    pub fn new(size: [u32; 2], dpr: f64, pedals: bool) -> Option<Self> {
        let [w, h] = size.map(f64::from);
        if !dpr.is_finite() || dpr <= 0. || w < 240. || h < 180. {
            return None;
        }
        // Preserve the Source 48px stick throw at ordinary phone, tablet
        // and desktop sizes. Fit the two hands on narrow resized windows.
        let scale = dpr.min(w / 360.).min(h / 240.);
        let (w, h) = (w / scale, h / scale);
        let small = w <= 480.;
        let radius = if small { 62. } else { 68. };
        let right = w - 16.;
        let bottom = h - 16.;
        let split = right - if small { 84. } else { 96. };
        let top = bottom - if h <= 460. { 104. } else { 128. };
        Some(Self {
            size,
            scale,
            centre: [28. + radius, h - 28. - radius],
            radius,
            pedals,
            passenger: false,
            stick_only: false,
            toggle: None,
            gas: Rect(split, top, right, bottom),
            brake: Rect(
                split - 10. - if small { 72. } else { 84. },
                bottom - if h <= 460. { 72. } else { 84. },
                split - 10.,
                bottom,
            ),
            hand: Rect(right - 108., top - 54., right, top - 10.),
        })
    }
    pub fn vehicle(mut self, stick_only: bool) -> Self {
        self.stick_only = stick_only;
        let y = self.centre[1] - self.radius - 12.;
        self.toggle = Some(Rect(28., y - 44., 28. + 2. * self.radius, y));
        // Leave four service rows (beacon, water, exit, recovery)
        // at least 16 logical pixels each even on a 240px-high surface.
        if !stick_only && self.hand.1 < 86. {
            let shift=86.-self.hand.1;
            self.hand.1+=shift;
            self.hand.3+=shift;
            self.gas.1+=shift;
        }
        if stick_only {
            let bottom = self.gas.3;
            self.hand = Rect(self.hand.0, bottom - 44., self.hand.2, bottom);
        }
        self
    }
    pub fn target(self, p: Point) -> Option<Target> {
        if self.toggle.is_some_and(|r| r.contains(p)) {
            return Some(Target::Toggle);
        }
        if self.pedals {
            if self.hand.contains(p) {
                return Some(Target::Hand);
            }
            if !self.stick_only
                && Rect(self.brake.0, self.gas.1, self.gas.2, self.gas.3).contains(p)
            {
                return Some(Target::Pedals);
            }
        }
        if self.passenger {
            return None;
        }
        let [w, h] = self.size.map(|v| v as f64 / self.scale);
        Rect(0., 0.45 * h, 0.5 * w, h)
            .contains(p)
            .then_some(Target::Stick)
    }
    pub fn pedal(self, p: Point) -> i8 {
        if self.gas.contains(p) {
            1
        } else if self.brake.contains(p) {
            -1
        } else {
            0
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Picture {
    pub layout: Layout,
    pub origin: Option<Point>,
    pub push: Point,
    pub gas: bool,
    pub brake: bool,
    pub hand: bool,
    pub assist: bool,
    pub aircraft: bool,
    pub buttons: Buttons,
    pub horn: bool,
    pub fast: bool,
    pub water: bool,
    pub cs: bool,
}
const PAPER: [f32; 3] = [0.925, 0.894, 0.839];
const DARK: [f32; 3] = [0.078, 0.051, 0.047];
const GOLD: [f32; 3] = [1., 0.75, 0.28];
struct Paint<'a> {
    out: &'a mut Vec<Vertex>,
    scale: Point,
}
impl Paint<'_> {
    fn emit(&mut self, points: [Point; 6], ink: [f32; 3], alpha: f32) {
        for [x, y] in points {
            self.out.push(Vertex {
                position: [
                    (x * self.scale[0] - 1.) as f32,
                    (1. - y * self.scale[1]) as f32,
                    0.,
                ],
                normal: [0., alpha, 0.],
                color: ink,
                uv: [0.; 2],
            });
        }
    }
    fn rect(&mut self, Rect(l, t, r, b): Rect, ink: [f32; 3], alpha: f32) {
        self.emit([[l, t], [l, b], [r, t], [r, t], [l, b], [r, b]], ink, alpha);
    }
    fn ring(&mut self, [x, y]: Point, r: f64, inner: f64, ink: [f32; 3], alpha: f32) {
        let at = |rad: f64, i: u32| {
            let (s, c) = (std::f64::consts::TAU * i as f64 / 40.).sin_cos();
            [x + c * rad, y + s * rad]
        };
        for i in 0..40 {
            let (a, b, c, d) = (at(r, i), at(r, i + 1), at(inner, i), at(inner, i + 1));
            self.emit([a, c, b, b, c, d], ink, alpha);
        }
    }
    fn button(&mut self, rect: Rect, down: bool, accent: bool, text: &str) {
        let Rect(l, t, r, b) = rect;
        let edge = if accent { GOLD } else { PAPER };
        self.rect(rect, edge, if down { 1. } else { 0.65 });
        if !down {
            self.rect(Rect(l + 2., t + 2., r - 2., b - 2.), DARK, 0.94);
        }
        let ink = if down { DARK } else { PAPER };
        self.caption(rect, text, ink);
    }
    fn caption(&mut self, Rect(l,t,r,b): Rect, text: &str, ink: [f32;3]) {
        let cells = text.chars().count() as f64;
        let unit = 2_f64
            .min((r - l - 8.) / (6. * cells - 1.))
            .min((b - t - 2.) / 11.);
        let x = (l + r - unit * (6. * cells - 1.)) / 2.;
        for (i, c) in text.chars().enumerate() {
            for (row, bits) in glyph(c).rows().into_iter().enumerate() {
                for col in 0..5 {
                    if bits & (16 >> col) != 0 {
                        let x = x + (6 * i + col) as f64 * unit;
                        let y = (t + b) / 2. + (row as f64 - 5.5) * unit;
                        self.rect(Rect(x, y, x + unit, y + unit), ink, 1.);
                    }
                }
            }
        }
    }
}
impl State {
    fn append_touch(&mut self, p: Picture) -> bool {
        let l = p.layout;
        // Three rings, eleven two-quad buttons and at most 128 nine-row
        // glyphs. Refuse the whole picture before touching the paid Vec.
        let room = 3 * 40 * 6 + 132 + 128 * 9 * 5 * 6;
        if !self.valid
            || self.extent != (l.size[0], l.size[1])
            || self.vertices.len() + room > MAX_VERTICES
        {
            return false;
        }
        let mut paint = Paint {
            out: &mut self.vertices,
            scale: l.size.map(|v| 2. * l.scale / v as f64),
        };
        if !l.passenger {
            let origin = p.origin.unwrap_or(l.centre);
            paint.ring(origin, l.radius, 0., DARK, 0.48);
            paint.ring(
                origin,
                l.radius,
                l.radius - 2.,
                PAPER,
                if p.origin.is_some() { 1. } else { 0.46 },
            );
            paint.ring(
                [origin[0] + p.push[0] * 48., origin[1] - p.push[1] * 48.],
                30.,
                0.,
                PAPER,
                0.84,
            );
        }
        if l.pedals {
            if !l.stick_only {
                paint.button(
                    l.brake,
                    p.brake,
                    false,
                    if p.cs { "BRZDA" } else { "BRAKE" },
                );
                paint.button(l.gas, p.gas, true, if p.cs { "PLYN" } else { "GAS" });
            }
            if let Some(toggle) = l.toggle {
                let mut label = [0u8; 32];
                paint.button(
                    toggle,
                    p.assist,
                    false,
                    match (p.aircraft, p.cs) {
                        (true, true) => "KLESAT",
                        (true, false) => "DESCEND",
                        (false, cs) => assist_label(cs, p.buttons.limit_kmh, &mut label),
                    },
                );
            }
            paint.button(
                l.hand,
                p.hand,
                false,
                match (p.aircraft, p.cs) {
                    (true, true) => "STOUPAT",
                    (true, false) => "ASCEND",
                    (false, true) => "RUČNÍ BRZDA",
                    (false, false) => "HANDBRAKE",
                },
            );
        }
        for (button, rect) in l.buttons(p.buttons) {
            let horn = matches!(button, Action::Horn | Action::Bell);
            paint.button(
                rect,
                button == Action::CancelRoad || horn && p.horn
                    || matches!(button, Action::HoldWait | Action::Fast) && p.fast
                    || matches!(button,Action::Water|Action::Shoot) && p.water,
                p.buttons.action == Some(button),
                button.text(p.cs),
            );
        }
        true
    }
}
impl crate::Renderer {
    /// Called after the offer meter. Only the touch suffix is transient,
    /// leaving all cached text, row identities and meter geometry intact.
    pub fn street_touch(&mut self, p: Picture) -> bool {
        let Some(hud) = &mut self.hud else {
            return false;
        };
        let first = hud.state.vertices.len();
        if !hud.state.append_touch(p) {
            return false;
        }
        let data = bytemuck::cast_slice(&hud.state.vertices[first..]);
        self.queue
            .write_buffer(&hud.vertices, (first * size_of::<Vertex>()) as u64, data);
        if self.profiling {
            let mut u = self.uploads.lock().unwrap();
            u.0 += data.len() as u64;
            u.1 += 1;
        }
        hud.count = hud.state.vertices.len() as u32;
        hud.state.vertices.truncate(first);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_stick_and_pedals_use_one_logical_hit_map() {
        for d in [1., 1.5, 2.] {
            let size = [(960. * d) as u32, (640. * d) as u32];
            let l = Layout::new(size, d, true).unwrap();
            assert_eq!(l.centre, [96., 544.]);
            for (p, part, n) in [
                ([96., 544.], Target::Stick, 0),
                ([944., 624.], Target::Pedals, 1),
                ([760., 600.], Target::Pedals, -1),
                ([842., 550.], Target::Pedals, 0),
                ([860., 465.], Target::Hand, 0),
            ] {
                assert_eq!(l.target(p), Some(part));
                assert_eq!(l.pedal(p), n);
            }
            assert_eq!(
                Layout::new(size, d, false).unwrap().target([900., 600.]),
                None
            );
        }
    }
    #[test]
    fn published_actions_keep_touch_and_text_geometry_together() {
        for size in [[360, 300], [960, 640], [1920, 1280]] {
            for pedals in [true, false] {
                let l = Layout::new(size, 1., pedals).unwrap();
                let buttons = if pedals {
                    Buttons {
                        action: Some(Action::Exit),
                        horn: Some(Action::Bell),
                        ..Default::default()
                    }
                } else {
                    Buttons {
                        action: Some(Action::Metro),
                        jump: true,
                        taxi: Some(Action::CancelTaxi),
                        ..Default::default()
                    }
                };
                assert_eq!(l.buttons(buttons).count(), if pedals { 2 } else { 3 });
                for (a, Rect(x, y, r, b)) in l.buttons(buttons) {
                    let p = [(x + r) / 2., (y + b) / 2.];
                    assert_eq!(l.hit(p, buttons), Some(Target::Button(a)));
                    assert_ne!(l.hit(p, Buttons::default()), Some(Target::Button(a)));
                }
            }
        }
    }
    #[test]
    fn limit_uses_the_current_assisted_street_and_clears_on_release() {
        let mut b = [0; 32];
        assert_eq!(assist_label(false, Some(50.), &mut b), "LANE ASSIST - 50");
        assert_eq!(assist_label(true, Some(30.), &mut b), "ASISTENT PRUHU - 30");
        for absent in [None, Some(f64::NAN), Some(0.), Some(f64::MAX)] {
            assert_eq!(assist_label(false, absent, &mut b), "LANE ASSIST");
        }
    }
    #[test]
    fn localized_passenger_and_parcel_actions() {
        for (action, en, cs) in [
            (Action::TakeParcel, "TAKE PARCEL", "PŘEVZÍT ZÁSILKU"),
            (Action::Deliver, "HAND OVER PARCEL", "PŘEDAT ZÁSILKU"),
            (Action::GetOff, "GET OFF", "VYSTOUPIT"),
            (Action::GetOffHere, "GET OFF HERE", "VYSTOUPIT TADY"),
            (Action::Request, "REQUEST STOP", "ZASTAVIT NA ZNAMENÍ"),
            (Action::Requested, "STOP REQUESTED", "ZASTAVENÍ OBJEDNÁNO"),
        ] {
            assert_eq!(action.text(false), en);
            assert_eq!(action.text(true), cs);
        }
    }
    #[test]
    fn published_transport_and_service_rows_stay_inside_compact_layouts() {
        for size in [[240, 180], [360, 240], [360, 300], [960, 640], [1920, 1280]] {
            for dpr in [1., 1.5, 2.] {
                for (passenger, pedals, buttons, count) in [
                    (
                        true,
                        false,
                        Buttons {
                            action: Some(Action::Request),
                            transport: [
                                Some(Action::Fast),
                                Some(Action::TakeTram),
                                Some(Action::Fine),
                            ],
                            ..Default::default()
                        },
                        4,
                    ),
                    (
                        false,
                        true,
                        Buttons {
                            action: Some(Action::Exit),
                            horn: Some(Action::Horn),
                            transport: [Some(Action::Beacon), Some(Action::Water), None],
                            ..Default::default()
                        },
                        5,
                    ),
                    (
                        false,
                        true,
                        Buttons {
                            action: Some(Action::Exit),
                            horn: Some(Action::Bell),
                            transport: [None, Some(Action::Doors), None],
                            ..Default::default()
                        },
                        3,
                    ),
                    (
                        false,
                        false,
                        Buttons {
                            action: Some(Action::Enter),
                            taxi: Some(Action::CancelTaxi),
                            jump: true,
                            transport: [Some(Action::HoldWait), None, Some(Action::Fine)],
                            ..Default::default()
                        },
                        5,
                    ),
                ] {
                    let mut l = Layout::new(size, dpr, pedals).unwrap();
                    if buttons.horn == Some(Action::Horn) {
                        l = l.vehicle(false);
                    }
                    l.passenger = passenger;
                    assert_eq!(l.buttons(buttons).count(), count);
                    for (a, Rect(x, y, r, b)) in l.buttons(buttons) {
                        assert!(
                            x >= 0.
                                && y >= 0.
                                && r * l.scale <= size[0] as f64
                                && b * l.scale <= size[1] as f64
                        );
                        for point in [
                            [x + 1., y + 1.],
                            [(x + r) * 0.5, (y + b) * 0.5],
                            [r - 1., b - 1.],
                        ] {
                            assert_eq!(l.hit(point, buttons), Some(Target::Button(a)));
                        }
                    }
                    if passenger {
                        assert_eq!(l.hit(l.centre, buttons), None);
                    }
                }
            }
        }
    }
    #[test]
    fn placed_phone_text_and_controls_split_one_buffer_without_losing_hits() {
        let mut s = State::new();
        let lines = ["ČESKÝ DIALOG".into(), "Klepnutím pokračuj".into()];
        let at = super::super::HudPlacement {
            origin: [260., 400.],
            scale: 1.8,
        };
        s.update_at(&lines, 960, 640, Some(at)).unwrap();
        let base = s.vertices.len();
        let cap = s.vertices.capacity();
        let p = Picture {
            layout: Layout::new([960, 640], 1., false).unwrap(),
            origin: None,
            push: [0.5, -0.5],
            gas: false,
            brake: false,
            hand: false,
            assist: false,
            aircraft: false,
            buttons: Buttons::default(),
            horn: false,
            fast: false,
            water: false,
            cs: true,
        };
        assert!(s.append_touch(p));
        let gpu = s.vertices.len() as u32;
        s.vertices.truncate(base);
        assert!(gpu > base as u32);
        assert_eq!(s.foreground_end(gpu), base as u32);
        assert_eq!(s.foreground_end(0), 0);
        assert_eq!(s.vertices.capacity(), cap);
        assert!(s.status().contains_pixel(265., 405.));
        assert_eq!(s.update_at(&lines, 960, 640, Some(at)), Ok(false));
        assert_eq!(s.foreground_end(gpu), base as u32);
    }
    #[test]
    fn thumb_tail_fits_without_changing_text_offer_or_capacity() {
        let mut s = State::new();
        for size in [[360, 300], [960, 640], [1920, 1280]] {
            s.update(&["A".into()], size[0], size[1]).unwrap();
            s.offer(Some((0, 0.5)));
            let base = s.vertices.len();
            let cap = s.vertices.capacity();
            let layout = Layout::new(size, 1., true).unwrap().vehicle(false);
            for cs in [false, true] {
                let p = Picture {
                    layout,
                    origin: None,
                    push: [0., 0.],
                    gas: false,
                    brake: false,
                    hand: true,
                    assist: true,
                    aircraft: false,
                    buttons: Buttons {
                        action: Some(Action::Exit),
                        horn: Some(Action::Horn),
                        ..Default::default()
                    },
                    horn: false,
                    fast: false,
                    water: false,
                    cs,
                };
                assert!(s.append_touch(p));
                assert!(s.vertices.len() > base + 720);
                assert!(
                    s.vertices[base..]
                        .iter()
                        .all(|v| v.position.iter().all(|x| x.abs() <= 1.))
                );
                assert_eq!(cap, s.vertices.capacity());
                s.vertices.truncate(base);
                assert_eq!(s.offer(Some((0, 0.5))), None);
                assert_eq!(s.lines().unwrap(), ["A"]);
                assert_eq!(s.foreground_end(base as u32 + 720), base as u32 + 720);
            }
        }
    }
}
