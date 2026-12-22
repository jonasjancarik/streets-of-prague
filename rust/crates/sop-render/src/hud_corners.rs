//! Source settings.ts corner controls. Work in CSS pixels, then publish
//! only the same fitted buttons that were submitted to the street HUD.
use super::{Buttons, Layout, MAX_VERTICES, Paint, Point, Rect, State};
use std::mem::size_of;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    Settings,
    Sound,
    Fullscreen,
    Map,
    Feedback,
    Credits,
    Controls,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Fit {
    #[default]
    Label,
    Board,
    Icons,
    Compact,
    CreditsOnly,
    Dialogue,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Corners {
    pub attribution: Attribution,
    pub cs: bool,
    pub fit: Fit,
    pub size: [u32; 2],
    pub scale: f64,
    pub touch: bool,
    pub fullscreen: bool,
    pub sound: bool,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Attribution {
    #[default]
    Hidden,
    Full,
    Short,
    Touch,
}

impl Corners {
    fn credit_text(self) -> &'static str {
        match (self.attribution, self.cs) {
            (Attribution::Hidden, _) => "",
            (Attribution::Full, false) => {
                "Map data © OpenStreetMap contributors, IPR Praha, PID and TSK Praha · Credits and privacy"
            }
            (Attribution::Full, true) => {
                "Data map © přispěvatelé OpenStreetMap, IPR Praha, PID a TSK Praha · Poděkování a soukromí"
            }
            (_, false) => "© Credits",
            (_, true) => "© Poděkování",
        }
    }

    fn credit_font(self) -> super::Font {
        if self.attribution == Attribution::Full {
            super::Font::body(11., false)
        } else {
            super::Font::body(12., true)
        }
    }

    fn credit_rect(self) -> Option<Rect> {
        let [w, h] = self.size.map(|x| f64::from(x) / self.scale);
        let width = f64::from(self.credit_font().width(self.credit_text()).ceil());
        match self.attribution {
            Attribution::Hidden => None,
            Attribution::Touch => {
                let r = self
                    .boxes()
                    .map(|(_, rect)| rect.0 - 6.)
                    .fold(w - 12., f64::min);
                Some(Rect(r - width - 18., 12., r, 54.))
            }
            _ => Some(Rect(12., h - 26., 20. + width, h - 8.)),
        }
    }

    fn with_attribution(
        self,
        hud: &State,
        touch: Option<(Layout, Buttons)>,
        room: usize,
    ) -> Option<Self> {
        if !hud.valid
            || hud.extent != (self.size[0], self.size[1])
            || !(0.5..=8.).contains(&self.scale)
        {
            return None;
        }
        let [w, h] = self.size.map(|x| f64::from(x) / self.scale);
        let choices = if self.touch {
            [Attribution::Touch, Attribution::Short]
        } else {
            [Attribution::Full, Attribution::Short]
        };
        for attribution in choices {
            let c = Self {
                attribution,
                ..self
            };
            let Some(Rect(l, t, r, b)) = c.credit_rect() else {
                continue;
            };
            if l < 8.
                || t < 8.
                || r > w - 8.
                || b > h - 4.
                || c.vertex_bound() > room
                || (attribution == Attribution::Full && r > w - 330.)
            {
                continue;
            }
            let overlaps = |other: Rect| {
                l <= other.2 + 3. && r + 3. >= other.0 && t <= other.3 + 3. && b + 3. >= other.1
            };
            if c.boxes().any(|(_, other)| overlaps(other)) {
                continue;
            }
            if hud.lines[..hud.count].iter().enumerate().any(|(i, line)| {
                let [x, y] = hud
                    .dock
                    .map_or([16, 12 + 20 * i as u32], |d| d.origin(hud.extent, i));
                let x = f64::from(x);
                let y = f64::from(y);
                overlaps(Rect(
                    (x - 4.) / c.scale,
                    (y - 3.) / c.scale,
                    (x + 4. + 12. * line.chars().count() as f64) / c.scale,
                    (y + 19.) / c.scale,
                ))
            }) {
                continue;
            }
            if let Some((layout, buttons)) = touch {
                let ratio = layout.scale / c.scale;
                let busy =
                    |Rect(x, y, u, v)| overlaps(Rect(x * ratio, y * ratio, u * ratio, v * ratio));
                let [x, y] = layout.centre;
                let a = layout.radius;
                if layout.size != c.size
                    || (!layout.passenger && busy(Rect(x - a, y - a, x + a, y + a)))
                    || layout.buttons(buttons).any(|(_, r)| busy(r))
                    || (layout.pedals
                        && [layout.gas, layout.brake, layout.hand]
                            .into_iter()
                            .any(busy))
                    || layout.toggle.is_some_and(busy)
                {
                    continue;
                }
            }
            return Some(c);
        }
        (self.fit != Fit::CreditsOnly).then_some(self)
    }

    pub fn matches_request(self, request: Self) -> bool {
        Self {
            fit: request.fit,
            attribution: request.attribution,
            ..self
        } == request
    }
    fn label(self) -> &'static str {
        if self.cs { "Připomínky" } else { "Feedback" }
    }
    fn vertex_bound(self) -> usize {
        // Map adds three backing quads and ten strokes.
        let extra = if matches!(self.fit, Fit::Label | Fit::Board) {
            1 + self.label().chars().count() * 55
        } else {
            0
        };
        let credit = if self.attribution == Attribution::Hidden {
            0
        } else {
            3 + self.credit_text().chars().count() * 45
        };
        let buttons = if self.fit == Fit::CreditsOnly {
            0
        } else {
            60 + extra + if self.fit == Fit::Board { 18 } else { 0 }
        };
        (buttons + credit) * 6
    }
    fn fitted(self, hud: &State, touch: Option<(Layout, Buttons)>, room: usize) -> Option<Self> {
        if hud.placement.is_some_and(|p| p.dialogue.is_some()) {
            let c = Self { fit: Fit::Dialogue, ..self };
            return (c.vertex_bound() <= room && c.fits(hud, touch)).then_some(c);
        }
        [Fit::Label, Fit::Icons, Fit::Compact]
            .into_iter()
            .map(|fit| Self { fit, ..self })
            .find(|c| c.vertex_bound() <= room && c.fits(hud, touch))
    }
    fn boxes(self) -> impl Iterator<Item = (Command, Rect)> {
        let w = self.size[0] as f64 / self.scale;
        let s = if self.touch { 42. } else { 36. };
        [
            Command::Settings,
            Command::Sound,
            Command::Fullscreen,
            Command::Map,
            Command::Feedback,
        ]
        .into_iter()
        .take(match self.fit { Fit::CreditsOnly => 0, Fit::Dialogue => 4, _ => 5 })
        .enumerate()
        .map(move |(i, k)| {
            let (col, row) = if self.fit == Fit::Compact {
                (i % 2, i / 2)
            } else {
                (i, 0)
            };
            let r = w - 12. - col as f64 * (s + 6.);
            let t = 12. + row as f64 * (s + 6.);
            let width = if k == Command::Feedback && matches!(self.fit, Fit::Label | Fit::Board) {
                s + f64::from(super::Font::body(12.,true).width(self.label()).ceil()) + 8.
            } else {
                s
            };
            (k, Rect(r - width, t, r, t + s))
        })
    }
    fn controls_rect(self) -> Option<Rect> {
        if self.fit != Fit::Board { return None; }
        let [w,h] = self.size.map(|v| f64::from(v) / self.scale);
        let width = if self.cs { 106. } else { 96. };
        Some(Rect(w - 16. - width, h - 46., w - 16., h - 16.))
    }
    pub fn hit(self, pixel: Point) -> Option<Command> {
        self.boxes()
            .chain(self.controls_rect().map(|r| (Command::Controls, r)))
            .chain(self.credit_rect().map(|r| (Command::Credits, r)))
            .find(|(_, r)| r.contains(pixel.map(|x| x / self.scale)))
            .map(|(k, _)| k)
    }
    fn fits(self, hud: &State, touch: Option<(Layout, Buttons)>) -> bool {
        if !hud.valid
            || hud.extent != (self.size[0], self.size[1])
            || !(0.5..=8.).contains(&self.scale)
            || (matches!(self.fit, Fit::Label | Fit::Board) && self.touch && self.size[0] as f64 / self.scale <= 640.)
        {
            return false;
        }
        let Some((left,bottom)) = self.boxes().map(|(_,r)|(r.0,r.3)).reduce(|(l,b),(x,y)|(l.min(x),b.max(y))) else {
            return false;
        };
        let edge = left * self.scale;
        if left < 12. || self.size[1] as f64 / self.scale < bottom + 12. {
            return false;
        }
        if self.fit == Fit::Dialogue {
            if hud.placement.is_none_or(|p| f64::from(p.origin[1]) < (bottom + 16.) * self.scale) {
                return false;
            }
        } else if hud.lines[..hud.count].iter().enumerate().any(|(i, line)| {
            let [x, y] = hud
                .dock
                .map_or([16, 12 + 20 * i as u32], |d| d.origin(hud.extent, i));
            f64::from(y - 2) < bottom * self.scale
                && f64::from(x + 2) + 12. * line.chars().count() as f64 > edge
        }) {
            return false;
        }
        if let Some((l, b)) = touch
            && (l.size != self.size
                || l.scale != self.scale
                || (l.centre[1] - l.radius <= bottom && l.centre[0] + l.radius >= left)
                || l.buttons(b).any(|(_, r)| r.1 <= bottom && r.2 >= left)
                || l.pedals && l.hand.1 <= bottom
                || l.toggle.is_some_and(|r| r.1 <= bottom && r.2 >= left))
        {
            return false;
        }
        true
    }
}
use super::super::{board::{INK as PAPER, PAPER as DARK}, departures::ACCENT};
// Square caps and the 24-unit view box from settings.ts.
impl Paint<'_> {
    fn stroke(&mut self, a: Point, b: Point, width: f64, ink: [f32; 3]) {
        let [dx, dy] = [b[0] - a[0], b[1] - a[1]];
        let t = width * 0.5 / dx.hypot(dy);
        let x = dx * t;
        let y = dy * t;
        let p = [a[0] - x - y, a[1] - y + x];
        let q = [a[0] - x + y, a[1] - y - x];
        let r = [b[0] + x - y, b[1] + y + x];
        let s = [b[0] + x + y, b[1] + y - x];
        self.emit([p, q, r, r, q, s], ink, 0.8);
    }
    fn corner(&mut self, rect: Rect, key: Command, c: Corners) {
        let Rect(l, t, r, b) = rect;
        if key == Command::Controls {
            self.rect(rect, DARK, 0.68);
            self.rect(Rect(l,t,l+4.,b), [0.578,0.018,0.012], 0.85);
            self.rect(Rect(l+14.,t+6.,l+37.,b-6.), PAPER, 0.3);
            self.rect(Rect(l+15.,t+7.,l+36.,b-7.), DARK, 0.78);
            self.caption(Rect(l+14.,t+6.,l+37.,b-6.), "H", PAPER);
            self.caption(Rect(l+37.,t,r-5.,b), if c.cs {"ovládání"} else {"controls"}, PAPER);
            return;
        }
        if key == Command::Credits && c.attribution == Attribution::Full {
            let font = c.credit_font();
            let scale = self.scale.map(|v| v as f32);
            let mut x = l as f32 + 4.;
            let y = b as f32 - 5.;
            let first = self.out.len();
            for ch in c.credit_text().chars() {
                if !ch.is_whitespace() {
                    font.draw_scaled(self.out, scale, ch, [x, y + 1.], [0.;3]);
                    font.draw_scaled(self.out, scale, ch, [x, y], PAPER);
                }
                x += font.advance(ch);
            }
            for (i,v) in self.out[first..].iter_mut().enumerate() {
                v.normal[1] = if i % 12 < 6 { 0.48 } else { 0.6 };
            }
            let link = c.credit_text().rsplit_once(" · ").unwrap().1;
            self.rect(Rect(f64::from(x - font.width(link)), b - 4., f64::from(x), b - 3.), PAPER, 0.6);
            return;
        }
        self.rect(Rect(l + 3., t + 3., r + 3., b + 3.), [0.; 3], 0.24);
        self.rect(rect, PAPER, 0.24);
        self.rect(Rect(l + 1., t + 1., r - 1., b - 1.), DARK, 0.96);
        let labelled = key == Command::Feedback && matches!(c.fit, Fit::Label | Fit::Board);
        let center = if labelled {
            l + (b - t) / 2.
        } else {
            (l + r) / 2.
        };
        let at = |x: f64, y: f64| {
            [
                center + (x - 12.) * 20. / 24.,
                (t + b) / 2. + (y - 12.) * 20. / 24.,
            ]
        };
        let ink = if key == Command::Sound && !c.sound {
            ACCENT
        } else {
            PAPER
        };
        let mut line = |x, y, u, v| self.stroke(at(x, y), at(u, v), 1.75, ink);
        match key {
            Command::Controls => unreachable!(),
            Command::Credits => self.caption(rect, c.credit_text(), PAPER),
            Command::Map => {
                for (x,y,u,v) in [
                    (3.,6.,9.,4.), (9.,4.,15.,6.), (15.,6.,21.,4.),
                    (3.,20.,9.,18.), (9.,18.,15.,20.), (15.,20.,21.,18.),
                    (3.,6.,3.,20.), (9.,4.,9.,18.), (15.,6.,15.,20.), (21.,4.,21.,18.),
                ] { line(x,y,u,v); }
            }
            Command::Settings => {
                for (y, x) in [(7., 16.), (17., 10.)] {
                    line(3., y, x - 3., y);
                    line(x + 3., y, 21., y);
                    line(x, y - 2.5, x, y + 2.5);
                }
            }
            Command::Fullscreen => {
                for (x, dx) in [(4., 5.), (20., -5.)] {
                    for (y, dy) in [(4., 5.), (20., -5.)] {
                        let (u, v) = if c.fullscreen {
                            (x + dx, y + dy)
                        } else {
                            (x, y)
                        };
                        line(x + dx, y, u, v);
                        line(x, y + dy, u, v);
                    }
                }
            }
            Command::Feedback => {
                for [x, y, u, v] in [
                    [4., 5., 20., 5.],
                    [20., 5., 20., 16.],
                    [20., 16., 11., 16.],
                    [11., 16., 7., 20.],
                    [7., 20., 7., 16.],
                    [7., 16., 4., 16.],
                    [4., 16., 4., 5.],
                ] {
                    line(x, y, u, v);
                }
                if labelled {
                    self.rect(Rect(l, t, l + 3., b), PAPER, 0.75);
                    self.caption(Rect(l + b - t, t, r - 2., b), c.label(), ink);
                }
            }
            Command::Sound => {
                if c.sound {
                    for (x, h) in [(16., 3.5), (18.5, 6.)] {
                        let mut p = at(x, 12. - h);
                        for j in 1..=6 {
                            let t = j as f64 / 3. - 1.;
                            let q = at(x + 0.38 * h * (1. - t * t), 12. + t * h);
                            self.stroke(p, q, 1.65, ink);
                            p = q;
                        }
                    }
                } else {
                    line(16., 9., 22., 15.);
                    line(22., 9., 16., 15.);
                }
                let [x, y] = at(4., 9.);
                let [u, v] = at(8., 15.);
                self.rect(Rect(x, y, u, v), ink, 0.98);
                self.emit(
                    [
                        at(8., 9.),
                        at(8., 15.),
                        at(13., 5.),
                        at(13., 5.),
                        at(8., 15.),
                        at(13., 19.),
                    ],
                    ink,
                    0.98,
                );
            }
        }
    }
}

