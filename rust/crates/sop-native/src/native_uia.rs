//! Source status regions on the native window. UIA owns no game state.
use crate::native_live_status::{Frame, Status};
use std::{
    sync::{
        Arc,
        atomic::{AtomicIsize, Ordering},
    },
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        System::Variant::VARIANT,
        UI::Accessibility::*,
    },
    core::{BSTR, IUnknown, Result, implement},
};
use windows_sys::Win32::UI::{
    Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
    WindowsAndMessaging::{WM_GETOBJECT, WM_NCDESTROY},
};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

#[implement(IRawElementProviderSimple)]
struct Root(Arc<AtomicIsize>);
impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> {
        // S_OK with a null interface means no custom pattern.
        Err(windows_core::Error::empty())
    }
    fn GetPropertyValue(&self, _: UIA_PROPERTY_ID) -> Result<VARIANT> {
        Ok(VARIANT::default())
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        let hwnd = self.0.load(Ordering::Acquire);
        if hwnd == 0 {
            return Err(windows_core::HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32).into());
        }
        // SAFETY: this is the HWND recorded on installation, cleared on teardown.
        unsafe { UiaHostProviderFromHwnd(HWND(hwnd as _)) }
    }
}

struct Link {
    hwnd: Arc<AtomicIsize>,
    provider: IRawElementProviderSimple,
}
type Handle = windows_sys::Win32::Foundation::HWND;

unsafe extern "system" fn messages(
    hwnd: Handle,
    msg: u32,
    w: usize,
    l: isize,
    id: usize,
    data: usize,
) -> isize {
    // SAFETY: one boxed Link belongs to this window subclass until NCDESTROY.
    // Clone before calling UIA, which can reenter the window procedure.
    unsafe {
        if msg == WM_GETOBJECT {
            let provider = (&*(data as *const Link)).provider.clone();
            return UiaReturnRawElementProvider(HWND(hwnd), WPARAM(w), LPARAM(l), &provider).0;
        }
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(messages), id);
            let link = Box::from_raw(data as *mut Link);
            link.hwnd.store(0, Ordering::Release);
            let _ = UiaReturnRawElementProvider(HWND(hwnd), WPARAM(0), LPARAM(0), None);
            let _ = UiaDisconnectProvider(&link.provider);
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}

#[derive(Clone, Copy, PartialEq)]
struct View {
    centre: [f64; 2],
    height: f64,
    me: Option<[f64; 2]>,
    owner: u64,
    cs: bool,
    ready: bool,
}
#[derive(Default)]
struct MapCue {
    pending: Option<(View, Instant)>,
    text: String,
    settled: bool,
}
impl MapCue {
    // Don't walk the poster's label paths or interrupt speech for every drag
    // pixel. Read the actual centre once after a pan, zoom or sheet arrival.
    fn update(
        &mut self,
        view: Option<View>,
        now: Instant,
        name: impl FnOnce() -> Option<Box<str>>,
    ) -> &str {
        use std::fmt::Write;
        let Some(v) = view else {
            self.pending = None;
            self.text.clear();
            return "";
        };
        if !self.pending.is_some_and(|(key, _)| key == v) {
            self.pending = Some((v, now));
            self.settled = false;
            return "";
        }
        let (_, since) = self.pending.unwrap();
        if self.settled {
            return &self.text;
        }
        if now.duration_since(since) < Duration::from_millis(220) {
            return "";
        }
        self.settled = true;
        self.text.clear();
        let t = |en, cz| if v.cs { cz } else { en };
        if let Some(label) = name() {
            self.text.push_str(t("Centre near ", "Střed poblíž "));
            self.text.extend(label.chars().take(128));
            self.text.push_str(". ");
        }
        if let Some([x, y]) = v.me {
            let dx = (v.centre[0] - x).round();
            let dy = (v.centre[1] - y).round();
            if dx == 0. && dy == 0. {
                self.text
                    .push_str(t("Centred on you. ", "Střed na tvé poloze. "));
            } else {
                for (d, dir) in [
                    (
                        dx,
                        if dx > 0. {
                            t("east", "na východ")
                        } else {
                            t("west", "na západ")
                        },
                    ),
                    (
                        dy,
                        if dy > 0. {
                            t("north", "na sever")
                        } else {
                            t("south", "na jih")
                        },
                    ),
                ] {
                    if d != 0. {
                        let _ = write!(self.text, "{:.0} m {dir}. ", d.abs());
                    }
                }
            }
        }
        let _ = write!(
            self.text,
            "{} {:.0} m",
            t("Map height", "Výška mapy"),
            v.height
        );
        &self.text
    }
}

