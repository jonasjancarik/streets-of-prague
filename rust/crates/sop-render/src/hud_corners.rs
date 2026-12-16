//! Source settings.ts corner controls. Work in CSS pixels, then publish
//! only the same fitted buttons that were submitted to the street HUD.
use super::{Buttons, DARK, Layout, MAX_VERTICES, PAPER, Paint, Point, Rect, State};
use std::mem::size_of;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    Settings,
    Sound,
    Fullscreen,
    Feedback,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Fit {
    #[default]
    Label,
    Icons,
    Compact,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Corners {
    pub cs: bool,
    pub fit: Fit,
    pub size: [u32; 2],
    pub scale: f64,
    pub touch: bool,
    pub fullscreen: bool,
    pub sound: bool,
}

impl Corners {
    pub fn matches_request(self, request: Self) -> bool {
        Self {
            fit: request.fit,
            ..self
        } == request
    }
    fn label(self) -> &'static str {
        if self.cs { "PŘIPOMÍNKY" } else { "FEEDBACK" }
    }
    fn vertex_bound(self) -> usize {
        // The four original icons plus the feedback edge and at most
        // eleven rows of five bitmap cells per localized character.
        let extra = if self.fit == Fit::Label {
            1 + self.label().chars().count() * 55
        } else {
            0
        };
        (47 + extra) * 6
    }
    fn fitted(self, hud: &State, touch: Option<(Layout, Buttons)>, room: usize) -> Option<Self> {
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
            Command::Feedback,
        ]
        .into_iter()
        .enumerate()
        .map(move |(i, k)| {
            let (col, row) = if self.fit == Fit::Compact {
                (i % 2, i / 2)
            } else {
                (i, 0)
            };
            let r = w - 12. - col as f64 * (s + 6.);
            let t = 12. + row as f64 * (s + 6.);
            let width = if k == Command::Feedback && self.fit == Fit::Label {
                s + 12. * self.label().chars().count() as f64 + 8.
            } else {
                s
            };
            (k, Rect(r - width, t, r, t + s))
        })
    }
    pub fn hit(self, pixel: Point) -> Option<Command> {
        self.boxes()
            .find(|(_, r)| r.contains(pixel.map(|x| x / self.scale)))
            .map(|(k, _)| k)
    }
    fn fits(self, hud: &State, touch: Option<(Layout, Buttons)>) -> bool {
        if !hud.valid
            || hud.extent != (self.size[0], self.size[1])
            || !(0.5..=8.).contains(&self.scale)
            || (self.fit == Fit::Label && self.touch && self.size[0] as f64 / self.scale <= 640.)
        {
            return false;
        }
        let Some((_, Rect(left, _, _, bottom))) = self.boxes().last() else {
            return false;
        };
        let edge = left * self.scale;
        if left < 12. || self.size[1] as f64 / self.scale < bottom + 12. {
            return false;
        }
        if hud.lines[..hud.count]
            .iter()
            .enumerate()
            .any(|(i, line)| {
                let [x,y]=hud.dock.map_or([16,12+20*i as u32],|d|d.origin(hud.extent,i));
                f64::from(y-2)<bottom*self.scale && f64::from(x+2)+12.*line.chars().count() as f64>edge
            })
        {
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
const ACCENT: [f32; 3] = [0.91, 0.251, 0.227];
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
        self.emit([p, q, r, r, q, s], ink, 0.94);
    }
    fn corner(&mut self, rect: Rect, key: Command, c: Corners) {
        let Rect(l, t, r, b) = rect;
        self.rect(Rect(l + 3., t + 3., r + 3., b + 3.), [0.; 3], 0.24);
        self.rect(rect, PAPER, 0.25);
        self.rect(Rect(l + 1., t + 1., r - 1., b - 1.), DARK, 0.92);
        let labelled = key == Command::Feedback && c.fit == Fit::Label;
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

impl crate::Renderer {
    pub fn street_corners(
        &mut self,
        c: Corners,
        touch: Option<(Layout, Buttons)>,
    ) -> Option<Corners> {
        let hud = self.hud.as_mut()?;
        let start = hud.count as usize;
        let s = &mut hud.state;
        // Shadow, edge and fill on each button, then 6/14/8/7 icon quads.
        if start < s.vertices.len() {
            return None;
        }
        let c = c.fitted(s, touch, MAX_VERTICES.checked_sub(start)?)?;
        let base = s.vertices.len();
        let mut p = Paint {
            out: &mut s.vertices,
            scale: c.size.map(|x| 2. * c.scale / x as f64),
        };
        for (k, r) in c.boxes() {
            p.corner(r, k, c);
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
        Some(c)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
                assert_eq!(vertices.len() > 47 * 6, expected == Fit::Label);
                assert!(vertices.len() <= actual.vertex_bound());
                assert!(c.fitted(&hud, None, 47 * 6 - 1).is_none());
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
                        assert_eq!(v.len(), if sound { 47 * 6 } else { 37 * 6 });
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
