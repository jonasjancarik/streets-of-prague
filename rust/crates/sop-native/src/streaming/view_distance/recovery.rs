use sop_world::streaming::{StreetView, Ticket};

/// One entry per cache slot at most. Only draw membership survives device
/// loss. A new ticket at the same coordinate has no prior membership.
pub(super) struct Recovery([Option<Ticket>; 49]);

impl Default for Recovery {
    fn default() -> Self {
        Self([None; 49])
    }
}

impl Recovery {
    pub(super) fn retain(&mut self, mut keep: impl FnMut(Ticket) -> bool) {
        for row in &mut self.0 {
            if row.is_some_and(|ticket| !keep(ticket)) {
                *row = None;
            }
        }
    }

    pub(super) fn record(&mut self, ticket: Ticket) {
        if !self.contains(ticket) {
            *self.0.iter_mut().find(|r| r.is_none()).expect("one ticket per cache slot") = Some(ticket);
        }
    }

    pub(super) fn ready<T>(
        &self,
        cache: &sop_world::streaming::Cache<T>,
        history: &Recovery,
        image: impl Fn(Ticket) -> bool,
    ) -> bool {
        !self.0.iter().flatten().copied().any(|ticket| {
            cache.resident(ticket.tile).is_some_and(|r| {
                r.ticket == ticket && r.gpu_requested()
                    && (r.required() || history.contains(ticket))
                    && !image(ticket)
            })
        })
    }

    pub(super) fn contains(&self, ticket: Ticket) -> bool {
        self.0.contains(&Some(ticket))
    }

    pub(super) fn follow(&mut self, view: Option<StreetView>) {
        self.retain(|t| view.is_some_and(|v| v.drawn(t.tile, true)));
    }

    pub(super) fn published(&mut self, ticket: Ticket) -> bool {
        let Some(row) = self.0.iter_mut().find(|r| **r == Some(ticket)) else { return false };
        *row = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::TileId;

    #[test]
    fn first_picture_waits_for_visible_required_and_retained_images_only() {
        use sop_world::streaming::{Budget, Cache, Demand};
        let mut cache = Cache::<()>::new(Budget { tiles: 4, jobs: 4, cpu_bytes: 64, gpu_bytes: 64 }).unwrap();
        let demands = |cold| (0..4).map(move |x| Demand {
            tile: TileId(x, 0), priority: 1, required: x == 0,
            gpu_requested: cold || x != 3, cpu_required: x == 3,
        });
        cache.reconcile(demands(true)).unwrap();
        let jobs = cache.requests();
        let ticket = |x| *jobs.iter().find(|t| t.tile == TileId(x,0)).unwrap();
        let mut picture = Recovery::default();
        let mut history = Recovery::default();
        for &t in &jobs {
            assert!(cache.finish(t, Ok(((), 1))));
            assert!(cache.coarse_ready(t, 1));
            picture.record(t);
        }
        history.record(ticket(1));
        history.record(ticket(3));
        cache.reset_render();
        cache.reconcile(demands(false)).unwrap();
        let ready = |cache: &Cache<()>| picture.ready(cache, &history, |t| cache.playable(t.tile));
        assert!(!ready(&cache));
        assert!(cache.coarse_ready(ticket(0), 1));
        assert!(!ready(&cache));
        assert!(cache.coarse_ready(ticket(1), 1));
        assert!(ready(&cache));
        assert!(!cache.playable(ticket(2).tile));
        cache.reset_render();
        let mut stale = Recovery::default();
        stale.record(Ticket { generation: ticket(0).generation + 1, ..ticket(0) });
        assert!(stale.ready(&cache, &history, |_| false));
        assert!(!ready(&cache));
    }

    #[test]
    fn repeated_loss_keeps_only_live_unpublished_tickets() {
        let mut history = Recovery::default();
        let ticket = |generation| Ticket { tile: TileId(53, 62), generation };
        history.record(ticket(1));
        history.record(ticket(1));
        assert!(!history.published(ticket(2)));
        assert!(history.published(ticket(1)));
        assert!(!history.published(ticket(1)));
        history.record(ticket(1));
        history.retain(|t| t == ticket(2));
        assert!(!history.contains(ticket(1)));
    }

    #[test]
    fn turning_keeps_history_but_leaving_the_circle_expires_it() {
        let mut history = Recovery::default();
        let ticket = Ticket { tile: TileId(2, 0), generation: 1 };
        let mut view = StreetView::new([125.,125.], [-1.,0.], 55., 1.5, 500, 250., [0.,0.]).unwrap();
        assert!(!view.in_cone(ticket.tile));
        history.record(ticket);
        history.follow(Some(view));
        assert!(history.contains(ticket));
        view.eye[0] -= 250.;
        history.follow(Some(view));
        assert!(!history.contains(ticket));
    }
}
