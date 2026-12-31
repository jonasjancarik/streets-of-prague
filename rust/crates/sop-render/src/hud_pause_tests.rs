use super::*;
use super::super::{HudLayout, State};

const SIZES: [(u32,u32);6] = [(360,450),(960,640),(1280,720),(1920,1080),(2560,1080),(3840,2160)];

fn screen(count:usize, rows:&[(usize,&str)]) -> Vec<String> {
    let mut lines=vec![String::new();count];
    for (i,text) in rows {lines[*i]=(*text).into();}
    lines
}
fn screens() -> Vec<(&'static str,Vec<String>)> {
    vec![
        ("game",screen(16,&[(0,"GAME PAUSED"),
            (2,"Go back to the street."),
            (4," - Resume"),(5,"   Save game"),(6,"   Load game [-]"),(7,"   Weather  Changing [>]"),
            (8,"   Difficulty  Normal [<] [>]"),(9,"   Controller vibration  On [<] [>]"),
            (10,"   Language  English [<] [>]"),(11,"   New game"),(12,"   Main menu"),(13,"   Quit to desktop"),
            (15,"UP DOWN Select - ENTER Choose - ESC Resume")])),
        ("display",screen(15,&[(0,"SETTINGS - GAME PAUSED"),(1,"Changes saved"),
            (3," - Graphics level                          Auto (High) [>]"),
            (4,"   Graphics options                        Custom [>]"),
            (5,"   View                                    Overhead [<] [>]"),
            (6,"   First-person view [>]"),
            (7,"   Minimap                                 On [<] [>]"),
            (8,"   Railway tunnels                         Off [<] [>]"),
            (9,"   Slow motion in crashes                  On [<] [>]"),
            (12,"Pick how much detail the game draws. Higher levels look better and need a faster graphics card."),
            (14,"UP DOWN Select - LEFT RIGHT Change - ENTER Choose - ESC Back")])),
        ("levels",screen(15,&[(0,"SETTINGS - GAME PAUSED | Graphics level"),(1,"In use: High"),
            (3,"   Auto                                    [ ]"),
            (4,"   Ultra [ ]"),(5,"   High                                    In use [ ]"),(6," - Medium                                  Selected [o]"),
            (7,"   Low [ ]"),(8,"   Lowest [ ]"),(9,"   Custom [-]"),(10,"   Apply Medium [!]"),
            (12,"Fewer people, softer edges and shorter views. For laptops and older cards."),
            (14,"UP DOWN Select - ENTER Choose - ESC Back")])),
        ("levels-apply",screen(15,&[(0,"Nastavení - hra pozastavena | Úroveň grafiky"),
            (3,"   Automaticky [ ]"),(4,"   Ultra [ ]"),(5,"   Vysoká                                  Používá se [ ]"),
            (6,"   Střední                                 Vybráno [o]"),(7,"   Nízká [ ]"),(8,"   Nejnižší [ ]"),(9,"   Vlastní [-]"),
            (10," - Použít úroveň Střední [!]"),
            (12,"Hra jednou připraví novou úroveň. Trvá to obvykle několik sekund a obraz mezitím zůstane stát."),
            (14,"NAHORU DOLŮ Výběr - ENTER Potvrdit - ESC Zpět")])),
        ("sound",screen(14,&[(0,"SOUND SETTINGS - GAME PAUSED"),(1,"SOUND OUTPUT READY"),(2,"1-8 OF 36 SETTINGS"),
            (3,"   SOUND                ON [<] [>]"),(4," - ENGINE               125 % [<] [>]"),(5,"   TYRES                100 % [<] [>]"),
            (6,"   CITY                   0 % [<] [>]"),(7,"   WEATHER              200 % [<] [>]"),(8,"   TRAFFIC               90 % [<] [>]"),
            (9,"   HORNS                100 % [<] [>]"),(10,"   NOISE CANCELLATION   OFF [<] [>]"),(11,"CHANGES SAVED"),
            (13,"UP DOWN Select - LEFT RIGHT Change - M Mute - ESC Back")])),
        ("stations",screen(19,&[(0,"Nastavení zvuku - hra pozastavena"),(1,"Zvukový výstup připraven"),(2,"6-13 z 36 nastavení"),
            (3,"   Doprava kolem vás    90 % [<] [>]"),(4,"   Klaksony a sirény    100 % [<] [>]"),(5,"   Potlačení hluku      Vypnutý [<] [>]"),
            (6,"   Rádio v autě         Zapnutý [<] [>]"),(7,"   Hlasitost rádia      100 % [<] [>]"),(8,"   Tramvaje             100 % [<] [>]"),
            (9,"   Výstřely, výbuchy a nárazy  100 % [<] [>]"),(10," - Stanice v novém autě  Dle posluchačů [<] [>]"),(11,"Změny uloženy"),
            (13,"NAHORU DOLŮ Výběr - VLEVO VPRAVO Změna - ESC Zpět"),
            (14,"Stanice s více denními posluchači hrají častěji"),(15,"podle údajů zveřejněných v květnu 2026. Stanice"),
            (16,"bez srovnatelných údajů mají stejnou malou"),(17,"šanci. Auta, ve kterých jste už jeli, si svou"),(18,"stanici ponechají.")])),
        ("camera",screen(10,&[(0,"FIRST PERSON CAMERA - GAME PAUSED"),(1,"ON FOOT - FIRST PERSON VIEW ONLY"),(2,"THIRD PERSON | X OVERHEAD"),
            (3," - Field of view         55 degrees [<] [>]"),(4,"   Look sensitivity     125 % [<] [>]"),(5,"   Walking camera       Use device setting [<] [>]"),
            (6,"DEVICE ALLOWS MOTION - GENTLE MOVEMENT"),(7,"CHANGES SAVED"),(9,"DPAD/LS Select and change - B Back")])),
        ("weather",screen(12,&[(0,"WEATHER"),(2,"   Changing [ ]"),(3,"   Clear [ ]"),(4," - Cloudy [o]"),(5,"   Rain [ ]"),(6,"   Thunderstorm [ ]"),
            (7,"   Mist [ ]"),(8,"   Snow [ ]"),(9,"   Live [ ]"),(10,"Saved with the game."),(11,"UP DOWN Select - ENTER Choose - ESC Back")])),
        ("controls",screen(16,&[(0,"KEYBOARD CONTROLS - ON FOOT"),(2,"W / S WALK    A / D MOVE OR TURN"),
            (3,"SHIFT RUN    SPACE JUMP / OPEN PARACHUTE"),(4,"E ENTER / EXIT / INTERACT WHEN NEARBY"),(5,"SPACE WAIT AT A STOP (HOLD)"),
            (6,"1 THIRD PERSON   2 FROM ABOVE   3 FIRST PERSON   V NEXT VIEW"),(7,"CLICK LOOK  ESC RELEASE  RIGHT DRAG TURN VIEW  WHEEL ZOOM"),(8,"C PHOTO MODE    N MAP / PICK A DESTINATION"),
            (9,"J JOBS    K ANOTHER OFFER    ENTER ANSWER PHONE"),(10,"T CALL / CANCEL TAXI    M SOUND ON / OFF"),
            (12,"F5 SAVE  ESC/P PAUSE  SHIFT P WEATHER  G QUALITY"),(13,"F10 SOUND SETTINGS    F11 FIRST-PERSON SETTINGS"),
            (15,"ALT ENTER FULLSCREEN    ESC BACK")])),
        ("controller",screen(16,&[(0,"OVLÁDÁNÍ OVLADAČEM - V AUTĚ"),(2,"LS ŘÍZENÍ    RT/LT PLYN / BRZDA"),(3,"A BRZDA    Y KLAKSON / ZVONEK"),
            (4,"X VYSTOUPIT"),(5,"LB ASISTENT    LS VOLBA SMĚRU"),(7,"RS ROZHLÍŽENÍ / PŘIBLÍŽENÍ SHORA"),(9,"DPAD VPRAVO ZAKÁZKY"),
            (11,"L3 DALŠÍ STANICE RÁDIA"),(12,"MENU PAUZA / NASTAVENÍ"),(15,"B ZPĚT")])),
        ("more",screen(16,&[(0,"MORE - GAME PAUSED"),(3," - Credits and licences               [>]"),(4,"   Feedback and news                  [>]"),
            (5,"   Privacy                            [>]"),(6,"   Game version                      v0.13.0 [>]"),
            (13,"Whose maps, models and recordings the game is made from."),(15,"UP DOWN Select - ENTER Choose - ESC Back")])),
        ("credits",screen(16,&[(0,"MORE - GAME PAUSED | Credits and licences"),(1,"Streets and places  © OpenStreetMap contributors, ODbL"),
            (2,"3D city and terrain  IPR Praha, CC BY"),(3,"Districts and heights  ČÚZK / RÚIAN"),(4,"Timetables  PID / ROPID, CC BY 4.0"),
            (5,"Parking and traffic  TSK Praha"),(6,"People  Microsoft Rocketbox and CodePawl, MIT"),(7,"Materials  Poly Haven, CC0"),
            (8,"Live weather  Open-Meteo and ČHMÚ"),(9,"Sound  Freesound authors, Chromium / Blink (BSD)"),
            (10,"   Landmarks and recordings           [>]"),(11," - All sources and licences          In your browser [>]"),
            (12,"   Sound sources                     In your browser [>]"),(13,"   Source code                       In your browser [>]"),
            (14,"Opened in your browser"),(15,"UP DOWN Select - ENTER Choose - ESC Back")])),
        ("version",screen(16,&[(0,"Více - hra pozastavena | Verze hry"),(1,"Tato hra  v0.13.0-5715-gf1c9c59ad"),(2,"Na webu  nezjištěno"),
            (4,"Kontrola nic nestahuje ani neinstaluje."),(5,"   Zkontrolovat web                   [>]"),
            (6," - Kontrolovat i během hry           Vypnuto [<] [>]"),(7,"   Hrát v prohlížeči                 V prohlížeči [>]"),
            (15,"NAHORU DOLŮ Výběr - ENTER Potvrdit - ESC Zpět")])),
        ("privacy",screen(16,&[(0,"MORE - GAME PAUSED | Privacy"),(1,"Saved games and preferences stay on your device."),(2,"Online services see your IP address. These include"),
            (7,"to settings and play events without your map location."),(12,"For questions or deletion, contact Jonáš Jančařík."),(13,"jonas@streetsofprague.com"),(15,"ESC Back")])),
        ("saves",screen(14,&[(0,"SAVED GAMES | Winter"),(1,"26 Dec 18:20 | Avanta 1.9 D"),(2,"  1 Jáchymova"),(3,"  10 000 Kč, on foot"),(4,"- 2 Malostranské náměstí"),(5,"  8 250 Kč, in a car"),
            (6,"  3 Vinohradská"),(7,"  120 Kč, on foot"),(12,"R REFRESH - E EXPORT - I IMPORT OR DROP JSON"),
            (13,"UP DOWN SELECT - ENTER LOAD - D DELETE - ESC BACK")])),
    ]
}
fn drawn(lines:&[String],w:u32,h:u32) -> (State,HudLayout) {
    let mut state=State::new();
    state.update(lines,w,h).unwrap();
    let layout=state.layout().unwrap();
    assert!(layout.pause.is_some(),"{}",lines[0]);
    (state,layout)
}

