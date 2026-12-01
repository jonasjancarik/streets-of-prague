//! Linear post-contact population phase; legacy step wrappers execute it inline.
use super::*;
#[derive(Clone, Copy)]
pub(super) struct Meta {
    sequence: u64,
    dt: f64,
    clock: f64,
    density: Density,
    graph: usize,
    edges: usize,
}
impl Meta {
    pub(super) fn new(graph: &DriveGraph, frame: &Frame<'_>, sequence: u64) -> Self {
        Self {
            sequence,
            dt: frame.dt,
            clock: frame.clock,
            density: frame.density,
            graph: std::ptr::from_ref(graph) as usize,
            edges: graph.edges().len(),
        }
    }
}
/// Genuine existing Source lifeT trigger. No public constructor or second timer.
#[allow(
    dead_code,
    reason = "Additive actual life receipt is consumed by the shared-bike host"
)]
pub struct CityLife {
    pub(super) sequence: u64,
    pub(super) clock: f64,
}
#[allow(
    dead_code,
    reason = "Additive actual life receipt is consumed by the shared-bike host"
)]
impl CityLife {
    pub fn sequence(&self) -> u64 {
        self.sequence
    }
    pub fn clock(&self) -> f64 {
        self.clock
    }
}
/// Dropping an unfinished token leaves the Traffic owner pending, preventing a
/// second controller/RNG step. Whole-scene retirement may drop both together.
#[must_use]
pub struct Population {
    owner: Arc<()>,
    meta: Meta,
}
#[must_use]
#[allow(
    dead_code,
    reason = "The shared-bike host opts into this additive phase after readiness"
)]
pub struct DeferredStep {
    receipt: Receipt,
    population: Option<Population>,
}
#[allow(
    dead_code,
    reason = "The shared-bike host opts into this additive phase after readiness"
)]
impl DeferredStep {
    pub fn receipt(&self) -> Receipt {
        self.receipt
    }
    pub fn take_population(&mut self) -> Option<Population> {
        self.population.take()
    }
}
impl NativeTraffic {
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn step_owned_with_vehicles_deferred(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        bodies: impl IntoIterator<Item = ExternalBody>,
        people: &[PersonObstacle],
        random: &mut dyn FnMut() -> f64,
        admission: VehicleAdmission,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
        hosts: &HostSnapshot,
    ) -> Result<DeferredStep, NetworkError> {
        if self.pending_population.is_some() {
            return Err(NetworkError::Invalid("unfinished native population phase"));
        }
        self.defer_population = true;
        let result = self.step_owned_with_vehicles(
            graph, world, frame, bodies, people, random, admission, ready, hosts,
        );
        self.defer_population = false;
        let receipt = result?;
        let population = self.pending_population.map(|meta| Population {
            owner: self.population_owner.clone(),
            meta,
        });
        Ok(DeferredStep {
            receipt,
            population,
        })
    }
    #[allow(clippy::too_many_arguments, dead_code)]
    pub fn finish_population(
        &mut self,
        population: Population,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        admission: VehicleAdmission,
        ready: &mut impl FnMut(VehicleNeed) -> bool,
        on_city_life: impl FnOnce(&CityLife, &mut dyn FnMut() -> f64) -> Result<(), NetworkError>,
    ) -> Result<Receipt, NetworkError> {
        if !Arc::ptr_eq(&self.population_owner, &population.owner) {
            return Err(NetworkError::Invalid("foreign native population owner"));
        }
        self.check(frame)?;
        let m = population.meta;
        if self
            .pending_population
            .is_none_or(|p| p.sequence != m.sequence)
            || self.steps != m.sequence
            || frame.dt != m.dt
            || frame.clock != m.clock
            || frame.density != m.density
            || std::ptr::from_ref(graph) as usize != m.graph
            || graph.edges().len() != m.edges
        {
            return Err(NetworkError::Invalid("stale native population inputs"));
        }
        let mut readiness = Readiness::Vehicles { admission, ready };
        readiness.validate()?;
        let mut receipt = Receipt {
            updated: true,
            ..Default::default()
        };
        let result = self.advance_population(
            graph,
            world,
            frame,
            random,
            &mut readiness,
            &mut receipt,
            on_city_life,
        );
        self.latch(result)?;
        self.pending_population = None;
        Ok(receipt)
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn advance_population(
        &mut self,
        graph: &DriveGraph,
        world: &impl Ground,
        frame: &mut Frame<'_>,
        random: &mut dyn FnMut() -> f64,
        ready: &mut Readiness<'_>,
        receipt: &mut Receipt,
        on_city_life: impl FnOnce(&CityLife, &mut dyn FnMut() -> f64) -> Result<(), NetworkError>,
    ) -> Result<(), NetworkError> {
        let g = frame.game;
        // A resource/readiness-interrupted batch resumes its remaining attempts.
        // Population timers freeze while interrupted; real admitted cars still move.
        if self.batch.is_some() {
            self.continue_batch(graph, world, frame, random, ready, receipt)?;
        } else {
            self.life_t -= frame.dt;
            if self.life_t < 0. {
                self.life_t = 0.5;
                self.life_rounds += 1;
                let [x, y] = actor(g);
                self.retire.clear();
                for a in self.traffic.agents() {
                    if held(&self.held_mask, a.vehicle().id()) {
                        continue;
                    }
                    let c = &a.vehicle().car;
                    if (a.source_state().jam > 30.
                        || distance(c.x - x, c.y - y) > LIFE_RADIUS * 1.3)
                        && (frame.offscreen)(c.x, c.y)
                    {
                        self.retire.push((a.vehicle().id(), Recycle::JamOrDistance));
                    }
                }
                for i in 0..self.retire.len() {
                    let (id, reason) = self.retire[i];
                    self.recycle(id, reason, receipt)?;
                }
                self.wanted = self.target(frame.clock, frame.density)?;
                let mut surplus = self.agents().len().saturating_sub(self.wanted).min(3);
                self.retire.clear();
                for a in self.traffic.agents() {
                    if held(&self.held_mask, a.vehicle().id()) {
                        continue;
                    }
                    if surplus == 0 {
                        break;
                    }
                    let c = &a.vehicle().car;
                    if matches!(c.logical_key(), "bus" | "minibus" | "police" | "garbage")
                        || !(frame.offscreen)(c.x, c.y)
                    {
                        continue;
                    }
                    self.retire.push((a.vehicle().id(), Recycle::Surplus));
                    surplus -= 1;
                }
                for i in 0..self.retire.len() {
                    let (id, reason) = self.retire[i];
                    self.recycle(id, reason, receipt)?;
                }
                let life = CityLife {
                    sequence: self.steps,
                    clock: frame.clock,
                };
                on_city_life(&life, random)?;
            }
            self.spawn_t -= frame.dt;
            self.wanted = self.target(frame.clock, frame.density)?;
            if self.spawn_t < 0. && self.agents().len() < self.wanted {
                self.spawn_t = 0.25;
                self.refill_rounds += 1;
                self.batch = Some(Batch {
                    kind: BatchKind::Refill,
                    remaining: 10,
                });
                self.continue_batch(graph, world, frame, random, ready, receipt)?;
            }
        }
        let mask = &self.held_mask;
        self.traffic
            .track_support_guarded(world, &mut |a| !held(mask, a.vehicle().id()))?;

        Ok(())
    }
}
