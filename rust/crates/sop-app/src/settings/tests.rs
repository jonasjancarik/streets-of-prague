use super::*;

const NATIVE: Supports = Supports {
    first_person: true,
    motion_blur: true,
    minimap: true,
};
/// The current browser host: camera views only (no F11 panel, post or minimap).
const BROWSER: Supports = Supports {
    first_person: false,
    motion_blur: false,
    minimap: false,
};
fn snap() -> Snapshot {
    Snapshot {
        view: SourceView::Third,
        view_available: true,
        motion_blur: true,
        minimap: true,
        crash_slow_mo: false,
        supports: NATIVE,
        save: Save::Automatic,
    }
}
fn select(p: &mut Panel, row: Row) {
    for _ in 0..ITEMS {
        if p.selected() == row {
            return;
        }
        assert_eq!(p.input(Key::Down, snap()), Action::Consumed);
    }
    panic!("row {row:?} unreachable");
}
fn line(selected: bool, label: &str, value: &str) -> String {
    format!(
        "{}{label:<LABEL$} {value}",
        if selected { " - " } else { "   " }
    )
}

#[test]
fn closed_panel_ignores_input_and_navigation_wraps() {
    let mut p = Panel::default();
    assert_eq!(p.input(Key::Right, snap()), Action::Ignored);
    p.open();
    assert_eq!(p.selected(), Row::CameraView);
    p.input(Key::Up, snap());
    assert_eq!(p.selected(), Row::CrashSlowMo);
    p.input(Key::Down, snap());
    assert_eq!(p.selected(), Row::CameraView);
    for row in ORDER {
        assert_eq!(p.selected(), row, "Down visits every row in order");
        p.input(Key::Down, snap());
    }
    assert!(p.close());
    assert!(!p.close());
    p.open();
    p.input(Key::Down, snap());
    p.dismiss();
    assert!(!p.is_open());
    p.open();
    assert_eq!(
        p.selected(),
        Row::CameraView,
        "scene replacement resets focus"
    );
}

#[test]
fn camera_view_uses_source_chip_order_without_vr() {
    let mut p = Panel::default();
    p.open();
    for supports in [NATIVE, BROWSER] {
        let at = |view| Snapshot {
            view,
            supports,
            ..snap()
        };
        assert_eq!(p.input(Key::Right, at(SourceView::Third)), Action::Consumed);
        assert_eq!(
            p.input(Key::Left, at(SourceView::Third)),
            Action::Edit(Edit::View(SourceView::First))
        );
        assert_eq!(
            p.input(Key::Left, at(SourceView::First)),
            Action::Edit(Edit::View(SourceView::Overhead))
        );
        assert_eq!(
            p.input(Key::Left, at(SourceView::Overhead)),
            Action::Consumed
        );
        assert_eq!(
            p.input(Key::Activate, at(SourceView::Third)),
            Action::Edit(Edit::View(SourceView::Overhead)),
            "Enter cycles like a chip press"
        );
        assert_eq!(
            p.input(Key::Right, at(SourceView::Vr)),
            Action::Edit(Edit::View(SourceView::Third)),
            "imported VR intent selects a supported view instead of a dead control"
        );
    }
    let held = Snapshot {
        view_available: false,
        ..snap()
    };
    assert_eq!(p.input(Key::Left, held), Action::Consumed);
    assert!(p.rows(held)[MESSAGE_ROW].contains("CAMERA CANNOT CHANGE"));
}

#[test]
fn source_on_off_rows_edit_only_on_change() {
    let mut p = Panel::default();
    p.open();
    select(&mut p, Row::Minimap);
    let off = Snapshot {
        minimap: false,
        ..snap()
    };
    assert_eq!(p.input(Key::Left, snap()), Action::Consumed, "already On");
    assert_eq!(
        p.input(Key::Right, snap()),
        Action::Edit(Edit::Minimap(false))
    );
    assert_eq!(p.input(Key::Left, off), Action::Edit(Edit::Minimap(true)));
    assert_eq!(
        p.input(Key::Activate, off),
        Action::Edit(Edit::Minimap(true))
    );
    select(&mut p, Row::MotionBlur);
    let still = Snapshot {
        motion_blur: false,
        ..snap()
    };
    assert_eq!(p.input(Key::Left, snap()), Action::Consumed, "already On");
    assert_eq!(
        p.input(Key::Right, snap()),
        Action::Edit(Edit::MotionBlur(false))
    );
    assert_eq!(p.input(Key::Right, still), Action::Consumed, "already Off");
    assert_eq!(
        p.input(Key::Activate, still),
        Action::Edit(Edit::MotionBlur(true))
    );
    assert_eq!(
        p.rows(still)[5],
        line(true, "Motion blur when driving", "Off")
    );
    assert_eq!(p.rows(still)[MESSAGE_ROW], "SETTINGS SAVE AUTOMATICALLY");
    select(&mut p, Row::FirstPerson);
    assert_eq!(p.input(Key::Activate, snap()), Action::OpenFirstPerson);
    assert_eq!(p.input(Key::Right, snap()), Action::Consumed);
}