/// Pictures for a person to look at: SOP_MENU_PICTURES=folder cargo test
/// -p sop-render menu_pictures -- --ignored
#[test]
#[ignore = "writes pictures"]
fn menu_pictures() {
    let folder=std::path::PathBuf::from(std::env::var("SOP_MENU_PICTURES").expect("a folder"));
    for (name,lines) in screens() {
        for (w,h) in [(1280,720),(1920,1080),(360,450)] {
            let (state,_)=drawn(&lines,w,h);
            let mut picture=vec![[0.16_f32,0.19,0.21];(w*h) as usize];
            super::super::typeface::rasterise(state.vertices(),w,h,&mut picture);
            let bytes=picture.iter().flatten().map(|v|{
                let v=v.clamp(0.,1.);
                ((if v<=0.0031308 {v*12.92} else {1.055*v.powf(1./2.4)-0.055})*255.).round() as u8
            }).collect::<Vec<_>>();
            image::save_buffer(folder.join(format!("{name}-{w}.png")),&bytes,w,h,image::ColorType::Rgb8).unwrap();
        }
    }
}

#[test]
fn every_row_stays_inside_the_panel_and_rows_do_not_overlap() {
    for (name,lines) in screens() {
        for (w,h) in SIZES {
            let (state,layout)=drawn(&lines,w,h);
            let panel=layout.pause.unwrap();
            let [l,t,r,b]=panel.bounds().map(f64::from);
            assert!(l>=0. && t>=0. && r<=f64::from(w) && b<=f64::from(h));
            let mut items:Vec<[f64;4]>=(0..lines.len()).filter(|&i|panel.button(i)).map(|i|panel.row(i)).collect();
            items.sort_by(|a,b|a[1].total_cmp(&b[1]));
            for pair in items.windows(2) {assert!(pair[0][3]<=pair[1][1],"{name} {w}x{h}");}
            for i in 0..lines.len() {
                let [x,y,e,z]=panel.row(i);
                assert!(x>=l && y>=t && e<=r && z<=b,"{name} row {i} at {w}x{h}");
            }
            // The full-screen shade is the first quad. Everything else is ours.
            // The window clips the wedge at its bottom edge.
            for v in &state.vertices()[6..] {
                let x=(f64::from(v.position[0])+1.)*0.5*f64::from(w);
                let y=(1.-f64::from(v.position[1]))*0.5*f64::from(h);
                let slack=8.*panel.scale();
                assert!(x>=l-1. && x<=r+slack && y>=t-1. && y<=b+slack,"{name} at {w}x{h}: {x} {y}");
            }
        }
    }
}

