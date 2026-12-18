use super::*;
use crate::audio;

fn snapshot(prefs: &FirstPersonPrefs) -> Snapshot<'_> {
    Snapshot {
        prefs,
        profile: ProfileMode::Ready,
        last: None,
        reduced_motion: None,
    }
}
#[test]
fn first_person_controls_keep_pause_lease_and_source_ranges_without_editing_other_options() {
    let mut panel = Panel::default();
    let mut prefs = FirstPersonPrefs::default();
    assert!(matches!(panel.input(Key::Right, &prefs), Action::Ignored));
    for prior in [false, true] {
        assert_eq!(panel.toggle(prior), Transition::Opened);
        assert!(panel.is_open());
        assert_eq!(
            panel.toggle(!prior),
            Transition::Closed {
                restore_pause: prior
            }
        );
    }
    panel.toggle(true);
    assert!(
        matches!(panel.input(Key::Right, &prefs), Action::Edit(e) if e.fov == Some(56.) && e.sensitivity.is_none() && e.motion.is_none() && e.vr_short_view.is_none())
    );
    prefs.fov = 80.;
    assert!(matches!(panel.input(Key::Right, &prefs), Action::Consumed));
    panel.input(Key::Down, &prefs);
    assert_eq!(panel.selection(), 1);
    panel.input(Key::Up, &prefs);
    assert_eq!(panel.selection(), 0);
    panel.input(Key::Up, &prefs);
    assert_eq!(panel.selection(), 2, "Up wraps to the Walking camera row");
    panel.input(Key::Up, &prefs);
    assert_eq!(panel.selection(), 1);
    prefs.sensitivity = 101.; // Source input[type=range] snaps its displayed value to step5.
    assert!(panel.rows(snapshot(&prefs))[4].contains("100 %"));
    assert_eq!(
        prefs.sensitivity, 101.,
        "read must not normalize the saved value"
    );
    assert!(
        matches!(panel.input(Key::Right, &prefs), Action::Edit(e) if e.sensitivity == Some(105.) && e.fov.is_none() && e.motion.is_none() && e.vr_short_view.is_none())
    );
    prefs.sensitivity = 25.;
    assert!(matches!(panel.input(Key::Left, &prefs), Action::Consumed));
    prefs.sensitivity = 200.;
    assert!(matches!(panel.input(Key::Right, &prefs), Action::Consumed));
    assert!(matches!(
        panel.input(Key::Activate, &prefs),
        Action::Consumed
    ));
    panel.dismiss();
    assert!(!panel.is_open());
    assert_eq!(panel.close(), None);
    assert_eq!(panel.selection(), 0);
}
#[test]
fn walking_camera_row_uses_source_select_order_and_edits_only_motion() {
    let mut panel = Panel::default();
    let mut prefs = FirstPersonPrefs::default();
    assert_eq!(prefs.motion, Motion::Device);
    panel.toggle(false);
    panel.input(Key::Down, &prefs);
    panel.input(Key::Down, &prefs);
    assert_eq!(panel.selection(), 2);
    let motion = |a: Action| match a {
        Action::Edit(e) => {
            assert!(e.fov.is_none() && e.sensitivity.is_none() && e.vr_short_view.is_none());
            e.motion
        }
        _ => None,
    };
    assert_eq!(motion(panel.input(Key::Left, &prefs)), None, "first option");
    assert_eq!(motion(panel.input(Key::Right, &prefs)), Some(Motion::Gentle));
    prefs.motion = Motion::Gentle;
    assert_eq!(motion(panel.input(Key::Right, &prefs)), Some(Motion::Steady));
    prefs.motion = Motion::Steady;
    assert_eq!(motion(panel.input(Key::Right, &prefs)), None, "last option");
    assert_eq!(motion(panel.input(Key::Activate, &prefs)), Some(Motion::Device), "Enter wraps");
    assert_eq!(motion(panel.input(Key::Left, &prefs)), Some(Motion::Gentle));
    let rows = panel.rows(snapshot(&prefs));
    assert_eq!(rows[5], " - Walking camera       Keep steady");
    assert!(rows[6].is_empty(), "device note only for the device option");
    prefs.motion = Motion::Device;
    let rows = panel.rows(Snapshot {
        reduced_motion: Some(true),
        ..snapshot(&prefs)
    });
    assert_eq!(rows[6], "DEVICE ASKS FOR LESS MOTION - KEPT STEADY");
    assert_eq!(rows[7], "SETTINGS SAVE AUTOMATICALLY");
    // Shared Source rule consumed by the eye camera.
    assert!(!Motion::Device.walking_motion(true));
    assert!(Motion::Device.walking_motion(false));
    assert!(Motion::Gentle.walking_motion(true));
    assert!(!Motion::Steady.walking_motion(false));
}
#[test]
fn first_person_czech_glyphs_status_and_dirty_cached_rows_fit_without_hot_allocations() {
    let mut panel = Panel::default();
    let prefs = FirstPersonPrefs::default();
    panel.toggle(false);
    let source = include_str!("../../../../../src/cs.ts");
    for (en, cs) in [
        ("Field of view", "Zorné pole"),
        ("Look sensitivity", "Citlivost rozhlížení"),
        ("Walking camera", "Kamera při chůzi"),
        ("Use device setting", "Podle nastavení zařízení"),
        ("Gentle movement", "Mírné pohupování"),
        ("Keep steady", "Bez pohupování"),
    ] {
        assert!(source.contains(&format!("'{en}': '{cs}'")));
    }
    audio::traffic_test_support::audit_allocations(|| {
        for lang in [Lang::En, Lang::Cs] {
            panel.set_language(lang);
            for profile in [
                ProfileMode::Ready,
                ProfileMode::Disabled,
                ProfileMode::Unavailable,
            ] {
                for last in [None, Some(Persistence::Stored), Some(Persistence::Failed)] {
                    for (motion, reduced_motion) in [
                        (Motion::Device, None),
                        (Motion::Device, Some(true)),
                        (Motion::Device, Some(false)),
                        (Motion::Gentle, Some(true)),
                        (Motion::Steady, None),
                    ] {
                        let prefs = FirstPersonPrefs { motion, ..prefs };
                        let rows = panel.rows(Snapshot {
                            prefs: &prefs,
                            profile,
                            last,
                            reduced_motion,
                        });
                        assert_eq!(rows.len(), ROWS);
                        assert!(rows.iter().all(|l| {
                            l.chars().count() <= WIDTH
                                && l.chars().all(|c| {
                                    c.is_ascii() || "ÁČĎÉĚÍŇÓŘŠŤÚŮÝŽáčďéěíňóřšťúůýž".contains(c)
                                })
                        }), "{rows:?}");
                    }
                }
            }
        }
        panel.set_language(Lang::Cs);
        let rows = panel.rows(snapshot(&prefs));
        assert!(rows[1].contains("JEN PĚŠKY"));
        assert!(rows[3].contains("Zorné pole"));
        assert!(rows[4].contains("Citlivost rozhlížení"));
        let revision = panel.revision();
        for _ in 0..100 {
            panel.rows(snapshot(&prefs));
        }
        assert_eq!(panel.revision(), revision);
    });
}

#[test]
fn jumps_respect_both_camera_scales_and_leave_motion_alone() {
    let mut panel = Panel::default();
    let prefs = FirstPersonPrefs::default();
    panel.toggle(false);
    assert_eq!(panel.adjust(-200, &prefs).unwrap().fov, Some(45.));
    assert_eq!(panel.adjust(200, &prefs).unwrap().fov, Some(80.));
    panel.input(Key::Down, &prefs);
    assert_eq!(panel.adjust(-200, &prefs).unwrap().sensitivity, Some(25.));
    assert_eq!(panel.adjust(200, &prefs).unwrap().sensitivity, Some(200.));
    panel.input(Key::Down, &prefs);
    assert!(panel.adjust(4, &prefs).is_none());
}
