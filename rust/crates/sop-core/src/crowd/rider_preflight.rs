//! Bounded preparation of the SAME Source nearest/side tables, never an actor
//! constructor. A host must prove real level-zero support for every query box.
use super::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct SpawnRegionReceipt {
    pub cells: usize,
    pub edges: usize,
    pub work: usize,
    pub cache_bytes: usize,
}

impl Crowd {
    /// Certify all nearest candidates for the supplied possible spawn regions.
    /// Candidate traversal/filtering is unchanged. An indoor/fallback branch,
    /// stale classification, missing support, or bounded-work refusal holds
    /// before the caller's physics step. No RNG, identity, clock or person write.
    /// Existing GraphBudget leases own every side-table allocation.
    pub fn prepare_spawn_regions(
        &mut self,
        graph: &WalkGraph,
        env: &dyn Environment,
        regions: &[[[f64; 2]; 2]],
        ready: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
    ) -> Result<SpawnRegionReceipt, Error> {
        if let Some(e) = self.fault {
            return Err(e);
        }
        if self.pending.is_some() || regions.is_empty() || regions.len() > MAX_PEOPLE {
            return Err(Error::Invalid("rider spawn region phase"));
        }
        if self
            .graph_anchor
            .as_ref()
            .is_none_or(|e| !graph.owns_edge(e))
        {
            return Err(Error::Invalid("rider spawn graph owner"));
        }
        let q = Queries::new(env, self.limits.work);
        let budget = self.budget;
        let before = self.cache_bytes;
        let result = self.prepare_spawn_regions_inner(&q, regions, ready);
        // Cold preparation cannot steal or manufacture Source lazy-work credit,
        // including missing-support/work/error exits after some valid warming.
        self.budget = budget;
        self.last_work = self.limits.work - q.left.get();
        if let Some(e) = q.fault.get() {
            return Err(e);
        }
        result.map(|(cells, edges)| SpawnRegionReceipt {
            cells,
            edges,
            work: self.last_work,
            cache_bytes: self.cache_bytes.saturating_sub(before),
        })
    }

