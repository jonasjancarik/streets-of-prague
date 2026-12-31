use super::*;

const ALL: Supports = Supports {
    time: true,
    season: true,
    weather: true,
    view: true,
    character: true,
    // The earlier tests keep the gate on the host's own start (see place tests).
    place: false,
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
/// Free roam, with the focus on its button.
fn roam(saved: Saved, supports: Supports) -> Screen {
    let mut s = open(saved, supports);
    enter(&mut s);
    s
}
fn enter(s: &mut Screen) {
    select(s, Item::Fresh);
    assert_eq!(s.input(Key::Activate, TODAY), Action::Consumed);
    assert_eq!((s.page(), s.selected()), (Page::FreeRoam, Item::Go));
}
#[test]
fn home_offers_ways_to_play_and_back_returns_to_the_one_you_left() {
    use Item::*;
    let list = |s: &Screen| s.items(true).items.iter().map(|i| i.item).collect::<Vec<_>>();
    for (saved, first) in [(found(), Go), (Saved::None, Fresh)] {
        let mut s = open(saved, ALL);
        assert!(!list(&s).contains(&Tram), "a host without trams has no missions");
        s.offer_line9();
        assert_eq!(s.page(), Page::Home);
        assert_eq!(s.selected(), first);
        assert_eq!(list(&s)[list(&s).len() - 6..], [Fresh, Tram, Graphics, Sound, Language, Quit]);
        for (item, page) in [(Fresh, Page::FreeRoam), (Tram, Page::Missions)] {
            for leave in [None, Some(Back)] {
                select(&mut s, item);
                s.input(Key::Activate, TODAY);
                assert_eq!(s.page(), page);
                assert!(!s.resuming());
                assert_eq!(s.portrait_rows(true)[1], page.heading());
                if let Some(back) = leave {
                    select(&mut s, back);
                    s.input(Key::Activate, TODAY);
                } else {
                    s.input(Key::Back, TODAY);
                }
                assert_eq!((s.page(), s.selected()), (Page::Home, item));
                assert_eq!(s.resuming(), first == Go);
            }
        }
        select(&mut s, Quit);
        assert_eq!(s.input(Key::Right, TODAY), Action::Consumed);
        assert_eq!(s.input(Key::Activate, TODAY), Action::Quit);
    }
}
#[test]
fn a_late_save_puts_continue_first_and_keeps_the_focus() {
    for item in [Item::Fresh, Item::Graphics] {
        let mut s = open(Saved::Reading, ALL);
        select(&mut s, item);
        s.saved_read(found());
        // Untouched, the page opens on Continue. A row someone chose stays.
        assert_eq!(s.selected(), if item == Item::Fresh { Item::Go } else { item });
    }
    let mut s = open(Saved::Reading, ALL);
    enter(&mut s);
    select(&mut s, Item::Season);
    s.saved_read(found());
    assert_eq!((s.page(), s.selected()), (Page::FreeRoam, Item::Season));
    s.input(Key::Back, TODAY);
    assert!(s.resuming());
}
#[test]
fn camera_cards_answer_the_pointer_and_the_arrows_on_the_button() {
    for lang in [Lang::En, Lang::Cs] {
        let mut s = roam(found(), ALL);
        s.set_language(lang);
        assert_eq!(s.camera_cards(), Some(1), "third person is in the middle");
        let row = s.portrait_rows(true).iter().position(|l| l.contains('[')).unwrap();
        assert_eq!(row, ITEM_ROW + 2);
        assert_eq!(s.portrait_rows(true)[row].chars().count(), WIDTH);
        for (i, view) in VIEWS.into_iter().enumerate() {
            s.portrait_rows(true);
            let id = s.pointer_chip(row, i * 16 + 3).unwrap();
            assert!(s.pointer_identity(id).is_some());
            assert_eq!(s.pointer_choice(id, TODAY), Some(Action::Consumed));
            assert_eq!((s.view(), s.camera_cards()), (view, Some(i)));
        }
        select(&mut s, Item::Go);
        assert_eq!(s.input(Key::Left, TODAY), Action::Consumed);
        assert_eq!((s.view(), s.selected()), (SourceView::Third, Item::Go));
        assert!(matches!(s.input(Key::Activate, TODAY), Action::Start(c) if c.view == SourceView::Third && !c.resume));
        assert_eq!(s.camera_cards(), None);
    }
}
#[test]
fn beta_note_holds_start_through_language_link_failure_and_midnight(){
    let mut s=roam(Saved::None,ALL);
    s.offer_beta();
    s.offer_live(Kind::Snow,TODAY);
    select(&mut s,Item::Weather);
    s.input(Key::Activate,TODAY);
    assert!(s.using_live);
    select(&mut s,Item::Go);
    assert_eq!(s.input(Key::Activate,TODAY),Action::BetaShown);
    assert!(s.items(true).items.is_empty());
    for lang in [Lang::En,Lang::Cs]{
        s.set_language(lang);
        let rows=s.portrait_rows(true);
        assert!(rows.iter().all(|l|l.chars().count()<=WIDTH));
        assert!(rows[11].ends_with("Jonáš"));
        assert!(rows[16].starts_with(" - "));
        assert!(s.pointer_item(6).is_none());
        assert_eq!(s.pointer_choice(0,TODAY),Some(Action::Consumed));
        let id=s.pointer_item(17).unwrap();
        assert_eq!(s.pointer_choice(id,TODAY),Some(Action::Newsletter));
        s.beta_browser(false);
        assert_eq!(s.portrait_rows(true)[18],crate::credits::Destination::Newsletter.url());
    }
    let id=s.pointer_item(16).unwrap();
    let Some(Action::Start(choice))=s.pointer_choice(id,TODAY+1.)else{panic!()};
    assert!(!choice.live&&!choice.resume);
    assert_eq!(choice.season_day,TODAY+1.);
    assert_eq!(choice.weather,Kind::Clear);
    assert_eq!(s.input(Key::Activate,TODAY+1.),Action::Consumed);
}
#[test]
fn beta_continue_waits_for_dismissal_and_does_not_repeat_on_failed_read(){
    let mut s=open(found(),ALL);
    s.offer_beta();
    assert_eq!(s.input(Key::Activate,TODAY),Action::BetaShown);
    assert_eq!(s.input(Key::Down,TODAY),Action::Consumed);
    assert_eq!(s.input(Key::Activate,TODAY),Action::Newsletter);
    s.beta_browser(true);
    assert!(s.beta_note().unwrap().browser_opened.unwrap());
    assert!(matches!(s.input(Key::Back,TODAY),Action::Start(c) if c.resume));
    s.continue_failed(Notice::ReadFailed);
    assert!(s.beta_note().is_none());
    assert!(matches!(s.input(Key::Activate,TODAY),Action::Start(_)));
}

#[test]
fn live_is_an_offer_and_manual_selection_is_independent_even_for_the_same_kind(){
    let mut s=roam(Saved::Off,ALL);
    select(&mut s,Item::Weather);
    s.offer_live(Kind::Mist,TODAY);
    s.offer_live(Kind::Rain,TODAY);
    assert_eq!(s.weather,Kind::Clear);
    s.input(Key::Right,TODAY);
    assert_eq!(s.shown(Item::Weather).1,"Live: Cloudy");
    s.set_language(Lang::Cs);
    assert!(s.shown(Item::Weather).1.starts_with("Aktuálně: "));
    s.input(Key::Right,TODAY);
    assert!(!s.using_live);
    assert_eq!(s.weather,Kind::Cloudy);
    s.input(Key::Left,TODAY);
    select(&mut s,Item::Go);
    let Action::Start(c)=s.input(Key::Activate,TODAY) else {panic!()};
    assert!(c.live && c.weather==Kind::Cloudy);
}
#[test]
fn reports_do_not_cross_midnight_seasons_or_continue(){
    for change_season in [true,false] {
        let mut s=roam(Saved::Off,ALL);
        s.offer_live(Kind::Snow,TODAY);
        select(&mut s,Item::Weather);
        s.input(Key::Activate,TODAY);
        assert!(s.using_live);
        if change_season {
            select(&mut s,Item::Season);
            s.input(Key::Right,TODAY);
            assert!(!s.using_live);
        }
        select(&mut s,Item::Go);
        let Action::Start(c)=s.input(Key::Activate,TODAY+1.) else {panic!()};
        assert!(!c.live && c.weather==Kind::Clear);
    }
    let mut s=open(found(),ALL);
    s.offer_live(Kind::Rain,TODAY);
    select(&mut s,Item::Go);
    let Action::Start(c)=s.input(Key::Activate,TODAY) else {panic!()};
    assert!(c.resume && !c.live);
}

fn found() -> Saved {
    Saved::Found(Box::new([
        Card {
            look: None,
            place: "Újezd".into(),
            info: "21:30 | 1,200 Kč | 2 h ago".into(),
        },
        Card {
            look: None,
            place: "Újezd".into(),
            info: "21:30 | 1 200 Kč | před 2 h".into(),
        },
    ]))
}
#[test]
fn poster_tracks_saved_time_fixed_weather_and_fresh_choices() {
    use Time::*;
    assert_eq!([4,5,10,11,16,17,20,21].map(part),
        [Night,Morning,Morning,Midday,Midday,Evening,Evening,Night]);
    let raw = r#"{"v":2,"area":"ujezd","at":1700000000000,"lat":50.08,"lon":14.407,"heading":90,"street":"Újezd","car":null,"money":250,"ticket":null,"health":100,"heat":0,"clock":162000,"weather":{"kind":"mist","fixed":false},"jobs":{"done":{},"failed":0,"earned":0},"rep":{},"opaque":"\ud800"}"#;
    for (saved, expected) in [(raw.to_owned(), (Night, Kind::Cloudy, Season::Summer)),
        (raw.replace("false", "true").replace("\"clock\"", "\"season\":24,\"clock\""), (Night, Kind::Mist, Season::Winter))]
    {
        let crate::persistence::Check::Ok(data) = crate::persistence::check(&saved,"ujezd") else { panic!() };
        let Saved::Found(mut cards) = found() else { unreachable!() };
        for card in &mut *cards { card.look = SavedLook::from_save(&data); }
        let mut s = open(Saved::Found(cards), ALL);
        assert_eq!(s.poster_look(), expected);
        select(&mut s, Item::Fresh);
        s.input(Key::Activate, TODAY);
        assert_eq!(s.poster_look(), (Midday, Kind::Clear, Season::Summer));
        select(&mut s, Item::Weather);
        s.input(Key::Right, TODAY);
        assert_eq!(s.poster_look().1, Kind::Cloudy);
        s.input(Key::Back, TODAY);
        assert_eq!(s.poster_look(), expected);
    }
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
fn line9_is_optional_and_back_restores_the_original_save_card() {
    for saved in [found(), Saved::None, Saved::Reading] {
        let reading=matches!(saved,Saved::Reading);
        let mut s=open(saved, ALL);
        assert!(s.items(true).items.iter().all(|i|i.item!=Item::Tram));
        s.offer_line9();
        let card=s.card();
        let index=s.items(true).items.iter().position(|i|i.item==Item::Tram).unwrap();
        s.pointer_focus(index);
        s.input(Key::Activate,TODAY);
        assert_eq!(s.selected(),Item::Direction);
        if reading {
            s.pointer_focus(2);
            s.saved_read(found());
            assert_eq!(s.selected(), Item::Departure);
        }
        assert!(!s.resuming());
        assert_eq!(s.departure().unwrap().direction.first(),0);
        s.input(Key::Back,TODAY);
        assert!(s.departure().is_none());
        assert_eq!(s.selected(),Item::Tram);
        if reading {assert!(s.resuming())}else{assert_eq!(s.card(),card)}
    }
}

#[test]
fn line9_chips_keep_both_directions_and_weather_on_the_same_start() {
    for lang in [Lang::Cs,Lang::En] {
        let mut s=open(found(),ALL);
        s.set_language(lang);
        s.offer_line9();
        s.open_line9(None);
        assert!(s.card().unwrap()[1].contains("Řepy C"));
        s.input(Key::Right,TODAY);
        assert!(s.card().unwrap()[1].contains("Řepy L"));
        s.rows(true);
        assert_eq!(s.pointer_choice(2,TODAY),Some(Action::Consumed));
        s.rows(true);
        let row=s.choice_rows().unwrap().last().unwrap();
        let chip=s.pointer_chip(row,38).unwrap();
        assert_eq!(s.pointer_choice(chip,TODAY),Some(Action::Consumed));
        let dep=s.departure().unwrap();
        assert_eq!(dep.minute,22*60+30);
        assert_eq!(dep.direction.first(),38);
        s.pointer_focus(4);
        s.input(Key::Right,TODAY);
        let w=s.weather;
        s.pointer_focus(0);
        let Action::Start(choice)=s.input(Key::Activate,TODAY) else {panic!()};
        assert!(!choice.resume);
        assert_eq!(choice.departure,Some(dep));
        assert_eq!(choice.weather,w);
        assert_eq!(choice.view,SourceView::First);
        assert_eq!(choice.time,Some(dep.clock_start()));
        s.departure_unavailable(sop_core::trams::line9::Unavailable::NoService);
        assert_eq!(s.selected(),Item::Departure);
        assert_eq!(s.phase(),Phase::Choosing);
        assert!(s.rows(true).iter().all(|l| l.chars().count()<=WIDTH));
        s.input(Key::Back,TODAY);
        assert!(s.resuming());
    }
}

#[test]
fn open_choices_leave_the_way_back_and_both_pointer_footers_in_place() {
    let mut s=roam(Saved::None,Supports{place:true,..ALL});
    s.offer_live(Kind::Mist,TODAY);
    for id in 2..=6 {
        s.rows(false);
        s.pointer_choice(id,TODAY);
        s.rows(false);
        // One line of camera cards, then the open choices.
        let row=ITEM_ROW+7+1+s.choice_rows().unwrap().len();
        assert_eq!(s.pointer_item(row),Some(7));
        assert_eq!(s.lines[row],"   Back");
        assert!(row<ROWS-3);
        assert!(s.pointer_footer(ROWS-2).unwrap().contains("ESC"));
        s.input(Key::Back,TODAY);
        assert_eq!(s.page(),Page::FreeRoam);
    }
}

#[test]
fn expanded_start_rows_match_every_direct_hit_in_both_languages() {
    for lang in [Lang::En, Lang::Cs] {
        for page in [Page::Home, Page::FreeRoam] {
            let mut s = open(found(), Supports{place:true,..ALL});
            if page==Page::FreeRoam {enter(&mut s);}
            s.graphics_status(Preset::Auto, Tier::High, false);
            s.set_language(lang);
            s.offer_live(Kind::Rain,TODAY);
            let (items,n)=s.items_visible();
            for (i,&item) in items[..n].iter().enumerate(){
                s.portrait_rows(true);
                let expected=match item{
                    Item::Place|Item::Character=>2, Item::Season=>4, Item::Time=>5,
                    Item::Weather=>7,Item::Graphics=>6,_=>0,
                };
                let action=s.pointer_choice(i,TODAY);
                if expected==0 {assert!(action.is_none());continue;}
                assert_eq!(action,Some(Action::Consumed));
                let lines=s.portrait_rows(true);
                assert!(lines.iter().all(|l|l.chars().count()<=WIDTH));
                assert!(lines[ROWS-1].starts_with("L "));
                assert_eq!(lines[ROWS-2], match lang {
                    Lang::En => "CLICK AN OPTION - ESC CLOSE",
                    Lang::Cs => "VYBERTE MOŽNOST KLIKNUTÍM - ESC ZAVŘÍT",
                });
                let mut ids=std::collections::BTreeSet::new();
                let mut rows=Vec::new();
                for row in 0..ROWS {
                    if let Some(id)=s.pointer_item(row){rows.push(id);}
                    for col in 0..WIDTH {
                        if let Some(id)=s.pointer_chip(row,col).filter(|id|*id<48){
                            assert!(s.pointer_identity(id).is_some());
                            assert_eq!(s.pointer_item(row),None);
                            ids.insert(id);
                        }
                    }
                }
                assert_eq!(ids.len(),expected,"{item:?}");
                assert_eq!(rows,(0..n).collect::<Vec<_>>());
                assert_eq!(s.input(Key::Back,TODAY),Action::Consumed);
                assert!(s.expanded.is_none());
            }
        }
    }
}

#[test]
fn direct_button_selection_preserves_pending_owners_and_rejects_stale_weather() {
    let mut s=roam(Saved::None, Supports{place:true,..ALL});
    s.graphics_status(Preset::Auto,Tier::High,false);
    let button=|s:&mut Screen,item:Item,index:usize|{
        let (items,n)=s.items_visible();
        let i=items[..n].iter().position(|v|*v==item).unwrap();
        s.portrait_rows(true);
        assert_eq!(s.pointer_choice(i,TODAY),(item!=Item::View).then_some(Action::Consumed));
        s.portrait_rows(true);
        let mut hits=Vec::new();
        for row in 0..ROWS {
            for col in 0..WIDTH {
                if let Some(id)=s.pointer_chip(row,col) && (id>=48)==(item==Item::View) && !hits.contains(&id){hits.push(id);}
            }
        }
        hits[index]
    };
    let id=button(&mut s,Item::Place,1);
    assert_eq!(s.pointer_choice(id,TODAY),Some(Action::Place(PlaceAction::OpenMap)));
    let id=button(&mut s,Item::Time,4);
    s.pointer_choice(id,TODAY);
    assert_eq!(s.time,Time::Night);
    let id=button(&mut s,Item::View,2);
    s.pointer_choice(id,TODAY);
    assert_eq!(s.view,SourceView::First);
    let id=button(&mut s,Item::Character,0);
    assert_eq!(s.pointer_choice(id,TODAY),Some(Action::Character(None)));
    let id=button(&mut s,Item::Weather,1);
    let original=s.pointer_identity(id);
    s.offer_live(Kind::Rain,TODAY);
    assert_ne!(s.pointer_identity(id),original);
    assert_eq!(s.pointer_choice(id,TODAY),Some(Action::Consumed));
    assert_eq!(s.weather,Kind::Clear);
    s.portrait_rows(true);
    s.pointer_choice(id,TODAY+1.);
    assert!(!s.using_live && s.weather==Kind::Clear);
    let id=button(&mut s,Item::Season,3);
    s.pointer_choice(id,TODAY);
    assert_eq!(season_of_day(s.day),Season::Winter);
    s.input(Key::Back,TODAY);
    let id=button(&mut s,Item::Graphics,5);
    assert_eq!(s.pointer_choice(id,TODAY),Some(Action::Graphics(Preset::Lowest)));
    assert_eq!(s.graphics.unwrap().0,Preset::Auto);
    assert!(s.graphics_pending());
}

#[test]
fn graphics_keeps_the_accepted_level_until_publication_in_both_launch_modes() {
    for saved in [found(), Saved::None] {
        let mut s = open(saved, ALL);
        s.graphics_status(Preset::Auto, Tier::High, false);
        select(&mut s, Item::Graphics);
        assert_eq!(s.shown(Item::Graphics).1, "Auto (high)");
        for _ in 0..7 { assert_eq!(s.input(Key::Right, TODAY), Action::Consumed); }
        assert_eq!(s.shown(Item::Graphics).1, "Lowest");
        assert_eq!(s.input(Key::Activate, TODAY), Action::Graphics(Preset::Lowest));
        s.graphics_status(Preset::Auto, Tier::High, true);
        assert_eq!(s.input(Key::Down, TODAY), Action::Consumed);
        assert_eq!(s.selected(), Item::Graphics);
        assert_eq!(s.message(), "PREPARING GRAPHICS - ESC CANCEL");
        s.graphics_status(Preset::Auto, Tier::High, false);
        assert_eq!(s.message(), "GRAPHICS UNCHANGED - TRY AGAIN");
        s.set_language(Lang::Cs);
        assert_eq!(s.shown(Item::Graphics).1, "Auto (vysoká)");
        assert_eq!(s.input(Key::Activate, TODAY), Action::Graphics(Preset::Ultra));
        s.graphics_status(Preset::Ultra, Tier::Ultra, false);
        assert_eq!(s.shown(Item::Graphics).1, "Nejvyšší");
        assert!(!s.graphics_pending());
        assert_eq!(s.input(Key::Right, TODAY), Action::Consumed);
        assert_eq!(s.input(Key::Back, TODAY), Action::Consumed);
        assert_eq!(s.shown(Item::Graphics).1, "Nejvyšší");
    }
}

#[test]
fn saved_game_continues_and_new_game_brings_the_choices_back() {
    let mut s = open(found(), ALL);
    assert!(s.resuming());
    let rows = shown(&mut s);
    assert_eq!(rows[0], "Saved game");
    assert_eq!(rows[1], "Újezd");
    let poster = s.portrait_rows(true);
    assert_eq!(poster[0], "Streets of Prague");
    assert_eq!(poster[3], "Újezd");
    assert_eq!(poster[ITEM_ROW], " - Continue");
    assert!(rows.iter().any(|r| r == " - Continue"));
    assert!(rows.iter().any(|r| r == "   Free roam     Go anywhere, on foot or by car"));
    assert!(
        !rows.iter().any(|r| r.contains("Season")),
        "game rows hide while resuming"
    );
    // Free roam brings the choices of a new game. Back returns home.
    select(&mut s, Item::Fresh);
    assert_eq!(s.input(Key::Activate, TODAY), Action::Consumed);
    assert!(!s.resuming());
    assert_eq!(s.selected(), Item::Go, "focus returns to the button");
    assert!(shown(&mut s).iter().any(|r| r == " - Start new game"));
    assert!(shown(&mut s).iter().any(|r| r.contains("ESC BACK")));
    assert_eq!(s.input(Key::Back, TODAY), Action::Consumed);
    assert!(s.resuming());
    assert_eq!(s.selected(), Item::Fresh);
    select(&mut s, Item::Go);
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
    let rows=s.portrait_rows(true);
    assert_eq!(rows[0],"Streets of Prague");
    assert_eq!(rows[2],"Saved game");
    assert!(rows.iter().any(|r|r=="Loading..."));
    assert!(!rows.iter().any(|r|r.contains("Continue")));
}

#[test]
fn new_game_choices_follow_source_rules() {
    let mut s = open(Saved::None, ALL);
    select(&mut s, Item::Sound);
    s.input(Key::Activate, TODAY);
    enter(&mut s);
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
    s.input(Key::Right, TODAY);
    select(&mut s, Item::Go);
    let Action::Start(choice) = s.input(Key::Activate, TODAY) else {
        panic!("start");
    };
    assert_eq!(
        choice,
        Choice {
            resume: false,
            departure: None,
            time: Some(13. * 3600.),
            season_day: 293.,
            weather: Kind::Mist,
            live: false,
            view: SourceView::First,
            sound: false,
            place: Place::Default,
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
    let mut s = roam(Saved::None, ALL);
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
        place: false,
    };
    let mut s = open(Saved::Off, none);
    select(&mut s, Item::Graphics);
    assert_eq!(s.input(Key::Activate, TODAY), Action::Consumed);
    assert!(!s.graphics_pending());
    enter(&mut s);
    for item in [
        Item::Season,
        Item::Time,
        Item::Weather,
        Item::Character,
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
    let mut s = roam(Saved::Reading, ALL);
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
    s.input(Key::Back, TODAY);
    assert!(s.resuming());
    select(&mut s, Item::Go);
    assert!(matches!(s.input(Key::Activate, TODAY), Action::Start(c) if c.resume));
    s.continue_failed(Notice::Unsupported);
    assert_eq!(s.phase(), Phase::Choosing);
    assert!(!s.resuming());
    assert_eq!(s.page(), Page::FreeRoam);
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
fn inaccessible_auto_is_distinct_from_absent_or_incompatible_data() {
    let mut s = open(Saved::Unavailable, ALL);
    assert_eq!(s.rows(true)[3], "COULD NOT READ THE SAVE");
    assert!(!s.items(true).resuming);
    s.set_language(Lang::Cs);
    assert_eq!(s.items(true).lost, Some("Uloženou hru se nepodařilo přečíst"));
    assert_eq!(s.rows(true)[3], "Uloženou hru se nepodařilo přečíst");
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
    assert!(rows.iter().any(|r| r == "   Volná hra     Kamkoli, pěšky i autem"));
    enter(&mut s);
    let rows = s.rows(true).to_vec();
    assert!(rows.iter().any(|r| r == "   Čas           Teď 14:05"));
    assert!(rows.iter().any(|r| r == " - Začít hru"));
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
            s.offer_line9();
            s.set_language(lang);
            for i in 0..3 * MAX_ITEMS {
                if i == MAX_ITEMS {
                    enter(&mut s);
                } else if i == 2 * MAX_ITEMS {
                    s.open_line9(None);
                }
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
    for (en, expected) in [
        ("Continue", "Pokračovat"),
        ("Start game", "Začít hru"),
        ("Saved game", "Uložená hra"),
        ("Start new game", "Začít novou hru"),
        ("New game", "Nová hra"),
        ("Place", "Místo"),
        ("Season", "Roční období"),
        ("Time", "Čas"),
        ("Weather", "Počasí"),
        ("Camera", "Kamera"),
        ("Character", "Postava"),
        ("Graphics", "Grafika"),
        ("Language", "Jazyk"),
        ("Location from link", "Místo z odkazu"),
        ("Spring", "Jaro"),
        ("Summer", "Léto"),
        ("Autumn", "Podzim"),
        ("Winter", "Zima"),
        ("Morning", "Ráno"),
        ("Midday", "Poledne"),
        ("Evening", "Večer"),
        ("Night", "Noc"),
        ("Clear", "Jasno"),
        ("Cloudy", "Oblačno"),
        ("Rain", "Déšť"),
        ("Thunderstorm", "Bouřka"),
        ("Mist", "Mlha"),
        ("Snow", "Sníh"),
        ("Sound on", "Zvuk zapnutý"),
        ("Sound off", "Zvuk vypnutý"),
        ("Loading…", "Načítání…"),
        (
            "The saved game from an earlier version can’t be opened.",
            "Uloženou hru z dřívější verze nejde otevřít.",
        ),
    ] {
        assert_eq!(text(Lang::Cs, en), expected, "{en}");
    }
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
    let mut s = roam(found(), ALL);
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
    assert_eq!(s.page(), Page::FreeRoam, "Esc in the picker is not the screen's Back");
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
    assert!(matches!(s.input(Key::Activate, TODAY), Action::Start(c) if !c.resume));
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
    enter(&mut s);
    select(&mut s, Item::Character);
    assert_eq!(s.input(Key::Activate, TODAY), Action::Consumed);
    assert_eq!(s.input(Key::Left, TODAY), Action::Consumed);
    assert!(!s.picker_open());
    assert_eq!(s.character(), Some(3), "a gate never rewrites the pick");
    assert!(shown(&mut s).iter().any(|r| r == " - Character     -"));
}

fn open_place(place: Place, lang: Lang) -> Screen {
    let mut s = Screen::default();
    s.open(
        Open {
            lang,
            now: [9, 0],
            today: TODAY,
            place,
            view: SourceView::Third,
            sound: true,
            character: None,
            supports: Supports { place: true, ..ALL },
        },
        Saved::None,
    );
    enter(&mut s);
    s
}

#[test]
fn place_offers_random_street_and_the_map_with_source_chip_semantics() {
    let mut s = open_place(Place::Random, Lang::En);
    assert_eq!(s.place(), Place::Random, "Source: random unless linked");
    select(&mut s, Item::Place);
    assert!(
        shown(&mut s)
            .iter()
            .any(|r| r == " - Place         Random street")
    );
    assert!(shown(&mut s).iter().any(|r| r == "ENTER PICK ON THE MAP"));
    // Left stops at Random (no link chip); Enter and Right open the map.
    assert_eq!(s.input(Key::Left, TODAY), Action::Consumed);
    assert_eq!(
        s.input(Key::Activate, TODAY),
        Action::Place(PlaceAction::OpenMap)
    );
    assert_eq!(
        s.input(Key::Right, TODAY),
        Action::Place(PlaceAction::OpenMap)
    );
    assert_eq!(s.place(), Place::Random, "opening the map changes nothing");
    // The map resolved with a spot: it is the place, named on the chip.
    s.set_spot("Karmelitská");
    assert_eq!(s.place(), Place::Map);
    assert!(
        shown(&mut s)
            .iter()
            .any(|r| r == " - Place         Karmelitská")
    );
    let view = s.items(true).place;
    assert_eq!(view.spot.as_deref(), Some("Karmelitská"));
    assert_eq!(
        view.chips
            .iter()
            .map(|c| (c.label.as_str(), c.pressed))
            .collect::<Vec<_>>(),
        [("Random street", false), ("Karmelitská", true)]
    );
    // The card after the press says the spot; the choice carries it.
    select(&mut s, Item::Go);
    let Action::Start(choice) = s.input(Key::Activate, TODAY) else {
        panic!("start");
    };
    assert_eq!(choice.place, Place::Map);
    assert_eq!(shown(&mut s)[1], "Karmelitská");
    // Pressed: a late map result is ignored.
    s.set_spot("Elsewhere");
    assert_eq!(s.spot(), Some("Karmelitská"));
}

#[test]
fn random_after_a_spot_forgets_it_and_the_link_chip_comes_first() {
    let mut s = open_place(Place::Link, Lang::En);
    assert_eq!(s.place(), Place::Link);
    select(&mut s, Item::Place);
    assert_eq!(
        s.input(Key::Right, TODAY),
        Action::Place(PlaceAction::Random)
    );
    assert_eq!(
        s.input(Key::Right, TODAY),
        Action::Place(PlaceAction::OpenMap)
    );
    s.set_spot("Anděl");
    assert_eq!(
        s.input(Key::Left, TODAY),
        Action::Place(PlaceAction::Random)
    );
    assert_eq!(s.spot(), None, "Source: place = id; spot = null");
    assert_eq!(s.input(Key::Left, TODAY), Action::Place(PlaceAction::Link));
    assert!(
        shown(&mut s)
            .iter()
            .any(|r| r == " - Place         Location from link")
    );
    assert_eq!(
        s.input(Key::Left, TODAY),
        Action::Consumed,
        "stops at the end"
    );
}

#[test]
fn place_strings_are_source_cs_and_the_host_can_withdraw_it() {
    let mut s = open_place(Place::Random, Lang::Cs);
    select(&mut s, Item::Place);
    assert!(
        shown(&mut s)
            .iter()
            .any(|r| r == " - Místo         Náhodná ulice")
    );
    assert_eq!(
        s.items(true).place.chips[1].label,
        "Vybrat na mapě",
        "cs.ts 'Pick on the map'"
    );
    for (en, cs) in [
        ("Where do you want to start?", "Kde chcete začít?"),
        ("Start here", "Začít tady"),
        (
            "Tap a street anywhere in Prague.",
            "Ťukněte na kteroukoli ulici v Praze.",
        ),
        ("A spot in Prague", "Místo v Praze"),
        ("Close the map", "Zavřít mapu"),
        ("Loading the map…", "Načítání mapy…"),
    ] {
        assert_eq!(text(Lang::Cs, en), cs);
    }
    // A long Czech street name stays within the HUD width.
    s.set_spot("Náměstí Jiřího z Poděbrad · Vinohrady a ještě mnohem delší jméno");
    assert!(s.rows(true).iter().all(|l| l.chars().count() <= WIDTH));
    s.withdraw_place();
    assert_eq!(s.place(), Place::Default);
    assert_eq!(
        s.input(Key::Activate, TODAY),
        Action::Consumed,
        "a gate now"
    );
    assert!(
        shown(&mut s)
            .iter()
            .any(|r| r == "Náhodná ulice ani mapa zatím nejsou k dispozici")
    );
}

#[test]
fn random_start_filters_to_the_map_and_draws_like_math_random() {
    use place::{STARTS, random_start, unit};
    assert_eq!(STARTS.len(), 10, "Source main.ts STARTS");
    assert_eq!(STARTS[0], ("Újezd", 14.40455, 50.08105));
    assert_eq!(STARTS[9], ("Náměstí Jiřího z Poděbrad", 14.4486, 50.0776));
    let prague = [14.2, 49.9, 14.8, 50.2];
    assert_eq!(unit(0), 0.);
    assert!(unit(u64::MAX) < 1.);
    assert_eq!(random_start(prague, 0).start, Some(0));
    assert_eq!(random_start(prague, u64::MAX).start, Some(9));
    let mut seen = [false; 10];
    for k in 0..16u64 {
        let r = random_start(prague, (k << 60) + (1 << 59));
        seen[r.start.unwrap()] = true;
        assert_eq!(
            [r.lon, r.lat],
            [STARTS[r.start.unwrap()].1, STARTS[r.start.unwrap()].2]
        );
    }
    assert!(seen.iter().all(|s| *s), "sixteenths reach every start");
    // Only the starts inside a small map (Malá Strana) are candidates.
    let small = [14.400, 50.080, 14.405, 50.090];
    for e in [0, u64::MAX / 2, u64::MAX] {
        let r = random_start(small, e);
        assert!(matches!(r.start, Some(0 | 1)), "{r:?}");
        assert_eq!(r.name(), Some(STARTS[r.start.unwrap()].0));
    }
    // None inside: Source begins in the middle of the map.
    let none = random_start([15., 49., 15.2, 49.2], 7);
    assert_eq!(none.start, None);
    assert_eq!([none.lon, none.lat], [15.1, 49.1]);
}

#[test]
fn portrait_rows_keep_the_picker_grid_caption_cache_and_exact_pointer_actions(){
    let mut s=roam(found(),ALL);select(&mut s,Item::Character);s.input(Key::Activate,TODAY);
    assert_eq!(s.portrait_rows(true).len(),6);assert_eq!(s.portrait_rows(true).len(),6,"cached frame must not restore the full22-row roster");
    assert_eq!(s.pointer_item(3),Some(character::COUNT+1));assert_eq!(s.pointer_item(4),None);assert_eq!(s.pointer_footer(5),Some("ESC CLOSE"));
    assert_eq!(s.items(true).picker.unwrap().tiles.len(),15);
    assert!(s.pointer_focus(9));assert_eq!(s.portrait_rows(true)[1],character::look(Lang::En,8));
    assert!(s.pointer_focus(character::COUNT+1));assert!(s.portrait_rows(true)[3].starts_with(" - "));
    assert!(s.rows(true).len()>6,"original accessible full text roster remains available");assert_eq!(s.pointer_item(3),Some(0));
    assert_eq!(s.portrait_rows(true).len(),6);assert_eq!(s.pointer_item(3),Some(character::COUNT+1));
    s.input(Key::Back,TODAY);assert!(!s.picker_open());assert!(s.portrait_rows(true).len()>6);
}

#[test]
fn software_renderer_warning_follows_device_and_language_without_moving_controls() {
    let mut s = open(Saved::Lost, ALL);
    let initial = s.portrait_rows(true).to_vec();
    s.software_graphics(true);
    let lines = s.portrait_rows(true);
    assert!(lines[ITEM_ROW - 1].contains("CPU"));
    assert_eq!(lines[..ITEM_ROW - 1], initial[..ITEM_ROW - 1]);
    assert_eq!(lines[ITEM_ROW..], initial[ITEM_ROW..]);
    let revision = s.revision();
    s.software_graphics(true);
    s.portrait_rows(true);
    assert_eq!(revision, s.revision());
    s.set_language(Lang::Cs);
    assert!(s.rows(true)[ITEM_ROW - 1].contains("ovladač"));
    s.software_graphics(false);
    assert!(s.portrait_rows(true)[ITEM_ROW - 1].is_empty());
}

#[test]
fn linked_start_keeps_date_across_midnight_and_allows_explicit_season_changes() {
    let mut s = open(Saved::Off, ALL);
    s.launch_choices(Some(TODAY), Some(Kind::Snow));
    assert_eq!(s.poster_look().1, Kind::Snow);
    let choice = s.press(TODAY + 1.);
    assert_eq!(choice.season_day, TODAY);
    assert_eq!(choice.time, None);
    assert_eq!(choice.weather, Kind::Snow);
    let mut s = open(Saved::Off, ALL);
    s.launch_choices(Some(110.), None);
    enter(&mut s);
    select(&mut s, Item::Season);
    s.input(Key::Right, TODAY);
    assert_eq!(s.press(TODAY+1.).season_day, TODAY+1.);
}

#[test]
fn native_links_follow_current_language_and_published_version() {
    use crate::credits::Destination::*;
    let mut screen = open(Saved::Off, ALL);
    assert!(!screen.offers_link(Newsletter));
    screen.enable_native_links(false);
    assert!(screen.offers_link(Source));
    assert!(!screen.offers_link(PublishedGame));
    assert!(screen.portrait_rows(true)[ROWS-1].contains("N NEWSLETTER"));
    screen.published_web_differs(true);
    screen.set_language(Lang::Cs);
    assert!(screen.offers_link(PublishedGame));
    assert!(screen.rows(true)[ROWS-1].ends_with("N NOVINKY  G GITHUB  B WEB"));
    screen.report_link(Source,false);
    assert!(screen.rows(true)[ITEM_ROW-1].ends_with("streets-of-prague"));
    screen.input(Key::Down,TODAY);
    assert!(!screen.rows(true)[ITEM_ROW-1].contains("github.com"));
    screen.close();
    assert!(!screen.offers_link(Newsletter));
}
