use super::*;

const NATIVE: Supports = Supports {
    manual_quality:false,automatic_quality:false,
    tunnels:true,
    crowd_density:true,traffic_density:true,
    people_shadows:false,probe:false,
    roof_quality:false,canopy:false,light_fx:false,filtering:false,sharpness:false,antialiasing:false,textures:false,
    first_person: true,
    crash_camera: true,
    motion_blur: true,
    minimap: true,
    glow: true,
    ambient: true,
    reflections: true,
    water:false,shadows:false,materials:false,street_detail:false,
};
/// The current browser host: camera views only (no F11 panel, post or minimap).
const BROWSER: Supports = Supports {
    manual_quality:false,automatic_quality:false,
    tunnels:false,
    crowd_density:false,traffic_density:false,
    people_shadows:false,probe:false,
    roof_quality:false,canopy:false,light_fx:false,filtering:false,sharpness:false,antialiasing:false,textures:false,
    first_person: false,
    crash_camera: false,
    motion_blur: false,
    minimap: false,
    glow: false,
    ambient: false,
    reflections: false,
    water:false,shadows:false,materials:false,street_detail:false,
};

#[test]
#[cfg(not(target_arch="wasm32"))]
fn streaming_memory_only_changes_custom() {
    let mut s=snap();
    s.supports.manual_quality=true;
    s.graphics.streaming_memory=Some(0);
    for lang in [Lang::En,Lang::Cs]{
        let mut p=Panel::default();p.set_language(lang);graphics_page(&mut p);
        p.input(Key::Left,s);
        p.input(Key::Down,s);
        assert_eq!(p.selected(),Row::StreamingMemory);
        if lang == Lang::Cs {
            let rows = p.rows(s);
            assert!(rows.iter().any(|r| r.contains("Paměť pro načítání okolí") && r.ends_with("Automaticky")));
            assert!(rows[MESSAGE_ROW].contains("VLASTNÍ NASTAVENÍ"));
        }
        assert_eq!(p.input(Key::Activate,s),Action::Consumed);
        s.graphics.choice=Choice::Custom;
        for chip in [1,2,3,4,0] {
            assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::StreamingMemory(chip)));
            s.graphics.streaming_memory=Some(chip);
            if lang == Lang::Cs { assert!(p.rows(s)[MESSAGE_ROW].contains("RAM A VRAM")); }
            assert!(p.rows(s).iter().all(|l|l.chars().count()<=WIDTH));
        }
        s.graphics.choice=Choice::Auto;
    }
}

