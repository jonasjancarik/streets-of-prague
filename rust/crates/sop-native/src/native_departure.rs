//! Live departure labels from board.ts. Scheduled departures have separate
//! timetable text and never pass through the live countdown.
use std::fmt::Write;

pub(crate) fn append(row: &mut String, cs: bool, here: bool, eta: f64) {
    if here {
        row.push_str(if cs { "TEĎ" } else { "NOW" });
    } else if eta < 45. {
        row.push_str(if cs { "PŘIJÍŽDÍ" } else { "ARRIVING" });
    } else {
        let minutes = sop_core::money::js_round(eta / 60.);
        write!(row, "{minutes:.0} MIN").expect("String write");
    }
}

/// Source main.ts gives a usable door priority over the waiting animation.
/// The caller supplies the actual service's speed, including release decay.
pub(crate) fn platform(row: &mut String, cs: bool, tram: bool, scale: f64, door: Option<(&str, &str)>) {
    if let Some((line, destination)) = door {
        row.push_str(if cs { "E NASTOUPIT DO LINKY " } else { "E GET ON THE " });
        row.extend(line.chars().take(8));
        row.push_str(if cs { " SMĚR " } else { " TO " });
        row.extend(destination.chars().take(40));
    } else if scale > 1.5 {
        row.push_str(match (cs, tram) {
            (true, true) => "ČEKÁNÍ NA TRAMVAJ",
            (true, false) => "ČEKÁNÍ NA AUTOBUS",
            (false, true) => "WAITING FOR A TRAM",
            (false, false) => "WAITING FOR A BUS",
        });
        let speed = sop_core::money::js_round(scale);
        let suffix = if cs { "RYCHLEJI" } else { "SPEED" };
        write!(row, " · {speed:.0}× {suffix}").expect("String write");
    } else {
        wait_instruction(row, cs, tram, false);
    }
}

pub(crate) fn wait_instruction(row: &mut String, cs: bool, tram: bool, pad: bool) {
    if cs {
        row.push_str(if pad { "PODRŽENÍM A" } else { "PODRŽENÍM MEZERNÍKU" });
        row.push_str(if tram { " POČKÁŠ NA TRAMVAJ" } else { " POČKÁŠ NA AUTOBUS" });
    } else {
        row.push_str(if pad { "HOLD A" } else { "HOLD SPACE" });
        row.push_str(if tram { " TO WAIT FOR A TRAM" } else { " TO WAIT FOR A BUS" });
    }
}

pub(crate) fn delay(row: &mut String, cs: bool, seconds: f64) {
    if seconds >= 60. {
        let minutes = sop_core::money::js_round(seconds / 60.);
        if cs {
            write!(row, " · ZPOŽDĚNÍ {minutes:.0} MIN").expect("String write");
        } else {
            write!(row, " · {minutes:.0} MIN LATE").expect("String write");
        }
    }
}

/// Source main.ts, ride.ts and busstops.ts. Use the same live cursor as
/// the alighting controls, including a separate bus stop request.
pub(crate) struct Journey<'a> {
    pub tram: bool,
    pub waiting: bool,
    pub scale: f64,
    pub at: Option<&'a str>,
    pub can_leave: bool,
    pub requested: bool,
    pub next: bool,
    pub destination: Option<&'a str>,
}

