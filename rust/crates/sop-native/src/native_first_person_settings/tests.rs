use super::*;
use crate::audio;

fn snapshot(prefs: &FirstPersonPrefs) -> Snapshot<'_> {
    Snapshot {
        prefs,
        profile: ProfileMode::Ready,
        last: None,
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
fn first_person_czech_glyphs_status_and_dirty_cached_rows_fit_without_hot_allocations() {
    let mut panel = Panel::default();
    let prefs = FirstPersonPrefs::default();
    panel.toggle(false);
    let source = include_str!("../../../../../src/cs.ts");
    for (en, cs) in [
        ("Field of view", "Zorné pole"),
        ("Look sensitivity", "Citlivost rozhlížení"),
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
                    let rows = panel.rows(Snapshot {
                        prefs: &prefs,
                        profile,
                        last,
                    });
                    assert_eq!(rows.len(), ROWS);
                    assert!(rows.iter().all(|l| {
                        l.chars().count() <= WIDTH
                            && l.chars().all(|c| {
                                c.is_ascii() || "ÁČĎÉĚÍŇÓŘŠŤÚŮÝŽáčďéěíňóřšťúůýž".contains(c)
                            })
                    }));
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
