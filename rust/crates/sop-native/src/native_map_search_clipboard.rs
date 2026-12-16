//! Only explicit paste while Native place search is focused. No monitoring.
use crate::native_map_search::QUERY_LIMIT;
use anyhow::{Result, ensure};
#[cfg(windows)]
pub fn read() -> Result<String> {
    use windows_sys::Win32::{
        Foundation::HGLOBAL,
        System::{
            DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard},
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
        },
    };
    // Win32 CF_UNICODETEXT (the same13 constant in windows-sys System::Ole).
    const UNICODE_TEXT: u32 = 13;
    struct Clipboard;
    impl Drop for Clipboard {
        fn drop(&mut self) {
            unsafe {
                CloseClipboard();
            }
        }
    }
    struct Lock(HGLOBAL);
    impl Drop for Lock {
        fn drop(&mut self) {
            unsafe {
                GlobalUnlock(self.0);
            }
        }
    }
    // SAFETY: the OS clipboard is opened only for this synchronous explicit read.
    // Its object remains borrowed/locked through decoding; both guards close on Err.
    unsafe {
        ensure!(
            OpenClipboard(std::ptr::null_mut()) != 0,
            "clipboard unavailable"
        );
        let _clipboard = Clipboard;
        let handle = GetClipboardData(UNICODE_TEXT);
        ensure!(!handle.is_null(), "clipboard has no Unicode text");
        let bytes = GlobalSize(handle);
        ensure!(bytes >= 2, "clipboard text allocation absent");
        let pointer = GlobalLock(handle);
        ensure!(!pointer.is_null(), "clipboard text lock refused");
        let _lock = Lock(handle);
        let units = (bytes / 2).min(crate::native_map_search::QUERY_LIMIT + 1);
        let text = std::slice::from_raw_parts(pointer.cast::<u16>(), units);
        let end = text
            .iter()
            .position(|&n| n == 0)
            .ok_or_else(|| anyhow::anyhow!("clipboard text exceeds search limit"))?;
        decode(&text[..end])
    }
}
#[cfg(not(windows))]
pub fn read() -> Result<String> {
    desktop::read()
}

#[cfg(any(not(windows), test))]
mod desktop {
    use super::*;
    type Helper = (&'static str, &'static [&'static str]);

    fn helper(os: &str, wayland: bool, x11: bool) -> Option<Helper> {
        match os {
            "macos" => Some(("/usr/bin/pbpaste", &["-Prefer", "txt"])),
            "linux" if wayland => Some(("/usr/bin/wl-paste", &["--no-newline", "--type", "text"])),
            "linux" if x11 => Some((
                "/usr/bin/xclip",
                &["-selection", "clipboard", "-out", "-target", "UTF8_STRING"],
            )),
            _ => None,
        }
    }

    fn text(raw: &[u8]) -> Result<String> {
        ensure!(
            raw.len() <= QUERY_LIMIT,
            "clipboard text exceeds search limit"
        );
        let value = std::str::from_utf8(raw)?;
        ensure!(
            !value.chars().any(char::is_control),
            "clipboard text contains controls"
        );
        Ok(value.to_owned())
    }

    pub(super) fn read() -> Result<String> {
        use std::{
            io::Read,
            process::{Command, Stdio},
            time::{Duration, Instant},
        };
        let present = |name| std::env::var_os(name).is_some_and(|s| !s.is_empty());
        let (program, args) = helper(
            std::env::consts::OS,
            present("WAYLAND_DISPLAY"),
            present("DISPLAY"),
        )
        .ok_or_else(|| anyhow::anyhow!("no supported clipboard session"))?;
        // Fixed helper and arguments. Only the bounded response enters the
        // search UI. A blocked owner or full pipe expires on this worker.
        let mut command = Command::new(program);
        if cfg!(target_os = "macos") {
            command.env("LC_ALL", "en_US.UTF-8");
        }
        let mut child = command
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?;
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    ensure!(status.success(), "clipboard unavailable");
                    break;
                }
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(10))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    anyhow::bail!("clipboard unavailable")
                }
            }
        }
        let mut raw = Vec::with_capacity(QUERY_LIMIT + 1);
        child
            .stdout
            .take()
            .ok_or_else(|| anyhow::anyhow!("clipboard output unavailable"))?
            .take((QUERY_LIMIT + 1) as u64)
            .read_to_end(&mut raw)?;
        text(&raw)
    }

    #[test]
    fn paste_uses_only_the_current_desktop_and_bounded_plain_text() {
        // Type-check the worker on Windows too. No test reads a clipboard.
        let _: fn() -> Result<String> = read;
        assert_eq!(helper("linux", true, true).unwrap().0, "/usr/bin/wl-paste");
        assert_eq!(helper("linux", false, true).unwrap().0, "/usr/bin/xclip");
        assert_eq!(helper("macos", false, false).unwrap().0, "/usr/bin/pbpaste");
        assert!(helper("linux", false, false).is_none());
        assert_eq!(text("Újezd".as_bytes()).unwrap(), "Újezd");
        assert!(text(&[b'a'; QUERY_LIMIT]).is_ok());
        for raw in [&[b'a'; QUERY_LIMIT + 1][..], b"bad\n", b"bad\0", b"\xff"] {
            assert!(text(raw).is_err());
        }
    }
}
#[cfg(any(windows, test))]
fn decode(text: &[u16]) -> Result<String> {
    ensure!(text.len() <= QUERY_LIMIT, "clipboard UTF16 limit");
    let value = String::from_utf16(text)?;
    ensure!(
        value.len() <= QUERY_LIMIT && !value.chars().any(char::is_control),
        "clipboard text bound/controls"
    );
    Ok(value)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipboard_decoder_preserves_unicode_and_refuses_invalid_or_oversize() {
        let value = "https://mapy.com/?x=14.4206&y=50.0873";
        assert_eq!(
            decode(&value.encode_utf16().collect::<Vec<_>>()).unwrap(),
            value
        );
        assert_eq!(
            decode(&"Národní".encode_utf16().collect::<Vec<_>>()).unwrap(),
            "Národní"
        );
        assert!(decode(&[0xd800]).is_err());
        assert!(decode(&vec![65; crate::native_map_search::QUERY_LIMIT + 1]).is_err());
        assert!(decode(&"ř".repeat(200).encode_utf16().collect::<Vec<_>>()).is_err());
        assert!(decode(&[10]).is_err());
    }
}