#[test]
fn manual_quality_uses_all_source_choices_preserves_custom_and_keeps_auto_gated(){
    let mut s=snap();s.supports.manual_quality=true;
    for lang in [Lang::En,Lang::Cs]{
        let mut p=Panel::default();p.set_language(lang);graphics_page(&mut p);
        assert_eq!(p.input(Key::Left,s),Action::Consumed);assert_eq!((p.page(),p.selected()),(Page::Quality,Row::ManualQuality));
        assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::ManualQuality(Choice::High)),"Auto's currently drawn High can become manual without requesting Ultra first");
        s.graphics.choice=Choice::Custom;
        for choice in MANUAL_CHOICES{
            let action=p.input(Key::Activate,s);
            assert_eq!(action,Action::Edit(Edit::ManualQuality(choice)));
            s.graphics.choice=choice;
            assert!(p.rows(s).iter().all(|l|l.chars().count()<=WIDTH));
        }
        s.graphics.ground_preparing=true;
        assert_eq!(p.input(Key::Activate,s),Action::Consumed,"no second edit during complete publication/rollback");
        assert!(p.back());assert_eq!(p.page(),Page::Graphics);
        s.graphics.ground_preparing=false;s.graphics.choice=Choice::Auto;
    }
    // A cold manual High owner can offer Auto without an already installed
    // probe; the host selection action owes its paid preparation before accept.
    s.supports.automatic_quality=true;s.graphics.choice=Choice::High;
    for lang in [Lang::En,Lang::Cs]{let mut p=Panel::default();p.set_language(lang);graphics_page(&mut p);p.input(Key::Left,s);
        assert_eq!(p.input(Key::Left,s),Action::Edit(Edit::ManualQuality(Choice::Ultra)));
        s.graphics.choice=Choice::Ultra;
        assert_eq!(p.input(Key::Left,s),Action::Edit(Edit::ManualQuality(Choice::Auto)));
        assert_eq!(s.graphics.choice,Choice::Ultra,"UI emits intent without publishing a prepared owner");
        s.graphics.choice=Choice::High;
    }
    s.supports.automatic_quality=true;s.graphics.choice=Choice::Custom;
    for lang in [Lang::En,Lang::Cs]{let mut p=Panel::default();p.set_language(lang);graphics_page(&mut p);p.input(Key::Left,s);
        for choice in AUTO_CHOICES{let key=if s.graphics.choice==Choice::Auto{assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::ManualQuality(Choice::High)));Key::Right}else{Key::Activate};assert_eq!(p.input(key,s),Action::Edit(Edit::ManualQuality(choice)));s.graphics.choice=choice;assert!(p.rows(s).iter().all(|l|l.chars().count()<=WIDTH));}
        s.graphics.choice=Choice::Custom;
    }
    let mut p=Panel::default();graphics_page(&mut p);let mut s=snap();s.supports=BROWSER;
    assert_eq!(p.input(Key::Left,s),Action::Consumed);assert_eq!(p.page(),Page::Graphics,"browser whole manual tiers remain unimplemented");
}
fn snap() -> Snapshot {
    Snapshot {
        tunnel_view:sop_core::source_cutaway::Mode::Normal,
        view: SourceView::Third,
        view_available: true,
        motion_blur: true,
        minimap: true,
        crash_slow_mo: false,
        graphics: Graphics::default(),
        supports: NATIVE,
        save: Save::Automatic,
    }
}
fn with(g: Graphics) -> Snapshot {
    Snapshot {
        graphics: g,
        ..snap()
    }
}
#[test]
fn driving_chips_only_appear_after_touch_and_keep_pedal_first_order() {
    let mut p = Panel::default();
    p.open();
    assert!(p.rows(snap())[10].is_empty());
    p.expose_touch_drive(false);
    assert!(p.rows(snap())[10].contains("Stick and pedals"));
    select(&mut p, Row::TouchDrive);
    assert_eq!(p.input(Key::Left, snap()), Action::Consumed);
    assert_eq!(p.input(Key::Right, snap()), Action::Edit(Edit::TouchDrive(true)));
    p.expose_touch_drive(true);
    assert!(p.rows(snap())[10].contains("Stick only"));
    p.set_language(Lang::Cs);
    assert!(p.rows(snap())[10].contains("Jen páka"));
    assert_eq!(p.input(Key::Right, snap()), Action::Consumed);
    assert_eq!(p.input(Key::Activate, snap()), Action::Edit(Edit::TouchDrive(false)));
    assert_eq!(p.input(Key::Left, snap()), Action::Edit(Edit::TouchDrive(false)));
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
#[test]
fn cycle_enters_every_preset_and_returns_to_auto() {
    let mut current=Choice::Auto;
    for next in [Choice::Ultra,Choice::High,Choice::Medium,Choice::Low,Choice::Lowest,Choice::Custom,Choice::Auto] {
        current=next_graphics_choice(current);
        assert_eq!(current,next);
    }
}
fn graphics_page(p: &mut Panel) {
    p.open();
    select(p, Row::Graphics);
    assert_eq!(p.input(Key::Activate, snap()), Action::Consumed);
    assert_eq!((p.page(), p.selected()), (Page::Graphics, Row::Quality));
}
fn line(selected: bool, label: &str, value: &str) -> String {
    format!(
        "{}{label:<LABEL$} {value}",
        if selected { " - " } else { "   " }
    )
}
fn graphics_line(selected: bool, label: &str, value: &str) -> String {
    format!(
        "{}{label:<GRAPHICS_LABEL$} {value}",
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
fn graphics_page_opens_from_its_row_and_back_returns_there() {
    let mut p = Panel::default();
    graphics_page(&mut p);
    for row in GRAPHICS_ORDER {
        assert_eq!(p.selected(), row, "Source Display order");
        p.input(Key::Down, snap());
    }
    assert_eq!(p.selected(), Row::Quality, "wraps within the page");
    assert!(p.back(), "Back from Graphics stays in Settings");
    assert_eq!((p.page(), p.selected()), (Page::Main, Row::Graphics));
    assert!(!p.back(), "Back from the main page closes");
    assert!(!p.is_open());
    // Closing from the Graphics page (browser Escape, F-key) reopens on its row.
    graphics_page(&mut p);
    assert!(p.close());
    p.open();
    assert_eq!((p.page(), p.selected()), (Page::Main, Row::Graphics));
    graphics_page(&mut p);
    p.dismiss();
    p.open();
    assert_eq!((p.page(), p.selected()), (Page::Main, Row::CameraView));
    // Only Enter opens it; arrows on the row change nothing.
    select(&mut p, Row::Graphics);
    for key in [Key::Left, Key::Right] {
        assert_eq!(p.input(key, snap()), Action::Consumed);
        assert_eq!(p.page(), Page::Main);
    }
    // The browser opens it too: every row there is a gate with its stored value.
    let browser = Snapshot {
        supports: BROWSER,
        ..snap()
    };
    assert_eq!(p.input(Key::Activate, browser), Action::Consumed);
    assert_eq!(p.page(), Page::Graphics);
    let items = p.items(browser);
    assert_eq!(items.page, Page::Graphics);
    assert!(items.rows.iter().all(|i| !i.editable));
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
    select(&mut p, Row::FirstPerson);
    assert_eq!(p.input(Key::Activate, snap()), Action::OpenFirstPerson);
    assert_eq!(p.input(Key::Right, snap()), Action::Consumed);
    graphics_page(&mut p);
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
        p.rows(still)[FIRST_ROW + 5],
        graphics_line(true, "Motion blur when driving", "Off")
    );
    assert_eq!(p.rows(still)[MESSAGE_ROW], "SETTINGS SAVE AUTOMATICALLY");
    select(&mut p, Row::Glow);
    let custom = Graphics {
        choice: Choice::Custom,
        ..Graphics::default()
    };
    assert_eq!(
        p.input(Key::Left, with(custom)),
        Action::Consumed,
        "glow already On"
    );
    assert_eq!(
        p.input(Key::Right, with(custom)),
        Action::Edit(Edit::Glow(false))
    );
    assert_eq!(
        p.input(
            Key::Activate,
            with(Graphics {
                glow: false,
                ..custom
            })
        ),
        Action::Edit(Edit::Glow(true))
    );
}

#[test]
fn ambient_and_wet_streets_are_source_chip_rows() {
    let mut p = Panel::default();
    graphics_page(&mut p);
    select(&mut p, Row::Ambient);
    let at = |ambient| {
        with(Graphics {
            ambient,
            ..Graphics::default()
        })
    };
    assert_eq!(
        p.input(Key::Left, at(0)),
        Action::Consumed,
        "Off is the first chip"
    );
    assert_eq!(p.input(Key::Right, at(0)), Action::Edit(Edit::Ambient(1)));
    assert_eq!(p.input(Key::Right, at(2)), Action::Edit(Edit::Ambient(3)));
    assert_eq!(
        p.input(Key::Right, at(3)),
        Action::Consumed,
        "Strong is the last"
    );
    assert_eq!(p.input(Key::Left, at(3)), Action::Edit(Edit::Ambient(2)));
    assert_eq!(
        p.input(Key::Activate, at(3)),
        Action::Edit(Edit::Ambient(0)),
        "Enter cycles"
    );
    for (n, value) in AMBIENT.iter().enumerate() {
        assert_eq!(
            p.rows(at(n as u8))[FIRST_ROW + 2],
            graphics_line(true, "AO (shade in corners and under cars)", value)
        );
    }
    select(&mut p, Row::WetStreets);
    let at = |reflections| {
        with(Graphics {
            reflections,
            ..Graphics::default()
        })
    };
    assert_eq!(p.input(Key::Left, at(Reflections::None)), Action::Consumed);
    assert_eq!(
        p.input(Key::Right, at(Reflections::None)),
        Action::Edit(Edit::Reflections(Reflections::Lights))
    );
    assert_eq!(
        p.input(Key::Right, at(Reflections::Lights)),
        Action::Edit(Edit::Reflections(Reflections::Mirror))
    );
    assert_eq!(
        p.input(Key::Right, at(Reflections::Mirror)),
        Action::Consumed
    );
    assert_eq!(
        p.input(Key::Activate, at(Reflections::Mirror)),
        Action::Edit(Edit::Reflections(Reflections::None))
    );
    assert_eq!(
        p.rows(at(Reflections::Mirror))[FIRST_ROW + 3],
        graphics_line(true, "Wet streets", "Full mirror (demanding)")
    );
}

#[test]
fn graphics_messages_say_what_the_host_actually_does() {
    let mut p = Panel::default();
    graphics_page(&mut p);
    let note = |p: &mut Panel, g: Graphics| p.rows(with(g))[MESSAGE_ROW].clone();
    let d = Graphics::default();
    let custom = Graphics {
        choice: Choice::Custom,
        ..d
    };
    // No Quality owner: presets stay gated independently of population support.
    let levels=|graphics|Snapshot{graphics,supports:Supports{crowd_density:false,traffic_density:false,..NATIVE},..snap()};
    for key in [Key::Left, Key::Right, Key::Activate] {
        assert_eq!(p.input(key, levels(d)), Action::Consumed);
    }
    assert_eq!(p.rows(levels(d))[MESSAGE_ROW], "GRAPHICS LEVELS ARE NOT IN THIS GAME YET");
    assert_eq!(
        p.rows(levels(custom))[MESSAGE_ROW],
        "SOME CUSTOM SETTINGS ARE NOT AVAILABLE YET"
    );
    assert_eq!(
        p.rows(snap())[FIRST_ROW],
        graphics_line(true, "Graphics", "Auto (high)")
    );
    select(&mut p, Row::Glow);
    assert_eq!(note(&mut p, d), "CHANGING THIS CHOOSES CUSTOM GRAPHICS");
    assert_eq!(note(&mut p, custom), "SETTINGS SAVE AUTOMATICALLY");
    assert_eq!(
        note(
            &mut p,
            Graphics {
                glow_fixed: true,
                ..d
            }
        ),
        "SET FOR THIS RUN BY A LAUNCH OPTION"
    );
    assert_eq!(
        note(
            &mut p,
            Graphics {
                post_ready: false,
                ..custom
            }
        ),
        "SHOWS ONCE THE GRAPHICS ARE READY"
    );
    assert_eq!(
        note(
            &mut p,
            Graphics {
                refused: Some(Row::Glow),
                ..custom
            }
        ),
        "COULD NOT CHANGE THIS - KEPT AS BEFORE"
    );
    select(&mut p, Row::Ambient);
    assert_eq!(note(&mut p, d), "CHANGING THIS CHOOSES CUSTOM GRAPHICS");
    assert_eq!(
        note(
            &mut p,
            Graphics {
                ambient: 2,
                ambient_ready: false,
                ..custom
            }
        ),
        "SHOWS ONCE THE GRAPHICS ARE READY"
    );
    assert_eq!(
        note(
            &mut p,
            Graphics {
                ambient: 0,
                ambient_ready: false,
                ..custom
            }
        ),
        "SETTINGS SAVE AUTOMATICALLY"
    );
    assert_eq!(
        note(
            &mut p,
            Graphics {
                ambient_fixed: true,
                ..custom
            }
        ),
        "SET FOR THIS RUN BY A LAUNCH OPTION"
    );
    assert_eq!(
        note(
            &mut p,
            Graphics {
                refused: Some(Row::Ambient),
                ..custom
            }
        ),
        "AO COULD NOT BE PREPARED - KEPT AS BEFORE"
    );
    assert_eq!(
        note(
            &mut p,
            Graphics {
                refused: Some(Row::WetStreets),
                ..custom
            }
        ),
        "SETTINGS SAVE AUTOMATICALLY",
        "another row's refusal is not this row's"
    );
    select(&mut p, Row::WetStreets);
    assert_eq!(note(&mut p, d), "REFLECTIONS SHOW ON WET STREETS");
    assert_eq!(
        note(&mut p, Graphics { wet: true, ..d }),
        "SETTINGS SAVE AUTOMATICALLY"
    );
    assert_eq!(
        note(
            &mut p,
            Graphics {
                reflections: Reflections::None,
                ..d
            }
        ),
        "SETTINGS SAVE AUTOMATICALLY"
    );
    assert_eq!(
        note(
            &mut p,
            Graphics {
                reflections: Reflections::Mirror,
                reflections_ready: false,
                wet: true,
                ..d
            }
        ),
        "SHOWS ONCE THE GRAPHICS ARE READY"
    );
    assert_eq!(
        note(
            &mut p,
            Graphics {
                refused: Some(Row::WetStreets),
                ..d
            }
        ),
        "REFLECTIONS COULD NOT BE PREPARED - KEPT AS BEFORE"
    );
    select(&mut p, Row::Water);
    for key in [Key::Left, Key::Right, Key::Activate] {
        assert_eq!(p.input(key, snap()), Action::Consumed);
    }
    assert_eq!(note(&mut p, d), "NOT AVAILABLE IN THIS GAME YET");
    assert_eq!(
        p.rows(snap())[FIRST_ROW + 4],
        graphics_line(true, "Water", "Waves and reflections")
    );
    assert_eq!(
        p.rows(with(Graphics { water: false, ..d }))[FIRST_ROW + 4],
        graphics_line(true, "Water", "Plain")
    );
    select(&mut p, Row::MotionBlur);
    assert_eq!(
        note(
            &mut p,
            Graphics {
                post_on: false,
                ..d
            }
        ),
        "MOTION BLUR SHOWS WITH GLOW OR AO ON"
    );
    assert_eq!(
        note(
            &mut p,
            Graphics {
                post_ready: false,
                ..d
            }
        ),
        "SHOWS ONCE THE GRAPHICS ARE READY"
    );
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
        graphics: Graphics {
            reflections: Reflections::Mirror,
            ambient: 2,
            ..Graphics::default()
        },
        ..snap()
    };
    for row in [
        Row::FirstPerson,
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
    assert_eq!(rows[6], line(false, "Minimap", "Off"), "stored value shown");
    assert_eq!(
        rows[9],
        line(true, "Crash slow motion", "On"),
        "stored crash value preserved"
    );
    select(&mut p,Row::CarHandling);
    for key in [Key::Left, Key::Right, Key::Activate] {
        assert_eq!(p.input(key,snap()),Action::Consumed);
    }
    select(&mut p,Row::CrashSlowMo);
    assert_eq!(p.input(Key::Activate,snap()),Action::Edit(Edit::CrashSlowMo(true)));
    assert_eq!(p.input(Key::Activate,Snapshot{crash_slow_mo:true,..snap()}),Action::Edit(Edit::CrashSlowMo(false)));
    select(&mut p, Row::Graphics);
    p.input(Key::Activate, browser);
    for row in GRAPHICS_ORDER {
        for key in [Key::Left, Key::Right, Key::Activate] {
            assert_eq!(
                p.input(key, browser),
                Action::Consumed,
                "browser {row:?} {key:?}"
            );
        }
        assert_eq!(
            p.rows(browser)[MESSAGE_ROW],
            match row {
                Row::Quality => "GRAPHICS LEVELS ARE NOT IN THIS GAME YET",
                _ => "NOT AVAILABLE IN THIS GAME YET",
            }
        );
        p.input(Key::Down, browser);
    }
    let rows = p.rows(browser);
    assert_eq!(
        rows[FIRST_ROW + 2],
        graphics_line(false, "AO (shade in corners and under cars)", "Medium")
    );
    assert_eq!(
        rows[FIRST_ROW + 3],
        graphics_line(false, "Wet streets", "Full mirror (demanding)")
    );
    assert_eq!(
        rows[FIRST_ROW + 5],
        graphics_line(false, "Motion blur when driving", "Off"),
        "stored value shown"
    );
}

#[test]
fn source_labels_cache_and_widths_in_both_languages() {
    let mut p = Panel::default();
    p.open();
    let rows = p.rows(snap()).to_vec();
    assert_eq!(rows[3], line(true, "Camera view", "Third person"));
    assert_eq!(rows[4], line(false, "First-person controls", "F11"));
    assert_eq!(rows[5], line(false, "Graphics", "Auto (high)"));
    assert_eq!(rows[6], line(false, "Minimap", "On"));
    assert_eq!(rows[7],line(false,"Tunnels","Usual view"));
    assert_eq!(rows[8], line(false, "Car handling", "Physical"));
    assert_eq!(rows[9], line(false, "Crash slow motion", "Off"));
    let revision = p.revision();
    p.rows(snap());
    assert_eq!(p.revision(), revision, "unchanged snapshot reformatted");
    p.set_language(Lang::Cs);
    assert_eq!(p.language(), Lang::Cs);
    for (en, expected) in [
        ("Camera view", "Pohled kamery"),
        ("From above", "Shora"),
        ("First person", "Z první osoby"),
        ("Third person", "Z třetí osoby"),
        ("First-person controls", "Ovládání z první osoby"),
        ("Motion blur when driving", "Rozmazání pohybem při jízdě"),
        ("Minimap", "Minimapa"),
        ("Car handling", "Jízdní model"),
        ("Physical", "Fyzikální"),
        ("Crash slow motion", "Zpomalení při nehodě"),
        ("Glow round bright lights", "Záře kolem jasných světel"),
        ("Wet streets", "Mokré ulice"),
        ("No reflections", "Bez odlesků"),
        ("Lights reflect", "Odlesky světel"),
        ("Full mirror (demanding)", "Plné zrcadlení (náročné)"),
        ("Waves and reflections", "Vlny a odlesky"),
        ("Custom", "Vlastní"),
    ] {
        let cs = text(Lang::Cs, en);
        assert_eq!(cs, expected, "{en}");
        assert!(
            cs.chars().count() <= GRAPHICS_LABEL,
            "{cs} exceeds the label column"
        );
    }
    for (en, expected) in [
        ("On", "Zapnutý"),
        ("Off", "Vypnutý"),
        ("Graphics", "Grafika"),
        ("Water", "Voda"),
        ("Plain", "Jednoduchá"),
        ("Ultra", "Nejvyšší"),
        ("High", "Vysoká"),
        ("Medium", "Střední"),
        ("Low", "Nízká"),
        ("Lowest", "Nejnižší"),
    ] {
        let cs = text(Lang::Cs, en);
        assert_eq!(cs, expected, "{en}");
    }
    // 'Auto ({tier})' -> 'Auto ({tier})' with the level's Czech, lower case.
    for (tier, name) in [
        ("ultra", "Ultra"),
        ("high", "High"),
        ("medium", "Medium"),
        ("low", "Low"),
        ("lowest", "Lowest"),
    ] {
        let en: &'static str = Box::leak(format!("Auto ({tier})").into_boxed_str());
        assert_eq!(
            text(Lang::Cs, en),
            format!("Auto ({})", text(Lang::Cs, name).to_lowercase())
        );
    }
    // These labels use the English fallback.
    for en in ["AO (shade in corners and under cars)", "Light", "Strong"] {
        assert_eq!(text(Lang::Cs, en), en);
    }
    let all = [NATIVE, BROWSER];
    let looks = [
        Graphics::default(),
        Graphics {
            choice: Choice::Custom,
            ambient: 3,
            reflections: Reflections::Mirror,
            water: false,
            ..Graphics::default()
        },
        Graphics {
            refused: Some(Row::WetStreets),
            reflections: Reflections::Mirror,
            reflections_ready: false,
            ..Graphics::default()
        },
        Graphics {
            refused: Some(Row::Ambient),
            ambient: 1,
            ambient_ready: false,
            post_on: false,
            ..Graphics::default()
        },
        Graphics {
            choice: Choice::Lowest,
            auto_tier: Tier::Lowest,
            glow_fixed: true,
            ambient_fixed: true,
            ..Graphics::default()
        },
    ];
    for save in [
        Save::Automatic,
        Save::Stored,
        Save::SessionOnly,
        Save::Failed,
    ] {
        for lang in [Lang::En, Lang::Cs] {
            p.set_language(lang);
            for supports in all {
                for graphics in looks {
                    for view in [
                        SourceView::Overhead,
                        SourceView::First,
                        SourceView::Third,
                        SourceView::Vr,
                    ] {
                        for page in [Page::Main, Page::Graphics] {
                            if p.page() != page {
                                if page == Page::Graphics {
                                    select(&mut p, Row::Graphics);
                                    p.input(Key::Activate, snap());
                                } else {
                                    p.back();
                                }
                            }
                            let limit = if page == Page::Main {
                                MAIN_WIDTH
                            } else {
                                WIDTH
                            };
                            for _ in 0..ITEMS {
                                p.input(Key::Down, snap());
                                let rows = p.rows(Snapshot {
                                    view,
                                    save,
                                    supports,
                                    graphics,
                                    view_available: false,
                                    ..snap()
                                });
                                assert!(
                                    rows.iter().all(|r| r.chars().count() <= limit),
                                    "{rows:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    p.set_language(Lang::Cs);
    p.back();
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
            .any(|r| r.contains("Grafika") && r.ends_with("Auto (vysoká)"))
    );
    select(&mut p, Row::Graphics);
    p.input(Key::Activate, snap());
    let rows = p.rows(with(Graphics {
        reflections: Reflections::Mirror,
        ..Graphics::default()
    }));
    assert_eq!(rows[1], "Obraz - grafika");
    assert!(
        rows.iter()
            .any(|r| r.contains("Mokré ulice") && r.ends_with("Plné zrcadlení (náročné)"))
    );
    assert!(
        rows.iter()
            .any(|r| r.contains("Rozmazání pohybem při jízdě") && r.ends_with("Zapnutý"))
    );
}

#[test]
fn actual_source_tunnel_chips_keep_order_gates_and_published_row_width(){
    use sop_core::source_cutaway::Mode;
    let mut p=Panel::default();p.open();select(&mut p,Row::Tunnels);
    assert_eq!(p.input(Key::Left,snap()),Action::Consumed);
    assert_eq!(p.input(Key::Activate,snap()),Action::Edit(Edit::Tunnels(Mode::Wide)));
    let full=Snapshot{tunnel_view:Mode::Full,..snap()};
    assert_eq!(p.input(Key::Right,full),Action::Consumed);
    assert_eq!(p.input(Key::Activate,full),Action::Edit(Edit::Tunnels(Mode::Normal)));
    assert_eq!(p.input(Key::Activate,Snapshot{supports:BROWSER,..full}),Action::Consumed);
    for lang in [Lang::En,Lang::Cs]{p.set_language(lang);let rows=p.rows(full);assert!(rows.iter().all(|r|r.chars().count()<=WIDTH));assert!(rows[FIRST_ROW+4].contains(if lang==Lang::Cs{"Celý tunel"}else{"Whole tunnel"}));}
}

#[test]
fn actual_water_capability_uses_same_chip_commands_and_late_hold(){
    let mut p=Panel::default();graphics_page(&mut p);select(&mut p,Row::Water);
    let ready=Snapshot{supports:Supports{water:true,..NATIVE},..snap()};
    assert_eq!(p.input(Key::Activate,ready),Action::Edit(Edit::Water(false)));
    // Source's first chip is waves/reflections On, then plain water Off.
    assert_eq!(p.input(Key::Left,ready),Action::Consumed);
    assert_eq!(p.input(Key::Right,ready),Action::Edit(Edit::Water(false)));
    let off=Snapshot{graphics:Graphics{water:false,..ready.graphics},..ready};
    assert_eq!(p.input(Key::Right,off),Action::Consumed);
    assert_eq!(p.input(Key::Left,off),Action::Edit(Edit::Water(true)));
    assert_eq!(p.input(Key::Activate,snap()),Action::Consumed);
}

#[test]
fn shadow_controls_use_source_chips_actual_owner_and_localized_bounded_rows() {
    let mut p=Panel::default();graphics_page(&mut p);
    let ready=Snapshot{supports:Supports{shadows:true,crowd_density:false,traffic_density:false,..NATIVE},..snap()};
    assert_eq!(p.input(Key::Right,ready),Action::Consumed);assert_eq!(p.page(),Page::Graphics);
    assert_eq!(p.input(Key::Activate,ready),Action::Consumed);assert_eq!(p.page(),Page::Shadows);
    assert_eq!(p.input(Key::Left,ready),Action::Edit(Edit::Shadows(crate::persistence::graphics::ShadowEdit::SunSize(1024))));
    let busy=Snapshot{supports:Supports{shadows:false,materials:false,street_detail:false,..NATIVE},..ready};
    assert_eq!(p.input(Key::Left,busy),Action::Consumed);
    for lang in [Lang::Cs,Lang::En]{p.set_language(lang);for _ in 0..ITEMS{
        assert!(p.rows(ready).iter().all(|r|r.chars().count()<=WIDTH));
        p.input(Key::Down,ready);
    }}
    select(&mut p,Row::LampLevel);
    let fixed=Snapshot{graphics:Graphics{shadows:Shadows{lamp_fixed:true,..Shadows::default()},..ready.graphics},..ready};
    assert_eq!(p.input(Key::Activate,fixed),Action::Consumed);
    assert!(p.back());assert_eq!(p.page(),Page::Graphics);
}

#[test]
fn material_controls_preserve_pending_families_and_use_same_localized_pause_commands(){
    let mut p=Panel::default();graphics_page(&mut p);
    let ready=Snapshot{supports:Supports{materials:true,..NATIVE},..snap()};
    assert_eq!(p.input(Key::Right,ready),Action::Consumed);assert_eq!(p.page(),Page::Materials);
    assert_eq!(p.input(Key::Activate,ready),Action::Consumed); // partial materials do not unlock full Look
    let whole=Snapshot{graphics:Graphics{look_ready:true,..ready.graphics},..ready};
    assert_eq!(p.input(Key::Activate,whole),Action::Edit(Edit::Look(false)));
    let busy=Snapshot{graphics:Graphics{ground_preparing:true,..whole.graphics},..whole};
    assert_eq!(p.input(Key::Activate,busy),Action::Consumed);
    p.input(Key::Down,ready);assert_eq!(p.selected(),Row::CloseRelief);
    assert_eq!(p.input(Key::Activate,ready),Action::Edit(Edit::CloseRelief(false)));
    assert_eq!(p.input(Key::Activate,snap()),Action::Consumed);
    for lang in [Lang::En,Lang::Cs]{p.set_language(lang);for _ in 0..ITEMS{
        assert!(p.rows(ready).iter().all(|r|r.chars().count()<=WIDTH));p.input(Key::Down,ready);
    }}
    assert!(p.back());assert_eq!(p.page(),Page::Graphics);assert_eq!(p.selected(),Row::Quality);
}

#[test]
fn overhead_models_use_materials_and_respect_pending_replacement(){
    let mut p=Panel::default();graphics_page(&mut p);
    let mut s=snap();s.supports.materials=true;
    p.input(Key::Right,s);select(&mut p,Row::Above);
    assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::Above(true)));
    s.graphics.materials.above=true;
    for lang in [Lang::Cs,Lang::En]{
        p.set_language(lang);
        assert!(p.rows(s).iter().all(|l|l.chars().count()<=WIDTH));
    }
    assert_eq!(p.input(Key::Left,s),Action::Edit(Edit::Above(false)));
    s.graphics.ground_preparing=true;
    assert_eq!(p.input(Key::Activate,s),Action::Consumed);
}
#[test]
fn street_detail_uses_same_material_page_and_refuses_without_actual_family(){let mut p=Panel::default();graphics_page(&mut p);let mut ready=snap();ready.supports.materials=true;ready.supports.street_detail=true;p.input(Key::Right,ready);assert_eq!(p.page(),Page::Materials);p.input(Key::Down,ready);p.input(Key::Down,ready);assert_eq!(p.selected(),Row::StreetDetail);assert_eq!(p.input(Key::Activate,ready),Action::Edit(Edit::StreetDetail(false)));ready.supports.street_detail=false;assert_eq!(p.input(Key::Activate,ready),Action::Consumed);}

#[test]
fn ground_spacing_uses_source_chips_and_serializes_actual_pending_replacement(){
    let mut p=Panel::default();graphics_page(&mut p);
    let ready=Snapshot{supports:Supports{materials:true,street_detail:true,shadows:true,..NATIVE},..snap()};
    p.input(Key::Right,ready);select(&mut p,Row::GroundFine);
    assert_eq!(p.input(Key::Right,ready),Action::Edit(Edit::GroundFine(1)));
    assert_eq!(p.input(Key::Left,ready),Action::Edit(Edit::GroundFine(4)));
    let fine=Snapshot{graphics:Graphics{materials:Materials{ground_fine:1,..ready.graphics.materials},..ready.graphics},..ready};
    assert_eq!(p.input(Key::Right,fine),Action::Consumed);
    assert_eq!(p.input(Key::Activate,fine),Action::Edit(Edit::GroundFine(4)));
    for lang in [Lang::Cs,Lang::En]{p.set_language(lang);assert!(p.rows(fine).iter().all(|r|r.chars().count()<=WIDTH));}
    let busy=Snapshot{graphics:Graphics{ground_preparing:true,..ready.graphics},..ready};
    for row in [Row::GroundFine,Row::CloseRelief,Row::StreetDetail]{select(&mut p,row);assert_eq!(p.input(Key::Activate,busy),Action::Consumed);}
    for lang in [Lang::Cs,Lang::En]{p.set_language(lang);select(&mut p,Row::GroundFine);assert!(p.rows(busy).iter().all(|r|r.chars().count()<=WIDTH));}
    assert_eq!(ready.graphics.materials.ground_flat,8); // Source has no variable flat-spacing row.
    select(&mut p,Row::MaterialBack);assert_eq!(p.input(Key::Activate,busy),Action::Consumed);assert_eq!(p.page(),Page::Graphics);
    select(&mut p,Row::Glow);assert_eq!(p.input(Key::Activate,busy),Action::Consumed);
}

#[test]
fn roofs_use_real_source_rows_and_same_bounded_pointer_commands(){
 let mut p=Panel::default();graphics_page(&mut p);let mut s=snap();s.supports.materials=true;s.supports.roof_quality=true;s.supports.canopy=true;
 p.input(Key::Right,s);select(&mut p,Row::RoofControls);assert_eq!(p.input(Key::Activate,s),Action::Consumed);assert_eq!(p.page(),Page::Roofs);
 let items=p.items(s);assert_eq!(items.row_count,9);assert_eq!(items.rows[7].row,Row::Antialiasing);assert_eq!(items.rows[8].row,Row::RoofBack);assert_eq!(items.rows[0].row,Row::RoofDetail);assert_eq!(items.rows[1].row,Row::RoofClutter);assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::Roof(crate::persistence::graphics::RoofEdit::Detail(false))));
 p.rows(s);assert_eq!(p.pointer_item(FIRST_ROW+8),Some(8));assert_eq!(p.pointer_item(FIRST_ROW+9),None);p.input(Key::Down,s);assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::Roof(crate::persistence::graphics::RoofEdit::Clutter(false))));
 s.supports.roof_quality=false;assert_eq!(p.input(Key::Activate,s),Action::Consumed);p.input(Key::Down,s);assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::Canopy(false)));s.supports.canopy=false;assert_eq!(p.input(Key::Activate,s),Action::Consumed);s.supports.light_fx=true;p.input(Key::Down,s);assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::LightFx(false)));s.supports.light_fx=false;assert_eq!(p.input(Key::Activate,s),Action::Consumed);assert!(p.back());assert_eq!(p.page(),Page::Materials);
}

