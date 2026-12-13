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
        row.push_str(match (cs, tram) {
            (true, _) => "DRŽET MEZERNÍK PRO ČEKÁNÍ   E NASTOUPIT",
            (false, true) => "HOLD SPACE TO WAIT   E BOARD",
            (false, false) => "HOLD SPACE TO WAIT  E BOARD",
        });
    }
}

#[cfg(any(test, not(target_arch = "wasm32")))]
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_door_precedes_wait_and_release_uses_current_scale() {
        let mut row = String::with_capacity(256);
        let start = row.as_ptr();
        for (tram, cs, scale, door, expected) in [
            (true, true, 1.5, None, "DRŽET MEZERNÍK PRO ČEKÁNÍ   E NASTOUPIT"),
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
