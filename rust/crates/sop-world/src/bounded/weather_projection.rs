//! Owning canonical terrain/water projection. No World, model, IR or Scene survives.
use super::World;
use crate::{
    HeightGrid, MapIndex,
    levels::{Grade, Grades},
    streaming::TileId,
    terrain::{Sampler, Terrace},
    tin::Tin,
    water_surface::WaterSurface,
};
use anyhow::{Context, Result, ensure};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
pub(super) struct TileView<'a> {
    pub bounds: [f64; 4],
    pub grid: &'a HeightGrid,
    pub terraces: &'a [Terrace],
}
/// Original World raw-ground order, inclusive tile bounds and f64 arithmetic.
pub(super) fn raw<'a>(
    tin: Option<&Tin>,
    reference: f64,
    samplers: &[Sampler],
    tiles: impl IntoIterator<Item = TileView<'a>>,
    point: [f64; 2],
    side: Option<u8>,
) -> f64 {
    let [x, y] = point;
    if let Some(tin) = tin
        && let Some(h) = tin.sample(x, y, side, reference)
    {
        return h;
    }
    tiles
        .into_iter()
        .enumerate()
        .find_map(|(i, t)| {
            let b = t.bounds;
            (x >= b[0] && y >= b[1] && x <= b[2] && y <= b[3]).then(|| {
                samplers.get(i).map_or_else(
                    || t.grid.sample(x - b[0], y - b[1]),
                    |s| s.sample(t.grid, t.terraces, [b[0], b[1]], x, y, side),
                )
            })
        })
        .unwrap_or(0.)
}
/// Lazy parts preserve the original perimeter branch's tile access order.
pub(super) fn base<'a>(
    perimeter: bool,
    grades: &Grades,
    parts: impl Fn() -> &'a [Grade],
    raw: impl Fn() -> f64,
    point: [f64; 2],
    side: Option<u8>,
    reference: f64,
) -> f64 {
    if perimeter {
        return raw();
    }
    grades.sample(parts(), raw, point, 0, side, reference)
}
pub struct WeatherProjection {
    map: Weak<MapIndex>,
    tile: TileId,
    metadata: [u8; 32],
    ipr: Option<[u8; 32]>,
    reference: f64,
    bounds: [f64; 4],
    perimeter: bool,
    grid: HeightGrid,
    terraces: Option<Vec<Terrace>>,
    parts: Vec<Grade>,
    samplers: Vec<Sampler>,
    tin: Option<Tin>,
    grades: Grades,
    landings:Vec<crate::path_bridges::Landing>,
    underpass: Option<Box<crate::bridge_walk::Fit>>,
    road_profile: Option<crate::road_height::Prepared>,
    survey: Option<crate::road_surfaces::Prepared<'static>>,
    water: Vec<WaterSurface>,
}
impl World {
    /// All data moves without allocating another terrain/model payload. The caller
    /// drops PreparedTile aliases first and retains its original worker loan until
    /// this returns and ALL unused World/model/metadata fields have dropped.
    pub fn into_weather_projection(mut self) -> Result<WeatherProjection> {
        ensure!(
            self.tiles.len() == 1 && self.water.len() == 1,
            "weather projection requires one authentic terrain/water owner"
        );
        let t = self.tiles.pop().context("weather projection tile")?;
        let tile = TileId(t.metadata.i, t.metadata.j);
        let bounds = t.metadata.r#box;
        let out = WeatherProjection {
            map: Arc::downgrade(&self.index),
            tile,
            metadata: self.source_metadata_digest,
            ipr: self.source_ipr_digest,
            reference: self.index.reference(),
            bounds,
            perimeter: self.perimeter,
            grid: t.grid,
            terraces: t.metadata.terraces,
            parts: t.metadata.magistrala,
            samplers: self.terrain_samplers,
            tin: self.tin,
            grades: self.grades,
            landings:self.landings,
            underpass: self.underpass,
            road_profile: self.road_profile,
            survey: self.survey,
            water: self.water,
        };
        Ok(out)
    }
}
impl WeatherProjection {
    pub fn owns(&self, index: &Arc<MapIndex>, tile: TileId) -> bool {
        self.tile == tile && self.map.strong_count() > 0 && self.map.ptr_eq(&Arc::downgrade(index))
    }
    pub fn source_inputs(&self) -> ([u8; 32], Option<[u8; 32]>) {
        (self.metadata, self.ipr)
    }
    fn contains(&self, [x, y]: [f64; 2]) -> bool {
        [x, y].into_iter().all(f64::is_finite)
            && x >= self.bounds[0]
            && y >= self.bounds[1]
            && x < self.bounds[2]
            && y < self.bounds[3]
    }
    pub fn water_at(&self, point: [f64; 2]) -> Option<bool> {
        self.contains(point)
            .then(|| self.water[0].at(point[0], point[1]))
    }
    fn ground(&self, point: [f64; 2], side: Option<u8>) -> f64 {
        let h = base(
            self.perimeter,
            &self.grades,
            || &self.parts,
            || {
                let terrain = || raw(
                    self.tin.as_ref(),
                    self.reference,
                    &self.samplers,
                    std::iter::once(TileView {
                        bounds: self.bounds,
                        grid: &self.grid,
                        terraces: self.terraces.as_deref().unwrap_or_default(),
                    }),
                    point,
                    side,
                );
                let terrain=||crate::road_height::terrain(self.road_profile.as_ref(),point,side,terrain);
                match &self.survey {
                    Some(fits) => fits.terrain(point, side, &self.samplers[0],
                        self.terraces.as_deref().unwrap_or_default(), terrain),
                    None => terrain(),
                }
            },
            point,
            side,
            self.reference,
        );
        let h=crate::bridge_walk::after_grade(self.underpass.as_deref(), point, side, self.reference, h);
        crate::path_bridges::sample(&self.landings,point[0],point[1],side,h)
    }
    pub fn weather_terrain(&self, point: [f64; 2], on_water: bool) -> Option<f64> {
        // Match World's lamp_terrain proof BEFORE choosing the water side,
        // including rejection when only a side-labelled sample is finite.
        if !self.contains(point) || !self.ground(point, None).is_finite() {
            return None;
        }
        let h = self.ground(point, on_water.then_some(1));
        h.is_finite().then_some(h)
    }
    pub fn retained_bytes(&self) -> Result<usize> {
        let terraces = self.terraces.as_ref().map_or(0, |ts| {
            ts.capacity() * size_of::<Terrace>()
                + ts.iter()
                    .map(|t| {
                        t.polys.capacity() * size_of::<super::Polygon>()
                            + t.polys
                                .iter()
                                .map(|p| {
                                    p.capacity() * size_of::<Vec<[f64; 2]>>()
                                        + p.iter().map(|r| r.capacity() * 16).sum::<usize>()
                                })
                                .sum::<usize>()
                    })
                    .sum::<usize>()
        });
        crate::streaming::checked_bytes([
            size_of::<Self>(),
            self.grid.heights.capacity() * 8,
            self.grid.labels.as_ref().map_or(0, Vec::capacity),
            terraces,
            self.parts.capacity() * size_of::<Grade>(),
            self.samplers.capacity() * size_of::<Sampler>(),
            self.samplers.iter().map(Sampler::retained_bytes).sum(),
            self.tin.as_ref().map_or(0, Tin::retained_bytes),
            self.landings.capacity()*std::mem::size_of::<crate::path_bridges::Landing>(),
            self.underpass.as_deref().map_or(0, crate::bridge_walk::Fit::retained_bytes),
            self.survey.as_ref().map_or(0, crate::road_surfaces::Prepared::owned_bytes),
            self.grades
                .retained_bytes()
                .checked_sub(size_of::<Grades>())
                .context("weather grade header invoice")?,
            self.water.capacity() * size_of::<WaterSurface>(),
            self.water.iter().map(WaterSurface::retained_bytes).sum(),
        ])
    }
}

