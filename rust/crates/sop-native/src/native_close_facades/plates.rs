//! Source StreetPlates.update. Only the winning plaque changes. A different
//! page's previous owner stays authoritative until its replacement publishes.
use super::{Complete, Ticket, WALLS};
use std::sync::Arc;

pub(super) const LIMIT: usize = WALLS * 4;
pub(super) const BYTES: usize = LIMIT
    * (std::mem::size_of::<Choice<'static>>()
        + 2 * (std::mem::size_of::<(Ticket, String)>() + 256));

struct Choice<'a> {
    key: &'a str,
    rank: (f64, f32, f32),
    owner: (Ticket, u32, usize),
    published: u64,
}

#[derive(Default)]
pub(super) struct Corners<'a>(Vec<Choice<'a>>);

impl<'a> Corners<'a> {
    pub(super) fn select(selected: &'a [Arc<Complete>], rows: &[super::Row]) -> Self {
        let count = selected
            .iter()
            .map(|c| c.labels.streets.len())
            .sum::<usize>();
        debug_assert!(count <= LIMIT);
        let mut corners = Self(Vec::with_capacity(count));
        for c in selected {
            let k = &c.primary.key;
            let published = rows.iter().find(|r| r.key == *k)
                .and_then(|r| r.plate_order).unwrap_or(u64::MAX);
            for (i, p) in c.labels.streets.iter().enumerate() {
                let [x, _, z] = c.primary.facade.complete().plate_mounts()[p.mount];
                corners.offer(Choice {
                    key: &p.key,
                    rank: (p.distance, x, z),
                    owner: (k.ticket, k.wall, i),
                    published,
                });
            }
        }
        corners
    }

    fn offer(&mut self, choice: Choice<'a>) {
        if let Some(old) = self.0.iter_mut().find(|c| c.key == choice.key) {
            if choice.rank < old.rank || (choice.rank == old.rank && choice.published < old.published) {
                *old = choice;
            }
        } else {
            self.0.push(choice);
        }
    }

    pub(super) fn mask(&self, ticket: Ticket, wall: u32, live: &[(Ticket, String)]) -> u8 {
        let mut mask = 0;
        for c in &self.0 {
            let (page, id, index) = c.owner;
            if page == ticket
                && wall == id
                && !live.iter().any(|(t, key)| *t != ticket && key == c.key)
            {
                mask |= 1 << index;
            }
        }
        mask
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::TileId;
    #[test]
    fn closest_then_x_then_z_with_independent_corners_and_page_handoff() {
        let a = Ticket {
            tile: TileId(51, 57),
            generation: 1,
        };
        let b = Ticket {
            tile: TileId(52, 57),
            generation: 2,
        };
        let mut corners = Corners::default();
        let badge = |rank, owner| Choice {
            key: "corner",
            published: u64::MAX,
            rank,
            owner,
        };
        corners.offer(badge((9., 1., 0.), (a, 1, 0)));
        corners.offer(Choice {
            key: "other",
            published: u64::MAX,
            rank: (8., 4., 3.),
            owner: (a, 1, 1),
        });
        assert_eq!(corners.mask(a, 1, &[]), 3);
        corners.offer(badge((8., 9., 8.), (a, 2, 2)));
        assert_eq!(corners.mask(a, 1, &[]), 2);
        assert_eq!(corners.mask(a, 2, &[]), 4);
        corners.offer(badge((8., 8., 9.), (a, 2, 3)));
        assert_eq!(corners.mask(a, 2, &[]), 8);
        corners.offer(badge((8., 8., 7.), (b, 9, 0)));
        let old = [(a, String::from("corner"))];
        assert_eq!(corners.mask(b, 9, &old), 0);
        assert_eq!(corners.mask(a, 2, &old), 0);
        assert_eq!(corners.mask(a, 1, &old), 2);
        assert_eq!(corners.mask(b, 9, &[]), 1);
        // Camera distance and the ticket's lexical order cannot displace
        // a previously published offer of exactly the same rank.
        corners.offer(badge((8., 8., 7.), (a, 1, 0)));
        assert_eq!(corners.mask(b, 9, &[]), 1);
        corners.offer(Choice { published: 12, ..badge((8., 8., 7.), (a, 1, 0)) });
        corners.offer(Choice { published: 9, ..badge((8., 8., 7.), (b, 9, 0)) });
        corners.offer(Choice { published: 12, ..badge((8., 8., 7.), (a, 1, 0)) });
        assert_eq!(corners.mask(b, 9, &[]), 1);
        let mut retired = Corners::default();
        retired.offer(badge((9., 1., 0.), (a, 1, 0)));
        assert_eq!(retired.mask(a, 1, &[(b, String::from("corner"))]), 0);
        assert_eq!(retired.mask(a, 1, &[]), 1);
    }
}
