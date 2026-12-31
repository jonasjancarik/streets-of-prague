//! Retained hint adaptation; never rewrite names, story text or saved data.
#[derive(Default)]
pub struct Hints {
    source: Vec<String>,
    mapped: Vec<String>,
    context: Context,
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Context {
    Gameplay(usize),
    Panel(usize),
    #[default]
    Dialogue,
    TouchDialogue,
    Transit { tram: bool, driving: bool, riding: bool },
    Job,
}

// Match controls only on known HUD rows. Route, destination and stop names
// are arbitrary text even when they look exactly like a keyboard prompt.
fn transit_hint(tram: bool, driving: bool, riding: bool, i: usize, s: &str, out: &mut String) {
    if driving {
        let start=if tram {9} else {4};
        if i>=start {
            return mission_hint(Context::Job,i-start,s,out);
        }
    }
    if !tram && !driving && !riding && i==2 && let Some(rest)=s.strip_prefix("PGUP/PGDN ") {
        out.clear();
        out.push_str("R3 ");
        out.push_str(rest);
        return;
    }
    if !driving && !riding && i == (if tram { 2 } else { 1 })
        && (s.starts_with("E GET ON THE ") || s.starts_with("E NASTOUPIT DO LINKY ")) {
        out.clear();
        out.push('X');
        out.push_str(&s[1..]);
        return;
    }
    if riding && !driving {
        // Replace only the authored prefix. The stop may itself be named E or F.
        if i==2 && (s.starts_with("E GET OFF ") || s.starts_with("E VYSTOUPIT "))
            || i==(if tram{1}else{9}) && s.starts_with("F ") {
            out.clear();
            out.push_str(if i==2 {"X"}else{"RB"});
            out.extend(s[1..].chars().take(64-out.len()));
            return;
        }
    }
    let text=match (tram,driving,riding,i,s) {
        (true,true,_,3,"X OPEN DOORS   E HAND OVER")=>"R3 OPEN DOORS   X HAND OVER",
        (true,true,_,3,"X OTEVŘÍT DVEŘE   E PŘEDAT")=>"R3 OTEVŘÍT DVEŘE   X PŘEDAT",
        (true,true,_,3,"W DEPART   X REOPEN   E HAND OVER")=>"RT DEPART   R3 REOPEN   X HAND OVER",
        (true,true,_,3,"W ODJET   X OTEVŘÍT   E PŘEDAT")=>"RT ODJET   R3 OTEVŘÍT   X PŘEDAT",
        (true,true,_,3,"X CLOSE DOORS")=>"R3 CLOSE DOORS",
        (true,true,_,3,"X ZAVŘÍT DVEŘE")=>"R3 ZAVŘÍT DVEŘE",
        (true,true,_,3,"W POWER   S BRAKE   Q BELL")=>"RT POWER   LT BRAKE   Y BELL",
        (true,true,_,3,"W TAH   S BRZDA   Q ZVONEK")=>"RT TAH   LT BRZDA   Y ZVONEK",
        (true,true,_,3,"TERMINUS    E HAND OVER")=>"TERMINUS    X HAND OVER",
        (true,true,_,3,"KONEČNÁ    E PŘEDAT VŮZ")=>"KONEČNÁ    X PŘEDAT VŮZ",
        (true,true,_,1,"DRIVING   W ACCELERATE / S BRAKE / SPACE HARD BRAKE")=>"RT ACCELERATE   LT BRAKE   A HARD BRAKE",
        (true,true,_,1,"ŘÍZENÍ   W ZRYCHLIT / S BRZDIT / MEZERNÍK NAPLNO")=>"RT ZRYCHLIT   LT BRZDIT   A PRUDCE BRZDIT",
        (true,true,_,2,"A / D TURN   X DOORS   Q BELL   E GET OFF")=>"LS TURN   R3 DOORS   Y BELL   X GET OFF",
        (true,true,_,2,"A / D SMĚR   X DVEŘE   Q ZVONEK   E VYSTOUPIT")=>"LS SMĚR   R3 DVEŘE   Y ZVONEK   X VYSTOUPIT",
        (false,true,_,1,"E GET OUT  X PASSENGER DOORS")=>"X GET OUT   R3 PASSENGER DOORS",
        (false,true,_,1,"E VYSTOUPIT  X DVEŘE")=>"X VYSTOUPIT   R3 DVEŘE",
        (true,false,false,2,"HOLD SPACE TO WAIT FOR A TRAM")=>"HOLD A TO WAIT FOR A TRAM",
        (false,false,false,1,"HOLD SPACE TO WAIT FOR A BUS")=>"HOLD A TO WAIT FOR A BUS",
        (true,false,false,2,"PODRŽENÍM MEZERNÍKU POČKÁŠ NA TRAMVAJ")=>"PODRŽENÍM A POČKÁŠ NA TRAMVAJ",
        (false,false,false,1,"PODRŽENÍM MEZERNÍKU POČKÁŠ NA AUTOBUS")=>"PODRŽENÍM A POČKÁŠ NA AUTOBUS",
        (true,false,true,1,"W / S DESTINATION   SHIFT SPEED UP WORLD   F TAKE OVER") |
        (false,false,true,9,"W/S DESTINATION  SHIFT SPEED UP  F DRIVER SEAT")=>"DPAD UP/DOWN STOP   LB SPEED UP   RB TAKE OVER",
        (true,false,true,1,"W / S CÍL   SHIFT ZRYCHLIT SVĚT   F PŘEVZÍT") |
        (false,false,true,9,"W/S CÍL  SHIFT ZRYCHLIT  F ZA VOLANT")=>"DPAD NAHORU/DOLŮ CÍL   LB ZRYCHLIT   RB PŘEVZÍT",
        (false,false,true,9,"EXIT AT NEXT STOP   W/S STOP  SHIFT SPEED UP  F TAKE OVER")=>
            "EXIT AT NEXT STOP   DPAD STOP  LB SPEED UP  RB TAKE OVER",
        (false,false,true,9,"VÝSTUP NA PŘÍŠTÍ   W/S CÍL  SHIFT ZRYCHLIT  F ZA VOLANT")=>
            "VÝSTUP NA PŘÍŠTÍ   DPAD CÍL  LB ZRYCHLIT  RB ZA VOLANT",
        (_,false,true,2,"E GET OFF")=>"X GET OFF",
        (_,false,true,2,"E VYSTOUPIT")=>"X VYSTOUPIT",
        (_,false,true,2,"E REQUEST NEXT STOP")=>"X REQUEST NEXT STOP",
        (_,false,true,2,"E POŽÁDAT O ZASTAVENÍ"|"E PŘÍŠTÍ ZASTÁVKA")=>"X PŘÍŠTÍ ZASTÁVKA",
        _=>s,
    };
    out.clear();
    out.push_str(text);
}

fn mission_hint(context: Context, index: usize, source: &str, out: &mut String) {
    out.clear();
    // X sends E and D-pad right sends J. K has no standard pad binding.
    // Copy the rest literally, even if a place name resembles a key.
    let binding = match (context, index) {
        (Context::TouchDialogue, 13) => return out.push_str(match source {
            "E  Next" => "Tap for more",
            "E  Continue" => "Tap to continue",
            "E  Dál" | "E  Pokračovat" => "Klepnutím pokračuj",
            _ => source,
        }),
        (Context::Dialogue, 13) | (Context::Job, 6) => ("E ", "X "),
        (Context::Job, 0 | 7) => ("J ", "DPAD> "),
        _ => return out.push_str(source),
    };
    if let Some(rest) = source.strip_prefix(binding.0) {
        out.push_str(binding.1);
        out.push_str(rest);
    } else {
        out.push_str(source);
    }
}
// These panels have fixed control labels, unlike gameplay hints. In Czech,
// "S" in "VOLBA SE UKLÁDÁ S HROU" is a preposition, never the brake key.
/// The pause menu's own footer. The stick selects and changes, so the arrow
/// keys become one hint, and the shoulder buttons that change tabs join it.
fn menu_footer(source: &str, out: &mut String) -> bool {
    let cs = source.starts_with("NAHORU DOLŮ ") || source.starts_with("VLEVO VPRAVO ");
    if !cs && !source.starts_with("UP DOWN ") && !source.starts_with("LEFT RIGHT ") { return false; }
    let rest = if let Some(rest) = source.strip_prefix(if cs { "NAHORU DOLŮ Výběr - VLEVO VPRAVO Změna" } else { "UP DOWN Select - LEFT RIGHT Change" }) {
        out.push_str(if cs { "DPAD/LS Výběr a změna" } else { "DPAD/LS Select and change" });
        rest
    } else {
        let keys = [["UP DOWN ", "LEFT RIGHT "], ["NAHORU DOLŮ ", "VLEVO VPRAVO "]][usize::from(cs)];
        let Some(rest) = keys.iter().find_map(|k| source.strip_prefix(k)) else { return false };
        // Older capital footers keep their own table.
        if !rest.chars().any(char::is_lowercase) { return false; }
        out.push_str("DPAD/LS ");
        rest
    };
    for word in rest.split_inclusive(' ') {
        match word.trim_end() {
            "ENTER" => out.push('A'),
            "ESC" => out.push('B'),
            word => out.push_str(word),
        }
        if word.ends_with(' ') { out.push(' '); }
    }
    if ["ESC Back", "ESC Resume", "ESC Zpět", "ESC Pokračovat"].iter().any(|end| source.ends_with(end)) {
        out.push_str(if cs { " - LB RB Záložky" } else { " - LB RB Tabs" });
    }
    true
}
fn panel_hint(source: &str, out: &mut String) {
    out.clear();
    if menu_footer(source, out) { return; }
    let text = match source {
        "UP DOWN SELECT - LEFT RIGHT CHANGE" => "DPAD/LS UP DOWN SELECT - LEFT RIGHT CHANGE",
        "NAHORU DOLŮ VÝBĚR - VLEVO VPRAVO ZMĚNA" => {
            "DPAD/LS NAHORU DOLŮ VÝBĚR - VLEVO VPRAVO ZMĚNA"
        }
        "UP DOWN SELECT - ENTER CHOOSE" => "DPAD/LS SELECT - A CHOOSE",
        "ŠIPKY VÝBĚR - ENTER ZVOLIT" => "DPAD/LS VÝBĚR - A ZVOLIT",
        "Enter importovat - Esc zrušit" => "A importovat - B zrušit",
        "Esc zrušit" => "B zrušit",
        "Enter nebo Esc zpět" => "A nebo B zpět",
        _ => source,
    };
    for (i, word) in text.split(' ').enumerate() {
        if i != 0 {
            out.push(' ');
        }
        out.push_str(match word {
            "ENTER" | "Enter" => "A",
            "ESC" | "Esc" => "B",
            "F11" if text.ends_with(" F11") => "A",
            _ => word,
        });
    }
}
fn control_row(row: &str) -> bool {
    [
        "WASD ", "W/S ", "A/D ", "E ", "J ", "Q ", "P ", "M ", "UP DOWN ", "ARROWS ", "ENTER ",
        "ESC ", "SHIFT ",
    ]
    .iter()
    .any(|prefix| row.starts_with(prefix))
        || row.contains(" - ENTER ")
}
fn label(token: &str) -> &str {
    match token {
        "WASD" => "LS",
        "W" => "RT",
        "S" => "LT",
        "E" => "X",
        "SPACE" | "Space" | "ENTER" => "A",
        "SHIFT" | "Shift" => "LB",
        "Q" => "Y",
        "F" => "RB",
        "X" => "R3",
        "T" => "VIEW",
        "J" => "DPAD>",
        "R" => "L3",
        "P" => "MENU",
        "ESC" | "Esc" => "B",
        "ARROWS" => "DPAD/LS",
        _ => token,
    }
}
fn adapt(source: &str, out: &mut String) {
    out.clear();
    if !control_row(source) {
        out.push_str(source);
        return;
    }
    // Native keyboard R resets on foot; Source pad L3 only changes radio.
    let source = source
        .strip_suffix("   R RESET")
        .or_else(|| source.strip_suffix("   R OBNOVIT"))
        .unwrap_or(source);
    let source = source.replace("A/D", "LS");
    let enter_key = source.starts_with("ENTER ")
        || source.starts_with("ARROWS ")
        || source.starts_with("UP DOWN ")
        || source.contains(" - ENTER ");
    let mut at = 0;
    for (i, c) in source.char_indices() {
        if !c.is_alphanumeric() {
            if at < i {
                let word = &source[at..i];
                out.push_str(if word == "ENTER" && !enter_key {
                    word
                } else {
                    label(word)
                });
            }
            out.push(c);
            at = i + c.len_utf8();
        }
    }
    if at < source.len() {
        let word = &source[at..];
        out.push_str(if word == "ENTER" && !enter_key {
            word
        } else {
            label(word)
        });
    }
}
impl Hints {
    /// Dynamic help pages mix shortcuts with authored text and live URLs.
    /// Use the panel's own strings and reuse the existing hint buffers.
    pub fn controls_card<const N: usize>(&mut self, lines: [&str; N]) -> &[String] {
        self.source.clear();
        self.mapped.resize_with(N, String::new);
        for (row, text) in self.mapped.iter_mut().zip(lines) {
            if row != text {
                row.clear();
                row.push_str(text);
            }
        }
        &self.mapped
    }
    pub fn rows<'a>(&'a mut self, source: &'a [String], using: bool, first: usize) -> &'a [String] {
        self.render(source, using, Context::Gameplay(first))
    }
    pub fn dialogue<'a>(&'a mut self, source: &'a [String; 14], using: bool, touch: bool) -> &'a [String] {
        self.render(source, using || touch, if touch { Context::TouchDialogue } else { Context::Dialogue })
    }
    pub fn job<'a>(&'a mut self, source: &'a [String; 8], using: bool) -> &'a [String] {
        self.render(source, using, Context::Job)
    }
    /// Only control rows may change. In particular import previews can
    /// contain arbitrary place names and must not go through the key mapper.
    pub fn panel<'a>(
        &'a mut self,
        source: &'a [String],
        using: bool,
        first: usize,
    ) -> &'a [String] {
        self.render(source, using, Context::Panel(first))
    }
    pub fn transit<'a>(&'a mut self, source:&'a [String], using:bool, tram:bool, driving:bool, riding:bool)->&'a [String] {
        self.render(source,using,Context::Transit{tram,driving,riding})
    }
    fn render<'a>(
        &'a mut self,
        source: &'a [String],
        using: bool,
        context: Context,
    ) -> &'a [String] {
        if !using || source.len() > 32 || source.iter().any(|s| s.len() > 512) {
            return source;
        }
        if self.mapped.len() != source.len() || self.source != source || self.context != context {
            self.context = context;
            self.source.resize_with(source.len(), String::new);
            self.mapped.resize_with(source.len(), String::new);
            for (index, ((stored, mapped), source)) in self
                .source
                .iter_mut()
                .zip(&mut self.mapped)
                .zip(source)
                .enumerate()
            {
                stored.clear();
                stored.push_str(source);
                match context {
                    Context::Panel(first) if index >= first => panel_hint(source, mapped),
                    Context::Panel(_) => mapped.clone_from(source),
                    Context::Gameplay(first) if index < first => mapped.clone_from(source),
                    Context::Gameplay(_) => match source.as_str() {
                        "L ČEŠTINA  N NEWSLETTER  G GITHUB" => "Y ČEŠTINA  LB NEWSLETTER  RB GITHUB".clone_into(mapped),
                        "L ČEŠTINA  N NEWSLETTER  G GITHUB  B WEB" => "Y ČEŠTINA  LB NEWSLETTER  RB GITHUB  X WEB".clone_into(mapped),
                        "L ENGLISH  N NOVINKY  G GITHUB" => "Y ENGLISH  LB NOVINKY  RB GITHUB".clone_into(mapped),
                        "L ENGLISH  N NOVINKY  G GITHUB  B WEB" => "Y ENGLISH  LB NOVINKY  RB GITHUB  X WEB".clone_into(mapped),
                        "L ČEŠTINA" => "Y ČEŠTINA".clone_into(mapped),
                        "L ENGLISH" => "Y ENGLISH".clone_into(mapped),
                        "NAHORU DOLŮ VÝBĚR - ENTER POTVRDIT" => "DPAD/LS VÝBĚR - A POTVRDIT".clone_into(mapped),
                        "UP DOWN SELECT - LEFT RIGHT CHANGE" | "NAHORU DOLŮ VÝBĚR - VLEVO VPRAVO ZMĚNA"
                        | "UP DOWN SELECT - ENTER CHOOSE" => panel_hint(source, mapped),
                        _ => adapt(source, mapped),
                    },
                    Context::Transit{tram,driving,riding} => transit_hint(tram,driving,riding,index,source,mapped),
                    Context::Dialogue | Context::TouchDialogue | Context::Job => mission_hint(context, index, source, mapped),
                }
            }
        }
        &self.mapped
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn touch_dialogue_localizes_only_the_live_footer_and_releases_to_pad() {
        let mut h = Hints::default();
        for (src, tap) in [("E  Next","Tap for more"), ("E  Continue","Tap to continue"),
            ("E  Dál","Klepnutím pokračuj"), ("E  Pokračovat","Klepnutím pokračuj")] {
            let lines = std::array::from_fn(|_| src.to_string());
            let shown = h.dialogue(&lines, false, true);
            assert_eq!(shown[..13],lines[..13]);
            assert_eq!(shown[13],tap);
            assert_eq!(h.dialogue(&lines,true,false)[13],src.replacen('E',"X",1));
            assert_eq!(h.dialogue(&lines,false,false),lines);
        }
    }
    #[test]
    fn start_controls_do_not_translate_saved_places_or_map_picks() {
        let mut hints = Hints::default();
        for (src, dest, action) in [
            ("L ČEŠTINA", "Y ČEŠTINA", "UP DOWN SELECT - ENTER CHOOSE"),
            ("L ENGLISH", "Y ENGLISH", "NAHORU DOLŮ VÝBĚR - ENTER POTVRDIT"),
        ] {
            let input = ["E ENTER VEHICLE", src, action, src].map(String::from);
            let rows = hints.rows(&input, true, 2);
            assert_eq!(rows[..2], input[..2]);
            assert_eq!(rows[3], dest);
            assert!(rows[2].starts_with("DPAD/LS ") && rows[2].contains(" - A "));
            assert_eq!(hints.rows(&input, true, 1)[1], dest);
            assert_eq!(hints.rows(&input, false, 1), input);
        }
        let map = ["", "ENTER PARK", "", "", "", "ENTER START HERE - ESC CLOSE THE MAP"].map(String::from);
        let rows = hints.panel(&map, true, 5);
        assert_eq!(rows[1], "ENTER PARK");
        assert_eq!(rows[5], "A START HERE - B CLOSE THE MAP");
    }
    #[test]
    fn menu_footers_name_controller_buttons_and_tabs() {
        let mut hints = Hints::default();
        for (keys, pad) in [
            ("UP DOWN Select - LEFT RIGHT Change - ESC Back", "DPAD/LS Select and change - B Back - LB RB Tabs"),
            ("UP DOWN Select - ENTER Choose - ESC Resume", "DPAD/LS Select - A Choose - B Resume - LB RB Tabs"),
            ("LEFT RIGHT Change - ENTER Apply - ESC Back", "DPAD/LS Change - A Apply - B Back - LB RB Tabs"),
            ("UP DOWN Change - ENTER Apply - ESC Cancel", "DPAD/LS Change - A Apply - B Cancel"),
            ("NAHORU DOLŮ Výběr - VLEVO VPRAVO Změna - ESC Zpět", "DPAD/LS Výběr a změna - B Zpět - LB RB Záložky"),
            ("NAHORU DOLŮ Výběr - ENTER Potvrdit - ESC Pokračovat", "DPAD/LS Výběr - A Potvrdit - B Pokračovat - LB RB Záložky"),
            ("ESC Cancel", "B Cancel"),
            ("Press Enter again to start over.", "Press A again to start over."),
        ] {
            let input = ["ENTER PARK", keys].map(String::from);
            assert_eq!(hints.panel(&input, true, 1), ["ENTER PARK", pad]);
            assert_eq!(hints.panel(&input, false, 1), input);
        }
    }

    #[test]
    fn platform_pages_leave_the_actual_stop_name_intact() {
        let mut out=String::new();
        transit_hint(false,false,false,2,"PGUP/PGDN 1/3  BUSES FROM PGUP/PGDN",&mut out);
        assert_eq!(out,"R3 1/3  BUSES FROM PGUP/PGDN");
    }
    #[test]
    fn line9_pad_hints_follow_the_door_phase_but_never_rename_the_stop(){
        let mut h=Hints::default();
        for (in_cab,expected) in [
            ("X OPEN DOORS   E HAND OVER","R3 OPEN DOORS   X HAND OVER"),
            ("W TAH   S BRZDA   Q ZVONEK","RT TAH   LT BRZDA   Y ZVONEK"),
            ("X ZAVŘÍT DVEŘE","R3 ZAVŘÍT DVEŘE"),
            ("W DEPART   X REOPEN   E HAND OVER","RT DEPART   R3 REOPEN   X HAND OVER"),
            ("W ODJET   X OTEVŘÍT   E PŘEDAT","RT ODJET   R3 OTEVŘÍT   X PŘEDAT"),
            ("TERMINUS    E HAND OVER","TERMINUS    X HAND OVER"),
            ("KONEČNÁ    E PŘEDAT VŮZ","KONEČNÁ    X PŘEDAT VŮZ"),
        ]{
            let rows=["9","38/38","09:00   Spojovací B",in_cab,"38"].map(String::from);
            let pad=h.transit(&rows,true,true,true,true);
            assert_eq!(pad[2],rows[2]);
            assert_eq!(pad[3],expected);
            assert_eq!(h.transit(&rows,false,true,true,true),rows);
        }
    }

    #[test]
    fn transit_controls_follow_the_current_seat_and_preserve_destination_text() {
        let mut h=Hints::default();
        for tram in [true,false] {
            for cs in [true,false] {
                let mut lines=vec![String::new();if tram {17}else{12}];
                let wait=if tram {2}else{1};
                lines[wait]=match (tram,cs) {
                    (true,false)=>"HOLD SPACE TO WAIT FOR A TRAM",
                    (true,true)=>"PODRŽENÍM MEZERNÍKU POČKÁŠ NA TRAMVAJ",
                    (false,true)=>"PODRŽENÍM MEZERNÍKU POČKÁŠ NA AUTOBUS",
                    (false,false)=>"HOLD SPACE TO WAIT FOR A BUS",
                }.into();
                let shown=h.transit(&lines,true,tram,false,false);
                assert!(shown[wait].contains(" A ") && !shown[wait].contains(" X "));
                assert_eq!(h.transit(&lines,false,tram,false,false),lines);
                assert_eq!(h.transit(&lines,true,tram,false,true),lines);
                lines[wait]=if cs {"E NASTOUPIT DO LINKY 9 SMĚR Spojovací"} else {"E GET ON THE 9 TO Spojovací"}.into();
                lines[3]=lines[wait].clone();
                let shown=h.transit(&lines,true,tram,false,false);
                assert_eq!(shown[wait],format!("X{}",&lines[wait][1..]));
                assert_eq!(shown[3],lines[3]);
                let pick=if tram {1}else{9};
                lines[pick]=match (tram,cs) {
                    (true,false)=>"W / S DESTINATION   SHIFT SPEED UP WORLD   F TAKE OVER",
                    (true,true)=>"W / S CÍL   SHIFT ZRYCHLIT SVĚT   F PŘEVZÍT",
                    (false,false)=>"W/S DESTINATION  SHIFT SPEED UP  F DRIVER SEAT",
                    (false,true)=>"W/S CÍL  SHIFT ZRYCHLIT  F ZA VOLANT",
                }.into();
                lines[2]=if cs {"E VYSTOUPIT"}else{"E GET OFF"}.into();
                lines[3]=lines[2].clone();
                let shown=h.transit(&lines,true,tram,false,true);
                assert!(shown[pick].starts_with("DPAD ") && shown[pick].contains(" LB ") && shown[pick].contains(" RB "));
                assert!(shown[2].starts_with("X "));
                assert_eq!(shown[3],lines[3]);
                lines[2] = match (tram, cs) {
                    (true, true) => "E POŽÁDAT O ZASTAVENÍ",
                    (false, true) => "E PŘÍŠTÍ ZASTÁVKA",
                    (_, false) => "E REQUEST NEXT STOP",
                }.into();
                lines[3] = lines[2].clone();
                let shown = h.transit(&lines, true, tram, false, true);
                assert_eq!(shown[2], if cs { "X PŘÍŠTÍ ZASTÁVKA" } else { "X REQUEST NEXT STOP" });
                assert_eq!(shown[3], lines[3]);
                lines[2]=if cs {"E VYSTOUPIT   ZASTÁVKA E F"}else{"E GET OFF   AT E F"}.into();
                lines[pick]=if cs {"F PŘEVZÍT ŘÍZENÍ   JEDEŠ NA ZASTÁVKU F E"}else{"F TAKE OVER   RIDING TO F E"}.into();
                let shown=h.transit(&lines,true,tram,false,true);
                assert_eq!(shown[2],format!("X{}",&lines[2][1..]));
                assert_eq!(shown[pick],format!("RB{}",&lines[pick][1..]));
                assert_eq!(shown[3],lines[3]);
                let cab=if tram {2}else{1};
                lines[cab]=match (tram,cs) {
                    (true,false)=>"A / D TURN   X DOORS   Q BELL   E GET OFF",
                    (true,true)=>"A / D SMĚR   X DVEŘE   Q ZVONEK   E VYSTOUPIT",
                    (false,false)=>"E GET OUT  X PASSENGER DOORS",
                    (false,true)=>"E VYSTOUPIT  X DVEŘE",
                }.into();
                let job=if tram {9}else{4};
                lines[job]="J JOB".into();
                lines[job+1]="J Náměstí".into();
                let shown=h.transit(&lines,true,tram,true,false);
                assert!(shown[cab].contains("R3 ") && shown[cab].contains("X "));
                assert_eq!(shown[job],"DPAD> JOB");
                assert_eq!(shown[job+1],lines[job+1]);
                assert!(shown.iter().all(|l|l.chars().count()<=64));
                let ptr=shown[cab].as_ptr();
                assert_eq!(h.transit(&lines,true,tram,true,false)[cab].as_ptr(),ptr);
            }
        }
    }
    #[test]
    fn mission_prompts_preserve_names_wrapped_text_and_unbound_keys() {
        let mut h = Hints::default();
        let mut lines = std::array::from_fn(|_| "E  S AT J".to_owned());
        lines[0] = "J Novák".into();
        for footer in ["Next", "Continue", "Dál", "Pokračovat"] {
            lines[13] = format!("E  {footer}");
            let shown = h.dialogue(&lines, true, false);
            assert_eq!(shown[..13], lines[..13]);
            assert_eq!(shown[13], format!("X  {footer}"));
            assert_eq!(h.dialogue(&lines, false, false), lines);
        }
        let mut job = std::array::from_fn(|_| "E  S AT J".to_owned());
        job[0] = "J  hledat práci".into();
        job[6] = "E  Převzít zásilku".into();
        job[7] = "J take the job - K another one - 9 s".into();
        let shown = h.job(&job, true);
        assert_eq!(shown[0], "DPAD>  hledat práci");
        assert_eq!(shown[1..6], job[1..6]);
        assert_eq!(shown[6], "X  Převzít zásilku");
        assert_eq!(shown[7], "DPAD> take the job - K another one - 9 s");
        let ptr = shown[7].as_ptr();
        assert_eq!(h.job(&job, true)[7].as_ptr(), ptr);
        assert_eq!(h.job(&job, false), job);
        assert_ne!(h.rows(&job, true, 0)[2], job[2]);
        assert_eq!(h.job(&job, true)[2], job[2]);
    }
    #[test]
    fn localized_panel_controls_preserve_text_and_switch_cached_context() {
        let rows = vec![
            "E ENTER VEHICLE".into(),
            "ESC ZPĚT - VOLBA SE UKLÁDÁ S HROU".into(),
            "Enter importovat - Esc zrušit".into(),
            "   Ovládání z první osoby    F11".into(),
            "LEFT LEVELS - ENTER SHADOWS - RIGHT SURFACES".into(),
        ];
        let mut h = Hints::default();
        assert_eq!(h.rows(&rows, true, 0)[0], "X ENTER VEHICLE");
        let panel = h.panel(&rows, true, 1);
        assert_eq!(panel[0], rows[0]);
        assert_eq!(panel[1], "B ZPĚT - VOLBA SE UKLÁDÁ S HROU");
        assert_eq!(panel[2], "A importovat - B zrušit");
        assert_eq!(panel[3], "   Ovládání z první osoby    A");
        assert_eq!(panel[4], "LEFT LEVELS - A SHADOWS - RIGHT SURFACES");
        let ptr = panel[1].as_ptr();
        assert_eq!(h.panel(&rows, true, 1)[1].as_ptr(), ptr);
        assert_eq!(h.panel(&rows, true, 2)[1], rows[1]);
        assert_eq!(h.panel(&rows, false, 1), rows);
        assert_eq!(h.rows(&rows, true, 0)[0], "X ENTER VEHICLE");
    }
    #[test]
    fn hints_keep_actual_names_story_and_retain_unchanged_storage() {
        let rows = vec![
            "E  take parcel".into(),
            "MEET S AT E".into(),
            "J  give up".into(),
            "ARROWS SELECT - ENTER OPEN - ESC BACK".into(),
        ];
        let mut h = Hints::default();
        let mapped = h.rows(&rows, true, 0);
        assert_eq!(mapped[0], "X  take parcel");
        assert_eq!(mapped[1], rows[1]);
        assert_eq!(mapped[2], "DPAD>  give up");
        assert_eq!(mapped[3], "DPAD/LS SELECT - A OPEN - B BACK");
        let pointer = mapped[0].as_ptr();
        assert_eq!(h.rows(&rows, true, 0)[0].as_ptr(), pointer);
        assert_eq!(h.rows(&rows, false, 0), rows);
        let mut out = String::new();
        adapt("E ENTER VEHICLE   P PAUSE   R RESET", &mut out);
        assert_eq!(out, "X ENTER VEHICLE   MENU PAUSE");
        adapt("E NASTOUPIT   P PAUZA   R OBNOVIT", &mut out);
        assert_eq!(out, "X NASTOUPIT   MENU PAUZA");
        adapt("WASD CHŮZE   SHIFT BĚH   SPACE SKOK", &mut out);
        assert_eq!(out, "LS CHŮZE   LB BĚH   A SKOK");
    }
}