#[derive(Default)]
pub(super) struct Live {
    cue: MapCue,
    link: Option<Link>,
    last_check: Option<Instant>,
    listening: bool,
    status: Status,
    reader: crate::native_live_panel::Reader,
}
impl Live {
    pub(super) fn attach(&mut self, window: &Window) {
        *self = Self::default();
        let Ok(handle) = window.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(raw) = handle.as_raw() else {
            return;
        };
        // SAFETY: the winit handle belongs to the current event-loop thread.
        unsafe { self.install(raw.hwnd.get() as _) };
    }
    unsafe fn install(&mut self, window: Handle) {
        let hwnd = Arc::new(AtomicIsize::new(window as isize));
        let provider: IRawElementProviderSimple = Root(hwnd.clone()).into();
        let data = Box::into_raw(Box::new(Link {
            hwnd: hwnd.clone(),
            provider: provider.clone(),
        }));
        // SAFETY: called by the owning window thread at creation. On failure
        // there is no callback and the allocation remains ours.
        unsafe {
            if SetWindowSubclass(window, Some(messages), 1, data as usize) == 0 {
                drop(Box::from_raw(data));
                tracing::warn!("street accessibility provider unavailable");
                return;
            }
        }
        self.link = Some(Link { hwnd, provider });
    }
    pub(super) fn begin(&mut self, enabled: bool) -> bool {
        if !enabled
            || self
                .link
                .as_ref()
                .is_none_or(|link| link.hwnd.load(Ordering::Acquire) == 0)
        {
            self.reader.reset();
            return false;
        }
        if self
            .last_check
            .is_none_or(|t| t.elapsed() >= Duration::from_millis(500))
        {
            self.last_check = Some(Instant::now());
            // SAFETY: process query with no arguments.
            self.listening = unsafe { UiaClientsAreListening() }.as_bool();
            if !self.listening {
                self.status = Status::default();
                self.reader.reset();
            }
        }
        self.listening
    }
    pub(super) fn publish(&mut self, frame: Frame<'_>) {
        let Some(link) = &self.link else { return };
        self.status.update(frame, |id, line| notify(link, id, line));
    }
    pub(super) fn map(
        &mut self,
        start: bool,
        rows: &[String],
        map: &crate::native_navigation_map::State,
        renderer: &sop_render::Renderer,
        lang: sop_app::persistence::preferences::Lang,
    ) {
        let Some(link) = &self.link else { return };
        let pair = renderer
            .navigation_map_status()
            .and_then(|s| map.spoken_view(s, start));
        let key = pair.map(|(f, ready)| View {
            centre: f.centre,
            height: f.half_height * 2.,
            me: (!start).then_some(f.me),
            owner: f.owner,
            ready,
            cs: lang == sop_app::persistence::preferences::Lang::Cs,
        });
        let centre = self.cue.update(key, Instant::now(), || {
            let (f, ready) = pair?;
            if !ready && !start {
                return None;
            }
            map.spoken_name(f, lang, ready)
        });
        if let Some(line) = self.reader.map(start, rows, centre) {
            notify(link, "sop.panel", line);
        }
    }
    pub(super) fn photo(&mut self, photo: &crate::native_photo::State, rows: &[String]) {
        if !photo.owns_rows(rows) {
            self.reader.reset();
            return;
        }
        if let Some(link) = &self.link
            && let Some(line) = self.reader.photo(rows)
        {
            notify(link, "sop.panel", line);
        }
    }
    pub(super) fn transit(
        &mut self,
        metro: &crate::native_metro_trip::State,
        card: Option<crate::native_fares::Card>,
        visible: &[String],
    ) {
        let Some(link) = &self.link else { return };
        let message = if let Some((phase, rows, first)) = metro.published_trip(visible) {
            self.reader.metro(phase, rows, first)
        } else if let Some(card) = card {
            self.reader.fare(card, visible)
        } else {
            self.reader.reset();
            None
        };
        if let Some(message) = message {
            notify(link, "sop.panel", message);
        }
    }
    pub(super) fn panel(
        &mut self,
        panel: crate::native_pointer::Panel,
        dialog: bool,
        rows: &[String],
    ) {
        if let Some(link) = &self.link
            && let Some(message) = self.reader.update(panel, dialog, rows)
        {
            notify(link, "sop.panel", message);
        }
    }
}
fn notify(link: &Link, id: &str, line: &str) {
    // SAFETY: UI thread retains both the provider and UTF-16 strings
    // throughout this synchronous call. No borrowed gameplay data escapes.
    if let Err(e) = unsafe {
        UiaRaiseNotificationEvent(
            &link.provider,
            NotificationKind_Other,
            NotificationProcessing_MostRecent,
            &BSTR::from(line),
            &BSTR::from(id),
        )
    } {
        tracing::debug!(%e,"street accessibility notification");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow};
    #[test]
    fn poster_names_only_after_settling_and_only_once() {
        let mut cue = MapCue::default();
        let a = View {
            owner: 1,
            centre: [5., 3.],
            height: 500.,
            me: Some([10., -7.]),
            cs: false,
            ready: true,
        };
        let b = View {
            centre: [7., 4.],
            ..a
        };
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        let unexpected = || panic!("stale or repeated label query");
        assert_eq!(cue.update(Some(a), t, unexpected), "");
        assert_eq!(cue.update(Some(b), at(130), unexpected), "");
        assert_eq!(cue.update(Some(b), at(240), unexpected), "");
        let s = cue.update(Some(b), at(351), || Some("Újezd".into()));
        assert_eq!(
            s,
            "Centre near Újezd. 3 m west. 11 m north. Map height 500 m"
        );
        assert!(cue.update(Some(b), at(501), unexpected).contains("Újezd"));
        assert_eq!(cue.update(None, at(550), unexpected), "");
        let start = View {
            cs: true,
            me: None,
            ..b
        };
        cue.update(Some(start), at(600), unexpected);
        assert_eq!(
            cue.update(Some(start), at(830), || None),
            "Výška mapy 500 m"
        );
    }
    #[test]
    fn hidden_window_retires_accessibility_provider_before_handle_reuse() {
        let mut live = Live::default();
        let class: Vec<_> = "STATIC\0".encode_utf16().collect();
        // SAFETY: invisible window owned, subclassed and destroyed on this thread.
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                0,
                0,
                0,
                1,
                1,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null(),
            );
            assert!(!hwnd.is_null());
            live.install(hwnd);
            assert!(!live.begin(false));
            let root = &live.link.as_ref().unwrap().provider;
            assert_eq!(
                root.ProviderOptions().unwrap(),
                ProviderOptions_ServerSideProvider
            );
            assert!(root.HostRawElementProvider().is_ok());
            assert_ne!(DestroyWindow(hwnd), 0);
            assert_eq!(
                root.HostRawElementProvider().unwrap_err().code().0 as u32,
                UIA_E_ELEMENTNOTAVAILABLE
            );
            assert!(!live.begin(true));
        }
    }
}