#[test]
fn filtering_uses_source_five_chips_and_existing_pointer_focus_and_gates(){
    let mut p=Panel::default();graphics_page(&mut p);let mut s=snap();s.supports.materials=true;s.supports.filtering=true;p.input(Key::Right,s);select(&mut p,Row::RoofControls);p.input(Key::Activate,s);select(&mut p,Row::TextureFiltering);
    assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::Filtering(3)));s.graphics.filtering=Some(4);assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::Filtering(0)));
    p.rows(s);assert_eq!(p.pointer_item(FIRST_ROW+4),Some(4));
    for lang in [Lang::En,Lang::Cs]{p.set_language(lang);assert!(p.rows(s).iter().all(|l|l.chars().count()<=WIDTH));assert!(p.items(s).rows[4].editable);}
    s.supports.filtering=false;assert_eq!(p.input(Key::Activate,s),Action::Consumed);assert!(!p.items(s).rows[4].editable);
    s.supports.filtering=true;s.graphics.ground_preparing=true;assert_eq!(p.input(Key::Activate,s),Action::Consumed);
}

#[test]
fn sharpness_source_chips_keep_same_pointer_focus_and_fixed_unavailable_gates(){
 let mut p=Panel::default();graphics_page(&mut p);let mut s=snap();s.supports.materials=true;s.supports.sharpness=true;p.input(Key::Right,s);select(&mut p,Row::RoofControls);p.input(Key::Activate,s);select(&mut p,Row::Sharpness);
 assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::Sharpness(4)));s.graphics.sharpness=Some(4);assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::Sharpness(0)));p.rows(s);assert_eq!(p.pointer_item(FIRST_ROW+5),Some(5));
 for lang in [Lang::Cs,Lang::En]{p.set_language(lang);assert!(p.rows(s).iter().all(|l|l.chars().count()<=WIDTH));assert!(p.items(s).rows[5].editable);}
 s.graphics.sharpness_fixed=true;assert_eq!(p.input(Key::Activate,s),Action::Consumed);s.graphics.sharpness_fixed=false;s.supports.sharpness=false;assert_eq!(p.input(Key::Activate,s),Action::Consumed);
}

