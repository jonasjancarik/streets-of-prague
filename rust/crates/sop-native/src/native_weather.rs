//! Source fixed and automatic weather controls and retained street precipitation exposure.
//! No gameplay random draws, independent simulation clock or ground edits.
use anyhow::{Result, ensure};
use sop_app::persistence::preferences::Lang;
use sop_core::weather::{Conditions, Kind};
pub fn wall_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0., |t| t.as_secs_f64() * 1000.)
}
pub const CELLS: usize = 36;
pub const COVER_BYTES: usize = CELLS * CELLS * 4;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Automatic,
    Live,
    Fixed(Kind),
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
    lightning_rng: u32,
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
    lines: [String; 12],
    hud: [String; 14],
    cache: Option<(Lang, usize, Kind, bool, bool, bool)>,
}
impl Default for State {
    fn default() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos());
        Self {
            lightning_rng: ((nanos as u32) ^ ((nanos >> 32) as u32) ^ 0x9e3779b9).max(1),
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
    /// Source PrecipitationCover.sheltered: the same retained published grid as
    /// rain/snow, with map y converted to render-z. Unavailable/outside is false.
    pub fn umbrella_sheltered(&self,x:f64,y:f64,head:f64)->bool{
        if self.cover[3]<=0. {return false;}
        let i=((x-self.cover[0])/2.).floor();let j=((-y-self.cover[1])/2.).floor();
        if i<0.||j<0.||i>=CELLS as f64||j>=CELLS as f64{return false;}
        let k=(j as usize*CELLS+i as usize)*4;
        let top=(f64::from(self.pixels[k])*256.+f64::from(self.pixels[k+1]))/16.-1024.;top>head+0.25
    }

    /// Source lightning uses ambient Math.random, independently of gameplay and
    /// Weather's own forecast stream. A zero-time picture does not consume it.
    pub fn lightning(&mut self, real: f64) -> f64 {
        if real == 0. {
            return 0.5;
        }
        let mut x = self.lightning_rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.lightning_rng = x;
        f64::from(x) / 4294967296.
    }
    pub fn update_conditions(
        &mut self,
        weather: &mut sop_core::weather::Weather,
        clock: f64,
        dt: f64,
        real: f64,
        season: sop_core::season::Season,
    ) -> Result<()> {
        // A paused picture retains state; an explicit Photo clock change still
        // lets the shared Source logic account for its new weekly time.
        if dt == 0. && real == 0. && weather.last_at() == clock {
            return Ok(());
        }
        weather.update(
            dt,
            clock,
            real,
            if weather.live { wall_ms() } else { 0. },
            season,
            || self.lightning(real),
        )?;
        Ok(())
    }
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
    pub fn enter(&mut self, kind: Kind, fixed: bool, live: bool) {
        self.open = true;
        self.selected = if live {
            7
        } else if fixed {
            CHOICES.iter().position(|v| *v == Some(kind)).unwrap_or(1)
        } else {
            0
        };
        self.cache = None;
    }
    pub fn input(&mut self, action: Action) -> Option<Choice> {
        if !self.open {
            return None;
        }
        match action {
            Action::Close => self.open = false,
            Action::Up => self.selected = (self.selected + 7) % 8,
            Action::Down => self.selected = (self.selected + 1) % 8,
            Action::Activate => {
                return Some(if self.selected == 7 {
                    Choice::Live
                } else {
                    CHOICES[self.selected].map_or(Choice::Automatic, Choice::Fixed)
                });
            }
        }
        None
    }
    pub fn pointer_item(&self,row:usize)->Option<usize>{
        (self.open&&self.cache.is_some()).then_some(row.checked_sub(2)?).filter(|i|*i<8)
    }
    pub fn pointer_focus(&mut self,item:usize)->bool{
        if !self.open||item>=8||self.selected==item{return false;}self.selected=item;self.cache=None;true
    }
    pub fn pointer_footer(&self,row:usize)->Option<&str>{(self.open&&self.cache.is_some()&&row==11).then(||self.lines[row].as_str())}
    pub fn rows(&mut self, lang: Lang, current: Kind, fixed: bool, live: bool) -> &[String] {
        let key = (lang, self.selected, current, self.pending, fixed, live);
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
                "POČASÍ SE NAČÍTÁ"
            } else {
                "WEATHER LOADING"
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
                "Živě",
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
                "Live",
            ]
        };
        for (i, name) in names.into_iter().enumerate() {
            let line = &mut self.lines[i + 2];
            line.push_str(if i == self.selected { " - " } else { "   " });
            line.push_str(name);
            if (i == 7 && live)
                || (i < 7
                    && !live
                    && ((fixed && CHOICES[i] == Some(current)) || (!fixed && CHOICES[i].is_none())))
            {
                line.push_str(" *");
            }
        }
        self.lines[10].push_str(if cs {
            "ŠIPKY VÝBĚR - ENTER ZVOLIT"
        } else {
            "UP DOWN SELECT - ENTER CHOOSE"
        });
        self.lines[11].push_str(if live {
            "OPEN-METEO.COM · CC BY 4.0"
        } else if cs {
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
        serde_json::json!({"open":self.open,"selection":self.selected,"time":self.time,"cover":self.cover,"cover_generation":self.published,"pending":self.pending,"pending_reason":self.pending.then_some("complete ground, deck and roof exposure is preparing"),"samples":self.samples,"conditions":c,"storm_mist_changing_ready":true,"gameplay_random_draws":0,"cpu_bytes_bound":std::mem::size_of::<Self>()+49*(std::mem::size_of::<sop_world::bounded::World>()+16)+self.lines.iter().chain(&self.hud).map(String::capacity).sum::<usize>()})
    }
    /// Keep every actual control fact, using an existing blank HUD row only.
    pub fn hud<'a>(
        &'a mut self,
        source: &'a [String],
        lang: Lang,
        conditions: Conditions,
    ) -> &'a [String] {
        if !self.pending
            || (conditions.rain <= 0.01 && conditions.snow <= 0.01)
            || source.len() > self.hud.len()
        {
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
            "POČASÍ SE NAČÍTÁ"
        } else {
            "WEATHER LOADING"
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
        assert!(s.umbrella_sheltered(0.,0.,4.));assert!(!s.umbrella_sheltered(0.,0.,5.));assert!(!s.umbrella_sheltered(1000.,0.,1.));
        assert_eq!(s.samples, 1296);
        let bytes = s.pixels;
        s.update_cover([100., 2., 0.], 2, |_, _| None).unwrap();
        assert_eq!(s.cover[3], 0.);
        assert!(s.pending);
        assert_eq!(s.pixels, bytes);
        assert_eq!(s.published, 1);
    }
    #[test]
    fn paused_storm_picture_retains_lightning_and_forecast_state() {
        let mut s = State::default();
        let seed = s.lightning_rng;
        let season = sop_core::season::Season::at(180.).unwrap();
        let mut weather =
            sop_core::weather::Weather::new(Some(Kind::Storm), 43200., season, 17).unwrap();
        let before = serde_json::to_value(weather.conditions()).unwrap();
        let next = weather.next_at();
        for _ in 0..60 {
            s.update_conditions(&mut weather, 43200., 0., 0., season)
                .unwrap();
        }
        assert_eq!(serde_json::to_value(weather.conditions()).unwrap(), before);
        assert_eq!(weather.next_at(), next);
        assert_eq!(s.lightning_rng, seed);
        s.update_conditions(&mut weather, 43260., 60., 0., season)
            .unwrap();
        assert_eq!(weather.conditions().strikes, 0);
        assert_eq!(
            s.lightning_rng, seed,
            "accelerated clock alone cannot advance real-time lightning"
        );
        for _ in 0..100 {
            let value = s.lightning(1. / 60.);
            assert!((0. ..1.).contains(&value));
        }
    }
    #[test]
    fn selectors_admit_all_source_modes_and_keep_czech_prompts() {
        let mut s = State::default();
        s.enter(Kind::Clear, true, false);
        s.selected = 4;
        assert_eq!(s.input(Action::Activate), Some(Choice::Fixed(Kind::Storm)));
        s.selected = 7;
        assert_eq!(s.input(Action::Activate), Some(Choice::Live));
        s.selected = 0;
        assert_eq!(s.input(Action::Activate), Some(Choice::Automatic));
        s.selected = 3;
        assert_eq!(s.input(Action::Activate), Some(Choice::Fixed(Kind::Rain)));
        assert!(
            s.rows(Lang::Cs, Kind::Rain, true, false)
                .iter()
                .all(|r| r.chars().count() <= 48)
        );
        assert!(s.rows(Lang::Cs, Kind::Rain, true, false)[0].contains("POČASÍ"));
        s.pending = true;
        let compact = ["CLOCK AND MONEY".into(), "CONTROLS".into(), "SAVE".into()];
        assert_eq!(s.hud(&compact, Lang::Cs, Conditions::default()), &compact);
        let rows = s.hud(
            &compact,
            Lang::Cs,
            Conditions {
                rain: 1.,
                ..Default::default()
            },
        );
        assert_eq!(&rows[..3], &compact);
        assert_eq!(rows.len(), 4);
        assert!(rows[3].contains("POČASÍ"));
        s.advance(0.).unwrap();
        assert_eq!(s.time, 0.);
        s.advance(1. / 60.).unwrap();
        assert!(s.time > 0.);
    }
}
