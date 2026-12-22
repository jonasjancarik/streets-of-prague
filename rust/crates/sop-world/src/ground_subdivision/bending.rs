//! The source bender/refineRoad path before step cuts and edge conformity.
use super::{Budget, Entry, Error, Geometry, Limits, Midpoints, Prepared, prepare_with};
use crate::road_height::Side;
use std::mem::size_of;
#[derive(Clone, Copy)]
pub struct BendSettings<'a> {
    pub fine: f64,
    pub flat: f64,
    /// Actual source roadBoxes; None certifies source absence for this layer.
    pub road_boxes: Option<&'a [[f64; 4]]>,
    /// Whether the actual source sideOf callback exists. False performs no lookup.
    pub has_sides: bool,
}
/// Complete source observations, not readiness defaults. Heights are evaluated
/// in H, kerbDepth(STREET), kerbDepth(ON_STREET) order at each requested point.
/// The provider owns its qualified bounded immutable inputs and any stream lease.
pub trait BendSource {
    type Error;
    fn side(&mut self, x: f64, y: f64) -> Result<u8, Self::Error>;
    fn heights(&mut self, x: f64, y: f64, side: Side) -> Result<[f64; 3], Self::Error>;
}
#[derive(Clone, Copy, Default)]
struct Cached {
    side: Option<Side>,
    values: Option<[f64; 3]>,
}
#[derive(Clone, Copy)]
pub(super) enum Probe {
    Surface,
    Shoulder,
    Bank(f64),
}
pub(super) struct Bender<'a, P> {
    pub(super) source: &'a mut P,
    pub(super) settings: BendSettings<'a>,
    cache: Vec<Cached>,
    said: Midpoints,
}
impl<'a, P: BendSource> Bender<'a, P> {
    pub(super) fn new(source: &'a mut P, settings: BendSettings<'a>) -> Self {
        Bender {
            source,
            settings,
            cache: Vec::new(),
            said: Midpoints {
                entries: Vec::new(),
                len: 0,
            },
        }
    }
    fn of(
        &mut self,
        p: &[[f64; 3]],
        i: usize,
        b: &mut Budget,
    ) -> Result<[f64; 3], Error<P::Error>> {
        if i >= self.cache.len() {
            b.reserve(&mut self.cache, i + 1, b.limits.vertices)?;
            b.take(i + 1 - self.cache.len())?;
            self.cache.resize(i + 1, Cached::default());
        }
        if let Some(v) = self.cache[i].values {
            return Ok(v);
        }
        let side = if let Some(v) = self.cache[i].side {
            v
        } else {
            let side = if self.settings.has_sides {
                b.take(1)?;
                Side::Label(self.source.side(p[i][0], -p[i][2]).map_err(Error::Refine)?)
            } else {
                Side::False
            };
            self.cache[i].side = Some(side);
            side
        };
        b.take(1)?;
        let values = self
            .source
            .heights(p[i][0], -p[i][2], side)
            .map_err(Error::Refine)?;
        self.cache[i].values = Some(values);
        Ok(values)
    }
    pub(super) fn bent(
        &mut self,
        p: &[[f64; 3]],
        i: usize,
        j: usize,
        b: &mut Budget,
    ) -> Result<bool, Error<P::Error>> {
        self.probe(p, i, j, b, Probe::Surface)
    }
    pub(super) fn probe(
        &mut self,
        p: &[[f64; 3]],
        i: usize,
        j: usize,
        b: &mut Budget,
        probe: Probe,
    ) -> Result<bool, Error<P::Error>> {
        let key = i.min(j) as u64 * 4_194_304 + i.max(j) as u64;
        if !self.said.entries.is_empty() {
            let at = self.said.slot(key, b)?;
            if self.said.entries[at].key == key {
                return Ok(self.said.entries[at].vertex != 0);
            }
        }
        let a = self.of(p, i, b)?;
        let z = self.of(p, j, b)?;
        let side = self.cache[i]
            .side
            .expect("source of(i) already cached side");
        let (ax, ay, bx, by) = (p[i][0], -p[i][2], p[j][0], -p[j][2]);
        if matches!(probe, Probe::Shoulder) && (a[0] - z[0]).abs() <= 0.2 {
            return Ok(false);
        }
        let mut bent = false;
        if let Probe::Bank(tolerance) = probe {
            if Some(side) == self.cache[j].side {
                b.take(1)?;
                let h = self
                    .source
                    .heights((ax + bx) / 2., (ay + by) / 2., side)
                    .map_err(Error::Refine)?;
                bent = (h[0] - (a[0] + z[0]) / 2.).abs() > tolerance;
            }
        } else {
            for t in [0.5, 0.25, 0.75] {
                b.take(1)?;
                let h = self
                    .source
                    .heights(ax + (bx - ax) * t, ay + (by - ay) * t, side)
                    .map_err(Error::Refine)?;
                if (h[0] - (a[0] + (z[0] - a[0]) * t)).abs() > 0.03
                    || (h[1] - (a[1] + (z[1] - a[1]) * t)).abs() > 0.03
                    || (h[2] - (a[2] + (z[2] - a[2]) * t)).abs() > 0.03
                {
                    bent = true;
                    break;
                }
            }
        }
        if self.said.len * 2 >= self.said.entries.len() {
            // Keyed by edge, and a mesh has about three times as many edges as points.
            self.said.grow(b.limits.indices, b)?;
        }
        let at = self.said.slot(key, b)?;
        self.said.entries[at] = Entry {
            key,
            vertex: usize::from(bent),
        };
        self.said.len += 1;
        Ok(bent)
    }
    pub(super) fn road(
        &self,
        p: &[[f64; 3]],
        i: usize,
        j: usize,
        d2: f64,
        b: &mut Budget,
    ) -> Result<bool, Error<P::Error>> {
        let Some(boxes) = self.settings.road_boxes else {
            return Ok(false);
        };
        if d2 <= 4. {
            return Ok(false);
        }
        let (ax, ay, bx, by) = (p[i][0], -p[i][2], p[j][0], -p[j][2]);
        for &[x0, y0, x1, y1] in boxes {
            b.take(1)?;
            if ax.min(bx) <= x1 && ax.max(bx) >= x0 && ay.min(by) <= y1 && ay.max(by) >= y0 {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
/// Isolated source bend/road refinement composed with subdivision. Callers must
/// integrate source step-crossing refinement in its original short-circuit order,
/// cuts, raster refinement and edge conformity before publishing a ground layer.
pub fn prepare_bent<P: BendSource>(
    g: Geometry,
    settings: BendSettings<'_>,
    source: &mut P,
    limits: Limits,
) -> Result<Prepared, Error<P::Error>> {
    if !settings.fine.is_finite()
        || settings.fine <= 0.
        || settings.fine > 1e6
        || !settings.flat.is_finite()
        || settings.flat < 0.
        || settings.flat > 1e6
    {
        return Err(Error::Invalid);
    }
    let boxes = settings.road_boxes.unwrap_or(&[]);
    if boxes.len() > 65_536 {
        return Err(Error::Limit);
    }
    if !boxes
        .iter()
        .all(|v| v.iter().all(|x| x.is_finite() && x.abs() <= 1e6) && v[0] <= v[2] && v[1] <= v[3])
    {
        return Err(Error::Invalid);
    }
    let mut bend = Bender {
        source,
        settings,
        cache: Vec::new(),
        said: Midpoints {
            entries: Vec::new(),
            len: 0,
        },
    };
    let adaptive = settings.flat > settings.fine;
    let max = if adaptive {
        settings.flat
    } else {
        settings.fine
    };
    let refine = |p: &[[f64; 3]], i, j, d2, b: &mut Budget| {
        if adaptive {
            Ok(
                (d2 > settings.fine * settings.fine || bend.road(p, i, j, d2, b)?)
                    && bend.bent(p, i, j, b)?,
            )
        } else {
            bend.road(p, i, j, d2, b)
        }
    };
    prepare_with(
        g,
        max,
        Some(refine),
        limits,
        size_of::<Bender<'_, P>>() + std::mem::size_of_val(boxes),
        boxes.len() + 1,
    )
}
