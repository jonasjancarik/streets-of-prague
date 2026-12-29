//! One consist, from the relief to the handback. The platform simulation
//! owns identities. The controller needs just a count and a consistent mass.
use super::Controller;

const EMPTY_KG: u16 = 43_800;
const FULL_KG: u16 = 58_800;
const PLACES: u8 = 61 + 139;
const PERSON_KG: u16 = (FULL_KG - EMPTY_KG) / PLACES as u16;

#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(into = "Reading")]
pub struct Load {
    aboard: u8,
    peak: u8,
    // At most 38 inventories of 200 on a working. Count successful
    // transfers here, including when a new rider replaces an alighter
    // in the same tick and the total load does not change.
    boarded: u16,
}

impl Default for Load {
    fn default() -> Self {
        // AI services do not carry a manifest. Preserve the familiar
        // 48 t estimate once at relief, then count actual transfers.
        Self::initial(56)
    }
}

impl Load {
    /// A newly rostered tram starts at its first boarding platform.
    pub(in crate::trams) fn empty() -> Self {
        Self::initial(0)
    }
    fn initial(aboard: u8) -> Self {
        Self {
            aboard,
            peak: aboard,
            boarded: 0,
        }
    }
    pub(in crate::trams) fn totals(self) -> (u16, u8, u8) {
        (self.boarded, self.peak, self.aboard)
    }
    pub fn aboard(self) -> usize {
        usize::from(self.aboard)
    }
    pub fn free(self) -> usize {
        usize::from(PLACES - self.aboard)
    }
    #[must_use]
    pub fn board(&mut self) -> bool {
        if self.aboard == PLACES {
            return false;
        }
        self.aboard += 1;
        self.peak = self.peak.max(self.aboard);
        self.boarded = self.boarded.saturating_add(1);
        true
    }
    #[must_use]
    pub fn alight(&mut self) -> bool {
        if self.aboard == 0 {
            return false;
        }
        self.aboard -= 1;
        true
    }
    fn kg(self) -> u16 {
        EMPTY_KG + u16::from(self.aboard) * PERSON_KG
    }
}

#[derive(serde::Serialize)]
struct Reading {
    aboard: u8,
    mass_kg: u16,
}

impl From<Load> for Reading {
    fn from(load: Load) -> Self {
        Self {
            aboard: load.aboard,
            mass_kg: load.kg(),
        }
    }
}

impl Controller {
    pub(super) fn mass(&self) -> f64 {
        f64::from(self.load.kg())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_transfers_survive_parking_at_each_door_cycle() {
        let mut c = Controller::default();
        assert_eq!(c.mass(), 48_000.);
        for n in (1..=56).rev() {
            assert_eq!(c.load.aboard(), n);
            assert!(c.load.alight());
            c.park_tick(1. / 60., 0.);
        }
        assert!(!c.load.alight());
        assert_eq!(c.mass(), 43_800.);
        for n in 0..200 {
            assert_eq!(c.load.free(), 200 - n);
            assert!(c.load.board());
            c.park_tick(1. / 60., 0.);
            assert_eq!(c.mass(), 43_800. + (n + 1) as f64 * 75.);
        }
        assert!(!c.load.board());
        assert_eq!(c.load.totals(), (200, 200, 200));
        assert!(c.load.alight());
        assert!(c.load.board());
        assert_eq!(c.load.totals(), (201, 200, 200));
        assert_eq!(c.mass(), 58_800.);
    }

    #[test]
    fn loading_reduces_acceleration_and_lengthens_a_dry_stop() {
        let run = |load| {
            let mut c = Controller {
                load,
                ..Controller::default()
            };
            let mut v = 0.;
            for _ in 0..180 {
                v = c.step(v, 1. / 60., 1., false);
            }
            c.park();
            let mut braking = 10.;
            let mut distance = 0.;
            for _ in 0..1000 {
                braking = c.step(braking, 1. / 60., -1., false);
                distance += braking / 60.;
                if braking == 0. {
                    break;
                }
            }
            assert_eq!(braking, 0.);
            (v, distance)
        };
        let empty = run(Load::empty());
        let full = run(Load::initial(PLACES));
        assert!(empty.0 > full.0 * 1.3);
        assert!(empty.1 * 1.25 < full.1);
    }
}
