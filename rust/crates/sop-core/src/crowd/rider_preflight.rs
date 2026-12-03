//! Bounded support proof of the SAME Source nearest/place branches, never an actor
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
    /// Candidate traversal/filtering and lazy classification are unchanged.
    /// Missing support or a bounded-work/allocation refusal holds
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
        let result = self.prepare_spawn_regions_inner(graph, &q, regions, ready);
        // Cold preparation cannot steal or manufacture Source lazy-work credit,
        // including missing-support/work/error exits after some valid measurements.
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
        &self,
        graph: &WalkGraph,
        q: &Queries<'_>,
        regions: &[[[f64; 2]; 2]],
        ready: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
    ) -> Result<(usize, usize), Error> {
        // Fixed stack-only references; no speculative actors or identity leases.
        let mut edges: [Option<Arc<WalkEdge>>; 128] = std::array::from_fn(|_| None);
        let mut count = 0;
        let mut cells = 0usize;
        let mut anywhere = false;
        let mut probes: [Option<SpawnProbe>; 128] = std::array::from_fn(|_| None);
        let mut probe_count = 0;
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
                    // Same square order as nearest_inner. Include cold/indoor
                    // candidates until an always-outdoor edge guarantees a
                    // nonempty radius even after earlier real spawnAt calls
                    // have observed indoor classifications in this batch.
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
                                        if !self.probe_spawn_edge(
                                            q,
                                            &s.edge,
                                            ready,
                                            &mut probes,
                                            &mut probe_count,
                                        )? {
                                            found = true;
                                        }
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
                        anywhere = true;
                    }
                }
            }
        }
        // Keep measured tables under their real GraphBudget leases while proving
        // the union, then drop them. Publishing an indoor classification would
        // change Source nearest before spawnAt. No speculative state escapes.
        let mut i = 0;
        let mut all_indexed = false;
        loop {
            if anywhere && !all_indexed {
                // Source's bounded random fallback can pick any loaded edge.
                // Certify those real edges without drawing or replacing RNG.
                for edge in &self.indexed {
                    if !edges[..count]
                        .iter()
                        .flatten()
                        .any(|e| Arc::ptr_eq(e, edge))
                    {
                        if count == edges.len() {
                            return Err(Error::Limit("rider fallback edges"));
                        }
                        edges[count] = Some(edge.clone());
                        count += 1;
                    }
                }
                all_indexed = true;
            }
            if i == count {
                break;
            }
            let edge = edges[i].as_ref().unwrap();
            i += 1;
            if !self.probe_spawn_edge(q, edge, ready, &mut probes, &mut probe_count)? {
                continue;
            }
            // place chooses either endpoint according to the actual station.
            // Check the same ordered adjacency until its first outdoor edge.
            for node in [&edge.raw().u, &edge.raw().v] {
                let mut exit = false;
                for (other, _) in graph.adjacent(node) {
                    if !q.charge() {
                        return Err(Error::Limit("rider fallback work"));
                    }
                    if Arc::ptr_eq(other, edge) {
                        continue;
                    }
                    if !self.probe_spawn_edge(q, other, ready, &mut probes, &mut probe_count)? {
                        exit = true;
                        break;
                    }
                }
                anywhere |= !exit;
            }
        }
        // Source constructor (10 draws), 21 place probes (at most six spot
        // cells plus cell/fence each), and up to both four-try anywhere loops.
        let tail = 10
            + 21 * 8
            + if anywhere {
                8 * (self.indexed.len() + 2)
            } else {
                0
            };
        for _ in 0..tail {
            if !q.charge() {
                return Err(Error::Limit("rider constructor support work"));
            }
        }
        Ok((cells, count))
    }
}

