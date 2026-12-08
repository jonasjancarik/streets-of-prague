//! Pipeline-only specialization of the complete installed Native colour cohort.
//! Same modules, layouts, targets, samples and accepted pictures; no image copy.
use crate::{Renderer, antialiasing::visit::Visit};
use anyhow::{Context, Result, ensure};
use std::{mem::size_of, sync::Arc};
struct Row {
    old: wgpu::RenderPipeline,
    new: wgpu::RenderPipeline,
}
pub(super) struct Candidate {
    owner: Arc<()>,
    scene: Arc<()>,
    generation: u64,
    from: bool,
    to: bool,
    slots: usize,
    rows: Vec<Row>,
    #[cfg(not(target_arch="wasm32"))]
    probe: Option<crate::car_probe::FilterPipelines>,
}
/// Publication readiness is deliberately stronger than an intent invoice.
/// A paid manual request can hold the accepted canvas while this fence drains.
pub(super) fn quote(r: &Renderer, soft: bool) -> Result<usize> {
    let bytes=resource_quote(r,soft)?;
    #[cfg(not(target_arch="wasm32"))]
    if soft!=r.shadow_quality.soft && let Some(probe)=&r.car_probe {
        ensure!(probe.queue_ready(r)?,"pending Source probe capture; current filter kept");
    }
    Ok(bytes)
}
/// Exact installed-family/capability/CPU invoice, including actual probe owner.
/// This does not claim that a previous capture has finished or permit a swap.
pub(super) fn resource_quote(r: &Renderer, soft: bool) -> Result<usize> {
    if soft == r.shadow_quality.soft {
        return Ok(0);
    }
    super::validate_filter_backend(r.device.adapter_info().backend, soft)?;
    if super::portable::needed(&r.device){super::portable::limits(&r.device.limits())?;}
    r.check_source_owner(
        r.source_scene()
            .context("filter requires actual Source scene")?,
    )?;
    ensure!(
        r.heap_slots() <= crate::antialiasing::HEAP_PIPELINE_SLOTS,
        "Source filter recipe bank exceeds funded capacity"
    );
    let (mut slots, mut valid) = (0usize, true);
    r.visit(&mut |p| {
        if p.is_world() {
            slots += 1;
            valid &= p.filter_recorded();
        }
    });
    ensure!(
        slots > 0 && valid,
        "installed Source colour family has no compatible filter recipe; current kept"
    );
    #[cfg(not(target_arch="wasm32"))]
    if let Some(probe) = &r.car_probe {
        probe.check(r)?;
    }
    #[cfg(not(target_arch="wasm32"))]
    let probe_bytes=if r.car_probe.is_some(){size_of::<crate::car_probe::FilterPipelines>()+crate::car_probe::filter_scratch_bytes()}else{0};
    #[cfg(target_arch="wasm32")]
    let probe_bytes=0;
    Ok(size_of::<Candidate>()+slots*size_of::<Row>()+crate::antialiasing::probe_scratch_bytes()+probe_bytes)
}
impl Candidate {
    pub(super) fn prepare(r: &Renderer, soft: bool) -> Result<Option<Self>> {
        if soft == r.shadow_quality.soft {
            return Ok(None);
        }
        quote(r, soft)?;
        let mut slots = 0;
        r.visit(&mut |p| {
            if p.is_world() {
                slots += 1;
            }
        });
        let mut rows: Vec<Row> = Vec::new();
        rows.try_reserve_exact(slots)?;
        ensure!(
            rows.capacity() == slots,
            "Source filter exact candidate row invoice"
        );
        let mut failure = None;
        r.visit(&mut |p| {
            if !p.is_world() || failure.is_some() || rows.iter().any(|row| p.same_raw(&row.old)) {
                return;
            }
            match p.prepare_filter(&r.device, p.samples(), soft) {
                Ok(new) => rows.push(Row {
                    old: p.raw_clone(),
                    new,
                }),
                Err(error) => failure = Some(error),
            }
        });
        if let Some(error) = failure {
            return Err(error);
        }
        #[cfg(not(target_arch="wasm32"))]
        let probe = r
            .car_probe
            .as_ref()
            .map(|_| crate::car_probe::FilterPipelines::prepare_filter(r, Some(soft)))
            .transpose()?;
        Ok(Some(Self {
            owner: r.lighting_owner.clone(),
            scene: r.source_scene().unwrap().city_token().clone(),
            generation: r.source_generation,
            from: r.shadow_quality.soft,
            to: soft,
            slots,
            rows,
            #[cfg(not(target_arch="wasm32"))]
            probe,
        }))
    }
    pub(super) fn check(&self, r: &Renderer) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, &r.lighting_owner)
                && r.source_scene()
                    .is_some_and(|s| Arc::ptr_eq(&self.scene, s.city_token()))
                && self.generation == r.source_generation
                && self.from == r.shadow_quality.soft,
            "Source filter Scene/device retired; current kept"
        );
        let (mut slots, mut valid) = (0usize, true);
        r.visit(&mut |p| {
            if p.is_world() {
                slots += 1;
                valid &= self.rows.iter().any(|row| p.same_raw(&row.old));
            }
        });
        ensure!(
            valid && slots == self.slots,
            "Source filter family changed during preparation; current kept"
        );
        #[cfg(not(target_arch="wasm32"))]
        ensure!(
            self.probe.is_some() == r.car_probe.is_some(),
            "Source probe filter owner changed"
        );
        #[cfg(not(target_arch="wasm32"))]
        if let (Some(probe), Some(current)) = (&self.probe, &r.car_probe) {
            probe.check(r)?;
            current.check(r)?;
            ensure!(
                current.queue_ready(r)?,
                "Source probe capture pending at filter publication"
            );
        }
        Ok(())
    }
    /// Called only after check(), the map transaction's ACK and all host guards.
    pub(super) fn publish(self, r: &mut Renderer) {
        #[cfg(not(target_arch="wasm32"))]
        let mut probe=self.probe;
        #[cfg(not(target_arch="wasm32"))]
        if let Some(probe) = &mut probe {
            probe.visit_keys_mut(&mut |key| {
                *key = self
                    .rows
                    .iter()
                    .find(|row| row.old == *key)
                    .expect("checked complete probe colour recipe")
                    .new
                    .clone();
            });
        }
        r.visit_mut(&mut |p| {
            if p.is_world() {
                let row = self
                    .rows
                    .iter()
                    .find(|row| p.same_raw(&row.old))
                    .expect("checked complete filter rows");
                p.publish_filter(row.new.clone(), self.to);
            }
        });
        #[cfg(not(target_arch="wasm32"))]
        if let Some(probe) = probe {
            r.car_probe
                .as_mut()
                .expect("checked Source probe owner")
                .pipelines = probe;
        }
        // Retired raw pipeline handles drop while the caller still owns its
        // exact candidate CPU loan. Installed recipes/targets are reused.
    }
}
