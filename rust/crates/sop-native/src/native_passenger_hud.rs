//! Passenger prompts use the live seat, actual input device and Source PID state.
//! Keep map labels separate from action keys, including names containing E or X.
use sop_app::persistence::preferences::Lang;
use sop_core::{
    ferries, funicular,
    money::{FINE, PidRide, PidState, TICKET, TICKETS},
    river::FerryLine,
};
use std::fmt::Write;

#[derive(Clone, Copy)]
pub struct PassengerHud {
    pub lang: Lang,
    pub pad: bool,
    pub decision: Option<f64>,
}

impl PassengerHud {
    fn text(self, en: &'static str, cs: &'static str) -> &'static str {
        if self.lang == Lang::Cs { cs } else { en }
    }

    fn interact(self) -> &'static str {
        if self.pad { "X" } else { "E" }
    }

    // main.ts ticketHint. Exactly two existing rows, including on the bus.
    pub fn fare(self, rows: &mut [String], ride: &PidRide, required: bool) {
        let [first, second] = rows else {
            unreachable!("two passenger fare rows")
        };
        first.clear();
        second.clear();
        if let Some(left) = self.decision {
            let sep = self.text(",", " ");
            let _ = write!(
                first,
                "{}  B {} ({}{sep}{:03} Kč)",
                self.text("Ticket inspection!", "Revize!"),
                self.text("pay the fine", "zaplatit pokutu"),
                FINE as u32 / 1000,
                FINE as u32 % 1000
            );
            let _ = write!(
                second,
                "{} {}   {} s",
                self.interact(),
                self.text("get off and run", "vystoupit a utéct"),
                left.ceil()
            );
            return;
        }
        match ride.state {
            Some(PidState::Grace) => {
                if self.pad {
                    let _ = write!(
                        first,
                        "B {} ({} Kč)",
                        self.text("Buy a ticket", "Koupit jízdenku"),
                        TICKET.price
                    );
                } else {
                    for (i, k) in TICKETS.iter().enumerate() {
                        let row = if i < 2 { &mut *first } else { &mut *second };
                        if i % 2 == 1 {
                            row.push_str("   ");
                        }
                        let (duration, unit) = if k.minutes < 180. {
                            (k.minutes, "min")
                        } else {
                            (k.minutes / 60., "h")
                        };
                        let _ = write!(row, "{} {duration} {unit} {} Kč", i + 1, k.price);
                    }
                    second.push_str("   ");
                }
                let secs = ride.left.ceil();
                if self.lang == Lang::Cs {
                    let _ = write!(second, "zbývá {secs} s");
                } else {
                    let _ = write!(second, "{secs} s left");
                }
            }
            Some(PidState::Dodging) => first.push_str(self.text("No ticket", "Bez jízdenky")),
            Some(PidState::Checked) => {}
            _ if required => first.push_str(self.text("Valid PID ticket", "Platná jízdenka PID")),
            _ => first.push_str(self.text("Free ride", "Jízda zdarma")),
        }
    }

    fn controls(self, row: &mut String, stopped: bool, scale: f64) {
        if self.decision.is_some() {
            return;
        }
        if scale > 1.5 {
            let _ = write!(
                row,
                "{}× {}   ",
                scale.round(),
                self.text("speed", "rychleji")
            );
        }
        if stopped {
            let _ = write!(
                row,
                "{} {}",
                self.interact(),
                self.text("get off", "vystoupit")
            );
        } else {
            let key = if self.pad {
                "LB"
            } else {
                self.text("Shift", "Shiftu")
            };
            let _ = write!(
                row,
                "{} {key} {}",
                self.text("Hold", "Podržením"),
                self.text("to speed up", "zrychlíš jízdu")
            );
        }
    }

    pub fn ferry(
        self,
        rows: &mut [String; 12],
        line: &FerryLine,
        pose: &ferries::Pose,
        day: f64,
        scale: f64,
        rider: Option<&PidRide>,
    ) {
        let name = &line.stops[pose.to].name;
        let _ = write!(rows[0], "{} {}", self.text("Ferry", "Přívoz"), line.r#ref);
        if let Some(ride) = rider {
            if let Some(stop) = pose.stop {
                let _ = write!(
                    rows[1],
                    "{} {}",
                    self.text("At", "Zastávka"),
                    line.stops[stop].name
                );
            } else {
                let _ = write!(rows[1], "{} {name}", self.text("To", "Směr"));
            }
            self.controls(&mut rows[2], pose.stop.is_some(), scale);
            self.fare(&mut rows[4..6], ride, true);
        } else if pose.open {
            let _ = write!(
                rows[1],
                "{} {} {name}",
                self.interact(),
                self.text("take ferry to", "jet přívozem do zastávky")
            );
        } else if !line.all_year && !(91. ..=304.).contains(&day) {
            rows[1].push_str(self.text("Sails from April to October", "Jezdí od dubna do října"));
        } else {
            let [a, b] = line.hours.map(|h| {
                (
                    (h + 1. / 120.).floor(),
                    ((h % 1.) * 60.).round() as u32 % 60,
                )
            });
            let _ = write!(
                rows[1],
                "{} {}:{:02}-{}:{:02}",
                self.text("Sails", "Jezdí"),
                a.0,
                a.1,
                b.0,
                b.1
            );
        }
    }

    pub fn funicular(
        self,
        rows: &mut [String; 12],
        line: &funicular::Line,
        pose: &funicular::Pose,
        path_length: f64,
        scale: f64,
        rider: Option<&PidRide>,
    ) {
        let row = &mut rows[2];
        if let Some(ride) = rider {
            if let Some(stop) = pose.stop {
                let name = &line.stops[stop].name;
                if name.is_empty() {
                    row.push_str(if stop == 0 {
                        self.text("At the bottom", "Dole")
                    } else {
                        self.text("At the top", "Nahoře")
                    });
                } else {
                    let _ = write!(row, "{} {name}", self.text("At", "Zastávka"));
                }
            } else {
                let along = pose.along / path_length * line.length;
                let next = if pose.up {
                    line.stops.iter().find(|s| s.at > along + 0.5)
                } else {
                    line.stops.iter().rfind(|s| s.at < along - 0.5)
                };
                if let Some(stop) = next.filter(|s| !s.name.is_empty()) {
                    let _ = write!(
                        row,
                        "{} {}",
                        self.text("Funicular to", "Lanovka do stanice"),
                        stop.name
                    );
                } else {
                    row.push_str(if pose.up {
                        self.text("Going up", "Jede nahoru")
                    } else {
                        self.text("Going down", "Jede dolů")
                    });
                }
            }
            self.controls(&mut rows[3], pose.stop.is_some(), scale);
            self.fare(&mut rows[4..6], ride, line.spec.ticket);
        } else if pose.open {
            let end = if pose.up {
                line.stops.last()
            } else {
                line.stops.first()
            };
            let direction = if pose.up {
                self.text("up", "nahoru")
            } else {
                self.text("down", "dolů")
            };
            let _ = write!(
                row,
                "{} {} {direction}",
                self.interact(),
                self.text("ride the funicular", "jet lanovkou")
            );
            if let Some(stop) = end.filter(|s| !s.name.is_empty()) {
                let _ = write!(row, " {} {}", self.text("to", "na"), stop.name);
            }
        } else {
            row.push_str(self.text("The funicular runs", "Lanovka jezdí"));
            for [a, b] in &line.spec.hours {
                let _ = write!(
                    rows[3],
                    "{}:{:02}-{}:{:02} ",
                    a.floor(),
                    ((a % 1.) * 60.).round() as u8,
                    b.floor(),
                    ((b % 1.) * 60.).round() as u8
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> [String; 12] {
        std::array::from_fn(|_| String::with_capacity(128))
    }

    const PAD: PassengerHud = PassengerHud {
        lang: Lang::Cs,
        pad: true,
        decision: None,
    };
    const KEYS: PassengerHud = PassengerHud {
        lang: Lang::En,
        pad: false,
        decision: None,
    };

    #[test]
    fn fare_rows_replace_previous_controls_without_touching_names() {
        let mut r = rows();
        r[9].push_str("E GET OFF");
        let mut pid = PidRide {
            state: Some(PidState::Grace),
            left: 0.01,
        };
        KEYS.fare(&mut r[10..], &pid, true);
        assert_eq!(r[10], "1 30 min 36 Kč   2 90 min 46 Kč");
        assert_eq!(r[11], "3 24 h 140 Kč   4 72 h 340 Kč   1 s left");
        PAD.fare(&mut r[10..], &pid, true);
        assert_eq!(r[10], "B Koupit jízdenku (46 Kč)");
        assert_eq!(r[11], "zbývá 1 s");
        pid.update(0.02);
        PAD.fare(&mut r[10..], &pid, true);
        assert_eq!(r[10], "Bez jízdenky");
        assert!(r[11].is_empty());
        pid.state = Some(PidState::Checked);
        for (mut hud, first, second) in [
            (
                PAD,
                "Revize!  B zaplatit pokutu (1 200 Kč)",
                "X vystoupit a utéct   2 s",
            ),
            (
                KEYS,
                "Ticket inspection!  B pay the fine (1,200 Kč)",
                "E get off and run   2 s",
            ),
        ] {
            hud.decision = Some(1.1);
            hud.fare(&mut r[10..], &pid, true);
            assert_eq!(r[10], first);
            assert_eq!(r[11], second);
        }
        KEYS.fare(&mut r[10..], &pid, true);
        assert!(r[10].is_empty() && r[11].is_empty());
        assert_eq!(r[9], "E GET OFF");
        assert!(r.iter().all(|row| row.capacity() == 128));
    }

    #[test]
    fn ferry_seasons_rounded_minutes_and_controller() {
        use sop_core::river::Landing;
        let line = FerryLine {
            r#ref: "P2".into(),
            name: String::new(),
            colour: String::new(),
            stops: ["V Podbabě", "Podhoří"]
                .map(|name| Landing {
                    name: name.into(),
                    berth: [0.; 2],
                    gate: [0.; 2],
                })
                .to_vec(),
            legs: vec![],
            mins: vec![],
            every: 0.,
            hours: [5.47, 22.],
            all_year: false,
        };
        let mut p = ferries::Pose {
            x: 0.,
            y: 0.,
            h: 0.,
            vx: 0.,
            vy: 0.,
            z: None,
            stop: Some(0),
            to: 1,
            open: false,
        };
        let fare = PidRide::default();
        let show = |p: &ferries::Pose, day, ride| {
            let mut r = rows();
            PAD.ferry(&mut r, &line, p, day, 1., ride);
            r
        };
        assert_eq!(show(&p, 90., None)[1], "Jezdí od dubna do října");
        assert_eq!(show(&p, 91., None)[1], "Jezdí 5:28-22:00");
        p.open = true;
        assert_eq!(show(&p, 91., None)[1], "X jet přívozem do zastávky Podhoří");
        let r = show(&p, 91., Some(&fare));
        assert_eq!(r[1], "Zastávka V Podbabě");
        assert_eq!(r[2], "X vystoupit");
        assert_eq!(r[4], "Platná jízdenka PID");
        p.stop = None;
        let r = show(&p, 91., Some(&fare));
        assert_eq!(r[1], "Směr Podhoří");
        assert_eq!(r[2], "Podržením LB zrychlíš jízdu");
    }

    #[test]
    fn cable_heading_uses_car_path_scale_and_half_metre_exclusion() {
        let line = funicular::Line {
            spec: funicular::Spec {
                name: "Petřín".into(),
                hours: vec![],
                speed: 1.,
                acc: 1.,
                end_wait: 1.,
                mid_wait: 1.,
                length: 1.,
                width: 1.,
                ticket: true,
            },
            length: 100.,
            mid: Some(50.),
            stops: [(0., "Újezd"), (50., "Nebozízek"), (100., "Petřín")]
                .map(|(at, name)| funicular::Stop {
                    at,
                    name: name.into(),
                })
                .to_vec(),
        };
        let show = |along, up, riding: bool| {
            let mut r = rows();
            let pose = funicular::Pose {
                along,
                up,
                open: true,
                ..Default::default()
            };
            PAD.funicular(
                &mut r,
                &line,
                &pose,
                200.,
                6.,
                riding.then_some(&PidRide::default()),
            );
            r
        };
        assert_eq!(show(0., true, false)[2], "X jet lanovkou nahoru na Petřín");
        assert_eq!(show(98., true, true)[2], "Lanovka do stanice Nebozízek");
        assert_eq!(show(99., true, true)[2], "Lanovka do stanice Petřín");
        assert_eq!(show(101., false, true)[2], "Lanovka do stanice Újezd");
        assert_eq!(show(102., false, true)[2], "Lanovka do stanice Nebozízek");
        assert_eq!(
            show(102., false, true)[3],
            "6× rychleji   Podržením LB zrychlíš jízdu"
        );
    }
}