#[test]
fn unsupported_and_gated_rows_never_invent_edits() {
    let mut p = Panel::default();
    p.open();
    let browser = Snapshot {
        supports: BROWSER,
        motion_blur: false,
        minimap: false,
        crash_slow_mo: true,
        ..snap()
    };
    for row in [
        Row::FirstPerson,
        Row::MotionBlur,
        Row::Minimap,
        Row::CarHandling,
        Row::CrashSlowMo,
    ] {
        select(&mut p, row);
        for key in [Key::Left, Key::Right, Key::Activate] {
            assert_eq!(p.input(key, browser), Action::Consumed, "{row:?} {key:?}");
        }
        let rows = p.rows(browser);
        let expect = if row == Row::CarHandling {
            "PHYSICAL IS THE ONLY HANDLING"
        } else {
            "NOT AVAILABLE IN THIS GAME YET"
        };
        assert_eq!(rows[MESSAGE_ROW], expect, "{row:?}");
    }
    let rows = p.rows(browser);
    assert_eq!(rows[4], line(false, "First-person controls", "-"));
    assert_eq!(
        rows[5],
        line(false, "Motion blur when driving", "Off"),
        "stored value shown"
    );
    assert_eq!(rows[6], line(false, "Minimap", "Off"), "stored value shown");
    assert_eq!(
        rows[8],
        line(true, "Crash slow motion", "On"),
        "stored crash value preserved"
    );
    for row in [Row::CarHandling, Row::CrashSlowMo] {
        select(&mut p, row);
        for key in [Key::Left, Key::Right, Key::Activate] {
            assert_eq!(p.input(key, snap()), Action::Consumed, "native {row:?}");
        }
    }
}

#[test]
fn source_labels_cache_and_widths_in_both_languages() {
    let mut p = Panel::default();
    p.open();
    let rows = p.rows(snap()).to_vec();
    assert_eq!(rows[3], line(true, "Camera view", "Third person"));
    assert_eq!(rows[4], line(false, "First-person controls", "F11"));
    assert_eq!(rows[5], line(false, "Motion blur when driving", "On"));
    assert_eq!(rows[6], line(false, "Minimap", "On"));
    assert_eq!(rows[7], line(false, "Car handling", "Physical"));
    assert_eq!(rows[8], line(false, "Crash slow motion", "Off"));
    let revision = p.revision();
    p.rows(snap());
    assert_eq!(p.revision(), revision, "unchanged snapshot reformatted");
    p.set_language(Lang::Cs);
    assert_eq!(p.language(), Lang::Cs);
    let source = include_str!("../../../../../src/cs.ts");
    for en in [
        "Camera view",
        "From above",
        "First person",
        "Third person",
        "First-person controls",
        "Motion blur when driving",
        "Minimap",
        "Car handling",
        "Physical",
        "Crash slow motion",
    ] {
        let cs = text(Lang::Cs, en);
        assert!(
            source.contains(&format!("'{en}': '{cs}'")),
            "{en} is not the Source Czech label {cs}"
        );
        assert!(cs.chars().count() <= LABEL, "{cs} exceeds the label column");
    }
    assert!(source.contains(&format!("On: '{}'", text(Lang::Cs, "On"))));
    assert!(source.contains(&format!("Off: '{}'", text(Lang::Cs, "Off"))));
    for save in [
        Save::Automatic,
        Save::Stored,
        Save::SessionOnly,
        Save::Failed,
    ] {
        for lang in [Lang::En, Lang::Cs] {
            p.set_language(lang);
            for supports in [NATIVE, BROWSER] {
                for view in [
                    SourceView::Overhead,
                    SourceView::First,
                    SourceView::Third,
                    SourceView::Vr,
                ] {
                    for _ in 0..ITEMS {
                        p.input(Key::Down, snap());
                        let rows = p.rows(Snapshot {
                            view,
                            save,
                            supports,
                            view_available: false,
                            ..snap()
                        });
                        assert!(rows.iter().all(|r| r.chars().count() <= WIDTH), "{rows:?}");
                    }
                }
            }
        }
    }
    p.set_language(Lang::Cs);
    let rows = p.rows(Snapshot {
        view: SourceView::First,
        ..snap()
    });
    assert!(
        rows.iter()
            .any(|r| r.contains("Pohled kamery") && r.ends_with("Z první osoby"))
    );
    assert!(
        rows.iter()
            .any(|r| r.contains("Rozmazání pohybem při jízdě") && r.ends_with("Zapnutý"))
    );
}
