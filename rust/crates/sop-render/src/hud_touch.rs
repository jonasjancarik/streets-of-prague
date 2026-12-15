//! Source #t-steer and #t-right. Both hit tests and the retained HUD use
//! logical pixels. Convert to physical coordinates only at publication.
use super::{MAX_VERTICES, State, Vertex, glyph};
pub type Point = [f64; 2];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub size: [u32; 2],
    pub scale: f64,
    pub centre: Point,
    pub radius: f64,
    pub pedals: bool,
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
    Ride,
    Metro,
    TakeBag,
    PutBag,
    Deliver,
    Jump,
    Taxi,
    CancelTaxi,
    Horn,
    Bell,
}
impl Action {
    fn text(self, cs: bool) -> &'static str {
        let (en, cz) = match self {
            Self::Enter => ("GET IN", "NASTOUPIT"),
            Self::Exit => ("GET OUT", "VYSTOUPIT"),
            Self::Ride => ("GET ON", "NASEDNOUT"),
            Self::Metro => ("METRO", "METRO"),
            Self::TakeBag => ("PICK UP BAG", "ZVEDNOUT TAŠKU"),
            Self::PutBag => ("PUT DOWN BAG", "POLOŽIT TAŠKU"),
            Self::Deliver => ("HAND OVER", "PŘEDAT"),
            Self::Jump => ("JUMP", "SKOK"),
            Self::Taxi => ("TAXI", "TAXI"),
            Self::CancelTaxi => ("CANCEL TAXI", "ZRUŠIT TAXI"),
            Self::Horn => ("HORN", "KLAKSON"),
            Self::Bell => ("BELL", "ZVONEK"),
        };
        if cs { cz } else { en }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Buttons {
    pub action: Option<Action>,
    pub jump: bool,
    pub taxi: Option<Action>,
    pub horn: Option<Action>,
}
impl Layout {
    fn buttons(self, b: Buttons) -> impl Iterator<Item = (Action, Rect)> {
        let right = self.hand.2;
        let bottom = if self.pedals {
            self.hand.1 - 10.
        } else {
            self.gas.3
        };
        let height = if self.size[1] as f64 / self.scale <= 460. {
            44.
        } else {
            52.
        };
        let above = bottom - height - 10.;
        [
            b.action
                .map(|a| (a, Rect(right - 150., bottom - height, right, bottom))),
            b.jump
                .then_some((Action::Jump, Rect(right - 96., above - 52., right, above))),
            b.taxi
                .map(|a| (a, Rect(right - 144., above - 114., right, above - 62.))),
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
        ]
        .into_iter()
        .flatten()
        .filter(|(_, r)| r.1 >= 0.)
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
        let cells = text.chars().count() as f64;
        let unit = 2_f64.min((r - l - 8.) / (6. * cells - 1.));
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
        // Three rings, eight two-quad buttons and at most 72 nine-row
        // glyphs. Refuse the whole picture before touching the paid Vec.
        let room = 3 * 40 * 6 + 96 + 72 * 9 * 5 * 6;
        if !self.valid
            || self.placement.is_some()
            || self.extent != (l.size[0], l.size[1])
            || self.vertices.len() + room > MAX_VERTICES
        {
            return false;
        }
        let mut paint = Paint {
            out: &mut self.vertices,
            scale: l.size.map(|v| 2. * l.scale / v as f64),
        };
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
                paint.button(
                    toggle,
                    p.assist,
                    false,
                    match (p.aircraft, p.cs) {
                        (true, true) => "KLESAT",
                        (true, false) => "DESCEND",
                        (false, true) => "ASISTENT PRUHU",
                        (false, false) => "LANE ASSIST",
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
                horn && p.horn,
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
            }
        }
    }
}
