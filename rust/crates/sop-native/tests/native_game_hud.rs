#[path = "../src/native_game_hud.rs"]
mod native_game_hud;
use native_game_hud::*;
use sop_app::persistence::preferences::Lang;
use sop_core::play::View;
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
thread_local! { static ALLOCS:Cell<Option<usize>>=const{Cell::new(None)}; }
struct Alloc;
fn allocation() {
    let _ = ALLOCS.try_with(|v| {
        if let Some(n) = v.get() {
            v.set(Some(n + 1));
        }
    });
}
unsafe impl GlobalAlloc for Alloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        allocation();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        allocation();
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Alloc = Alloc;
#[test]
fn live_heading_uses_actual_variant_and_bounded_localized_cells_without_allocations() {
    let mut heading = Heading::default();
    let long = "Říční ".repeat(100);
    let lines = ["ÚJEZD - PRAIRIE ORLA KOMBI 1.5 D".to_string()];
    ALLOCS.with(|v| v.set(Some(0)));
    assert_eq!(heading.format(960, "Jiráskův most", None, Lang::Cs), "JIRÁSKŮV MOST");
    assert_eq!(heading.format(960, "Újezd", Some(("bike", None)), Lang::Cs), "ÚJEZD - KOLO");
    assert_eq!(heading.format(960, "Újezd", Some(("artic", None)), Lang::En), "ÚJEZD - ARTICULATED LORRY");
    assert_eq!(heading.format(960, "Újezd", Some(("van", Some("Model 1.6"))), Lang::Cs), "ÚJEZD - MODEL 1.6");
    assert_eq!(heading.format(960, "Újezd", Some(("estate", Some("Prairie|Orla Kombi|1.5 D"))), Lang::Cs), lines[0]);
    assert_eq!(heading.published(&lines), Some(lines[0].as_str()));
    assert_eq!(heading.format(960, "A\nB", None, Lang::Cs), "A B");
    for width in [0, 100, 320, 640, 960, 3840] {
        let line = heading.format(width, &long, Some(("hatch", Some(&long))), Lang::Cs);
        assert!(line.chars().count() <= WIDTH.min(width.saturating_sub(32) as usize / 18));
    }
    assert_eq!(ALLOCS.with(|v| v.replace(None)), Some(0));
}
fn input() -> Input<'static> {
    Input {
        lang: Lang::Cs,
        area: "Újezd",
        phase: Phase::Active,
        actor: Actor::Foot,
        flight: None,
        speed_kmh: 0.,
        lane_assist: None,
        beacon:None, fire_engine:false,
        enter_vehicle: true,
        offer: None,
        jobs_available: false,
        map_available:false,
        streaming: true,
        view: View::Third,
        audio: Audio::Ready,
        day: 1,
        hour: 12,
        minute: 5,
        rounded_money: 10000.,
        hp: Some(95.),
        save: Save::Ready,
        radio: Radio::Unavailable { can_tune: false },
        rental: None,
        notice: None,
    }
}

#[test]
fn pad_save_map_and_job_hints_keep_the_status_and_fit_together() {
    let mut hud = State::default();
    for lang in [Lang::En, Lang::Cs] {
        for save in [Save::Ready, Save::Disabled, Save::Resumed, Save::Queued,
            Save::Saving, Save::FinishingExit, Save::ExitCancelled, Save::Saved,
            Save::Failed, Save::StorageFull, Save::Unavailable] {
            for map_available in [false, true] {
                let i = Input { lang, save, map_available, jobs_available: true, ..input() };
                let keyboard = hud.picture_rows(i, false,false)[2].clone();
                let pad = &hud.picture_rows(i, true,false)[2];
                assert_eq!(*pad, keyboard.replace("F5 ", "MENU ")
                    .replace("   N ", " MENU>L3 ").replace("   J ", "  DPAD> "));
                assert_eq!(pad.contains("MENU>L3"), map_available);
                assert!(pad.chars().count() <= WIDTH);
            }
        }
    }
}

