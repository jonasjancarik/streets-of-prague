//! Source loadProgress.ts. Both the timer and the completion of a real
//! stage are supplied by the host. This clock never advances the game.
use crate::persistence::preferences::Lang;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Stage {
    Map,
    Graphics,
    Models,
    Streets,
    Setup,
    View,
    Move,
    People,
}
const NAMES: [&str; 8] = [
    "map", "graphics", "models", "streets", "setup", "view", "move", "people",
];
const TYPICAL: [f64; 8] = [1000., 2000., 300., 7500., 300., 5000., 4000., 1500.];
const PRIOR: f64 = 3000.;
pub const START: [Stage; 6] = [
    Stage::Map,
    Stage::Graphics,
    Stage::Models,
    Stage::Streets,
    Stage::Setup,
    Stage::View,
];

#[derive(Default, Debug, Clone, Copy)]
pub struct Estimate {
    pub share: f64,
    pub seconds: Option<f64>,
}

pub struct Progress {
    expected: [f64; 8],
    took: [Option<f64>; 8],
    stages: &'static [Stage],
    current: Option<usize>,
    began: f64,
    count: [usize; 2],
    shown: f64,
    left: Option<f64>,
}
impl Progress {
    pub fn new(stages: &'static [Stage], prior: Option<&str>) -> Self {
        let mut expected = TYPICAL;
        if let Some(serde_json::Value::Object(map)) =
            prior.and_then(|s| serde_json::from_str(s).ok())
        {
            for stage in stages {
                let i = *stage as usize;
                if let Some(t) = map
                    .get(NAMES[i])
                    .and_then(|v| v.as_f64())
                    .filter(|t| *t > 0. && *t <= f64::MAX / 32.)
                {
                    expected[i] = t;
                }
            }
        }
        Self {
            expected,
            took: [None; 8],
            stages,
            current: None,
            began: 0.,
            count: [0; 2],
            shown: 0.,
            left: None,
        }
    }
    fn close(&mut self, ms: f64) {
        if let Some(i) = self.current.take() {
            self.took[self.stages[i] as usize] = Some(ms - self.began);
        }
    }
    pub fn begin(&mut self, stage: Stage, ms: f64) -> Estimate {
        let index = self
            .stages
            .iter()
            .position(|&s| s == stage)
            .expect("stage must belong to load");
        self.close(ms);
        self.current = Some(index);
        self.began = ms;
        self.count = [0; 2];
        self.tick(ms)
    }
    pub fn count(&mut self, done: usize, total: usize) {
        self.count = [done, total];
    }
    pub fn tick(&mut self, ms: f64) -> Estimate {
        let Some(index) = self.current else {
            return Estimate {
                share: self.shown,
                seconds: None,
            };
        };
        let mut took = 0.;
        let mut typical = 0.;
        for &s in self.stages {
            if let Some(t) = self.took[s as usize] {
                took += t;
                typical += self.expected[s as usize];
            }
        }
        let pace = ((took + PRIOR) / (typical + PRIOR)).sqrt().clamp(0.5, 2.);
        let expected = self.expected[self.stages[index] as usize] * pace;
        let here = ms - self.began;
        let mut left = if here < expected {
            expected - here
        } else {
            here * 0.25
        };
        let [done, total] = self.count;
        if done > 0 && total > 0 {
            left = left.min(expected * (1. - done as f64 / total as f64));
        }
        for &s in &self.stages[index + 1..] {
            left += self.expected[s as usize] * pace;
        }
        left = left.max(150.);
        self.shown = self.shown.max((ms / (ms + left)).min(0.99));
        let eased = self.left.map_or(left, |prev| prev * 0.85 + left * 0.15);
        self.left = Some(eased);
        Estimate {
            share: self.shown,
            seconds: (ms > 1500.).then_some(eased / 1000.),
        }
    }
    pub fn finish(&mut self, ms: f64) -> Estimate {
        self.close(ms);
        self.shown = 1.;
        Estimate {
            share: 1.,
            seconds: Some(0.),
        }
    }
    pub fn merge_times(&self, previous: Option<&str>) -> String {
        let mut map = previous
            .and_then(|s| {
                serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(s).ok()
            })
            .unwrap_or_default();
        for (i, t) in self.took.iter().enumerate() {
            if let Some(value) = t {
                map.insert(NAMES[i].to_owned(), (*value).into());
            }
        }
        serde_json::Value::Object(map).to_string()
    }
}
pub fn left_label(seconds: Option<f64>, lang: Lang) -> String {
    let Some(s) = seconds else {
        return String::new();
    };
    if s < 3. {
        return if lang == Lang::Cs {
            "Skoro hotovo"
        } else {
            "Almost there"
        }
        .to_owned();
    }
    let minutes = s >= 60.;
    let n = if minutes {
        (s / 60.).round()
    } else if s < 15. {
        s.ceil()
    } else {
        (s / 5.).ceil() * 5.
    } as u64;
    if lang == Lang::Cs {
        let noun = match (minutes, n) {
            (true, 1) => "minuta",
            (true, 2..=4) => "minuty",
            (true, _) => "minut",
            (false, 1) => "sekunda",
            (false, 2..=4) => "sekundy",
            (false, _) => "sekund",
        };
        let verb = if (2..=4).contains(&n) {
            "Zbývají"
        } else {
            "Zbývá"
        };
        format!("{verb} asi {n} {noun}")
    } else {
        format!(
            "About {n} {}{} left",
            if minutes { "minute" } else { "second" },
            if n == 1 { "" } else { "s" }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_source_trace_with_saved_times_overrun_and_count() {
        use Stage::*;
        let raw = Some(r#"{"map":850,"streets":8000,"move":99}"#);
        let mut p = Progress::new(&START, raw);
        // Replay of src/loadProgress.ts under a supplied clock.
        for (t, s, expected, seconds) in [
            (0., Some(Map), 0., None),
            (860., Some(Graphics), 0.052183685158832635, None),
            (1500., None, 0.0910180555095918, None),
            (
                2300.,
                Some(Models),
                0.15087006502681194,
                Some(15.646917857381347),
            ),
            (
                2750.,
                Some(Streets),
                0.1761667707832179,
                Some(15.228911434447792),
            ),
            (5800., None, 0.4650477553593683, Some(13.94535033312635)),
            (11100., None, 0.6245837014008923, Some(12.854323397003125)),
            (
                12000.,
                Some(Setup),
                0.68740861544711,
                Some(11.744704768445242),
            ),
            (
                12900.,
                Some(View),
                0.7109447866988504,
                Some(10.769729398772295),
            ),
            (19500., None, 0.9219858156028369, Some(9.40176998895645)),
            (22000., None, 0.9219858156028369, Some(8.332754490612983)),
        ] {
            if t == 5800. {
                p.count(20, 25);
            }
            let v = if let Some(stage) = s {
                p.begin(stage, t)
            } else {
                p.tick(t)
            };
            assert!((v.share - expected).abs() < 1e-12);
            assert!((v.seconds.unwrap_or(-1.) - seconds.unwrap_or(-1.)).abs() < 1e-12);
        }
        assert_eq!(p.finish(22000.).share, 1.);
        let times: serde_json::Value = serde_json::from_str(&p.merge_times(raw)).unwrap();
        assert_eq!(times["move"], 99);
        assert_eq!(times["view"], 9100.);
    }
    #[test]
    fn time_labels_follow_source_rounding_and_plural_forms() {
        assert_eq!(left_label(None, Lang::En), "");
        assert_eq!(left_label(Some(2.99), Lang::Cs), "Skoro hotovo");
        assert_eq!(left_label(Some(3.1), Lang::Cs), "Zbývají asi 4 sekundy");
        assert_eq!(left_label(Some(15.1), Lang::En), "About 20 seconds left");
        assert_eq!(left_label(Some(60.), Lang::En), "About 1 minute left");
        assert_eq!(left_label(Some(90.), Lang::Cs), "Zbývají asi 2 minuty");
    }
}
