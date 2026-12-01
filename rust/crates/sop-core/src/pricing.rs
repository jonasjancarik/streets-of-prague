//! Actual src/pricing.ts. This computes a tariff, never spends money.
use crate::money::js_round;

#[derive(Clone, Debug, PartialEq)]
pub struct PricingPlan {
    pub price: f64,
    pub segments: Vec<Segment>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub start: f64,
    pub interval: f64,
    pub rate: f64,
    pub end: Option<f64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Invalid;
fn nonnegative(v: f64) -> bool {
    v.is_finite() && v >= 0.
}
pub fn rental_cost(plan: Option<&PricingPlan>, minutes: f64) -> Result<f64, Invalid> {
    let Some(plan) = plan else { return Ok(0.) };
    if !nonnegative(plan.price)
        || !nonnegative(minutes)
        || plan.segments.iter().any(|s| {
            !nonnegative(s.start)
                || !nonnegative(s.interval)
                || !nonnegative(s.rate)
                || s.end.is_some_and(|end| !nonnegative(end) || end < s.start)
        })
    {
        return Err(Invalid);
    }
    let mut sum = plan.price;
    for (i, s) in plan.segments.iter().enumerate() {
        if i > 0 && minutes <= s.start {
            continue;
        }
        sum += if s.interval > 0. {
            s.rate
                * ((minutes.min(s.end.unwrap_or(f64::INFINITY)) - s.start) / s.interval)
                    .ceil()
                    .max(1.)
        } else {
            s.rate
        };
    }
    sum.is_finite().then(|| js_round(sum)).ok_or(Invalid)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_begun_interval_strict_later_segment_and_invalid_tariffs() {
        let mut p = PricingPlan {
            price: 0.,
            segments: vec![
                Segment {
                    start: 0.,
                    interval: 30.,
                    rate: 39.,
                    end: Some(360.),
                },
                Segment {
                    start: 360.,
                    interval: 0.,
                    rate: 32.,
                    end: Some(1440.),
                },
            ],
        };
        for (minutes, price) in [
            (0., 39.),
            (30., 39.),
            (30.0001, 78.),
            (360., 468.),
            (360.0001, 500.),
            (1440., 500.),
        ] {
            assert_eq!(rental_cost(Some(&p), minutes), Ok(price));
        }
        assert_eq!(
            rental_cost(None, f64::NAN),
            Ok(0.),
            "Source undefined plan returns before validation"
        );
        assert!(rental_cost(Some(&p), -1.).is_err());
        p.segments[0].end = Some(-1.);
        assert!(rental_cost(Some(&p), 0.).is_err());
        p.segments.clear();
        p.price = 0.5;
        assert_eq!(rental_cost(Some(&p), 0.), Ok(1.));
        p.price = f64::INFINITY;
        assert!(rental_cost(Some(&p), 0.).is_err());
    }
}