#[test]
fn pad_picture_adapts_only_controls_and_caches_input_changes() {
    let mut hud = State::default();
    for (lang, pause, job, prev) in [
        (Lang::En, "MENU PAUSE", "DPAD> JOBS", "LB L3 PREV"),
        (Lang::Cs, "MENU PAUZA", "DPAD> ZAKÁZKY", "LB L3 PŘEDCHOZÍ"),
    ] {
        let mut i = Input { lang, jobs_available: true, map_available: true,
            save: Save::Saved, notice: Some("E J P   R NEXT"), ..input() };
        let keyboard = hud.picture_rows(i, false,false).to_vec();
        let pad = hud.picture_rows(i, true,false);
        assert!(pad[1].starts_with("X ") && pad[1].contains(pause));
        assert!(pad[2].ends_with(job) && pad[2].contains("MENU>L3 MAP"));
        assert!(!pad[2].contains("F5") && keyboard[2].contains("F5"));
        assert!(pad[2].starts_with(if lang == Lang::En { "SAVED   MENU SAVE AGAIN" } else { "ULOŽENO   MENU ZNOVU ULOŽIT" }));
        assert_eq!(pad[3], "E J P   R NEXT");
        assert_eq!(hud.picture_rows(i, false,false), keyboard);
        i.actor = Actor::Car;
        i.notice = None;
        i.radio = Radio::Station { name: "E J P   R NEXT", loading: false };
        i.lane_assist = Some((50., -1));
        i.beacon = Some(sop_core::driving::Beacon::Siren);
        let rows = hud.picture_rows(i, true,false);
        assert!(rows[1].starts_with("X ") && rows[1].contains("R3 "));
        assert!(rows[3].contains("RT/LT") && rows[3].contains(" LS "));
        assert!(rows[4].contains("E J P   R NEXT") && rows[4].ends_with(prev));
        ALLOCS.with(|v| v.set(Some(0)));
        for _ in 0..1000 {
            std::hint::black_box(hud.picture_rows(i, true,false));
        }
        assert_eq!(ALLOCS.with(|v| v.replace(None).unwrap()), 0);
        i.actor = Actor::Foot;
        i.beacon = None;
        i.flight = Some(false);
        let row = &hud.picture_rows(i, true,false)[1];
        assert!(row.starts_with("LS ") && row.contains(" A ") && row.contains(pause));
        let mut i = input();
        i.lang = lang;
        i.streaming = true;
        for audio in [Audio::Muted, Audio::AwaitingGesture, Audio::Unavailable] {
            i.audio = audio;
            let pad = hud.picture_rows(i, true,false);
            assert!(pad[1].contains(" X ") && !pad[1].contains("F1"));
            let hint = pad.last().unwrap();
            assert!(hint.contains("MENU") && !hint.contains("F10"));
            if audio != Audio::AwaitingGesture { assert!(hint.ends_with("LB")); }
            assert!(!hud.picture_rows(i, false,false).last().unwrap().contains("MENU"));
        }
    }
}