#[test]
fn a_click_on_any_part_of_a_row_reaches_that_row() {
    for (name,lines) in screens() {
        for (w,h) in SIZES {
            let (_,layout)=drawn(&lines,w,h);
            let panel=layout.pause.unwrap();
            for i in (0..lines.len()).filter(|&i|panel.button(i) && !lines[i].is_empty()) {
                let [l,t,r,b]=layout.row_rect(i).unwrap();
                for x in [l+1.,(l+r)*0.5,r-1.] {
                    assert_eq!(layout.cell_at(x,(t+b)*0.5).unwrap().0,i,"{name} {w}x{h}");
                }
            }
        }
    }
}

#[test]
fn footer_clicks_find_the_key_that_is_drawn_there() {
    let line="UP DOWN Select - LEFT RIGHT Change - ENTER Choose - ESC Back";
    let lines=screen(15,&[(0,"SETTINGS - GAME PAUSED"),(14,line)]);
    for (w,h) in SIZES {
        let (_,layout)=drawn(&lines,w,h);
        for word in ["UP","DOWN","LEFT","RIGHT","ENTER","ESC"] {
            let at=line.find(word).unwrap();
            let [l,t,r,b]=layout.span_rect(14,at,at+word.len()).unwrap();
            let (row,column)=layout.cell_at((l+r)*0.5,(t+b)*0.5).unwrap();
            assert_eq!(row,14);
            assert!((at..at+word.len()).contains(&column),"{word} at {w}x{h}");
        }
    }
}

