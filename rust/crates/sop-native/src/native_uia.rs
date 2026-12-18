//! Source status regions on the native window. UIA owns no game state.
use crate::native_live_status::{Frame, Status};
use std::time::Instant;
use winit::window::Window;
#[cfg(not(windows))]
use crate::native_speech::{Link, notify};
#[cfg(windows)]
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering},
    },
    time::Duration,
};
#[cfg(windows)]
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        System::Variant::VARIANT,
        UI::Accessibility::*,
    },
    core::{BSTR, IUnknown, Result, implement},
};
#[cfg(windows)]
use windows_sys::Win32::UI::{
    Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
    WindowsAndMessaging::{WM_GETOBJECT, WM_NCDESTROY, WM_SETTINGCHANGE},
};
#[cfg(windows)]
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

#[cfg(windows)]
mod controls;
#[cfg(windows)]
mod provider;
#[cfg(windows)]
mod host;
#[cfg(all(windows,test))]
mod fragment_tests;

// A provider can be queried from another thread. Only copy published HUD
// descriptions and gauge percentages, never live game references.
// Zero encodes absence, so the empty tank and zero health remain readable.
#[cfg(windows)]
#[derive(Default)]
struct WindowStatus {
    hwnd: AtomicIsize,
    settings_changed: AtomicBool,
    gauges: AtomicU32,
    controls: std::sync::Mutex<controls::Tree>,
    wake: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>>,
    focus: std::sync::Mutex<String>,
}
#[cfg(windows)]
impl WindowStatus {
    fn set(&self, feedback: sop_render::HudFeedback) {
        let value = |v: Option<u8>| v.map_or(0, |n| u32::from(n) + 1);
        let packed = value(feedback.hp) | value(feedback.tank) << 8
            | u32::from(feedback.czech) << 16;
        self.gauges.store(packed, Ordering::Release);
    }
    fn focus(&self, panel: crate::native_pointer::Panel, rows: &[String]) {
        if let Ok(mut text) = self.focus.lock() {
            text.clear();
            if let Some(value) = crate::native_live_panel::control(panel, rows) {
                crate::native_live_panel::describe(panel, rows, value, &mut text);
            }
        }
    }
    fn text(&self) -> Option<String> {
        if let Ok(text) = self.focus.lock() && !text.is_empty() {
            return Some(text.clone());
        }
        let bits = self.gauges.load(Ordering::Acquire);
        let cs = bits >> 16 != 0;
        let mut line = String::new();
        for (encoded, en, cz) in [(bits & 255, "Health", "Zdraví"), ((bits >> 8) & 255, "Water", "Voda")] {
            if let Some(n) = encoded.checked_sub(1) {
                if !line.is_empty() { line.push_str(". "); }
                if cs { line.push_str(&format!("{cz}: {n} %")); }
                else { line.push_str(&format!("{en}: {n}%")); }
            }
        }
        (!line.is_empty()).then_some(line)
    }
}

#[cfg(windows)]
#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot)]
struct Root(Arc<WindowStatus>);
#[cfg(windows)]
impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> {
        // S_OK with a null interface means no custom pattern.
        Err(windows_core::Error::empty())
    }
    fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
        if property == UIA_ItemStatusPropertyId {
            if self.0.hwnd.load(Ordering::Acquire) == 0 {
                return Err(windows_core::HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32).into());
            }
            if let Some(text) = self.0.text() {
                return Ok(VARIANT::from(text.as_str()));
            }
        }
        Ok(VARIANT::default())
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        let hwnd = self.0.hwnd.load(Ordering::Acquire);
        if hwnd == 0 {
            return Err(windows_core::HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32).into());
        }
        // SAFETY: this is the HWND recorded on installation, cleared on teardown.
        unsafe { UiaHostProviderFromHwnd(HWND(hwnd as _)) }
    }
}

#[cfg(windows)]
struct Link {
    status: Arc<WindowStatus>,
    provider: IRawElementProviderSimple,
}
#[cfg(windows)]
type Handle = windows_sys::Win32::Foundation::HWND;

#[cfg(windows)]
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
        // Coalesce OS preference changes. Never query SPI or mutate App
        // inside a potentially reentrant window procedure.
        if msg == WM_SETTINGCHANGE {
            (&*(data as *const Link)).status.settings_changed.store(true, Ordering::Release);
        }
        if msg == WM_GETOBJECT {
            let provider = (&*(data as *const Link)).provider.clone();
            return UiaReturnRawElementProvider(HWND(hwnd), WPARAM(w), LPARAM(l), &provider).0;
        }
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(messages), id);
            let link = Box::from_raw(data as *mut Link);
            link.status.hwnd.store(0, Ordering::Release);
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