#[test]
fn next_start_texture_row_uses_published_pointer_and_keeps_active_policy_separate(){
 let mut p=Panel::default();graphics_page(&mut p);let mut s=snap();s.supports.materials=true;s.supports.textures=true;s.graphics.textures_active_half=Some(false);p.input(Key::Right,s);select(&mut p,Row::RoofControls);p.input(Key::Activate,s);select(&mut p,Row::TextureResolution);
 assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::Textures(true)));s.graphics.textures_requested_half=Some(true);assert_eq!(p.input(Key::Left,s),Action::Consumed);assert_eq!(p.input(Key::Right,s),Action::Edit(Edit::Textures(false)));assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::Textures(false)));assert_eq!(s.graphics.textures_active_half,Some(false));
 for lang in [Lang::Cs,Lang::En]{p.set_language(lang);assert!(p.rows(s).iter().all(|l|l.chars().count()<=WIDTH));assert_eq!(p.pointer_item(FIRST_ROW+6),Some(6));assert!(p.items(s).rows[6].editable);}
 s.supports.textures=false;assert_eq!(p.input(Key::Activate,s),Action::Consumed);s.supports.textures=true;s.graphics.ground_preparing=true;assert_eq!(p.input(Key::Activate,s),Action::Consumed);
}

#[test]
fn browser_sharpness_is_reachable_without_unlocking_other_materials_or_presets(){
 let mut p=Panel::default();graphics_page(&mut p);let mut s=snap();s.supports.shadows=false;s.supports.materials=false;s.supports.sharpness=true;
 assert_eq!(p.input(Key::Activate,s),Action::Consumed);assert_eq!(p.page(),Page::Materials);
 assert_eq!(p.input(Key::Activate,s),Action::Consumed);assert!(!p.items(s).rows[0].editable);
 select(&mut p,Row::RoofControls);p.input(Key::Activate,s);assert_eq!(p.page(),Page::Roofs);
 select(&mut p,Row::Sharpness);assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::Sharpness(4)));
 s.graphics.sharpness_fixed=true;assert_eq!(p.input(Key::Activate,s),Action::Consumed);
}

