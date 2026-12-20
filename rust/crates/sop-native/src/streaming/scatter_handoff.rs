use std::time::{Duration, Instant};

/// A single, non-renewing opportunity for simulation to submit its next
/// choice. Only arm on the actual pending -> satisfied transition.
#[derive(Default)]
pub(super) struct Handoff(Option<Instant>);

impl Handoff {
    pub(super) fn hold(&mut self, now: Instant, settled: bool, eligible: bool) -> bool {
        if !eligible {
            self.0 = None;
            return false;
        }
        if settled {
            self.0 = Some(now);
        }
        self.0.is_some_and(|start| now.duration_since(start) < Duration::from_millis(150))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_without_refresh() {
        let t = Instant::now();
        let mut h = Handoff::default();
        assert!(!h.hold(t, false, true));
        assert!(h.hold(t, true, true));
        assert!(h.hold(t + Duration::from_millis(149), false, true));
        assert!(!h.hold(t + Duration::from_millis(150), false, true));
    }

    #[test]
    fn lost_eligibility_cancels_until_next_transition() {
        let t = Instant::now();
        let mut h = Handoff::default();
        assert!(h.hold(t, true, true));
        assert!(!h.hold(t, false, false));
        assert!(!h.hold(t, false, true));
        assert!(!h.hold(t, true, false));
        assert!(!h.hold(t, false, true));
        assert!(h.hold(t, true, true));
    }
}
