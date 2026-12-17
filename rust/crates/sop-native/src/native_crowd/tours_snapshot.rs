//! One Tours phase's exact current query roster. Weak Worlds never pin obsolete
//! geometry. The paid Cache lease authenticates the real ledger, not an address.
use sop_core::network::NetworkError as Error;
use sop_world::{
    MapIndex,
    bounded::World,
    streaming::{Cache, TemporaryCpu, Ticket},
    tile_job::PreparedTile,
};
use std::{
    mem::size_of,
    sync::{Arc, Weak},
};
#[cfg(target_arch="wasm32")]
const PAGES: usize = 49;
#[cfg(not(target_arch="wasm32"))]
const PAGES: usize = sop_world::streaming::NATIVE_CPU_WORLDS;
struct Page<W = World> {
    ticket: Ticket,
    world: Weak<W>,
    revisions: [Option<u64>; 4],
}
impl<W> Page<W> {
    fn new(ticket: Ticket, world: &Arc<W>, revisions: [Option<u64>; 4]) -> Self {
        Self {
            ticket,
            world: Arc::downgrade(world),
            revisions,
        }
    }
    fn matches(&self, ticket: Ticket, world: &Arc<W>, revisions: [Option<u64>; 4]) -> bool {
        self.ticket == ticket
            && self.world.ptr_eq(&Arc::downgrade(world))
            && self.revisions == revisions
    }
}
fn revisions(w: &World) -> [Option<u64>; 4] {
    [
        w.standing.as_ref().map(|s| s.occupancy_revision()),
        w.shelters.as_ref().map(|s| s.revision()),
        w.traffic_signs.get().map(|s| s.occupancy.revision()),
        w.fence_sections.get().map(|s| s.count() as u64),
    ]
}
pub(crate) struct Snapshot {
    pages: [Option<Page>; PAGES],
    len: usize,
    joined: [u64; 3],
    generation: u64,
    allocation: TemporaryCpu,
}
impl Snapshot {
    pub(crate) fn new(cache: &Cache<PreparedTile>) -> Result<Option<Box<Self>>, Error> {
        if cache.tile_limit() > PAGES {
            return Err(Error::Limit("Source Tours current page metadata"));
        }
        let bytes = 2 * size_of::<Self>() + 128;
        let Some(allocation) = cache.reserve_temporary_cpu(bytes) else {
            return Ok(None);
        };
        let mut out = Box::new(Self {
            pages: std::array::from_fn(|_| None),
            len: 0,
            joined: [0; 3],
            generation: 0,
            allocation,
        });
        out.allocation
            .shrink_to(size_of::<Self>() + 128)
            .map_err(|_| Error::Invalid("Source Tours current metadata invoice"))?;
        Ok(Some(out))
    }
    pub(crate) fn retained_bytes(&self) -> usize {
        size_of::<Self>()
    }
    pub(crate) fn current(
        &self,
        map: &Arc<MapIndex>,
        cache: &Cache<PreparedTile>,
        joined: [u64; 3],
    ) -> Result<bool, Error> {
        if !cache.owns_temporary_cpu(&self.allocation) {
            return Err(Error::Invalid("Source Tours foreign query cache"));
        }
        if self.joined != joined {
            return Ok(false);
        }
        let mut count = 0;
        for r in cache.residents().filter(|r| r.payload.is_some()) {
            let p = r.payload.as_ref().unwrap();
            if !Arc::ptr_eq(map, &p.world.index) {
                return Err(Error::Invalid("Source Tours foreign query map"));
            }
            if self
                .pages
                .get(count)
                .and_then(Option::as_ref)
                .is_none_or(|old| !old.matches(r.ticket, &p.world, revisions(&p.world)))
            {
                return Ok(false);
            }
            count += 1;
        }
        Ok(count == self.len)
    }
    pub(crate) fn sync(
        &mut self,
        map: &Arc<MapIndex>,
        cache: &Cache<PreparedTile>,
        joined: [u64; 3],
    ) -> Result<u64, Error> {
        if self.current(map, cache, joined)? {
            return Ok(self.generation);
        }
        let next = self
            .generation
            .checked_add(1)
            .ok_or(Error::Limit("Source Tours query generation"))?;
        // Validate the complete current map/roster before replacing its witness.
        let mut count = 0;
        for r in cache.residents().filter(|r| r.payload.is_some()) {
            if !Arc::ptr_eq(map, &r.payload.as_ref().unwrap().world.index) {
                return Err(Error::Invalid("Source Tours foreign query map"));
            }
            count += 1;
        }
        if count > PAGES {
            return Err(Error::Limit("Source Tours current page metadata"));
        }
        self.pages.fill_with(|| None);
        for (i, r) in cache
            .residents()
            .filter(|r| r.payload.is_some())
            .enumerate()
        {
            let world = &r.payload.as_ref().unwrap().world;
            self.pages[i] = Some(Page::new(r.ticket, world, revisions(world)));
        }
        self.len = count;
        self.joined = joined;
        self.generation = next;
        Ok(next)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::{Budget, TileId};
    #[test]
    fn exact_owner_ticket_and_optional_occupancy_key_never_accepts_foreign_or_missing_presence() {
        let world = Arc::new(());
        let foreign = Arc::new(());
        let ticket = Ticket {
            tile: TileId(1, 2),
            generation: 3,
        };
        let rev = [Some(0), Some(2), None, Some(1)];
        let page = Page::new(ticket, &world, rev);
        assert!(page.matches(ticket, &world, rev));
        assert!(!page.matches(ticket, &foreign, rev));
        assert!(!page.matches(
            Ticket {
                generation: 4,
                ..ticket
            },
            &world,
            rev
        ));
        for i in 0..rev.len() {
            let mut changed = rev;
            changed[i] = Some(changed[i].unwrap_or(0) + 1);
            assert!(!page.matches(ticket, &world, changed));
        }
        let mut installed = rev;
        installed[2] = Some(0);
        assert!(!page.matches(ticket, &world, installed));
        let mut absent = rev;
        absent[0] = None;
        assert!(!page.matches(ticket, &world, absent));
        drop(world);
        assert!(page.world.upgrade().is_none());
        assert!(!page.matches(ticket, &foreign, rev));
    }
    #[test]
    fn metadata_refusal_and_foreign_cache_use_actual_original_ledger() {
        let low = Cache::<PreparedTile>::new(Budget {
            tiles: 1,
            jobs: 1,
            cpu_bytes: 1,
            gpu_bytes: 1,
        })
        .unwrap();
        assert!(Snapshot::new(&low).unwrap().is_none());
        assert_eq!(low.counts().cpu_bytes, 0);
        let cache = Cache::<PreparedTile>::new(Budget {
            tiles: 49,
            jobs: 1,
            cpu_bytes: 64 * 1024,
            gpu_bytes: 1,
        })
        .unwrap();
        let foreign = Cache::<PreparedTile>::new(Budget {
            tiles: 49,
            jobs: 1,
            cpu_bytes: 64 * 1024,
            gpu_bytes: 1,
        })
        .unwrap();
        let snapshot = Snapshot::new(&cache).unwrap().unwrap();
        assert!(cache.owns_temporary_cpu(&snapshot.allocation));
        assert!(!foreign.owns_temporary_cpu(&snapshot.allocation));
        assert_eq!(snapshot.allocation.bytes(), size_of::<Snapshot>() + 128);
        eprintln!(
            "actual Tours snapshot={} Page={} retainedCredit={} construction={}",
            size_of::<Snapshot>(),
            size_of::<Page>(),
            snapshot.allocation.bytes(),
            2 * size_of::<Snapshot>() + 128
        );
        drop(snapshot);
        assert_eq!(cache.counts().cpu_bytes, 0);
    }
}