#[test]
fn browser_next_start_textures_are_reachable_without_material_or_sharpness_support(){
 let mut p=Panel::default();graphics_page(&mut p);let mut s=snap();s.supports.materials=false;s.supports.shadows=false;s.supports.sharpness=false;s.supports.textures=true;s.graphics.textures_active_half=Some(false);
 p.input(Key::Activate,s);assert_eq!(p.page(),Page::Materials);assert!(!p.items(s).rows[0].editable);
 select(&mut p,Row::RoofControls);p.input(Key::Activate,s);select(&mut p,Row::TextureResolution);
 assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::Textures(true)));assert_eq!(s.graphics.textures_active_half,Some(false));
 s.supports.textures=false;assert_eq!(p.input(Key::Activate,s),Action::Consumed);
}

#[test]
fn actual_msaa_rows_keep_source_zero_four_order_and_secondary_host_gate(){
 let mut panel=Panel::default();graphics_page(&mut panel);let mut state=snap();state.supports.materials=true;state.supports.antialiasing=true;
 panel.input(Key::Right,state);select(&mut panel,Row::RoofControls);panel.input(Key::Activate,state);select(&mut panel,Row::Antialiasing);
 assert_eq!(panel.input(Key::Activate,state),Action::Edit(Edit::Samples(0)));
 state.graphics.samples=Some(0);assert_eq!(panel.input(Key::Left,state),Action::Consumed);assert_eq!(panel.input(Key::Right,state),Action::Edit(Edit::Samples(4)));
 for lang in [Lang::Cs,Lang::En]{
  panel.set_language(lang);let lines=panel.rows(state);assert_eq!(lines.len(),ROWS);
  for(line,text)in lines.iter().enumerate(){assert!(text.chars().count()<=WIDTH,"{lang:?} row {line}: {text:?}");}
  assert_eq!(lines[MESSAGE_ROW],text(lang,"CHANGING THIS CHOOSES CUSTOM GRAPHICS"));
  assert_eq!(panel.pointer_item(FIRST_ROW+7),Some(7));assert_eq!(panel.pointer_item(FIRST_ROW+8),Some(8));
  let items=panel.items(state);assert_eq!(items.row_count,9);assert!(items.rows[7].editable);assert_eq!(items.rows[8].row,Row::RoofBack);
 }
 state.supports.antialiasing=false;assert_eq!(panel.input(Key::Activate,state),Action::Consumed);
 panel.back();assert_eq!(panel.page(),Page::Materials);select(&mut panel,Row::StreetDistance);state.graphics.street_distance_ready=true;state.graphics.street_distance=Some(0);assert_eq!(panel.input(Key::Left,state),Action::Consumed);
 for chip in 0..6{state.graphics.street_distance=Some(chip);for lang in [Lang::Cs,Lang::En]{panel.set_language(lang);for line in panel.rows(state){assert!(line.chars().count()<=WIDTH,"{lang:?}: {line}");}let items=panel.items(state);assert_eq!(items.row_count,9);assert_eq!(items.rows[6].row,Row::PopulationControls);assert_eq!(items.rows[7].row,Row::Above);assert_eq!(items.rows[8].row,Row::MaterialBack);assert_eq!(items.rows[5].row,Row::StreetDistance);assert_eq!(panel.pointer_item(FIRST_ROW+5),Some(5));}assert_eq!(panel.input(Key::Right,state),if chip<5{Action::Edit(Edit::StreetDistance(chip+1))}else{Action::Consumed});}
 state.graphics.street_distance=None;assert_eq!(panel.input(Key::Activate,state),Action::Consumed);state.graphics.street_distance=Some(2);state.graphics.street_distance_ready=false;assert_eq!(panel.input(Key::Activate,state),Action::Consumed);state.graphics.street_distance_ready=true;state.graphics.ground_preparing=true;assert_eq!(panel.input(Key::Activate,state),Action::Consumed);

}

