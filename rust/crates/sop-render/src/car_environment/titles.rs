//! Source districts.ts. Query the loaded cadastral rings in file order,
//! preferring the current one. No second catalogue or nearest-place guess.
use super::{District, Districts};
use std::collections::VecDeque;
const EVERY: f64 = 0.5;
const AGAIN: f64 = 90.;
const FIRST: f64 = 1.5;
const DEPTH: f64 = 30.;
const HISTORY: usize = 181; // at most one announcement per half second

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Name {
    bytes: [u8; 160],
    len: u8,
}
impl Name {
    fn new(name: &str) -> Option<Self> {
        if name.is_empty() || name.len() > 160 {
            return None;
        }
        let mut bytes = [0; 160];
        bytes[..name.len()].copy_from_slice(name.as_bytes());
        Some(Self {
            bytes,
            len: name.len() as u8,
        })
    }
    fn text(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len as usize]).unwrap()
    }
}

fn deep(d: &District, x: f64, y: f64) -> bool {
    for r in &d.rings {
        let mut j = r.len() - 2;
        for i in (0..r.len()).step_by(2) {
            let ax = r[j];
            let ay = r[j + 1];
            let dx = r[i] - ax;
            let dy = r[i + 1] - ay;
            let l = dx * dx + dy * dy;
            let t = (((x - ax) * dx + (y - ay) * dy) / if l == 0. { 1. } else { l }).clamp(0., 1.);
            let ex = ax + t * dx - x;
            let ey = ay + t * dy - y;
            if ex * ex + ey * ey < DEPTH * DEPTH {
                return false;
            }
            j = i;
        }
    }
    true
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Banner {
    #[default]
    Normal,
    Alert,
    Card,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Title {
    name: Name,
    pub alpha: f32,
    pub dy: f32,
    pub(crate) banner: Option<Banner>,
}
impl Title {
    pub fn notice(text:&str,style:Banner,left:f64)->Option<Self>{
        if !left.is_finite() || left<=0. {return None;}
        Some(Self{name:Name::new(text)?,alpha:left.min(1.) as f32,dy:0.,banner:Some(style)})
    }
    pub fn text(&self) -> &str {
        self.name.text()
    }
}
// CSS ease-in-out cubic-bezier(.42,0,.58,1), independently per keyframe.
fn ease(t: f64) -> f32 {
    if t <= 0. {
        return 0.;
    }
    if t >= 1. {
        return 1.;
    }
    let (mut lo, mut hi) = (0., 1.);
    for _ in 0..16 {
        let m = (lo + hi) * 0.5;
        let x = m * (1.26 + m * (-0.78 + 0.52 * m));
        if x < t { lo = m } else { hi = m }
    }
    let m = (lo + hi) * 0.5;
    (m * m * (3. - 2. * m)) as f32
}

pub struct Titles {
    place: Option<Name>,
    pending: Option<Name>,
    shown: Option<(Name, f64)>,
    recent: VecDeque<(Name, f64)>,
    time: f64,
    wait: f64,
}
impl Default for Titles {
    fn default() -> Self {
        Self {
            place: None,
            pending: None,
            shown: None,
            recent: VecDeque::new(),
            time: 0.,
            wait: FIRST,
        }
    }
}
impl Titles {
    pub fn reserve(&mut self) -> anyhow::Result<()> {
        if self.recent.capacity() < HISTORY {
            self.recent.try_reserve_exact(HISTORY - self.recent.len())?;
        }
        Ok(())
    }
    pub fn heap_bytes(&self) -> usize {
        self.recent.capacity() * size_of::<(Name, f64)>()
    }
    pub fn reset(&mut self, d: &mut Districts) {
        d.current = None;
        self.recent.clear();
        *self = Self {
            recent: std::mem::take(&mut self.recent),
            ..Self::default()
        };
    }
    pub fn picture(&self) -> Option<Title> {
        let (name, start) = self.shown?;
        let t = (self.time - start) / 6.;
        if !(0. ..1.).contains(&t) {
            return None;
        }
        let enter = ease(t / 0.18);
        Some(Title {
            name,
            alpha: enter * (1. - ease((t - 0.72) / 0.28)),
            dy: 10. * (1. - enter),
            banner: None,
        })
    }
    pub fn update<'a>(
        &mut self,
        d: &mut Districts,
        dt: f64,
        [x, y]: [f64; 2],
        busy: bool,
        underway: bool,
        elsewhere: impl FnOnce() -> Option<&'a str>,
    ) {
        if underway {
            self.shown = None;
            return;
        }
        if !dt.is_finite() || dt <= 0. || self.recent.capacity() < HISTORY {
            return;
        }
        self.time += dt;
        self.wait -= dt;
        if self.wait > 0. {
            return;
        }
        self.wait = EVERY;
        while self
            .recent
            .front()
            .is_some_and(|(_, at)| self.time - at >= AGAIN)
        {
            self.recent.pop_front();
        }
        let mut changed = None;
        if let Some(id) = d.find(x, y) {
            if d.current != Some(id) && (d.current.is_none() || deep(&d.list[id], x, y)) {
                d.current = Some(id);
                self.place = None;
                changed = Name::new(&d.list[id].name);
            }
        } else if let Some(place) = elsewhere().and_then(Name::new)
            && self.place != Some(place)
        {
            self.place = Some(place);
            d.current = None;
            changed = Some(place);
        }
        if let Some(name) = changed {
            self.pending = (!self.recent.iter().any(|(n, _)| *n == name)).then_some(name);
        }
        if !busy && let Some(name) = self.pending.take() {
            self.recent.push_back((name, self.time));
            self.shown = Some((name, self.time));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn region(name: &str, x: f64) -> District {
        District {
            name: name.to_owned(),
            bounds: [x, 0., x + 100., 100.],
            rings: vec![vec![x, 0., x + 100., 0., x + 100., 100., x, 100.]],
        }
    }
    #[test]
    fn first_boundary_cooldown_banner_and_metro() {
        let mut d =
            Districts::new(vec![region("Smíchov", 0.), region("Malá Strana", 100.)]).unwrap();
        let mut state = Titles::default();
        state.reserve().unwrap();
        let mut step = |dt, x, busy, metro| {
            state.update(&mut d, dt, [x, 50.], busy, metro, || Some("Únětice"));
            state
                .picture()
                .map(|p| (p.text().to_owned(), p.alpha, p.dy))
        };
        assert!(step(1., 50., false, false).is_none());
        assert!(step(0.5, 50., true, false).is_none());
        assert_eq!(
            step(0.5, 50., false, false).unwrap(),
            ("Smíchov".into(), 0., 10.)
        );
        assert_eq!(
            step(1.5, 129., false, false).unwrap(),
            ("Smíchov".into(), 1., 0.)
        );
        assert_eq!(step(0.5, 130., false, false).unwrap().0, "Malá Strana");
        assert!(step(0.1, 130., false, true).is_none());
        assert!(step(0.5, 50., false, false).is_none());
        assert_eq!(step(0.5, 230., false, false).unwrap().0, "Únětice");
        assert!(step(6., 230., false, false).is_none());
        assert_eq!(step(90., 50., false, false).unwrap().0, "Smíchov");
        state.reset(&mut d);
        assert!(state.picture().is_none());
        assert!(d.current.is_none());
    }
}
