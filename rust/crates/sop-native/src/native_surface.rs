//! Overlap the DX12 FIFO waitable-object wait with preparation of the next
//! frame. The event thread remains the only submitter and presenter. No
//! simulation state, queue or device handle crosses the worker channel.
use anyhow::{Context, Result, ensure};
use std::sync::{Arc, mpsc};
use std::time::Instant;
use wgpu::CurrentSurfaceTexture as Texture;

struct Ahead<T> {
    wake: Option<mpsc::SyncSender<()>>,
    result: mpsc::Receiver<T>,
    thread: Option<std::thread::JoinHandle<()>>,
    pending: bool,
}

impl<T> Ahead<T> {
    fn new(mut acquire: impl FnMut() -> T + Send + 'static) -> std::io::Result<Self>
    where T: Send + 'static {
        let (wake, requests) = mpsc::sync_channel(1);
        let (done, result) = mpsc::sync_channel(1);
        let thread = std::thread::Builder::new().name("sop-fifo".into()).spawn(move || {
            while requests.recv().is_ok() {
                if done.send(acquire()).is_err() { break; }
            }
        })?;
        Ok(Self { wake: Some(wake), result, thread: Some(thread), pending: false })
    }

    fn start(&mut self) -> Result<()> {
        ensure!(!self.pending, "second outstanding FIFO acquisition");
        self.wake.as_ref().context("FIFO stopped")?.try_send(())
            .context("FIFO acquisition worker unavailable")?;
        self.pending = true;
        Ok(())
    }

    fn take(&mut self) -> Result<Option<T>> {
        if !std::mem::take(&mut self.pending) { return Ok(None); }
        self.result.recv().map(Some).context("FIFO acquisition worker exited")
    }
}

impl<T> Drop for Ahead<T> {
    fn drop(&mut self) {
        self.wake.take();
        // One result fits even during shutdown. Join before releasing the
        // owner's Surface so the window is always released on the host.
        if self.thread.take().is_some_and(|t| t.join().is_err()) {
            tracing::error!("FIFO acquisition worker panicked");
        }
    }
}

pub(super) struct Surface {
    // Drop order matters. Release any outstanding texture before the Surface.
    ahead: Option<Ahead<(Texture, f64)>>,
    fault: Option<Texture>,
    raw: Option<Arc<wgpu::Surface<'static>>>,
}

impl Surface {
    pub fn headless() -> Self {
        Self { raw: None, ahead: None, fault: None }
    }
    pub fn new(raw: wgpu::Surface<'static>, backend: wgpu::Backend, mode: wgpu::PresentMode, dx_wait: bool) -> Result<Self> {
        let raw = Arc::new(raw);
        let ahead = if dx_wait && backend == wgpu::Backend::Dx12 && mode == wgpu::PresentMode::Fifo {
            let surface = Arc::clone(&raw);
            Some(Ahead::new(move || {
                let began = Instant::now();
                let frame = surface.get_current_texture();
                (frame, began.elapsed().as_secs_f64()*1000.)
            })?)
        } else { None };
        Ok(Self { raw: Some(raw), ahead, fault: None })
    }

    pub fn presented(&mut self) -> Result<()> {
        if let Some(worker) = &mut self.ahead { worker.start()?; }
        Ok(())
    }

    fn take(&mut self) -> Result<Option<(Texture, f64)>> {
        match &mut self.ahead {
            Some(worker) => worker.take(),
            None => Ok(None),
        }
    }

    // The next scene draw owns surface recovery, even when a loading
    // page consumes the outstanding FIFO acquisition first.
    pub fn acquire_loading(&mut self) -> Result<Option<wgpu::SurfaceTexture>> {
        if self.fault.is_some() {
            return Ok(None);
        }
        match self.acquire()?.0 {
            Texture::Success(frame) | Texture::Suboptimal(frame) => Ok(Some(frame)),
            Texture::Timeout | Texture::Occluded => Ok(None),
            fault => {
                self.fault = Some(fault);
                Ok(None)
            }
        }
    }

    pub fn acquire(&mut self) -> Result<(Texture, Option<f64>)> {
        if let Some(fault) = self.fault.take() { return Ok((fault,None)); }
        if let Some((frame, ms)) = self.take()? { return Ok((frame, Some(ms))); }
        let raw = self.raw.as_ref().context("frame requested on a headless viewport")?;
        Ok((raw.get_current_texture(), None))
    }

    pub fn configure(&mut self, device: &wgpu::Device, config: &wgpu::SurfaceConfiguration) -> Result<()> {
        // wgpu forbids configure with an outstanding swapchain image.
        // Preserve real failures for the ordinary loss/validation handlers.
        if let Some((fault @ (Texture::Lost | Texture::Validation), _)) = self.take()? {
            self.fault = Some(fault);
        }
        if let Some(raw) = &self.raw { raw.configure(device, config); }
        Ok(())
    }

    pub fn retire(&mut self) {
        if let Err(error) = self.take() {
            tracing::error!(%error, "FIFO retirement failed");
        }
        self.ahead.take();
    }
}

/// An actual submitted pose upload can complete without another draw.
/// Poll for its ACK between interactive frames. If the GPU remains busy
/// through the next physics interval, pump the normal game anyway. The host
/// keeps its original elapsed clock and can always redraw on an external event.
pub(super) fn poll_before_redraw(elapsed: std::time::Duration, submitted: bool, lost: bool) -> bool {
    submitted && !lost && elapsed < std::time::Duration::from_secs_f64(1. / 60.)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn callback_wait_never_starves_a_tick_or_device_recovery() {
        use std::time::Duration;
        let interval = Duration::from_secs_f64(1. / 60.);
        assert!(poll_before_redraw(Duration::ZERO, true, false));
        assert!(poll_before_redraw(interval - Duration::from_nanos(1), true, false));
        assert!(!poll_before_redraw(interval, true, false));
        assert!(!poll_before_redraw(Duration::from_secs(2), true, false));
        assert!(!poll_before_redraw(Duration::ZERO, false, false));
        assert!(!poll_before_redraw(Duration::ZERO, true, true));
    }

    #[test]
    fn one_real_wait_overlaps_host_work_and_never_queues_an_extra_frame() {
        let (began, observe) = mpsc::sync_channel(0);
        let (release, wait) = mpsc::sync_channel(0);
        let mut next = Ahead::new(move || {
            began.send(()).unwrap();
            wait.recv().unwrap()
        }).unwrap();
        assert_eq!(next.take().unwrap(), None);
        for sequence in 1..=4 {
            next.start().unwrap();
            observe.recv().unwrap();
            assert!(next.start().is_err());
            release.send(sequence).unwrap();
            assert_eq!(next.take().unwrap(), Some(sequence));
            assert_eq!(next.take().unwrap(), None);
        }
    }

    #[test]
    fn resize_and_shutdown_release_each_unpresented_image_once() {
        struct Image(Arc<AtomicUsize>);
        impl Drop for Image {
            fn drop(&mut self) { self.0.fetch_add(1, Ordering::SeqCst); }
        }
        let count = Arc::new(AtomicUsize::new(0));
        let capture = Arc::clone(&count);
        let mut next = Ahead::new(move || Image(Arc::clone(&capture))).unwrap();
        next.start().unwrap();
        drop(next.take().unwrap().unwrap());
        assert_eq!(count.load(Ordering::SeqCst), 1);
        next.start().unwrap();
        drop(next);
        assert_eq!(count.load(Ordering::SeqCst), 2);
        assert_eq!(Arc::strong_count(&count), 1);
    }
}
