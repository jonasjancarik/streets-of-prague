//! Accepted Worlds encountered by one real cold Source constructor/scatter.
//! This is not a speculative catchment: only an actual chosen query can append
//! a payload. The same full tickets stay required until live fixed-step owners
//! have taken over after publication.
use anyhow::{Result, ensure};
use sop_core::network::{GraphBudget, GraphMemory};
use sop_world::{
    MapIndex,
    streaming::{Cache, Coverage, Replacement, Ticket, TileId},
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};

const CAPACITY: usize = 49;
pub(super) struct SupportPins {
    epoch: u32,
    map: Weak<MapIndex>,
    tickets: Vec<Ticket>,
    published: bool,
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
            _memory: memory,
        })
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
        let lo = coverage
            .at(bounds[0])
            .ok_or_else(|| anyhow::anyhow!("Source bootstrap support outside map"))?;
        let hi = coverage
            .at(bounds[1])
            .ok_or_else(|| anyhow::anyhow!("Source bootstrap support outside map"))?;
        ensure!(
            u64::from(hi.0 - lo.0 + 1) * u64::from(hi.1 - lo.1 + 1) <= 16,
            "Source bootstrap chosen support envelope"
        );
        for i in lo.0..=hi.0 {
            for j in lo.1..=hi.1 {
                if let Some(r) = cache.resident(TileId(i, j)).filter(|r| r.payload.is_some()) {
                    self.add(r.ticket)?;
                }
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
