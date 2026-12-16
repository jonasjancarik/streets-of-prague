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

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Corners {
    pub size: [u32; 2],
    pub scale: f64,
    pub touch: bool,
    pub fullscreen: bool,
    pub sound: bool,
}

impl Corners {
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
            let r = w - 12. - i as f64 * (s + 6.);
            (k, Rect(r - s, 12., r, 12. + s))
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
            .take_while(|(i, _)| {
                f64::from(super::super::ORIGIN) + 20. * (*i as f64) < bottom * self.scale
            })
            .any(|(_, line)| 18. + 12. * (line.chars().count() as f64) > edge)
        {
            return false;
        }
        if let Some((l, b)) = touch
            && (l.size != self.size
                || l.scale != self.scale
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
        let at = |x: f64, y: f64| {
            [
                (l + r) / 2. + (x - 12.) * 20. / 24.,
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
        if start < s.vertices.len() || start + 47 * 6 > MAX_VERTICES || !c.fits(s, touch) {
            return None;
        }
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
    fn authored_buttons_match_draws_across_dpi_audio_and_touch() {
        let mut state = State::new();
        for dpr in [1., 1.5, 2.] {
            let size = [(960. * dpr) as u32, (640. * dpr) as u32];
            for touch in [false, true] {
                for sound in [false, true] {
                    for fullscreen in [false, true] {
                        let c = Corners {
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
