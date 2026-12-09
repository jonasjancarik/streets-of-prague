//! One-hop immutable render-floor dependencies. Receiver-only pages retain
//! complete real World/chunk/proof data, never a new GPU or recursive halo.
use crate::native_static_tram_jobs;
use anyhow::{Result, ensure};
use sop_world::{
    streaming::{Cache, Demand, Ticket, TileId},
    tile_job::PreparedTile,
};

#[derive(Clone, Copy)]
pub(crate) struct Tiles {
    rows: [TileId; 49],
    len: usize,
}
impl Default for Tiles {
    fn default() -> Self {
        Self {
            rows: [TileId(0, 0); 49],
            len: 0,
        }
    }
}
impl Tiles {
    pub fn add(&mut self, id: TileId) -> Result<()> {
        if !self.contains(id) {
            ensure!(
                self.len < 49,
                "complete overlay ground dependency union exceeds49 owners"
            );
            self.rows[self.len] = id;
            self.len += 1;
        }
        Ok(())
    }
    pub fn contains(&self, id: TileId) -> bool {
        self.slice().contains(&id)
    }
    pub fn slice(&self) -> &[TileId] {
        &self.rows[..self.len]
    }
}
#[derive(Default, Clone, Copy)]
pub(crate) struct Plan {
    pub sources: Tiles,
    pub cpu: Tiles,
    pub additions: Tiles,
    donor_only: Tiles,
}
impl Plan {
    pub fn prepare(
        cache: &Cache<PreparedTile>,
        rails: &native_static_tram_jobs::State,
        bed: &native_static_tram_jobs::State,
        demand: &[Demand],
        render: &[TileId],
    ) -> Result<Self> {
        let mut out = Self::default();
        // Freeze genuine independent consumers BEFORE adding any receivers.
        // Independent CPU-only requests remain sources; added donors do not.
        // Include retained border images, not merely the immediate required set.
        for r in cache.residents() {
            let Some(p) = r.payload.as_ref() else {
                continue;
            };
            let wanted = demand.iter().any(|d| d.tile == r.ticket.tile)
                || render.contains(&r.ticket.tile)
                || r.gpu_bytes != 0;
            let source = p
                .static_tram
                .as_ref()
                .ok()
                .and_then(|b| b.as_deref())
                .is_some_and(|b| {
                    b.parts.iter().any(|p| {
                        p.level == 0
                            && !p.indices.is_empty()
                            && matches!(
                                p.kind,
                                sop_world::static_tram::Kind::Rail
                                    | sop_world::static_tram::Kind::Trambed
                            )
                    })
                });
            if wanted && source {
                out.sources.add(r.ticket.tile)?;
            }
        }
        out.expand(demand, render, |id, cpu| {
            let ticket = cache.resident(id).expect("frozen current source").ticket;
            for state in [rails, bed] {
                for &receiver in state.receiver_tiles(cache, ticket)?.iter() {
                    cpu.add(receiver)?;
                }
            }
            Ok(())
        })
    }
    fn expand(
        mut self,
        demand: &[Demand],
        render: &[TileId],
        mut receivers: impl FnMut(TileId, &mut Tiles) -> Result<()>,
    ) -> Result<Self> {
        let frozen = self.sources;
        for &id in frozen.slice() {
            self.cpu.add(id)?;
            receivers(id, &mut self.cpu)?;
        }
        // A complete protected union is proved before any caller/cache mutation.
        let mut complete = self.cpu;
        for &id in render {
            complete.add(id)?;
            self.additions.add(id)?;
        }
        for d in demand.iter().filter(|d| d.required || d.cpu_required) {
            complete.add(d.tile)?;
        }
        for &id in self.cpu.slice() {
            self.additions.add(id)?;
            if !frozen.contains(id) && !render.contains(&id) && !demand.iter().any(|d| d.tile == id)
            {
                self.donor_only.add(id)?;
            }
        }
        Ok(self)
    }
    pub fn apply_existing(&self, demand: &mut [Demand]) {
        for d in demand {
            if self.cpu.contains(d.tile) {
                d.cpu_required = true;
            }
        }
    }
}

