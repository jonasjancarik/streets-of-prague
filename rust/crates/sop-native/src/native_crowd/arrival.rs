//! Arrival-only Source scatterPeople(false) relocation of the already-admitted
//! NativeKnown cohort. Population/density expansion is a separate missing policy.
use super::*;
use sop_core::footfall::PeopleSampler;
#[derive(Debug, Serialize)]
pub struct Receipt {
    pub moved: usize,
    pub kept: usize,
    pub unpicked: usize,
    pub held: usize,
    #[serde(serialize_with="serialize_ids")]
    moved_ids: Vec<Option<CityActorId>>,
    #[serde(skip)]
    _memory:sop_core::network::GraphMemory,
    #[serde(skip)]
    owner: std::sync::Arc<()>,
}
fn serialize_ids<S:serde::Serializer>(ids:&[Option<CityActorId>],serializer:S)->Result<S::Ok,S::Error>{ids.serialize(serializer)}
impl Receipt {
    pub fn moved_ids(&self) -> impl Iterator<Item = CityActorId> + '_ {
        self.moved_ids.iter().flatten().copied()
    }
}
impl NativeCrowd {
    /// No RNG, actor adoption, cancellation or constructor destruction. A
    /// retained not-yet-admitted appearance cannot be silently lost on arrival.
    pub(crate) fn preflight_arrival(&self, graph: &WalkGraph) -> Result<bool, NetworkError> {
        if let Some(e) = self.fault() {
            return Err(e);
        }
        if self
            .core
            .people()
            .iter()
            .any(|a| !graph.owns_edge(&a.person().edge))
        {
            return Err(NetworkError::Invalid("foreign arrival Crowd graph"));
        }
        Ok(self.pending().is_none())
    }
    /// Invoke ONCE after arrival's genuine local terrain/graph publication.
    /// Keep the arrival hold until every moved actor's real Support is available;
    /// refreshing support may be retried, but this RNG/placement pass may not.
    pub(crate) fn relocate_for_arrival(
        &mut self,
        sampler: &PeopleSampler<'_>,
        ground: &impl Ground,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<Receipt, NetworkError> {
        if !self.preflight_arrival(sampler.graph())? {
            return Err(NetworkError::Invalid("arrival pending person constructor"));
        }
        let graph = sampler.graph();
        let kept = self.mission.as_ref().and_then(|r| r.active);
        let _actors=graph.budget().reserve_memory(self.capacity*std::mem::size_of::<Option<CityActorId>>()+64)?;
        let mut actors = vec![None;self.capacity];
        for (i, p) in self.core.people().iter().enumerate() {
            actors[i] = Some(p.id());
        }
        let env = NativeEnvironment {
            ground,
            traffic: None,
            velocities: None,
            foreground: None,
        };
        let mut out = Receipt {
            moved: 0,
            kept: 0,
            unpicked: 0,
            held: 0,
            _memory:graph.budget().reserve_memory(std::mem::size_of::<Receipt>()+64+self.capacity*std::mem::size_of::<Option<CityActorId>>())?,
            moved_ids: vec![None;self.capacity],
            owner: self.mission_owner.clone(),
        };
        for id in actors.into_iter().flatten() {
            if Some(id) == kept {
                out.kept += 1;
                continue;
            }
            let picked = match sampler.pick(random, None) {
                Ok(p) => p,
                Err(e) => {
                    self.fault = Some(e);
                    return Err(e);
                }
            };
            let Some(pick) = picked else {
                out.unpicked += 1;
                continue;
            };
            // SAME lease, constructor serial, Look and Source place operation.
            if let Err(e) = self.core.relocate_at(
                graph,
                &env,
                id,
                crowd::Spot {
                    edge: pick.edge.clone(),
                    station: pick.station,
                },
                random,
            ) {
                self.fault = Some(e);
                return Err(e);
            }
            out.moved_ids[out.moved] = Some(id);
            out.moved += 1;
        }
        self.prepared = false;
        self.prepare_frame(ground)?;
        out.held = self.held[..self.core.people().len()]
            .iter()
            .filter(|h| **h)
            .count();
        self.refresh(ground)?;
        Ok(out)
    }
    pub(crate) fn arrival_support_ready(
        &mut self,
        receipt: &Receipt,
        ground: &impl Ground,
    ) -> Result<bool, NetworkError> {
        if !std::sync::Arc::ptr_eq(&receipt.owner, &self.mission_owner)
            || receipt
                .moved_ids
                .iter()
                .flatten()
                .any(|id| !self.core.people().iter().any(|a| a.id() == *id))
        {
            return Err(NetworkError::Invalid("foreign/stale arrival receipt"));
        }
        self.prepared = false;
        self.prepare_frame(ground)?;
        self.refresh(ground)?;
        // Kept distant mission contacts retain their own ordinary support hold;
        // they do not prevent the player's genuine arrival from completing.
        Ok(receipt.moved_ids.iter().flatten().all(|id| {
            self.core
                .people()
                .iter()
                .position(|a| a.id() == *id)
                .is_some_and(|i| !self.held[i])
        }))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{footfall::Footfall, network::GraphLimits};
    struct Clear;
    impl Ground for Clear {
        fn height(&self, _: f64, _: f64) -> f64 {
            2.
        }
        fn solid(&self, _: f64, _: f64) -> bool {
            false
        }
    }
    #[test]
    fn arrival_keeps_actual_reserved_mission_person_and_reuses_other_identity() {
        let fixture: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json"))
                .unwrap();
        let mut graph =
            WalkGraph::with_budget(sop_core::network::GraphBudget::new(GraphLimits::default()));
        let batch = graph
            .add_batch(
                serde_json::from_value(fixture["cases"][0]["definition"]["edges"].clone()).unwrap(),
            )
            .unwrap();
        let ids = CityIds::new(graph.budget(), 16).unwrap();
        let mut crowd = NativeCrowd::new_with_capacity(&graph, ids.clone(), 1, 8).unwrap();
        crowd
            .prepare_first(&graph, &Clear, [2., 0.], Wardrobe::default(), &mut || 0.4)
            .unwrap();
        let ambient = crowd.admit(&Clear, &mut |_| true).unwrap().unwrap();
        let token = crowd.reserve_mission(&graph, 2).unwrap();
        let mission = crowd
            .spawn_mission(
                &token,
                &graph,
                &Clear,
                [4., 0.],
                Wardrobe::default(),
                &mut || 0.4,
                &mut |_| true,
                100_000,
            )
            .unwrap()
            .unwrap();
        crowd.refresh(&Clear).unwrap();
        let before = crowd.poses().to_vec();
        let field = Footfall::prepare_red8(
            graph.budget(),
            [1, 1],
            [-100., -100., 100., 100.],
            200.,
            &[100],
            1,
        )
        .unwrap();
        let sampler = PeopleSampler::prepare(&graph, batch.edges(), &field).unwrap();
        let mut draws = 0;
        let receipt = crowd
            .relocate_for_arrival(&sampler, &Clear, &mut || {
                draws += 1;
                0.6
            })
            .unwrap();
        assert_eq!((receipt.moved, receipt.kept, receipt.held), (1, 1, 0));
        assert_eq!(draws, 2);
        assert_eq!(ids.available(), 14);
        for old in before {
            let new = crowd.poses().iter().find(|p| p.id == old.id).unwrap();
            assert_eq!(new.appearance, old.appearance);
            if old.id == mission {
                assert_eq!((new.x, new.y), (old.x, old.y));
            } else {
                assert_eq!(old.id, ambient);
                assert_ne!((new.x, new.y), (old.x, old.y));
            }
        }
        assert!(crowd.arrival_support_ready(&receipt, &Clear).unwrap());
        let mut foreign = NativeCrowd::new_with_capacity(&graph, ids, 0, 8).unwrap();
        assert!(foreign.arrival_support_ready(&receipt, &Clear).is_err());
        let empty = PeopleSampler::prepare(&graph, &[], &field).unwrap();
        let null = crowd
            .relocate_for_arrival(&empty, &Clear, &mut || {
                panic!("Source empty sampler does not draw")
            })
            .unwrap();
        assert_eq!((null.moved, null.kept, null.unpicked), (0, 1, 1));
        assert!(crowd.arrival_support_ready(&null, &Clear).unwrap());
    }
}