#[cfg(test)]
pub(crate) fn check_actual_world(world: World, packet: usize) {
    let map = world.index.clone();
    let id = TileId(world.tiles[0].metadata.i, world.tiles[0].metadata.j);
    let b = world.tiles[0].metadata.r#box;
    // A bounded actual tile coverage check: the SAME existing Ujezd lattice/TIN
    // cases, no generated world, alternate sampler or new reference corpus.
    let points = std::array::from_fn::<_, 9, _>(|i| {
        [
            b[0] + (((i % 3) as f64 + 0.5) / 3.) * (b[2] - b[0]),
            b[1] + (((i / 3) as f64 + 0.5) / 3.) * (b[3] - b[1]),
        ]
    });
    let expected = points.map(|[x, y]| {
        (
            world.weather_terrain(x, y, false).map(f64::to_bits),
            world.weather_terrain(x, y, true).map(f64::to_bits),
            world.water_at(x, y),
        )
    });
    let projection = world.into_weather_projection().unwrap();
    assert!(projection.owns(&map, id));
    assert_eq!(
        points.map(|p| (
            projection.weather_terrain(p, false).map(f64::to_bits),
            projection.weather_terrain(p, true).map(f64::to_bits),
            projection.water_at(p)
        )),
        expected,
        "consuming projection changed real terrain/water bits"
    );
    assert_eq!(
        projection.weather_terrain([b[2], b[1]], false),
        None,
        "foreign half-open tile must not fabricate a floor"
    );
    let bytes = projection.retained_bytes().unwrap();
    assert!(
        bytes < packet,
        "projection retained bytes exceed actual whole packet"
    );
    eprintln!(
        "actual weather projection {id:?}: retained={bytes} full_packet={packet} exact_land_water_bits=true"
    );
}