// Desktop corner vertices already live after the text in the HUD buffer.
// The CPU scratch suffix is truncated after upload. Text rebuilds and
// meter/touch writes invalidate this record before overwriting that range.
#[derive(Clone, Copy)]
pub(crate) struct Published {
    request: Corners,
    fitted: Corners,
    start: usize,
    end: u32,
}

impl Published {
    fn current(s: &State, request: Corners, start: usize) -> Option<Self> {
        let saved = s.corners?;
        (s.valid && s.placement.is_none() && saved.start == start
            && start == s.vertices.len() && saved.request == request).then_some(saved)
    }
}

impl crate::Renderer {
    pub fn street_corners(
        &mut self,
        c: Corners,
        touch: Option<(Layout, Buttons)>,
        status: (&str, &sop_core::clock::Clock, f64),
    ) -> Option<Corners> {
        let hud = self.hud.as_mut()?;
        let start = hud.count as usize;
        let s = &mut hud.state;
        // Shadow, edge and fill on each button, then 6/14/8/7 icon quads.
        if start < s.vertices.len() {
            return None;
        }
        let desktop = touch.is_none() && !c.touch && s.placement.is_none();
        if desktop && let Some(saved) = Published::current(s, c, start) {
            hud.count = saved.end;
            return Some(saved.fitted);
        }
        let request = c;
        s.corners = None;
        let room = MAX_VERTICES.checked_sub(start)?;
        let c = c
            .fitted(s, touch, room)
            .unwrap_or(Corners {
                fit: Fit::CreditsOnly,
                ..c
            })
            .with_attribution(s, touch, room)?;
        let board = Corners { fit: Fit::Board, ..c };
        // Only a transit board needs the separate H key. The street
        // card already owns its controls and save/map targets here.
        let c = if matches!(s.board,Some(super::super::board::Board::Transit(_))) && c.fit == Fit::Label && !c.touch && touch.is_none()
            && f64::from(c.size[0]) > 640. * c.scale
            && f64::from(c.size[1]) > 400. * c.scale
            && board.vertex_bound() <= room
        { board } else { c };
        let base = s.vertices.len();
        let mut p = Paint {
            out: &mut s.vertices,
            scale: c.size.map(|x| 2. * c.scale / x as f64),
        };
        for (k, r) in c.boxes() {
            p.corner(r, k, c);
        }
        if let Some(rect) = c.controls_rect() {
            p.corner(rect, Command::Controls, c);
        }
        if let Some(rect) = c.credit_rect() {
            p.corner(rect, Command::Credits, c);
        }
        if c.fit == Fit::Dialogue {
            let (place, clock, money) = status;
            let left = c.boxes().last()?.1.0;
            let available = room - (p.out.len() - base);
            super::super::dialogue::status(p.out, s.extent,
                (c.scale as f32, left as f32, c.cs), (place, clock, money), available);
        }
        let ink = &s.vertices[base..];
        self.queue.write_buffer(
            &hud.vertices,
            (start * size_of::<super::Vertex>()) as u64,
            bytemuck::cast_slice(ink),
        );
        if self.profiling {
            let mut u = self.uploads.lock().unwrap();
            u.0 += size_of_val(ink) as u64;
            u.1 += 1;
        }
        hud.count += ink.len() as u32;
        s.vertices.truncate(base);
        if desktop && s.valid && start == base && c.fit != Fit::Dialogue {
            s.corners = Some(Published { request, fitted: c, start, end: hud.count });
        }
        Some(c)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_corners_require_the_same_button_state_and_untouched_suffix() {
        let mut s = State::new();
        let request = Corners { cs: false, touch: false, scale: 1., size: [1920,1080],
            fullscreen: false, sound: true, fit: Fit::Label, attribution: Attribution::Hidden };
        let draw = |s: &mut State, value: &str| s.update(&[value.into()], 1920, 1080).unwrap();
        assert!(draw(&mut s, "A"));
        let start = s.vertices.len();
        let fitted = request.fitted(&s, None, MAX_VERTICES - start).unwrap()
            .with_attribution(&s, None, MAX_VERTICES - start).unwrap();
        let end = start as u32 + 120;
        let saved = Published { request, fitted, start, end };
        s.corners = Some(saved);
        assert!(!draw(&mut s, "A"));
        let hit = Published::current(&s, request, start).unwrap();
        assert_eq!((hit.fitted, hit.end), (fitted, end));
        assert!(Published::current(&s, request, start + 1).is_none());
        for changed in [
            Corners { cs: true, ..request }, Corners { sound: false, ..request },
            Corners { fullscreen: true, ..request }, Corners { touch: true, ..request },
            Corners { size: [1600, 900], ..request }, Corners { scale: 2., ..request },
        ] {
            assert!(Published::current(&s, changed, start).is_none());
        }
        assert!(s.offer(Some((0, 0.5))).is_some());
        s.offer(None);
        assert!(Published::current(&s, request, start).is_none());
        s.corners = Some(saved);
        assert!(draw(&mut s, "B"));
        assert!(s.corners.is_none());
        s.corners = Some(saved);
        s.invalidate();
        assert!(s.corners.is_none());
    }

    #[test]
    fn credit_hit_uses_only_the_published_language_size_and_fit() {
        let mut hud = State::new();
        for cs in [false, true] {
            for (width, touch, expected) in [
                (1280, false, Attribution::Full),
                (720, false, Attribution::Short),
                (960, true, Attribution::Touch),
            ] {
                let c = Corners {
                    cs,
                    touch,
                    scale: 1.5,
                    size: [width * 3 / 2, 960],
                    fullscreen: false,
                    sound: true,
                    fit: Fit::Icons,
                    attribution: Attribution::Hidden,
                };
                hud.update(&["A".into()], c.size[0], c.size[1]).unwrap();
                let actual = c.with_attribution(&hud, None, MAX_VERTICES).unwrap();
                assert_eq!(actual.attribution, expected);
                assert!(actual.matches_request(c));
                let r = actual.credit_rect().unwrap();
                let p = [(r.0 + r.2) * 0.75, (r.1 + r.3) * 0.75];
                assert_eq!(actual.hit(p), Some(Command::Credits));
                assert_eq!(c.hit(p), None);
                let mut vertices = Vec::new();
                Paint {
                    out: &mut vertices,
                    scale: c.size.map(|x| 3. / x as f64),
                }
                .corner(r, Command::Credits, actual);
                assert!(
                    vertices.len() > 18
                        && vertices.len() <= actual.vertex_bound() - c.vertex_bound()
                );
                assert_eq!(c.with_attribution(&hud, None, c.vertex_bound()), Some(c));
            }
        }
    }

    #[test]
    fn feedback_label_fits_before_icons_and_compact_controls() {
        let mut hud = State::new();
        for cs in [false, true] {
            for (width, touch, count, expected) in [
                (960, false, 8, Fit::Label),
                (641, true, 8, Fit::Label),
                (640, true, 8, Fit::Icons),
                (400, false, 18, Fit::Compact),
            ] {
                let c = Corners {
                    attribution: Attribution::Hidden,
                    size: [width, 400],
                    scale: 1.,
                    touch,
                    cs,
                    sound: true,
                    fullscreen: false,
                    fit: Fit::Label,
                };
                hud.update(&["X".repeat(count)], width, 400).unwrap();
                let actual = c.fitted(&hud, None, MAX_VERTICES).unwrap();
                assert_eq!(actual.fit, expected);
                assert!(actual.matches_request(c));
                assert!(!actual.matches_request(Corners { cs: !cs, ..c }));
                let mut vertices = Vec::new();
                let mut p = Paint {
                    out: &mut vertices,
                    scale: actual.size.map(|x| 2. / x as f64),
                };
                for (key, rect) in actual.boxes() {
                    p.corner(rect, key, actual);
                    assert_eq!(actual.hit([rect.0 + 2., rect.1 + 3.]), Some(key));
                }
                assert_eq!(vertices.len() > 60 * 6, expected == Fit::Label);
                assert!(vertices.len() <= actual.vertex_bound());
                assert!(c.fitted(&hud, None, 60 * 6 - 1).is_none());
            }
        }
    }

    #[test]
    fn authored_buttons_match_draws_across_dpi_audio_and_touch() {
        let mut state = State::new();
        for dpr in [1., 1.5, 2.] {
            let size = [(960. * dpr) as u32, (640. * dpr) as u32];
            for touch in [false, true] {
                for sound in [false, true] {
                    for fullscreen in [false, true] {
                        let c = Corners {
                            attribution: Attribution::Hidden,
                            cs: false,
                            fit: Fit::Icons,
                            size,
                            scale: dpr,
                            touch,
                            sound,
                            fullscreen,
                        };
                        state.update(&["LIDICKÁ".into()], size[0], size[1]).unwrap();
                        assert!(c.fits(&state, None));
                        let mut v = vec![];
                        let mut p = Paint {
                            out: &mut v,
                            scale: size.map(|x| 2. * dpr / x as f64),
                        };
                        for (k, r) in c.boxes() {
                            assert_eq!(
                                c.hit([(r.0 + r.2) * dpr / 2., (r.1 + r.3) * dpr / 2.]),
                                Some(k)
                            );
                            assert_eq!(c.hit([(r.0 - 3.) * dpr, r.1 * dpr]), None);
                            p.corner(r, k, c);
                        }
                        assert_eq!(v.len(), if sound { 60 * 6 } else { 50 * 6 });
                        assert!(
                            v.iter()
                                .all(|v| v.position[..2].iter().all(|x| x.abs() < 1.))
                        );
                        state.update(&["X".repeat(75)], size[0], size[1]).unwrap();
                        assert_eq!(c.fits(&state, None), dpr > 1.);
                    }
                }
            }
        }
    }
}
