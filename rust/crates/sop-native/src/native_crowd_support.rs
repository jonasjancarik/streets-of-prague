//! Cold constructors read the already accepted Source World cohort.
//! Initial-scatter Worlds separately stay strict until live support takes over.
use anyhow::{Result, ensure};
use sop_core::network::{GraphBudget, GraphMemory};
use sop_world::{
    MapIndex,
    streaming::{Cache, Coverage, Replacement, Ticket},
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};

const CAPACITY: usize = sop_world::streaming::NATIVE_CPU_WORLDS;
pub(crate) fn claimed_source_home<T>(cache:&Cache<T>,claimed:&[Option<Ticket>],ticket:Ticket,valid:impl FnOnce(&T)->bool)->bool{
    claimed.contains(&Some(ticket))&&cache.resident(ticket.tile).is_some_and(|r|r.ticket==ticket&&r.payload.as_ref().is_some_and(valid))
}
pub(crate) fn parking_constructor_inputs_ready(pending:bool,mut tickets:impl Iterator<Item=Ticket>,current:impl FnMut(Ticket)->bool)->bool{
    !pending&&tickets.all(current)
}
pub(super) struct SupportPins {
    epoch: u32,
    map: Weak<MapIndex>,
    tickets: Vec<Ticket>,
    published: bool,
    scatter_start: Option<u8>,
    _memory: GraphMemory,
}
impl SupportPins {
    pub(super) fn new(epoch: u32, map: &Arc<MapIndex>, budget: &GraphBudget) -> Result<Self> {
        ensure!(epoch > 0, "Source bootstrap support epoch");
        let memory = budget.reserve_memory(size_of::<Self>() + CAPACITY * size_of::<Ticket>())?;
        let mut tickets = Vec::new();
        tickets.try_reserve_exact(CAPACITY)?;
        ensure!(
            tickets.capacity() == CAPACITY,
            "Source bootstrap support allocation"
        );
        Ok(Self {
            epoch,
            map: Arc::downgrade(map),
            tickets,
            published: false,
            scatter_start: None,
            _memory: memory,
        })
    }
    /// Accepted CPU owners only, no new tile demand or speculative catchment.
    /// Membership uses the existing prepaid CPU ticket vector.
    pub(super) fn capture_cohort<T>(&mut self, cache: &Cache<T>, homes:&[sop_world::streaming::TileId]) -> Result<()> {
        ensure!(
            self.tickets.is_empty() && !self.published,
            "Source constructor cohort already captured"
        );
        // Optional view pages and the previous scene cannot change random draws.
        ensure!(!homes.is_empty() && homes.len()<=CAPACITY,"Source loadNow tile count");
        for (i,&tile) in homes.iter().enumerate() {
            ensure!(!homes[..i].contains(&tile) && cache.resident(tile).is_some_and(|r|r.payload.is_some()),
                "duplicate or missing Source loadNow World at constructor admission");
        }
        self.tickets.extend(homes.iter().map(|&tile|cache.resident(tile).expect("preflighted loadNow World").ticket));
        Ok(())
    }
    pub(super) fn constructor_ground<'a, G: sop_core::play::Ground, T>(
        &'a self,
        cache: &Cache<T>,
        coverage: &'a Coverage,
        ground: &'a G,
    ) -> Result<ConstructorGround<'a, G>> {
        for ticket in &self.tickets {
            ensure!(
                cache
                    .resident(ticket.tile)
                    .is_some_and(|r| r.ticket == *ticket && r.payload.is_some()),
                "Source constructor cohort owner retired"
            );
        }
        Ok(ConstructorGround {
            ground,
            coverage,
            tickets: &self.tickets,
        })
    }
    // The constructor and Traffic prefix is immutable. A spawn cursor can
    // query whole edges, reject an indoor path, then place on another edge.
    // Once the batch has updated the roster, only the actual support probes
    // need those extra tickets through handoff. The next unconsumed region
    // remains independently cpu_required by Streaming, including on a hold.
    pub(super) fn begin_scatter(&mut self) {
        self.scatter_start.get_or_insert(self.tickets.len() as u8);
    }
    pub(super) fn finish_scatter_batch<T>(
        &mut self,
        cache: &Cache<T>,
        coverage: &Coverage,
        positions: impl Iterator<Item = [f64; 2]>,
    ) -> Result<()> {
        ensure!(!self.published, "cannot shrink published scatter support");
        let start = usize::from(self.scatter_start.ok_or_else(||anyhow::anyhow!("scatter support phase"))?);
        ensure!(start <= self.tickets.len(), "scatter support prefix");
        self.capture(cache, coverage, None)?;
        let mut live = [false; CAPACITY];
        live[..start].fill(true);
        // Same 8 m as native_crowd::source_support_ready. Include held and
        // unpictured people. Validate all footprints before changing membership.
        for [x, y] in positions {
            for tile in coverage.source_support([[x-8., y-8.], [x+8., y+8.]])? {
                if let Some(i) = self.tickets.iter().position(|t|t.tile == tile) {
                    live[i] = true;
                }
            }
        }
        let mut keep = live.into_iter();
        self.tickets.retain(|_| keep.next().unwrap());
        Ok(())
    }
    pub(super) fn clear(&mut self) { self.tickets.clear(); self.scatter_start=None; }
    /// Once only at ready && was_constructing, before initial live support.
    /// Parking's real recipe homes have independent current claims by then.
    pub(super) fn release_constructor_membership<T>(&mut self,cache:&Cache<T>,map:&Arc<MapIndex>,epoch:u32)->Result<()>{
        ensure!(self.matches(epoch,map)&&!self.published,"Source constructor completion map/epoch");
        for ticket in &self.tickets{ensure!(cache.resident(ticket.tile).is_some_and(|r|r.ticket==*ticket&&r.payload.is_some()),"Source constructor completion current ticket");}
        self.clear();Ok(())
    }
    pub(super) fn tickets(&self) -> &[Ticket] {
        &self.tickets
    }
    pub(super) fn published(&self) -> bool {
        self.published
    }
    pub(super) fn matches(&self, epoch: u32, map: &Arc<MapIndex>) -> bool {
        self.epoch == epoch && self.map.upgrade().is_some_and(|m| Arc::ptr_eq(&m, map))
    }
    pub(super) fn add(&mut self, ticket: Ticket) -> Result<()> {
        if let Some(old) = self.tickets.iter().find(|old| old.tile == ticket.tile) {
            ensure!(*old == ticket, "Source bootstrap support ticket changed");
            return Ok(());
        }
        ensure!(
            self.tickets.len() < CAPACITY,
            "Source bootstrap support residency envelope"
        );
        self.tickets.push(ticket);
        Ok(())
    }
    pub(super) fn follow_published<T>(
        &mut self,
        cache: &Cache<T>,
        replacement: &Replacement,
    ) -> Result<()> {
        ensure!(
            cache.replacement_published(replacement),
            "Source bootstrap support replacement not published by this cache"
        );
        let ticket = self
            .tickets
            .iter_mut()
            .find(|t| **t == replacement.old() || **t == replacement.next())
            .ok_or_else(|| anyhow::anyhow!("Source bootstrap replacement owner not retained"))?;
        *ticket = replacement.next();
        Ok(())
    }
    pub(super) fn capture<T>(
        &mut self,
        cache: &Cache<T>,
        coverage: &Coverage,
        bounds: Option<[[f64; 2]; 2]>,
    ) -> Result<()> {
        for ticket in &self.tickets {
            ensure!(
                cache
                    .resident(ticket.tile)
                    .is_some_and(|r| r.ticket == *ticket && r.payload.is_some()),
                "Source bootstrap accepted support owner retired"
            );
        }
        let Some(bounds) = bounds else {
            return Ok(());
        };
        ensure!(
            bounds.iter().flatten().all(|v| v.is_finite())
                && (0..2).all(|a| bounds[0][a] <= bounds[1][a]),
            "Source bootstrap chosen support bounds"
        );
        for id in coverage.source_support(bounds)? {
            if let Some(r) = cache.resident(id).filter(|r| r.payload.is_some()) {
                self.add(r.ticket)?;
            }
        }
        Ok(())
    }
    pub(super) fn publish(&mut self, epoch: u32) -> Result<()> {
        ensure!(
            epoch == self.epoch && !self.published,
            "Source bootstrap support publication"
        );
        self.published = true;
        Ok(())
    }
    pub(super) fn completed(&self, epoch: u32) -> bool {
        self.published && self.epoch == epoch
    }
}

