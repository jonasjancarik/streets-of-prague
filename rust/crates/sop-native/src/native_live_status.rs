//! Source #money, #wanted, #district, #act and #offer live regions.
use sop_app::persistence::preferences::Lang;


// Borrow the exact submitted text. A weather or police notice can occupy
// an unused slot in a directions card. The link mask excludes those slots.
#[derive(Clone, Copy)]
pub(super) struct Directions<'a> {
    pub head: &'a str,
    pub onto: &'a str,
    pub destination: &'a str,
    pub turn: Option<(u64, u64)>,
}

#[derive(Default)]
struct SpokenDirections {
    instruction: String,
    onto: String,
    destination: String,
    turn: Option<(u64, u64)>,
    near: bool,
}
impl SpokenDirections {
    fn update(&mut self, current: Option<Directions<'_>>, mut speak: impl FnMut(&str)) {
        let Some(card) = current else {
            self.instruction.clear();
            return;
        };
        // Source nav-turn puts one icon before the localized instruction.
        let Some((_, text)) = card.head.split_once(' ') else { return };
        let (instruction, distance) = text.split_once("  ").unwrap_or((text, ""));
        let near = matches!(distance, "10 m" | "20 m" | "30 m");
        // Adjacent identical turns on the same retained line are distinct.
        // Partial routes may refresh continuously as more streets load.
        let changed_turn = matches!((self.turn, card.turn),
            (Some((a, x)), Some((b, y))) if a == b && x != y);
        self.turn = card.turn;
        let changed = changed_turn || instruction != self.instruction
            || card.onto != self.onto || card.destination != self.destination;
        if !changed && (!near || self.near) { return; }
        self.near = near;
        instruction.clone_into(&mut self.instruction);
        card.onto.clone_into(&mut self.onto);
        card.destination.clone_into(&mut self.destination);
        let mut message = text.replace("  ", " ");
        for extra in [card.onto, card.destination] {
            if !extra.is_empty() {
                message.push_str(". ");
                message.push_str(extra);
            }
        }
        speak(&message);
    }
}

