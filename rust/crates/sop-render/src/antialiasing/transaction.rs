//! Edit-only staging over the SAME installed asset/module/layout owners.
//! Shadow/HUD/output and deliberately single-sampled auxiliary passes retain
//! their contracts. Depth readers get genuine shader/layout specializations.
use super::{Choice, Pipeline, visit::Visit};
use crate::{
    Renderer,
    source_scene::{ReadySourceTarget, SourceExtent, TargetQuote},
};
use anyhow::{Context, Result, ensure};
use std::{mem::size_of, sync::Arc};

struct Row {
    old: wgpu::RenderPipeline,
    new: wgpu::RenderPipeline,
}
pub(crate) struct RetiredAa {_rows:Vec<Row>,_probe:Option<crate::car_probe::FilterPipelines>,_volume:Option<crate::local_mist::AaDepth>,_post:Option<crate::source_post::ReadyPost>,_river:Option<crate::source_river_mirror::ReadyRiver>}
#[derive(Clone,Copy)]
pub(crate) struct Configuration {
    pub choice: Choice,
    pub extent: SourceExtent,
    pub soft: bool,
    pub post: bool,
    pub ambient: bool,
}
pub struct Candidate {
    owner: Arc<()>,
    scene: Arc<()>,
    generation: u64,
    from: u32,
    to: u32,
    from_soft: bool,
    soft: bool,
    probe: Option<crate::car_probe::FilterPipelines>,
    rows: Vec<Row>,
    volume_key: Option<wgpu::RenderPipeline>,
    post_key: Option<Arc<()>>,
    river_key: Option<wgpu::Buffer>,
    mirror_key: Option<Arc<()>>,
    post: Option<crate::source_post::ReadyPost>,
    volume: Option<crate::local_mist::AaDepth>,
    river: Option<crate::source_river_mirror::ReadyRiver>,
    target: ReadySourceTarget,
}
impl Candidate {
    pub fn retained_auxiliary_gpu_bytes(&self)->Result<usize>{
        crate::manual_quality::auxiliary_quote(self.to,self.post.is_some(),self.post.as_ref().is_some_and(|p|p.ambient_ready()),self.river.is_some())
    }
    pub fn target(&self) -> &ReadySourceTarget {
        &self.target
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Invoice {
    pub target: TargetQuote,
    /// Candidate handles, genuine depth-reader preparation and bounded stack
    /// descriptor scratch. Installed recipes are already in the cold invoice.
    pub cpu_bytes: usize,
    /// Additional post uniforms/noise and river attachments, excluding target.
    pub auxiliary_gpu_bytes: usize,
    pub queue_bytes: usize,
    pub pipeline_slots: usize,
}
impl Renderer {
    pub fn antialiasing_samples(&self) -> Option<u32> {
        self.source_scene().map(|s| s.sample_count())
    }
    /// Actual typed reserved vector slots, not the current visible actor count.
    pub fn antialiasing_heap_recipe_slots(&self)->usize{self.heap_slots()}
    pub fn antialiasing_invoice(&self, choice: Choice, extent: SourceExtent) -> Result<Invoice> {
        self.quality_antialiasing_invoice(Configuration{choice,extent,soft:self.shadow_quality().soft,post:self.source_post_ready(),ambient:self.source_post_ambient_ready()})
    }
    pub(crate) fn quality_antialiasing_invoice(&self, configuration:Configuration) -> Result<Invoice> {
        let Configuration{choice,extent,soft,post,ambient}=configuration;
        let current = self
            .source_scene()
            .context("antialiasing needs installed Source scene")?;
        self.check_source_owner(current)?;
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        crate::shadow_quality::validate_filter_backend(self.device.adapter_info().backend, soft)?;
        let samples = choice.physical_samples();
        crate::source_scene::validate_multisample_formats(
            self.adapter
                .get_texture_format_features(crate::source_scene::SCENE_FORMAT),
            self.adapter
                .get_texture_format_features(wgpu::TextureFormat::Depth32Float),
            samples,
        )?;
        ensure!(
            matches!(current.sample_count(), 1 | 4),
            "unsupported current Source samples"
        );
        ensure!(
            self.heap_slots() <= super::HEAP_PIPELINE_SLOTS,
            "installed AA recipe capacity {} exceeds cold funding {} ({}B)",self.heap_slots(),super::HEAP_PIPELINE_SLOTS,super::COLD_RECIPE_CPU_BYTES
        );
        let mut slots = 0usize;
        let mut valid = true;
        self.visit(&mut |p| {
            if p.is_world() {
                slots += 1;
                valid &= p.compatible_samples(current.sample_count());
            }
        });
        ensure!(
            valid,
            "installed Source family sample mismatch; previous kept"
        );
        let post = self.source_post.is_some() || post || ambient;
        if post || self.local_mist_ready() {
            ensure!(
                self.adapter
                    .get_texture_format_features(wgpu::TextureFormat::Depth32Float)
                    .allowed_usages
                    .contains(wgpu::TextureUsages::TEXTURE_BINDING),
                "Source AA depth readers require genuine sampled depth"
            );
        }
        let ambient = ambient || self.source_post_ambient_ready();
        let mut cpu =
            size_of::<Candidate>() + size_of::<RetiredAa>() + slots * size_of::<Row>() + super::pipeline::SCRATCH_BYTES;
        if post {
            cpu += if ambient {
                crate::source_post::AMBIENT_CPU_COLD_BYTES
            } else {
                crate::source_post::GLOW_CPU_COLD_BYTES
            };
        }
        if self.local_mist_ready() {
            cpu += crate::local_mist::AA_CPU_BYTES;
            if soft {
                cpu += crate::shadow_quality::SHADER_CPU_BYTES;
            }
        }
        if self.source_river.is_some() {
            cpu += 2 * size_of::<wgpu::Texture>();
        }
        if soft != self.shadow_quality().soft && self.car_probe.is_some() {
            cpu += size_of::<crate::car_probe::FilterPipelines>() + crate::car_probe::filter_scratch_bytes();
        }
        let auxiliary = if post { crate::source_post::GLOW_GPU_BYTES + if ambient { crate::source_post::AMBIENT_GPU_BYTES } else { 0 } } else { 0 }
            + if self.source_river.is_some() {
                crate::source_river_mirror::owner_texture_bytes(samples)?
            } else {
                0
            };
        Ok(Invoice {
            target: TargetQuote::new(extent, samples, post, ambient, self.source_mirror_ready())?
                .with_nr(extent,self.needs_nr_canvas()),
            cpu_bytes: cpu,
            auxiliary_gpu_bytes: usize::try_from(auxiliary)?,
            queue_bytes: if ambient {
                crate::source_post::AMBIENT_COLD_QUEUE_BYTES as usize
            } else {
                0
            },
            pipeline_slots: slots,
        })
    }
    /// Caller prepays this exact invoice in the same Cache before any staging.
    /// Nothing is installed or drawn until complete acknowledgement succeeds.
    pub async fn prepare_antialiasing<T>(
        &self,
        choice: Choice,
        extent: SourceExtent,
        invoice: Invoice,
        cache: &sop_world::streaming::Cache<T>,
        cpu: &sop_world::streaming::TemporaryCpu,
        gpu: &sop_world::streaming::TemporaryGpu,
    ) -> Result<Candidate> {
        self.prepare_quality_antialiasing(Configuration{choice,extent,soft:self.shadow_quality().soft,post:self.source_post_ready(),ambient:self.source_post_ambient_ready()}, invoice, cache, cpu, gpu, None).await
    }
    pub(crate) async fn prepare_quality_antialiasing<T>(
        &self, configuration:Configuration, invoice: Invoice,
        cache: &sop_world::streaming::Cache<T>, cpu: &sop_world::streaming::TemporaryCpu,
        gpu: &sop_world::streaming::TemporaryGpu, ahead: Option<&super::Ahead>,
    ) -> Result<Candidate> {
        let Configuration{choice,extent,soft,post,ambient}=configuration;
        let actual = self.quality_antialiasing_invoice(configuration)?;
        ensure!(
            actual.cpu_bytes == invoice.cpu_bytes
                && actual.auxiliary_gpu_bytes == invoice.auxiliary_gpu_bytes
                && actual.queue_bytes == invoice.queue_bytes
                && actual.pipeline_slots == invoice.pipeline_slots
                && actual.target.gpu == invoice.target.gpu,
            "stale AA invoice"
        );
        ensure!(
            cache.owns_temporary_cpu(cpu)
                && cpu.bytes() >= invoice.cpu_bytes
                && cache.owns_temporary_gpu(gpu)
                && gpu.bytes() >= invoice.auxiliary_gpu_bytes + invoice.queue_bytes,
            "same-cache complete AA candidate and Queue credit"
        );
        let current = self.source_scene().context("AA current scene")?;
        let owner = self.lighting_owner.clone();
        let scene = current.city_token().clone();
        let generation = self.source_generation;
        let from = current.sample_count();
        let to = choice.physical_samples();
        let mut rows: Vec<Row> = Vec::new();
        rows.try_reserve_exact(invoice.pipeline_slots)?;
        ensure!(
            rows.capacity() == invoice.pipeline_slots,
            "AA candidate handle allocation exceeded invoice"
        );
        let oom = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let validation = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let staged = async {
            let mut error = None;
            self.visit(&mut |p: &Pipeline| {
                if error.is_some()
                    || !p.is_world()
                    || p.is_depth_reader()
                    || rows.iter().any(|r| p.same_raw(&r.old))
                {
                    return;
                }
                let filter = (soft != self.shadow_quality().soft).then_some(soft);
                let prepared = if let Some(new) = ahead.and_then(|a| a.take(p, to, filter)) {
                    Ok(new)
                } else if soft == self.shadow_quality().soft {
                    p.prepare_samples(&self.device, to).and_then(|p| p.context("Source colour recipe absent"))
                } else { p.prepare_filter(&self.device, to, soft) };
                match prepared {
                    Ok(new) => rows.push(Row {
                        old: p.raw_clone(),
                        new,
                    }),
                    Err(e) => error = Some(e),
                }
            });
            if let Some(error) = error {
                return Err(error);
            }
            let volume = self
                .precipitation
                .as_ref()
                .and_then(|p| p.volume.as_ref())
                .map(|v| v.prepare_quality_depth(self, to, soft))
                .transpose()?;
            let probe = if soft != self.shadow_quality().soft {
                self.car_probe.as_ref().map(|_| crate::car_probe::FilterPipelines::prepare_filter(self, Some(soft))).transpose()?
            } else { None };
            let post = self.prepare_post_quality(to, post, ambient).await?;
            let river = self.prepare_river_aa(to)?;
            let target = self
                .prepare_source_target_aa(extent, to, post.as_ref(), volume.as_ref())
                .await?;
            Ok((post, volume, river, target, probe))
        }
        .await;
        // Pop every scope even when any private candidate construction failed.
        let validation = validation.pop();
        let oom = oom.pop();
        let ack = self.wait_source_preparation().await;
        let validation = validation.await;
        let oom = oom.await;
        ack?;
        ensure!(
            validation.is_none() && oom.is_none(),
            "Source AA candidate {validation:?} {oom:?}"
        );
        let (post, volume, river, target, probe) = staged?;
        Ok(Candidate {
            owner,
            scene,
            generation,
            from,
            to,
            from_soft: self.shadow_quality().soft,
            soft,
            probe,
            rows,
            post,
            volume,
            river,
            target,
            volume_key: self
                .precipitation
                .as_ref()
                .and_then(|p| p.volume.as_ref())
                .map(|v| v.aa_key()),
            post_key: self.source_post.as_ref().map(|p| p.aa_key().clone()),
            river_key: self.source_river.as_ref().map(|r| r.aa_key().clone()),
            mirror_key: self.source_mirror.as_ref().map(|m| m.aa_key().clone()),
        })
    }
    /// All checks precede the infallible swap. Same Scene token, accepted
    /// picture, banks, uniforms, bindings and physical owners survive.
    pub fn publish_antialiasing(&mut self, candidate: Candidate) -> Result<ReadySourceTarget> {
        self.check_antialiasing(&candidate)?;
        Ok(self.publish_checked_antialiasing(candidate))
    }
    pub(crate) fn check_antialiasing(&self, candidate: &Candidate) -> Result<()> {
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let current = self.source_scene().context("AA current Source scene")?;
        ensure!(
            Arc::ptr_eq(&candidate.owner, &self.lighting_owner)
                && Arc::ptr_eq(&candidate.scene, current.city_token())
                && candidate.generation == self.source_generation
                && candidate.from == current.sample_count()
                && candidate.from_soft == self.shadow_quality().soft,
            "stale AA candidate; current kept"
        );
        let mut valid = true;
        self.visit(&mut |p| {
            if p.is_world() && !p.is_depth_reader() {
                valid &= p.samples() == candidate.from
                    && candidate.rows.iter().any(|r| p.same_raw(&r.old));
            }
        });
        ensure!(
            valid
                && candidate.volume.is_some() == self.local_mist_ready()
                && (self.source_post.is_none() || candidate.post.is_some())
                && candidate.river.is_some() == self.source_river.is_some(),
            "AA installed owners changed; current kept"
        );
        ensure!(
            candidate.volume_key
                == self
                    .precipitation
                    .as_ref()
                    .and_then(|p| p.volume.as_ref())
                    .map(|v| v.aa_key())
                && candidate.river_key.as_ref() == self.source_river.as_ref().map(|r| r.aa_key())
                && same_key(
                    candidate.post_key.as_ref(),
                    self.source_post.as_ref().map(|p| p.aa_key())
                )
                && same_key(
                    candidate.mirror_key.as_ref(),
                    self.source_mirror.as_ref().map(|m| m.aa_key())
                ),
            "AA depth/reflection owner replaced; current kept"
        );
        if let Some(probe)=&self.car_probe{probe.check(self)?;ensure!(probe.queue_ready(self)?,"pending Source probe capture; AA current kept");}
        if let Some(probe) = &candidate.probe { probe.check(self)?; }
        Ok(())
    }
    pub(crate) fn publish_checked_antialiasing(&mut self,candidate:Candidate)->ReadySourceTarget{let(target,retired)=self.retain_checked_antialiasing(candidate);drop(retired);target}
    pub(crate) fn retain_checked_antialiasing(&mut self, candidate: Candidate) -> (ReadySourceTarget,RetiredAa) {
        let Candidate {
            to, from_soft, soft, probe,
            rows,
            post,
            volume,
            river,
            target,
            ..
        } = candidate;
        let mut prepared_probe = probe;
        if let Some(probe) = &mut prepared_probe { probe.visit_keys_mut(&mut |key| { if let Some(row) = rows.iter().find(|r| r.old == *key) { *key = row.new.clone(); } }); }
        if let Some(probe)=&mut self.car_probe{probe.pipelines.visit_keys_mut(&mut |key|{if let Some(row)=rows.iter().find(|r|r.old==*key){*key=row.new.clone();}});}
        self.visit_mut(&mut |p| {
            if p.is_world() && !p.is_depth_reader() {
                let row = rows
                    .iter()
                    .find(|r| p.same_raw(&r.old))
                    .expect("all Source pipeline identities checked");
                p.publish_samples(row.new.clone(), to);
                if soft != from_soft { p.publish_filter(row.new.clone(), soft); }
            }
        });
        let old_probe=prepared_probe.map(|probe|std::mem::replace(&mut self.car_probe.as_mut().expect("checked probe owner").pipelines,probe));
        self.commit_samples(to);
        let old_volume=volume.map(|volume|self.precipitation.as_mut().expect("checked weather owner").volume.as_mut().expect("checked volume owner").replace_aa_depth(volume));
        let old_post=std::mem::replace(&mut self.source_post,post);
        let old_river=std::mem::replace(&mut self.source_river,river);
        self.publish_mirror_samples(to);
        (target,RetiredAa{_rows:rows,_probe:old_probe,_volume:old_volume,_post:old_post,_river:old_river})
    }
}
fn same_key(a: Option<&Arc<()>>, b: Option<&Arc<()>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

#[path="owned.rs"]
mod owned;
pub use owned::{OwnedPreparation,OwnedInvoice,OwnedPrepared,OwnedAcknowledgement,OwnedCandidate,OwnedRetirement,OwnedPublication};
