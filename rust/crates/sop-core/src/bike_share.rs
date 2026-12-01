//! Source BikeShare rental identities/billing only. Stocking, bodies, clock and
//! scene lifecycle remain actual host owners; no movement or actor is created.
use crate::pricing::{PricingPlan, rental_cost};
use std::sync::Arc;
mod stock;
pub use stock::{StockRequest, StockWorld, StockedBike, Stocking};
pub const WEEK: f64 = 7. * 86400.;
pub const MAX_RECORDS: usize = 1024;
pub const MAX_STATION_BYTES: usize = 256;
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Share {
    pub system: usize,
    pub station: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Limit,
    Stale,
    Unaffordable,
    Unready,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Rental {
    pub system: usize,
    pub from: String,
    pub to: Option<String>,
    pub since: f64,
    pub seconds: f64,
    pub paid: f64,
}
struct Active<K> {
    key: K,
    rental: Rental,
    last: f64,
    return_id: String,
    share_id: String,
}
/// A preflight is linear and tied to the exact book version/key/share/clock.
/// Drop has no monetary effect. Future done capacity and return text are ready
/// before rent can spend, so normal return never allocates.
pub struct PreparedRent<K> {
    owner: Arc<()>,
    version: u64,
    key: K,
    share: Share,
    now: f64,
    new: Option<Active<K>>,
}
pub struct Rentals<K> {
    owner: Arc<()>,
    version: u64,
    cap: usize,
    active: Vec<Active<K>>,
    done: Vec<Rental>,
}
fn clock(now: f64) -> bool {
    now.is_finite() && (0. ..WEEK).contains(&now)
}
fn text(s: &str) -> bool {
    s.len() <= MAX_STATION_BYTES
}
fn string(s: &str, capacity: usize) -> Result<String, Error> {
    if !text(s) {
        return Err(Error::Invalid);
    }
    let mut out = String::new();
    out.try_reserve_exact(capacity.max(s.len()))
        .map_err(|_| Error::Limit)?;
    if out.capacity() > capacity.max(s.len()) * 2 + 8 {
        return Err(Error::Limit);
    }
    out.push_str(s);
    Ok(out)
}
impl<K: Copy + Eq> Rentals<K> {
    pub fn new(cap: usize) -> Result<Self, Error> {
        if cap == 0 || cap > MAX_RECORDS {
            return Err(Error::Limit);
        }
        let mut active = Vec::new();
        let mut done = Vec::new();
        active.try_reserve_exact(cap).map_err(|_| Error::Limit)?;
        done.try_reserve_exact(cap).map_err(|_| Error::Limit)?;
        if active.capacity() > cap * 2 || done.capacity() > cap * 2 {
            return Err(Error::Limit);
        }
        Ok(Self {
            owner: Arc::new(()),
            version: 0,
            cap,
            active,
            done,
        })
    }
    fn next_version(&self) -> Result<u64, Error> {
        self.version.checked_add(1).ok_or(Error::Limit)
    }
    pub fn active(&self) -> impl Iterator<Item = (K, &Rental)> {
        self.active.iter().map(|a| (a.key, &a.rental))
    }
    pub fn done(&self) -> &[Rental] {
        &self.done
    }
    pub fn rental(&self, key: K) -> Option<&Rental> {
        self.active.iter().find(|a| a.key == key).map(|a| &a.rental)
    }
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.active.capacity() * std::mem::size_of::<Active<K>>()
            + self.done.capacity() * std::mem::size_of::<Rental>()
            + self
                .active
                .iter()
                .map(|a| a.rental.from.capacity() + a.return_id.capacity() + a.share_id.capacity())
                .sum::<usize>()
            + self
                .done
                .iter()
                .map(|r| r.from.capacity() + r.to.as_ref().map_or(0, String::capacity))
                .sum::<usize>()
    }
    pub fn prepare_rent(
        &self,
        key: K,
        share: &Share,
        now: f64,
        plan: Option<&PricingPlan>,
        can_afford: impl FnOnce(f64) -> bool,
    ) -> Result<PreparedRent<K>, Error> {
        self.next_version()?;
        if !clock(now) || share.system >= 16 || share.station.as_ref().is_some_and(|s| !text(s)) {
            return Err(Error::Invalid);
        }
        let new = if self.rental(key).is_some() {
            None
        } else {
            let price = rental_cost(plan, 0.).map_err(|_| Error::Invalid)?;
            if !can_afford(price) {
                return Err(Error::Unaffordable);
            }
            if self.done.len() + self.active.len() >= self.cap {
                return Err(Error::Limit);
            }
            Some(Active {
                key,
                rental: Rental {
                    system: share.system,
                    from: string(share.station.as_deref().unwrap_or(""), MAX_STATION_BYTES)?,
                    to: None,
                    since: now,
                    seconds: 0.,
                    paid: 0.,
                },
                last: now,
                return_id: string("", MAX_STATION_BYTES)?,
                share_id: string("", MAX_STATION_BYTES)?,
            })
        };
        Ok(PreparedRent {
            owner: self.owner.clone(),
            version: self.version,
            key,
            share: Share {
                system: share.system,
                station: share
                    .station
                    .as_ref()
                    .map(|s| string(s, MAX_STATION_BYTES))
                    .transpose()?,
            },
            now,
            new,
        })
    }
    /// Source rent, before the caller's separate charge(all-rentals) and actual
    /// seat handoff. Returns true only for the new rental's station-left update.
    pub fn rent(
        &mut self,
        prepared: PreparedRent<K>,
        key: K,
        share: &mut Share,
        now: f64,
    ) -> Result<bool, Error> {
        if !Arc::ptr_eq(&self.owner, &prepared.owner)
            || prepared.version != self.version
            || prepared.key != key
            || prepared.share != *share
            || prepared.now != now
        {
            return Err(Error::Stale);
        }
        let version = self.next_version()?;
        let fresh = prepared.new.is_some();
        if let Some(new) = prepared.new {
            self.active.push(new);
            share.station = None;
        }
        self.version = version;
        Ok(fresh)
    }
    fn elapsed(a: &mut Active<K>, now: f64) {
        a.rental.seconds += ((now - a.last) % WEEK + WEEK) % WEEK;
        a.last = now;
    }
    /// Source Map insertion order. `take` returns the actual Wallet.take amount;
    /// partial funds stay owed and no synthetic debt or reward is introduced.
    pub fn charge<'a>(
        &mut self,
        now: f64,
        plan: impl Fn(usize) -> Result<Option<&'a PricingPlan>, Error>,
        mut take: impl FnMut(f64) -> f64,
    ) -> Result<(), Error> {
        if !clock(now) {
            return Err(Error::Invalid);
        }
        let version = self.next_version()?;
        // Validate ALL tariff results before the first elapsed/spend mutation.
        for a in &self.active {
            let seconds = a.rental.seconds + ((now - a.last) % WEEK + WEEK) % WEEK;
            let p = plan(a.rental.system)?;
            rental_cost(p, seconds / 60.).map_err(|_| Error::Invalid)?;
        }
        self.version = version;
        for a in &mut self.active {
            Self::elapsed(a, now);
            let p = plan(a.rental.system)?;
            let due =
                rental_cost(p, a.rental.seconds / 60.).map_err(|_| Error::Invalid)? - a.rental.paid;
            if due > 0. {
                let paid = take(due);
                if !paid.is_finite() || paid < 0. || paid > due {
                    return Err(Error::Invalid);
                }
                a.rental.paid += paid;
            }
        }
        Ok(())
    }
    /// Exact Source return; no station match means still rented. The host owns
    /// its actual 200m-grid/strict25m same-system lookup and station-left update.
    pub fn leave(
        &mut self,
        key: K,
        share: &mut Share,
        now: f64,
        station: Option<&str>,
    ) -> Result<Option<usize>, Error> {
        if !clock(now) || station.is_some_and(|s| !text(s)) {
            return Err(Error::Invalid);
        }
        let Some(i) = self.active.iter().position(|a| a.key == key) else {
            return Ok(None);
        };
        if self.active[i].rental.system != share.system {
            return Err(Error::Invalid);
        }
        let Some(station) = station else {
            return Ok(None);
        };
        let version = self.next_version()?;
        let mut a = self.active.remove(i);
        Self::elapsed(&mut a, now);
        a.return_id.push_str(station);
        a.share_id.push_str(station);
        a.rental.to = Some(a.return_id);
        share.station = Some(a.share_id);
        let index = self.done.len();
        self.done.push(a.rental);
        self.version = version;
        Ok(Some(index))
    }
    /// Genuine missing/retired/burnt/too-far body witness supplied by host, never
    /// a failed lookup converted to abandonment. `fee` is the actual500/1000 tier.
    pub fn abandon(&mut self, key: K, now: f64, fee: f64) -> Result<Option<(usize, f64)>, Error> {
        if !clock(now) || !matches!(fee, 500. | 1000.) {
            return Err(Error::Invalid);
        }
        let Some(i) = self.active.iter().position(|a| a.key == key) else {
            return Ok(None);
        };
        let version = self.next_version()?;
        let mut a = self.active.remove(i);
        Self::elapsed(&mut a, now);
        let index = self.done.len();
        self.done.push(a.rental);
        self.version = version;
        Ok(Some((index, fee)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plan() -> PricingPlan {
        PricingPlan {
            price: 0.,
            segments: vec![crate::pricing::Segment {
                start: 0.,
                interval: 1.,
                rate: 1.,
                end: None,
            }],
        }
    }
    #[test]
    fn sealed_rent_partial_wallet_week_wrap_return_and_foreign_receipts() {
        let plan = plan();
        let mut b = Rentals::new(2).unwrap();
        let foreign = Rentals::new(2).unwrap();
        let mut share = Share {
            system: 1,
            station: Some("rekola1368".into()),
        };
        assert!(matches!(
            b.prepare_rent(7, &share, 1., Some(&plan), |_| false),
            Err(Error::Unaffordable)
        ));
        let stale = foreign
            .prepare_rent(7, &share, WEEK - 10., Some(&plan), |_| true)
            .unwrap();
        assert_eq!(b.rent(stale, 7, &mut share, WEEK - 10.), Err(Error::Stale));
        let p = b
            .prepare_rent(7, &share, WEEK - 10., Some(&plan), |price| price == 1.)
            .unwrap();
        assert_eq!(b.rent(p, 7, &mut share, WEEK - 10.), Ok(true));
        assert_eq!(share.station, None);
        let mut paid = 0.;
        b.charge(
            WEEK - 10.,
            |_| Ok(Some(&plan)),
            |n| {
                paid += n;
                n
            },
        )
        .unwrap();
        assert_eq!(paid, 1.);
        assert_eq!(b.leave(7, &mut share, 0., None), Ok(None));
        assert_eq!(b.active().count(), 1);
        b.charge(61., |_| Ok(Some(&plan)), |_| 0.).unwrap();
        assert_eq!(b.rental(7).unwrap().paid, 1.);
        b.charge(
            61.,
            |_| Ok(Some(&plan)),
            |n| {
                paid += n;
                n
            },
        )
        .unwrap();
        assert_eq!(paid, 2.);
        let i = b
            .leave(7, &mut share, 61., Some("rekola6013"))
            .unwrap()
            .unwrap();
        assert_eq!(b.done()[i].seconds, 71.);
        assert_eq!(share.station.as_deref(), Some("rekola6013"));
        assert_eq!(b.done()[i].paid, 2.);
        assert_eq!(b.active().count(), 0);
        let p = b
            .prepare_rent(8, &share, 62., Some(&plan), |_| true)
            .unwrap();
        b.rent(p, 8, &mut share, 62.).unwrap();
        b.abandon(8, 63., 500.).unwrap();
        assert_eq!(b.done().len(), 2);
        assert!(
            matches!(
                b.prepare_rent(9, &share, 64., Some(&plan), |_| true),
                Err(Error::Limit)
            ),
            "future completion capacity refuses BEFORE spend"
        );
    }
}
