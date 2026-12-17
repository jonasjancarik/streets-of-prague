//! Source Car.overSide consumes the actual R2 chassis after its sole solve.
//! The support carried into Car.update supplies the deck. After the readback
//! the normal Support::track sees overboard and selects the lower level.
use crate::GroundView;
use anyhow::{Context, Result};
use sop_core::{
    driving::{
        Car,
        bridge::{Error, Surface, World},
    },
    physical::Rim,
    play::{Game, Ground},
    support::Support,
};
use sop_world::{
    rims::RimCache,
    streaming::{Coverage, TemporaryCpu, TileId},
};
use std::cell::RefCell;

pub(super) struct Cache {
    rims: RefCell<RimCache>,
    _credit: TemporaryCpu,
}
impl Cache {
    pub fn new<T>(cache: &sop_world::streaming::Cache<T>) -> Result<Self> {
        let credit = cache
            .reserve_temporary_cpu(sop_world::rims::MAX_BYTES)
            .context("Source bridge rim cache")?;
        let rims = RimCache::prepare().map_err(|e| anyhow::anyhow!("rim allocation: {e:?}"))?;
        Ok(Self {
            rims: RefCell::new(rims),
            _credit: credit,
        })
    }
}

// Rim tests reach less than one metre. Cover the actor's current support
// window and the roof owners of every possible query, even on a tile seam.
pub(super) fn owners<'a>(
    coverage: &'a Coverage,
    game: &Game,
    side: f64,
) -> Result<impl Iterator<Item = TileId> + 'a> {
    let c = &game.car;
    let active = game.driving
        && c.four_wheel().is_some()
        && game.car_support.level.is_some_and(|l| l > 0)
        && game.car_support.overboard.is_none_or(|o| !o.down);
    let r = side + 8.;
    let area = if active {
        [[c.x - r, c.y - r], [c.x + r, c.y + r]]
    } else {
        [[0.; 2]; 2]
    };
    Ok(coverage.source_support(area)?.filter(move |_| active))
}

struct Readback<'a> {
    stream: &'a crate::streaming::Streaming,
    surface: Surface,
    grounded: bool,
}
impl World for Readback<'_> {
    fn prepare(&mut self, c: &Car) -> Result<(), Error> {
        if self.stream.ready(c.x, c.y) {
            Ok(())
        } else {
            Err(Error::Unready)
        }
    }
    fn surface(&mut self, _: &Car) -> Result<Surface, Error> {
        Ok(self.surface)
    }
    fn height(&mut self, _: &Car, x: f64, y: f64) -> Result<Option<f64>, Error> {
        Ok(Some(sop_core::support::surface_near(
            self.stream,
            x,
            y,
            self.surface.level.unwrap_or(0),
            self.surface.gz.filter(|_|!self.grounded),
        )))
    }
    fn water(&mut self, _: &Car, x: f64, y: f64) -> Result<Option<f64>, Error> {
        match self.stream.water_at(x, y) {
            Some(false) => Ok(Some(f64::NAN)),
            Some(true) => {
                let z = self.stream.water_height(x, y);
                if z.is_finite() {
                    Ok(Some(z))
                } else {
                    Err(Error::Unready)
                }
            }
            None => Err(Error::Unready),
        }
    }
    fn rim(&mut self, car: &Car, x: f64, y: f64) -> Result<Option<Rim>, Error> {
        let over=car.bridge().and_then(|b|b.snapshot().overboard);
        let mut view = crate::native_crash_camera::RimView(self.stream);
        let mut cache = self
            .stream
            .bridge_rims
            .as_ref()
            .ok_or(Error::Unready)?
            .rims
            .borrow_mut();
        let stamp = self.stream.joined() as f64 * 1024.
            + self
                .stream
                .cache
                .residents()
                .filter(|r| r.payload.is_some())
                .count() as f64;
        cache
            .at(
                x,
                y,
                over.map_or(self.surface.level.unwrap_or(0),|o|o.level),
                over.map_or(self.surface.gz.unwrap_or(0.),|o|o.z),
                stamp,
                &mut view,
            )
            .map(Some)
            .map_err(|e| match e {
                sop_core::physical::RimError::Unready => Error::Unready,
                sop_core::physical::RimError::Limit => Error::Limit,
                _ => Error::Invalid,
            })
    }
}

pub(super) fn landing(physics:&mut crate::native_physics_main::State,actor:Option<sop_core::city_identity::CityActorId>,world: &GroundView<'_>, car: &mut Car, support: &mut Support) -> Result<f64> {
    let GroundView::Stream(stream) = world else {
        return Ok(0.);
    };
    if car.four_wheel().is_none() || car.external_motion.is_none() {
        return Ok(0.);
    }
    let mut query = Readback {
        stream,
        grounded:support.grounded,
        surface: Surface {
            level: support.level,
            gz: support.height,
        },
    };
    let impact=physics.bridge_landing(actor,car,&mut query)?;
    support.overboard = car.bridge().unwrap().snapshot().overboard;
    Ok(impact)
}
