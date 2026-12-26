use super::*;

/// Source characters.ts LOOKS, keyed by name exactly as written there.
const SOURCE_LOOKS: [(&str, &str); 14] = [
    ("female-adult-01", "Pink shirt and jeans"),
    ("female-adult-03", "Red summer top"),
    ("female-adult-05", "Tan blazer and blue shirt"),
    ("female-adult-08", "Olive T-shirt and jeans"),
    ("female-adult-11", "Brown jumper and pleated skirt"),
    ("female-adult-14", "Grey wrap cardigan"),
    ("business-female-02", "Burgundy suit and glasses"),
    ("male-adult-01", "Striped polo shirt"),
    ("male-adult-04", "Black jacket over a hoodie"),
    ("male-adult-07", "Navy overshirt"),
    ("male-adult-10", "Burgundy track jacket"),
    ("male-adult-13", "Argyle zip cardigan"),
    ("male-adult-17", "Cap and colour-block hoodie"),
    ("business-male-03", "Dark suit and tie"),
];
/// rocketboxClips.ts AVATARS order.
const SOURCE_AVATARS: [&str; 14] = [
    "female-adult-01",
    "female-adult-03",
    "female-adult-05",
    "female-adult-08",
    "female-adult-11",
    "female-adult-14",
    "business-female-02",
    "male-adult-01",
    "male-adult-04",
    "male-adult-07",
    "male-adult-10",
    "male-adult-13",
    "male-adult-17",
    "business-male-03",
];

#[test]
fn catalogue_looks_and_portraits_follow_source() {
    assert_eq!(AVATARS, SOURCE_AVATARS);
    for (i, name) in AVATARS.iter().enumerate() {
        let en = SOURCE_LOOKS.iter().find(|(n, _)| n == name).unwrap().1;
        assert_eq!(look(Lang::En, i as u8), en);
        let cs = look(Lang::Cs, i as u8);
        assert_ne!(cs, en, "{name} has no cs.ts translation");
        assert_eq!(head(i as u8), format!("portraits/avatars/{name}-head.webp"));
        assert_eq!(portrait(i as u8), format!("portraits/avatars/{name}.webp"));
    }
    assert_eq!(look(Lang::Cs, 8), "Černá bunda přes mikinu");
}

#[test]
fn stored_name_round_trips_and_unknown_reads_as_someone_new() {
    assert_eq!(saved(Some("male-adult-04")), Some(8));
    assert_eq!(saved(Some("business-male-03")), Some(13));
    assert_eq!(saved(None), None);
    // Unknown/removed names and Source looks from another list: someone new
    // each game. Nothing here rewrites the stored value.
    assert_eq!(saved(Some("male-adult-99")), None);
    assert_eq!(saved(Some("")), None);
    assert_eq!(saved(Some("8")), None, "stored by name, not index");
    assert_eq!(stored(Some(8)), Some("male-adult-04"));
    assert_eq!(stored(None), None, "None removes the key");
}

#[test]
fn body_is_the_pick_or_anyone_modulo_the_cast() {
    assert_eq!(body(Some(3), 99), 3);
    assert_eq!(body(None, 0), 0);
    assert_eq!(body(None, 15), 1);
    assert_eq!(body(None, u32::MAX), (u32::MAX % 14) as u8);
    // Source keeps `anyone` for the page: Random again is the same body.
    assert_eq!(body(None, 41), body(None, 41));
}

fn tiles_checked(p: &Picker) -> Vec<Character> {
    p.view(Lang::En)
        .tiles
        .into_iter()
        .filter(|t| t.checked)
        .map(|t| t.character)
        .collect()
}

#[test]
fn picker_previews_then_picks_on_first_and_takes_on_second_click() {
    let mut p = Picker::default();
    p.open(Some(2));
    assert!(p.is_open());
    let v = p.view(Lang::En);
    assert_eq!(v.title, "Who do you want to be?");
    assert_eq!(v.tiles.len(), 15);
    assert_eq!(v.tiles[0].label, "Someone new each game");
    assert_eq!(v.tiles[0].head, None);
    assert_eq!(
        v.tiles[3].head.as_deref(),
        Some("portraits/avatars/female-adult-05-head.webp")
    );
    assert!(
        v.tiles[3].focused && v.tiles[3].checked,
        "the pick has the focus"
    );
    assert_eq!(v.look, "Tan blazer and blue shirt");
    // Focus previews without picking.
    for _ in 0..6 {
        assert_eq!(p.input(Key::Down), Outcome::Consumed);
    }
    assert_eq!(p.shown(), Some(8));
    assert_eq!(p.picked(), Some(2));
    assert_eq!(tiles_checked(&p), vec![Some(2)]);
    // First click picks and arms; the second takes it.
    assert_eq!(p.input(Key::Activate), Outcome::Consumed);
    assert_eq!(p.picked(), Some(8));
    assert!(p.is_open());
    assert_eq!(p.input(Key::Activate), Outcome::Chose(Some(8)));
    assert!(!p.is_open());
}

