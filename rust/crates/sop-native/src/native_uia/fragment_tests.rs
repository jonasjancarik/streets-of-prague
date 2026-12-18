//! In-process COM contract without opening a player window.
use super::{controls::*, *};
use crate::native_pointer::Panel;
use sop_app::persistence::preferences::Bus;
use windows::Win32::System::Ole::{SafeArrayDestroy, SafeArrayGetElement};
use windows_core::Interface;

fn fixture() -> (Link, Picture) {
    // The test never calls the HWND host bridge or emits OS events.
    let status = Arc::new(WindowStatus {
        hwnd: AtomicIsize::new(1),
        ..Default::default()
    });
    let provider = Root(status.clone()).into();
    let slider = Control {
        item: 1,
        bus: Some(Bus::Engine),
        name: "Motor".into(),
        value: "125 %".into(),
        enabled: true,
        focused: true,
        kind: Kind::Slider {
            value: 125,
            min: 0,
            max: 200,
            step: 5,
        },
        rect: [-90., 10., 140., 50.],
    };
    let toggle = Control {
        item: 0,
        bus: None,
        name: "Zvuk".into(),
        value: "Vypnuto".into(),
        focused: false,
        kind: Kind::Switch(false),
        rect: [-90., -30., 140., 10.],
        ..slider.clone()
    };
    let picture = Picture {
        panel: Panel::Audio,
        page: 0,
        bounds: [-110., -50., 300., 450.],
        controls: vec![toggle, slider],
    };
    let link = Link { status, provider };
    link.publish_controls(picture.clone(), false);
    (link, picture)
}
fn take(link: &Link) -> Option<(usize, Action)> {
    link.status
        .controls
        .lock()
        .unwrap()
        .take()
        .map(|(c, a)| (c.item, a))
}
fn id(fragment: &IRawElementProviderFragment) -> [i32; 4] {
    // SAFETY: the provider returns a uniquely owned VT_I4 array.
    unsafe {
        let array = fragment.GetRuntimeId().unwrap();
        assert!(!array.is_null());
        let values = std::array::from_fn(|i| {
            let mut value = 0i32;
            SafeArrayGetElement(array, &(i as i32), std::ptr::from_mut(&mut value).cast()).unwrap();
            value
        });
        SafeArrayDestroy(array).unwrap();
        values
    }
}
#[test]
fn localized_navigation_focus_and_toggle_are_real_com_patterns() {
    let (link, mut next) = fixture();
    let root: IRawElementProviderFragment = link.provider.cast().unwrap();
    let tree: IRawElementProviderFragmentRoot = root.cast().unwrap();
    // SAFETY: all interfaces are owned for the duration of the calls.
    unsafe {
        let first = root.Navigate(NavigateDirection_FirstChild).unwrap();
        let second = first.Navigate(NavigateDirection_NextSibling).unwrap();
        assert_eq!(id(&second), id(&tree.GetFocus().unwrap()));
        assert_eq!(
            id(&first),
            id(&tree.ElementProviderFromPoint(-12., -1.).unwrap())
        );
        assert_eq!(
            id(&first),
            id(&second.Navigate(NavigateDirection_PreviousSibling).unwrap())
        );
        assert_eq!(first.Navigate(NavigateDirection_Parent).unwrap(), root);
        assert_eq!(first.FragmentRoot().unwrap(), tree);
        let c: IRawElementProviderSimple = first.cast().unwrap();
        let name = c.GetPropertyValue(UIA_NamePropertyId).unwrap();
        assert_eq!(name.vt(), windows::Win32::System::Variant::VT_BSTR);
        assert_eq!(
            name.Anonymous.Anonymous.Anonymous.bstrVal.to_string(),
            "Zvuk"
        );
        let ty = c.GetPropertyValue(UIA_ControlTypePropertyId).unwrap();
        assert_eq!(i32::try_from(&ty).unwrap(), UIA_CheckBoxControlTypeId.0);
        first.SetFocus().unwrap();
        assert_eq!(take(&link), Some((0, Action::Focus)));
        let toggle: IToggleProvider = c
            .GetPatternProvider(UIA_TogglePatternId)
            .unwrap()
            .cast()
            .unwrap();
        assert_eq!(toggle.ToggleState().unwrap(), ToggleState_Off);
        first.SetFocus().unwrap();
        toggle.Toggle().unwrap();
        assert!(toggle.Toggle().is_err());
        assert_eq!(take(&link), Some((0, Action::Activate)));
        // A request alone never changes the reported value.
        assert_eq!(toggle.ToggleState().unwrap(), ToggleState_Off);
        next.controls[0].kind = Kind::Switch(true);
        next.controls[0].value = "Zapnuto".into();
        next.controls[0].focused = true;
        next.controls[1].focused = false;
        link.publish_controls(next.clone(), false);
        assert_eq!(toggle.ToggleState().unwrap(), ToggleState_On);
        assert_eq!(id(&tree.GetFocus().unwrap()), id(&first));
        next.controls[0].enabled = false;
        link.publish_controls(next, false);
        assert_eq!(
            toggle.Toggle().unwrap_err().code().0 as u32,
            UIA_E_ELEMENTNOTENABLED
        );
        assert!(take(&link).is_none());
    }
}
#[test]
fn range_requests_snap_and_never_follow_recycled_rows() {
    let (link, mut next) = fixture();
    let root: IRawElementProviderFragment = link.provider.cast().unwrap();
    // SAFETY: interfaces stay alive even after the host retires their rows.
    unsafe {
        let last = root.Navigate(NavigateDirection_LastChild).unwrap();
        let original = id(&last);
        let simple: IRawElementProviderSimple = last.cast().unwrap();
        let range: IRangeValueProvider = simple
            .GetPatternProvider(UIA_RangeValuePatternId)
            .unwrap()
            .cast()
            .unwrap();
        assert_eq!(
            [
                range.Minimum().unwrap(),
                range.Maximum().unwrap(),
                range.SmallChange().unwrap(),
                range.LargeChange().unwrap()
            ],
            [0., 200., 5., 20.]
        );
        for invalid in [f64::NAN, f64::INFINITY, -1., 201.] {
            assert!(range.SetValue(invalid).is_err());
        }
        assert!(take(&link).is_none());
        range.SetValue(120.).unwrap();
        range.SetValue(127.5).unwrap();
        assert_eq!(take(&link), Some((1, Action::Set(130))));
        assert_eq!(range.Value().unwrap(), 125.);
        range.SetValue(200.).unwrap();
        next.controls[1].item = 9;
        next.controls[1].bus = Some(Bus::Radio);
        link.publish_controls(next, false);
        assert!(take(&link).is_none());
        assert_eq!(
            range.Value().unwrap_err().code().0 as u32,
            UIA_E_ELEMENTNOTAVAILABLE
        );
        assert!(range.SetValue(0.).is_err());
        let new = root.Navigate(NavigateDirection_LastChild).unwrap();
        assert_ne!(original, id(&new));
        link.publish_controls(Picture::default(), false);
        assert!(new.BoundingRectangle().is_err());
        link.status.hwnd.store(0, Ordering::Release);
        assert!(root.Navigate(NavigateDirection_FirstChild).is_err());
    }
}
#[test]
fn choices_report_the_published_selection_and_invoke_only_on_request() {
    let (link, mut next) = fixture();
    next.controls[1].kind = Kind::Choice;
    next.controls[1].bus = None;
    next.controls[1].value = "Bez pohupování".into();
    link.publish_controls(next, false);
    let tree: IRawElementProviderFragmentRoot = link.provider.cast().unwrap();
    // SAFETY: synchronous queries on owned provider interfaces.
    unsafe {
        let child: IRawElementProviderSimple = tree.GetFocus().unwrap().cast().unwrap();
        let selection: IValueProvider = child
            .GetPatternProvider(UIA_ValuePatternId)
            .unwrap()
            .cast()
            .unwrap();
        assert!(selection.IsReadOnly().unwrap().as_bool());
        assert_eq!(selection.Value().unwrap().to_string(), "Bez pohupování");
        assert!(take(&link).is_none());
        let button: IInvokeProvider = child
            .GetPatternProvider(UIA_InvokePatternId)
            .unwrap()
            .cast()
            .unwrap();
        button.Invoke().unwrap();
        assert_eq!(take(&link), Some((1, Action::Activate)));
    }
}
#[test]
fn localized_camera_mixer_and_long_station_names() {
    for (panel, item, bus, line, name, value) in [
        (
            Panel::Audio,
            9,
            Some(Bus::Radio),
            "Hlasitost rádia     200 % [<] [>]",
            "Hlasitost rádia",
            "200 %",
        ),
        (
            Panel::Audio,
            12,
            None,
            "Stanice v novém autě  Dle posluchačů [<] [>]",
            "Stanice v novém autě",
            "Dle posluchačů",
        ),
        (
            Panel::Audio,
            14,
            None,
            "A very long station name  ON [<] [>]",
            "A very long station name",
            "ON",
        ),
        (
            Panel::Camera,
            0,
            None,
            "Zorné pole            55 stupňů [<] [>]",
            "Zorné pole",
            "55 stupňů",
        ),
        (
            Panel::Camera,
            1,
            None,
            "Look sensitivity     125 % [<] [>]",
            "Look sensitivity",
            "125 %",
        ),
        (
            Panel::Camera,
            2,
            None,
            "Kamera při chůzi     Bez pohupování",
            "Kamera při chůzi",
            "Bez pohupování",
        ),
    ] {
        let (label, reading, _) = mixer(panel, item, bus, line).unwrap();
        assert_eq!(label, name);
        assert_eq!(reading, value);
    }
    assert!(mixer(Panel::Camera, 0, None, "Field of view 85 degrees").is_none());
    assert!(mixer(Panel::Audio, 1, Some(Bus::Engine), "Engine 104 %").is_none());
}