#[test]
fn source_rental_hint_retains_paid_value_rounds_minutes_and_caches_without_allocation() {
    let mut state = State::default();
    let mut i = input();
    i.actor = Actor::Bike;
    i.rental = Some(Rental {
        name: "Šlapeto",
        seconds: 61.,
        paid: 2.,
        parked: false,
    });
    assert!(state.rows(i)[7].contains("ŠLAPETO: 1 MIN, ZATÍM 2 Kč"));
    let revision = state.revision();
    ALLOCS.with(|v| v.set(Some(0)));
    for _ in 0..100 {
        i.rental.as_mut().unwrap().seconds = 70.;
        state.rows(i);
    }
    let allocations = ALLOCS.with(|v| v.replace(None).unwrap());
    assert_eq!(allocations, 0);
    assert_eq!(state.revision(), revision);
    i.actor = Actor::Foot;
    i.rental.as_mut().unwrap().parked = true;
    assert!(state.rows(i)[7].contains("STÁLE PŮJČENÉ"));
    i.notice = Some("Šlapeto: vráceno po 1 min, celkem 2 Kč");
    assert!(state.rows(i)[7].contains("VRÁCENO"));
    i.notice = None;
    i.rental = None;
    assert!(state.rows(i)[7].is_empty());
}
#[test]
fn genuine_control_modes_do_not_offer_run_jump_radio_or_handbrake_to_wrong_actor() {
    let mut hud = State::default();
    let mut i = input();
    let rows = hud.rows(i);
    assert!(rows[1].contains("SHIFT BĚH"));
    assert!(!rows[3].contains("Q "));
    assert!(rows[4].contains("[Z TŘETÍ OSOBY]"));
    i.actor = Actor::Car;
    i.speed_kmh = 32.;
    i.radio = Radio::Station {
        name: "Evropa2",
        loading: true,
    };
    let rows = hud.rows(i);
    assert!(rows[0].contains("FYZIKÁLNÍ"));
    assert!(rows[1].contains("RUČNÍ BRZDA"));
    assert!(!rows[1].contains("BĚH"));
    assert!(rows[7].contains("EVROPA2 NAČÍTÁNÍ"));
    assert!(rows[2].ends_with("R RÁDIO"));
    i.actor = Actor::Bike;
    assert!(hud.rows(i)[1].contains("ŠLAPAT"));
    assert!(hud.rows(i)[3].contains("Q ZVONEK"));
    assert!(hud.rows(i)[7].is_empty());
    i.actor = Actor::Moto;
    assert!(hud.rows(i)[1].contains("PLYN"));
    assert!(!hud.rows(i)[1].contains("RUČNÍ"));
    i.actor = Actor::Foot;
    i.flight = Some(false);
    assert!(hud.rows(i)[1].contains("OTEVŘÍT PADÁK"));
    assert!(!hud.rows(i)[2].contains("NASTOUPIT"));
    i.flight = Some(true);
    assert!(!hud.rows(i)[1].contains("OTEVŘÍT"));
    i.lang = Lang::En;
    i.view = View::Eye;
    assert!(hud.rows(i)[4].contains("[FIRST PERSON]"));
}
#[test]
fn source_save_receipts_localized_status_and_all_normal_hud_rows_fit_czech_glyphs() {
    let mut hud = State::default();
    let mut i = input();
    for (message, save) in [
        ("F5 SAVE", Save::Ready),
        ("SAVING OFF", Save::Disabled),
        ("RESUMED   F5 SAVE", Save::Resumed),
        ("SAVING...", Save::Saving),
        ("SAVED   F5 SAVE AGAIN", Save::Saved),
        ("SAVE FAILED   F5 RETRY", Save::Failed),
        ("EXIT NOT SAVED   F5 RETRY", Save::Failed),
        ("STORAGE FULL   F5 RETRY", Save::StorageFull),
    ] {
        assert_eq!(Save::from_message(message), save);
        i.save = save;
        for phase in [
            Phase::Active,
            Phase::Loading,
            Phase::Hospital,
            Phase::Paused,
            Phase::Wasted,
        ] {
            i.phase = phase;
            for audio in [
                Audio::Ready,
                Audio::Muted,
                Audio::Loading,
                Audio::AwaitingGesture,
                Audio::Unavailable,
            ] {
                i.audio = audio;
                assert!(hud.rows(i).iter().all(|row| {
                    row.chars().count() <= WIDTH
                        && row
                            .chars()
                            .all(|c| c.is_ascii() || "ÁČĎÉĚÍŇÓŘŠŤÚŮÝŽáčďéěíňóřšťúůýž".contains(c))
                }));
            }
        }
    }
    let source = include_str!("../../../../src/cs.ts");
    assert!(source.contains("'Physical': 'Fyzikální'"));
    assert!(source.contains("'Third person': 'Z třetí osoby'"));
    i.actor = Actor::Car;
    i.radio = Radio::Failed;
    assert!(hud.rows(i)[7].contains("SELHALO"));
    i.radio = Radio::Off;
    assert!(hud.rows(i)[7].contains("VYPNUTÉ"));
    assert_eq!(Save::from_message("private error/path"), Save::Unavailable);
}
#[test]
fn bounded_text_and_repeated_or_display_equivalent_frames_have_no_heap_work() {
    let mut hud = State::default();
    let area = "Ž".repeat(500);
    let station = "Á".repeat(1000);
    let mut i = Input {
        actor: Actor::Car,
        speed_kmh: 31.01,
        area: &area,
        radio: Radio::Station {
            name: &station,
            loading: true,
        },
        ..input()
    };
    let rows = hud.picture_rows(i, false,false);
    assert!(rows.len() < ROWS);
    assert!(rows[0].contains("10 000 Kč") && rows[0].contains("31 KM/H"));
    assert!(rows[1].contains("F1 NÁPOVĚDA"));
    assert!(rows[2].contains("F5 ULOŽIT"));
    assert!(rows.iter().any(|row| row.contains("NAČÍTÁNÍ")));
    assert_eq!(hud.visible_rows(), 4);
    let revision = hud.revision();
    ALLOCS.with(|v| v.set(Some(0)));
    for _ in 0..1000 {
        i.speed_kmh = 31.1;
        std::hint::black_box(hud.picture_rows(i, false,false));
    }
    let allocations = ALLOCS.with(|v| v.replace(None).unwrap());
    assert_eq!(allocations, 0);
    assert_eq!(hud.revision(), revision);
    assert_eq!(hud.rows(i).len(), ROWS);
    assert!(hud.rows(i).iter().all(|s| s.chars().count() <= WIDTH));
    i.rounded_money = f64::MAX;
    i.hp = Some(f64::NAN);
    i.day = 255;
    assert!(hud.rows(i)[5].starts_with("-- --:--"));
    assert!(!hud.rows(i)[5].contains("NaN"));
}

