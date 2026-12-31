//! A crowd survey takes many quarter-metre samples from the same resident.
//! Borrow its owners only until this synchronous update returns. Cell answers,
//! road masks, landmark readiness and detached-row checks remain point queries.
use super::{Cache, Coverage, Ground, PreparedTile, Streaming, Ticket, TileId, World, landmarks::BaseCell};
use crate::native_benches::State as Benches;
use sop_world::native_benches::Receipt;
use std::cell::Cell;

#[derive(Clone, Copy)]
struct Page<'a> {
    ticket: Ticket,
    world: &'a World,
    benches: Option<&'a Receipt>,
}

struct Pages<'a> {
    coverage: &'a Coverage,
    residents: &'a Cache<PreparedTile>,
    benches: &'a Benches,
    slots: [Cell<Option<Page<'a>>>; 16],
}
const _: () = assert!(std::mem::size_of::<Pages<'static>>() <= 640);

impl<'a> Pages<'a> {
    fn new(coverage: &'a Coverage, residents: &'a Cache<PreparedTile>, benches: &'a Benches) -> Self {
        Self { coverage, residents, benches, slots: Default::default() }
    }

    fn page(&self, id: TileId) -> Option<Page<'a>> {
        let slot = &self.slots[(id.0 as usize & 3) + 4 * (id.1 as usize & 3)];
        if let Some(page) = slot.get() && page.ticket.tile == id {
            return Some(page);
        }
        let row = self.residents.resident(id)?;
        let tile = row.payload.as_ref()?;
        let page = Page {
            ticket: row.ticket,
            world: &tile.world,
            benches: self.benches.crowd_receipt(row),
        };
        slot.set(Some(page));
        Some(page)
    }

    fn placement(
        &self, x: f64, y: f64,
        landmark: impl FnOnce(TileId) -> BaseCell,
        market: impl FnOnce(Ticket, &World) -> bool,
    ) -> Option<u8> {
        let Some(id) = self.coverage.at([x, y]) else {
            return (x.is_finite() && y.is_finite()).then_some(255);
        };
        let page = self.page(id)?;
        // Authored triangles change contacts only. Never reuse one point's
        // readiness proof for another point on a coupled landmark tile.
        if matches!(landmark(id), BaseCell::Unready) {
            return None;
        }
        let furniture = if market(page.ticket, page.world) {
            255
        } else {
            page.benches.map_or(0, |b| self.benches.standing_cell(b, x, y))
        };
        Some(page.world.crowd_grid_at(x, y, furniture))
    }

    fn world(&self, x: f64, y: f64) -> Option<&'a World> {
        Some(self.page(self.coverage.at([x, y])?)?.world)
    }

    fn road(&self, x: f64, y: f64) -> Option<bool> {
        self.world(x, y)?.road_at(x, y)
    }
}

struct CrowdGround<'a> {
    stream: &'a Streaming,
    pages: Pages<'a>,
}

impl Streaming {
    pub(crate) fn crowd_ground(&self) -> impl Ground + '_ {
        CrowdGround { stream: self, pages: Pages::new(&self.coverage, &self.cache, &self.benches) }
    }
}