pub(crate) struct State {
    tickets: [Ticket; 49],
    len: usize,
}
impl Default for State {
    fn default() -> Self {
        Self {
            tickets: [Ticket {
                tile: TileId(0, 0),
                generation: 0,
            }; 49],
            len: 0,
        }
    }
}
impl State {
    pub fn accept<T>(&mut self, cache: &Cache<T>, plan: &Plan) -> bool {
        let old_len = self.len;
        self.len = 0;
        let mut changed = false;
        for &id in plan.donor_only.slice() {
            if let Some(r) = cache
                .resident(id)
                .filter(|r| r.cpu_required() && !r.gpu_requested() && r.gpu_bytes == 0)
            {
                changed |= self.tickets[self.len] != r.ticket;
                self.tickets[self.len] = r.ticket;
                self.len += 1;
            }
        }
        changed || old_len != self.len
    }
    pub fn tickets(&self) -> &[Ticket] {
        &self.tickets[..self.len]
    }
    /// A replacement/refused replan cannot temporarily turn an old donor into
    /// a source. No TileId-only role transfers across retired generations.
    pub fn current<T>(&self, cache: &Cache<T>) -> bool {
        self.tickets().iter().all(|&ticket| {
            cache.resident(ticket.tile).is_some_and(|r| {
                r.ticket == ticket && r.cpu_required() && !r.gpu_requested() && r.gpu_bytes == 0
            })
        })
    }
    pub fn status<T>(&self, cache: &Cache<T>) -> Vec<serde_json::Value> {
        self.tickets().iter().filter_map(|&ticket|cache.resident(ticket.tile).filter(|r|r.ticket==ticket&&r.cpu_required()&&!r.gpu_requested()&&r.gpu_bytes==0).map(|r|serde_json::json!({"ticket":r.ticket,"cpu_required":true,"gpu_requested":false,"gpu_reserved_bytes":0}))).collect()
    }
}
pub(crate) const CPU_BYTES: usize = std::mem::size_of::<State>() + 2 * std::mem::size_of::<Plan>();

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::Budget;
    fn demand(tile: TileId) -> Demand {
        Demand {
            tile,
            priority: 0,
            required: false,
            cpu_required: true,
            gpu_requested: false,
        }
    }
    fn plan(home: TileId, receiver: TileId, demand: &[Demand]) -> Result<Plan> {
        let mut p = Plan::default();
        p.sources.add(home)?;
        p.expand(demand, &[], |_, cpu| cpu.add(receiver))
    }
    fn apply(p: &Plan, base: &[Demand]) -> Vec<Demand> {
        let mut ds = base.to_vec();
        p.apply_existing(&mut ds);
        for &id in p.additions.slice() {
            if !ds.iter().any(|d| d.tile == id) {
                ds.push(demand(id));
            }
        }
        ds
    }
    #[test]
    fn frozen_one_hop_promotion_shrink_and_complete_refusal() -> Result<()> {
        let (a, b, c) = (TileId(1, 1), TileId(2, 1), TileId(3, 1));
        let base = [demand(a)];
        let p = plan(a, b, &base)?;
        assert_eq!(p.cpu.slice(), [a, b]);
        assert_eq!(p.donor_only.slice(), [b]);
        // A donor can contain tracks needing c; it is never visited here.
        let mut calls = Vec::new();
        let mut frozen = Plan::default();
        frozen.sources.add(a)?;
        let p2 = frozen.expand(&base, &[], |home, cpu| {
            calls.push(home);
            cpu.add(if home == a { b } else { c })
        })?;
        assert_eq!(calls, [a]);
        assert!(!p2.cpu.contains(c));
        // Independent CPU-only promotion is a genuine source, on the same IDs.
        let promoted = [demand(a), demand(b)];
        let mut both = Plan::default();
        both.sources.add(a)?;
        both.sources.add(b)?;
        let both = both.expand(&promoted, &[], |home, cpu| {
            cpu.add(if home == a { b } else { c })
        })?;
        assert!(both.cpu.contains(c));
        assert!(!both.donor_only.contains(b));
        let shrunk = Plan::default().expand(&[], &[], |_, _| panic!("no removed source work"))?;
        assert!(shrunk.cpu.slice().is_empty() && shrunk.donor_only.slice().is_empty());
        let mandatory: Vec<_> = (0..49).map(|x| demand(TileId(x, 0))).collect();
        let mut full = Plan::default();
        full.sources.add(TileId(0, 0))?;
        assert!(
            full.expand(&mandatory, &[], |_, cpu| cpu.add(TileId(50, 0)))
                .is_err()
        );
        assert!(mandatory.iter().all(|d| d.cpu_required && !d.gpu_requested));
        Ok(())
    }
    #[test]
    fn durable_ticket_role_requires_retired_gpu_and_does_not_alias_replacement() -> Result<()> {
        let (a, b) = (TileId(1, 1), TileId(2, 1));
        let base = [demand(a)];
        let p = plan(a, b, &base)?;
        let mut cache = Cache::<()>::new(Budget {
            tiles: 49,
            jobs: 2,
            cpu_bytes: 2048,
            gpu_bytes: 1280,
        })?;
        let mut ds = apply(&p, &base);
        ds.iter_mut().find(|d| d.tile == b).unwrap().gpu_requested = true;
        cache.reconcile(ds)?;
        for t in cache.requests() {
            assert!(cache.finish(t, Ok(((), 1))));
        }
        let old = cache.resident(b).unwrap().ticket;
        assert!(cache.coarse_ready(old, 10));
        cache.reconcile(apply(&p, &base))?;
        let mut roles = State::default();
        assert!(!roles.accept(&cache, &p));
        assert!(
            roles.tickets().is_empty(),
            "actual GPU retirement precedes donor role"
        );
        let retired = cache.retire_render(old)?;
        assert_eq!(cache.counts().external_gpu_bytes, 10);
        assert!(roles.accept(&cache, &p));
        assert_eq!(roles.tickets(), [old]);
        assert!(roles.current(&cache));
        assert_eq!(
            roles.status(&cache)[0]["ticket"]["generation"],
            old.generation
        );
        // Repeated settled admission does not depend on Collision/coarse_pending.
        assert!(!roles.accept(&cache, &p),"settled plans do not rescan coordinators");
        assert_eq!(roles.tickets(), [old]);
        drop(retired);
        assert_eq!(
            cache.counts().gpu_bytes + cache.counts().external_gpu_bytes,
            0
        );
        // Same-ticket CPU-only promotion removes only the explicit donor reason.
        let promoted = [demand(a), demand(b)];
        let promoted_plan = plan(a, b, &promoted)?;
        cache.reconcile(apply(&promoted_plan, &promoted))?;
        assert!(roles.accept(&cache, &promoted_plan));
        assert_eq!(cache.resident(b).unwrap().ticket, old);
        assert!(roles.tickets().is_empty());
        cache.reconcile(apply(&p, &base))?;
        assert!(roles.accept(&cache, &p));
        assert_eq!(roles.tickets(), [old]);
        cache.reconcile([])?;
        assert!(roles.status(&cache).is_empty());
        cache.reconcile(apply(&p, &base))?;
        let new = cache.resident(b).unwrap().ticket;
        assert_ne!(old, new);
        assert!(
            roles.status(&cache).is_empty(),
            "old TileId role cannot alias new generation"
        );
        assert!(
            !roles.current(&cache),
            "replacement before accepted replan holds reconciliation/start, including refusal"
        );
        roles.accept(&cache, &p);
        assert_eq!(roles.tickets(), [new]);
        assert!(roles.current(&cache));
        let empty = Plan::default();
        cache.reconcile([])?;
        roles.accept(&cache, &empty);
        assert!(roles.tickets().is_empty());
        assert_eq!(cache.counts().cpu_bytes, 0);
        Ok(())
    }
    #[test]
    #[ignore = "replays the existing R237 cold-failure status via SOP_TRAM_COLD_SNAPSHOT"]
    fn actual_r237_six_receiver_closure_is_bounded_and_nonrecursive() -> Result<()> {
        let path = std::env::var_os("SOP_TRAM_COLD_SNAPSHOT").expect("existing actual receipt");
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;
        fn id(v: &serde_json::Value) -> TileId {
            TileId(v[0].as_i64().unwrap() as i32, v[1].as_i64().unwrap() as i32)
        }
        let ds: Vec<_> = v["static_tram"]["layers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                let mut d = demand(id(&r["ticket"]["tile"]));
                d.gpu_requested = true;
                d
            })
            .collect();
        assert_eq!(ds.len(), 25);
        assert_eq!(v["streaming"]["wanted"], 25);
        let rows = v["static_tram"]["projection"]["rails"]["tiles"]
            .as_array()
            .unwrap();
        assert_eq!(rows.len(), 12);
        let mut p = Plan::default();
        for row in rows {
            p.sources.add(id(&row["ticket"]["tile"]))?;
        }
        let mut calls = 0;
        let p = p.expand(&ds, &[], |home, cpu| {
            calls += 1;
            let row = rows
                .iter()
                .find(|r| id(&r["ticket"]["tile"]) == home)
                .unwrap();
            for needed in row["needed"].as_array().unwrap() {
                cpu.add(id(needed))?;
            }
            Ok(())
        })?;
        assert_eq!(calls, 12);
        assert_eq!(p.donor_only.slice().len(), 6);
        for needed in [
            TileId(51, 58),
            TileId(55, 62),
            TileId(51, 64),
            TileId(54, 64),
            TileId(55, 60),
            TileId(54, 58),
        ] {
            assert!(p.donor_only.contains(needed));
        }
        let merged = apply(&p, &ds);
        assert_eq!(merged.len(), 31);
        assert_eq!(merged.iter().filter(|d| d.gpu_requested).count(), 25);
        assert!(
            p.cpu
                .slice()
                .iter()
                .all(|id| merged.iter().any(|d| d.tile == *id && d.cpu_required))
        );
        eprintln!(
            "R237_CLOSURE sources={} baseline=25 receivers=6 wanted=31 GPU=25 visits={calls}",
            p.sources.slice().len()
        );
        Ok(())
    }
}