struct SpawnProbe {
    edge: Arc<WalkEdge>,
    indoor: bool,
    measured: Option<Sides>,
}
impl Crowd {
    fn probe_spawn_edge(
        &self,
        q: &Queries<'_>,
        edge: &Arc<WalkEdge>,
        ready: &mut dyn FnMut([[f64; 2]; 2]) -> bool,
        probes: &mut [Option<SpawnProbe>; 128],
        count: &mut usize,
    ) -> Result<bool, Error> {
        if let Some(p) = probes[..*count]
            .iter()
            .flatten()
            .find(|p| Arc::ptr_eq(&p.edge, edge))
        {
            return Ok(p.indoor);
        }
        if *count == probes.len() {
            return Err(Error::Limit("rider fallback side edges"));
        }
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
        let old = self.sides.get(&edge.serial().0);
        let fresh = old.is_some_and(|m| self.clock + 0.05 - m.at < 60.);
        let measured = if fresh {
            None
        } else {
            Some(self.measure_sides(q, edge).ok_or_else(|| {
                q.fault
                    .get()
                    .unwrap_or(Error::Invalid("rider side preparation"))
            })?)
        };
        let measured_bytes = probes[..*count]
            .iter()
            .flatten()
            .filter_map(|p| p.measured.as_ref())
            .chain(measured.as_ref())
            .map(|m| 256 + (m.wall.capacity() + m.kerb.capacity() + m.from.capacity()) * 4)
            .sum::<usize>();
        if self
            .cache_bytes
            .checked_add(measured_bytes)
            .is_none_or(|n| n > self.limits.cache_bytes)
        {
            return Err(Error::Limit("rider fallback side cache"));
        }
        // A table can expire within the held fixed-frame prefix. Certify the
        // union of the still-fresh Source branch and its actual refreshed data.
        let inside = measured.as_ref().is_some_and(|m| m.inside > 0.3)
            || old.is_some_and(|m| self.clock - m.at < 60. && m.inside > 0.3);
        let indoor = edge.path().length() >= 2. && inside;
        probes[*count] = Some(SpawnProbe {
            edge: edge.clone(),
            indoor,
            measured,
        });
        *count += 1;
        Ok(indoor)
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
        assert!(receipt.edges > 0 && receipt.work > 0 && receipt.cache_bytes == 0);
        assert_eq!(graph.budget().usage().bytes, before.bytes);
        assert!(cold.sides.is_empty());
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
    #[test]
    fn indoor_adjacent_and_random_fallback_keep_source_nearest_rng_and_credit() {
        struct Indoor {
            all: bool,
        }
        impl Environment for Indoor {
            fn cell(&self, x: f64, y: f64) -> Result<u8, Error> {
                Ok(if self.all || ((-0.1..=8.1).contains(&x) && y.abs() < 1.) {
                    255
                } else {
                    0
                })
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
        let mut graph = WalkGraph::default();
        let _batch = graph
            .add_batch(
                serde_json::from_value(serde_json::json!([
                    {"id":"a","u":"0","v":"1","pts":[[0,0],[8,0]],"hw":"footway","width":4},
                    {"id":"b","u":"1","v":"2","pts":[[8,0],[18,0]],"hw":"footway","width":4},
                    {"id":"c","u":"0","v":"3","pts":[[0,0],[-10,0]],"hw":"footway","width":4}
                ]))
                .unwrap(),
            )
            .unwrap();
        for all in [false, true] {
            let env = Indoor { all };
            let mut prepared = Crowd::new(&graph, Limits::default()).unwrap();
            let mut plain = Crowd::new(&graph, Limits::default()).unwrap();
            prepared.budget = 3;
            plain.budget = 3;
            let nearest = plain.nearest(&env, 2., 0.).unwrap().unwrap().edge;
            let receipt = prepared
                .prepare_spawn_regions(&graph, &env, &[[[1., -0.5], [3., 0.5]]], &mut |_| true)
                .unwrap();
            assert!(receipt.work < Limits::default().work);
            assert!(prepared.sides.is_empty());
            assert!(Arc::ptr_eq(
                &nearest,
                &prepared.nearest(&env, 2., 0.).unwrap().unwrap().edge
            ));
            let bytes = prepared.cache_bytes;
            prepared
                .prepare_spawn_regions(&graph, &env, &[[[1., -0.5], [3., 0.5]]], &mut |_| true)
                .unwrap();
            assert_eq!(prepared.cache_bytes, bytes);
            let mut draws = [0; 2];
            for (crowd, n) in [(&mut prepared, 0), (&mut plain, 1)] {
                crowd
                    .prepare_spawn_at(
                        &graph,
                        &env,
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
            assert_eq!(prepared.budget, plain.budget);
            let (a, b) = (prepared.pending().unwrap(), plain.pending().unwrap());
            assert!(Arc::ptr_eq(&a.edge, &b.edge));
            assert_eq!(
                (a.station, a.forward, a.x, a.y, a.heading, a.appearance),
                (b.station, b.forward, b.x, b.y, b.heading, b.appearance)
            );
            if !all {
                assert_eq!(a.edge.raw().id, "c");
            }
        }
    }
}
