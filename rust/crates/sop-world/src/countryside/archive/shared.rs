//! Reader jobs share only verified immutable PMTiles chunks. Each job still
//! owns and accounts for its four local chunks. No lock spans I/O or hashing.
use crate::streaming::{Cache, TemporaryCpu};
use std::sync::{Arc, Mutex};

const CHUNK: usize = 1024 * 1024;
const MAX: usize = 8;
struct Page {
    digest: [u8; 32],
    bytes: Vec<u8>,
}
pub struct SharedChunks {
    pages: Mutex<[Option<Page>; MAX]>,
    limit: usize,
    _credit: TemporaryCpu,
}

impl SharedChunks {
    pub fn reserve<T>(cache: &Cache<T>) -> Option<Arc<Self>> {
        let worker = crate::tile_job::physics_budget::WorkerBudget::Maximum.bytes();
        let base = size_of::<Self>() + 2 * size_of::<usize>();
        let room = cache.cpu_headroom().saturating_sub(worker + base);
        // Keep most spare capacity available for world and physics demands.
        let limit = (room / (8 * CHUNK)).min(MAX);
        if limit == 0 {
            return None;
        }
        let credit = cache.reserve_temporary_cpu(base + limit * CHUNK)?;
        Some(Arc::new(Self {
            pages: Mutex::new(std::array::from_fn(|_| None)),
            limit,
            _credit: credit,
        }))
    }
    pub(super) fn get(&self, digest: [u8; 32], n: usize) -> Option<Vec<u8>> {
        let mut pages = self.pages.lock().ok()?;
        let i = pages[..self.limit].iter().position(|v| {
            v.as_ref()
                .is_some_and(|p| p.digest == digest && p.bytes.len() == n)
        })?;
        pages[..=i].rotate_right(1);
        Some(pages[0].as_ref()?.bytes.clone())
    }
    pub(super) fn remember(&self, digest: [u8; 32], bytes: &[u8]) {
        if bytes.len() > CHUNK {
            return;
        }
        let Ok(mut pages) = self.pages.lock() else {
            return;
        };
        let pages = &mut pages[..self.limit];
        if pages
            .iter()
            .any(|v| v.as_ref().is_some_and(|p| p.digest == digest))
        {
            return;
        }
        pages.rotate_right(1);
        pages[0] = None;
        pages[0] = Some(Page {
            digest,
            bytes: bytes.to_vec(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::streaming::Budget;

    #[test]
    fn small_profiles_keep_worker_room_and_eviction_releases_the_paid_slots() {
        let worker = crate::tile_job::physics_budget::WorkerBudget::Maximum.bytes();
        let make = |room| {
            Cache::<()>::new(Budget {
                cpu_bytes: worker + room,
                ..Default::default()
            })
            .unwrap()
        };
        assert!(SharedChunks::reserve(&make(0)).is_none());
        let cache = make(17 * CHUNK);
        let before = cache.cpu_headroom();
        let shared = SharedChunks::reserve(&cache).unwrap();
        assert_eq!(shared.limit, 2);
        let held = before - cache.cpu_headroom();
        assert_eq!(
            held,
            2 * CHUNK + size_of::<SharedChunks>() + 2 * size_of::<usize>()
        );
        let worker_credit = cache.reserve_temporary_cpu(worker).unwrap();
        for i in [1, 2] {
            shared.remember([i; 32], &[i; 16]);
        }
        assert!(shared.get([1; 32], 15).is_none());
        let mut local = shared.get([1; 32], 16).unwrap();
        local[0] = 9;
        shared.remember([3; 32], &[3; 16]);
        assert!(shared.get([2; 32], 16).is_none());
        assert_eq!(shared.get([1; 32], 16).unwrap(), [1; 16]);
        assert_eq!(shared.get([3; 32], 16).unwrap(), [3; 16]);
        assert_ne!(local[0], 1);
        drop(worker_credit);
        drop(shared);
        assert_eq!(cache.cpu_headroom(), before);
        assert_eq!(
            SharedChunks::reserve(&make(128 * CHUNK)).unwrap().limit,
            MAX
        );
    }
}
