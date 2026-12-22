//! Actual bounded Native near collector; Source-empty flags precede quota work.
use anyhow::{Result, ensure};
use sop_world::{bounded::World, building_close::Source, streaming::Ticket};
use std::sync::Arc;
pub(crate) type Interest = (f64, Ticket, u32, Arc<Source>, Arc<World>);
pub(crate) struct View<'a> {
    pub ticket: Ticket,
    pub source: &'a Arc<Source>,
    pub world: &'a Arc<World>,
}
pub(crate) struct EmptyRowState {
    pub current: bool,
    pub empty: bool,
    pub cpu: usize,
    pub visible: bool,
    pub summary: bool,
    pub error: bool,
}
/// Same in-place primitive used before Native admits any new candidate row.
pub(crate) fn retire_empty<T>(
    rows: &mut Vec<T>,
    state: impl Fn(&T) -> EmptyRowState,
) -> Result<usize> {
    for row in rows.iter() {
        let r = state(row);
        if r.current && r.empty {
            ensure!(
                r.cpu == 0 && !r.visible && !r.summary && !r.error,
                "close empty row retained modeled/error state"
            );
        }
    }
    let before = rows.len();
    rows.retain(|row| {
        let r = state(row);
        !(r.current && r.empty)
    });
    Ok(before - rows.len())
}
#[allow(
    clippy::too_many_arguments,
    reason = "same validated Native near selection inputs"
)]
pub(crate) fn collect<'a>(
    views: impl Iterator<Item = View<'a>>,
    eye: [f64; 3],
    active: bool,
    reach: f64,
    keep: f64,
    limit: usize,
    mut visible: impl FnMut(Ticket, u32) -> bool,
) -> Result<(Vec<Interest>, usize)> {
    ensure!(
        limit <= sop_world::building_close::MAX_SOURCE_WALLS,
        "close existing selection quota"
    );
    let mut interests = Vec::new();
    interests.try_reserve_exact(sop_world::building_close::MAX_SOURCE_WALLS)?;
    let mut total = 0;
    for view in views {
        if !active {
            break;
        }
        for (ordinal, w) in view.source.walls.iter().enumerate() {
            if view.source.is_empty_ordinal(ordinal)? {
                continue;
            }
            let Some(distance) = w.distance(eye) else {
                continue;
            };
            let old = visible(view.ticket, w.id);
            let far = w.detail_reach();
            if distance <= if old { keep.min(far + keep - reach) } else { reach.min(far) } {
                total += 1;
                let candidate = (
                    distance - if old { 3. } else { 0. },
                    view.ticket,
                    w.id,
                    view.source.clone(),
                    view.world.clone(),
                );
                let at = interests
                    .binary_search_by(|a: &Interest| {
                        a.0.total_cmp(&candidate.0)
                            .then(a.1.cmp(&candidate.1))
                            .then(a.2.cmp(&candidate.2))
                    })
                    .unwrap_or_else(|i| i);
                if at < limit {
                    if interests.len() == limit {
                        interests.pop();
                    }
                    interests.insert(at, candidate);
                }
            }
        }
    }
    interests.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    interests.truncate(limit);
    Ok((interests, total))
}