#[test]
fn arrows_tabs_close_and_back_have_their_own_places() {
    for (name,lines) in screens() {
        for (w,h) in SIZES {
            let (_,layout)=drawn(&lines,w,h);
            let panel=layout.pause.unwrap();
            for (i,(label,font,rect)) in panel.tabs().into_iter().enumerate() {
                let [l,t,r,b]=panel.physical(rect);
                assert!(f64::from(font.width(label))*panel.scale()<=r-l,"{label} {w}x{h}");
                assert!(r<=f64::from(panel.bounds()[2]));
                assert_eq!(layout.settings_tab_at((l+r)*0.5,(t+b)*0.5),Some(i));
                assert!(!layout.settings_close_hit((l+r)*0.5,(t+b)*0.5));
            }
            let [l,t,r,b]=panel.physical(panel.close());
            assert!(layout.settings_close_hit((l+r)*0.5,(t+b)*0.5));
            assert_eq!(layout.settings_tab_at((l+r)*0.5,(t+b)*0.5),None);
            let [l,t,r,b]=panel.physical(panel.back());
            assert_eq!(layout.menu_back_hit((l+r)*0.5,(t+b)*0.5),panel.sub,"{name}");
            for (i,text) in lines.iter().enumerate() {
                let Some([before,after])=layout.menu_arrows(i,text) else {continue};
                let middle=|r:[f64;4]|((r[0]+r[2])*0.5,(r[1]+r[3])*0.5);
                let ((ax,ay),(bx,by))=(middle(before),middle(after));
                assert_eq!(layout.menu_step(i,text,ax,ay),Some(-1));
                assert_eq!(layout.menu_step(i,text,bx,by),Some(1));
                assert_eq!(layout.menu_step(i,text,(ax+bx)*0.5,ay),None);
                if let Some(track)=layout.mixer_track(i,true) {
                    assert!(before[2]<track[0] && track[0]+30.<track[2] && track[2]<after[0]);
                }
            }
        }
    }
}

#[test]
fn a_switch_has_no_arrows_and_a_choice_does() {
    let (_,layout)=drawn(&screens()[1].1,1920,1080);
    assert!(layout.menu_arrows(7,"   Minimap                     On [<] [>]").is_none());
    assert!(layout.menu_arrows(5,"   View                        Overhead [<] [>]").is_some());
    assert!(layout.menu_arrows(3,"   Graphics level              High [>]").is_none());
}

#[test]
fn marks_round_trip() {
    for mark in [Mark::None,Mark::Adjust,Mark::Open,Mark::Disabled,Mark::Radio(true),Mark::Radio(false),Mark::Action] {
        let line=format!(" - Volba  Hodnota{}",mark.suffix());
        assert_eq!(split_mark(&line),(" - Volba  Hodnota",mark));
    }
}

#[test]
fn capitals_become_sentences_without_moving_characters() {
    for (source,shown) in [
        ("COULD NOT SAVE THE GAME","Could not save the game"),
        ("SURE - ENTER AGAIN TO LOAD","Sure - ENTER Again to load"),
        ("KLIK POHLED  ESC UVOLNIT","KLIK Pohled  ESC Uvolnit"),
        ("Changes saved","Changes saved"),
        ("F10 SOUND","F10 Sound"),
    ] {
        let out=Sentence::new(source);
        assert_eq!(out.shown().iter().collect::<String>(),shown);
        assert_eq!(out.n,source.chars().count());
    }
}
