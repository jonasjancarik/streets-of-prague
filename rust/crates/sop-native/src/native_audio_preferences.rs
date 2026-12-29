//! Source preference data and actual native parameter binding. Main owns context
//! creation, observation and Gate synchronization; this module launches no device.
use crate::audio;
use sop_app::{
    persistence::{
        FileStorage, Storage,
        preferences::{
            self, AudioPrefs, FirstPersonEdit, FirstPersonPrefs, LoadContext, PersistenceOutcome,
            PreferenceEdit, Preferences,
        },
    },
    sound::{ContextRequest, SourceContextClock},
};
use std::{cell::RefCell, fmt::Display, io, path::Path};
const FILE_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileMode {
    Disabled,
    Ready,
    Unavailable,
}
pub enum ProfileStore {
    Disabled,
    Ready(FileStorage),
    Unavailable(String),
}
impl ProfileStore {
    fn mode(&self) -> ProfileMode {
        match self {
            Self::Disabled => ProfileMode::Disabled,
            Self::Ready(_) => ProfileMode::Ready,
            Self::Unavailable(_) => ProfileMode::Unavailable,
        }
    }
    fn unavailable(&self) -> io::Error {
        io::Error::other(match self {
            Self::Disabled => "audio profile is disabled".into(),
            Self::Unavailable(e) => e.clone(),
            Self::Ready(_) => "unavailable storage operation".into(),
        })
    }
}
impl Storage for ProfileStore {
    type Error = io::Error;
    fn length(&self) -> io::Result<usize> {
        match self {
            Self::Ready(s) => s.length(),
            Self::Disabled => Ok(0),
            _ => Err(self.unavailable()),
        }
    }
    fn key(&self, index: usize) -> io::Result<Option<String>> {
        match self {
            Self::Ready(s) => s.key(index),
            Self::Disabled => Ok(None),
            _ => Err(self.unavailable()),
        }
    }
    fn get_item(&self, key: &str) -> io::Result<Option<String>> {
        match self {
            Self::Ready(s) => s.get_item(key),
            Self::Disabled => Ok(None),
            _ => Err(self.unavailable()),
        }
    }
    fn set_item(&mut self, key: &str, value: &str) -> io::Result<()> {
        match self {
            Self::Ready(s) => s.set_item(key, value),
            _ => Err(self.unavailable()),
        }
    }
    fn remove_item(&mut self, key: &str) -> io::Result<()> {
        match self {
            Self::Ready(s) => s.remove_item(key),
            _ => Err(self.unavailable()),
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct StorageDiagnostics {
    pub read_failures: u64,
    pub last_read_error: Option<String>,
    pub last_write_error: Option<String>,
}
struct Observed<S> {
    inner: S,
    diagnostics: RefCell<StorageDiagnostics>,
}
fn brief(e: impl Display) -> String {
    let s = e.to_string();
    if s.len() <= 1024 {
        s
    } else {
        s.chars()
            .scan(0, |n, c| {
                *n += c.len_utf8();
                (*n <= 1024).then_some(c)
            })
            .collect()
    }
}
impl<S: Storage> Storage for Observed<S>
where
    S::Error: Display,
{
    type Error = S::Error;
    fn length(&self) -> Result<usize, Self::Error> {
        self.inner.length()
    }
    fn key(&self, i: usize) -> Result<Option<String>, Self::Error> {
        self.inner.key(i)
    }
    fn get_item(&self, key: &str) -> Result<Option<String>, Self::Error> {
        let r = self.inner.get_item(key);
        if let Err(e) = &r {
            let mut d = self.diagnostics.borrow_mut();
            d.read_failures = d.read_failures.saturating_add(1);
            d.last_read_error = Some(format!("{key}: {}", brief(e)));
        }
        r
    }
    fn set_item(&mut self, key: &str, value: &str) -> Result<(), Self::Error> {
        let r = self.inner.set_item(key, value);
        self.diagnostics.borrow_mut().last_write_error = r.as_ref().err().map(brief);
        r
    }
    fn remove_item(&mut self, key: &str) -> Result<(), Self::Error> {
        self.inner.remove_item(key)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct InitialMix {
    pub volumes: audio::MixVolumes,
    pub anc: bool,
    pub effective_on: bool,
}
impl InitialMix {
    fn same(self, other: Self) -> bool {
        self.anc == other.anc
            && self.effective_on == other.effective_on
            && self
                .volumes
                .0
                .into_iter()
                .zip(other.volumes.0)
                .all(|(a, b)| a.to_bits() == b.to_bits())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Persistence {
    Unchanged,
    Disabled,
    Stored,
    Failed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeOutcome {
    Unchanged,
    NotAttached,
    Parameter(audio::MixSubmit),
    RadioUnavailable,
    RadioApplied,
    RadioRejected(audio::RadioError),
}
#[derive(Clone, Copy, Debug)]
pub struct Receipt {
    pub persistence: Persistence,
    pub runtime: RuntimeOutcome,
    pub context: ContextRequest,
    pub host_sync_required: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    UnsupportedControl,
    NonFiniteVolume,
    NonFiniteFirstPerson,
    ClockIntentMismatch,
    StaleInitialMix,
    ForcedMuteNoContext,
    RadioNotAttached,
    Radio(audio::RadioError),
}

trait Parameters {
    fn volume(&self, bus: audio::Bus, value: f32) -> audio::MixSubmit;
    fn anc(&self, on: bool) -> audio::MixSubmit;
    fn on(&self, on: bool) -> audio::MixSubmit;
}
impl Parameters for audio::Sound {
    fn volume(&self, bus: audio::Bus, value: f32) -> audio::MixSubmit {
        self.set_volume(bus, value)
    }
    fn anc(&self, on: bool) -> audio::MixSubmit {
        self.set_anc(on)
    }
    fn on(&self, on: bool) -> audio::MixSubmit {
        self.set_source_on(on)
    }
}
pub struct Session<S = ProfileStore> {
    prefs: Preferences,
    store: Observed<S>,
    mode: ProfileMode,
    open_error: Option<String>,
    force_mute: bool,
    attached: bool,
    /// Source haptics.ts `on`: memory value of the `haptics` key.
    haptics: bool,
    touch_stick: bool,
    pub(crate) streaming_memory: u8,
}
impl Session<ProfileStore> {
    pub fn load(save_dir: Option<&Path>, force_mute: bool, context: LoadContext<'_>) -> Self {
        let store = match save_dir {
            None => ProfileStore::Disabled,
            Some(root) => match FileStorage::open_with_limit(root, FILE_BYTES) {
                Ok(s) => ProfileStore::Ready(s),
                Err(e) => ProfileStore::Unavailable(brief(e)),
            },
        };
        let mode = store.mode();
        let open_error = match &store {
            ProfileStore::Unavailable(e) => Some(e.clone()),
            _ => None,
        };
        Self::from_store(store, mode, open_error, force_mute, context)
    }
}
impl<S: Storage> Session<S>
where
    S::Error: Display,
{
    fn from_store(
        store: S,
        mode: ProfileMode,
        open_error: Option<String>,
        force_mute: bool,
        context: LoadContext<'_>,
    ) -> Self {
        let store = Observed {
            inner: store,
            diagnostics: Default::default(),
        };
        let prefs = Preferences::load(&store, context);
        let touch_stick = store.get_item("touchDrive").ok().flatten().as_deref() == Some("stick");
        // Source: `localStorage.getItem('haptics') !== 'off'`; no storage stays on.
        let haptics = store.get_item("haptics").ok().flatten().as_deref() != Some("off");
        Self {
            streaming_memory: store.get_item("nativeStreamingMemory").ok().flatten()
                .and_then(|v| v.parse::<u8>().ok()).filter(|v| *v<=4).unwrap_or(0),
            prefs,
            store,
            mode,
            open_error,
            force_mute,
            attached: false,
            haptics,
            touch_stick,
        }
    }
    pub(super) fn beta_seen(&self)->bool{
        self.store.get_item("beta-note").ok().flatten().as_deref()==Some("seen")
    }
    pub(super) fn beta_shown(&mut self){
        let _=self.store.set_item("beta-note","seen");
    }
    pub(super) fn load_times(&self) -> Option<String> {
        self.store.get_item("loadTimes").ok().flatten()
    }
    pub(super) fn save_load_times(&mut self, progress: &sop_app::load_progress::Progress) {
        let Ok(prior) = self.store.get_item("loadTimes") else { return };
        let merged = progress.merge_times(prior.as_deref());
        let _ = self.store.set_item("loadTimes", &merged);
    }
    pub fn audio(&self) -> &AudioPrefs {
        &self.prefs.audio
    }
    pub fn difficulty(&self)->sop_core::police::GunDifficulty{self.prefs.difficulty}
    /// Actual Source memory-first setDifficulty, with its independent caught
    /// profile write. It neither creates nor automates an audio context.
    pub fn cycle_difficulty(&mut self)->Persistence{
        let next=self.prefs.difficulty.next();
        let outcome=self.prefs.edit(PreferenceEdit::Difficulty(next),&mut self.store);
        match self.mode{ProfileMode::Disabled=>Persistence::Disabled,_=>match outcome{
            PersistenceOutcome::NotNeeded=>Persistence::Unchanged,PersistenceOutcome::Stored=>Persistence::Stored,PersistenceOutcome::Failed=>Persistence::Failed,
        }}
    }
    #[allow(
        dead_code,
        reason = "Camera preference consumers are integration-owned"
    )]
    pub fn first_person(&self) -> &FirstPersonPrefs {
        &self.prefs.first_person
    }
    /// Source memory-before-caught-storage semantics, using the same profile
    /// owner. Camera/mouse application belongs to Main, with no audio effect.
    #[allow(
        dead_code,
        reason = "Camera preference consumers are integration-owned"
    )]
    pub fn apply_first_person(&mut self, edit: FirstPersonEdit) -> Result<Persistence, Error> {
        if edit.fov.is_some_and(|v| !v.is_finite())
            || edit.sensitivity.is_some_and(|v| !v.is_finite())
        {
            return Err(Error::NonFiniteFirstPerson);
        }
        let outcome = self
            .prefs
            .edit(PreferenceEdit::FirstPerson(edit), &mut self.store);
        Ok(match self.mode {
            ProfileMode::Disabled => Persistence::Disabled,
            _ => match outcome {
                PersistenceOutcome::NotNeeded => Persistence::Unchanged,
                PersistenceOutcome::Stored => Persistence::Stored,
                PersistenceOutcome::Failed => Persistence::Failed,
            },
        })
    }
    fn persistence(&self, outcome: PersistenceOutcome) -> Persistence {
        match self.mode {
            ProfileMode::Disabled => Persistence::Disabled,
            _ => match outcome {
                PersistenceOutcome::NotNeeded => Persistence::Unchanged,
                PersistenceOutcome::Stored => Persistence::Stored,
                PersistenceOutcome::Failed => Persistence::Failed,
            },
        }
    }
    /// Source minimapOn(); the host gates the existing minimap on it.
    pub fn minimap(&self) -> bool {
        self.prefs.minimap
    }
    pub fn settings_tab(&self) -> sop_app::persistence::preferences::SettingsTab {
        self.prefs.tab
    }
    pub fn remember_settings_tab(&mut self, tab:sop_app::persistence::preferences::SettingsTab) -> Persistence {
        let outcome=self.prefs.edit(PreferenceEdit::Tab(tab),&mut self.store);
        self.persistence(outcome)
    }
    pub fn tunnel_view(&self)->sop_core::source_cutaway::Mode{self.prefs.tunnel_view}
    pub fn set_tunnel_view(&mut self,mode:sop_core::source_cutaway::Mode)->Persistence{
        let outcome=self.prefs.edit(PreferenceEdit::TunnelView(mode),&mut self.store);self.persistence(outcome)
    }
    pub fn toggle_help(&mut self) -> Persistence {
        let edit = PreferenceEdit::HelpFolded(!self.prefs.help_folded);
        let outcome = self.prefs.edit(edit, &mut self.store);
        self.persistence(outcome)
    }
    pub fn help_folded(&self) -> bool {
        self.prefs.help_folded
    }
    pub fn touch_stick(&self) -> bool { self.touch_stick }
    // Only the explicit developer launch can read this switch. Ordinary
    // sessions, including restores, never arm the player from a save.
    pub(super) fn mist_controls(&self) -> Option<String> {
        self.store.get_item("dev-mist").ok().flatten()
    }
    pub(super) fn save_mist_controls(&mut self, data: &str) -> Persistence {
        let result = self.store.set_item("dev-mist", data);
        self.persistence(if result.is_ok() { PersistenceOutcome::Stored } else { PersistenceOutcome::Failed })
    }
    pub(super) fn driving_controls(&self) -> Option<String> {
        self.store.get_item("dev-driving-2").ok().flatten()
    }
    pub(super) fn save_driving_controls(&mut self, data: &str) -> Persistence {
        let result = self.store.set_item("dev-driving-2", data);
        self.persistence(if result.is_ok() { PersistenceOutcome::Stored } else { PersistenceOutcome::Failed })
    }
    pub(super) fn picture_controls(&self) -> (Option<String>, Option<String>) {
        (self.store.get_item("dev-picture").ok().flatten(),
         self.store.get_item("dev-motion-blur").ok().flatten())
    }
    pub(super) fn save_picture_controls(&mut self, values: Option<&str>) -> Persistence {
        // Preserve the legacy value if writing the replacement fails.
        let result = match values {
            Some(data) => self.store.set_item("dev-picture", data),
            None => self.store.remove_item("dev-picture"),
        };
        let persisted = result.and_then(|()| self.store.remove_item("dev-motion-blur"));
        self.persistence(if persisted.is_ok() { PersistenceOutcome::Stored } else { PersistenceOutcome::Failed })
    }
    pub(super) fn developer_pistol(&self)->bool {
        self.store.get_item("pistol").ok().flatten().as_deref()!=Some("off")
    }
    pub(super) fn set_developer_pistol(&mut self,on:bool)->Persistence {
        let outcome=match self.store.set_item("pistol",if on{"on"}else{"off"}){
            Ok(())=>PersistenceOutcome::Stored,
            Err(_)=>PersistenceOutcome::Failed,
        };
        self.persistence(outcome)
    }
    pub(super) fn fullscreen(&self) -> bool {
        self.store.get_item("fullscreen").ok().flatten().as_deref() != Some("off")
    }

    pub(super) fn save_fullscreen(&mut self, on: bool) {
        if self.store.set_item("fullscreen", if on { "on" } else { "off" }).is_err() {
            tracing::warn!("Could not save fullscreen preference");
        }
    }

    pub fn neural(&self) -> Option<sop_app::settings::Neural> {
        let data = self.store.get_item("dlssNR").ok()??;
        serde_json::from_str::<sop_app::settings::Neural>(&data).ok().filter(|n| n.valid())
    }

    pub fn set_neural(&mut self, value: sop_app::settings::Neural) -> Persistence {
        let Ok(data) = serde_json::to_string(&value) else { return Persistence::Failed };
        let outcome = match self.store.set_item("dlssNR", &data) {
            Ok(()) => PersistenceOutcome::Stored,
            Err(_) => PersistenceOutcome::Failed,
        };
        self.persistence(outcome)
    }

    pub fn enhanced_graphics(&self) -> bool {
        self.store.get_item("graphicsMode").ok().flatten().as_deref() != Some("classic")
    }

    pub fn set_enhanced_graphics(&mut self, on: bool) -> Persistence {
        let value = if on { "enhanced" } else { "classic" };
        let outcome = match self.store.set_item("graphicsMode", value) {
            Ok(()) => PersistenceOutcome::Stored,
            Err(_) => PersistenceOutcome::Failed,
        };
        self.persistence(outcome)
    }

    pub fn statistics_enabled(&self)->bool {
        self.store.get_item("telemetry").ok().flatten().as_deref()==Some("on")
    }
    pub fn set_statistics(&mut self,on:bool)->Persistence {
        let outcome=match self.store.set_item("telemetry",if on{"on"}else{"off"}){
            Ok(())=>PersistenceOutcome::Stored,
            Err(_)=>PersistenceOutcome::Failed,
        };
        self.persistence(outcome)
    }
    pub fn set_touch_stick(&mut self, stick: bool) -> Persistence {
        self.touch_stick = stick;
        let outcome = match self.store.set_item("touchDrive", if stick { "stick" } else { "pedals" }) {
            Ok(()) => PersistenceOutcome::Stored,
            Err(_) => PersistenceOutcome::Failed,
        };
        self.persistence(outcome)
    }
    pub fn set_crash_slow_mo(&mut self,on:bool)->Persistence{
        let outcome=self.prefs.edit(PreferenceEdit::CrashSlowMo(on),&mut self.store);
        self.persistence(outcome)
    }
    pub fn crash_slow_mo(&self) -> bool {
        self.prefs.crash_slow_mo
    }
    /// Source setMinimap: memory first, then its independent caught write.
    pub fn set_minimap(&mut self, on: bool) -> Persistence {
        let outcome = self.prefs.edit(PreferenceEdit::Minimap(on), &mut self.store);
        self.persistence(outcome)
    }
    /// Source hapticsOn(); the host's controller vibration reads it per event.
    pub fn haptics(&self) -> bool {
        self.haptics
    }
    /// Native preference only. Source graphicsCustom and saves remain opaque.
    pub(crate) fn set_streaming_memory(&mut self, chip:u8)->Persistence {
        self.streaming_memory=chip;
        let outcome=match self.store.set_item("nativeStreamingMemory",&chip.to_string()) {
            Ok(())=>PersistenceOutcome::Stored, Err(_)=>PersistenceOutcome::Failed,
        };
        self.persistence(outcome)
    }
    /// Source setHaptics: memory first, then its caught 'on'/'off' write
    /// (always written, as Source does). The confirmation tick is the host's.
    pub fn set_haptics(&mut self, on: bool) -> Persistence {
        self.haptics = on;
        let outcome = match self.store.set_item("haptics", if on { "on" } else { "off" }) {
            Ok(()) => PersistenceOutcome::Stored,
            Err(_) => PersistenceOutcome::Failed,
        };
        self.persistence(outcome)
    }
    /// Stored Source motionBlur (post.ts blurOn), before any one-run request.
    pub fn motion_blur(&self) -> bool {
        self.prefs.motion_blur
    }
    /// Source setMotionBlur: memory first, then its independent caught write.
    /// The host applies the value to its driving motion-blur owner itself.
    pub fn set_motion_blur(&mut self, on: bool) -> Persistence {
        let outcome = self.prefs.edit(PreferenceEdit::MotionBlur(on), &mut self.store);
        self.persistence(outcome)
    }
    /// Stored Source graphics keys (`graphics`, `graphicsCustom`,
    /// `reflections`, `water`) as Source reads them.
    pub fn launch_graphics(&mut self,choice:Option<sop_app::persistence::graphics::Choice>,water:Option<bool>){
        self.prefs.graphics.apply_launch(choice,water);
    }
    pub fn save_quality_preset(&mut self) -> Persistence {
        let outcome = self.prefs.graphics.save_preset(&mut self.store);
        self.persistence(outcome)
    }
    pub fn saved_quality(&self) -> Result<sop_app::persistence::graphics::GraphicsPrefs, &'static str> {
        self.prefs.graphics.preset_candidate(&self.store)
    }
    pub fn graphics(&self) -> &sop_app::persistence::graphics::GraphicsPrefs {
        &self.prefs.graphics
    }
    /// Called only after actual Native Auto admission; tier changes remain
    /// process-session state and never write Source graphicsCustom/graphics.
    pub(crate) fn claim_auto_slow_hint(&mut self,level:bool)->bool{let key=if level{"slow-hint-level"}else{"slow-hint"};if self.store.get_item(key).ok().flatten().as_deref()==Some("seen"){false}else{let _=self.store.set_item(key,"seen");true}}
    pub(crate) fn publish_auto_session(&mut self,inputs:sop_app::persistence::graphics::Effective,active_half:bool)->Result<(),&'static str>{self.prefs.graphics.admit_auto_session(inputs,active_half)}
    pub(crate) fn select_auto_session(&mut self,selection:sop_app::persistence::graphics::auto::Selection,session:&mut sop_app::persistence::graphics::auto::Session)->Persistence{
        let outcome=selection.accept(&mut self.prefs.graphics,session,&mut self.store);self.persistence(outcome)
    }
    pub fn set_manual_quality(&mut self,prefs:sop_app::persistence::graphics::GraphicsPrefs,write_custom:bool)->Persistence{
        let outcome=if write_custom {
            self.prefs.graphics.accept_custom_candidate(prefs,&mut self.store)
        } else {
            self.prefs.graphics.accept_manual_choice(prefs,&mut self.store)
        };
        self.persistence(outcome)
    }
    /// Source setCustom: memory first, then its caught writes (`graphics`
    /// when Custom is newly chosen, then `graphicsCustom`). The host applies
    /// the effect through its owners before calling this.
    pub fn set_graphics_custom(&mut self, change: sop_app::persistence::graphics::CustomEdit) -> Persistence {
        let outcome = self.prefs.edit(PreferenceEdit::GraphicsCustom(change), &mut self.store);
        self.persistence(outcome)
    }
    /// Called only after the actual same-device shadow publication succeeded.
    pub fn set_shadow(&mut self, edit:sop_app::persistence::graphics::ShadowEdit)->Persistence {
        let outcome=self.prefs.edit(PreferenceEdit::Shadows(edit),&mut self.store);
        self.persistence(outcome)
    }
    pub fn set_above(&mut self,on:bool)->Persistence{let outcome=self.prefs.edit(PreferenceEdit::Above(on),&mut self.store);self.persistence(outcome)}
    pub fn set_street_detail(&mut self,on:bool)->Persistence{let outcome=self.prefs.edit(PreferenceEdit::StreetDetail(on),&mut self.store);self.persistence(outcome)}
    pub fn set_view_distance(&mut self,chip:u8)->Persistence{let outcome=self.prefs.edit(PreferenceEdit::StreetDistance(chip),&mut self.store);self.persistence(outcome)}
    pub fn set_textures(&mut self,half:bool)->Persistence{let outcome=self.prefs.edit(PreferenceEdit::Textures(half),&mut self.store);self.persistence(outcome)}
    pub fn set_probe(&mut self,on:bool)->Persistence{let outcome=self.prefs.edit(PreferenceEdit::Probe(on),&mut self.store);self.persistence(outcome)}
    pub fn set_population(&mut self,edit:sop_app::persistence::graphics::PopulationEdit)->Persistence{let outcome=self.prefs.edit(PreferenceEdit::Population(edit),&mut self.store);self.persistence(outcome)}
    pub fn set_people_shadows(&mut self,simple:bool)->Persistence{let outcome=self.prefs.edit(PreferenceEdit::PeopleShadows(simple),&mut self.store);self.persistence(outcome)}
    pub fn set_samples(&mut self,samples:u32)->Persistence{let outcome=self.prefs.edit(PreferenceEdit::Samples(samples),&mut self.store);self.persistence(outcome)}
    pub fn set_sharpness(&mut self,chip:u8)->Persistence{let outcome=self.prefs.edit(PreferenceEdit::Sharpness(chip),&mut self.store);self.persistence(outcome)}
    pub fn set_filtering(&mut self,chip:u8)->Persistence{let outcome=self.prefs.edit(PreferenceEdit::Filtering(chip),&mut self.store);self.persistence(outcome)}
    pub fn set_light_fx(&mut self,on:bool)->Persistence{let outcome=self.prefs.edit(PreferenceEdit::LightFx(on),&mut self.store);self.persistence(outcome)}
    pub fn set_canopy(&mut self,on:bool)->Persistence{let outcome=self.prefs.edit(PreferenceEdit::Canopy(on),&mut self.store);self.persistence(outcome)}
    pub fn set_roof(&mut self,change:sop_app::persistence::graphics::RoofEdit)->Persistence{let outcome=self.prefs.edit(PreferenceEdit::Roof(change),&mut self.store);self.persistence(outcome)}
    pub fn set_ground_fine(&mut self,fine:u8)->Persistence{let outcome=self.prefs.edit(PreferenceEdit::GroundFine(fine),&mut self.store);self.persistence(outcome)}
    pub fn set_look(&mut self,on:bool)->Persistence{let outcome=self.prefs.edit(PreferenceEdit::Look(on),&mut self.store);self.persistence(outcome)}
    pub fn set_close_relief(&mut self,on:bool)->Persistence{
        let outcome=self.prefs.edit(PreferenceEdit::CloseRelief(on),&mut self.store);self.persistence(outcome)
    }
    /// Source setWater: memory first, then its caught on/off write.
    pub fn set_water(&mut self,on:bool)->Persistence{
        let outcome=self.prefs.edit(PreferenceEdit::Water(on),&mut self.store);self.persistence(outcome)
    }
    /// Source setReflections: memory first, then its caught write.
    pub fn set_reflections(&mut self, r: sop_app::persistence::graphics::Reflections) -> Persistence {
        let outcome = self.prefs.edit(PreferenceEdit::Reflections(r), &mut self.store);
        self.persistence(outcome)
    }
    /// Source savedCharacter() as loaded (an unknown stored name reads None).
    pub fn character(&self) -> sop_app::character::Character {
        self.prefs.character
    }
    /// Source saveCharacter: memory first, then its caught write of the exact
    /// AVATARS name, or the key removed for someone new each game. The host
    /// dresses the player itself.
    pub fn set_character(&mut self, c: sop_app::character::Character) -> Persistence {
        let outcome = self.prefs.edit(PreferenceEdit::Character(c), &mut self.store);
        self.persistence(outcome)
    }
    /// Source cameraChoice.set persistence (playerView). The host changes the
    /// actual camera itself; VR is never written by a native control.
    pub fn set_view(&mut self, view: preferences::SourceView) -> Persistence {
        debug_assert!(view != preferences::SourceView::Vr);
        let outcome = self.prefs.edit(PreferenceEdit::View(view), &mut self.store);
        self.persistence(outcome)
    }
    pub fn startup_language(&self) -> preferences::Lang {
        self.prefs.lang
    }
    /// A launch or profile camera replaces TPV. An imported VR intent keeps TPV.
    pub fn startup_view(&self) -> Option<sop_core::play::View> {
        self.prefs.startup_view()
    }
    /// Canonical observed store, reused by source Radio construction/actions.
    /// No second profile/schema or unobserved write path is introduced.
    #[allow(dead_code, reason = "Live radio host wiring is integration-owned")]
    pub fn radio_store(&mut self) -> &mut impl Storage<Error = S::Error> {
        &mut self.store
    }
    /// Source Sound.radioOn reads actual station presence while attached. This
    /// updates that view only, without writing or rereading the stored intent.
    #[allow(dead_code, reason = "Live radio host wiring is integration-owned")]
    pub fn observe_radio(&mut self, radio: &audio::LiveRadio) -> Receipt {
        self.prefs.audio.radio_on = radio.on();
        Receipt {
            persistence: match self.mode {
                ProfileMode::Disabled => Persistence::Disabled,
                _ => match radio.persistence() {
                    PersistenceOutcome::NotNeeded => Persistence::Unchanged,
                    PersistenceOutcome::Stored => Persistence::Stored,
                    PersistenceOutcome::Failed => Persistence::Failed,
                },
            },
            runtime: RuntimeOutcome::RadioApplied,
            context: ContextRequest::None,
            host_sync_required: false,
        }
    }
    /// Attached Radio owns exact source memory/store/effect ordering (including
    /// source set()'s writes). The backend-absent apply(Radio) path is unchanged.
    #[allow(dead_code, reason = "Live radio host wiring is integration-owned")]
    pub fn set_radio(
        &mut self,
        on: bool,
        radio: &mut audio::LiveRadio,
        sound: &mut audio::Sound,
    ) -> Result<Receipt, Error> {
        if !self.attached {
            return Err(Error::RadioNotAttached);
        }
        match radio.apply(audio::RadioCommand::Set(on), sound, &mut self.store) {
            Ok(_) => {}
            Err(error @ audio::RadioError::Source(sop_app::sound::radio::Error::Resource(_))) => {
                return Ok(Receipt {
                    persistence: Persistence::Unchanged,
                    runtime: RuntimeOutcome::RadioRejected(error),
                    context: ContextRequest::None,
                    host_sync_required: false,
                });
            }
            Err(error) => return Err(Error::Radio(error)),
        }
        Ok(self.observe_radio(radio))
    }
    pub fn profile_mode(&self) -> ProfileMode {
        self.mode
    }
    pub fn open_error(&self) -> Option<&str> {
        self.open_error.as_deref()
    }
    pub fn diagnostics(&self) -> StorageDiagnostics {
        self.store.diagnostics.borrow().clone()
    }
    pub fn can_create_context(&self) -> bool {
        !self.force_mute
    }
    pub fn attached(&self) -> bool {
        self.attached
    }
    pub fn effective_on(&self) -> bool {
        self.prefs.audio.on && !self.force_mute
    }
    pub fn initial_mix(&self) -> InitialMix {
        InitialMix {
            volumes: audio::MixVolumes(self.prefs.audio.volumes.map(|v| v as f32)),
            anc: self.prefs.audio.anc,
            effective_on: self.effective_on(),
        }
    }
    /// `used` must be the exact config passed to this actual Sound constructor.
    /// Matching attachment performs no writes or parameter automation replay.
    pub fn attach(&mut self, sound: &audio::Sound, used: InitialMix) -> Result<(), Error> {
        self.attach_parameters(sound, used)
    }
    fn attach_parameters(
        &mut self,
        _sound: &dyn Parameters,
        used: InitialMix,
    ) -> Result<(), Error> {
        if self.force_mute {
            return Err(Error::ForcedMuteNoContext);
        }
        if !used.same(self.initial_mix()) {
            return Err(Error::StaleInitialMix);
        }
        self.attached = true;
        Ok(())
    }
    pub fn detach(&mut self) {
        self.attached = false;
    }
    pub fn apply(
        &mut self,
        edit: PreferenceEdit,
        clock: &mut SourceContextClock,
        sound: Option<&audio::Sound>,
    ) -> Result<Receipt, Error> {
        self.apply_parameters(edit, clock, sound.map(|s| s as &dyn Parameters))
    }
    pub fn set_sound(
        &mut self,
        on: bool,
        clock: &mut SourceContextClock,
        sound: Option<&audio::Sound>,
    ) -> Result<Receipt, Error> {
        if clock.on() != self.prefs.audio.on {
            return Err(Error::ClockIntentMismatch);
        }
        if self.prefs.audio.on == on {
            return Ok(Receipt {
                persistence: Persistence::Unchanged,
                runtime: RuntimeOutcome::Unchanged,
                context: ContextRequest::None,
                host_sync_required: false,
            });
        }
        self.apply(PreferenceEdit::ToggleSound, clock, sound)
    }
    fn apply_parameters(
        &mut self,
        edit: PreferenceEdit,
        clock: &mut SourceContextClock,
        sound: Option<&dyn Parameters>,
    ) -> Result<Receipt, Error> {
        match edit {
            PreferenceEdit::ToggleSound => {
                if clock.on() != self.prefs.audio.on {
                    return Err(Error::ClockIntentMismatch);
                }
            }
            PreferenceEdit::Volume(_, v) => {
                if !v.is_finite() {
                    return Err(Error::NonFiniteVolume);
                }
            }
            PreferenceEdit::Anc(_) | PreferenceEdit::Radio(_) => {}
            _ => return Err(Error::UnsupportedControl),
        }
        let persisted = self.prefs.edit(edit, &mut self.store);
        let persistence = match self.mode {
            ProfileMode::Disabled => Persistence::Disabled,
            _ => match persisted {
                PersistenceOutcome::NotNeeded => Persistence::Unchanged,
                PersistenceOutcome::Stored => Persistence::Stored,
                PersistenceOutcome::Failed => Persistence::Failed,
            },
        };
        let sound = if self.attached { sound } else { None };
        let mut context = ContextRequest::None;
        let mut host_sync_required = false;
        let runtime = match edit {
            PreferenceEdit::ToggleSound => {
                host_sync_required = true;
                let runtime = sound.map_or(RuntimeOutcome::NotAttached, |s| {
                    RuntimeOutcome::Parameter(s.on(self.effective_on()))
                });
                let request = clock.toggle();
                debug_assert_eq!(clock.on(), self.prefs.audio.on);
                if !self.force_mute
                    && matches!(runtime, RuntimeOutcome::Parameter(audio::MixSubmit::Queued))
                {
                    context = request;
                }
                runtime
            }
            PreferenceEdit::Volume(bus, _) => sound.map_or(RuntimeOutcome::NotAttached, |s| {
                RuntimeOutcome::Parameter(
                    s.volume(bus_id(bus), self.prefs.audio.volume(bus) as f32),
                )
            }),
            PreferenceEdit::Anc(on) => sound.map_or(RuntimeOutcome::NotAttached, |s| {
                RuntimeOutcome::Parameter(s.anc(on))
            }),
            PreferenceEdit::Radio(_) => RuntimeOutcome::RadioUnavailable,
            _ => unreachable!("supported controls were checked before mutation"),
        };
        Ok(Receipt {
            persistence,
            runtime,
            context,
            host_sync_required,
        })
    }
}
fn bus_id(bus: preferences::Bus) -> audio::Bus {
    use preferences::Bus as P;
    match bus {
        P::Engine => audio::Bus::Engine,
        P::Tyres => audio::Bus::Tyres,
        P::Traffic => audio::Bus::Traffic,
        P::Horns => audio::Bus::Horns,
        P::Trams => audio::Bus::Trams,
        P::City => audio::Bus::City,
        P::Weather => audio::Bus::Weather,
        P::Radio => audio::Bus::Radio,
        P::Bangs => audio::Bus::Bangs,
    }
}

#[cfg(test)]
#[path = "native_audio_preferences/tests.rs"]
mod tests;
