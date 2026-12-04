//! A real Source Garbage constructor retained across actual host clearance.
//! No alternative factory, replacement ID, guessed body or second mover.
use super::*;
use crate::network::{DriveGraphIdentity, GraphMemory};
pub struct StagedRefuse {
    agent: Agent,
    token: RefuseCart,
    owner: DriveGraphIdentity,
    _memory: GraphMemory,
}
impl StagedRefuse {
    pub fn vehicle(&self) -> &CityVehicle {
        &self.agent.vehicle
    }
    pub fn support_mut(&mut self) -> (&Car, &mut Support) {
        (&self.agent.vehicle.car, &mut self.agent.vehicle.support)
    }
    pub fn current(&self, traffic: &Traffic, graph: &DriveGraph) -> bool {
        graph.owns_identity(&self.owner)
            && graph.owns_edge(self.agent.route.head())
            && self
                .agent
                .route
                .legs()
                .iter()
                .all(|leg| leg.edge().is_none_or(|edge| graph.owns_edge(edge)))
            && self.token.current(&traffic.ids)
            && self.agent.vehicle.has_city_owner(&traffic.ids)
            && traffic.ids.is_live(self.agent.vehicle.id())
    }
    /// The same actual Source birth is published after this frame's sole solve.
    /// Run its normal controller once, but leave its physical displacement to
    /// the next genuine R2 step. This creates no external-motion receipt.
    pub fn defer_first_physical_step(&mut self) {
        self.agent
            .refuse
            .as_mut()
            .expect("authenticated Refuse constructor")
            .birth_step = true;
    }
    pub const fn capacity_bytes() -> usize {
        std::mem::size_of::<Self>()
    }
}
#[allow(
    clippy::large_enum_variant,
    reason = "One inline non-Clone actual Agent keeps its prepaid Source ownership through a readiness interruption"
)]
pub enum RefuseConstruction {
    Ready(StagedRefuse),
    Blocked {
        candidate: SpawnCandidate,
        gate: AdmissionGate,
    },
}
pub struct RefusePublishError {
    pub error: NetworkError,
    pub staged: StagedRefuse,
}
impl std::fmt::Debug for RefusePublishError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RefusePublishError")
            .field("error", &self.error)
            .field("id", &self.staged.vehicle().id())
            .finish()
    }
}
impl Traffic {
    pub fn stage_refuse(
        &mut self,
        g: &DriveGraph,
        candidate: SpawnCandidate,
        ready: &mut impl FnMut(FourWheelClass) -> bool,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<RefuseConstruction, NetworkError> {
        if candidate.kind != "garbage" {
            return Err(NetworkError::Invalid(
                "Refuse Source Garbage constructor kind",
            ));
        }
        // Traffic's whole Vec allocation remains live. Charge the escaping
        // Agent separately BEFORE constructor allocation, lease or RNG effects.
        let memory = g.budget().reserve_memory(StagedRefuse::capacity_bytes())?;
        match self.admit(g, candidate, ready, random)? {
            SpawnOutcome::Blocked { candidate, gate } => {
                Ok(RefuseConstruction::Blocked { candidate, gate })
            }
            SpawnOutcome::Spawned(id) => {
                let token = self.configure_refuse(id)?;
                let agent = self
                    .agents
                    .pop()
                    .ok_or(NetworkError::Invalid("Refuse actual constructor append"))?;
                if agent.vehicle.id() != id {
                    return Err(NetworkError::Invalid("Refuse Source Agent order"));
                }
                Ok(RefuseConstruction::Ready(StagedRefuse {
                    agent,
                    token,
                    owner: g.identity(),
                    _memory: memory,
                }))
            }
            SpawnOutcome::Empty => Err(NetworkError::Invalid(
                "Refuse selected constructor became empty",
            )),
        }
    }
    #[allow(
        clippy::result_large_err,
        reason = "Return the exact non-Clone Agent/lease on refused publication without allocating another body"
    )]
    pub fn publish_refuse(
        &mut self,
        g: &DriveGraph,
        staged: StagedRefuse,
    ) -> Result<RefuseCart, RefusePublishError> {
        let error = if !self.owns_graph(g) || !staged.current(self, g) {
            Some(NetworkError::Invalid("Refuse staged graph/namespace owner"))
        } else if self
            .agents
            .iter()
            .any(|a| a.vehicle.id() == staged.vehicle().id())
        {
            Some(NetworkError::Invalid("Refuse duplicate actual Agent"))
        } else if self.agents.len() == self.limits.agents {
            Some(NetworkError::Limit("Refuse retained Traffic slot"))
        } else {
            None
        };
        if let Some(error) = error {
            return Err(RefusePublishError { error, staged });
        }
        let StagedRefuse {
            agent,
            token,
            owner: _,
            _memory,
        } = staged;
        self.agents.push(agent);
        drop(_memory);
        Ok(token)
    }
}