#[test]
fn reentrant_wake_and_invalidated_requests_do_not_replay() {
    let (link, mut next) = fixture();
    let tree: IRawElementProviderFragmentRoot = link.provider.cast().unwrap();
    let status = Arc::downgrade(&link.status);
    let woke = Arc::new(AtomicBool::new(false));
    let observed = woke.clone();
    link.status.wake.get_or_init(|| {
        Box::new(move || {
            if let Some(status) = status.upgrade() {
                observed.store(status.controls.try_lock().is_ok(), Ordering::Release);
            }
        })
    });
    // SAFETY: this test uses only live COM interfaces held by local owners.
    unsafe {
        let child: IRawElementProviderSimple = tree.GetFocus().unwrap().cast().unwrap();
        let range: IRangeValueProvider = child
            .GetPatternProvider(UIA_RangeValuePatternId)
            .unwrap()
            .cast()
            .unwrap();
        range.SetValue(165.).unwrap();
        assert!(woke.load(Ordering::Acquire));
        next.controls[1].enabled = false;
        link.publish_controls(next.clone(), false);
        assert!(take(&link).is_none());
        assert!(range.IsReadOnly().unwrap().as_bool());
        assert!(range.SetValue(0.).is_err());
        next.page = 3;
        link.publish_controls(next, false);
        assert!(range.Value().is_err());
    }
}

