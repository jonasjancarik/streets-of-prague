//! Source missions.ts placeCar checks the standing post list after the grid
//! samples. Pay for a single immutable local list only on a real fallback.
//! This list never creates a physics actor or replaces the Rapier query.
use crate::{
    native_mission_fetch::PlacementQueries, native_parking_context::Sources, native_physics_main,
    native_signal_placement, native_stop_bank::Platforms, native_street_lamps,
    streaming::Streaming,
};
use anyhow::{Result, ensure};
use sop_core::{driving::Car, taxi_mission::Error};
use sop_world::{
    parking_inputs::{
        context::Page,
        producer::{Post, touches},
    },
    streaming::{Cache, TemporaryCpu, TileId},
    tile_job::PreparedTile,
};
use std::cell::RefCell;

type Region = [[f64; 2]; 2];

pub(super) struct Street<'a> {
    pub stream: &'a Streaming,
    pub lamps: &'a native_street_lamps::State,
    pub source: Option<&'a native_street_lamps::Placement>,
    pub signals: Option<&'a native_signal_placement::State>,
    pub stops: Option<Platforms<'a>>,
    pub physics: &'a native_physics_main::State,
    pub epoch: u32,
}

impl Street<'_> {
    pub fn visit(&self, bounds: Region, mut add: impl FnMut(Post) -> Result<()>) -> Result<bool> {
        let Some(source) = self.source else {
            return Ok(false);
        };
        let stream = self.stream;
        let (Some(lo), Some(hi)) = (stream.coverage.at(bounds[0]), stream.coverage.at(bounds[1]))
        else {
            return Ok(false);
        };
        ensure!(
            lo.cells_through(hi).is_some_and(|n| n <= 9),
            "mission placement tile span"
        );
        for i in lo.0..=hi.0 {
            for j in lo.1..=hi.1 {
                let Some(resident) = stream.cache.resident(TileId(i, j)) else {
                    return Ok(false);
                };
                let Some(tile) = resident.payload.as_ref() else {
                    return Ok(false);
                };
                let world = &tile.world;
                if !self.lamps.parking_recipe_ready(source, world) {
                    return Ok(false);
                }
                let Some(wire_receipt) = stream.parking_wire_receipt(resident.ticket) else {
                    return Ok(false);
                };
                let Some(trees) = world.standing.as_ref() else {
                    return Ok(false);
                };
                let page = Page::from_prepared(stream.index(), resident.ticket, tile)?;
                let [x, y, u, v] = world.bounds;
                if self
                    .signals
                    .is_some_and(|s| !s.parking_ready_for([x - 10., y - 10., u + 10., v + 10.]))
                {
                    return Ok(false);
                }
                Sources {
                    epoch: self.epoch,
                    page,
                    lamps: self.lamps,
                    lamp_source: source,
                    wires: &stream.wire_poles,
                    physics: self.physics,
                    wire_receipt,
                    signals: self.signals,
                    stops: self.stops,
                    stream,
                }
                .visit(&mut add)?;
                // treeFalls uses the authored matrix pivot, not the snapped
                // occupancy cell. The latter already participates in w.free.
                for (k, m) in trees.instances.matrices.iter().enumerate() {
                    if !trees.down(k) && trees.breakable(k).is_some() {
                        add(Post {
                            point: [f64::from(m[12]), -f64::from(m[14])],
                            radius: 0.12,
                        })?;
                    }
                }
                if let Some(signs) = world.traffic_signs.get() {
                    ensure!(
                        signs.owns_world(world)
                            && signs.metadata_digest == page.receipt().json_sha256(),
                        "mission street sign owner"
                    );
                    let worker = signs.worker();
                    for (g, group) in worker.groups.iter().enumerate() {
                        if signs.occupancy.group_down(g) {
                            continue;
                        }
                        for &k in &group.posts {
                            let p = worker
                                .sign_post_list
                                .get(k as usize)
                                .ok_or_else(|| anyhow::anyhow!("mission sign leg"))?;
                            add(Post {
                                point: [f64::from(p[0]), f64::from(p[1])],
                                radius: 0.06,
                            })?;
                        }
                    }
                } else if world.traffic_signs_requested {
                    return Ok(false);
                }
                ensure!(page.current(), "mission tree revision");
            }
        }
        let Some(scene) = self.physics.police_scene() else {
            return Ok(false);
        };
        let boards = scene
            .standing_board_posts(u64::from(self.epoch))
            .map_err(|e| anyhow::anyhow!("mission frontage board owner: {e:?}"))?;
        for point in boards.into_iter().flatten() {
            add(Post {
                point,
                radius: 0.32,
            })?;
        }
        Ok(true)
    }
}

