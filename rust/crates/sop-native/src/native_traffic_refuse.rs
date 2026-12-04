//! Source Refuse borrows the existing Traffic car, route and same City lease.
use super::*;
/// One authentic new Refuse Agent can be published by the Source send phase.
/// Its already-solved frame has no finite readback; retain only full ownership
/// and the sealed birth scope until the next real supported pre-solve boundary.
pub(super) struct Birth {
    pub(super) id: CityActorId,
    credit: BirthReservation,
}
struct BirthReservation {
    epoch: u64,
    sequence: u64,
    step: u64,
    _memory: sop_core::network::GraphMemory,
}
pub(crate) struct Staged {
    actual: traffic::StagedRefuse,
    birth: Option<BirthReservation>,
}
impl Staged {
    pub fn vehicle(&self) -> &CityVehicle {
        self.actual.vehicle()
    }
    pub fn support_mut(&mut self) -> (&Car, &mut sop_core::support::Support) {
        self.actual.support_mut()
    }
}
#[allow(
    clippy::large_enum_variant,
    reason = "The Source constructor's exact non-Clone Agent remains in its prepaid continuation"
)]
pub(crate) enum Construction {
    Ready(Staged),
    Blocked {
        candidate: SpawnCandidate,
        gate: AdmissionGate,
    },
}
pub(crate) struct PublishError {
    pub error: NetworkError,
    pub staged: Staged,
}
impl NativeTraffic {
    pub(crate) fn stage_refuse(
        &mut self,
        graph: &DriveGraph,
        candidate: SpawnCandidate,
        scope: Option<(u64, u64)>,
        ready: &mut impl FnMut(FourWheelClass) -> bool,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<Construction, NetworkError> {
        if self.fault.is_some() || self.pending_population.is_some() || self.refuse_birth.is_some()
        {
            return Err(NetworkError::Invalid(
                "Refuse actual Source constructor phase",
            ));
        }
        // Prepay the escaping physical birth witness BEFORE any constructor
        // draw/lease. It follows the original staged Agent through every hold.
        let birth = if let Some((epoch, sequence)) = scope {
            if self.r2_movers.frame != Some((epoch, sequence)) || epoch == 0 || sequence == 0 {
                return Err(NetworkError::Invalid("Refuse actual sealed birth scope"));
            }
            Some(BirthReservation {
                epoch,
                sequence,
                step: self.steps,
                _memory: graph
                    .budget()
                    .reserve_memory(std::mem::size_of::<Option<Birth>>())?,
            })
        } else {
            None
        };
        match self.traffic.stage_refuse(graph, candidate, ready, random)? {
            traffic::RefuseConstruction::Ready(actual) => {
                Ok(Construction::Ready(Staged { actual, birth }))
            }
            traffic::RefuseConstruction::Blocked { candidate, gate } => {
                Ok(Construction::Blocked { candidate, gate })
            }
        }
    }
    pub(crate) fn refuse_staged_current(&self, graph: &DriveGraph, staged: &Staged) -> bool {
        staged.actual.current(&self.traffic, graph)
    }
    #[allow(
        clippy::result_large_err,
        reason = "Return the original actual Agent on a held publication without allocating another body"
    )]
    pub(crate) fn publish_refuse(
        &mut self,
        graph: &DriveGraph,
        mut staged: Staged,
    ) -> Result<traffic::RefuseCart, PublishError> {
        if let Some(birth) = &staged.birth {
            if self.refuse_birth.is_some()
                || self.r2_movers.frame != Some((birth.epoch, birth.sequence))
                || birth.step != self.steps
            {
                return Err(PublishError {
                    error: NetworkError::Invalid("Refuse current sole birth frame"),
                    staged,
                });
            }
            staged.actual.defer_first_physical_step();
        }
        let Staged { actual, birth } = staged;
        match self.traffic.publish_refuse(graph, actual) {
            Ok(token) => {
                self.refuse_birth = birth.map(|credit| Birth {
                    id: token.id(),
                    credit,
                });
                Ok(token)
            }
            Err(error) => Err(PublishError {
                error: error.error,
                staged: Staged {
                    actual: error.staged,
                    birth,
                },
            }),
        }
    }
    fn cancel_refuse_birth(&mut self, id: CityActorId) {
        if self.current_refuse_birth(id) {
            self.refuse_birth = None;
            if let Some(slot) = self.held_mask.get_mut(id.slot() as usize)
                && *slot == Some(id)
            {
                *slot = None;
            }
            self.held_actors.retain(|held| *held != id);
        }
    }
    pub(super) fn current_refuse_birth(&self, id: CityActorId) -> bool {
        self.refuse_birth
            .as_ref()
            .is_some_and(|birth| birth.id == id)
    }
    /// Called only before the NEXT sole R2 solve, after the old Source tail.
    /// Missing actual support keeps this full-ID witness and no body advances.
    /// Returning a point asks the existing mandatory residency path for 8m.
    pub(crate) fn release_refuse_birth(
        &mut self,
        world: &impl Ground,
        epoch: u64,
        next_sequence: u64,
    ) -> Result<Option<[f64; 2]>, NetworkError> {
        let Some(birth) = &self.refuse_birth else {
            return Ok(None);
        };
        if birth.credit.epoch != epoch
            || birth.credit.sequence >= next_sequence
            || birth.credit.step.checked_add(1) != Some(self.steps)
        {
            return Err(NetworkError::Invalid(
                "Refuse next sole physical birth boundary",
            ));
        }
        let id = birth.id;
        let Some(vehicle) = self.traffic.vehicle_mut(id) else {
            self.cancel_refuse_birth(id);
            return Ok(None);
        };
        if !traffic_footprint_ready(world, &vehicle.car) {
            return Ok(Some([vehicle.car.x, vehicle.car.y]));
        }
        vehicle.support.track(world, vehicle.car.x, vehicle.car.y);
        if vehicle
            .support
            .height
            .is_none_or(|height| !height.is_finite())
        {
            return Err(NetworkError::Invalid("Refuse actual next-step support"));
        }
        // Clear only the known birth bit, preserving any independently held
        // current ground or bus-navigation obligation on the same actor.
        if !self
            .bus_navigation
            .as_ref()
            .is_some_and(|guard| guard.holds(id))
        {
            if let Some(slot) = self.held_mask.get_mut(id.slot() as usize)
                && *slot == Some(id)
            {
                *slot = None;
            }
            self.held_actors.retain(|held| *held != id);
        }
        self.refuse_birth = None;
        Ok(None)
    }

    pub(crate) fn prepare_refuse_candidate(
        &self,
        graph: &DriveGraph,
        sampler: &SpawnSampler,
        random: &mut dyn FnMut() -> f64,
        avoid: &mut impl FnMut([f64; 2], &DriveEdge, f64) -> bool,
    ) -> Result<Option<SpawnCandidate>, NetworkError> {
        if self.fault.is_some() || self.pending_population.is_some() {
            return Err(NetworkError::Invalid("Refuse Traffic Source phase"));
        }
        if !matches!(sampler.kind(),SpawnKind::Explicit(kind)if kind=="garbage") {
            return Err(NetworkError::Invalid("Refuse actual Garbage sampler"));
        }
        self.traffic
            .prepare_candidate(graph, sampler, random, avoid)
    }
    pub(crate) fn configure_refuse(
        &mut self,
        id: CityActorId,
    ) -> Result<sop_core::traffic::RefuseCart, NetworkError> {
        self.traffic.configure_refuse(id)
    }
    pub(crate) fn commit_refuse_round(
        &mut self,
        advance: sop_core::refuse::Advance,
        round: &mut sop_core::refuse::Round,
        graph: &DriveGraph,
        token: &sop_core::traffic::RefuseCart,
        bins: &mut [sop_core::refuse::Bin],
        world: &impl sop_core::refuse::Environment,
    ) -> Result<(), NetworkError> {
        advance.commit(round, &mut self.traffic, graph, token, bins, world)
    }
    pub(crate) fn reset_refuse(
        &mut self,
        token: &sop_core::traffic::RefuseCart,
    ) -> Result<(), NetworkError> {
        if self.traffic.refuse_frame(token).is_some() {
            self.traffic.abandon_refuse(token)?;
            self.cancel_refuse_birth(token.id());
        }
        Ok(())
    }
    pub(crate) fn take_refuse(
        &mut self,
        token: &sop_core::traffic::RefuseCart,
    ) -> Result<(CityVehicle, sop_core::traffic::RefuseDriver), NetworkError> {
        let taken = self.traffic.take_refuse(token)?;
        self.cancel_refuse_birth(token.id());
        Ok(taken)
    }
}
