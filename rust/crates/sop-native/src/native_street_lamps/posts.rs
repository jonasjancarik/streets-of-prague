//! Source post offers use the same qualified placement functions as the frame.
use super::*;
use crate::native_lamp_post_source::{Lamp, Origin, Owner, Style};
impl State {
    pub(crate) fn post_revision(&self) -> [u64; 2] {
        [self.owner_revision, self.last.as_ref().map_or(0, |p| p.2)]
    }
    pub(crate) fn set_post_down(&mut self, down: [Option<Origin>; 32]) {
        if self.post_down != down {
            // Damage is uncommon. Preserve holes and source identities,
            // but skip the unused tail on every pole, light and shadow.
            self.post_down_end = down.iter().rposition(Option::is_some).map_or(0, |i| i + 1);
            self.post_down = down;
            self.last = None;
        }
    }
    fn post_origin(row: Row) -> Origin {
        if row.id < crate::native_generated_lamps::FIRST {
            Origin::Survey { row: row.id }
        } else {
            Origin::Generated {
                point: row.point.map(f64::to_bits),
                kind: row.kind,
            }
        }
    }
    pub(crate) fn post_is_down(&self, row: Row) -> bool {
        self.post_down_end != 0
            && self.post_down[..self.post_down_end].contains(&Some(Self::post_origin(row)))
    }
    pub(crate) fn post_offers(
        &self,
        source: &Loaded,
        env: &impl Environment,
        capacity: usize,
        visit_bounds: impl FnOnce(&mut crate::native_physics::wire_poles::LampVisitor<'_>),
        retained: &[Arc<Lamp>],
    ) -> Result<arrayvec::ArrayVec<Arc<Lamp>, 32>> {
        let mut out = arrayvec::ArrayVec::<_, 32>::new();
        let capacity = capacity.min(out.capacity());
        let mut work = 0;
        let mut error = None;
        visit_bounds(&mut |bounds, root, reaches| {
            if error.is_some() {
                return;
            }
            let result = (|| -> Result<()> {
                let mut offer = |mut row: Row| -> Result<()> {
                    charge(&mut work)?;
                    if !Lamp::eligible(row.kind) {
                        return Ok(());
                    }
                    if row.id < crate::native_generated_lamps::FIRST
                        && let Some(p) = self
                            .positions
                            .iter()
                            .find(|p| p.id == row.id && p.order > 0)
                    {
                        row.point = p.point;
                    }
                    if row.point[0] < bounds[0]
                        || row.point[0] > bounds[2]
                        || row.point[1] < bounds[1]
                        || row.point[1] > bounds[3]
                        || !reaches(row.point)
                        || out
                            .iter()
                            .any(|l: &Arc<Lamp>| l.key().origin == Self::post_origin(row))
                    {
                        return Ok(());
                    }
                    if row.id >= crate::native_generated_lamps::FIRST {
                        ensure!(
                            self.generated.owns_post(row),
                            "actual generated post owner retired"
                        );
                    }
                    let (ticket, world, digest) = env.post_owner(row.point)?;
                    let owner = Owner {
                        ticket,
                        world: &world,
                        digest,
                    };
                    if let Some(old) = retained.iter().find(|p| {
                        p.key().origin == Self::post_origin(row)
                            && p.owner_current(
                                &source.survey,
                                source.lit.as_ref(),
                                row,
                                &owner,
                                &source.models,
                            )
                    }) {
                        if (root - old.ground()).abs() <= 2.5 {
                            ensure!(
                                out.len() < capacity,
                                "complete lamp contact interest exceeds SAME32 props"
                            );
                            out.push(old.clone());
                        }
                        return Ok(());
                    }
                    let below = env
                        .terrain(row.point)
                        .context("lamp post actual Source terrain pending")?;
                    let mut deck = self.generated.lamp(row.id).and_then(|l| l.deck);
                    if deck.is_none() && !self.generated.on_bridge_road(row.point,&mut work)? {
                        'rings: for r in [0., 2.] {
                            for j in 0..if r == 0. { 1 } else { 8 } {
                                charge(&mut work)?;
                                let a = j as f64 * std::f64::consts::TAU / 8.;
                                if let Some(h) = env.deck([
                                    row.point[0] + a.cos() * r,
                                    row.point[1] + a.sin() * r,
                                ])? {
                                    deck = Some(h);
                                    break 'rings;
                                }
                            }
                        }
                    }
                    let ground = deck.unwrap_or(below);
                    if (root - ground).abs() > 2.5 {
                        return Ok(());
                    }
                    let known = env.facing(row.point, &mut work)?;
                    let angle =
                        known.unwrap_or_else(|| hash_seed(seed(row)) * std::f64::consts::TAU);
                    let style = Style {
                        ground,
                        angle,
                        model: model(row).context("actual post canonical model absent")?,
                    };
                    ensure!(
                        out.len() < capacity,
                        "complete lamp contact interest exceeds SAME32 props"
                    );
                    let post = if row.id < crate::native_generated_lamps::FIRST {
                        Lamp::survey(&source.survey, row, owner, &source.models, style)?
                    } else {
                        Lamp::generated(
                            &source.survey,
                            source
                                .lit
                                .as_ref()
                                .context("actual generated lamp lit recipe absent")?,
                            row,
                            owner,
                            &source.models,
                            style,
                            |r| self.generated.owns_post(r),
                        )?
                    };
                    out.push(post);
                    Ok(())
                };
                let min = [
                    (bounds[0] / 100.).floor() as i64,
                    (bounds[1] / 100.).floor() as i64,
                ];
                let max = [
                    (bounds[2] / 100.).floor() as i64,
                    (bounds[3] / 100.).floor() as i64,
                ];
                ensure!(
                    (max[0] - min[0] + 1) * (max[1] - min[1] + 1) <= 9,
                    "actual lamp post source-cell work envelope"
                );
                for x in min[0]..=max[0] {
                    for y in min[1]..=max[1] {
                        for row in source.survey.cell_rows(x, y)? {
                            offer(row)?;
                        }
                    }
                }
                for p in &self.positions {
                    if p.order > 0
                        && let Ok(i) = source.survey.rows().binary_search_by_key(&p.id, |r| r.id)
                    {
                        let mut row = source.survey.rows()[i];
                        row.point = p.point;
                        offer(row)?;
                    }
                }
                self.generated.post_rows(bounds, offer)?;
                Ok(())
            })();
            if let Err(e) = result {
                error = Some(e);
            }
        });
        if let Some(e) = error {
            return Err(e);
        }
        Ok(out)
    }
}
