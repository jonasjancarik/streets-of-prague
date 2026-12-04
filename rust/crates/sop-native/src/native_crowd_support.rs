//! Completed constructor queries are an evictable warm set; initial-scatter
//! Worlds remain strict until live support owners take over.
//! This is not a speculative catchment: only an actual chosen query can append
//! a payload. The same full tickets stay required until live fixed-step owners
//! have taken over after publication.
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
    pub(super) fn retain_current<T>(&mut self, cache: &Cache<T>) {
        self.tickets.retain(|t| cache.resident(t.tile).is_some_and(|r| r.ticket == *t && r.payload.is_some()));
    }
    pub(super) fn clear(&mut self) { self.tickets.clear(); }
    pub(super) fn capture_warm<T>(&mut self, cache: &Cache<T>, coverage: &Coverage, bounds: [[f64;2];2]) -> Result<()> {
        self.retain_current(cache);
        for id in coverage.source_support(bounds)? {
            if let Some(r) = cache.resident(id).filter(|r| r.payload.is_some()) {
                if let Some(at) = self.tickets.iter().position(|t| t.tile == id) { self.tickets.remove(at); }
                if self.tickets.len() == CAPACITY { self.tickets.remove(0); }
                self.tickets.push(r.ticket);
            }
        }
        Ok(())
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

/// Reuse only already-current completed queries. Never load a warm-only page,
/// displace required support, or spend the next cooker's measured reserve.
pub(crate) fn append_warm<T>(cache: &Cache<T>, tickets: impl DoubleEndedIterator<Item=Ticket>, demand: &mut Vec<sop_world::streaming::Demand>, cpu_reserve: usize, gpu_reserve: usize) {
    let kept = |tile| demand.iter().any(|d| d.tile == tile);
    let dropped_cpu = cache.residents().filter(|r| !kept(r.ticket.tile)).map(|r| r.cpu_bytes).sum::<usize>();
    let kept_gpu = cache.residents().filter(|r| kept(r.ticket.tile)).map(|r| r.gpu_bytes).sum::<usize>();
    let mut cpu = cache.cpu_headroom().saturating_add(dropped_cpu).saturating_sub(cpu_reserve);
    let mut gpu = cache.gpu_limit().saturating_sub(kept_gpu).saturating_sub(gpu_reserve);
    for (age, ticket) in tickets.rev().enumerate() {
        if demand.len() >= CAPACITY { break; }
        if demand.iter().any(|d| d.tile == ticket.tile) { continue; }
        let Some(r) = cache.resident(ticket.tile).filter(|r| r.ticket == ticket && r.payload.is_some()) else { continue; };
        if r.cpu_bytes > cpu || r.gpu_bytes > gpu { continue; }
        cpu -= r.cpu_bytes; gpu -= r.gpu_bytes;
        demand.push(sop_world::streaming::Demand {tile: ticket.tile, required: false, priority: 1_000_000 + age as u64});
    }
}
