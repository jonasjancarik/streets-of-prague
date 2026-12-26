use super::*;
fn idle() -> Snapshot {
    Snapshot {
        enabled: true,
        operation: Operation::Idle,
    }
}
fn entry(n: usize, readable: bool) -> Entry {
    Entry {
        revision: [n as u8; 32],
        slot: format!("hand:{n}"),
        at: n as f64,
        clock: 43200.,
        money: 500.,
        in_car: n.is_multiple_of(2),
        readable,
        summary: None,
    }
}
fn catalog(n: usize) -> Catalog {
    Catalog {
        entries: (0..n).map(|n| entry(n, true)).collect(),
        language: None,
        issue: None,
    }
}
#[test]
fn import_from_an_empty_profile_still_requires_idle_enabled_panel() {
    for lang in [Lang::En, Lang::Cs] {
        let mut panel = Panel::default();
        panel.open();
        panel.set_language(lang);
        panel.install(catalog(0));
        let now = Duration::ZERO;
        assert!(panel.rows(idle(), now)[12].contains(" - I "));
        panel.controller_input(Key::Right, idle(), now);
        assert!(panel.rows(idle(), now)[13].contains("(IMPORT)"));
        for blocked in [Snapshot { enabled: false, ..idle() }, Snapshot { operation: Operation::Saving, ..idle() }] {
            assert_eq!(panel.controller_input(Key::Activate, blocked, now), Action::Consumed);
        }
        assert_eq!(panel.controller_input(Key::Activate, idle(), now), Action::Import);
        assert!(!panel.status().confirming);
        panel.dismiss();
        assert_eq!(panel.controller_input(Key::Activate, idle(), now), Action::Consumed);
    }
}
#[test]
fn controller_refresh_keeps_the_highlight_and_action_in_sync() {
    let mut panel = Panel::default();
    panel.open();
    panel.install(catalog(1));
    panel.controller_input(Key::Right, idle(), Duration::ZERO);
    panel.controller_input(Key::Right, idle(), Duration::ZERO);
    assert_eq!(panel.status().controller_control, Some(Control::Export));
    let mut damaged = catalog(1);
    damaged.entries[0].readable = false;
    panel.install(damaged);
    assert_eq!(panel.status().controller_control, Some(Control::Delete));
    assert!(panel.rows(idle(), Duration::ZERO)[13].contains("(DELETE)"));
    assert_eq!(
        panel.controller_input(Key::Activate, idle(), Duration::ZERO),
        Action::Consumed
    );
    assert!(panel.rows(idle(), Duration::ZERO)[12].contains("A AGAIN TO DELETE"));
    panel.set_language(Lang::Cs);
    assert!(!panel.status().confirming);
    assert_eq!(
        panel.controller_input(Key::Activate, idle(), Duration::ZERO),
        Action::Consumed
    );
    assert!(panel.rows(idle(), Duration::ZERO)[12].contains("A znovu smaže"));
    panel.install(catalog(0));
    assert!(!panel.status().confirming);
    assert_eq!(panel.status().controller_control, Some(Control::Refresh));
    assert_eq!(
        panel.controller_input(Key::Activate, idle(), Duration::ZERO),
        Action::Refresh
    );
}
#[test]
fn controller_initial_focus_waits_for_catalog_and_preserves_input_handover() {
    let mut panel = Panel::default();
    let now = Duration::ZERO;
    panel.open();
    panel.sync_controller(
        true,
        Snapshot {
            operation: Operation::Reading,
            ..idle()
        },
    );
    assert_eq!(panel.status().controller_control, None);
    panel.install(catalog(1));
    panel.sync_controller(true, idle());
    assert!(panel.rows(idle(), now)[13].contains("(LOAD)"));
    let revision = panel.status().revision;
    panel.sync_controller(true, idle());
    panel.rows(idle(), now);
    assert_eq!(panel.status().revision, revision);
    assert_eq!(
        panel.controller_input(Key::Activate, idle(), now),
        Action::Consumed
    );
    assert!(panel.rows(idle(), now)[12].contains("A AGAIN TO LOAD"));
    panel.sync_controller(false, idle());
    assert!(panel.rows(idle(), now)[12].contains("ENTER AGAIN TO LOAD"));
    assert_eq!(panel.input(Key::Delete, idle(), now), Action::Consumed);
    panel.sync_controller(true, idle());
    assert!(panel.rows(idle(), now)[13].contains("(DELETE)"));
    assert!(panel.rows(idle(), now)[12].contains("A AGAIN TO DELETE"));
    panel.rows(idle(), CONFIRM);
    assert!(!panel.status().confirming);
    assert_eq!(
        panel.controller_input(Key::Activate, idle(), CONFIRM),
        Action::Consumed
    );
}
#[test]
fn controller_focus_activates_existing_save_actions_and_keeps_guards() {
    let mut panel = Panel::default();
    panel.open();
    panel.install(catalog(2));
    let now = Duration::ZERO;
    assert_eq!(
        panel.controller_input(Key::Right, idle(), now),
        Action::Consumed
    );
    assert_eq!(panel.status().controller_control, Some(Control::Delete));
    assert_eq!(
        panel.controller_input(Key::Activate, idle(), now),
        Action::Consumed
    );
    assert!(panel.status().confirming);
    assert_eq!(
        panel.controller_input(
            Key::Activate,
            Snapshot {
                operation: Operation::Loading,
                ..idle()
            },
            now
        ),
        Action::Consumed
    );
    assert_eq!(
        panel.controller_input(Key::Activate, idle(), now),
        Action::Delete {
            slot: "hand:0".into(),
            revision: [0; 32],
        }
    );
    panel.controller_input(Key::Right, idle(), now);
    assert_eq!(
        panel.controller_input(Key::Activate, idle(), now),
        Action::Export
    );
    panel.controller_input(Key::Right, idle(), now);
    assert_eq!(
        panel.controller_input(Key::Activate, idle(), now),
        Action::Refresh
    );
    panel.controller_input(Key::Right, idle(), now);
    assert_eq!(panel.controller_input(Key::Activate, idle(), now), Action::Import);
    panel.controller_input(Key::Right, idle(), now);
    panel.controller_input(Key::Activate, idle(), now);
    panel.controller_input(Key::Right, idle(), now);
    assert!(!panel.status().confirming, "changing control disarms Load");
    let mut unreadable = catalog(1);
    unreadable.entries[0].readable = false;
    panel.install(unreadable);
    panel.controller_input(Key::Right, idle(), now);
    assert_eq!(panel.status().controller_control, Some(Control::Refresh));
    panel.controller_input(Key::Right, idle(), now);
    assert_eq!(panel.status().controller_control, Some(Control::Import));
    panel.controller_input(Key::Right, idle(), now);
    assert_eq!(panel.status().controller_control, Some(Control::Delete));
    for lang in [Lang::En, Lang::Cs] {
        panel.set_language(lang);
        assert!(
            panel
                .rows(idle(), now)
                .iter()
                .all(|row| row.chars().count() <= WIDTH)
        );
    }
    panel.controller_input(Key::Activate, idle(), now);
    assert_eq!(
        panel.controller_input(
            Key::Activate,
            Snapshot {
                enabled: false,
                ..idle()
            },
            now
        ),
        Action::Consumed
    );
    assert_eq!(panel.controller_input(Key::Back, idle(), now), Action::Back);
    assert!(!panel.is_open());
    panel.open();
    panel.install(catalog(0));
    panel.controller_input(Key::Left, idle(), now);
    assert_eq!(panel.status().controller_control, Some(Control::Import));
    assert_eq!(panel.controller_input(Key::Activate, idle(), now), Action::Import);
    panel.controller_input(Key::Left, idle(), now);
    assert_eq!(panel.status().controller_control, Some(Control::Refresh));
    assert_eq!(
        panel.controller_input(Key::Activate, idle(), now),
        Action::Refresh
    );
}
#[test]
fn mouse_takeover_same_entry_restores_footer_without_disarming_confirmation() {
    let mut panel = Panel::default();
    panel.open();
    panel.install(catalog(1));
    panel.controller_input(Key::Right, idle(), Duration::ZERO);
    panel.controller_input(Key::Activate, idle(), Duration::ZERO);
    assert!(panel.rows(idle(), Duration::ZERO)[13].contains("(DELETE)"));
    assert!(panel.pointer_takeover());
    assert!(
        !panel.pointer_focus(0),
        "hovering the same entry need not move selection"
    );
    assert!(
        panel.status().confirming,
        "input presentation must retain the real intent"
    );
    assert_eq!(panel.status().controller_control, None);
    assert_eq!(
        panel.rows(idle(), Duration::ZERO)[13],
        "UP DOWN SELECT - ENTER LOAD - D DELETE - ESC BACK"
    );
    assert!(panel.pointer_footer(13).unwrap().contains("D DELETE"));
    assert!(
        !panel.pointer_takeover(),
        "unchanged mouse input keeps cached rows"
    );
    assert_eq!(
        panel.input(Key::Delete, idle(), Duration::from_secs(1)),
        Action::Delete {
            slot: "hand:0".into(),
            revision: [0; 32],
        }
    );
}
#[test]
fn export_uses_selected_readable_slot_without_changing_indices_or_load_confirmation() {
    let mut panel = Panel::default();
    assert!(panel.export_selected(idle()).is_none());
    panel.open();
    panel.install(catalog(2));
    assert_eq!(panel.export_selected(idle()).as_deref(), Some("hand:0"));
    assert_eq!(panel.status().selected, 0);
    assert!(
        panel
            .export_selected(Snapshot {
                enabled: false,
                ..idle()
            })
            .is_none()
    );
    assert!(
        panel
            .export_selected(Snapshot {
                operation: Operation::Loading,
                ..idle()
            })
            .is_none()
    );
    let mut unreadable = catalog(1);
    unreadable.entries[0].readable = false;
    panel.install(unreadable);
    assert!(panel.export_selected(idle()).is_none());
    panel.install(catalog(2));
    for lang in [Lang::En, Lang::Cs] {
        panel.set_language(lang);
        assert!(
            panel
                .rows(idle(), Duration::ZERO)
                .iter()
                .all(|row| row.chars().count() <= WIDTH)
        );
    }
    panel.input(Key::Activate, idle(), Duration::ZERO);
    panel.export_selected(idle());
    assert_eq!(
        panel.input(Key::Activate, idle(), Duration::ZERO),
        Action::Consumed,
        "Export clears an armed Load"
    );
}
#[test]
fn czech_catalog_and_failed_scan_keep_language_without_changing_slot_commands() {
    let mut p = Panel::default();
    p.set_language(Lang::Cs);
    p.open();
    let mut empty = catalog(0);
    empty.language = Some(Lang::Cs);
    p.install(empty);
    assert_eq!(p.rows(idle(), Duration::ZERO)[0], "Uložené hry");
    assert!(
        p.rows(idle(), Duration::ZERO)
            .iter()
            .any(|s| s == "Zatím nejsou žádné uložené hry")
    );
    p.install(Catalog {
        entries: vec![],
        language: None,
        issue: Some(Issue::Read),
    });
    assert_eq!(p.status().language, Lang::Cs);
    assert!(p.rows(idle(), Duration::ZERO)[0].starts_with("Uložené hry"));
    p.install(catalog(2));
    p.input(Key::Down, idle(), Duration::ZERO);
    p.input(Key::Activate, idle(), Duration::ZERO);
    assert!(p.rows(idle(), Duration::ZERO)[12].starts_with("Opravdu?"));
    let revision = p.status().revision;
    p.set_language(Lang::Cs);
    p.rows(idle(), Duration::ZERO);
    assert_eq!(p.status().revision, revision);
    assert_eq!(
        p.input(Key::Activate, idle(), Duration::from_secs(1)),
        Action::Load {
            slot: "hand:1".into(),
            revision: [1; 32],
        }
    );
    for notice in [
        Notice::None,
        Notice::Deleted,
        Notice::ReadFailed,
        Notice::WriteFailed,
        Notice::Unsupported,
        Notice::NoSave,
        Notice::PickerFailed,
    ] {
        p.report(notice);
        assert!(
            p.rows(idle(), Duration::ZERO)
                .iter()
                .all(|s| s.chars().count() <= WIDTH)
        );
    }
    let mut unreadable = catalog(1);
    unreadable.entries[0].readable = false;
    p.install(unreadable);
    assert!(p.rows(idle(), Duration::ZERO)[2].ends_with("Nelze otevřít"));
    assert_eq!(
        p.input(Key::Activate, idle(), Duration::ZERO),
        Action::Consumed
    );
    p.input(Key::Delete, idle(), Duration::ZERO);
    assert_eq!(
        p.input(Key::Delete, idle(), Duration::from_secs(1)),
        Action::Delete {
            slot: "hand:0".into(),
            revision: [0; 32],
        }
    );
    p.set_language(Lang::En);
    assert_eq!(p.rows(idle(), Duration::ZERO)[0], "SAVED GAMES");
}
#[test]
fn meaningful_unicode_rows_keep_selected_slot_actions_cached_and_bounded() {
    let mut p = Panel::default();
    p.open();
    let mut c = catalog(7);
    c.entries[0].summary = Some(crate::saves::catalog::summary::Summary {
        place: "Malostranské náměstí".into(),
        facts: "12:00 | 10 000 Kč | před 5 min".into(),
        saved: "2026-12-01 14:36".into(),
        vehicle: "sedan - Schade|Avanta|1.4 T".into(),
        condition: "Zdraví 100% | Bez jízdenky".into(),
        czech: true,
    });
    p.install(c);
    let rows = p.rows(idle(), Duration::ZERO);
    assert!(rows[0].starts_with("SAVED GAMES"));
    assert!(rows[1].contains("Schade|Avanta|1.4 T"));
    assert!(rows[2].contains("Malostranské náměstí"));
    assert!(rows[3].contains("10 000 Kč"));
    assert!(rows[13].contains("ENTER LOAD"));
    assert!(rows.iter().all(|row| row.chars().count() <= WIDTH));
    let revision = p.status().revision;
    p.rows(idle(), Duration::from_secs(60));
    assert_eq!(p.status().revision, revision);
    p.input(Key::Activate, idle(), Duration::from_secs(60));
    assert_eq!(
        p.input(Key::Activate, idle(), Duration::from_secs(61)),
        Action::Load {
            slot: "hand:0".into(),
            revision: [0; 32],
        }
    );
}
#[test]
fn source_three_second_load_delete_confirmation_is_slot_and_operation_specific() {
    let mut p = Panel::default();
    assert_eq!(p.open(), Action::Refresh);
    assert!(p.is_open());
    p.install(catalog(2));
    let t = Duration::from_secs(1);
    assert_eq!(p.input(Key::Activate, idle(), t), Action::Consumed);
    assert!(p.status().confirming);
    // Three-second timer has expired; a second press starts a new confirmation.
    assert_eq!(
        p.input(Key::Activate, idle(), t + CONFIRM),
        Action::Consumed
    );
    assert_eq!(
        p.input(
            Key::Activate,
            idle(),
            t + CONFIRM + Duration::from_millis(1)
        ),
        Action::Load {
            slot: "hand:0".into(),
            revision: [0; 32],
        }
    );
    assert!(!p.status().confirming);
    p.input(Key::Delete, idle(), t);
    // Load cannot confirm a pending delete.
    assert_eq!(p.input(Key::Activate, idle(), t), Action::Consumed);
    assert_eq!(
        p.input(Key::Activate, idle(), t),
        Action::Load {
            slot: "hand:0".into(),
            revision: [0; 32],
        }
    );
    p.input(Key::Delete, idle(), t);
    p.input(Key::Down, idle(), t);
    assert!(!p.status().confirming);
    assert_eq!(p.input(Key::Delete, idle(), t), Action::Consumed);
    assert_eq!(
        p.input(Key::Delete, idle(), t),
        Action::Delete {
            slot: "hand:1".into(),
            revision: [1; 32],
        }
    );
}
#[test]
fn refresh_preserves_identity_and_source_unchanged_buttons_but_new_content_resets_confirmation() {
    let mut p = Panel::default();
    p.open();
    p.install(catalog(7));
    p.input(Key::Right, idle(), Duration::ZERO);
    assert_eq!(p.status().selected, 5);
    assert_eq!(p.status().page, 1);
    p.input(Key::Activate, idle(), Duration::ZERO);
    p.install(catalog(7));
    assert!(p.status().confirming);
    let mut changed = catalog(7);
    changed.entries.reverse();
    p.install(changed);
    assert_eq!(p.status().selected, 1); // hand:5 survived the reorder.
    assert_eq!(p.status().selected_slot, Some("hand:5"));
    assert!(!p.status().confirming);
    p.input(Key::Left, idle(), Duration::ZERO);
    assert_eq!(p.status().selected, 0);
    let mut bad = catalog(1);
    bad.entries[0].readable = false;
    p.install(bad);
    assert_eq!(
        p.input(Key::Activate, idle(), Duration::ZERO),
        Action::Consumed
    );
    assert!(!p.status().confirming);
    p.input(Key::Delete, idle(), Duration::ZERO);
    assert_eq!(
        p.input(Key::Delete, idle(), Duration::ZERO),
        Action::Delete {
            slot: "hand:0".into(),
            revision: [0; 32],
        }
    );
}
#[test]
fn cached_rows_distinguish_missing_partial_and_error_and_busy_cannot_deliver_actions() {
    let mut p = Panel::default();
    p.open();
    assert!(
        p.rows(idle(), Duration::ZERO)
            .iter()
            .any(|s| s == "NO SAVED GAMES YET")
    );
    p.install(Catalog {
        entries: vec![],
        language: None,
        issue: Some(Issue::Read),
    });
    assert!(
        p.rows(idle(), Duration::ZERO)
            .iter()
            .any(|s| s == "SAVE LIST IS INCOMPLETE")
    );
    p.install(catalog(7));
    let mut fractional = catalog(7);
    fractional.entries[0].money = 500.5;
    p.install(fractional);
    assert_eq!(p.rows(idle(), Duration::ZERO)[3], "  501 KC");
    p.rows(idle(), Duration::ZERO);
    let revision = p.status().revision;
    let ptrs: Vec<_> = p
        .rows(idle(), Duration::from_secs(100))
        .iter()
        .map(|s| s.as_ptr())
        .collect();
    assert_eq!(p.status().revision, revision);
    assert_eq!(
        ptrs,
        p.rows(idle(), Duration::from_secs(200))
            .iter()
            .map(|s| s.as_ptr())
            .collect::<Vec<_>>()
    );
    for operation in [Operation::Reading, Operation::Deleting, Operation::Loading] {
        let busy = Snapshot {
            operation,
            ..idle()
        };
        for key in [Key::Activate, Key::Delete, Key::Refresh, Key::Back] {
            assert_eq!(p.input(key, busy, Duration::ZERO), Action::Consumed);
        }
        assert!(p.is_open());
    }
    let disabled = Snapshot {
        enabled: false,
        ..idle()
    };
    assert_eq!(
        p.input(Key::Refresh, disabled, Duration::ZERO),
        Action::Consumed
    );
    for notice in [
        Notice::Deleted,
        Notice::ReadFailed,
        Notice::WriteFailed,
        Notice::Unsupported,
        Notice::NoSave,
        Notice::PickerFailed,
    ] {
        p.report(notice);
        assert!(
            p.rows(idle(), Duration::ZERO)
                .iter()
                .all(|s| s.is_ascii() && s.len() <= WIDTH)
        );
    }
    p.input(Key::Up, idle(), Duration::ZERO);
    assert_eq!(p.status().selected, 6);
    assert_eq!(
        p.input(Key::Refresh, idle(), Duration::ZERO),
        Action::Refresh
    );
    assert_eq!(p.input(Key::Back, idle(), Duration::ZERO), Action::Back);
    assert!(!p.is_open());
}
