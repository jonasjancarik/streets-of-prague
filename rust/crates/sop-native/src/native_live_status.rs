//! Source #money, #wanted, #district, #act and #offer live regions.
use sop_app::persistence::preferences::Lang;

pub(super) struct Frame<'a> {
    pub epoch: u32,
    pub lang: Lang,
    pub money: f64,
    pub stars: u8,
    pub title: &'a str,
    pub action: &'a str,
    pub offer: Option<(u64, &'a [String])>,
}

#[derive(Default)]
pub(super) struct Status {
    context: Option<(u32, Lang)>,
    money: Option<f64>,
    stars: u8,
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