impl Journey<'_> {
    pub fn draw(&self, rows: &mut [String], cs: bool, touch:bool) {
        let t = |en, cz| if cs { cz } else { en };
        if self.waiting {
            rows[0].push_str(t("   STREETS AHEAD LOADING", "   ULICE PŘED VÁMI SE NAČÍTAJÍ"));
        } else if self.scale > 1.5 {
            let speed = sop_core::money::js_round(self.scale);
            write!(rows[0], "   {speed:.0}× {}", t("SPEED","RYCHLEJI")).unwrap();
        }
        let action = &mut rows[2];
        if let Some(name) = self.at {
            action.push_str(if touch { t("AT ","ZASTÁVKA ") } else { t("E GET OFF   AT ", "E VYSTOUPIT   ZASTÁVKA ") });
            action.extend(name.chars().take(40));
        } else if self.can_leave {
            if !touch {action.push_str(t("E GET OFF HERE   ", "E VYSTOUPIT TADY   "));}
            action.push_str(if self.tram {
                t("SOMETHING IS BLOCKING THE TRACK", "ZDRŽENÍ NA KOLEJÍCH")
            } else {
                t("HELD UP IN TRAFFIC", "STOJÍ V ZÁCPĚ")
            });
        } else if !touch && !self.next && !self.requested {
            action.push_str(t("E REQUEST NEXT STOP", "E PŘÍŠTÍ ZASTÁVKA"));
        }
        let controls = &mut rows[if self.tram {1} else {9}];
        if touch {
            controls.clear();
        } else if self.destination.is_some() {
            controls.clear();
            controls.push_str(t("F TAKE OVER", "F PŘEVZÍT ŘÍZENÍ"));
        }
        if self.requested {
            // BusRide.render keeps the headsign even when E requests the
            // next stop without a selection. Retain the pick and fast keys
            // on the control row, leaving the stop and both fare rows alone.
            if self.destination.is_none() && !touch {
                controls.clear();
                controls.push_str(t(
                    "EXIT AT NEXT STOP   W/S STOP  SHIFT SPEED UP  F TAKE OVER",
                    "VÝSTUP NA PŘÍŠTÍ   W/S CÍL  SHIFT ZRYCHLIT  F ZA VOLANT",
                ));
            } else {
                if !touch {controls.push_str("   ");}
                controls.push_str(t("GETTING OFF AT THE NEXT STOP", "VYSTUPUJEŠ NA PŘÍŠTÍ ZASTÁVCE"));
            }
        } else if let Some(name) = self.destination {
            if !touch {controls.push_str("   ");}
            controls.push_str(if self.next {
                t("GETTING OFF AT ", "VYSTUPUJEŠ NA ZASTÁVCE ")
            } else {
                t("RIDING TO ", "JEDEŠ NA ZASTÁVKU ")
            });
            controls.extend(name.chars().take(64usize.saturating_sub(controls.chars().count())));
        }
    }
}

#[cfg(test)]
mod passenger_tests {
    use super::*;

