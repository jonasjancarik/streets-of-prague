//! Removable market counters and tent feet in the same scene as the street.
use super::{Error, Scene, Ticket};
use rapier3d_f64::{
    math::Vector,
    prelude::{ColliderBuilder, ColliderHandle},
};

pub(super) struct Pitch {
    pub ticket: Ticket,
    pose: [f64; 4],
    pub(super) handles: [ColliderHandle; 3],
}
impl Scene {
    pub fn sync_markets(
        &mut self,
        epoch: u64,
        desired: &[(Ticket, [f64; 4])],
    ) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        if self.fault || self.r2_pending_contacts() {
            return Err(Error::ForeignSource);
        }
        if desired.len() > 59
            || desired.iter().any(|(t, p)| {
                !p.iter().all(|v| v.is_finite()) || !self.tickets().any(|id| id == *t)
            })
        {
            return Err(Error::Invalid);
        }
        let keep = |s: &Pitch| desired.contains(&(s.ticket, s.pose));
        let wanted = desired.len();
        if self.static_colliders() - 3 * self.markets.len() + 3 * wanted > self.limits.colliders {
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
            for h in p.handles {
                self.backend.remove_static(h);
            }
            false
        });
        for &(ticket, pose) in desired {
            if self
                .markets
                .iter()
                .any(|p| p.ticket == ticket && p.pose == pose)
            {
                continue;
            }
            let [x, y, z, angle] = pose;
            let (s, c) = angle.sin_cos();
            let handles = [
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
                self.backend.insert_static(shape)
            });
            self.markets.push(Pitch {
                ticket,
                pose,
                handles,
            });
        }
        Ok(())
    }
}
