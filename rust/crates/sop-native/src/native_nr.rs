//! Experimental one-worker-per-surface Vulkan NR protocol. No DLL loads in the game.
use anyhow::{Context, Result, ensure};
use sop_render::dlss_nr::{Handles, Worker};
use std::{
    io::{BufRead, BufReader, Write},
    os::windows::{
        io::{AsRawHandle, RawHandle},
        process::CommandExt,
    },
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> RawHandle;
    fn DuplicateHandle(
        source: RawHandle,
        handle: RawHandle,
        dest: RawHandle,
        copy: *mut RawHandle,
        access: u32,
        inherit: i32,
        flags: u32,
    ) -> i32;
}
#[derive(Default)]
pub struct Bridge(Option<Process>);
struct Process {
    child: Child,
    replies: Receiver<String>,
    start: Instant,
    ready: bool,
}
impl Process {
    fn write(&mut self, request: &str) -> Result<()> {
        let pipe = self.child.stdin.as_mut().context("missing NR pipe")?;
        writeln!(pipe, "{request}")?;
        pipe.flush()?;
        Ok(())
    }
    fn expect(&self, expected: &str, timeout: Duration) -> Result<()> {
        let reply = self
            .replies
            .recv_timeout(timeout)
            .context("NR worker disconnected or timed out")?;
        ensure!(reply == expected, "unexpected NR response {reply}");
        Ok(())
    }
}
impl Worker for Bridge {
    fn start(&mut self, [w, h]: [u32; 2], handles: Handles) -> Result<()> {
        let dir = match std::env::var_os("SOP_NR_HOME") {
            Some(p) => PathBuf::from(p),
            None => std::env::current_exe()?
                .parent()
                .context("missing exe directory")?
                .join("nr-live"),
        };
        ensure!(dir.is_absolute(), "SOP_NR_HOME must be absolute");
        let driver = std::fs::read_to_string(dir.join("driver.txt"))
            .context("run nr-probe/prepare-live.ps1 first")?;
        let driver = std::path::Path::new(driver.trim());
        ensure!(
            driver.is_absolute() && driver.file_name() == Some(std::ffi::OsStr::new("_nvngx.dll")),
            "invalid NGX driver path"
        );
        let mut child = Command::new(dir.join("nvngx.dll"))
            .arg("--live")
            .arg(driver)
            .arg(&dir)
            .arg(w.to_string())
            .arg(h.to_string())
            .env("SOP_NR_DIRECT", "1")
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        let stdout = child.stdout.take().context("missing worker stdout")?;
        let (tx, replies) = mpsc::sync_channel(1);
        self.0 = Some(Process {
            child,
            replies,
            start: Instant::now(),
            ready: false,
        });
        std::thread::Builder::new()
            .name("nr-reply".into())
            .spawn(move || {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            })?;
        let process = self.0.as_mut().unwrap();
        use std::fmt::Write as _;
        let mut hello = format!("SOPNR2 {:032x}", u128::from_le_bytes(handles.uuid));
        for index in handles.indices {
            write!(hello, " {index}")?;
        }
        for handle in handles.objects {
            let mut remote = std::ptr::null_mut();
            // Only the child owns the duplicate. Do not inherit unrelated handles.
            if unsafe {
                DuplicateHandle(
                    GetCurrentProcess(),
                    handle.as_raw_handle(),
                    process.child.as_raw_handle(),
                    &mut remote,
                    0,
                    0,
                    2,
                )
            } == 0
            {
                return Err(std::io::Error::last_os_error().into());
            }
            write!(hello, " {}", remote as usize)?;
        }
        process.write(&hello)
    }
    fn ready(&mut self) -> Result<bool> {
        let p = self.0.as_mut().context("NR worker absent")?;
        if !p.ready {
            match p.replies.try_recv() {
                Ok(reply) => {
                    ensure!(reply == "ready SOPNR2", "unexpected NR response {reply}");
                    p.ready = true;
                }
                Err(mpsc::TryRecvError::Empty) if p.start.elapsed() < Duration::from_secs(45) => {
                    return Ok(false);
                }
                Err(mpsc::TryRecvError::Empty) => anyhow::bail!("NR initialization timed out"),
                Err(mpsc::TryRecvError::Disconnected) => {
                    anyhow::bail!("NR worker disconnected during initialization")
                }
            }
        }
        Ok(true)
    }
    fn frame(&mut self, reset: bool) -> Result<()> {
        let p = self.0.as_mut().context("NR worker absent")?;
        ensure!(p.ready);
        p.write(if reset { "reset" } else { "frame" })?;
        p.expect("queued", Duration::from_secs(if reset { 10 } else { 3 }))
    }
    fn stop(&mut self) {
        if let Some(mut process) = self.0.take() {
            drop(process.child.stdin.take());
            for _ in 0..50 {
                if let Ok(Some(_)) = process.child.try_wait() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let _ = process.child.kill();
            let _ = process.child.wait();
        }
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A paired pre-HUD screenshot, available only from the explicit QA capture path.
pub struct Picture {
    capture: std::sync::Arc<sop_render::dlss_nr::Capture>,
    charge: crate::native_capture_hdr::Charge,
}
impl Picture {
    pub fn arm<T>(
        r: &sop_render::Renderer,
        cache: &sop_world::streaming::Cache<T>,
        size: [u32; 2],
    ) -> Result<Self> {
        let bytes = usize::try_from(sop_render::dlss_nr::Capture::bytes(size))?;
        let charge = crate::native_capture_hdr::Charge::reserve(cache, bytes)?;
        let capture = r.capture_nr_next(size)?;
        Ok(Self { capture, charge })
    }
    pub fn write(
        &self,
        r: &sop_render::Renderer,
        path: &std::path::Path,
    ) -> Result<serde_json::Value> {
        ensure!(
            self.capture.recorded(),
            "no processed NR image in requested capture"
        );
        let hold = self.charge.hold(&r.queue);
        let slice = self.capture.buffer.slice(..);
        let (send, recv) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            hold.mapped(result.is_ok());
            let _ = send.send(result);
        });
        r.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(10)),
        })?;
        recv.recv_timeout(Duration::from_secs(2))??;
        let pixels = slice.get_mapped_range()?;
        let summary = serde_json::to_value(self.capture.summarize(&pixels)?)?;
        let [w, h] = self.capture.size();
        for (plane, suffix) in [(0, "nr-input.png"), (3, "nr-output.png")] {
            let file = std::fs::File::create(path.with_extension(suffix))?;
            let mut png = png::Encoder::new(std::io::BufWriter::new(file), w, h);
            png.set_color(png::ColorType::Rgba);
            let mut writer = png.write_header()?;
            let mut out = writer.stream_writer()?;
            for row in self.capture.rows(&pixels, plane) {
                out.write_all(row)?;
            }
            out.finish()?;
            writer.finish()?;
        }
        drop(pixels);
        self.capture.buffer.unmap();
        Ok(summary)
    }
}