fn audio_picture(
    panel: &mut crate::native_audio_settings::Panel,
    prefs: &sop_app::persistence::preferences::AudioPrefs,
) -> Picture {
    use crate::{
        native_audio_preferences::ProfileMode,
        native_audio_settings::{Output, Snapshot},
    };
    let rows = panel
        .rows(Snapshot {
            prefs,
            effective_on: true,
            output: Output::Ready,
            profile: ProfileMode::Disabled,
            last: None,
        })
        .to_vec();
    let mut picture = Picture {
        panel: Panel::Audio,
        ..Default::default()
    };
    for (row, text) in rows.iter().enumerate().take(11).skip(3) {
        let item = panel.pointer_item(row).unwrap();
        let bus = panel.volume_item(item);
        let (name, value, kind) = mixer(Panel::Audio, item, bus, &text[3..]).unwrap();
        let focused = text.starts_with(" - ");
        assert_eq!(focused, item == panel.selection());
        picture.controls.push(Control {
            item,
            bus,
            name,
            value,
            kind,
            focused,
            enabled: true,
            rect: [0., row as f64, 100., (row + 1) as f64],
        });
    }
    picture
}

#[test]
fn live_mixer_ranges_follow_bus_identity_in_both_languages() {
    use crate::native_audio_settings::{Action as Edit, Key, Panel as Mixer};
    use sop_app::{
        persistence::{
            preferences::{AudioPrefs, Lang, PreferenceEdit},
            radio_preferences::{Change, Distribution},
        },
        sound::radio::STATIONS,
    };
    let mut prefs = AudioPrefs {
        on: true,
        volumes: [1.; 9],
        anc: false,
        radio_on: true,
    };
    prefs.volumes[Bus::Trams as usize] = 0.;
    prefs.volumes[Bus::Bangs as usize] = 2.;
    prefs.volumes[Bus::Radio as usize] = 1.234;
    let (link, _) = fixture();
    let root: IRawElementProviderFragmentRoot = link.provider.cast().unwrap();
    let mut panel = Mixer::default();
    panel.toggle(false);
    for lang in [Lang::En, Lang::Cs] {
        panel.set_language(lang);
        for radio in [false, true] {
            panel.set_radio_available(radio);
            let count = if radio { 13 + STATIONS.len() } else { 10 };
            for item in 0..count {
                panel.pointer_focus(item);
                let picture = audio_picture(&mut panel, &prefs);
                let c = picture.controls.iter().find(|c| c.focused).unwrap();
                assert_eq!(c.item, item);
                let expected = match (radio, item) {
                    (_, 1..=6) => Some(
                        [
                            Bus::Engine,
                            Bus::Tyres,
                            Bus::City,
                            Bus::Weather,
                            Bus::Traffic,
                            Bus::Horns,
                        ][item - 1],
                    ),
                    (true, 9) => Some(Bus::Radio),
                    (false, 8) | (true, 10) => Some(Bus::Trams),
                    (false, 9) | (true, 11) => Some(Bus::Bangs),
                    _ => None,
                };
                assert_eq!(c.bus, expected);
                if let Some(bus) = expected {
                    let expected_value = match bus {
                        Bus::Trams => 0,
                        Bus::Bangs => 200,
                        Bus::Radio => 125,
                        _ => 100,
                    };
                    assert_eq!(
                        c.kind,
                        Kind::Slider {
                            value: expected_value,
                            min: 0,
                            max: 200,
                            step: 5
                        }
                    );
                    if bus == Bus::Bangs {
                        assert_eq!(
                            c.name,
                            if lang == Lang::Cs {
                                "Výstřely, výbuchy a nárazy"
                            } else {
                                "BANGS"
                            }
                        );
                    }
                    link.publish_controls(picture, false);
                    // SAFETY: local COM owners retain the live published picture.
                    unsafe {
                        let child: IRawElementProviderSimple =
                            root.GetFocus().unwrap().cast().unwrap();
                        let id = child.GetPropertyValue(UIA_AutomationIdPropertyId).unwrap();
                        assert_eq!(id.vt(), windows::Win32::System::Variant::VT_BSTR);
                        assert_eq!(
                            id.Anonymous.Anonymous.Anonymous.bstrVal.to_string(),
                            format!("sop.Audio.volume.{}", bus.as_str())
                        );
                        let range: IRangeValueProvider = child
                            .GetPatternProvider(UIA_RangeValuePatternId)
                            .unwrap()
                            .cast()
                            .unwrap();
                        assert_eq!(range.Value().unwrap(), f64::from(expected_value));
                        range.SetValue(152.5).unwrap();
                    }
                    assert_eq!(take(&link), Some((item, Action::Set(155))));
                    assert!(matches!(panel.set_position(155./200.,&prefs),
                        Some(PreferenceEdit::Volume(b,v)) if b==bus && v==1.55));
                } else if item == 12 {
                    assert_eq!(c.kind, Kind::Choice);
                    assert_eq!(
                        c.name,
                        if lang == Lang::Cs {
                            "Stanice v novém autě"
                        } else {
                            "NEW CARS"
                        }
                    );
                    assert!(matches!(
                        panel.input(Key::Activate, &prefs),
                        Edit::Stations(Change::Distribution(Distribution::Audience))
                    ));
                } else {
                    assert!(matches!(c.kind, Kind::Switch(_)));
                    if item >= 13 {
                        assert!(
                            matches!(panel.input(Key::Activate,&prefs),Edit::Stations(Change::Allowed{id,..}) if id==STATIONS[item-13].id)
                        );
                    }
                }
            }
        }
    }
    // Item 9 changes from Bangs to Radio. An invocation captured on the
    // old row cannot adjust the new bus, even when both are sliders.
    panel.set_radio_available(false);
    panel.pointer_focus(9);
    link.publish_controls(audio_picture(&mut panel, &prefs), false);
    // SAFETY: the retained COM reference must reject a retired generation.
    unsafe {
        let child: IRawElementProviderSimple = root.GetFocus().unwrap().cast().unwrap();
        let range: IRangeValueProvider = child
            .GetPatternProvider(UIA_RangeValuePatternId)
            .unwrap()
            .cast()
            .unwrap();
        assert_eq!(range.Value().unwrap(), 200.);
        range.SetValue(50.).unwrap();
        panel.set_radio_available(true);
        assert_eq!(panel.selection(), 11);
        panel.pointer_focus(9);
        link.publish_controls(audio_picture(&mut panel, &prefs), false);
        assert!(take(&link).is_none());
        assert_eq!(
            range.SetValue(0.).unwrap_err().code().0 as u32,
            UIA_E_ELEMENTNOTAVAILABLE
        );
    }
}