fn corner_label(c: sop_render::street_touch::corners::Corners, point: [f64;2], cs:bool) -> Option<&'static str> {
    use sop_render::street_touch::corners::Command;
    let (en,cz)=match c.hit(point)? {
        Command::Controls=>("Controls (H)","Ovládání (H)"),
        Command::Credits=>("Map credits and privacy","Poděkování a soukromí"),
        Command::Map=>("Map and directions (N)","Mapa a navigace (N)"),
        Command::Feedback=>("Feedback and web services","Připomínky a webové služby"),
        Command::Settings=>("Pause and settings","Pauza a nastavení"),
        Command::Sound if c.sound=>("Sound on (M)","Zvuk zapnutý (M)"),
        Command::Sound=>("Sound off (M)","Zvuk vypnutý (M)"),
        Command::Fullscreen if c.fullscreen=>("Leave full screen","Ukončit celou obrazovku"),
        Command::Fullscreen=>("Full screen","Celá obrazovka"),
    };
    Some(if cs {cz} else {en})
}
#[derive(Default)]
pub(super) struct Live {
    corner: Option<&'static str>,
    cue: MapCue,
    link: Option<Link>,
    #[cfg(windows)]
    last_check: Option<Instant>,
    #[cfg(windows)]
    listening: bool,
    status: Status,
    reader: crate::native_live_panel::Reader,
}
impl Live {
    pub(super) fn corners(&mut self, hit:Option<(sop_render::street_touch::corners::Corners,[f64;2])>, cs:bool) {
        let next=hit.and_then(|(c,point)|corner_label(c,point,cs));
        if self.corner!=next {
            self.corner=next;
            if let (Some(link),Some(label))=(&self.link,next){notify(link,"sop.corner",label);}
        }
    }
    pub(super) fn language(&mut self, lang: sop_app::persistence::preferences::Lang) {
        #[cfg(not(windows))]
        if let Some(link) = &mut self.link { link.language(lang); }
        #[cfg(windows)]
        let _ = lang;
    }
    #[cfg(not(windows))]
    pub(super) fn attach(&mut self, _: &Window) {
        *self = Self { link: Link::open(), ..Default::default() };
    }
    #[cfg(windows)]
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
    #[cfg(windows)]
    unsafe fn install(&mut self, window: Handle) {
        let status = Arc::new(WindowStatus { hwnd: AtomicIsize::new(window as isize), ..Default::default() });
        let provider: IRawElementProviderSimple = Root(status.clone()).into();
        let data = Box::into_raw(Box::new(Link {
            status: status.clone(),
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
        self.link = Some(Link { status, provider });
    }
    #[cfg(windows)]
    pub(super) fn take_settings_change(&self) -> bool {
        self.link.as_ref().is_some_and(|link|
            link.status.settings_changed.swap(false, Ordering::AcqRel))
    }
    #[cfg(windows)]
    fn clear_focus(&self) {
        if let Some(link) = &self.link {
            link.status.focus(crate::native_pointer::Panel::None, &[]);
        }
    }
    pub(super) fn begin(&mut self, enabled: bool) -> bool {
        if !enabled {
            #[cfg(windows)]
            self.clear_focus();
            #[cfg(windows)]
            if let Some(link)=&self.link {
                link.publish_controls(Default::default(), self.listening);
            }
            self.reader.reset();
            self.status = Status::default();
            self.cue = MapCue::default();
            self.corner = None;
        }
        #[cfg(not(windows))]
        { self.link.as_mut().is_some_and(|link| link.begin(enabled)) }
        #[cfg(windows)]
        self.clients(enabled)
    }
    #[cfg(windows)]
    fn clients(&mut self, enabled: bool) -> bool {
        if !enabled
            || self
                .link
                .as_ref()
                .is_none_or(|link| link.status.hwnd.load(Ordering::Acquire) == 0)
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
                self.clear_focus();
                self.status = Status::default();
                self.reader.reset();
            }
        }
        self.listening
    }
    pub(super) fn gauges(&mut self, feedback: sop_render::HudFeedback) {
        #[cfg(windows)]
        if let Some(link) = &self.link { link.status.set(feedback); }
        #[cfg(not(windows))]
        if let Some(link) = &mut self.link { link.gauges(feedback); }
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
        #[cfg(windows)]
        self.clear_focus();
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
        #[cfg(windows)]
        self.clear_focus();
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
        ride: Option<crate::native_live_panel::Ride>,
        visible: &[String],
    ) {
        #[cfg(windows)]
        self.clear_focus();
        let Some(link) = &self.link else { return };
        let message = if let Some((phase, rows, first)) = metro.published_trip(visible) {
            self.reader.metro(phase, rows, first)
        } else if let Some(ride) = ride {
            self.reader.ride(ride, visible, card)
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
    pub(super) fn start_choices(&mut self,rows:&[String],choices:std::ops::Range<usize>){
        #[cfg(windows)]
        self.clear_focus();
        if let Some(link)=&self.link && let Some(message)=self.reader.start_choices(rows,choices){
            notify(link,"sop.panel",message);
        }
    }
    pub(super) fn panel(
        &mut self,
        panel: crate::native_pointer::Panel,
        dialog: bool,
        rows: &[String],
    ) {
        #[cfg(windows)]
        if let Some(link) = &self.link {
            link.status.focus(panel, if dialog { &[] } else { rows });
        }
        if let Some(link) = &self.link
            && let Some(message) = self.reader.update(panel, dialog, rows)
        {
            notify(link, "sop.panel", message);
        }
    }
}
#[cfg(windows)]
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

#[cfg(windows)]
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn street_names_follow_only_the_rendered_icon_and_live_state() {
        use sop_render::street_touch::corners::Corners;
        let c=Corners{size:[960,640],scale:1.,touch:false,fullscreen:false,sound:true,cs:false,attribution:Default::default(),fit:Default::default()};
        assert_eq!(corner_label(c,[720.,30.],false),Some("Feedback and web services"));
        assert_eq!(corner_label(c,[930.,30.],true),Some("Pauza a nastavení"));
        assert_eq!(corner_label(c,[888.,30.],false),Some("Sound on (M)"));
        assert_eq!(corner_label(Corners{sound:false,..c},[888.,30.],true),Some("Zvuk vypnutý (M)"));
        assert_eq!(corner_label(Corners{fullscreen:true,..c},[846.,30.],true),Some("Ukončit celou obrazovku"));
        // At scale 1 the fourth 36 px button ends at 960 - 12 - 3 * 42.
        // Corners::hit includes the edges and excludes both six-pixel gaps.
        for point in [[786.,12.],[804.,30.],[822.,48.]] {
            assert_eq!(corner_label(c,point,false),Some("Map and directions (N)"));
            assert_eq!(corner_label(c,point,true),Some("Mapa a navigace (N)"));
        }
        for point in [[785.,30.],[823.,30.],[804.,11.],[804.,49.]] {
            assert_eq!(corner_label(c,point,false),None);
        }
        assert_eq!(corner_label(c,[780.,30.],false),Some("Feedback and web services"));
        assert_eq!(corner_label(c,[828.,30.],false),Some("Full screen"));
        assert_eq!(corner_label(c,[909.,30.],true),None);
    }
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
            let root = live.link.as_ref().unwrap().provider.clone();
            assert_eq!(
                root.ProviderOptions().unwrap(),
                ProviderOptions_ServerSideProvider
            );
            assert!(root.HostRawElementProvider().is_ok());
            let read = || {
                let v=root.GetPropertyValue(UIA_ItemStatusPropertyId).unwrap();
                assert_eq!(v.vt(),windows::Win32::System::Variant::VT_BSTR);
                // SAFETY: checked the active union arm. Borrow until v drops.
                v.Anonymous.Anonymous.Anonymous.bstrVal.to_string()
            };
            for (hp,tank,czech,line) in [
                (Some(30),None,false,"Health: 30%"),
                (Some(0),Some(9),true,"Zdraví: 0 %. Voda: 9 %"),
                (None,Some(0),false,"Water: 0%"),
            ] {
                live.gauges(sop_render::HudFeedback{hp,tank,czech,..Default::default()});
                assert_eq!(read(),line);
            }
            let mut rows = vec![String::new(); 14];
            rows[0] = "SOUND SETTINGS - GAME PAUSED".into();
            rows[3] = " - SOUND             OFF [<] [>]".into();
            live.panel(crate::native_pointer::Panel::Audio, false, &rows);
            assert_eq!(read(), "SOUND OFF. Switch");
            live.begin(false);
            assert_eq!(read(), "Water: 0%");
            live.gauges(Default::default());
            assert!(root.GetPropertyValue(UIA_ItemStatusPropertyId).unwrap().is_empty());
            assert_ne!(DestroyWindow(hwnd), 0);
            assert_eq!(root.GetPropertyValue(UIA_ItemStatusPropertyId).err().unwrap().code().0 as u32,UIA_E_ELEMENTNOTAVAILABLE);
            assert_eq!(
                root.HostRawElementProvider().unwrap_err().code().0 as u32,
                UIA_E_ELEMENTNOTAVAILABLE
            );
            assert!(!live.begin(true));
        }
    }
}
