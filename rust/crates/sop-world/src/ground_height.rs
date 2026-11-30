//! The actual tileWorker::groundAt composition over complete prepared inputs.
//! This borrowed view adds no cache or inferred readiness/absence policy.
use crate::{bridge_walk, kerb_height, levels, road_height, road_surfaces, terrain, tin};
use road_height::Side;
#[derive(Clone, Copy)]
pub struct Ready<'a> {
    pub box_: [f64; 4],
    pub reference: f64,
    pub terrain: &'a terrain::SourceSampler<'a>,
    pub tin: Option<&'a tin::SourceSampler>,
    pub ramps: &'a levels::SourceRamps<'a>,
    pub profile: Option<&'a road_height::Prepared>,
    pub surfaces: Option<&'a road_surfaces::Prepared<'a>>,
    pub grades: &'a levels::SourceGrades<'a>,
    pub bridge: Option<&'a bridge_walk::Fit>,
    pub kerbs: Option<&'a kerb_height::Raster>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Input,
    Terrain,
    Tin,
    Ramps,
    Profile,
    Surfaces,
    Labels,
    Grades,
    Bridge,
    Kerbs,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryError(pub Stage);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrepareError {
    Invalid,
    Reference,
    Bounds,
}
pub struct Prepared<'a> {
    ready: Option<Ready<'a>>,
}
fn same(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits()
}
impl<'a> Prepared<'a> {
    /// Only the actual source groundAt(null) branch. Never use this for an unloaded
    /// or unready tile. No Default implementation manufactures this certificate.
    pub fn certified_source_no_ground() -> Self {
        Self { ready: None }
    }
    pub fn new(input: Ready<'a>) -> Result<Self, PrepareError> {
        let [x0, y0, x1, y1] = input.box_;
        if !input
            .box_
            .into_iter()
            .chain([input.reference])
            .all(|v| v.is_finite() && v.abs() <= 1e6)
            || x0 >= x1
            || y0 >= y1
        {
            return Err(PrepareError::Invalid);
        }
        if ![
            input.terrain.reference(),
            input.ramps.reference(),
            input.grades.reference(),
        ]
        .into_iter()
        .chain(input.tin.map(tin::SourceSampler::reference))
        .chain(input.profile.map(road_height::Prepared::reference))
        .chain(input.surfaces.map(road_surfaces::Prepared::reference))
        .all(|v| same(v, input.reference))
        {
            return Err(PrepareError::Reference);
        }
        if !input
            .terrain
            .origin()
            .into_iter()
            .zip([x0, y0])
            .all(|(a, b)| same(a, b))
            || input.tin.is_some_and(|t| {
                !t.bounds()
                    .into_iter()
                    .zip(input.box_)
                    .all(|(a, b)| same(a, b))
            })
            || input.kerbs.is_some_and(|k| {
                !k.source()
                    .box_
                    .into_iter()
                    .zip(input.box_)
                    .all(|(a, b)| same(a, b))
            })
        {
            return Err(PrepareError::Bounds);
        }
        Ok(Self { ready: Some(input) })
    }
    pub fn sample(&self, x: f64, y: f64, side: Option<Side>) -> Result<f64, QueryError> {
        if ![x, y].into_iter().all(|v| v.is_finite() && v.abs() <= 1e6) {
            return Err(QueryError(Stage::Input));
        }
        let Some(s) = self.ready else {
            return Ok(0.);
        };
        kerb_height::with_kerbs(s.kerbs, x, y, side, |x, y, side| {
            bridge_walk::sample(s.bridge, x, y, side, s.reference, |x, y, side| {
                Self::grades(s, x, y, side)
            })
            .map_err(|e| match e {
                bridge_walk::QueryError::Invalid => QueryError(Stage::Bridge),
                bridge_walk::QueryError::Base(e) => e,
            })
        })
        .map_err(|e| match e {
            kerb_height::QueryError::Invalid => QueryError(Stage::Kerbs),
            kerb_height::QueryError::Base(e) => e,
        })
    }
    fn grades(s: Ready<'_>, x: f64, y: f64, side: Option<Side>) -> Result<f64, QueryError> {
        s.grades
            .sample(x, y, side, |x, y, side| Self::surfaces(s, x, y, side))
            .map_err(|e| match e {
                levels::HeightQueryError::Invalid => QueryError(Stage::Grades),
                levels::HeightQueryError::Base(e) => e,
            })
    }
    fn surfaces(s: Ready<'_>, x: f64, y: f64, side: Option<Side>) -> Result<f64, QueryError> {
        let Some(p) = s.surfaces else {
            return Self::profile(s, x, y, side);
        };
        let label = s.terrain.has_terraces().then_some(|x, y| {
            s.terrain
                .terrace_label(x, y)
                .map(|v| f64::from(v.unwrap_or(0)))
                .map_err(|_| QueryError(Stage::Labels))
        });
        p.sample(x, y, side, |x, y, side| Self::profile(s, x, y, side), label)
            .map_err(|e| match e {
                road_surfaces::QueryError::Invalid => QueryError(Stage::Surfaces),
                road_surfaces::QueryError::Base(e) | road_surfaces::QueryError::Label(e) => e,
            })
    }
    fn profile(s: Ready<'_>, x: f64, y: f64, side: Option<Side>) -> Result<f64, QueryError> {
        let Some(p) = s.profile else {
            return Self::ramps(s, x, y, side);
        };
        p.sample(x, y, side, |x, y, side| Self::ramps(s, x, y, side))
            .map_err(|e| match e {
                road_height::QueryError::Invalid => QueryError(Stage::Profile),
                road_height::QueryError::Base(e) => e,
            })
    }
    fn ramps(s: Ready<'_>, x: f64, y: f64, side: Option<Side>) -> Result<f64, QueryError> {
        s.ramps
            .sample(x, y, side, |x, y, side| Self::tin(s, x, y, side))
            .map_err(|e| match e {
                levels::HeightQueryError::Invalid => QueryError(Stage::Ramps),
                levels::HeightQueryError::Base(e) => e,
            })
    }
    fn tin(s: Ready<'_>, x: f64, y: f64, side: Option<Side>) -> Result<f64, QueryError> {
        let base = |x, y, side| {
            s.terrain
                .sample(x, y, side)
                .map_err(|_| QueryError(Stage::Terrain))
        };
        let Some(t) = s.tin else {
            return base(x, y, side);
        };
        t.sample(x, y, side, base).map_err(|e| match e {
            tin::QueryError::Invalid => QueryError(Stage::Tin),
            tin::QueryError::Base(e) => e,
        })
    }
}
