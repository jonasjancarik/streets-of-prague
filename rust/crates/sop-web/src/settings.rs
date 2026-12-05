//! Browser adapter for the shared Source Settings rows (sop_app::settings).
//! Source main.ts: Escape pauses the game by opening Settings. This host applies
//! Camera view (persisted as Source `playerView`) and shows every other row the
//! shared panel lists with its stored value and an explicit gate: the browser
//! has no first-person controls panel, driving motion blur, minimap, post
//! chain (glow, AO) or wet-street reflections yet; its Graphics page shows the
//! stored Source graphics keys read-only and never writes them.
//! Preferences are never part of the opaque Source save data.
use sop_app::persistence::{
    Storage,
    graphics::AUTO_TIER,
    preferences::{
        LoadContext, PersistenceOutcome, PreferenceEdit, Preferences, SourceView, ViewFlags,
    },
};
use sop_app::settings::{Action, Edit, Graphics, Items, Key, Panel, Save, Snapshot, Supports};
use sop_core::play::View;

/// What the browser host can apply today.
pub const SUPPORTS: Supports = Supports {
    first_person: false,
    motion_blur: false,
    minimap: false,
    glow: false,
    ambient: false,
    reflections: false,
    water:false,shadows:false,
};

pub struct Settings<S> {
    store: S,
    /// False when the browser refused storage: edits last this session only.
    persistent: bool,
    prefs: Preferences,
    panel: Panel,
    last: Option<PersistenceOutcome>,
}

pub fn key(name: &str) -> Option<Key> {
    Some(match name {
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "activate" => Key::Activate,
        _ => return None,
    })
}

impl<S: Storage> Settings<S> {
    /// Source i18n.ts/streetView.ts precedence: `?lang`, stored `lang`, then
    /// the browser language; `?vr/?tps/?fps` before a stored `playerView`.
    pub fn load(
        store: S,
        persistent: bool,
        lang_query: Option<&str>,
        host_language: &str,
        view_flags: ViewFlags,
    ) -> Self {
        let prefs = Preferences::load(
            &store,
            LoadContext {
                lang_query,
                host_language,
                view_flags,
            },
        );
        let mut panel = Panel::default();
        panel.set_language(prefs.lang);
        Self {
            store,
            persistent,
            prefs,
            panel,
            last: None,
        }
    }
    /// Same shared start rule as native: only a stored choice replaces TPV.
    pub fn startup_view(&self) -> Option<View> {
        self.prefs.startup_view()
    }
    pub fn is_open(&self) -> bool {
        self.panel.is_open()
    }
    pub fn open(&mut self) {
        self.panel.open();
    }
    pub fn close(&mut self) -> bool {
        self.panel.close()
    }
    pub fn snapshot(&self, view: View, view_available: bool) -> Snapshot {
        Snapshot {
            view: SourceView::from_native(view),
            view_available,
            motion_blur: self.prefs.motion_blur,
            minimap: self.prefs.minimap,
            crash_slow_mo: self.prefs.crash_slow_mo,
            graphics: self.graphics(),
            supports: SUPPORTS,
            save: if !self.persistent {
                Save::SessionOnly
            } else {
                match self.last {
                    Some(PersistenceOutcome::Stored) => Save::Stored,
                    Some(PersistenceOutcome::Failed) => Save::Failed,
                    _ => Save::Automatic,
                }
            },
        }
    }
    /// Returns the camera the host must present when the key changed it. The
    /// write is Source's caught memory-first `playerView` write.
    pub fn input(&mut self, key: Key, view: View, view_available: bool) -> Option<View> {
        let snapshot = self.snapshot(view, view_available);
        match self.panel.input(key, snapshot) {
            Action::Edit(Edit::View(v)) => {
                let native = v.native_view()?;
                self.last = Some(self.prefs.edit(PreferenceEdit::View(v), &mut self.store));
                Some(native)
            }
            // SUPPORTS gates these rows, so the shared panel never emits them here.
            Action::Edit(
                Edit::MotionBlur(_)
                | Edit::Minimap(_)
                | Edit::Glow(_)
                | Edit::Ambient(_)
                | Edit::Reflections(_)|Edit::Water(_)|Edit::Shadows(_),
            )
            | Action::OpenFirstPerson
            | Action::Consumed
            | Action::Ignored => None,
        }
    }
    /// The stored Source graphics keys as Source would read them. Nothing is
    /// drawn from them here, so readiness is not claimed beyond the values.
    fn graphics(&self) -> Graphics {
        let g = &self.prefs.graphics;
        let drawn = g.drawn();
        Graphics {
            choice: g.choice,
            auto_tier: AUTO_TIER,
            glow: drawn.glow,
            ambient: drawn.ao,
            reflections: g.reflections,
            water: g.water(),
            ..Graphics::default()
        }
    }
    /// Localized structured rows for the page's accessible listbox.
    pub fn items(&self, view: View, view_available: bool) -> Items {
        self.panel.items(self.snapshot(view, view_available))
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({
            "open": self.panel.is_open(),
            "selected": self.panel.selected(),
            "page": self.panel.page(),
            "graphics": self.graphics(),
            "lang": self.prefs.lang.as_str(),
            "stored_view": self.prefs.view.as_str(),
            "motion_blur": self.prefs.motion_blur,
            "minimap": self.prefs.minimap,
            "crash_slow_mo": self.prefs.crash_slow_mo,
            "supports": SUPPORTS,
            "persistent": self.persistent,
            "last": self.last.map(|o| format!("{o:?}")),
            "handling": "physical",
            "revision": self.panel.revision(),
        })
    }
}
