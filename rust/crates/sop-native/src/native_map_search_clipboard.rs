//! Only explicit Ctrl+V while Native place search is focused. No monitoring.
use anyhow::Result;
#[cfg(any(windows, test))]
use anyhow::ensure;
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
    anyhow::bail!("native clipboard paste unavailable on this platform")
}
#[cfg(any(windows, test))]
fn decode(text: &[u16]) -> Result<String> {
    ensure!(
        text.len() <= crate::native_map_search::QUERY_LIMIT,
        "clipboard UTF16 limit"
    );
    let value = String::from_utf16(text)?;
    ensure!(
        value.len() <= crate::native_map_search::QUERY_LIMIT
            && !value.chars().any(char::is_control),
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