impl Ground for CrowdGround<'_> {
    fn tram_track(&self, x: f64, y: f64, level: i32) -> Option<sop_core::play::TramTrack> {
        // The pedestrian step uses this view even away from a tram.
        // Cache the resident, never the tangent or the walker's deck.
        World::walking_track(x, y, level, |u, v| self.pages.world(u, v))
    }

    fn placement_cell(&self, x: f64, y: f64) -> Option<u8> {
        if self.stream.scatter_pending {
            return self.stream.placement_cell(x, y);
        }
        let markets = &self.stream.markets;
        self.pages.placement(x, y, |id| self.stream.landmark_base_cell_in(id, x, y),
            |ticket, world| markets.occupied(ticket, || world.base_index(x, y)))
    }

    fn road_at(&self, x: f64, y: f64) -> Option<bool> {
        if self.stream.scatter_pending {
            return self.stream.road_at(x, y);
        }
        self.pages.road(x, y)
    }

    // Keep the live GroundView::Stream floor and fence providers. In particular
    // held actors still use ready_region, and solid reads the physical base.
    fn ready_region(&self, b: [[f64; 2]; 2]) -> bool { self.stream.ready_region(b) }
    fn placement_region_ready(&self, b: [[f64; 2]; 2]) -> bool { self.stream.placement_region_ready(b) }
    fn outside_coverage(&self, x: f64, y: f64) -> bool { self.stream.outside_coverage(x, y) }
    fn unloaded_tile(&self, x: f64, y: f64) -> bool { self.stream.unloaded_tile(x, y) }
    fn ready(&self, x: f64, y: f64) -> bool { self.stream.ready(x, y) }
    fn height(&self, x: f64, y: f64) -> f64 { self.stream.ground(x, y) }
    fn tram_level(&self, x: f64, y: f64) -> Option<i32> { self.stream.tram_level(x, y) }
    fn tram_stop_lanes(&self, x: f64, y: f64) -> &[sop_core::play::TramStopLane] {
        self.stream.tram_stop_lanes(x, y)
    }
    fn solid(&self, x: f64, y: f64) -> bool { self.stream.blocked(x, y) }
    fn water_at(&self, x: f64, y: f64) -> Option<bool> { self.stream.water_at(x, y) }
    fn water_height(&self, x: f64, y: f64) -> f64 { self.stream.water_height(x, y) }
    fn doorstep_at(&self, x: f64, y: f64) -> bool { self.stream.doorstep_at(x, y) }
    fn walker_cell_at(&self, x: f64, y: f64, l: i32, z: f64) -> u8 {
        self.stream.walker_cell_at(x, y, l, z)
    }
    fn walker_fence(&self, x: f64, y: f64, up: f64, ground: Option<f64>)
        -> Result<bool, sop_core::network::NetworkError> {
        self.stream.walker_fence(x, y, up, ground)
    }
    fn base_cell(&self, x: f64, y: f64) -> u8 { self.stream.base_cell(x, y) }
    fn cell_at(&self, x: f64, y: f64, l: i32, z: f64) -> u8 { self.stream.cell_at(x, y, l, z) }
    fn has_levels(&self, x: f64, y: f64) -> bool { self.stream.has_levels(x, y) }
    fn each_level(&self, x: f64, y: f64, f: &mut dyn FnMut(i32, f64)) { self.stream.each_level(x, y, f) }
    fn level_height(&self, x: f64, y: f64, l: i32) -> f64 { self.stream.level_height(x, y, l) }
    fn raw_level_height(&self, x: f64, y: f64, l: i32) -> f64 { self.stream.raw_level_height(x, y, l) }
    fn rooftop_at(&self, x: f64, y: f64) -> f64 { self.stream.rooftop_at(x, y) }
    fn revision(&self, x: f64, y: f64) -> u64 { self.stream.revision(x, y) }
    fn crowd_fence(&self, x: f64, y: f64, radius: f64, up: f64,
        include: &dyn Fn(i32, i32) -> bool) -> Result<bool, sop_core::network::NetworkError> {
        self.stream.crowd_fence(x, y, radius, up, include)
    }
}