#[test]
fn picker_already_picked_tile_needs_arming_and_choose_takes_the_pick() {
    let mut p = Picker::default();
    p.open(Some(5));
    // Source: a first click on the current pick only arms it.
    assert_eq!(p.input(Key::Activate), Outcome::Consumed);
    assert!(p.is_open());
    assert_eq!(p.input(Key::Activate), Outcome::Chose(Some(5)));
    // Someone new each game, through the Choose button.
    p.open(Some(5));
    for _ in 0..6 {
        p.input(Key::Up);
    }
    assert_eq!(p.shown(), None);
    p.input(Key::Activate);
    assert_eq!(p.picked(), None);
    assert_eq!(p.view(Lang::En).portrait, None, "Source shows '?'");
    // Up from the first tile wraps to Choose; the view stays on the last preview.
    p.input(Key::Up);
    assert!(p.view(Lang::En).choose_focused);
    assert_eq!(p.shown(), None);
    assert_eq!(p.input(Key::Activate), Outcome::Chose(None));
}

#[test]
fn picker_close_changes_nothing_and_rearming_moves() {
    let mut p = Picker::default();
    p.open(None);
    p.input(Key::Down);
    p.input(Key::Activate);
    assert_eq!(p.picked(), Some(0));
    p.input(Key::Down);
    p.input(Key::Activate);
    assert_eq!(p.picked(), Some(1));
    // Back to the first: the arm moved on, so it is picked again, not taken.
    p.input(Key::Up);
    assert_eq!(p.input(Key::Activate), Outcome::Consumed);
    assert_eq!(p.input(Key::Back), Outcome::Closed);
    assert!(!p.is_open());
    assert_eq!(
        p.input(Key::Activate),
        Outcome::Consumed,
        "closed ignores keys"
    );
}

#[test]
fn picker_rows_fit_the_hud_in_both_languages() {
    for lang in [Lang::En, Lang::Cs] {
        let mut p = Picker::default();
        p.open(Some(4));
        let mut lines: Vec<String> = (0..22).map(|_| String::new()).collect();
        p.write_rows(lang, &mut lines, 48);
        assert!(lines.iter().all(|l| l.chars().count() <= 48));
        assert!(
            lines.iter().all(|l| !l.contains('?')),
            "no HUD glyph for '?'"
        );
        assert_eq!(
            lines[0],
            if lang == Lang::En {
                "Who do you want to be"
            } else {
                "Za koho chcete hrát"
            }
        );
        assert_eq!(lines[1], look(lang, 4));
        assert!(lines[3 + 5].starts_with(" - * "), "{:?}", lines[8]);
        assert_eq!(lines[3 + 15].trim(), text(lang, "Choose"));
    }
    let mut p = Picker::default();
    p.open(None);
    let v = p.view(Lang::Cs);
    assert_eq!(
        (v.title, v.choose, v.close),
        ("Za koho chcete hrát?", "Vybrat", "Zavřít")
    );
    assert_eq!(v.look, "Pokaždé někdo jiný");
}

#[test]
fn czech_strings_are_the_source_cs_strings() {
    for (en, expected) in [
        ("Character", "Postava"),
        ("Random", "Náhodná"),
        ("Choose someone", "Vybrat postavu"),
        ("Who do you want to be?", "Za koho chcete hrát?"),
        ("Someone new each game", "Pokaždé někdo jiný"),
        ("Choose", "Vybrat"),
        ("Close", "Zavřít"),
        ("Pink shirt and jeans", "Růžová košile a džíny"),
        ("Red summer top", "Červený letní top"),
        ("Tan blazer and blue shirt", "Béžové sako a modrá košile"),
        ("Olive T-shirt and jeans", "Olivové tričko a džíny"),
        (
            "Brown jumper and pleated skirt",
            "Hnědý svetr a skládaná sukně",
        ),
        ("Grey wrap cardigan", "Šedý zavinovací svetr"),
        ("Burgundy suit and glasses", "Vínový kostým a brýle"),
        ("Striped polo shirt", "Pruhované polo tričko"),
        ("Black jacket over a hoodie", "Černá bunda přes mikinu"),
        ("Navy overshirt", "Tmavomodrá košilová bunda"),
        ("Burgundy track jacket", "Vínová sportovní bunda"),
        ("Argyle zip cardigan", "Károvaný svetr na zip"),
        ("Cap and colour-block hoodie", "Kšiltovka a barevná mikina"),
        ("Dark suit and tie", "Tmavý oblek a kravata"),
    ] {
        assert_eq!(text(Lang::Cs, en), expected, "{en}");
    }
}

