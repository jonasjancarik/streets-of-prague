//! Removable market counters and tent feet in the same scene as the street.
use super::{Error, Scene, Ticket};
use rapier3d_f64::{
    math::Vector,
    prelude::{ColliderBuilder, ColliderHandle},
};
use sop_world::festive::{Obstacle, Shape};

pub(super) struct Pitch {
    pub ticket: Ticket,
    pose: [f64; 4],
    shape: Shape,
    pub(super) handles: [Option<ColliderHandle>; 3],
}
impl Scene {
    pub(super) fn market_count(&self) -> usize {
        self.markets
            .iter()
            .map(|p| if p.shape == Shape::Tent { 3 } else { 1 })
            .sum()
    }
    pub fn sync_markets(&mut self, epoch: u64, desired: &[Obstacle]) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        if self.fault || self.r2_pending_contacts() {
            return Err(Error::ForeignSource);
        }
        if desired.len() > 100
            || desired.iter().any(
                |Obstacle {
                     ticket: t,
                     pose: p,
                     shape,
                 }| {
                    matches!(shape,Shape::Fence(r) if !r.is_finite() || *r<=0.)
                        || !p.iter().all(|v| v.is_finite())
                        || !self.tickets().any(|id| id == *t)
                },
            )
        {
            return Err(Error::Invalid);
        }
        let keep = |s: &Pitch| {
            desired.contains(&Obstacle {
                ticket: s.ticket,
                pose: s.pose,
                shape: s.shape,
            })
        };
        let wanted = desired.len();
        if self.static_colliders() - self.market_count()
            + desired
                .iter()
                .map(|p| if p.shape == Shape::Tent { 3 } else { 1 })
                .sum::<usize>()
            > self.limits.colliders
        {
            return Err(Error::Limit);
        }
        self.markets
            .try_reserve_exact(wanted.saturating_sub(self.markets.len()))
            .map_err(|_| Error::Limit)?;
        if self.markets.len() == wanted && self.markets.iter().all(keep) {
            return Ok(());
        }
        self.backend.source_changed();
        self.markets.retain(|p| {
            if keep(p) {
                return true;
            }
            for h in p.handles.into_iter().flatten() {
                self.backend.remove_static(h);
            }
            false
        });
        for &Obstacle {
            ticket,
            pose,
            shape,
        } in desired
        {
            if self
                .markets
                .iter()
                .any(|p| p.ticket == ticket && p.pose == pose && p.shape == shape)
            {
                continue;
            }
            let [x, y, z, angle] = pose;
            let (s, c) = angle.sin_cos();
            let handles = match shape {
                Shape::Fence(r) => [
                    Some(
                        self.backend.insert_static(
                            ColliderBuilder::cylinder(0.525, r)
                                .translation(Vector::new(x, z + 0.525, -y))
                                .friction(0.7)
                                .restitution(0.25)
                                .build(),
                        ),
                    ),
                    None,
                    None,
                ],
                Shape::Hut => [
                    Some(
                        self.backend.insert_static(
                            ColliderBuilder::cuboid(1.6, 1.125, 1.2)
                                .translation(Vector::new(x, z + 1.125, -y))
                                .rotation(Vector::Y * angle)
                                .friction(0.7)
                                .restitution(0.25)
                                .build(),
                        ),
                    ),
                    None,
                    None,
                ],
                Shape::Tent => [
                    (0., 0.625, 1.39, 0.365, 0.5),
                    (-1.41, -0.91, 0.04, 0.04, 1.1),
                    (1.41, -0.91, 0.04, 0.04, 1.1),
                ]
                .map(|(a, b, w, d, h)| {
                    let shape = ColliderBuilder::cuboid(w, h, d)
                        .translation(Vector::new(x + a * c + b * s, z + h, -y - a * s + b * c))
                        .rotation(Vector::Y * angle)
                        .friction(0.7)
                        .restitution(0.25)
                        .build();
                    Some(self.backend.insert_static(shape))
                }),
            };
            self.markets.push(Pitch {
                ticket,
                pose,
                shape,
                handles,
            });
        }
        Ok(())
    }
}
