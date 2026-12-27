//! One paid initial Source tile-car cohort. It owns actual per-tile recipes,
//! never a mover, City lease or replacement Scene. Main supplies current posts
//! and uses the existing constructor-support owner through publication.
use crate::native_parking_job::{Completed, Key, Recipe, ResultKind, Work};
use anyhow::{Context, Result, ensure};
use sop_core::network::{GraphBudget, GraphMemory};
use sop_world::{
    MapIndex,
    streaming::{Cache, Replacement, Ticket},
    tile_job::PreparedTile,
};
use std::{
    mem::size_of,
    sync::{
        Arc, Weak,
        atomic::{AtomicBool, Ordering},
    },
};
fn filter_late_cars(
    output: &mut sop_world::parking_inputs::producer::Output,
    occupied: &impl Fn(&dyn Fn([f64; 2]) -> bool) -> bool,
) {
    output.cars.cars.retain(|p| {
        let c = &p.car;
        !occupied(&|point| overlaps([c.x, c.y], c.dimensions().length, point))
    });
    let cars = &output.cars.cars;
    output.counts.accepted = cars.len();
    output.counts.four_wheel = cars.iter().filter(|p| p.car.four_wheel().is_some()).count();
    output.counts.moto = cars.iter().filter(|p| p.car.two_wheel().is_some()).count();
    output.counts.pavement = cars.iter().filter(|p| p.pavement.is_some()).count();
}

#[test]
fn late_worker_skips_new_conflicts_before_ids_without_reordering_or_rerolling() {
    use sop_world::parking_inputs::{placement::{Parked, Prepared}, producer::{Counts, Output}};
    let mut output = Output {
        cars: Prepared {
            cars: [10., 20., 30.].into_iter().map(|x| Parked {
                car: sop_core::driving::Car::new(x, 0., 0.),
                paint: "white", ground: 0., pose: None, pavement: None,
            }).collect(),
            wanted: 3., zoned: 0, draws: 12,
        },
        counts: Counts {
            offers: 3, lot_offers: 0, accepted: 3, four_wheel: 3, moto: 0,
            pavement: 0, draws: 12, prepared_bytes: 4096, shared_graph_bytes: 0,
        },
    };
    filter_late_cars(&mut output, &|near| near([20., 50.]));
    assert_eq!(output.counts.accepted, 3);
    filter_late_cars(&mut output, &|near| near([20., 1.]));
    assert_eq!(output.cars.cars.iter().map(|p| p.car.x).collect::<Vec<_>>(), [10., 30.]);
    assert_eq!((output.counts.accepted, output.counts.four_wheel), (2, 2));
    filter_late_cars(&mut output, &|near| near([10., 0.]));
    assert_eq!(output.counts.accepted, 1);
    assert_eq!(output.cars.cars[0].car.x, 30.);
    assert_eq!((output.counts.draws, output.counts.prepared_bytes), (12, 4096));
}

fn overlaps(center: [f64; 2], length: f64, anchor: [f64; 2]) -> bool {
    let radius = length * 0.5 + 3.;
    (center[0] - anchor[0]).powi(2) + (center[1] - anchor[1]).powi(2) < radius * radius
}

#[test]
fn late_parking_rechecks_an_occupied_space_and_preserves_boundary() {
    let space = [12., -14.];
    assert!(!overlaps(space, 4., [15., -10.]));
    assert!(overlaps(space, 4., [15., -11.]));
    assert!(overlaps(space, 4., space));
}

const HOMES: usize = crate::native_physics_main::SOURCE_CHUNKS;

