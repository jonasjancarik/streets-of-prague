//! Explicit Windows Save As selection only. No file writes or game mutation.
use sop_app::persistence::preferences::Lang;
use std::{ffi::c_void, path::PathBuf};
#[derive(Debug, PartialEq, Eq)]
pub enum Selection {
    Cancelled,
    File(PathBuf),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    #[cfg(not(windows))]
    Unavailable,
    InvalidOwner,
    InvalidSelection,
    Native(u32),
}

#[cfg(windows)]
fn selection(ok: bool, error: u32, file: &[u16]) -> Result<Selection, Error> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    if !ok {
        return if error == 0 {
            Ok(Selection::Cancelled)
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
    Ok(Selection::File(path))
}
/// # Safety
/// `owner` must be the actual live game HWND on its owning event thread. The
/// host pauses/clears gameplay input before opening and handles the real focus
/// and audio-clock transitions. Never pass an invented/stale handle.
pub unsafe fn save_as(owner: *mut c_void, lang: Lang) -> Result<Selection, Error> {
    unsafe { choose(owner, lang, false, false) }
}
/// # Safety
/// Same live HWND/event-thread ownership contract as save_as. No file writes.
pub unsafe fn save_picture_as(owner: *mut c_void, lang: Lang) -> Result<Selection, Error> {
    unsafe { choose(owner, lang, true, false) }
}
/// # Safety
/// Same live HWND/event-thread ownership as save_as. No file writes.
pub unsafe fn save_feedback_as(owner:*mut c_void,lang:Lang)->Result<Selection,Error>{unsafe{choose(owner,lang,false,true)}}
unsafe fn choose(owner: *mut c_void, lang: Lang, picture: bool, feedback:bool) -> Result<Selection, Error> {
    if owner.is_null() {
        return Err(Error::InvalidOwner);
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Controls::Dialogs::*;
        let mut file = vec![0u16; 32768];
        let name: Vec<_> = (if feedback { "streets-of-prague-feedback.json" } else if picture {
            "streets-of-prague.png"
        } else {
            "streets-of-prague-save.json"
        })
        .encode_utf16()
        .collect();
        file[..name.len()].copy_from_slice(&name);
        let filter: Vec<_> = (if feedback { "Native feedback reports (*.json)\0*.json\0\0" } else if picture {
            "PNG pictures (*.png)\0*.png\0\0"
        } else {
            "JSON saved games (*.json)\0*.json\0\0"
        })
        .encode_utf16()
        .collect();
        let title: Vec<_> = (if feedback {if lang==Lang::Cs{"Uložit zprávu ke zpětné vazbě"}else{"Save Native feedback report"}} else if lang == Lang::Cs {
            if picture {
                "Uložit obrázek"
            } else {
                "Export uložené hry"
            }
        } else {
            if picture {
                "Save picture"
            } else {
                "Export saved game"
            }
        })
        .encode_utf16()
        .chain([0])
        .collect();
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
        let ok = unsafe { GetSaveFileNameW(&mut options) } != 0;
        let error = if ok {
            0
        } else {
            unsafe { CommDlgExtendedError() }
        };
        selection(ok, error, &file)
    }
    #[cfg(not(windows))]
    {
        let _ = (lang, picture, feedback);
        Err(Error::Unavailable)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    #[test]
    fn only_a_real_successful_absolute_selection_can_reach_export() {
        assert_eq!(selection(false, 0, &[]), Ok(Selection::Cancelled));
        assert_eq!(selection(false, 42, &[]), Err(Error::Native(42)));
        assert_eq!(selection(true, 0, &[65]), Err(Error::InvalidSelection));
        assert_eq!(selection(true, 0, &[65, 0]), Err(Error::InvalidSelection));
        let path: Vec<_> = "C:\\chosen & 1\\Praha-česká.json"
            .encode_utf16()
            .chain([0])
            .collect();
        assert_eq!(
            selection(true, 0, &path),
            Ok(Selection::File(PathBuf::from(
                "C:\\chosen & 1\\Praha-česká.json"
            )))
        );
        // No real HWND/OS dialog is invoked by this CPU-only check.
        assert_eq!(
            unsafe { save_as(std::ptr::null_mut(), Lang::En) },
            Err(Error::InvalidOwner)
        );
    }
}
