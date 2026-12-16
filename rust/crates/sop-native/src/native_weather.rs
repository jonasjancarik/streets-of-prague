//! Source fixed and automatic weather controls and retained street precipitation exposure.
//! No gameplay random draws, independent simulation clock or ground edits.
use anyhow::Result;
use sop_app::persistence::preferences::Lang;
use sop_core::weather::{Conditions, Kind};
/// main.ts samples this with sky lighting after the simulation batch.
/// Store one value through the next batch, including any streaming retries.
pub fn visibility_loss(dark: f64, now: Conditions) -> f64 {
    (0.5 * dark + 0.9 * now.mist + 0.3 * now.rain.max(now.snow)).min(1.)
}

pub fn wall_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0., |t| t.as_secs_f64() * 1000.)
}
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
    pub(super) spray_steps: sop_world::spray::PictureSteps,
    lightning_rng: u32,
    pub owners: [Option<std::sync::Weak<sop_world::bounded::World>>; 49],
    pub open: bool,
    pub selected: usize,
    picture: sop_app::precipitation_cover::State,
    lines: [String; 12],
    // Full street panel with station list (14), navigation (4), weather (1).
    hud: [String; 19],
    cache: Option<(Lang, usize, Kind, bool, bool, bool)>,
}
impl Default for State {
    fn default() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos());
        Self {
            spray_steps: Default::default(),
            lightning_rng: ((nanos as u32) ^ ((nanos >> 32) as u32) ^ 0x9e3779b9).max(1),
            owners: std::array::from_fn(|_| None),
            open: false,
            selected: 1,
            picture: Default::default(),
            lines: std::array::from_fn(|_| String::with_capacity(48)),
            hud: std::array::from_fn(|_| String::with_capacity(256)),
            cache: None,
        }
    }
}
impl std::ops::Deref for State {
    type Target=sop_app::precipitation_cover::State;
    fn deref(&self)->&Self::Target { &self.picture }
}
impl std::ops::DerefMut for State { fn deref_mut(&mut self)->&mut Self::Target { &mut self.picture } }
impl State {
    pub fn advance(&mut self, dt: f64) -> Result<()> {
        self.advance_ride(dt, 1.)
    }

    pub fn advance_ride(&mut self, dt: f64, scale: f64) -> Result<()> {
        // Atmospheric time stays real while the tyres follow accelerated
        // travel, including fast waits on foot. Holds spend neither twice.
        self.spray_steps.advance(dt, scale)?;
        self.picture.advance(dt)
    }

    pub fn reset_phase(&mut self) {
        self.picture.time = 0.;
        self.spray_steps.reset(0.);
        self.reset_cover();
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
    pub fn status(&self, c: Conditions) -> serde_json::Value {
        serde_json::json!({"open":self.open,"selection":self.selected,"time":self.time,"cover":self.cover,"cover_generation":self.published,"pending":self.pending,"pending_reason":self.pending.then_some("complete ground, deck and roof exposure is preparing"),"samples":self.samples,"conditions":c,"storm_mist_changing_ready":true,"gameplay_random_draws":0,"cpu_bytes_bound":std::mem::size_of::<Self>()+49*(std::mem::size_of::<sop_world::bounded::World>()+16)+self.lines.iter().chain(&self.hud).map(String::capacity).sum::<usize>()})
    }
    /// Reuse a blank row first, otherwise append after every control.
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
    fn visibility_blends_current_sky_and_weather_without_counting_surface_wetness() {
        for (dark, mist, rain, snow, expected) in [
            (0.,0.,0.,0.,0.), (1.,0.,0.,0.,0.5), (0.,1.,0.,0.,0.9),
            (0.2,0.1,0.6,0.4,0.37), (0.2,0.1,0.4,0.6,0.37), (1.,0.8,0.3,0.,1.),
        ] {
            let now=Conditions {mist,rain,snow,wet:1.,cover:1.,..Default::default()};
            assert!((visibility_loss(dark,now)-expected).abs()<1e-12);
        }
    }
    #[test]
    fn live_ticks_follow_real_reports_and_fall_back_without_freezing_the_day() {
        let season=sop_core::season::Season::at(180.).unwrap();
        let mut weather=sop_core::weather::Weather::new(None,43200.,season,17).unwrap();
        let mut state=State::default();
        weather.begin(Kind::Clear,43200.,true,wall_ms()).unwrap();
        assert!(weather.follow(Kind::Rain,wall_ms()).unwrap());
        let before=weather.conditions().cloud;
        let dt=1./60.;
        for tick in 1..=120 {
            state.update_conditions(&mut weather,43200.+f64::from(tick)*dt,dt,dt,season).unwrap();
        }
        assert!(weather.live && !weather.fixed && weather.conditions().cloud>before);
        assert_eq!(weather.kind(),Kind::Rain);
        assert_eq!(weather.last_at(),43202.);
        weather.follow(Kind::Snow,0.).unwrap();
        let after=weather.next_at()+1.;
        state.update_conditions(&mut weather,after,dt,dt,season).unwrap();
        assert!(weather.next_at()>after && weather.live);
        weather.set(Kind::Storm,false);
        assert!(!weather.follow(Kind::Clear,wall_ms()).unwrap());
        assert_eq!(weather.kind(),Kind::Storm);
    }

    #[test]
    fn precipitation_notice_keeps_full_station_list_and_navigation() {
        let mut state = State::default();
        state.pending = true;
        let season = sop_core::season::Season::at(180.).unwrap();
        let weather = sop_core::weather::Weather::new(Some(Kind::Rain), 43200., season, 17).unwrap();
        let base: [String; 18] = std::array::from_fn(|i| format!("row {i}"));
        let lines = state.hud(&base, Lang::Cs, weather.conditions());
        assert_eq!(&lines[..18], &base);
        assert_eq!(lines[18], "POČASÍ SE NAČÍTÁ");
    }

    #[test]
    fn photo_storm_flickers_without_simulation_or_forecast_progress() {
        let mut s = State { lightning_rng: 1, ..State::default() };
        let season = sop_core::season::Season::at(180.).unwrap();
        let mut weather =
            sop_core::weather::Weather::new(Some(Kind::Storm), 43200., season, 17).unwrap();
        weather.set(Kind::Clear, false);
        let before = weather.conditions();
        let next = weather.next_at();
        let dt = 1. / 60.;
        for _ in 0..2 {
            s.update_conditions(&mut weather, 43200., 0., dt, season).unwrap();
        }
        let now = weather.conditions();
        assert_eq!(now.strikes, 1);
        assert_eq!(weather.flash_age(), Some(dt));
        assert!((now.flash - (1. - 0.85 * dt / 0.07)).abs() < 1e-12);
        assert_eq!((now.storm, now.rain, now.wet), (before.storm, before.rain, before.wet));
        assert_eq!((weather.last_at(), weather.next_at()), (43200., next));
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