    #[test]
    fn request_without_selection_preserves_line_stop_and_fare() {
        for cs in [false,true] {
            for touch in [false,true] {
                for at in [None, Some("Nádraží Veleslavín")] {
                    let mut rows: [String;12] = std::array::from_fn(|_| String::with_capacity(256));
                    rows[1].push_str("F E Zličín");
                    rows[3].push_str("> Hradčanská");
                    rows[9].push_str("W/S");
                    rows[10].push_str("PID");
                    Journey { tram:false, waiting:false, scale:1., at, can_leave:at.is_some(),
                        requested:true, next:false, destination:None }.draw(&mut rows,cs,touch);
                    assert_eq!(rows[1], "F E Zličín");
                    assert_eq!(rows[2].contains("Veleslavín"),at.is_some());
                    assert_eq!(rows[3], "> Hradčanská");
                    assert_eq!(rows[9].contains("W/S"),!touch);
                    assert!(rows[9].contains(if cs {"PŘÍŠTÍ"} else {"NEXT STOP"}));
                    assert_eq!(rows[10],"PID");
                    assert!(rows.iter().all(|r| r.chars().count()<=64 && r.capacity()==256));
                }
            }
        }
    }
    #[test]
    fn actual_stop_and_pending_exit_outrank_the_request_prompt() {
        for tram in [false,true] {
            for cs in [false,true] {
                let mut rows:[String;12]=std::array::from_fn(|_|String::with_capacity(256));
                let mut journey=Journey{tram,waiting:false,scale:2.5,at:None,can_leave:false,
                    requested:false,next:false,destination:Some("Národní divadlo")};
                for phase in 0..5 {
                    for row in &mut rows {row.clear();}
                    journey.next=phase>0;
                    journey.waiting=phase==1;
                    journey.can_leave=phase>=2;
                    journey.at=(phase==3).then_some("Lazarská");
                    journey.requested=phase==4 && !tram;
                    journey.draw(&mut rows,cs,false);
                    assert_eq!(rows[0].contains("3×"),phase!=1);
                    assert_eq!(rows[2].starts_with("E "),phase!=1);
                    assert_eq!(rows[2].contains("Lazarská"),phase==3);
                    assert_eq!(rows[if tram{1}else{9}].contains("Národní divadlo"),!journey.requested);
                    assert_eq!(rows[if tram{1}else{9}].contains(if cs{"PŘÍŠTÍ ZASTÁVCE"}else{"THE NEXT STOP"}),journey.requested);
                    assert!(rows.iter().all(|r|r.chars().count()<=64 && r.capacity()==256));
                    for row in &mut rows {row.clear();}
                    journey.draw(&mut rows,cs,true);
                    assert_eq!(rows[0].contains("3×"),phase!=1);
                    assert!(!rows[2].starts_with("E "));
                    assert_eq!(rows[2].contains("Lazarská"),phase==3);
                    let status=&rows[if tram{1}else{9}];
                    assert!(!status.starts_with("F "));
                    assert_eq!(status.contains("Národní divadlo"),!journey.requested);
                    assert_eq!(status.contains(if cs{"PŘÍŠTÍ ZASTÁVCE"}else{"THE NEXT STOP"}),journey.requested);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_door_precedes_wait_and_release_uses_current_scale() {
        let mut row = String::with_capacity(256);
        let start = row.as_ptr();
        for (tram, cs, scale, door, expected) in [
            (true, true, 1.5, None, "PODRŽENÍM MEZERNÍKU POČKÁŠ NA TRAMVAJ"),
            (true, false, 1.501, None, "WAITING FOR A TRAM · 2× SPEED"),
            (false, true, 2.5, None, "ČEKÁNÍ NA AUTOBUS · 3× RYCHLEJI"),
            (true, true, 12., None, "ČEKÁNÍ NA TRAMVAJ · 12× RYCHLEJI"),
            (false, false, 3.49, None, "WAITING FOR A BUS · 3× SPEED"),
            (true, true, 3., Some(("9", "Spojovací")), "E NASTOUPIT DO LINKY 9 SMĚR Spojovací"),
            (false, false, 2., Some(("123", "Kavalírka")), "E GET ON THE 123 TO Kavalírka"),
        ] {
            row.clear();
            platform(&mut row, cs, tram, scale, door);
            assert_eq!(row, expected);
            assert_eq!(row.as_ptr(), start);
        }
    }

    #[test]
    fn late_at_one_minute_only() {
        let mut row = String::from("9");
        delay(&mut row, false, 59.999);
        assert_eq!(row, "9");
        delay(&mut row, true, 60.);
        assert_eq!(row, "9 · ZPOŽDĚNÍ 1 MIN");
        row.clear();
        delay(&mut row, false, 90.);
        assert_eq!(row, " · 2 MIN LATE");
    }

    #[test]
    fn live_platform_time_matches_source_at_arrival_and_minute_boundaries() {
        let mut row = String::with_capacity(64);
        let storage = row.as_ptr();
        for (here, eta, en, cs) in [
            (true, 0., "NOW", "TEĎ"),
            (true, 90., "NOW", "TEĎ"),
            (false, 0., "ARRIVING", "PŘIJÍŽDÍ"),
            (false, 44.999, "ARRIVING", "PŘIJÍŽDÍ"),
            (false, 45., "1 MIN", "1 MIN"),
            (false, 89.68060811835379, "1 MIN", "1 MIN"),
            (false, 90., "2 MIN", "2 MIN"),
            (false, 150., "3 MIN", "3 MIN"),
        ] {
            for (czech, expected) in [(true, cs), (false, en)] {
                row.clear();
                row.push_str("> 9 ");
                append(&mut row, czech, here, eta);
                assert_eq!(&row[4..], expected);
                assert_eq!(row.as_ptr(), storage);
            }
        }
    }
}
