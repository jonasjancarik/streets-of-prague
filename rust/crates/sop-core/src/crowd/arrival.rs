//! Source main.scatterPeople(false) existing-person write followed by Crowd.place.
//! Caller owns the genuine ordered sampler and kept-person policy.
use super::*;
impl Crowd {
    pub fn preflight_relocate(
        &self,
        graph: &WalkGraph,
        id: CityActorId,
        at: &Spot,
    ) -> Result<(), Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if !self.people.iter().any(|a| a.id() == id)
            || !graph.owns_edge(&at.edge)
            || at.edge.refs() == 0
            || !at.station.is_finite()
            || at.station < 0.
            || at.station > at.edge.path().length()
        {
            return Err(Error::Invalid("crowd arrival actor/spot"));
        }
        Ok(())
    }
    /// Move the same owned Civilian out temporarily so Source place can borrow
    /// its caches. No duplicate lease/person is created and order is restored
    /// even if a real post-mutation query faults. Source does not reset Look,
    /// serial, animation, heading-side intent, injury or jump fields here.
    pub fn relocate_at(
        &mut self,
        graph: &WalkGraph,
        env: &dyn Environment,
        id: CityActorId,
        at: Spot,
        random: &mut dyn FnMut() -> f64,
    ) -> Result<(), Error> {
        self.preflight_relocate(graph, id, &at)?;
        let i = self.people.iter().position(|a| a.id() == id).unwrap();
        let mut actor = self.people.remove(i);
        actor.data.edge = at.edge;
        actor.data.station = at.station;
        actor.data.state = State::Walk;
        actor.data.vx = 0.;
        actor.data.vy = 0.;
        let q = Queries::new(env, self.limits.work);
        self.place(graph, &q, &mut actor.data, random);
        self.people.insert(i, actor);
        self.last_work = self.limits.work - q.left.get();
        if let Some(e) = q.fault.get() {
            self.fault = Some(e);
            return Err(e);
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    struct Clear;
    impl Environment for Clear {
        fn cell(&self, _: f64, _: f64) -> Result<u8, Error> {
            Ok(0)
        }
        fn fence(&self, _: f64, _: f64, _: f64, _: f64) -> Result<bool, Error> {
            Ok(false)
        }
        fn road(&self, _: f64, _: f64) -> Result<Option<bool>, Error> {
            Ok(None)
        }
        fn obstacles(
            &self,
            _: f64,
            _: f64,
            _: f64,
            _: &mut dyn FnMut(Obstruction),
        ) -> Result<(), Error> {
            Ok(())
        }
    }
    #[test]
    fn source_arrival_reuses_actual_lease_look_and_order_without_constructor_rng() {
        let f: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json"))
                .unwrap();
        let mut graph = WalkGraph::default();
        let batch = graph
            .add_batch(
                serde_json::from_value(f["cases"][0]["definition"]["edges"].clone()).unwrap(),
            )
            .unwrap();
        let mut c = Crowd::new(
            &graph,
            Limits {
                people: 2,
                ..Default::default()
            },
        )
        .unwrap();
        let ids = CityIds::new(graph.budget(), 8).unwrap();
        for station in [2., 6.] {
            c.prepare_at(
                &graph,
                &Clear,
                Spot {
                    edge: batch.edges()[0].clone(),
                    station,
                },
                Wardrobe::default(),
                &mut || 0.4,
            )
            .unwrap();
            c.admit(&ids, &mut |_| true).unwrap();
        }
        let before: Vec<_> = c
            .people()
            .iter()
            .map(|a| (a.id(), a.person().clone()))
            .collect();
        let mut calls = 0;
        c.relocate_at(
            &graph,
            &Clear,
            before[0].0,
            Spot {
                edge: batch.edges()[0].clone(),
                station: 10.,
            },
            &mut || {
                calls += 1;
                0.4
            },
        )
        .unwrap();
        assert_eq!(calls, 0); // Clear placement does not rerun constructor/look RNG.
        assert_eq!(
            c.people().iter().map(Civilian::id).collect::<Vec<_>>(),
            before.iter().map(|p| p.0).collect::<Vec<_>>()
        );
        let p = c.people()[0].person();
        assert_eq!(p.appearance, before[0].1.appearance);
        assert_eq!(p.serial, before[0].1.serial);
        assert_eq!(p.station, 10.);
        assert_eq!((p.vx, p.vy), (0., 0.));
        assert_eq!(p.state, State::Walk);
        assert_eq!(p.animation.t, before[0].1.animation.t);
        assert_eq!(ids.available(), 6);
        let foreign = WalkGraph::with_budget(graph.budget().clone());
        assert!(
            c.relocate_at(
                &foreign,
                &Clear,
                before[0].0,
                Spot {
                    edge: batch.edges()[0].clone(),
                    station: 1.
                },
                &mut || panic!("foreign placement cannot draw")
            )
            .is_err()
        );
        assert_eq!(c.people()[0].person().station, 10.);
        assert_eq!(c.people()[1].person().station, before[1].1.station);
    }
}
