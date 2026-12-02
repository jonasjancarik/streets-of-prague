//! One actual wgpu loss callback per device, installed only by device creation.
//! Preparation never replaces this callback or fabricates a lost-device flag.
use anyhow::{Context, Result, ensure};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
pub const MAX_RETAINED_MESSAGE_BYTES: usize = 4096;
#[derive(Clone, Debug)]
pub struct DeviceLoss {
    pub reason: wgpu::DeviceLostReason,
    pub message: String,
}
#[derive(Default)]
struct LossSignal {
    lost: AtomicBool,
    record: Mutex<Option<DeviceLoss>>,
}
impl LossSignal {
    fn capture(&self, reason: wgpu::DeviceLostReason, message: String) {
        let mut record = self.record.lock().unwrap_or_else(|e| e.into_inner());
        if record.is_none() {
            let mut end = message.len().min(MAX_RETAINED_MESSAGE_BYTES);
            while !message.is_char_boundary(end) {
                end -= 1;
            }
            *record = Some(DeviceLoss {
                reason,
                message: message[..end].to_owned(),
            });
            self.lost.store(true, Ordering::Release);
        }
    }
    fn snapshot(&self) -> Option<DeviceLoss> {
        if !self.lost.load(Ordering::Acquire) {
            return None;
        }
        self.record
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}
#[derive(Clone)]
pub struct DeviceLossState {
    device: wgpu::Device,
    owner: Arc<()>,
    signal: Arc<LossSignal>,
}
impl DeviceLossState {
    /// Retired owners can still deliver their genuine callback. This polls only
    /// the device captured at creation; it does not invent a loss on a request.
    pub fn observe_retired(&self) -> Result<Option<DeviceLoss>> {
        let polled = self.device.poll(wgpu::PollType::Poll);
        if let Some(loss) = self.snapshot() {
            return Ok(Some(loss));
        }
        polled.context("retired device-loss callback polling")?;
        Ok(None)
    }
    /// Actual callback observation, not a synchronous core-validity query.
    /// Native callers poll before early recovery decisions to deliver callbacks.
    pub fn is_lost(&self) -> bool {
        self.signal.lost.load(Ordering::Acquire)
    }
    /// Renderer/request_device construction calls exactly once. The device-global
    /// callback captures ONLY signal, never DeviceLossState/device/owner: no cycle.
    /// This owns loss registration; use snapshot readers rather than replacing it.
    pub(crate) fn install_at_creation(device: &wgpu::Device, owner: &Arc<()>) -> Self {
        let signal = Arc::new(LossSignal::default());
        let callback = Arc::clone(&signal);
        device.set_device_lost_callback(move |reason, message| callback.capture(reason, message));
        Self {
            device: device.clone(),
            owner: Arc::clone(owner),
            signal,
        }
    }
    /// No allocation/lock on a live device. Snapshot strings are cold diagnostics.
    pub fn snapshot(&self) -> Option<DeviceLoss> {
        self.signal.snapshot()
    }
    pub(crate) fn check_owner(&self, owner: &Arc<()>) -> Result<()> {
        ensure!(
            Arc::ptr_eq(&self.owner, owner),
            "device-loss renderer owner mismatch"
        );
        if let Some(loss) = self.snapshot() {
            anyhow::bail!("renderer device lost ({:?}): {}", loss.reason, loss.message);
        }
        Ok(())
    }
    pub(crate) fn poll_and_check(&self, device: &wgpu::Device, owner: &Arc<()>) -> Result<()> {
        ensure!(
            self.device == *device && Arc::ptr_eq(&self.owner, owner),
            "device-loss device/owner identity mismatch"
        );
        // Idle destroyed devices can return QueueEmpty, not Err. Poll dispatches
        // the ACTUAL callback; the following latch check is the loss proof.
        device
            .poll(wgpu::PollType::Poll)
            .context("device-loss callback polling")?;
        self.check_owner(owner)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn callback_storage_is_first_event_sticky_utf8_bounded_and_cold() {
        println!(
            "device-loss handle={} bytes, signal={} bytes +Arc header={}, retained message cap={} bytes; no added GPU resources",
            std::mem::size_of::<DeviceLossState>(),
            std::mem::size_of::<LossSignal>(),
            2 * std::mem::size_of::<usize>(),
            MAX_RETAINED_MESSAGE_BYTES
        );
        // Storage logic only: this does NOT qualify hardware loss observation.
        let signal = LossSignal::default();
        assert!(signal.snapshot().is_none());
        signal.capture(
            wgpu::DeviceLostReason::Destroyed,
            "á".repeat(MAX_RETAINED_MESSAGE_BYTES),
        );
        let first = signal.snapshot().unwrap();
        assert_eq!(first.reason, wgpu::DeviceLostReason::Destroyed);
        assert_eq!(first.message.len(), MAX_RETAINED_MESSAGE_BYTES);
        signal.capture(wgpu::DeviceLostReason::Unknown, "later".into());
        assert_eq!(signal.snapshot().unwrap().message, first.message);
        let signal = LossSignal::default();
        signal.capture(
            wgpu::DeviceLostReason::Unknown,
            "€".repeat(MAX_RETAINED_MESSAGE_BYTES),
        );
        let message = signal.snapshot().unwrap().message;
        assert!(message.len() <= MAX_RETAINED_MESSAGE_BYTES);
        assert_eq!(message.len() % 3, 0);
    }
}
