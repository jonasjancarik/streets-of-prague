use super::*;

const ALL: Supports = Supports {
    time: true,
    season: true,
    weather: true,
    view: true,
    character: true,
};
const TODAY: f64 = 200.; // summer
fn open(saved: Saved, supports: Supports) -> Screen {
    let mut s = Screen::default();
    s.open(
        Open {
            lang: Lang::En,
            now: [14, 5],
            today: TODAY,
            place: Place::Default,
            view: SourceView::Third,
            sound: true,
            character: None,
            supports,
        },
        saved,
    );
    s
}
fn found() -> Saved {
    Saved::Found(Box::new([
        Card {
            place: "Újezd".into(),
            info: "21:30 | 1,200 Kč | 2 h ago".into(),
        },
        Card {
            place: "Újezd".into(),
            info: "21:30 | 1 200 Kč | před 2 h".into(),
        },
    ]))
}
fn select(s: &mut Screen, item: Item) {
    for _ in 0..MAX_ITEMS {
        if s.selected() == item {
            return;
        }
        assert_eq!(s.input(Key::Down, TODAY), Action::Consumed);
    }
    panic!("{item:?} is not on the screen");
}
fn shown(s: &mut Screen) -> Vec<String> {
    s.rows(true)
        .iter()
        .filter(|l| !l.is_empty())
        .cloned()
        .collect()
}

#[test]
fn saved_game_continues_and_new_game_brings_the_choices_back() {
    let mut s = open(found(), ALL);
    assert!(s.resuming());
    let rows = shown(&mut s);
    assert_eq!(rows[0], "Saved game");
    assert_eq!(rows[1], "Újezd");
    assert!(rows.iter().any(|r| r == " - Continue"));
    assert!(rows.iter().any(|r| r == "   New game"));
    assert!(
        !rows.iter().any(|r| r.contains("Season")),
        "game rows hide while resuming"
    );
    // Source "New game", then Back returns to the saved game it left.
    select(&mut s, Item::Fresh);
    assert_eq!(s.input(Key::Activate, TODAY), Action::Consumed);
    assert!(!s.resuming());
    assert_eq!(s.selected(), Item::Go, "focus returns to the button");
    assert!(shown(&mut s).iter().any(|r| r == " - Start new game"));
    assert!(shown(&mut s).iter().any(|r| r.contains("ESC BACK")));
    assert_eq!(s.input(Key::Back, TODAY), Action::Consumed);
    assert!(s.resuming());
    let Action::Start(choice) = s.input(Key::Activate, TODAY) else {
        panic!("Continue starts");
    };
    assert!(choice.resume);
    assert_eq!(choice.time, None, "a save keeps its own time");
    assert_eq!(s.phase(), Phase::Starting);
    assert_eq!(
        s.input(Key::Down, TODAY),
        Action::Consumed,
        "pressed: keys are held"
    );
    let rows = shown(&mut s);
    assert!(rows.iter().any(|r| r == "Loading..."));
    assert!(!rows.iter().any(|r| r.contains("Continue")));
}

#[test]
fn new_game_choices_follow_source_rules() {
    let mut s = open(Saved::None, ALL);
    assert!(shown(&mut s).iter().any(|r| r == " - Start game"));
    assert!(
        shown(&mut s)
            .iter()
            .any(|r| r == "   Time          Now 14:05")
    );
    select(&mut s, Item::Season);
    // Summer is today's season: arrows step to the neighbours' typical days.
    assert_eq!(s.input(Key::Right, TODAY), Action::Consumed);
    select(&mut s, Item::Time);
    s.input(Key::Right, TODAY);
    s.input(Key::Right, TODAY);
    select(&mut s, Item::Weather);
    for _ in 0..4 {
        s.input(Key::Right, TODAY);
    }
    select(&mut s, Item::View);
    s.input(Key::Left, TODAY);
    select(&mut s, Item::Sound);
    s.input(Key::Activate, TODAY);
    select(&mut s, Item::Go);
    let Action::Start(choice) = s.input(Key::Activate, TODAY) else {
        panic!("start");
    };
    assert_eq!(
        choice,
        Choice {
            resume: false,
            time: Some(13. * 3600.),
            season_day: 293.,
            weather: Kind::Mist,
            view: SourceView::First,
            sound: false,
        }
    );
    // The card: place, then season · time · weather (HUD separators).
    let rows = shown(&mut s);
    assert_eq!(rows[0], "New game");
    assert_eq!(rows[1], "Default start");
    assert_eq!(rows[2], "Autumn - Midday - Mist beta");
    assert_eq!(
        s.items(true).card.unwrap()[2],
        "Autumn · Midday · Mist (beta)",
        "structured items keep Source punctuation"
    );
}

