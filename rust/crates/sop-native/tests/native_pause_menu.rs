// Embeds the complete host API; Main also consumes difficulty controls.
#[allow(dead_code)]
#[path = "../src/native_pause_menu.rs"]
mod native_pause_menu;
use native_pause_menu::*;
fn ready() -> Snapshot {
    Snapshot {
        save: Gate::Ready,
        load: Gate::Ready,
        operation: Operation::Idle,
    }
}
#[test]
fn pause_owner_resume_and_nested_sound_settings_are_explicit() {
    let mut menu = Menu::default();
    assert!(!menu.is_open());
    assert_eq!(menu.input(Key::Activate, ready()), Action::Ignored);
    for prior in [false, true] {
        assert_eq!(menu.toggle(prior, Operation::Idle), Transition::Opened);
        assert_eq!(menu.input(Key::Sound, ready()), Action::AudioSettings);
        assert!(menu.is_open()); // Host opens F10 with previous_pause=true.
        assert_eq!(
            menu.input(Key::Close, ready()),
            Action::Resume {
                restore_pause: prior
            }
        );
        assert_eq!(menu.close(Operation::Idle), None);
    }
    menu.toggle(true, Operation::Idle);
    menu.input(Key::Down, ready());
    menu.dismiss();
    assert!(!menu.is_open());
    assert_eq!(menu.status().selected, 0);
    assert_eq!(menu.close(Operation::Idle), None);
    menu.toggle(false, Operation::Idle);
    assert_eq!(
        menu.toggle(true, Operation::Idle),
        Transition::Closed {
            restore_pause: false
        }
    );
}
#[test]
fn real_manual_slot_actions_and_all_unavailable_gates_have_no_hidden_side_effects() {
    assert_eq!(MANUAL_SLOT, "hand:1");
    let mut menu = Menu::default();
    menu.toggle(false, Operation::Idle);
    menu.input(Key::Down, ready());
    assert_eq!(menu.input(Key::Activate, ready()), Action::SaveManual);
    for gate in [
        Gate::ProfileDisabled,
        Gate::Preparing,
        Gate::Busy,
        Gate::Unsettled,
        Gate::Unsupported,
    ] {
        let s = Snapshot {
            save: gate,
            ..ready()
        };
        assert_eq!(menu.input(Key::Activate, s), Action::Consumed);
        assert_eq!(menu.status().notice, Notice::Unavailable(gate));
        assert!(!menu.rows(s)[2].is_empty());
    }
    menu.input(Key::Down, ready());
    assert_eq!(menu.input(Key::Activate, ready()), Action::LoadManual);
    menu.input(Key::Down, ready());
    assert_eq!(menu.input(Key::Activate, ready()), Action::AudioSettings);
    menu.input(Key::Down, ready());
    assert_eq!(menu.input(Key::Activate, ready()), Action::WeatherSettings);
    menu.input(Key::Down, ready());
    assert_eq!(menu.input(Key::Activate, ready()), Action::Settings);
    menu.input(Key::Down, ready());
    assert_eq!(menu.input(Key::Activate, ready()), Action::Quit);
    menu.input(Key::Down, ready());
    assert_eq!(menu.input(Key::Activate, ready()), Action::Consumed);
    assert_eq!(menu.status().notice, Notice::ConfirmNew);
    menu.input(Key::Down, ready());
    assert_eq!(menu.input(Key::Activate, ready()), Action::Consumed);
    assert_eq!(menu.status().notice, Notice::ConfirmReturn);
    menu.input(Key::Down, ready());
    assert_eq!(menu.status().selected, 0);
    menu.input(Key::Up, ready());
    assert_eq!(menu.status().selected, 8);
}
#[test]
fn actual_loading_owns_pause_while_background_saving_allows_resume() {
    let mut menu = Menu::default();
    menu.toggle(false, Operation::Idle);
    let loading = Snapshot {
        operation: Operation::Loading,
        ..ready()
    };
    for key in [Key::Close, Key::Activate, Key::Sound, Key::Up, Key::Down] {
        assert_eq!(menu.input(key, loading), Action::Consumed);
    }
    assert_eq!(menu.close(Operation::Loading), None);
    assert_eq!(menu.toggle(false, Operation::Loading), Transition::Blocked);
    assert!(menu.is_open());
    assert_eq!(menu.rows(loading)[2], "LOADING GAME");
    menu.input(Key::Down, ready());
    let saving = Snapshot {
        operation: Operation::Saving,
        ..ready()
    };
    assert_eq!(menu.input(Key::Activate, saving), Action::Consumed);
    assert_eq!(menu.rows(saving)[2], "SAVING GAME");
    assert_eq!(
        menu.input(Key::Close, saving),
        Action::Resume {
            restore_pause: false
        }
    );
    assert_eq!(menu.toggle(false, Operation::Loading), Transition::Blocked);
}
#[test]
fn cached_readable_rows_report_only_real_receipts_without_internal_paths() {
    let mut menu = Menu::default();
    menu.toggle(false, Operation::Idle);
    let pointer = menu.rows(ready()).as_ptr();
    let revision = menu.status().revision;
    for _ in 0..10000 {
        assert_eq!(menu.rows(ready()).as_ptr(), pointer);
    }
    assert_eq!(menu.status().revision, revision);
    for notice in [
        Notice::Saved,
        Notice::Loaded,
        Notice::NoSave,
        Notice::ReadFailed,
        Notice::WriteFailed,
        Notice::StorageFull,
        Notice::UnsupportedSave,
    ] {
        menu.report(notice);
        assert_eq!(menu.status().notice, notice);
        let rows = menu.rows(ready());
        assert_eq!(rows.len(), 16);
        assert!(!rows[2].is_empty());
        if notice == Notice::StorageFull {
            assert_eq!(rows[2], "STORAGE FULL - FREE SPACE AND RETRY");
        }
        assert!(rows.iter().all(|row| {
            row.chars().count() <= 48
                && row
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || " -/.:|ČŠ".contains(c))
        }));
        assert!(
            !rows
                .iter()
                .any(|row| row.contains("hand:") || row.contains("save-dir"))
        );
    }
}