#[test]
fn actual_jobs_readiness_changes_only_save_hint_and_invalidates_the_cache() {
    let mut hud = State::default();
    for (lang, suffix) in [(Lang::En, "   J JOBS"), (Lang::Cs, "   J ZAKÁZKY")] {
        for save in [
            Save::Ready,
            Save::Disabled,
            Save::Resumed,
            Save::Saving,
            Save::Saved,
            Save::Failed,
            Save::Unavailable,
        ] {
            let mut i = Input {
                lang,
                save,
                ..input()
            };
            let original = hud.rows(i).to_vec();
            let before = hud.revision();
            i.jobs_available = true;
            ALLOCS.with(|v| v.set(Some(0)));
            let rows = hud.rows(i);
            let allocations = ALLOCS.with(|v| v.replace(None).unwrap());
            assert_eq!(allocations, 0, "even dirty hint updates use retained rows");
            assert_eq!(rows.len(), ROWS);
            assert_eq!(rows[6], format!("{}{suffix}", original[6]));
            for n in 0..ROWS {
                assert!(rows[n].chars().count() <= WIDTH);
                if n != 6 {
                    assert_eq!(rows[n], original[n], "critical keys/layout changed");
                }
            }
            assert_eq!(hud.revision(), before + 1);
            hud.rows(i);
            assert_eq!(hud.revision(), before + 1, "same readiness rebuilt HUD");
            i.jobs_available = false;
            assert_eq!(hud.rows(i), original, "unavailable must preserve old rows");
            assert_eq!(hud.revision(), before + 2);
        }
    }
}