pub(super) struct Frame<'a> {
    pub epoch: u32,
    pub lang: Lang,
    pub money: f64,
    pub stars: u8,
    pub directions: Option<Directions<'a>>,
    pub radio: Option<(u64, &'a str)>,
    pub title: &'a str,
    pub action: &'a str,
    pub work: &'a str,
    pub offer: Option<(u64, &'a [String])>,
    pub job: Option<(u64, [&'a str; 8])>,
}

impl<'a> Frame<'a> {
    /// Street and passenger cards omit blank rows. Cab cards retain all
    /// eight. Read the actual device labels, using the HUD only for slots.
    pub fn running_job(&mut self, id: u64, shown: &'a [String], occupied: [bool; 8]) {
        let mut rows = [""; 8];
        let mut submitted = shown.iter();
        for (row, present) in rows.iter_mut().zip(occupied) {
            if shown.len() == 8 || present {
                let Some(line) = submitted.next() else { return };
                if present == line.is_empty() { return; }
                *row = line.as_str();
            }
        }
        if submitted.next().is_some() || rows[0].is_empty() || rows[7].is_empty() { return; }
        if !rows[6].is_empty() { self.action = rows[6]; }
        self.job = Some((id, rows));
    }
}

#[derive(Default)]
struct SpokenJob {
    id: Option<u64>,
    previous: [String; 6],
}
impl SpokenJob {
    fn update(&mut self, job: Option<(u64, [&str; 8])>, mut speak: impl FnMut(&str)) {
        let Some((id, rows)) = job else { self.id = None; return };
        let fresh = self.id.replace(id) != Some(id);
        // The metadata row carries continuously changing time and distance.
        // Announce a return warning with its initial seconds, then only on
        // re-entry. A parcel exchange already owns the live action channel.
        let mut message = String::new();
        if fresh || self.previous[..4] != rows[..4] {
            for (old, line) in self.previous[..4].iter_mut().zip(&rows[..4]) {
                old.clear();
                old.push_str(line);
                if !line.is_empty() {
                    if !message.is_empty() { message.push(' '); }
                    message.push_str(line);
                }
            }
        }
        let warning = rows[5].split_once(':').map_or(rows[5], |v| v.0);
        for (i, key, line) in [(4, warning, rows[5]), (5, rows[7], rows[7])] {
            if fresh || self.previous[i] != key {
                key.clone_into(&mut self.previous[i]);
                if !line.is_empty() {
                    if !message.is_empty() { message.push_str(". "); }
                    message.push_str(line);
                }
            }
        }
        if !message.is_empty() { speak(&message); }
    }
}

#[derive(Default)]
pub(super) struct Status {
    context: Option<(u32, Lang)>,
    money: Option<f64>,
    stars: u8,
    directions: SpokenDirections,
    radio_owner: Option<u64>,
    radio: String,
    title: String,
    action: String,
    work: String,
    offer: Option<u64>,
    job: SpokenJob,
}
impl Status {
    pub(super) fn update(
        &mut self,
        frame: Frame<'_>,
        mut announce: impl FnMut(&'static str, &str),
    ) {
        let context = (frame.epoch, frame.lang);
        if self.context != Some(context) {
            *self = Self {
                context: Some(context),
                ..Self::default()
            };
        }
        let cs = frame.lang == Lang::Cs;
        if self.money != Some(frame.money) {
            self.money = Some(frame.money);
            let name = if cs { "Peníze" } else { "Money" };
            announce(
                "sop.money",
                &format!("{name}: {}", sop_core::money::kc(frame.money, cs)),
            );
        }
        if self.stars != frame.stars {
            self.stars = frame.stars;
            let stars = self.stars;
            if stars == 0 {
                announce("sop.wanted", if cs { "Nehledaný" } else { "Not wanted" });
            } else if cs {
                announce("sop.wanted", &format!("Hledaný: {stars} z 5 hvězd"));
            } else {
                announce("sop.wanted", &format!("Wanted: {stars} of 5 stars"));
            }
        }
        for (id, old, line) in [
            ("sop.district", &mut self.title, frame.title),
            ("sop.action", &mut self.action, frame.action),
            ("sop.job", &mut self.work, frame.work),
        ] {
            if old != line {
                line.clone_into(old);
                if !line.is_empty() {
                    announce(id, line);
                }
            }
        }
        // Use the actually published car row, ignoring shortcut changes
        // when a mouse, gamepad or touchscreen takes over.
        let station = frame.radio.and_then(|(owner,line)| {
            let prefix = if cs { "[<][>][RÁDIO] [" } else { "[<][>][RADIO] [" };
            let (name,_) = line.strip_prefix(prefix)?.split_once(']')?;
            (!name.is_empty()).then_some((owner,name))
        });
        if let Some((owner,name)) = station {
            if self.radio_owner != Some(owner) || name != self.radio {
                self.radio_owner = Some(owner);
                name.clone_into(&mut self.radio);
                let label = if cs {"Rádio"} else {"Radio"};
                announce("sop.radio", &format!("{label}: {name}"));
            }
        } else {
            self.radio_owner = None;
        }
        self.directions.update(frame.directions, |line| announce("sop.directions", line));
        self.job.update(frame.job, |line| announce("sop.job", line));
        // Each reroll is a fresh offer even if the route repeats. Changing
        // seconds on the same offer must never restart the reading.
        let id = frame.offer.map(|(id, _)| id);
        if self.offer != id {
            self.offer = id;
            if let Some((_, card)) = frame.offer {
                announce("sop.offer", &card.join(" "));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cab_and_compact_jobs_keep_objectives_warnings_and_actual_device_prompts() {
        let mut state = SpokenJob::default();
        let read = |state: &mut SpokenJob, id, lines: &[String], mask| {
            let mut frame=Frame{epoch:1,lang:Lang::Cs,money:0.,stars:0,title:"",action:"",
                work:"",offer:None,job:None,directions:None,radio:None};
            frame.running_job(id, lines, mask);
            let mut heard = Vec::new();
            state.update(frame.job, |s| heard.push(s.to_owned()));
            (heard, frame.action.to_owned())
        };
        let mut rows = ["Směna v tramvaji", "Zastav na zastávce Újezd", "a otevři dveře (2 z 5)",
            "", "2:03 - 123 m - 300 Kč", "", "", "DPAD>  vzdát to"].map(str::to_owned);
        let mask = std::array::from_fn(|i| !rows[i].is_empty());
        assert_eq!(read(&mut state, 4, &rows, mask).0,
            ["Směna v tramvaji Zastav na zastávce Újezd a otevři dveře (2 z 5). DPAD>  vzdát to"]);
        rows[4] = "2:02 - 109 m - 300 Kč".into();
        let mut compact: Vec<_> = rows.into_iter().filter(|s| !s.is_empty()).collect();
        assert!(read(&mut state, 4, &compact, mask).0.is_empty());
        compact[1] = "Počkej, až všichni nastoupí".into();
        compact[2] = "a vystoupí (2 z 5)".into();
        assert_eq!(read(&mut state, 4, &compact, mask).0, ["Směna v tramvaji Počkej, až všichni nastoupí a vystoupí (2 z 5)"]);
        compact[4] = "DPAD>  znovu a je po práci".into();
        assert_eq!(read(&mut state, 4, &compact, mask).0, [compact[4].as_str()]);
        let mut parcel = ["Courier", "Collect parcel", "210 Kč", "Get back in: 18 s", "X  Take parcel", "J  give up"].map(str::to_owned);
        let mask = [true,true,false,false,true,true,true,true];
        let (heard, action) = read(&mut state, 5, &parcel, mask);
        assert_eq!(heard, ["Courier Collect parcel. Get back in: 18 s. J  give up"]);
        assert_eq!(action, "X  Take parcel");
        parcel[3] = "Get back in: 17 s".into();
        assert!(read(&mut state, 5, &parcel, mask).0.is_empty());
        assert_eq!(read(&mut state, 5, &parcel[..5], mask), (vec![], String::new()));
        assert_eq!(read(&mut state, 5, &parcel, mask).0.len(), 1);
    }
    #[test]
    fn spoken_turns_ignore_distance_churn_but_keep_same_street_turns_and_returns() {
        let mut state = SpokenDirections::default();
        let mut heard = Vec::new();
        let mut send = |current| state.update(current, |line| heard.push(line.to_owned()));
        let mut d = Directions {head:"↰ Odboč vlevo  130 m", onto:"Lidická", destination:"Anděl", turn:Some((1,9))};
        send(Some(d));
        d.head="↰ Odboč vlevo  80 m";
        send(Some(d));
        d.turn=Some((2,6));
        send(Some(d));
        d.head="↰ Odboč vlevo  30 m";
        send(Some(d));
        d.head="↰ Odboč vlevo  40 m";
        send(Some(d));
        d.head="↰ Odboč vlevo  20 m";
        send(Some(d));
        d.turn=Some((2,7));
        send(Some(d));
        send(None);
        send(Some(d));
        send(Some(Directions{head:"◎ Walk toward the marker",onto:"",destination:"",turn:None}));
        assert_eq!(heard,["Odboč vlevo 130 m. Lidická. Anděl","Odboč vlevo 30 m. Lidická. Anděl",
            "Odboč vlevo 20 m. Lidická. Anděl","Odboč vlevo 20 m. Lidická. Anděl","Walk toward the marker"]);
    }
    #[test]
    fn radio_uses_presented_label_and_full_car_identity() {
        let mut status=Status::default();
        let mut heard=Vec::new();
        let mut send=|lang,radio|status.update(Frame{epoch:1,lang,money:0.,stars:0,title:"",action:"",work:"",offer:None,job:None,directions:None,radio},
            |id,line|if id=="sop.radio"{heard.push(line.to_owned())});
        send(Lang::En,Some((4,"[<][>][RADIO] [Jazz LOADING]   R NEXT")));
        send(Lang::En,Some((4,"[<][>][RADIO] [Jazz]   SHIFT R PREV")));
        send(Lang::En,Some((4,"[<][>][RADIO] [Jazz]   LB L3 PREV")));
        send(Lang::En,Some((5,"[<][>][RADIO] [Jazz]")));
        send(Lang::En,None);
        send(Lang::En,Some((5,"[<][>][RADIO] [Jazz]")));
        send(Lang::Cs,Some((5,"[<][>][RADIO] [FAILED]")));
        send(Lang::Cs,Some((5,"[<][>][RÁDIO] [VYPNUTÉ]")));
        assert_eq!(heard,["Radio: Jazz LOADING","Radio: Jazz","Radio: Jazz","Radio: Jazz","Rádio: VYPNUTÉ"]);
    }
    #[test]
    fn work_prompt_speaks_on_appearance_and_device_change() {
        let mut status=Status::default();
        let mut spoken=Vec::new();
        for work in ["J JOBS","J JOBS","DPAD> JOBS","","","DPAD> JOBS"] {
            status.update(Frame {epoch:1,lang:Lang::En,money:0.,stars:0,title:"",action:"",work,
                offer:None,job:None,directions:None,radio:None},
                |id,line| if id=="sop.job" {spoken.push(line.to_owned())});
        }
        assert_eq!(spoken,["J JOBS","DPAD> JOBS","DPAD> JOBS"]);
    }

    #[test]
    fn only_status_changes_speak_and_restore_republishes() {
        let mut status = Status::default();
        let card = [
            "Taxi dispatch".to_owned(),
            "J take the job - 8 s".to_owned(),
        ];
        let mut frame = Frame {
            epoch: 8,
            lang: Lang::En,
            money: 1300.,
            stars: 2,
            directions: None,
            radio: None,
            title: "Smíchov",
            action: "X GET IN",
            offer: Some((13, &card)),
            work: "",
            job: None,
        };
        let mut lines = Vec::new();
        let mut send = |frame: &Frame<'_>, out: &mut Vec<String>| {
            status.update(Frame { ..*frame }, |id, s| out.push(format!("{id} {s}")))
        };
        send(&frame, &mut lines);
        assert_eq!(
            lines,
            [
                "sop.money Money: 1,300 Kč",
                "sop.wanted Wanted: 2 of 5 stars",
                "sop.district Smíchov",
                "sop.action X GET IN",
                "sop.offer Taxi dispatch J take the job - 8 s"
            ]
        );
        lines.clear();
        let newer = [card[0].clone(), "J take the job - 7 s".to_owned()];
        frame.offer = Some((13, &newer));
        for _ in 0..300 {
            send(&frame, &mut lines);
        }
        assert!(lines.is_empty());
        frame.stars = 0;
        frame.action = "";
        frame.title = "";
        frame.offer = Some((14, &newer));
        send(&frame, &mut lines);
        assert_eq!(
            lines,
            [
                "sop.wanted Not wanted",
                "sop.offer Taxi dispatch J take the job - 7 s"
            ]
        );
        lines.clear();
        frame.action = "X GET IN";
        frame.title = "Smíchov";
        frame.offer = None;
        send(&frame, &mut lines);
        assert_eq!(lines, ["sop.district Smíchov", "sop.action X GET IN"]);
        lines.clear();
        frame.lang = Lang::Cs;
        frame.money = 90.;
        frame.stars = 1;
        frame.action = "E NASTOUPIT";
        send(&frame, &mut lines);
        assert_eq!(
            lines,
            [
                "sop.money Peníze: 90 Kč",
                "sop.wanted Hledaný: 1 z 5 hvězd",
                "sop.district Smíchov",
                "sop.action E NASTOUPIT"
            ]
        );
        let previous = std::mem::take(&mut lines);
        frame.epoch += 1;
        send(&frame, &mut lines);
        assert_eq!(lines, previous);
    }
}