#[test]
#[ignore = "Prague data for the native pedestrian update at Ohrada"]
fn ohrada_live_walkers_see_the_same_rails_as_the_city() -> anyhow::Result<()> {
    use crate::{assets::Assets, profiling::Trace};
    use sop_world::{AssetSource, MapIndex, tile_job::TileBytes, tile_sources::TileSources};
    use std::sync::Arc;

    let location = std::env::var("SOP_ACTUAL_PRAHA")?;
    let files = Assets::new(&location)?;
    let rt = tokio::runtime::Runtime::new()?;
    let index = Arc::new(MapIndex::decode(&rt.block_on(files.read("index.json"))?)?);
    let sources = Arc::new(rt.block_on(TileSources::fetch(&files))?);
    let seed = rt.block_on(TileBytes::fetch(&files, &index, TileId(71, 66)))?
        .with_source_ground()
        .with_ground_work(sop_world::ground_work::Profile::NativeFullCityCache49)
        .with_static_tram_request(sop_world::static_tram::Request::Requested)
        .build_r1(index, Some(sources), None, || false)?;
    let stream = Streaming::new(seed, &location, None, Arc::new(Trace::new(false)))?;
    // The full city uses a cached view during the walk step. These
    // are two observed steps by the same walker along Hartigova.
    let live = stream.crowd_ground();
    for [x, y] in [[452.569094, 3492.005369], [454.584937, 3492.517464]] {
        let rail = stream.tram_track(x, y, 0).expect("resident tram track");
        assert!(rail.side.abs() < 0.32);
        let seen = live.tram_track(x, y, 0).expect("crowd tram track");
        assert_eq!(seen.along, rail.along);
        assert_eq!(seen.side, rail.side);
        assert!(live.tram_track(x, y, 1).is_none());
    }
    Ok(())
}

#[test]
fn live_placement_pages_recheck_every_point_and_expire_on_replacement() {
    use crate::navigation::tests::payload;
    use sop_world::streaming::{Budget, Demand};

    let benches = Benches::default();
    let mut residents = Cache::new(Budget::default()).unwrap();
    let request = Demand {
        tile: TileId(0, 0), priority: 0, required: true, cpu_required: false, gpu_requested: true,
    };
    residents.reconcile([request]).unwrap();
    let first = residents.requests()[0];
    let tile = payload(first.tile, false);
    let coverage = Coverage::new(&tile.world.index);
    let world = tile.world.clone();
    assert!(residents.finish(first, Ok((tile, 1))));
    let market = world.base_index(5., 5.).unwrap();
    {
        let pages = Pages::new(&coverage, &residents, &benches);
        for n in 0..40 {
            let x = n as f64 * 0.25;
            let stamp = if world.base_index(x, 5.) == Some(market) { 255 } else { 0 };
            let actual = pages.placement(x, 5., |_| BaseCell::Authored(true), |ticket, w| {
                assert_eq!(ticket, first);
                assert!(std::ptr::eq(w, world.as_ref()));
                w.base_index(x, 5.) == Some(market)
            });
            assert_eq!(actual, Some(world.crowd_grid_at(x, 5., stamp)));
            assert_eq!(pages.road(x, 5.), world.road_at(x, 5.));
        }
        // Unready can follow Authored even inside a single half-metre cell.
        assert_eq!(pages.placement(5.1, 5., |_| BaseCell::Unready, |_, _| unreachable!()), None);
        let sample = |x| pages.placement(x, 5., |_| BaseCell::Unchanged, |_, _| false);
        assert_eq!(sample(10.), None); // indexed, currently unloaded neighbour
        assert_eq!(sample(20.), Some(255)); // beyond coverage
        assert_eq!(sample(f64::NAN), None);
        assert!(pages.page(TileId(4, 0)).is_none()); // same slot, different tile
        assert_eq!(sample(5.1), Some(world.crowd_grid_at(5.1, 5., 0)));
    }
    residents.reconcile([]).unwrap();
    residents.reconcile([request]).unwrap();
    let next = residents.requests()[0];
    assert_ne!(next, first);
    assert!(residents.finish(next, Ok((payload(next.tile, false), 1))));
    let pages = Pages::new(&coverage, &residents, &benches);
    assert_eq!(pages.placement(5., 5., |_| BaseCell::Unchanged, |ticket, _| {
        assert_eq!(ticket, next);
        ticket == first
    }), Some(world.crowd_grid_at(5., 5., 0)));
}
