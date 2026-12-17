//! Existing Source simple-pose bank: exact retained and one acknowledged Queue prefix.
use anyhow::{Context, Result};
use sop_render::simple_people::middle;
use sop_world::streaming::{Cache, TemporaryCpu, TemporaryGpu};
pub(super) struct Credit {
    retained: TemporaryGpu,
    queue: TemporaryGpu,
    cold: Option<TemporaryGpu>,
    decode: Option<TemporaryCpu>,
    _cpu: TemporaryCpu,
}
impl Credit {
    pub fn reserve<T>(
        cache: &Cache<T>,
        parts: usize,
        capacity: usize,
        street: bool,
    ) -> Result<Self> {
        anyhow::ensure!(
            capacity > 0 && capacity <= sop_render::simple_people::MAX_SOURCE_INSTANCES,
            "Source simple paid capacity"
        );
        let rows = capacity
            .checked_mul(sop_render::simple_people::INSTANCE_BYTES)
            .context("Source simple row byte overflow")?;
        let parts = parts
            .checked_mul(4)
            .context("Source simple part byte overflow")?;
        let extra = if street { middle::GPU } else { 0 };
        Self::reserve_bytes(
            cache,
            parts
                .checked_add(rows + extra)
                .context("Source simple retained overflow")?,
            rows + if street { middle::QUEUE } else { 0 },
            parts + extra,
            street,
        )
    }
    fn reserve_bytes<T>(
        cache: &Cache<T>,
        retained: usize,
        queue: usize,
        cold: usize,
        street: bool,
    ) -> Result<Self> {
        let cpu = cache
            .reserve_temporary_cpu(
                std::mem::size_of::<Self>()
                    + sop_render::simple_people::SOURCE_QUEUE_CPU_BYTES
                    + if street { middle::CPU } else { 0 },
            )
            .context("Source simple Queue/header CPU credit")?;
        let retained = cache
            .reserve_temporary_gpu(retained)
            .context("Source simple retained GPU credit")?;
        let queue = cache
            .reserve_temporary_gpu(queue)
            .context("Source simple recurring Queue GPU credit")?;
        let cold = if cold > 0 {
            Some(
                cache
                    .reserve_temporary_gpu(cold)
                    .context("Source simple initial parts Queue credit")?,
            )
        } else {
            None
        };
        Ok(Self {
            retained,
            queue,
            _cpu: cpu,
            decode: if street && cold.is_some() {
                Some(
                    cache
                        .reserve_temporary_cpu(middle::PREPARE)
                        .context("street crowd decode credit")?,
                )
            } else {
                None
            },
            cold,
        })
    }
    pub fn prepared(&mut self, renderer: &sop_render::Renderer) -> Result<()> {
        let (retained, queue) = renderer
            .source_simple_residency_bytes()
            .context("installed Source simple bank")?;
        anyhow::ensure!(
            retained <= self.retained.bytes() && queue <= self.queue.bytes(),
            "actual Source simple GPU invoice"
        );
        // Caller awaited actual whole-kit Queue acknowledgement before this.
        self.cold = None;
        self.decode = None;
        Ok(())
    }
    pub fn bytes(&self) -> [usize; 3] {
        [
            self.retained.bytes(),
            self.queue.bytes(),
            self.cold.as_ref().map_or(0, TemporaryGpu::bytes),
        ]
    }
    fn owns<T>(&self, cache: &Cache<T>) -> bool {
        cache.owns_temporary_gpu(&self.retained) && cache.owns_temporary_gpu(&self.queue)
    }
    fn rebind<T>(&self, cache: &Cache<T>, renderer: &sop_render::Renderer) -> Result<Option<Self>> {
        anyhow::ensure!(
            self.cold.is_none(),
            "Source simple initial Queue acknowledgement remains owned"
        );
        if self.owns(cache) {
            return Ok(None);
        }
        let (retained, queue) = renderer
            .source_simple_residency_bytes()
            .context("retained Source simple bank handoff")?;
        Self::reserve_bytes(cache, retained, queue, 0, renderer.street_crowd_ready()).map(Some)
    }
}
pub(super) struct CacheHandoff(Option<Credit>);
impl CacheHandoff {
    pub fn prepare<T>(cache: &Cache<T>, gpu: Option<&crate::Gpu>) -> Result<Self> {
        Ok(Self(
            gpu.and_then(|g| g.simple_people_credit.as_ref().map(|c| (g, c)))
                .map(|(g, c)| c.rebind(cache, &g.renderer))
                .transpose()?
                .flatten(),
        ))
    }
    pub fn publish(self, gpu: Option<&mut crate::Gpu>) {
        if let (Some(credit), Some(gpu)) = (self.0, gpu) {
            gpu.simple_people_credit = Some(credit);
        }
    }
}
