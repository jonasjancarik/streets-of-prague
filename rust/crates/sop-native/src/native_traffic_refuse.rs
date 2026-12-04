//! Source Refuse borrows the existing Traffic car, route and same City lease.
use super::*;
impl NativeTraffic {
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
        }
        Ok(())
    }
    pub(crate) fn take_refuse(
        &mut self,
        token: &sop_core::traffic::RefuseCart,
    ) -> Result<(CityVehicle, sop_core::traffic::RefuseDriver), NetworkError> {
        self.traffic.take_refuse(token)
    }
}