#[test]
fn source_people_shadow_chips_keep_street_policy_and_secondary_host_gate(){
 let mut p=Panel::default();graphics_page(&mut p);let mut s=snap();s.supports.shadows=true;s.supports.people_shadows=true;p.input(Key::Activate,s);select(&mut p,Row::PeopleShadows);
 assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::PeopleShadows(true)));s.graphics.people_simple=Some(true);assert_eq!(p.input(Key::Left,s),Action::Edit(Edit::PeopleShadows(false)));assert_eq!(p.input(Key::Right,s),Action::Consumed);
 for lang in [Lang::Cs,Lang::En]{p.set_language(lang);for line in p.rows(s){assert!(line.chars().count()<=WIDTH,"{lang:?}: {line}");}let items=p.items(s);assert!(items.rows[5].editable);assert_eq!(items.rows[5].row,Row::PeopleShadows);assert_eq!(p.pointer_item(FIRST_ROW+5),Some(5));}
 s.supports.people_shadows=false;assert_eq!(p.input(Key::Activate,s),Action::Consumed);s.supports.people_shadows=true;s.graphics.ground_preparing=true;assert_eq!(p.input(Key::Activate,s),Action::Consumed);
}

#[test]
fn actual_car_probe_row_uses_source_chips_and_secondary_host_gate(){
 let mut p=Panel::default();graphics_page(&mut p);let mut s=snap();s.supports.shadows=true;s.supports.probe=true;p.input(Key::Activate,s);select(&mut p,Row::CarProbe);
 assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::Probe(true)));s.graphics.probe=Some(true);assert_eq!(p.input(Key::Left,s),Action::Edit(Edit::Probe(false)));assert_eq!(p.input(Key::Right,s),Action::Consumed);
 for lang in [Lang::Cs,Lang::En]{p.set_language(lang);for line in p.rows(s){assert!(line.chars().count()<=WIDTH,"{lang:?}: {line}");}let items=p.items(s);assert_eq!(items.row_count,8);assert_eq!(items.rows[6].row,Row::CarProbe);assert!(items.rows[6].editable);assert_eq!(p.pointer_item(FIRST_ROW+6),Some(6));}
 s.supports.probe=false;assert_eq!(p.input(Key::Activate,s),Action::Consumed);s.supports.probe=true;s.graphics.ground_preparing=true;assert_eq!(p.input(Key::Activate,s),Action::Consumed);
 s.graphics.probe_preparing=true;assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::Probe(false)),"Off cancels unpublished On");
 for lang in [Lang::Cs,Lang::En]{p.set_language(lang);for line in p.rows(s){assert!(line.chars().count()<=WIDTH,"{lang:?}: {line}");}}

}

