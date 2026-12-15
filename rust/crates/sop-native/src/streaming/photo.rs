//! Source main.ts calls world.update at the free camera's target. Its
//! load radius uses normal zoom height, independent of free orbit distance.
//! TileWorld.picks draws the entire load circle when drawn is Infinity.
use super::{Coverage, PHOTO_TARGET_PRIORITY, merge_demand_role};
use anyhow::{Context, Result, ensure};
use sop_world::streaming::{Cache, Demand, NearbyTiles, TemporaryCpu};

pub(super) fn add<T>(
    cache: &Cache<T>,
    coverage: &Coverage,
    tile: f64,
    (centre, radius): ([f64; 2], f64),
    demand: &mut Vec<Demand>,
) -> Result<Option<TemporaryCpu>> {
    ensure!(
        tile.is_finite() && tile > 0. && radius.is_finite() && radius >= 0.,
        "invalid Photo grid"
    );
    let side = (2. * radius / tile).ceil() + 1.;
    ensure!(
        side <= 64.,
        "Photo circle exceeds bounded Source nearby query"
    );
    let limit = (side as usize).pow(2);
    let _query = cache
        .reserve_temporary_cpu(NearbyTiles::retained_bytes_bound(limit)?)
        .context("Photo circle query credit")?;
    let mut nearby = NearbyTiles::new(limit)?;
    coverage.around(centre, radius, &mut nearby)?;
    let rows = nearby.entries();
    let extra = rows
        .iter()
        .filter(|(_, id)| !demand.iter().any(|d| d.tile == *id))
        .count();
    let need = demand
        .len()
        .checked_add(extra)
        .context("Photo circle row bound")?;
    let credit = if need > demand.capacity() {
        let bytes = need
            .checked_mul(size_of::<Demand>())
            .and_then(|b| b.checked_add(size_of::<Vec<Demand>>()))
            .context("Photo circle allocation bound")?;
        let loan = cache
            .reserve_temporary_cpu(bytes)
            .context("Photo circle growth credit")?;
        let mut next = Vec::new();
        next.try_reserve_exact(need)?;
        ensure!(
            next.capacity() <= need,
            "Photo circle capacity exceeds credit"
        );
        next.append(demand);
        *demand = next;
        Some(loan)
    } else {
        None
    };
    // Neither the eye, the player's current support nor any CPU-only
    // actor obligation is replaced by a remote optional Photo request.
    for (n, &(_, tile)) in rows.iter().enumerate() {
        let row = Demand {
            tile,
            required: false,
            cpu_required: false,
            gpu_requested: true,
            priority: PHOTO_TARGET_PRIORITY + 1 + n as u64,
        };
        if let Some(old) = demand.iter_mut().find(|d| d.tile == tile) {
            merge_demand_role(old, row);
        } else {
            demand.push(row);
        }
    }
    Ok(credit)
}
