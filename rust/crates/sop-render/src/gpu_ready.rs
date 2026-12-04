//! Cold resource acknowledgement. No simulation clock or CPU image fallback.
use crate::device_loss::DeviceLossState;
use anyhow::Result;
use std::{sync::Arc, time::Duration};

pub(crate) async fn wait(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    submission: wgpu::SubmissionIndex,
    loss: &DeviceLossState,
    owner: &Arc<()>,
    timeout: Duration,
    label: &str,
) -> Result<()> {
    loss.poll_and_check(device, owner)?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        use anyhow::Context;
        let _ = queue;
        device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(timeout),
            })
            .with_context(|| label.to_owned())?;
    }
    #[cfg(target_arch = "wasm32")]
    {
        use std::sync::atomic::{AtomicBool, Ordering};
        let _ = submission;
        let done = Arc::new(AtomicBool::new(false));
        let signal = Arc::clone(&done);
        queue.on_submitted_work_done(move || signal.store(true, Ordering::Release));
        let started = web_time::Instant::now();
        let window =
            web_sys::window().ok_or_else(|| anyhow::anyhow!("{label}: browser Window absent"))?;
        loop {
            // GLES callbacks need polling; WebGPU needs the event loop to run.
            // A rejected WebGPU completion promise also calls its callback, so
            // the actual device-loss owner remains mandatory before publication.
            loss.poll_and_check(device, owner)?;
            if done.load(Ordering::Acquire) {
                break;
            }
            anyhow::ensure!(
                started.elapsed() < timeout,
                "{label}: GPU acknowledgement deadline"
            );
            let tick = js_sys::Promise::new(&mut |resolve, reject| {
                if let Err(error) =
                    window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 4)
                {
                    let _ = reject.call1(&error, &error);
                }
            });
            wasm_bindgen_futures::JsFuture::from(tick)
                .await
                .map_err(|error| anyhow::anyhow!("{label}: browser readiness timer: {error:?}"))?;
        }
    }
    loss.poll_and_check(device, owner)
}