#[test]
fn season_back_to_today_uses_today_and_arrows_stop_at_the_ends() {
    let mut s = open(Saved::None, ALL);
    select(&mut s, Item::Season);
    s.input(Key::Left, TODAY); // spring typical day
    s.input(Key::Left, TODAY); // stays at the first chip
    s.input(Key::Right, TODAY); // summer again: today, not its typical day
    select(&mut s, Item::Go);
    let later = TODAY + 1.; // the screen was kept open past midnight
    let Action::Start(choice) = s.input(Key::Activate, later) else {
        panic!("start");
    };
    assert_eq!(choice.season_day, later);
    assert_eq!(choice.time, None);
    assert_eq!(choice.weather, Kind::Clear);
}

#[test]
fn unsupported_rows_are_gates_and_never_edit() {
    let none = Supports {
        time: false,
        season: false,
        weather: false,
        view: true,
        character: false,
    };
    let mut s = open(Saved::Off, none);
    for item in [
        Item::Season,
        Item::Time,
        Item::Weather,
        Item::Character,
        Item::Graphics,
    ] {
        select(&mut s, item);
        let before = s.rows(true).to_vec();
        assert_eq!(s.input(Key::Right, TODAY), Action::Consumed);
        assert_eq!(s.input(Key::Activate, TODAY), Action::Consumed);
        assert_eq!(s.rows(true), &before[..], "{item:?} unchanged");
        assert!(
            s.rows(true)
                .iter()
                .any(|r| r == "NOT AVAILABLE IN THIS GAME YET")
        );
    }
    select(&mut s, Item::Place);
    assert!(
        s.rows(true)
            .iter()
            .any(|r| r.starts_with("RANDOM STREET AND MAP PICK"))
    );
    select(&mut s, Item::Go);
    assert!(
        s.rows(true)
            .iter()
            .any(|r| r == "SAVING IS OFF FOR THIS RUN")
    );
    let Action::Start(choice) = s.input(Key::Activate, TODAY) else {
        panic!("start without a profile");
    };
    assert!(!choice.resume);
    let items = s.items(true);
    assert!(!items.items.is_empty());
}

#[test]
fn reading_slot_holds_the_button_and_failed_continue_offers_a_new_game() {
    let mut s = open(Saved::Reading, ALL);
    assert_eq!(
        s.input(Key::Activate, TODAY),
        Action::Consumed,
        "never before the slot is known"
    );
    assert_eq!(s.phase(), Phase::Choosing);
    assert!(
        s.rows(false)
            .iter()
            .any(|r| r == "GAME IS STILL GETTING READY")
    );
    assert!(s.rows(false).iter().any(|r| r == "Loading..."));
    s.saved_read(found());
    assert!(s.resuming());
    assert!(matches!(s.input(Key::Activate, TODAY), Action::Start(c) if c.resume));
    s.continue_failed(Notice::Unsupported);
    assert_eq!(s.phase(), Phase::Choosing);
    assert!(!s.resuming());
    assert!(
        shown(&mut s)
            .iter()
            .any(|r| r == "THIS SAVE IS NOT SUPPORTED YET")
    );
    assert!(shown(&mut s).iter().any(|r| r == " - Start new game"));
    // A late read never replaces what is on screen.
    s.saved_read(Saved::None);
    assert!(matches!(s.saved(), Saved::Found(_)));
    s.close();
    assert_eq!(s.input(Key::Activate, TODAY), Action::Ignored);
}

