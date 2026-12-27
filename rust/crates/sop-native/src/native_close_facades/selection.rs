//! Actual bounded Native near collector; Source-empty flags precede quota work.
use anyhow::{Result, ensure};
use sop_world::{bounded::World, building_close::Source, streaming::Ticket};
use std::sync::Arc;

pub(crate) struct Range {
    pub reach: f64,
    pub keep: f64,
    pub limit: usize,
    pub extend_authored: bool,
}

impl Range {
    fn cutoff(&self, detail: f64, visible: bool) -> f64 {
        let cap = if self.extend_authored {
            self.reach
        } else {
            detail
        };
        if visible {
            self.keep.min(cap + self.keep - self.reach)
        } else {
            self.reach.min(cap)
        }
    }
}

#[test]
fn extended_fronts_keep_the_same_release_margin() {
    let mut range = Range {
        reach: 84.,
        keep: 92.,
        limit: 54,
        extend_authored: false,
    };
    assert_eq!(range.cutoff(42., false), 42.);
    assert_eq!(range.cutoff(42., true), 50.);
    assert_eq!(range.cutoff(f64::INFINITY, false), 84.);
    range.extend_authored = true;
    assert_eq!(range.cutoff(42., false), 84.);
    assert_eq!(range.cutoff(42., true), 92.);
}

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
// This is only a rejection test. Keep the exact distance, facing test and
// hysteresis for all potential hits, including walls on the boundary.
#[inline]
fn outside(bounds: &[[f32; 3]; 2], eye: [f64; 3], radius: f64) -> bool {
    [0, 2, 1].into_iter().any(|i| {
        f64::from(bounds[0][i]) - eye[i] > radius || eye[i] - f64::from(bounds[1][i]) > radius
    })
}
pub(crate) fn collect<'a>(
    views: impl Iterator<Item = View<'a>>,
    eye: [f64; 3],
    active: bool,
    range: Range,
    mut visible: impl FnMut(Ticket, u32) -> bool,
) -> Result<(Vec<Interest>, usize)> {
    let limit = range.limit;
    ensure!(
        limit <= sop_world::building_close::MAX_SOURCE_WALLS,
        "close existing selection quota"
    );
    let mut interests = Vec::new();
    interests.try_reserve_exact(sop_world::building_close::MAX_SOURCE_WALLS)?;
    let mut total = 0;
    let far = range.reach.max(range.keep);
    let radius = far.next_up().next_up();
    for view in views {
        if !active {
            break;
        }
        for (ordinal, w) in view.source.walls.iter().enumerate() {
            if outside(&w.bounds, eye, radius) || view.source.is_empty_ordinal(ordinal)? {
                continue;
            }
            let Some(distance) = w.distance(eye) else {
                continue;
            };
            if distance > far {
                continue;
            }
            let old = visible(view.ticket, w.id);
            if distance <= range.cutoff(w.detail_reach(), old) {
                total += 1;
                let score = distance - if old { 3. } else { 0. };
                let at = interests
                    .binary_search_by(|a: &Interest| {
                        a.0.total_cmp(&score)
                            .then(a.1.cmp(&view.ticket))
                            .then(a.2.cmp(&w.id))
                    })
                    .unwrap_or_else(|i| i);
                if at < limit {
                    if interests.len() == limit {
                        interests.pop();
                    }
                    interests.insert(
                        at,
                        (
                            score,
                            view.ticket,
                            w.id,
                            Arc::clone(view.source),
                            Arc::clone(view.world),
                        ),
                    );
                }
            }
        }
    }
    // Each insertion already preserves the final order and cap.
    Ok((interests, total))
}

#[test]
fn wall_box_never_rejects_an_eligible_face() {
    let wall = sop_world::building_close::Wall {
        id: 1,
        bounds: [[-37.25, 5., -129.], [-35., 7., -120.]],
        normal: [1., 0., 0.],
        input: Vec::new(),
        parents: Vec::new(),
        links: Vec::new(),
        shops: Vec::new(),
        plaques: Vec::new(),
        foot: Vec::new(),
    };
    let mut rejected = 0;
    for x in 0..55 {
        for y in [-50., -45., 0., 5., 8., 57., 62.] {
            for z in -64..65 {
                let eye = [-35. + f64::from(x), y, -124. + f64::from(z)];
                let d = wall.distance(eye).unwrap();
                for reach in [42., 50., d] {
                    if outside(&wall.bounds, eye, reach.next_up().next_up()) {
                        assert!(d > reach);
                        rejected += 1;
                    }
                }
            }
        }
    }
    assert!(rejected > 10_000);
}