#[test]
fn language_footer_is_not_an_indexed_item_and_retains_pause_and_real_receipts() {
    let mut menu = Menu::default();
    menu.toggle(true, Operation::Idle);
    menu.input(Key::Down, ready());
    assert_eq!(menu.status().selected, 1);
    assert!(menu.rows(ready())[14].ends_with("L ČEŠTINA"));
    assert_eq!(menu.input(Key::Language, ready()), Action::Language);
    // Command delivery alone never invents a preference write or changes state.
    assert_eq!(menu.status().language, language::Lang::En);
    assert!(menu.status().language_receipt.is_none());
    let next = language::next(menu.status().language);
    menu.set_language(next);
    for receipt in [
        language::Receipt::Stored,
        language::Receipt::SessionOnly,
        language::Receipt::WriteFailed,
    ] {
        menu.report_language(receipt);
        let rows = menu.rows(ready());
        assert!(rows[14].ends_with("L ENGLISH"));
        assert!(!rows[1].is_empty());
        assert!(rows.iter().all(|row| row.chars().count() <= 48));
        assert_eq!(menu.status().selected, 1);
        assert_eq!(menu.status().language_receipt, Some(receipt));
    }
    menu.report(Notice::StorageFull);
    assert_eq!(menu.rows(ready())[2], "Plné úložiště - uvolni místo a zkus to znovu");
    let loading = Snapshot {
        operation: Operation::Loading,
        ..ready()
    };
    assert_eq!(menu.input(Key::Language, loading), Action::Consumed);
    assert_eq!(menu.input(Key::Activate, ready()), Action::SaveManual);
    assert_eq!(
        menu.input(Key::Close, ready()),
        Action::Resume {
            restore_pause: true
        }
    );
}