#[test]
fn lost_save_is_said_and_language_toggles_through_the_host() {
    let mut s = open(Saved::Lost, ALL);
    let rows = s.rows(true).to_vec();
    assert_eq!(rows[3], "The saved game from an earlier version can't be");
    assert_eq!(rows[4], "opened.");
    select(&mut s, Item::Language);
    assert_eq!(s.input(Key::Activate, TODAY), Action::Language);
    s.set_language(Lang::Cs);
    let rows = s.rows(true).to_vec();
    assert_eq!(rows[3], "Uloženou hru z dřívější verze nejde otevřít.");
    assert!(rows.iter().any(|r| r == " - Jazyk         English"));
    assert!(rows.iter().any(|r| r == "   Čas           Teď 14:05"));
    assert!(rows.iter().any(|r| r == "   Začít hru"));
    let revision = s.revision();
    s.rows(true);
    s.set_language(Lang::Cs);
    s.rows(true);
    assert_eq!(s.revision(), revision, "unchanged rows are retained");
}

#[test]
fn every_state_fits_the_hud_in_both_languages() {
    for lang in [Lang::En, Lang::Cs] {
        for saved in [
            Saved::Off,
            Saved::Reading,
            Saved::None,
            Saved::Lost,
            found(),
        ] {
            let mut s = open(saved, ALL);
            s.set_language(lang);
            for _ in 0..MAX_ITEMS {
                for key in [Key::Right, Key::Right, Key::Right] {
                    s.input(key, TODAY);
                    for ready in [false, true] {
                        assert!(s.rows(ready).iter().all(|r| r.chars().count() <= WIDTH));
                    }
                }
                s.input(Key::Down, TODAY);
            }
            s.continue_failed(Notice::ReadFailed);
            assert!(s.rows(true).iter().all(|r| r.chars().count() <= WIDTH));
        }
    }
}

#[test]
fn czech_labels_are_the_source_cs_strings() {
    let source = include_str!("../../../../../src/cs.ts");
    for en in [
        "Continue",
        "Start game",
        "Saved game",
        "Start new game",
        "New game",
        "Place",
        "Season",
        "Time",
        "Weather",
        "View",
        "Character",
        "Graphics",
        "Language",
        "Location from link",
        "Spring",
        "Summer",
        "Autumn",
        "Winter",
        "Morning",
        "Midday",
        "Evening",
        "Night",
        "Clear",
        "Cloudy",
        "Rain",
        "Thunderstorm",
        "Mist",
        "Snow",
        "Sound on",
        "Sound off",
        "Loading…",
        "The saved game from an earlier version can’t be opened.",
    ] {
        let cs = text(Lang::Cs, en);
        assert_ne!(cs, en, "{en} has a Czech text");
        let quoted = format!("'{en}': '{cs}'");
        let bare = format!("{en}: '{cs}'");
        assert!(
            source.contains(&quoted) || source.contains(&bare),
            "{en} -> {cs} is cs.ts"
        );
    }
    assert!(source.contains("'Now {time}': 'Teď {time}'"));
    assert!(source.contains("'From above': 'Shora'"));
}

#[test]
fn source_season_helpers() {
    assert_eq!(season_of_day(59.), Season::Winter);
    assert_eq!(season_of_day(60.), Season::Spring);
    assert_eq!(season_of_day(244.), Season::Autumn);
    assert_eq!(season_of_day(335.), Season::Winter);
    assert_eq!(season_start_day(Season::Winter, TODAY), 15.);
    assert_eq!(season_start_day(Season::Summer, TODAY), TODAY);
    assert_eq!(Time::Night.seconds(), Some(5400.));
}

