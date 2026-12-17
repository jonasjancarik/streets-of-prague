//! Bounded Source station-placement queries over the ACTUAL current native
//! placement/road fields and receipt-owned walkNear metadata. Only permanent
//! holes have a known blocked grid cell and no road. Cold data must wait.
use crate::navigation::Navigation;
use sop_core::{
    bike_share::{Error, StockWorld},
    play::Ground,
};
use sop_world::streaming::{Coverage, NearbyTiles};
pub const MAX_WORK: usize = 2_000_000;
pub struct Environment<'a, G, F> {
    pub navigation: &'a Navigation,
    pub coverage: &'a Coverage,
    pub ground: &'a G,
    pub nearby: &'a mut NearbyTiles,
    pub work: &'a mut usize,
    pub overlaps: F,
}
impl<G: Ground, F: FnMut(f64, f64) -> Result<bool, Error>> Environment<'_, G, F> {
    fn charge(&mut self) -> Result<(), Error> {
        *self.work = self.work.checked_add(1).ok_or(Error::Limit)?;
        if *self.work > MAX_WORK {
            Err(Error::Limit)
        } else {
            Ok(())
        }
    }
    fn cell(&mut self, x: f64, y: f64) -> Result<u8, Error> {
        self.charge()?;
        self.ground.placement_cell(x, y).ok_or(Error::Unready)
    }
}
impl<G: Ground, F: FnMut(f64, f64) -> Result<bool, Error>> StockWorld for Environment<'_, G, F> {
    fn free(&mut self, x: f64, y: f64) -> Result<bool, Error> {
        Ok(self.cell(x, y)? == 0)
    }
    fn on_road(&mut self, x: f64, y: f64) -> Result<bool, Error> {
        self.charge()?;
        if self.ground.outside_coverage(x, y) {
            return Ok(false);
        }
        if !self.ground.ready(x, y) {
            return Err(Error::Unready);
        }
        self.ground.road_at(x, y).ok_or(Error::Unready)
    }
    fn stand_at(&mut self, x: f64, y: f64) -> Result<[f64; 2], Error> {
        let mut failure = None;
        let result = sop_world::placement::nearest_walkable(
            |x, y| {
                self.cell(x, y).map_err(|e| {
                    failure = Some(e);
                    anyhow::anyhow!("shared station placement unavailable")
                })
            },
            x,
            y,
            20.,
        );
        result.map_err(|_| failure.unwrap_or(Error::Invalid))
    }
    fn nearest_heading(&mut self, x: f64, y: f64) -> Result<f64, Error> {
        self.coverage
            .around([x, y], 40., self.nearby)
            .map_err(|_| Error::Limit)?;
        let near = self
            .navigation
            .near(self.nearby)
            .map_err(|_| Error::Unready)?;
        let mut angle = 0.;
        let mut best = f64::INFINITY;
        // Same Source tile/edge insertion order, including repeated references.
        for e in near.walk() {
            let mut s = 0.;
            while s <= e.path().length() {
                *self.work = self.work.checked_add(1).ok_or(Error::Limit)?;
                if *self.work > MAX_WORK {
                    return Err(Error::Limit);
                }
                let q = e.path().at(s);
                let d = (q.x - x).hypot(q.y - y);
                if d < best {
                    best = d;
                    angle = q.ang
                }
                s += 2.;
            }
        }
        Ok(angle)
    }
    fn loose_at(&mut self, x: f64, y: f64) -> Result<bool, Error> {
        self.charge()?;
        (self.overlaps)(x, y)
    }
}
