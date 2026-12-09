//! Explicit fixed-Foot correctness scope. Observations borrow real scalar/owner
//! state; no simulation, producer call, JSON, actor lookup or baseline rebasing.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::{Duration, Instant};
pub const SCOPE: &str = "praha_full_product_foot_ticks_v1";
const MAX_SAFE: u64 = 9_007_199_254_740_991;
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Expected {
    pub epoch: u64,
    pub money: f64,
    pub health: f64,
    pub collisions: u64,
    pub body: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    scope: String,
    expected: Expected,
}
#[derive(Clone, Copy, Debug)]
pub enum Phase {
    Entry,
    BeforeAttempt,
    AfterTick,
    AfterRefresh,
    FinalStatus,
}
impl Phase {
    fn name(self) -> &'static str {
        match self {
            Self::Entry => "entry",
            Self::BeforeAttempt => "before_attempt",
            Self::AfterTick => "after_tick",
            Self::AfterRefresh => "after_refresh",
            Self::FinalStatus => "final_status",
        }
    }
}
pub enum Actual<'a> {
    Text(&'a str),
    Number(f64),
    Integer(u64),
    Bool(bool),
    Limit { used: u64, limit: u64 },
}
pub struct Violation<'a> {
    pub field: &'static str,
    pub actual: Actual<'a>,
}
impl<'a> Violation<'a> {
    pub fn text(field: &'static str, text: &'a str) -> Self {
        Self {
            field,
            actual: Actual::Text(text),
        }
    }
    pub fn limit(field: &'static str, used: usize, limit: usize) -> Self {
        Self {
            field,
            actual: Actual::Limit {
                used: used as u64,
                limit: limit as u64,
            },
        }
    }
}
pub struct Observation<'a> {
    pub epoch: u64,
    pub money: f64,
    pub health: f64,
    pub collisions: u64,
    pub body: Option<&'a str>,
    pub foot: bool,
    pub sequence: Option<u64>,
    pub violation: Option<Violation<'a>>,
}
struct Text {
    bytes: [u8; 256],
    len: usize,
}
impl Text {
    fn new(s: &str) -> Self {
        let mut n = s.len().min(256);
        while !s.is_char_boundary(n) {
            n -= 1;
        }
        let mut out = Self {
            bytes: [0; 256],
            len: n,
        };
        out.bytes[..n].copy_from_slice(&s.as_bytes()[..n]);
        out
    }
    fn get(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).expect("bounded UTF8")
    }
}
enum Scalar {
    Text,
    Number(f64),
    Integer(u64),
    Bool(bool),
    Limit { used: u64, limit: u64 },
}
struct OwnedActual {
    scalar: Scalar,
    text: Text,
}
impl OwnedActual {
    fn new(v: Actual<'_>) -> Self {
        let mut text = Text::new("");
        let scalar = match v {
            Actual::Text(v) => {
                text = Text::new(v);
                Scalar::Text
            }
            Actual::Number(v) => Scalar::Number(v),
            Actual::Integer(v) => Scalar::Integer(v),
            Actual::Bool(v) => Scalar::Bool(v),
            Actual::Limit { used, limit } => Scalar::Limit { used, limit },
        };
        Self { scalar, text }
    }
    fn value(&self) -> Value {
        match &self.scalar {
            Scalar::Text => json!(self.text.get()),
            Scalar::Number(v) => {
                if v.is_finite() {
                    json!(v)
                } else {
                    json!({"nonfinite":if v.is_nan(){"NaN"}else if v.is_sign_positive(){"+Infinity"}else{"-Infinity"}})
                }
            }
            Scalar::Integer(v) => json!(v),
            Scalar::Bool(v) => json!(v),
            Scalar::Limit { used, limit } => json!({"used":used,"limit":limit}),
        }
    }
}
struct Failure {
    phase: Phase,
    attempt: u16,
    completed: u16,
    field: &'static str,
    actual: OwnedActual,
}
pub struct Guard {
    pub expected: Expected,
    pub attempts: u16,
    pub before_attempt_checks: u16,
    pub after_tick_checks: u16,
    pub completed: u16,
    pub after_refresh_checks: u16,
    pub final_status_checked: bool,
    first_sequence: Option<u64>,
    last_sequence: Option<u64>,
    failure: Option<Failure>,
    wall: Duration,
    entry_checked: bool,
}
impl Guard {
    pub fn parse(raw: Value) -> Result<Self, &'static str> {
        let r: Request =
            serde_json::from_value(raw).map_err(|_| "invalid product Foot guard schema")?;
        let e = &r.expected;
        if r.scope != SCOPE
            || e.epoch == 0
            || e.epoch > MAX_SAFE
            || e.collisions > MAX_SAFE
            || !e.money.is_finite()
            || !e.health.is_finite()
            || e.body.is_empty()
            || e.body.len() > 64
            || !e.body.is_ascii()
        {
            return Err("unsupported product Foot guard baseline");
        }
        Ok(Self {
            expected: r.expected,
            attempts: 0,
            before_attempt_checks: 0,
            after_tick_checks: 0,
            completed: 0,
            after_refresh_checks: 0,
            final_status_checked: false,
            first_sequence: None,
            last_sequence: None,
            failure: None,
            wall: Duration::ZERO,
            entry_checked: false,
        })
    }
    pub fn failed(&self) -> bool {
        self.failure.is_some()
    }
    pub fn field(&self) -> Option<&'static str> {
        self.failure.as_ref().map(|f| f.field)
    }
    pub fn attempt(&mut self) {
        self.attempts += 1;
    }
    pub fn complete(&mut self) {
        self.completed += 1;
    }
    /// Timer encloses the borrowed observation producer as well as comparison.
    pub fn observe<'a>(&mut self, phase: Phase, read: impl FnOnce() -> Observation<'a>) -> bool {
        let at = Instant::now();
        let a = read();
        match phase {
            Phase::Entry => {
                self.first_sequence = a.sequence;
                self.entry_checked = true;
            }
            Phase::BeforeAttempt => self.before_attempt_checks += 1,
            Phase::AfterTick => self.after_tick_checks += 1,
            Phase::AfterRefresh => self.after_refresh_checks += 1,
            Phase::FinalStatus => self.final_status_checked = true,
        };
        let previous = self.last_sequence;
        self.last_sequence = a.sequence;
        if self.failure.is_none() {
            let violation = if let Some(v) = a.violation {
                Some(v)
            } else if a.epoch != self.expected.epoch {
                Some(Violation {
                    field: "epoch",
                    actual: Actual::Integer(a.epoch),
                })
            } else if a.sequence.is_none() {
                Some(Violation::text("scene_sequence", "current Scene absent"))
            } else if previous.zip(a.sequence).is_some_and(|(old, new)| new < old) {
                Some(Violation {
                    field: "scene_sequence",
                    actual: Actual::Integer(a.sequence.unwrap()),
                })
            } else if !a.money.is_finite() || a.money.to_bits() != self.expected.money.to_bits() {
                Some(Violation {
                    field: "money",
                    actual: Actual::Number(a.money),
                })
            } else if !a.health.is_finite() || a.health.to_bits() != self.expected.health.to_bits()
            {
                Some(Violation {
                    field: "health",
                    actual: Actual::Number(a.health),
                })
            } else if a.collisions != self.expected.collisions {
                Some(Violation {
                    field: "collisions",
                    actual: Actual::Integer(a.collisions),
                })
            } else if a.body != Some(self.expected.body.as_str()) {
                Some(Violation::text("body", a.body.unwrap_or("<absent>")))
            } else if !a.foot {
                Some(Violation {
                    field: "ordinary_foot",
                    actual: Actual::Bool(false),
                })
            } else {
                None
            };
            if let Some(v) = violation {
                self.failure = Some(Failure {
                    phase,
                    attempt: self.attempts,
                    completed: self.completed,
                    field: v.field,
                    actual: OwnedActual::new(v.actual),
                });
            }
        }
        self.wall += at.elapsed();
        !self.failed()
    }
    pub fn receipt(&self) -> Value {
        let failure=self.failure.as_ref().map(|f|json!({"phase":f.phase.name(),"attempt":f.attempt,"completed":f.completed,"field":f.field,"actual":f.actual.value()}));
        let counts = self.after_tick_checks == self.attempts
            && self.after_refresh_checks == self.completed
            && self.before_attempt_checks >= self.attempts
            && self.before_attempt_checks <= self.attempts.saturating_add(1);
        json!({"scope":SCOPE,"expected":self.expected,"attempts":self.attempts,"before_attempt_checks":self.before_attempt_checks,"after_tick_checks":self.after_tick_checks,"completed":self.completed,"after_refresh_checks":self.after_refresh_checks,"final_status_checked":self.final_status_checked,"first_sequence":self.first_sequence,"last_sequence":self.last_sequence,"passed":self.entry_checked&&!self.failed()&&counts&&self.final_status_checked,"failure":failure,"wall_ms":self.wall.as_secs_f64()*1000.})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn raw() -> Value {
        json!({"scope":SCOPE,"expected":{"epoch":1,"money":10000.,"health":100.,"collisions":0,"body":"male-adult-04"}})
    }
    fn observation(money: f64, sequence: u64) -> Observation<'static> {
        Observation {
            epoch: 1,
            money,
            health: 100.,
            collisions: 0,
            body: Some("male-adult-04"),
            foot: true,
            sequence: Some(sequence),
            violation: None,
        }
    }
    #[test]
    fn nonfinite_actual_is_preserved_in_first_failure_without_clamping() {
        for (value, label) in [
            (f64::NAN, "NaN"),
            (f64::INFINITY, "+Infinity"),
            (f64::NEG_INFINITY, "-Infinity"),
        ] {
            let mut g = Guard::parse(raw()).unwrap();
            assert!(!g.observe(Phase::Entry, || observation(value, 1)));
            g.observe(Phase::FinalStatus, || observation(10000., 1));
            assert_eq!(g.receipt()["failure"]["actual"]["nonfinite"], label);
        }
    }
    #[test]
    fn zero_sign_and_transient_sequence_regression_remain_visible() {
        let mut r = raw();
        r["expected"]["money"] = json!(-0.0);
        let mut g = Guard::parse(r).unwrap();
        assert!(!g.observe(Phase::Entry, || observation(0.0, 10)));
        assert_eq!(g.field(), Some("money"));
        let mut g = Guard::parse(raw()).unwrap();
        g.observe(Phase::Entry, || observation(10000., 10));
        g.observe(Phase::BeforeAttempt, || observation(10000., 9));
        g.observe(Phase::FinalStatus, || observation(10000., 11));
        assert_eq!(g.field(), Some("scene_sequence"));
        assert_eq!(g.receipt()["failure"]["actual"], 9);
    }
    #[test]
    fn transient_failure_is_first_sticky_observation_not_last_sample() {
        let mut g = Guard::parse(raw()).unwrap();
        assert!(g.observe(Phase::Entry, || observation(10000., 10)));
        g.observe(Phase::BeforeAttempt, || observation(10000., 10));
        g.attempt();
        assert!(!g.observe(Phase::AfterTick, || observation(9999., 11)));
        assert!(!g.observe(Phase::FinalStatus, || observation(10000., 11)));
        let r = g.receipt();
        assert_eq!(r["failure"]["field"], "money");
        assert_eq!(r["failure"]["actual"], 9999.);
        assert_eq!(r["failure"]["phase"], "after_tick");
        assert_eq!(r["passed"], false);
    }
    #[test]
    fn malformed_baseline_and_between_command_rebasing_are_rejected() {
        for bad in [
            Value::Null,
            json!({}),
            json!({"scope":"other","expected":raw()["expected"]}),
            json!({"scope":SCOPE,"expected":{"epoch":0,"money":0,"health":0,"collisions":0,"body":"x"}}),
        ] {
            assert!(Guard::parse(bad).is_err());
        }
        let mut g = Guard::parse(raw()).unwrap();
        assert!(!g.observe(Phase::Entry, || observation(9999., 10)));
        assert_eq!(g.attempts, 0);
        assert_eq!(g.expected.money, 10000.);
    }
    #[test]
    fn complete_yield_ground_and_preparing_counts_preserve_real_attempts() {
        for hold in ["complete", "yield", "ground", "preparing"] {
            let mut g = Guard::parse(raw()).unwrap();
            g.observe(Phase::Entry, || observation(10000., 20));
            for step in 0..3 {
                g.observe(Phase::BeforeAttempt, || observation(10000., 20 + step));
                g.attempt();
                g.observe(Phase::AfterTick, || observation(10000., 21 + step));
                g.complete();
                g.observe(Phase::AfterRefresh, || observation(10000., 21 + step));
            }
            if hold == "ground" {
                g.observe(Phase::BeforeAttempt, || observation(10000., 23));
            }
            if hold == "preparing" {
                g.observe(Phase::BeforeAttempt, || observation(10000., 23));
                g.attempt();
                g.observe(Phase::AfterTick, || observation(10000., 24));
            }
            g.observe(Phase::FinalStatus, || observation(10000., 24));
            let r = g.receipt();
            assert_eq!(r["passed"], true);
            assert_eq!(r["completed"], 3);
            assert_eq!(r["attempts"], if hold == "preparing" { 4 } else { 3 });
            assert_eq!(r["first_sequence"], 20);
            assert_eq!(r["last_sequence"], 24);
            assert!(r["wall_ms"].as_f64().unwrap() >= 0.);
        }
    }
    #[test]
    fn every_scalar_resource_fault_and_post_refresh_phase_is_observed() {
        for field in [
            "epoch",
            "health",
            "collisions",
            "body",
            "foot",
            "resource",
            "fault",
        ] {
            let mut g = Guard::parse(raw()).unwrap();
            g.observe(Phase::Entry, || observation(10000., 1));
            g.observe(Phase::BeforeAttempt, || observation(10000., 1));
            g.attempt();
            g.observe(Phase::AfterTick, || observation(10000., 2));
            g.complete();
            g.observe(Phase::AfterRefresh, || {
                let mut a = observation(10000., 2);
                match field {
                    "epoch" => a.epoch = 2,
                    "health" => a.health = 99.,
                    "collisions" => a.collisions = 1,
                    "body" => a.body = Some("male-adult-07"),
                    "foot" => a.foot = false,
                    "resource" => a.violation = Some(Violation::limit("cache_cpu", 2049, 2048)),
                    _ => {
                        a.violation =
                            Some(Violation::text("physics.error", "original real failure"))
                    }
                };
                a
            });
            g.observe(Phase::FinalStatus, || observation(10000., 2));
            assert_eq!(g.receipt()["failure"]["phase"], "after_refresh");
            assert_eq!(g.receipt()["passed"], false);
        }
    }
}
