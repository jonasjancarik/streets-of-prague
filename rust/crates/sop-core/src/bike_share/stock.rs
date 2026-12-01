//! Actual BikeShare.stock, using the existing Car and caller's real queries.
use super::{Error, MAX_STATION_BYTES, Share};
use crate::{driving::Car, two_wheel::Kind};
pub trait StockWorld {
    fn free(&mut self, x: f64, y: f64) -> Result<bool, Error>;
    fn on_road(&mut self, x: f64, y: f64) -> Result<bool, Error>;
    fn stand_at(&mut self, x: f64, y: f64) -> Result<[f64; 2], Error>;
    /// Ordered actual walkNear(40), sample every2m; genuinely empty returns0.
    fn nearest_heading(&mut self, x: f64, y: f64) -> Result<f64, Error>;
    fn loose_at(&mut self, x: f64, y: f64) -> Result<bool, Error>;
}
pub struct StockRequest<'a> {
    pub system: usize,
    pub station: &'a str,
    pub paint: &'a str,
    pub point: [f64; 2],
    pub left: f64,
}
pub struct Stocking {
    system: usize,
    station: String,
    paint: String,
    point: [f64; 2],
    angle: f64,
    n: usize,
    cursor: usize,
    pending: Option<Car>,
}
/// A successful actual source stock attempt, not a restored player or NPC
/// detachment. Only the stock implementation may create this vacancy proof.
#[derive(Debug)]
pub struct StockedBike {
    car: Car,
    paint: String,
}
impl StockedBike {
    pub fn car(&self) -> &Car {
        &self.car
    }
    pub fn paint(&self) -> &str {
        &self.paint
    }
    pub(crate) fn into_parts(self) -> (Car, String) {
        (self.car, self.paint)
    }
}
fn owned(s: &str) -> Result<String, Error> {
    let mut out = String::new();
    out.try_reserve_exact(s.len()).map_err(|_| Error::Limit)?;
    if out.capacity() > s.len() * 2 + 8 {
        return Err(Error::Limit);
    }
    out.push_str(s);
    Ok(out)
}
fn random(r: &mut dyn FnMut() -> f64) -> Result<f64, Error> {
    let n = r();
    if n.is_finite() && (0. ..1.).contains(&n) {
        Ok(n)
    } else {
        Err(Error::Invalid)
    }
}
fn clear(
    world: &mut impl StockWorld,
    px: f64,
    py: f64,
    n: usize,
    ux: f64,
    uy: f64,
) -> Result<bool, Error> {
    for k in [-(n as f64) / 2., 0., n as f64 / 2.] {
        if world.on_road(px + ux * k * 0.8, py + uy * k * 0.8)? {
            return Ok(false);
        }
    }
    Ok(true)
}
impl Stocking {
    pub fn prepare(request: StockRequest<'_>, world: &mut impl StockWorld) -> Result<Self, Error> {
        if request.system >= 16
            || request.station.is_empty()
            || request.station.len() > MAX_STATION_BYTES
            || request.paint.len() != 7
            || !request.paint.starts_with('#')
            || !request.paint.as_bytes()[1..]
                .iter()
                .all(u8::is_ascii_hexdigit)
            || !request
                .point
                .into_iter()
                .all(|v| v.is_finite() && v.abs() <= 1e7)
            || !request.left.is_finite()
            || request.left < 0.
            || request.left.fract() != 0.
        {
            return Err(Error::Invalid);
        }
        let [mut x, mut y] = if world.free(request.point[0], request.point[1])? {
            request.point
        } else {
            world.stand_at(request.point[0], request.point[1])?
        };
        let angle = world.nearest_heading(x, y)?;
        if ![x, y, angle].into_iter().all(f64::is_finite) || x.abs() > 1e7 || y.abs() > 1e7 {
            return Err(Error::Invalid);
        }
        let n = request.left.min(8.) as usize;
        let ux = angle.cos();
        let uy = angle.sin();
        for i in 1..=16 {
            if clear(world, x, y, n, ux, uy)? {
                break;
            }
            let d = f64::from(i) * 0.5;
            for [px, py] in [[x - uy * d, y + ux * d], [x + uy * d, y - ux * d]] {
                if clear(world, px, py, n, ux, uy)? && world.free(px, py)? {
                    x = px;
                    y = py;
                    break;
                }
            }
        }
        Ok(Self {
            system: request.system,
            station: owned(request.station)?,
            paint: owned(request.paint)?,
            point: [x, y],
            angle,
            n,
            cursor: 0,
            pending: None,
        })
    }
    pub fn complete(&self) -> bool {
        self.cursor == self.n && self.pending.is_none()
    }
    pub fn pending(&self) -> Option<&Car> {
        self.pending.as_ref()
    }
    /// Actual owned strings and body staging; the host reserves its bounded
    /// constructor envelope before asking Source to consume RNG.
    pub fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.station.capacity()
            + self.paint.capacity()
            + self.pending.as_ref().map_or(0, |c| {
                c.share
                    .as_ref()
                    .and_then(|s| s.station.as_ref())
                    .map_or(0, String::capacity)
            })
    }
    pub fn next(
        &mut self,
        world: &mut impl StockWorld,
        r: &mut dyn FnMut() -> f64,
    ) -> Result<Option<StockedBike>, Error> {
        while self.cursor < self.n {
            let o = (self.cursor as f64 - (self.n as f64 - 1.) / 2.) * 0.8;
            let x = self.point[0] + self.angle.cos() * o;
            let y = self.point[1] + self.angle.sin() * o;
            if self.pending.is_none() {
                if world.loose_at(x, y)? {
                    self.cursor += 1;
                    continue;
                }
                // JS evaluates the heading argument before Car's explicit-paint
                // constructor, which STILL consumes its ordinary paint draw.
                let h = self.angle + std::f64::consts::FRAC_PI_2 + (random(r)? - 0.5) * 0.12;
                let _paint_roll = random(r)?;
                self.pending =
                    Some(Car::from_two_wheel(Kind::Bike, x, y, h).ok_or(Error::Invalid)?);
            }
            let car = self.pending.as_ref().expect("retained actual constructor");
            let d = car.dimensions();
            let c = car.h.cos();
            let s = car.h.sin();
            let mut clear = true;
            for [a, b] in [
                [1., 1.],
                [1., -1.],
                [-1., 1.],
                [-1., -1.],
                [1., 0.],
                [-1., 0.],
                [0., 1.],
                [0., -1.],
                [0.5, 1.],
                [0.5, -1.],
                [-0.5, 1.],
                [-0.5, -1.],
            ] {
                let a = a * d.length / 2.;
                let b = b * d.width / 2.;
                let px = car.x + c * a - s * b;
                let py = car.y + s * a + c * b;
                if !world.free(px, py)? || world.on_road(px, py)? {
                    clear = false;
                    break;
                }
            }
            if clear {
                // Fallible tiny strings precede taking the exact retained Car.
                let station = owned(&self.station)?;
                let paint = owned(&self.paint)?;
                let mut car = self.pending.take().expect("actual constructor");
                car.share = Some(Share {
                    system: self.system,
                    station: Some(station),
                });
                self.cursor += 1;
                return Ok(Some(StockedBike { car, paint }));
            }
            self.pending = None;
            self.cursor += 1;
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        city_identity::CityIds,
        network::{GraphBudget, GraphLimits},
        support::Support,
        traffic::CityVehicle,
    };
    #[derive(Default)]
    struct World {
        free_calls: usize,
        unavailable_at: Option<usize>,
        occupied: bool,
    }
    impl StockWorld for World {
        fn free(&mut self, _: f64, _: f64) -> Result<bool, Error> {
            self.free_calls += 1;
            if self.unavailable_at == Some(self.free_calls) {
                Err(Error::Unready)
            } else {
                Ok(true)
            }
        }
        fn on_road(&mut self, _: f64, _: f64) -> Result<bool, Error> {
            Ok(false)
        }
        fn stand_at(&mut self, _: f64, _: f64) -> Result<[f64; 2], Error> {
            panic!("Source clear anchor never calls standAt")
        }
        fn nearest_heading(&mut self, _: f64, _: f64) -> Result<f64, Error> {
            Ok(0.)
        }
        fn loose_at(&mut self, _: f64, _: f64) -> Result<bool, Error> {
            Ok(self.occupied)
        }
    }
    fn prepared(w: &mut World) -> Stocking {
        Stocking::prepare(
            StockRequest {
                system: 0,
                station: "1368",
                paint: "#e4007c",
                point: [-4188., 2218.9],
                left: 2.,
            },
            w,
        )
        .unwrap()
    }
    #[test]
    fn actual_source_constructor_order_and_unready_keep_exact_pending_bike() {
        // CPU execution of the unchanged src/bikeshare.ts + actual figures.glb
        // factories: two clear slots consume heading,paint,heading,paint; 25 free
        // queries including anchor. No rendering/game/device is involved.
        let draws = [0.25, 0.75, 0.5, 0.1];
        let mut calls = 0;
        let mut rng = || {
            let n = draws[calls];
            calls += 1;
            n
        };
        let mut w = World {
            unavailable_at: Some(2),
            ..Default::default()
        };
        let mut s = prepared(&mut w);
        assert!(matches!(s.next(&mut w, &mut rng), Err(Error::Unready)));
        let pending = s.pending().unwrap();
        assert_eq!(
            [pending.x, pending.y, pending.h],
            [-4188.4, 2218.9, 1.5407963267948965]
        );
        w.unavailable_at = None;
        let first = s.next(&mut w, &mut rng).unwrap().unwrap();
        let second = s.next(&mut w, &mut rng).unwrap().unwrap();
        assert!(s.complete());
        assert!(s.next(&mut w, &mut rng).unwrap().is_none());
        assert_eq!(calls, 4);
        assert_eq!(w.free_calls, 26); // one failed probe, then all12
        assert_eq!(
            [second.car().x, second.car().y, second.car().h],
            [-4187.6, 2218.9, std::f64::consts::FRAC_PI_2]
        );
        assert_eq!(first.paint(), "#e4007c");
        assert_eq!(
            first.car().share.as_ref().unwrap().station.as_deref(),
            Some("1368")
        );
        let mut occupied = World {
            occupied: true,
            ..Default::default()
        };
        assert!(
            prepared(&mut occupied)
                .next(&mut occupied, &mut || panic!(
                    "occupied slots consume no constructor draws"
                ))
                .unwrap()
                .is_none()
        );
    }
    #[test]
    fn refused_stock_adoption_retains_constructor_then_one_lease_and_share_follow_body() {
        let mut w = World::default();
        let mut stock = prepared(&mut w);
        let bike = stock.next(&mut w, &mut || 0.5).unwrap().unwrap();
        let pose = [bike.car().x, bike.car().y, bike.car().h];
        let budget = GraphBudget::new(GraphLimits {
            bytes: 512,
            ..Default::default()
        });
        let ids = CityIds::new(&budget, 1).unwrap();
        let baseline = budget.usage().bytes;
        let mut support = Support::default();
        support.height = Some(12.4);
        let refusal = CityVehicle::from_stocked_bike(&budget, &ids, bike, support).unwrap_err();
        assert_eq!(ids.available(), 1);
        assert_eq!(budget.usage().bytes, baseline);
        let budget = GraphBudget::new(Default::default());
        let ids = CityIds::new(&budget, 1).unwrap();
        let before = budget.usage().bytes;
        let body = CityVehicle::from_stocked_bike(&budget, &ids, refusal.stocked, refusal.support)
            .unwrap();
        let id = body.id();
        assert!(body.is_source_shared_bike());
        assert_eq!(ids.available(), 0);
        let (car, support, owner) = body.into_parts();
        assert_eq!([car.x, car.y, car.h], pose);
        let wire = serde_json::to_value(&car).unwrap();
        let restored: Car = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(restored.share, car.share);
        let mut forged = wire;
        forged["share"]["system"] = 16.into();
        assert!(serde_json::from_value::<Car>(forged).is_err());
        let body = owner.join(car, support);
        assert_eq!(body.id(), id);
        assert!(body.is_source_shared_bike());
        drop(body);
        assert_eq!(ids.available(), 1);
        assert_eq!(budget.usage().bytes, before);
    }
}
