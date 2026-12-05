//! Authenticated Source roof/top queries shared by sound and precipitation.
//! No geometry, allocation, fallback roof, simulation or duplicated query rules.
use sop_world::{
    sound_surface::{self as surface, Missing, RoofMember},
    streaming::TileId,
};
/// One Source roof cohort member (native precipitation_roof membership): a
/// cell whose centre is not in the actual Source coverage is out of the map.
/// An in-map cell counts only as the CURRENT resident whose CPU payload is
/// admitted (Collision or later, so GPU recovery keeps it), whose World owns
/// this cell of this very source map, whose requested Shell receipt (the
/// no-IPR buildings) exists for that map, AND whose World certifies its
/// canonical raw roof contributor set (OSM, IPR, requested landmark and
/// shelter contributors) through `source_roof_readiness()`. A coarse or
/// historical World without that certificate stays Missing even when it
/// requested no Shell. Its top is the World's own `rooftop_owned` (prepared
/// roofs, actual shelters, landmark replacement roofs); nothing here builds
/// roofs. Allocation free.
///
pub(crate) fn resident_world<'a>(
    cache: &'a sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,
    index: &std::sync::Arc<sop_world::MapIndex>,
    id: TileId,
) -> Option<(
    sop_world::streaming::Ticket,
    &'a std::sync::Arc<sop_world::bounded::World>,
)> {
    use sop_world::streaming::Readiness;
    let r = cache.resident(id)?;
    let tile = r.payload.as_ref().filter(|_| {
        matches!(
            r.readiness,
            Readiness::Collision | Readiness::Coarse | Readiness::Fine
        )
    })?;
    let world = &tile.world;
    (std::sync::Arc::ptr_eq(&world.index, index)
        && world
            .tiles
            .iter()
            .any(|t| t.metadata.i == id.0 && t.metadata.j == id.1)
        && (!tile.shell_requested || matches!(&tile.shell,Ok(Some(s)) if s.owns(index)))
        && world.source_roof_readiness().is_ready())
    .then_some((r.ticket, world))
}
pub(crate) fn resident_ready(
    cache: &sop_world::streaming::Cache<sop_world::tile_job::PreparedTile>,
    index: &std::sync::Arc<sop_world::MapIndex>,
    id: TileId,
) -> bool {
    resident_world(cache, index, id).is_some()
}
fn roof_member(g: &crate::source::SourceGround<'_>, id: TileId, x: f64, y: f64) -> RoofMember {
    let centre = [
        (f64::from(id.0) + 0.5) * g.index.tile - g.index.origin[0],
        (f64::from(id.1) + 0.5) * g.index.tile - g.index.origin[1],
    ];
    if g.coverage.at(centre) != Some(id) {
        return RoofMember::OutOfDomain;
    }
    if let Some((_, world)) = resident_world(g.cache, g.index, id) {
        return RoofMember::Ready(world.rooftop_owned(x, y));
    }
    g.roofs.member(g.index, g.sources, id, x, y)
}
/// The browser's precipitation roof (native `precipitation_roof`): the
/// highest owned roof over the point in the Source 3x3 home-tile cohort.
/// Known -Infinity only when every in-map member is ready; a point outside
/// the Source map uses the grid cell it lies in, whose out-of-map members are
/// absent by definition. Missing/stale/cancelled members, a legacy world or a
/// countryside map (no browser owner) are Missing(RoofCoverage).
pub(crate) fn roof(view: &crate::source::View<'_>, x: f64, y: f64) -> Result<f64, surface::Error> {
    let crate::source::View::Source(g) = view else {
        return Err(surface::Error::Missing(Missing::RoofCoverage));
    };
    if !x.is_finite() || !y.is_finite() || x.abs() > 1e9 || y.abs() > 1e9 {
        return Err(surface::Error::Invalid);
    }
    let home = match g.coverage.at([x, y]) {
        Some(id) => id,
        None if g.index.countryside.is_none() => {
            let cell = |v: f64, origin: f64| ((v + origin) / g.index.tile).floor();
            let c = [cell(x, g.index.origin[0]), cell(y, g.index.origin[1])];
            if !c
                .iter()
                .all(|v| (f64::from(i32::MIN + 1)..=f64::from(i32::MAX - 1)).contains(v))
            {
                return Err(surface::Error::Invalid);
            }
            TileId(c[0] as i32, c[1] as i32)
        }
        None => return Err(surface::Error::Missing(Missing::RoofCoverage)),
    };
    surface::roof_cohort([home.0, home.1], |[i, j]| {
        roof_member(g, TileId(i, j), x, y)
    })
}
/// Native `precipitation_top`: the actual ready ground, every upper deck and
/// the roof cohort over the point. Any unready/invalid part is an error,
/// which footing reports as Missing(Exposure).
pub(crate) fn precipitation_top(
    view: &crate::source::View<'_>,
    x: f64,
    y: f64,
) -> Result<f64, surface::Error> {
    use sop_core::play::Ground;
    let exposure = surface::Error::Missing(Missing::Exposure);
    if !view.ready(x, y) {
        return Err(exposure);
    }
    let mut top = view.terrain_height(x, y);
    if !top.is_finite() {
        return Err(exposure);
    }
    let mut valid = true;
    view.each_level(x, y, &mut |level, h| {
        if level > 0 {
            if h.is_finite() {
                top = top.max(h);
            } else {
                valid = false;
            }
        }
    });
    if !valid {
        return Err(exposure);
    }
    top = top.max(roof(view, x, y)?);
    if top.is_finite() {
        Ok(top)
    } else {
        Err(exposure)
    }
}
/// The shelter latch key (native `Streaming::joined`): the source map and the
/// revision of every resident roof owner. A bounded 64-bit cache key, not a
/// unique proof: retiring, re-admitting or regenerating a tile alters it
/// except on a hash collision. A map address can be reused after a load, so
/// `Audio::begin_epoch` independently resets the PassageCache at every
/// Source epoch transition. GPU recovery keeps CPU payloads and generations,
/// so it keeps the key. Bounded by the resident cache, no allocation.
pub(crate) fn roof_revision(view: &crate::source::View<'_>) -> u64 {
    use sop_world::streaming::Readiness;
    let crate::source::View::Source(g) = view else {
        return 0;
    };
    let map = std::sync::Arc::as_ptr(g.index) as usize as u64;
    g.roofs.revision().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ map.wrapping_mul(0x94d0_49bb_1331_11eb)
        ^ surface::cohort_revision(g.cache.residents().map(|r| {
            let ready = r.payload.is_some()
                && matches!(
                    r.readiness,
                    Readiness::Collision | Readiness::Coarse | Readiness::Fine
                );
            (
                [r.ticket.tile.0, r.ticket.tile.1],
                r.ticket.generation,
                ready,
            )
        }))
}
