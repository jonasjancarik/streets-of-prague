//! Same-Cache actual Source target current/candidate/acknowledged ownership.
use crate::source_scene::{ReadySourceTarget, TargetQuote};
use anyhow::{Context, Result, ensure};
use sop_world::streaming::{Cache, TemporaryCpu, TemporaryGpu};
pub struct TargetCredit {
    gpu: TemporaryGpu,
    candidate: Option<TemporaryGpu>,
    cpu: TemporaryCpu,
}
impl TargetCredit {
    /// Same actual retained target, prepaid into an incoming Cache before its
    /// publication. There is no new image/upload or decoder/cold allocation.
    pub fn reused<T>(cache:&Cache<T>,target:&ReadySourceTarget)->Result<Self>{
        let q=TargetQuote::new(target.extent(),target.sample_count(),target.post_ready(),target.post_ambient_ready(),target.mirror_ready())?;
        ensure!(target.resource_bytes()==q.gpu,"retained target handoff quote mismatch");
        let cpu=cache.reserve_temporary_cpu(q.cpu_retained+std::mem::size_of::<Self>()).context("incoming Cache retained Source target CPU credit")?;
        let gpu=cache.reserve_temporary_gpu(usize::try_from(q.gpu)?).context("incoming Cache retained Source target GPU credit")?;
        Ok(Self{gpu,candidate:None,cpu})
    }
    pub fn owns<T>(&self,cache:&Cache<T>)->bool{cache.owns_temporary_cpu(&self.cpu)&&cache.owns_temporary_gpu(&self.gpu)&&self.candidate.as_ref().is_none_or(|p|cache.owns_temporary_gpu(p))}
    pub fn reserve<T>(cache: &Cache<T>, q: TargetQuote) -> Result<Self> {
        let cpu = cache
            .reserve_temporary_cpu(
                q.cpu_retained
                    .checked_add(q.cpu_cold)
                    .and_then(|b| b.checked_add(std::mem::size_of::<Self>()))
                    .context("target CPU quote overflow")?,
            )
            .context("same-cache Source target current/candidate CPU credit")?;
        let gpu = cache
            .reserve_temporary_gpu(0)
            .context("same-cache Source target retained owner")?;
        let candidate = Some(
            cache
                .reserve_temporary_gpu(usize::try_from(q.gpu)?)
                .context("same-cache Source target current/candidate GPU credit")?,
        );
        Ok(Self {
            gpu,
            candidate,
            cpu,
        })
    }
    pub fn prepared(&mut self, target: &ReadySourceTarget) -> Result<()> {
        let q = TargetQuote::new(
            target.extent(),
            target.sample_count(),
            target.post_ready(),
            target.post_ambient_ready(),
            target.mirror_ready(),
        )?;
        ensure!(
            target.resource_bytes() == q.gpu,
            "actual target-owned GPU quote mismatch"
        );
        self.gpu
            .prepare_transfer(
                self.candidate
                    .as_mut()
                    .context("target candidate credit already consumed")?,
                usize::try_from(q.gpu)?,
            )?
            .publish();
        self.candidate = None;
        self.cpu
            .shrink_to(q.cpu_retained + std::mem::size_of::<Self>())?;
        Ok(())
    }
    pub fn bytes(&self) -> (usize, usize) {
        (
            self.cpu.bytes(),
            self.gpu.bytes() + self.candidate.as_ref().map_or(0, |p| p.bytes()),
        )
    }
}
