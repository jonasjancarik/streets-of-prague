use super::*;

fn prefs() -> FirstPersonPrefs {
    FirstPersonPrefs::default()
}

#[test]
fn sliders_step_by_source_step_and_stop_at_their_ends() {
    let mut p = prefs();
    let e = step(Row::FieldOfView, Key::Right, &p).unwrap();
    assert_eq!(e.fov, Some(56.));
    assert!(e.sensitivity.is_none() && e.motion.is_none() && e.vr_short_view.is_none());
    p.fov = 80.;
    assert!(
        step(Row::FieldOfView, Key::Right, &p).is_none(),
        "past the end"
    );
    assert_eq!(
        step(Row::FieldOfView, Key::Left, &p).unwrap().fov,
        Some(79.)
    );
    assert!(step(Row::FieldOfView, Key::Activate, &p).is_none());
    p.sensitivity = 25.;
    assert!(step(Row::LookSensitivity, Key::Left, &p).is_none());
    assert_eq!(
        step(Row::LookSensitivity, Key::Right, &p)
            .unwrap()
            .sensitivity,
        Some(30.)
    );
    // A stored off-step value moves from what the slider shows.
    p.sensitivity = 101.;
    assert_eq!(
        step(Row::LookSensitivity, Key::Right, &p)
            .unwrap()
            .sensitivity,
        Some(105.)
    );
    assert_eq!(displayed(&p), (80, 100));
}

#[test]
fn walking_camera_select_order_arrows_stop_enter_cycles() {
    let mut p = prefs();
    assert_eq!(p.motion, Motion::Device);
    assert!(step(Row::WalkingCamera, Key::Left, &p).is_none());
    assert_eq!(
        step(Row::WalkingCamera, Key::Right, &p).unwrap().motion,
        Some(Motion::Gentle)
    );
    p.motion = Motion::Steady;
    assert!(step(Row::WalkingCamera, Key::Right, &p).is_none());
    assert_eq!(
        step(Row::WalkingCamera, Key::Activate, &p).unwrap().motion,
        Some(Motion::Device)
    );
    assert!(step(Row::WalkingCamera, Key::Up, &p).is_none());
}

#[test]
fn control_values_follow_set_first_person_options() {
    let p = prefs();
    assert_eq!(set(Row::FieldOfView, "72", &p).unwrap().fov, Some(72.));
    assert!(
        set(Row::FieldOfView, "55", &p).is_none(),
        "unchanged: no write"
    );
    assert!(set(Row::FieldOfView, "", &p).is_none());
    assert!(set(Row::FieldOfView, "NaN", &p).is_none());
    // Out of range is clamped by the shared preference edit, as Source does.
    assert_eq!(
        p.applied(set(Row::FieldOfView, "200", &p).unwrap()).fov,
        80.
    );
    assert_eq!(
        set(Row::LookSensitivity, "150", &p).unwrap().sensitivity,
        Some(150.)
    );
    assert_eq!(
        set(Row::WalkingCamera, "steady", &p).unwrap().motion,
        Some(Motion::Steady)
    );
    assert!(set(Row::WalkingCamera, "bouncy", &p).is_none());
    assert!(set(Row::WalkingCamera, "device", &p).is_none());
}

#[test]
fn look_and_lens_apply_on_foot_in_first_person_only() {
    let mut p = prefs();
    p.sensitivity = 150.;
    p.fov = 70.;
    assert_eq!(look_scale(&p, true), 1.5);
    assert_eq!(look_scale(&p, false), 1.);
    assert_eq!(fov(&p, true, 55.), 70.);
    assert_eq!(fov(&p, false, 55.), 55.);
}

#[test]
fn panel_selects_wraps_and_reports_rows() {
    let mut panel = Panel::default();
    let p = prefs();
    assert!(
        panel.input(Key::Right, &p).is_none(),
        "closed panel ignores input"
    );
    panel.open();
    assert_eq!(panel.selected(), Row::FieldOfView);
    assert!(panel.input(Key::Up, &p).is_none());
    assert_eq!(panel.selected(), Row::WalkingCamera);
    assert_eq!(
        panel.input(Key::Right, &p).unwrap().motion,
        Some(Motion::Gentle)
    );
    assert!(panel.focus(Row::LookSensitivity));
    assert!(!panel.focus(Row::LookSensitivity));
    let items = panel.items(&p, Some(true), Save::Stored);
    assert_eq!(items.page, "FirstPerson");
    assert_eq!(
        items.title,
        ["SETTINGS - GAME PAUSED", "First-person controls"]
    );
    assert!(items.rows[1].selected && !items.rows[0].selected);
    assert_eq!(
        items.rows[0].control,
        Control::Range {
            value: 55.,
            min: 45.,
            max: 80.,
            step: 1.,
            unit: "°"
        }
    );
    assert!(matches!(
        items.rows[2].control,
        Control::Select {
            value: "device",
            ..
        }
    ));
    assert_eq!(
        items.device,
        Some("DEVICE ASKS FOR LESS MOTION - KEPT STEADY")
    );
    assert_eq!(items.message, "CHANGES SAVED");
    assert!(panel.close());
    assert!(!panel.close());
}

#[test]
fn czech_uses_source_cs_strings() {
    let mut panel = Panel::default();
    panel.set_language(Lang::Cs);
    panel.open();
    let mut p = prefs();
    p.motion = Motion::Gentle;
    let items = panel.items(&p, None, Save::Automatic);
    assert_eq!(items.title[1], "Ovládání z první osoby");
    assert_eq!(
        items.rows.map(|r| r.label),
        ["Zorné pole", "Citlivost rozhlížení", "Kamera při chůzi"]
    );
    let Control::Select { options, .. } = items.rows[2].control else {
        panic!()
    };
    assert_eq!(
        options.map(|o| o.label),
        [
            "Podle nastavení zařízení",
            "Mírné pohupování",
            "Bez pohupování"
        ]
    );
    assert_eq!(
        items.device, None,
        "only Use device setting explains the device"
    );
    assert_eq!(items.message, "Nastavení se ukládá automaticky");
    assert_eq!(items.hints[1], "ENTER POTVRDIT - ESC ZPĚT");
}
