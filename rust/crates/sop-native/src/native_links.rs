//! Only explicit player actions open the fixed public attribution destinations.
//! Never invoke a shell or interpolate a save, map label or user-provided URL.
use sop_app::credits::Destination;
#[derive(Default)]
pub struct State {
    last: Option<std::time::Instant>,
    opened: Option<Destination>,
    failed: bool,
    #[cfg(not(windows))]
    child: Option<std::process::Child>,
}
impl State {
    pub fn open(&mut self, destination: Destination) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.last
                .is_none_or(|last| last.elapsed() >= std::time::Duration::from_secs(1)),
            "wait before opening another link"
        );
        self.last = Some(std::time::Instant::now());
        let result = self.launch(destination.url());
        self.failed = result.is_err();
        if result.is_ok() {
            self.opened = Some(destination);
        }
        result
    }
    #[cfg(windows)]
    fn launch(&mut self, url: &str) -> anyhow::Result<()> {
        let url: Vec<u16> = url.encode_utf16().chain(Some(0)).collect();
        // SAFETY: all pointer arguments are either null or the live, terminated
        // UTF-16 encoding of a fixed HTTPS destination above. ShellExecute
        // requests the user's normal browser and retains no borrowed pointer.
        let result = unsafe {
            windows_sys::Win32::UI::Shell::ShellExecuteW(
                std::ptr::null_mut(),
                std::ptr::null(),
                url.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            )
        };
        anyhow::ensure!(
            (result as isize) > 32,
            "the system could not open the browser"
        );
        Ok(())
    }
    #[cfg(not(windows))]
    fn launch(&mut self, url: &str) -> anyhow::Result<()> {
        if let Some(child) = &mut self.child {
            anyhow::ensure!(
                child.try_wait()?.is_some(),
                "a browser launch is still pending"
            );
        }
        #[cfg(target_os = "macos")]
        let command = "open";
        #[cfg(not(target_os = "macos"))]
        let command = "xdg-open";
        self.child = Some(
            std::process::Command::new(command)
                .arg(url)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()?,
        );
        Ok(())
    }
    pub fn poll(&mut self) -> Option<bool> {
        #[cfg(not(windows))]
        if let Some(child) = &mut self.child {
            match child.try_wait() {
                Ok(Some(status)) => {
                    self.failed = !status.success();
                    self.child = None;
                    return Some(!self.failed);
                }
                Err(_) => {
                    self.failed = true;
                    return Some(false);
                }
                Ok(None) => {}
            }
        }
        None
    }
    pub fn last_destination(&self)->Option<Destination>{self.opened}
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"last_opened":self.opened,"launch_failed":self.failed,
            "destination":self.opened.map(Destination::url),"page_availability_qualified":false})
    }
}
