//! Inspector messages belong to the event that produced them, even if the
//! inspector has already left or the wallet has since recorded another debit.
use sop_app::persistence::preferences::Lang;
use sop_core::inspector::{Phase, State, Where};
use std::fmt::Write;

#[derive(Default)]
pub struct Notice {
    left: f64,
    paid: Option<f64>,
}

impl Notice {
    pub fn called(&mut self) {
        self.left = 2.6;
        self.paid = None;
    }

    pub fn fined(&mut self, paid: f64) {
        self.left = 3.5;
        self.paid = Some(paid);
    }

    pub fn advance(&mut self, dt: f64) {
        self.left = (self.left - dt).max(0.);
    }

    pub fn rows(&self, rows: &mut [String; 4], core: &State, language: Lang, balance: f64, touch: bool) -> bool {
        let deciding = core.phase == Phase::Decide;
        // The on-board HUD owns both payment and the actual alighting key.
        // The street check at a Metro exit instead reacts to walking away.
        if deciding && core.place != Where::Street || !deciding && self.left <= 0. {
            return false;
        }
        let cs = language == Lang::Cs;
        for row in rows.iter_mut() {
            row.clear();
        }
        if deciding {
            rows[0].push_str(if cs { "Revize!" } else { "Ticket inspection!" });
            let action = if cs {
                "zaplatit pokutu"
            } else {
                "pay the fine"
            };
            let key = if touch { "" } else { "B " };
            let _ = write!(rows[1], "{key}{action} ({})", sop_core::money::kc(sop_core::money::FINE,cs));
            let walk = if cs {
                "Odejít a utéct"
            } else {
                "Walk away to run"
            };
            let _ = write!(rows[2], "{walk}   {} s", core.left.ceil().max(0.));
        } else if let Some(paid) = self.paid {
            if paid < sop_core::money::FINE {
                rows[0].push_str(if cs {
                    "Revize bez jízdenky"
                } else {
                    "Ticket inspection! You had no ticket"
                });
                rows[1].push_str(if cs {
                    "Revizor si vzal všechno, co ti zbylo"
                } else {
                    "They took all your money"
                });
            } else {
                rows[0].push_str(if cs { "Revize!" } else { "Ticket inspection!" });
                rows[1].push_str(if cs {
                    "Pokuta za jízdu bez jízdenky"
                } else {
                    "Fine for riding without a ticket"
                });
            }
            let _ = write!(rows[2], "{}",sop_core::money::kc(paid,cs));
        } else {
            rows[0].push_str(if cs {
                "Revizor zavolal policii"
            } else {
                "The inspector called the police"
            });
            if core.owed > 0. {
                let label = if cs { "Dlužná pokuta" } else { "Fine owed" };
                let _ = write!(rows[1], "{label} {}", sop_core::money::kc(core.owed,cs));
            }
        }
        let label = if cs { "Peníze" } else { "Money" };
        let _ = write!(rows[3], "{label} {}",sop_core::money::kc(balance,cs));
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
    fn call_expires_without_discarding_debt_or_replaying_a_fine() {
        let mut core = State::default();
        core.called = true;
        core.owed = sop_core::money::FINE_LATE;
        let mut notice = Notice::default();
        let mut rows = Default::default();
        notice.called();
        notice.advance(2.59);
        assert!(notice.rows(&mut rows, &core, Lang::En, 5000., false));
        assert_eq!(rows[1], "Fine owed 1,500 Kč");
        notice.advance(0.02);
        assert!(!notice.rows(&mut rows, &core, Lang::En, 5000., false));
        assert_eq!(core.owed, sop_core::money::FINE_LATE);
        let mut wallet = Wallet::default();
        notice.fined(wallet.take(FINE, "fine"));
        notice.advance(3.1);
        wallet.update(3.1);
        assert!(notice.rows(&mut rows, &core, Lang::Cs, wallet.balance, false));
        assert_eq!(rows[2], "1 200 Kč");
        notice.advance(0.41);
        wallet.take(FINE, "other");
        assert!(!notice.rows(&mut rows, &core, Lang::Cs, wallet.balance, false));
    }

    #[test]
    fn zero_balance_is_still_a_real_fine_and_supersedes_the_call() {
        let mut notice = Notice::default();
        let mut rows = Default::default();
        notice.called();
        notice.fined(0.);
        notice.advance(0.);
        assert!(notice.rows(&mut rows, &State::default(), Lang::En, 0., false));
        assert_eq!(rows[1], "They took all your money");
        assert_eq!(rows[2], "0 Kč");
        notice.advance(3.5);
        assert!(!notice.rows(&mut rows, &State::default(), Lang::En, 0., false));
    }
}
