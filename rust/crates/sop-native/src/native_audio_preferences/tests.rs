use super::*;

#[test]
fn fullscreen_defaults_on_and_remembers_the_desktop_toggle() {
    let mut session = loaded(Store::default());
    assert!(session.fullscreen());
    for on in [false, true] {
        session.save_fullscreen(on);
        session = loaded(session.store.inner);
        assert_eq!(session.fullscreen(), on);
    }
}

#[test]
fn remember_measured_load_stages_without_replacing_other_times_on_io_failure(){
    use sop_app::load_progress::{Progress,Stage,START};
    let mut store=Store::default();
    store.map.insert("loadTimes".into(),r#"{"move":700,"map":800}"#.into());
    let mut prefs=loaded(store);
    let mut progress=Progress::new(&START,prefs.load_times().as_deref());
    progress.begin(Stage::Map,0.);
    progress.finish(420.);
    prefs.save_load_times(&progress);
    let expected=prefs.load_times().unwrap();
    let v:Value=serde_json::from_str(&expected).unwrap();
    assert_eq!(v["map"],420.);
    assert_eq!(v["move"],700);
    prefs.store.inner.read_fail.insert("loadTimes".into());
    prefs.save_load_times(&Progress::new(&START,None));
    assert_eq!(prefs.store.inner.map["loadTimes"],expected);
    prefs.store.inner.read_fail.clear();
    prefs.store.inner.write_fail.insert("loadTimes".into());
    progress.begin(Stage::Graphics,450.);
    progress.finish(910.);
    prefs.save_load_times(&progress);
    assert_eq!(prefs.load_times().unwrap(),expected);
}

#[test]
fn help_fold_uses_its_own_source_key_across_restarts() {
    let mut session = loaded(Store::default());
    assert!(!session.help_folded());
    assert_eq!(session.toggle_help(), Persistence::Stored);
    assert_eq!(session.store.inner.map["help-folded"], "1");
    let mut restored = loaded(session.store.inner);
    assert!(restored.help_folded());
    assert_eq!(restored.toggle_help(), Persistence::Stored);
    assert_eq!(restored.store.inner.map["help-folded"], "");
    restored.store.inner.write_fail.insert("help-folded".into());
    assert_eq!(restored.toggle_help(), Persistence::Failed);
    assert!(restored.help_folded());
    assert!(!loaded(restored.store.inner).help_folded());
}
#[test]
fn explicit_camera_choices_round_trip_and_failed_edits_keep_the_previous_disk_choice() {
    use preferences::SourceView;
    use sop_core::play::View;
    let mut session = loaded(Store::default());
    for (view, key) in [(View::Overhead, "overhead"), (View::Eye, "first"), (View::Third, "third")] {
        assert_eq!(session.set_view(SourceView::from_native(view)), Persistence::Stored);
        assert_eq!(session.store.inner.map["playerView"], key);
        session = loaded(session.store.inner);
        assert_eq!(session.startup_view(), Some(view));
    }
    session.store.inner.write_fail.insert("playerView".into());
    assert_eq!(session.set_view(SourceView::First), Persistence::Failed);
    // startup_view deliberately reports only values read at startup.
    assert_eq!(session.prefs.view, SourceView::First);
    assert_eq!(loaded(session.store.inner).startup_view(), Some(View::Third));
}

#[test]
fn settings_rows_use_source_minimap_view_keys_and_keep_crash_value() {
    use preferences::SourceView;
    use sop_core::play::View;
    let mut store = Store::default();
    store.map.insert("crashSlowMo".into(), "on".into());
    store.map.insert("source-unowned".into(), "unchanged".into());
    let mut session = loaded(store);
    assert!(session.minimap(), "absent Source minimap key is on");
    assert!(session.crash_slow_mo());
    assert_eq!(session.startup_view(), None, "Source default keeps native TPV");
    assert_eq!(session.set_minimap(false), Persistence::Stored);
    assert!(!session.minimap());
    assert_eq!(session.store.inner.map["minimap"], "off");
    assert_eq!(session.set_view(SourceView::Overhead), Persistence::Stored);
    assert_eq!(session.store.inner.map["playerView"], "overhead");
    assert_eq!(session.store.inner.map["crashSlowMo"], "on", "other edits preserve crash choice");
    assert_eq!(session.set_crash_slow_mo(false),Persistence::Stored);
    session.store.inner.write_fail.insert("crashSlowMo".into());
    assert_eq!(session.set_crash_slow_mo(true),Persistence::Failed);
    assert!(session.crash_slow_mo());
    assert_eq!(session.store.inner.map["crashSlowMo"],"off");
    assert_eq!(session.store.inner.map["source-unowned"], "unchanged");
    session.store.inner.write_fail.insert("minimap".into());
    assert_eq!(session.set_minimap(true), Persistence::Failed);
    assert!(session.minimap(), "Source applies in memory before a failed write");
    session.store.inner.write_fail.clear();
    let reloaded = loaded(std::mem::take(&mut session.store.inner));
    assert!(!reloaded.crash_slow_mo());
    assert!(!reloaded.minimap(), "failed write left the stored off value");
    assert_eq!(reloaded.startup_view(), Some(View::Overhead));
    let mut vr = Store::default();
    vr.map.insert("playerView".into(), "vr".into());
    assert_eq!(loaded(vr).startup_view(), None, "imported VR keeps native TPV");
    let mut first = Store::default();
    first.map.insert("playerView".into(), "first".into());
    first.map.insert("minimap".into(), "off".into());
    let first = loaded(first);
    assert_eq!(first.startup_view(), Some(View::Eye));
    assert!(!first.minimap());
}
#[test]
fn touch_drive_defaults_to_pedals_and_keeps_memory_on_failed_write() {
    let mut session = loaded(Store::default());
    assert!(!session.touch_stick());
    assert_eq!(session.set_touch_stick(true), Persistence::Stored);
    assert_eq!(session.store.inner.map["touchDrive"], "stick");
    session.store.inner.write_fail.insert("touchDrive".into());
    assert_eq!(session.set_touch_stick(false), Persistence::Failed);
    assert!(!session.touch_stick());
    session.store.inner.write_fail.clear();
    let mut restored = loaded(std::mem::take(&mut session.store.inner));
    assert!(restored.touch_stick());
    assert_eq!(restored.set_touch_stick(false), Persistence::Stored);
    assert_eq!(restored.store.inner.map["touchDrive"], "pedals");
}

#[test]
fn haptics_uses_source_key_default_on_memory_first_and_survives_reload() {
    let mut store = Store::default();
    store.map.insert("source-unowned".into(), "unchanged".into());
    let mut session = loaded(store);
    assert!(session.haptics(), "absent Source haptics key is on");
    assert_eq!(session.set_haptics(false), Persistence::Stored);
    assert!(!session.haptics());
    assert_eq!(session.store.inner.map["haptics"], "off");
    session.store.inner.write_fail.insert("haptics".into());
    assert_eq!(session.set_haptics(true), Persistence::Failed);
    assert!(session.haptics(), "Source applies in memory before a failed write");
    session.store.inner.write_fail.clear();
    let reloaded = loaded(std::mem::take(&mut session.store.inner));
    assert!(!reloaded.haptics(), "failed write left the stored off value");
    assert_eq!(reloaded.store.inner.map["source-unowned"], "unchanged");
    let mut blocked = Store::default();
    blocked.map.insert("haptics".into(), "off".into());
    blocked.read_fail.insert("haptics".into());
    assert!(loaded(blocked).haptics(), "Source: unreadable storage stays on");
    let mut other = Store::default();
    other.map.insert("haptics".into(), "maybe".into());
    assert!(loaded(other).haptics(), "only 'off' turns it off");
}
#[test]
fn motion_blur_uses_source_key_memory_first_and_survives_reload() {
    let mut store = Store::default();
    store.map.insert("source-unowned".into(), "unchanged".into());
    let mut session = loaded(store);
    assert!(session.motion_blur(), "absent Source motionBlur is on");
    assert!(session.store.inner.writes.is_empty(), "load wrote a preference");
    assert_eq!(session.set_motion_blur(false), Persistence::Stored);
    assert!(!session.motion_blur());
    assert_eq!(session.store.inner.map["motionBlur"], "off");
    session.store.inner.write_fail.insert("motionBlur".into());
    assert_eq!(session.set_motion_blur(true), Persistence::Failed);
    assert!(session.motion_blur(), "Source applies in memory before a failed write");
    session.store.inner.write_fail.clear();
    assert_eq!(session.store.inner.map["source-unowned"], "unchanged");
    let reloaded = loaded(std::mem::take(&mut session.store.inner));
    assert!(!reloaded.motion_blur(), "failed write left the stored off value");
}
#[test]
fn first_person_same_owner_preserves_motion_vr_other_keys_and_failed_write_memory() {
    use preferences::{FirstPersonEdit, Motion};
    let mut store = Store::default();
    store.map.insert(
        "firstPersonOptions".into(),
        r#"{"fov":61,"sensitivity":135,"motion":"steady","vrShortView":true}"#.into(),
    );
    store.map.insert("mix".into(), r#"{"engine":1.35}"#.into());
    store.map.insert("lang".into(), "cs".into());
    store
        .map
        .insert("source-unowned".into(), "unchanged".into());
    let mut session = loaded(store);
    assert!(session.store.inner.writes.is_empty());
    let audio_before = snapshot(session.audio());
    assert_eq!(
        session.apply_first_person(FirstPersonEdit {
            fov: Some(200.),
            ..Default::default()
        }),
        Ok(Persistence::Stored)
    );
    assert_eq!(session.first_person().fov, 80.);
    assert_eq!(session.first_person().sensitivity, 135.);
    assert_eq!(session.first_person().motion, Motion::Steady);
    assert!(session.first_person().vr_short_view);
    assert_eq!(session.store.inner.writes.len(), 1);
    assert_eq!(session.store.inner.writes[0]["key"], "firstPersonOptions");
    let encoded = &session.store.inner.map["firstPersonOptions"];
    assert_eq!(
        serde_json::from_str::<Value>(encoded).unwrap(),
        json!({"fov":80.,"sensitivity":135.,"motion":"steady","vrShortView":true})
    );
    assert_eq!(session.store.inner.map["source-unowned"], "unchanged");
    assert_eq!(session.store.inner.map["lang"], "cs");
    assert_eq!(snapshot(session.audio()), audio_before);
    session
        .store
        .inner
        .write_fail
        .insert("firstPersonOptions".into());
    assert_eq!(
        session.apply_first_person(FirstPersonEdit {
            sensitivity: Some(24.4),
            ..Default::default()
        }),
        Ok(Persistence::Failed)
    );
    assert_eq!(session.first_person().sensitivity, 25.);
    assert!(session.diagnostics().last_write_error.is_some());
    assert_eq!(session.first_person().motion, Motion::Steady);
    assert!(session.first_person().vr_short_view);
    let writes = session.store.inner.writes.len();
    assert_eq!(
        session.apply_first_person(FirstPersonEdit {
            fov: Some(f64::NAN),
            sensitivity: Some(150.),
            ..Default::default()
        }),
        Err(Error::NonFiniteFirstPerson)
    );
    assert_eq!(session.first_person().sensitivity, 25.);
    assert_eq!(session.store.inner.writes.len(), writes);
    session.store.inner.write_fail.clear();
    let reloaded = loaded(std::mem::take(&mut session.store.inner));
    assert_eq!(reloaded.first_person().fov, 80.);
    assert_eq!(
        reloaded.first_person().sensitivity,
        135.,
        "failed preference write must not appear persisted"
    );
    let mut disabled = Session::load(None, false, context());
    assert_eq!(
        disabled.apply_first_person(FirstPersonEdit {
            fov: Some(60.),
            ..Default::default()
        }),
        Ok(Persistence::Disabled)
    );
    assert_eq!(disabled.first_person().fov, 60.);
}
#[test]
fn live_policy_notifies_after_storage_and_rejects_queue_pressure_before_writing() {
    use sop_app::persistence::radio_preferences::{Change, Distribution, KEY, RadioPreferences, STATION_IDS};
    use sop_app::persistence::preferences::PersistenceOutcome;
    let mut prefs = loaded(Store::default());
    let initial = prefs.initial_mix();
    let mut prepared = audio::PreparedLiveRadio::new(prefs.radio_store()).unwrap();
    let (mut sound, voice, owner) = audio::radio_test_support::context(
        initial.volumes, initial.anc, initial.effective_on,
        |c: audio::RadioConstruction<'_>| prepared.attach(c, prefs.radio_store(), false),
    );
    let mut radio = prepared.finish(owner).unwrap();
    prefs.attach(&sound, initial).unwrap();
    prefs.store.inner.writes.clear();
    let first = radio.station_index().unwrap() as usize;
    let change = Change::Allowed { id: STATION_IDS[first], allowed: false };
    assert_eq!(radio.edit_stations(change,&mut sound,prefs.radio_store()),Ok(PersistenceOutcome::Stored));
    assert_ne!(radio.station_index(),Some(first as i32));
    assert!(!radio.station_policy().allowed[first]);
    assert_eq!(RadioPreferences::load(prefs.radio_store()).unwrap().policy(),radio.station_policy());
    prefs.store.inner.write_fail.insert(KEY.into());
    assert_eq!(radio.edit_stations(Change::Distribution(Distribution::Audience),&mut sound,prefs.radio_store()), Ok(PersistenceOutcome::Failed));
    let before = radio.station_policy();
    assert_eq!(before.distribution,Distribution::Audience);
    assert_eq!(RadioPreferences::load(prefs.radio_store()).unwrap().policy().distribution, Distribution::Random);
    assert_eq!(prefs.store.inner.writes.len(),2);
    radio.test_queue_full();
    assert!(radio.edit_stations(Change::Distribution(Distribution::Random),&mut sound,prefs.radio_store()).is_err());
    assert_eq!(prefs.store.inner.writes.len(),2);
    assert_eq!(radio.station_policy(),before);
    drop(voice);
    radio.retire(sound).run();
}
#[test]
fn attached_radio_uses_actual_source_writes_memory_on_failure_and_no_readback_or_full_retry() {
    let mut prefs = loaded(Store::default());
    let initial = prefs.initial_mix();
    let mut prepared = audio::PreparedLiveRadio::new(prefs.radio_store()).unwrap();
    let (mut sound, voice, owner) = audio::radio_test_support::context(
        initial.volumes,
        initial.anc,
        initial.effective_on,
        |c: audio::RadioConstruction<'_>| prepared.attach(c, prefs.radio_store(), false),
    );
    let mut radio = prepared.finish(owner).unwrap();
    prefs.attach(&sound, initial).unwrap();
    prefs.store.inner.writes.clear();
    let receipt = prefs.set_radio(false, &mut radio, &mut sound).unwrap();
    assert_eq!(receipt.runtime, RuntimeOutcome::RadioApplied);
    assert_eq!(receipt.persistence, Persistence::Stored);
    assert_eq!(
        prefs.store.inner.writes.len(),
        2,
        "extra preference-layer write before source Set"
    );
    assert!(!prefs.audio().radio_on);
    assert!(!radio.intent());
    prefs.store.inner.writes.clear();
    prefs.store.inner.write_fail.insert("radio".into());
    let receipt = prefs.set_radio(true, &mut radio, &mut sound).unwrap();
    assert_eq!(receipt.persistence, Persistence::Failed);
    assert_eq!(prefs.store.inner.writes.len(), 2);
    assert!(prefs.audio().radio_on && radio.on() && radio.intent());
    assert_eq!(
        prefs.store.inner.map.get("radio").map(String::as_str),
        Some("off")
    );
    prefs.observe_radio(&radio);
    assert!(
        prefs.audio().radio_on,
        "attached getter reread failed storage"
    );
    assert_eq!(prefs.store.inner.writes.len(), 2);
    radio.test_queue_full();
    let receipt = prefs.set_radio(false, &mut radio, &mut sound).unwrap();
    assert!(matches!(receipt.runtime, RuntimeOutcome::RadioRejected(_)));
    assert_eq!(receipt.persistence, Persistence::Unchanged);
    assert_eq!(prefs.store.inner.writes.len(), 2);
    assert!(prefs.audio().radio_on && radio.on());
    drop(voice);
    radio.retire(sound).run();
}
use preferences::{Bus, ViewFlags};
use serde_json::{Value, json};
use sop_app::sound::ContextState;
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

#[derive(Default)]
struct Store {
    map: BTreeMap<String, String>,
    read_fail: BTreeSet<String>,
    write_fail: BTreeSet<String>,
    writes: Vec<Value>,
    log: Rc<RefCell<Vec<String>>>,
}
impl Storage for Store {
    type Error = &'static str;
    fn length(&self) -> Result<usize, Self::Error> {
        Ok(self.map.len())
    }
    fn key(&self, i: usize) -> Result<Option<String>, Self::Error> {
        Ok(self.map.keys().nth(i).cloned())
    }
    fn get_item(&self, k: &str) -> Result<Option<String>, Self::Error> {
        if self.read_fail.contains(k) {
            Err("blocked read")
        } else {
            Ok(self.map.get(k).cloned())
        }
    }
    fn set_item(&mut self, k: &str, v: &str) -> Result<(), Self::Error> {
        let ok = !self.write_fail.contains(k);
        self.log.borrow_mut().push(format!("store:{k}"));
        self.writes.push(json!({"key":k,"value":v,"ok":ok}));
        if !ok {
            return Err("blocked write");
        }
        self.map.insert(k.into(), v.into());
        Ok(())
    }
    fn remove_item(&mut self, k: &str) -> Result<(), Self::Error> {
        self.map.remove(k);
        Ok(())
    }
}
fn context() -> LoadContext<'static> {
    LoadContext {
        lang_query: None,
        host_language: "en-GB",
        view_flags: ViewFlags::default(),
    }
}
fn store_case(case: &Value) -> Store {
    let mut s = Store::default();
    for e in case["entries"].as_array().into_iter().flatten() {
        s.map
            .insert(e[0].as_str().unwrap().into(), e[1].as_str().unwrap().into());
    }
    for k in case["read_fail"].as_array().into_iter().flatten() {
        s.read_fail.insert(k.as_str().unwrap().into());
    }
    for k in case["write_fail"].as_array().into_iter().flatten() {
        s.write_fail.insert(k.as_str().unwrap().into());
    }
    s
}
fn snapshot(p: &AudioPrefs) -> Value {
    let volumes = preferences::BUSES
        .into_iter()
        .map(|b| (b.as_str().into(), json!(p.volume(b))))
        .collect::<serde_json::Map<_, _>>();
    json!({"on":p.on,"volumes":volumes,"anc":p.anc,"radio_on":p.radio_on})
}
fn equal(a: &Value, b: &Value) {
    if let (Some(a), Some(b)) = (a.as_f64(), b.as_f64()) {
        assert_eq!(a.to_bits(), b.to_bits());
    } else if let (Some(a), Some(b)) = (a.as_object(), b.as_object()) {
        assert_eq!(a.len(), b.len());
        for (k, v) in b {
            equal(&a[k], v);
        }
    } else if let (Some(a), Some(b)) = (a.as_array(), b.as_array()) {
        assert_eq!(a.len(), b.len());
        for (a, b) in a.iter().zip(b) {
            equal(a, b);
        }
    } else {
        assert_eq!(a, b);
    }
}
fn assert_writes(actual: &[Value], expected: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    for (a, b) in actual.iter().zip(expected) {
        assert_eq!(a["key"], b["key"]);
        assert_eq!(a["ok"], b["ok"]);
        if a["key"] == "mix" {
            equal(
                &serde_json::from_str::<Value>(a["value"].as_str().unwrap()).unwrap(),
                &serde_json::from_str::<Value>(b["value"].as_str().unwrap()).unwrap(),
            );
        } else {
            assert_eq!(a["value"], b["value"]);
        }
    }
}
struct Sink {
    log: Rc<RefCell<Vec<String>>>,
    result: Cell<audio::MixSubmit>,
}
use std::cell::Cell;
impl Sink {
    fn new(log: Rc<RefCell<Vec<String>>>) -> Self {
        Self {
            log,
            result: Cell::new(audio::MixSubmit::Queued),
        }
    }
}
impl Parameters for Sink {
    fn volume(&self, b: audio::Bus, v: f32) -> audio::MixSubmit {
        self.log.borrow_mut().push(format!("volume:{b:?}:{v}"));
        self.result.get()
    }
    fn anc(&self, on: bool) -> audio::MixSubmit {
        self.log.borrow_mut().push(format!("anc:{on}"));
        self.result.get()
    }
    fn on(&self, on: bool) -> audio::MixSubmit {
        self.log.borrow_mut().push(format!("on:{on}"));
        self.result.get()
    }
}
fn loaded(store: Store) -> Session<Store> {
    Session::from_store(store, ProfileMode::Ready, None, false, context())
}
#[test]
fn beta_preference_is_independent_and_denial_keeps_next_launch_eligible(){
    for blocked in [false,true]{
        let mut store=Store::default();
        store.map.insert("character".into(),"existing".into());
        if blocked{store.write_fail.insert("beta-note".into());}
        let mut session=loaded(store);
        assert!(!session.beta_seen());
        session.beta_shown();
        assert_eq!(session.beta_seen(),!blocked);
        assert_eq!(session.store.inner.map["character"],"existing");
        let reopened=loaded(session.store.inner);
        assert_eq!(reopened.beta_seen(),!blocked);
    }
}

fn command(e: &Value) -> PreferenceEdit {
    match e["op"].as_str().unwrap() {
        "toggle" => PreferenceEdit::ToggleSound,
        "volume" => PreferenceEdit::Volume(
            Bus::parse(e["bus"].as_str().unwrap()).unwrap(),
            e["value"].as_f64().unwrap(),
        ),
        "anc" => PreferenceEdit::Anc(e["value"].as_bool().unwrap()),
        "radio" => PreferenceEdit::Radio(e["value"].as_bool().unwrap()),
        _ => panic!("not audio"),
    }
}

#[test]
fn all_existing_actual_source_initial_audio_preferences_are_reused_without_writes() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/preferences-hud.json"
    ))
    .unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let s = loaded(store_case(case));
        equal(&snapshot(s.audio()), &case["initial"]["audio"]);
        assert!(s.store.inner.writes.is_empty());
        assert!(!s.attached());
        let used = s.initial_mix();
        assert_eq!(used.anc, s.audio().anc);
        assert_eq!(used.effective_on, s.audio().on);
        for (n, v) in used.volumes.0.into_iter().zip(s.audio().volumes) {
            assert_eq!(n.to_bits(), (v as f32).to_bits());
        }
    }
}
#[test]
fn actual_source_85_live_and_precontext_commands_keep_storage_effect_and_request_order() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../tests/fixtures/native-audio-preferences.json"
    ))
    .unwrap();
    let mut commands = 0;
    for case in fixture["cases"].as_array().unwrap() {
        let mut s = loaded(store_case(case));
        equal(&snapshot(s.audio()), &case["initial"]);
        let sink = Sink::new(s.store.inner.log.clone());
        let mut clock = SourceContextClock::new(s.audio().on);
        let has_context = case["context"].is_string();
        if has_context {
            clock
                .created(
                    44100.,
                    if case["context"] == "running" {
                        ContextState::Running
                    } else {
                        ContextState::NotRunning
                    },
                )
                .unwrap();
            s.attach_parameters(&sink, s.initial_mix()).unwrap();
        }
        assert!(sink.log.borrow().is_empty());
        assert!(s.store.inner.writes.is_empty());
        for step in case["steps"].as_array().unwrap() {
            let edit = command(&step["edit"]);
            let r = s.apply_parameters(edit, &mut clock, Some(&sink)).unwrap();
            commands += 1;
            equal(&snapshot(s.audio()), &step["state"]);
            assert_writes(&s.store.inner.writes, &step["writes"]);
            let failed = step["writes"][0]["ok"] == false;
            assert_eq!(
                r.persistence,
                if failed {
                    Persistence::Failed
                } else {
                    Persistence::Stored
                }
            );
            let radio = matches!(edit, PreferenceEdit::Radio(_));
            assert_eq!(
                r.runtime,
                if radio {
                    RuntimeOutcome::RadioUnavailable
                } else if has_context {
                    RuntimeOutcome::Parameter(audio::MixSubmit::Queued)
                } else {
                    RuntimeOutcome::NotAttached
                }
            );
            assert_eq!(
                r.context,
                if step["effects"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|e| e["resume"] == true)
                {
                    ContextRequest::Resume
                } else {
                    ContextRequest::None
                }
            );
            let log = sink.log.borrow();
            assert!(log[0].starts_with("store:"));
            assert_eq!(log.len(), if has_context && !radio { 2 } else { 1 });
            // Source spies independently show storage before all actual parameter
            // calls and master before resume; source setters remain unchanged.
            let order = step["order"].as_array().unwrap();
            assert!(order[0].as_str().unwrap().starts_with("store:"));
            if r.context == ContextRequest::Resume {
                assert_eq!(order[1], "param:master");
                assert_eq!(order[2], "resume");
            }
            drop(log);
            sink.log.borrow_mut().clear();
            s.store.inner.writes.clear();
        }
    }
    assert_eq!(commands, 85);
}
#[test]
fn matching_attach_is_readonly_stale_config_rejects_and_precontext_edits_feed_constructor() {
    let mut s = loaded(Store::default());
    let sink = Sink::new(s.store.inner.log.clone());
    let old = s.initial_mix();
    let mut clock = SourceContextClock::new(true);
    let r = s
        .apply_parameters(
            PreferenceEdit::Volume(Bus::Engine, 1.234567890123),
            &mut clock,
            Some(&sink),
        )
        .unwrap();
    assert_eq!(r.runtime, RuntimeOutcome::NotAttached);
    assert_eq!(s.audio().volume(Bus::Engine), 1.234567890123);
    assert_eq!(s.attach_parameters(&sink, old), Err(Error::StaleInitialMix));
    assert!(!s.attached());
    sink.log.borrow_mut().clear();
    s.store.inner.writes.clear();
    s.attach_parameters(&sink, s.initial_mix()).unwrap();
    s.attach_parameters(&sink, s.initial_mix()).unwrap();
    assert!(s.attached());
    assert!(sink.log.borrow().is_empty());
    assert!(s.store.inner.writes.is_empty());
    s.detach();
    assert!(!s.attached());
}
#[test]
fn toggle_failure_is_visible_no_resume_retry_and_does_not_fake_observed_context() {
    let mut s = loaded(Store::default());
    let sink = Sink::new(s.store.inner.log.clone());
    let mut clock = SourceContextClock::new(true);
    clock.created(44100., ContextState::NotRunning).unwrap();
    clock.sync_game_pause(true, false);
    s.attach_parameters(&sink, s.initial_mix()).unwrap();
    for result in [
        audio::MixSubmit::Queued,
        audio::MixSubmit::Full,
        audio::MixSubmit::Queued,
        audio::MixSubmit::Queued,
    ] {
        sink.result.set(result);
        let was_on = s.audio().on;
        let r = s
            .apply_parameters(PreferenceEdit::ToggleSound, &mut clock, Some(&sink))
            .unwrap();
        assert_eq!(r.runtime, RuntimeOutcome::Parameter(result));
        assert!(r.host_sync_required);
        assert_eq!(
            r.context,
            if !was_on && result == audio::MixSubmit::Queued {
                ContextRequest::Resume
            } else {
                ContextRequest::None
            }
        );
        assert_eq!(clock.context(), Some(ContextState::NotRunning));
        assert!(clock.last_game_pause());
        assert_eq!(clock.on(), s.audio().on);
    }
    assert_eq!(sink.log.borrow().len(), 8); // exactly store then master, no retry
}
#[test]
fn finite_controls_and_clock_consistency_reject_before_mutation_or_store() {
    let mut s = loaded(Store::default());
    let sink = Sink::new(s.store.inner.log.clone());
    let mut clock = SourceContextClock::new(false);
    assert_eq!(
        s.apply_parameters(PreferenceEdit::ToggleSound, &mut clock, Some(&sink))
            .unwrap_err(),
        Error::ClockIntentMismatch
    );
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            s.apply_parameters(
                PreferenceEdit::Volume(Bus::City, v),
                &mut clock,
                Some(&sink)
            )
            .unwrap_err(),
            Error::NonFiniteVolume
        );
    }
    assert_eq!(
        s.apply_parameters(
            PreferenceEdit::View(preferences::SourceView::Vr),
            &mut clock,
            Some(&sink)
        )
        .unwrap_err(),
        Error::UnsupportedControl
    );
    assert!(s.audio().on);
    assert_eq!(s.audio().volume(Bus::City), 1.);
    assert!(sink.log.borrow().is_empty());
}
#[test]
fn all_nine_bus_ids_are_bound_explicitly_and_repeated_setters_still_apply() {
    let mut s = loaded(Store::default());
    let sink = Sink::new(s.store.inner.log.clone());
    let mut clock = SourceContextClock::new(true);
    s.attach_parameters(&sink, s.initial_mix()).unwrap();
    for b in preferences::BUSES {
        for _ in 0..2 {
            s.apply_parameters(PreferenceEdit::Volume(b, 0.75), &mut clock, Some(&sink))
                .unwrap();
        }
    }
    for _ in 0..2 {
        s.apply_parameters(PreferenceEdit::Anc(false), &mut clock, Some(&sink))
            .unwrap();
    }
    let log = sink.log.borrow();
    assert_eq!(log.len(), 40);
    for (i, b) in preferences::BUSES.into_iter().enumerate() {
        assert_eq!(log[i * 4 + 1], format!("volume:{:?}:0.75", bus_id(b)));
        assert_eq!(log[i * 4 + 3], log[i * 4 + 1]);
    }
    assert_eq!(
        &log[36..],
        &["store:anc", "anc:false", "store:anc", "anc:false"]
    );
}
#[test]
fn disabled_profile_and_force_mute_retain_intent_without_context_or_load_writes() {
    let mut s = Session::load(None, true, context());
    assert_eq!(s.profile_mode(), ProfileMode::Disabled);
    assert!(s.audio().on);
    assert!(!s.effective_on());
    assert!(!s.can_create_context());
    let sink = Sink::new(Default::default());
    assert_eq!(
        s.attach_parameters(&sink, s.initial_mix()),
        Err(Error::ForcedMuteNoContext)
    );
    let mut clock = SourceContextClock::new(true);
    for _ in 0..2 {
        let r = s
            .apply(PreferenceEdit::ToggleSound, &mut clock, None)
            .unwrap();
        assert_eq!(r.persistence, Persistence::Disabled);
        assert_eq!(r.runtime, RuntimeOutcome::NotAttached);
        assert_eq!(r.context, ContextRequest::None);
        assert!(!s.effective_on());
    }
    assert!(s.audio().on);
    assert!(sink.log.borrow().is_empty());
    assert_eq!(clock.context(), None);
    let no_op = s.set_sound(true, &mut clock, None).unwrap();
    assert_eq!(no_op.persistence, Persistence::Unchanged);
    assert!(!no_op.host_sync_required);
    // Forced mute still reads imported intent/mix/ANC/radio, without writes.
    let store = store_case(
        &json!({"entries":[["sound","off"],["mix","{\"city\":1.6}"],["anc","on"],["radio","off"]]}),
    );
    let imported = Session::from_store(store, ProfileMode::Ready, None, true, context());
    assert!(!imported.audio().on);
    assert_eq!(imported.audio().volume(Bus::City), 1.6);
    assert!(imported.audio().anc);
    assert!(!imported.audio().radio_on);
    assert!(imported.store.inner.writes.is_empty());
}
static NEXT: AtomicU64 = AtomicU64::new(0);
fn directory() -> std::path::PathBuf {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.codex-attachments/native-audio-preferences")
        .join(format!(
            "{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
    std::fs::create_dir_all(&p).unwrap();
    p
}
#[test]
fn real_profile_uses_existing_file_keys_and_load_attach_do_not_rewrite_other_settings() {
    let root = directory();
    let mut store = FileStorage::open(&root).unwrap();
    for (k, v) in [
        ("sound", "off"),
        ("mix", "{\"engine\":1.2}"),
        ("anc", "on"),
        ("radio", "off"),
        ("lang", "cs"),
        ("playerView", "vr"),
        ("carHandling", "classic"),
    ] {
        store.set_item(k, v).unwrap();
    }
    let before = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| {
            let p = e.unwrap().path();
            (p.file_name().unwrap().to_owned(), std::fs::read(p).unwrap())
        })
        .collect::<BTreeMap<_, _>>();
    let mut s = Session::load(Some(&root), false, context());
    let sink = Sink::new(Default::default());
    s.attach_parameters(&sink, s.initial_mix()).unwrap();
    assert_eq!(s.profile_mode(), ProfileMode::Ready);
    assert!(!s.audio().on);
    assert!(s.open_error().is_none());
    assert_eq!(s.diagnostics().read_failures, 0);
    let after = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| {
            let p = e.unwrap().path();
            (p.file_name().unwrap().to_owned(), std::fs::read(p).unwrap())
        })
        .collect::<BTreeMap<_, _>>();
    assert_eq!(before, after);
    let mut clock = SourceContextClock::new(false);
    s.apply_parameters(PreferenceEdit::ToggleSound, &mut clock, Some(&sink))
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(root.join("kv-736f756e64.json")).unwrap(),
        ""
    );
    assert_eq!(
        store.get_item("carHandling").unwrap().as_deref(),
        Some("classic")
    );
    assert_eq!(store.get_item("playerView").unwrap().as_deref(), Some("vr"));
}
#[test]
fn real_storage_faults_are_independent_and_parameter_effect_survives_failed_write() {
    let root = directory();
    std::fs::write(root.join("kv-736f756e64.json"), b"off").unwrap();
    std::fs::write(root.join("kv-6d6978.json"), vec![b' '; FILE_BYTES + 1]).unwrap();
    std::fs::write(root.join("kv-616e63.json"), [0xff]).unwrap();
    let mut s = Session::load(Some(&root), false, context());
    assert!(!s.audio().on);
    assert_eq!(s.audio().volumes, [1.; 9]);
    assert!(!s.audio().anc);
    assert_eq!(s.diagnostics().read_failures, 2);
    assert!(s.diagnostics().last_read_error.unwrap().starts_with("anc:"));
    // Block just one canonical key with a directory, without editing another key.
    std::fs::create_dir(root.join("kv-726164696f.json")).unwrap();
    let sink = Sink::new(Default::default());
    s.attach_parameters(&sink, s.initial_mix()).unwrap();
    let mut clock = SourceContextClock::new(false);
    let r = s
        .apply_parameters(PreferenceEdit::Radio(false), &mut clock, Some(&sink))
        .unwrap();
    assert_eq!(r.persistence, Persistence::Failed);
    assert_eq!(r.runtime, RuntimeOutcome::RadioUnavailable);
    assert!(s.audio().radio_on);
    // Oversized existing file isn't silently removed by the loader.
    assert_eq!(
        std::fs::metadata(root.join("kv-6d6978.json"))
            .unwrap()
            .len(),
        (FILE_BYTES + 1) as u64
    );
    let mut failing = Store::default();
    failing.write_fail.insert("anc".into());
    let mut s = loaded(failing);
    let sink = Sink::new(s.store.inner.log.clone());
    s.attach_parameters(&sink, s.initial_mix()).unwrap();
    let mut clock = SourceContextClock::new(true);
    let r = s
        .apply_parameters(PreferenceEdit::Anc(true), &mut clock, Some(&sink))
        .unwrap();
    assert_eq!(r.persistence, Persistence::Failed);
    assert_eq!(
        r.runtime,
        RuntimeOutcome::Parameter(audio::MixSubmit::Queued)
    );
    assert!(s.audio().anc);
    assert_eq!(&*sink.log.borrow(), &["store:anc", "anc:true"]);
    assert!(s.diagnostics().last_write_error.is_some());
    let blocked = directory().join("file");
    std::fs::write(&blocked, b"original").unwrap();
    let s = Session::load(Some(&blocked), false, context());
    assert_eq!(s.profile_mode(), ProfileMode::Unavailable);
    assert!(s.open_error().is_some());
    assert!(s.diagnostics().read_failures >= 4);
    assert_eq!(std::fs::read(blocked).unwrap(), b"original");
}

