//! The first preferred display language supplies the same fallback as
//! navigator.language. Preference and launch precedence live in sop-app.
#[cfg(windows)]
pub(super) fn display_language() -> String {
    use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
    let mut name = [0u16; 85];
    // SAFETY: the default sort identifier is zero, so the language id is
    // also the LCID. The buffer length is in UTF-16 units including the NUL.
    let len = unsafe {
        LCIDToLocaleName(
            u32::from(GetUserDefaultUILanguage()),
            name.as_mut_ptr(),
            name.len() as i32,
            0,
        )
    };
    if len > 1 {
        return String::from_utf16_lossy(&name[..len as usize - 1]);
    }
    "en".into()
}

#[cfg(target_os = "macos")]
pub(super) fn display_language() -> String {
    objc2_foundation::NSLocale::preferredLanguages()
        .firstObject()
        .map_or_else(|| "en".into(), |language| language.to_string())
}

#[cfg(not(any(windows, target_os = "macos")))]
pub(super) fn display_language() -> String {
    first_language(|key| std::env::var(key).ok())
}

#[cfg(any(test, not(any(windows, target_os = "macos"))))]
fn first_language(get: impl Fn(&str) -> Option<String>) -> String {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|key| get(key).filter(|s| !s.is_empty()));
    if matches!(locale.as_deref(), Some("C" | "POSIX")) {
        return "en".into();
    }
    if let Some(list) = get("LANGUAGE")
        && let Some(language) = list.split(':').find(|s| !s.is_empty())
    {
        return language.into();
    }
    locale.unwrap_or_else(|| "en".into())
}

#[test]
fn message_language_precedence() {
    let pick = |entries: &[(&str, &str)]| {
        first_language(|key| {
            entries
                .iter()
                .find_map(|&(k, v)| (key == k).then(|| v.to_string()))
        })
    };
    assert_eq!(pick(&[]), "en");
    assert_eq!(
        pick(&[("LANG", "en_GB"), ("LC_MESSAGES", "cs_CZ.UTF-8")]),
        "cs_CZ.UTF-8"
    );
    assert_eq!(pick(&[("LANGUAGE", ":cs:en"), ("LANG", "en_GB")]), "cs");
    assert_eq!(pick(&[("LC_ALL", "C"), ("LANGUAGE", "cs")]), "en");
}
