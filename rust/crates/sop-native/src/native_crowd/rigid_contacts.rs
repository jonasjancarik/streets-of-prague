//! Full-ID Source retirement witness for one external rigid-contact frame.
//! No lease, actor, movement, RNG or mission ownership is acquired here.
use sop_core::{city_identity::CityActorId, network::NetworkError};
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Outcome {
    Live,
    RetiredBeforeEffects,
}
pub(crate) struct Frame<const N: usize = 8> {
    stamp: Option<(u64, u64)>,
    ids: [Option<CityActorId>; N],
    retired: [bool; N],
    delivered: [bool; N],
}
impl<const N: usize> Default for Frame<N> {
    fn default() -> Self {
        Self {
            stamp: None,
            ids: [None; N],
            retired: [false; N],
            delivered: [false; N],
        }
    }
}
impl<const N: usize> Frame<N> {
    pub fn prepared(&self) -> bool {
        self.stamp.is_some()
    }
    pub fn contains(&self, id: CityActorId) -> bool {
        self.ids.contains(&Some(id))
    }
    pub fn begin(
        &mut self,
        stamp: (u64, u64),
        ids: [Option<CityActorId>; N],
    ) -> Result<(), NetworkError> {
        if self.stamp == Some(stamp)
            && self.ids == ids
            && !self.retired.into_iter().any(|v| v)
            && !self.delivered.into_iter().any(|v| v)
        {
            return Ok(());
        }
        if stamp.0 == 0
            || stamp.1 == 0
            || self.stamp.is_some_and(|s| s.0 == stamp.0 && s.1 >= stamp.1)
        {
            return Err(NetworkError::Invalid("R2 person frame sequence"));
        }
        for (i, id) in ids.iter().enumerate() {
            if id.is_some() && ids[..i].contains(id) {
                return Err(NetworkError::Invalid("R2 duplicate full person ID"));
            }
        }
        *self = Self {
            stamp: Some(stamp),
            ids,
            ..Default::default()
        };
        Ok(())
    }
    pub fn retired(&mut self, id: CityActorId) {
        if let Some(i) = self.ids.iter().position(|v| *v == Some(id)) {
            self.retired[i] = true;
        }
    }
    pub fn consume(
        &mut self,
        stamp: (u64, u64),
        id: CityActorId,
        live: bool,
    ) -> Result<Outcome, NetworkError> {
        if self.stamp != Some(stamp) {
            return Err(NetworkError::Invalid("R2 stale person receipt"));
        }
        let i = self
            .ids
            .iter()
            .position(|v| *v == Some(id))
            .ok_or(NetworkError::Invalid("R2 unknown full person ID"))?;
        if self.delivered[i] || (!live && !self.retired[i]) || (live && self.retired[i]) {
            return Err(NetworkError::Invalid(
                "R2 duplicate or missing person outcome",
            ));
        }
        self.delivered[i] = true;
        Ok(if live {
            Outcome::Live
        } else {
            Outcome::RetiredBeforeEffects
        })
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"stamp":self.stamp,"ids":self.ids.as_slice(),"retired_by_source":self.retired.as_slice(),"delivered":self.delivered.as_slice()})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use sop_core::{
        city_identity::CityIds,
        network::{GraphBudget, GraphLimits},
    };
    #[test]
    fn retired_full_id_is_consumed_once_and_never_redirected_to_reused_slot() {
        let ids = CityIds::new(&GraphBudget::new(GraphLimits::default()), 1).unwrap();
        let lease = ids.allocate().unwrap();
        let id = lease.id();
        let mut f = Frame::default();
        f.begin((7, 1), [Some(id), None, None, None, None, None, None, None])
            .unwrap();
        assert!(f.consume((7, 0), id, true).is_err());
        assert!(f.consume((7, 1), id, false).is_err());
        f.retired(id);
        drop(lease);
        let next = ids.allocate().unwrap();
        assert_eq!(next.id().slot(), id.slot());
        assert_ne!(next.id(), id);
        assert!(f.consume((7, 1), next.id(), true).is_err());
        assert_eq!(
            f.consume((7, 1), id, false).unwrap(),
            Outcome::RetiredBeforeEffects
        );
        assert!(f.consume((7, 1), id, false).is_err());
        assert!(f.begin((7, 1), [None; 8]).is_err());
        f.begin(
            (7, 2),
            [Some(next.id()), None, None, None, None, None, None, None],
        )
        .unwrap();
        assert_eq!(f.consume((7, 2), next.id(), true).unwrap(), Outcome::Live);
        assert!(f.consume((7, 2), next.id(), true).is_err());
    }
}
