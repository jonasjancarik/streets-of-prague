//! Platform reduce-motion request for Source "Use device setting" (the browser's
//! prefers-reduced-motion). On Windows, browsers derive that media feature from
//! the "Show animations in Windows" setting (SPI_GETCLIENTAREAANIMATION); this
//! reads the same value. AppKit and Linux settings queries run off the game
//! thread. Unknown settings stay distinct from explicit animation preferences.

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
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut animate).cast(), 0)
    };
    (ok != 0).then_some(animate == 0)
}
#[derive(Default)]
pub struct Preference {
    pub value: Option<bool>,
    #[cfg(any(not(windows), test))]
    pending: Option<std::sync::mpsc::Receiver<Option<bool>>>,
    #[cfg(any(not(windows), test))]
    again: bool,
}

impl Preference {
    pub fn start(runtime: &tokio::runtime::Runtime) -> Self {
        let mut state = Self::default();
        state.refresh(runtime);
        state
    }

    #[cfg(windows)]
    pub fn refresh(&mut self, _: &tokio::runtime::Runtime) {
        self.value = read();
    }

    #[cfg(not(windows))]
    pub fn refresh(&mut self, runtime: &tokio::runtime::Runtime) {
        self.queue(runtime);
    }

    #[cfg(any(not(windows), test))]
    fn queue(&mut self, runtime: &tokio::runtime::Runtime) {
        if self.pending.is_some() {
            self.again = true;
            return;
        }
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        self.pending = Some(rx);
        runtime.spawn_blocking(move || {
            let _ = tx.send(desktop::read());
        });
    }

    #[cfg(any(not(windows), test))]
    pub fn poll(&mut self, runtime: &tokio::runtime::Runtime) {
        let Some(rx) = &self.pending else { return };
        let result = match rx.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            other => other.unwrap_or(None),
        };
        self.pending = None;
        if std::mem::take(&mut self.again) {
            self.queue(runtime);
        } else {
            self.value = result;
        }
    }
}

#[cfg(any(not(windows), test))]
mod desktop {
    #[derive(Clone, Copy)]
    enum Setting {
        ReduceMotion,
        EnableAnimations,
        Portal,
        LegacyPortal,
        AnimationDuration,
    }
    impl Setting {
        fn parse(self, bytes: &[u8]) -> Option<bool> {
            if matches!(self, Self::AnimationDuration) {
                // Same test as KDE xdg-desktop-portal-kde SettingsPortal
                // readReducedMotion. An absent key gives no device signal.
                let value = std::str::from_utf8(bytes.trim_ascii()).ok()?.parse::<f64>().ok()?;
                return (value.is_finite() && value >= 0.).then_some(value == 0.);
            }
            if matches!(self, Self::LegacyPortal) {
                return match bytes.trim_ascii() {
                    b"(<<uint32 1>>,)" => Some(true),
                    b"(<<uint32 0>>,)" => Some(false),
                    _ => None,
                };
            }
            if matches!(self, Self::Portal) {
                // Settings.ReadOne returns a single variant, not the nested
                // variant returned by the deprecated Settings.Read method.
                return match bytes.trim_ascii() {
                    b"(<uint32 1>,)" => Some(true),
                    b"(<uint32 0>,)" => Some(false),
                    _ => None,
                };
            }
            let on = match bytes.trim_ascii() {
                b"true" => true,
                b"false" => false,
                _ => return None,
            };
            Some(match self {
                Self::ReduceMotion => on,
                Self::Portal | Self::LegacyPortal | Self::AnimationDuration => unreachable!(),
                Self::EnableAnimations => !on,
            })
        }
    }

    use std::time::{Duration, Instant};

    fn linux(
        desktop: Option<&str>,
        mut query: impl FnMut(&str, &[&str], Setting) -> Option<bool>,
    ) -> Option<bool> {
        if desktop.is_some_and(|s| s.split(':').any(|n| n.eq_ignore_ascii_case("GNOME")))
            && let Some(value) = query(
                "/usr/bin/gsettings",
                &["get", "org.gnome.desktop.interface", "enable-animations"],
                Setting::EnableAnimations,
            )
        {
            return Some(value);
        }
        // Prefer the desktop portal. A late reply cannot extend the
        // shared two-second deadline or accumulate child processes.
        let mut portal = |method, setting| query(
            "/usr/bin/gdbus",
            &[
                "call", "--session", "--timeout", "1",
                "--dest", "org.freedesktop.portal.Desktop",
                "--object-path", "/org/freedesktop/portal/desktop",
                "--method", method, "org.freedesktop.appearance", "reduced-motion",
            ],
            setting,
        );
        if let Some(value) = portal("org.freedesktop.portal.Settings.ReadOne", Setting::Portal)
            .or_else(|| portal("org.freedesktop.portal.Settings.Read", Setting::LegacyPortal))
        {
            return Some(value);
        }
        if desktop.is_some_and(|s| s.split(':').any(|n| n.eq_ignore_ascii_case("KDE"))) {
            for program in ["/usr/bin/kreadconfig6", "/usr/bin/kreadconfig5"] {
                if let Some(value) = query(program, &[
                    "--file", "kdeglobals", "--group", "KDE", "--key", "AnimationDurationFactor",
                ], Setting::AnimationDuration) {
                    return Some(value);
                }
            }
        }
        None
    }

