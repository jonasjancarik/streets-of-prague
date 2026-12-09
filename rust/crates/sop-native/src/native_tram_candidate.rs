//! Private, unpublished service preparation. The live Source contact phase is
//! deliberately not cached: publication moves this same owner out of Candidate.
use crate::{native_traffic::NativeTraffic, native_tram_service};
use anyhow::{Context, Result, ensure};
use sop_core::network::{GraphBudget, GraphMemory};
use sop_world::streaming::TemporaryCpu;
use std::mem::size_of;

pub struct Candidate {
    owner: native_tram_service::State,
    staging: Option<TemporaryCpu>,
    frozen_at: Option<[u64; 2]>,
    _memory: GraphMemory,
}
impl Candidate {
    const fn metadata_bytes() -> usize {
        // State pays its own complete inline/heap storage. Pay the entire
        // additional wrapper, including this reservation and staging handle.
        size_of::<Self>() - size_of::<native_tram_service::State>()
    }

    pub(crate) fn new(
        staging: Option<TemporaryCpu>,
        budget: &GraphBudget,
        construct: impl FnOnce() -> Result<native_tram_service::State>,
    ) -> Result<Self> {
        // This credit must precede every genuine Source constructor RNG draw.
        let memory = budget.reserve_memory(Self::metadata_bytes())?;
        let owner = construct()?;
        let retained = owner
            .retained_bytes()
            .checked_add(Self::metadata_bytes())
            .context("tram candidate retained byte overflow")?;
        ensure!(
            retained <= native_tram_service::RUNTIME_STAGING_BYTES,
            "actual tram runtime exceeded staged bound"
        );
        Ok(Self {
            owner,
            staging,
            frozen_at: None,
            _memory: memory,
        })
    }

    pub(crate) fn initial_traffic(
        &mut self,
        traffic: &mut NativeTraffic,
        budget: &GraphBudget,
        at: [f64; 2],
    ) -> Result<()> {
        // Each separate cold/menu Traffic owner still pays, validates and copies
        // its full rail snapshot on EVERY attempt, including graph/support waits.
        traffic.prepare_trams(budget)?;
        let key = at.map(f64::to_bits);
        if self.frozen_at != Some(key) {
            // A fallible refreeze may invalidate the old buffers. Never retain a
            // successful stamp across that attempt, even if the caller retries.
            self.frozen_at = None;
            self.owner.freeze_bodies(at, 430.)?;
            self.frozen_at = Some(key);
        }
        // Candidate exposes no mutable owner: its service, epoch, ride, physics
        // and picture support cannot change before publication. freeze_bodies
        // reads no Ground/world revision. Reuse ONLY this successful snapshot;
        // all real constructor callbacks and the later live phases still run.
        traffic.set_trams(self.owner.obstacles(), &self.owner.ride)?;
        Ok(())
    }

    pub(crate) fn into_parts(self) -> (native_tram_service::State, Option<TemporaryCpu>) {
        // The caller retains staging until the previous live owner is dropped.
        (self.owner, self.staging)
    }
}

#[cfg(test)]
#[path = "native_tram_candidate_tests.rs"]
mod tests;