#[test]
fn actual_assist_limit_intent_release_and_cached_rows_keep_player_keys() {
    let mut hud = State::default();
    let mut i = Input {
        lang: Lang::En,
        actor: Actor::Car,
        ..input()
    };
    let manual = hud.rows(i).to_vec();
    assert!(manual[1].contains("SHIFT ASSIST"));
    i.lane_assist = Some((50., 1));
    let active = hud.rows(i).to_vec();
    assert!(active[1].contains("LANE ASSIST 50 KM/H") && active[1].contains("LEFT"));
    assert_eq!(active[2], manual[2]);
    ALLOCS.with(|v| v.set(Some(0)));
    for _ in 0..1000 {
        std::hint::black_box(hud.rows(i));
    }
    assert_eq!(ALLOCS.with(|v| v.replace(None).unwrap()), 0);
    i.lane_assist = Some((30., -1));
    assert!(hud.rows(i)[1].contains("30 KM/H") && hud.rows(i)[1].contains("RIGHT"));
    i.lane_assist = None;
    assert_eq!(hud.rows(i), manual);
    for actor in [Actor::Bike, Actor::Moto] {
        i.actor = actor;
        i.lane_assist = Some((30., -1));
        assert!(hud.picture_rows(i, false, false).iter().any(|r| r.contains("30 KM/H") && r.contains("RIGHT")));
        assert!(hud.picture_rows(i, true, false).iter().any(|r| r.contains("RT/LT") && r.contains("LS TURN")));
        i.lane_assist = None;
        assert!(!hud.picture_rows(i, false, false).iter().any(|r| r.contains("LANE ASSIST")));
        assert!(hud.picture_rows(i, false, false)[1].contains("SHIFT ASSIST"));
        assert!(!hud.picture_rows(i, false, true)[1].contains("SHIFT ASSIST"));
        assert!(hud.picture_rows(i, true, false)[1].contains("LB ASSIST"));
        i.lang = Lang::Cs;
        for pad in [false, true] {
            let line = &hud.picture_rows(i, pad, false)[1];
            assert!(line.contains("ASISTENT") && line.chars().count() <= WIDTH, "{line}");
        }
        i.lang = Lang::En;
    }
    i.actor = Actor::Foot;
    assert!(!hud.rows(i)[1].contains("LANE ASSIST"));
    assert!(hud.rows(i).iter().all(|r| r.chars().count() <= WIDTH));
}

#[test]
fn live_foot_actions_follow_the_selected_target_and_preserve_station_text() {
    let mut hud = State::default();
    let mut current = input();
    let station = FootPrompt::metro("Náměstí   P Holeš.");
    let names = [
        (FootPrompt::Car, "GET IN", "NASTOUPIT"),
        (FootPrompt::Cycle, "GET ON", "NASEDNOUT"),
        (FootPrompt::Helicopter, "BOARD HELICOPTER", "DO VRTULNÍKU"),
        (FootPrompt::TakeBag, "PICK UP BAG", "ZVEDNOUT TAŠKU"),
        (FootPrompt::PutBag, "PUT DOWN BAG", "POLOŽIT TAŠKU"),
        (station, "METRO NÁMĚSTÍ   P HOLEŠ.", "METRO NÁMĚSTÍ   P HOLEŠ."),
    ];
    for (offer,en,cs) in names {
        current.offer = Some(offer);
        for (lang,name) in [(Lang::En,en),(Lang::Cs,cs)] {
            current.lang = lang;
            for (pad,key,menu) in [(false,"E","P"),(true,"X","MENU")] {
                let prefix = format!("{key} {name}   {menu} ");
                ALLOCS.with(|v| v.set(Some(0)));
                let line = &hud.picture_rows(current,pad,false)[1];
                assert_eq!(ALLOCS.with(|v| v.replace(None)), Some(0));
                assert!(line.starts_with(&prefix),"{line}");
                assert!(line.chars().count()<=WIDTH);
            }
        }
    }
    current.phase=Phase::Loading;
    assert!(!hud.picture_rows(current,true,false)[1].contains("METRO"));
    current.phase=Phase::Active;
    current.offer=None;
    assert!(hud.picture_rows(current,false,false)[1].starts_with("E AKCE"));
    current.flight=Some(false);
    current.offer=Some(station);
    assert!(!hud.picture_rows(current,false,false)[1].contains("METRO"));
}
