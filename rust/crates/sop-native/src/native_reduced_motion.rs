//! Platform reduce-motion request for Source "Use device setting" (the browser's
//! prefers-reduced-motion). On Windows, browsers derive that media feature from
//! the "Show animations in Windows" setting (SPI_GETCLIENTAREAANIMATION); this
//! reads the same value. No other platform setting is read yet: None keeps the
//! Source no-preference behavior and is reported explicitly in the panel.

/// Some(true) when the user asked the OS for less motion. One cheap system
/// call, made at startup, on window focus and when the camera panel opens.
#[cfg(windows)]
pub fn read() -> Option<bool> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut animate: i32 = 1;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL into the provided
    // pointer, which is a live local i32; no profile update is requested.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&raw mut animate).cast(),
            0,
        )
    };
    (ok != 0).then_some(animate == 0)
}
#[cfg(not(windows))]
pub fn read() -> Option<bool> {
    None
}
