//! Source audio.ts context requests, separate from actual backend outcomes.
//! No platform calls, promised hardware lifecycle, mixer/radio/storage policy.
use serde::{Deserialize, Serialize};

/// The source only distinguishes `state === 'running'` from every other state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextState {
    Running,
    NotRunning,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextRequest {
    None,
    Create,
    Resume,
    Suspend,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextInstallError {
    AlreadyPresent,
    InvalidSampleRate,
}
#[derive(Debug)]
pub struct SourceContextClock {
    on: bool,
    context: Option<ContextState>,
    sound_held: bool,
}
impl SourceContextClock {
    pub fn new(on: bool) -> Self {
        Self {
            on,
            context: None,
            sound_held: false,
        }
    }
    pub fn on(&self) -> bool {
        self.on
    }
    pub fn context(&self) -> Option<ContextState> {
        self.context
    }
    pub fn running(&self) -> bool {
        self.context == Some(ContextState::Running)
    }
    /// Actual constructor gesture listeners are removed solely on running state.
    pub fn start_listeners_removable(&self) -> bool {
        self.running()
    }
    pub fn last_game_pause(&self) -> bool {
        self.sound_held
    }
    /// A request never pretends its suspend/resume call succeeded.
    pub fn hold(&self, still: bool, hidden: bool) -> ContextRequest {
        if self.context.is_none() {
            ContextRequest::None
        } else if still {
            ContextRequest::Suspend
        } else if self.on && !hidden {
            ContextRequest::Resume
        } else {
            ContextRequest::None
        }
    }
    /// Exact main.ts soundHeld transition guard, independent of visibility.
    /// It records the transition even before there is a context to hold.
    pub fn sync_game_pause(&mut self, paused: bool, hidden: bool) -> ContextRequest {
        if paused == self.sound_held {
            return ContextRequest::None;
        }
        self.sound_held = paused;
        self.hold(paused, hidden)
    }
    pub fn visibility_changed(&self, hidden: bool) -> ContextRequest {
        self.hold(hidden, hidden)
    }
    pub fn toggle(&mut self) -> ContextRequest {
        self.on = !self.on;
        if self.context.is_some() && self.on {
            ContextRequest::Resume
        } else {
            ContextRequest::None
        }
    }
    /// Source start retries an existing nonrunning context only while on.
    /// No context requests creation even while off; creation is caller-owned.
    pub fn start(&self) -> ContextRequest {
        match self.context {
            None => ContextRequest::Create,
            Some(ContextState::NotRunning) if self.on => ContextRequest::Resume,
            _ => ContextRequest::None,
        }
    }
    /// Call only after an actual Create result. Errors require closing that new
    /// uninstalled context. Source's sampleRate admission is exactly `> 0`.
    pub fn created(
        &mut self,
        sample_rate: f64,
        state: ContextState,
    ) -> Result<(), ContextInstallError> {
        if self.context.is_some() {
            return Err(ContextInstallError::AlreadyPresent);
        }
        if sample_rate.is_nan() || sample_rate <= 0.0 {
            return Err(ContextInstallError::InvalidSampleRate);
        }
        self.context = Some(state);
        Ok(())
    }
    /// Observe actual platform state after success, failure, or external change.
    /// An absent context cannot become present through a guessed observation.
    pub fn observe(&mut self, state: ContextState) -> bool {
        if self.context.is_none() {
            return false;
        }
        self.context = Some(state);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    fn observed(v: &Value) -> ContextState {
        if v == "running" {
            ContextState::Running
        } else {
            ContextState::NotRunning
        }
    }
    fn rate(v: &Value) -> f64 {
        match v.as_str() {
            Some("NaN") => f64::NAN,
            Some("Infinity") => f64::INFINITY,
            Some("-Infinity") => f64::NEG_INFINITY,
            _ => v.as_f64().unwrap(),
        }
    }
    #[test]
    fn actual_source_context_requests_and_main_transition_guard() {
        let f: Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/audio-context-clock.json"
        ))
        .unwrap();
        for case in f["cases"].as_array().unwrap() {
            let mut clock = SourceContextClock::new(case["on"].as_bool().unwrap());
            let mut hidden = false;
            for step in case["steps"].as_array().unwrap() {
                let op = &step["input"];
                if let Some(h) = op["hidden"].as_bool() {
                    hidden = h;
                }
                let mut actions = Vec::<&str>::new();
                let request = match op["kind"].as_str().unwrap() {
                    "sync" => clock.sync_game_pause(op["paused"].as_bool().unwrap(), hidden),
                    "hold" => clock.hold(op["still"].as_bool().unwrap(), hidden),
                    "visibility" => clock.visibility_changed(hidden),
                    "toggle" => clock.toggle(),
                    "start" => clock.start(),
                    "observe" => {
                        assert!(clock.observe(observed(&op["state"])));
                        ContextRequest::None
                    }
                    "failed" => ContextRequest::None,
                    _ => panic!(),
                };
                match request {
                    ContextRequest::None => {}
                    ContextRequest::Resume => actions.push("resume"),
                    ContextRequest::Suspend => actions.push("suspend"),
                    ContextRequest::Create => {
                        actions.push("create");
                        if !op["made"]["throw"].as_bool().unwrap_or(false) {
                            let result = clock
                                .created(rate(&op["made"]["rate"]), observed(&op["made"]["state"]));
                            if result.is_err() {
                                actions.push("close");
                            }
                        }
                    }
                }
                let expected: Vec<_> = step["actions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| s.as_str().unwrap())
                    .collect();
                assert_eq!(actions, expected, "{} {op}", case["name"]);
                assert_eq!(clock.on(), step["on"].as_bool().unwrap());
                assert_eq!(clock.running(), step["running"].as_bool().unwrap());
                assert_eq!(
                    clock.start_listeners_removable(),
                    step["remove_listeners"].as_bool().unwrap()
                );
                assert_eq!(
                    clock.last_game_pause(),
                    step["sound_held"].as_bool().unwrap()
                );
                assert_eq!(
                    clock.context().is_some(),
                    step["present"].as_bool().unwrap()
                );
            }
        }
    }
    #[test]
    fn no_phantom_observation_or_replacement() {
        let mut c = SourceContextClock::new(true);
        assert!(!c.observe(ContextState::Running));
        assert_eq!(c.context(), None);
        assert_eq!(c.start(), ContextRequest::Create);
        assert_eq!(
            c.created(0.0, ContextState::Running),
            Err(ContextInstallError::InvalidSampleRate)
        );
        assert_eq!(c.context(), None);
        c.created(44100.0, ContextState::NotRunning).unwrap();
        assert_eq!(
            c.created(48000.0, ContextState::Running),
            Err(ContextInstallError::AlreadyPresent)
        );
        assert!(!c.running());
    }
}