/// Only the constructor's loaded grid, never playable actor support. Source
/// missing membership is solid255; the road callback is attached afterwards.
pub(super) struct ConstructorGround<'a, G> {
    ground: &'a G,
    coverage: &'a Coverage,
    tickets: &'a [Ticket],
}
impl<G: sop_core::play::Ground> sop_core::play::Ground for ConstructorGround<'_, G> {
    fn tram_track(&self, x: f64, y: f64, level: i32) -> Option<sop_core::play::TramTrack> {
        if !self.ready(x, y) { return None; }
        self.ground.tram_track(x, y, level)
    }
    fn ready(&self, x: f64, y: f64) -> bool {
        self.coverage
            .at([x, y])
            .is_some_and(|tile| self.tickets.iter().any(|t| t.tile == tile))
            && self.ground.ready(x, y)
    }
    fn crowd_fence(&self, x:f64, y:f64, radius:f64, up:f64, include:&dyn Fn(i32,i32)->bool) -> Result<bool, sop_core::network::NetworkError> {
        self.ground.crowd_fence(x,y,radius,up,&|i,j| {
            include(i,j) && self.tickets.iter().any(|t|t.tile.0==i && t.tile.1==j)
        })
    }
    fn height(&self, _x: f64, _y: f64) -> f64 {
        f64::NAN
    }
    fn solid(&self, x: f64, y: f64) -> bool {
        self.base_cell(x, y) != 0
    }
    fn base_cell(&self, x: f64, y: f64) -> u8 {
        if self.ready(x, y) {
            self.ground.base_cell(x, y)
        } else {
            255
        }
    }
}
