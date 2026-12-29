//! Signed in-process NR. The application owns the device, queue and all images.
use super::{Mailbox, Renderer};
use anyhow::{Context, Result, ensure};
use dlss_wgpu::neural_rendering as nr;
use std::{
    fs::File,
    io::Read,
    os::windows::fs::OpenOptionsExt,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
#[path = "../../../../vendor/dlss_wgpu/nr-probe/src/timing.rs"]
mod timing;
static BUSY: AtomicBool = AtomicBool::new(false);
const MODEL: &str = "2bc19bc09a7b89dd44f73e2ac0108fcc586e2154bdd0830f242f4f040e28789f";
fn checked(file: &Path, expected: &str) -> Result<File> {
    let mut f = File::options()
        .read(true)
        .share_mode(1)
        .open(file)
        .with_context(|| file.display().to_string())?;
    let mut hash = ring::digest::Context::new(&ring::digest::SHA256);
    let mut block = vec![0; 128 * 1024];
    loop {
        let n = f.read(&mut block)?;
        if n == 0 {
            break;
        }
        hash.update(&block[..n]);
    }
    let actual = hash
        .finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    ensure!(
        actual.eq_ignore_ascii_case(expected.trim()),
        "unrecognized NR file {}",
        file.display()
    );
    Ok(f)
}
pub(super) struct Direct {
    device: wgpu::Device,
    timer: Option<timing::Timer>,
    _files: [File; 2],
}
impl Direct {
    pub fn new(r: &Renderer, size: [u32; 2], preset: u32) -> Result<Self> {
        let exe = std::env::current_exe()?;
        let dir = exe.parent().context("missing game directory")?;
        let files = [
            checked(&dir.join("nvngx_dlssnr.dll"), MODEL)?,
            checked(
                &dir.join("ngxsdk.dll"),
                &std::fs::read_to_string(dir.join("ngxsdk.sha256"))?,
            )?,
        ];
        ensure!(
            !BUSY.swap(true, Ordering::AcqRel),
            "NGX session already in use"
        );
        // A failed initialization may leave NGX partially initialized. Keep
        // the process guard set on failure until the next game launch.
        unsafe {
            nr::start(&r.device, &r.queue, Path::new(""), dir, size, preset)?;
        }
        tracing::info!(preset, ?size, "DLSS NR in-process Vulkan 310.9.16");
        Ok(Self {
            device: r.device.clone(),
            timer: timing::Timer::new(&r.device),
            _files: files,
        })
    }
    pub fn frame(
        &mut self,
        images: &Mailbox,
        queue: &wgpu::Queue,
        size: [u32; 2],
        reset: bool,
        levels: [u8; 4],
    ) -> Result<()> {
        images.evaluate(queue, |cmd, planes| unsafe {
            nr::tune(levels.map(|v| f32::from(v) / 100.0));
            let slot = self.timer.as_mut().and_then(|t| t.begin(cmd));
            nr::record_live(cmd, planes, size, reset)?;
            if let (Some(t), Some(base)) = (&mut self.timer, slot) {
                t.end(cmd, base);
            }
            Ok(())
        })?;
        if let Some(t) = &self.timer {
            t.submitted(queue);
        }
        Ok(())
    }
}
impl Drop for Direct {
    fn drop(&mut self) {
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        match unsafe { nr::close() } {
            Ok(()) => BUSY.store(false, Ordering::Release),
            Err(error) => tracing::warn!(?error, "NGX shutdown failed"),
        }
    }
}
