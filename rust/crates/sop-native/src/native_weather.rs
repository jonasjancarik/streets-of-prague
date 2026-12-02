//! Fixed Source weather controls and retained street precipitation exposure.
//! No gameplay random draws, I/O, independently scheduled time or ground edits.
use anyhow::{Result, ensure};
use sop_app::persistence::preferences::Lang;
use sop_core::weather::{Conditions, Kind};
pub const CELLS: usize = 36;
pub const COVER_BYTES: usize = CELLS * CELLS * 4;
pub fn supported(k: Kind) -> bool {
    matches!(k, Kind::Clear | Kind::Cloudy | Kind::Rain | Kind::Snow)
}
pub const CHOICES: [Option<Kind>; 7] = [
    None,
    Some(Kind::Clear),
    Some(Kind::Cloudy),
    Some(Kind::Rain),
    Some(Kind::Storm),
    Some(Kind::Mist),
    Some(Kind::Snow),
];
#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Close,
    Up,
    Down,
    Activate,
}
pub struct State {
    pub owners: [Option<std::sync::Weak<sop_world::bounded::World>>; 49],
    pub open: bool,
    pub selected: usize,
    pub time: f64,
    pub published: u64,
    pub pixels: [u8; COVER_BYTES],
    next: [u8; COVER_BYTES],
    pub cover: [f64; 4],
    target: [f64; 2],
    revision: u64,
    row: usize,
    pub pending: bool,
    pub samples: u64,
    lines: [String; 11],
    hud: [String; 14],
    cache: Option<(Lang, usize, Kind, bool)>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            owners: std::array::from_fn(|_| None),
            open: false,
            selected: 1,
            time: 0.,
            published: 0,
            pixels: [0; COVER_BYTES],
            next: [0; COVER_BYTES],
            cover: [0., 0., 72., 0.],
            target: [0.; 2],
            revision: u64::MAX,
            row: CELLS,
            pending: false,
            samples: 0,
            lines: std::array::from_fn(|_| String::with_capacity(48)),
            hud: std::array::from_fn(|_| String::with_capacity(256)),
            cache: None,
        }
    }
}
impl State {
    pub fn advance(&mut self, dt: f64) -> Result<()> {
        ensure!(
            dt.is_finite() && (0. ..=0.05).contains(&dt),
            "weather actual accepted frame dt"
        );
        self.time += dt;
        ensure!(self.time.is_finite(), "weather visual phase overflow");
        Ok(())
    }
    pub fn reset_cover(&mut self) {
        self.cover[3] = 0.;
        self.row = CELLS;
        self.revision = u64::MAX;
        self.pending = true;
    }
    pub fn enter(&mut self, kind: Kind) {
        self.open = true;
        self.selected = CHOICES.iter().position(|v| *v == Some(kind)).unwrap_or(1);
        self.cache = None;
    }
    pub fn input(&mut self, action: Action) -> Option<Kind> {
        if !self.open {
            return None;
        }
        match action {
            Action::Close => self.open = false,
            Action::Up => self.selected = (self.selected + 6) % 7,
            Action::Down => self.selected = (self.selected + 1) % 7,
            Action::Activate => return CHOICES[self.selected].filter(|k| supported(*k)),
        }
        None
    }
    pub fn rows(&mut self, lang: Lang, current: Kind) -> &[String] {
        let key = (lang, self.selected, current, self.pending);
        if self.cache == Some(key) {
            return &self.lines;
        }
        self.cache = Some(key);
        for s in &mut self.lines {
            s.clear();
        }
        let cs = lang == Lang::Cs;
        self.lines[0].push_str(if cs { "POČASÍ" } else { "WEATHER" });
        if self.pending {
            self.lines[1].push_str(if cs {
                "PŘIPRAVUJE SE OCHRANA PŘED SRÁŽKAMI"
            } else {
                "PRECIPITATION EXPOSURE IS PREPARING"
            });
        }
        let names = if cs {
            [
                "Proměnlivé",
                "Jasno",
                "Oblačno",
                "Déšť",
                "Bouřka",
                "Mlha",
                "Sníh",
            ]
        } else {
            [
                "Changing",
                "Clear",
                "Cloudy",
                "Rain",
                "Thunderstorm",
                "Mist",
                "Snow",
            ]
        };
        for (i, name) in names.into_iter().enumerate() {
            let line = &mut self.lines[i + 2];
            line.push_str(if i == self.selected { " - " } else { "   " });
            line.push_str(name);
            if CHOICES[i].is_none_or(|k| !supported(k)) {
                line.push_str(if cs {
                    " - PŘIPRAVUJE SE"
                } else {
                    " - NOT READY"
                });
            } else if CHOICES[i] == Some(current) {
                line.push_str(" *");
            }
        }
        self.lines[9].push_str(if cs {
            "ŠIPKY VÝBĚR - ENTER ZVOLIT"
        } else {
            "UP DOWN SELECT - ENTER CHOOSE"
        });
        self.lines[10].push_str(if cs {
            "ESC ZPĚT - VOLBA SE UKLÁDÁ S HROU"
        } else {
            "ESC BACK - SAVED WITH THE GAME"
        });
        debug_assert!(self.lines.iter().all(|l| l.chars().count() <= 48));
        &self.lines
    }
    /// Actual Source 36x36/2m, 4 rows per accepted picture preparation. A failed
    /// sample never publishes a partial square or invents an open roof.
    pub fn update_cover(
        &mut self,
        eye: [f64; 3],
        revision: u64,
        mut top: impl FnMut(f64, f64) -> Option<f64>,
    ) -> Result<()> {
        ensure!(eye.into_iter().all(f64::is_finite), "weather finite eye");
        let origin = [
            (eye[0] / 8.).floor() * 8. - 36.,
            (eye[2] / 8.).floor() * 8. - 36.,
        ];
        if (origin[0] - self.cover[0]).abs() >= 36. || (origin[1] - self.cover[1]).abs() >= 36. {
            self.cover[3] = 0.;
        }
        if self.row == CELLS
            || (origin[0] - self.target[0]).abs() >= 36.
            || (origin[1] - self.target[1]).abs() >= 36.
        {
            if self.target == origin && self.revision == revision && self.cover[3] > 0. {
                self.pending = false;
                return Ok(());
            }
            self.target = origin;
            self.revision = revision;
            self.row = 0;
        }
        let end = (self.row + 4).min(CELLS);
        while self.row < end {
            for col in 0..CELLS {
                let x = self.target[0] + (col as f64 + 0.5) * 2.;
                let z = self.target[1] + (self.row as f64 + 0.5) * 2.;
                self.samples = self.samples.saturating_add(1);
                let Some(h) = top(x, -z).filter(|h| h.is_finite()) else {
                    self.cover[3] = 0.;
                    self.pending = true;
                    self.row = CELLS;
                    self.revision = u64::MAX;
                    return Ok(());
                };
                let bits = ((h + 1024.) * 16.).round().clamp(0., 65535.) as u16;
                let at = (self.row * CELLS + col) * 4;
                self.next[at] = (bits >> 8) as u8;
                self.next[at + 1] = bits as u8;
            }
            self.row += 1;
        }
        self.pending = self.cover[3] == 0.;
        if self.row == CELLS {
            self.pixels.copy_from_slice(&self.next);
            self.cover = [self.target[0], self.target[1], 72., 1.];
            self.published = self
                .published
                .checked_add(1)
                .ok_or_else(|| anyhow::anyhow!("weather cover generation overflow"))?;
            self.pending = false;
        }
        Ok(())
    }
    pub fn status(&self, c: Conditions) -> serde_json::Value {
        serde_json::json!({"open":self.open,"selection":self.selected,"time":self.time,"cover":self.cover,"cover_generation":self.published,"pending":self.pending,"pending_reason":self.pending.then_some("complete ground, deck and roof exposure is preparing"),"samples":self.samples,"conditions":c,"storm_mist_changing_ready":false,"gameplay_random_draws":0,"cpu_bytes_bound":std::mem::size_of::<Self>()+49*(std::mem::size_of::<sop_world::bounded::World>()+16)+self.lines.iter().chain(&self.hud).map(String::capacity).sum::<usize>()})
    }
    /// Keep every actual control fact, using an existing blank HUD row only.
    pub fn hud<'a>(&'a mut self, source: &'a [String], lang: Lang) -> &'a [String] {
        if !self.pending || source.len() > self.hud.len() {
            return source;
        }
        let at = source
            .iter()
            .position(String::is_empty)
            .unwrap_or(source.len());
        if at == self.hud.len() {
            return source;
        }
        for (out, input) in self.hud.iter_mut().zip(source) {
            out.clear();
            out.push_str(input);
        }
        self.hud[at].clear();
        self.hud[at].push_str(if lang == Lang::Cs {
            "SRÁŽKY: PŘIPRAVUJE SE OCHRANA"
        } else {
            "PRECIPITATION: EXPOSURE PREPARING"
        });
        &self.hud[..source.len().max(at + 1)]
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_cover_and_missing_never_publish_open_roof() {
        let mut s = State::default();
        for _ in 0..8 {
            s.update_cover([0., 2., 0.], 1, |_, _| Some(5.)).unwrap();
            assert_eq!(s.published, 0);
        }
        s.update_cover([0., 2., 0.], 1, |_, _| Some(5.)).unwrap();
        assert_eq!(s.published, 1);
        assert_eq!(s.cover[3], 1.);
        assert_eq!(s.samples, 1296);
        let bytes = s.pixels;
        s.update_cover([100., 2., 0.], 2, |_, _| None).unwrap();
        assert_eq!(s.cover[3], 0.);
        assert!(s.pending);
        assert_eq!(s.pixels, bytes);
        assert_eq!(s.published, 1);
    }
    #[test]
    fn selectors_refuse_pending_kinds_and_keep_czech_prompts() {
        let mut s = State::default();
        s.enter(Kind::Clear);
        s.selected = 4;
        assert!(s.input(Action::Activate).is_none());
        s.selected = 3;
        assert_eq!(s.input(Action::Activate), Some(Kind::Rain));
        assert!(
            s.rows(Lang::Cs, Kind::Rain)
                .iter()
                .all(|r| r.chars().count() <= 48)
        );
        assert!(s.rows(Lang::Cs, Kind::Rain)[0].contains("POČASÍ"));
        s.pending = true;
        let compact = ["CLOCK AND MONEY".into(), "CONTROLS".into(), "SAVE".into()];
        let rows = s.hud(&compact, Lang::Cs);
        assert_eq!(&rows[..3], &compact);
        assert_eq!(rows.len(), 4);
        assert!(rows[3].contains("SRÁŽKY"));
        s.advance(0.).unwrap();
        assert_eq!(s.time, 0.);
        s.advance(1. / 60.).unwrap();
        assert!(s.time > 0.);
    }
}
