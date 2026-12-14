//! Warm immutable programs on a single bounded worker while city pages load.
//! Asset reads, visibility, publication and queue submission stay with the
//! original per-family owners.
use anyhow::{Context, Result};
use sop_render::{Renderer, charles_programs::Programs};
use sop_world::streaming::{Cache, TemporaryCpu};
use std::thread::JoinHandle;

struct Paid {
    programs: Programs,
    credit: TemporaryCpu,
}

#[derive(Default)]
pub(super) struct Warm {
    job: Option<JoinHandle<Result<Box<Paid>>>>,
    installed: Option<Box<Paid>>,
    failed: bool,
}

impl Warm {
    pub(super) fn retire(&mut self) {
        if let Some(job) = self.job.take() {
            let _ = job.join();
        }
        self.installed = None;
    }

    fn finish<T>(&mut self, renderer: &Renderer, cache: &Cache<T>) -> Result<()> {
        if let Some(job) = self.job.take() {
            self.failed = true;
            let paid = job
                .join()
                .map_err(|_| anyhow::anyhow!("Charles pipeline thread failed"))??;
            self.failed = false;
            if cache.owns_temporary_cpu(&paid.credit) && paid.programs.current(renderer) {
                self.installed = Some(paid);
            }
        }
        Ok(())
    }

    pub(super) fn demand<T>(
        &mut self,
        renderer: &Renderer,
        cache: &Cache<T>,
    ) -> Result<Option<&Programs>> {
        self.finish(renderer, cache)?;
        Ok(self
            .installed
            .as_ref()
            .filter(|p| cache.owns_temporary_cpu(&p.credit) && p.programs.current(renderer))
            .map(|p| &p.programs))
    }

    pub(super) fn poll<T>(
        &mut self,
        r: &Renderer,
        cache: &Cache<T>,
        runtime: &tokio::runtime::Runtime,
    ) -> Result<()> {
        if self.failed {
            return Ok(());
        }
        if let Some(job) = &self.job {
            if !job.is_finished() {
                return Ok(());
            }
            self.finish(r, cache)?;
        }
        if self
            .installed
            .as_ref()
            .is_some_and(|p| cache.owns_temporary_cpu(&p.credit) && p.programs.current(r))
        {
            return Ok(());
        }
        self.installed = None;
        let compiler = r.charles_compiler()?;
        if !compiler.ready() {
            return Ok(());
        }
        let bytes = sop_render::charles_statues::PREPARATION_CPU_BYTES
            + sop_render::charles_stone::PREPARATION_BYTES;
        let Some(mut credit) = cache.reserve_temporary_cpu(bytes) else {
            return Ok(());
        };
        let handle = runtime.handle().clone();
        self.job = Some(
            std::thread::Builder::new()
                .name("sop-bridge".into())
                .spawn(move || {
                    let _phase = crate::native_cpu_phase("bridge_pipeline_worker");
                    let programs = handle.block_on(compiler.compile())?;
                    // The six deck and four statue colour recipes can outlive the
                    // installed renderer slots, including during an AA transition.
                    credit.shrink_to(
                        std::mem::size_of::<Paid>()
                            + std::mem::size_of::<Warm>()
                            + 10 * sop_render::antialiasing::PIPELINE_RECIPE_CPU_BYTES,
                    )?;
                    Ok(Box::new(Paid { programs, credit }))
                })
                .context("Charles pipeline worker")?,
        );
        Ok(())
    }
}

impl Drop for Warm {
    fn drop(&mut self) {
        self.retire();
    }
}