#[test]
fn actual_population_rows_keep_source_chips_other_and_paused_host_gate(){
 use crate::persistence::graphics::{PopulationEdit,PopulationKind,POPULATION_CHIPS};
 let mut p=Panel::default();p.open();p.page=Page::Population;p.selected=0;
 let mut snapshot=snap();
 for (i,hundredths) in POPULATION_CHIPS.into_iter().enumerate(){snapshot.graphics.population.crowd_bits=Some((f64::from(hundredths)/100.).to_bits());if i<5{assert_eq!(p.input(Key::Right,snapshot),Action::Edit(Edit::Population(PopulationEdit{kind:PopulationKind::Crowd,hundredths:POPULATION_CHIPS[i+1]})));}}
 assert_eq!(p.input(Key::Right,snapshot),Action::Consumed);assert!(p.population_entry_active());
 assert!(p.population_text("0"));assert_eq!(p.input(Key::Activate,snapshot),Action::Edit(Edit::Population(PopulationEdit{kind:PopulationKind::Crowd,hundredths:0})));assert!(!p.population_entry_active());
 snapshot.graphics.population.crowd_bits=Some(0_f64.to_bits());p.input(Key::Activate,snapshot);p.population_text("1.76");assert_eq!(p.input(Key::Activate,snapshot),Action::Edit(Edit::Population(PopulationEdit{kind:PopulationKind::Crowd,hundredths:180})));
 p.input(Key::Activate,snapshot);p.population_text("100");assert_eq!(p.input(Key::Activate,snapshot),Action::Edit(Edit::Population(PopulationEdit{kind:PopulationKind::Crowd,hundredths:1000})));
 p.input(Key::Activate,snapshot);p.population_text("4");assert!(p.back());assert!(!p.population_entry_active());assert_eq!(p.page(),Page::Population);
 let blocked=Snapshot{supports:BROWSER,..snapshot};assert_eq!(p.input(Key::Activate,blocked),Action::Consumed);assert!(!p.population_entry_active());
 for lang in [Lang::En,Lang::Cs]{p.set_language(lang);assert!(p.rows(snapshot).iter().all(|l|l.chars().count()<=WIDTH));snapshot.graphics.population.crowd_bits=Some(10_f64.to_bits());assert!(snapshot.graphics.population.restart_needed());assert!(p.rows(snapshot).iter().all(|l|l.chars().count()<=WIDTH));}
}

