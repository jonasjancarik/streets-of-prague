//! Whole authored clusters only; support-held flights reserve their real slots.
use sop_world::building_close::{Complete, Flight};
use std::sync::Arc;
pub(super) const FLIGHTS: usize = 16;
pub(super) fn same(a: &Flight, b: &Flight) -> bool {
    a.key().ticket.tile == b.key().ticket.tile
        && a.key().wall == b.key().wall
        && a.ordinal() == b.ordinal()
        && a.key().digest == b.key().digest
}
pub(super) fn select(
    mut candidates: Vec<(f64, Arc<Complete>)>,
    supported: &[Arc<Flight>],
) -> (Vec<Arc<Complete>>, usize) {
    candidates.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then(a.1.primary.key.ticket.cmp(&b.1.primary.key.ticket))
            .then(a.1.primary.key.wall.cmp(&b.1.primary.key.wall))
    });
    let mut selected = Vec::new();
    let mut reserved = supported.to_vec();
    let mut deferred = 0;
    for (_, c) in candidates {
        let extra = c
            .flights
            .iter()
            .filter(|f| !reserved.iter().any(|old| same(old, f)))
            .count();
        if reserved.len() + extra > FLIGHTS {
            deferred += 1;
            continue;
        }
        for f in &c.flights {
            if !reserved.iter().any(|old| same(old, f)) {
                reserved.push(f.clone());
            }
        }
        selected.push(c);
    }
    (selected, deferred)
}
