//! Desktop file selection only. The existing transfer, Photo and feedback
//! owners still validate paths, preview imports and perform all file IO.
use sop_app::persistence::preferences::Lang;
use std::path::PathBuf;
use winit::{raw_window_handle::HasWindowHandle, window::Window};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Import,
    Export,
    Picture,
    Feedback,
}
impl Purpose {
    fn title(self, lang: Lang) -> &'static str {
        match (self, lang == Lang::Cs) {
            (Self::Import, true) => "Import uložené hry",
            (Self::Import, false) => "Import saved game",
            (Self::Export, true) => "Export uložené hry",
            (Self::Export, false) => "Export saved game",
            (Self::Picture, true) => "Uložit obrázek",
            (Self::Picture, false) => "Save picture",
            (Self::Feedback, true) => "Uložit zprávu ke zpětné vazbě",
            (Self::Feedback, false) => "Save Native feedback report",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Import => "",
            Self::Export => "streets-of-prague-save.json",
            Self::Picture => "streets-of-prague.png",
            Self::Feedback => "streets-of-prague-feedback.json",
        }
    }
}

pub fn select(window: &Window, lang: Lang, purpose: Purpose) -> Result<Option<PathBuf>, Error> {
    let owner = window.window_handle().map_err(|_| Error::InvalidOwner)?;
    #[cfg(windows)]
    {
        let winit::raw_window_handle::RawWindowHandle::Win32(handle) = owner.as_raw() else {
            return Err(Error::InvalidOwner);
        };
        // Called synchronously on the winit event thread with the owning
        // game window borrowed until the native dialog closes.
        unsafe { choose(handle.hwnd.get() as *mut _, lang, purpose) }
    }
    #[cfg(not(windows))]
    {
        let _ = owner;
        desktop::choose(lang, purpose)
    }
}

#[cfg(any(not(windows), test))]
#[path = "native_save_dialog/desktop.rs"]
mod desktop;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    #[cfg(not(windows))]
    Unavailable,
    InvalidOwner,
    InvalidSelection,
    Native(u32),
}

#[cfg(windows)]
fn selection(ok: bool, error: u32, file: &[u16]) -> Result<Option<PathBuf>, Error> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    if !ok {
        return if error == 0 {
            Ok(None)
        } else {
            Err(Error::Native(error))
        };
    }
    let end = file
        .iter()
        .position(|v| *v == 0)
        .ok_or(Error::InvalidSelection)?;
    let path = PathBuf::from(OsString::from_wide(&file[..end]));
    if !path.is_absolute() {
        return Err(Error::InvalidSelection);
    }
    Ok(Some(path))
}
#[cfg(windows)]
unsafe fn choose(
    owner: *mut std::ffi::c_void,
    lang: Lang,
    purpose: Purpose,
) -> Result<Option<PathBuf>, Error> {
    if owner.is_null() {
        return Err(Error::InvalidOwner);
    }
    {
        use windows_sys::Win32::UI::Controls::Dialogs::*;
        let mut file = vec![0u16; 32768];
        let picture = purpose == Purpose::Picture;
        let feedback = purpose == Purpose::Feedback;
        let name: Vec<_> = purpose.name().encode_utf16().collect();
        file[..name.len()].copy_from_slice(&name);
        let filter: Vec<_> = (if feedback {
            "Native feedback reports (*.json)\0*.json\0\0"
        } else if picture {
            "PNG pictures (*.png)\0*.png\0\0"
        } else {
            "JSON saved games (*.json)\0*.json\0\0"
        })
        .encode_utf16()
        .collect();
        let title: Vec<_> = purpose.title(lang).encode_utf16().chain([0]).collect();
        let extension: Vec<_> = (if picture { "png" } else { "json" })
            .encode_utf16()
            .chain([0])
            .collect();
        let mut options = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: owner,
            lpstrFilter: filter.as_ptr(),
            nFilterIndex: 1,
            lpstrFile: file.as_mut_ptr(),
            nMaxFile: file.len() as u32,
            lpstrTitle: title.as_ptr(),
            lpstrDefExt: extension.as_ptr(),
            Flags: OFN_EXPLORER | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_DONTADDTORECENT,
            ..Default::default()
        };
        // All buffers outlive this synchronous OS call. No hooks or templates.
        let ok = if purpose == Purpose::Import {
            options.Flags |= OFN_FILEMUSTEXIST | OFN_HIDEREADONLY;
            unsafe { GetOpenFileNameW(&mut options) }
        } else {
            unsafe { GetSaveFileNameW(&mut options) }
        } != 0;
        let error = if ok {
            0
        } else {
            unsafe { CommDlgExtendedError() }
        };
        selection(ok, error, &file)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    #[test]
    fn only_a_real_successful_absolute_selection_can_reach_transfer() {
        assert_eq!(selection(false, 0, &[]), Ok(None));
        assert_eq!(selection(false, 42, &[]), Err(Error::Native(42)));
        assert_eq!(selection(true, 0, &[65]), Err(Error::InvalidSelection));
        assert_eq!(selection(true, 0, &[65, 0]), Err(Error::InvalidSelection));
        let path: Vec<_> = "C:\\chosen & 1\\Praha-česká.json"
            .encode_utf16()
            .chain([0])
            .collect();
        assert_eq!(
            selection(true, 0, &path),
            Ok(Some(PathBuf::from("C:\\chosen & 1\\Praha-česká.json")))
        );
        // No real HWND/OS dialog is invoked by this CPU-only check.
        assert_eq!(
            unsafe { choose(std::ptr::null_mut(), Lang::En, Purpose::Import) },
            Err(Error::InvalidOwner)
        );
    }
}
