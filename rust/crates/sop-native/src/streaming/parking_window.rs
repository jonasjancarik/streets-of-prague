//! Driving-only parking scheduling trials. All real funding, job limits and
//! publication still belong to the normal cache and Source worker pool.
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub(super) fn share_enabled() -> bool {
    static ENABLE: OnceLock<bool> = OnceLock::new();
    *ENABLE.get_or_init(|| std::env::var("SOP_PARKING_SHARE").as_deref() == Ok("1"))
}

pub(super) fn gap_enabled() -> bool {
    static ENABLE: OnceLock<bool> = OnceLock::new();
    *ENABLE.get_or_init(|| std::env::var("SOP_PARKING_GAP").as_deref() == Ok("1"))
}

#[derive(Default)]
pub(super) struct Window {
    last: Option<(Instant, [i32; 2])>,
}

impl Window {
    pub(super) fn granted(&mut self, now: Instant, tile: [i32; 2]) {
        self.last = Some((now, tile));
    }
    // A view change often publishes several parking homes a few frames apart.
    // Yield at most one companion dispatch per grant, only near that change.
    pub(super) fn take(&mut self, now: Instant, a: [i32; 2], b: [i32; 2]) -> bool {
        let Some((at, home)) = self.last else {
            return false;
        };
        if now.saturating_duration_since(at) > Duration::from_secs(1) {
            self.last = None;
            return false;
        }
        if [a, b]
            .into_iter()
            .any(|id| (0..2).any(|axis| home[axis].abs_diff(id[axis]) > 2))
        {
            return false;
        }
        self.last = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_pair_per_grant() {
        let mut w = Window::default();
        let now = Instant::now();
        let a = [67, 50];
        let b = [69, 50];
        assert!(!w.take(now, a, b));
        w.granted(now, [67, 51]);
        assert!(w.take(now + Duration::from_millis(740), a, b));
        assert!(!w.take(now + Duration::from_millis(750), a, b));
    }
    #[test]
    fn unrelated_home_and_expiration() {
        let mut w = Window::default();
        let now = Instant::now();
        w.granted(now, [67, 51]);
        assert!(!w.take(now, [67, 50], [70, 50]));
        assert!(!w.take(now, [i32::MIN, 50], [67, 50]));
        assert!(!w.take(now + Duration::from_millis(1001), [67, 50], [69, 50]));
        assert!(w.last.is_none());
    }
}
