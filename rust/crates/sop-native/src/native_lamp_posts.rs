//! Complete local Source lamp post ownership, independent of birth rendering.
use crate::native_lamp_post_source::{Lamp, Origin};
use anyhow::{Context as _, Result, ensure};
use sop_world::{
    streaming::{Cache, TemporaryCpu},
    tile_job::PreparedTile,
};
use std::{mem::size_of, sync::Arc};
const CAP: usize = 32;
struct Kept {
    source: Arc<Lamp>,
    charge: TemporaryCpu,
}
#[derive(Default)]
pub struct State {
    epoch: u64,
    kept: Vec<Kept>,
    metadata: Option<TemporaryCpu>,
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
                * (4 * size_of::<Kept>()
                    + 4 * size_of::<Arc<Lamp>>()
                    + 4 * size_of::<sop_render::street_lamps::Post>()
                    // Full wanted-source witness (not merely new offers),
                    // plus the existing per-slot construction allowance.
                    + 512)
    }
    fn cold_bytes(physics: &crate::native_physics_main::State) -> usize {
        CAP * (Lamp::reservation_bytes() + 256 + size_of::<Arc<Lamp>>())
            + physics.lamp_post_construction_bytes()
    }
    fn whole_family_bytes(runtime:usize,construction:usize)->usize{
        runtime+sop_render::street_lamps::POST_CPU_BYTES+sop_render::street_lamps::BANNER_CPU_BYTES
            +Self::metadata_bytes()+2*CAP*(Lamp::reservation_bytes()+size_of::<Kept>())
            +CAP*(Lamp::reservation_bytes()+256+size_of::<Arc<Lamp>>())+construction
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
                .lamp_post_state(epoch, &kept.source)?
                .is_some_and(|s| s.0)
            {
                out[n] = Some(kept.source.key().origin);
                n += 1;
            }
        }
        out[..n].sort();
        Ok(out)
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"error":self.error,"whole_cpu_bytes":self.whole_cpu_bytes,"whole_cpu_limit":8*1024*1024,"transactions":self.transactions,"same_prop_pool":CAP,"metadata_bytes":self.metadata.as_ref().map_or(0,TemporaryCpu::bytes),"actor_bytes":self.kept.iter().map(|k|k.charge.bytes()).sum::<usize>(),"preparation_cpu_bytes":self.preparation_cpu,"source_wait":self.source_wait,"actors":self.kept.iter().map(|k|k.source.key()).collect::<Vec<_>>()})
    }
    pub fn refresh(
        &self,
        epoch: u64,
        source: &crate::native_street_lamps::Loaded,
        physics: &crate::native_physics_main::State,
        renderer: &mut sop_render::Renderer,
    ) -> Result<()> {
        let mut draws = Vec::with_capacity(CAP);
        if self.epoch == epoch {
            for kept in &self.kept {
                let (detached, matrix, _) = physics
                    .lamp_post_state(epoch, &kept.source)?
                    .context("retained actual lamp body")?;
                if detached {
                    draws.push(sop_render::street_lamps::Post {
                        key: kept.source.key().recipe,
                        model: kept.source.model(),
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
            self.metadata = None;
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
        if self.metadata.is_none() {
            self.metadata = Some(self.reserve(cache, Self::metadata_bytes())?);
            self.kept.try_reserve_exact(CAP)?;
        }
        let retained: Vec<_> = self.kept.iter().map(|k| k.source.clone()).collect();
        let cold = self.reserve(cache, Self::cold_bytes(physics))?;
        physics.plan_lamp_post_sources(epoch)?;
        let mut wanted = Vec::<Arc<Lamp>>::with_capacity(CAP);
        let mut refresh = [None; CAP];
        for kept in &self.kept {
            let state = physics
                .lamp_post_state(epoch, &kept.source)?
                .context("retained lamp actual authority absent")?;
            if state.0
                || physics.lamp_post_interested(kept.source.root())
                || !physics.can_retire_lamp_post(epoch, &kept.source, walker)?
            {
                let ticket = kept.source.key().ticket;
                if !state.0 && !cache.resident(ticket.tile).is_some_and(|r| r.ticket == ticket) {
                    refresh[wanted.len()] = Some(kept.source.root());
                }
                wanted.push(kept.source.clone());
            }
        }
        let offers = match lamps.post_offers(
            source,
            env,
            physics.lamp_post_capacity(),
            |visit| {
                physics.visit_post_bounds(visit);
                // A contact can pin a standing post beyond the current sweeps.
                // Rebuild its witness through the same survey, deck and model
                // checks when the tile generation changes. The transaction
                // still requires identical physical geometry for a live body.
                for &[x, ground, z] in refresh.iter().flatten() {
                    visit([x, -z, x, -z], ground);
                }
            },
            if self.source_revision == Some(lamps.post_revision()) {
                &retained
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
        let mut additions = Vec::with_capacity(CAP);
        for lamp in &wanted {
            if self.kept.iter().any(|k| Arc::ptr_eq(&k.source, lamp)) {
                continue;
            }
            additions.push(Kept {
                source: lamp.clone(),
                charge: self.reserve(cache, lamp.retained_bytes() + size_of::<Kept>())?,
            });
        }
        let mut current = Vec::with_capacity(CAP);
        // A standing post outside today's offer bounds can still be required
        // by a real resting/contact body. It is in `wanted` until that SAME
        // body can retire, so its current Source witness must be in the atomic
        // transaction too. The offer scan alone is not the ownership cohort.
        for lamp in &wanted {
            let unchanged_detached = self.kept.iter().any(|k| Arc::ptr_eq(&k.source, lamp))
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
        let mut draws = Vec::with_capacity(CAP);
        for lamp in &wanted {
            if let Some((true, matrix, _)) = physics.lamp_post_state(epoch, lamp)? {
                draws.push(sop_render::street_lamps::Post {
                    key: lamp.key().recipe,
                    model: lamp.model(),
                    matrix,
                });
            }
        }
        let changed = physics.lamp_post_transaction_needed(&wanted);
        let frame = renderer.prepare_street_lamp_posts(&source.models, &draws)?;
        ensure!(
            physics.publish_lamp_posts(
                epoch,
                &current,
                &wanted,
                walker,
                cache,
                Some(&cold),
                || frame.publish()
            )?,
            "lamp actual Scene/source support preparing"
        );
        self.kept
            .retain(|k| wanted.iter().any(|p| Arc::ptr_eq(&k.source, p)));
        self.kept.extend(additions);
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