    pub(super) fn read() -> Option<bool> {
        let deadline = Instant::now() + Duration::from_secs(2);
        if cfg!(target_os = "macos") {
            query(
                deadline,
                "/usr/bin/osascript",
                &[
                    "-l",
                    "JavaScript",
                    "-e",
                    "ObjC.import('AppKit'); String($.NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion)",
                ],
                Setting::ReduceMotion,
            )
        } else if cfg!(target_os = "linux") {
            linux(
                std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref(),
                |program, args, setting| query(deadline, program, args, setting),
            )
        } else {
            None
        }
    }

    fn query(deadline: Instant, program: &str, args: &[&str], setting: Setting) -> Option<bool> {
        use std::{
            io::Read,
            process::{Command, Stdio},
        };
        if Instant::now() >= deadline {
            return None;
        }
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break,
                Ok(Some(_)) => return None,
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(20))
                }
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
            }
        }
        let mut bytes = Vec::new();
        child.stdout.take()?.take(17).read_to_end(&mut bytes).ok()?;
        if bytes.len() > 16 {
            return None;
        }
        setting.parse(&bytes)
    }

    #[test]
    fn desktop_request_uses_portal_without_guessing_an_unrelated_gnome_preference() {
        for desktop in [None, Some("KDE"), Some("sway:wlroots"), Some("XFCE")] {
            for value in [true, false] {
                let result = linux(desktop, |program, args, setting| {
                    assert_eq!(program, "/usr/bin/gdbus");
                    assert!(args.ends_with(&[
                        "org.freedesktop.portal.Settings.ReadOne",
                        "org.freedesktop.appearance",
                        "reduced-motion"
                    ]));
                    setting.parse(if value {
                        b"(<uint32 1>,)\n"
                    } else {
                        b"(<uint32 0>,)\n"
                    })
                });
                assert_eq!(result, Some(value));
            }
        }
        for malformed in [
            "true",
            "1",
            "(<uint32 11>,)",
            "(<<uint32 1>>,)",
            "(<uint32 1>,)junk",
        ] {
            assert_eq!(Setting::Portal.parse(malformed.as_bytes()), None);
        }
        let desktop = Some("ubuntu:gnome");
        assert_eq!(
            linux(desktop, |p, _, s| {
                assert_eq!(p, "/usr/bin/gsettings");
                s.parse(b"true")
            }),
            Some(false)
        );
        assert_eq!(
            linux(desktop, |_, _, s| s.parse(b"(<uint32 1>,)")),
            Some(true)
        );
        assert_eq!(linux(desktop, |_, _, _| None), None);
    }

    #[test]
    fn legacy_variant_and_kde_fallback_require_an_explicit_setting() {
        for (text, expected) in [(b"(<<uint32 1>>,)\n".as_slice(), true), (b"(<<uint32 0>>,)", false)] {
            let result = linux(Some("KDE"), |p, args, parser| {
                assert_eq!(p, "/usr/bin/gdbus");
                if args.contains(&"org.freedesktop.portal.Settings.ReadOne") { None }
                else { parser.parse(text) }
            });
            assert_eq!(result, Some(expected));
        }
        for (text, expected) in [("0.0", Some(true)), ("0.5", Some(false)), ("", None),
            ("NaN", None), ("inf", None), ("-1", None), ("0 extra", None)] {
            assert_eq!(linux(Some("plasma:kde"), |p, args, parser| {
                if p != "/usr/bin/kreadconfig5" { return None; }
                assert!(args.ends_with(&["--key", "AnimationDurationFactor"]));
                parser.parse(text.as_bytes())
            }), expected);
        }
        assert_eq!(linux(Some("sway"), |p, _, _| {
            assert_eq!(p, "/usr/bin/gdbus");
            None
        }), None);
    }

    #[cfg(windows)]
    #[test]
    fn concurrent_focus_and_panel_requests_discard_stale_results() {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let mut state = super::Preference {
            value: Some(true),
            pending: Some(rx),
            again: false,
        };
        state.queue(&runtime);
        state.queue(&runtime);
        state.poll(&runtime);
        assert!(state.again);
        tx.send(Some(false)).unwrap();
        state.poll(&runtime);
        assert_eq!(state.value, Some(true));
        assert!(!state.again);
        // No non-Windows helper applies to this test host.
        drop(runtime);
        let runtime = tokio::runtime::Runtime::new().unwrap();
        state.poll(&runtime);
        assert!(state.pending.is_none());
        assert_eq!(state.value, None);
    }

    #[test]
    fn os_motion_requests_have_opposite_polarity_and_unknown_is_distinct() {
        for (setting, requested) in [
            (Setting::ReduceMotion, true),
            (Setting::EnableAnimations, false),
        ] {
            assert_eq!(setting.parse(b"true\n"), Some(requested));
            assert_eq!(setting.parse(b"false\r\n"), Some(!requested));
            for invalid in [b"".as_slice(), b"0", b"undefined", b"true false"] {
                assert_eq!(setting.parse(invalid), None);
            }
        }
    }
}