#[test]
fn character_row_opens_the_source_picker_and_tells_the_host() {
    let mut s = open(found(), ALL);
    select(&mut s, Item::Character);
    assert!(shown(&mut s).iter().any(|r| r == " - Character     Random"));
    // Choose someone: the modal picker, focused on the current pick.
    assert_eq!(s.input(Key::Activate, TODAY), Action::Consumed);
    assert!(s.picker_open());
    let rows = s.rows(true).to_vec();
    assert_eq!(rows[0], "Who do you want to be");
    assert_eq!(rows[1], "Someone new each game");
    assert_eq!(rows[3], " - * Someone new each game");
    let items = s.items(true);
    let picker = items.picker.expect("structured picker");
    assert_eq!(picker.tiles.len(), 15);
    assert_eq!(picker.tiles[9].id, Some("male-adult-04"));
    // Left/Right do nothing in the list; Esc closes it without a change.
    assert_eq!(s.input(Key::Right, TODAY), Action::Consumed);
    assert_eq!(s.input(Key::Back, TODAY), Action::Consumed);
    assert!(!s.picker_open());
    assert!(s.resuming(), "Esc in the picker is not the screen's Back");
    assert_eq!(s.character(), None);
    // Pick the ninth body: focus previews, the first Enter picks, the second takes.
    s.input(Key::Activate, TODAY);
    for _ in 0..9 {
        s.input(Key::Down, TODAY);
    }
    assert_eq!(s.input(Key::Activate, TODAY), Action::Consumed);
    assert_eq!(s.input(Key::Activate, TODAY), Action::Character(Some(8)));
    assert!(!s.picker_open());
    assert_eq!(s.character(), Some(8));
    assert_eq!(s.selected(), Item::Character, "focus returns to the row");
    assert!(
        shown(&mut s)
            .iter()
            .any(|r| r == " - Character     Black jacket over a hoodie")
    );
    s.set_language(Lang::Cs);
    let row = s
        .items(true)
        .items
        .into_iter()
        .find(|i| i.item == Item::Character)
        .unwrap();
    assert_eq!(
        (row.label, row.value.as_str()),
        ("Postava", "Černá bunda přes mikinu")
    );
    assert!(row.editable);
    // Source Random chip: someone new each game, told on at once.
    assert_eq!(s.input(Key::Left, TODAY), Action::Character(None));
    assert_eq!(s.character(), None);
    assert!(
        shown(&mut s)
            .iter()
            .any(|r| r == " - Postava       Náhodná")
    );
    // The button is unreachable while the picker is open.
    s.input(Key::Activate, TODAY);
    for _ in 0..30 {
        assert!(!matches!(s.input(Key::Down, TODAY), Action::Start(_)));
    }
    s.input(Key::Back, TODAY);
    select(&mut s, Item::Go);
    assert!(matches!(s.input(Key::Activate, TODAY), Action::Start(c) if c.resume));
}

#[test]
fn character_gate_without_host_support_keeps_its_value_hidden() {
    let mut s = Screen::default();
    s.open(
        Open {
            lang: Lang::En,
            now: [9, 0],
            today: TODAY,
            place: Place::Default,
            view: SourceView::Third,
            sound: true,
            character: Some(3),
            supports: Supports {
                character: false,
                ..ALL
            },
        },
        Saved::None,
    );
    select(&mut s, Item::Character);
    assert_eq!(s.input(Key::Activate, TODAY), Action::Consumed);
    assert_eq!(s.input(Key::Left, TODAY), Action::Consumed);
    assert!(!s.picker_open());
    assert_eq!(s.character(), Some(3), "a gate never rewrites the pick");
    assert!(shown(&mut s).iter().any(|r| r == " - Character     -"));
}
