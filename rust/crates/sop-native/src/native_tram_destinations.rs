//! Future alightings on the current line 9 working. Identities still belong
//! to the city. Only an actual transfer at a portal creates an entry here.
use sop_core::trams::line9::COUNT;

pub(super) struct Destinations {
    // At most the design load (200) can be assigned to any one call.
    due: [u8; COUNT],
    here: Option<usize>,
    draw: f64,
}

impl Default for Destinations {
    fn default() -> Self {
        Self {
            due: [0; COUNT],
            here: None,
            draw: 0.,
        }
    }
}

impl Destinations {
    /// Serve any missed calls at the next open platform. Keep each rider
    /// on the books until the crowd has published their actual alighting.
    pub fn arrive(&mut self, here: Option<usize>, draw: f64) -> Option<usize> {
        self.draw = draw;
        self.here = here;
        let Some(at) = here else {
            self.due.fill(0);
            return None;
        };
        Some(self.due[..=at].iter().map(|&n| usize::from(n)).sum())
    }

    pub fn aboard(&self) -> Option<usize> {
        self.here
            .map(|_| self.due.iter().map(|&n| usize::from(n)).sum())
    }

    pub fn alight(&mut self) -> bool {
        let Some(at) = self.here else {
            return true;
        };
        let Some(n) = self.due[..=at].iter_mut().find(|n| **n > 0) else {
            return false;
        };
        *n -= 1;
        true
    }

    pub fn board(&mut self) {
        let Some(at) = self.here else {
            return;
        };
        // A gameplay distribution, not observed origin-destination data.
        // Favour shorter trips but allow through passengers. Stratify a
        // group using the platform's existing random draw, with no extra
        // calls into the shared traffic or pedestrian random stream.
        let remaining = COUNT - 1 - at;
        debug_assert!(remaining > 0);
        let destination = at + 1 + (self.draw * self.draw * remaining as f64) as usize;
        self.due[destination] += 1;
        self.draw = (self.draw + 0.618_033_988_749_894_9).fract();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn riders_do_not_disappear_when_the_next_call_is_skipped() {
        let mut d = Destinations::default();
        assert_eq!(d.arrive(Some(0), 0.), Some(0));
        for _ in 0..200 {
            d.board();
        }
        assert_eq!(d.aboard(), Some(200));
        let one = d.arrive(Some(1), 0.).unwrap();
        assert!((1..100).contains(&one));
        let both = d.arrive(Some(2), 0.).unwrap();
        assert!(both > one);
        assert!(d.alight());
        assert_eq!(d.arrive(Some(2), 0.), Some(both - 1));
        for _ in 1..both {
            assert!(d.alight());
        }
        assert!(!d.alight());
        assert_eq!(d.aboard(), Some(200 - both));
        assert_eq!(d.arrive(Some(COUNT - 1), 0.), Some(200 - both));
        while d.alight() {}
        assert_eq!(d.aboard(), Some(0));
    }

    #[test]
    fn consecutive_same_name_platforms_are_distinct_destinations() {
        for first in [7, 29] {
            let mut d = Destinations::default();
            d.arrive(Some(first - 1), 0.);
            d.board();
            assert_eq!(d.arrive(Some(first), 0.), Some(1));
            assert!(d.alight());
            d.board();
            assert_eq!(d.arrive(Some(first), 0.), Some(0));
            assert_eq!(d.arrive(Some(first + 1), 0.), Some(1));
            assert!(d.alight());
        }
    }

    #[test]
    fn every_origin_can_reach_terminus_and_unbooked_relief_keeps_its_own_policy() {
        let mut d = Destinations::default();
        for stop in 0..COUNT - 1 {
            assert_eq!(d.arrive(Some(stop), 0.999_999), Some(0));
            d.board();
        }
        assert_eq!(d.arrive(Some(COUNT - 1), 0.), Some(COUNT - 1));
        assert_eq!(d.arrive(None, 0.), None);
        d.board();
        assert_eq!(d.aboard(), None);
        assert!(d.alight());
        assert_eq!(d.arrive(Some(0), 0.), Some(0));
    }
}
