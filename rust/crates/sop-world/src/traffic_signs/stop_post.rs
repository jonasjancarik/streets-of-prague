//! Source stopSign.ts uses the street case even for overhead impacts.
use super::*;
use crate::models::{stop_bank::Bank, stop_signs::PreparedStopSigns};

impl Post {
    pub fn is_stop(&self) -> bool {
        matches!(self.key.part, Part::Stop(_))
    }

    pub fn radius(&self) -> f64 {
        if self.signal_id().is_some() { 0.1 } else if self.is_stop() { 0.25 } else { 0.5 }
    }

    pub fn stop_reservation_bytes() -> usize {
        size_of::<Self>()
            + 6 * size_of::<usize>()
            + size_of::<[f64; 3]>()
            + size_of::<World>()
            + size_of::<MapIndex>()
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "Actual owner, paid template and accepted kerb placement"
    )]
    pub fn prepare_stop(
        ticket: Ticket,
        world: &Arc<World>,
        world_digest: [u8; 32],
        bank: &Bank,
        template: &PreparedStopSigns,
        key: u32,
        point: [f64; 2],
        angle: f64,
        available: usize,
    ) -> Result<Arc<Self>> {
        ensure!(
            ticket.generation > 0
                && world_digest != [0; 32]
                && available >= Self::stop_reservation_bytes()
                && template.residency()
                && bank.owns(&template.identity())
                && bank.map.strip_suffix("_now").unwrap_or(&bank.map) == world.index.area
                && bank.signs.get(key as usize).is_some_and(|s| s.key == key),
            "stop post Source owners"
        );
        let [x, y] = point;
        let b = world
            .index
            .tile_bounds(ticket.tile)
            .context("actual stop tile")?;
        ensure!(
            world.bounds.iter().zip(b).all(|(a,b)| (a-b).abs() < 1e-8)
                && x >= b[0]
                && y >= b[1]
                && x < b[2]
                && y < b[3]
                && angle.is_finite(),
            "stop post owner bounds"
        );
        // Source sync passes untracked ground(x,y), i.e. heightAt,
        // which may select the lowest reachable deck above terrain.
        let z = sop_core::support::guess(world.as_ref(), x, y).1;
        ensure!(z.is_finite(), "stop sign real surface");
        let root = [x, z, -y];
        let bounds = street_bounds(template, root, angle);
        let source = if (key as usize) < bank.bus_count() {
            bank.catalog
        } else {
            crate::models::stop_bank::tram_catalog(bank.catalog)
        };
        let identity = Key {
            ticket,
            part: Part::Stop(key),
            source,
            metadata: sha256(&angle.to_le_bytes()),
            geometry: PreparedStopSigns::geometry_hash(),
        };
        let result = Arc::new(Self {
            key: identity,
            map: Arc::downgrade(&world.index),
            world: Arc::downgrade(world),
            receipt: Weak::new(),
            source: Weak::new(),
            world_digest,
            mesh: 2,
            part: key,
            range: 0..0,
            vertices: Vec::new(),
            legs: vec![root],
            direction_ids: Vec::new(),
            bounds,
        });
        ensure!(
            result.retained_bytes() <= available,
            "stop post retained descriptor charge"
        );
        Ok(result)
    }
}

// Box3.setFromObject takes the enclosing box of each transformed child box,
// not the outline of the overhead symbol or the union rotated as one box.
fn street_bounds(template: &PreparedStopSigns, root: [f64; 3], angle: f64) -> [[f64; 3]; 2] {
    let (sn, cs) = (angle + std::f64::consts::FRAC_PI_2).sin_cos();
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for range in &template.ranges()[..2] {
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for i in range.clone() {
            let v = template.vertices()[template.indices()[i as usize] as usize].position;
            for k in 0..3 {
                min[k] = min[k].min(f64::from(v[k]));
                max[k] = max[k].max(f64::from(v[k]));
            }
        }
        for x in [min[0], max[0]] {
            for z in [min[2], max[2]] {
                let p = [cs * x + sn * z, 0., cs * z - sn * x];
                for k in [0, 2] {
                    lo[k] = lo[k].min(root[k] + p[k]);
                    hi[k] = hi[k].max(root[k] + p[k]);
                }
            }
        }
        lo[1] = lo[1].min(root[1] + min[1]);
        hi[1] = hi[1].max(root[1] + max[1]);
    }
    [lo, hi]
}
