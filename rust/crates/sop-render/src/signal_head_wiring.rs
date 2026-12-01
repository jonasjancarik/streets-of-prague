//! Parent ownership and diagnostic accounting for the retained source head bank.
use crate::{CameraUniform, Renderer, signal_heads};
use anyhow::{Context, Result, ensure};
use sop_world::models::signal_heads::PreparedSignalHeads;

impl Renderer {
    pub fn install_signal_heads(
        &mut self,
        source: &PreparedSignalHeads,
        ready: signal_heads::ReadySignalHeads,
    ) -> Result<()> {
        ensure!(ready.owns(source), "signal head asset owner mismatch");
        ready.check(self)?;
        self.signal_heads = Some(ready);
        Ok(())
    }
    pub fn signal_heads_ready(&self) -> bool {
        self.signal_heads.is_some()
    }
    pub fn signal_head_status(&self) -> Option<signal_heads::Status> {
        self.signal_heads
            .as_ref()
            .map(signal_heads::ReadySignalHeads::status)
    }
    pub fn retained_signal_head_gpu_bytes(&self) -> u64 {
        self.signal_heads
            .as_ref()
            .map_or(0, signal_heads::ReadySignalHeads::retained_gpu_bytes)
    }
    pub fn retained_signal_head_cpu_bytes(&self) -> usize {
        self.signal_heads
            .as_ref()
            .map_or(0, signal_heads::ReadySignalHeads::retained_cpu_bytes)
    }
    pub fn clear_signal_heads(&mut self) {
        if let Some(bank) = &mut self.signal_heads {
            bank.clear();
        }
    }
    pub fn retained_signal_head_buffer_bytes(&self) -> u64 {
        self.signal_heads
            .as_ref()
            .map_or(0, signal_heads::ReadySignalHeads::buffer_bytes)
    }
    pub fn retained_signal_head_texture_bytes(&self) -> u64 {
        self.signal_heads
            .as_ref()
            .map_or(0, signal_heads::ReadySignalHeads::texture_bytes)
    }
    pub fn update_signal_heads(
        &mut self,
        frame: &signal_heads::Frame,
        instances: impl IntoIterator<Item = signal_heads::Instance>,
    ) -> Result<signal_heads::Status> {
        let mut bank = self.signal_heads.take().context("signal bank unprepared")?;
        let result = bank.update(self, frame, instances);
        self.signal_heads = Some(bank);
        if let Ok(status) = &result
            && self.profiling
        {
            let mut uploads = self.uploads.lock().unwrap();
            uploads.0 += status.upload_bytes;
            uploads.1 += u64::from(status.upload_bytes > 0)
                + u64::from(status.upload_bytes > status.heads as u64 * 96);
        }
        result
    }
    pub(crate) fn check_signal_heads_source(&self, camera: &CameraUniform) -> Result<()> {
        if let Some(bank) = &self.signal_heads {
            bank.check(self)?;
            bank.check_camera(camera)?;
        }
        Ok(())
    }
}