#[test]
fn population_navigation_needs_no_sharpness_and_coexists_with_shadows(){
 let mut p=Panel::default();graphics_page(&mut p);
 let s=Snapshot{supports:Supports{crowd_density:true,traffic_density:true,..BROWSER},..snap()};
 assert!(p.items(s).rows[0].editable);
 assert_eq!(p.input(Key::Activate,s),Action::Consumed);assert_eq!(p.page(),Page::Materials);
 assert!(!p.items(s).rows[0].editable,"population must not unlock unfinished surfaces");
 select(&mut p,Row::PopulationControls);p.input(Key::Activate,s);assert_eq!(p.page(),Page::Population);
 assert!(p.items(s).rows[0].editable&&p.items(s).rows[1].editable);
 assert!(p.back());assert!(p.back());
 let held=Snapshot{supports:BROWSER,..s};assert!(!p.items(held).rows[0].editable);
 for key in [Key::Left,Key::Right,Key::Activate]{p.input(key,held);assert_eq!(p.page(),Page::Graphics);}
 let both=Snapshot{supports:Supports{shadows:true,..s.supports},..s};
 p.input(Key::Right,both);assert_eq!(p.page(),Page::Materials);assert!(p.back());
 p.input(Key::Activate,both);assert_eq!(p.page(),Page::Shadows);
}

#[test]
#[cfg(not(target_arch="wasm32"))]
fn detailed_models_follow_source_order_and_wait_for_publication() {
    for lang in [Lang::En, Lang::Cs] {
        let mut s=snap();
        s.supports.manual_quality=true;
        s.graphics.street_models=Some(0);
        let mut p=Panel::default();
        p.set_language(lang);
        graphics_page(&mut p);
        for k in [Key::Left,Key::Down,Key::Down] { p.input(k,s); }
        assert_eq!(p.selected(),Row::StreetModels);
        assert_eq!(p.input(Key::Left,s),Action::Consumed);
        for i in [1,2,3,4,5,0] {
            assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::StreetModels(i)));
            s.graphics.street_models=Some(i);
            assert!(p.rows(s).iter().all(|l|l.chars().count()<=WIDTH));
        }
        s.graphics.ground_preparing=true;
        assert_eq!(p.input(Key::Activate,s),Action::Consumed);
    }
}

#[test]
fn configured_statistics_uses_published_row_after_touch_appears(){
    let mut p=Panel::default();
    p.open();
    assert!(!p.order().contains(&Row::Statistics));
    p.expose_statistics(false);
    select(&mut p,Row::Statistics);
    assert_eq!(p.input(Key::Activate,snap()),Action::Edit(Edit::Statistics(true)));
    p.expose_statistics(true);
    p.expose_touch_drive(false);
    assert_eq!(p.selected(),Row::Statistics);
    assert!(p.rows(snap())[11].contains("Anonymous statistics"));
    p.set_language(Lang::Cs);
    assert!(p.rows(snap())[11].contains("statistiky"));
    assert_eq!(p.input(Key::Activate,snap()),Action::Edit(Edit::Statistics(false)));
}

#[test]
fn slow_offer_requires_explicit_activation() {
    let mut s=snap();
    s.graphics.choice=Choice::High;
    let mut p=Panel::default();
    p.open();
    p.offer_auto();
    assert_eq!(p.input(Key::Activate,s),Action::Consumed);
    assert_eq!(p.page(),Page::Main);
    p.offer_auto();
    p.input(Key::Down,s);
    s.supports.automatic_quality=false;
    assert_eq!(p.input(Key::Activate,s),Action::Consumed);
    s.supports.automatic_quality=true;
    assert_eq!(p.input(Key::Activate,s),Action::Edit(Edit::ManualQuality(Choice::Auto)));
    assert_eq!(p.page(),Page::Main);
}

#[test]
fn graphics_buttons_open_levels_surfaces_and_show_the_pending_choice() {
    let mut panel = Panel::default();
    graphics_page(&mut panel);
    let mut s = Snapshot {
        supports: Supports { manual_quality: true, materials: true, antialiasing: true, ..NATIVE },
        ..snap()
    };
    select(&mut panel, Row::Levels);
    assert_eq!(panel.input(Key::Activate, s), Action::Consumed);
    assert_eq!(panel.selected(), Row::ManualQuality);
    s.supports.manual_quality = false;
    assert!(panel.rows(s)[MESSAGE_ROW].contains("RESUME PLAY"));
    assert_eq!(panel.input(Key::Activate, s), Action::Consumed);
    s.supports.manual_quality = true;
    s.graphics.ground_preparing = true;
    s.graphics.applying = Some(Choice::Medium);
    assert_eq!(panel.rows(s)[FIRST_ROW], format!(" - {:<28} Medium", "Applying"));
    assert_eq!(panel.input(Key::Right, s), Action::Consumed);
    assert!(panel.back());
    s.graphics.ground_preparing = false;
    s.graphics.applying = None;
    select(&mut panel, Row::Antialiasing);
    s.graphics.samples = Some(0);
    assert_eq!(panel.input(Key::Activate, s), Action::Edit(Edit::Samples(4)));
    select(&mut panel, Row::Surfaces);
    assert_eq!(panel.input(Key::Activate, s), Action::Consumed);
    assert_eq!(panel.page(), Page::Materials);
}