mod stored_preference {
    use crate::persistence::{
        Storage,
        preferences::{LoadContext, PersistenceOutcome, PreferenceEdit, Preferences, ViewFlags},
    };
    use std::collections::BTreeMap;
    #[derive(Default)]
    struct Store {
        map: BTreeMap<String, String>,
        fail: bool,
        log: Vec<String>,
    }
    impl Storage for Store {
        type Error = ();
        fn length(&self) -> Result<usize, ()> {
            Ok(self.map.len())
        }
        fn key(&self, i: usize) -> Result<Option<String>, ()> {
            Ok(self.map.keys().nth(i).cloned())
        }
        fn get_item(&self, key: &str) -> Result<Option<String>, ()> {
            Ok(self.map.get(key).cloned())
        }
        fn set_item(&mut self, key: &str, value: &str) -> Result<(), ()> {
            if self.fail {
                return Err(());
            }
            self.log.push(format!("set {key}={value}"));
            self.map.insert(key.into(), value.into());
            Ok(())
        }
        fn remove_item(&mut self, key: &str) -> Result<(), ()> {
            if self.fail {
                return Err(());
            }
            self.log.push(format!("remove {key}"));
            self.map.remove(key);
            Ok(())
        }
    }
    fn load(store: &Store) -> Preferences {
        Preferences::load(
            store,
            LoadContext {
                lang_query: None,
                host_language: "en",
                view_flags: ViewFlags::default(),
            },
        )
    }
    #[test]
    fn source_saved_and_save_character() {
        let mut store = Store::default();
        assert_eq!(load(&store).character, None);
        store
            .map
            .insert("character".into(), "business-female-02".into());
        let mut prefs = load(&store);
        assert_eq!(prefs.character, Some(6));
        // A pick writes the exact AVATARS name.
        assert_eq!(
            prefs.edit(PreferenceEdit::Character(Some(12)), &mut store),
            PersistenceOutcome::Stored
        );
        assert_eq!(store.map["character"], "male-adult-17");
        // Someone new each game removes the key (Source removeItem).
        assert_eq!(
            prefs.edit(PreferenceEdit::Character(None), &mut store),
            PersistenceOutcome::Stored
        );
        assert!(!store.map.contains_key("character"));
        assert_eq!(prefs.character, None);
        assert_eq!(
            store.log,
            ["set character=male-adult-17", "remove character"]
        );
    }
    #[test]
    fn unknown_value_is_preserved_until_a_pick_and_failures_keep_memory() {
        let mut store = Store::default();
        store.map.insert("character".into(), "{\"look\":7}".into());
        let mut prefs = load(&store);
        assert_eq!(prefs.character, None, "reads as someone new each game");
        // Loading and other edits never normalize it.
        prefs.edit(PreferenceEdit::Minimap(false), &mut store);
        assert_eq!(store.map["character"], "{\"look\":7}");
        assert!(!store.log.iter().any(|l| l.contains("character")));
        // An index outside the cast is refused before any write.
        assert_eq!(
            prefs.edit(PreferenceEdit::Character(Some(14)), &mut store),
            PersistenceOutcome::NotNeeded
        );
        assert_eq!(store.map["character"], "{\"look\":7}");
        // Source main.ts keeps the pick in memory even when storage throws.
        store.fail = true;
        assert_eq!(
            prefs.edit(PreferenceEdit::Character(Some(1)), &mut store),
            PersistenceOutcome::Failed
        );
        assert_eq!(prefs.character, Some(1));
        assert_eq!(store.map["character"], "{\"look\":7}");
    }
}

    #[test]
    fn pointer_preview_preserves_source_armed_choice_and_cancel(){
        let mut p=Picker::default();p.open(None);
        assert!(p.pointer_focus(4));assert_eq!(p.picked(),None);assert_eq!(p.shown(),Some(3));
        assert_eq!(p.input(Key::Activate),Outcome::Consumed);assert_eq!(p.picked(),Some(3));
        assert_eq!(p.input(Key::Activate),Outcome::Chose(Some(3)));
        p.open(Some(3));p.pointer_focus(2);assert_eq!(p.input(Key::Back),Outcome::Closed);
        assert_eq!(p.picked(),Some(3));assert!(!p.pointer_focus(99));
    }