    fn prepare_spawn_regions_inner(
        &mut self,
        q: &Queries<'_>,
        regions: &[[[f64; 2]; 2]],
        ready: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
    ) -> Result<(usize, usize), Error> {
        // Stack-only references; no speculative actors/leases or per-step Vec.
        let mut edges: [Option<Arc<WalkEdge>>; 128] = std::array::from_fn(|_| None);
        let mut count = 0;
        let mut cells = 0usize;
        for &region in regions {
            if !region
                .into_iter()
                .flatten()
                .all(|v| v.is_finite() && v.abs() < 1e8)
                || (0..2).any(|a| region[0][a] > region[1][a])
            {
                return Err(Error::Invalid("rider spawn region"));
            }
            let support_region = [region[0].map(|v| v - 8.), region[1].map(|v| v + 8.)];
            if !q.charge() || !ready(support_region) {
                return Err(Error::Invalid("rider spawn support unready"));
            }
            let lo = region[0].map(|v| (v / 16.).floor() as i32);
            let hi = region[1].map(|v| (v / 16.).floor() as i32);
            let n = usize::try_from(i64::from(hi[0] - lo[0] + 1) * i64::from(hi[1] - lo[1] + 1))
                .map_err(|_| Error::Limit("rider nearest cells"))?;
            cells = cells
                .checked_add(n)
                .ok_or(Error::Limit("rider nearest cells"))?;
            if cells > 32 {
                return Err(Error::Limit("rider nearest cells"));
            }
            for cx in lo[0]..=hi[0] {
                for cy in lo[1]..=hi[1] {
                    let mut found = false;
                    // Same square order and first nonempty eligible radius as
                    // nearest_inner; collect every possible winner in that cell.
                    for radius in 1..=4 {
                        if found {
                            break;
                        }
                        for i in -radius..=radius {
                            for j in -radius..=radius {
                                if let Some(segments) = self.segments.get(&(cx + i, cy + j)) {
                                    for s in segments {
                                        if !q.charge() {
                                            return Err(Error::Limit("rider nearest work"));
                                        }
                                        let excluded = s.edge.path().length() >= 2.
                                            && self
                                                .sides
                                                .get(&s.edge.serial().0)
                                                .is_some_and(|m| m.inside > 0.3);
                                        if excluded {
                                            // Source nearest uses even an old classification.
                                            // Do not warm/reclassify it into a new candidate.
                                            if self
                                                .sides
                                                .get(&s.edge.serial().0)
                                                .is_none_or(|m| self.clock + 0.05 - m.at >= 60.)
                                            {
                                                return Err(Error::Invalid(
                                                    "rider stale nearest filter",
                                                ));
                                            }
                                            continue;
                                        }
                                        found = true;
                                        if !edges[..count]
                                            .iter()
                                            .flatten()
                                            .any(|e| Arc::ptr_eq(e, &s.edge))
                                        {
                                            if count == edges.len() {
                                                return Err(Error::Limit("rider nearest edges"));
                                            }
                                            edges[count] = Some(s.edge.clone());
                                            count += 1;
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if !found {
                        return Err(Error::Invalid("rider nearest fallback unsupported"));
                    }
                }
            }
        }
        for edge in edges[..count].iter().flatten() {
            let raw = edge.raw();
            if raw.bridge
                || raw.tunnel
                || raw.level.is_some_and(|l| l != 0)
                || raw
                    .levels
                    .as_ref()
                    .is_some_and(|ls| ls.iter().any(|(_, l)| *l != 0))
            {
                return Err(Error::Invalid("rider layered spawn unsupported"));
            }
            let margin = 14f64.max(raw.width / 2.) + 2.;
            let mut bounds = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
            for p in edge.path().pts() {
                if !q.charge() {
                    return Err(Error::Limit("rider support work"));
                }
                for a in 0..2 {
                    bounds[0][a] = bounds[0][a].min(p[a] - margin);
                    bounds[1][a] = bounds[1][a].max(p[a] + margin);
                }
            }
            if !q.charge() || !ready(bounds) {
                return Err(Error::Invalid("rider side support unready"));
            }
            // Prove warming cannot change nearest's eligible filter or cause
            // Source place to jump to an adjacent/random anywhere edge.
            let n = 2usize.max((edge.path().length() / 3.).round() as usize + 1);
            if n > self.limits.stations {
                return Err(Error::Limit("rider side stations"));
            }
            let mut solid = 0;
            for i in 0..n {
                let p = edge
                    .path()
                    .at(edge.path().length() * i as f64 / (n - 1) as f64);
                if q.cell(p.x, p.y) != 0 {
                    solid += 1;
                }
            }
            if solid as f64 / n as f64 > 0.3 {
                return Err(Error::Invalid("rider indoor fallback unsupported"));
            }
            if !self.sides(q, edge, true) {
                return Err(q
                    .fault
                    .get()
                    .unwrap_or(Error::Invalid("rider side preparation")));
            }
        }
        Ok((cells, count))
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
    fn prepared_regions_preserve_source_selection_rng_and_lazy_credit() {
        let fixture: serde_json::Value =
            serde_json::from_slice(include_bytes!("../../../../tests/fixtures/crowd.json"))
                .unwrap();
        let mut graph = WalkGraph::default();
        let _batch = graph
            .add_batch(
                serde_json::from_value(fixture["cases"][0]["definition"]["edges"].clone()).unwrap(),
            )
            .unwrap();
        let mut cold = Crowd::new(&graph, Limits::default()).unwrap();
        let mut plain = Crowd::new(&graph, Limits::default()).unwrap();
        let regions = [[[1., -1.], [3., 1.]]];
        cold.budget = 3;
        let before = graph.budget().usage();
        let receipt = cold
            .prepare_spawn_regions(&graph, &Clear, &regions, &mut |_| true)
            .unwrap();
        assert_eq!(cold.budget, 3);
        assert!(receipt.edges > 0 && receipt.work > 0 && receipt.cache_bytes > 0);
        assert!(graph.budget().usage().bytes > before.bytes);
        assert!(cold.pending().is_none());
        let mut draws = [0; 2];
        for (c, n) in [(&mut cold, 0), (&mut plain, 1)] {
            c.prepare_spawn_at(
                &graph,
                &Clear,
                [2., 0.],
                None,
                Wardrobe::default(),
                &mut || {
                    draws[n] += 1;
                    0.4
                },
            )
            .unwrap();
        }
        assert_eq!(draws[0], draws[1]);
        let (a, b) = (cold.pending().unwrap(), plain.pending().unwrap());
        assert!(Arc::ptr_eq(&a.edge, &b.edge));
        assert_eq!(
            (a.station, a.x, a.y, a.heading, a.appearance, a.animation.t),
            (b.station, b.x, b.y, b.heading, b.appearance, b.animation.t)
        );
        let mut missing = Crowd::new(&graph, Limits::default()).unwrap();
        missing.budget = -2;
        assert!(
            missing
                .prepare_spawn_regions(&graph, &Clear, &regions, &mut |_| false)
                .is_err()
        );
        assert_eq!(missing.budget, -2);
        assert!(missing.sides.is_empty() && missing.pending().is_none() && missing.fault.is_none());
        let mut bounded = Crowd::new(
            &graph,
            Limits {
                work: 1,
                ..Default::default()
            },
        )
        .unwrap();
        bounded.budget = 5;
        assert!(
            bounded
                .prepare_spawn_regions(&graph, &Clear, &regions, &mut |_| true)
                .is_err()
        );
        assert_eq!(bounded.budget, 5);
        assert_eq!(bounded.last_work(), 1);
    }
}
