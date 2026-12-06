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
pub struct Candidate {
    owner: Arc<()>,
    scene: Arc<()>,
    generation: u64,
    from: u32,
    to: u32,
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
    pub fn antialiasing_invoice(&self, choice: Choice, extent: SourceExtent) -> Result<Invoice> {
        let current = self
            .source_scene()
            .context("antialiasing needs installed Source scene")?;
        self.check_source_owner(current)?;
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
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
            "installed AA recipe capacity exceeds cold funding"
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
        let post = self.source_post.is_some();
        if post || self.local_mist_ready() {
            ensure!(
                self.adapter
                    .get_texture_format_features(wgpu::TextureFormat::Depth32Float)
                    .allowed_usages
                    .contains(wgpu::TextureUsages::TEXTURE_BINDING),
                "Source AA depth readers require genuine sampled depth"
            );
        }
        let ambient = self.source_post_ambient_ready();
        let mut cpu =
            size_of::<Candidate>() + slots * size_of::<Row>() + super::pipeline::SCRATCH_BYTES;
        if post {
            cpu += if ambient {
                crate::source_post::AMBIENT_CPU_COLD_BYTES
            } else {
                crate::source_post::GLOW_CPU_COLD_BYTES
            };
        }
        if self.local_mist_ready() {
            cpu += crate::local_mist::AA_CPU_BYTES;
            if self.shadow_quality().soft {
                cpu += crate::shadow_quality::SHADER_CPU_BYTES;
            }
        }
        if self.source_river.is_some() {
            cpu += 2 * size_of::<wgpu::Texture>();
        }
        let auxiliary = self.retained_source_post_buffer_bytes()
            + self.retained_source_post_texture_bytes()
            + if self.source_river.is_some() {
                crate::source_river_mirror::owner_texture_bytes(samples)?
            } else {
                0
            };
        Ok(Invoice {
            target: TargetQuote::new(extent, samples, post, ambient, self.source_mirror_ready())?,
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
        let actual = self.antialiasing_invoice(choice, extent)?;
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
                match p.prepare_samples(&self.device, to) {
                    Ok(Some(new)) => rows.push(Row {
                        old: p.raw_clone(),
                        new,
                    }),
                    Ok(None) => {}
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
                .map(|v| v.prepare_aa_depth(self, to))
                .transpose()?;
            let post = self.prepare_post_aa(to).await?;
            let river = self.prepare_river_aa(to)?;
            let target = self
                .prepare_source_target_aa(extent, to, post.as_ref(), volume.as_ref())
                .await?;
            Ok((post, volume, river, target))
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
        let (post, volume, river, target) = staged?;
        Ok(Candidate {
            owner,
            scene,
            generation,
            from,
            to,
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
        self.device_loss
            .poll_and_check(&self.device, &self.lighting_owner)?;
        let current = self.source_scene().context("AA current Source scene")?;
        ensure!(
            Arc::ptr_eq(&candidate.owner, &self.lighting_owner)
                && Arc::ptr_eq(&candidate.scene, current.city_token())
                && candidate.generation == self.source_generation
                && candidate.from == current.sample_count(),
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
                && candidate.post.is_some() == self.source_post.is_some()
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
        let Candidate {
            to,
            rows,
            post,
            volume,
            river,
            target,
            ..
        } = candidate;
        if let Some(probe)=&mut self.car_probe{probe.pipelines.visit_keys_mut(&mut |key|{if let Some(row)=rows.iter().find(|r|r.old==*key){*key=row.new.clone();}});}
        self.visit_mut(&mut |p| {
            if p.is_world() && !p.is_depth_reader() {
                let row = rows
                    .iter()
                    .find(|r| p.same_raw(&r.old))
                    .expect("all Source pipeline identities checked");
                p.publish_samples(row.new.clone(), to);
            }
        });
        self.commit_samples(to);
        if let Some(volume) = volume {
            self.precipitation
                .as_mut()
                .expect("checked weather owner")
                .volume
                .as_mut()
                .expect("checked volume owner")
                .publish_aa_depth(volume);
        }
        self.source_post = post;
        self.source_river = river;
        self.publish_mirror_samples(to);
        Ok(target)
    }
}
fn same_key(a: Option<&Arc<()>>, b: Option<&Arc<()>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}
