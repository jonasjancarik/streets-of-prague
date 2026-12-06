//! Source JOBS.fetch terms and missions.ts carNear/bringCar rules. No actor,
//! vehicle, clock, Wallet or movement ownership; the shared Missions host owns
//! those. Constructed fallback requires a genuine standing-Posts provider.
use crate::{driving::Car, interaction::distance, money::js_round, taxi_mission::Error};
pub const MAX_LOOSE: usize = 1025;
pub const BRIEFING: [&str; 2] = [
    "Jarka says you drive. Good. I need a car, and the owner doesn’t need to know yet.",
    "It’s parked near {from}. Bring it to my yard at {to}. Every dent comes off your pay.",
];
#[derive(Clone, Copy, Debug)]
pub struct Terms {
    pub pay: f64,
    pub bonus: f64,
    pub pickup_limit: f64,
    pub delivery_limit: f64,
}
fn point(p: [f64; 2]) -> bool {
    p.into_iter()
        .all(|n| n.is_finite() && n.abs() <= 10_000_000.)
}
/// Uses the actual selected places. Source Picker ranges/order/RNG stay in the
/// shared planner: pickup150..600, yard500..1600 excluding the pickup name.
pub fn terms(me: [f64; 2], from: [f64; 2], to: [f64; 2]) -> Result<Terms, Error> {
    if !point(me) || !point(from) || !point(to) {
        return Err(Error::Invalid("Fetch selected coordinates"));
    }
    let d = distance(to[0] - from[0], to[1] - from[1]);
    let pay = js_round((350. + d * 1.3 / 1000. * 160.) / 10.) * 10.;
    Ok(Terms {
        pay,
        bonus: js_round(pay * 0.4 / 10.) * 10.,
        pickup_limit: js_round(120. + distance(from[0] - me[0], from[1] - me[1]) * 1.3 / 3.5),
        delivery_limit: js_round(60. + d * 1.3 / 6.),
    })
}
#[derive(Clone, Copy)]
pub struct Existing<'a, K> {
    pub key: K,
    pub car: &'a Car,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found<K> {
    pub key: K,
    pub at: [f64; 2],
}
/// Complete actual loose membership in its real insertion order, including an
/// unoccupied original Hatch. No occupied Traffic scan or admission filtering:
/// the closest source-eligible unsupported/dented body must NOT be skipped.
/// Missing terrain/loading is the native caller's explicit preflight, not None.
pub fn existing<'a, K: Copy + Eq>(
    me: [f64; 2],
    mine: Option<K>,
    spot: [f64; 2],
    cars: impl IntoIterator<Item = Existing<'a, K>>,
) -> Result<Option<Found<K>>, Error> {
    select(None, me, mine, spot, cars)
}
/// Complete authenticated Source car union; no contact/draw-room truncation.
pub fn existing_complete<'a, K: Copy + Eq>(
    scope: &crate::city_identity::SourceLooseScope,
    me: [f64; 2],
    mine: Option<K>,
    spot: [f64; 2],
    cars: impl IntoIterator<Item = Existing<'a, K>>,
) -> Result<Option<Found<K>>, Error> {
    select(Some(scope), me, mine, spot, cars)
}
fn select<'a, K: Copy + Eq>(
    scope: Option<&crate::city_identity::SourceLooseScope>,
    me: [f64; 2],
    mine: Option<K>,
    spot: [f64; 2],
    cars: impl IntoIterator<Item = Existing<'a, K>>,
) -> Result<Option<Found<K>>, Error> {
    if !point(me) || !point(spot) {
        return Err(Error::Invalid("Fetch carNear position"));
    }
    let mut best = None;
    let mut best_d = f64::INFINITY;
    let mut best_position = u64::MAX;
    for (n, item) in cars.into_iter().enumerate() {
        if n >= scope.map_or(MAX_LOOSE, |s| s.limit()) {
            return Err(Error::Limit("complete Fetch loose membership"));
        }
        let c = item.car;
        let position = if let Some(scope) = scope {
            match scope.position(c.source_loose()).map_err(|_|Error::Invalid("mission Source loose namespace"))? { Some(p)=>p, None=>continue }
        } else { 0 };
        if !point([c.x, c.y]) || !c.damage.is_finite() {
            return Err(Error::Invalid("Fetch actual loose body"));
        }
        let d = distance(c.x - spot[0], c.y - spot[1]);
        if d >= 45.
            || c.two_wheel().is_some()
            || c.burnt == Some(true)
            || mine == Some(item.key)
            || c.damage >= 30.
            || matches!(
                c.logical_key(),
                "fire" | "ambulance" | "police" | "taxi" | "bus" | "truck"
            )
            || distance(c.x - me[0], c.y - me[1]) <= 25.
        {
            continue;
        }
        if d < best_d || d == best_d && position < best_position {
            best_position = position;
            best_d = d;
            best = Some(Found {
                key: item.key,
                at: [c.x, c.y],
            });
        }
    }
    Ok(best)
}
/// Source bringCar adjusts BASE pay, before the shared timed-step bonus. Actual
/// present damage is used (not a synthetic difference or a cleared dent state).
pub fn damage_pay(base: f64, damage: f64) -> Result<f64, Error> {
    if !base.is_finite() || base < 0. || !damage.is_finite() {
        return Err(Error::Invalid("Fetch actual pay/damage"));
    }
    Ok(js_round(base * (1. - damage / 120.).clamp(0.3, 1.) / 10.) * 10.)
}
/// A delivered body stays alive; Source bringCar has no remove/end callback.
/// Missing mark lookup remains Unready at the owning native provider boundary.
pub fn delivered(car: &Car, is_current: bool, spot: [f64; 2]) -> Result<bool, Error> {
    if !point(spot) || !point([car.x, car.y]) || ![car.vx, car.vy].into_iter().all(f64::is_finite) {
        return Err(Error::Invalid("Fetch delivery body"));
    }
    Ok(is_current
        && car.burnt != Some(true)
        && distance(car.vx, car.vy) <= 1.2
        && distance(car.x - spot[0], car.y - spot[1]) <= 15.)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_parked_union_exceeds_legacy_room_and_uses_actual_append_ties() {
        let budget=crate::network::GraphBudget::new(Default::default());
        let ids=crate::city_identity::CityIds::new_with_parked_pool(&budget,1024,2416,1317).unwrap();
        let scope=ids.source_loose_scope().unwrap();
        assert_eq!(scope.limit(),2342,"Crowd is not car membership");
        let mut cars:Vec<_>=(0..1317).map(|_|Car::new(500.,0.,0.)).collect();
        cars[0].x=30.;cars[1316].x=30.;
        for car in &mut cars{car.append_source_loose(&ids).unwrap();}
        let choose=|cars:&[Car]|existing_complete(&scope,[0.,0.],None,[30.,0.],cars.iter().enumerate().rev().map(|(key,car)|Existing{key,car})).unwrap().unwrap().key;
        assert_eq!(choose(&cars),0,"storage order is not Source append order");
        assert!(matches!(existing([0.,0.],None,[30.,0.],cars.iter().enumerate().map(|(key,car)|Existing{key,car})),Err(Error::Limit(_))));
        let before=serde_json::to_value(&cars[0]).unwrap();
        cars[0].remove_source_loose();
        assert_eq!(choose(&cars),1316,"actual take removes Source membership");
        cars[0].reappend_source_loose().unwrap();
        assert_eq!(choose(&cars),1316,"actual exit appends after the old peer");
        assert_eq!(serde_json::to_value(&cars[0]).unwrap(),before,"Source saves omit transient membership");
        let fire=crate::fire_mission::existing_complete(&scope,[0.,0.],None,[30.,0.],|_|false,cars.iter().enumerate().map(|(key,car)|Existing{key,car})).unwrap();
        assert!(fire.is_none(),"Fire retains genuine >35m player exclusion");
        let fire=crate::fire_mission::existing_complete(&scope,[-10.,0.],None,[30.,0.],|_|false,cars.iter().enumerate().map(|(key,car)|Existing{key,car})).unwrap().unwrap();
        assert_eq!(fire.key,1316);
        let foreign=crate::city_identity::CityIds::new(&budget,1).unwrap().source_loose_scope().unwrap();
        assert!(existing_complete(&foreign,[0.,0.],None,[30.,0.],[Existing{key:0,car:&cars[0]}]).is_err());
    }
    #[test]
    fn original_hatch_reuse_is_source_nearest_stable_and_never_admission_filtered() {
        let mut a = Car::new(0., 0., 0.);
        let mut b = Car::new(0., 0., 0.);
        a.x = 30.;
        b.x = 30.;
        let items = [
            Existing { key: 2u64, car: &a },
            Existing { key: 3, car: &b },
        ];
        assert_eq!(
            existing([0., 0.], None, [30., 0.], items)
                .unwrap()
                .unwrap()
                .key,
            2
        );
        assert_eq!(
            existing([0., 0.], Some(2), [30., 0.], items)
                .unwrap()
                .unwrap()
                .key,
            3
        );
        assert!(
            existing([5., 0.], None, [30., 0.], items)
                .unwrap()
                .is_none(),
            "strict >25m player exclusion"
        );
        a.damage = 29.99;
        assert_eq!(
            existing([0., 0.], None, [30., 0.], [Existing { key: 2, car: &a }])
                .unwrap()
                .unwrap()
                .key,
            2,
            "unprepared paint/dents are not a carNear filter"
        );
        a.damage = 30.;
        assert!(
            existing([0., 0.], None, [30., 0.], [Existing { key: 2, car: &a }])
                .unwrap()
                .is_none()
        );
        assert!(
            existing([0., 0.], None, [75., 0.], [Existing { key: 3, car: &b }])
                .unwrap()
                .is_none(),
            "strict45m parked radius"
        );
        assert!(matches!(
            existing(
                [0., 0.],
                None,
                [30., 0.],
                std::iter::repeat_n(Existing { key: 3, car: &b }, MAX_LOOSE + 1)
            ),
            Err(Error::Limit(_))
        ));
    }
    #[test]
    fn exact_terms_damage_floor_stop_and_same_body_delivery_do_not_mutate_car() {
        let t = terms([0., 0.], [300., 0.], [1300., 0.]).unwrap();
        assert_eq!(
            (t.pay, t.bonus, t.pickup_limit, t.delivery_limit),
            (560., 220., 231., 277.)
        );
        assert_eq!(damage_pay(t.pay, 0.).unwrap(), 560.);
        assert_eq!(damage_pay(t.pay, 60.).unwrap(), 280.);
        assert_eq!(damage_pay(t.pay, 120.).unwrap(), 170.);
        let mut car = Car::new(14., 0., 0.);
        car.vx = 1.2;
        let before = serde_json::to_value(&car).unwrap();
        assert!(delivered(&car, true, [0., 0.]).unwrap());
        assert_eq!(before, serde_json::to_value(&car).unwrap());
        assert!(!delivered(&car, false, [0., 0.]).unwrap());
        car.x = 15.01;
        assert!(!delivered(&car, true, [0., 0.]).unwrap());
        car.x = 15.;
        car.vx = 1.20001;
        assert!(!delivered(&car, true, [0., 0.]).unwrap());
        car.vx = 0.;
        car.burnt = Some(true);
        assert!(!delivered(&car, true, [0., 0.]).unwrap());
        assert!(terms([f64::NAN, 0.], [0., 0.], [1., 0.]).is_err());
    }
}
