//! Paid capture-only HDR diagnosis. Reuses the existing readback/map callback.
use anyhow::{Context, Result, ensure};
use sop_render::source_capture::{Plan, READBACK_BYTES, Snapshot};
use sop_world::streaming::{Cache, TemporaryCpu, TemporaryGpu};
use std::{io::BufWriter, mem::size_of, path::Path, sync::Arc};

const JSON_BUFFER: usize = 8192;
struct Loan {
    _gpu: TemporaryGpu,
    _cpu: TemporaryCpu,
}
pub(crate) struct Charge(Arc<Loan>);
/// Kept by the existing map callback if capture exits on a poll/error path.
pub(crate) struct Hold {
    loan: Option<Arc<Loan>>,
    queue: wgpu::Queue,
}
impl Hold {
    pub fn mapped(mut self, success: bool) {
        if success {
            drop(self.loan.take());
        }
    }
}
impl Drop for Hold {
    fn drop(&mut self) {
        // An aborted map can run before its queued copy finishes. Only the
        // exceptional path needs this one fence; map success is itself proof
        // that the copy is complete. A caller timeout also drops through here.
        if let Some(loan) = self.loan.take() {
            self.queue.on_submitted_work_done(move || drop(loan));
        }
    }
}
#[derive(serde::Serialize)]
struct Record<'a> {
    #[serde(flatten)]
    record: &'a serde_json::Value,
    capture_primary_hdr: &'a Snapshot,
    capture_primary_hdr_credit: [usize; 2],
}
// GPU delta is four 256-aligned rows in the already required readback buffer.
// CPU includes the mapped extension, typed current/plan/record stack, real Arc
// allocation, caller+callback handles and the bounded streaming JSON writer.
pub const GPU_BYTES: usize = READBACK_BYTES;
pub const CPU_BYTES: usize = READBACK_BYTES
    + size_of::<Option<Plan>>()
    + size_of::<Option<Snapshot>>()
    + size_of::<Option<Charge>>()
    + size_of::<Option<Hold>>()
    + size_of::<Box<dyn FnOnce() + Send>>()
    + size_of::<Arc<Loan>>()
    + size_of::<Loan>()
    + 2 * size_of::<usize>()
    + size_of::<Record<'static>>()
    + size_of::<BufWriter<std::fs::File>>()
    + JSON_BUFFER;

impl Charge {
    pub fn reserve<T>(cache: &Cache<T>) -> Result<Self> {
        let cpu = cache
            .reserve_temporary_cpu(CPU_BYTES)
            .context("capture HDR CPU credit")?;
        let gpu = cache
            .reserve_temporary_gpu(GPU_BYTES)
            .context("capture HDR readback GPU credit")?;
        Ok(Self(Arc::new(Loan {
            _gpu: gpu,
            _cpu: cpu,
        })))
    }
    pub fn hold(&self, queue: &wgpu::Queue) -> Hold {
        Hold {
            loan: Some(self.0.clone()),
            queue: queue.clone(),
        }
    }
    pub fn write(&self, path: &Path, record: &serde_json::Value, hdr: &Snapshot) -> Result<()> {
        // Stream the typed extension: no second JSON tree or whole-record Vec.
        // The real writer drops before this caller's retained capture charge.
        let file = std::fs::File::create(path)?;
        let mut writer = BufWriter::with_capacity(JSON_BUFFER, file);
        ensure!(
            writer.capacity() <= JSON_BUFFER,
            "capture HDR actual writer capacity"
        );
        serde_json::to_writer_pretty(
            &mut writer,
            &Record {
                record,
                capture_primary_hdr: hdr,
                capture_primary_hdr_credit: [self.0._cpu.bytes(), self.0._gpu.bytes()],
            },
        )?;
        std::io::Write::flush(&mut writer)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sop_world::streaming::Budget;

    #[test]
    fn actual_hdr_capture_credit_survives_callback_hold_and_refunds_refusal() {
        let cache = Cache::<()>::new(Budget {
            cpu_bytes: CPU_BYTES,
            gpu_bytes: GPU_BYTES,
            ..Budget::default()
        })
        .unwrap();
        let charge = Charge::reserve(&cache).unwrap();
        assert_eq!(cache.counts().cpu_bytes, CPU_BYTES);
        assert_eq!(cache.counts().external_gpu_bytes, GPU_BYTES);
        let callback = charge.0.clone(); // the exact real owner shared by Hold.
        drop(charge); // caller timeout: the real map callback still owns it.
        assert_eq!(cache.counts().cpu_bytes, CPU_BYTES);
        assert!(Charge::reserve(&cache).is_err());
        drop(callback); // actual map completion or destroyed-device cancellation.
        assert_eq!(cache.counts().cpu_bytes, 0);
        assert_eq!(cache.counts().external_gpu_bytes, 0);
        let old = cache.reserve_temporary_gpu(GPU_BYTES).unwrap();
        assert!(Charge::reserve(&cache).is_err());
        assert_eq!(cache.counts().cpu_bytes, 0);
        assert_eq!(cache.counts().external_gpu_bytes, GPU_BYTES);
        drop(old);
        println!(
            "HDR capture exact CPU={CPU_BYTES} GPU={GPU_BYTES}; one existing readback/callback"
        );
    }
}
