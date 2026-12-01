//! Source JOBS.tour planning only. Shared Missions remains the run/Wallet owner.
use crate::{
    interaction::distance,
    money::js_round,
    taxi_mission::{Error, Host, MAX_WORK, Place, Places, Selected, select},
};
use std::{mem::size_of, sync::Arc};
pub const MAX_SIGHTS: usize = 13;
pub const SIGHT_COUNT: usize = 3;
pub const STEP_COUNT: usize = 5;
pub const BRIEFING: [&str; 2] = [
    "Tourists. They pay in euros and they want to see everything without getting out.",
    "Pick them up at {from}, drive past {a}, {b} and {c}, and bring them back. Slowly past the sights, if you can.",
];
#[derive(Clone, Copy, Debug)]
pub enum Step<'a> {
    Pickup(&'a Place),
    Pass { ordinal: usize, place: &'a Place },
    Dropoff(&'a Place),
}
/// Genuine Source pickup + ordered nearest-first three-sight round. Names and
/// points remain attached to their complete cold catalogues, not invented pins.
#[derive(Debug)]
pub struct TourPlan {
    pickup: Selected,
    catalogue: Arc<Places>,
    selected: [usize; SIGHT_COUNT],
    pub pay: f64,
    pub bonus: f64,
    pub pickup_limit: f64,
    pub return_limit: f64,
    pub distance: f64,
}
impl TourPlan {
    pub fn from(&self) -> &Place {
        self.pickup.get()
    }
    pub fn sights(&self) -> [&Place; SIGHT_COUNT] {
        self.selected.map(|i| &self.catalogue.items()[i])
    }
    pub fn step(&self, index: usize) -> Option<Step<'_>> {
        match index {
            0 => Some(Step::Pickup(self.from())),
            1..=SIGHT_COUNT => Some(Step::Pass {
                ordinal: index,
                place: self.sights()[index - 1],
            }),
            4 => Some(Step::Dropoff(self.from())),
            _ => None,
        }
    }
    pub fn retained_bytes(&self) -> usize {
        size_of::<Self>() + self.pickup.places_bytes() + self.catalogue.retained_bytes()
    }
}
fn apart(a: &Place, b: &Place) -> f64 {
    distance(a.x - b.x, a.y - b.y)
}
fn allow(d: f64, slack: f64) -> f64 {
    js_round(slack + d * 1.3 / 5.)
}
/// Exact Source round order and tie policy; at most 13 complete actual sights.
/// The pickup's existing Picker draw occurs before evaluating sight sufficiency.
pub fn plan<K: Copy + Eq, H: Host<K>>(
    me: [f64; 2],
    host: &mut H,
    sights: Arc<Places>,
) -> Result<Option<TourPlan>, Error> {
    if !me
        .into_iter()
        .all(|v| v.is_finite() && v.abs() <= 10_000_000.)
    {
        return Err(Error::Invalid("Tour actual player position"));
    }
    if sights.items().len() > MAX_SIGHTS {
        return Err(Error::Limit("complete Tour sights"));
    }
    let mut work = 0;
    let Some(pickup) = select(host, me, 100., 450., None, &mut work)? else {
        return Ok(None);
    };
    let from = pickup.get();
    let mut selected = [usize::MAX; SIGHT_COUNT];
    let mut at = from;
    for slot in 0..SIGHT_COUNT {
        let mut best = None;
        let mut best_d = f64::INFINITY;
        for (i, p) in sights.items().iter().enumerate() {
            work += 1;
            if work > MAX_WORK {
                return Err(Error::Limit("Tour planning work"));
            }
            let home = apart(p, from);
            if home >= 2600. || home <= 150. || selected[..slot].contains(&i) {
                continue;
            }
            let d = apart(p, at);
            if d > 250. && d < best_d {
                best = Some(i);
                best_d = d;
            }
        }
        let Some(next) = best else { return Ok(None) };
        selected[slot] = next;
        at = &sights.items()[next];
    }
    let mut d = 0.;
    at = from;
    for i in selected {
        let next = &sights.items()[i];
        d += apart(at, next);
        at = next;
    }
    d += apart(at, from);
    let pickup_limit = allow(distance(me[0] - from.x, me[1] - from.y), 90.);
    let return_limit = allow(d, 180.);
    Ok(Some(TourPlan {
        pickup,
        catalogue: sights,
        selected,
        pay: 500. + 150. * SIGHT_COUNT as f64,
        bonus: 200.,
        pickup_limit,
        return_limit,
        distance: d,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        money::{MoneyEvent, Wallet},
        taxi_mission::{Outcome, PassengerStep, Plan, Progress},
    };
    struct Input {
        places: Arc<Places>,
        draws: usize,
    }
    impl Host<u64> for Input {
        type Dialog = ();
        fn places(&mut self) -> Result<Arc<Places>, Error> {
            Ok(self.places.clone())
        }
        fn rng(&mut self) -> Result<f64, Error> {
            self.draws += 1;
            Ok(0.5)
        }
        fn preflight_accept(&mut self, _: &Plan, _: bool) -> Result<(), Error> {
            panic!("planning cannot admit")
        }
        fn cargo_burnt(&mut self, _: u64) -> Result<bool, Error> {
            panic!("planning cannot read cargo")
        }
        fn begin_dialog(&mut self, _: u64, _: &Plan, _: &[&str]) -> Result<(), Error> {
            panic!("planning cannot open dialog")
        }
        fn dialog_finished(&mut self, _: &()) -> Result<bool, Error> {
            unreachable!()
        }
        fn end_dialog(&mut self, _: ()) -> Result<(), Error> {
            unreachable!()
        }
        fn passenger_tick(
            &mut self,
            _: u64,
            _: PassengerStep,
            _: &Plan,
            _: Option<u64>,
            _: f64,
        ) -> Result<Outcome<u64>, Error> {
            panic!("planning cannot move people")
        }
        fn passenger_end(&mut self, _: u64, _: PassengerStep) -> Result<(), Error> {
            unreachable!()
        }
        fn on_earn(&mut self, _: &Wallet, _: MoneyEvent<'_>, _: Progress) {
            panic!("planning cannot pay")
        }
    }
    fn points(items: &[(&str, f64, f64)]) -> Arc<Places> {
        Places::new(
            items
                .iter()
                .map(|&(name, x, y)| Place {
                    name: name.into(),
                    x,
                    y,
                })
                .collect(),
        )
        .unwrap()
    }
    fn input() -> Input {
        Input {
            places: points(&[("pickup", 200., 0.)]),
            draws: 0,
        }
    }
    #[test]
    fn source_round_ties_targets_rates_and_pick_draw_order() {
        let mut host = input();
        let sights = points(&[("first", 500., 0.), ("tie", 200., 300.), ("next", 800., 0.)]);
        let p = plan([0., 0.], &mut host, sights).unwrap().unwrap();
        assert_eq!(
            host.draws, 1,
            "even a one-place Source ring spends its real draw"
        );
        assert_eq!(
            p.sights().map(|p| p.name.as_str()),
            ["first", "next", "tie"]
        );
        assert_eq!((p.pay, p.bonus, p.pickup_limit), (950., 200., 142.));
        assert_eq!(p.return_limit, js_round(180. + p.distance * 1.3 / 5.));
        assert!(matches!(p.step(0), Some(Step::Pickup(_))));
        assert!(matches!(p.step(1), Some(Step::Pass { ordinal: 1, .. })));
        assert!(matches!(p.step(3), Some(Step::Pass { ordinal: 3, .. })));
        assert!(matches!(p.step(4),Some(Step::Dropoff(at)) if std::ptr::eq(at,p.from())));
        assert!(p.step(5).is_none());
    }
    #[test]
    fn incomplete_round_is_genuine_null_after_actual_pick_not_reroll() {
        let mut host = input();
        let sights = points(&[
            ("strict150", 350., 0.),
            ("strict2600", 2800., 0.),
            ("one", 500., 0.),
            ("two", 800., 0.),
        ]);
        assert!(plan([0., 0.], &mut host, sights).unwrap().is_none());
        assert_eq!(host.draws, 1);
        let excess = points(
            &(0..14)
                .map(|i| ("extra", i as f64 * 300., 0.))
                .collect::<Vec<_>>(),
        );
        assert!(matches!(
            plan([0., 0.], &mut host, excess),
            Err(Error::Limit(_))
        ));
        assert_eq!(
            host.draws, 1,
            "whole unsupported catalogue refuses before RNG"
        );
    }
}
