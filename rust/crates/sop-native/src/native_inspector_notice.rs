//! The decision panel is interactive. The last call or fine in an update
//! replaces any earlier banner, even when the inspector has already left.
use sop_app::persistence::preferences::Lang;
use sop_core::inspector::{Phase, State, Where};
use std::fmt::Write;

#[derive(Default, Debug, PartialEq)]
pub enum Notice {
    #[default]
    None,
    Called,
    Fined(f64),
}

impl Notice {
    pub fn called(&mut self) {
        *self = Self::Called;
    }
    pub fn fined(&mut self, paid: f64) {
        *self = Self::Fined(paid);
    }
    pub fn rows(
        &self,
        rows: &mut [String; 4],
        core: &State,
        language: Lang,
        balance: f64,
        touch: bool,
    ) -> bool {
        let deciding = core.phase == Phase::Decide;
        // The on-board HUD owns both payment and the actual alighting key.
        // The street check at a Metro exit instead reacts to walking away.
        if !deciding || core.place != Where::Street {
            return false;
        }
        let cs = language == Lang::Cs;
        for row in rows.iter_mut() {
            row.clear();
        }

        rows[0].push_str(if cs { "Revize!" } else { "Ticket inspection!" });
        let action = if cs {
            "zaplatit pokutu"
        } else {
            "pay the fine"
        };
        let key = if touch { "" } else { "B " };
        let _ = write!(
            rows[1],
            "{key}{action} ({})",
            sop_core::money::kc(sop_core::money::FINE, cs)
        );
        let walk = if cs {
            "Odejít a utéct"
        } else {
            "Walk away to run"
        };
        let _ = write!(rows[2], "{walk}   {} s", core.left.ceil().max(0.));
        let label = if cs { "Peníze" } else { "Money" };
        let _ = write!(rows[3], "{label} {}", sop_core::money::kc(balance, cs));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::money::{FINE, Wallet};

    #[test]
    fn street_panel_yields_to_the_actual_passenger_controls() {
        let mut core = State::default();
        let mut notice = Notice::default();
        let mut rows = Default::default();
        notice.called();
        for place in [Where::Tram, Where::Ferry, Where::Funicular] {
            core.start(place, [1., 2.]).unwrap();
            assert!(!notice.rows(&mut rows, &core, Lang::En, 500., false));
        }
        core.start(Where::Street, [1., 2.]).unwrap();
        assert!(notice.rows(&mut rows, &core, Lang::Cs, 500., false));
        assert_eq!(rows[1], "B zaplatit pokutu (1 200 Kč)");
        assert_eq!(rows[2], "Odejít a utéct   5 s");
        assert!(notice.rows(&mut rows, &core, Lang::Cs, 500., true));
        assert_eq!(rows[1], "zaplatit pokutu (1 200 Kč)");
        assert_eq!(rows[2], "Odejít a utéct   5 s");
    }

    #[test]
    fn only_a_live_street_decision_claims_the_panel() {
        let mut core = State::default();
        core.called = true;
        core.owed = sop_core::money::FINE_LATE;
        let mut notice = Notice::default();
        let mut rows = Default::default();
        notice.called();
        assert!(!notice.rows(&mut rows, &core, Lang::En, 5000., false));
        assert_eq!(core.owed, sop_core::money::FINE_LATE);
        let mut wallet = Wallet::default();
        notice.fined(wallet.take(FINE, "fine"));
        assert!(!notice.rows(&mut rows, &core, Lang::Cs, wallet.balance, false));
        assert_eq!(notice, Notice::Fined(FINE));
    }
}
