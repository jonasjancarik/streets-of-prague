//! Resident mapped bins retain their catalogue pose until a physical actor can
//! reach them. Promote the same row before the solve, including current R2
//! admissions which do not have a previous Rapier handle. R1 retains its
//! original Home row set. The native city hands those rows to the same
//! reachability check as neighbouring bins before the first R2 solve. A detached row is never handed back to the tile.
use super::{
    BASE_PROP_CAPACITY, DT, Error, Scene, Ticket, TileId, actors, bins, pins,
};
use glam::DVec3;
use sop_world::native_bins::{Receipt, RigidSource};
use std::sync::Arc;

struct Addition {
    source: RigidSource,
    centre: [f64; 3],
    rotation: [f64; 4],
}

impl Scene {
    pub fn reconcile_bins<'a>(
        &mut self,
        epoch: u64,
        home: TileId,
        input: &actors::Inputs,
        receipt: impl Fn(Ticket) -> Option<&'a Arc<Receipt>>,
    ) -> Result<(), Error> {
        self.check_epoch(epoch)?;
        if self.fault || self.r2.as_ref().is_some_and(|r| r.pending) {
            return Err(Error::ForeignSource);
        }
        let mut next: [Option<Addition>; BASE_PROP_CAPACITY] = std::array::from_fn(|_| None);
        let mut n = 0;
        let mut keep = [0u32; BASE_PROP_CAPACITY];
        let mut kept = 0;
        let mut removed = 0;
        let extent = DVec3::from_array(self.assets.half()).length()
            + DVec3::from_array(self.assets.centre()).length();
        let prediction = self
            .backend
            .world
            .integration_parameters
            .prediction_distance();
        // A vehicle sweep is immutable throughout this pass. Compute its
        // exact validated AABB once, instead of once per bin per vehicle.
        // This scratch is disjoint from the contact and furniture phases.
        type Rows = [[f64; 4]; 256];
        type Sweep = super::furniture_sweep::Sweep<4>;
        const _: () = assert!(3 * (size_of::<Rows>() + size_of::<Sweep>())
            <= super::driver::CONTACT_MEMBERSHIP_SCRATCH_BYTES);
        let mut rows: Rows = [[0.; 4]; 256];
        let mut sweep = Sweep::new();
        let cars = || input.iter().filter(|s| matches!(s.key, actors::Key::Car(_)));
        let mut count = 0;
        for (i, s) in cars().take(rows.len()).enumerate() {
            let a = s.query_aabb(prediction)?;
            let bounds = [a.mins.x - extent, a.mins.z - extent,
                          a.maxs.x + extent, a.maxs.z + extent];
            rows[i] = bounds;
            sweep.add(i, bounds);
            count += 1;
        }
        let interested = |x: f64, y: f64| -> Result<bool, Error> {
            let contains = |f: &pins::Footprint| {
                let [a, b, c, d] = f.bounds;
                x >= a && x <= c && y >= b && y <= d
            };
            // Walker reaches a rotated standing footprint enlarged by the Source
            // cell padding and its own square. The support query includes that
            // reach even across a tile boundary.
            if self.r2_walker_support.as_ref().is_some_and(contains)
                || self.r2_primary_footprints.iter().flatten().any(contains)
                || self
                    .r2_ridden_footprints
                    .iter()
                    .map_while(Option::as_ref)
                    .any(|(_, f)| contains(f))
                || self
                    .r2_rail_footprints
                    .iter()
                    .map_while(Option::as_ref)
                    .any(contains)
            {
                return Ok(true);
            }
            // The grid only reduces candidates. The original inclusive bounds
            // and the unbounded tail of a large roster still decide contact.
            if sweep.any(x, -y, &rows[..count], |b| {
                x >= b[0] && -y >= b[1] && x <= b[2] && -y <= b[3]
            }) {
                return Ok(true);
            }
            if count == rows.len() {
                for s in cars().skip(count) {
                    let a = s.query_aabb(prediction)?;
                    if x >= a.mins.x - extent && x <= a.maxs.x + extent
                        && -y >= a.mins.z - extent && -y <= a.maxs.z + extent
                    {
                        return Ok(true);
                    }
                }
            }
            // Include loose bodies even while sleeping, with linear and
            // angular sweep. A fixed prop alone cannot start a second chain.
            for p in self.props.iter().filter(|p| p.detached && !self.post_suspended(p)) {
                let b = &self.backend.world.bodies[p.body.body];
                let collider = &self.backend.world.colliders[p.body.collider];
                let a = collider.compute_aabb();
                let pad = extent
                    + prediction
                    + DT * (b.linvel().length() + b.angvel().length() * (a.maxs - a.mins).length());
                if x >= a.mins.x - pad
                    && x <= a.maxs.x + pad
                    && -y >= a.mins.z - pad
                    && -y <= a.maxs.z + pad
                {
                    return Ok(true);
                }
            }
            Ok(false)
        };
        let stream_home = self.memory_profile() == super::SceneMemoryProfile::NativeFullCityCache49;
        for p in &self.props {
            let Some(bin) = p.bin() else {
                continue;
            };
            let (centre, q) = self.backend.pose(p.body);
            let position = self
                .assets
                .model_pose(centre, q)
                .map_err(|_| Error::Backend)?[3];
            if (!stream_home && p.home == home)
                || p.detached
                || p.pending_fixing.is_some()
                || interested(position[0], -position[2])?
                || self
                    .backend
                    .world
                    .contact_pairs_with(p.body.collider)
                    .any(|pair| pair.has_any_active_contact())
            {
                *keep.get_mut(kept).ok_or(Error::Limit)? = bin.row();
                kept += 1;
            } else {
                removed += 1;
            }
        }
        let keep = &keep[..kept];
        let mut catalogue = self.catalogue.as_ref();
        for chunk in &self.chunks {
            let ticket = chunk.ticket;
            let visit = if ticket.tile == home { stream_home } else { self.pins.requires(ticket.tile) };
            if !visit {
                continue;
            }
            let r = receipt(ticket).ok_or(Error::StaleTicket)?;
            if r.source_digest() != chunk.digest
                || r.tile() != ticket.tile
                || !r.owns(&chunk.world, r.catalogue())
                || catalogue.is_some_and(|c| !Arc::ptr_eq(c, r.catalogue()))
            {
                return Err(Error::ForeignSource);
            }
            catalogue = Some(r.catalogue());
            for item in r.instances() {
                if keep.contains(&item.row)
                    || !interested(f64::from(item.matrix[12]), -f64::from(item.matrix[14]))?
                {
                    continue;
                }
                let seed = bins::Seed::from_receipt(r.clone(), item.row, &self.assets)
                    .map_err(|_| Error::ForeignSource)?;
                if !sop_world::native_bins::valid_row_id(item.row) {return Err(Error::Limit);}
                if next[..n]
                        .iter()
                        .flatten()
                        .any(|v| v.source.row() == item.row)
                {
                    return Err(Error::DuplicateProp);
                }
                let source =
                    RigidSource::from_receipt(r, item.row).map_err(|_| Error::ForeignSource)?;
                *next.get_mut(n).ok_or(Error::Limit)? = Some(Addition {
                    source,
                    centre: seed.centre(),
                    rotation: seed.rotation(),
                });
                n += 1;
            }
        }
        if n == 0 && removed == 0 {
            return Ok(());
        }
        if self.base_prop_count() - removed + n > self.base_prop_capacity()
            || self.props.len() - removed + n > self.limits.props
        {
            return Err(Error::Limit);
        }

        let backend = &mut self.backend;
        self.props.retain(|p| {
            if p.bin().is_some_and(|b| !keep.contains(&b.row())) {
                backend.remove(p.body);
                false
            } else {
                true
            }
        });
        for add in next.into_iter().flatten() {
            self.admit_bin(add.source, add.centre, add.rotation);
        }
        self.refresh_poses()?;
        // Added bodies seed the same support demand. A missing adjacent tile
        // holds this exact step through the host's normal support path.
        let [a, b] = self.r2_primary_footprints;
        self.prepare_pins_pair(None, None, a, b)
    }
}
