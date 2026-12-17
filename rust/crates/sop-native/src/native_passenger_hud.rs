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
    pub touch: bool,
    pub decision: Option<f64>,
}

impl PassengerHud {
    pub(crate) fn text(self, en: &'static str, cs: &'static str) -> &'static str {
        if self.lang == Lang::Cs { cs } else { en }
    }

    fn interact(self) -> &'static str {
        if self.pad { "X" } else { "E" }
    }

    pub fn machine(self,rows:&mut [String;2]) {
        for row in rows.iter_mut() {row.clear();}
        if self.touch || self.pad {
            let _=write!(rows[0],"{}{} ({} \u{4b}\u{10d})",if self.touch {""} else {"B "},
                self.text("Buy a ticket","Koupit j\u{ed}zdenku"),TICKET.price);
        } else {
            for (i,k) in TICKETS.iter().enumerate() {
                let row=&mut rows[i/2];
                if i%2==1 {row.push_str("   ");}
                let (duration,unit)=sop_app::hud::ticket_label(*k);
                let _=write!(row,"{} {duration} {unit} {} K\u{10d}",i+1,k.price);
            }
        }
    }
    // main.ts ticketHint. Exactly two existing rows, including on the bus.
    pub fn fare(self, rows: &mut [String], ride: &PidRide, required: bool) {
        let [first, second] = rows else {
            unreachable!("two passenger fare rows")
        };
        first.clear();
        second.clear();
        if let Some(left) = self.decision {
            let _ = write!(
                first,
                "{}  {}{} ({})",
                self.text("Ticket inspection!", "Revize!"),
                if self.touch { "" } else { "B " },
                self.text("pay the fine", "zaplatit pokutu"),
                sop_core::money::kc(FINE,self.lang==Lang::Cs)
            );
            let _ = write!(
                second,
                "{}{}   {} s",
                if self.touch { "" } else if self.pad { "X " } else { "E " },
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
                        let (duration, unit) = sop_app::hud::ticket_label(*k);
                        let _ = write!(row, "{} {duration} {unit} {} Kč", i + 1, k.price);
                    }
                    // Keep the four directly selectable fares. Source also
                    // names the price charged by the touch overlay's button.
                    if self.touch {
                        let _ = write!(first, "   {} ({} Kč)",
                            self.text("Buy a ticket", "Koupit jízdenku"), TICKET.price);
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
        // The touch layer already presents the actual get-off and fast
        // controls. Keep the current ride speed, stop and ticket text.
        if self.touch {return;}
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

    // Build driver prompts directly from the live seat. Only the current
    // controls are localized, never text in the map's station or route names.
    pub(crate) fn tram_controls(self, line: &mut String, junction: bool, at_stop: bool, open: bool) {
        line.clear();
        if self.touch {return;}
        if junction {
            line.push_str(if self.pad { self.text("LS TURN   ", "LS SMĚR   ") }
                else { self.text("A/D TURN   ", "A/D SMĚR   ") });
        }
        if at_stop || open {
            line.push_str(if self.pad { "R3 " } else { "X " });
            line.push_str(if open { self.text("CLOSE DOORS   ", "ZAVŘÍT DVEŘE   ") }
                else { self.text("OPEN DOORS   ", "OTEVŘÍT DVEŘE   ") });
        }
        line.push_str(if self.pad { self.text("Y BELL   X GET OFF", "Y ZVONEK   X VYSTOUPIT") }
            else { self.text("Q BELL   E GET OFF", "Q ZVONEK   E VYSTOUPIT") });
    }

    pub(crate) fn bus_controls(self, rows: &mut [String; 12], stop: Option<&str>, open: bool, assist: Option<(f64, i8)>) {
        rows[1].clear();
        rows[2].clear();
        let line = &mut rows[1];
        if open || stop.is_some() {
            line.push_str(if self.pad { "R3 " } else { "X " });
            line.push_str(if open { self.text("CLOSE DOORS", "ZAVŘÍT DVEŘE") }
                else { self.text("OPEN DOORS   ", "OTEVŘÍT DVEŘE   ") });
        }
        if !open {
            line.push_str(self.interact());
            line.push_str(self.text(" GET OUT", " VYSTOUPIT"));
            if stop.is_none() && assist.is_none() {
                line.push_str(if self.pad { "   LB " } else { "   SHIFT " });
                line.push_str(self.text("LANE ASSIST", "ASISTENT"));
            }
        }
        if self.touch {line.clear();}
        let status=&mut rows[2];
        if let Some(name)=stop {
            status.push_str(if open { self.text("DOORS OPEN AT ", "DVEŘE OTEVŘENY: ") }
                else { self.text("AT ", "ZASTÁVKA ") });
            status.extend(name.chars().take(64-status.chars().count()));
        } else if open {
            status.push_str(self.text("WAITING FOR PASSENGERS", "ČEKÁNÍ NA CESTUJÍCÍ"));
        } else if let Some((limit,intent))=assist {
            let arrow=match intent.cmp(&0) {
                std::cmp::Ordering::Greater=>self.text("   LEFT","   VLEVO"),
                std::cmp::Ordering::Less=>self.text("   RIGHT","   VPRAVO"),
                std::cmp::Ordering::Equal=>"",
            };
            write!(status,"{} {:.0} KM/H{arrow}",self.text("LANE ASSIST","ASISTENT"),sop_core::money::js_round(limit)).unwrap();
        }
    }

    pub fn boat(
        self,
        rows: &mut [String; 4],
        kind: sop_core::boats::Kind,
        aboard: bool,
        can_land: bool,
    ) -> Option<()> {
        use sop_core::boats::Kind;
        for row in rows.iter_mut() {
            row.clear();
        }
        let (name, board) = match kind {
            Kind::Swan => (
                self.text("SWAN BOAT", "LABUŤ"),
                self.text("GET IN THE SWAN", "NASTOUPIT DO LABUTĚ"),
            ),
            Kind::Pedal => (
                self.text("PEDAL BOAT", "ŠLAPADLO"),
                self.text("GET IN THE PEDAL BOAT", "NASTOUPIT DO ŠLAPADLA"),
            ),
            Kind::Cruise => return None,
        };
        rows[0].push_str(name);
        if aboard {
            if !self.touch {rows[1].push_str(if self.pad {
                self.text("RT/LT PEDAL   LS TURN", "RT/LT ŠLAPAT   LS ZATÁČET")
            } else {
                self.text("W/S PEDAL   A/D TURN", "W/S ŠLAPAT   A/D ZATÁČET")
            });
            }
            if can_land && self.touch {
                rows[2].push_str(self.text("AT THE BANK", "U BŘEHU"));
            } else if can_land {
                let _ = write!(rows[2], "{} {}", self.interact(), self.text("GET OUT BY THE BANK", "VYSTOUPIT U BŘEHU"));
            } else {
                rows[2].push_str(self.text("RETURN TO A REACHABLE BANK", "VRAŤ SE K PŘÍSTUPNÉMU BŘEHU"));
            }
        } else if self.touch {
            rows[1].push_str(board);
        } else {
            let _ = write!(rows[1], "{} {board}", self.interact());
        }
        Some(())
    }

    pub fn flight_gauges(
        self, rows: &mut [String; 4], speed: f64, hp: f64, height: f64, damage: f64,
    ) {
        use sop_core::money::js_round;
        rows[0].clear();
        rows[2].clear();
        let _ = write!(
            rows[0], "{}   {:.0} KM/H   HP {:.0}",
            self.text("HELICOPTER", "VRTULNÍK"), js_round(speed * 3.6), hp.ceil()
        );
        // JS string conversion suppresses the sign of a rounded negative zero.
        let _ = write!(
            rows[2], "{:.0} {}   {} {:.0}%", js_round(height) + 0., self.text("M UP", "M NAD ZEMÍ"),
            self.text("DAMAGE", "POŠKOZENÍ"), js_round(damage)
        );
    }

    pub fn flight_prompts(
        self,
        rows: &mut [String; 4],
        landed: bool,
        low_roof: bool,
        failed: bool,
        can_jump: bool,
    ) {
        let climb = if self.pad { "A" } else { self.text("SPACE", "MEZERNÍK") };
        let descend = if self.pad { "LB" } else { "SHIFT" };
        let exit = self.interact();
        rows[1].clear();
        rows[3].clear();
        if failed {
            rows[1].push_str(self.text("ENGINE FAILED", "SELHÁNÍ MOTORU"));
        } else if landed && !self.touch {
            let _ = write!(rows[1], "{climb} {}   {exit} {}", self.text("TAKE OFF", "VZLÉTNOUT"), self.text("GET OUT", "VYSTOUPIT"));
        } else if !landed && low_roof {
            rows[1].push_str(self.text("FIND A FLATTER SPOT TO LAND", "NAJDI ROVNĚJŠÍ MÍSTO K PŘISTÁNÍ"));
        } else if !self.touch {
            let _ = write!(rows[1], "{climb} {}   {descend} {}", self.text("CLIMB", "STOUPAT"), self.text("DESCEND", "KLESAT"));
        }
        if can_jump && !self.touch {
            let _ = write!(rows[3], "{exit} {}   ", self.text("JUMP OUT", "VYSKOČIT"));
        }
        rows[3].push_str(if landed {
            self.text("GET OUT TO SAVE", "PRO ULOŽENÍ VYSTUP")
        } else {
            self.text("LAND AND EXIT TO SAVE", "PRO ULOŽENÍ PŘISTAŇ A VYSTUP")
        });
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
                "{} {name}",
                if self.touch {self.text("Ferry to", "Přívoz do zastávky")} else if self.pad {self.text("X take ferry to","X jet přívozem do zastávky")} else {self.text("E take ferry to","E jet přívozem do zastávky")}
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
                "{} {direction}",
                if self.touch {self.text("Funicular","Lanovka")} else if self.pad {self.text("X ride the funicular","X jet lanovkou")} else {self.text("E ride the funicular","E jet lanovkou")}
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

    #[test]
    fn flight_gauges_use_source_rounding_and_health_ceiling() {
        let mut rows = std::array::from_fn(|_| String::new());
        let hud = PassengerHud {lang:Lang::En, pad:false, touch:false, decision:None};
        hud.flight_gauges(&mut rows, 0., 30.1, 2.5, 12.5);
        assert_eq!(rows[0], "HELICOPTER   0 KM/H   HP 31");
        assert_eq!(rows[2], "3 M UP   DAMAGE 13%");
        PassengerHud {lang:Lang::Cs, ..hud}.flight_gauges(&mut rows, 0., 0.1, -0.5, 0.);
        assert_eq!(rows[0], "VRTULNÍK   0 KM/H   HP 1");
        assert_eq!(rows[2], "0 M NAD ZEMÍ   POŠKOZENÍ 0%");
    }

    #[test]
    fn touch_preserves_live_status_without_duplicate_keyboard_actions() {
        for lang in [Lang::Cs,Lang::En] {
            let hud=PassengerHud{lang,pad:false,touch:true,decision:None};
            let mut rows=rows();
            hud.bus_controls(&mut rows,Some("E X Muzeum"),true,None);
            assert!(rows[1].is_empty());
            assert!(rows[2].ends_with("E X Muzeum"));
            hud.tram_controls(&mut rows[2],true,true,false);
            assert!(rows[2].is_empty());
            hud.controls(&mut rows[2],false,4.);
            assert!(rows[2].starts_with("4×") && !rows[2].contains("Shift"));
            let mut flight=std::array::from_fn(|_|String::with_capacity(256));
            hud.flight_prompts(&mut flight,false,true,false,true);
            assert!(flight[1].contains(hud.text("FLATTER","ROVNĚJŠÍ")));
            assert!(!flight[3].starts_with("E "));
            hud.flight_prompts(&mut flight,false,true,true,true);
            assert_eq!(flight[1],hud.text("ENGINE FAILED","SELHÁNÍ MOTORU"));
            hud.flight_prompts(&mut flight,true,true,false,false);
            assert!(flight[1].is_empty());
            hud.boat(&mut flight,sop_core::boats::Kind::Swan,true,false).unwrap();
            assert!(flight[1].is_empty());
            assert!(flight[2].contains(hud.text("BANK","BŘEHU")));
        }
    }

    #[test]
    fn driver_controls_follow_stop_doors_and_live_junction_in_both_languages() {
        let name="E X Muzeum ".repeat(9);
        let mut rows:[String;12]=std::array::from_fn(|_|String::with_capacity(256));
        rows[3].push_str("X LINE");
        rows[4].push_str("J JOB");
        for lang in [Lang::Cs,Lang::En] {
            for pad in [false,true] {
                let h=PassengerHud{lang,pad,touch:false,decision:None};
                let door=if pad {"R3 "} else {"X "};
                for junction in [false,true] {
                    for (at,open) in [(true,true),(true,false),(false,false)] {
                        h.tram_controls(&mut rows[2],junction,at,open);
                        assert_eq!(rows[2].starts_with(if pad{"LS "}else{"A/D "}),junction);
                        assert_eq!(rows[2].contains(if pad {"R3 "} else {"X "}),at);
                        assert!(rows[2].contains(if pad {"Y "}else{"Q "}));
                        assert!(rows[2].chars().count()<=64);
                        h.bus_controls(&mut rows,at.then_some(&name),open,None);
                        assert_eq!(rows[1].starts_with(door)&&rows[1].contains(h.text("DOORS","DVEŘE")),at);
                        assert_eq!(rows[1].contains(h.text("GET OUT","VYSTOUPIT")),!open);
                        assert_eq!(rows[2].contains("E X Muzeum"),at);
                        assert!(rows[2].chars().count()<=64);
                    }
                }
                h.bus_controls(&mut rows,None,false,Some((50.,-1)));
                assert!(rows[2].contains("50 KM/H"));
                assert!(rows[2].ends_with(h.text("RIGHT","VPRAVO")));
                assert!(!rows[1].contains("ASSIST"));
                assert_eq!(rows[3],"X LINE");
                assert_eq!(rows[4],"J JOB");
                assert!(rows.iter().all(|r|r.capacity()==256));
            }
        }
    }

    fn rows() -> [String; 12] {
        std::array::from_fn(|_| String::with_capacity(128))
    }

    const PAD: PassengerHud = PassengerHud {
        lang: Lang::Cs,
        pad: true,
        touch: false,
        decision: None,
    };
    const KEYS: PassengerHud = PassengerHud {
        lang: Lang::En,
        pad: false,
        touch: false,
        decision: None,
    };

    #[test]
    fn actual_boat_kinds_device_switch_and_bank_availability() {
        use sop_core::boats::Kind;
        let mut r = std::array::from_fn(|_| String::with_capacity(128));
        PAD.boat(&mut r, Kind::Swan, false, false).unwrap();
        assert_eq!(r[1], "X NASTOUPIT DO LABUTĚ");
        PAD.boat(&mut r, Kind::Swan, true, true).unwrap();
        assert_eq!(r[1], "RT/LT ŠLAPAT   LS ZATÁČET");
        assert_eq!(r[2], "X VYSTOUPIT U BŘEHU");
        KEYS.boat(&mut r, Kind::Pedal, true, false).unwrap();
        assert_eq!(r[1], "W/S PEDAL   A/D TURN");
        assert_eq!(r[2], "RETURN TO A REACHABLE BANK");
        KEYS.boat(&mut r, Kind::Pedal, false, false).unwrap();
        assert_eq!(r[1], "E GET IN THE PEDAL BOAT");
        assert!(r[2].is_empty());
        assert!(PAD.boat(&mut r, Kind::Cruise, false, false).is_none());
        assert!(r.iter().all(String::is_empty));
    }

    #[test]
    fn helicopter_landing_failure_and_bailout_use_source_priority() {
        let mut r = std::array::from_fn(|_| String::with_capacity(128));
        PAD.flight_prompts(&mut r, true, true, false, false);
        assert_eq!(r[1], "A VZLÉTNOUT   X VYSTOUPIT");
        PAD.flight_prompts(&mut r, false, false, false, true);
        assert_eq!(r[1], "A STOUPAT   LB KLESAT");
        assert!(r[3].starts_with("X VYSKOČIT"));
        KEYS.flight_prompts(&mut r, false, true, false, false);
        assert_eq!(r[1], "FIND A FLATTER SPOT TO LAND");
        assert!(!r[3].contains("JUMP"));
        KEYS.flight_prompts(&mut r, false, false, true, true);
        assert_eq!(r[1], "ENGINE FAILED");
        assert!(r[3].starts_with("E JUMP OUT"));
        KEYS.flight_prompts(&mut r, false, false, false, false);
        assert_eq!(r[1], "SPACE CLIMB   SHIFT DESCEND");
    }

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
        let touch = PassengerHud {touch:true,pad:false,..PAD};
        touch.fare(&mut r[10..], &pid, true);
        assert_eq!(r[10], "1 30 min 36 Kč   2 90 min 46 Kč   Koupit jízdenku (46 Kč)");
        assert_eq!(r[11], "3 24 h 140 Kč   4 72 h 340 Kč   zbývá 1 s");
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
