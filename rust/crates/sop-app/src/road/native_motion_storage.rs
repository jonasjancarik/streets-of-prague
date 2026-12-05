//! Actual retained ownership of Motion's CPU buffers. Cache is the Native and
//! shared browser source owner; existing standalone/MVP hosts may pass their
//! real Graph owner. Neither path manufactures a fallback budget.
use super::{Error, Limits, NativeMotion};
use sop_core::network::{GraphBudget, GraphMemory};
use sop_world::streaming::{Cache, TemporaryCpu};
use std::sync::Arc;
pub enum Storage {
    Cache(Arc<TemporaryCpu>),
    Graph(GraphMemory),
}
impl Storage {
    pub fn cache<T>(cache: &Cache<T>, limits: Limits) -> Result<Self, Error> {
        let bytes = NativeMotion::preparation_bytes(limits)?;
        Ok(Self::Cache(Arc::new(
            cache.reserve_temporary_cpu(bytes).ok_or(Error::Limit)?,
        )))
    }
    pub fn shared_cache(credit: Arc<TemporaryCpu>, limits: Limits) -> Result<Self, Error> {
        if credit.bytes() < NativeMotion::preparation_bytes(limits)? {
            return Err(Error::Limit);
        }
        Ok(Self::Cache(credit))
    }
    pub fn graph(budget: &GraphBudget, limits: Limits) -> Result<Self, Error> {
        let bytes = NativeMotion::preparation_bytes(limits)?;
        Ok(Self::Graph(
            budget.reserve_memory(bytes).map_err(|_| Error::Limit)?,
        ))
    }
    pub fn bytes(&self) -> usize {
        match self {
            Self::Cache(p) => p.bytes(),
            Self::Graph(p) => p.bytes(),
        }
    }
}
/// Pinned Rust HashMap/HashSet allocation upper bound, before try_reserve.
/// Full IDs are keys; no parked raw slot indexes a primary-only array.
pub(super) fn table_bytes<T>(entries: usize) -> Result<usize, Error> {
    if entries == 0 {
        return Ok(0);
    }
    let buckets = entries
        .max(2)
        .checked_next_power_of_two()
        .and_then(|n| n.checked_mul(2))
        .ok_or(Error::Limit)?;
    buckets
        .checked_mul(std::mem::size_of::<T>() + 1)
        .and_then(|n| n.checked_add(32))
        .ok_or(Error::Limit)
}
pub(super) fn retained_table_bytes<T>(capacity: usize) -> usize {
    if capacity == 0 {
        return 0;
    }
    let buckets = (capacity * 8).div_ceil(7).next_power_of_two();
    buckets * (std::mem::size_of::<T>() + 1) + 32
}
