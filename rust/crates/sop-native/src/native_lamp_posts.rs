//! Complete local Source lamp post ownership, independent of birth rendering.
use crate::native_lamp_post_source::{Lamp, Origin};
use anyhow::{Context as _, Result, ensure};
use arrayvec::ArrayVec;
use sop_world::{
    streaming::{Cache, TemporaryCpu},
    tile_job::PreparedTile,
};
use std::{mem::size_of, sync::Arc};
const CAP: usize = 32;
const _: () = assert!(CAP == crate::native_physics::lamp_posts::CAPACITY);
#[derive(Default)]
pub struct State {
    epoch: u64,
    kept: Vec<Arc<Lamp>>,
    spare: Vec<Arc<Lamp>>,
    credit: Option<TemporaryCpu>,
    preparation_cpu: Option<usize>,
    pub error: Option<String>,
    transactions: u64,
    whole_cpu_bytes:usize,
    source_wait: bool,
    source_revision: Option<[u64; 2]>,
}
impl State {
    fn metadata_bytes() -> usize {
        size_of::<Self>()
            + CAP
                * (4 * size_of::<Arc<Lamp>>()
                    + 4 * size_of::<Arc<Lamp>>()
                    + 4 * size_of::<sop_render::street_lamps::Post>()
                    // Full wanted-source witness (not merely new offers),
                    // plus the existing per-slot construction allowance.
                    + 512)
    }
    // The full transaction has a fixed upper bound. Pay it once with
    // the scene, including retained + replacement descriptors and physics
    // scratch. A tile worker must never consume the last 194 KiB between
    // two identical post checks and stall the next Rapier step.
    fn transaction_bytes(construction: usize) -> usize {
        Self::metadata_bytes()
            + 2 * CAP * (Lamp::reservation_bytes() + size_of::<Arc<Lamp>>())
            + CAP * (Lamp::reservation_bytes() + 256 + size_of::<Arc<Lamp>>())
            + construction
    }
    fn whole_family_bytes(runtime: usize, construction: usize) -> usize {
        runtime + sop_render::street_lamps::POST_CPU_BYTES + sop_render::street_lamps::BANNER_CPU_BYTES
            + Self::transaction_bytes(construction)
    }
    pub fn waiting_source(&self) -> bool {
        self.source_wait
    }
    pub fn preparation_cpu_bytes(&self) -> Option<usize> {
        self.preparation_cpu
    }
    fn reserve(&mut self, cache: &Cache<PreparedTile>, bytes: usize) -> Result<TemporaryCpu> {
        match cache.reserve_temporary_cpu(bytes) {
            Some(p) => Ok(p),
            None => {
                self.preparation_cpu = Some(bytes);
                anyhow::bail!("lamp post actual shared CPU credit preparing");
            }
        }
    }
    pub fn down(
        &self,
        epoch: u64,
        physics: &crate::native_physics_main::State,
    ) -> Result<[Option<Origin>; CAP]> {
        let mut out = [None; CAP];
        if self.epoch != epoch {
            return Ok(out);
        }
        let mut n = 0;
        for kept in &self.kept {
            if physics
                .lamp_post_state(epoch, kept)?
                .is_some_and(|s| s.0)
            {
                out[n] = Some(kept.key().origin);
                n += 1;
            }
        }
        out[..n].sort();
        Ok(out)
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"error":self.error,"whole_cpu_bytes":self.whole_cpu_bytes,"whole_cpu_limit":8*1024*1024,"transactions":self.transactions,"same_prop_pool":CAP,"metadata_bytes":self.credit.as_ref().map_or(0,|_|Self::metadata_bytes()),"transaction_credit_bytes":self.credit.as_ref().map_or(0,TemporaryCpu::bytes),"actor_bytes":self.kept.iter().map(|k|k.retained_bytes()+size_of::<Arc<Lamp>>()).sum::<usize>(),"preparation_cpu_bytes":self.preparation_cpu,"source_wait":self.source_wait,"actors":self.kept.iter().map(|k|k.key()).collect::<Vec<_>>()})
    }
    pub fn refresh(
        &self,
        epoch: u64,
        source: &crate::native_street_lamps::Loaded,
        physics: &crate::native_physics_main::State,
        renderer: &mut sop_render::Renderer,
    ) -> Result<()> {
        let mut draws = ArrayVec::<_, CAP>::new();
        if self.epoch == epoch {
            ensure!(self.kept.len() <= CAP, "retained lamp post capacity");
            for kept in &self.kept {
                let (detached, matrix, _) = physics
                    .lamp_post_state(epoch, kept)?
                    .context("retained actual lamp body")?;
                if detached {
                    draws.push(sop_render::street_lamps::Post {
                        key: kept.key().recipe,
                        model: kept.model(),
                        matrix,
                    });
                }
            }
        }
        renderer
            .prepare_street_lamp_posts(&source.models, &draws)?
            .publish();
        Ok(())
    }
    #[allow(
        clippy::too_many_arguments,
        reason = "One Source/Scene/draw atomic admission"
    )]
    pub fn update(
        &mut self,
        epoch: u64,
        cache: &Cache<PreparedTile>,
        lamps: &crate::native_street_lamps::State,
        source: &crate::native_street_lamps::Loaded,
        env: &impl crate::native_street_lamps::Environment,
        physics: &mut crate::native_physics_main::State,
        renderer: &mut sop_render::Renderer,
        walker: Option<[f64; 2]>,
    ) -> Result<()> {
        self.preparation_cpu = None;
        self.source_wait = false;
        if !physics.lamp_posts_requested() {
            return Ok(());
        }
        if !physics.post_sources_initialized(epoch)? { return Ok(()); }
        if self.epoch != epoch {
            self.kept.clear();
            self.spare.clear();
            self.credit = None;
            self.epoch = epoch;
            self.source_revision = None;
        }
        // Includes current+candidate descriptors and the whole charged cold
        // phase; existing fixed8MiB family ceiling is unchanged.
        let whole = Self::whole_family_bytes(lamps.status.cpu_bytes,physics.lamp_post_construction_bytes());
        self.whole_cpu_bytes=whole;
        ensure!(
            whole <= 8 * 1024 * 1024,
            "complete lamp runtime/current/candidate/cold family limit"
        );
        if self.credit.is_none() {
            let bytes = Self::transaction_bytes(physics.lamp_post_construction_bytes());
            self.credit = Some(self.reserve(cache, bytes)?);
            self.kept.try_reserve_exact(CAP)?;
            self.spare.try_reserve_exact(CAP)?;
        }
        let credit = self.credit.as_ref().context("paid lamp post transaction")?;
        ensure!(cache.owns_temporary_cpu(credit), "foreign lamp post credit");
        physics.plan_lamp_post_sources(epoch)?;
        // Build separately. Even an aborted attempt cannot change the prior cohort.
        self.spare.clear();
        let wanted = &mut self.spare;
        let mut refresh = [None; CAP];
        for kept in &self.kept {
            let state = physics
                .lamp_post_state(epoch, kept)?
                .context("retained lamp actual authority absent")?;
            if state.0
                || physics.lamp_post_interested(kept.root())
                || !physics.can_retire_lamp_post(epoch, kept, walker)?
            {
                let ticket = kept.key().ticket;
                if !state.0 && !cache.resident(ticket.tile).is_some_and(|r| r.ticket == ticket) {
                    refresh[wanted.len()] = Some(kept.root());
                }
                wanted.push(kept.clone());
            }
        }
        let offers = match lamps.post_offers(
            source,
            env,
            physics.lamp_post_capacity(),
            |visit| {
                physics.visit_lamp_post_bounds(visit);
                // A contact can pin a standing post beyond the current sweeps.
                // Rebuild its witness through the same survey, deck and model
                // checks when the tile generation changes. The transaction
                // still requires identical physical geometry for a live body.
                for &[x, ground, z] in refresh.iter().flatten() {
                    visit([x, -z, x, -z], ground, &|_| true);
                }
            },
            if self.source_revision == Some(lamps.post_revision()) {
                &self.kept
            } else {
                &[]
            },
        ) {
            Ok(offers) => offers,
            Err(error) => {
                self.source_wait = true;
                return Err(error);
            }
        };
        for offer in &offers {
            if let Some(i) = wanted.iter().position(|p| p.same_actor(offer)) {
                ensure!(
                    wanted[i].same_body(offer),
                    "actual lamp physical recipe changed while retained"
                );
                wanted[i] = offer.clone();
            } else {
                ensure!(
                    wanted.len() < physics.lamp_post_capacity(),
                    "complete lamp contact interest exceeds SAME32 props"
                );
                wanted.push(offer.clone());
            }
        }
        ensure!(wanted.len() <= CAP, "lamp post roster capacity");
        let mut current = ArrayVec::<_, CAP>::new();
        // A standing post outside today's offer bounds can still be required
        // by a real resting/contact body. It is in `wanted` until that SAME
        // body can retire, so its current Source witness must be in the atomic
        // transaction too. The offer scan alone is not the ownership cohort.
        for lamp in wanted.iter() {
            let unchanged_detached = self.kept.iter().any(|k| Arc::ptr_eq(k, lamp))
                && physics.lamp_post_state(epoch, lamp)?.is_some_and(|s| s.0);
            if unchanged_detached {
                // Scene authenticates this exact retained descriptor/body; a
                // detached prop may legitimately outlive its birth World.
                continue;
            }
            let resident = cache
                .resident(lamp.key().ticket.tile)
                .filter(|r| r.ticket == lamp.key().ticket)
                .and_then(|r| r.payload.as_ref())
                .context("lamp actual current source owner preparing")?;
            ensure!(
                lamp.owns_world(&resident.world) && lamp.owns_models(&source.models),
                "lamp current full recipe/model owner"
            );
            current.push(crate::native_physics::lamp_posts::LiveSource {
                ticket: lamp.key().ticket,
                world: &resident.world,
                descriptor: lamp,
            });
        }
        let mut draws = ArrayVec::<_, CAP>::new();
        for lamp in wanted.iter() {
            if let Some((true, matrix, _)) = physics.lamp_post_state(epoch, lamp)? {
                draws.push(sop_render::street_lamps::Post {
                    key: lamp.key().recipe,
                    model: lamp.model(),
                    matrix,
                });
            }
        }
        let changed = physics.lamp_post_transaction_needed(wanted);
        let frame = renderer.prepare_street_lamp_posts(&source.models, &draws)?;
        ensure!(
            physics.publish_lamp_posts(
                epoch,
                &current,
                wanted,
                walker,
                cache,
                Some(credit),
                || frame.publish()
            )?,
            "lamp actual Scene/source support preparing"
        );
        drop(current); // Release the borrowed descriptor views before ownership moves.
        std::mem::swap(&mut self.kept, wanted);
        wanted.clear();
        if changed {
            self.transactions = self
                .transactions
                .checked_add(1)
                .context("lamp transaction counter")?;
        }
        self.source_revision = Some(lamps.post_revision());
        self.error = None;
        Ok(())
    }
}

#[cfg(test)]
mod family_budget_tests{
    #[test]
    fn complete_source_lamp_runtime_current_candidate_and_cold_stay_in_eight_mib(){
        let runtime=crate::native_street_lamps::State::new().unwrap();
        let construction=crate::native_physics::Scene::lamp_post_construction_bytes();
        let whole=super::State::whole_family_bytes(runtime.status.cpu_bytes,construction);
        assert!(whole<=8*1024*1024,"complete Source lamp family {whole}");
        // Same28080 offers/matrices, with one final64B GPU-layout bank. This
        // is the only removed duplicate; all weak-owner/cold terms stay billed.
        let saved=28080*(64-16);
        assert!(whole+saved>8*1024*1024,"regression no longer exercises the captured over-limit old representation");
        eprintln!("complete lamp family runtime={} cold-construction={} whole={} saved={} limit={}",runtime.status.cpu_bytes,construction,whole,saved,8*1024*1024);
    }
}