// Motion validates parked cars over this same maximum interval, including
// stopped bodies that still retain their last velocity for handback.
#[cfg(feature="rapier-physics")]
const CONTACT_DT: f64 = 0.05;
#[cfg(feature="rapier-physics")]
pub(super) fn contact_region(car: &sop_core::driving::Car) -> Result<[[f64; 2]; 2]> {
    sop_core::play::native_car::readiness_region(car, CONTACT_DT)
        .map_err(|e| anyhow::anyhow!("parked support footprint: {e:?}"))
}
struct Pending {
    key: Key,
    cancel: Arc<AtomicBool>,
}
enum Wait {
    Cpu { work: Work, bytes: usize },
    Graph { work: Work, observed: usize },
    Publish(Completed),
}
#[derive(Clone, Copy, serde::Serialize)]
pub(crate) struct Census {
    pub accepted: usize,
    pub four_wheel: usize,
    pub moto: usize,
    pub pavement: usize,
    pub recipe_bytes: usize,
}
pub(crate) struct Cohort {
    epoch: u32,
    map: Weak<MapIndex>,
    target: [f64; 2],
    night: bool,
    serial: u64,
    homes: Vec<Ticket>,
    recipes: Vec<Option<Recipe>>,
    pending: Option<Pending>,
    waiting: Option<Wait>,
    pub wait: Option<&'static str>,
    pub error: Option<String>,
    _memory: GraphMemory,
}
impl Drop for Cohort {
    fn drop(&mut self) {
        if let Some(p) = &self.pending {
            p.cancel.store(true, Ordering::Release);
        }
    }
}
impl Cohort {
    pub fn new(
        index: &Arc<MapIndex>,
        epoch: u32,
        target: [f64; 2],
        night: bool,
        cache: &Cache<PreparedTile>,
        budget: &GraphBudget,
        keep: &[Option<sop_world::streaming::TileId>;49],
    ) -> Result<Self> {
        ensure!(
            epoch > 0 && target.into_iter().all(f64::is_finite),
            "parking initial cohort source scope"
        );
        let count = cache.residents().filter(|r| keep.contains(&Some(r.ticket.tile)) && r.payload.as_ref().is_some_and(accepted_world)).count();
        ensure!(
            count > 0 && count <= HOMES,
            "parking actual accepted Source World cohort"
        );
        let bytes = sop_world::streaming::checked_bytes([
            size_of::<Self>(),
            count * (size_of::<Ticket>() + size_of::<Option<Recipe>>()),
            4 * size_of::<usize>(),
            1024,
        ])?;
        let memory = budget.reserve_memory(bytes)?;
        let mut homes = Vec::new();
        homes.try_reserve_exact(count)?;
        for r in cache.residents().filter(|r| keep.contains(&Some(r.ticket.tile)) && r.payload.as_ref().is_some_and(accepted_world)) {
            sop_world::parking_inputs::context::Page::from_prepared(
                index,
                r.ticket,
                r.payload.as_ref().unwrap(),
            )?;
            homes.push(r.ticket);
        }
        // tiles.ts around(): distance to the enclosing circle, then stable
        // i-major, j-minor order. Several close tile centres can tie at zero.
        homes.sort_unstable_by(|a, b| index.source_tile_order(target, a.tile, b.tile));
        let mut recipes = Vec::new();
        recipes.try_reserve_exact(count)?;
        recipes.resize_with(count, || None);
        ensure!(
            size_of::<Self>()
                + homes.capacity() * size_of::<Ticket>()
                + recipes.capacity() * size_of::<Option<Recipe>>()
                + 4 * size_of::<usize>()
                + 1024
                <= bytes,
            "parking actual cohort allocation invoice"
        );
        Ok(Self {
            epoch,
            map: Arc::downgrade(index),
            target,
            night,
            serial: 0,
            homes,
            recipes,
            pending: None,
            waiting: None,
            wait: Some("actual Source parked-car recipes"),
            error: None,
            _memory: memory,
        })
    }
    /// Same original around() order, restricted to genuinely new accepted Worlds.
    /// A shared monotonically increasing serial rejects old jobs in this epoch.
    pub fn live(index:&Arc<MapIndex>,cache:&Cache<PreparedTile>,budget:&GraphBudget,scope:(u32,[f64;2],bool,u64),known:&[Option<sop_world::streaming::TileId>;49],keep:&[Option<sop_world::streaming::TileId>;49])->Result<Option<Self>>{
        // A live update normally has no births. Authenticate the same
        // accepted Worlds, without allocating a speculative recipe vector
        // and sorting the entire parked cohort just to discard every row.
        let mut count = 0;
        let mut unchanged = true;
        for r in cache.residents().filter(|r| keep.contains(&Some(r.ticket.tile))
            && r.payload.as_ref().is_some_and(accepted_world)) {
            if !known.contains(&Some(r.ticket.tile)) {
                unchanged = false;
                break;
            }
            sop_world::parking_inputs::context::Page::from_prepared(
                index, r.ticket, r.payload.as_ref().unwrap(),
            )?;
            count += 1;
        }
        if unchanged {
            ensure!(scope.0 > 0 && scope.1.into_iter().all(f64::is_finite),
                "parking initial cohort source scope");
            ensure!(count > 0 && count <= HOMES, "parking actual accepted Source World cohort");
            return Ok(None);
        }
        let mut next=Self::new(index,scope.0,scope.1,scope.2,cache,budget,keep)?;
        next.homes.retain(|t|!known.contains(&Some(t.tile)));next.recipes.truncate(next.homes.len());next.serial=scope.3;
        Ok((!next.homes.is_empty()).then_some(next))
    }
    pub fn seed_serial(&mut self,serial:u64)->Result<()>{ensure!(self.serial==0&&self.pending.is_none()&&self.waiting.is_none(),"parking unused job serial owner");self.serial=serial;Ok(())}
    pub fn tickets_current(&self,cache:&Cache<PreparedTile>)->bool{self.homes.iter().all(|t|cache.resident(t.tile).filter(|r|r.ticket==*t).and_then(|r|r.payload.as_ref()).is_some_and(accepted_world))}
    pub fn same_scene(&self,index:&Arc<MapIndex>,epoch:u32)->bool{self.epoch==epoch&&self.map.ptr_eq(&Arc::downgrade(index))}
    pub fn matches(&self, index: &Arc<MapIndex>, epoch: u32, target: [f64; 2]) -> bool {
        self.epoch == epoch && self.target == target && self.map.ptr_eq(&Arc::downgrade(index))
    }
    pub fn epoch(&self) -> u32 {
        self.epoch
    }
    pub fn night(&self) -> bool {
        self.night
    }
    pub fn tickets(&self) -> &[Ticket] {
        &self.homes
    }
    pub fn ready(&self) -> bool {
        self.error.is_none()
            && self.pending.is_none()
            && self.waiting.is_none()
            && self.recipes.iter().all(Option::is_some)
    }
    pub fn next(&self) -> Option<Ticket> {
        if self.pending.is_some() || self.waiting.is_some() || self.error.is_some() {
            return None;
        }
        self.homes
            .iter()
            .zip(&self.recipes)
            .find_map(|(&t, r)| r.is_none().then_some(t))
    }
    #[cfg(feature="rapier-physics")]
    pub fn after_join(&self, joined:sop_world::streaming::TileId, index:&Arc<MapIndex>, epoch:u32, cache:&Cache<PreparedTile>)->Option<Ticket>{
        let next = self.next()?;
        (self.same_scene(index, epoch) && self.homes.iter().zip(&self.recipes)
            .any(|(t,r)| t.tile == joined && r.is_some()) && self.tickets_current(cache)).then_some(next)
    }
    pub fn next_serial(&self) -> Result<u64> {
        self.serial
            .checked_add(1)
            .context("parking source job serial exhausted")
    }
    pub fn begin(&mut self, work: &Work, index: &Arc<MapIndex>) -> Result<()> {
        ensure!(
            self.next() == Some(work.home.page().ticket())
                && work.key.serial == self.next_serial()?
                && work.key.owns(self.epoch, index),
            "parking same actual next constructor job"
        );
        self.serial = work.key.serial;
        self.pending = Some(Pending {
            key: work.key.clone(),
            cancel: work.cancel_flag(),
        });
        self.wait = Some("actual Source parked-car source worker");
        Ok(())
    }
    pub fn owns_pending(&self, key: &Key, index: &Arc<MapIndex>) -> bool {
        key.owns(self.epoch, index) && self.pending.as_ref().is_some_and(|p| p.key.same(key))
    }
    pub fn finish(
        &mut self,
        result: ResultKind,
        index: &Arc<MapIndex>,
        cache: &Cache<PreparedTile>,
        posts_current: Option<bool>,
        graph: &GraphBudget,
    ) -> Result<()> {
        let key=result.key();
        if !self.owns_pending(key, index) {
            return Ok(());
        }
        self.pending = None;
        match result {
            ResultKind::Complete(done) => self.accept(done, index, cache, posts_current)?,
            ResultKind::MoreCredit { work, bytes } => {
                self.waiting = Some(Wait::Cpu { work, bytes });
                self.wait = Some("actual Source parking constructor CPU credit");
            }
            ResultKind::GraphCredit { work } => {
                self.waiting = Some(Wait::Graph {
                    work,
                    observed: graph.usage().bytes,
                });
                self.wait = Some("actual Source parking read-only graph credit");
            }
            ResultKind::Failed(done) => {
                if done.retired {
                    self.wait = Some("actual Source parking choice retired before publication");
                } else {
                    self.error = Some(done.error);
                    self.wait = None;
                }
            }
        }
        Ok(())
    }
    fn accept(
        &mut self,
        done: Completed,
        index: &Arc<MapIndex>,
        cache: &Cache<PreparedTile>,
        posts_current: Option<bool>,
    ) -> Result<()> {
        let ticket = done.home.page().ticket();
        let current = cache
            .resident(ticket.tile)
            .filter(|r| r.ticket == ticket)
            .and_then(|r| r.payload.as_ref())
            .is_some_and(|p| done.home.matches(index, ticket, p));
        if !current {
            self.wait = Some("actual Source parking home publication changed");
            return Ok(());
        }
        let Some(posts_current) = posts_current else {
            self.waiting = Some(Wait::Publish(done));
            self.wait = Some("actual Source parking current post readiness");
            return Ok(());
        };
        if !posts_current {
            self.wait = Some("actual Source parking posts changed before publication");
            return Ok(());
        }
        let slot = self
            .homes
            .iter()
            .position(|&t| t == ticket)
            .context("parking accepted home left original cohort")?;
        ensure!(
            self.recipes[slot].is_none(),
            "parking duplicate constructor result"
        );
        self.recipes[slot] = Some(done.retain()?);
        self.wait = (!self.ready()).then_some("actual Source parked-car recipes");
        Ok(())
    }
    pub fn waiting_publication(&self) -> Option<&Completed> {
        match &self.waiting {
            Some(Wait::Publish(done)) => Some(done),
            _ => None,
        }
    }
    pub fn retry_publication(
        &mut self,
        index: &Arc<MapIndex>,
        cache: &Cache<PreparedTile>,
        posts_current: Option<bool>,
    ) -> Result<()> {
        if !matches!(&self.waiting, Some(Wait::Publish(_))) {
            return Ok(());
        }
        if let Some(Wait::Publish(done)) = self.waiting.take() {
            self.accept(done, index, cache, posts_current)?;
        }
        Ok(())
    }
    pub fn pending_cpu_request(&self) -> Option<(Ticket, usize)> {
        match &self.waiting {
            Some(Wait::Cpu { work, bytes }) => {
                Some((work.home.page().ticket(), bytes.saturating_sub(work.bytes())))
            }
            _ => None,
        }
    }
    pub fn needed_cpu(&self) -> Option<usize> {
        self.pending_cpu_request().map(|(_, bytes)| bytes)
    }
    /// Continue the existing worker only. This never selects a home, publishes
    /// a recipe, allocates a City identity or advances the held fixed step.
    pub fn resume_cpu_if_funded(
        &mut self,
        index: &Arc<MapIndex>,
        cache: &Cache<PreparedTile>,
    ) -> Result<Option<Work>> {
        let Some((_, bytes)) = self.pending_cpu_request() else { return Ok(None) };
        if !self.map.ptr_eq(&Arc::downgrade(index)) {
            return Ok(None);
        }
        let Some(permit) = cache.reserve_temporary_cpu(bytes) else { return Ok(None) };
        let work = self.retry_cpu(permit)?.context("missing parking CPU continuation")?;
        self.resume(&work, index)?;
        Ok(Some(work))
    }
    fn retry_cpu(
        &mut self,
        permit: sop_world::streaming::TemporaryCpu,
    ) -> Result<Option<Work>> {
        if !matches!(&self.waiting, Some(Wait::Cpu { .. })) {
            return Ok(None);
        }
        let Some(Wait::Cpu { mut work, bytes }) = self.waiting.take() else {
            return Ok(None);
        };
        work.add_credit(permit, bytes)?;
        Ok(Some(work))
    }
    pub fn retry_graph(&mut self, graph: &GraphBudget) -> Option<Work> {
        if !matches!(&self.waiting,Some(Wait::Graph{observed,..})if graph.usage().bytes<*observed) {
            return None;
        }
        match self.waiting.take() {
            Some(Wait::Graph { work, .. }) => Some(work),
            _ => unreachable!(),
        }
    }
    pub fn resume(&mut self, work: &Work, index: &Arc<MapIndex>) -> Result<()> {
        ensure!(
            self.pending.is_none()
                && self.waiting.is_none()
                && work.key.owns(self.epoch, index)
                && work.key.serial == self.serial
                && self.homes.contains(&work.home.page().ticket()),
            "parking exact source phase resume"
        );
        self.pending = Some(Pending {
            key: work.key.clone(),
            cancel: work.cancel_flag(),
        });
        self.wait=Some("actual Source parked-car source worker");
        Ok(())
    }
    /// A real geometry worker has priority. Drop only the unpublished parking
    /// choice/loan; its original tile stream has no session draw or City lease.
    pub fn yield_required_world(&mut self) {
        if let Some(p) = self.pending.take() {
            p.cancel.store(true, Ordering::Release);
        }
        self.waiting = None;
        self.wait = Some("actual required World worker before parking");
    }
    pub fn follow_published(
        &mut self,
        cache: &Cache<PreparedTile>,
        replacement: &Replacement,
    ) -> Result<()> {
        ensure!(
            cache.replacement_published(replacement),
            "parking actual Cache source replacement witness"
        );
        if let Some(slot) = self.homes.iter().position(|t| *t == replacement.old()) {
            self.homes[slot] = replacement.next();
            if let Some(recipe)=&mut self.recipes[slot]{
                let index=self.map.upgrade().context("parking replacement original map retired")?;
                recipe.stamp.follow_published(&index,cache,replacement)?;
            }
            if self
                .pending
                .as_ref()
                .is_some_and(|p| p.key.tile == replacement.old().tile)
                && let Some(p) = self.pending.take()
            {
                p.cancel.store(true, Ordering::Release);
            }
            let waiting_same = match &self.waiting {
                Some(Wait::Cpu { work, .. } | Wait::Graph { work, .. }) => {
                    work.key.tile == replacement.old().tile
                }
                Some(Wait::Publish(done)) => done.key.tile == replacement.old().tile,
                None => false,
            };
            if waiting_same {
                self.waiting = None;
            }
        }
        Ok(())
    }
    /// Actual completed recipes, not offers, a historical district estimate,
    /// or a count inferred from the old primary/finite actor ceiling.
    pub fn skip_occupied(&mut self, occupied: impl Fn(&dyn Fn([f64; 2]) -> bool) -> bool) {
        for recipe in self.recipes.iter_mut().flatten() {
            filter_late_cars(&mut recipe.output, &occupied);
        }
    }
    // A movable prop can wake even a distant car on its first step.
    // Wait with the paid recipe, before allocating IDs. The live owner
    // still checks the entire contact set and all support before motion.
    #[cfg(feature="rapier-physics")]
    pub fn contact_ground(
        &self, world: &impl sop_core::play::Ground,
        reaches: impl Fn(&sop_core::driving::Car, f64) -> Result<bool>,
    ) -> Result<Option<[[f64; 2]; 2]>> {
        use sop_core::play::native_car;
        for p in self.recipes().flat_map(|r| &r.output.cars.cars) {
            if reaches(&p.car, p.ground)? && !native_car::ready(&p.car, world, CONTACT_DT) {
                return contact_region(&p.car).map(Some);
            }
        }
        Ok(None)
    }
    /// Whether the trees, shelters and signs are still as every recipe found them. While a
    /// group waits for its ground, a vehicle may knock down the shelter it was planned round.
    pub fn undisturbed(&self, index: &Arc<MapIndex>, cache: &Cache<PreparedTile>) -> bool {
        self.homes.iter().zip(&self.recipes).all(|(t, r)| {
            r.as_ref().is_some_and(|r| cache.resident(t.tile).filter(|p| p.ticket == *t).and_then(|p| p.payload.as_ref()).is_some_and(|p| r.stamp.matches(index, *t, p)))
        })
    }
    pub fn census(&self, index: &Arc<MapIndex>, cache: &Cache<PreparedTile>) -> Result<Census> {
        ensure!(
            self.ready() && self.map.ptr_eq(&Arc::downgrade(index)),
            "parking actual completed census scope"
        );
        let mut census = Census {
            accepted: 0,
            four_wheel: 0,
            moto: 0,
            pavement: 0,
            recipe_bytes: 0,
        };
        for (ticket, recipe) in self.homes.iter().zip(&self.recipes) {
            let recipe = recipe
                .as_ref()
                .context("parking incomplete accepted census")?;
            let prepared = cache
                .resident(ticket.tile)
                .filter(|r| r.ticket == *ticket)
                .and_then(|r| r.payload.as_ref())
                .context("parking accepted census World retired")?;
            ensure!(
                recipe.key.owns(self.epoch, index)
                    && recipe.stamp.matches(index, *ticket, prepared)
                    && recipe.output.counts.accepted == recipe.output.cars.cars.len(),
                "parking current accepted census witness"
            );
            census.accepted = census
                .accepted
                .checked_add(recipe.output.counts.accepted)
                .context("parking census overflow")?;
            census.four_wheel += recipe.output.counts.four_wheel;
            census.moto += recipe.output.counts.moto;
            census.pavement += recipe.output.counts.pavement;
            census.recipe_bytes += recipe.output.cars.retained_bytes();
        }
        ensure!(
            census.four_wheel + census.moto == census.accepted,
            "parking accepted census family union"
        );
        Ok(census)
    }
    pub fn recipes(&self)->impl Iterator<Item=&Recipe>{self.recipes.iter().flatten()}
    pub fn take_recipe(&mut self,slot:usize)->Option<Recipe>{self.recipes.get_mut(slot).and_then(Option::take)}
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"epoch":self.epoch,"serial":self.serial,"ready":self.ready(),"homes":self.homes.len(),"prepared":self.recipes.iter().flatten().count(),"wait":self.wait,"error":self.error,"pending":self.pending.as_ref().map(|p|p.key.tile),"waiting":match self.waiting{Some(Wait::Cpu{..})=>Some("cpu"),Some(Wait::Graph{..})=>Some("graph"),Some(Wait::Publish(_))=>Some("publication"),None=>None},"needed_cpu_bytes":self.needed_cpu(),"accepted":self.recipes.iter().flatten().map(|r|r.output.counts.accepted).sum::<usize>(),"four_wheel":self.recipes.iter().flatten().map(|r|r.output.counts.four_wheel).sum::<usize>(),"moto":self.recipes.iter().flatten().map(|r|r.output.counts.moto).sum::<usize>(),"recipes":self.recipes.iter().flatten().map(|r|serde_json::json!({"ticket":r.stamp.ticket(),"counts":r.output.counts})).collect::<Vec<_>>()})
    }
}

#[cfg(test)]
#[test]
fn parking_homes_follow_source_around_across_zero_distance_ties(){
    use sop_world::streaming::{Coverage,NearbyTiles};
    let map=MapIndex::decode(br#"{"format":2,"area":"fixture","built":"test","size":[500,500],"origin":[0,0],"tile":250,"cols":2,"rows":2,"tiles":[[0,0,0],[0,1,0],[1,0,0],[1,1,0]],"terrain":{"n":2,"step":250}}"#).unwrap();
    let coverage=Coverage::new(&map);
    let mut list=NearbyTiles::new(128).unwrap();
    for at in [[272.,125.],[125.,272.],[250.,250.],[450.,450.]] {
        coverage.around(at,380.,&mut list).unwrap();
        let wanted:Vec<_>=list.entries().iter().map(|x|x.1).collect();
        let mut got:Vec<_>=wanted.iter().copied().rev().collect();
        got.sort_by(|&a,&b|map.source_tile_order(at, a, b));
        assert_eq!(got,wanted);
    }
}
pub(super) fn accepted_world(tile:&PreparedTile)->bool{tile.world.source_ground&&tile.world.standing_request==sop_world::standing_trees::Request::Requested&&tile.world.standing.is_some()}