struct Bank {
    bounds: Region,
    posts: Vec<Post>,
    _credit: TemporaryCpu,
}
pub(super) struct Placement<'a, F> {
    physical: &'a dyn PlacementQueries,
    cache: &'a Cache<PreparedTile>,
    epoch: u64,
    visit: F,
    bank: RefCell<Option<Bank>>,
}

type Visitor<'a> = dyn FnMut(Post) -> Result<()> + 'a;
impl<'a, F: Fn(Region, &mut Visitor<'_>) -> Result<bool>> Placement<'a, F> {
    pub fn new(
        physical: &'a dyn PlacementQueries,
        cache: &'a Cache<PreparedTile>,
        epoch: u32,
        visit: F,
    ) -> Self {
        Self {
            physical,
            cache,
            epoch: u64::from(epoch),
            visit,
            bank: RefCell::new(None),
        }
    }
    fn collect(&self, bounds: Region) -> Result<Option<Bank>> {
        let inside = |p: Post| {
            bounds[0][0] <= p.point[0]
                && p.point[0] <= bounds[1][0]
                && bounds[0][1] <= p.point[1]
                && p.point[1] <= bounds[1][1]
        };
        let mut count = 0usize;
        if !(self.visit)(bounds, &mut |p| {
            ensure!(
                p.point.into_iter().all(f64::is_finite)
                    && p.radius.is_finite()
                    && p.radius > 0.
                    && p.radius <= 1.,
                "invalid mission post"
            );
            if inside(p) {
                count = count
                    .checked_add(1)
                    .ok_or_else(|| anyhow::anyhow!("mission post count"))?;
            }
            Ok(())
        })? {
            return Ok(None);
        }
        let bytes = count
            .checked_mul(size_of::<Post>())
            .and_then(|n| n.checked_add(size_of::<Bank>()))
            .ok_or_else(|| anyhow::anyhow!("mission post bytes"))?;
        let Some(credit) = self.cache.reserve_temporary_cpu(bytes) else {
            return Ok(None);
        };
        let mut posts = Vec::new();
        posts.try_reserve_exact(count)?;
        ensure!(posts.capacity() == count, "mission post storage");
        if !(self.visit)(bounds, &mut |p| {
            if inside(p) {
                ensure!(posts.len() < count, "mission post cohort grew");
                posts.push(p);
            }
            Ok(())
        })? {
            return Ok(None);
        }
        ensure!(posts.len() == count, "mission post cohort shrank");
        Ok(Some(Bank {
            bounds,
            posts,
            _credit: credit,
        }))
    }
}
impl<F: Fn(Region, &mut Visitor<'_>) -> Result<bool>> PlacementQueries for Placement<'_, F> {
    fn region(&self, epoch: u64, bounds: Region) -> Result<bool, Error> {
        if self.epoch != epoch {
            return Err(Error::Invalid("mission posts epoch"));
        }
        let mut bank = self.bank.borrow_mut();
        match self.physical.region(epoch, bounds) {
            Ok(true) => {}
            unavailable => {
                *bank = None;
                return unavailable;
            }
        }
        if bank.as_ref().is_some_and(|b| b.bounds == bounds) {
            return Ok(true);
        }
        *bank = None;
        *bank = self.collect(bounds).map_err(|error| {
            tracing::error!(%error,"mission standing posts");
            Error::Invalid("mission standing post owners")
        })?;
        Ok(bank.is_some())
    }
    fn clear(&self, epoch: u64, car: &Car, matrix: [[f64; 4]; 4]) -> Result<bool, Error> {
        if self.epoch != epoch {
            return Err(Error::Invalid("mission posts epoch"));
        }
        let bank = self.bank.borrow();
        let bank = bank
            .as_ref()
            .ok_or(Error::Unready("mission standing post region"))?;
        let d = car.dimensions();
        let radius = (d.length / 2. + 0.15).hypot(d.width / 2. + 0.15) + 1.;
        if [car.x, car.y]
            .into_iter()
            .enumerate()
            .any(|(i, x)| !(x - radius >= bank.bounds[0][i] && x + radius <= bank.bounds[1][i]))
        {
            return Err(Error::Invalid("mission post coverage"));
        }
        if bank.posts.iter().any(|&p| touches(car, p)) {
            return Ok(false);
        }
        self.physical.clear(epoch, car, matrix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{mission_car, play::Ground, vehicle::FourWheelClass};
    use sop_world::streaming::Budget;
    use std::cell::Cell;

    struct Road;
    impl Ground for Road {
        fn ready_region(&self, _: Region) -> bool {
            true
        }
        fn height(&self, _: f64, _: f64) -> f64 {
            0.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    #[derive(Default)]
    struct Collision(Cell<usize>, Cell<bool>);
    impl PlacementQueries for Collision {
        fn region(&self, epoch: u64, _: Region) -> Result<bool, Error> {
            Ok(epoch == 5 && !self.1.get())
        }
        fn clear(&self, _: u64, _: &Car, _: [[f64; 4]; 4]) -> Result<bool, Error> {
            self.0.set(self.0.get() + 1);
            Ok(self.0.get() > 1)
        }
    }
    #[test]
    fn current_fixing_then_rapier_obstacle_then_free_candidate_use_one_ordered_rng_stream() {
        let cache = Cache::new(Budget::default()).unwrap();
        let physical = Collision::default();
        let scans = Cell::new(0);
        let placement = Placement::new(&physical, &cache, 5, |_, visit| {
            scans.set(scans.get() + 1);
            visit(Post {
                point: [0., 0.],
                radius: 0.06,
            })?;
            visit(Post {
                point: [600., 0.],
                radius: 0.15,
            })?;
            Ok(true)
        });
        let bounds = mission_car::bounds([0., 0.]).unwrap();
        assert!(placement.region(4, bounds).is_err());
        assert_eq!(scans.get(), 0);
        for _ in 0..2 {
            assert!(placement.region(5, bounds).unwrap());
        }
        assert_eq!(scans.get(), 2);
        assert_eq!(
            cache.counts().cpu_bytes,
            size_of::<Bank>() + size_of::<Post>()
        );
        let mut draws = 0;
        let (c, _) = mission_car::place(
            FourWheelClass::Sedan,
            [0., 0.],
            None,
            &Road,
            &mut || {
                draws += 1;
                0.5
            },
            &mut |_, _| Ok(false),
            &mut |car| placement.clear(5, car, [[0.; 4]; 4]),
        )
        .unwrap()
        .unwrap();
        assert_eq!((draws, physical.0.get()), (9, 2));
        assert!((c.x - 4. * std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
        assert!((c.y - c.x).abs() < 1e-12);
        assert!(
            placement
                .clear(5, &Car::new(51., 0., 0.), [[0.; 4]; 4])
                .is_err()
        );
        drop(placement);
        assert_eq!(cache.counts().cpu_bytes, 0);
    }
    #[test]
    fn missing_receipts_and_denied_credit_do_not_leave_a_clearance_witness() {
        let cache = Cache::new(Budget {
            cpu_bytes: size_of::<Bank>() + size_of::<Post>(),
            ..Default::default()
        })
        .unwrap();
        let physical = Collision::default();
        let ready = Cell::new(false);
        let placement = Placement::new(&physical, &cache, 5, |_, visit| {
            visit(Post {
                point: [0., 0.],
                radius: 0.12,
            })?;
            Ok(ready.get())
        });
        let area = mission_car::bounds([0., 0.]).unwrap();
        let car = Car::new(0., 0., 0.);
        assert!(!placement.region(5, area).unwrap());
        ready.set(true);
        let competing = cache.reserve_temporary_cpu(1).unwrap();
        assert!(!placement.region(5, area).unwrap());
        assert!(placement.clear(5, &car, [[0.; 4]; 4]).is_err());
        drop(competing);
        assert!(placement.region(5, area).unwrap());
        assert!(!placement.clear(5, &car, [[0.; 4]; 4]).unwrap());
        physical.1.set(true);
        assert!(!placement.region(5, area).unwrap());
        assert_eq!(cache.counts().cpu_bytes, 0);
        assert!(placement.clear(5, &car, [[0.; 4]; 4]).is_err());
        physical.1.set(false);
        assert!(placement.region(5, area).unwrap());
        ready.set(false);
        assert!(
            !placement
                .region(5, mission_car::bounds([1., 0.]).unwrap())
                .unwrap()
        );
        assert_eq!(cache.counts().cpu_bytes, 0);
        assert!(placement.clear(5, &car, [[0.; 4]; 4]).is_err());
        assert_eq!(physical.0.get(), 0);
    }
}
