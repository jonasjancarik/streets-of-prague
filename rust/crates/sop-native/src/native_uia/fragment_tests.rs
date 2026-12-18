//! In-process COM contract without opening a player window.
use super::{controls::*, *};
use crate::native_pointer::Panel;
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
    for (panel, item, line, name, value) in [
        (
            Panel::Audio,
            9,
            "Hlasitost rádia     200 % [<] [>]",
            "Hlasitost rádia",
            "200 %",
        ),
        (
            Panel::Audio,
            10,
            "Stanice v novém autě Dle posluchačů [<] [>]",
            "Stanice v novém autě",
            "Dle posluchačů",
        ),
        (
            Panel::Audio,
            14,
            "A very long station name ON [<] [>]",
            "A very long station name",
            "ON",
        ),
        (
            Panel::Camera,
            0,
            "Zorné pole            55 stupňů [<] [>]",
            "Zorné pole",
            "55 stupňů",
        ),
        (
            Panel::Camera,
            1,
            "Look sensitivity     125 % [<] [>]",
            "Look sensitivity",
            "125 %",
        ),
        (
            Panel::Camera,
            2,
            "Kamera při chůzi     Bez pohupování",
            "Kamera při chůzi",
            "Bez pohupování",
        ),
    ] {
        let (label, reading, _) = mixer(panel, item, line).unwrap();
        assert_eq!(label, name);
        assert_eq!(reading, value);
    }
    assert!(mixer(Panel::Camera, 0, "Field of view 85 degrees").is_none());
    assert!(mixer(Panel::Audio, 1, "Engine 104 %").is_none());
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