#[test]
fn language_and_camera_launch_overrides_leave_the_profile_untouched() {
    use preferences::Lang;
    use sop_core::play::View;
    let host = LoadContext { host_language: "cs-CZ", ..context() };
    let p = Session::from_store(Store::default(), ProfileMode::Ready, None, false, host);
    assert_eq!(p.startup_language(), Lang::Cs);
    let mut store = Store::default();
    store.map.insert("lang".into(), "en".into());
    store.map.insert("playerView".into(), "overhead".into());
    for (tps, expected) in [(true, View::Third), (false, View::Eye)] {
        let start = LoadContext {
            lang_query: Some("cs"),
            view_flags: ViewFlags { tps, fps: true, vr: false },
            ..context()
        };
        let session = Session::from_store(store, ProfileMode::Ready, None, false, start);
        assert_eq!(session.startup_view(), Some(expected));
        assert_eq!(session.startup_language(), Lang::Cs);
        store = session.store.inner;
    }
    let restored = loaded(store);
    assert_eq!(restored.startup_language(), Lang::En);
    assert_eq!(restored.startup_view(), Some(View::Overhead));
}

#[test]
fn telemetry_requires_explicit_consent_without_rewriting_the_profile() {
    for value in [None, Some("off"), Some("on"), Some("invalid")] {
        let mut store = Store::default();
        if let Some(value) = value {
            store.map.insert("telemetry".into(), value.into());
        }
        let mut prefs = loaded(store);
        assert_eq!(prefs.statistics_enabled(), value == Some("on"));
        assert_eq!(prefs.store.inner.map.get("telemetry").map(String::as_str), value);
        prefs.set_statistics(true);
        assert!(prefs.statistics_enabled());
        prefs.store.inner.read_fail.insert("telemetry".into());
        assert!(!prefs.statistics_enabled());
        prefs.store.inner.read_fail.clear();
        prefs.set_statistics(false);
        assert!(!prefs.statistics_enabled());
    }
}
