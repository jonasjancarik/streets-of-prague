//! Source #money, #wanted, #district, #act and #offer live regions.
use sop_app::persistence::preferences::Lang;

pub(super) struct Frame<'a> {
    pub epoch: u32,
    pub lang: Lang,
    pub money: f64,
    pub stars: u8,
    pub radio: Option<(u64, &'a str)>,
    pub title: &'a str,
    pub action: &'a str,
    pub offer: Option<(u64, &'a [String])>,
}

#[derive(Default)]
pub(super) struct Status {
    context: Option<(u32, Lang)>,
    money: Option<f64>,
    stars: u8,
    radio_owner: Option<u64>,
    radio: String,
    title: String,
    action: String,
    offer: Option<u64>,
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
    fn radio_uses_presented_label_and_full_car_identity() {
        let mut status=Status::default();
        let mut heard=Vec::new();
        let mut send=|lang,radio|status.update(Frame{epoch:1,lang,money:0.,stars:0,title:"",action:"",offer:None,radio},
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
            radio: None,
            title: "Smíchov",
            action: "X GET IN",
            offer: Some((13, &card)),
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
